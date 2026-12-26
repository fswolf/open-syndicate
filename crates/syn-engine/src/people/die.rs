//! Dying: MAIN.EXE 0x33050 (state 0x18), 0x33090 (state 0x19) and 0x330F0
//! (state 0x1B).
//!
//! State 0x18 scatters the person's weapons on the ground, plays its animation
//! out and ends inactive (0x1A, the lying body). State 0x19 destroys the
//! weapons instead and ends in 0x1B, which after 100 ticks becomes 0x23
//! (remains; no handler). Both mark the attacker when they end.
//!
//! NOT kept: the kill counters at 0x60AF4..=0x60AFA. They count only kills by
//! the current player's four agents, found through the player record at
//! 0x5E551, which the engine does not have.

use crate::{
    surface::Mode,
    thing::{flag, state, Body, Why},
    World,
};

/// Weapon records in a mission: no chain of carried weapons can be longer.
const MAX_WEAPONS: usize = 512;

impl World {
    /// The person's weapons, first to last, with the chain taken off the
    /// person (+0x3A, +0x44 and the countdown +0x46 cleared). `None` after
    /// stopping the person if the chain runs into something that is not a
    /// live weapon — the original would carry on through that record.
    fn take_weapons(&mut self, i: usize) -> Option<Vec<usize>> {
        let p = self.ped_mut(i);
        let mut ptr = std::mem::take(&mut p.weapon);
        if ptr != 0 {
            (p.in_hand, p.firing) = (0, 0);
        }
        let mut chain = Vec::new();
        while ptr != 0 {
            let found = self.index_of(ptr).filter(|&j| !self.things[j].freed);
            match found.map(|j| (j, self.things[j].body)) {
                Some((j, Body::Weapon(w))) if chain.len() < MAX_WEAPONS => {
                    chain.push(j);
                    ptr = w.next;
                }
                _ => {
                    self.stop(i, Why::WeaponChain(ptr));
                    return None;
                }
            }
        }
        Some(chain)
    }

    /// 0x3A1D0: drop every weapon carried, each somewhere on the person's own
    /// tile or just off it, at ground height.
    fn drop_weapons(&mut self, i: usize) {
        let Some(chain) = self.take_weapons(i) else {
            return;
        };
        let t = self.things[i];
        for j in chain {
            if let Body::Weapon(w) = &mut self.things[j].body {
                (w.owner, w.next, w.holder) = (0, 0, 0);
            }
            self.things[j].flags &= !flag::OUT;
            // Offset inside the tile, moved by -100..=154 each way and pulled
            // back by 100 if that leaves the tile's 0..256.
            let mut scatter = |from: i16| {
                let v = (from & 0xFF) + self.rng.below(255) as i16 - 100;
                match v {
                    0x100.. => v - 100,
                    ..0 => v + 100,
                    _ => v,
                }
            };
            let (dx, dy) = (scatter(t.x), scatter(t.y));
            let x = (t.x as u16 & 0xFF00).wrapping_add(dx as u16) as i16;
            let y = (t.y as u16 & 0xFF00).wrapping_add(dy as u16) as i16;
            let z = self.surface.height(x, y, t.z, Mode::A, &self.parked());
            self.commit(j, x, y, z);
        }
    }

    /// 0x3A300: the person's weapons cease to exist (0x29270: out of their
    /// tile list, type byte 0).
    fn destroy_weapons(&mut self, i: usize) {
        let Some(chain) = self.take_weapons(i) else {
            return;
        };
        for j in chain {
            self.free(j);
        }
    }

    /// 0x315E0: the death is counted (`tallies`), and an attacker of kind 1, 2 or
    /// 0x10 is marked — bit 6 of +0x1C, or bit 1 of +0x1D if the victim is of
    /// kind 4 and the attacker is not.
    fn mark_attacker(&mut self, i: usize) {
        self.count_death(i);
        let (victim, attacker) = (self.ped(i).kind, self.ped(i).attacker);
        // An attacker pointer that is not a live person: the original marks
        // whatever record is there.
        let Some(a) = self
            .index_of(attacker)
            .filter(|&a| self.things[a].ped().is_some())
        else {
            return;
        };
        let k = &mut self.ped_mut(a).kind;
        if *k & 0x13 != 0 {
            *k |= if victim & 4 != 0 && *k & 4 == 0 {
                0x0200
            } else {
                0x0040
            };
        }
    }

    /// 0x33050, state 0x18.
    pub(crate) fn die(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        self.things[i].flags |= flag::BUSY;
        self.drop_weapons(i);
        if self.anim_advance(i) {
            self.things[i].state = state::INACTIVE;
            self.mark_attacker(i);
        }
    }

    /// 0x33090, state 0x19.
    pub(crate) fn die_burning(&mut self, i: usize) {
        self.things[i].flags |= flag::BUSY;
        self.destroy_weapons(i);
        if self.anim_advance(i) {
            self.things[i].state = 0x1B;
            self.ped_mut(i).counter = 100;
            self.mark_attacker(i);
        }
    }

    /// 0x330F0, state 0x1B: 100 ticks, then state 0x23.
    pub(crate) fn smoulder(&mut self, i: usize) {
        // AR 0x346FC.
        let revolt = self.edition.revolt();
        let p = self.ped_mut(i);
        p.speed = 0;
        if revolt {
            p.leader = 0;
        }
        p.counter = p.counter.wrapping_sub(1);
        if p.counter == 0 {
            self.things[i].state = 0x23;
        }
        self.things[i].flags |= flag::BUSY | flag::DOWN;
        self.anim_advance(i);
    }
}
