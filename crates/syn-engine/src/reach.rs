//! What a Persuadertron reaches, shown. **Not the original's**, which shows nothing of one until
//! somebody is won over. The mission knows nothing of this and is asked nothing that changes it.
//!
//! * *The place it reaches* (`effects`, state 0x32): a square on the ground round whoever has one
//!   in hand, a tile and a quarter wide, and more with better eyes. Whoever stands in it is asked.
//! * *Whom it would win* (`people::persuade`): those in it or near it have a line drawn round them,
//!   in one colour if they would come and in another if there are too few followers for them yet.
//!   Of anybody out of sight no line is seen.

use crate::{
    between::{pixel_of, Places, Shot},
    blocks::{Blocks, ACROSS, DOWN},
    cutaway::Cutaway,
    hit::{group_by_address, group_by_pointer},
    screen::{self, Art, Tiles, HEIGHT, PANEL, WIDTH},
    thing::{flag, kind},
    World,
};
use syn_formats::image::Indexed;

/// Half as wide as a person is to a hit (`hit::area_hit`), and as high.
const PERSON: (i32, i32) = (0x20, 0x100);
/// So far outside it people are marked, too: two tiles.
const NEAR: i32 = 0x200;
/// The weapon's type.
const PERSUADER: u8 = 1;

/// What a dot of a picture has over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Hint {
    #[default]
    None,
    /// The edge of what is reached.
    Edge,
    /// Round somebody who would come.
    Comes,
    /// Round somebody who would not, for want of followers.
    NotYet,
}

/// The hints on a picture, `WIDTH` x `HEIGHT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hints {
    pub dots: Vec<Hint>,
}

/// Somebody with one in hand, and how far off, along either axis, a person's place can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Holder {
    thing: usize,
    reach: i32,
}

impl World {
    /// Those of the player here who have one in hand and are not in a vehicle.
    fn holders(&self) -> Vec<Holder> {
        let holds = |&i: &usize| {
            let on_foot = self.in_team(i) && self.things[i].flags & (flag::DOWN | flag::OUT) == 0;
            let has = || match self.ped(i).in_hand {
                0 => None,
                ptr => self.weapon_fields(ptr),
            };
            on_foot && has().is_some_and(|w| w.0 == PERSUADER)
        };
        let holder = |i: usize| {
            // Boxes of 256, one and as many more each way as the eyes' level.
            let eyes = (self.ped(i).mods & 0x1800) >> 11;
            Holder {
                thing: i,
                reach: 0x80 + 0x80 * eyes as i32 + PERSON.0,
            }
        };
        self.own().filter(holds).map(holder).collect()
    }

    /// What there is to say of a person: nothing of who is the player's already, or too far off.
    fn persuasion(&self, holders: &[Holder], i: usize) -> Hint {
        let t = &self.things[i];
        let Some(p) = t.ped() else { return Hint::None };
        if t.freed || t.flags & (flag::DOWN | flag::OUT) != 0 {
            return Hint::None;
        }
        // (Those with none of these bits are never won.)
        const ANYBODY: u16 = 0x01 | kind::AGENT | 0x04 | 0x08 | 0x10;
        let mut hint = Hint::None;
        for h in holders {
            let by = &self.things[h.thing];
            let off = |a: i16, b: i16| (a as i32 - b as i32).abs();
            let far =
                off(t.x, by.x).max(off(t.y, by.y)) > h.reach + NEAR || off(t.z, by.z) > PERSON.1;
            let theirs = group_by_address(t.ptr) == group_by_address(by.ptr)
                || p.leader != 0 && group_by_pointer(p.leader) == group_by_pointer(by.ptr);
            if far || theirs || p.kind & ANYBODY == 0 {
                continue;
            }
            match self.wins_over(by.ptr, i) {
                Some(true) => return Hint::Comes,
                Some(false) => hint = Hint::NotYet,
                None => {}
            }
        }
        hint
    }

