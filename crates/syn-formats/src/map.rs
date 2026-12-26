//! MAPxx.DAT — mission map (after RNC unpack).
//!
//! Header: u32 LE size_x, size_y, size_z. Then size_x*size_y u32 LE column
//! offsets (relative to byte 12), row-major (index = y*size_x + x). Each
//! column is size_z bytes of tile indices, bottom (z=0) first. Columns are
//! deduplicated, so many cells share one offset. The map is kept as it lies in the
//! file: the originals look for tiles above a column's top as well, and find
//! those of the column stored behind it.

use crate::Error;

#[derive(Debug, Clone)]
pub struct Map {
    pub size_x: usize,
    pub size_y: usize,
    pub size_z: usize,
    /// Where each cell's column begins in `columns`, by y * size_x + x.
    offsets: Vec<u32>,
    columns: Vec<u8>,
}

impl Map {
    pub fn parse(data: &[u8]) -> Result<Self, Error> {
        if data.len() < 12 {
            return Err(Error::Format("map header truncated".into()));
        }
        let rd = |o: usize| u32::from_le_bytes(data[o..o + 4].try_into().unwrap()) as usize;
        let (sx, sy, sz) = (rd(0), rd(4), rd(8));
        if sx == 0 || sy == 0 || sz == 0 || sx * sy > 1 << 20 || sz > 64 {
            return Err(Error::Format(format!(
                "implausible map size {sx}x{sy}x{sz}"
            )));
        }
        let body = &data[12..];
        let idx_len = sx * sy * 4;
        if body.len() < idx_len {
            return Err(Error::Format("map column index truncated".into()));
        }
        let mut offsets = Vec::with_capacity(sx * sy);
        for c in 0..sx * sy {
            let off = rd(12 + c * 4);
            if off < idx_len || (off - idx_len) % sz != 0 || off + sz > body.len() {
                return Err(Error::Format(format!(
                    "map cell {c} bad column offset {off}"
                )));
            }
            offsets.push((off - idx_len) as u32);
        }
        Ok(Map {
            size_x: sx,
            size_y: sy,
            size_z: sz,
            offsets,
            columns: body[idx_len..].to_vec(),
        })
    }

    /// A map with a column of its own for each cell: `columns` is
    /// [(y * size_x + x) * size_z + z].
    pub fn of_columns((size_x, size_y, size_z): (usize, usize, usize), columns: Vec<u8>) -> Self {
        assert_eq!(columns.len(), size_x * size_y * size_z);
        Map {
            size_x,
            size_y,
            size_z,
            offsets: (0..size_x * size_y).map(|c| (c * size_z) as u32).collect(),
            columns,
        }
    }

    pub fn tile(&self, x: usize, y: usize, z: usize) -> u8 {
        assert!(z < self.size_z);
        self.columns[self.offsets[y * self.size_x + x] as usize + z]
    }

    /// The byte so many up from the bottom of a cell's column, above its top (or below
    /// its bottom) too: there it is one of another column's. `None` where the file
    /// has no column.
    pub fn read(&self, cell: usize, layer: i32) -> Option<u8> {
        let at = *self.offsets.get(cell)? as i64 + layer as i64;
        self.columns.get(usize::try_from(at).ok()?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn above_a_columns_top_is_the_column_stored_behind_it() {
        // Two cells of three tiles; the first cell's column lies last in the file.
        let mut d: Vec<u8> = [2u32, 1, 3, 11, 8]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        d.extend([1, 2, 3, 4, 5, 6]);
        let m = Map::parse(&d).unwrap();
        assert_eq!((m.tile(0, 0, 0), m.tile(1, 0, 2)), (4, 3));
        assert_eq!((m.read(0, 2), m.read(0, 3)), (Some(6), None));
        assert_eq!(
            (m.read(1, 2), m.read(1, 3), m.read(1, 5)),
            (Some(3), Some(4), Some(6))
        );
        // Below the bottom it is the one before; in front of the first are the offsets.
        assert_eq!(
            (m.read(0, -1), m.read(1, -1), m.read(2, 0)),
            (Some(3), None, None)
        );
    }
}
