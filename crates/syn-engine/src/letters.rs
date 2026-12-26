//! Clearer letters. **Not the original's**, whose N is a slope with a foot, whose H is a W and B an
//! ampersand, five dots high: these are drawn anew, squared and with their corners cut as those
//! are, each as wide and as high as the one it stands for, so that no word moves.
//!
//! A letter is a few strokes in a box of any size: `syn-menu` draws them at twice the detail of
//! its page, `syn-mission` as they are for the line of words. What has no strokes here (signs,
//! and letters no language of the game's uses) keeps the original's shape, made smoother
//! (`Ink::twice`).

use syn_formats::font::{PanelFont, ROWS};

/// A letter of the panel's.
type Rows = [[u8; 8]; ROWS];

/// The letters of the panel's line of words, each in its place and colours; the signs stay as
/// they are.
pub fn panel(font: &PanelFont) -> PanelFont {
    let mut out = font.clone();
    for set in 0..font.sets() {
        let (Some(blank), Some(h)) = (font.letter(set, b' '), font.letter(set, b'H')) else {
            continue;
        };
        // A blank is the ground: where a letter is not that, it is ink, all of one colour. (The
        // ground of one set has that colour too, above and below the letters.)
        let ground = blank.as_flattened();
        let other = |rows: &Rows| -> Vec<(usize, u8)> {
            let dots = rows.as_flattened().iter().copied().enumerate();
            dots.filter(|&(at, c)| c != ground[at]).collect()
        };
        let Some(&(_, ink)) = other(&h).first() else {
            continue;
        };
        let cut_out = |rows: &Rows| {
            let mut all = Ink::blank(8, ROWS);
            other(rows).iter().for_each(|&(at, _)| all.dots[at] = true);
            all.cut_out()
        };
        let Some((h, _)) = cut_out(&h) else { continue };
        let strokes = Strokes::of(h.wide, h.high);
        for c in 0x21..=0xBF {
            let old = font.letter(set, c).and_then(|rows| cut_out(&rows));
            let Some((old, at)) = old else { continue };
            let Some(new) = letter(c, old.wide, old.high, strokes) else {
                continue;
            };
            let mut rows = blank;
            for (y, row) in new.dots.chunks_exact(new.wide).enumerate() {
                let there = (0..new.wide).filter(|&x| row[x]);
                there.for_each(|x| rows[at.1 + y][at.0 + x] = ink);
            }
            out.set_letter(set, c, &rows);
        }
    }
    out
}

/// Dots that are ink, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ink {
    pub wide: usize,
    pub high: usize,
    pub dots: Vec<bool>,
}

/// How thick a set's strokes are, and how high its plain letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strokes {
    pub upright: usize,
    pub level: usize,
    pub high: usize,
}

