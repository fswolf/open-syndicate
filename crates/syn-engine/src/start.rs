//! What happens to a mission's records between loading the file and the first
//! tick: MAIN.EXE 0x15560 / 0x15660 (the computer players' agents) and 0x24C80
//! (a player's team put into the mission), with 0x24F60, 0x25460 and 0x39F10
//! (make a weapon and hand it to someone).
//!
//! The file holds eight agent records for each player. At the start the
//! records of the agents taking part get the health, upgrades and weapons of
//! the roster they come from — whatever the file gave them is thrown away —
//! and, for the human player, the records of agents left at home are freed.
//!
//! The rosters live outside the mission (in the player records at 0x5E49C,
//! 1047 bytes each), so they are an input here: [`Start`]. [`Start::new_game`]
//! is what the original has when a new game begins its first mission.

use crate::minds::Mind;
use crate::newgame::Recruit;
use crate::orders::Player;
use crate::{
    grid::cell_of,
    thing::{flag, Body, Level, Status, Thing, Weapon},
    World,
};

/// 0x53EC0: how good the computer players think each weapon type is (index =
/// type - 1). Their agents get the best-ranked type the player has researched.
const RANK: [u8; 12] = [0, 1, 0, 3, 4, 5, 0, 0, 2, 0, 0, 0];

/// What a mission start needs from outside the mission file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// Every player's roster (+0x11D of its record): the local player's as
    /// it has been equipped, the others' as the last mission's start left
    /// them.
    pub rosters: [[Recruit; 18]; 8],
    /// +0xB5 and +0xB6 of the records.
    pub players: [Player; 8],
    /// Weapon types the player has researched; the computer players arm
    /// their agents from these.
    pub researched: Vec<u8>,
}

impl Start {
    /// A new game's first mission (`newgame`): the local player's eight
    /// agents, the first four in places 1..=4, health 16, a type-2 weapon
    /// with 12 rounds each, their upgrade words 0 or 1 as the new game drew
    /// them; types 1, 2, 4, 10 and 11 researched.
    pub fn new_game() -> Self {
        crate::newgame::NewGame::first().start()
    }
}

impl World {
    /// Free every weapon in a person's chain (+0x3A, then +0x1C).
    fn free_chain(&mut self, i: usize) {
        let mut ptr = self.ped(i).weapon;
        // The original follows +0x1C of whatever it finds; a chain is at most 512 long here.
        for _ in 0..self.weapons.len() {
            let Some(j) = self.index_of(ptr).filter(|_| ptr != 0) else {
                break;
            };
            let Body::Weapon(w) = self.things[j].body else {
                break;
            };
            self.free(j);
            ptr = w.next;
        }
    }

