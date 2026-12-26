//! The page the screens are drawn on, the sprites, and the words
//! (MAIN.EXE 0x4CF80, 0x38F00, 0x38F50).

use crate::clear::{self, Clear};
use crate::plane::Plane;
use crate::Error;
use syn_formats::image::Indexed;
use syn_formats::sprite::{Encoding, SpriteBank};

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;

/// The pointer's sprite.
const POINTER: usize = 63;

/// The page shown (0x55368), the page kept (0x55370) and the colours.
#[derive(Clone)]
pub struct Page {
    pub shown: Plane,
    pub kept: Plane,
    /// The screen's 256 colours, 6 bits each of red, green and blue.
    pub palette: [[u8; 3]; 256],
    /// Whether the pointer is drawn on the page, as the original does; else
    /// whoever shows the page shows it too (`Menu::pointer`).
    pub pointer: bool,
    /// The animations' own copy of the colours (0x60AA8), which their
    /// parts of colours change and which then goes to the screen whole.
    film: [[u8; 3]; 256],
}

/// The sprites of the screens: MSPR-0 (0x61BE4 its table, 0x61BD0 its
/// data).
pub struct Sprites {
    all: Vec<Indexed>,
    /// The letters among them drawn anew, for the clear picture of a page.
    clear: Vec<Option<Clear>>,
}

impl Sprites {
    /// The bank of that name in a DATA directory; `sets`: the sprites its sets of letters
    /// begin at.
    pub fn load(dir: &std::path::Path, name: &str, sets: &[usize]) -> Result<Sprites, Error> {
        let bank = SpriteBank::load(dir, name, Encoding::Rle)?;
        let all = (0..bank.len())
            .map(|i| bank.get(i))
            .collect::<Result<Vec<_>, _>>()?;
        let clear = clear::letters(&all, sets);
        Ok(Sprites { all, clear })
    }

    /// Sprites given as they are, for trying things out.
    pub fn of(all: Vec<Indexed>) -> Sprites {
        Sprites {
            all,
            clear: Vec::new(),
        }
    }

    /// The pointer's picture, which has its place at its first pixel.
    pub fn pointer(&self) -> Option<&Indexed> {
        self.all.get(POINTER)
    }

    /// A letter as the clear picture has it.
    pub fn clear(&self, n: usize) -> Option<&Clear> {
        self.clear.get(n)?.as_ref()
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// A sprite's width and height as the code has them once the bank is
    /// loaded: doubled (0x3767A).
    pub(crate) fn size(&self, n: usize) -> (i32, i32) {
        self.all
            .get(n)
            .map_or((0, 0), |s| (2 * s.width as i32, 2 * s.height as i32))
    }
}

/// Which of the two pages a drawing goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum To {
    Shown,
    Kept,
}

impl Page {
    /// Both pages and the colours all 0.
    pub fn blank() -> Page {
        Page {
            shown: Plane::blank(),
            kept: Plane::blank(),
            pointer: true,
            palette: [[0; 3]; 256],
            film: [[0; 3]; 256],
        }
    }

    /// 0x3C84A: an animation's colours put among the page's: pieces of
    /// colours to pass over and colours to take (0 is 256 of them).
    pub fn colours(&mut self, part: &[u8]) -> Result<(), Error> {
        const RAILS: Error =
            Error::OffTheRails("an animation's colours run off their part or the 256");
        let mut flat: Vec<u8> = self.film.iter().flatten().copied().collect();
        let pieces = u16::from_le_bytes([*part.first().ok_or(RAILS)?, *part.get(1).ok_or(RAILS)?]);
        let (mut at, mut to) = (2, 0);
        let mut left = pieces;
        // (A part of no pieces runs 65536 in the original.)
        loop {
            to += 3 * *part.get(at).ok_or(RAILS)? as usize;
            let n = match *part.get(at + 1).ok_or(RAILS)? {
                0 => 0x100,
                n => n as usize,
            };
            at += 2;
            let from = part.get(at..at + 3 * n).ok_or(RAILS)?;
            flat.get_mut(to..to + 3 * n)
                .ok_or(RAILS)?
                .copy_from_slice(from);
            (at, to) = (at + 3 * n, to + 3 * n);
            left = left.wrapping_sub(1);
            if left == 0 {
                break;
            }
        }
        for (c, f) in self.film.iter_mut().zip(flat.chunks_exact(3)) {
            *c = [f[0], f[1], f[2]];
        }
        self.palette = self.film;
        Ok(())
    }

