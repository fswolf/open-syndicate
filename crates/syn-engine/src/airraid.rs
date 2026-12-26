//! The air raid of *American Revolt*: effects 0x35 to 0x47 of its table (AR
//! 0x1EC34, code from AR 0x1FD96), and what calls the planes in (AR 0x1E9A0).
//!
//! Five planes, side by side, start 40 tiles from the point named, on the side
//! towards the middle of the map, and fly for it:
//!
//! * 0x3C → 0x3D — nothing for 129 passes (the "AIR RAID T-" of the line of
//!   words counts 168, eleven a second's worth);
//! * 0x3E → 0x3F → 0x40 → 0x41 — in, at 128 a pass: 64 passes, their noise
//!   (sample 0x12) at 24 from the end; 32 passes over the point, each three
//!   lines of shots at the ground ahead, and every eighth a bomb; 64 out;
//!   then gone, and whatever sample plays with them;
//! * 0x45 → 0x46 → 0x47 — a bomb: falls 128 a pass, then goes off for 16.
//!
//! The planes are drawn on the scanner alone (`scanner`). The rest nothing in
//! the program makes: 0x35 a lying thing, 0x36 → 0x37 → 0x38 a flame that
//! crawls, 0x39 → 0x3A a slow rocket, 0x42 → 0x43 → 0x44 a wall of fire along
//! the ground. They are in its table, and so here.

use crate::{
    effects::Blast,
    math::{atan, dist, step_along},
    sound::LOUD,
    tables::SIN,
    thing::flag,
    World,
};

/// The samples (of the data disk's own bank): the planes; their guns are
/// the burst of a weapon.
const PLANES: u8 = 0x12;
const GUNS: u8 = 0x0D;

/// How long the raid is announced (what AR 0x1E9A0 leaves in eax).
pub(crate) const WARNING: u16 = 0xA8;
/// The height the planes come in at.
const HIGH: i16 = 0x700;

fn part(angle: u8, by: i32) -> i32 {
    (SIN[angle as usize] as i32 * by) >> 8
}

impl World {
    /// AR 0x1E9A0: a raid on (x, y). `WARNING` is for the line of words.
    pub(crate) fn call_raid(&mut self, (x, y): (i16, i16)) -> u16 {
        // A heading within a quarter turn, by the quarter of the map.
        let quarter = match (x < 0x4000, y < 0x3000) {
            (true, true) => 0x80,
            (true, false) => 0xC0,
            (false, true) => 0x40,
            (false, false) => 0,
        };
        let heading = (self.rng.below(0x100) % 0x41 + quarter) as u8;
        let side = heading.wrapping_add(64);
        let x = (x as i32 - part(heading, 5 << 11)) as i16;
        let y = (y as i32 - part(side, 5 << 11)) as i16;
        let places = [
            (0u8, 0),
            (0xA0, 700),
            (0x60, 700),
            (0xA0, 1400),
            (0x60, 1400),
        ];
        for (n, (off, far)) in places.into_iter().enumerate() {
            let along = heading.wrapping_add(off);
            let at = (
                (x as i32 + part(along, far)) as i16,
                (y as i32 + part(along.wrapping_add(64), far)) as i16,
                HIGH,
            );
            let Some(e) = self.make_effect(at) else {
                continue;
            };
            let t = &mut self.things[e];
            (t.state, t.facing) = (0x3C, heading);
            if n == 0 {
                // +0x0B bit 6, on the one in the middle; nothing reads it.
                t.flags |= flag::CLONE;
            }
            self.effect_mut(e).owner = 0;
        }
        WARNING
    }

    /// One off the count; true when that takes it below 0: then `next` is
    /// the count, and the next state has come.
    fn count_down(&mut self, e: usize, next: Option<i16>) -> bool {
        let x = self.effect_mut(e);
        x.count = x.count.wrapping_sub(1);
        let over = x.count < 0;
        if over {
            if let Some(n) = next {
                x.count = n;
            }
            self.things[e].state += 1;
        }
        over
    }

