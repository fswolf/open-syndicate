//! The calendar: the part of MAIN.EXE 0x18810 that the main loop runs once a
//! pass, after the tick. It is not mission code, but it draws from the
//! mission's random numbers, so a mission cannot be followed past midnight
//! without it.
//!
//! The local player's record holds a count (+4) that goes up by one a pass.
//! When it has reached the day's length less one — the main loop of a
//! mission passes 0x3F0 for the length, the menus 0xFC0 — a day goes by
//! instead: the date moves on and the world map has its day (0x18BD0,
//! 0x18CF0, a random change of each territory's population, 0x18D80).
//!
//! The world map's state is made when a new game begins (0x23880, with
//! random owners and populations) and the count runs in the menus too, so
//! all of this is an input here: `World::calendar` is `None` until it is
//! given, and then the engine's random numbers leave the original's at the
//! first midnight.
//!
//! Every new hour research is worked on (`research`). The keys the routine
//! reads and its wait for the timer are in `pace`. Not ported: the branch
//! for a network game (the byte at 0x60B45, which only the network menu
//! sets, 0x297D0).

use crate::research::Research;
use crate::rng::Rng;

/// The day's length the main loop of a mission passes (0x101E7).
pub const MISSION_DAY: u32 = 0x3F0;

/// One of the 50 records of 10 bytes at 0x5539C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Territory {
    /// +0: 0..=255, pushed up by a tax above 30 and by neighbours that are
    /// not the player's; at 160 or more in the territory the player is in,
    /// no tax comes in at all.
    pub mood: i16,
    /// +2: the player that owns it.
    pub owner: u8,
    /// +3: the tax rate in force; +4: the one set for the next day.
    pub tax: i8,
    pub next_tax: i8,
    /// +5: not read here.
    pub spare: u8,
    /// +6: population.
    pub people: u32,
}

impl Territory {
    /// What a rate of tax brings a day: 1.4 x the rate for every million
    /// people (0x18D32; the world map tells tomorrow's so, 0x28E90).
    pub fn tax_at(&self, rate: i8) -> u32 {
        let millions = self.people / 1_000_000;
        millions.wrapping_mul(14).wrapping_mul(rate as i32 as u32) / 10
    }

    pub fn from_bytes(r: &[u8]) -> Self {
        Territory {
            mood: i16::from_le_bytes([r[0], r[1]]),
            owner: r[2],
            tax: r[3] as i8,
            next_tax: r[4] as i8,
            spare: r[5],
            people: u32::from_le_bytes([r[6], r[7], r[8], r[9]]),
        }
    }

