//! What point of the map the mouse is on: MAIN.EXE 0x11EA0, which the main
//! loop calls once a pass (0x102D1), and the routine it calls, 0x4A336.
//!
//! 0x4A336 goes through the tiles that can be drawn over a pixel, nearest
//! the eye first, and takes the first whose picture is not clear at that
//! pixel. It is 7.6 KB of the same thirteen instructions 72 times over: two
//! runs of 36, one for each half of a tile's diamond, each case a layer, a
//! column of the map counted from the one under the pixel, and one of the
//! six 32 x 16 pieces a tile's 64 x 48 picture is kept in. Here the 72 cases
//! are two tables (`NEAR_ROW`, `NEAR_COLUMN`), read off the listing by
//! script and checked there: every case's result constant is its layer x
//! 0x3000 + its column, and its piece is the code it leaves in 0x60B18.
//!
//! 0x11EA0 then makes the point: the tile's corner, the top of its layer,
//! and — unless the tile is air or of surface type 16 — the pixel's place
//! within the picture turned back into map units.
//!
//! Which *things* the mouse is on is found while they are drawn (0x1D450):
//! see `World::over`.
//!
//! The view (0x80000, 0x80002) is the screen's place on the map in units of
//! 16 pixels; the screen's map part starts 0x80 pixels in (the panel).

use crate::{
    screen::{Listed, Scene},
    surface::Surface,
    thing::{flag, Body, Thing},
    World,
};
use syn_formats::anim::AnimSet;

/// Is a tile's picture drawn (not clear) at a pixel of one of its pieces?
/// The original tests the mask word of the piece's row in HBLK01.DAT.
pub trait Shapes {
    fn drawn(&self, tile: u8, piece: usize, x: usize, y: usize) -> bool;
}

impl Shapes for syn_formats::tiles::TileSet {
    fn drawn(&self, tile: u8, piece: usize, x: usize, y: usize) -> bool {
        // Pieces 0..=2 are the left column from the top, 3..=5 the right.
        // (A piece the file does not have is all clear, which skips it as
        // the original's test for a zero offset does.)
        let t = &self.tiles[tile as usize];
        t.opaque[(piece % 3 * 16 + y) * t.width + piece / 3 * 32 + x]
    }
}

/// (layer, column of the map from the one under the pixel, piece), in the
/// order tried. The block from 0x4A3C5: the pixel in the half of the diamond
/// where x within the tile is less than y.
pub(crate) const NEAR_ROW: [(u8, i16, u8); 36] = [
    (11, 773, 3),
    (11, 645, 1),
    (11, 644, 5),
    (10, 645, 0),
    (10, 644, 4),
    (10, 516, 2),
    (9, 644, 3),
    (9, 516, 1),
    (9, 515, 5),
    (8, 516, 0),
    (8, 515, 4),
    (8, 387, 2),
    (7, 515, 3),
    (7, 387, 1),
    (7, 386, 5),
    (6, 387, 0),
    (6, 386, 4),
    (6, 258, 2),
    (5, 386, 3),
    (5, 258, 1),
    (5, 257, 5),
    (4, 258, 0),
    (4, 257, 4),
    (4, 129, 2),
    (3, 257, 3),
    (3, 129, 1),
    (3, 128, 5),
    (2, 129, 0),
    (2, 128, 4),
    (2, 0, 2),
    (1, 128, 3),
    (1, 0, 1),
    (1, -1, 5),
    (0, 0, 0),
    (0, -1, 4),
    (0, -129, 2),
];

/// The block from 0x4B277: the other half.
pub(crate) const NEAR_COLUMN: [(u8, i16, u8); 36] = [
    (11, 646, 0),
    (11, 645, 4),
    (11, 517, 2),
    (10, 645, 3),
    (10, 517, 1),
    (10, 516, 5),
    (9, 517, 0),
    (9, 516, 4),
    (9, 388, 2),
    (8, 516, 3),
    (8, 388, 1),
    (8, 387, 5),
    (7, 388, 0),
    (7, 387, 4),
    (7, 259, 2),
    (6, 387, 3),
    (6, 259, 1),
    (6, 258, 5),
    (5, 259, 0),
    (5, 258, 4),
    (5, 130, 2),
    (4, 258, 3),
    (4, 130, 1),
    (4, 129, 5),
    (3, 130, 0),
    (3, 129, 4),
    (3, 1, 2),
    (2, 129, 3),
    (2, 1, 1),
    (2, 0, 5),
    (1, 1, 0),
    (1, 0, 4),
    (1, -128, 2),
    (0, 0, 3),
    (0, -128, 1),
    (0, -129, 5),
];

