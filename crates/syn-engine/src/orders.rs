//! Orders: MAIN.EXE 0x25A10. Everything a player makes its agents do goes
//! through this one routine — the human player's clicks and keys, and the
//! computer players' routine (0x15C60) alike. An order is 14 bytes at
//! 0x605D4 + 14 x player: three words and, at +0xD, a code that the routine
//! clears when it is done.
//!
//! A code below 0x20 is for the player's selected agent (player record
//! +0xB6, counted from its first people record, +0xB5); the same code + 0x20
//! is for every agent of the group — those of the player's first four records
//! with bit 10 of the kind word.
//!
//! | code | words | what |
//! |---|---|---|
//! | 3 | x, y, z | walk there (state 2); 0x23 in a square 128 apart, 0x3A spread 1152 apart |
//! | 4 | object | go to it (state 4) |
//! | 5 | object | go to it (state 5) and pick it up (then state 9) if fewer than 8 weapons are carried |
//! | 6 | n | select agent n |
//! | 7 | weapon | take it in hand; 0x27: the others take one of the same type if they have one |
//! | 8 | x, y, z | shoot there; a human player's followers (+0x20) shoot too |
//! | 9 | vehicle | go to it (state 5) and get in (then state 6) |
//! | 0xA | weapon | state 0x0A with it in hand (0x2A is the same, selected agent only) |
//! | 0xB | | nothing in hand |
//! | 0xC, 0xD, 0xE | n, level | set the aim of level group 1, 2, 3 of agent n (0x2C..: of the group) |
//! | 0xF | | state 0x1C with +0x42 = 0xFFFF |
//! | 0x10 | | blow oneself up (needs the chest upgrade) |
//! | 0x11 | | best weapon in hand and all three levels to the top |
//! | 0x12, 0x13 | a, b | state 0x1F / 0x20 with +0x2A = a, +0x2C = b |
//! | 0x14 | l1, l2, l3 | set all three level aims (0xFFFF = leave) |
//! | 0x16 | type | take a weapon of that type in hand; 0x36: change a spent weapon for another of its type |
//! | 0x18 | | stand (state 0) |
//! | 0x19 | | get out of the vehicle (state 7) |
//!
//! *American Revolt* (AR 0x264A0) has one more, 0x1B (a cheat's: the agent
//! and the record after the team's four put down at a point), and its order
//! to shoot calls the air raid when that is what is in hand.
//!
//! 0x17 (and 0x37) puts the team in again as the mission began (0x24C80): a
//! cheat's, E, R and S held together. Codes 1 and 2 (and + 0x20) restart the
//! mission and leave it: they belong to the game around the mission and are
//! handed back to the caller. Every other code does nothing.
//!
//! The routine reaches people by record number and writes to the record
//! whether it is in use or not; here an order for a record not in use does
//! nothing (in the original it changes bytes nothing reads).

use crate::{
    edition::AIR_RAID,
    tables::SIN,
    thing::{flag, kind, Body, Why},
    together::Hand,
    world::{FIRST_PERSON, FIRST_WEAPON},
    World,
};

/// The two bytes of a player record that orders use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Player {
    /// +0xB5: the player's first people record.
    pub first: u8,
    /// +0xB6: the selected agent, counted from `first`.
    pub selected: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Order {
    pub code: u8,
    pub a: u16,
    pub b: u16,
    pub c: u16,
}

/// What became of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// A code for the game around the mission (1, 2 and + 0x20).
    Shell(u8),
    /// The local player's team was put in again, and the hand and the panel are
    /// to be set up as at the mission's start (*American Revolt* alone).
    Fielded,
}

/// 0x3A390 / 0x3A5C0: how good a weapon type is to shoot with, and the
/// furthest it is chosen for (index = type; rank 0 = never chosen).
const CHOICE: [(u16, u16); 10] = [
    (0, 0),
    (0, 0),
    (4, 0x500),
    (1, 0x1400),
    (5, 0x400),
    (7, 0x700),
    (8, 0x900),
    (9, 0x1000),
    (6, 0x200),
    (5, 0x1800),
];
/// AR 0x26C42: what an air raid costs.
pub const RAID_PRICE: u32 = 50_000;

