//! MAIN.EXE 0x12880: post an event to everything in a box.
//!
//! The box is `w` by `d` centred on (x, y) and reaches from z up by `h`. The
//! routine looks through the tile lists of a 3 x 3 block of tiles and sets the
//! event bits (+0x0C) of each person, vehicle, dropped weapon and static whose
//! own box touches it; each kind of thing has its own half-width and height.
//! What the event then does is up to each thing's own update.
//!
//! When the source is an effect (a shot, fire or blast) its maker (+0x1C) is
//! recorded as the attacker (+0x16) of what is hit, and — unless bit 7 is among
//! the event bits, as it is for blasts — the maker and people on the maker's
//! side are passed over. "Side" is worked out from record numbers: people come
//! in groups of eight records, and a person belongs with its own group and
//! with its leader's.

use crate::{
    grid::DIM,
    math::atan,
    thing::{flag, kind, Body, Ped},
    world::FIRST_PERSON,
    World,
};

/// Half-width and height of a static's box by its state byte (jump table
/// 0x127D0); `None` for kinds that cannot be hit. `marks` is false for the one
/// kind (0x19) that counts as hit without getting the event.
fn static_box(state: u8) -> Option<(i32, i32, bool)> {
    Some(match state {
        0x01 | 0x1A | 0x1B => (0x40, 0x100, true),
        0x04..=0x09 | 0x12 | 0x13 => (0x40, 0x80, true),
        0x0B => (0x20, 0x190, true),
        0x0C | 0x0F | 0x10 => (0x80, 0x180, true),
        0x16 | 0x17 => (0x40, 0x170, true),
        0x19 => (0x40, 0x100, false),
        0x1C | 0x26 | 0x27 | 0x29 => (0x80, 0x100, true),
        _ => return None,
    })
}

/// 0x127A0: the maker of a shot becomes the attacker, unless there is none.
fn record(attacker: &mut u16, maker: u16) {
    if maker != 0 {
        *attacker = maker;
    }
}

/// Group of eight people records a pointer falls in, as the original works it
/// out in two ways: from addresses (signed, rounding toward zero) ...
pub(crate) fn group_by_address(ptr: u16) -> i32 {
    (ptr as i32 - 2) / 0x5C / 8
}

/// ... and from the pointer itself (unsigned, so pointer 0 gives a huge number).
pub(crate) fn group_by_pointer(ptr: u16) -> u32 {
    (ptr as u32).wrapping_sub(2) / 0x2E0
}

impl World {
    /// Kind (+0x1C) and leader (+0x20) of the maker of a shot. The original
    /// reads them from whatever record the pointer hits: for a shot nobody made (an air
    /// raid's), two bytes before the first person's, where its heading and pitch are for the kind and
    /// how near it had come at a wall (+0x1E) for the leader; and a person's that has
    /// been given up still. For a pointer to anything else the engine takes 0 for both
    /// and counts the case.
    fn maker_fields(&mut self, maker: u16) -> (u16, u16) {
        let at = self.index_of(if maker == 0 { FIRST_PERSON } else { maker });
        let found = at.map(|i| &self.things[i]);
        match found.and_then(|t| t.ped().map(|m| (t, m))) {
            Some((t, m)) if maker == 0 => (t.facing as u16 | (t.aim as u16) << 8, m.dist_mark),
            Some((_, m)) => (m.kind, m.leader),
            None => {
                self.stray_makers += 1;
                (0, 0)
            }
        }
    }

    /// 0x1295A..0x12A97 (and 0x13A55..0x13B62 for bullets): is the person `p`
    /// (pointer `ptr`) on the side of the maker of a shot? An agent in the
    /// maker's group of eight records is; so is anyone tied to the maker's
    /// group through a leader. For bullets (`guards`) people of kinds 4 and 8
    /// also spare each other.
    fn same_side(&mut self, maker: u16, ptr: u16, p: &Ped, guards: bool) -> bool {
        if p.kind & kind::AGENT != 0 && group_by_address(maker) == group_by_address(ptr) {
            return true;
        }
        let (makers_kind, makers_leader) = self.maker_fields(maker);
        if guards && p.kind & 0x0C != 0 && makers_kind & 0x0C != 0 {
            return true;
        }
        if p.leader == 0 && makers_leader == 0 {
            return false;
        }
        let (a, b) = (group_by_pointer(maker), group_by_pointer(p.leader));
        let (c, e) = (group_by_pointer(ptr), group_by_pointer(makers_leader));
        b == a || e == c || e == b
    }

