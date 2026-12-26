//! People noticing each other: MAIN.EXE 0x31DF0 (the list of people worth
//! noticing), 0x31830 (who reacts to them) and the states the reactions lead
//! into — 0x1C (an agent firing on its own, 0x33120), 0x1F (running away,
//! 0x33660), 0x22 (the warning, 0x33740) and 0x20 (going after someone,
//! 0x337B0).
//!
//! The list is made during one tick and used at the start of the next:
//! every person, after its state handler, is put on it by 0x31DF0 if it is
//! an agent, a policeman or a guard (kind bits 1..=3) and is armed or an
//! agent. 0x31830, the first thing in the people loop, then lets at most
//! eight people react — going round the first 256 people records from where
//! it stopped the last time (the word at 0x8010A, the second of a mission
//! file) — and empties the list.
//!
//! Who reacts, by kind (and only in the states 0, 2..=5, 0x0C, 0x10, 0x1D,
//! 0x28, 0x29, and for agents 0x0E and 0x0F):
//! * a human player's agent whose second level group is raised: fires on
//!   listed people of other players within reach (state 0x1C), or runs from
//!   them when it carries nothing;
//! * police (kind bit 2): warn a human player's agent with a weapon in hand
//!   (state 0x22), then go after it (0x20);
//! * guards (bit 3): the same for any human player's agent, armed or not;
//! * the others with bit 0 (civilians): run from anyone armed (0x1F).
//!
//! How far each of them notices is `Level::pull` of their third level group
//! on 0xA00 (guards 0x800): nobody notices anything with that group at rest.
//!
//! The police warning is a sound too (0x10360, sample 0x1C), spaced by the
//! countdown at 0x55302.

use crate::{
    math::{atan, dist, step_along},
    thing::{flag, kind, Body, Why},
    world::FIRST_WEAPON,
    World,
};

/// Bits of a list entry (the word at +2 of the original's 4-byte entries).
pub(crate) mod seen {
    /// Has a weapon that shoots in hand (0x3A0D0).
    pub const ARMED: u8 = 0x01;
    /// And is firing it (+0x46). Nothing reads this bit.
    pub const FIRING: u8 = 0x08;
    /// An agent of a human player.
    pub const AGENT: u8 = 0x10;
    /// An agent of a computer player (+0x1D bit 4). Nothing reads this bit.
    pub const COMPUTER: u8 = 0x20;
    /// Whoever reacts runs from this one, whatever else. 0x31830 tests it;
    /// 0x31DF0, the only code that writes entries, never sets it.
    pub const ALARM: u8 = 0x80;
}

/// One entry of the list at 0x60674 (count at 0x60AE8, at most 256).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Notable {
    /// Index in `things`.
    pub i: usize,
    pub flags: u8,
}

const COMPUTER_AGENT: u16 = 0x1000;
const POLICE: u16 = 0x0004;
const CIVILIAN: u16 = 0x0001;
const GUARD: u16 = 0x0008;

const FIRE_AT_WILL: u8 = 0x1C;
const FLEE: u8 = 0x1F;
const HUNT: u8 = 0x20;
const WARN: u8 = 0x22;
const WAIT: u8 = 0x0D;

impl World {
    /// `Level::pull` of group `g` as the callers use it: the low 16 bits of
    /// the quotient, sign-extended.
    pub(crate) fn pull(&self, i: usize, g: usize, n: u16) -> i32 {
        self.ped(i).levels[g].pull(n as i32) as i16 as i32
    }

    /// The type byte (+0x19) and the word at +0x14 of the record a weapon
    /// pointer leads to, read as the original reads them: of whatever is
    /// there. Pointer 0 lands in the first people record (its +0x17 and
    /// +0x12). `None` where the engine has no record at the pointer.
    pub(crate) fn weapon_fields(&self, ptr: u16) -> Option<(u8, i16)> {
        if ptr == 0 {
            let first = self.thing_at(crate::world::FIRST_PERSON)?;
            return Some(((first.ped()?.attacker >> 8) as u8, first.anim as i16));
        }
        self.weapon_at(ptr)
    }

