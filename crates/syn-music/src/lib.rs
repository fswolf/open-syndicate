//! The original's music, ported: the XMIDI sequencer and the AdLib
//! synthesizer of its music driver, and the little MAIN.EXE does with them.
//!
//! The driver is DATA/GAMEFM.DLL — the Audio Interface Library's
//! "a32adlib", "Ad Lib(R) Music Synthesizer Card" — which MAIN.EXE loads
//! for a mission along with DATA/SYNGAME.XMI (five sequences) and the
//! timbres those ask for from DATA/SAMPLE.AD. What comes out of the port is
//! what went to the card: writes of a value to a register of its chip, a
//! Yamaha YM3812. Turning those into sound is the work of an emulation of
//! that chip, which is not in this crate (`Chip` is where the writes go).
//!
//! The driver is served 120 times a second by a timer, whatever the game's
//! own pace: `Music::serve`.

pub mod adlib;
pub mod sequence;
pub mod tables;

use adlib::{AdLib, Timbre};
use sequence::{Sequence, Status};
use syn_formats::xmidi::{self, Timbres};

/// How often a second the driver is served.
pub const SERVICE_RATE: u32 = 120;

/// Where the driver's writes go: the card's chip.
pub trait Chip {
    fn write(&mut self, register: u8, value: u8);
}