    /// 128 on along the heading.
    fn fly(&mut self, e: usize) {
        let (g, facing) = (self.g, self.things[e].facing);
        (self.g.x, self.g.y) = step_along(g.x, g.y, facing, 0x80);
        self.commit(e, self.g.x, self.g.y, g.z);
    }

    /// The states 0x35 to 0x47 of the effects' loop. `Some` is what the code
    /// leaves in edi, where it leaves something else there.
    pub(crate) fn raid(&mut self, e: usize, anim: &mut u16) -> Option<i16> {
        let t = self.things[e];
        let g = self.g;
        let mut edi = None;
        match t.state {
            0x35 => *anim = 0x17A,
            0x36 | 0x37 => {
                if t.state == 0x36 {
                    *anim = 0xF4;
                    let first = self.anim_first.get(0xF4).copied();
                    let t = &mut self.things[e];
                    (t.state, t.aim, t.anim) = (0x37, 0x30, 0xF4);
                    t.frame = first.unwrap_or(t.frame);
                    self.effect_mut(e).count = 0x14;
                }
                let (x, y) = (g.x.wrapping_add(self.wind.x), g.y.wrapping_add(self.wind.y));
                let turn = (self.rng.below(3) as u8).wrapping_sub(1);
                let t = &mut self.things[e];
                t.facing = t.facing.wrapping_add(turn);
                (self.g.x, self.g.y) = step_along(x, y, t.facing, t.aim as i32);
                if t.aim > 8 {
                    t.aim -= 4;
                }
                let g = self.g;
                if !self.surface.solid(g.x, g.y, g.z) {
                    self.commit(e, g.x, g.y, g.z);
                }
                if self.anim_advance(e) {
                    let x = self.effect_mut(e);
                    x.count = x.count.wrapping_sub(1);
                    if x.count == 0 {
                        self.things[e].state += 1;
                        self.things[e].flags |= flag::OUT;
                    }
                }
            }
            0x38 | 0x3B | 0x44 => self.free(e),
            0x39 | 0x3A => {
                if t.state == 0x39 {
                    self.things[e].state = 0x3A;
                    self.things[e].flags |= flag::OUT;
                }
                edi = Some(self.rocket(e, 2));
                if self.effect(e).count < 0 {
                    self.things[e].state = 0x2E;
                }
                self.commit(e, self.g.x, self.g.y, self.g.z);
            }
            0x3C => {
                // The heading again, from its two parts, and the pitch of a
                // line from here to the ground 1792 ahead.
                let (dx, dy) = (
                    part(t.facing, 0x700) as i16,
                    part(t.facing.wrapping_add(64), 0x700) as i16,
                );
                let far = dist(dx, dy) as i16;
                let t = &mut self.things[e];
                t.flags |= flag::OUT;
                t.facing = atan(dx, dy) as u8;
                t.aim = atan(t.z.wrapping_neg(), far) as u8;
                t.state += 1;
                self.effect_mut(e).count = 0x80;
            }
            0x3D => {
                self.count_down(e, Some(0x40));
            }
            0x3E => {
                if !self.count_down(e, Some(0x20)) {
                    self.fly(e);
                    if self.effect(e).count == 0x18 {
                        self.ask(PLANES, LOUD);
                    }
                }
            }
            0x3F => {
                if !self.count_down(e, Some(0x40)) {
                    self.fly(e);
                    self.strafe(e);
                }
            }
            0x40 => {
                if !self.count_down(e, None) {
                    self.fly(e);
                }
            }
            0x41 => {
                self.free(e);
                // AR 0x39F40.
                self.sounds.cut_off();
            }
            0x42 => {
                self.effect_mut(e).count = 0x1E;
                self.things[e].flags |= flag::OUT;
                self.things[e].state += 1;
            }
            0x43 => {
                edi = Some(3);
                self.wall_of_fire(e);
            }
            0x45 | 0x46 => {
                if t.state == 0x45 {
                    self.effect_mut(e).count = 0x40;
                    self.things[e].flags |= flag::OUT;
                    self.things[e].state = 0x46;
                }
                let below = g.z.wrapping_sub(0x80);
                if self.surface.solid(g.x, g.y, below) {
                    self.effect_mut(e).count = 0xF;
                    self.things[e].state += 1;
                } else {
                    self.commit(e, g.x, g.y, below);
                }
            }
            0x47 => {
                edi = Some(0x20);
                let blast = Blast::about(&t, self.effect(e).owner);
                for k in 0..4 {
                    if self.rng.below(4) == 0 {
                        blast.near(self, k << 6, 0x10);
                    }
                }
                for (n, step, odds, far, state) in [
                    (8, 0x20, 8, 0x9C, 0x10),
                    (16, 0x10, 0x10, 0x138, 0x0D),
                    (32, 0x20, 0x20, 0x1D4, 0x0A),
                ] {
                    for k in 0..n {
                        if self.rng.below(odds) == 0 {
                            blast.ring(self, k * step, far, state);
                        }
                    }
                }
                let x = self.effect_mut(e);
                x.count = x.count.wrapping_sub(1);
                if x.count < 0 {
                    self.free(e);
                }
            }
            _ => {}
        }
        edi
    }