    /// 0x14620: the first thing whose box touches the box (w by d centred on
    /// x, y; from z up by h), looking through the tile lists column by column
    /// as 0x13870 does. Asked on behalf of person `src`, who is not found
    /// itself; nor is anything down (flag 0x100). What counts:
    /// * a person (box 0x20 each way, 0x100 tall) who is not inside something
    ///   (flag 1) — but not one of `src`'s own eight records if `src` is an
    ///   agent, not a guard if `src` is one (kind bits 2-3), not a follower
    ///   of `src`;
    /// * a vehicle (0x80) `src` is not driving;
    /// * a weapon of type 0x0C lying about (0x40);
    /// * statics of kinds 1, 0x19, 0x1A (0x40), 0xB (0x20, 0x190 tall), 0xC
    ///   (0x80, 0x180 tall), 0x16 (0x40, 0x170 tall), 0x1C, 0x26, 0x27 and
    ///   0x29 (0x80).
    pub(crate) fn first_in_box(
        &self,
        src: usize,
        (x, y, z): (i16, i16, i16),
        (w, d, h): (i16, i16, i16),
    ) -> Option<usize> {
        let (x, y, z) = (x as i32, y as i32, z as i32);
        let (w, d, h) = (w as i32, d as i32, h as i32);
        if y - d <= 0 {
            return None;
        }
        let me = self.things[src];
        let my_kind = me.ped().map_or(0, |p| p.kind);
        let mut cx = (x - w) & 0xFF00;
        while ((x + w) & 0xFF00) >= cx {
            let mut cy = (y - d) & 0xFF00;
            while ((y + d) & 0xFF00) >= cy {
                let cell = (((cy & 0x7F00) >> 1) | ((cx >> 8) & 0x7F)) as usize;
                for &j in self.grid.at(cell) {
                    let j = j as usize;
                    let t = self.things[j];
                    if j == src || t.flags & flag::DOWN != 0 {
                        continue;
                    }
                    let touches = |half: i32, tall: i32| {
                        let (tx, ty, tz) = (t.x as i32, t.y as i32, t.z as i32);
                        tx + half >= x - w / 2
                            && tx - half <= x + w / 2
                            && ty + half >= y - d / 2
                            && ty - half <= y + d / 2
                            && tz + tall >= z
                            && tz <= z + h
                    };
                    let found = match t.body {
                        Body::Ped(p) => {
                            t.flags & flag::OUT == 0
                                && !(my_kind & kind::AGENT != 0
                                    && group_by_address(me.ptr) == group_by_address(t.ptr))
                                && !(my_kind & 0x0C != 0 && p.kind & 0x0C != 0)
                                && p.leader != me.ptr
                                && touches(0x20, 0x100)
                        }
                        Body::Car(c) => touches(0x80, 0x100) && c.driver != me.ptr,
                        Body::Weapon(_) => {
                            t.state == 0x0C && t.flags & flag::OUT == 0 && touches(0x40, 0x100)
                        }
                        Body::Static(_) => match t.state {
                            0x01 | 0x19 | 0x1A => touches(0x40, 0x100),
                            0x0B => touches(0x20, 0x190),
                            0x0C => touches(0x80, 0x180),
                            0x16 => touches(0x40, 0x170),
                            0x1C | 0x26 | 0x27 | 0x29 => touches(0x80, 0x100),
                            _ => false,
                        },
                        _ => false,
                    };
                    if found {
                        return Some(j);
                    }
                }
                cy += 0x100;
            }
            cx += 0x100;
        }
        None
    }

