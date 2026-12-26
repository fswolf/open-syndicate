//! The per-tick update of vehicles: MAIN.EXE 0x39890, the last thing in a tick.
//!
//! A vehicle does not move itself here. A coupled one (+0x20) is put at its
//! leader's position plus an offset; an uncoupled one is moved by its driver,
//! from the people loop (0x37110, `people::drive`). What this loop does is run the
//! vehicle's state — sound, burning or wrecked, in groups of four states per
//! kind of vehicle — and choose its animation from state and heading.
//!
//! All of it is ported: coupling, the state table, the sound states with the
//! explosion and the damage (0x395D0, 0x39530), the burning states (0x39730,
//! 0x394E0), the wrecked states, the animation choice. Left out: the points
//! a burnt-out vehicle adds to [0x60AF0] when one of the local player's four
//! agents did it (nothing reads that sum).

use crate::{
    math::dir_of,
    thing::{flag, kind, Body, Car, Status, Why},
    World,
};

/// How a state's animation depends on the heading.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Turn {
    /// base + direction 0..8
    Eight(u16),
    /// base + quarter 0..4
    Four(u16),
    /// Trains: one base per body variant (+0x0E = 0, 1, 2), + half-turn bit.
    Train([u16; 3]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// 0x39660; the argument is the state to enter when health runs out.
    Sound(u8),
    /// 0x39730.
    Burning,
    /// 0x29290 only.
    Wreck,
    /// No call.
    Still,
}

/// The stubs behind the jump table at 0x397D8. States not listed do nothing.
fn rule(state: u8) -> Option<(Phase, Turn)> {
    use Phase::*;
    use Turn::*;
    Some(match state {
        0x01 | 0x02 => (Sound(0x03), Eight(0x190)),
        0x03 => (Burning, Four(0x198)),
        0x04 => (Wreck, Four(0x19C)),
        0x05 | 0x06 => (Sound(0x07), Four(0x1A0)),
        0x07 => (Burning, Four(0x1A4)),
        0x08 => (Wreck, Four(0x1A8)),
        0x09 | 0x0A => (Sound(0x0B), Train([0x1AC, 0x1B2, 0x1B8])),
        0x0B => (Burning, Train([0x1AE, 0x1B4, 0x1BA])),
        0x0C => (Wreck, Train([0x1B0, 0x1B6, 0x1BC])),
        0x0D | 0x0E => (Sound(0x0F), Eight(0x1BE)),
        0x0F => (Burning, Four(0x1C6)),
        0x10 => (Still, Four(0x1CA)),
        0x11 | 0x12 => (Sound(0x13), Eight(0x206)),
        0x13 => (Burning, Four(0x20E)),
        0x14 => (Wreck, Four(0x212)),
        0x1C | 0x1D => (Sound(0x1E), Eight(0x216)),
        0x1E => (Burning, Four(0x21E)),
        0x1F => (Still, Four(0x222)),
        0x24 | 0x25 => (Sound(0x26), Eight(0x1D6)),
        0x26 => (Burning, Four(0x1DE)),
        0x27 => (Wreck, Four(0x1E2)),
        0x28 | 0x29 => (Sound(0x2A), Eight(0x1EE)),
        0x2A => (Burning, Four(0x1F6)),
        0x2B => (Wreck, Four(0x1FA)),
        _ => return None,
    })
}

impl World {
    fn car(&self, i: usize) -> &Car {
        match &self.things[i].body {
            Body::Car(c) => c,
            _ => unreachable!("thing {i} is not a vehicle"),
        }
    }

    fn car_mut(&mut self, i: usize) -> &mut Car {
        match &mut self.things[i].body {
            Body::Car(c) => c,
            _ => unreachable!("thing {i} is not a vehicle"),
        }
    }

    fn stop_car(&mut self, i: usize, why: Why) {
        self.car_mut(i).status = Status::Stopped(why);
    }

