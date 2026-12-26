//! The map's tiles by blocks of 32 x 16 pixels, which is how the original draws them: each
//! block looks through one of two lists of 36 cases (`pick`), nearest first, for the pieces of
//! tiles that lie there. The map does not change while a mission is on, and nor do its blocks:
//! what was found out about one is kept.

use crate::{
    pick::{first, up_to, List},
    surface::Surface,
};
use std::collections::HashMap;
use syn_formats::tiles::TileSet;

pub(crate) const ACROSS: usize = 32;
pub(crate) const DOWN: usize = 16;

/// More than these are not kept: some ten screens' worth, a kilobyte each.
const MOST: usize = 5000;

/// A pixel no tile is drawn at.
pub(crate) const NOTHING: u8 = 36;

pub(crate) struct Block {
    /// What is seen of the tiles alone, row by row.
    pub colour: [u8; ACROSS * DOWN],
    /// By which case, counted from the nearest: whatever has fewer than so many in front of
    /// it is not hidden there.
    pub case: [u8; ACROSS * DOWN],
}

/// Which block: its list's first column of the map and which of the two lists it is, and the
/// highest layer drawn.
type Which = (i32, List, u8);

#[derive(Default)]
pub struct Blocks {
    made: HashMap<Which, Box<Block>>,
}

impl Blocks {
    pub(crate) fn at(&mut self, (base, list, top): Which, s: &Surface, tiles: &TileSet) -> &Block {
        if self.made.len() >= MOST {
            self.made.clear();
        }
        let made = self.made.entry((base, list, top));
        made.or_insert_with(|| Box::new(Block::new((base, list, top), s, tiles)))
    }
}

impl Block {
    fn new((base, list, top): Which, s: &Surface, tiles: &TileSet) -> Block {
        let cases = up_to(list.cases(), top);
        let left_out = NOTHING as usize - cases.len();
        let mut b = Block {
            colour: [0; ACROSS * DOWN],
            case: [NOTHING; ACROSS * DOWN],
        };
        for py in 0..DOWN {
            for px in 0..ACROSS {
                let Some(found) = first(base, cases, (px as u16, py as u16), s, tiles) else {
                    continue;
                };
                let (t, piece) = (&tiles.tiles[found.tile as usize], found.piece as usize);
                let at = (piece % 3 * DOWN + py) * t.width + piece / 3 * ACROSS + px;
                b.colour[py * ACROSS + px] = t.pixels[at];
                b.case[py * ACROSS + px] = (left_out + found.case) as u8;
            }
        }
        b
    }
}
