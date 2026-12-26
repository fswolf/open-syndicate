//! How a mission ends: MAIN.EXE 0x105E0, called once a pass of the main loop
//! after the calendar (0x18810), with 0x104C0 (failed) and 0x10510 (done).
//!
//! The byte at 0x60AFC holds the outcome: bit 0 is set while the mission
//! runs (the main loop goes on while it is), bit 1 once every objective is
//! met, bit 2 once the mission is lost, bit 3 when the player left it. The
//! objectives are the eight records of 14 bytes at 0x9BE3A, inside the
//! mission buffer: a status (4 bytes, 1 = met), the kind, a pointer, x, y
//! and a word. The same records are read by the computer players' routine
//! (`script::aim`).
//!
//! The pause key and the wait for it are `syn-mission`'s. The keys that leave a
//! mission are `World::quit_key` and `World::continue_key`; the one that wins it,
//! for who goes by the name for it, is `Ending::win_key`.
//!
//! Time. A lost mission runs on for 0x240 counts of the clock at 0x60AD8,
//! which a timer steps 72 times a second (0x27AF0: through the sound
//! library, or without it from the timer chip set to 1193182 / 16384 =
//! 72.8 Hz). The same timer steps the frame limiter's count (0x60B50),
//! which 0x18810 waits on until it has reached the speed setting (0x55304:
//! 7) and then clears: a pass takes 7 counts on a machine fast enough —
//! 10.3 passes a second. The engine's clock moves by `pace` a pass. With
//! tunes to play (0x60B49) the original waits for the losing tune to end
//! instead of the 0x240 counts (`sound`: `World::music`).

use crate::{
    math::dist,
    thing::{flag, Body},
    world::person_ptr,
    World,
};

/// The bits of 0x60AFC.
pub mod bit {
    pub const RUNNING: u8 = 1;
    pub const DONE: u8 = 2;
    pub const FAILED: u8 = 4;
    pub const LEFT: u8 = 8;
}

/// Counts of the 72 Hz clock a lost mission runs on for.
pub const AFTERMATH: u32 = 0x240;
/// The clock's rate, a second.
pub const CLOCK_HZ: u32 = 72;
/// The speed setting a mission starts with (0x55304): counts a pass.
pub const PACE: u32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending {
    /// 0x60AFC; 1 at the start of every mission (0x237B0).
    pub flags: u8,
    /// 0x60AD8 as far as the mission needs it: only differences are used.
    pub clock: u32,
    /// 0x5C34C: the clock when the mission was decided.
    pub decided_at: u32,
    /// Counts of the clock a pass.
    pub pace: u32,
    /// 0x60B16: the local player.
    pub local: usize,
    /// 0x5C354: set when the mission is decided, cleared by 0x10010 once
    /// the tune for it has played out.
    pub tune_due: bool,
    /// 0x5E2B2 with 0x60B48: C held by who goes by the name for it, which
    /// wins the mission.
    pub win_key: bool,
}

impl Default for Ending {
    fn default() -> Self {
        Ending {
            flags: bit::RUNNING,
            clock: 0,
            decided_at: 0,
            pace: PACE,
            local: 0,
            tune_due: false,
            win_key: false,
        }
    }
}

impl Ending {
    pub fn running(&self) -> bool {
        self.flags & bit::RUNNING != 0
    }
}

/// An objective's fields (record `n` of `Brain::aims`).
fn kind_of(a: &[u8; 14]) -> u16 {
    u16::from_le_bytes([a[4], a[5]])
}
fn ptr_of(a: &[u8; 14]) -> u16 {
    u16::from_le_bytes([a[6], a[7]])
}
fn place_of(a: &[u8; 14]) -> (i16, i16) {
    (
        i16::from_le_bytes([a[8], a[9]]),
        i16::from_le_bytes([a[10], a[11]]),
    )
}
fn status_of(a: &[u8; 14]) -> u32 {
    u32::from_le_bytes([a[0], a[1], a[2], a[3]])
}

impl World {
    /// The eight objective records (0x9BE3A, 14 bytes each) as they stand.
    pub fn objectives(&self) -> &[[u8; 14]] {
        &self.brain.aims
    }

    /// 0x104C0: the mission is lost — unless it is already decided.
    pub(crate) fn mission_failed(&mut self) {
        if self.ending.flags & (bit::DONE | bit::FAILED) == 0 {
            self.words.fresh = 0x10;
            self.ending.flags |= bit::FAILED;
            self.ending.decided_at = self.ending.clock;
            self.ending.tune_due = true;
            self.ask(crate::sound::sample::FAILED, crate::sound::LOUD);
        }
    }

