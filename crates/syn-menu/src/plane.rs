//! The dots of a page: the original's 320 x 200, and beside them what the port can show in their
//! place, the same with its letters at twice the detail (`clear`). **The second is not the
//! original's**; nothing of the screens' code reads it.
//!
//! Both are written at once, whatever is drawn: a page's dots cannot be got at but by what is
//! here. So either can be shown at any time, and the original's is what it always was.

use crate::clear::{Clear, NONE};
use crate::page::{HEIGHT, WIDTH};
use std::ops::{Deref, Range};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    /// The original's page.
    dots: Vec<u8>,
    /// The same without its letters.
    ground: Vec<u8>,
    /// Over each dot of that, the letters' four: upper left, upper right, lower left, lower
    /// right; `NONE` where there is none.
    letters: Vec<[u16; 4]>,
}

impl Deref for Plane {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.dots
    }
}

impl Plane {
    /// All 0.
    pub fn blank() -> Plane {
        Plane {
            dots: vec![0; WIDTH * HEIGHT],
            ground: vec![0; WIDTH * HEIGHT],
            letters: vec![[NONE; 4]; WIDTH * HEIGHT],
        }
    }

    /// A dot, which is no letter's.
    pub fn set(&mut self, at: usize, colour: u8) {
        self.dots[at] = colour;
        self.ground[at] = colour;
        self.letters[at] = [NONE; 4];
    }

    /// A letter's dot, for the original's page alone: `letter` has it for the other.
    pub fn set_letters(&mut self, at: usize, colour: u8) {
        self.dots[at] = colour;
    }

    pub fn fill(&mut self, over: Range<usize>, colour: u8) {
        self.dots[over.clone()].fill(colour);
        self.ground[over.clone()].fill(colour);
        self.letters[over].fill([NONE; 4]);
    }

    /// Dots one after the other; `None`, and nothing done, if they run off the page.
    pub fn put(&mut self, at: usize, dots: &[u8]) -> Option<()> {
        let over = at..at.checked_add(dots.len())?;
        self.dots.get_mut(over.clone())?.copy_from_slice(dots);
        self.ground[over.clone()].copy_from_slice(dots);
        self.letters[over].fill([NONE; 4]);
        Some(())
    }

    /// The first `n` dots of another.
    pub fn copy(&mut self, from: &Plane, n: usize) {
        self.dots[..n].copy_from_slice(&from.dots[..n]);
        self.ground[..n].copy_from_slice(&from.ground[..n]);
        self.letters[..n].copy_from_slice(&from.letters[..n]);
    }

    /// A clear letter, its upper left corner on a dot of the page; what is off it is left out.
    pub fn letter(&mut self, letter: &Clear, (x, y): (i32, i32)) {
        for (row, line) in letter.dots.chunks_exact(letter.wide).enumerate() {
            let py = y + row as i32 / 2;
            for (col, &c) in line.iter().enumerate() {
                let px = x + col as i32 / 2;
                let inside = (0..WIDTH as i32).contains(&px) && (0..HEIGHT as i32).contains(&py);
                if c != NONE && inside {
                    let at = py as usize * WIDTH + px as usize;
                    self.letters[at][row % 2 * 2 + col % 2] = c;
                }
            }
        }
    }

    /// The page without its letters.
    pub fn ground(&self) -> &[u8] {
        &self.ground
    }

    /// The letters' dots, of 640 x 400: the place from the page's start, the colour.
    pub fn letters(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.letters.iter().enumerate().flat_map(|(at, four)| {
            let first = at / WIDTH * 4 * WIDTH + at % WIDTH * 2;
            let there = four.iter().enumerate().filter(|c| *c.1 != NONE);
            there.map(move |(n, &c)| (first + n / 2 * 2 * WIDTH + n % 2, c as u8))
        })
    }

    /// The page at twice its size, each dot four, with the clear letters.
    pub fn clear(&self) -> Vec<u8> {
        let mut out = vec![0; 4 * WIDTH * HEIGHT];
        for (y, row) in out.chunks_exact_mut(2 * WIDTH).enumerate() {
            let from = &self.ground[y / 2 * WIDTH..][..WIDTH];
            for (two, &c) in row.chunks_exact_mut(2).zip(from) {
                two.fill(c);
            }
        }
        self.letters().for_each(|(at, c)| out[at] = c);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two dots by two of the page: the upper left one's four are 1 to 4, the rest is nothing
    /// but the last corner.
    fn letter() -> Clear {
        let mut dots = vec![NONE; 16];
        (dots[0], dots[1], dots[4], dots[5], dots[15]) = (1, 2, 3, 4, 9);
        Clear { wide: 4, dots }
    }

    #[test]
    fn a_letter_is_on_the_clear_page_alone_and_the_originals_on_its_own() {
        let mut p = Plane::blank();
        p.fill(0..WIDTH * HEIGHT, 7);
        // At (10, 3) the original draws one dot of its own.
        p.set_letters(3 * WIDTH + 10, 5);
        p.letter(&letter(), (10, 3));
        assert_eq!((p[3 * WIDTH + 10], p[3 * WIDTH + 11]), (5, 7));
        assert_eq!(p.ground()[3 * WIDTH + 10], 7);
        // Of 640 x 400 it is (20, 6) and on.
        let clear = p.clear();
        let at = |x: usize, y: usize| clear[y * 640 + x];
        assert_eq!([at(20, 6), at(21, 6), at(20, 7), at(21, 7)], [1, 2, 3, 4]);
        assert_eq!([at(23, 9), at(22, 9), at(22, 6), at(19, 6)], [9, 7, 7, 7]);
        let mut there: Vec<_> = p.letters().collect();
        there.sort();
        let place = |x: usize, y: usize| y * 640 + x;
        assert_eq!(there[0], (place(20, 6), 1));
        assert_eq!(there[4], (place(23, 9), 9));
        assert_eq!(there.len(), 5);
    }

    #[test]
    fn what_is_drawn_over_a_letter_covers_it() {
        let lettered = || {
            let mut p = Plane::blank();
            p.letter(&letter(), (0, 0));
            p
        };
        let mut p = lettered();
        p.set(0, 8);
        // The one dot in the last corner is another dot's of the page.
        assert_eq!(p.letters().collect::<Vec<_>>(), [(3 * 640 + 3, 9)]);
        assert_eq!((p[0], p.clear()[641]), (8, 8));
        let mut p = lettered();
        p.put(0, &[8, 8]).unwrap();
        assert_eq!(p.letters().count(), 1);
        let mut p = lettered();
        p.fill(WIDTH..2 * WIDTH, 0);
        assert_eq!(p.letters().count(), 4);
        // A copy takes them with it, and takes away what was there.
        let mut q = lettered();
        q.copy(&Plane::blank(), WIDTH);
        assert_eq!(q.letters().count(), 1);
        q.copy(&lettered(), 2 * WIDTH);
        assert!(q == lettered());
        // Off the page nothing is written.
        assert!(q.put(WIDTH * HEIGHT - 1, &[1, 1]).is_none());
        assert!(q.put(usize::MAX, &[1]).is_none());
        assert!(q == lettered());
        q.letter(&letter(), (WIDTH as i32 - 1, HEIGHT as i32 - 1));
        q.letter(&letter(), (-1, -1));
        // Of the first its four; of the second its corner, over the letter that was there.
        assert_eq!(q.letters().count(), 5 + 4);
    }
}
