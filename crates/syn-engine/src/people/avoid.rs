//! MAIN.EXE 0x307B0: what a walker does when its step toward the target is
//! refused. It finds the wall, then tries both ways round on paper — two
//! copies of the person follow the wall for 32 steps of 128, one keeping it on
//! each side — and enters the wall-following state (0x0E or 0x0F) of the copy
//! that did better. Only one person per tick gets to do this (0x55300).

use crate::{
    math::{dist, step_along},
    thing::{kind, state},
    World,
};

/// The fields of the copied person record that 0x30DB0 and the loop use.
#[derive(Clone, Copy)]
struct Scout {
    x: i16,
    y: i16,
    z: i16,
    facing: u8,
    /// Smallest distance to the target so far (+0x1E of the copy).
    mark: u16,
    /// The tick of the last improvement and the distance then; (0, 0) if none.
    best: (i32, i32),
}

/// 0x29360: the larger of |dx| and |dy|.
pub(crate) fn reach(dx: i16, dy: i16) -> u16 {
    (dx.wrapping_abs()).max(dy.wrapping_abs()) as u16
}

impl World {
    /// 0x2FE70: the step test of the copies — like 0x2FD20, but a rise or drop
    /// of up to 64 passes and +0x0B bit 1 plays no part. The walker's mode comes
    /// from where `from` stands.
    fn scout_step(&mut self, i: usize, from: (i16, i16, i16), to: (i16, i16), z: i16) -> bool {
        let road_walker = self.ped(i).kind & (kind::AGENT | kind::ROAD_WALKER) != 0;
        let mode = self.surface.mode_for(from.0, from.1, from.2, road_walker);
        let dz = self
            .surface
            .height(to.0, to.1, z, mode, &self.parked())
            .wrapping_sub(z);
        self.g.dz = dz;
        (-0x40..=0x40).contains(&dz)
    }

    /// 0x2FFF0: would a step of 128 along `heading` be refused by the copies'
    /// test? Leaves the person's speed at 128.
    fn long_step_refused(&mut self, i: usize, heading: u8) -> bool {
        self.ped_mut(i).speed = 0x80;
        let t = self.things[i];
        let to = step_along(t.x, t.y, heading, 0x80);
        !self.scout_step(i, (t.x, t.y, t.z), to, self.g.z)
    }

    /// 0x30DB0 and the lines after each call of it: turn the copy toward the
    /// wall side, then away a quarter at a time until a step passes (or four
    /// have failed). True if the copy now stands on the target's tile;
    /// otherwise it takes the step, allowed or not, and notes any progress.
    fn scout_advance(&mut self, i: usize, s: &mut Scout, turn: u8, tick: i32) -> bool {
        let target = self.ped(i).target;
        let mut heading = s.facing.wrapping_add(turn);
        for _ in 0..4 {
            let to = step_along(s.x, s.y, heading, 0x80);
            if self.scout_step(i, (s.x, s.y, s.z), to, s.z) {
                break;
            }
            heading = heading.wrapping_sub(turn);
        }
        s.facing = heading;
        if (target.0 >> 8, target.1 >> 8) == (s.x >> 8, s.y >> 8) {
            return true;
        }
        (s.x, s.y) = step_along(s.x, s.y, heading, 0x80);
        s.z = s.z.wrapping_add(self.g.dz);
        let far = reach(target.0.wrapping_sub(s.x), target.1.wrapping_sub(s.y));
        if far < s.mark {
            (s.mark, s.best) = (far, (tick, far as i32));
        }
        false
    }

    pub(crate) fn avoid(&mut self, i: usize, budget: u16) {
        let t = self.things[i];
        let target = self.ped(i).target;
        let far = dist(target.0.wrapping_sub(t.x), target.1.wrapping_sub(t.y));
        if std::mem::replace(&mut self.avoided, true) {
            return;
        }
        let first = (((t.facing as i32 + 0x20) >> 6) << 6).wrapping_sub(0x40) as u8;
        let quarter_turns = |k: u8| first.wrapping_add(k.wrapping_mul(0x40));
        let ahead = (0..4)
            .find(|&k| self.long_step_refused(i, quarter_turns(k)))
            .map_or(first, quarter_turns);
        let Some(wall) = (0..4)
            .find(|&k| self.heading_refused(i, quarter_turns(k)))
            .map(quarter_turns)
        else {
            return self.sidestep(i, ahead);
        };
        let p = self.ped_mut(i);
        (p.wall_dir, p.counter, p.turns_left, p.dist_mark) = (wall, budget, 4, far);
        let scout = |facing: u8| Scout {
            x: t.x,
            y: t.y,
            z: t.z,
            facing,
            mark: reach(target.0.wrapping_sub(t.x), target.1.wrapping_sub(t.y)),
            best: (0, 0),
        };
        let (mut right, mut left) = (
            scout(ahead.wrapping_sub(0x40)),
            scout(ahead.wrapping_add(0x40)),
        );
        let follow_left = (state::FOLLOW_L, wall.wrapping_add(0x40));
        let follow_right = (state::FOLLOW_R, wall.wrapping_sub(0x40));
        let mut choice = None;
        for tick in 0..0x20 {
            if self.scout_advance(i, &mut left, 0xC0, tick) {
                choice = Some(follow_left);
                break;
            }
            if self.scout_advance(i, &mut right, 0x40, tick) {
                choice = Some(follow_right);
                break;
            }
        }
        // Neither copy arrived: weigh how near each got against how long it took.
        let ((l_tick, l_far), (r_tick, r_far)) = (left.best, right.best);
        let go_left = if r_tick == 0 {
            true
        } else if l_tick == 0 {
            false
        } else if r_tick > l_tick {
            l_far <= r_far || (r_tick - l_tick) << 7 >= l_far - r_far
        } else {
            l_far < r_far && (l_tick - r_tick) << 7 < r_far - l_far
        };
        let (st, facing) = choice.unwrap_or(if go_left { follow_left } else { follow_right });
        (self.things[i].state, self.things[i].facing) = (st, facing);
    }

    /// 0x30BFB: no compass direction refuses a step of the person's own speed.
    /// Pick a diagonal a random eighth turn either side and try one step that way.
    fn sidestep(&mut self, i: usize, ahead: u8) {
        let first = ahead.wrapping_add(0x20);
        let heading = (0..4u8)
            .map(|k| first.wrapping_add(k.wrapping_mul(0x40)))
            .find(|&h| self.heading_refused(i, h))
            .unwrap_or(first);
        let heading = heading.wrapping_add(if self.rng.below(2) == 1 { 0x20 } else { 0xE0 });
        let t = &mut self.things[i];
        t.facing = heading;
        let (x, y, z) = (t.x, t.y, t.z);
        let speed = self.ped(i).speed as i32;
        (self.g.x, self.g.y) = step_along(x, y, heading, speed);
        self.g.z = z;
        self.step_or_refuse(i);
    }
}
