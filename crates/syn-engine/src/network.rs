//! The network game's rules, from *American Revolt*'s MAIN.EXE (its flag: AR
//! 0x762A7). The first game's program has an older half of them that nothing in
//! it leads to (MAIN.EXE 0x60B45: no way to win, the loop's end not reached), so
//! both games are played by these.
//!
//! Every machine runs the whole mission and carries out the same orders of all
//! the players in the same passes (`orders`), so all of what a mission is made
//! of has to come out the same everywhere: `World::digest` tells whether it
//! has. What only its own player sees or hears — the outcome, the tallies, the
//! words, the sounds, the view, what the scanner in hand has left — may differ.
//!
//! How the orders get from one to another is `syn-net`'s, which took the place of the
//! original's NetBIOS sessions between every two (AR 0x2AC40).

use crate::{
    debrief::Tally,
    ending::bit,
    newgame::Recruit,
    orders::Order,
    thing::{flag, kind, state, Body},
    World,
};

/// The most players there are records for.
pub const PLAYERS: usize = 8;
/// AR 0x25050: what an agent killed is worth.
pub const BOUNTY: u32 = 10_000;

/// What a player brings: the roster and the money of its record, which the
/// original sends to all the others whole (AR 0x2AC80).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Company {
    pub roster: [Recruit; 18],
    pub money: u32,
}

/// An order as it goes to the other machines. `purse` is +0x15 of the original's
/// record: what the player's money was as its hand made the order, or 0 while a raid is being
/// announced; only a group's raid looks at it (AR 0x26ED0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sent {
    pub order: Order,
    pub purse: u32,
}

/// What happens in a pass, by the player it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Order(u8, Sent),
    Left(u8),
}

/// A pass's: the same on every machine.
pub type Turn = Vec<Event>;

/// What a network game has beside the mission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// How many of the eight players' places are taken, from the first.
    pub players: usize,
    /// Which of those are still in it.
    pub here: [bool; PLAYERS],
    pub money: [u32; PLAYERS],
    /// AR 0x73C16: what the scanner that the local player has in hand has left, and a
    /// quarter of it more, as of this tick; -1 with none. While there is any the other
    /// players' people are seen on the scanner.
    pub sight: i16,
}

impl World {
    /// AR 0x264EF, order 1 of a network game: the companies' teams put in, in
    /// their order; the places of players there are none of emptied. No
    /// computer players. The rest is as `begin_mission` has it.
    pub fn begin_network(&mut self, number: u16, companies: &[Company]) {
        self.brain.begin();
        let players = companies.len().min(PLAYERS);
        let mut net = Network {
            players,
            here: [false; PLAYERS],
            money: [0; PLAYERS],
            sight: -1,
        };
        for (n, c) in companies.iter().take(players).enumerate() {
            (net.here[n], net.money[n]) = (true, c.money);
            self.brain.rosters[n] = c.roster;
        }
        self.network = Some(net);
        for (n, p) in self.players.iter_mut().enumerate() {
            (p.first, p.selected) = (8 * n as u8, 0);
        }
        self.sound_vehicles();
        if self.edition.revolt() {
            self.mend(number);
        }
        for (n, c) in companies.iter().take(players).enumerate() {
            self.field_team(8 * n, &c.roster, 2);
        }
        for n in 8 * players..8 * PLAYERS {
            if let Some(i) = self.person(n) {
                self.things[i].flags |= flag::OUT;
            }
        }
    }

    /// AR 0x256A8 and 0x266A9: where the agent of a place in the team goes: one
    /// of the four quarters of the tile that people record `about` is on.
    fn quarter(&self, about: usize, place: u8) -> Option<(i16, i16, i16)> {
        let t = &self.things[self.person(about)?];
        let n = place.wrapping_sub(1) as i16;
        Some((
            (t.x & !0xFF) + ((n >> 1) << 7) + 0x40,
            (t.y & !0xFF) + ((n & 1) << 7) + 0x40,
            t.z,
        ))
    }

    /// What AR 0x25510 does more in a network game for an agent put in. (`about` is
    /// then the player's fifth record, AR 0x25566, and the first for one who
    /// leaves, AR 0x2664E.)
    pub(crate) fn gather(&mut self, i: usize, about: usize, place: u8) {
        if let Some((x, y, z)) = self.quarter(about, place) {
            self.commit(i, x, y, z);
        }
    }

    /// AR 0x25820: a place in the team nobody fills. The record is kept.
    pub(crate) fn empty_place(&mut self, i: usize) {
        self.things[i].state = state::INACTIVE;
        self.things[i].flags |= flag::OUT;
        self.ped_mut(i).kind = 0;
    }