    /// 0x13870: what a bullet does at one point of its flight. Everything
    /// whose box touches the box (w by d centred on x, y; from z up by h) is
    /// dealt with, and the result says whether anything stopped the bullet:
    /// * a person not on the maker's side: the maker is recorded as attacker,
    ///   then armour decides — chest level 0 is always hit, levels 1, 2, 3 one
    ///   time in 2, 4, 6. A hit takes 1 health, sets the event bits and +0x5B
    ///   (the bullet's heading). A person holding an unspent weapon of type
    ///   0x11 stops the bullet unharmed;
    /// * a vehicle not driven by the maker: event, attacker, 1 health;
    /// * a weapon of type 0x0C on the ground: event;
    /// * statics by kind: most take the event and lose 1 of +0x14; kinds 0x12
    ///   and 0x13 do so without stopping the bullet; kind 0x19 only stops it.
    ///
    /// Things that are down (flag 0x100) are passed over, whatever they are.
    pub(crate) fn shot_hit(
        &mut self,
        src: usize,
        (x, y, z): (i16, i16, i16),
        (w, d, h): (i16, i16, i16),
        bits: u16,
    ) -> bool {
        let (x, y, z) = (x as i32, y as i32, z as i32);
        let (w, d, h) = (w as i32, d as i32, h as i32);
        if y - d <= 0 {
            return false;
        }
        let source = self.things[src];
        let maker = match source.body {
            Body::Effect(e) => e.owner,
            _ => 0,
        };
        let mut stopped = false;
        // Tile columns from x - w to x + w, and in each the rows from y - d to y + d.
        let mut cx = (x - w) & 0xFF00;
        while ((x + w) & 0xFF00) >= cx {
            let mut cy = (y - d) & 0xFF00;
            while ((y + d) & 0xFF00) >= cy {
                let cell = (((cy & 0x7F00) >> 1) | ((cx >> 8) & 0x7F)) as usize;
                // As in the area hit: at most 0x400 entries are walked, and no tile holds that many.
                for k in 0..self.grid.at(cell).len() {
                    let j = self.grid.at(cell)[k] as usize;
                    let t = self.things[j];
                    if j == src || t.flags & flag::DOWN != 0 {
                        continue;
                    }
                    let touches = |half: i32, tall: i32| {
                        let (tx, ty, tz) = (t.x as i32, t.y as i32, t.z as i32);
                        tx + half >= x - w / 2
                            && tx - half <= x + w / 2
                            && ty + half >= y - d / 2
                            && ty - half <= y + d / 2
                            && tz + tall >= z
                            && tz <= z + h
                    };
                    match t.body {
                        Body::Ped(p) => {
                            if t.flags & flag::OUT != 0 || !touches(0x20, 0x100) {
                                continue;
                            }
                            let held = self.weapon_at(p.in_hand);
                            let shielded =
                                held.is_some_and(|(kind, ammo)| kind == 0x11 && ammo >= 0);
                            if shielded {
                                stopped = true;
                                continue;
                            }
                            if t.ptr == maker || self.same_side(maker, t.ptr, &p, true) {
                                continue;
                            }
                            let odds = [1, 2, 4, 6][(p.mods >> 5 & 3) as usize];
                            let Body::Ped(p) = &mut self.things[j].body else {
                                unreachable!()
                            };
                            record(&mut p.attacker, maker);
                            if odds > 1 && self.rng.below(odds) != 0 {
                                continue;
                            }
                            p.health = p.health.wrapping_sub(1);
                            p.event |= bits;
                            p.saved_facing = source.facing;
                        }
                        Body::Car(c) => {
                            // A vehicle with no driver and a shot with no maker also match.
                            if !touches(0x80, 0x100) || c.driver == maker {
                                continue;
                            }
                            let Body::Car(c) = &mut self.things[j].body else {
                                unreachable!()
                            };
                            c.event |= bits;
                            record(&mut c.attacker, maker);
                            c.health = c.health.wrapping_sub(1);
                        }
                        Body::Weapon(_) => {
                            if t.state != 0x0C || t.flags & flag::OUT != 0 || !touches(0x40, 0x100)
                            {
                                continue;
                            }
                            if let Body::Weapon(wp) = &mut self.things[j].body {
                                wp.event |= bits;
                            }
                        }
                        Body::Static(_) => {
                            // (half-width, height, takes the event, loses 1, attacker, stops the bullet)
                            let (half, tall, event, wear, blame, stops) = match t.state {
                                0x01 | 0x1A | 0x1B => (0x40, 0x100, true, true, false, true),
                                0x0B => (0x20, 0x190, true, true, false, true),
                                0x0C => (0x80, 0x180, true, true, false, true),
                                0x12 | 0x13 => (0x40, 0x80, true, true, false, false),
                                0x16 => (0x40, 0x170, true, true, false, true),
                                0x19 => (0x40, 0x100, false, false, false, true),
                                0x1C..=0x1E => (0x80, 0x100, true, true, false, true),
                                0x26 | 0x27 | 0x29 => (0x80, 0x100, true, false, true, true),
                                _ => continue,
                            };
                            if !touches(half, tall) {
                                continue;
                            }
                            let Body::Static(s) = &mut self.things[j].body else {
                                unreachable!()
                            };
                            if event {
                                s.event |= bits;
                            }
                            if wear {
                                s.health = s.health.wrapping_sub(1);
                            }
                            if blame {
                                record(&mut s.attacker, maker);
                            }
                            if !stops {
                                continue;
                            }
                        }
                        Body::Effect(_) => continue,
                    }
                    stopped = true;
                }
                cy += 0x100;
            }
            cx += 0x100;
        }
        stopped
    }

