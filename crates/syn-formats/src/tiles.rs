//! HBLK01.DAT — the isometric tile set (after RNC unpack).
//!
//! 256 tiles of 64x48. Header: 256 * 6 u32 LE absolute offsets, tile-major
//! (tile t, piece k at index t*6+k). Each piece is a 32x16 planar32 block
//! (320 bytes). Pieces are laid out column-major: k=0..2 left column top to
//! bottom, k=3..5 right column. Offset 0 = empty piece.

use crate::{image, image::Indexed, Error};

pub const TILE_W: usize = 64;
pub const TILE_H: usize = 48;
pub const PIECE_W: usize = 32;
pub const PIECE_H: usize = 16;
pub const PIECE_BYTES: usize = PIECE_W * PIECE_H * 5 / 8;
pub const NUM_TILES: usize = 256;
const HEADER: usize = NUM_TILES * 6 * 4;

pub struct TileSet {
    pub tiles: Vec<Indexed>,
    /// Raw piece offsets, kept for inspection / DOS comparison.
    pub offsets: Vec<[u32; 6]>,
}

impl TileSet {
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        image::need(data, HEADER, "HBLK header")?;
        let mut tiles = Vec::with_capacity(NUM_TILES);
        let mut offsets = Vec::with_capacity(NUM_TILES);
        for t in 0..NUM_TILES {
            let mut offs = [0u32; 6];
            let mut tile = Indexed::new(TILE_W, TILE_H);
            for (k, o) in offs.iter_mut().enumerate() {
                let i = (t * 6 + k) * 4;
                *o = u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
                if *o == 0 {
                    continue;
                }
                let off = *o as usize;
                if off < HEADER
                    || !(off - HEADER).is_multiple_of(PIECE_BYTES)
                    || off + PIECE_BYTES > data.len()
                {
                    return Err(Error::Format(format!(
                        "tile {t} piece {k} bad offset {off}"
                    )));
                }
                let piece = image::decode_planar32(&data[off..], PIECE_W, PIECE_H)?;
                tile.blit(
                    &piece,
                    ((k / 3) * PIECE_W) as isize,
                    ((k % 3) * PIECE_H) as isize,
                );
            }
            offsets.push(offs);
            tiles.push(tile);
        }
        Ok(TileSet { tiles, offsets })
    }
}
