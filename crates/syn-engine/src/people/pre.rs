//! MAIN.EXE 0x31340: runs for every person before its state handler.
//!
//! In the states listed below it looks at the tile the person stands on:
//! * surface type 10 kills: state 0x21, health -1, flags BUSY | DOWN;
//! * on a road (6..=9, 11) with a moving vehicle bearing down (`car_coming`),
//!   a person on foot turns toward the nearest tile that is not road and
//!   enters state 0x27, remembering the old heading in +0x5B.

use crate::{
    thing::{flag, state},
    World,
};

/// States in which 0x31340 acts (jump table at 0x31244).
const STATES: [u8; 19] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1D,
    0x1F, 0x20, 0x23,
];

impl World {
    pub(crate) fn pre_update(&mut self, i: usize) {
        let t = self.things[i];
        if !STATES.contains(&t.state) {
            return;
        }
        // Both branches below do nothing for a person who is out of play and
        // down (the saved dead, some parked above the map's top layer), so the
        // tile under them is not looked up.
        if t.flags & flag::OUT != 0 && t.flags & (flag::BUSY | flag::DOWN) != 0 {
            return;
        }
        match self.surface.kind_under(t.x, t.y, t.z) {
            10 => {
                if t.flags & flag::OUT == 0 {
                    let t = &mut self.things[i];
                    t.state = state::LETHAL_TILE;
                    t.flags |= flag::BUSY | flag::DOWN;
                    self.ped_mut(i).health = 0xFFFF;
                }
            }
            6..=9 | 11 => {
                if self.ped(i).vehicle != 0
                    || t.flags & (flag::BUSY | flag::DOWN) != 0
                    || t.state == state::DODGE
                    || !self.car_coming(t.x, t.y, t.z)
                {
                    return;
                }
                let facing = self.way_off_the_road(t.x, t.y, t.z);
                self.ped_mut(i).saved_facing = t.facing;
                let t = &mut self.things[i];
                (t.state, t.facing) = (state::DODGE, facing);
            }
            _ => {}
        }
    }

    /// Heading toward a neighbouring tile that is not road: the x neighbours
    /// first, nearer side first, then the y neighbours. 0 if all four are road.
    fn way_off_the_road(&self, x: i16, y: i16, z: i16) -> u8 {
        let road = |dx: i16, dy: i16| {
            self.surface
                .is_road(x.wrapping_add(dx), y.wrapping_add(dy), z.wrapping_sub(1))
        };
        let (minus_x, plus_x) = ((-0x100, 0xC0), (0x100, 0x40));
        let x_sides = if (x as u16 & 0xFF) < 0x80 {
            [minus_x, plus_x]
        } else {
            [plus_x, minus_x]
        };
        if let Some((_, facing)) = x_sides.into_iter().find(|&(dx, _)| !road(dx, 0)) {
            return facing;
        }
        if (y as u16 & 0xFF) < 0x80 {
            if road(0, -0x100) {
                0x00
            } else {
                0x80
            }
        } else if !road(0, 0x100) || road(0, -0x100) {
            0x00
        } else {
            0x80
        }
    }
}