    /// AR 0x26648, order 2 of another player, who is no longer in the game: its four are
    /// taken off the streets, with what they carry.
    pub fn player_leaves(&mut self, n: usize) {
        let Some(net) = &mut self.network else { return };
        if n >= net.players || !std::mem::take(&mut net.here[n]) {
            return;
        }
        let first = self.players[n].first as usize;
        for k in 0..4 {
            let Some(i) = self.person(first + k) else {
                continue;
            };
            self.get_out(i);
            let t = &mut self.things[i];
            (t.frame, t.state) = (0, state::INACTIVE);
            t.flags |= flag::OUT | flag::DOWN;
            let p = self.ped_mut(i);
            (p.leader, p.in_hand, p.firing) = (0, 0, 0);
            p.kind &= !kind::IN_TEAM;
            let place = self.brain.rosters[n][k].place;
            self.gather(i, first, place);
        }
    }

    /// AR 0x26150, the orders of a pass: everybody's.
    pub fn take_turn(&mut self, turn: &[Event]) {
        for e in turn {
            self.come_back(e);
            if self.together.is_some() {
                self.event_together(*e);
                continue;
            }
            match *e {
                Event::Order(n, sent) => self.order_sent(n as usize, sent),
                Event::Left(n) => self.player_leaves(n as usize),
            }
        }
    }

    /// One order of any player's.
    pub(crate) fn order_sent(&mut self, n: usize, sent: Sent) {
        // (Nobody's after leaving.)
        if self
            .network
            .as_ref()
            .is_some_and(|w| n < w.players && w.here[n])
        {
            self.purse = sent.purse;
            self.order(n, sent.order);
        }
    }

    /// What the local player's hand gives with the order it has just made.
    pub fn sent(&self, order: Order) -> Sent {
        Sent {
            order,
            purse: self.purse,
        }
    }

    /// AR 0x3C920: the scanner in a network game runs down while it is in hand;
    /// it fills again all the time (`recharge`).
    pub(crate) fn scanner_runs(&mut self, j: usize) {
        let local = self.ending.local as i32;
        let (Some(net), Body::Weapon(w)) = (&mut self.network, &mut self.things[j].body) else {
            return;
        };
        if (w.holder as i32 - 2) / 92 / 8 == local {
            net.sight = w.ammo.wrapping_add(w.ammo / 4);
        }
        w.ammo = w.ammo.wrapping_sub(1);
    }

    /// AR 0x1067E: how it stands for the local player. Four down and it is
    /// lost; one agent of another's killed and it is won — and goes on, for as
    /// long as the player likes. Whoever has lost is out once the tune is over.
    /// Nobody's objectives are looked at.
    pub(crate) fn judge_network(&mut self) {
        if self.ending.flags & (bit::DONE | bit::FAILED) != 0 {
            return self.wind_up();
        }
        let down = self.team().filter(|&i| self.is_down(i)).count();
        if down == 4 {
            self.mission_failed();
        }
        // (0x10530: without the sound.)
        if self.ending.flags & bit::FAILED == 0 && self.tallies.enemies != 0 {
            self.word_done();
            self.ending.flags |= bit::DONE;
            (self.ending.decided_at, self.ending.tune_due) = (self.ending.clock, true);
        }
    }

    /// AR 0x25010 in a network game: whoever leaves undecided counts as having won,
    /// and is paid for the agents killed; then as after any mission. `money` is the
    /// company's.
    pub fn debrief_network(&mut self, roster: &mut [Recruit; 18], money: &mut u32) -> Tally {
        if self.ending.flags & (bit::DONE | bit::FAILED) == 0 {
            self.ending.flags |= bit::DONE;
        }
        self.ending.flags &= !bit::LEFT;
        *money = money.wrapping_add(self.tallies.enemies as u32 * BOUNTY);
        self.debrief(roster, money)
    }

    /// A number that is the same on every machine as long as their missions are:
    /// `hash`, and of the people and the weapons what that leaves out.
    pub fn digest(&self) -> u32 {
        let mut h = self.hash();
        let mut put = |v: u64| h = (h ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        for t in &self.things {
            match t.body {
                Body::Ped(p) => {
                    put(p.leader as u64
                        | (p.weapon as u64) << 16
                        | (p.in_hand as u64) << 32
                        | (p.attacker as u64) << 48);
                    put(p.mods as u64
                        | (p.quarry as u64) << 16
                        | (p.firing as u64) << 32
                        | (p.own_speed as u64) << 40);
                }
                Body::Weapon(w) => put(w.owner as u64 | (w.next as u64) << 16),
                _ => {}
            }
        }
        for p in &self.players {
            put(p.first as u64 | (p.selected as u8 as u64) << 8);
        }
        self.digest_together(&mut put);
        if let Some(n) = &self.network {
            n.money.iter().for_each(|&m| put(m as u64));
            n.here.iter().for_each(|&m| put(m as u64));
        }
        (h ^ (h >> 32)) as u32
    }
}