impl World {
    /// The live person in people record `n` (a number worked out from a
    /// player's first record and a signed place).
    fn agent(&self, n: i32) -> Option<usize> {
        self.person(usize::try_from(n).ok()?)
    }

    /// The group: live people among the player's first four records with bit
    /// 10 of the kind word, with their place 0..4.
    fn group(&self, h: &Hand) -> Vec<(usize, i32)> {
        (0..4)
            .filter(|&n| h.has(n))
            .filter_map(|n| Some((self.agent(h.at.first as i32 + n)?, n)))
            .filter(|&(i, _)| self.ped(i).kind & kind::IN_TEAM != 0)
            .collect()
    }

    /// 0x258F0: may this person be given something else to do? Never with a
    /// leader (+0x20). By state otherwise — and for states 0x24, 0x28, 0x29,
    /// 0x2A and those past 0x2C the routine returns without setting its
    /// result, so the answer is whether the low word of what the caller last
    /// had in eax (`ax`) is nonzero.
    fn takes_orders(&self, i: usize, ax: u16) -> bool {
        if self.ped(i).leader != 0 {
            return false;
        }
        match self.things[i].state {
            0x00 | 0x02..=0x05 | 0x0E | 0x0F | 0x1C | 0x1F | 0x26 | 0x2C => true,
            0x24 | 0x28..=0x2A | 0x2D.. => ax != 0,
            _ => false,
        }
    }

    /// May an order for this person name this weapon, to be taken in hand or put down?
    ///
    /// The original takes whatever pointer the order has (0x25A10), and its hand names only
    /// what the agent carries as the order is carried out, which is in the pass it is made
    /// in. **Not the original's:** with others an order is carried out a turn or more after
    /// it was made, and by then the weapon may have been put down or handed on; it is then
    /// not an order (else it was "in the hand" of one who did not have it, and a weapon put
    /// down was whoever's it had become). Alone, the original's to the letter.
    fn may_name(&self, i: usize, weapon: u16) -> bool {
        if self.network.is_none() && self.together.is_none() {
            return true;
        }
        // (Nor of one who is putting a weapon down: `World::decide`.)
        let carried = self.carried(i).unwrap_or_default();
        self.things[i].state != 0x0A && carried.iter().any(|&j| self.things[j].ptr == weapon)
    }

    /// The weapons a person carries (+0x3A, then +0x1C of each), as indices.
    /// The original follows the pointers without a check or an end.
    pub(crate) fn carried(&self, i: usize) -> Result<Vec<usize>, Why> {
        let (mut out, mut ptr) = (Vec::new(), self.ped(i).weapon);
        while ptr != 0 {
            let j = self.index_of(ptr).filter(|&j| !self.things[j].freed);
            let Some((j, Body::Weapon(w))) = j.map(|j| (j, self.things[j].body)) else {
                return Err(Why::Object(ptr));
            };
            if out.len() == self.weapons.len() {
                return Err(Why::Hang);
            }
            out.push(j);
            ptr = w.next;
        }
        Ok(out)
    }

    /// 0x3A390 (`wanted` = None) and 0x3A5C0: which carried weapon to take in
    /// hand. A weapon of the wanted type if there is one fit to use (the last
    /// such in the chain); else the best-ranked loaded weapon that reaches
    /// `range` (the later of equals); else the one in hand unless it is spent.
    /// Returns the pointer for +0x44, 0 for none.
    pub(crate) fn pick_weapon(&self, i: usize, range: u16, wanted: Option<u8>) -> Result<u16, Why> {
        let full = &self.edition.kinds().full;
        let (mut best, mut rank, mut exact) = (None, 1, None);
        for j in self.carried(i)? {
            let (kind, Body::Weapon(w)) = (self.things[j].state, self.things[j].body) else {
                unreachable!()
            };
            let (r, reach) = CHOICE.get(kind as usize).copied().unwrap_or((0, 0));
            // An air raid is never taken of itself (AR 0x3BB1E, 0x3BD3F: its
            // rank is 0 there, below what the search starts from).
            let r = if kind == AIR_RAID && self.edition.revolt() {
                0
            } else {
                r
            };
            if r != 0 && rank <= r && w.ammo >= 0 && range <= reach {
                (best, rank) = (Some(j), r);
            }
            let fit = match kind {
                // AR 0x3BF9C: a clone shield, like the other, with a tenth in it.
                0x0D..=0x0F if self.edition.revolt() => {
                    w.ammo >= 0 && w.ammo as i32 >= full[kind as usize] as i32 * 10 / 100
                }
                2..=9 => w.ammo >= 0,
                1 | 0x0B | 0x0D..=0x0F => true,
                0x11..=0x13 => {
                    w.ammo >= 0 && w.ammo as i32 >= full[kind as usize] as i32 * 10 / 100
                }
                _ => false,
            };
            if wanted == Some(kind) && fit {
                exact = Some(j);
            }
        }
        if let Some(j) = exact.or(best) {
            return Ok(self.things[j].ptr);
        }
        // The original reads +0x14 of whatever +0x44 points at. For 0 that is
        // a word of the first people record, and the result is 0 either way.
        let held = self.ped(i).in_hand;
        if held == 0 {
            return Ok(0);
        }
        match self.weapon_at(held) {
            Some((_, ammo)) => Ok(if ammo < 0 { 0 } else { held }),
            None => Err(Why::Object(held)),
        }
    }

