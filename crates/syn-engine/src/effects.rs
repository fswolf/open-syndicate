//! Effects — shots, fire, blasts, smoke: MAIN.EXE 0x1EB80, run each tick after
//! the weapons, over the 256 records of 30 bytes at 0x95E70.
//!
//! An effect's state byte says what it is and how far along; most kinds are a
//! short run of states ending in one that frees the record. The loop puts the
//! effect's position in the working globals, calls the state's code (jump
//! table 0x1EAA8, states 0..=0x34) and, like the other loops, ends by starting
//! a changed animation at its first frame.
//!
//! Ported:
//! * 1..=6 — step the frame, nothing else;
//! * 7 → 8 → 9 — a fire: burns 40..=49 ticks, each tick event bit 3 to
//!   everything in a box 256 x 256 x 512 on it;
//! * 0x0A → 0x0B → 0x0C — a big blast: event bit 7 over 4 x 4 boxes, then
//!   smoke for as long as its animation runs;
//! * 0x0D → 0x0E → 0x0F — a blast (a vehicle blowing up): 2 x 2 boxes, more smoke;
//! * 0x10 → 0x11 → 0x12 — a small blast: one box, no smoke;
//! * 0x1D → 0x1E → 0x1F — a bullet: flies its whole way in the tick it is
//!   made (0x13870 at each step), then shows its mark and is freed;
//! * 0x20 → 0x21 → 0x22 — a tongue of flame, moving until its count runs out
//!   or it meets something solid;
//! * 0x26 → 0x27 → 0x28 — a beam that goes through what it hits;
//! * 0x29 → 0x2A — smoke: drifts with the wind and rises 48 a tick, event
//!   bit 3 to what it touches, a frame every second tick, freed when its
//!   animation ends;
//! * 0x2C → 0x2D → 0x2E — a rocket: up to six steps of 120..=142 a tick, a
//!   puff (0x2F → 0x30 → 0x31) left at each; at something solid, at a hit or
//!   at the end of its count it becomes a big blast (0x0A) and throws sixteen
//!   fires around;
//! * 0x32 → 0x33 — the persuading weapon's reach (event bit 10);
//! * 0x34 — a timer weapon going off: four vehicle blasts and rings of small ones;
//! * 9, 0x0C, 0x0F, 0x12, 0x2B, 0x31, 0x33 — free the record.
//!
//! *American Revolt* (AR 0x1ED60, table AR 0x1EC34, to 0x47) goes on with
//! `airraid`, and has a blast's box twice as high, felt again in its second
//! state, and its sample asked for at most every eighth pass.
//!
//! Every state of the original's table is ported; a blast's first state asks for
//! sample 9 (0x387E0). The shots and hits of the player's agents are counted
//! (`tallies`).

use crate::{
    math::step_along,
    sound::{sample::BLAST, LOUD},
    tables::SIN,
    thing::{flag, Body, Effect, Status, Why},
    World,
};

/// 0x1EA30 looks for free records in the first 128 only.
const SMOKE_SLOTS: usize = 128;

/// What a big thing going off strews about it: blasts around a point.
pub(crate) struct Blast {
    at: (i16, i16, i16),
    maker: u16,
}

impl Blast {
    pub fn about(t: &crate::Thing, maker: u16) -> Blast {
        Blast {
            at: (t.x, t.y, t.z),
            maker,
        }
    }

    fn make(&self, w: &mut World, (dx, dy): (i32, i32), state: u8) {
        let (x, y) = (self.at.0 as i32 + dx, self.at.1 as i32 + dy);
        if let Some(b) = w.make_effect((x as i16, y as i16, self.at.2)) {
            w.things[b].state = state;
            w.effect_mut(b).owner = self.maker;
        }
    }

    /// One 128 away.
    pub fn near(&self, w: &mut World, angle: usize, state: u8) {
        let part = |a: usize| ((SIN[a & 0xFF] as i32) << 7) >> 8;
        self.make(w, (part(angle), part(angle + 64)), state);
    }

