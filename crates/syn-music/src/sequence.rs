//! The sequencer half of the driver: an XMIDI sequence played a step at a
//! time, 120 steps a second, into the synthesizer (DATA/GAMEFM.DLL, loaded
//! at 0x10000; the serving routine is 0x13072).
//!
//! An EVNT chunk is MIDI messages with two changes: a byte below 0x80
//! between messages is a wait of that many steps, and a note-on carries its
//! length (in steps, 7 bits a byte, the last byte without its top bit) in
//! place of a note-off to come. The sequencer keeps up to 32 sounding notes
//! and their time left.
//!
//! Left out, because MAIN.EXE never calls for them or the game's sequences
//! never use them (a sequence that does stops with `Error::NotPorted`):
//! a sequence's own volume and tempo and their fading (always 100 percent);
//! the count of beats and measures (kept from the tempo and time signature,
//! only to be asked for; the tempo does not change the 120 steps a second);
//! controller 0x6E, a channel locked for one sequence, with its 0x6F and the
//! tables kept for it; 0x73, a value taken from a table MAIN.EXE does not
//! give; 0x77, a call back MAIN.EXE does not ask for.

use crate::adlib::AdLib;
use crate::tables::CONTROLLERS;
use crate::{Chip, Error};

/// 0x1E of the driver's state for a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 0: never started, or stopped.
    Stopped,
    /// 1.
    Playing,
    /// 2: it played to its end.
    Done,
}

/// No note in a place of the notes' table; no value for a controller.
const NONE: u8 = 0xFF;

/// The driver's state for one registered sequence (0x218 bytes there).
#[derive(Debug, Clone)]
pub struct Sequence {
    events: Vec<u8>,
    /// +0x0C: the next event.
    at: usize,
    pub status: Status,
    /// +0x22: steps until the next events.
    wait: i16,
    /// +0x24: sounding notes.
    count: u16,
    /// +0x60, +0x70: up to four loops: where each starts and how many
    /// times more (0xFFFF: none here; 0: for ever).
    loops: [(usize, u16); 4],
    /// +0xC8: the last value of each kept controller by channel.
    controllers: [[u8; 16]; 9],
    /// +0x158, +0x178, +0x198: the sounding notes: channel, note, steps left.
    notes: [(u8, u8, i32); 32],
    /// +0x88: each channel's last program.
    programs: [u8; 16],
    /// +0x98, +0xA8: each channel's last pitch wheel bytes.
    bends: [(u8, u8); 16],
    /// +0x1C: it has been started.
    started: bool,
}

/// A number of 7 bits a byte at `at`, as 0x12E3A reads a note's length:
/// (the number, the bytes it took).
fn number(d: &[u8], mut at: usize) -> Result<(u32, usize), Error> {
    let (mut n, start) = (0u32, at);
    loop {
        let b = *d.get(at).ok_or(Error::Cut)?;
        at += 1;
        n |= (b & 0x7F) as u32;
        if b & 0x80 == 0 {
            return Ok((n, at - start));
        }
        n <<= 7;
    }
}

impl Sequence {
    /// 0x13593: a sequence registered, not playing.
    pub fn new(events: Vec<u8>) -> Sequence {
        let mut s = Sequence {
            events,
            at: 0,
            status: Status::Stopped,
            wait: 0,
            count: 0,
            loops: [(0, 0xFFFF); 4],
            controllers: [[NONE; 16]; 9],
            notes: [(NONE, NONE, 0); 32],
            programs: [NONE; 16],
            bends: [(NONE, NONE); 16],
            started: false,
        };
        s.reset();
        s
    }

    /// 0x12877.
    fn reset(&mut self) {
        self.loops = [(0, 0xFFFF); 4];
        self.controllers = [[NONE; 16]; 9];
        self.notes = [(NONE, NONE, 0); 32];
        self.programs = [NONE; 16];
        self.bends = [(NONE, NONE); 16];
        (self.wait, self.count) = (0, 0);
    }

    /// 0x136D1: played from its start (stopped first if it plays).
    pub fn start(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) {
        if self.status == Status::Playing {
            self.stop(synth, chip);
        }
        self.reset();
        self.at = 0;
        self.status = Status::Playing;
        self.started = true;
    }