    /// 0x3A0D0: does the person hold a weapon that shoots? `None` where the
    /// original would index its table with a byte from some other record.
    pub(crate) fn armed(&self, i: usize) -> Option<bool> {
        let ptr = self.ped(i).in_hand;
        if ptr < FIRST_WEAPON {
            return Some(false);
        }
        let kind = self.things[self.index_of(ptr)?].state;
        self.edition.shoots(kind)
    }

    /// 0x31DF0: put person `i` on the list if it is worth noticing. Leaves
    /// four times the list's length in eax (`left_in_ax`) unless it returns
    /// before looking at the weapon. (AR 0x333C0: nor anyone behind a clone
    /// shield, whose bit is never set in *Syndicate*.)
    pub(crate) fn list_notable(&mut self, i: usize) {
        let (t, p) = (self.things[i], *self.ped(i));
        if t.flags & (flag::DOWN | flag::CLONE) != 0
            || self.noticed.len() >= 0x100
            || p.kind & 0x0E == 0
            || p.leader != 0
        {
            return;
        }
        let Some(armed) = self.armed(i) else {
            self.stop(i, Why::Object(p.in_hand));
            return;
        };
        let mut flags = 0;
        if armed {
            flags |= seen::ARMED;
            if p.firing != 0 {
                flags |= seen::FIRING;
            }
        }
        if p.kind & COMPUTER_AGENT != 0 {
            flags |= seen::COMPUTER;
        } else if p.kind & kind::AGENT != 0 {
            flags |= seen::AGENT;
        }
        self.left_in_ax = 4 * self.noticed.len() as u16;
        if flags != 0 {
            self.noticed.push(Notable { i, flags });
        }
    }

    /// Make the list as the tick before would have left it, for a world taken
    /// from a copy of the original's mission buffer: the list is not in the
    /// buffer. It comes out as the original had it unless a weapon came
    /// into or left a listed person's hand after that person's turn in the
    /// tick (an order can do that), and but for the bit nothing reads.
    pub(crate) fn relist(&mut self) {
        self.noticed.clear();
        for i in 0..self.people {
            if !self.things[i].freed {
                self.list_notable(i);
            }
        }
    }

    /// 0x31830: let up to eight people react to the list, then empty it.
    pub(crate) fn notice(&mut self) {
        self.hush = self.hush.saturating_sub(1);
        let list = std::mem::take(&mut self.noticed);
        let (mut handled, mut looked) = (0, 0);
        while handled < 8 && looked < 0x100 && !list.is_empty() {
            looked += 1;
            // Beyond the people table the original reads other records as
            // people; their type byte is not 1, so nothing comes of it.
            if let Some(i) = self.person(self.watch as usize) {
                let (t, p) = (self.things[i], *self.ped(i));
                if p.kind & 0x30 == 0 && p.vehicle == 0 && t.flags & 0x109 == 0 && p.leader == 0 {
                    self.react(i, &list);
                    handled += 1;
                }
            }
            self.watch = self.watch.wrapping_add(1) & 0xFF;
        }
    }

    fn react(&mut self, i: usize, list: &[Notable]) {
        let k = self.ped(i).kind;
        match self.things[i].state {
            0x0E | 0x0F if k & kind::AGENT == 0 => return,
            0x00 | 0x02..=0x05 | 0x0C | 0x0E | 0x0F | 0x10 | 0x1D | 0x28 | 0x29 => {}
            _ => return,
        }
        if k & kind::AGENT != 0 && k & COMPUTER_AGENT == 0 {
            self.agent_reacts(i, list);
        } else if k & POLICE != 0 {
            self.agent_update(i);
            self.keeper_reacts(i, list, seen::ARMED | seen::AGENT, 0xA00, true);
        } else if k & CIVILIAN != 0 {
            self.agent_update(i);
            self.civilian_reacts(i, list);
        } else if k & GUARD != 0 {
            self.agent_update(i);
            self.keeper_reacts(i, list, seen::AGENT, 0x800, false);
        }
    }

