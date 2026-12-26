//! What an event does to a person: the states `take_event` (0x30600) hands
//! out, and the two they lead to.
//!
//! * 0x13 (event bit 0: hit by a vehicle) and 0x15 (bit 7): take damage and
//!   are thrown the way the blow was going;
//! * 0x12 (bit 6): thrown away from the attacker (+0x16), no damage here;
//! * 0x16: flying — each tick a shorter step, until the animation ends;
//! * 0x14 (bit 3): take damage, then 0x17: run about for a while;
//! * 0x11 (bit 4): when the animation ends, take damage.
//!
//! Damage depends on the chest upgrade (+0x3C bits 5..=6; none if +0x1D bit 4
//! is set): without one most blows kill outright. Health below zero ends in
//! state 0x18 or 0x19, the two ways of dying (`die`).

use crate::{
    math::{atan, step_along},
    thing::{flag, Ped, Why},
    World,
};

const THROWN: u8 = 0x16;
const RUNNING: u8 = 0x17;
const DYING: u8 = 0x18;
const DYING_OTHER: u8 = 0x19;
const SETTLED: u16 = !(flag::MAY_DROP | flag::BUSY);

/// Chest upgrade level 0..=3 as the damage code reads it.
fn armour(p: &Ped) -> usize {
    if p.kind & 0x1000 != 0 {
        0
    } else {
        (p.mods as usize & 0x60) >> 5
    }
}

impl World {
    fn health(&self, i: usize) -> i16 {
        self.ped(i).health as i16
    }

    /// Take `loss[armour]` health; `None` kills outright (health = -1).
    fn wound(&mut self, i: usize, loss: [Option<u16>; 4]) {
        let p = self.ped_mut(i);
        p.health = match loss[armour(p)] {
            Some(n) => p.health.wrapping_sub(n),
            None => 0xFFFF,
        };
    }

    /// 0x32F60 (state 0x13, speed 160) and 0x32EA0 (state 0x15, speed 140).
    pub(crate) fn knocked(&mut self, i: usize, speed: u8) {
        self.things[i].state = THROWN;
        self.things[i].facing = self.ped(i).saved_facing;
        self.ped_mut(i).speed = speed;
        // AR 0x34580: a rocket's blast (160) kills whatever the armour; AR
        // 0x344C0: the other takes more than it did.
        match (self.edition.revolt(), speed) {
            (false, _) => self.wound(i, [None, None, Some(8), Some(4)]),
            (true, 0xA0) => self.wound(i, [None; 4]),
            (true, _) => self.wound(i, [None, None, Some(12), Some(8)]),
        }
        self.thrown(i);
    }

    /// 0x32F00, state 0x12: thrown away from the attacker at speed 84.
    pub(crate) fn pushed(&mut self, i: usize) {
        if self.health(i) < 0 {
            self.things[i].flags |= flag::BUSY | flag::DOWN;
        }
        let attacker = self.ped(i).attacker;
        let Some((x, y)) = self.place_of(attacker) else {
            return self.stop(i, Why::Object(attacker));
        };
        let t = &mut self.things[i];
        t.state = THROWN;
        t.facing = atan(t.x.wrapping_sub(x), t.y.wrapping_sub(y)) as u8;
        let p = self.ped_mut(i);
        (p.speed, p.firing) = (0x54, 0);
        self.thrown(i);
    }

    /// 0x32DC0, state 0x16: fly along the heading — the speed plus a random
    /// bit this tick, half the speed next tick. A drop of more than 64 costs a
    /// point of health. When the animation ends: dead if health is below zero,
    /// otherwise up again, facing back the way it came.
    pub(crate) fn thrown(&mut self, i: usize) {
        self.things[i].flags |= flag::MAY_DROP;
        let speed = self.ped(i).speed;
        if speed == 0 {
            // The original asks for a random number below 0: a division by zero.
            return self.stop(i, Why::DivideByZero);
        }
        let far = (self.rng.below(speed as u16) as i32 + 2) / 2 + speed as i32;
        let g = self.g;
        (self.g.x, self.g.y) = step_along(g.x, g.y, self.things[i].facing, far);
        self.ped_mut(i).speed = ((speed as u16 + 2) / 2) as u8;
        self.step_or_refuse(i);
        if self.g.dz < -0x40 {
            let p = self.ped_mut(i);
            p.health = p.health.wrapping_sub(1);
        }
        if self.anim_advance(i) {
            if self.health(i) < 0 {
                self.things[i].state = DYING;
            } else {
                let t = &mut self.things[i];
                t.state = THROWN;
                t.facing = t.facing.wrapping_add(0x80);
                t.flags &= SETTLED;
                self.ped_mut(i).saved_facing = self.things[i].facing;
                self.state_done(i);
            }
        }
        self.things[i].state = self.take_event(i);
    }

    /// 0x32CE0, state 0x14: take damage, then run about — for 41 ticks and
    /// then die if that killed, for 3 ticks otherwise.
    pub(crate) fn scorched(&mut self, i: usize) {
        self.wound(i, [None, Some(8), Some(4), Some(2)]);
        self.ped_mut(i).counter = if self.health(i) < 0 { 0x28 } else { 2 };
        self.things[i].state = RUNNING;
        self.run_about(i);
    }

    /// 0x32C10, state 0x17: run with the heading jumping about by up to 7
    /// either way a tick, the first level group's aim pushed up by 6 a tick.
    pub(crate) fn run_about(&mut self, i: usize) {
        self.things[i].flags |= flag::MAY_DROP;
        let p = self.ped_mut(i);
        let left = p.counter as i16;
        p.counter = p.counter.wrapping_sub(1);
        if left < 0 {
            if self.health(i) < 0 {
                self.things[i].state = DYING_OTHER;
            } else {
                self.things[i].flags &= SETTLED;
                self.state_done(i);
            }
            return;
        }
        let swerve = (self.rng.below(15) as u8).wrapping_sub(7);
        let t = &mut self.things[i];
        t.facing = t.facing.wrapping_add(swerve);
        let facing = t.facing;
        let p = self.ped_mut(i);
        p.levels[0].aim = p.levels[0].aim.saturating_add(6);
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        let g = self.g;
        (self.g.x, self.g.y) = step_along(g.x, g.y, facing, speed as i32);
        self.step_or_refuse(i);
        self.anim_advance(i);
    }

    /// 0x32FC0, state 0x11: when the animation ends, take damage; dead goes
    /// to state 0x19, alive carries on.
    pub(crate) fn stricken(&mut self, i: usize) {
        if !self.anim_advance(i) {
            return;
        }
        self.wound(i, [None, None, Some(8), Some(4)]);
        if self.health(i) < 0 {
            self.things[i].state = DYING_OTHER;
            self.things[i].flags |= flag::BUSY | flag::DOWN | flag::OUT;
        } else {
            self.things[i].flags &= SETTLED;
            self.state_done(i);
        }
    }
}
