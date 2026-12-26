//! The per-tick update of statics — street furniture, doors, traffic lights,
//! things that can be shot up: MAIN.EXE 0x2B940, run after the effects and
//! before the vehicles, over the 30-byte records from 0x8E790.
//!
//! What a static is, and how far along, is its state byte:
//! * 1 → 2 → 3, 0x1A ⇄ 0x1B — takes damage from events (0x2B6F0), breaks when
//!   its health (+0x14) goes below zero;
//! * 4 → 5 → 6 → 7 → 8 → 5 … — a traffic light: each phase lasts 64 ticks and
//!   posts event bit 9 (stop) to three of the four approaches;
//! * 0x0C → 0x0D → 0x0E → 0x0F → 0x0C — a door that opens for anyone near;
//! * 0x12, 0x13 → 0x14 → 0x15 — breaks when hit; 0x16 → 0x17 → 0x18 likewise;
//! * 0x20, 0x21, 0x22 → 0x23 → 0x24, 0x25 — something that comes and goes at
//!   random (these are the states that draw from the RNG every tick);
//! * 0x26 → 0x27 → 0x28 → 0x29 → 0x26 — a gate that opens while a vehicle is
//!   within two tiles;
//! * 9, 0x0A, 0x0B, 0x10, 0x1F — only animated.
//!
//! All ported. Left out: the additions to [0x60AF0] (a running total — the
//! damage bill, by the look of it) when something breaks.

use crate::{
    people::snap,
    thing::{flag, Body, Prop},
    World,
};

/// Event bits that take health off a breakable static, and how much (0x2B6F0).
const DAMAGE: [(u16, i16); 4] = [(0x08, 5), (0x01, 20), (0x10, 70), (0x80, 110)];

impl World {
    fn prop(&self, s: usize) -> &Prop {
        match &self.things[s].body {
            Body::Static(p) => p,
            _ => unreachable!("thing {s} is not a static"),
        }
    }

    pub(crate) fn prop_mut(&mut self, s: usize) -> &mut Prop {
        match &mut self.things[s].body {
            Body::Static(p) => p,
            _ => unreachable!("thing {s} is not a static"),
        }
    }

    /// 0x2B6F0: pending damage comes off the health; bit 6 is just dropped.
    /// Other bits stay pending.
    fn wear(&mut self, s: usize) {
        let p = self.prop_mut(s);
        for (bit, cost) in DAMAGE {
            if p.event & bit != 0 {
                p.health = p.health.wrapping_sub(cost);
                p.event &= !bit;
            }
        }
        p.event &= !0x40;
    }

    /// 0x2B5C0: event bit 9 to the approaches that are told to stop — a box a
    /// tile wide and half a tile deep on each, 0x240 from the light.
    fn hold_traffic(&mut self, s: usize, stop: [bool; 4]) {
        let t = self.things[s];
        let z = t.z.wrapping_sub(0x100);
        let (a, b) = (0x100i16, 0x240i16);
        let boxes = [
            ((a, b), (0x80, 0x100)),
            ((b, -a), (0x100, 0x80)),
            ((-a, -b), (0x80, 0x100)),
            ((-b, a), (0x100, 0x80)),
        ];
        for (((dx, dy), (w, d)), stop) in boxes.into_iter().zip(stop) {
            if stop {
                let at = (t.x.wrapping_add(dx), t.y.wrapping_add(dy), z);
                self.area_hit(s, at, (w, d, 0x100), 0x200);
            }
        }
    }

    /// 0x2B780: the light keeps itself over tile 0x76 — up 16 while that tile
    /// is in the layer half a layer or a whole layer below it, down 8 otherwise
    /// — and in the middle of its tile; below height 0 it is freed.
    fn hover(&mut self, s: usize) {
        let t = self.things[s];
        let post = |below: i32| self.surface.tile_id(t.x, t.y, (t.z as i32 - below) / 128) == 0x76;
        let z = if post(0x80) || post(0x100) {
            t.z.wrapping_add(0x10)
        } else {
            t.z.wrapping_sub(8)
        };
        let t = &mut self.things[s];
        (t.x, t.y, t.z) = (snap(t.x, 0x80), snap(t.y, 0x80), z);
        if z < 0 {
            self.free(s);
        }
    }

