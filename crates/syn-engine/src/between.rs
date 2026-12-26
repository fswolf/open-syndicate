//! The pictures between two passes. **Not the original's**, which draws one a pass, ten a
//! second, in which people walk by two or three pixels and the view moves by sixty-four.
//!
//! The original draws, reckons the next pass at once (its orders and its tick), and then waits
//! for its timer before it draws that. So in the wait it is known where everything is going,
//! and things are shown on their way there: from where the last picture had them to where the
//! next one will. They are never behind the original's. What a thing looks like, what has come
//! and what has gone is seen as soon as it is reckoned, with the sounds of it.
//!
//! The view alone is only known as a picture is drawn (0x1E400); it gets to its place in the
//! wait after that.
//!
//! The mission knows nothing of this, and is asked nothing: the same routines draw another
//! `Scene`, on a page a block wider and higher, from which the screen is cut.

use crate::{
    blocks::{Blocks, ACROSS, DOWN},
    cutaway::Cutaway,
    pick::sort_key,
    screen::{self, Art, Listed, Mark, Scene, Tiles, HEIGHT, PANEL, WIDTH},
    thing::flag,
    World,
};
use std::borrow::Cow;
use syn_formats::image::Indexed;

/// All of the way from one pass to the next.
pub const WHOLE: i32 = 256;

/// Whatever is further from where it was than this, along either of the map's axes, did not
/// go there: four tiles. (A rocket does three in a pass.)
const FAR: i32 = 0x400;
/// The same for the view: a pass's two steps (0x1E400) are four at the most.
const FAR_VIEW: i16 = 4;

/// Where everything was as a pass was drawn, and the view before that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    view: (i16, i16),
    things: Vec<Was>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Was {
    at: (i16, i16, i16),
    freed: bool,
    made: u16,
}

/// What a picture is of: things where they are in it, the block its page begins at and how much
/// of the page's left and top is not in it, and the things drawn.
pub(crate) struct Shot<'a> {
    pub scene: Scene<'a>,
    pub view: (i16, i16),
    pub cut: (usize, usize),
    pub listed: Vec<Listed>,
}

/// From one number to another.
pub(crate) fn part_way(from: i32, to: i32, part: i32) -> i32 {
    to - (to - from) * (WHOLE - part) / WHOLE
}

/// The pixel of the whole map that a view begins at. A view's two words are an even number
/// apart, so it is a block's corner (32 x 16).
pub(crate) fn pixel_of((x, y): (i16, i16)) -> (i32, i32) {
    let (x, y) = (x as i32, y as i32);
    ((x - y) * 16, (x + y) * 8)
}

/// The view that begins at the corner of the block a pixel is in, and how far in it is.
pub(crate) fn view_at((x, y): (i32, i32)) -> ((i16, i16), (usize, usize)) {
    let (a, b) = (x.div_euclid(ACROSS as i32), y.div_euclid(DOWN as i32));
    let within = (x.rem_euclid(ACROSS as i32), y.rem_euclid(DOWN as i32));
    (
        ((a + b) as i16, (b - a) as i16),
        (within.0 as usize, within.1 as usize),
    )
}

impl World {
    /// As they are now; `view` is what the view was.
    pub fn places(&self, view: (i16, i16)) -> Places {
        let was = |t: &crate::Thing| Was {
            at: (t.x, t.y, t.z),
            freed: t.freed,
            made: t.made,
        };
        Places {
            view,
            things: self.things.iter().map(was).collect(),
        }
    }