impl Strokes {
    /// For a set of letters whose H is so wide and high: three bars and the two gaps between
    /// them are a fifth of the height each.
    pub fn of(wide: usize, high: usize) -> Strokes {
        Strokes {
            upright: ((3 * wide + 5) / 10).clamp(1, 6),
            level: (high / 5).max(1),
            high,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accent {
    Acute,
    Grave,
    Hat,
    Dots,
    Ring,
    Tilde,
    Cedilla,
}

/// A character of code page 437 with an accent: its letter and that. (The game has no small
/// letters: where the code page has one of each, both look like the capital.)
fn accented(c: u8) -> Option<(u8, Accent)> {
    use Accent::*;
    Some(match c {
        0x80 | 0x87 => (b'C', Cedilla),
        0x81 | 0x9A => (b'U', Dots),
        0x82 | 0x90 => (b'E', Acute),
        0x83 => (b'A', Hat),
        0x84 | 0x8E => (b'A', Dots),
        0x85 => (b'A', Grave),
        0x86 | 0x8F => (b'A', Ring),
        0x88 => (b'E', Hat),
        0x89 => (b'E', Dots),
        0x8A => (b'E', Grave),
        0x8B => (b'I', Dots),
        0x8C => (b'I', Hat),
        0x8D => (b'I', Grave),
        0x93 => (b'O', Hat),
        0x94 | 0x99 => (b'O', Dots),
        0x95 => (b'O', Grave),
        0x96 => (b'U', Hat),
        0x97 => (b'U', Grave),
        0x98 => (b'Y', Dots),
        0xA0 => (b'A', Acute),
        0xA1 => (b'I', Acute),
        0xA2 => (b'O', Acute),
        0xA3 => (b'U', Acute),
        0xA4 | 0xA5 => (b'N', Tilde),
        _ => return None,
    })
}

/// A character's letter, `wide` x `high` with its accent; `None` if it is not drawn here.
pub fn letter(c: u8, wide: usize, high: usize, strokes: Strokes) -> Option<Ink> {
    let mut ink = Ink::blank(wide, high);
    let Some((base, accent)) = accented(c) else {
        ink.lay(&plain(c, wide, high, strokes)?, 0);
        return Some(ink);
    };
    // What the accent has to have, and the letter as high as is left, or as the others are.
    let least = strokes.level.clamp(2, 3);
    let body = match accent {
        Accent::Cedilla => high.checked_sub(least)?,
        _ => high.checked_sub(least + 1)?,
    };
    let body = body.min(strokes.high);
    let left = high - body;
    if accent == Accent::Cedilla {
        ink.lay(&plain(base, wide, body, strokes)?, 0);
        // A hook under its middle, to the left.
        let (u, at) = (strokes.upright, (wide - strokes.upright) / 2);
        for y in 0..left {
            let hook = if y + 1 == left {
                u.div_ceil(2).min(at)
            } else {
                0
            };
            ink.row(body + y, at - hook, u);
        }
        return Some(ink);
    }
    ink.lay(&plain(base, wide, body, strokes)?, left);
    // A gap, and no accent higher than it has to be to be told from the others.
    let tall = (left - 1).min(least + 1);
    ink.lay(&mark(accent, wide, tall, strokes), left - 1 - tall);
    Some(ink)
}

/// The accents over a letter.
fn mark(accent: Accent, wide: usize, high: usize, s: Strokes) -> Ink {
    let mut ink = Ink::blank(wide, high);
    let u = s.upright.min(high + 1).min(wide / 3).max(1);
    let (rows, last) = (high as i32, high as i32 - 1);
    let mid = (wide - u) as i32 / 2;
    match accent {
        // As steep as they can be told from a bar.
        Accent::Acute => ink.slope((mid + rows - rows / 2, 0), (mid - rows / 2, last), u),
        Accent::Grave => ink.slope((mid - rows + rows / 2, 0), (mid + rows / 2, last), u),
        Accent::Hat => {
            let out = rows.max(u as i32 - 1).min(mid);
            ink.slope((mid, 0), (mid - out, last), u);
            ink.slope((mid, 0), (mid + out, last), u);
        }
        Accent::Dots => {
            for y in 0..high.min(u.max(2)) {
                ink.row(high - 1 - y, wide / 4 - u / 2, u);
                ink.row(high - 1 - y, wide - wide / 4 - u.div_ceil(2), u);
            }
        }
        Accent::Ring => {
            let across = (high + 2).min(wide);
            let from = (wide - across) / 2;
            for y in 0..high {
                // (Two rows have no room for a hole.)
                if high < 3 {
                    ink.row(y, from, across);
                } else if y == 0 || y + 1 == high {
                    ink.row(y, from + 1, across.saturating_sub(2));
                } else {
                    ink.row(y, from, 1);
                    ink.row(y, from + across - 1, 1);
                }
            }
        }
        Accent::Tilde => {
            let (from, across) = (wide / 6, wide - 2 * (wide / 6));
            for y in 0..high {
                let upper = y < high.div_ceil(2);
                // The left half's wave above, the right one's below; the ends the other way.
                let half = across / 2;
                match upper {
                    true => {
                        ink.row(y, from + 1, half.saturating_sub(1));
                        ink.row(y, from + across - 1, 1);
                    }
                    false => {
                        ink.row(y, from, 1);
                        ink.row(y, from + half, (across - half).saturating_sub(1));
                    }
                }
            }
        }
        Accent::Cedilla => {}
    }
    ink
}

/// The letters and numbers, and the plus.
fn plain(c: u8, w: usize, h: usize, s: Strokes) -> Option<Ink> {
    let (u, l) = (s.upright, s.level);
    // Narrower or lower than its strokes, there is no telling what it is.
    if w < u || h < 3 * l + 2 {
        return None;
    }
    let mut i = Ink::blank(w, h);
    // The right stroke; the middle bar, and where it ends; the last bar; the middle upright.
    let (right, bar, under, foot) = (w - u, (h - l) / 2, (h - l) / 2 + l, h - l);
    let mid = (w - u) / 2;
    let (r, m, last) = (right as i32, mid as i32, h as i32 - 1);
    const TL: u8 = 1;
    const TR: u8 = 2;
    const BL: u8 = 4;
    const BR: u8 = 8;
    match c {
        b'A' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, bar], l);
            i.cut(TL | TR, l);
        }
        b'B' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, bar, foot], l);
            i.cut(TR | BR, l);
            i.waist(w - 1, bar, l);
        }
        b'C' => {
            i.up(0, u, 0..h);
            i.bars(&[0, foot], l);
            i.cut(TL | BL, l);
        }
        b'D' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, foot], l);
            i.cut(TR | BR, l);
        }
        b'E' | b'F' => {
            i.up(0, u, 0..h);
            i.bar(0, 0..w, l);
            i.bar(bar, 0..w - (w / 6).max(1), l);
            if c == b'E' {
                i.bar(foot, 0..w, l);
                i.cut(BL, l);
            }
            i.cut(TL, l);
        }
        b'G' => {
            i.up(0, u, 0..h);
            i.bars(&[0, foot], l);
            i.up(right, u, bar..h);
            i.bar(bar, w / 2..w, l);
            i.cut(TL | BL, l);
        }
        b'H' => {
            i.sides(0, right, u, 0..h);
            i.bar(bar, 0..w, l);
        }
        b'I' => {
            i.up(mid, u, 0..h);
            if w >= 2 * u + 2 {
                i.bars(&[0, foot], l);
            }
        }
        b'J' => {
            i.up(right, u, 0..h);
            i.up(0, u, h - 2 * l..h);
            i.bar(foot, 0..w, l);
            i.cut(BL | BR, l);
        }
        b'K' => {
            i.up(0, u, 0..h);
            i.bar(bar, 0..(u + 1).min(w), l);
            // (As flat as they are, arms no thicker across would be thin.)
            let more = if w > 3 * u { l / 2 } else { 0 };
            let (arm, end) = (u + more, r - more as i32);
            i.slope((end, 0), (u as i32 - 1, bar as i32), arm);
            i.slope((u as i32 - 1, under as i32 - 1), (end, last), arm);
        }
        b'L' => {
            i.up(0, u, 0..h);
            i.bar(foot, 0..w, l);
            i.cut(BL, l);
        }
        b'M' | b'W' => {
            i.sides(0, right, u, 0..h);
            let (from, to) = match c {
                b'M' => (0, h as i32 / 2),
                _ => (last, h as i32 / 2 - 1),
            };
            if w <= 3 * u {
                // No room for slopes: the gap is filled, but for the outer row, as far as they
                // would go — which H's is not.
                let rows = if c == b'M' {
                    1..h / 2 - 1
                } else {
                    h - h / 2 + 1..h - 1
                };
                i.up(u, w.saturating_sub(2 * u), rows);
            } else {
                i.slope((0, from), (m, to), u);
                i.slope((r, from), (w as i32 - u as i32 - m, to), u);
            }
        }
        b'N' => {
            i.sides(0, right, u, 0..h);
            i.slope((0, 0), (r, last), u);
        }
        b'O' | b'0' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, foot], l);
            i.cut(TL | TR | BL | BR, l);
        }
        b'P' => {
            i.up(0, u, 0..h);
            i.up(right, u, 0..under);
            i.bars(&[0, bar], l);
            i.cut(TR, l);
            i.waist(w - 1, under - 1, 1);
        }
        b'Q' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, foot], l);
            i.cut(TL | TR | BL, l);
            i.slope((w as i32 / 2 - 1, foot as i32 - l as i32), (r, last), u);
        }
        b'R' => {
            i.up(0, u, 0..h);
            i.up(right, u, 0..under);
            i.bars(&[0, bar], l);
            i.cut(TR, l);
            i.waist(w - 1, under - 1, 1);
            i.slope((r - (l as i32 + 1), under as i32 - 1), (r, last), u);
        }
        b'S' | b'5' => {
            i.up(0, u, 0..under);
            i.up(right, u, bar..h);
            i.bars(&[0, bar, foot], l);
            i.cut(if c == b'S' { TL | BR } else { BR }, l);
            if c == b'S' {
                i.waist(0, under - 1, 1);
            }
            i.waist(w - 1, bar, 1);
        }
        b'T' => {
            i.up(mid, u, 0..h);
            i.bar(0, 0..w, l);
        }
        b'U' => {
            i.sides(0, right, u, 0..h);
            i.bar(foot, 0..w, l);
            // (Narrow and cut as the others are, it would be a V.)
            i.cut(BL | BR, if w <= 3 * u { 1 } else { l });
        }
        b'V' => {
            i.sides(0, right, u, 0..bar);
            i.slope((0, bar as i32), (m, last), u);
            i.slope((r, bar as i32), (w as i32 - u as i32 - m, last), u);
        }
        b'X' => {
            i.slope((0, 0), (r, last), u);
            i.slope((r, 0), (0, last), u);
        }
        b'Y' => {
            i.slope((0, 0), (m, bar as i32), u);
            i.slope((r, 0), (w as i32 - u as i32 - m, bar as i32), u);
            i.up(mid, u, bar..h);
        }
        b'Z' => {
            i.bars(&[0, foot], l);
            i.slope((r, l as i32 - 1), (0, foot as i32), u);
        }
        b'1' => {
            let at = (mid + (w > 3 * u) as usize).min(right);
            i.up(at, u, 0..h);
            i.bar(l, at.saturating_sub(u.max(2) - 1)..at, l);
            if w >= 2 * u + 2 {
                i.bar(foot, 0..w, l);
            }
        }
        b'2' => {
            i.bars(&[0, foot], l);
            i.up(right, u, 0..bar);
            i.slope((r, bar as i32), (0, foot as i32), u);
            i.up(0, u, l - 1..l + 1);
            i.cut(TL | TR, l);
        }
        b'3' => {
            i.up(right, u, 0..h);
            i.bars(&[0, foot], l);
            i.bar(bar, w / 3..w, l);
            i.cut(TR | BR, l);
            i.waist(w - 1, bar, l);
        }
        b'4' => {
            i.up(right - (w > 3 * u) as usize, u, 0..h);
            i.up(0, u, 0..under + l);
            i.bar(under, 0..w, l);
        }
        b'6' => {
            i.up(0, u, 0..h);
            i.bars(&[0, bar, foot], l);
            i.up(right, u, bar..h);
            i.cut(TL | BL | BR, l);
            i.waist(w - 1, bar, 1);
        }
        b'7' => {
            i.bar(0, 0..w, l);
            i.up(right, u, 0..bar);
            i.slope((r, bar as i32), (w as i32 / 3, last), u);
        }
        b'8' => {
            i.sides(0, right, u, 0..h);
            i.bars(&[0, bar, foot], l);
            i.cut(TL | TR | BL | BR, l);
            i.waist(w - 1, bar, l);
            i.waist(0, bar, l);
        }
        b'9' => {
            i.up(right, u, 0..h);
            i.up(0, u, 0..under);
            i.bars(&[0, bar, foot], l);
            i.cut(TL | TR | BR, l);
            i.waist(0, under - 1, 1);
        }
        b'+' => {
            // (As much on either side: if there is a dot too many, it is one more from the
            // letter before.)
            let from = (w - u) % 2;
            i.up(from + (w - from - u) / 2, u, 0..h);
            i.bar(bar, from..w, l);
        }
        _ => return None,
    }
    Some(i)
}

