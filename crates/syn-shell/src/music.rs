//! The music made audible: the ported driver (`syn_music`) writing to an
//! emulated card, and the card's sound mixed into what goes to the device.
//!
//! The card's chip, a Yamaha YM3812, is emulated by the `nuked-opl3` crate
//! (a port of Nuked OPL3, which emulates the later YMF262; that chip plays
//! what is written for the older one the same, on both its outputs). The
//! driver is served 120 times a second of the sound that is made, so the
//! music keeps its own time whatever the game's passes do, as the
//! original's timer does.

// Without the "sound" feature nothing is mixed: what only the mixing uses
// is then unused.
#![cfg_attr(not(any(feature = "sound", test)), allow(dead_code))]

use nuked_opl3::Opl3Chip;
use syn_formats::xmidi::Timbres;
use syn_music::{Chip, Error, Music, SERVICE_RATE};

/// How loud the card is beside a sample at its fullest. One voice of the
/// chip reaches an eighth of the whole range; DOSBox plays its emulated
/// card at twice that beside its Sound Blaster's samples, and so does this.
const LEVEL: f32 = 2.0 / 32768.0;

struct Card(Opl3Chip);

impl Chip for Card {
    fn write(&mut self, register: u8, value: u8) {
        self.0.write_register(register as u16, value);
    }
}

/// The music and the card it plays on.
pub struct Tunes {
    music: Music,
    card: Card,
    /// Frames of sound to a service of the driver, and how many are left
    /// before the next.
    every: f64,
    left: f64,
}

impl Tunes {
    /// The driver started, on a card that makes `rate`
    /// frames a second.
    pub fn new(xmi: &[u8], timbres: &Timbres, rate: u32) -> Result<Tunes, Error> {
        let mut card = Card(Opl3Chip::new(rate));
        let music = Music::new(xmi, timbres, &mut card)?;
        let every = rate as f64 / SERVICE_RATE as f64;
        Ok(Tunes {
            music,
            card,
            every,
            left: every,
        })
    }

    /// Tune `n` called for (negative: none); whether it is being played.
    pub fn play(&mut self, n: i8) -> bool {
        self.music.play(n, &mut self.card);
        self.music.playing()
    }

    /// The pause key (0x3B990) and its end (0x3B9D0).
    pub fn hold(&mut self, held: bool) {
        match held {
            true => self.music.pause(&mut self.card),
            false => self.music.resume(&mut self.card),
        }
    }

    pub fn stopped(&self) -> Option<&Error> {
        self.music.stopped.as_ref()
    }

    /// The next frames of the card's sound added to `out`: its left and
    /// right on the first two channels, their mean on a single one — each
    /// times `gain`, the loudness set for the music.
    pub fn mix(&mut self, out: &mut [f32], channels: usize, gain: f32) {
        let mut pair = [0i16; 2];
        for frame in out.chunks_mut(channels.max(1)) {
            if self.left <= 0.0 {
                self.music.serve(&mut self.card);
                self.left += self.every;
            }
            self.left -= 1.0;
            if self.card.0.generate_resampled(&mut pair).is_err() {
                continue;
            }
            let level = LEVEL * gain;
            let (l, r) = (pair[0] as f32 * level, pair[1] as f32 * level);
            match frame {
                [one] => *one += (l + r) / 2.0,
                [left, right, ..] => {
                    *left += l;
                    *right += r;
                }
                [] => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8], body: &[u8]) -> Vec<u8> {
        [tag, &(body.len() as u32).to_be_bytes(), body].concat()
    }

    /// One tune: a note of 30 steps on channel 1, and the end 40 steps on.
    fn tunes(rate: u32) -> Tunes {
        let events = [0xC1, 5, 0x91, 60, 0x7F, 30, 40, 0xFF, 0x2F, 0];
        let timb = chunk(b"TIMB", &[1, 0, 5, 0]);
        let form = chunk(
            b"FORM",
            &[b"XMID", &timb[..], &chunk(b"EVNT", &events)].concat(),
        );
        // The timbres' file: the one entry, the end, a plain loud timbre.
        let mut file = vec![5, 0, 12, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0];
        file.extend([
            14, 0, 0, 0x21, 0x3F, 0xF0, 0x0F, 0, 0x00, 0x21, 0x00, 0xF0, 0x0F, 0,
        ]);
        Tunes::new(&form, &Timbres::new(file), rate).unwrap()
    }

    #[test]
    fn the_driver_is_served_120_times_a_second_of_sound() {
        // At 48,000 frames a second: every 400 frames.
        let mut t = tunes(48_000);
        assert!(t.play(0));
        // Nothing before the first service.
        let mut out = vec![0.0f32; 800];
        t.mix(&mut out, 2, 1.0);
        assert!(out.iter().all(|&v| v == 0.0));
        // The note starts with the first service, after 400 frames, and is
        // heard on both channels.
        let mut out = vec![0.0f32; 4800 * 2];
        t.mix(&mut out, 2, 1.0);
        assert!(
            out.chunks(2).any(|f| f[0].abs() > 0.01) && out.chunks(2).any(|f| f[1].abs() > 0.01)
        );
        assert!(out.iter().all(|v| v.abs() <= 1.0));
        // The end comes with the 41st service: 41 * 400 frames in. 5,200
        // are gone.
        let mut out = vec![0.0f32; 41 * 400 - 5200];
        t.mix(&mut out, 1, 1.0);
        assert!(t.play(0));
        t.mix(&mut out[..1], 1, 1.0);
        assert!(!t.play(0));
        assert!(t.stopped().is_none());
    }

    #[test]
    fn the_music_is_added_to_what_is_there() {
        let mut t = tunes(48_000);
        t.play(0);
        let (mut alone, mut over) = (vec![0.0f32; 6000], vec![0.25f32; 6000]);
        t.mix(&mut alone, 1, 1.0);
        let mut t = tunes(48_000);
        t.play(0);
        t.mix(&mut over, 1, 1.0);
        assert!(alone
            .iter()
            .zip(&over)
            .all(|(a, o)| (a + 0.25 - o).abs() < 1e-6));
        assert!(alone.iter().any(|&v| v != 0.0));
    }
}
