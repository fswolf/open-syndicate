//! The view: the screen's place on the map — the two words at 0x80000 and
//! 0x80002, in units of 16 pixels (half a tile along each of the map's
//! axes), always an even number apart.
//!
//! * `World::view_of`: a point of the map brought into view (0x1E300, with
//!   the reckoning its three callers do first: the mission's start, a right
//!   press on an agent's box, a right click on the scanner).
//! * `World::scroll`: the view moved by the mouse at the screen's edges or
//!   by the arrow keys (0x1E400), which the main loop calls twice a pass
//!   before it draws.
//!
//! Both keep the view inside the four limits in the mission's map record
//! (0x9BE32: least x, least y, greatest x, greatest y).
//!
//! The original also keeps a buffer of the tiles in view and adds a row or
//! a column of blocks to it as the view moves; `screen::background` makes
//! the picture for any view instead.

use crate::World;

/// The arrow keys (0x5E2CC up, 0x5E2CF left, 0x5E2D4 down, 0x5E2D1 right).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Arrows {
    pub up: bool,
    pub left: bool,
    pub down: bool,
    pub right: bool,
}

/// The mouse's last column and row: the places that count as the screen's
/// right and lower edge.
pub const EDGE: (u16, u16) = (0x27E, 0x18E);

impl World {
    /// 0x1E300: the view set — inside the limits (the greatest first, then
    /// the least), both words made even and cut to a byte.
    pub fn view_set(&self, (x, y): (i16, i16)) -> (i16, i16) {
        let [min_x, min_y, max_x, max_y] = self.view_limits;
        let x = if x > max_x { max_x } else { x };
        let y = if y > max_y { max_y } else { y };
        let x = if x < min_x { min_x } else { x };
        let y = if y < min_y { min_y } else { y };
        (x & 0xFE, y & 0xFE)
    }

    /// A point of the map brought into view (0x2C74F, 0x2D96E, 0x2DF0F):
    /// the view (x - 0xA00 - z) / 128 and (y - 0x200 - z) / 128, set.
    /// The callers widen the point's words themselves (an agent's place
    /// signed, the scanner's point unsigned: `Asked::view`); the two
    /// results are cut to words.
    pub fn view_of(&self, (x, y, z): (i32, i32, i32)) -> (i16, i16) {
        self.view_set((((x - 0xA00 - z) >> 7) as i16, ((y - 0x200 - z) >> 7) as i16))
    }

    /// 0x1E400, once: the view moved a step. An arrow key puts the mouse at
    /// its edge for this (up, left, down, right — a later one over an
    /// earlier). Then by the mouse: in column 0 left, in the last column
    /// right, in row 0 up, in the last row down, in a corner both.
    ///
    /// A step up or down the screen is one of each word, left or right one
    /// each way; at a limit that step becomes the slanting one that is
    /// still free. A slanting step is two of one word.
    pub fn scroll(&self, view: (i16, i16), mouse: (u16, u16), keys: Arrows) -> (i16, i16) {
        let (mut mx, mut my) = mouse;
        if keys.up {
            my = 0;
        }
        if keys.left {
            mx = 0;
        }
        if keys.down {
            my = EDGE.1;
        }
        if keys.right {
            mx = EDGE.0;
        }
        #[derive(Clone, Copy)]
        enum Way {
            Left,
            Right,
            Up,
            Down,
            UpLeft,
            UpRight,
            DownLeft,
            DownRight,
        }
        use Way::*;
        let (top, bottom) = (my == 0, my == EDGE.1);
        let way = match (mx == 0, mx == EDGE.0) {
            (true, _) if top => UpLeft,
            (true, _) if bottom => DownLeft,
            (true, _) => Left,
            (_, true) if top => UpRight,
            (_, true) if bottom => DownRight,
            (_, true) => Right,
            _ if top => Up,
            _ if bottom => Down,
            _ => return view,
        };
        let [min_x, min_y, max_x, max_y] = self.view_limits;
        let (x, y) = view;
        // 0x1E4E0. The four slanting steps, which the others fall back on.
        let slant = |way: Way| match way {
            UpLeft if x > min_x => (x.wrapping_sub(2), y),
            UpRight if y > min_y => (x, y.wrapping_sub(2)),
            DownLeft if y < max_y => (x, y.wrapping_add(2)),
            DownRight if x < max_x => (x.wrapping_add(2), y),
            _ => (x, y),
        };
        match way {
            Down if x >= max_x => slant(DownLeft),
            Down if y >= max_y => slant(DownRight),
            Down => (x.wrapping_add(1), y.wrapping_add(1)),
            Up if x <= min_x => slant(UpRight),
            Up if y <= min_y => slant(UpLeft),
            Up => (x.wrapping_sub(1), y.wrapping_sub(1)),
            Right if x >= max_x => slant(UpRight),
            Right if y <= min_y => slant(DownRight),
            Right => (x.wrapping_add(1), y.wrapping_sub(1)),
            Left if x <= min_x => slant(DownLeft),
            Left if y >= max_y => slant(UpLeft),
            Left => (x.wrapping_sub(1), y.wrapping_add(1)),
            other => slant(other),
        }
    }
}
