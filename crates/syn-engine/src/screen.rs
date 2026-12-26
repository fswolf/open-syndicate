//! The map's part of the mission screen, as the original draws it.
//!
//! A pass's picture is made in this order (main loop, 0x1028E on): the
//! tiles — kept in a buffer of 32 x 16 blocks that is only added to as the
//! view moves (0x1E400, 0x48842) and copied whole into the page (0x1DF10);
//! the things (0x1D450); in the panel's routine (0x2D0E0) the marks over
//! the team's heads (0x1DCB0), then the panel copied over the left 128
//! (0x4C32F) and all that is the panel's. A thing is hidden by standing in a
//! tile numbered 4 (a building's inside) — it is then not drawn at all — and
//! by the tiles in front of it, put back over it (0x43806); things hide each
//! other by the order they are drawn in.
//!
//! `Tiles::up_to` leaves out the layers above one: for `cutaway`, which is not the original's.
//! Nor is a page bigger than the screen, or a `Scene` whose things are not where the mission
//! has them (`between`).
//!
//! * `background`: the tiles of a view. A block is made by one of two
//!   routines (0x48B60, 0x4974E) — the same two lists of 36 cases the
//!   picking of a tile goes by (`pick`), every case's piece that is there
//!   drawn from the last to the first over colour 0 (0x43B5E): `blocks`.
//! * `World::things_drawn`: the drawing of 0x1D450.
//! * `World::marks`: 0x1DCB0.
//! * `blit`: a sprite into the page (0x4D92B).
//!
//! A listed thing's frame can ask for a sound (its byte +4, 0x1D748):
//! `Draw::Sound`, whether or not the thing is then drawn.

use crate::{
    blocks::{Blocks, ACROSS, DOWN},
    command::Ui,
    edition::Edition,
    grid::Grid,
    panel::Draw,
    pick::{block, of_screen, List},
    surface::Surface,
    thing::{flag, Body, Thing},
    World,
};
use std::borrow::Cow;
use syn_formats::{anim::AnimSet, image::Indexed, sprite::SpriteBank, tiles::TileSet};

/// The screen: 640 x 400, the map to the right of the panel's 128.
pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 400;
pub(crate) const PANEL: i32 = 0x80;

/// The highest layer of a map.
const TOP: u8 = 11;

/// The tiles of the map as they are drawn.
pub struct Tiles<'a> {
    pub surface: &'a Surface,
    pub shapes: &'a TileSet,
    /// Those drawn before: they are good for as long as the mission is.
    pub blocks: &'a mut Blocks,
    top: u8,
}

impl<'a> Tiles<'a> {
    pub fn new(surface: &'a Surface, shapes: &'a TileSet, blocks: &'a mut Blocks) -> Tiles<'a> {
        Tiles {
            surface,
            shapes,
            blocks,
            top: TOP,
        }
    }

    /// Without the layers above that one.
    pub(crate) fn up_to(self, top: u8) -> Tiles<'a> {
        Tiles { top, ..self }
    }
}

/// How many blocks a page has of the map: across from the panel's edge, and down.
fn blocks_of(page: &Indexed) -> (i32, i32) {
    let across = page.width.saturating_sub(PANEL as usize) / ACROSS;
    (across as i32, (page.height / DOWN) as i32)
}

/// The tiles of a view into the page, from the panel's edge on. `view` is
/// the two words at 0x80000: the screen's place on the map in units of 16
/// pixels.
pub fn background(page: &mut Indexed, view: (i16, i16), tiles: &mut Tiles) {
    background_of(page, view, tiles, |_| true);
}

/// The same with only the blocks asked for: (across from the panel's edge, down).
pub(crate) fn background_of(
    page: &mut Indexed,
    view: (i16, i16),
    tiles: &mut Tiles,
    wanted: impl Fn((usize, usize)) -> bool,
) {
    let (across, down) = blocks_of(page);
    for by in 0..down as usize {
        for bx in (0..across as usize).filter(|&bx| wanted((bx, by))) {
            // The block's own list and column: those of its corner.
            let (x0, y0) = (PANEL as usize + ACROSS * bx, DOWN * by);
            let (x, y, ..) = of_screen(view, (x0 as u16, y0 as u16));
            let (base, list) = block((x, y));
            let which = (base, list, tiles.top);
            let b = tiles.blocks.at(which, tiles.surface, tiles.shapes);
            for (row, colours) in b.colour.chunks(ACROSS).enumerate() {
                let at = (y0 + row) * page.width + x0;
                page.pixels[at..at + ACROSS].copy_from_slice(colours);
                page.opaque[at..at + ACROSS].fill(true);
            }
        }
    }
}

