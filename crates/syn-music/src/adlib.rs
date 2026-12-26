//! The synthesizer half of the driver: MIDI messages in, writes to the
//! AdLib card's registers out. Each routine names its address in
//! DATA/GAMEFM.DLL (loaded at 0x10000).
//!
//! The card (a Yamaha YM3812, "OPL2") has nine voices of two operators
//! each. The driver keeps 16 "slots", a note each; a slot with a voice
//! sounds, one without waits for a voice (0x11F6B hands them out again when
//! all nine are taken). What a note sounds like is its channel's timbre: 12
//! bytes (see `Timbre`).
//!
//! Left out, because nothing can reach them with the game's files: timbres
//! of any length but 14 (the driver also knows a 25-byte kind; `install`
//! refuses them), and with that the slot kinds 2 and 3; the cache's
//! throwing out of the timbre least lately used when it is full (it holds
//! 192 timbres or 0xE00 bytes; the game's five sequences ask for 18;
//! `install` refuses the 193rd).

use crate::tables::*;
use crate::{Chip, Error};

/// A timbre as SAMPLE.AD has it after its two length bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timbre {
    /// Added to the note (a signed byte); on the rhythm channel, the note
    /// itself.
    pub transpose: u8,
    /// The modulator's registers 0x20, 0x40, 0x60, 0x80 and 0xE0.
    pub modulator: [u8; 5],
    /// Register 0xC0: the feedback and whether the two operators are added.
    pub feedback: u8,
    /// The carrier's registers 0x20, 0x40, 0x60, 0x80 and 0xE0.
    pub carrier: [u8; 5],
}

impl Timbre {
    /// From the file's bytes, the length first.
    pub fn new(d: &[u8]) -> Result<Timbre, Error> {
        if d.len() != 14 || d[..2] != [14, 0] {
            return Err(Error::NotPorted(format!(
                "a timbre of {} bytes (only the 14-byte, two-operator kind is)",
                d.len()
            )));
        }
        Ok(Timbre {
            transpose: d[2],
            modulator: [d[3], d[4], d[5], d[6], d[7]],
            feedback: d[8],
            carrier: [d[9], d[10], d[11], d[12], d[13]],
        })
    }
}

/// A cached timbre (the tables at 0x10CA7, 0x10D67, 0x10E27).
#[derive(Debug, Clone, Copy)]
struct Cached {
    bank: u8,
    patch: u8,
    /// Bit 6 of its flags: not to be thrown out (controller 0x71).
    protected: bool,
    timbre: Timbre,
}

/// The most timbres the cache has places for.
const CACHE: usize = 0xC0;
/// No timbre, no voice, no channel.
const NONE: u8 = 0xFF;

/// Bits of a slot's `update`: which registers are to be written.
mod update {
    /// Register 0x20 of both operators.
    pub const FLAGS: u8 = 0x80;
    /// 0x40: the levels.
    pub const LEVEL: u8 = 0x40;
    /// 0x60 and 0x80: the envelopes.
    pub const ENVELOPE: u8 = 0x20;
    /// 0xE0: the wave forms.
    pub const WAVE: u8 = 0x10;
    /// 0xC0: the feedback.
    pub const FEEDBACK: u8 = 0x08;
    /// 0xA0 and 0xB0: the pitch and the key.
    pub const PITCH: u8 = 0x01;
    /// What a slot given a voice is set to (0x11A3C).
    pub const ALL: u8 = 0xF9;
}

/// One note (the tables from 0x10F61 on, by slot).
#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    /// 0x10F61.
    active: bool,
    /// 0x10F81.
    voice: u8,
    /// 0x10F91.
    channel: u8,
    /// 0x10FA1: the note played.
    note: u8,
    /// 0x10FB1: the note asked for.
    asked: u8,
    /// 0x10FC1.
    transpose: u8,
    /// 0x10FD1.
    velocity: u8,
    /// 0x10FE1: let go while the channel's sustain was down.
    held: bool,
    /// 0x10FF1.
    update: u8,
    /// 0x11001: the last value of register 0xB0 without the key.
    b0: u8,
    /// 0x11011: 0x20 while the key is down.
    key: u8,
    /// 0x11141: 0x7FFF, what the handing out of voices starts from.
    rank: u16,
    /// 0x1130A: the rank less its channel's notes, at the last handing out.
    priority: u16,
    timbre: Option<Timbre>,
}

