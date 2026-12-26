//! Going to an object and getting into a vehicle: MAIN.EXE 0x321C0 (states
//! 0x04 and 0x05) and 0x32300 (state 0x06).
//!
//! Also getting out (0x32480, state 0x07) and riding as a passenger (0x32560,
//! state 0x08). Riders form a chain: the vehicle's +0x1C is the driver, each
//! rider's +0x22 the next one, and each passenger's +0x24 the rider before it.

use super::avoid::reach;
use crate::{
    thing::{flag, state, Body, Why},
    World,
};

/// People records in a mission: no chain of riders can be longer.
const MAX_RIDERS: usize = 256;

impl World {
    /// Give up on the current state: 0x30250 with the state itself pending,
    /// which makes it pick the next one afresh.
    fn give_up(&mut self, i: usize) {
        self.ped_mut(i).after = self.things[i].state;
        self.state_done(i);
    }

    /// Has this person a leader (+0x20) who is not in a vehicle?
    fn leader_on_foot(&self, i: usize) -> bool {
        let leader = self.ped(i).leader;
        // A leader pointer that is not a live person reads another record's
        // +0x24 in the original; here such a leader counts as in a vehicle.
        leader != 0
            && self
                .thing_at(leader)
                .and_then(|l| l.ped())
                .is_some_and(|l| l.vehicle == 0)
    }

    /// 0x321C0: head for the object in +0x2C — on foot, or driving if already
    /// in a vehicle. Arriving within 128 of a vehicle ends the state.
    pub(crate) fn go_to_object(&mut self, i: usize) {
        let p = *self.ped(i);
        let Some(obj) = self.seen_at(p.object) else {
            return self.stop(i, Why::Object(p.object));
        };
        if obj.flags & flag::DOWN != 0 || (p.after == 0x06 && self.leader_on_foot(i)) {
            return self.give_up(i);
        }
        self.ped_mut(i).target = obj.at;
        let g = self.g;
        if obj.car && reach(obj.at.0.wrapping_sub(g.x), obj.at.1.wrapping_sub(g.y)) < 0x80 {
            return self.state_done(i);
        }
        let car = self
            .index_of(p.vehicle)
            .filter(|&c| matches!(self.things[c].body, Body::Car(_)));
        match car {
            Some(car) => self.drive(i, car),
            None => self.step_toward_target(i),
        }
    }

    /// 0x32300: get into the vehicle in +0x2C. Too far (128 across, or 128 up
    /// or down): go back to walking there. An empty vehicle makes the person
    /// its driver, with the vehicle's top speed; an occupied one, or a train,
    /// makes it a passenger (state 0x08) at the end of the chain of riders.
    pub(crate) fn get_in(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let (t, p) = (self.things[i], *self.ped(i));
        if self.leader_on_foot(i) || p.vehicle != 0 {
            return self.give_up(i);
        }
        let Some(seen) = self.seen_at(p.object) else {
            return self.stop(i, Why::Object(p.object));
        };
        // Nothing says +0x2C is a vehicle (see `pick_up`). The distance and
        // the flag are read the same from any record; past them the original
        // takes the record's +0x1C for the driver, and a weapon or a person
        // found there cannot be followed.
        let (x, y, z) = seen.at;
        if reach(x.wrapping_sub(t.x), y.wrapping_sub(t.y)) >= 0x80
            || (t.z as i32 - z as i32).abs() > 0x80
        {
            self.things[i].state = 0x05;
            self.ped_mut(i).after = 0x06;
            return;
        }
        if seen.flags & flag::DOWN != 0 {
            return self.give_up(i);
        }
        let Some(ci) = self.index_of(p.object) else {
            return self.stop(i, Why::Object(p.object));
        };
        let vehicle = self.things[ci];
        self.ped_mut(i).event = 0;
        let Body::Car(car) = vehicle.body else {
            return self.stop(i, Why::Object(p.object));
        };
        let passenger = if car.driver != 0 {
            // Find the last rider, starting from the driver.
            let (mut last, mut hops) = (car.driver, 0);
            loop {
                let next = match self.thing_at(last).and_then(|r| r.ped()) {
                    Some(r) if hops < MAX_RIDERS => r.next_rider,
                    // The original follows +0x22 of whatever it finds, without end.
                    _ => return self.stop(i, Why::Object(last)),
                };
                if next == 0 {
                    break;
                }
                (last, hops) = (next, hops + 1);
            }
            let li = self.index_of(last).expect("checked above");
            self.ped_mut(li).next_rider = t.ptr;
            self.ped_mut(i).vehicle = last;
            true
        } else {
            if let Body::Car(c) = &mut self.things[ci].body {
                c.driver = t.ptr;
            }
            self.ped_mut(i).vehicle = vehicle.ptr;
            // AR 0x33A59 goes by whether it is coupled to another, not by
            // what it is: only a train's hind parts are not driven.
            match self.edition.revolt() {
                true => car.follows != 0,
                false => matches!(vehicle.state, 0x09 | 0x0A),
            }
        };
        self.ped_mut(i).next_rider = 0;
        if passenger {
            self.things[i].state = 0x08;
            self.things[i].flags |= flag::BUSY;
        } else {
            self.ped_mut(i).base_speed = car.top_speed;
            self.state_done(i);
        }
        self.things[i].flags |= flag::OUT;
        let p = self.ped_mut(i);
        (p.speed, p.chose_at) = (0, (vehicle.x, vehicle.y));
        self.commit(i, vehicle.x, vehicle.y, t.z);
    }

