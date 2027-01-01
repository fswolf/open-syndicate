//! Ground height and step rules: the map, the surface type of every tile
//! (COL01.DAT) and the routines of MAIN.EXE that read them —
//! 0x12400 / 0x125F0 (probe one layer), 0x122D0 / 0x12340 (ground height),
//! 0x2FD20 (may a walker step there) and 0x36870 (is it road).
//!
//! Heights count 128 per map layer; the tile in layer L spans L*128..(L+1)*128
//! and a walker stands on its top. Surface types: 0 air, 1..=4 ramps (rising
//! toward -y, +y, +x, -x), 12 barrier (floor in *American Revolt*), 16 walkable only while a vehicle in
//! state 5/6/9/10 is on the tile, everything else floor. Mode B (ordinary
//! people on pavement) sees the road family (6..=9, 11, 15) as a step 256 high,
//! which is what keeps them off the road.
//!
//! All arithmetic is 16-bit, as the callers only ever keep `ax`.

use crate::{edition::Edition, grid::cell_of};
use std::cell::Cell;
use syn_formats::{map::Map, Error};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 0x122D0 / 0x12400: road is floor.
    A,
    /// 0x12340 / 0x125F0: road is a step.
    B,
}

/// What surface type 16 asks of the world: is a vehicle in state 5, 6, 9 or 10
/// listed on this grid cell?
pub trait Vehicles {
    fn parked_on(&self, cell: usize) -> bool;
}

#[derive(Clone)]
pub struct Surface {
    map: Map,
    kinds: [u8; 256],
    /// What stands on a barrier is no higher than on any floor (the jump
    /// tables of AR 0x123F0 and AR 0x125C0), where *Syndicate* has it 4096 up,
    /// out of everybody's reach.
    pub(crate) low_barriers: bool,
    /// Tile reads the map file cannot answer. The original reads whatever memory is
    /// there; this returns tile 0 and counts them, so tests can show how often
    /// it matters. `off_map`: a column outside the 128 x 96 table. `off_file`:
    /// a layer so far above the top one (or below the lowest) that the file's columns
    /// have ended. Up to there it is the byte of another column, as in the original.
    off_map: Cell<u32>,
    off_file: Cell<u32>,
}

/// The original hard-codes these sizes (`shl 7`, `idiv 0x6000`).
const MAP_X: usize = 128;
const MAP_Y: usize = 96;
const ROAD: [u8; 6] = [6, 7, 8, 9, 11, 15];

/// 0x5A510: which surface types stop a shot.
const SOLID: [bool; 20] = [
    false, false, false, false, false, true, true, true, true, true, true, true, false, true, true,
    true, true, true, true, true,
];

impl Surface {
    pub fn new(edition: Edition, map: Map, col: &[u8]) -> Result<Self, Error> {
        let kinds: [u8; 256] = col
            .try_into()
            .map_err(|_| Error::Format(format!("COL01 is {} bytes, want 256", col.len())))?;
        if (map.size_x, map.size_y) != (MAP_X, MAP_Y) {
            return Err(Error::Format(format!(
                "map is {}x{}, the engine needs {MAP_X}x{MAP_Y}",
                map.size_x, map.size_y
            )));
        }
        // Above 16 the original's probe returns an uninitialised register.
        if let Some(k) = kinds.iter().find(|&&k| k > 16) {
            return Err(Error::Format(format!("COL01 has surface type {k} > 16")));
        }
        Ok(Surface {
            map,
            kinds,
            low_barriers: edition.revolt(),
            off_map: Cell::new(0),
            off_file: Cell::new(0),
        })
    }

    pub fn map(&self) -> &Map {
        &self.map
    }

    /// (reads outside the column table, reads past the file's columns) so far.
    pub fn unanswerable_reads(&self) -> (u32, u32) {
        (self.off_map.get(), self.off_file.get())
    }

    /// Layer of the tile a thing at height z stands on: (z - 1) / 128, rounding toward zero.
    pub fn layer_under(z: i16) -> i32 {
        (z as i32 - 1) / 128
    }

    /// Tile id at world (x, y) in `layer`. Column index = ((y % 0x6000) / 256) * 128 + (x & 0xFF00) / 256,
    /// so a negative x reads from the next row, exactly as the original's table lookup does.
    pub fn tile_id(&self, x: i16, y: i16, layer: i32) -> u8 {
        self.tile_wide(x as i32, y as i32, layer)
    }

    /// The same for coordinates worked out in 32 bits (a 16-bit one plus an offset).
    fn tile_wide(&self, x: i32, y: i32, layer: i32) -> u8 {
        let column = (y % 0x6000) / 256 * MAP_X as i32 + (x & 0xFF00) / 256;
        if !(0..(MAP_X * MAP_Y) as i32).contains(&column) {
            self.off_map.set(self.off_map.get() + 1);
            return 0;
        }
        self.map.read(column as usize, layer).unwrap_or_else(|| {
            self.off_file.set(self.off_file.get() + 1);
            0
        })
    }