impl Ink {
    pub fn blank(wide: usize, high: usize) -> Ink {
        Ink {
            wide,
            high,
            dots: vec![false; wide * high],
        }
    }

    /// The dot there; none outside.
    pub fn at(&self, x: i32, y: i32) -> bool {
        let inside = (0..self.wide as i32).contains(&x) && (0..self.high as i32).contains(&y);
        inside && self.dots[y as usize * self.wide + x as usize]
    }

    fn set(&mut self, x: usize, y: usize, ink: bool) {
        if x < self.wide && y < self.high {
            self.dots[y * self.wide + x] = ink;
        }
    }

    /// Another's ink put on it, so many rows down.
    fn lay(&mut self, other: &Ink, down: usize) {
        for y in 0..other.high {
            for x in 0..other.wide {
                if other.dots[y * other.wide + x] {
                    self.set(x, y + down, true);
                }
            }
        }
    }

    fn row(&mut self, y: usize, x: usize, n: usize) {
        (x..x + n).for_each(|x| self.set(x, y, true));
    }

    /// An upright stroke.
    fn up(&mut self, x: usize, thick: usize, rows: std::ops::Range<usize>) {
        rows.for_each(|y| self.row(y, x, thick));
    }

    fn sides(&mut self, a: usize, b: usize, thick: usize, rows: std::ops::Range<usize>) {
        self.up(a, thick, rows.clone());
        self.up(b, thick, rows);
    }