    fn run_from(&mut self, i: usize, from: usize) {
        self.things[i].state = FLEE;
        self.ped_mut(i).quarry = self.things[from].ptr;
    }

    /// Distance on the map from person `i` to thing `j`, and the offsets.
    fn offset(&self, i: usize, j: usize) -> (u16, i16, i16) {
        self.offset_to(i, (self.things[j].x, self.things[j].y))
    }

    /// The same to a point.
    fn offset_to(&self, i: usize, (x, y): (i16, i16)) -> (u16, i16, i16) {
        let me = &self.things[i];
        let (dx, dy) = (x.wrapping_sub(me.x), y.wrapping_sub(me.y));
        (dist(dx, dy), dx, dy)
    }

    /// 0x318F4..0x31AE6: a human player's agent.
    fn agent_reacts(&mut self, i: usize, list: &[Notable]) {
        if self.pull(i, 1, 100) <= 0 {
            return;
        }
        let own = crate::hit::group_by_address(self.things[i].ptr);
        for e in list {
            if e.flags & seen::ALARM != 0 {
                self.run_from(i, e.i);
                return;
            }
            let (far, dx, dy) = self.offset(i, e.i);
            let other = self.things[e.i].ptr;
            if self.ped(e.i).leader != 0
                || far >= 0xE00
                || e.i == i
                || e.flags & (seen::ARMED | seen::AGENT) == 0
                || crate::hit::group_by_address(other) == own
            {
                continue;
            }
            // A weapon for this distance, unless one that is not spent is in hand.
            let held = self.ped(i).in_hand;
            let usable = held >= FIRST_WEAPON
                && match self.weapon_fields(held) {
                    Some((_, ammo)) => ammo >= 0,
                    None => return self.stop(i, Why::Object(held)),
                };
            if !usable {
                match self.pick_weapon(i, far, None) {
                    Ok(ptr) => self.ped_mut(i).in_hand = ptr,
                    Err(why) => return self.stop(i, why),
                }
            }
            let held = self.ped(i).in_hand;
            if held == 0 {
                continue;
            }
            let reach = self
                .weapon_fields(held)
                .and_then(|(kind, _)| self.edition.kinds().reach.get(kind as usize).copied());
            let Some(reach) = reach else {
                return self.stop(i, Why::Object(held));
            };
            let range = self.pull(i, 2, reach);
            if range as u32 <= far as u32 {
                continue;
            }
            match self.see(i, other, range as i16) {
                None => return self.stop(i, Why::Object(other)),
                Some(Some(met)) if met == other => {
                    let p = self.ped_mut(i);
                    (p.firing, p.counter) = (0, 3);
                    let t = &mut self.things[i];
                    (t.facing, t.state) = (atan(dx, dy) as u8, FIRE_AT_WILL);
                }
                Some(_) => {
                    if self.ped(i).weapon == 0 {
                        self.run_from(i, e.i);
                    }
                }
            }
        }
    }

    /// 0x31AE6..0x31C13 (police) and 0x31CBC..0x31DB3 (guards): warn someone
    /// whose entry has all of `wanted`, within 0xA00 and within the pull of
    /// the third level group on `sight` — or run, with no weapon to take in
    /// hand. Every entry is gone through, so the last one that fits stands.
    fn keeper_reacts(&mut self, i: usize, list: &[Notable], wanted: u8, sight: u16, police: bool) {
        for e in list {
            if e.flags & seen::ALARM != 0 {
                self.run_from(i, e.i);
                return;
            }
            let (far, ..) = self.offset(i, e.i);
            if far >= 0xA00 || e.i == i || e.flags & wanted != wanted {
                continue;
            }
            if (self.pull(i, 2, sight) as u32) < far as u32 {
                continue;
            }
            self.ped_mut(i).firing = 0;
            let held = match self.pick_weapon(i, 0, None) {
                Ok(ptr) => ptr,
                Err(why) => return self.stop(i, why),
            };
            self.ped_mut(i).in_hand = held;
            if held == 0 {
                self.run_from(i, e.i);
                continue;
            }
            let (wait, patience) = (
                self.ped(i).levels[0].pull(0x1E),
                self.ped(i).levels[0].pull(0x32),
            );
            let other = self.things[e.i].ptr;
            let p = self.ped_mut(i);
            p.quarry = other;
            p.object = (0x1E - wait) as u16;
            p.counter = patience as u16;
            self.things[i].state = WARN;
            if police && self.hush == 0 {
                // 0x10360(0x1C, person): the warning is heard.
                self.ask_at(crate::sound::sample::WARNING, i);
                self.hush = 0xC8;
            }
        }
    }

