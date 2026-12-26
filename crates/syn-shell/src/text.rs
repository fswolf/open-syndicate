//! Letters for the options overlay: the Inter typeface, made into pixels
//! by `fontdue`. (The game's own letters are `syn_formats::font`; these
//! are for what is not the game's.)

use std::cell::RefCell;
use std::collections::HashMap;

/// A glyph at a size: its place against the pen and its coverage, a byte
/// a pixel.
type Glyph = (fontdue::Metrics, Vec<u8>);

pub struct Font {
    font: fontdue::Font,
    made: RefCell<HashMap<(char, u32), Glyph>>,
}

/// `over` of 255 of a colour laid on another.
pub fn mix(under: u32, colour: u32, over: u32) -> u32 {
    let lane = |mask: u32| (((under & mask) * (255 - over) + (colour & mask) * over) / 255) & mask;
    lane(0xFF0000) | lane(0x00FF00) | lane(0x0000FF)
}

impl Default for Font {
    fn default() -> Font {
        Font::new()
    }
}

impl Font {
    pub fn new() -> Font {
        let bytes = include_bytes!("../assets/Inter-Medium.otf") as &[u8];
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default());
        Font {
            font: font.expect("the font built into the program"),
            made: RefCell::default(),
        }
    }

    fn glyph<R>(&self, c: char, px: f32, with: impl FnOnce(&Glyph) -> R) -> R {
        let mut made = self.made.borrow_mut();
        let key = (c, px.to_bits());
        with(
            made.entry(key)
                .or_insert_with(|| self.font.rasterize(c, px)),
        )
    }

    /// How wide words are at a size, in pixels.
    pub fn width(&self, words: &str, px: f32) -> f32 {
        words
            .chars()
            .map(|c| self.glyph(c, px, |g| g.0.advance_width))
            .sum()
    }

    /// Words written into a picture of `w` pixels a row: their left end at
    /// `x`, their base line at `y`.
    pub fn write(
        &self,
        buf: &mut [u32],
        w: usize,
        (x, y): (f32, f32),
        px: f32,
        colour: u32,
        words: &str,
    ) {
        let h = buf.len() / w.max(1);
        let mut pen = x;
        for c in words.chars() {
            self.glyph(c, px, |(m, cover)| {
                let left = pen.round() as isize + m.xmin as isize;
                let top = y.round() as isize - m.ymin as isize - m.height as isize;
                for (i, &a) in cover.iter().enumerate() {
                    let (gx, gy) = (left + (i % m.width) as isize, top + (i / m.width) as isize);
                    if a != 0 && gx >= 0 && gy >= 0 && (gx as usize) < w && (gy as usize) < h {
                        let at = gy as usize * w + gx as usize;
                        buf[at] = mix(buf[at], colour, a as u32);
                    }
                }
                pen += m.advance_width;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_written_where_asked() {
        let f = Font::new();
        let (w, h) = (200, 40);
        let mut buf = vec![0u32; w * h];
        f.write(&mut buf, w, (10.0, 30.0), 24.0, 0xFFFFFF, "Options");
        let lit: Vec<(usize, usize)> = (0..w * h)
            .filter(|&i| buf[i] != 0)
            .map(|i| (i % w, i / w))
            .collect();
        // Capitals of a 24-pixel font stand some 17 pixels above the base
        // line; nothing of "Options" but the p's tail goes below it.
        let (x0, x1) = (
            lit.iter().map(|p| p.0).min().unwrap(),
            lit.iter().map(|p| p.0).max().unwrap(),
        );
        let (y0, y1) = (
            lit.iter().map(|p| p.1).min().unwrap(),
            lit.iter().map(|p| p.1).max().unwrap(),
        );
        assert!((10..=13).contains(&x0), "{x0}");
        assert!(
            (11..=15).contains(&y0) && (33..=37).contains(&y1),
            "{y0} {y1}"
        );
        let width = f.width("Options", 24.0);
        assert!((x1 as f32 - (10.0 + width)).abs() < 3.0, "{x1} {width}");
        // Twice the size is twice as wide; no words, no width.
        assert!((f.width("Options", 48.0) - 2.0 * width).abs() < 0.01);
        assert_eq!(f.width("", 24.0), 0.0);
        // Writing off the picture's edges is cut, not a panic.
        f.write(&mut buf, w, (-20.0, 5.0), 24.0, 0xFFFFFF, "Options");
        f.write(&mut buf, w, (190.0, 45.0), 24.0, 0xFFFFFF, "Options");
    }

    #[test]
    fn a_colour_laid_on_another() {
        assert_eq!(mix(0x102030, 0xFFFFFF, 0), 0x102030);
        assert_eq!(mix(0x102030, 0xFFFFFF, 255), 0xFFFFFF);
        // 51 of 255 is a fifth of the way.
        assert_eq!(mix(0x000000, 0xFF8040, 51), 0x33190C);
    }
}