    /// 0x13779: a stopped sequence goes on from where it was, its channels'
    /// controllers, pitch wheels and programs sent again (0x12AD1). The
    /// notes that sounded when it was stopped are not started again.
    pub fn resume(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) -> Result<(), Error> {
        if self.status != Status::Stopped || !self.started {
            return Ok(());
        }
        for (kept, &controller) in CONTROLLERS.iter().enumerate() {
            if controller == 0x6E {
                continue;
            }
            for ch in 0..16u8 {
                let value = self.controllers[kept][ch as usize];
                if value != NONE {
                    self.controller(ch, controller, value, synth, chip)?;
                }
            }
        }
        for ch in 0..16u8 {
            let (low, high) = self.bends[ch as usize];
            if low != NONE && high != NONE {
                synth.send(0xE0 | ch, low, high, chip);
            }
            if self.programs[ch as usize] != NONE {
                synth.send(0xC0 | ch, self.programs[ch as usize], 0, chip);
            }
        }
        self.status = Status::Playing;
        Ok(())
    }

    /// 0x1372B: a playing sequence stopped and its notes let go.
    pub fn stop(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) {
        if self.status != Status::Playing {
            return;
        }
        // 0x129D3.
        for i in 0..32 {
            let (channel, note, _) = self.notes[i];
            if channel != NONE {
                self.notes[i].0 = NONE;
                synth.send(0x80 | channel, note, 0, chip);
            }
        }
        self.count = 0;
        self.tidy(synth, chip);
        self.status = Status::Stopped;
    }

    /// 0x12A2E: the channels' sustain lifted and voice protection taken
    /// off, where this sequence put them on.
    fn tidy(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) {
        let kept = |c: u8| {
            CONTROLLERS
                .iter()
                .position(|&k| k == c)
                .expect("a kept controller")
        };
        for ch in 0..16u8 {
            if self.controllers[kept(0x40)][ch as usize] as i8 >= 0x40 {
                synth.send(0xB0 | ch, 0x40, 0, chip);
            }
            if self.controllers[kept(0x70)][ch as usize] as i8 >= 0x40 {
                synth.send(0xB0 | ch, 0x70, 0, chip);
            }
        }
    }

    /// One step of a playing sequence (0x130DF to 0x1312E): the sounding
    /// notes' time, then, when the wait is over, the events up to the next
    /// wait.
    pub fn step(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) -> Result<(), Error> {
        if self.status != Status::Playing {
            return Ok(());
        }
        if self.count != 0 {
            self.notes_step(synth, chip)?;
        }
        self.wait = self.wait.wrapping_sub(1);
        if self.wait > 0 {
            return Ok(());
        }
        while self.status == Status::Playing {
            let b = *self.events.get(self.at).ok_or(Error::Cut)?;
            if b < 0x80 {
                self.at += 1;
                self.wait = b as i16;
                break;
            }
            self.at += self.event(b, synth, chip)?;
        }
        Ok(())
    }

    /// 0x1314A: a step off every sounding note's time; a note whose time
    /// runs out is let go.
    fn notes_step(&mut self, synth: &mut AdLib, chip: &mut dyn Chip) -> Result<(), Error> {
        for i in 0..32 {
            if self.notes[i].0 == NONE {
                continue;
            }
            loop {
                self.notes[i].2 -= 1;
                // The last place is looked at again and again until its
                // time is 0 (the search for the next note, with no places
                // left to look at, leaves the test's answer as it was).
                if i < 31 || self.notes[i].2 <= 0 {
                    break;
                }
            }
            if self.notes[i].2 >= 0 {
                continue;
            }
            let (channel, note, _) = self.notes[i];
            self.notes[i].0 = NONE;
            synth.send(0x80 | channel, note, 0, chip);
            self.count -= 1;
            if self.count == 0 {
                break;
            }
            if i == 31 {
                // The original now takes the emptied place for a note again
                // and writes outside its tables.
                return Err(Error::OffTheRails(
                    "a 32nd sounding note ran out with others still sounding".into(),
                ));
            }
        }
        Ok(())
    }