    /// 0x12150: is the point inside something solid? Looks at the tile in the
    /// layer containing z (z / 128) under the point and under the points 16
    /// further along y, along x, and along both; a tile counts by its surface
    /// type (table 0x5A510: types 5..=11 and 13 up; not air, ramps or type 12).
    /// Nothing is solid from height 0x600 (the top of the map) up.
    pub fn solid(&self, x: i16, y: i16, z: i16) -> bool {
        if z >= 0x600 {
            return false;
        }
        let (x, y, layer) = (x as i32, y as i32, z as i32 / 128);
        [(0, 0), (0, 0x10), (0x10, 0), (0x10, 0x10)]
            .into_iter()
            .any(|(dx, dy)| {
                let kind = self.kind_of(self.tile_wide(x + dx, y + dy, layer));
                SOLID.get(kind as usize).is_some_and(|&s| s)
            })
    }

    /// Does light stop at a tile? What stops a shot does. (`glow`; no routine of the original's.)
    pub(crate) fn dark(&self, (col, row, layer): (i32, i32, i32)) -> bool {
        let on_map = (0..MAP_X as i32).contains(&col)
            && (0..MAP_Y as i32).contains(&row)
            && (0..self.map.size_z as i32).contains(&layer);
        on_map && {
            let tile = self.map.tile(col as usize, row as usize, layer as usize);
            // (Those are never drawn: the insides of buildings.)
            tile > 4 && SOLID[self.kind_of(tile) as usize]
        }
    }

    pub fn kind_of(&self, tile: u8) -> u8 {
        self.kinds[tile as usize]
    }

    /// Tile id under a thing standing at (x, y, z).
    pub fn tile_under(&self, x: i16, y: i16, z: i16) -> u8 {
        self.tile_id(x, y, Self::layer_under(z))
    }

    /// Surface type under a thing standing at (x, y, z).
    pub fn kind_under(&self, x: i16, y: i16, z: i16) -> u8 {
        self.kind_of(self.tile_under(x, y, z))
    }

    /// 0x36870: is the tile in the layer containing z one of the road types 6..=9 or 11?
    pub fn is_road(&self, x: i16, y: i16, z: i16) -> bool {
        matches!(self.kind_of(self.tile_id(x, y, z as i32 / 128)), 6..=9 | 11)
    }

    /// 0x12400 (A) / 0x125F0 (B): height of the surface in the layer containing z, 0 if none.
    fn probe(&self, x: i16, y: i16, z: i16, mode: Mode, veh: &dyn Vehicles) -> i16 {
        if z > 0x600 {
            return 0;
        }
        let tile = self.tile_id(x, y, z as i32 / 128);
        if tile == 0 {
            return 0;
        }
        let base = (z as u16) & 0xFF80;
        let low = |v: i16| (v as u16 & 0xFF) >> 1;
        let h = match self.kind_of(tile) {
            0 => return 0,
            1 => base.wrapping_add(low(!y)),
            2 => base.wrapping_add(low(y)),
            3 => base.wrapping_add(low(x)),
            4 => base.wrapping_add(low(!x)),
            12 if !self.low_barriers => base.wrapping_add(0x1000),
            // The original stops after 0x400 list entries; no tile holds that many.
            16 if !veh.parked_on(cell_of(x, y)) => return 0,
            k if mode == Mode::B && ROAD.contains(&k) => base.wrapping_add(0x100),
            _ => base.wrapping_add(0x80),
        };
        h as i16
    }

    /// 0x122D0 (A) / 0x12340 (B): ground height near z at (x, y) — the layer
    /// above the feet, then the one stood on, then the one below.
    pub fn height(&self, x: i16, y: i16, z: i16, mode: Mode, veh: &dyn Vehicles) -> i16 {
        let mut zz = z.wrapping_add(0x7F);
        for _ in 0..2 {
            let h = self.probe(x, y, zz, mode, veh);
            if h != 0 {
                return h;
            }
            zz = zz.wrapping_sub(0x80);
        }
        if zz < 0 {
            return zz.wrapping_add(1) & !0x7F;
        }
        match self.probe(x, y, zz, mode, veh) {
            0 => zz & !0x7F,
            h => h,
        }
    }

    /// Which probe 0x2FD20 uses for a walker standing at (x, y, z). `road_walker`
    /// is the walker's own override: an agent (+0x1C bit 1) or +0x1D bit 3.
    pub fn mode_for(&self, x: i16, y: i16, z: i16, road_walker: bool) -> Mode {
        let k = self.kind_under(x, y, z);
        if road_walker || k == 0 || ROAD.contains(&k) {
            Mode::A
        } else {
            Mode::B
        }
    }

    /// 0x2FD20: may a walker at height z step to (x, y)? Returns (allowed, height change).
    /// A rise of more than 32 refuses the step; so does a drop of more than 32
    /// unless `may_drop` (+0xB bit 1). The height change is reported either way,
    /// as the original leaves it in a global (0x5E128).
    pub fn step(
        &self,
        (x, y, z): (i16, i16, i16),
        mode: Mode,
        may_drop: bool,
        veh: &dyn Vehicles,
    ) -> (bool, i16) {
        let dz = self.height(x, y, z, mode, veh).wrapping_sub(z);
        (dz <= 0x20 && (dz >= -0x20 || may_drop), dz)
    }
}