    /// `pick_weapon` into the hand; a chain that cannot be followed stops the person.
    fn take_in_hand(&mut self, i: usize, wanted: Option<u8>) {
        match self.pick_weapon(i, 0, wanted) {
            Ok(ptr) => self.ped_mut(i).in_hand = ptr,
            Err(why) => self.stop(i, why),
        }
    }

    /// The type byte (+0x19) of the record at a pointer, as 0x25A10 reads it
    /// for order 0x27 without looking at what the record is. Pointer 0 lands
    /// in the first people record: its +0x17, the high byte of +0x16.
    pub(crate) fn type_at(&self, ptr: u16) -> Option<u8> {
        if ptr == 0 {
            let first = &self.things[self.index_of(FIRST_PERSON)?];
            return first.ped().map(|p| (p.attacker >> 8) as u8);
        }
        self.index_of(ptr).map(|i| self.things[i].state)
    }

    /// Orders 0x10 and 0x30: an agent with the chest upgrade (+0x3C bits 5-6,
    /// level 1..=3) blows up. Health -10; then twice the level times: a
    /// state-0x2C effect 128 above the agent, heading anywhere, count 1..=9;
    /// a blast (effect state 0x0A) and a fire (7), each at a random offset of
    /// up to level x 256 along each axis. Ten random numbers a round.
    /// `alone` (order 0x10): a vehicle the agent is in gets health -10 as
    /// well, and the first effect starts at the agent; for 0x30 it starts
    /// 160 out along its heading.
    fn blow_up(&mut self, i: usize, alone: bool) {
        let (t, p) = (self.things[i], *self.ped(i));
        let level = ((p.mods & 0x60) >> 5) as i32;
        if t.flags & flag::DOWN != 0 || level == 0 || (p.health as i16) < 0 {
            return;
        }
        if alone {
            // From +0x24 along +0x1E to the first vehicle. The original
            // reads +0x1E of whatever each pointer hits, without an end.
            let (mut ptr, mut hops) = (p.vehicle, 0);
            while ptr != 0 {
                let Some(j) = self.index_of(ptr).filter(|&j| !self.things[j].freed) else {
                    return self.stop(i, Why::Object(ptr));
                };
                ptr = match &mut self.things[j].body {
                    Body::Car(c) => {
                        c.health = -10;
                        0
                    }
                    Body::Ped(q) => q.dist_mark,
                    Body::Weapon(w) => w.owner,
                    _ => return self.stop(i, Why::Object(ptr)),
                };
                hops += 1;
                if hops > self.things.len() {
                    return self.stop(i, Why::Hang);
                }
            }
        }
        self.ped_mut(i).health = 0xFFF6;
        let reach = (level << 8) as u16;
        for _ in 0..2 * level {
            self.ask(crate::sound::sample::BLOWN_UP, crate::sound::LOUD);
            let heading = self.rng.below(0xFF) as usize;
            let count = self.rng.below(9) + 1;
            let from = if alone {
                (t.x, t.y)
            } else {
                (
                    t.x.wrapping_add(((SIN[heading] as i32 * 160) >> 8) as i16),
                    t.y.wrapping_add(((SIN[(heading + 64) & 255] as i32 * 160) >> 8) as i16),
                )
            };
            self.make_shot(
                (from.0, from.1, t.z.wrapping_add(0x80)),
                (heading as u8, 0),
                count as u8,
                t.ptr,
                0x2C,
            );
            for state in [0x0A, 0x07] {
                // y first, then x; a heading and a distance for each.
                let h = self.rng.below(0xFF) as usize;
                let dy = (SIN[(h + 64) & 255] as i32 * self.rng.below(reach) as i32) >> 8;
                let h = self.rng.below(0xFF) as usize;
                let dx = (SIN[h] as i32 * self.rng.below(reach) as i32) >> 8;
                let at = ((t.x as i32 + dx) as i16, (t.y as i32 + dy) as i16, t.z);
                if let Some(e) = self.make_effect(at) {
                    self.things[e].state = state;
                    if let Body::Effect(x) = &mut self.things[e].body {
                        x.owner = t.ptr;
                    }
                }
            }
        }
    }