    /// 0x10510: the mission is done — unless it is already decided.
    pub(crate) fn mission_done(&mut self) {
        if self.ending.flags & (bit::DONE | bit::FAILED) == 0 {
            self.word_done();
            self.words.fresh = 0x10;
            self.ending.flags |= bit::DONE;
            self.ending.decided_at = self.ending.clock;
            self.ask(crate::sound::sample::DONE, crate::sound::LOUD);
            self.ending.tune_due = true;
        }
    }

    /// The key at 0x5E285: before the mission is decided it leaves it (bit 3
    /// set, bit 0 cleared); after, it ends the wait.
    pub fn quit_key(&mut self) {
        if self.ending.flags & (bit::DONE | bit::FAILED) == 0 {
            self.ending.flags |= bit::LEFT;
        }
        self.ending.flags &= !bit::RUNNING;
    }

    /// The key at 0x5E2BD: once the mission is decided it ends the wait.
    pub fn continue_key(&mut self) {
        if self.ending.flags & (bit::DONE | bit::FAILED) != 0 {
            self.ending.flags &= !bit::RUNNING;
        }
    }

    /// The local player's four agent records, as pointers: first and one
    /// past the last. The original compares addresses, so a pointer between
    /// two records counts as well.
    fn team_span(&self) -> std::ops::Range<u32> {
        let first = self.players[self.ending.local].first as i32;
        person_ptr(first) as u32..person_ptr(first) as u32 + 4 * 92
    }

    pub(crate) fn of_team(&self, ptr: u16) -> bool {
        self.team_span().contains(&(ptr as u32))
    }

    /// Is the record a pointer names down (flag 0x100)? The original reads
    /// the flag of whatever is there; a pointer at no record reads as not.
    fn down_at(&self, ptr: u16) -> bool {
        self.index_of(ptr)
            .is_some_and(|i| self.things[i].flags & flag::DOWN != 0)
    }

    fn spot_of(&self, ptr: u16) -> Option<(i16, i16)> {
        self.index_of(ptr)
            .map(|i| (self.things[i].x, self.things[i].y))
    }

    /// The thing a leader pointer stands for here: the leader, or the
    /// leader's own leader if it has one (+0x20, read once).
    fn top_leader(&self, leader: u16) -> u16 {
        match self.link(leader) {
            Some(above) if above != 0 => above,
            _ => leader,
        }
    }

    fn set_status(&mut self, n: usize, met: u32) {
        self.brain.aims[n][..4].copy_from_slice(&met.to_le_bytes());
    }