    /// As the original's ten bytes.
    pub fn to_bytes(&self) -> [u8; 10] {
        let (m, p) = (self.mood.to_le_bytes(), self.people.to_le_bytes());
        let (tax, next) = (self.tax as u8, self.next_tax as u8);
        [
            m[0], m[1], self.owner, tax, next, self.spare, p[0], p[1], p[2], p[3],
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    pub territories: [Territory; 50],
    /// The ten bytes after the table (0x55590), which the original reads as
    /// a fifty-first territory where a neighbour list says 50: the byte
    /// read as its owner is how many are in the team. (The last six are
    /// research's and kept there.)
    pub after: Territory,
    /// The local player (0x60B16) and, from its record at 0x5E49C + 1047 ×
    /// player: money (+0), the count of passes this day (+4), day 1..=365
    /// (+8) and year (+0xA).
    pub local: u8,
    pub money: u32,
    pub count: u32,
    pub day: u16,
    pub year: u16,
    /// 0x60B36: the territory the player is in.
    pub here: u8,
    /// 0x60B52: the count goes up by a ninety-sixth of the day a pass (a
    /// cheat sets it).
    pub fast: bool,
    /// 0x60B06: passes counted, all told.
    pub passes: u32,
    /// 0x5E13C: per player, the territory it struck out from when it took
    /// one this day; 0xFF if it took none.
    pub taken: [u8; 8],
    /// What is researched, which the hours of the day move on.
    pub research: Research,
}

/// World-file layout (`re/dosmem.py`, command `world`): 510 bytes from
/// 0x5539C, 12 bytes of the local player's record, then 0x60B36, 0x60B52,
/// the local player's number and the dword at 0x60B06.
pub const WORLD_FILE_LEN: usize = 510 + 12 + 3 + 4;

impl Calendar {
    pub fn from_world_file(b: &[u8]) -> Option<Self> {
        if b.len() != WORLD_FILE_LEN {
            return None;
        }
        let mut territories = [Territory::default(); 50];
        for (n, t) in territories.iter_mut().enumerate() {
            *t = Territory::from_bytes(&b[10 * n..10 * n + 10]);
        }
        let dword = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        Some(Calendar {
            territories,
            after: Territory::from_bytes(&b[500..510]),
            money: dword(510),
            count: dword(514),
            day: word(518),
            year: word(520),
            here: b[522],
            fast: b[523] != 0,
            local: b[524],
            passes: dword(525),
            taken: [0; 8],
            research: Research::from_head(&b[504..510]),
        })
    }

    /// The same layout back, for comparing with a later copy.
    pub fn to_world_file(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(WORLD_FILE_LEN);
        for t in self.territories.iter().chain([&self.after]) {
            b.extend(t.to_bytes());
        }
        b.truncate(504);
        b.extend(self.research.head());
        b.extend(self.money.to_le_bytes());
        b.extend(self.count.to_le_bytes());
        b.extend(self.day.to_le_bytes());
        b.extend(self.year.to_le_bytes());
        b.extend([self.here, self.fast as u8, self.local]);
        b.extend(self.passes.to_le_bytes());
        b
    }

    /// Record n as the original reads it: the table, or what follows it.
    fn record(&self, n: usize) -> Option<&Territory> {
        match n {
            0..=49 => Some(&self.territories[n]),
            50 => Some(&self.after),
            _ => None,
        }
    }

    /// One pass of a loop that passes `length` for the day. True when a day
    /// went by.
    pub fn pass(&mut self, rng: &mut Rng, length: u32) -> bool {
        // 0x1890A: the hour, a 24th of the length, before the count.
        let hour = (self.count / (length / 0x18)) as u8;
        self.research.at_hour(hour, &mut self.money);
        if length.wrapping_sub(1) > self.count {
            let by = if self.fast { length / 0x60 } else { 1 };
            self.count = self.count.wrapping_add(by);
            self.passes = self.passes.wrapping_add(by);
            return false;
        }
        self.next_day(length);
        for n in 0..50 {
            self.move_mood(n);
            self.money = self.money.wrapping_add(self.collect(n));
            let change = 500u32.wrapping_sub(rng.below(1000) as u32);
            let t = &mut self.territories[n];
            t.people = t.people.wrapping_add(change);
        }
        self.takeovers(rng);
        true
    }

    fn next_day(&mut self, length: u32) {
        self.count -= length.wrapping_sub(1);
        self.day = self.day.wrapping_add(1);
        if self.day > 365 {
            self.day = 1;
            self.year = self.year.wrapping_add(1);
        }
    }

    /// A pass in a network game (AR 0x18977): the date goes on and research
    /// with it, and nothing on the map.
    pub fn pass_network(&mut self, length: u32) -> bool {
        let hour = (self.count / (length / 0x18)) as u8;
        self.research.at_hour(hour, &mut self.money);
        if length.wrapping_sub(1) > self.count {
            self.count = self.count.wrapping_add(1);
            self.passes = self.passes.wrapping_add(1);
            return false;
        }
        self.next_day(length);
        true
    }

    /// 0x18BD0: a territory of the local player gains 2 for every neighbour
    /// that is not; every territory moves by half its tax over 30, then 2
    /// toward 30, and is kept within 0..=255. (The neighbour numbers are
    /// used as they stand here, and less one in 0x18D80.)
    pub(crate) fn move_mood(&mut self, n: usize) {
        if self.territories[n].owner == self.local {
            for a in NEIGHBOURS[n] {
                let foreign =
                    a != 0 && self.record(a as usize).map(|t| t.owner) != Some(self.local);
                if foreign {
                    let t = &mut self.territories[n];
                    t.mood = t.mood.wrapping_add(2);
                }
            }
        }
        let t = &mut self.territories[n];
        let mut mood = (t.mood as i32 + (t.tax as i32 - 30) / 2) as i16;
        if mood > 30 {
            mood = mood.wrapping_sub(2);
        } else if mood < 30 {
            mood = mood.wrapping_add(2);
        }
        t.mood = mood.clamp(0, 255);
    }

    /// 0x18CF0: the day's tax from a territory of the local player — 1.4 ×
    /// the tax rate for every million people — unless the territory the
    /// player is in has reached 160. The rate set for the next day then
    /// comes into force.
    pub(crate) fn collect(&mut self, n: usize) -> u32 {
        // (A territory number past 50 would read other memory in the
        // original; here it counts as not calm.)
        let calm = self
            .record(self.here as usize)
            .is_some_and(|t| t.mood < 0xA0);
        let t = &mut self.territories[n];
        if t.owner != self.local || !calm {
            return 0;
        }
        let tax = t.tax_at(t.tax);
        t.tax = t.next_tax;
        tax
    }

    /// 0x18D80: each player but the local one, in turn, picks one of its
    /// territories at random (never the last of them), and goes through its
    /// neighbours to the first that is not its own: the local player's is
    /// left alone; another's is taken one time in two. A player that owns
    /// all fifty ends the routine.
    pub(crate) fn takeovers(&mut self, rng: &mut Rng) {
        for p in 0..8u8 {
            self.taken[p as usize] = 0xFF;
            if p == self.local {
                continue;
            }
            let owned = self.territories.iter().filter(|t| t.owner == p).count() as u16;
            match owned {
                50 => return,
                0 => continue,
                _ => {}
            }
            let pick = if owned == 1 {
                1
            } else {
                rng.below(owned - 1) + 1
            };
            // 0x18EF0: the pick-th territory of this player.
            let from = self
                .territories
                .iter()
                .enumerate()
                .filter(|(_, t)| t.owner == p)
                .nth(pick as usize - 1)
                .map(|(n, _)| n)
                .expect("pick is within the number owned");
            for a in NEIGHBOURS[from] {
                if a == 0 {
                    continue;
                }
                let to = a as usize - 1;
                let owner = self.territories[to].owner;
                if owner == p {
                    continue;
                }
                if owner != self.local && rng.below(100) < 50 {
                    self.territories[to].owner = p;
                    self.taken[p as usize] = from as u8;
                }
                break;
            }
        }
    }
}

/// 0x5B069, the first eight bytes of each territory's 19: its neighbours,
/// numbered from 1; 0 is none.
#[rustfmt::skip]
pub const NEIGHBOURS: [[u8; 8]; 50] = [
    [2, 9, 0, 0, 0, 0, 0, 0],
    [9, 3, 0, 0, 0, 0, 0, 0],
    [4, 16, 0, 0, 0, 0, 0, 0],
    [28, 0, 0, 0, 0, 0, 0, 0],
    [11, 0, 0, 0, 0, 0, 0, 0],
    [7, 14, 13, 0, 0, 0, 0, 0],
    [8, 14, 0, 0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 0],
    [2, 19, 18, 17, 0, 0, 0, 0],
    [5, 0, 0, 0, 0, 0, 0, 0],
    [12, 0, 0, 0, 0, 0, 0, 0],
    [6, 0, 0, 0, 0, 0, 0, 0],
    [25, 24, 0, 0, 0, 0, 0, 0],
    [8, 15, 0, 0, 0, 0, 0, 0],
    [17, 0, 0, 0, 0, 0, 0, 0],
    [20, 0, 0, 0, 0, 0, 0, 0],
    [18, 26, 0, 0, 0, 0, 0, 0],
    [26, 27, 0, 0, 0, 0, 0, 0],
    [20, 27, 0, 0, 0, 0, 0, 0],
    [19, 27, 28, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [21, 29, 30, 0, 0, 0, 0, 0],
    [22, 31, 0, 0, 0, 0, 0, 0],
    [32, 23, 31, 0, 0, 0, 0, 0],
    [32, 33, 0, 0, 0, 0, 0, 0],
    [27, 34, 0, 0, 0, 0, 0, 0],
    [34, 35, 26, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [22, 36, 37, 31, 0, 0, 0, 0],
    [30, 38, 0, 0, 0, 0, 0, 0],
    [25, 33, 0, 0, 0, 0, 0, 0],
    [50, 0, 0, 0, 0, 0, 0, 0],
    [27, 35, 0, 0, 0, 0, 0, 0],
    [39, 40, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [38, 42, 0, 0, 0, 0, 0, 0],
    [37, 43, 0, 0, 0, 0, 0, 0],
    [47, 48, 0, 0, 0, 0, 0, 0],
    [41, 47, 0, 0, 0, 0, 0, 0],
    [28, 49, 0, 0, 0, 0, 0, 0],
    [28, 43, 0, 0, 0, 0, 0, 0],
    [42, 0, 0, 0, 0, 0, 0, 0],
    [45, 46, 0, 0, 0, 0, 0, 0],
    [44, 46, 0, 0, 0, 0, 0, 0],
    [44, 45, 35, 0, 0, 0, 0, 0],
    [49, 0, 0, 0, 0, 0, 0, 0],
    [49, 0, 0, 0, 0, 0, 0, 0],
    [47, 48, 0, 0, 0, 0, 0, 0],
    [44, 45, 0, 0, 0, 0, 0, 0],
];