/// 0x4D92B: a sprite into the page at (x, y). Flag bit 0 turns it left to
/// right, bit 1 upside down. A sprite that starts left of the page or past
/// its right edge is not drawn at all; one that runs over the right edge
/// runs on into the next row from the left; the top and the bottom cut it.
pub fn blit(page: &mut Indexed, bank: &SpriteBank, sprite: usize, (x, y): (i32, i32), flags: u16) {
    blit_in(page, bank, sprite, (x, y), flags, None);
}

/// The same; `ink`: all of it in that colour.
fn blit_in(
    page: &mut Indexed,
    bank: &SpriteBank,
    sprite: usize,
    (x, y): (i32, i32),
    flags: u16,
    ink: Option<u8>,
) {
    let Ok(img) = bank.get(sprite) else {
        return;
    };
    let (x, y) = (x as i16 as i32, y as i16 as i32);
    let (w, h) = (img.width as i32, img.height as i32);
    let column = x >> 3;
    let (wide, high) = (page.width, page.height as i32);
    if !(0..(wide / 8) as i32).contains(&column) || y >= high || y + h <= 0 {
        return;
    }
    for sy in 0..h {
        let row = y + sy;
        if !(0..high).contains(&row) {
            continue;
        }
        let from_y = if flags & 2 != 0 { h - 1 - sy } else { sy };
        for sx in 0..w {
            let from_x = if flags & 1 != 0 { w - 1 - sx } else { sx };
            let k = (from_y * w + from_x) as usize;
            if !img.opaque[k] {
                continue;
            }
            let at = row as usize * wide + (x + sx) as usize;
            if at < page.pixels.len() {
                page.set(at % wide, at / wide, ink.unwrap_or(img.pixels[k]));
            }
        }
    }
}

/// What the drawing of things goes by. The mission's own, or one whose things are elsewhere.
pub(crate) struct Scene<'a> {
    pub things: Cow<'a, [Thing]>,
    pub grid: &'a Grid,
    pub surface: &'a Surface,
    pub edition: Edition,
}

/// A thing listed for the drawing (its number), and its place on the screen.
pub(crate) type Listed = (usize, i32, i32);

/// Whose colours, and which frames.
#[derive(Clone, Copy)]
pub(crate) struct Looks<'a> {
    pub colours: &'a [u8],
    pub anims: &'a AnimSet,
}

/// What drawing the map takes besides the world.
#[derive(Clone, Copy)]
pub struct Art<'a> {
    pub colours: &'a [u8],
    pub anims: &'a AnimSet,
    pub sprites: &'a SpriteBank,
    pub tiles: &'a TileSet,
}

impl<'a> Art<'a> {
    pub(crate) fn looks(&self) -> Looks<'a> {
        Looks {
            colours: self.colours,
            anims: self.anims,
        }
    }
}

/// Where a point of the map is on the screen: 16-bit differences, as the original takes them.
fn across_down((x, y, z): (i16, i16, i16), view: (i16, i16)) -> (i32, i32) {
    let dx = x.wrapping_sub(view.0.wrapping_shl(7)) as i32;
    let dy = y.wrapping_sub(view.1.wrapping_shl(7)) as i32;
    ((dx - dy) >> 3, ((dx + dy) / 2 - z as i32) >> 3)
}

impl World {
    pub(crate) fn scene(&self) -> Scene<'_> {
        Scene {
            things: Cow::Borrowed(&self.things),
            grid: &self.grid,
            surface: &self.surface,
            edition: self.edition,
        }
    }

    /// The drawing of 0x1D450: the things of a view, in the order drawn, as
    /// sprites of the bank at places of the screen. `colours` gives each
    /// player's colour (+0xF of its record), for its agents' heads.
    pub fn things_drawn(&self, view: (i16, i16), colours: &[u8], anims: &AnimSet) -> Vec<Draw> {
        let scene = self.scene();
        scene.drawn(&scene.listed(view), Looks { colours, anims }, None)
    }
}