    /// 0x105E0, from 0x1067E on: is the mission decided?
    pub(crate) fn judge(&mut self) {
        if self.network.is_some() {
            return self.judge_network();
        }
        if self.ending.flags & (bit::DONE | bit::FAILED) != 0 {
            return self.wind_up();
        }
        // The team: of the local player's four records, those marked as in
        // the team (kind bit 10) against those that are down — whether or not
        // they are the same records. Equal counts lose the mission; so does a
        // team of none with nobody down.
        let team: Vec<usize> = self.team().collect();
        let placed = team.iter().filter(|&&i| self.in_team(i)).count();
        let down = team.iter().filter(|&&i| self.is_down(i)).count();
        if placed == down {
            return self.mission_failed();
        }
        // Set by the objectives that are looked at while not yet met; a
        // place to reach (kind 0x10) waits for it to be clear.
        let mut earlier = false;
        for n in 0..8 {
            let a = self.brain.aims[n];
            let (ptr, met) = (ptr_of(&a), status_of(&a) != 0);
            match kind_of(&a) {
                0 => self.set_status(n, 1),
                // Win someone over. The person is marked (kind bit 5) every
                // pass, and its death loses the mission.
                1 => {
                    self.set_status(n, 0);
                    let target = self.index_of(ptr);
                    if let Some(Body::Ped(p)) = target.map(|i| &mut self.things[i].body) {
                        p.kind |= 0x20;
                    }
                    if self.down_at(ptr) {
                        self.mission_failed();
                    }
                    let leader = self.link(ptr).unwrap_or(0);
                    if leader != 0 && self.of_team(self.top_leader(leader)) {
                        self.set_status(n, 1);
                    }
                }
                // Kill someone, destroy a vehicle.
                2 | 0x0E if !met => {
                    if self.down_at(ptr) {
                        self.set_status(n, 1);
                    }
                    earlier = true;
                }
                // Someone who must not die. Nothing here ever marks it met.
                3 if !met => {
                    if self.down_at(ptr) {
                        self.mission_failed();
                    }
                    earlier = true;
                }
                // Fetch a thing: held (+0x20) by one of the team or by
                // someone the team leads.
                5 => {
                    self.set_status(n, 0);
                    let holder = self.link(ptr).unwrap_or(0);
                    if holder != 0 {
                        let who = match self.link(holder) {
                            Some(leader) if leader != 0 => leader,
                            _ => holder,
                        };
                        if self.of_team(who) {
                            self.set_status(n, 1);
                        }
                    }
                }
                // No policeman left standing among the records from the
                // ninth on.
                0x0A if !met => {
                    let left = self.things[..self.people].iter().any(|t| {
                        !t.freed
                            && t.ptr >= person_ptr(8)
                            && t.flags & flag::DOWN == 0
                            && t.ped().is_some_and(|p| p.kind & 0x04 != 0)
                    });
                    if !left {
                        self.set_status(n, 1);
                    }
                    earlier = true;
                }
                // No computer player's agent (kind bit 12) left standing
                // that the team does not lead.
                0x0B if !met => {
                    let left = self.things[..self.people].iter().any(|t| {
                        !t.freed
                            && t.ptr >= person_ptr(8)
                            && t.flags & flag::DOWN == 0
                            && t.ped()
                                .is_some_and(|p| p.kind & 0x1000 != 0 && !self.of_team(p.leader))
                    });
                    if !left {
                        self.set_status(n, 1);
                    }
                    earlier = true;
                }
                // A vehicle to take: met with one of the team at the wheel
                // (+0x1C); lost if it is wrecked — even in the same pass.
                0x0F if !met => {
                    let driver = match self.index_of(ptr).map(|i| self.things[i].body) {
                        Some(Body::Car(c)) => c.driver,
                        Some(Body::Ped(p)) => p.kind,
                        Some(Body::Weapon(w)) => w.next,
                        _ => 0,
                    };
                    if driver != 0 && self.of_team(driver) {
                        self.set_status(n, 1);
                    }
                    if self.down_at(ptr) {
                        self.mission_failed();
                    }
                    earlier = true;
                }
                // A place to reach. Looked at only while every objective
                // before it of the kinds above is met. Everyone of the team
                // who is up, every person to win over who is up and every
                // thing to fetch — of the objectives before this one — has
                // to be within 0x300 of it.
                0x10 if !earlier => {
                    let (x, y) = place_of(&a);
                    let near =
                        |at: (i16, i16)| dist(at.0.wrapping_sub(x), at.1.wrapping_sub(y)) <= 0x300;
                    let mut there = team.iter().all(|&i| {
                        !self.in_team(i)
                            || self.is_down(i)
                            || near((self.things[i].x, self.things[i].y))
                    });
                    for b in &self.brain.aims[..n] {
                        let at = self.spot_of(ptr_of(b)).unwrap_or((0, 0));
                        match kind_of(b) {
                            1 if !self.down_at(ptr_of(b)) && !near(at) => there = false,
                            5 if !near(at) => there = false,
                            _ => {}
                        }
                    }
                    if there {
                        self.set_status(n, 1);
                    }
                    earlier = true;
                }
                0x10 => earlier = true,
                _ => {}
            }
        }
        // 0x10D73, 0x10D77.
        if self.brain.aims[..8].iter().all(|a| status_of(a) == 1) || self.ending.win_key {
            self.mission_done();
        }
    }

    /// 0x10D9E: after the mission is decided. A lost one stops running once
    /// its tune has played out (0x5C354 cleared by 0x10010) — or, with
    /// nothing to play tunes on (0x60B49), once 0x240 counts of the clock
    /// have gone by; one that is done runs on until a key is pressed.
    pub(crate) fn wind_up(&mut self) {
        // (Of several who play together none has the tune to go by: it is over in
        // the same pass for all.)
        let over = if self.sounds.music_device && self.together.is_none() {
            !self.ending.tune_due
        } else {
            let e = &self.ending;
            e.clock.wrapping_sub(e.decided_at) > AFTERMATH
        };
        if self.ending.flags & bit::FAILED != 0 && over {
            self.ending.flags &= !bit::RUNNING;
        }
    }
}