    /// A level one; and several from side to side.
    fn bar(&mut self, y: usize, over: std::ops::Range<usize>, thick: usize) {
        (y..y + thick).for_each(|y| self.row(y, over.start, over.len()));
    }

    fn bars(&mut self, at: &[usize], thick: usize) {
        at.iter().for_each(|&y| self.bar(y, 0..self.wide, thick));
    }

    /// A slope from one row to another, both with it, by the left end of its `thick` dots.
    fn slope(&mut self, from: (i32, i32), to: (i32, i32), thick: usize) {
        let rows = (to.1 - from.1).abs().max(1);
        for n in 0..=rows {
            // (To the nearest dot.)
            let part =
                |a: i32, b: i32| a + ((b - a) * 2 * n + (b - a).signum() * rows) / (2 * rows);
            let (x, y) = (part(from.0, to.0), part(from.1, to.1));
            for x in x..x + thick as i32 {
                if x >= 0 && y >= 0 {
                    self.set(x as usize, y as usize, true);
                }
            }
        }
    }

    /// Corners cut off: 1 the upper left, 2 the upper right, 4 and 8 the lower two.
    fn cut(&mut self, corners: u8, by: usize) {
        for y in 0..by {
            for x in 0..by - y {
                let (right, foot) = (self.wide - 1 - x.min(self.wide - 1), self.high - 1 - y);
                for (n, at) in [(x, y), (right, y), (x, foot), (right, foot)]
                    .iter()
                    .enumerate()
                {
                    if corners & 1 << n != 0 {
                        self.set(at.0, at.1, false);
                    }
                }
            }
        }
    }