/// The driver's synthesizer state.
#[derive(Debug, Clone)]
pub struct AdLib {
    cache: Vec<Cached>,
    /// 0x11241: each channel's timbre, a place in the cache.
    timbre: [u8; 16],
    /// 0x11251, 0x11261.
    bank: [u8; 16],
    patch: [u8; 16],
    /// 0x112F1: the voices each channel has.
    notes: [u8; 16],
    /// 0x11271: the timbre of each note of the rhythm channel.
    rhythm: [u8; 128],
    /// Controllers 7, 10, 11, 1, 64 and 0x70 by channel (0x111C1, 0x111D1,
    /// 0x11201, 0x11211, 0x11221, 0x11231).
    volume: [u8; 16],
    pan: [u8; 16],
    expression: [u8; 16],
    modulation: [u8; 16],
    sustain: [u8; 16],
    protect: [u8; 16],
    /// 0x111E1, 0x111F1: the pitch wheel's two bytes.
    bend: [(u8, u8); 16],
    /// 0x11301: the channel each voice plays for.
    voices: [u8; 9],
    /// 0x10EF8: the voice given out last.
    last: u32,
    slots: [Slot; 16],
}

impl Default for AdLib {
    fn default() -> Self {
        Self::new()
    }
}

impl AdLib {
    /// The state after 0x11934, with the channels' controllers at the 0 the
    /// driver's image has them at.
    pub fn new() -> AdLib {
        AdLib {
            cache: Vec::new(),
            timbre: [NONE; 16],
            bank: [0; 16],
            patch: [NONE; 16],
            notes: [0; 16],
            rhythm: [NONE; 128],
            volume: [0; 16],
            pan: [0; 16],
            expression: [0; 16],
            modulation: [0; 16],
            sustain: [0; 16],
            protect: [0; 16],
            bend: [(0, 0); 16],
            voices: [NONE; 9],
            last: u32::MAX,
            slots: [Slot::default(); 16],
        }
    }

    /// 0x114B2: every register from 1 to 0xF5 set from the table.
    pub fn reset_chip(chip: &mut dyn Chip) {
        for reg in 1..=0xF5u8 {
            chip.write(reg, RESET[reg as usize]);
        }
    }

    /// 0x114F3: where in the cache a bank's patch is.
    fn find(&self, bank: u8, patch: u8) -> u8 {
        let at = self
            .cache
            .iter()
            .position(|c| c.bank == bank && c.patch == patch);
        at.map_or(NONE, |i| i as u8)
    }

    /// Whether a timbre is in the cache (what 0x1166A asks of each one a
    /// sequence wants).
    pub fn has(&self, bank: u8, patch: u8) -> bool {
        self.find(bank, patch) != NONE
    }

    /// 0x1183A: a timbre put in the cache (if it is not there), and made the
    /// timbre of every channel whose program and bank it is.
    pub fn install(&mut self, bank: u8, patch: u8, timbre: Timbre) -> Result<(), Error> {
        let mut at = self.find(bank, patch);
        if at == NONE {
            if self.cache.len() == CACHE {
                return Err(Error::NotPorted(
                    "a 193rd timbre (the cache's throwing out of old ones is not)".into(),
                ));
            }
            at = self.cache.len() as u8;
            let protected = false;
            self.cache.push(Cached {
                bank,
                patch,
                protected,
                timbre,
            });
        }
        for ch in 0..16 {
            if self.patch[ch] == patch && self.bank[ch] == bank {
                self.timbre[ch] = at;
            }
        }
        Ok(())
    }