    /// The animation the loop would give vehicle `i` in its present state and
    /// heading; `None` where it leaves the animation alone.
    pub fn vehicle_animation(&self, i: usize) -> Option<u16> {
        self.animation_in(i, self.things[i].state)
    }

    /// Is a thing a vehicle that burns?
    pub(crate) fn burns(&self, i: usize) -> bool {
        matches!(rule(self.things[i].state), Some((Phase::Burning, _)))
    }

    /// The same for a given state: the loop picks the animation by the state
    /// the vehicle was in when its turn began, even if the handler changed it.
    fn animation_in(&self, i: usize, state: u8) -> Option<u16> {
        let t = &self.things[i];
        let Body::Car(car) = t.body else { return None };
        let f = t.facing as u16;
        Some(match rule(state)?.1 {
            Turn::Eight(base) => base + dir_of(t.facing),
            Turn::Four(base) => base + (((f + 0x20) >> 6) & 3),
            Turn::Train(bases) => *bases.get(car.variant as usize)? + (((f + 0x20) >> 6) & 1),
        })
    }

    pub(crate) fn update_vehicles(&mut self) {
        for i in self.people..self.people + self.cars {
            if self.car(i).status != Status::Ok {
                continue;
            }
            let car = *self.car(i);
            if car.follows != 0 {
                let Some(lead) = self.thing_at(car.follows).copied() else {
                    self.stop_car(i, Why::Coupling(car.follows));
                    continue;
                };
                self.g.x = lead.x.wrapping_add(car.offset.0);
                self.g.y = lead.y.wrapping_add(car.offset.1);
                self.g.z = lead.z.wrapping_add(car.offset.2);
                self.commit(i, self.g.x, self.g.y, self.g.z);
            } else {
                let t = self.things[i];
                (self.g.x, self.g.y, self.g.z) = (t.x, t.y, t.z);
            }
            // Above 0x2B, and for the states without a rule, nothing is called
            // and the animation is left alone.
            let entered = self.things[i].state;
            let Some((phase, _)) = rule(entered) else {
                continue;
            };
            match phase {
                Phase::Sound(next) => self.sound(i, next),
                Phase::Burning => self.burning(i),
                Phase::Wreck => {
                    self.anim_advance(i);
                }
                Phase::Still => {}
            }
            if self.car(i).status != Status::Ok {
                continue;
            }
            if let Some(anim) = self.animation_in(i, entered) {
                self.show(i, anim);
            }
        }
    }

    /// 0x39660: a vehicle that is not burning or wrecked.
    fn sound(&mut self, i: usize, next: u8) {
        let car = *self.car(i);
        if car.health < 0 {
            // It blows up: a blast (effect state 0x0D) one unit along x and y,
            // if a record is free. The blast's +0x1C is not set here.
            self.car_mut(i).health = 100;
            let t = &mut self.things[i];
            t.state = next;
            t.flags |= flag::DOWN | flag::BUSY;
            let at = (t.x.wrapping_add(1), t.y.wrapping_add(1), t.z);
            if let Some(e) = self.make_effect(at) {
                self.things[e].state = 0x0D;
            }
            return;
        }
        // A moving vehicle hits what is around it — always for a train or the
        // second kind of vehicle, otherwise only with an agent driving: event
        // bit 0 to everything in a box 240 square and 256 high on its position.
        let hits = self
            .thing_at(car.driver)
            .and_then(|d| d.ped())
            .is_some_and(|d| {
                (d.kind & kind::AGENT != 0 || matches!(next, 0x07 | 0x0B)) && d.speed >= 0x20
            });
        if car.driver != 0 && hits {
            let g = self.g;
            self.area_hit(i, (g.x, g.y, g.z), (0xF0, 0xF0, 0x100), 1);
        }
        let t = &mut self.things[i];
        t.facing = t.facing.wrapping_add(0x20) & 0xC0;
        self.anim_advance(i);
        // 0x395D0: take pending damage, unless the vehicle is already down.
        if self.things[i].flags & flag::DOWN != 0 || car.event == 0 {
            return;
        }
        // Nothing from its own driver — nor, with nobody at the wheel, from
        // nobody (both words 0). The first bit found counts: fire -10, beam
        // or blast -300, a bullet nothing; each alarms the riders.
        if car.driver != car.attacker {
            let loss = [(0x08, 10), (0x10, 300), (0x80, 300), (0x40, 0)]
                .into_iter()
                .find(|&(bit, _)| car.event & bit != 0);
            if let Some((_, n)) = loss {
                let c = self.car_mut(i);
                c.health = c.health.wrapping_sub(n);
                self.alarm_riders(i);
            }
        }
        self.car_mut(i).event &= 0x0200;
    }