    /// 0x15170: is a person of one of the kinds in `mask`, not down, in the box
    /// (w by d centred on x, y; from z up by h)? Looks through 3 x 3 tile lists
    /// from one tile before the box's corner.
    fn person_in(&self, mask: u16, (x, y, z): (i16, i16, i16), (w, d, h): (i32, i32, i32)) -> bool {
        let (x, y, z) = (x as i32, y as i32, z as i32);
        let first = (((x - w / 2 - 0x100) >> 8) & 0x7F) | (((y - d / 2 - 0x100) & 0x7F00) >> 1);
        (0..9).any(|k| {
            let cell = (first + k / 3 * 128 + k % 3) as usize;
            // As in the area hit: past the grid the original reads other tables.
            cell < crate::grid::DIM * crate::grid::DIM
                && self.grid.at(cell).iter().any(|&j| {
                    let t = &self.things[j as usize];
                    let (tx, ty, tz) = (t.x as i32, t.y as i32, t.z as i32);
                    t.ped().is_some_and(|p| p.kind & mask != 0)
                        && t.flags & flag::DOWN == 0
                        && tx + 0x20 >= x - w / 2
                        && tx - 0x20 <= x + w / 2
                        && ty + 0x20 >= y - d / 2
                        && ty - 0x20 <= y + d / 2
                        && tz + 0x100 >= z
                        && tz <= z + h
                })
        })
    }

    /// 0x152E0, as the gates call it: is a vehicle that is not down on any of
    /// the 5 x 5 tiles starting two tiles before the static's?
    fn vehicle_about(&self, s: usize) -> bool {
        let t = self.things[s];
        let (x0, y0) = (t.x.wrapping_sub(0x200), t.y.wrapping_sub(0x200));
        (0..5).any(|row| {
            let y = y0.wrapping_add(row * 0x100);
            // The row counter is 16 bits, compared with a 32-bit end: past
            // 0x7FFF the original would go round again. No map reaches there.
            (0..5).any(|column| {
                let x = x0.wrapping_add(column * 0x100);
                let cell = ((y as i32 & 0x7F00) >> 1 | (x as i32 >> 8) & 0x7F) as usize;
                self.grid.at(cell).iter().any(|&j| {
                    let o = &self.things[j as usize];
                    matches!(o.body, Body::Car(_)) && o.flags & flag::DOWN == 0
                })
            })
        })
    }

