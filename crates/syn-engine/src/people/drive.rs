//! MAIN.EXE 0x37110: driving. The walk state calls it for a person whose
//! +0x24 is a vehicle; the person's target and speed fields steer the vehicle,
//! and both are moved to the same spot.
//!
//! Vehicle states 5 and 6 ignore roads and head straight for the target.
//! Every other state drives by road: lanes are surface types 6, 7, 8 and 9
//! (traffic facing 0xC0, 0x40, 0x00, 0x80), the driver looks six tiles ahead
//! for turns and for things in the way, and keeps to one side of the tile.

use crate::{
    grid::cell_of,
    math::{atan, step_along},
    tables::SIN,
    thing::{flag, kind, Body, Status, Why},
    World,
};

/// 0x36900: move coordinate `v` toward offset `to` inside its tile, by at most 32.
pub(crate) fn snap(v: i16, to: i16) -> i16 {
    let d = (v & 0xFF) - to;
    match d {
        0 => v,
        -0x20..=0x20 => (v as u16 & 0xFF00) as i16 + to,
        d if d < 0 => v.wrapping_add(0x20),
        _ => v.wrapping_sub(0x20),
    }
}

impl World {
    pub(crate) fn drive(&mut self, i: usize, car: usize) {
        let vehicle = self.things[car];
        let Body::Car(c) = vehicle.body else { return };
        // A vehicle that has stopped takes its driver with it.
        if c.status != Status::Ok {
            return self.stop(i, Why::VehicleStopped);
        }
        if !matches!(vehicle.state, 5 | 6) {
            return self.drive_by_road(i, car);
        }
        let (g, target) = (self.g, self.ped(i).target);
        // Along whichever axis has more tiles to go; the other coordinate
        // drifts to the middle of its tile.
        let across = ((target.0 >> 8) as i32 - (g.x >> 8) as i32).abs();
        let down = ((target.1 >> 8) as i32 - (g.y >> 8) as i32).abs();
        let (heading, tiles) = if across as i16 > down as i16 {
            self.g.y = snap(g.y, 0x80);
            (atan(target.0.wrapping_sub(g.x), 0), across)
        } else {
            self.g.x = snap(g.x, 0x80);
            (atan(0, target.1.wrapping_sub(g.y)), down)
        };
        let heading = heading as u8;
        let p = self.ped_mut(i);
        p.speed = match tiles as u16 {
            0 => 0,
            1 | 2 => p.speed.wrapping_sub(12).max(12),
            3 => p.base_speed / 2,
            _ => p.speed.wrapping_add(4).min(p.base_speed),
        };
        let speed = p.speed as i32;
        if (target.0 >> 8, target.1 >> 8) == (self.g.x >> 8, self.g.y >> 8) {
            self.state_done(i);
        }
        (self.g.x, self.g.y) = step_along(self.g.x, self.g.y, heading, speed);
        if let Body::Car(c) = &mut self.things[car].body {
            c.heading = heading;
        }
        // The vehicle keeps its own height; the driver takes the working one.
        self.commit(car, self.g.x, self.g.y, vehicle.z);
        self.commit(i, self.g.x, self.g.y, self.g.z);
    }
}

/// A position the driver is thinking about: the globals 0x60B5E, 0x60B5C, 0x60B5A.
type Spot = (i16, i16, i16);

impl World {
    /// 0x36C20: is the tile one step from `at` in direction `dir` a lane for
    /// traffic going that way?
    fn lane_ahead(&self, at: Spot, dir: u8) -> bool {
        let (dx, dy, lane) = match dir {
            0x00 => (0, 0x100, 8),
            0x40 => (0x100, 0, 7),
            0x80 => (0, -0x100, 9),
            0xC0 => (-0x100, 0, 6),
            _ => return false,
        };
        let (x, y) = (at.0.wrapping_add(dx), at.1.wrapping_add(dy));
        self.surface.kind_under(x, y, at.2) == lane
    }

    /// 0x36EC0: the way to go from `at`, travelling in direction `dir`. Turn
    /// toward the target's tile if it lies off to the side and there is a lane
    /// that way; otherwise straight on, then a quarter turn back (dir - 0x40), then a
    /// quarter on, whichever has a lane; straight on if none has.
    fn choose_way(&self, dir: u8, at: Spot, target: Spot) -> u8 {
        let (side, straight_axis_done) = match dir {
            0x00 | 0x80 => (
                atan((target.0 >> 8) - (at.0 >> 8), 0),
                target.0 >> 8 == at.0 >> 8,
            ),
            0x40 | 0xC0 => (
                atan(0, (target.1 >> 8) - (at.1 >> 8)),
                target.1 >> 8 == at.1 >> 8,
            ),
            _ => return dir,
        };
        if !straight_axis_done && self.lane_ahead(at, side as u8) {
            return side as u8;
        }
        [dir, dir.wrapping_sub(0x40), dir.wrapping_add(0x40)]
            .into_iter()
            .find(|&d| self.lane_ahead(at, d))
            .unwrap_or(dir)
    }