impl Scene<'_> {
    /// Where a thing is on the screen (0x1D450).
    pub fn place(&self, i: usize, view: (i16, i16)) -> (i32, i32) {
        let t = &self.things[i];
        let (x, y) = across_down((t.x, t.y, t.z), view);
        ((x + 0x80) as i16 as i32, (y + 0x10) as i16 as i32)
    }

    /// The things listed, drawn. Where the layers above `top` are not drawn: those in tiles
    /// numbered 4 too, and no one who is higher up.
    pub fn drawn(&self, listed: &[Listed], looks: Looks, top: Option<u8>) -> Vec<Draw> {
        let low = |i: usize| top.is_none_or(|top| self.things[i].z as i32 >> 7 <= top as i32 + 1);
        let listed = listed.iter().filter(|l| low(l.0));
        listed
            .flat_map(|&l| self.thing_drawn(l, looks, top))
            .collect()
    }

    /// One of the things listed, with its place on the screen.
    pub fn thing_drawn(
        &self,
        (i, sx, sy): Listed,
        Looks { colours, anims }: Looks,
        top_layer: Option<u8>,
    ) -> Vec<Draw> {
        let mut out = Vec::new();
        let t = &self.things[i];
        let Some(frame) = anims.frames.get(t.frame as usize) else {
            return out;
        };
        // (AR 0x1D6D3: not 0x12.)
        let quiet = self.edition.revolt() && frame.flags as u8 == 0x12;
        if frame.flags as u8 != 0 && !quiet {
            out.push(Draw::Sound {
                sample: frame.flags as u8,
            });
        }
        // The tile the thing stands in: one numbered 4 hides it. (Above
        // or below the map's layers the original takes 3; a place off
        // the map reads outside its columns — taken as not 4 here.)
        let (col, row, layer) = (t.x as i32 >> 8, t.y as i32 >> 8, t.z as i32 / 128);
        let on_map = (0..128).contains(&col) && (0..96).contains(&row);
        let hidden = (0..0x600).contains(&(t.z as i32))
            && on_map
            && self
                .surface
                .map()
                .tile(col as usize, row as usize, layer as usize)
                == 4;
        if hidden && top_layer.is_none() {
            return out;
        }
        let mut top = 0xFFi16;
        // An agent's head: its player's own eight sprites.
        let head = match t.body {
            Body::Ped(p) if p.kind & 2 != 0 => colours
                .get((t.ptr as usize - 2) / 92 / 8)
                .map(|&c| 0x461 + 8 * c as u16),
            _ => None,
        };
        let mut left = 0xFFi16;
        let (mut e, mut hops) = (frame.first as usize, 0);
        while e != 0 && hops < anims.elements.len() {
            let el = anims.elements[e];
            (e, hops) = (el.next as usize, hops + 1);
            let n = el.sprite / 6;
            let sprite = match head {
                Some(first) if (0x29..0x31).contains(&n) => first + (n - 0x29),
                _ => n,
            };
            if sprite == 0 {
                continue;
            }
            (left, top) = (left.min(el.x), top.min(el.y));
            // Not while the frame, from its leftmost element so far,
            // ends short of the panel's edge.
            if left as i32 + sx + (frame.width as i32) < PANEL {
                continue;
            }
            out.push(Draw::Sprite {
                sprite,
                x: (sx + el.x as i32) as i16 as i32,
                y: (sy + el.y as i32) as i16 as i32,
                flags: el.flags,
            });
        }
        // 0x1DC01: the tiles in front, unless the thing has flag bit 1
        // or is outside the map's layers. (A vehicle in a tile numbered
        // 3 is passed on; anything else there is not.)
        let tile_three = on_map
            && (0..0x600).contains(&(t.z as i32))
            && self
                .surface
                .map()
                .tile(col as usize, row as usize, layer as usize)
                == 3;
        let outside = !(0..0x600).contains(&(t.z as i32));
        let car = matches!(t.body, Body::Car(_));
        if t.flags & 2 != 0 || ((tile_three || outside) && !car) {
            return out;
        }
        let (w, h) = (frame.width as i32, frame.height as i32);
        let (l, tp) = (sx + left as i32 - PANEL, sy + top as i32);
        let down = 8 * (h + top as i32);
        out.push(Draw::Behind {
            at: (t.x, t.y, t.z),
            offset: (
                (down + 4 * left as i32) as i16,
                (down - 4 * left as i32) as i16,
            ),
            left: l as i16,
            top: tp as i16,
            right: (l as i16 as i32 + w) as i16,
            bottom: (tp as i16 as i32 + h) as i16,
        });
        out
    }

    /// The marks of the team (`World::marks_shown`): each a thing and the frame over its head.
    pub fn marks(&self, shown: &[Mark], view: (i16, i16), anims: &AnimSet) -> Vec<Draw> {
        let mut out = Vec::new();
        for &(i, frame) in shown {
            let (t, Some(frame)) = (&self.things[i], anims.frames.get(frame as usize)) else {
                continue;
            };
            let (x, y) = across_down((t.x, t.y, t.z), view);
            let (sx, sy) = ((x + 0x80) as i16 as i32, (y - 0x10) as i16 as i32);
            let (mut e, mut hops) = (frame.first as usize, 0);
            while e != 0 && hops < anims.elements.len() {
                let el = anims.elements[e];
                (e, hops) = (el.next as usize, hops + 1);
                if el.sprite == 0 {
                    continue;
                }
                out.push(Draw::Sprite {
                    sprite: el.sprite / 6,
                    x: (sx + el.x as i32) as i16 as i32,
                    y: (sy + el.y as i32) as i16 as i32,
                    flags: el.flags,
                });
            }
        }
        out
    }
}

