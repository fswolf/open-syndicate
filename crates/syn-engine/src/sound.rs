//! Sound: which sample a pass asks for and which one is played, and which
//! of the mission's tunes — MAIN.EXE 0x387E0, 0x10360, 0x388F0, 0x10010 and
//! 0x3B8A0. The engine makes no noise: whoever runs it plays what
//! `World::sound_pass` hands back and the tune in `Sounds::tune`, and says
//! how the playing stands.
//!
//! * A sample is asked for by number (0x387E0), with a loudness that is
//!   always 0x7F: a mark and the loudness, two bytes a sample at 0x61BEC. A
//!   sample of rank 0 (the table's byte +0x1E) is not marked at all.
//!   0x10360 asks only for a thing that is on or near the screen, or is the
//!   local player's: one of its eight people records, an effect one of them
//!   made, a weapon one of them holds.
//! * Who asks. In the tick: a weapon fired (by type: 2, 0x16, 1, 0x0B, 0x0D,
//!   4, 5, 0x0C for types 2 to 9), a blast begun (9), the police warning
//!   (0x1C), someone won over (0x0E), the mission lost (0x18) or done
//!   (0x17). Before it: every round of the orders that blow an agent up
//!   (0x16). In the drawing: the frame of every thing listed for the screen
//!   and of every button drawn on the panel, if its byte +4 is a sample's
//!   number (`Draw::Sound`, `World::hear`), and the scanner's ring starting
//!   again (0x11).
//! * One sample plays at a time. Once a pass, from the fourth on, 0x388F0
//!   goes through the marks: each is taken off, and its sample is chosen
//!   if its rank is above the rank now playing — or equal to it, and either
//!   the table's byte +0x1F is 0 or it was asked for louder than what
//!   plays. The last one chosen is started, cutting off what played. The
//!   rank playing goes back to 0 when the sample has played out.
//! * The tunes are the five pieces of SYNGAME.XMI. 0x10010, once a pass:
//!   3 once the mission is lost and 4 once it is done, each until it has
//!   played out; else 1 while another player's agent that leads itself is
//!   within 0x1000 of the selected agent, and 0 otherwise.
//!
//! Elsewhere: the pause key's stopping and starting of both (0x38890,
//! 0x388C0, 0x3B990, 0x3B9D0: `syn-mission`), the screens' samples (SOUND-1:
//! `syn-menu` asks for them), the playing of the tunes (`syn-music`).

use crate::{
    ending::bit,
    math::dist,
    panel::Draw,
    thing::{flag, Body},
    world::person_ptr,
    World,
};
use syn_formats::anim::AnimSet;

/// The numbers of the samples the game asks for by name.
pub mod sample {
    pub const BLAST: u8 = 9;
    pub const WON_OVER: u8 = 0x0E;
    pub const RING: u8 = 0x11;
    pub const BLOWN_UP: u8 = 0x16;
    pub const DONE: u8 = 0x17;
    pub const FAILED: u8 = 0x18;
    pub const WARNING: u8 = 0x1C;
    /// By weapon type, when it fires (the weapons loop, 0x3A970).
    pub const FIRED: [u8; 10] = [0, 0, 2, 0x16, 1, 0x0B, 0x0D, 4, 5, 0x0C];
}

/// How loud everything is asked for.
pub const LOUD: u8 = 0x7F;

/// The first pass of a mission in which the samples are dealt with
/// (0x388F0): the main loop's count is 0 in the first pass and goes up by
/// one a pass as far as 3; the routine is called when it is above 2
/// (0x1024E). So what the first three passes ask for waits for the fourth.
pub const FIRST_PASS: u64 = 4;

/// How the playing of the sample last started stands (what the sound
/// driver answers 0x388F0; only "played out" is acted on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Playback {
    /// Nothing started yet, or still playing.
    #[default]
    Going,
    /// The sample has played to its end.
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sounds {
    /// The samples' ranks and second bytes (the table's +0x1E and +0x1F);
    /// all 0 until `World::load_sounds`.
    pub rank: [u8; 256],
    pub flag: [u8; 256],
    /// 0x61BEC: a mark and a loudness for every sample.
    pub asked: [(u8, u8); 256],
    /// 0x5BBE8, 0x5BBE9: the rank and the loudness of what plays.
    pub playing: (u8, u8),
    /// 0x60B4A, 0x60B49: is there anything to play samples, and tunes, on?
    pub device: bool,
    pub music_device: bool,
    /// 0x5537F, 0x60B4D, 0x60B4B: the three things a key turns on and off —
    /// samples, tunes, the scanner's sound. All on when a mission starts.
    pub on: bool,
    pub music_on: bool,
    pub ring: bool,
    /// The sample playing is to stop here and now (`cut_off`); whoever plays
    /// it takes this back.
    pub cut: bool,
    /// 0x5BBEC: the tune playing, -1 for none.
    pub tune: i8,
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds {
            rank: [0; 256],
            flag: [0; 256],
            asked: [(0, 0); 256],
            playing: (0, 0),
            device: false,
            music_device: false,
            on: true,
            music_on: true,
            ring: true,
            cut: false,
            tune: -1,
        }
    }
}

impl Sounds {
    /// AR 0x39F40: whatever sample plays stopped.
    pub(crate) fn cut_off(&mut self) {
        self.playing = (0, 0);
        self.cut = true;
    }
}

impl World {
    /// The mission's table of samples (SOUND-0.TAB) taken in: with it
    /// samples can be asked for, and there is something to play them on.
    pub fn load_sounds(&mut self, bank: &syn_formats::sound::SampleBank) {
        for (n, e) in bank.entries.iter().enumerate().take(256).skip(1) {
            (self.sounds.rank[n], self.sounds.flag[n]) = (e.rank, e.flag);
        }
        self.sounds.device = true;
    }