    /// One from `far` + 65 to `far` + 128 away along each axis; the distance
    /// along y is drawn before that along x.
    pub fn ring(&self, w: &mut World, angle: usize, far: i32, state: u8) {
        let mut part = |a: usize| {
            let reach = 0x80 - w.rng.below(0x40) as i32 + far;
            (reach * SIN[a & 0xFF] as i32) >> 8
        };
        let y = part(angle + 64);
        let x = part(angle);
        self.make(w, (x, y), state);
    }
}

impl World {
    pub(crate) fn effect(&self, e: usize) -> &Effect {
        match &self.things[e].body {
            Body::Effect(x) => x,
            _ => unreachable!("thing {e} is not an effect"),
        }
    }

    pub(crate) fn effect_mut(&mut self, e: usize) -> &mut Effect {
        match &mut self.things[e].body {
            Body::Effect(x) => x,
            _ => unreachable!("thing {e} is not an effect"),
        }
    }

    /// The part 0x253F0 and 0x1EA30 share: take the record, clear flags and
    /// frame, animation 0xFFFF, and put it in the tile list at (x, y)
    /// (0x296D0, `new_on_the_map`). State, heading, count and maker
    /// are whatever the record held before.
    fn take_effect(&mut self, e: usize, at: (i16, i16, i16)) {
        let (x, y, z) = crate::people::new_on_the_map(self.edition, at);
        let t = &mut self.things[e];
        (t.freed, t.made) = (false, t.made.wrapping_add(1));
        (t.x, t.y, t.z) = (x, y, z);
        (t.flags, t.frame, t.anim) = (flag::LINKED, 0, 0xFFFF);
        self.grid.link_front(crate::grid::cell_of(x, y), e as u32);
        self.effect_mut(e).status = Status::Ok;
    }

    /// 0x253F0: a new effect in the first free record; `None` if all 256 are in use.
    pub(crate) fn make_effect(&mut self, at: (i16, i16, i16)) -> Option<usize> {
        let e = self.effects.clone().find(|&e| self.things[e].freed)?;
        self.take_effect(e, at);
        Some(e)
    }

    /// 0x3A8B0: a new effect with everything set — heading, pitch, count (a
    /// byte in the original: 0..=255), maker and state. This is how weapons
    /// make their shots.
    pub fn make_shot(
        &mut self,
        at: (i16, i16, i16),
        (heading, pitch): (u8, u8),
        count: u8,
        maker: u16,
        state: u8,
    ) -> Option<usize> {
        let e = self.make_effect(at)?;
        let t = &mut self.things[e];
        (t.facing, t.aim, t.state) = (heading, pitch, state);
        let x = self.effect_mut(e);
        (x.count, x.owner) = (count as i16, maker);
        Some(e)
    }

    /// 0x1EA30: smoke (state 0x29) at a point. The original's loop does not
    /// stop at the first free record: EVERY free record among the first 128
    /// becomes smoke at that point.
    pub(crate) fn make_smoke(&mut self, at: (i16, i16, i16), maker: u16) {
        for e in self.effects.clone().take(SMOKE_SLOTS) {
            if self.things[e].freed {
                self.take_effect(e, at);
                self.things[e].state = 0x29;
                self.effect_mut(e).owner = maker;
            }
        }
    }

    /// Event `bits` to a square of `n` x `n` boxes of 256 x 256 x 512, the
    /// first centred `first` from the effect on each axis, from 256 below it.
    /// (*American Revolt*: 256 x 256 x 1024.)
    fn blast(&mut self, e: usize, first: i16, n: i16) {
        let g = self.g;
        for i in 0..n {
            for j in 0..n {
                let x = g.x.wrapping_add(first).wrapping_add(i * 0x100);
                let y = g.y.wrapping_add(first).wrapping_add(j * 0x100);
                self.blast_box(e, (x, y));
            }
        }
    }

    fn blast_box(&mut self, e: usize, (x, y): (i16, i16)) {
        let high = if self.edition.revolt() { 0x400 } else { 0x200 };
        let at = (x, y, self.g.z.wrapping_sub(0x100));
        self.area_hit(e, at, (0x100, 0x100, high), 0x80);
    }

    /// The sample of a blast. AR 0x1EF04: not while the last one asked for
    /// is less than eight passes old (0x63E6C).
    fn boom(&mut self) {
        if !self.edition.revolt() {
            self.ask(BLAST, LOUD);
        } else if self.quiet_blasts == 0 {
            self.ask(BLAST, LOUD);
            self.quiet_blasts = 8;
        }
    }