    /// 0x36940: the first person or vehicle listed on the tile of `at`, at its
    /// height band, that is neither down nor out of play.
    fn in_the_way(&self, at: Spot) -> Option<usize> {
        self.grid
            .at(cell_of(at.0, at.1))
            .iter()
            .map(|&j| j as usize)
            .find(|&j| {
                let t = &self.things[j];
                t.flags & (flag::DOWN | flag::OUT) == 0
                    && t.z as u16 & 0xFF00 == at.2 as u16 & 0xFF00
                    && matches!(t.body, Body::Car(_) | Body::Ped(_))
            })
    }

    /// 0x36A50: set the driver's speed from what lies on the next `tiles` tiles
    /// of its way. A vehicle within three tiles: stop behind it, or from the
    /// second tile on match its driver's speed less 8. A person within three
    /// tiles (agents at the wheel do not care): stop, or brake by 16. A turn
    /// coming: brake by 8, but not below half the top speed. Otherwise gain 4.
    fn look_ahead(&mut self, i: usize, car: usize, tiles: i32) {
        let (target, agent) = (self.ped(i).target, self.ped(i).kind & kind::AGENT != 0);
        let straight = self.things[car].facing;
        let (mut dir, mut at, mut turn_at) = (straight, (self.g.x, self.g.y, self.g.z), None);
        for tile in 0..tiles {
            dir = self.choose_way(dir, at, target);
            if dir != straight && turn_at.is_none() {
                turn_at = Some(tile);
            }
            let h = dir as usize;
            at = (
                at.0.wrapping_add(SIN[h]),
                at.1.wrapping_add(SIN[(h + 64) & 255]),
                at.2,
            );
            let Some(j) = (tile < 3).then(|| self.in_the_way(at)).flatten() else {
                continue;
            };
            let other = self.things[j];
            let speed = match other.body {
                Body::Car(_) if tile < 1 => 0,
                // 0x369D0. A driver pointer that is not a live person counts as standing still.
                Body::Car(c) => self
                    .thing_at(c.driver)
                    .and_then(|d| d.ped())
                    .map_or(0, |d| d.speed.saturating_sub(8)),
                _ if agent => continue,
                _ if tile < 1 => 0,
                _ => self.ped(i).speed.saturating_sub(0x10), // 0x36A20
            };
            self.ped_mut(i).speed = speed;
            return;
        }
        let p = self.ped_mut(i);
        p.speed = match turn_at {
            Some(_) => p.speed.saturating_sub(8).max(p.base_speed / 2),
            None => p.speed.wrapping_add(4).min(p.base_speed),
        };
    }

    /// 0x37110, every vehicle state but 5 and 6.
    fn drive_by_road(&mut self, i: usize, car: usize) {
        self.look_ahead(i, car, 6);
        // Keep to the lane's side of the tile.
        let facing = self.things[car].facing;
        match facing {
            0x00 => self.g.x = snap(self.g.x, 0xC0),
            0x40 => self.g.y = snap(self.g.y, 0x40),
            0x80 => self.g.x = snap(self.g.x, 0x40),
            0xC0 => self.g.y = snap(self.g.y, 0xC0),
            _ => {}
        }
        let (g, p) = (self.g, *self.ped(i));
        // On a new tile, choose the way again and turn the vehicle.
        if (p.chose_at.0 >> 8, p.chose_at.1 >> 8) != (g.x >> 8, g.y >> 8) {
            self.things[car].facing = self.choose_way(facing, (g.x, g.y, g.z), p.target);
            self.ped_mut(i).chose_at = (g.x, g.y);
        }
        // Bit 9 of the vehicle's event word stops a driver who is not an agent, once.
        if let Body::Car(c) = &mut self.things[car].body {
            if p.kind & kind::AGENT == 0 && c.event & 0x0200 != 0 {
                c.event &= !0x0200;
                self.ped_mut(i).speed = 0;
            }
        }
        if (p.target.0 >> 8, p.target.1 >> 8) == (g.x >> 8, g.y >> 8)
            && self.surface.kind_under(g.x, g.y, g.z) != 0
        {
            self.state_done(i);
        }
        let speed = self.ped(i).speed as i32;
        if speed > 0 {
            (self.g.x, self.g.y) = step_along(g.x, g.y, self.things[car].facing, speed);
            self.commit(car, self.g.x, self.g.y, self.g.z);
        }
        self.commit(i, self.g.x, self.g.y, self.g.z);
    }
}

#[cfg(test)]
mod tests {
    use super::snap;

    #[test]
    fn snap_moves_at_most_32_toward_the_offset() {
        assert_eq!(snap(0x2080, 0x80), 0x2080);
        assert_eq!(snap(0x2070, 0x80), 0x2080);
        assert_eq!(snap(0x20A0, 0x80), 0x2080);
        assert_eq!(snap(0x20A1, 0x80), 0x2081);
        assert_eq!(snap(0x2010, 0x80), 0x2030);
        assert_eq!(snap(0x2060, 0x80), 0x2080);
        assert_eq!(snap(0x205F, 0x80), 0x207F);
    }
}