    /// 0x39730: burning. The count (+0x14, 100 when it blew up) runs down and
    /// below zero the wreck's state follows; all the while the vehicle is down
    /// and whoever is at the wheel is thrown out alight.
    fn burning(&mut self, i: usize) {
        let c = self.car_mut(i);
        c.health = c.health.wrapping_sub(1);
        if c.health < 0 {
            // (Here the original scores for the local player's agents.)
            self.things[i].state += 1;
        }
        self.things[i].flags |= flag::DOWN | flag::BUSY;
        self.anim_advance(i);
        self.throw_out(i);
    }

    /// The person a rider pointer names; anything else stops the vehicle (the
    /// original writes into whatever record is there).
    fn rider(&mut self, i: usize, ptr: u16) -> Option<usize> {
        let r = self
            .index_of(ptr)
            .filter(|&r| self.things[r].ped().is_some());
        if r.is_none() {
            self.stop_car(i, Why::Object(ptr));
        }
        r
    }

    /// 0x394E0: the driver gets out (0x32480), blames the vehicle's attacker
    /// and burns (state 0x14, flag bit 3). The loop then goes on along the
    /// person's +0x22 — which getting out has just cleared, so it is one a
    /// tick: the next rider has been handed the wheel and follows next tick.
    fn throw_out(&mut self, i: usize) {
        let mut ptr = self.car(i).driver;
        for _ in 0..self.things.len() {
            if ptr == 0 {
                return;
            }
            let Some(r) = self.rider(i, ptr) else { return };
            self.get_out(r);
            let attacker = self.car(i).attacker;
            self.ped_mut(r).attacker = attacker;
            self.things[r].state = 0x14;
            self.things[r].flags |= flag::BUSY;
            ptr = self.ped(r).next_rider;
        }
        self.stop_car(i, Why::Hang);
    }

    /// 0x39530, on damage to a vehicle that is not of the second kind (states
    /// 5, 6): the first rider without a leader who is a passer-by (kind bit 0)
    /// gets out and runs from the attacker (state 0x1F), or who is police or a
    /// guard (bits 2, 3) gets out and goes after it (0x20) — with the aim and
    /// the forced value of all three level groups at 0xFF. Riders it passes
    /// over are followed along +0x22; the one that gets out ends the walk, as
    /// in 0x394E0.
    fn alarm_riders(&mut self, i: usize) {
        if matches!(self.things[i].state, 0x05 | 0x06) {
            return;
        }
        let mut ptr = self.car(i).driver;
        for _ in 0..self.things.len() {
            if ptr == 0 {
                return;
            }
            let Some(r) = self.rider(i, ptr) else { return };
            let p = *self.ped(r);
            let to = match p.kind as u8 {
                _ if p.leader != 0 => None,
                k if k & 0x01 != 0 => Some(0x1Fu8),
                k if k & 0x0C != 0 => Some(0x20),
                _ => None,
            };
            if let Some(to) = to {
                self.get_out(r);
                self.things[r].state = to;
                let attacker = self.car(i).attacker;
                let q = self.ped_mut(r);
                q.after = to;
                for l in &mut q.levels {
                    (l.aim, l.forced) = (0xFF, 0xFF);
                }
                q.quarry = attacker;
            }
            ptr = self.ped(r).next_rider;
        }
        self.stop_car(i, Why::Hang);
    }
}