    /// 0x31C13..0x31CBC: run from the first armed entry near enough.
    fn civilian_reacts(&mut self, i: usize, list: &[Notable]) {
        for e in list {
            if e.flags & seen::ALARM != 0 {
                self.run_from(i, e.i);
                return;
            }
            let (far, ..) = self.offset(i, e.i);
            if far as i32 >= self.pull(i, 2, 0xA00) || e.i == i || e.flags & seen::ARMED == 0 {
                continue;
            }
            self.run_from(i, e.i);
            return;
        }
    }

    /// The person +0x2A points at, as the states below read it: any people
    /// record, in use or not. Anything else stops person `i`.
    fn quarry_of(&mut self, i: usize) -> Option<usize> {
        let ptr = self.ped(i).quarry;
        let j = self
            .index_of(ptr)
            .filter(|&j| self.things[j].ped().is_some());
        if j.is_none() {
            self.stop(i, Why::Object(ptr));
        }
        j
    }

    /// 0x316D0: the first person, in table order, that agent `i` can see
    /// within `range` and may fire at: not of its own eight records, armed or
    /// an agent, up and without a leader. (AR 0x32C70: an agent looks in only
    /// one pass out of four, by its number, and not at a clone shield.)
    fn foe_in_sight(&self, i: usize, range: i16) -> Option<usize> {
        let number = (self.things[i].ptr as usize).wrapping_sub(2) / 92;
        if self.edition.revolt() && number & 3 != self.passes as usize & 3 {
            return None;
        }
        let own = (self.things[i].ptr as usize / 92) & !7;
        (0..self.people).find(|&k| {
            let t = &self.things[k];
            let n = (t.ptr as usize).wrapping_sub(2) / 92;
            let Some(p) = t.ped().filter(|_| !t.freed) else {
                return false;
            };
            !(own..own + 8).contains(&n)
                && (p.in_hand != 0 || p.kind & kind::AGENT != 0)
                && t.flags & (0x109 | flag::CLONE) == 0
                && p.leader == 0
                && self.see(i, t.ptr, range) == Some(Some(t.ptr))
        })
    }

    /// 0x33120, state 0x1C: an agent with its second level group raised
    /// stands and fires at whoever of another side it can see, for the count
    /// in +0x42.
    pub(crate) fn fire_at_will(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let keen = self.pull(i, 1, 100);
        self.ped_mut(i).firing = 0;
        let held = self.ped(i).in_hand;
        // AR 0x34764: nor with what does not shoot at all.
        let idle = |w: &World| {
            let kind = w.weapon_fields(held).map(|f| f.0);
            w.edition.revolt() && kind.and_then(|k| w.edition.shoots(k)) == Some(false)
        };
        if held != 0 && !idle(self) {
            let Some((kind, ammo)) = self.weapon_fields(held) else {
                return self.stop(i, Why::Object(held));
            };
            if ammo < 0 {
                match self.pick_weapon(i, 0, None) {
                    Ok(ptr) if ptr == held => self.state_done(i),
                    Ok(ptr) => self.ped_mut(i).in_hand = ptr,
                    Err(why) => return self.stop(i, why),
                }
            }
            // The reach is that of the weapon that was in hand, in steps of
            // 256 (0x5E12E).
            let Some(&reach) = self.edition.kinds().reach.get(kind as usize) else {
                return self.stop(i, Why::Object(held));
            };
            let range = (self.ped(i).levels[2].pull((reach >> 8) as i32) << 8) as i16;
            if keen > 0 {
                if let Some(k) = self.foe_in_sight(i, range) {
                    let o = self.things[k];
                    self.shoot_at(i, (o.x, o.y, o.z.wrapping_add(0x80)));
                }
            }
        }
        self.anim_advance(i);
        if self.ped(i).counter == 0 {
            self.state_done(i);
        }
        let p = self.ped_mut(i);
        p.counter = p.counter.wrapping_sub(1);
        self.things[i].state = self.take_event(i);
    }