    /// The hints on the picture `part` of the way from where the last pass drew it (`between`);
    /// `None` if nobody has one in hand.
    pub fn hints(
        &self,
        was: &Places,
        part: i32,
        cutaway: &Cutaway,
        art: Art,
        blocks: &mut Blocks,
    ) -> Option<Hints> {
        let holders = self.holders();
        if holders.is_empty() {
            return None;
        }
        let shot = self.shot(was, part);
        let of: Vec<Hint> = shot
            .listed
            .iter()
            .map(|l| self.persuasion(&holders, l.0))
            .collect();
        let mut whose = self.whose(&shot, &of, None, art, blocks);
        for (top, here) in cutaway.placed(&shot.scene, shot.view) {
            let under = self.whose(&shot, &of, Some(top), art, blocks);
            for o in here {
                o.each((PAGE.0 as i32, PAGE.1 as i32), |at| whose[at] = under[at]);
            }
        }
        let mut page = vec![Hint::None; PAGE.0 * PAGE.1];
        for h in &holders {
            self.edge(&shot, h, |at| {
                // (Under whoever stands on it.)
                if whose[at] == Who::Map {
                    page[at] = Hint::Edge;
                }
            });
        }
        for y in 1..PAGE.1 - 1 {
            for x in 1..PAGE.0 - 1 {
                let at = y * PAGE.0 + x;
                let beside = [at - 1, at + 1, at - PAGE.0, at + PAGE.0];
                let round = beside.iter().find_map(|&b| match whose[b] {
                    Who::Hinted(h) if whose[at] != whose[b] => Some(h),
                    _ => None,
                });
                if let Some(h) = round {
                    page[at] = h;
                }
            }
        }
        let mut dots = vec![Hint::None; WIDTH * HEIGHT];
        let (dx, dy) = shot.cut;
        for y in 0..HEIGHT {
            for x in PANEL as usize + 1..WIDTH {
                dots[y * WIDTH + x] = page[(y + dy) * PAGE.0 + x + dx];
            }
        }
        Some(Hints { dots })
    }

    /// Whose each dot of the page is, drawn up to a layer.
    fn whose(
        &self,
        shot: &Shot,
        of: &[Hint],
        top: Option<u8>,
        art: Art,
        blocks: &mut Blocks,
    ) -> Vec<Who> {
        const OTHER: u8 = 0x10;
        let mut page = Indexed::new(PAGE.0, PAGE.1);
        let back = page.clone();
        let mut tiles = Tiles::new(self.surface(), art.tiles, blocks);
        if let Some(top) = top {
            tiles = tiles.up_to(top);
        }
        for (&listed, &hint) in shot.listed.iter().zip(of) {
            let pieces = shot.scene.drawn(&[listed], art.looks(), top);
            let ink = Some(OTHER + hint as u8);
            screen::paint_in(&mut page, &back, &pieces, art.sprites, &mut tiles, ink);
        }
        let who = |&c: &u8| match c.checked_sub(OTHER) {
            None => Who::Map,
            Some(n) if n == Hint::Comes as u8 => Who::Hinted(Hint::Comes),
            Some(n) if n == Hint::NotYet as u8 => Who::Hinted(Hint::NotYet),
            Some(_) => Who::Other,
        };
        page.pixels.iter().map(who).collect()
    }

    /// The dots of the edge of what a holder reaches, in dashes that go round.
    fn edge(&self, shot: &Shot, h: &Holder, mut dot: impl FnMut(usize)) {
        const DASH: i32 = 6;
        let t = &shot.scene.things[h.thing];
        let (u0, v0) = pixel_of(shot.view);
        let r = h.reach;
        let corners = [(-r, -r), (r, -r), (r, r), (-r, r)];
        let mut along = (self.tick % (2 * DASH as u64)) as i32;
        for n in 0..4 {
            let ((ax, ay), (bx, by)) = (corners[n], corners[(n + 1) % 4]);
            // (A side is an eighth of that across the screen.)
            let steps = 2 * r / 8;
            for s in 0..steps {
                along += 1;
                if (along / DASH) % 2 != 0 {
                    continue;
                }
                let (x, y) = (
                    t.x as i32 + ax + (bx - ax) * s / steps,
                    t.y as i32 + ay + (by - ay) * s / steps,
                );
                let at = (
                    ((x - y) >> 3) - u0 + PANEL,
                    (((x + y) / 2 - t.z as i32) >> 3) - v0 + 16,
                );
                if (0..PAGE.0 as i32).contains(&at.0) && (0..PAGE.1 as i32).contains(&at.1) {
                    dot(at.1 as usize * PAGE.0 + at.0 as usize);
                }
            }
        }
    }
}

/// The page a picture is cut from.
const PAGE: (usize, usize) = (WIDTH + ACROSS, HEIGHT + DOWN);

/// Whose a dot is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Map,
    Other,
    Hinted(Hint),
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