    /// A rocket's tick: up to `most` steps of 120..=142 along heading and
    /// pitch, one off the count for each and a puff (state 0x2F) left at
    /// each. Something solid, or a hit (0x13870 with a box of 128 and no
    /// event bit), ends the flight; so does the count running out. Says how
    /// many steps were gone through with.
    pub(crate) fn rocket(&mut self, e: usize, most: i16) -> i16 {
        let t = self.things[e];
        let mut steps = 0;
        while self.effect(e).count >= 0 && steps < most {
            let far = self.rng.below(0x17) as i32 + 0x78;
            self.step_in_space(far, t.facing, t.aim);
            let at = (self.g.x, self.g.y, self.g.z);
            if self.surface.solid(at.0, at.1, at.2) || self.shot_hit(e, at, (0x80, 0x80, 0x80), 0) {
                self.effect_mut(e).count = -1;
                break;
            }
            let maker = self.effect(e).owner;
            if let Some(puff) = self.make_effect(at) {
                (self.things[puff].state, self.things[puff].facing) = (0x2F, t.facing);
                self.effect_mut(puff).owner = maker;
            }
            let x = self.effect_mut(e);
            x.count = x.count.wrapping_sub(1);
            steps += 1;
        }
        steps
    }

    /// `n` lots of smoke, each up to 128 either way from the effect and 128 above it.
    fn smoke_about(&mut self, e: usize, n: usize) {
        let (g, maker) = (self.g, self.effect(e).owner);
        for _ in 0..n {
            // The y offset is drawn first.
            let y = g.y.wrapping_add(self.rng.below(0xFF) as i16 - 0x80);
            let x = g.x.wrapping_add(self.rng.below(0xFF) as i16 - 0x80);
            // (AR 0x1F009: the numbers are drawn, but nothing smokes any more.)
            if !self.edition.revolt() {
                self.make_smoke((x, y, g.z.wrapping_add(0x80)), maker);
            }
        }
    }

    /// 0x293E0: move the working position `n` along a heading and a pitch.
    pub(crate) fn step_in_space(&mut self, n: i32, heading: u8, pitch: u8) {
        let part = |h: u8| ((SIN[h as usize] as i32 * n) >> 8) as i16;
        self.g.x = self.g.x.wrapping_add(part(heading));
        self.g.y = self.g.y.wrapping_add(part(heading.wrapping_add(64)));
        self.g.z = self.g.z.wrapping_add(part(pitch));
    }

    /// Step the frame; when the animation's last frame comes up, the next state.
    fn play_out(&mut self, e: usize) {
        if self.anim_advance(e) {
            self.things[e].state += 1;
        }
    }

    /// One pass of the effects loop alone, for tests that set effects off by hand.
    #[doc(hidden)]
    pub fn resolve_effects_for_test(&mut self) {
        self.update_effects();
    }

