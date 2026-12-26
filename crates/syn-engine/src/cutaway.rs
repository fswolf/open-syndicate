//! Agents out of sight, shown. **Not the original's**, which draws no one who
//! stands in a tile numbered 4 (the insides of buildings) and puts the walls
//! and roofs back over anyone behind them: of the team only the numbers over
//! their heads are then seen. What the mission does is not touched by this;
//! `syn-mission` asks for it when the player wants it.
//!
//! Round an agent of the team who cannot be seen the map is drawn without
//! what is higher than the layer the agent stands in, by the same routines
//! and lists as the rest (`screen`): the floors and the feet of the walls
//! stay, and whoever is in there is drawn.

use crate::{
    blocks::Blocks,
    panel::Draw,
    screen::{self, Art, Listed, Scene, Tiles, HEIGHT, WIDTH},
    thing::{flag, Body},
    World,
};
use std::collections::BTreeMap;
use syn_formats::image::Indexed;

/// The passes an opening takes to be whole.
const WHOLE: u8 = 4;
/// Half its width and height then, in pixels of the screen.
const REACH: (i32, i32) = (96, 56);
/// Which pixels of its rim go first: a 4 x 4 pattern, in sixteenths.
const RIM: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// A colour no sprite has.
const NONE: u8 = 0xFF;

/// A place of the screen where the map is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    /// Whom it is for: the number of the thing drawn, an agent or what the agent rides in.
    thing: usize,
    pub at: (i32, i32),
    /// The highest layer still drawn.
    pub top: u8,
    /// How far it has got, 1 to `WHOLE`.
    grown: u8,
}

/// The middle of an opening for a thing drawn there: at the height of a person's.
fn middle((x, y): (i32, i32)) -> (i32, i32) {
    (x, y - 16)
}

impl Opening {
    #[cfg(test)]
    pub(crate) fn whole(at: (i32, i32), top: u8) -> Opening {
        Opening {
            thing: 0,
            at,
            top,
            grown: WHOLE,
        }
    }

    /// Is a pixel of the screen open? The rim is, pixel by pixel, less and
    /// less.
    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        let grown = self.grown as i64;
        let r = |r: i32| r as i64 * grown;
        let (rx, ry) = (r(REACH.0), r(REACH.1));
        let square = |v: i64| v * v;
        // How far out, of 1024 at the edge.
        let out = 1024
            * square(WHOLE as i64)
            * (square(dx as i64) * square(ry) + square(dy as i64) * square(rx))
            / (square(rx) * square(ry)).max(1);
        let rim = RIM[(y & 3) as usize][(x & 3) as usize] as i64;
        out < 640 + 24 * rim
    }

    /// Each of its pixels on a page so wide and high, by its number.
    pub(crate) fn each(&self, (wide, high): (i32, i32), mut f: impl FnMut(usize)) {
        let (x0, x1) = ((self.at.0 - REACH.0).max(0x80), self.at.0 + REACH.0);
        let (y0, y1) = ((self.at.1 - REACH.1).max(0), self.at.1 + REACH.1);
        for y in y0..=y1.min(high - 1) {
            for x in x0..=x1.min(wide - 1) {
                if self.has((x, y)) {
                    f((y * wide + x) as usize);
                }
            }
        }
    }

    /// The blocks (32 x 16, from the panel's edge) it can touch.
    fn touches(&self, (bx, by): (usize, usize)) -> bool {
        let (x, y) = (0x80 + 32 * bx as i32, 16 * by as i32);
        x + 32 > self.at.0 - REACH.0
            && x <= self.at.0 + REACH.0
            && y + 16 > self.at.1 - REACH.1
            && y <= self.at.1 + REACH.1
    }
}

/// The openings of a mission, one for each place of the team.
#[derive(Debug, Clone, Default)]
pub struct Cutaway {
    team: [Option<Opening>; 4],
}