    /// 0x11341: a register of an operator.
    fn operator(chip: &mut dyn Chip, op: u8, reg: u8, value: u8) {
        chip.write(reg.wrapping_add(OPERATOR[op as usize]), value);
    }

    /// 0x11AD3: the registers a slot's `update` asks for, written to its
    /// voice.
    fn update_voice(&mut self, s: usize, chip: &mut dyn Chip) {
        let slot = self.slots[s];
        let (voice, Some(t)) = (slot.voice, slot.timbre) else {
            return;
        };
        if voice == NONE {
            return;
        }
        let ch = (slot.channel & 0x0F) as usize;
        let (modulator, carrier) = (MODULATOR[voice as usize], CARRIER[voice as usize]);
        let mut todo = slot.update;
        if todo & update::FLAGS != 0 {
            // Vibrato while the modulation wheel is at 64 or more.
            let vibrato = if self.modulation[ch] as i8 >= 0x40 {
                0x40
            } else {
                0
            };
            Self::operator(chip, modulator, 0x20, t.modulator[0] | vibrato);
            Self::operator(chip, carrier, 0x20, t.carrier[0] | vibrato);
            todo &= !update::FLAGS;
        }
        if todo & update::LEVEL != 0 {
            // The channel's volume by its expression, by the note's velocity.
            let up = |v: u16| match (v >> 7) as u8 {
                0 => 0u8,
                x => x.wrapping_add(1),
            };
            let loud = up(self.volume[ch] as u16 * self.expression[ch] as u16);
            let loud = up(loud as u16 * slot.velocity as u16);
            // An operator that is heard has its level scaled: the carrier,
            // and the modulator too when the two are added.
            let level = |reg: u8, scaled: bool| {
                let mut level = !reg & 0x3F;
                if scaled {
                    level = (level as u16 * loud as u16 / 0x7F) as u8;
                }
                (!level & 0x3F) | (reg & 0xC0)
            };
            let added = t.feedback & 1 != 0;
            Self::operator(chip, modulator, 0x40, level(t.modulator[1], added));
            Self::operator(chip, carrier, 0x40, level(t.carrier[1], true));
            todo &= !update::LEVEL;
        }
        if todo & update::ENVELOPE != 0 {
            Self::operator(chip, modulator, 0x60, t.modulator[2]);
            Self::operator(chip, carrier, 0x60, t.carrier[2]);
            Self::operator(chip, modulator, 0x80, t.modulator[3]);
            Self::operator(chip, carrier, 0x80, t.carrier[3]);
            todo &= !update::ENVELOPE;
        }
        if todo & update::WAVE != 0 {
            Self::operator(chip, carrier, 0xE0, t.carrier[4]);
            Self::operator(chip, modulator, 0xE0, t.modulator[4]);
            todo &= !update::WAVE;
        }
        if todo & update::FEEDBACK != 0 {
            chip.write(0xC0 + voice, t.feedback & 0x0F);
            todo &= !update::FEEDBACK;
        }
        if todo & update::PITCH != 0 {
            if slot.key & 0x20 == 0 {
                chip.write(0xB0 + voice, slot.b0 & 0xDF);
            } else {
                let (number, block) = self.pitch(&slot);
                chip.write(0xA0 + voice, number as u8);
                let b0 = ((number >> 8) as u8 & 3) | (block << 2) | slot.key;
                self.slots[s].b0 = b0;
                chip.write(0xB0 + voice, b0);
            }
            todo &= !update::PITCH;
        }
        self.slots[s].update = todo;
    }

