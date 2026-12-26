//! People and road traffic: the test for an approaching vehicle (0x36730) and
//! the two states of a person getting out of its way (0x27, 0x26).

use crate::{
    grid::cell_of,
    math::step_along,
    tables::SIN,
    thing::{flag, state, Body},
    World,
};

impl World {
    /// 0x36730: is a moving vehicle heading along the lane under (x, y, z)?
    /// Surface types 6, 7, 8 and 9 are lanes whose traffic faces 0xC0, 0x40,
    /// 0x00 and 0x80; type 11 (a junction) is checked for all four.
    pub(crate) fn car_coming(&self, x: i16, y: i16, z: i16) -> bool {
        let lane = |k: u8| match k {
            6 => self.lane_has_car((x.wrapping_sub(0x100), y), (0x100, 0), 0xC0, z),
            7 => self.lane_has_car((x.wrapping_add(0x100), y), (-0x100, 0), 0x40, z),
            8 => self.lane_has_car((x, y.wrapping_add(0x100)), (0, -0x100), 0x00, z),
            9 => self.lane_has_car((x, y.wrapping_sub(0x100)), (0, 0x100), 0x80, z),
            _ => false,
        };
        match self.surface.kind_under(x, y, z) {
            11 => (6..=9).any(lane),
            k => lane(k),
        }
    }

    /// 0x36440 / 0x364F0 / 0x365B0 / 0x36670: look through six tiles — from one
    /// tile behind the position, toward where the traffic comes from — for a
    /// vehicle at the same height (z >> 8), facing `facing`, whose driver
    /// (+0x1C) has a speed above 0.
    fn lane_has_car(&self, from: (i16, i16), step: (i16, i16), facing: u8, z: i16) -> bool {
        let (mut x, mut y) = from;
        for _ in 0..6 {
            let found = self.grid.at(cell_of(x, y)).iter().any(|&j| {
                let car = &self.things[j as usize];
                let Body::Car(c) = car.body else { return false };
                // A driver pointer that is not a live person reads past the end of
                // some other record in the original; here it counts as not moving.
                car.z as u16 & 0xFF00 == z as u16 & 0xFF00
                    && c.driver != 0
                    && car.facing == facing
                    && self
                        .thing_at(c.driver)
                        .and_then(|d| d.ped())
                        .is_some_and(|d| d.speed > 0)
            });
            if found {
                return true;
            }
            (x, y) = (x.wrapping_add(step.0), y.wrapping_add(step.1));
        }
        false
    }

    /// 0x33C00, state 0x27: run off the road at speed 32. Once a quarter tile
    /// onto the pavement: if that was more than a quarter turn away from the
    /// old heading, turn back to face the road and wait (state 0x26); otherwise
    /// carry on with whatever comes next.
    pub(crate) fn dodge(&mut self, i: usize) {
        self.ped_mut(i).speed = 0x20;
        let g = self.g;
        if !self.surface.is_road(g.x, g.y, g.z.wrapping_sub(1)) {
            let facing = self.things[i].facing;
            let (lx, ly) = (g.x as u16 & 0xFF, g.y as u16 & 0xFF);
            let clear = match facing {
                0x00 => ly >= 0x40,
                0x40 => lx >= 0x40,
                0x80 => ly <= 0xC0,
                0xC0 => lx <= 0xC0,
                _ => false,
            };
            if clear {
                let turned = self.ped(i).saved_facing as i8 as i32 - facing as i8 as i32;
                if turned.unsigned_abs() as u8 > 0x40 {
                    let t = &mut self.things[i];
                    (t.state, t.facing) = (state::KERB, facing.wrapping_add(0x80));
                } else {
                    self.things[i].flags &= !flag::BUSY;
                    self.state_done(i);
                }
            }
        }
        (self.g.x, self.g.y) = step_along(g.x, g.y, self.things[i].facing, 0x20);
        if self.step_or_refuse(i) {
            self.wander_refused(i, 10);
        }
        self.anim_advance(i);
        self.things[i].state = self.take_event(i);
    }

    /// 0x33B80, state 0x26: wait until no vehicle is coming along the tile one
    /// tile ahead.
    pub(crate) fn kerb(&mut self, i: usize) {
        let (g, h) = (self.g, self.things[i].facing as usize);
        let ahead = (
            g.x.wrapping_add(SIN[h]),
            g.y.wrapping_add(SIN[(h + 64) & 255]),
        );
        if !self.car_coming(ahead.0, ahead.1, g.z) {
            self.things[i].flags &= !flag::BUSY;
            self.state_done(i);
        }
        self.things[i].state = self.take_event(i);
    }
}