/// Which of the two lists of cases. (Told by this and never by where a table lies in memory: a
/// table that is a constant may lie in several places.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum List {
    Row,
    Column,
}

impl List {
    pub fn cases(self) -> &'static [(u8, i16, u8); 36] {
        match self {
            List::Row => &NEAR_ROW,
            List::Column => &NEAR_COLUMN,
        }
    }

    pub fn other(self) -> List {
        match self {
            List::Row => List::Column,
            List::Column => List::Row,
        }
    }
}

const COLUMNS: i32 = 0x3000;

/// 0x60B0E by the surface type of the tile found (jump table 0x11E58); the
/// original sets nothing for a type above 16.
const GROUND: [u16; 17] = [0, 3, 3, 3, 3, 3, 4, 4, 4, 4, 2, 4, 1, 5, 3, 4, 0];

/// What 0x11EA0 leaves: the point (0x60B20, 0x60B1E, 0x60B1C) and the word
/// at 0x60B0E.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pointed {
    pub at: (i16, i16, i16),
    pub ground: u16,
}

/// The two words these routines keep from one call to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Picker {
    /// 0x60B18: the piece of the tile last found. 0x4A336 does not touch it
    /// when it finds nothing, and 0x11EA0 uses it all the same.
    pub piece: u16,
    /// 0x60B0E as it was last set.
    pub ground: u16,
}

/// What 0x11EA0 hands to 0x4A336 for a place of the screen: two map
/// coordinates of the pixel as if it lay on the lowest layer, and the pixel
/// within a 32 x 16 piece.
pub fn of_screen(view: (i16, i16), mouse: (u16, u16)) -> (i16, i16, u16, u16) {
    let across = (mouse.0 as i32 - 0x80) >> 1;
    let x = (((view.0 as i32) << 4) + mouse.1 as i32 + across) << 3;
    let y = (((view.1 as i32) << 4) + mouse.1 as i32 - across) << 3;
    (
        x as i16,
        y as i16,
        mouse.0.wrapping_sub(0x80) & 0x1F,
        mouse.1 & 0xF,
    )
}

/// Which of the two lists of cases, and from which column of the map: by
/// the half and the quarter of the tile's diamond the place is in (table
/// 0x4A3A7; for the drawing of the map, 0x48842's four ways in).
pub(crate) fn block((x, y): (i16, i16)) -> (i32, List) {
    // 16-bit: the row shifted, the sum wrapped.
    let under = (x >> 8).wrapping_add((y >> 8) << 7) as u16 as i32;
    let (cx, cy) = (x & 0xFF, y & 0xFF);
    match (cx + cy >= 0x100, cx >= cy) {
        (false, false) => (under, List::Row),
        (false, true) => (under, List::Column),
        (true, false) => (under + 128, List::Column),
        (true, true) => (under + 1, List::Row),
    }
}

/// The cases of a list without those of the layers above `top` (11 the
/// highest): a list goes from the top layer down, three cases each.
pub(crate) fn up_to(cases: &[(u8, i16, u8); 36], top: u8) -> &[(u8, i16, u8)] {
    &cases[3 * (11 - top.min(11)) as usize..]
}

/// A tile drawn at a pixel.
pub(crate) struct Found {
    /// The case of the list, counted from its first.
    pub case: usize,
    pub column: i32,
    pub layer: u8,
    pub tile: u8,
    pub piece: u8,
}

/// The first case of a list whose tile is drawn at a pixel of its piece. Tiles numbered 4 or
/// less are never drawn.
pub(crate) fn first(
    base: i32,
    cases: &[(u8, i16, u8)],
    (px, py): (u16, u16),
    s: &Surface,
    shapes: &dyn Shapes,
) -> Option<Found> {
    let mut all = cases.iter().enumerate();
    all.find_map(|(case, &(layer, column, piece))| {
        let column = base + column as i32;
        if !(0..COLUMNS).contains(&column) {
            return None;
        }
        let map = s.map();
        let tile = map.tile(column as usize % 128, column as usize / 128, layer as usize);
        (tile > 4 && shapes.drawn(tile, piece as usize, px as usize, py as usize)).then_some(
            Found {
                case,
                column,
                layer,
                tile,
                piece,
            },
        )
    })
}