    /// 0x387E0: a sample asked for.
    pub fn ask(&mut self, sample: u8, loud: u8) {
        let s = &mut self.sounds;
        if s.rank[sample as usize] == 0 {
            return;
        }
        let asked = &mut s.asked[sample as usize];
        if asked.0 == 0 || loud > asked.1 {
            *asked = (1, loud);
        }
    }

    /// 0x10360: a sample asked for where a thing is — if that is on the
    /// screen or near it, or the thing is the local player's.
    pub(crate) fn ask_at(&mut self, sample: u8, i: usize) {
        let t = &self.things[i];
        // A pointer's people record over 8 is its player, as the original
        // reckons it (a pointer at no people record gives no player here).
        let local = self.ending.local as i32;
        let of_local = |ptr: u16| ptr != 0 && (ptr as i32 - 2) / 92 / 8 == local;
        let own = match &t.body {
            _ if t.freed => false,
            Body::Ped(_) => (t.ptr as i32 - 2) / 92 / 8 == local,
            Body::Effect(e) => of_local(e.owner),
            Body::Weapon(w) => of_local(w.holder),
            Body::Car(_) | Body::Static(_) => false,
        };
        // The place on the screen: words, counted from the view.
        let dx = t.x.wrapping_sub(self.view.0.wrapping_shl(7)) as i32;
        let dy = t.y.wrapping_sub(self.view.1.wrapping_shl(7)) as i32;
        let across = ((dx - dy) >> 3) as i16;
        let down = ((((dx + dy) / 2 - t.z as i32) >> 3) + 0x10) as i16;
        let near = (-0x200..0x400).contains(&across) && (-0x190..0x320).contains(&down);
        if near || own {
            self.ask(sample, LOUD);
        }
    }

    /// The samples a pass's drawing asks for: the buttons drawn on the
    /// panel (0x1E050: the first frame's byte +4) and what the drawing of
    /// things and the scanner noted (`Draw::Sound`).
    pub fn hear(&mut self, pieces: &[Draw], anims: &AnimSet) {
        for d in pieces {
            let sample = match *d {
                Draw::Sound { sample } => sample,
                Draw::Picture { anim, .. } => anims
                    .anims
                    .get(anim as usize)
                    .and_then(|&f| anims.frames.get(f as usize))
                    .map_or(0, |f| f.flags as u8),
                _ => 0,
            };
            if sample != 0 {
                self.ask(sample, LOUD);
            }
        }
    }

    /// 0x388F0, once a pass from the fourth (`FIRST_PASS`): the sample to
    /// start now, if
    /// any. `status` is how the one started last stands.
    pub fn sound_pass(&mut self, status: Playback) -> Option<u8> {
        let s = &mut self.sounds;
        if !s.device || !s.on {
            return None;
        }
        if status == Playback::Done {
            s.playing.0 = 0;
        }
        let mut chosen = None;
        for n in 1..256 {
            if s.asked[n].0 == 0 {
                continue;
            }
            s.asked[n].0 -= 1;
            let rank = s.rank[n];
            let take = rank > s.playing.0
                || (rank == s.playing.0 && (s.flag[n] == 0 || s.asked[n].1 > s.playing.1));
            if take {
                s.playing = (rank, s.asked[n].1);
                chosen = Some(n as u8);
            }
        }
        if let Some(n) = chosen {
            s.asked[n as usize].0 = 0;
        }
        chosen
    }

    /// 0x3B8A0: a tune called for; it is changed to unless it plays already.
    /// With nothing to play tunes on, or the music turned off, the tune
    /// that plays is stopped instead and none is noted.
    fn tune(&mut self, n: i8) {
        let s = &mut self.sounds;
        s.tune = match s.music_device && s.music_on {
            true => n,
            false => -1,
        };
    }

    /// 0x3B940, when the mission's loop is left: no tune.
    pub fn music_stop(&mut self) {
        let s = &mut self.sounds;
        if s.music_device && s.music_on {
            s.tune = -1;
        }
    }

    /// 0x10010, once a pass after the samples: the tune. `playing` says
    /// whether the tune in `Sounds::tune` — as this call leaves it — is
    /// still being played (0x3BA10; with no tune at all, -1, the original
    /// asks about the handle before its table's first — see
    /// `syn_music::Music::playing`).
    pub fn music(&mut self, playing: impl FnOnce(i8) -> bool) {
        let e = self.ending;
        for (decided, tune) in [(bit::FAILED, 3), (bit::DONE, 4)] {
            if e.flags & decided != 0 && e.tune_due {
                self.tune(tune);
                if !playing(self.sounds.tune) {
                    self.ending.tune_due = false;
                }
                return;
            }
        }
        // Is another player's agent near the selected one?
        let me = self.players[e.local];
        let agent = self.index_of(person_ptr(me.first as i32 + me.selected as i32));
        let up = |w: &World, i: usize| w.in_team(i) && w.things[i].flags & flag::DOWN == 0;
        let mut danger = false;
        if let Some(a) = agent.filter(|&a| up(self, a)) {
            let (ax, ay) = (self.things[a].x, self.things[a].y);
            for player in (0..8).filter(|&p| p != e.local) {
                let first = self.players[player].first as i32;
                let near = (0..8).any(|k| {
                    self.index_of(person_ptr(first + k)).is_some_and(|i| {
                        let t = &self.things[i];
                        up(self, i)
                            && t.ped().is_some_and(|p| p.leader == 0)
                            && dist(ax.wrapping_sub(t.x), ay.wrapping_sub(t.y)) < 0x1000
                    })
                });
                if near {
                    self.tune(1);
                    danger = true;
                }
            }
        }
        if !danger {
            self.tune(0);
        }
    }
}