impl Cutaway {
    /// A pass: who of the team is out of sight now, and over the page as
    /// the original has it the map opened there.
    pub fn pass(&mut self, page: &mut Indexed, w: &World, art: Art, blocks: &mut Blocks) {
        let scene = w.scene();
        let listed = scene.listed(w.view);
        let members: Vec<usize> = w.team().collect();
        for (n, open) in self.team.iter_mut().enumerate() {
            let seen = members
                .get(n)
                .filter(|&&i| w.in_team(i) && w.things[i].flags & flag::DOWN == 0)
                // One who rides is where the vehicle is.
                .map(|&i| w.ridden(i).unwrap_or(i))
                .and_then(|i| listed.iter().find(|l| l.0 == i).copied());
            let grown = open.map_or(0, |o| o.grown);
            let Some((i, x, y)) = seen else {
                *open = None;
                continue;
            };
            let layer = w.things[i].z as i32 >> 7;
            // Open, it takes more to be shut again than it took to open.
            let least = if grown == 0 { 2 } else { 3 };
            let hidden =
                (0..12).contains(&layer) && in_sight(&scene, (i, x, y), art, blocks) < least;
            let grown = if hidden {
                (grown + 1).min(WHOLE)
            } else {
                grown.saturating_sub(1)
            };
            *open = (grown > 0).then_some(Opening {
                thing: i,
                at: middle((x, y)),
                top: layer.clamp(0, 11) as u8,
                grown,
            });
        }
        self.open(page, &scene, &listed, w.view, art, blocks);
    }

    /// The map opened over a page with a scene on it — the pass's, or one between two of them.
    pub(crate) fn open(
        &self,
        page: &mut Indexed,
        scene: &Scene,
        listed: &[Listed],
        view: (i16, i16),
        art: Art,
        blocks: &mut Blocks,
    ) {
        let (wide, high) = (page.width as i32, page.height as i32);
        for (top, here) in self.placed(scene, view) {
            let touched = |b| here.iter().any(|o| o.touches(b));
            let mut under = Indexed::new(page.width, page.height);
            let mut tiles = Tiles::new(scene.surface, art.tiles, blocks).up_to(top);
            screen::background_of(&mut under, view, &mut tiles, touched);
            let back = under.clone();
            let things = scene.drawn(listed, art.looks(), Some(top));
            screen::paint(&mut under, &back, &things, art.sprites, &mut tiles);
            for o in &here {
                o.each((wide, high), |at| page.pixels[at] = under.pixels[at]);
            }
        }
    }

    /// The openings where they are in a scene, by the highest layer drawn there. The lower
    /// layers first: an agent on a roof is not cut away for one below it.
    pub(crate) fn placed(&self, scene: &Scene, view: (i16, i16)) -> BTreeMap<u8, Vec<Opening>> {
        let mut all: BTreeMap<u8, Vec<Opening>> = BTreeMap::new();
        for o in self.openings() {
            all.entry(o.top).or_default().push(Opening {
                at: middle(scene.place(o.thing, view)),
                ..o
            });
        }
        all
    }

    #[cfg(test)]
    pub(crate) fn of(two: [Opening; 2]) -> Cutaway {
        Cutaway {
            team: [Some(two[0]), Some(two[1]), None, None],
        }
    }

    pub fn openings(&self) -> impl Iterator<Item = Opening> + '_ {
        self.team.iter().flatten().copied()
    }

    /// The highest layer drawn at a pixel of the screen; `None` where the
    /// map is not open.
    pub fn top(&self, (x, y): (u16, u16)) -> Option<u8> {
        let has = |o: &Opening| x >= 0x80 && o.has((x as i32, y as i32));
        self.openings().filter(has).map(|o| o.top).max()
    }
}

impl World {
    /// The vehicle an agent is in, if the agent is not drawn itself.
    fn ridden(&self, i: usize) -> Option<usize> {
        let t = &self.things[i];
        match t.body {
            Body::Ped(p) if t.flags & flag::OUT != 0 && p.vehicle != 0 => self.index_of(p.vehicle),
            _ => None,
        }
    }
}

/// How much of a thing the original's drawing leaves to be seen of the
/// tiles, in quarters.
fn in_sight(scene: &Scene, listed: Listed, art: Art, blocks: &mut Blocks) -> usize {
    let pieces = scene.thing_drawn(listed, art.looks(), None);
    let mut page = Indexed::new(WIDTH, HEIGHT);
    page.pixels.fill(NONE);
    let back = page.clone();
    let mut tiles = Tiles::new(scene.surface, art.tiles, blocks);
    let left = |p: &Indexed| p.pixels.iter().filter(|&&c| c != NONE).count();
    let mut paint = |pieces: &[Draw]| {
        screen::paint(&mut page, &back, pieces, art.sprites, &mut tiles);
        left(&page)
    };
    let (own, over): (Vec<_>, Vec<_>) = pieces
        .into_iter()
        .partition(|d| !matches!(d, Draw::Behind { .. }));
    let whole = paint(&own);
    // Nothing drawn: in a tile numbered 4 — or off the screen's edge,
    // where nothing is lost by opening it.
    match whole {
        0 => 0,
        n => paint(&over) * 4 / n,
    }
}