    /// 0x37E40: the shown page copied to the kept one, but for the last
    /// four bytes.
    pub fn keep(&mut self) {
        self.kept.copy(&self.shown, 0x3E7F * 4);
    }

    /// 0x37DF0: the kept page copied to the shown one — all but its last
    /// four bytes (the copy is of 0x3E7F words of four).
    pub fn restore(&mut self) {
        self.shown.copy(&self.kept, 0x3E7F * 4);
    }

    /// 0x4CF80: a sprite at a place given in the code's doubled numbers.
    /// The original has a path of its own for a sprite over each edge
    /// (0x4D077 the left, 0x4D0D5 the right, 0x4D123 the top, 0x4D141 the
    /// bottom); each draws what is inside and nothing else, which is what
    /// this does.
    pub fn sprite(&mut self, to: To, sprites: &Sprites, n: usize, x: i32, y: i32) {
        let Some(s) = sprites.all.get(n) else { return };
        let page = match to {
            To::Shown => &mut self.shown,
            To::Kept => &mut self.kept,
        };
        let (x, y) = (x >> 1, y >> 1);
        let clear = sprites.clear(n);
        for row in 0..s.height {
            for col in 0..s.width {
                let (px, py) = (x + col as i32, y + row as i32);
                let inside = (0..WIDTH as i32).contains(&px) && (0..HEIGHT as i32).contains(&py);
                if inside && s.opaque[row * s.width + col] {
                    let at = py as usize * WIDTH + px as usize;
                    let colour = s.pixels[row * s.width + col];
                    match clear {
                        Some(_) => page.set_letters(at, colour),
                        None => page.set(at, colour),
                    }
                }
            }
        }
        if let Some(clear) = clear {
            page.letter(clear, (x, y));
        }
    }

    /// 0x4165E: the pointer, drawn on the shown page at the mouse. It is
    /// sprite 63 of the bank (0x37674: 0x17A into the table).
    pub fn draw_pointer(&mut self, sprites: &Sprites, (x, y): (u16, u16)) {
        if !self.pointer {
            return;
        }
        self.sprite(To::Shown, sprites, POINTER, x as i32, y as i32);
    }

    /// 0x38F00: how wide a line of words is: each letter's width and the
    /// spacing, up to the line's end.
    pub fn width(sprites: &Sprites, words: impl AsRef<[u8]>, letters: usize, spacing: i32) -> i32 {
        let line = words.as_ref().iter().copied().take_while(|&c| c != 0x0A);
        line.map(|c| sprites.size(letters + c as usize - 0x20).0 + spacing)
            .sum()
    }

    /// 0x38F50: words. `letters` is the sprite of the space of a set of
    /// letters; a letter stands on a line 12 below `y`; a line feed goes
    /// down by `line` (and not back to the left: the next line goes on
    /// where the last one ended).
    #[allow(clippy::too_many_arguments)]
    pub fn words(
        &mut self,
        to: To,
        sprites: &Sprites,
        words: impl AsRef<[u8]>,
        (mut x, mut y): (i32, i32),
        line: i32,
        letters: usize,
        spacing: i32,
    ) {
        for &c in words.as_ref() {
            if c == 0x0A {
                y += line;
                continue;
            }
            let n = letters + (c as usize).saturating_sub(0x20);
            let (w, h) = sprites.size(if c == 0x20 { letters } else { n });
            if c != 0x20 {
                self.sprite(to, sprites, n, x & 0xFFFF, (y + 0xC - h) & 0xFFFF);
            }
            x += w + spacing;
        }
    }
}

/// 0x42AEE: a point, in the code's 640 x 400.
pub(crate) fn point(page: &mut Page, x: i32, y: i32, colour: u8) {
    if (0..0x280).contains(&x) && (0..0x190).contains(&y) {
        page.shown
            .set((y >> 1) as usize * WIDTH + (x >> 1) as usize, colour);
    }
}