    /// AR 0x26BE7 and AR 0x26D5F, orders 8 and 0x28 of *American Revolt*:
    /// with an air raid in hand it is called on the point, for 50,000 — once
    /// for a group, whoever of it has one. Otherwise the shot, as ever, but
    /// that nobody's followers join in while their leader is in a vehicle.
    fn shoot_or_raid(
        &mut self,
        h: Hand,
        (one, group): (Option<usize>, bool),
        at: (i16, i16, i16),
        (ax, ax_group): (u16, u16),
    ) {
        let who: Vec<usize> = match group {
            true => (0..4)
                .filter(|&k| h.has(k))
                .filter_map(|k| self.agent(h.at.first as i32 + k))
                .collect(),
            false => Vec::from_iter(one),
        };
        let mut called = false;
        for i in who {
            let q = *self.ped(i);
            let held = self.in_hand(i);
            let ready = self.takes_orders(i, if group { ax_group } else { ax });
            if let Some((kind, ammo)) = held.filter(|_| ready) {
                if kind == AIR_RAID && !called {
                    called = true;
                    self.raid_paid_for(h.player, group, (at.0, at.1));
                } else if ammo >= 0 && (!group || q.kind & kind::IN_TEAM != 0) {
                    self.shoot_at(i, at);
                }
            }
            if q.kind & 0x1002 == 2 && q.vehicle == 0 {
                let me = self.things[i].ptr;
                for j in 0..self.people {
                    let follows = self.things[j].ped().is_some_and(|f| f.leader == me);
                    if follows && !self.things[j].freed {
                        self.shoot_at(j, at);
                    }
                }
            }
        }
    }

    /// The raid called by player `n`, if there is the money.
    fn raid_paid_for(&mut self, n: usize, group: bool, at: (i16, i16)) {
        let local = n == self.ending.local;
        if let Some(net) = &mut self.network {
            // Every machine keeps all the accounts.
            let money = &mut net.money[n];
            if group {
                // AR 0x26ED0, where the order is carried out in the pass it is made in. Here it
                // can be some passes old: what has been paid since is not given back.
                *money = self.purse.min(*money);
            }
            let paid = *money >= RAID_PRICE;
            if paid {
                *money -= RAID_PRICE;
            }
            let left = *money;
            if let Some(c) = self.calendar.as_mut().filter(|_| local) {
                c.money = left;
            }
            let said = match paid {
                true => (self.call_raid(at), crate::words::Raid::Coming),
                false => (0x32, crate::words::Raid::Unpaid),
            };
            if local {
                self.words.raid = said;
            }
            return;
        }
        if !local {
            // The other companies' accounts are not kept here: nothing puts
            // a raid in their agents' hands (`start`).
            return;
        }
        let Some(c) = &mut self.calendar else {
            return;
        };
        // (What another's order says the money was is some passes old by now: of
        // several who share it, what there is counts.)
        if group && self.together.is_none() {
            // AR 0x26ED0: the money is first made what the order says it
            // was as the pass began (its +0x15) — which is written 0 while
            // a raid is being announced (AR 0x2DE62). A second raid called
            // for by a group then costs all there is, and does not come.
            c.money = self.purse;
        }
        if c.money < RAID_PRICE {
            self.words.raid = (0x32, crate::words::Raid::Unpaid);
            return;
        }
        c.money -= RAID_PRICE;
        let warning = self.call_raid(at);
        self.words.raid = (warning, crate::words::Raid::Coming);
    }