impl Picker {
    /// 0x4A336: the first tile drawn at the pixel, as layer x 0x3000 + its
    /// column, or 0. (The original does nothing unless bit 1 of the byte at
    /// 0x80105 is set; it is, in a mission.)
    pub fn tile(&mut self, at: (i16, i16, u16, u16), s: &Surface, shapes: &dyn Shapes) -> u32 {
        self.tile_up_to(at, s, shapes, 11)
    }

    fn tile_up_to(
        &mut self,
        at: (i16, i16, u16, u16),
        s: &Surface,
        shapes: &dyn Shapes,
        top: u8,
    ) -> u32 {
        let (x, y, px, py) = at;
        let (base, list) = block((x, y));
        match first(base, up_to(list.cases(), top), (px, py), s, shapes) {
            Some(f) => {
                self.piece = f.piece as u16;
                (f.column + f.layer as i32 * COLUMNS) as u32
            }
            None => 0,
        }
    }

    /// 0x11EA0.
    pub fn point(&mut self, at: (i16, i16, u16, u16), s: &Surface, shapes: &dyn Shapes) -> Pointed {
        self.point_up_to(at, s, shapes, 11)
    }

    /// The same where the map is drawn without the layers above `top`
    /// (`cutaway`).
    pub fn point_up_to(
        &mut self,
        at: (i16, i16, u16, u16),
        s: &Surface,
        shapes: &dyn Shapes,
        top: u8,
    ) -> Pointed {
        let found = self.tile_up_to(at, s, shapes, top);
        let (column, row, layer) = (found & 0x7F, (found >> 7) % 0x60, found / COLUMNS as u32);
        let (x, y) = ((column << 8) as i32, (row << 8) as i32);
        let z = ((layer << 7) + 0x80) as u16;
        // The pixel within the tile's picture: the piece's place added
        // (jump table 0x11E40) — the left column 32 to the left, the lower
        // pieces 16 and 32 down.
        let (mut px, mut py) = (at.2 as i32, at.3 as i32);
        if self.piece <= 5 {
            if self.piece < 3 {
                px -= 0x20;
            }
            py += 0x10 * (self.piece as i32 % 3);
        }
        let (dx, dy) = ((px + 2 * py) * 4, (2 * py - px) * 4);
        // The tile found, read back through the column table.
        let tile = s.map().tile(
            column as usize,
            row as usize,
            ((z as i32 - 1) >> 7) as usize,
        );
        let kind = s.kind_of(tile) as usize;
        let on_it = match GROUND.get(kind) {
            Some(&g) => {
                self.ground = g;
                kind != 0 && kind != 0x10
            }
            None => false,
        };
        let (x, y) = if on_it { (x + dx, y + dy) } else { (x, y) };
        Pointed {
            at: (x as i16, y as i16, z as i16),
            ground: self.ground,
        }
    }
}

/// What the drawing of things leaves: the person (0x60B14), the vehicle
/// (0x60B12) and the weapon (0x60B1A) the mouse is on — of each kind the one
/// drawn last — and the last of them all (0x60B10). Pointers, 0 for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Over {
    pub person: u16,
    pub vehicle: u16,
    pub weapon: u16,
    pub last: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Person,
    Vehicle,
    Weapon,
}

/// A thing the mouse can be on, and where on the screen it is that (`to` is outside).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub ptr: u16,
    pub what: What,
    /// The thing's own place on the screen, whatever its frame.
    pub at: (i32, i32),
    pub from: (i32, i32),
    pub to: (i32, i32),
}

impl Target {
    pub fn has(&self, (x, y): (u16, u16)) -> bool {
        let (x, y) = (x as i32, y as i32);
        x >= self.from.0 && x < self.to.0 && y >= self.from.1 && y < self.to.1
    }
}

/// Table 0x5A8BC: the tiles whose things are drawn, as forty rows across
/// the screen — how many tiles on from the start of the row before, and how
/// many tiles the row has (each one column on and one row back from the
/// last). The first row starts a row and a column before the view's tile.
fn rows() -> impl Iterator<Item = (i32, i32)> {
    (0..40).map(|k| match k {
        0 => (-129, 9),
        k if k % 2 == 1 => (128, 10),
        _ => (1, 9),
    })
}

/// The most things drawn in one pass.
const MOST_DRAWN: usize = 0x187;