/// One of the team (its thing's number) and the frame of the mark over it.
pub type Mark = (usize, u16);

impl World {
    /// 0x1DCB0, the first thing in the panel's routine: the marks over the
    /// heads of the team — animations 0x79F to 0x7A2, the selected agent's
    /// moving on a frame every fourth pass, the others' held at the first.
    /// It goes by the blink's count before that pass's drawing counts it.
    pub fn marks(&self, ui: &mut Ui, view: (i16, i16), anims: &AnimSet) -> Vec<Draw> {
        let shown = self.marks_shown(ui, anims);
        self.marks_drawn(&shown, view, anims)
    }

    pub fn marks_drawn(&self, shown: &[Mark], view: (i16, i16), anims: &AnimSet) -> Vec<Draw> {
        self.scene().marks(shown, view, anims)
    }

    /// The first half of that: which there are, and the frames moved on.
    pub fn marks_shown(&self, ui: &mut Ui, anims: &AnimSet) -> Vec<Mark> {
        let mut out = Vec::new();
        let p = self.mine();
        for (n, i) in self.team().enumerate() {
            let Some(t) = self.things.get(i).filter(|_| self.in_team(i)) else {
                continue;
            };
            if t.flags & flag::DOWN != 0 {
                continue;
            }
            let start = anims.anims.get(0x79F + n).copied().unwrap_or(0);
            if ui.marks[n] == 0 {
                ui.marks[n] = start;
            }
            // The frame shown is the one kept; the one kept moves on after.
            let Some(frame) = anims.frames.get(ui.marks[n] as usize) else {
                continue;
            };
            out.push((i, ui.marks[n]));
            if n as i32 != p.selected as i32 {
                ui.marks[n] = start;
            } else if ui.blink & 3 == 0 {
                ui.marks[n] = frame.next;
            }
        }
        out
    }
}

/// Table 0x5A7DC: how many of a block's cases, from the nearest, count as
/// in front of a thing — by its height in layers (sixteen entries a layer)
/// and the block's row above its feet. The bytes as they are in MAIN.EXE,
/// what follows the table's twelve layers included.
const IN_FRONT: [u8; 256] = [
    35, 35, 35, 32, 29, 26, 23, 20, 17, 14, 11, 8, 5, 2, 0, 0, 32, 32, 32, 29, 26, 23, 20, 17, 14,
    11, 8, 5, 2, 0, 0, 0, 29, 29, 29, 26, 23, 20, 17, 14, 11, 8, 5, 2, 0, 0, 0, 0, 26, 26, 26, 23,
    20, 17, 14, 11, 8, 5, 2, 0, 0, 0, 0, 0, 23, 23, 23, 20, 17, 14, 11, 8, 5, 2, 0, 0, 0, 0, 0, 0,
    20, 20, 20, 17, 14, 11, 8, 5, 2, 0, 0, 0, 0, 0, 0, 0, 17, 17, 17, 14, 11, 8, 5, 2, 0, 0, 0, 0,
    0, 0, 0, 0, 14, 14, 14, 11, 8, 5, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 11, 11, 11, 8, 5, 2, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 8, 8, 8, 5, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 5, 5, 2, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 127, 255, 9, 0, 128, 0,
    10, 0, 1, 0, 9, 0, 128, 0, 10, 0, 1, 0, 9, 0, 128, 0, 10, 0, 1, 0, 9, 0, 128, 0, 10, 0,
];