    /// One event, `status` its first byte (0x131CC): its length.
    fn event(
        &mut self,
        status: u8,
        synth: &mut AdLib,
        chip: &mut dyn Chip,
    ) -> Result<usize, Error> {
        let byte = |i: usize| self.events.get(self.at + i).copied().ok_or(Error::Cut);
        let channel = status & 0x0F;
        Ok(match status & 0xF0 {
            // 0x12E3A (a note-off's status is taken for a note-on's too).
            0x80 | 0x90 => {
                let (note, velocity) = (byte(1)?, byte(2)?);
                let (time, bytes) = number(&self.events, self.at + 3)?;
                let place = match self.notes.iter().position(|n| n.0 == NONE) {
                    Some(i) => {
                        self.count += 1;
                        i
                    }
                    // With the table full the first place is written over,
                    // and its note left sounding.
                    None => 0,
                };
                self.notes[place] = (channel, note, time as i32 - 1);
                synth.send(0x90 | channel, note, velocity, chip);
                3 + bytes
            }
            0xA0 => {
                synth.send(status, byte(1)?, byte(2)?, chip);
                3
            }
            0xB0 => {
                self.controller(channel, byte(1)?, byte(2)?, synth, chip)?;
                3
            }
            // The byte after a two-byte message goes along; nothing looks
            // at it.
            0xC0 | 0xD0 => {
                let first = byte(1)?;
                if status & 0xF0 == 0xC0 {
                    self.programs[channel as usize] = first;
                }
                synth.send(status, first, byte(2).unwrap_or(0), chip);
                2
            }
            0xE0 => {
                self.bends[channel as usize] = (byte(1)?, byte(2)?);
                synth.send(status, byte(1)?, byte(2)?, chip);
                3
            }
            // 0x12EFF: of the "meta" events only the end of the track does
            // anything that is heard.
            _ if status == 0xFF => {
                let kind = byte(1)?;
                let (len, bytes) = number(&self.events, self.at + 2)?;
                if kind == 0x2F {
                    self.tidy(synth, chip);
                    self.status = Status::Done;
                }
                2 + bytes + len as usize
            }
            // 0x12FE4: a system message is passed over.
            _ => {
                let (len, bytes) = number(&self.events, self.at + 1)?;
                1 + bytes + len as usize
            }
        })
    }

    /// 0x12C28: a controller: the sequencer's own (the loops) or one for
    /// the synthesizer.
    fn controller(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
        synth: &mut AdLib,
        chip: &mut dyn Chip,
    ) -> Result<(), Error> {
        if let Some(kept) = CONTROLLERS.iter().position(|&k| k == controller) {
            self.controllers[kept][channel as usize] = value;
        }
        match controller {
            0x6E | 0x6F | 0x73 | 0x77 => {
                return Err(Error::NotPorted(format!(
                    "controller {controller:#x} in a sequence"
                )))
            }
            // The beats and measures counted from here: not kept.
            0x76 => {}
            // 0x12D57: a loop starts here, `value` times round (0: for ever),
            // in the first free of the four places.
            0x74 => {
                if let Some(l) = self.loops.iter_mut().find(|l| l.1 == 0xFFFF) {
                    *l = (self.at, value as u16);
                }
            }
            // 0x12D86: the end of the innermost loop: back to its start,
            // unless that was its last time round.
            0x75 => {
                if (value as i8) < 0x40 {
                    return Ok(());
                }
                if let Some(l) = self.loops.iter_mut().rev().find(|l| l.1 != 0xFFFF) {
                    if l.1 != 0 {
                        l.1 -= 1;
                        if l.1 == 0 {
                            l.1 = 0xFFFF;
                            return Ok(());
                        }
                    }
                    self.at = l.0;
                }
            }
            _ => synth.send(0xB0 | channel, controller, value, chip),
        }
        Ok(())
    }
}