    /// 0x11E48: a sounding slot's frequency number and octave. The pitch
    /// wheel moves it an octave either way at the most (12 sixteenths of a
    /// semitone for each 512 of its 8192).
    fn pitch(&self, slot: &Slot) -> (u16, u8) {
        let (low, high) = self.bend[slot.channel as usize];
        let wheel = ((((high as u16) << 7) | low as u16).wrapping_sub(0x2000) as i16) >> 5;
        let wheel = (wheel as i32 * 12) as u16;
        // The note, an octave down, brought into 0 to 95.
        let mut note = slot.note as i32 + slot.transpose as i8 as i32 - 0x18;
        loop {
            note += 12;
            if note >= 0 {
                break;
            }
        }
        note += 12;
        loop {
            note -= 12;
            if note <= 0x5F {
                break;
            }
        }
        // In sixteenths of a semitone, brought into 0 to 0x5FF.
        let high = ((wheel >> 8) as u8).wrapping_add(note as u8);
        let mut at = (((high as u16) << 8 | (wheel & 0xFF)).wrapping_add(8) as i16) >> 4;
        at = at.wrapping_sub(0xC0);
        loop {
            at = at.wrapping_add(0xC0);
            if at >= 0 {
                break;
            }
        }
        at = at.wrapping_add(0xC0);
        loop {
            at = at.wrapping_sub(0xC0);
            if at <= 0x5FF {
                break;
            }
        }
        let semitone = (at >> 4) as usize;
        let row = SEMITONE[semitone] as usize;
        let mut number = PITCH[row * 16 + (at as usize & 0x0F)];
        let mut block = OCTAVE[semitone] as i8 - 1;
        if number & 0x8000 != 0 {
            block += 1;
        }
        if block < 0 {
            block += 1;
            number = ((number as i16) >> 1) as u16;
        }
        (number, block as u8)
    }

    /// 0x119F2: a voice for a slot: the next free one after the last given
    /// out, or, with none free, 0x11F6B's handing out.
    fn give_voice(&mut self, s: usize, chip: &mut dyn Chip) {
        let mut voice = self.last;
        for _ in 0..9 {
            voice = voice.wrapping_add(1);
            if voice == 9 {
                voice = 0;
            }
            self.last = voice;
            if self.voices[voice as usize] == NONE {
                self.take_voice(s, voice as u8, chip);
                return;
            }
        }
        self.hand_out(chip);
    }

    fn take_voice(&mut self, s: usize, voice: u8, chip: &mut dyn Chip) {
        let ch = self.slots[s].channel;
        self.slots[s].voice = voice;
        self.notes[ch as usize] = self.notes[ch as usize].wrapping_add(1);
        self.voices[voice as usize] = ch;
        self.slots[s].update = update::ALL;
        self.update_voice(s, chip);
    }

    /// 0x11F6B: with every voice taken, the waiting slot that ranks highest
    /// takes the voice of the sounding slot that ranks lowest, as long as it
    /// does not rank below it. A slot's rank falls with the number of voices
    /// its channel has; a channel whose controller 0x70 is 64 or more ranks
    /// above all.
    fn hand_out(&mut self, chip: &mut dyn Chip) {
        let mut left = 0;
        for s in 0..16 {
            if !self.slots[s].active {
                continue;
            }
            left += 1;
            let ch = (self.slots[s].channel & 0x0F) as usize;
            let rank = match (self.protect[ch] as i8) < 0x40 {
                true => self.slots[s].rank as u32,
                false => 0xFFFF,
            };
            self.slots[s].priority = rank.saturating_sub(self.notes[ch] as u32) as u16;
        }
        while left > 0 {
            let (mut waiting, mut wants) = (0u32, None);
            let (mut lowest, mut gives) = (0xFFFFu32, None);
            for s in 0..16 {
                let slot = &self.slots[s];
                if !slot.active {
                    continue;
                }
                let p = slot.priority as u32;
                if slot.voice == NONE {
                    if p >= waiting {
                        (waiting, wants) = (p, Some(s));
                    }
                } else if p <= lowest {
                    (lowest, gives) = (p, Some(s));
                }
            }
            if waiting < lowest || waiting == 0 {
                return;
            }
            // Both are there: a slot waits (its priority is not 0) and, the
            // voices all being taken, one sounds.
            let (Some(wants), Some(gives)) = (wants, gives) else {
                return;
            };
            let voice = self.slots[gives].voice;
            self.release(gives, chip);
            self.take_voice(wants, voice, chip);
            left -= 1;
        }
    }