/// The table read as the original reads it; past its 256 bytes, 0 here.
pub(crate) fn in_front(k: usize) -> usize {
    IN_FRONT.get(k).copied().unwrap_or(0) as usize
}

/// 0x43806: over a thing just drawn, the tiles that stand in front of it —
/// the page's pixels put back from the picture of the tiles alone (`tiles`,
/// as `background` made it) wherever one of a block's nearest cases has a
/// piece drawn there. The blocks are those the thing's box touches; how
/// many cases count goes by the thing's height and, a row of blocks at a
/// time, by the row.
fn behind(
    page: &mut Indexed,
    back: &Indexed,
    (x, y, z): (i16, i16, i16),
    offset: (i16, i16),
    (left, top, right, bottom): (i16, i16, i16, i16),
    tiles: &mut Tiles,
) {
    let (across, down) = blocks_of(page);
    let cols = (right >> 5) - (left >> 5) + 1;
    let rows = (bottom >> 4) - (top >> 4) + 1;
    let col0 = (left >> 5) as i32;
    let mut row = (top >> 4) as i32;
    let up = (rows << 7).wrapping_add(z).wrapping_sub(0x100);
    let mut k = rows as u16 as u32 + 1;
    if (x & 0xFF) + (y & 0xFF) >= 0x100 {
        k -= 1;
    }
    let layers = z.wrapping_add(0x7F) >> 7;
    let mut k = (k as u16).wrapping_add((layers << 4) as u16) as usize;
    let mut px = x.wrapping_sub(up).wrapping_add(offset.0);
    let mut py = y.wrapping_sub(up).wrapping_add(offset.1);
    let mut left_rows = rows;
    loop {
        let limit = in_front(k).min(36);
        k = k.wrapping_sub(1);
        if row >= down {
            break;
        }
        if row >= 0 {
            // 0x43933: along the row, the two lists by turns.
            let (mut base, mut list) = block((px, py));
            let (mut col, mut n) = (col0, cols);
            loop {
                if col >= across {
                    break;
                }
                if col >= 0 {
                    let which = (base, list, tiles.top);
                    let b = tiles.blocks.at(which, tiles.surface, tiles.shapes);
                    let (x0, y0) = (PANEL as usize + ACROSS * col as usize, DOWN * row as usize);
                    for (k, _) in b
                        .case
                        .iter()
                        .enumerate()
                        .filter(|c| (*c.1 as usize) < limit)
                    {
                        let (x, y) = (x0 + k % ACROSS, y0 + k / ACROSS);
                        page.set(x, y, back.pixels[y * back.width + x]);
                    }
                }
                col += 1;
                if list == List::Column {
                    base -= 127;
                }
                list = list.other();
                n = n.wrapping_sub(1);
                if n == 0 {
                    break;
                }
            }
        }
        px = px.wrapping_add(0x80);
        py = py.wrapping_add(0x80);
        row += 1;
        left_rows -= 1;
        if left_rows <= 0 {
            break;
        }
    }
}

/// The map's pieces into the page, in order: sprites (0x4D92B), and after
/// each thing the tiles in front of it (0x43806) from `back`, the picture
/// of the tiles alone. (A sprite the data does not have is left undrawn.)
pub fn paint(
    page: &mut Indexed,
    back: &Indexed,
    pieces: &[Draw],
    bank: &SpriteBank,
    tiles: &mut Tiles,
) {
    paint_in(page, back, pieces, bank, tiles, None);
}

/// The same; `ink`: the sprites all in that colour (`glow` tells by it whose a pixel is).
pub(crate) fn paint_in(
    page: &mut Indexed,
    back: &Indexed,
    pieces: &[Draw],
    bank: &SpriteBank,
    tiles: &mut Tiles,
    ink: Option<u8>,
) {
    for d in pieces {
        match *d {
            Draw::Sprite {
                sprite,
                x,
                y,
                flags,
            } => blit_in(page, bank, sprite as usize, (x, y), flags, ink),
            Draw::Behind {
                at,
                offset,
                left,
                top,
                right,
                bottom,
            } => behind(page, back, at, offset, (left, top, right, bottom), tiles),
            _ => {}
        }
    }
}