    /// The scene with everything `part` of the way from where it was.
    pub(crate) fn part_way(&self, was: &Places, part: i32) -> Scene<'_> {
        let mut things = self.things.clone();
        for (t, w) in things.iter_mut().zip(&was.things) {
            let near = |a: i16, b: i16| (a as i32 - b as i32).abs() <= FAR;
            let same = !t.freed && !w.freed && t.made == w.made;
            if !same || !near(t.x, w.at.0) || !near(t.y, w.at.1) || !near(t.z, w.at.2) {
                continue;
            }
            let way = |from: i16, to: i16| part_way(from as i32, to as i32, part) as i16;
            (t.x, t.y, t.z) = (way(w.at.0, t.x), way(w.at.1, t.y), way(w.at.2, t.z));
        }
        Scene {
            things: Cow::Owned(things),
            ..self.scene()
        }
    }

    /// What the picture `part` of the way is of.
    pub(crate) fn shot(&self, was: &Places, part: i32) -> Shot<'_> {
        let part = part.clamp(0, WHOLE);
        let scene = self.part_way(was, part);
        let far = |a: i16, b: i16| (a - b).abs() > FAR_VIEW;
        let from = match far(was.view.0, self.view.0) || far(was.view.1, self.view.1) {
            true => self.view,
            false => was.view,
        };
        let ((x0, y0), (x1, y1)) = (pixel_of(from), pixel_of(self.view));
        let (view, cut) = view_at((part_way(x0, x1, part), part_way(y0, y1, part)));
        let listed = self.listed_between(&scene, view, from != self.view);
        Shot {
            scene,
            view,
            cut,
            listed,
        }
    }

    /// The map's part of the screen (`WIDTH` x `HEIGHT`; nothing of use under the panel)
    /// `part` of the way, of `WHOLE`, from where the last pass drew it: the things, the map
    /// opened round agents out of sight, and the team's marks.
    pub fn between(
        &self,
        was: &Places,
        part: i32,
        cutaway: &Cutaway,
        marks: &[Mark],
        art: Art,
        blocks: &mut Blocks,
    ) -> Indexed {
        let Shot {
            scene,
            view,
            cut: (dx, dy),
            listed,
        } = self.shot(was, part);
        let mut page = Indexed::new(WIDTH + ACROSS, HEIGHT + DOWN);
        let mut tiles = Tiles::new(&self.surface, art.tiles, blocks);
        screen::background(&mut page, view, &mut tiles);
        let back = page.clone();
        let things = scene.drawn(&listed, art.looks(), None);
        screen::paint(&mut page, &back, &things, art.sprites, &mut tiles);
        cutaway.open(&mut page, &scene, &listed, view, art, blocks);
        let marks = scene.marks(marks, view, art.anims);
        let mut tiles = Tiles::new(&self.surface, art.tiles, blocks);
        screen::paint(&mut page, &back, &marks, art.sprites, &mut tiles);
        // The screen, cut from it.
        let mut out = Indexed::new(WIDTH, HEIGHT);
        for y in 0..HEIGHT {
            let from = (y + dy) * page.width + dx;
            out.pixels[y * WIDTH..][..WIDTH].copy_from_slice(&page.pixels[from..][..WIDTH]);
        }
        out
    }

    /// The things to be drawn: those the original draws, in its order but where they pass each other
    /// — and while the view moves also whatever else is on the page, which the original, with
    /// its table of the tiles in view, comes to only when it is there.
    fn listed_between(&self, scene: &Scene, view: (i16, i16), moving: bool) -> Vec<Listed> {
        let pass = self.scene().listed(self.view);
        let mut all: Vec<usize> = pass.iter().map(|l| l.0).collect();
        if moving {
            let mut in_it = vec![false; scene.things.len()];
            all.iter().for_each(|&i| in_it[i] = true);
            // So much round it for what is wide and high.
            const ROUND: i32 = 160;
            let (wide, high) = ((WIDTH + ACROSS) as i32, (HEIGHT + DOWN) as i32);
            all.extend((0..scene.things.len()).filter(|&i| {
                let t = &scene.things[i];
                let on_map = !t.freed && t.flags & (flag::LINKED | flag::OUT) == flag::LINKED;
                let (x, y) = scene.place(i, view);
                !in_it[i]
                    && on_map
                    && (PANEL - ROUND..wide + ROUND).contains(&x)
                    && (-ROUND..high + ROUND).contains(&y)
            }));
        }
        // (A sort that keeps the order of what is alike.)
        all.sort_by_key(|&i| sort_key(&scene.things[i]));
        let placed = |i: usize| {
            let (x, y) = scene.place(i, view);
            (i, x, y)
        };
        all.into_iter().map(placed).collect()
    }
}