    /// AR 0x20146: over the point. A bomb every eighth pass, and three shots,
    /// from the plane and 200 to either side of it, at 0x600 up.
    fn strafe(&mut self, e: usize) {
        let (g, maker) = (self.g, self.effect(e).owner);
        if self.effect(e).count % 8 == 0 {
            if let Some(bomb) = self.make_effect((g.x, g.y, g.z)) {
                self.things[bomb].state = 0x45;
                self.effect_mut(bomb).owner = maker;
            }
        }
        let t = self.things[e];
        for (off, far) in [(0x40, 200), (0, 0), (0xC0, 200)] {
            let along = t.facing.wrapping_add(off);
            let at = (
                (t.x as i32 + part(along, far)) as i16,
                (t.y as i32 + part(along.wrapping_add(64), far)) as i16,
                0x600,
            );
            self.make_shot(at, (t.facing, t.aim), 0x18, maker, 0x1D);
        }
        self.ask_at(GUNS, e);
    }

    /// AR 0x2035C: along the ground at 200 a pass, down where it can, with
    /// five fires in a row across its way.
    fn wall_of_fire(&mut self, e: usize) {
        let t = self.things[e];
        let g = self.g;
        let below = g.z.wrapping_sub(0x80);
        self.g.z = match self.surface.solid(g.x, g.y, below) {
            true => g.z,
            false => below,
        };
        (self.g.x, self.g.y) = step_along(g.x, g.y, t.facing, 200);
        let g = self.g;
        let x = self.effect_mut(e);
        x.count = x.count.wrapping_sub(1);
        let (left, maker) = (x.count, x.owner);
        if self.surface.solid(g.x, g.y, g.z) || left < 0 {
            self.things[e].state += 1;
        }
        let across = t.facing.wrapping_sub(0x40);
        for off in [-360, -180, 0, 180, 360] {
            let mut near = |from: i16, angle: u8| {
                let at = from as i32 + part(angle, off);
                (at + self.rng.below(0x5A) as i32 - 0x2D) as i16
            };
            let y = near(g.y, across.wrapping_add(64));
            let x = near(g.x, across);
            if let Some(fire) = self.make_effect((x, y, g.z)) {
                (self.things[fire].state, self.things[fire].facing) = (0x07, t.facing);
                let f = self.effect_mut(fire);
                (f.owner, f.count) = (maker, 0xC);
            }
        }
        self.commit(e, g.x, g.y, g.z);
    }
}