    /// 0x24F60: a new weapon at the person's position (0x25460: the first free
    /// weapon record, cleared and put in the tile list), handed over by
    /// 0x39F10 — hung on the end of the person's chain, unless that already
    /// holds eight: then it is left lying where the person stands.
    pub(crate) fn give_weapon(&mut self, i: usize, kind: u8, ammo: i16) -> Option<usize> {
        let j = self.weapons.clone().find(|&j| self.things[j].freed)?;
        let (p, id, ptr) = (self.things[i], self.things[j].id, self.things[j].ptr);
        let (x, y, z) = crate::people::new_on_the_map(self.edition, (p.x, p.y, p.z));
        self.things[j] = Thing {
            id,
            ptr,
            x,
            y,
            z,
            flags: flag::LINKED,
            frame: 0,
            anim: 0xFFFF,
            state: kind,
            facing: 0,
            aim: 0,
            freed: false,
            made: self.things[j].made.wrapping_add(1),
            body: Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo,
                holder: 0,
                beat: 0,
                status: Status::Ok,
                next: 0,
            }),
        };
        self.grid.link_front(cell_of(x, y), j as u32);
        // Find the end of the chain.
        let (mut last, mut hops) = (None, 0);
        let mut at = self.ped(i).weapon;
        while let Some(k) = self.index_of(at).filter(|_| at != 0) {
            let Body::Weapon(w) = self.things[k].body else {
                break;
            };
            (last, at) = (Some(k), w.next);
            if at != 0 {
                hops += 1;
            }
        }
        if hops >= 7 {
            return Some(j);
        }
        let before = match last {
            Some(k) => {
                if let Body::Weapon(w) = &mut self.things[k].body {
                    w.next = ptr;
                }
                self.things[k].ptr
            }
            None => {
                self.ped_mut(i).weapon = ptr;
                p.ptr
            }
        };
        if let Body::Weapon(w) = &mut self.things[j].body {
            (w.owner, w.holder) = (before, p.ptr);
        }
        self.things[j].flags |= flag::OUT;
        Some(j)
    }

    /// 0x24C80: put a roster into the mission. `first` is the player's first
    /// people record; `kind` is what the agents' kind word becomes (with bit
    /// 10 added): 2 for the human player, 0x1002 for a computer player. For
    /// the human player the records of places nobody fills are freed.
    pub(crate) fn field_team(&mut self, first: usize, roster: &[Recruit; 18], kind: u16) {
        let (revolt, network) = (self.edition.revolt(), self.network.is_some());
        let mut filled = [false; 8];
        // (There are eight places in a team.)
        for kit in roster.iter().filter(|k| (1..=8).contains(&k.place)) {
            filled[kit.place as usize - 1] = true;
            // A record not in use is written to all the same by the original,
            // and stays not in use.
            let Some(i) = self.person(first + kit.place as usize - 1) else {
                continue;
            };
            self.free_chain(i);
            let t = &mut self.things[i];
            t.flags &= !(flag::DOWN | flag::BUSY | flag::OUT);
            t.state = 0;
            let p = self.ped_mut(i);
            (p.weapon, p.mods, p.health, p.event) = (0, kit.mods, kit.health as u16, 0);
            p.kind = kind | crate::thing::kind::IN_TEAM;
            if revolt || network {
                // AR 0x2564B: whatever the file says, nobody's follower and
                // all levels at rest.
                p.leader = 0;
                let rest = Level {
                    lag: 0x80,
                    now: 0x80,
                    aim: 0x80,
                    forced: 0,
                };
                p.levels = [rest; 3];
            }
            if network {
                self.gather(i, first + 4, kit.place);
            }
            let p = self.ped_mut(i);
            // Walking speed by the leg upgrade (bits 1-2 of the upgrade word).
            let pace = 0x28 + 8 * ((kit.mods & 6) >> 1) as u8;
            (p.base_speed, p.own_speed) = (pace, pace);
            for (kind, ammo) in kit.weapons.into_iter().filter(|w| w.0 > 0) {
                self.give_weapon(i, kind, ammo);
            }
        }
        if kind == 0x1002 {
            return;
        }
        for slot in (0..8).filter(|&s| !filled[s]) {
            if let Some(i) = self.person(first + slot) {
                if network {
                    self.empty_place(i);
                    continue;
                }
                self.free_chain(i);
                self.free(i);
            }
        }
    }

    /// 0x26E94, order 0x17: the same in the middle of the mission. Whoever is of
    /// the team is up, sound and standing where it is or lies, with what it
    /// brought and nothing it has picked up since. What 0x24C80 does not write stays:
    /// the vehicle it is in, the weapon in its hand — which may be no more, or
    /// another's by now.
    pub(crate) fn field_team_again(&mut self, n: usize) {
        let (first, roster) = (self.players[n].first, self.brain.rosters[n]);
        self.field_team(first as usize, &roster, 2);
    }

    /// 0x15660: computer player `k` (1..). Its agents are the people records
    /// from the first agent at or after record 8k; `per_player` records are
    /// looked at, and each that is an agent gets bit 12 in its kind word and
    /// a kit by the mission's start-up bytes.
    ///
    /// The kits are written into the player's roster, over what an earlier
    /// mission left there: a time bomb or a persuadertron stays with the
    /// place it was given to, and so does what the mission does not say.
    fn field_computer_player(&mut self, k: usize, researched: &[u8]) {
        let [_, per_player, _, level, bomb, persuader, _, forced] = self.start;
        let is_agent = |w: &World, n: usize| match n {
            0..256 => w.person(n).is_some_and(|i| w.ped(i).kind & 2 != 0),
            _ => w.past_people.get(n - 256).copied().unwrap_or(false),
        };
        // The original searches on without an end, past the table too: whatever has
        // the bit there is taken for an agent. (It comes to that in one mission, 21 of
        // *Syndicate*, which has two players more than it has agents for.)
        let end = 256 + self.past_people.len();
        let Some(found) = (8 * k..end).find(|&n| is_agent(self, n)) else {
            return;
        };
        // 0x156BF: the player record's +0xB5, a byte: past the table that is some other
        // record's number, and whoever has it is an agent from here on.
        let first = found as u8 as usize;
        if let Some(p) = self.players.get_mut(k) {
            p.first = first as u8;
        }
        // 0x156CD, 0x1572B: the player has agents to think for.
        if let Some(c) = self.brain.computer.get_mut(k) {
            *c = true;
        }
        if let Some(q) = self.brain.squads.get_mut(k) {
            *q = (1, 0);
        }
        let best = (1..=RANK.len() as u8)
            .filter(|t| researched.contains(t))
            .fold((1u8, 0u8), |(best, rank), t| {
                let r = RANK[t as usize - 1];
                if r > rank {
                    (t, r)
                } else {
                    (best, rank)
                }
            })
            .0;
        let full = self.edition.kinds().full;
        let main = if forced != 0 { forced } else { best };
        let Some(mut roster) = self.brain.rosters.get(k).copied() else {
            return;
        };
        roster.iter_mut().for_each(|r| r.place = 0);
        // (More than 18 agents would run on into the next player's record;
        // no mission asks for more than eight.)
        for (n, kit) in roster.iter_mut().enumerate().take(per_player as usize) {
            if !is_agent(self, found + n) {
                continue;
            }
            match self.person(found + n) {
                Some(i) => self.ped_mut(i).kind |= 0x1000,
                None => self.mark_past_people(found + n),
            }
            if let Some(i) = self.person(first + n) {
                // 0x15A36: the agent's record for the computer players' routine.
                let person = self.things[i].ptr;
                if let Some(m) = self.brain.minds.get_mut(8 * k + n) {
                    *m = Mind::fresh(k as u8, self.start[6], person);
                }
            }
            (kit.place, kit.health) = (n as u8 + 1, 0x10);
            // AR 0x157DB: where the mission says lasers, anything that shoots,
            // drawn for each.
            let main = match self.edition.revolt() && forced == 7 {
                true => 3 + self.rng.below(7) as u8,
                false => main,
            };
            kit.weapons[0] = (main, full.get(main as usize).copied().unwrap_or(0));
            let mut next = 1;
            if bomb != 0 {
                kit.weapons[1] = (0x0C, 0xC7);
                next = 2;
            }
            if persuader != 0 {
                kit.weapons[next] = (1, 0x32);
            }
            // Above 3 it is let be.
            if let Some(&mods) = [0, 0xAAA, 0x1554, 0x1FFE].get(level as usize) {
                kit.mods = mods;
            }
        }
        self.brain.rosters[k] = roster;
        self.field_team(first, &roster, 0x1002);
    }

    /// 0x15780 for a place behind the people's table: bit 4 of the byte at +0x1D,
    /// whatever that is part of. (A static in the one mission it comes to that in: its
    /// frame, its animation, its health.)
    fn mark_past_people(&mut self, n: usize) {
        let at = crate::world::person_ptr(n as i32).wrapping_add(0x1D);
        let hit = |i: &usize| (0x11..=0x15).contains(&at.wrapping_sub(self.things[*i].ptr));
        let Some(i) = self.statics.clone().find(hit) else {
            return;
        };
        let t = &mut self.things[i];
        match at - t.ptr {
            0x11 => t.frame |= 0x1000,
            0x13 => t.anim |= 0x1000,
            0x15 => {
                if let Body::Static(s) = &mut t.body {
                    s.health |= 0x1000;
                }
            }
            _ => {}
        }
    }

    /// AR 0x25B8D: what is put right in the data disk's missions as they are
    /// begun. In two of them all that stands on certain tiles is taken away;
    /// and a pistol, wherever one is, is an Uzi: its type is the air raid's.
    pub(crate) fn mend(&mut self, number: u16) {
        let tiles: &[(usize, usize)] = match number {
            8 => &[(0x59, 0x41), (0x52, 0x39)],
            0x1A => &[(5, 0x47)],
            _ => &[],
        };
        for (x, y) in tiles {
            for i in self.grid.at(y * syn_formats::game::GRID_DIM + x).to_vec() {
                self.free(i as usize);
            }
        }
        for j in self.weapons.clone() {
            if self.things[j].state == crate::edition::AIR_RAID {
                self.things[j].state = 5;
            }
        }
    }

    /// Every player's roster as the mission began, the computer players'
    /// with what 0x15660 has written into them; and which players it has
    /// set up (+0x40B of their records).
    pub fn sides(&self) -> (&[[Recruit; 18]; 8], [bool; 8]) {
        (&self.brain.rosters, self.brain.computer)
    }

    /// 0x23650: every sound vehicle starts with the health of its kind.
    pub(crate) fn sound_vehicles(&mut self) {
        for t in &mut self.things {
            let health = match t.state {
                0x01 | 0x02 => 600,
                0x05 | 0x06 => 100,
                0x09 | 0x0A => 80,
                0x0D | 0x0E => 30,
                0x11 | 0x12 => 40,
                0x1C | 0x1D => 10,
                0x24 | 0x25 => 120,
                0x28 | 0x29 => 115,
                _ => continue,
            };
            if let Body::Car(c) = &mut t.body {
                c.health = health;
            }
        }
    }

    /// Everything the original does to the records between loading a mission
    /// and its first tick: the computer players' agents (players 1 up to the
    /// mission's player count), the vehicles' health, then the human player's
    /// team. (The wind is set in between; `World::new` has done that.)
    ///
    /// Not here: once the mission runs, the computer players' own routine
    /// (0x15B10 / 0x15C60) steers their agents every tick and keeps the first
    /// weapon of each at a quarter of a full load.
    pub fn begin_mission(&mut self, number: u16, start: &Start) {
        self.brain.begin();
        // 0x25790: the local player's people are those of its number.
        let local = self.ending.local;
        self.players = start.players.to_vec();
        self.players[local].first = 8 * local as u8;
        self.brain.rosters = start.rosters;
        for k in 1..self.start[0] as usize {
            self.field_computer_player(k, &start.researched);
        }
        self.sound_vehicles();
        if self.edition.revolt() {
            self.mend(number);
        }
        self.field_team(8 * local, &start.rosters[local], 2);
    }
}