    /// 0x11A59: a slot's voice let go: its key lifted and the voice free.
    fn release(&mut self, s: usize, chip: &mut dyn Chip) {
        if self.slots[s].voice == NONE {
            return;
        }
        self.slots[s].key &= 0xDF;
        self.slots[s].update |= update::PITCH;
        self.update_voice(s, chip);
        let ch = self.slots[s].channel as usize;
        self.notes[ch] = self.notes[ch].wrapping_sub(1);
        self.voices[self.slots[s].voice as usize] = NONE;
        self.slots[s].voice = NONE;
        self.slots[s].active = false;
    }

    /// 0x121B0: a note of a channel let go, or kept until the sustain is
    /// lifted.
    fn note_off(&mut self, channel: u8, note: u8, chip: &mut dyn Chip) {
        for s in 0..16 {
            let slot = &mut self.slots[s];
            if !slot.active || slot.asked != note || slot.channel != channel {
                continue;
            }
            if self.sustain[channel as usize] as i8 >= 0x40 {
                slot.held = true;
            } else {
                self.release(s, chip);
                self.slots[s].active = false;
            }
        }
    }

    /// 0x1222D: a note started in a free slot, with its channel's timbre
    /// (on channel 9, the rhythm one, the timbre of bank 127 whose patch is
    /// the note). No timbre or no free slot: no note.
    fn note_on(&mut self, channel: u8, note: u8, velocity: u8, chip: &mut dyn Chip) {
        let mut at = self.timbre[channel as usize];
        if channel == 9 {
            at = self.rhythm[note as usize & 0x7F];
            if at == NONE {
                at = self.find(0x7F, note);
                self.rhythm[note as usize & 0x7F] = at;
            }
        }
        if at == NONE {
            return;
        }
        let timbre = self.cache[at as usize].timbre;
        let Some(s) = self.slots.iter().position(|s| !s.active) else {
            return;
        };
        let (played, transpose) = match channel == 9 {
            true => (timbre.transpose, 0),
            false => (note, timbre.transpose),
        };
        // 0x1209B: the slot set up from the timbre.
        self.slots[s] = Slot {
            active: true,
            voice: NONE,
            channel,
            note: played,
            asked: note,
            transpose,
            velocity: VELOCITY[(velocity >> 3) as usize & 0x0F],
            held: false,
            update: update::ALL,
            b0: self.slots[s].b0,
            key: 0x20,
            rank: 0x7FFF,
            priority: self.slots[s].priority,
            timbre: Some(timbre),
        };
        self.give_voice(s, chip);
    }

    /// 0x12338: the notes of a channel that the sustain kept, let go. (It
    /// asks for each by the note played, which on the rhythm channel is not
    /// the note asked for: such a note stays.)
    fn lift_sustain(&mut self, channel: u8, chip: &mut dyn Chip) {
        for s in 0..16 {
            let slot = self.slots[s];
            if slot.active && slot.channel == channel && slot.held {
                self.note_off(channel, slot.note, chip);
            }
        }
    }

    /// Every slot of a channel written again where `what` says.
    fn refresh(&mut self, channel: u8, what: u8, chip: &mut dyn Chip) {
        for s in 0..16 {
            if self.slots[s].active && self.slots[s].channel == channel {
                self.slots[s].update |= what;
                self.update_voice(s, chip);
            }
        }
    }

    /// 0x12378: a MIDI message. Notes start on channels 1 to 9 only.
    pub fn send(&mut self, status: u8, first: u8, second: u8, chip: &mut dyn Chip) {
        let channel = status & 0x0F;
        let ch = channel as usize;
        match status & 0xF0 {
            0x90 if (1..=9).contains(&channel) && second != 0 => {
                self.note_on(channel, first, second, chip)
            }
            0x90 if !(1..=9).contains(&channel) => {}
            0x80 | 0x90 => self.note_off(channel, first, chip),
            0xE0 => {
                self.bend[ch] = (first, second);
                self.refresh(channel, update::PITCH, chip);
            }
            0xC0 => {
                self.patch[ch] = first;
                self.timbre[ch] = self.find(self.bank[ch], first);
            }
            0xB0 => self.control(channel, first, second, chip),
            _ => {}
        }
    }