impl Sequence {
    /// How many notes are sounding.
    pub fn sounding(&self) -> usize {
        self.count as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adlib::Timbre;

    const TIMBRE: [u8; 14] = [
        14, 0, 0, 0x21, 0x4A, 0xF2, 0x35, 0x01, 0x06, 0x32, 0x09, 0xF4, 0x47, 0x02,
    ];
    /// Channel 1 made ready to sound: volume, expression, wheel, program 5.
    const READY: [u8; 11] = [0xB1, 7, 0x7F, 0xB1, 0x0B, 0x7F, 0xE1, 0, 0x40, 0xC1, 5];

    fn synth() -> AdLib {
        let mut a = AdLib::new();
        a.install(0, 5, Timbre::new(&TIMBRE).unwrap()).unwrap();
        a
    }

    /// The sequence played for so many steps: the writes to the registers
    /// 0xB0 to 0xB8 (the keys) as (step, register, value).
    fn keys(s: &mut Sequence, a: &mut AdLib, steps: u32) -> Vec<(u32, u8, u8)> {
        let mut out = Vec::new();
        for step in 1..=steps {
            let mut chip = Vec::new();
            s.step(a, &mut chip).unwrap();
            let keys = chip.iter().filter(|w| (0xB0..=0xB8).contains(&w.0));
            out.extend(keys.map(|w| (step, w.0, w.1)));
        }
        out
    }

    fn sequence(events: &[u8]) -> (Sequence, AdLib) {
        let mut s = Sequence::new([&READY[..], events].concat());
        let mut a = synth();
        s.start(&mut a, &mut Vec::new());
        (s, a)
    }

    #[test]
    fn notes_last_their_length_and_waits_are_steps() {
        // A note of 3 steps; 5 steps later one of 128 (two bytes); 2 steps
        // later the end.
        let (mut s, mut a) = sequence(&[
            0x91, 60, 0x7F, 3, 5, 0x91, 62, 0x7F, 0x81, 0x00, 2, 0xFF, 0x2F, 0x00,
        ]);
        assert_eq!(s.status, Status::Playing);
        // Nothing waits before the first events: they come with step 1.
        // Note 60 on voice 0 (0x2E, as the synthesizer's own test has it),
        // off 3 steps on; note 62 on voice 1 at step 6 — 50, semitone 2 of
        // octave 4 - 1, 774 = 0x306.
        let k = keys(&mut s, &mut a, 7);
        assert_eq!(k, [(1, 0xB0, 0x2E), (4, 0xB0, 0x0E), (6, 0xB1, 0x2F)]);
        assert_eq!((s.status, s.sounding()), (Status::Playing, 1));
        // The end at step 8. The note that outlasts it is left sounding.
        assert!(keys(&mut s, &mut a, 300).is_empty());
        assert_eq!((s.status, s.sounding()), (Status::Done, 1));
    }

    #[test]
    fn a_loop_goes_round_as_often_as_it_says() {
        // Twice round: a note of one step, a wait of 2, the loop's end.
        let (mut s, mut a) = sequence(&[
            0xB1, 0x74, 2, 0x91, 60, 0x7F, 1, 2, 0xB1, 0x75, 0x7F, 0xFF, 0x2F, 0,
        ]);
        let k = keys(&mut s, &mut a, 20);
        assert_eq!(
            k,
            [
                (1, 0xB0, 0x2E),
                (2, 0xB0, 0x0E),
                (3, 0xB1, 0x2E),
                (4, 0xB1, 0x0E)
            ]
        );
        assert_eq!(s.status, Status::Done);
        // 0 times is for ever; a loop's end below 64 is no end.
        let (mut s, mut a) = sequence(&[
            0xB1, 0x74, 0, 0x91, 60, 0x7F, 1, 2, 0xB1, 0x75, 0x3F, 0xB1, 0x75, 0x40, 0xFF, 0x2F, 0,
        ]);
        let k = keys(&mut s, &mut a, 100);
        assert_eq!(k.len(), 100);
        assert_eq!(k[98], (99, k[98].1, 0x2E));
        assert_eq!(s.status, Status::Playing);
    }

    #[test]
    fn stopping_lets_the_notes_go_and_resuming_goes_on() {
        let (mut s, mut a) =
            sequence(&[0x91, 60, 0x7F, 50, 10, 0x91, 64, 0x7F, 4, 9, 0xFF, 0x2F, 0]);
        assert_eq!(keys(&mut s, &mut a, 3), [(1, 0xB0, 0x2E)]);
        let mut chip = Vec::new();
        s.stop(&mut a, &mut chip);
        assert_eq!(chip, [(0xB0, 0x0E)]);
        assert_eq!((s.status, s.sounding()), (Status::Stopped, 0));
        // Stopped, it does not move.
        assert!(keys(&mut s, &mut a, 30).is_empty());
        // Resumed, the channel's controllers, wheel and program are sent
        // again (nothing sounds, so nothing is written), and the 7 steps
        // left of the wait are waited: note 64 — 52, semitone 4 of octave
        // 4 - 1, 869 = 0x365 — on the next voice.
        chip.clear();
        s.resume(&mut a, &mut chip).unwrap();
        assert!(chip.is_empty());
        assert_eq!(keys(&mut s, &mut a, 8), [(8, 0xB1, 0x2F)]);
        // Started again it plays from the top.
        s.start(&mut a, &mut chip);
        assert_eq!(keys(&mut s, &mut a, 1), [(1, 0xB2, 0x2E)]);
    }

    #[test]
    fn what_is_not_ported_stops_the_sequence_with_its_reason() {
        let (mut s, mut a) = sequence(&[0xB1, 0x6E, 0x7F]);
        let e = s.step(&mut a, &mut Vec::new());
        assert!(matches!(e, Err(Error::NotPorted(_))));
        // Events that end in the middle of one.
        let (mut s, mut a) = sequence(&[0x91, 60]);
        assert_eq!(s.step(&mut a, &mut Vec::new()), Err(Error::Cut));
        // System messages and the other "meta" events are passed over.
        let (mut s, mut a) = sequence(&[
            0xF0, 2, 1, 2, 0xFF, 0x51, 3, 7, 8, 9, 0xFF, 0x58, 4, 4, 2, 24, 8, 0x91, 60, 0x7F, 1,
            1, 0xFF, 0x2F, 0,
        ]);
        assert_eq!(keys(&mut s, &mut a, 5), [(1, 0xB0, 0x2E), (2, 0xB0, 0x0E)]);
        assert_eq!(s.status, Status::Done);
    }
}