/// A line's walk as 0x1B3A0 and 0x29030 both have it: every second point
/// along the longer side, from the end with the smaller number there.
/// `plot` is given the point and whether the walk is along x.
pub(crate) fn walk(from: (i32, i32), to: (i32, i32), mut plot: impl FnMut(i32, i32, bool)) {
    let (dx, dy) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
    let along_x = dx >= dy;
    // (long, short) is (x, y) along x and (y, x) along y.
    let turn = |p: (i32, i32)| if along_x { p } else { (p.1, p.0) };
    let (a, b) = (turn(from), turn(to));
    let (long, short) = if along_x { (dx, dy) } else { (dy, dx) };
    let (start, end) = if a.0 > b.0 { (b, a) } else { (a, b) };
    let step = if start.1 > end.1 { -2 } else { 2 };
    let (mut at, mut err) = (start, 2 * short - long);
    let mut put = |at: (i32, i32)| {
        let (x, y) = turn(at);
        plot(x, y, along_x);
    };
    put(at);
    while at.0 < end.0 {
        at.0 += 2;
        if err < 0 {
            err += 2 * short;
        } else {
            at.1 += step;
            err += 2 * (short - long);
        }
        put(at);
    }
}

/// 0x29030: a line of dashes that move: the colour goes by bit 2 of a
/// count, which runs down a point along x and up a point along y (the
/// first two points share a count).
pub(crate) fn dashes(
    page: &mut Page,
    from: (u16, u16),
    to: (u16, u16),
    colours: (u8, u8),
    count: u16,
) {
    let mut count = count;
    let mut first = true;
    walk(
        (from.0 as i32, from.1 as i32),
        (to.0 as i32, to.1 as i32),
        |x, y, along_x| {
            point(
                page,
                x,
                y,
                if count & 4 != 0 { colours.1 } else { colours.0 },
            );
            if !first {
                count = if along_x {
                    count.wrapping_sub(1)
                } else {
                    count.wrapping_add(1)
                };
            }
            first = false;
        },
    );
}

/// 0x1B3A0: a line.
pub(crate) fn line(page: &mut Page, from: (i16, i16), to: (i16, i16), colour: u8) {
    walk(
        (from.0 as i32, from.1 as i32),
        (to.0 as i32, to.1 as i32),
        |x, y, _| point(page, x, y, colour),
    );
}

/// 0x187A0: a box's four sides.
pub(crate) fn outline(page: &mut Page, a: (i16, i16), b: (i16, i16), colour: u8) {
    line(page, (a.0, a.1), (b.0, a.1), colour);
    line(page, (b.0, a.1), (b.0, b.1), colour);
    line(page, (b.0, b.1), (a.0, b.1), colour);
    line(page, (a.0, b.1), (a.0, a.1), colour);
}

/// 0x423F8: a filled box, in the code's 640 x 400: place and size made
/// even, then half of each on the page. (The original looks whether any
/// of the box is on the screen and then fills all of it; here what is
/// off the page is left out.)
pub(crate) fn fill(page: &mut Page, at: (i32, i32), size: (i32, i32), colour: u8) {
    let (mut x, mut y, mut w, mut h) = (at.0 & !1, at.1 & !1, size.0 & !1, size.1 & !1);
    if w == 0 || h == 0 {
        return;
    }
    if w < 0 {
        w = -w;
        x -= w;
    }
    if h < 0 {
        h = -h;
        y -= h;
    }
    if x >= 0x280 || x + w < 0 || y + h < 0 || y >= 0x190 {
        return;
    }
    for row in (y >> 1)..(y >> 1) + (h >> 1) {
        for col in (x >> 1)..(x >> 1) + (w >> 1) {
            let inside = (0..WIDTH as i32).contains(&col) && (0..HEIGHT as i32).contains(&row);
            if inside {
                page.shown.set(row as usize * WIDTH + col as usize, colour);
            }
        }
    }
}

/// 0x186F0: a sign of `size` x `size` bytes out of a file of them, in a
/// colour, its ground 0, at a place of the page's own 320 x 200.
pub(crate) fn sign(page: &mut Page, signs: &[u8], size: usize, n: u8, colour: u8, at: (u16, u16)) {
    let from = n as usize * size * size;
    // (A sign the file has not got reads other memory in the original.)
    let Some(sign) = signs.get(from..from + size * size) else {
        return;
    };
    for (i, &s) in sign.iter().enumerate() {
        let to = (at.1 as usize + i / size) * WIDTH + at.0 as usize + i % size;
        if to < page.shown.len() {
            page.shown.set(to, if s != 0 { colour } else { 0 });
        }
    }
}

/// A table of 0x22E20's: corners, a number and a key (0 for none), the last
/// one's number standing for nothing.
pub(crate) type Places<const N: usize> = [([u16; 4], u8, u8); N];

/// 0x22E20 with 1, for a click: the last place of the table it is in.
pub(crate) fn under<const N: usize>(places: &Places<N>, at: (u16, u16)) -> u8 {
    let last = places[..N - 1].iter().rfind(|p| inside(at, p.0));
    last.unwrap_or(&places[N - 1]).1
}

