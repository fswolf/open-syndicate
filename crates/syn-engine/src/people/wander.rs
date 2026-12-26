//! Wandering (state 0x1D), following a wall after a refused step (0x0E / 0x0F)
//! and waiting on a platform (0x29).

use crate::{
    grid::cell_of,
    math::{dist, step_along},
    tables::SIN,
    thing::{flag, state, Body},
    World,
};

impl World {
    /// 0x33230: walk ahead at speed 16; the heading changes by -1, 0 or +1 a tick.
    pub(crate) fn wander(&mut self, i: usize) {
        self.ped_mut(i).speed = 0x10;
        let g = self.g;
        (self.g.x, self.g.y) = step_along(g.x, g.y, self.things[i].facing, 0x10);
        if self.step_or_refuse(i) {
            self.wander_refused(i, 10);
        }
        // Platform-edge tiles: stop and wait if heading for the track.
        let t = self.things[i];
        let wait_facing = match self.surface.tile_under(t.x, t.y, t.z) {
            0x80 if t.facing >= 0x80 => Some(0xC0),
            0x81 if (0x40..=0xC0).contains(&t.facing) => Some(0x80),
            _ => None,
        };
        if let Some(f) = wait_facing {
            (self.things[i].facing, self.things[i].state) = (f, state::PLATFORM);
            self.ped_mut(i).counter = 100;
        }
        let turn = (self.rng.below(3) as u8).wrapping_sub(1);
        let t = &mut self.things[i];
        t.facing = t.facing.wrapping_add(turn);
        t.flags |= flag::WANDERER;
        self.anim_advance(i);
        self.things[i].state = self.take_event(i);
    }

    /// 0x2FF80: would a step of the person's speed along `heading` be refused?
    pub(crate) fn heading_refused(&mut self, i: usize, heading: u8) -> bool {
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        let t = self.things[i];
        let (x, y) = step_along(t.x, t.y, heading, speed as i32);
        !self.step_allowed(i, x, y, self.g.z)
    }

    /// 0x306D0: a step was refused. Find the first refused compass direction,
    /// starting a quarter turn left of the heading; that is the wall. Then walk
    /// along it (state 0x0E or 0x0F) for at most `budget` ticks.
    pub(crate) fn wander_refused(&mut self, i: usize, budget: u16) {
        let facing = self.things[i].facing;
        let mut wall = (((facing as i32 + 0x20) >> 6) << 6).wrapping_sub(0x40) as u8;
        for _ in 0..4 {
            if self.heading_refused(i, wall) {
                break;
            }
            wall = wall.wrapping_add(0x40);
        }
        let t = self.things[i];
        let p = self.ped_mut(i);
        p.turns_left = 4;
        p.dist_mark = dist(p.target.0.wrapping_sub(t.x), p.target.1.wrapping_sub(t.y));
        p.wall_dir = wall;
        p.counter = budget;
        // `wall` is always a multiple of 0x40. The original compares it with the
        // heading as unsigned bytes, except for 0, where the heading is signed.
        let diff = match wall {
            0 => -(facing as i8 as i32),
            w => w as i32 - facing as i32,
        };
        let t = &mut self.things[i];
        (t.state, t.facing) = if diff < 0 {
            (state::FOLLOW_L, wall.wrapping_add(0x40))
        } else {
            (state::FOLLOW_R, wall.wrapping_sub(0x40))
        };
    }

    /// 0x32930 (`turn` = 0xC0) / 0x32AA0 (`turn` = 0x40): follow the wall.
    pub(crate) fn follow_wall(&mut self, i: usize, turn: u8) {
        let (g, p) = (self.g, *self.ped(i));
        if (p.target.0 >> 8, p.target.1 >> 8) == (g.x >> 8, g.y >> 8) {
            return self.state_done(i);
        }
        if p.leader != 0 && !self.wall_with_leader(i) {
            return;
        }
        if !self.pick_wall_heading(i, turn) {
            return self.state_done(i);
        }
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        let (x, y) = step_along(g.x, g.y, self.things[i].facing, speed as i32);
        (self.g.x, self.g.y) = (x, y);
        // The move is committed with the height change of the last test in
        // `pick_wall_heading` — whether or not that test allowed the step.
        self.commit(i, x, y, g.z.wrapping_add(self.g.dz));
        self.anim_advance(i);
        self.things[i].state = self.take_event(i);
    }

    /// 0x30CC0: choose the heading for this tick — the wall side first, then
    /// away from it a quarter turn at a time. Returns false when following
    /// should end: the person is nearer the target than when it met the wall
    /// and has left the wall's line, or the tick or turn budget has run out.
    fn pick_wall_heading(&mut self, i: usize, turn: u8) -> bool {
        let t = self.things[i];
        let speed = self.ped(i).speed as i32;
        let mut heading = t.facing.wrapping_add(turn);
        for _ in 0..4 {
            let (x, y) = step_along(t.x, t.y, heading, speed);
            if self.step_allowed(i, x, y, t.z) {
                break;
            }
            heading = heading.wrapping_sub(turn);
        }
        let p = self.ped_mut(i);
        let far = dist(p.target.0.wrapping_sub(t.x), p.target.1.wrapping_sub(t.y));
        let on_wall_line =
            p.wall_dir.wrapping_sub(turn) == heading || p.wall_dir.wrapping_add(0x80) == heading;
        if far < p.dist_mark && !on_wall_line {
            return false;
        }
        p.counter = p.counter.wrapping_sub(1);
        if p.counter == 0 || p.turns_left == 0 {
            return false;
        }
        p.turns_left = if heading != t.facing {
            p.turns_left - 1
        } else {
            4
        };
        self.things[i].facing = heading;
        true
    }

    /// 0x33E60: wait on a platform tile. Board a vehicle that has pulled in on
    /// the tile ahead (state 9 or 0x0A) if the vehicle at the head of its coupling
    /// chain (+0x20) has no driver, or one in state 0x2A; otherwise turn round when the counter runs out.
    pub(crate) fn platform_wait(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let t = self.things[i];
        let h = t.facing as usize;
        let cell = cell_of(
            t.x.wrapping_add(SIN[h]),
            t.y.wrapping_add(SIN[(h + 64) & 255]),
        );
        for j in self.grid.at(cell).to_vec() {
            let head = self.things[j as usize];
            let Body::Car(mut tail) = head.body else {
                continue;
            };
            // AR 0x3552D: whatever is coupled to another vehicle.
            let train = match self.edition.revolt() {
                true => tail.follows != 0,
                false => matches!(head.state, 9 | 0x0A),
            };
            if !train {
                continue;
            }
            // The original follows +0x20 of whatever each pointer hits, with no
            // end if the chain loops; here it ends at anything that is not a
            // live vehicle, and after as many hops as there are vehicle records.
            for _ in 0..64 {
                match self.thing_at(tail.follows).map(|n| n.body) {
                    Some(Body::Car(next)) if tail.follows != 0 => tail = next,
                    _ => break,
                }
            }
            let free =
                tail.driver == 0 || self.thing_at(tail.driver).is_some_and(|d| d.state == 0x2A);
            if free {
                let p = self.ped_mut(i);
                (p.after, p.object) = (0x06, head.ptr);
                self.state_done(i);
            }
        }
        let p = self.ped_mut(i);
        let was = p.counter;
        p.counter = was.wrapping_sub(1);
        if was == 0 {
            let t = &mut self.things[i];
            t.facing = t.facing.wrapping_add(0x80);
            self.state_done(i);
        }
        self.things[i].state = self.take_event(i);
    }
}