    /// 0x33660, state 0x1F: run from the person in +0x2A at speed 40, along
    /// a wall where the way is shut, until farther off than the pull of the
    /// third level group on 0xA00.
    pub(crate) fn flee(&mut self, i: usize) {
        let ptr = self.ped(i).quarry;
        if ptr == 0 {
            // The record read is then two bytes before the first person's.
            // Its type is that one's +0x16: 0, and there is nobody to run
            // from.
            let first = self
                .thing_at(crate::world::FIRST_PERSON)
                .and_then(|t| t.ped());
            if first.is_some_and(|p| p.attacker & 0xFF == 0) {
                return self.state_done(i);
            }
        } else {
            let Some(j) = self.quarry_of(i) else { return };
            if self.things[j].freed {
                return self.state_done(i);
            }
        }
        let Some(from) = self.place_of(ptr) else {
            return self.stop(i, Why::Object(ptr));
        };
        let (_, dx, dy) = self.offset_to(i, from);
        let away = (atan(dx, dy) as u8).wrapping_add(0x80);
        self.things[i].facing = away;
        self.ped_mut(i).speed = 0x28;
        (self.g.x, self.g.y) = step_along(self.g.x, self.g.y, away, 0x28);
        if self.step_or_refuse(i) {
            self.wander_refused(i, 0x32);
        }
        let far = self.place_of(ptr).map_or(0, |at| self.offset_to(i, at).0);
        if far as i32 > self.pull(i, 2, 0xA00) {
            self.state_done(i);
        }
        self.anim_advance(i);
        self.things[i].state = self.take_event(i);
    }

    /// 0x33740, state 0x22: face the person in +0x2A and count +0x2C down.
    /// When it is out — or at once, if that person has a weapon in hand — go
    /// after them.
    pub(crate) fn warn(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let Some(j) = self.quarry_of(i) else { return };
        if self.ped(i).object == 0 || self.ped(j).in_hand != 0 {
            self.things[i].state = HUNT;
            return;
        }
        let (_, dx, dy) = self.offset(i, j);
        self.things[i].facing = atan(dx, dy) as u8;
        let p = self.ped_mut(i);
        p.object = p.object.wrapping_sub(1);
        self.things[i].state = self.take_event(i);
    }

    /// One step of the person's own speed along `heading` (0x30180, 0x29390,
    /// 0x2FC70). True when it was refused.
    fn stride(&mut self, i: usize, heading: u8) -> bool {
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        (self.g.x, self.g.y) = step_along(self.g.x, self.g.y, heading, speed as i32);
        self.step_or_refuse(i)
    }

    /// The count for the wait that follows a shot or ends the chase:
    /// 50 less the pull of the first level group on 50.
    fn pause(&self, i: usize) -> u16 {
        (0x32 - self.ped(i).levels[0].pull(0x32)) as u16
    }