/// 0x22E20 with 0: the last place of the table whose key is down; every
/// key of the table is let go.
pub(crate) fn key_down<const N: usize>(places: &Places<N>, keys: &mut [bool; 0x80]) -> u8 {
    let mut id = places[N - 1].1;
    for &(_, n, key) in &places[..N - 1] {
        if key != 0 && keys[key as usize] {
            keys[key as usize] = false;
            id = n;
        }
    }
    id
}

/// Whether a place is within corners, both outside.
pub(crate) fn inside(at: (u16, u16), r: [u16; 4]) -> bool {
    at.0 > r[0] && at.0 < r[2] && at.1 > r[1] && at.1 < r[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sprite of one colour all over.
    fn block(w: usize, h: usize, c: u8) -> Indexed {
        let mut s = Indexed::new(w, h);
        for y in 0..h {
            for x in 0..w {
                s.set(x, y, c);
            }
        }
        s
    }

    fn page() -> Page {
        Page::blank()
    }

    /// Where a page is not 0: (x, y, colour).
    fn drawn(p: &[u8]) -> Vec<(usize, usize, u8)> {
        let at = |i: usize| (i % WIDTH, i / WIDTH, p[i]);
        (0..p.len()).filter(|&i| p[i] != 0).map(at).collect()
    }

    #[test]
    fn a_sprite_is_drawn_at_half_its_place_and_cut_at_the_edges() {
        let sprites = Sprites::of(vec![block(2, 2, 7)]);
        let mut p = page();
        // (21, 9) is (10, 4) on the page: odd numbers lose their half.
        p.sprite(To::Shown, &sprites, 0, 21, 9);
        assert_eq!(
            drawn(&p.shown),
            [(10, 4, 7), (11, 4, 7), (10, 5, 7), (11, 5, 7)]
        );
        assert!(drawn(&p.kept).is_empty());
        // Over the right and bottom edges only the corner is left; a
        // sprite that is not there draws nothing.
        let mut p = page();
        p.sprite(To::Kept, &sprites, 0, 638, 398);
        p.sprite(To::Kept, &sprites, 1, 0, 0);
        assert_eq!(drawn(&p.kept), [(319, 199, 7)]);
        // Over the left and top edges.
        let mut p = page();
        p.sprite(To::Shown, &sprites, 0, -2, -2);
        assert_eq!(drawn(&p.shown), [(0, 0, 7)]);
    }

    #[test]
    fn the_copy_of_the_kept_page_leaves_the_last_four_bytes() {
        let mut p = page();
        p.shown.fill(0..WIDTH * HEIGHT, 9);
        p.restore();
        // 64000 - 4 bytes are the kept page's again: x 316 to 319 of the
        // last row are not.
        assert_eq!(
            drawn(&p.shown),
            [(316, 199, 9), (317, 199, 9), (318, 199, 9), (319, 199, 9)]
        );
    }

    #[test]
    fn words_are_letters_side_by_side_on_a_line() {
        // A set of letters from sprite 1: the space 3 wide, '!' 2 wide and
        // 3 high, '"' 1 wide and 1 high (6, 4 and 2 as the code has them).
        let sprites = Sprites::of(vec![
            block(1, 1, 1),
            block(3, 1, 2),
            block(2, 3, 3),
            block(1, 1, 4),
        ]);
        // Widths with a spacing of -2: (4 - 2) + (6 - 2) + (2 - 2); a line
        // feed ends the measuring.
        assert_eq!(Page::width(&sprites, "! \"", 1, -2), 6);
        assert_eq!(Page::width(&sprites, "!\n!!", 1, -2), 2);
        let mut p = page();
        p.words(To::Shown, &sprites, "! \"\n\"", (20, 10), 8, 1, -2);
        // '!' at x 20, its foot on y 10 + 12: top at 22 - 6 = 16, the page's
        // (10, 8). The space draws nothing and moves on 4 to x 26; '"' at
        // 26, top at 22 - 2 = 20: (13, 10). Then x is 26 + 0, and the line
        // feed only goes down 8: '"' at (13, 14).
        assert_eq!(
            drawn(&p.shown),
            [
                (10, 8, 3),
                (11, 8, 3),
                (10, 9, 3),
                (11, 9, 3),
                (10, 10, 3),
                (11, 10, 3),
                (13, 10, 4),
                (13, 14, 4)
            ]
        );
    }
}