    /// Returns whether anything was hit.
    pub(crate) fn area_hit(
        &mut self,
        src: usize,
        (x, y, z): (i16, i16, i16),
        (w, d, h): (i16, i16, i16),
        bits: u16,
    ) -> bool {
        let (x, y, z, h) = (x as i32, y as i32, z as i32, h as i32);
        let (half_w, half_d) = (w as i32 / 2, d as i32 / 2);
        // Only the y edge is checked against the map's rim.
        let first_row = y - half_d - 0x100;
        if first_row <= 0 {
            return false;
        }
        let first = (((x - half_w - 0x100) >> 8) & 0x7F) | ((first_row & 0x7F00) >> 1);
        let source = self.things[src];
        // The maker of a shot or blast; `None` for other sources. The original
        // goes by the record's type byte, and freeing a record clears just
        // that: a fire that went out over air earlier in the same tick (state
        // 7 runs on) is no longer an effect here — it has no maker, spares
        // nobody and names no attacker.
        let maker = match source.body {
            Body::Effect(e) if !source.freed => Some(e.owner),
            _ => None,
        };
        let mut any = false;
        for row in 0..3 {
            for column in 0..3 {
                // The original steps a raw pointer: past the grid's end it reads
                // the tables behind it. Those cells are empty here.
                let cell = (first + row * 128 + column) as usize;
                if cell >= DIM * DIM {
                    continue;
                }
                // The original stops after 0x400 list entries; no tile holds that many.
                // Nothing below changes a tile list, so the list is walked in place.
                for k in 0..self.grid.at(cell).len() {
                    let j = self.grid.at(cell)[k] as usize;
                    let t = self.things[j];
                    if j == src {
                        continue;
                    }
                    let touches = |half: i32, tall: i32| {
                        let (tx, ty, tz) = (t.x as i32, t.y as i32, t.z as i32);
                        tx + half >= x - half_w
                            && tx - half <= x + half_w
                            && ty + half >= y - half_d
                            && ty - half <= y + half_d
                            && tz + tall >= z
                            && tz <= z + h
                    };
                    let spared = match (maker, t.body) {
                        (Some(m), Body::Ped(p)) if t.flags & (flag::DOWN | flag::OUT) == 0 => {
                            bits & 0x80 == 0 && self.same_side(m, t.ptr, &p, false)
                        }
                        _ => false,
                    };
                    match &mut self.things[j].body {
                        Body::Ped(p) => {
                            if t.flags & (flag::DOWN | flag::OUT) != 0
                                || spared
                                || !touches(0x20, 0x100)
                            {
                                continue;
                            }
                            if let Some(m) = maker {
                                if m == t.ptr && bits & 0x80 == 0 {
                                    continue;
                                }
                                record(&mut p.attacker, m);
                            }
                            p.event |= bits;
                            // Where the blow came from: a vehicle's heading, else the direction from the source.
                            p.saved_facing = match source.body {
                                Body::Car(_) if !source.freed => source.facing,
                                _ => atan(t.x.wrapping_sub(source.x), t.y.wrapping_sub(source.y))
                                    as u8,
                            };
                        }
                        Body::Weapon(wp) => {
                            if t.state != 0x0C || !touches(0x40, 0x100) {
                                continue;
                            }
                            wp.event |= bits;
                            maker.into_iter().for_each(|m| record(&mut wp.attacker, m));
                        }
                        Body::Car(c) => {
                            if !touches(0x80, 0x100) {
                                continue;
                            }
                            c.event |= bits;
                            maker.into_iter().for_each(|m| record(&mut c.attacker, m));
                        }
                        Body::Static(s) => match static_box(t.state) {
                            Some((half, tall, marks)) if touches(half, tall) => {
                                if marks {
                                    s.event |= bits;
                                }
                                // Kind 0x0B gets the event but no attacker.
                                if marks && t.state != 0x0B {
                                    maker.into_iter().for_each(|m| record(&mut s.attacker, m));
                                }
                            }
                            _ => continue,
                        },
                        // Effects are not hit.
                        Body::Effect(_) => continue,
                    }
                    any = true;
                }
            }
        }
        any
    }
}