    /// The controllers the synthesizer knows (0x123FC).
    fn control(&mut self, channel: u8, controller: u8, value: u8, chip: &mut dyn Chip) {
        let ch = channel as usize;
        match controller {
            0x72 => self.bank[ch] = value,
            0x70 => self.protect[ch] = value,
            0x71 => {
                if let Some(c) = self.cache.get_mut(self.timbre[ch] as usize) {
                    c.protected = value as i8 >= 0x40;
                }
            }
            1 => {
                self.modulation[ch] = value;
                self.refresh(channel, update::FLAGS, chip);
            }
            7 => {
                self.volume[ch] = value;
                self.refresh(channel, update::LEVEL, chip);
            }
            0x0B => {
                self.expression[ch] = value;
                self.refresh(channel, update::LEVEL, chip);
            }
            0x0A => {
                self.pan[ch] = value;
                self.refresh(channel, update::LEVEL, chip);
            }
            0x40 => {
                self.sustain[ch] = value;
                if (value as i8) < 0x40 {
                    self.lift_sustain(channel, chip);
                }
            }
            // All the controllers back to where they start.
            0x79 => {
                self.sustain[ch] = 0;
                self.lift_sustain(channel, chip);
                self.modulation[ch] = 0;
                self.expression[ch] = 0x7F;
                self.bend[ch] = (0, 0x40);
                self.refresh(channel, update::FLAGS | update::LEVEL | update::PITCH, chip);
            }
            // All notes off (each asked for by the note played, as above).
            0x7B => {
                for s in 0..16 {
                    let slot = self.slots[s];
                    if slot.active && slot.channel == channel {
                        self.note_off(channel, slot.note, chip);
                    }
                }
            }
            _ => {}
        }
    }

