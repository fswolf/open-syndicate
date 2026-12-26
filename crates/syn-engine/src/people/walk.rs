//! MAIN.EXE 0x32130, states 0x02 and 0x03: walk to the target (+0x2E, +0x30).

use crate::{
    math::{atan, step_along},
    thing::Body,
    World,
};

impl World {
    pub(crate) fn walk(&mut self, i: usize) {
        let p = *self.ped(i);
        let car = self
            .index_of(p.vehicle)
            .filter(|&c| matches!(self.things[c].body, Body::Car(_)));
        if let Some(car) = car {
            return self.drive(i, car);
        }
        self.step_toward_target(i);
    }

    /// The on-foot part shared by the walk state and "go to an object" (0x321C0):
    /// one step toward the target, the avoidance routine if it is refused, then
    /// the pending event and the next frame.
    pub(crate) fn step_toward_target(&mut self, i: usize) {
        let p = *self.ped(i);
        // 0x2FC10: set the speed, then 0x29480 moves the working position one
        // step toward the target — or onto it, when it is nearer than a step.
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        let g = self.g;
        let (dx, dy) = (p.target.0.wrapping_sub(g.x), p.target.1.wrapping_sub(g.y));
        let far2 = (dx as i32 * dx as i32).wrapping_add(dy as i32 * dy as i32) as u32;
        if (speed as u32).pow(2) > far2 {
            (self.g.x, self.g.y) = (g.x.wrapping_add(dx), g.y.wrapping_add(dy));
            self.state_done(i);
            // Engine statistic: a person posted on a one-step chain "arrives" every other tick.
            self.ped_mut(i).legs_done += ((dx, dy) != (0, 0)) as u32;
        } else {
            let heading = atan(dx, dy) as u8;
            (self.g.x, self.g.y) = step_along(g.x, g.y, heading, speed as i32);
            self.things[i].facing = heading;
        }
        if self.step_or_refuse(i) {
            self.avoid(i, 500);
        }
        self.things[i].state = self.take_event(i);
        self.anim_advance(i);
    }
}