    /// 0x25A10 for one order of player `n`.
    pub fn order(&mut self, n: usize, o: Order) -> Outcome {
        let all = Hand {
            player: n,
            at: self.players[n],
            places: None,
            seat: n,
        };
        self.order_from(all, o)
    }

    /// The same for whoever has only some of the team in hand (`together`).
    pub(crate) fn order_from(&mut self, h: Hand, o: Order) -> Outcome {
        let (n, p) = (h.player, h.at);
        let chosen = p.first as i32 + p.selected as i32;
        let one = self.agent(chosen).filter(|_| h.has(p.selected as i32));
        // What the routine has in ax when it asks 0x258F0: 92 x the record
        // number for the selected agent; in the loops over the group, the
        // low word of the address the loop ends at.
        let ax = (chosen * 92) as u16;
        let ax_group = (0x88110 + (p.first as i32 + 4) * 92) as u16;
        let (group, at) = (o.code >= 0x20, (o.a as i16, o.b as i16, o.c as i16));
        let all = if group { self.group(&h) } else { Vec::new() };
        // The selected agent, or for a group code everyone of the group.
        let each: Vec<usize> = if group {
            all.iter().map(|g| g.0).collect()
        } else {
            Vec::from_iter(one)
        };
        let low = |w: u16| w as u8;
        match o.code {
            // 2 (0x25B45): the local player leaves the mission — bit 3 of the
            // outcome, and the mission stops running. The others are the
            // game around the mission.
            2 => {
                if n == self.ending.local {
                    self.ending.flags |= crate::ending::bit::LEFT;
                    self.ending.flags &= !crate::ending::bit::RUNNING;
                }
                return Outcome::Shell(o.code);
            }
            1 | 0x21 | 0x22 => return Outcome::Shell(o.code),
            0x17 | 0x37 => {
                self.field_team_again(n);
                // AR 0x27CA0.
                if self.edition.revolt() && n == self.ending.local {
                    return Outcome::Fielded;
                }
            }
            0x03 => {
                if let Some(i) = one {
                    if self.takes_orders(i, ax) {
                        self.things[i].state = 2;
                    }
                    let q = self.ped_mut(i);
                    (q.after, q.target) = (2, at);
                }
            }
            0x23 | 0x3A => {
                for (i, k) in all {
                    // 0x23 asks with the record number in ax, 0x3A with 92 x it.
                    let record = p.first as i32 + k;
                    let ax = if o.code == 0x23 { record } else { record * 92 } as u16;
                    if self.takes_orders(i, ax) {
                        self.things[i].state = 2;
                    }
                    // Places 0..4 stand two by two: 128 apart from the tile's
                    // corner + 64, and for 0x3A 512 either side of that too.
                    let wide = |half: i32| {
                        if o.code == 0x3A {
                            (2 * half - 1) << 9
                        } else {
                            0
                        }
                    };
                    let x = wide(k >> 1) + (o.a & 0xFF00) as i32 + ((k >> 1) << 7) + 0x40;
                    let y = wide(k & 1) + (o.b & 0xFF00) as i32 + ((k & 1) << 7) + 0x40;
                    let q = self.ped_mut(i);
                    (q.after, q.target) = (2, (x as i16, y as i16, at.2));
                }
            }
            0x04 | 0x24 | 0x09 | 0x29 => {
                let (state, after) = if o.code & 0x1F == 4 { (4, 4) } else { (5, 6) };
                for i in each {
                    if self.takes_orders(i, if group { ax_group } else { ax }) {
                        self.things[i].state = state;
                    }
                    let q = self.ped_mut(i);
                    (q.after, q.object) = (after, o.a);
                    if state == 5 {
                        self.choose_animation(i);
                    }
                }
            }
            0x05 | 0x25 => {
                for i in each {
                    if self.takes_orders(i, if group { ax_group } else { ax }) {
                        self.things[i].state = 5;
                    }
                    // 0x3A070 counts the weapons carried.
                    let room = match self.carried(i) {
                        Ok(w) => w.len() < 8,
                        Err(why) => {
                            self.stop(i, why);
                            continue;
                        }
                    };
                    let state = self.things[i].state;
                    let q = self.ped_mut(i);
                    (q.after, q.object) = (if room { 9 } else { state }, o.a);
                }
            }
            0x06 | 0x26 => match (&mut self.together, h.places) {
                (Some(t), Some(_)) if h.has(low(o.a) as i32) => {
                    t.selected[h.seat] = low(o.a) as i8;
                }
                (_, Some(_)) => {}
                // (The computer players select theirs by the same order.)
                (_, None) => self.players[n].selected = low(o.a) as i8,
            },
            0x07 | 0x27 => {
                if let Some(i) = one.filter(|&i| o.a == 0 || self.may_name(i, o.a)) {
                    let q = self.ped_mut(i);
                    (q.firing, q.in_hand) = (0, o.a);
                }
                if group {
                    // The others: a weapon of the same type, if 0x3A5C0 finds one.
                    let kind = self.type_at(o.a);
                    for (i, _) in all {
                        if Some(i) == one {
                            continue;
                        }
                        let Some(kind) = kind else {
                            self.stop(i, Why::Object(o.a));
                            continue;
                        };
                        match self.pick_weapon(i, 0, Some(kind)) {
                            Ok(ptr) if self.type_at(ptr) == Some(kind) => {
                                self.ped_mut(i).in_hand = ptr
                            }
                            Ok(_) => {}
                            Err(why) => {
                                self.stop(i, why);
                                continue;
                            }
                        }
                        self.ped_mut(i).firing = 0;
                    }
                }
            }
            0x08 | 0x28 => {
                if self.edition.revolt() {
                    self.shoot_or_raid(h, (one, group), at, (ax, ax_group));
                    return Outcome::Done;
                }
                // 0x28 goes through the player's first four records whatever
                // their kind: one not of the group does not shoot, but its
                // followers still do.
                let who: Vec<usize> = if group {
                    (0..4)
                        .filter(|&k| h.has(k))
                        .filter_map(|k| self.agent(p.first as i32 + k))
                        .collect()
                } else {
                    Vec::from_iter(one)
                };
                for i in who {
                    let (q, held) = (*self.ped(i), self.ped(i).in_hand);
                    let loaded = self.in_hand(i).is_some_and(|(_, ammo)| ammo >= 0);
                    // ax: the weapon's pointer, or (0x28) the low word of its address.
                    let ax = if group {
                        held.wrapping_add(0x810E)
                    } else {
                        held
                    };
                    if held != 0
                        && (!group || q.kind & kind::IN_TEAM != 0)
                        && loaded
                        && self.takes_orders(i, ax)
                    {
                        self.shoot_at(i, at);
                    }
                    // A human player's agent: everyone whose leader it is shoots too.
                    if q.kind & 0x1002 == 2 {
                        let me = self.things[i].ptr;
                        for j in 0..self.people {
                            let follows = self.things[j].ped().is_some_and(|f| f.leader == me);
                            if follows && !self.things[j].freed {
                                self.shoot_at(j, at);
                            }
                        }
                    }
                }
            }
            0x1B | 0x3B if self.edition.revolt() => {
                // AR 0x27CB9. The record after the team's four is put there first,
                // and they where that then is: the place as the edge of the map
                // has it. Mostly nobody has that record; if someone does,
                // they are moved as well.
                let to = crate::people::on_the_map(self.edition, at.0, at.1, at.2);
                if let Some(k) = self.agent(p.first as i32 + 4) {
                    self.commit(k, at.0, at.1, at.2);
                }
                for i in each {
                    let (mut x, mut y) = (to.0, to.1);
                    if group {
                        // AR 0x27DA7: by the place in the team of the first
                        // agent the player has — for every one of them.
                        let first = self.brain.rosters.get(n).map_or(1, |r| r[0].place);
                        let number = first.wrapping_sub(1) as i16;
                        x = (x & !0xFF) + ((number >> 1) << 7) + 0x40;
                        y = (y & !0xFF) + ((number & 1) << 7) + 0x40;
                    }
                    self.commit(i, x, y, to.2);
                }
            }
            0x0A | 0x2A => {
                let mine = |w: &World, i: usize| w.takes_orders(i, ax) && w.may_name(i, o.a);
                if let Some(i) = one.filter(|&i| mine(self, i)) {
                    self.things[i].state = 0x0A;
                    let q = self.ped_mut(i);
                    (q.after, q.in_hand, q.firing, q.object) = (0x0A, o.a, 0, o.a);
                    self.choose_animation(i);
                }
            }
            0x0B | 0x2B => {
                for i in each {
                    let q = self.ped_mut(i);
                    (q.in_hand, q.firing) = (0, 0);
                }
            }
            0x0C..=0x0E | 0x2C..=0x2E => {
                // For one agent the first word is its place, not the selection.
                let who = if group {
                    all.into_iter().map(|g| g.0).collect()
                } else {
                    let its = Some(o.a as i32).filter(|&k| h.has(k));
                    Vec::from_iter(its.and_then(|k| self.agent(p.first as i32 + k)))
                };
                for i in who {
                    if self.things[i].flags & flag::DOWN == 0 {
                        self.ped_mut(i).levels[(o.code & 0x1F) as usize - 0x0C].aim = low(o.b);
                    }
                }
            }
            0x0F => {
                if let Some(i) = one.filter(|&i| self.things[i].flags & flag::BUSY == 0) {
                    self.things[i].state = 0x1C;
                    let q = self.ped_mut(i);
                    (q.after, q.counter) = (0x1C, 0xFFFF);
                }
            }
            0x2F => {
                for (i, _) in all {
                    if self.things[i].flags & flag::BUSY == 0 && self.things[i].state == 0 {
                        self.things[i].state = 0x1C;
                        let q = self.ped_mut(i);
                        (q.after, q.counter) = (0x1C, 0xFFFF);
                    }
                }
            }
            0x10 => {
                if let Some(i) = one {
                    self.blow_up(i, true);
                }
            }
            0x30 => {
                for (i, _) in all {
                    self.blow_up(i, false);
                }
            }
            0x11 | 0x31 => {
                for i in each {
                    self.take_in_hand(i, None);
                    for l in &mut self.ped_mut(i).levels {
                        l.aim = 0xFF;
                    }
                }
            }
            0x12 | 0x13 | 0x32 | 0x33 => {
                // 0x32 and 0x33 are the same code as 0x12 and 0x13.
                if let Some(i) = one.filter(|&i| self.things[i].flags & flag::BUSY == 0) {
                    let state = 0x1F + (o.code & 1);
                    self.things[i].state = state;
                    let q = self.ped_mut(i);
                    (q.after, q.quarry, q.object) = (state, o.a, o.b);
                }
            }
            0x14 | 0x34 => {
                for i in each {
                    if self.things[i].flags & flag::DOWN != 0 {
                        continue;
                    }
                    for (l, w) in self.ped_mut(i).levels.iter_mut().zip([o.a, o.b, o.c]) {
                        if w != 0xFFFF {
                            l.aim = low(w);
                        }
                    }
                }
            }
            0x16 => {
                if let Some(i) = one.filter(|&i| self.things[i].flags & flag::BUSY == 0) {
                    self.take_in_hand(i, Some(low(o.a)));
                }
            }
            0x36 => {
                // Whoever holds a spent weapon changes it for another of its type.
                for (i, _) in all {
                    let held = self.ped(i).in_hand;
                    if held < FIRST_WEAPON || self.things[i].state == 0x0A {
                        continue;
                    }
                    match self.weapon_at(held) {
                        Some((kind, ammo)) if ammo < 0 => self.take_in_hand(i, Some(kind)),
                        Some(_) => {}
                        None => self.stop(i, Why::Object(held)),
                    }
                }
            }
            0x18 | 0x38 => {
                if let Some(i) = one {
                    if self.takes_orders(i, ax) {
                        self.things[i].state = 0;
                    }
                    self.ped_mut(i).after = 0;
                }
            }
            0x19 | 0x39 => {
                for i in each {
                    let t = self.things[i];
                    // Not onto a tile numbered 2 (read in the layer z / 128).
                    if self.ped(i).vehicle != 0
                        && self.surface.tile_id(t.x, t.y, t.z as i32 / 128) != 2
                    {
                        self.things[i].state = 7;
                        self.things[i].flags &= !flag::BUSY;
                        self.ped_mut(i).after = 7;
                    }
                }
            }
            _ => {}
        }
        Outcome::Done
    }
}