    // The collapsed form clippy asks for would step the frame inside a match guard.
    #[allow(clippy::collapsible_match)]
    pub(crate) fn update_statics(&mut self) {
        for s in self.statics.clone() {
            if self.things[s].freed {
                continue;
            }
            let t = self.things[s];
            let p = *self.prop(s);
            // Most animations come in two, by which way the thing faces.
            let half = ((t.facing as u16 + 0x20) >> 6) & 1;
            let side = matches!(t.facing, 0 | 0x80);
            let mut anim = 0;
            let next = |world: &mut World| world.things[s].state += 1;
            match t.state {
                0x01 | 0x1A => {
                    self.wear(s);
                    if self.prop(s).health < 0 {
                        self.prop_mut(s).health = 100;
                        next(self);
                    }
                    self.anim_advance(s);
                    anim = if t.state == 0x01 { 0x26A + half } else { 0x232 };
                }
                0x02 => {
                    let p = self.prop_mut(s);
                    p.health = p.health.wrapping_sub(1);
                    if p.health < 0 {
                        next(self);
                    }
                    self.anim_advance(s);
                    anim = 0x26C + half;
                }
                0x03 => anim = 0x26E + half,
                0x04 => {
                    self.things[s].facing = 0;
                    self.prop_mut(s).health = 100;
                    next(self);
                }
                0x05..=0x08 => {
                    // One approach goes; the heading byte counts the phase's 64 ticks.
                    let go = (t.state - 5) as usize;
                    self.hold_traffic(s, std::array::from_fn(|k| k != go));
                    self.things[s].facing = t.facing.wrapping_add(1);
                    if t.facing & 0x3F == 0 {
                        self.things[s].state = if t.state == 8 { 5 } else { t.state + 1 };
                    }
                    anim = 0x410 + go as u16;
                    self.hover(s);
                }
                0x09 => {
                    anim = 0x414;
                    self.anim_advance(s);
                }
                0x0A => {
                    self.anim_advance(s);
                    anim = p.base_anim.wrapping_add(half);
                }
                0x0B | 0x10 => {
                    self.anim_advance(s);
                }
                0x0C => {
                    if self.person_in(0xFFFF, (t.x, t.y, t.z), (0x100, 0x100, 0x100)) {
                        self.things[s].state = 0x0D;
                    }
                    anim = p.base_anim.wrapping_add(half);
                }
                0x0D => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x0E;
                    }
                    anim = p.base_anim.wrapping_add(2 + half);
                }
                0x0E => {
                    self.things[s].flags &= !0x0002;
                    if !self.person_in(0xFFFF, (t.x, t.y, t.z), (0x100, 0x100, 0x100)) {
                        self.things[s].state = 0x0F;
                    }
                    anim = p.base_anim.wrapping_add(4 + half);
                }
                0x0F => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x0C;
                        self.prop_mut(s).health = 0x28;
                    }
                    anim = p.base_anim.wrapping_add(6 + half);
                }
                0x12 | 0x13 => {
                    if p.event & 0xD0 != 0 {
                        self.things[s].state = 0x14;
                    }
                    self.anim_advance(s);
                    anim = if t.state == 0x12 { 0x228 } else { 0x226 } + half;
                }
                0x14 => {
                    if self.anim_advance(s) {
                        next(self);
                    }
                    anim = 0x22A + half;
                }
                0x15 => anim = 0x22C + half,
                0x16 => {
                    // Hit, and (separately) out of health: each moves it on.
                    if p.event & 0x98 != 0 {
                        self.prop_mut(s).health = 100;
                        next(self);
                    }
                    if self.prop(s).health < 0 {
                        self.prop_mut(s).health = 100;
                        next(self);
                    }
                    anim = [0x22E, 0xE3, 0xE6, 0xE9]
                        .get(p.base_anim as usize)
                        .copied()
                        .unwrap_or(0);
                }
                0x17 => {
                    let q = self.prop_mut(s);
                    q.health = q.health.wrapping_sub(1);
                    if q.health < 0 {
                        next(self);
                    }
                    self.anim_advance(s);
                    anim = [0x22F, 0xE4, 0xE7, 0xEA]
                        .get(p.base_anim as usize)
                        .copied()
                        .unwrap_or(0);
                }
                0x18 => {
                    anim = [0x230, 0xE5, 0xE8, 0xEB]
                        .get(p.base_anim as usize)
                        .copied()
                        .unwrap_or(0);
                }
                0x19 => anim = 0x231,
                0x1B => {
                    let q = self.prop_mut(s);
                    q.health = q.health.wrapping_sub(1);
                    if q.health < 0 {
                        q.health = 0x32;
                        self.things[s].state = 0x1A;
                    }
                    anim = 0x233;
                    self.anim_advance(s);
                }
                0x1F => {
                    self.anim_advance(s);
                    anim = p.base_anim;
                }
                0x20 => {
                    if self.rng.below(0x2E3) == 0 {
                        self.things[s].state = 0x21;
                    }
                    anim = 0x7A7 + half;
                }
                0x21 => {
                    if self.anim_advance(s) && self.rng.below(2) == 0 {
                        self.things[s].state = 0x25;
                        self.things[s].flags |= flag::OUT;
                    }
                    anim = 0x7A9 + half;
                }
                0x22 => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x23;
                        self.prop_mut(s).health = 0x1E;
                    }
                    anim = 0x7AB + half;
                }
                0x23 => {
                    self.prop_mut(s).health = p.health.wrapping_sub(1);
                    if p.health < 0 {
                        self.things[s].state = 0x24;
                    }
                    anim = 0x7AD + half;
                }
                0x24 => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x25;
                        self.things[s].flags |= flag::OUT;
                    }
                    anim = 0x7AF + half;
                }
                0x25 => {
                    // Two draws every tick; if both come up, the second wins.
                    for to in [0x20, 0x22] {
                        if self.rng.below(0x2E3) == 0 {
                            self.things[s].state = to;
                            self.things[s].flags &= !flag::OUT;
                        }
                    }
                    anim = 0x7A7 + half;
                }
                0x26 => {
                    if self.vehicle_about(s) {
                        self.things[s].state = 0x27;
                        anim = if side { 0x18C } else { 0x189 };
                    } else {
                        anim = if side { 0x18B } else { 0x188 };
                    }
                }
                0x27 => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x28;
                        self.things[s].flags |= flag::OUT;
                    } else {
                        anim = if side { 0x18C } else { 0x189 };
                    }
                }
                0x28 => {
                    if !self.vehicle_about(s) {
                        self.things[s].state = 0x29;
                        self.things[s].flags &= !flag::OUT;
                        anim = if side { 0x18D } else { 0x18A };
                    }
                }
                0x29 => {
                    if self.anim_advance(s) {
                        self.things[s].state = 0x26;
                        self.prop_mut(s).health = 0x28;
                        anim = if side { 0x18B } else { 0x188 };
                    }
                }
                // 0, 0x11, 0x1C..=0x1E, 0x2A and anything above: nothing.
                _ => {}
            }
            self.show(s, anim);
        }
    }
}