impl World {
    /// The part of 0x1D450 that says what the mouse is on. The routine lists
    /// the things of the tiles in view that are not out of play, each with
    /// its place on the screen — ((x - y) >> 3) + 0x80 across and (((x + y) /
    /// 2 - z) >> 3) + 0x10 down, x and y counted from the view — sorts them
    /// by x + y (statics of some states half a tile less each way) and draws
    /// them in that order. As each is drawn, one that is not down is tested:
    /// the mouse in the box of its frame — the frame's width and height from
    /// the least x and y of its elements — with 4 pixels to spare all round
    /// for a person, none for a vehicle, 10 for a weapon.
    ///
    /// Two things the original does that this cannot follow: a row of tiles
    /// near the map's first rows runs on into the memory before the tile
    /// lists (taken as empty here), and a static in a state above 0x29 keeps
    /// whatever sort key the list's slot last held (taken as x + y).
    pub fn over(&self, view: (i16, i16), mouse: (u16, u16), anims: &AnimSet) -> Over {
        let mut over = Over::default();
        for t in self.targets(view, anims).filter(|t| t.has(mouse)) {
            match t.what {
                What::Person => over.person = t.ptr,
                What::Vehicle => over.vehicle = t.ptr,
                What::Weapon => over.weapon = t.ptr,
            }
            over.last = t.ptr;
        }
        over
    }

    /// All there is on the screen for the mouse to be on, in the order drawn (see `over`).
    pub fn targets<'a>(
        &'a self,
        view: (i16, i16),
        anims: &'a AnimSet,
    ) -> impl Iterator<Item = Target> + 'a {
        let drawn = self.scene().listed(view).into_iter();
        drawn.filter_map(|(i, sx, sy)| {
            let t = &self.things[i];
            let (what, spare) = match t.body {
                _ if t.flags & flag::DOWN != 0 => return None,
                Body::Ped(_) => (What::Person, 4),
                Body::Car(_) => (What::Vehicle, 0),
                Body::Weapon(_) => (What::Weapon, 10),
                _ => return None,
            };
            let frame = anims.frames.get(t.frame as usize)?;
            // The least x and y of the frame's elements that have a sprite,
            // from 0xFF.
            let (mut left, mut top) = (0xFFi16, 0xFFi16);
            let (mut e, mut hops) = (frame.first as usize, 0);
            while e != 0 && hops < anims.elements.len() {
                let el = &anims.elements[e];
                if el.sprite != 0 {
                    (left, top) = (left.min(el.x), top.min(el.y));
                }
                (e, hops) = (el.next as usize, hops + 1);
            }
            let (x, y) = (sx + left as i32, sy + top as i32);
            Some(Target {
                ptr: t.ptr,
                what,
                at: (sx, sy),
                from: (x - spare, y - spare),
                to: (
                    x + frame.width as i32 + spare,
                    y + frame.height as i32 + spare,
                ),
            })
        })
    }
}

/// What a thing is sorted by (0x1D450): x + y, statics of some states half a tile less each way.
pub(crate) fn sort_key(t: &Thing) -> u32 {
    let back = match t.body {
        Body::Static(_) if matches!(t.state, 0x0A | 0x12..=0x15 | 0x20..=0x25) => 0x80,
        _ => 0,
    };
    (t.x as i32 - back + t.y as i32 - back) as u32
}

impl Scene<'_> {
    /// The list 0x1D450 makes and sorts: the things drawn for a view, in
    /// the order drawn, each with its place on the screen.
    pub fn listed(&self, view: (i16, i16)) -> Vec<Listed> {
        let mut drawn: Vec<(usize, i32, i32, u32)> = Vec::new();
        let mut at = (view.0 as i32 >> 1) + ((view.1 as i32 >> 1) << 7);
        'rows: for (step, tiles) in rows() {
            at += step;
            if !(0x300..0x3D00).contains(&at) {
                continue;
            }
            for cell in (0..tiles).map(|n| at - 127 * n) {
                if !(0..(crate::grid::DIM * crate::grid::DIM) as i32).contains(&cell) {
                    continue;
                }
                for &i in self.grid.at(cell as usize) {
                    let t = &self.things[i as usize];
                    if t.flags & flag::OUT != 0 {
                        continue;
                    }
                    let (sx, sy) = self.place(i as usize, view);
                    drawn.push((i as usize, sx, sy, sort_key(t)));
                    if drawn.len() >= MOST_DRAWN {
                        break 'rows;
                    }
                }
            }
        }
        // A bubble sort in the original: equal keys keep their order. (Not
        // in the data disk's: AR 0x1D686.)
        match self.edition.revolt() {
            true => crate::qsort::qsort(&mut drawn, |d| d.3 as i32),
            false => drawn.sort_by_key(|d| d.3),
        }
        drawn.into_iter().map(|d| (d.0, d.1, d.2)).collect()
    }
}