/// Writes kept in a row, for tests and comparisons.
impl Chip for Vec<(u8, u8)> {
    fn write(&mut self, register: u8, value: u8) {
        self.push((register, value));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Something the driver can do that the port cannot, met in the data.
    NotPorted(String),
    /// A point where the original writes outside its own tables.
    OffTheRails(String),
    /// A sequence's events end in the middle of one.
    Cut,
    /// A sequence asks for a timbre the timbres' file does not have.
    NoTimbre { bank: u8, patch: u8 },
    /// A file is not what it should be.
    Format(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::NotPorted(what) => write!(f, "not ported: {what}"),
            Error::OffTheRails(what) => write!(f, "the original leaves its tables here: {what}"),
            Error::Cut => write!(f, "a sequence's events are cut short"),
            Error::NoTimbre { bank, patch } => {
                write!(f, "no timbre for patch {patch} of bank {bank}")
            }
            Error::Format(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for Error {}

/// A mission's music: the driver's state and MAIN.EXE's note of the tune
/// playing.
#[derive(Debug, Clone)]
pub struct Music {
    synth: AdLib,
    sequences: Vec<Sequence>,
    /// 0x5BBEC: the tune called for last, -1 for none.
    current: i8,
    /// Why a sequence was stopped by the port, if one was.
    pub stopped: Option<Error>,
}

impl Music {
    /// What MAIN.EXE does at a mission's start (0x3B5B0): the driver
    /// started (0x13344: the chip reset, the channels' controllers, pitch
    /// wheels and programs set), then each sequence of the .XMI registered
    /// and the timbres it asks for brought from the timbres' file. A timbre
    /// the file lacks leaves the mission without music.
    pub fn new(xmi: &[u8], timbres: &Timbres, chip: &mut dyn Chip) -> Result<Music, Error> {
        use tables::{CONTROLLERS, CONTROLLER_START, PROGRAM_START};
        AdLib::reset_chip(chip);
        let mut synth = AdLib::new();
        for (&controller, &value) in CONTROLLERS.iter().zip(&CONTROLLER_START) {
            for ch in 1..=9 {
                synth.send(0xB0 | ch, controller, value, chip);
            }
        }
        for ch in 1..=9u8 {
            synth.send(0xE0 | ch, 0, 0x40, chip);
            let program = PROGRAM_START[ch as usize - 1];
            if program != 0xFF {
                synth.send(0xC0 | ch, program, 0, chip);
            }
        }
        let format = |e: syn_formats::Error| Error::Format(e.to_string());
        let mut sequences = Vec::new();
        for s in xmidi::sequences(xmi).map_err(format)? {
            for &(patch, bank) in &s.timbres {
                if synth.has(bank, patch) {
                    continue;
                }
                let found = timbres.find(bank, patch).map_err(format)?;
                let bytes = found.ok_or(Error::NoTimbre { bank, patch })?;
                synth.install(bank, patch, Timbre::new(bytes)?)?;
            }
            sequences.push(Sequence::new(s.events));
        }
        Ok(Music {
            synth,
            sequences,
            current: -1,
            stopped: None,
        })
    }

    fn sequence(&mut self, n: i8) -> Option<(&mut Sequence, &mut AdLib)> {
        let s = self.sequences.get_mut(usize::try_from(n).ok()?)?;
        Some((s, &mut self.synth))
    }

    /// 0x3B8A0 with the music on: tune `n` called for. Unless it is the
    /// tune called for last, that one is stopped and this one started from
    /// its beginning. A negative `n` is the routine with the music off: the
    /// tune stopped and none noted.
    pub fn play(&mut self, n: i8, chip: &mut dyn Chip) {
        if n == self.current {
            return;
        }
        if let Some((s, synth)) = self.sequence(self.current) {
            s.stop(synth, chip);
        }
        self.current = n.max(-1);
        if let Some((s, synth)) = self.sequence(n) {
            s.start(synth, chip);
        }
    }

    /// 0x3B990: the tune stopped, but still the one noted.
    pub fn pause(&mut self, chip: &mut dyn Chip) {
        if let Some((s, synth)) = self.sequence(self.current) {
            s.stop(synth, chip);
        }
    }

    /// 0x3B9D0: the tune goes on from where `pause` stopped it.
    pub fn resume(&mut self, chip: &mut dyn Chip) {
        if let Some((s, synth)) = self.sequence(self.current) {
            if let Err(e) = s.resume(synth, chip) {
                self.stopped = Some(e);
            }
        }
    }

    /// 0x3BA10: whether the tune called for last is being played (not
    /// stopped, and not at its end). With no tune noted (-1) the original
    /// takes the word before its table of handles (0x61E08) for the
    /// handle: nothing in MAIN.EXE names that word, and in the running
    /// game it holds 0 — tune 0's handle. So the answer then is tune 0's.
    pub fn playing(&self) -> bool {
        let s = self.sequences.get(self.current.max(0) as usize);
        s.is_some_and(|s| s.status == Status::Playing)
    }

    /// The tune called for last (-1: none).
    pub fn tune(&self) -> i8 {
        self.current
    }

    /// The driver's service, 120 times a second (0x13072): a step of every
    /// playing sequence. A sequence that meets what the port does not have
    /// is stopped, and the reason kept in `stopped`.
    pub fn serve(&mut self, chip: &mut dyn Chip) {
        for s in &mut self.sequences {
            if let Err(e) = s.step(&mut self.synth, chip) {
                s.stop(&mut self.synth, chip);
                self.stopped = Some(e);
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

    /// An .XMI of sequences that each ask for patch 5 of bank 0.
    fn xmi(sequences: &[&[u8]]) -> Vec<u8> {
        let mut cat = b"XMID".to_vec();
        for events in sequences {
            let timb = chunk(b"TIMB", &[1, 0, 5, 0]);
            cat.extend(chunk(
                b"FORM",
                &[b"XMID", &timb[..], &chunk(b"EVNT", events)].concat(),
            ));
        }
        chunk(b"CAT ", &cat)
    }

    /// A timbres' file with the one timbre: its list, the end, the timbre.
    fn timbres(patch: u8) -> Timbres {
        let mut f = vec![patch, 0, 12, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0];
        f.extend([
            14, 0, 0, 0x21, 0x4A, 0xF2, 0x35, 0x01, 0x06, 0x32, 0x09, 0xF4, 0x47, 0x02,
        ]);
        Timbres::new(f)
    }

    #[test]
    fn a_mission_s_music_from_start_to_end() {
        // Tune 0 a long note; tune 1 a short one and the end. The driver
        // sets channel 1's volume, expression and wheel itself when it
        // starts; the program comes from the sequence.
        let long: &[u8] = &[0xC1, 5, 0x91, 60, 0x7F, 100, 120, 0xFF, 0x2F, 0];
        let short: &[u8] = &[0xC1, 5, 0x91, 60, 0x7F, 2, 3, 0xFF, 0x2F, 0];
        let mut chip = Vec::new();
        let mut m = Music::new(&xmi(&[long, short]), &timbres(5), &mut chip).unwrap();
        // Starting the driver resets the chip and writes nothing else.
        assert_eq!(chip.len(), 0xF5);
        assert!(!m.playing());
        chip.clear();
        m.serve(&mut chip);
        assert!(chip.is_empty());
        // A tune called for plays from the next service on.
        m.play(0, &mut chip);
        assert!(chip.is_empty() && m.playing());
        m.serve(&mut chip);
        assert_eq!(chip.len(), 13);
        assert_eq!(chip[12], (0xB0, 0x2E));
        // Called for again it is left alone.
        chip.clear();
        m.play(0, &mut chip);
        m.serve(&mut chip);
        assert!(chip.is_empty());
        // Another tune: the first is stopped — its note let go — and the
        // other started.
        m.play(1, &mut chip);
        assert_eq!(chip, [(0xB0, 0x0E)]);
        assert_eq!(m.tune(), 1);
        chip.clear();
        m.serve(&mut chip);
        assert_eq!(chip.len(), 13);
        assert_eq!(chip[12], (0xB1, 0x2E));
        // Its note ends two services on, the tune itself after the third.
        chip.clear();
        m.serve(&mut chip);
        m.serve(&mut chip);
        assert_eq!(chip, [(0xB1, 0x0E)]);
        assert!(m.playing());
        m.serve(&mut chip);
        assert!(!m.playing());
        assert_eq!(m.tune(), 1);
        // The music turned off: no tune noted; a tune there is none of:
        // noted, never playing.
        m.play(-1, &mut chip);
        assert_eq!((m.tune(), m.playing()), (-1, false));
        m.play(4, &mut chip);
        assert_eq!((m.tune(), m.playing()), (4, false));
        assert_eq!(m.stopped, None);
    }

    #[test]
    fn a_timbre_the_file_lacks_leaves_no_music() {
        let e = Music::new(&xmi(&[&[0xFF, 0x2F, 0]]), &timbres(6), &mut Vec::new());
        assert_eq!(e.err(), Some(Error::NoTimbre { bank: 0, patch: 5 }));
    }

    #[test]
    fn a_sequence_the_port_cannot_play_is_stopped() {
        let bad: &[u8] = &[
            0xC1, 5, 0x91, 60, 0x7F, 100, 2, 0xB1, 0x6E, 0x7F, 0xFF, 0x2F, 0,
        ];
        let mut chip = Vec::new();
        let mut m = Music::new(&xmi(&[bad]), &timbres(5), &mut chip).unwrap();
        m.play(0, &mut chip);
        m.serve(&mut chip);
        m.serve(&mut chip);
        chip.clear();
        m.serve(&mut chip);
        // Its note is let go, and it no longer plays.
        assert_eq!(chip, [(0xB0, 0x0E)]);
        assert!(!m.playing());
        assert!(matches!(m.stopped, Some(Error::NotPorted(_))));
    }
}