    /// 0x337B0, state 0x20: go after the person in +0x2A. Take the best
    /// weapon in hand; nearer than 128, step back; with the quarry (or the
    /// vehicle it is in) in sight within the weapon's reach, fire and wait;
    /// else close in to 768. +0x42 counts the chase down — at -1 (no weapon
    /// carried, quarry down, or 256 or more above or below) it ends in a wait.
    pub(crate) fn hunt(&mut self, i: usize) {
        let Some(j) = self.quarry_of(i) else { return };
        let (o, quarry) = (self.things[j], *self.ped(j));
        let (_, dx, dy) = self.offset(i, j);
        let facing = atan(dx, dy) as u8;
        self.things[i].facing = facing;
        self.ped_mut(i).firing = 0;
        let rise = (o.z as i32 - self.things[i].z as i32).abs();
        if self.ped(i).weapon == 0 || o.flags & flag::DOWN != 0 || rise >= 0x100 {
            self.ped_mut(i).counter = 0xFFFF;
        }
        let held = match self.pick_weapon(i, 0, None) {
            Ok(ptr) => ptr,
            Err(why) => return self.stop(i, why),
        };
        self.ped_mut(i).in_hand = held;
        let Some((kind, ammo)) = self.weapon_fields(held) else {
            return self.stop(i, Why::Object(held));
        };
        if ammo < 0 {
            let p = self.ped_mut(i);
            (p.in_hand, p.firing) = (0, 0);
            self.things[i].state = FLEE;
        }
        // What to get near and fire at: the quarry, or the vehicle at the
        // end of its +0x24 chain.
        let mut mark = j;
        if quarry.vehicle != 0 {
            let mut at = quarry.vehicle;
            let mut hops = 0;
            mark = loop {
                let k = self.index_of(at).filter(|&k| !self.things[k].freed);
                match k.map(|k| (k, self.things[k].body)) {
                    Some((k, Body::Car(_))) => break k,
                    // The original uses a register it has not set when the
                    // chain ends at a person on foot.
                    Some((_, Body::Ped(p))) if p.vehicle == 0 => {
                        return self.stop(i, Why::Uninitialised)
                    }
                    Some((_, Body::Ped(p))) if hops < self.people => {
                        (at, hops) = (p.vehicle, hops + 1);
                    }
                    // Anything else it looks at for ever.
                    _ => return self.stop(i, Why::Hang),
                }
            };
        }
        let m = self.things[mark];
        let (far, ..) = self.offset(i, mark);
        if far < 0x80 {
            self.stride(i, facing.wrapping_add(0x80));
        } else {
            let Some(&reach) = self.edition.kinds().reach.get(kind as usize) else {
                return self.stop(i, Why::Object(held));
            };
            let range = self.pull(i, 2, reach) as i16;
            let in_sight = if mark == j {
                self.see(i, m.ptr, range).map(|met| met.is_some())
            } else {
                self.clear_to(i, m.ptr, range)
            };
            match in_sight {
                None => return self.stop(i, Why::Object(m.ptr)),
                Some(true) => {
                    // Not at someone on foot holding a weapon of type 0x11;
                    // in *American Revolt* (AR 0x34F79, 0x350B7) not at
                    // someone behind a clone shield, on foot or not.
                    if self.edition.revolt() {
                        if o.flags & flag::CLONE != 0 {
                            return;
                        }
                    } else if mark == j && quarry.in_hand != 0 {
                        match self.type_at(quarry.in_hand) {
                            None => return self.stop(i, Why::Object(quarry.in_hand)),
                            Some(0x11) => return,
                            Some(_) => {}
                        }
                    }
                    self.shoot_at(i, (m.x, m.y, m.z.wrapping_add(0x80)));
                    let pause = self.pause(i);
                    let p = self.ped_mut(i);
                    (p.after, p.object) = (WAIT, pause);
                    return;
                }
                Some(false) if far < 0x300 => return self.hunt_end(i),
                Some(false) => {
                    if self.stride(i, facing) {
                        self.wander_refused(i, 0x0A);
                    }
                }
            }
        }
        self.anim_advance(i);
        self.hunt_end(i);
    }

    /// 0x33AF8: the chase count, then the pending event.
    fn hunt_end(&mut self, i: usize) {
        let left = self.ped(i).counter as i16;
        if left < 0 {
            self.ped_mut(i).object = self.pause(i);
            self.things[i].state = WAIT;
        } else if left > 0 {
            self.ped_mut(i).counter = left as u16 - 1;
        }
        self.things[i].state = self.take_event(i);
    }
}