    /// 0x32480: get out. The person is unhooked from the chain of riders (a
    /// driver hands the vehicle to the next rider), gets its own top speed
    /// back, and steps out one unit along x and y.
    pub(crate) fn get_out(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let (t, p) = (self.things[i], *self.ped(i));
        if p.vehicle == 0 {
            return self.give_up(i);
        }
        let Some(before) = self.index_of(p.vehicle) else {
            return self.stop(i, Why::Object(p.vehicle));
        };
        // The next rider, if any, now hangs off whatever this one hung off.
        if p.next_rider != 0 {
            match self
                .index_of(p.next_rider)
                .filter(|&n| self.things[n].ped().is_some())
            {
                Some(next) => self.ped_mut(next).vehicle = p.vehicle,
                None => return self.stop(i, Why::Object(p.next_rider)),
            }
        }
        match &mut self.things[before].body {
            Body::Car(c) => c.driver = p.next_rider,
            Body::Ped(q) => q.next_rider = p.next_rider,
            // The original writes +0x22 of whatever record this is.
            _ => return self.stop(i, Why::Object(p.vehicle)),
        }
        let q = self.ped_mut(i);
        (q.event, q.base_speed, q.vehicle, q.next_rider, q.speed) = (0, q.own_speed, 0, 0, 0);
        self.things[i].flags &= !flag::OUT;
        self.commit(i, t.x.wrapping_add(1), t.y.wrapping_add(1), t.z);
        self.state_done(i);
    }

    /// 0x32560: ride as a passenger. Get out if the leader is on foot (unless
    /// standing on tile 2), or when the train has moved since boarding and has
    /// stopped. A passenger who finds itself first in a vehicle that is not a
    /// train takes it over. Otherwise stay on the vehicle's spot.
    pub(crate) fn ride(&mut self, i: usize) {
        let q = self.ped_mut(i);
        (q.speed, q.event) = (0, 0);
        let (t, p) = (self.things[i], *self.ped(i));
        if self.leader_on_foot(i) && self.surface.tile_id(t.x, t.y, t.z as i32 / 128) != 2 {
            self.things[i].state = state::GET_OUT;
            self.things[i].flags &= !flag::BUSY;
            self.ped_mut(i).after = state::FOLLOW_LEADER;
            return;
        }
        let before = self.thing_at(p.vehicle).copied();
        if let Some((v, Body::Car(c))) = before.map(|v| (v, v.body)) {
            let train = match self.edition.revolt() {
                true => c.follows != 0,
                false => matches!(v.state, 0x09 | 0x0A),
            };
            if train && p.chose_at != (v.x, v.y) {
                if c.follows == 0 {
                    return self.stop(i, Why::Uninitialised);
                }
                // The leading vehicle of the train: follow the couplings (+0x20).
                let (mut head, mut lead) = (v, c);
                for _ in 0..64 {
                    match self.thing_at(lead.follows).map(|h| (*h, h.body)) {
                        Some((h, Body::Car(hc))) if lead.follows != 0 => (head, lead) = (h, hc),
                        _ => break,
                    }
                }
                let stopped = self
                    .thing_at(lead.driver)
                    .and_then(|d| d.ped())
                    .is_some_and(|d| d.speed == 0);
                if lead.driver != 0 && stopped {
                    // Face across the train.
                    self.things[i].facing = if matches!(head.facing, 0x00 | 0x80) {
                        0x40
                    } else {
                        0x00
                    };
                    self.ped_mut(i).after = state::GET_OUT;
                    return self.state_done(i);
                }
            }
            if !train {
                self.ped_mut(i).base_speed = c.top_speed;
                self.things[i].flags &= !flag::BUSY;
                return self.give_up(i);
            }
        }
        // Stay with the vehicle: go back along the riders to the first vehicle.
        let (mut at, mut hops) = (before, 0);
        while let Some(r) = at {
            match r.body {
                Body::Ped(rp) if rp.vehicle != 0 && hops < MAX_RIDERS => {
                    (at, hops) = (self.thing_at(rp.vehicle).copied(), hops + 1);
                }
                _ => break,
            }
        }
        match at {
            Some(spot) => self.commit(i, spot.x, spot.y, spot.z),
            // +0x24 is 0 or dangling: the original reads a record that is not one.
            None => self.stop(i, Why::Object(p.vehicle)),
        }
    }
}