    /// The pan of a channel (kept by the driver, with no register to go to
    /// on this card).
    pub fn pan(&self, channel: usize) -> u8 {
        self.pan[channel]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timbre whose operators are not added (the carrier alone is
    /// scaled), and one whose are.
    const PLAIN: [u8; 14] = [
        14, 0, 0, 0x21, 0x4A, 0xF2, 0x35, 0x01, 0x06, 0x32, 0x09, 0xF4, 0x47, 0x02,
    ];
    const ADDED: [u8; 14] = [
        14, 0, 0xF4, 0x01, 0x10, 0xA1, 0xB2, 0x00, 0x09, 0x02, 0x00, 0xC3, 0xD4, 0x03,
    ];

    /// Channels 1 and 2 at full volume and expression, their wheels at
    /// rest, playing patch 5 (PLAIN) and patch 6 (ADDED) of bank 0.
    fn ready() -> AdLib {
        let mut a = AdLib::new();
        let mut none = Vec::new();
        a.install(0, 5, Timbre::new(&PLAIN).unwrap()).unwrap();
        a.install(0, 6, Timbre::new(&ADDED).unwrap()).unwrap();
        for (ch, patch) in [(1, 5), (2, 6)] {
            a.send(0xB0 | ch, 7, 0x7F, &mut none);
            a.send(0xB0 | ch, 0x0B, 0x7F, &mut none);
            a.send(0xE0 | ch, 0, 0x40, &mut none);
            a.send(0xC0 | ch, patch, 0, &mut none);
        }
        assert!(none.is_empty());
        a
    }

    #[test]
    fn a_note_writes_its_timbre_its_level_and_its_pitch() {
        let mut a = ready();
        let mut chip = Vec::new();
        a.send(0x91, 60, 0x7F, &mut chip);
        // Voice 0: operators 0 and 3. Volume, expression and velocity all
        // at their most: 127 * 127 / 128 is 126, made 127, twice; the
        // carrier's level 63 - 9 = 54 times 127 / 127 stays 54. Note 60 is
        // 12 down, 48: row 0 of the pitch table, 690, in octave 4 - 1.
        let expect = [
            (0x20, 0x21),
            (0x23, 0x32),
            (0x40, 0x4A),
            (0x43, 0x09),
            (0x60, 0xF2),
            (0x63, 0xF4),
            (0x80, 0x35),
            (0x83, 0x47),
            (0xE3, 0x02),
            (0xE0, 0x01),
            (0xC0, 0x06),
            (0xA0, 0xB2),
            (0xB0, 0x20 | 3 << 2 | 2),
        ];
        assert_eq!(chip, expect);
        // The volume halved: 64 * 127 / 128 is 63, made 64; by the
        // velocity the same again; 54 * 64 / 127 is 27: 63 - 27 = 36.
        chip.clear();
        a.send(0xB1, 7, 0x40, &mut chip);
        assert_eq!(chip, [(0x40, 0x4A), (0x43, 0x24)]);
        // The wheel as far up as it goes: 0x1FFF / 32 is 255, times 12 is
        // 0x0BF4; with the note 0x3BF4, and 8, over 16: 0x3BF — semitone 59,
        // the last sixteenth of row 11: 65199, whose top bit is the octave
        // above (4), and whose low ten bits are 0x2AF.
        chip.clear();
        a.send(0xE1, 0x7F, 0x7F, &mut chip);
        assert_eq!(chip, [(0xA0, 0xAF), (0xB0, 0x20 | 4 << 2 | 2)]);
        // Let go: the same without the key.
        chip.clear();
        a.send(0x81, 60, 0, &mut chip);
        assert_eq!(chip, [(0xB0, 4 << 2 | 2)]);
        // Notes start on channels 1 to 9 only.
        chip.clear();
        a.send(0x90, 60, 0x7F, &mut chip);
        a.send(0x9A, 60, 0x7F, &mut chip);
        assert!(chip.is_empty());
    }

    #[test]
    fn added_operators_are_both_scaled_and_the_timbre_transposes() {
        let mut a = ready();
        let mut chip = Vec::new();
        // Velocity 0x40: the table's 9th, 0x6A. 127 * 0x6A / 128 is 105,
        // made 106. The modulator's level 63 - 16 = 47 times 106 / 127 is
        // 39: 63 - 39 = 24; the carrier's 63 * 106 / 127 is 52: 11.
        // The modulation wheel at 64 sets the vibrato bit.
        a.send(0xB2, 1, 0x40, &mut chip);
        a.send(0x92, 62, 0x40, &mut chip);
        // The timbre moves the note 12 down: 62 - 12 - 12 = 38, semitone 2
        // of octave 3 - 1: the pitch table's row 2 starts with 774 = 0x306.
        let expect = [
            (0x20, 0x41),
            (0x23, 0x42),
            (0x40, 24),
            (0x43, 11),
            (0x60, 0xA1),
            (0x63, 0xC3),
            (0x80, 0xB2),
            (0x83, 0xD4),
            (0xE3, 0x03),
            (0xE0, 0x00),
            (0xC0, 0x09),
            (0xA0, 0x06),
            (0xB0, 0x20 | 2 << 2 | 3),
        ];
        assert_eq!(chip, expect);
        // A note with a velocity of 0 is the note let go.
        chip.clear();
        a.send(0x92, 62, 0, &mut chip);
        assert_eq!(chip, [(0xB0, 2 << 2 | 3)]);
    }

    #[test]
    fn the_rhythm_channel_plays_bank_127_by_note() {
        let mut a = ready();
        let mut chip = Vec::new();
        a.send(0xB9, 7, 0x7F, &mut chip);
        a.send(0xB9, 0x0B, 0x7F, &mut chip);
        a.send(0xE9, 0, 0x40, &mut chip);
        // No timbre for the note yet: nothing.
        a.send(0x99, 38, 0x7F, &mut chip);
        assert!(chip.is_empty());
        // It is looked for once: a timbre that comes later is not found
        // for this note until a channel takes it as its program.
        let mut drum = PLAIN;
        drum[2] = 60;
        a.install(127, 39, Timbre::new(&drum).unwrap()).unwrap();
        a.send(0x99, 39, 0x7F, &mut chip);
        // The note played is the timbre's, 60, whatever was asked for.
        assert_eq!(chip.len(), 13);
        assert_eq!(chip[11..], [(0xA0, 0xB2), (0xB0, 0x2E)]);
        chip.clear();
        a.send(0x89, 39, 0, &mut chip);
        assert_eq!(chip, [(0xB0, 0x0E)]);
    }

    #[test]
    fn a_tenth_note_takes_the_voice_of_the_channel_with_most() {
        let mut a = ready();
        let mut chip = Vec::new();
        // Nine notes of channel 1 take the voices 0 to 8 in turn.
        for n in 0..9 {
            a.send(0x91, 48 + n, 0x7F, &mut chip);
        }
        let keys: Vec<u8> = chip
            .iter()
            .filter(|w| w.0 >= 0xB0 && w.0 <= 0xB8)
            .map(|w| w.0)
            .collect();
        assert_eq!(keys, [0xB0, 0xB1, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8]);
        // A note of channel 2, which has no voice, ranks above channel 1's
        // (9 voices): the last of those of the lowest rank gives its voice
        // up — its key lifted — and the new note is written to it.
        chip.clear();
        a.send(0x92, 62, 0x7F, &mut chip);
        assert_eq!(chip.len(), 14);
        // Note 56, 12 down, is 44: semitone 8 of octave 3 - 1. Row 8 of the
        // pitch table starts with 65059 = 0xFE23: its top bit is the octave
        // above, its low ten bits 0x223.
        assert_eq!(chip[0], (0xB8, 3 << 2 | 2));
        assert_eq!(chip[1], (0x32, 0x01));
        assert_eq!(chip[13].0, 0xB8);
        // Another of channel 1 (8 voices now) against channel 2's one: it
        // ranks below every sounding note of channel 2 but level with its
        // own channel's, and takes the voice of the last of those.
        chip.clear();
        a.send(0x91, 70, 0x7F, &mut chip);
        assert_eq!((chip.len(), chip[0].0, chip[13].0), (14, 0xB7, 0xB7));
        // The note that lost its voice is gone: letting it go writes
        // nothing.
        chip.clear();
        a.send(0x81, 56, 0, &mut chip);
        assert!(chip.is_empty());
    }

    #[test]
    fn the_sustain_keeps_a_note_until_it_is_lifted() {
        let mut a = ready();
        let mut chip = Vec::new();
        a.send(0x91, 60, 0x7F, &mut chip);
        a.send(0xB1, 0x40, 0x7F, &mut chip);
        chip.clear();
        a.send(0x81, 60, 0, &mut chip);
        assert!(chip.is_empty());
        a.send(0xB1, 0x40, 0x3F, &mut chip);
        assert_eq!(chip, [(0xB0, 0x0E)]);
    }

    #[test]
    fn only_the_two_operator_timbres_are_taken() {
        assert!(matches!(Timbre::new(&[25; 25]), Err(Error::NotPorted(_))));
        assert!(matches!(
            Timbre::new(&PLAIN[..13]),
            Err(Error::NotPorted(_))
        ));
    }

    #[test]
    fn the_chip_is_reset_from_the_table() {
        let mut chip = Vec::new();
        AdLib::reset_chip(&mut chip);
        assert_eq!(chip.len(), 0xF5);
        assert_eq!(chip[..4], [(1, 0x20), (2, 0), (3, 0), (4, 0x60)]);
        assert!(chip.iter().all(|&(r, v)| match r {
            1 => v == 0x20,
            4 => v == 0x60,
            0x20..=0x35 => v == 1,
            0x40..=0x55 => v == 0x3F,
            0x60..=0x75 => v == 0xFF,
            0x80..=0x95 => v == 0x0F,
            0xBD => v == 0xC0,
            _ => v == 0,
        }));
    }
}
