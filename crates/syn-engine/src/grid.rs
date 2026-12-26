//! Per-tile lists of things: the 128 x 128 grid at the start of a mission file,
//! each cell heading a doubly linked list through the records (+0 next, +2 prev).
//!
//! The lists are kept as index vectors, head first, so code that walks a tile
//! sees things in the order the original does. A thing that changes tile goes
//! to the head of the new list, as in MAIN.EXE 0x29530.

pub const DIM: usize = 128;

/// Cell of a world position: ((x >> 8) & 0x7F) | ((y & 0x7F00) >> 1).
pub fn cell_of(x: i16, y: i16) -> usize {
    ((x >> 8) & 0x7F) as usize | ((y as usize & 0x7F00) >> 1)
}

#[derive(Debug, Clone)]
pub struct Grid {
    cells: Vec<Vec<u32>>,
}

impl Default for Grid {
    fn default() -> Self {
        Grid {
            cells: vec![Vec::new(); DIM * DIM],
        }
    }
}

impl Grid {
    /// Things listed on a cell, head first.
    pub fn at(&self, cell: usize) -> &[u32] {
        &self.cells[cell]
    }

    /// Append while loading (the file's list order is head first).
    pub fn push_back(&mut self, cell: usize, thing: u32) {
        self.cells[cell].push(thing);
    }

    /// Take a thing out of a cell's list. Returns false if it was not there.
    pub fn unlink(&mut self, cell: usize, thing: u32) -> bool {
        let list = &mut self.cells[cell];
        match list.iter().position(|&t| t == thing) {
            Some(i) => {
                list.remove(i);
                true
            }
            None => false,
        }
    }

    /// Put a thing at the head of a cell's list.
    pub fn link_front(&mut self, cell: usize, thing: u32) {
        self.cells[cell].insert(0, thing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_index() {
        assert_eq!(cell_of(0x0100, 0x0200), 1 | 2 << 7);
        assert_eq!(cell_of(0x7FFF, 0x7FFF), 127 | 127 << 7);
        // Negative coordinates wrap into the grid, as the masks in the original do.
        assert_eq!(cell_of(-1, -1), 127 | 127 << 7);
    }

    #[test]
    fn moves_go_to_the_head() {
        let mut g = Grid::default();
        g.push_back(5, 1);
        g.push_back(5, 2);
        g.push_back(6, 3);
        assert!(g.unlink(5, 2));
        g.link_front(6, 2);
        assert_eq!((g.at(5), g.at(6)), (&[1][..], &[2, 3][..]));
        assert!(!g.unlink(5, 2));
    }
}