    /// The edge taken in where two bows meet.
    fn waist(&mut self, x: usize, y: usize, rows: usize) {
        (y..y + rows).for_each(|y| self.set(x, y, false));
    }

    /// The ink without what is empty round it, and where it was; `None` if there is none.
    pub fn cut_out(&self) -> Option<(Ink, (usize, usize))> {
        let is = |x: usize, y: usize| self.dots[y * self.wide + x];
        let cols = || (0..self.wide).filter(|&x| (0..self.high).any(|y| is(x, y)));
        let rows = || (0..self.high).filter(|&y| (0..self.wide).any(|x| is(x, y)));
        let (x0, x1) = (cols().next()?, cols().next_back()?);
        let (y0, y1) = (rows().next()?, rows().next_back()?);
        let ink = Ink {
            wide: x1 + 1 - x0,
            high: y1 + 1 - y0,
            dots: (y0..=y1)
                .flat_map(|y| (x0..=x1).map(move |x| is(x, y)))
                .collect(),
        };
        Some((ink, (x0, y0)))
    }

    /// The same shape at twice the detail, its steps made slopes (Scale2x) — but a corner between
    /// strokes that meet stays one: a plus is no lozenge.
    pub fn twice(&self) -> Ink {
        let mut out = Ink::blank(2 * self.wide, 2 * self.high);
        for y in 0..self.high as i32 {
            for x in 0..self.wide as i32 {
                let here = self.at(x, y);
                let (up, down) = (self.at(x, y - 1), self.at(x, y + 1));
                let (left, right) = (self.at(x - 1, y), self.at(x + 1, y));
                let bends = up != down && left != right;
                // (Ink on both sides of an empty dot is a step only if there is none between.)
                let corner = |a: bool, b: bool, (dx, dy): (i32, i32)| {
                    let step = !a || !self.at(x + dx, y + dy);
                    if bends && a == b && step {
                        a
                    } else {
                        here
                    }
                };
                let four = [
                    corner(up, left, (-1, -1)),
                    corner(up, right, (1, -1)),
                    corner(down, left, (-1, 1)),
                    corner(down, right, (1, 1)),
                ];
                for (n, ink) in four.into_iter().enumerate() {
                    let (x, y) = (2 * x as usize + n % 2, 2 * y as usize + n / 2);
                    out.set(x, y, ink);
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "letters_tests.rs"]
mod tests;