    pub(crate) fn update_effects(&mut self) {
        let revolt = self.edition.revolt();
        self.quiet_blasts = self.quiet_blasts.saturating_sub(1);
        // The second state of a blast feels about it again in *American
        // Revolt*, with the point in the registers its first state counted
        // the boxes in (di, bx). Where that state did not just run they hold
        // what an effect before it in the pass left there — or, before the
        // first, the main loop's own two numbers. `left` is that point.
        let mut left = (0x3F0i16, 3i16);
        for e in self.effects.clone() {
            if self.things[e].freed || self.effect(e).status != Status::Ok {
                continue;
            }
            let t = self.things[e];
            (self.g.x, self.g.y, self.g.z) = (t.x, t.y, t.z);
            let g = self.g;
            let mut anim = 0;
            let mut state = t.state;
            // Several states run straight on into the next one's code.
            loop {
                match state {
                    0x01..=0x06 => {
                        self.anim_advance(e);
                    }
                    0x07 => {
                        // A fire over air goes out — but the rest still runs
                        // on the freed record.
                        if self.surface.kind_under(g.x, g.y, g.z) == 0 {
                            self.free(e);
                        }
                        let frames = self.rng.below(7) as i16;
                        for _ in 0..frames {
                            self.anim_advance(e);
                        }
                        left = (frames, frames);
                        // AR 0x1EE86: a fire an air raid leaves has its time.
                        if !(revolt && self.effect(e).count == 0xC) {
                            self.effect_mut(e).count = 40 + self.rng.below(10) as i16;
                        }
                        anim = 0xF3;
                        self.things[e].state = 0x08;
                        state = 0x08;
                        continue;
                    }
                    0x08 => {
                        let x = self.effect_mut(e);
                        x.count = x.count.wrapping_sub(1);
                        if x.count < 0 {
                            self.things[e].state += 1;
                        }
                        self.anim_advance(e);
                        self.area_hit(e, (g.x, g.y, g.z), (0x100, 0x100, 0x200), 0x08);
                    }
                    // The original's loop over the boxes compares a 16-bit
                    // counter with a 32-bit bound, x + 0x280 (big blast) or
                    // x + 0x180: where that passes 0x7FFF — the last tile and a
                    // half of the map, or its last half tile — the loop never ends.
                    0x0A if g.x > 0x7D7F => {
                        self.boom();
                        self.effect_mut(e).status = Status::Stopped(Why::Hang);
                    }
                    0x0D if g.x > 0x7E7F => {
                        self.boom();
                        self.effect_mut(e).status = Status::Stopped(Why::Hang);
                    }
                    0x0A | 0x0D => {
                        self.boom();
                        let (first, n) = if state == 0x0A {
                            (-0x180, 4)
                        } else {
                            (-0x80, 2)
                        };
                        self.blast(e, first, n);
                        left.1 = g.y.wrapping_add(first + n * 0x100);
                        anim = 0x186;
                        self.things[e].state += 1;
                        state += 1;
                        continue;
                    }
                    0x0B => {
                        self.smoke_about(e, 2);
                        left.0 = 2;
                        if revolt {
                            self.blast_box(e, left);
                        }
                        self.play_out(e);
                    }
                    0x0E => {
                        anim = 0x186;
                        self.smoke_about(e, 10);
                        left.0 = 10;
                        if revolt {
                            self.blast_box(e, left);
                        }
                        self.play_out(e);
                    }
                    0x10 => {
                        self.boom();
                        self.blast(e, 0, 1);
                        anim = 0x186;
                        self.things[e].state = 0x11;
                        state = 0x11;
                        continue;
                    }
                    0x11 => {
                        if revolt {
                            self.blast_box(e, left);
                        }
                        self.play_out(e);
                    }
                    0x1F | 0x22 | 0x28 => {
                        if self.anim_advance(e) {
                            self.free(e);
                        }
                    }
                    0x1D => {
                        // A bullet.
                        self.count_shot(self.effect(e).owner);
                        self.things[e].state = 0x1E;
                        self.things[e].flags |= flag::OUT;
                        anim = 0x17E;
                        state = 0x1E;
                        continue;
                    }
                    0x1E => {
                        // The whole flight in one tick: up to `count` steps of
                        // 128. A step into something solid ends it at the point
                        // before; a step that hits something ends it there.
                        left.0 = 0;
                        for _ in 0..self.effect(e).count.max(0) {
                            let before = self.g;
                            self.step_in_space(0x80, t.facing, t.aim);
                            let g = self.g;
                            if self.surface.solid(g.x, g.y, g.z) {
                                self.g = before;
                                break;
                            }
                            let low = (g.x, g.y, g.z.wrapping_sub(0x80));
                            if self.shot_hit(e, low, (0x80, 0x80, 0x100), 0x40) {
                                self.count_hit(self.effect(e).owner);
                                break;
                            }
                            left.0 += 1;
                        }
                        // The mark is put up to 32 off on each axis; y is drawn first.
                        let y = self.g.y.wrapping_add(0x20 - self.rng.below(0x40) as i16);
                        let x = self.g.x.wrapping_add(0x20 - self.rng.below(0x40) as i16);
                        self.commit(e, x, y, self.g.z);
                        self.things[e].state += 1;
                        self.things[e].flags &= !flag::OUT;
                    }
                    0x20 => {
                        anim = 0x17F;
                        self.things[e].state = 0x21;
                    }
                    0x21 => {
                        // A tongue of flame: four moves a tick of 38..=48 along
                        // its heading and with the wind, burning what it touches.
                        left.0 = 0;
                        for _ in 0..4 {
                            let n = self.rng.below(0x0B) as i32 + 0x26;
                            let (x, y) = step_along(self.g.x, self.g.y, t.facing, n);
                            self.g.x = x.wrapping_add(self.wind.x);
                            self.g.y = y.wrapping_add(self.wind.y);
                            let g = self.g;
                            self.area_hit(e, (g.x, g.y, g.z), (0x40, 0x40, 0x40), 0x08);
                            let fuel = self.effect(e).count;
                            let spent = self.surface.solid(g.x, g.y, g.z) || {
                                self.effect_mut(e).count = fuel.wrapping_sub(1);
                                fuel == 0
                            };
                            if spent {
                                self.things[e].state += 1;
                                break;
                            }
                            if self.rng.below(3) == 0 {
                                self.anim_advance(e);
                            }
                            left.0 += 1;
                        }
                        self.commit(e, self.g.x, self.g.y, self.g.z);
                    }
                    0x26 => {
                        // A beam.
                        self.count_shot(self.effect(e).owner);
                        self.things[e].flags |= flag::OUT;
                        self.things[e].state = 0x27;
                        state = 0x27;
                        continue;
                    }
                    0x27 => {
                        // It goes through whatever it hits — event bit 4 to all
                        // in 128 x 128 x 128 at every step — and ends only inside
                        // something solid or at the end of its range.
                        left.0 = 0;
                        for _ in 0..self.effect(e).count.max(0) {
                            self.step_in_space(0x80, t.facing, t.aim);
                            let g = self.g;
                            if self.area_hit(e, (g.x, g.y, g.z), (0x80, 0x80, 0x80), 0x10) {
                                self.count_hit(self.effect(e).owner);
                            }
                            if self.surface.solid(g.x, g.y, g.z) {
                                break;
                            }
                            left.0 += 1;
                        }
                        self.commit(e, self.g.x, self.g.y, self.g.z);
                        anim = 0x185;
                        self.things[e].state += 1;
                        self.things[e].flags &= !flag::OUT;
                    }
                    0x29 => {
                        anim = 0x187;
                        self.effect_mut(e).count = 0;
                        self.things[e].state = 0x2A;
                        state = 0x2A;
                        continue;
                    }
                    0x2A => {
                        // 0x29330: carried by the wind.
                        self.g.x = g.x.wrapping_add(self.wind.x);
                        self.g.y = g.y.wrapping_add(self.wind.y);
                        let at = (self.g.x, self.g.y, g.z);
                        self.area_hit(e, at, (0x40, 0x40, 0x40), 0x08);
                        self.commit(e, at.0, at.1, g.z.wrapping_add(0x30));
                        let x = self.effect_mut(e);
                        x.count = x.count.wrapping_add(1);
                        if x.count == 2 {
                            if self.anim_advance(e) {
                                self.free(e);
                            }
                            self.effect_mut(e).count = 0;
                        }
                    }
                    0x09 | 0x0C | 0x0F | 0x12 | 0x2B | 0x31 | 0x33 => self.free(e),
                    0x32 => {
                        // 0x1F7D9, a type-1 weapon's effect: event bit 10 to
                        // everything in boxes of 256 — one, or 2, 3 or 4 each
                        // way with the maker's upgrade level in bits 11–12 of
                        // +0x3C. Gone on the next tick.
                        self.things[e].flags |= flag::OUT;
                        let maker = self.effect(e).owner;
                        // (Maker 0 reads the word "at pointer 0": the first
                        // people record's +0x3A.)
                        let mods = match maker {
                            0 => self
                                .thing_at(crate::world::FIRST_PERSON)
                                .and_then(|t| t.ped())
                                .map(|p| p.weapon),
                            _ => self
                                .index_of(maker)
                                .and_then(|m| self.things[m].ped().map(|p| p.mods)),
                        };
                        let Some(mods) = mods else {
                            self.effect_mut(e).status = Status::Stopped(Why::Object(maker));
                            break;
                        };
                        let reach = (((mods & 0x1800) >> 11) as i32) << 7;
                        let mut x = (g.x as i32 - reach) as i16;
                        while x as i32 as u32 <= (g.x as i32 + reach) as u32 {
                            let mut y = g.y as i32 - reach;
                            while y as i16 as i32 as u32 <= (g.y as i32 + reach) as u32 {
                                self.area_hit(e, (x, y as i16, g.z), (0x100, 0x100, 0x100), 0x400);
                                y += 0x100;
                            }
                            left.1 = y as i16;
                            x = x.wrapping_add(0x100);
                        }
                        left.0 = x;
                        self.things[e].state = 0x33;
                    }
                    0x2C => {
                        // A rocket (weapon type 3; also the first thing an
                        // agent blowing up throws out).
                        self.things[e].state = 0x2D;
                        self.things[e].flags |= flag::OUT;
                        state = 0x2D;
                        continue;
                    }
                    0x2D => {
                        // 0x1F539: up to six steps a tick.
                        left.0 = self.rocket(e, 6);
                        if self.effect(e).count < 0 {
                            self.things[e].state = 0x2E;
                        }
                        self.commit(e, self.g.x, self.g.y, self.g.z);
                    }
                    0x2E => {
                        // 0x1F65E: it goes off — a big blast (state 0x0A, from
                        // the next tick) where it is, and sixteen fires, each
                        // up to 440 away along x by one random heading and
                        // along y by another.
                        self.commit(e, g.x, g.y, g.z);
                        self.things[e].state = 0x0A;
                        self.things[e].flags &= !flag::OUT;
                        let maker = self.effect(e).owner;
                        left.1 = 16;
                        for _ in 0..16 {
                            let mut off = |turn: usize| {
                                let part =
                                    SIN[(self.rng.below(0xFF) as usize + turn) & 0xFF] as i32;
                                (self.rng.below(0x1B8) as i32 * part) >> 8
                            };
                            let x = (g.x as i32 + off(0)) as i16;
                            let y = (g.y as i32 + off(64)) as i16;
                            if let Some(fire) = self.make_effect((x, y, g.z)) {
                                self.things[fire].state = 0x07;
                                self.effect_mut(fire).owner = maker;
                            }
                        }
                    }
                    0x2F => {
                        // A puff of a rocket's trail.
                        anim = 0xF4;
                        self.things[e].state = 0x30;
                        state = 0x30;
                        continue;
                    }
                    0x30 => {
                        // 0x1F763: it drifts back 100..=129 a tick, against
                        // the heading it was left with, until its animation
                        // ends.
                        let far = self.rng.below(0x1E) as i32 + 0x64;
                        let (x, y) = step_along(g.x, g.y, t.facing.wrapping_add(0x80), far);
                        (self.g.x, self.g.y) = (x, y);
                        self.commit(e, x, y, g.z);
                        if self.anim_advance(e) {
                            self.things[e].state = 0x31;
                            self.things[e].flags |= flag::OUT;
                        }
                    }
                    0x34 => {
                        // 0x1F88C, a type-0x0C weapon going off: four vehicle
                        // blasts (state 0x0D) 128 away along the axes, then
                        // rings of small blasts (state 0x10) — eight at
                        // 221..=284, sixteen at 377..=440, and of thirty-two
                        // places at 533..=596 about one in seven. Then the
                        // record is freed.
                        let blast = Blast::about(&t, self.effect(e).owner);
                        (0..4).for_each(|k| blast.near(self, k << 6, 0x0D));
                        (0..8).for_each(|k| blast.ring(self, k << 5, 0x9C, 0x10));
                        (0..16).for_each(|k| blast.ring(self, k << 4, 0x138, 0x10));
                        for k in 0..32 {
                            if self.rng.below(7) == 0 {
                                blast.ring(self, k << 5, 0x1D4, 0x10);
                            }
                        }
                        left.0 = 0x20;
                        self.free(e);
                    }
                    0x35..=0x47 if revolt => {
                        if let Some(edi) = self.raid(e, &mut anim) {
                            left.0 = edi;
                        }
                    }
                    // 0, 0x13..=0x1C, 0x23..=0x25 and anything past 0x34: nothing.
                    _ => {}
                }
                break;
            }
            self.show(e, anim);
        }
    }
}
