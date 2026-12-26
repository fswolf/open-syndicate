//! The screens' letters drawn anew (`syn_engine::letters`) at twice the detail of the page: for
//! whoever chooses to read them so (**not the original's**).
//!
//! A letter of the bank is ink with a rim round it, a dot wide, of a darker colour. Where its ink
//! is, there goes the new one's, as wide and as high, with a rim of its own, in its two colours.

use syn_engine::letters::{letter, Ink, Strokes};
use syn_formats::image::Indexed;

/// How many letters a set has, from the blank on.
const LETTERS: usize = 0x89;

/// The colours of ink and rim: what is lit, what is not, and the captions of the film.
const COLOURS: [(u8, u8); 3] = [(0xFC, 0x12), (0x58, 0x19), (0xFD, 0xFC)];

/// No dot of a letter's.
pub const NONE: u16 = 0xFFFF;

/// A letter's colours, row by row, twice as many each way as its sprite has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clear {
    pub wide: usize,
    pub dots: Vec<u16>,
}

/// The letters of a bank of sprites whose sets begin at these; `None` for whatever is not one.
pub fn letters(sprites: &[Indexed], sets: &[usize]) -> Vec<Option<Clear>> {
    let mut out = vec![None; sprites.len()];
    for &first in sets {
        // H tells how high the letters are, and how thick strokes can be.
        let Some(h) = sprites.get(first + (b'H' - b' ') as usize).and_then(old) else {
            continue;
        };
        let strokes = Strokes::of(2 * h.ink.wide, 2 * h.ink.high);
        for n in 1..LETTERS.min(sprites.len().saturating_sub(first)) {
            out[first + n] = anew(&sprites[first + n], (n + 0x20) as u8, strokes);
        }
    }
    out
}

/// A letter as it is in the bank.
struct Old {
    /// Its ink, cut out, and where that was.
    ink: Ink,
    at: (usize, usize),
    colours: (u8, u8),
}

/// `None` for a sprite that is no letter: where a set has none there is an empty box or a stray
/// dot or two, without a rim.
fn old(s: &Indexed) -> Option<Old> {
    let count = |colour: u8| {
        let dots = s.pixels.iter().zip(&s.opaque);
        dots.filter(|(&p, &there)| there && p == colour).count()
    };
    let of = |&&(ink, rim): &&(u8, u8)| count(ink) > 0 && count(rim) >= 4;
    let colours = *COLOURS.iter().find(of)?;
    let dots = s.pixels.iter().zip(&s.opaque);
    let whole = Ink {
        wide: s.width,
        high: s.height,
        dots: dots.map(|(&p, &there)| there && p == colours.0).collect(),
    };
    let (ink, at) = whole.cut_out()?;
    Some(Old { ink, at, colours })
}

fn anew(s: &Indexed, c: u8, strokes: Strokes) -> Option<Clear> {
    let Old { ink, at, colours } = old(s)?;
    let (wide, high) = (2 * ink.wide, 2 * ink.high);
    // An accent may have half of the rim above it: there is not much room for one. And the plus,
    // three dots high in all, half of it on either side, for strokes as thick as the letters'.
    let above = ((c >= 0x80 || c == b'+') && at.1 > 0) as usize;
    let below = (c == b'+') as usize;
    let (new, top) = match letter(c, wide, high + above + below, strokes) {
        Some(new) => (new, 2 * at.1 - above),
        None => (ink.twice(), 2 * at.1),
    };
    // The rim is as wide as it was, two of these dots, and its corners round.
    const RIM: i32 = 2;
    let round = |x: i32, y: i32| {
        let near = (-RIM..=RIM).flat_map(|dy| (-RIM..=RIM).map(move |dx| (dx, dy)));
        near.filter(|(dx, dy)| dx.abs() + dy.abs() <= RIM + 1)
            .any(|(dx, dy)| new.at(x + dx, y + dy))
    };
    let left = 2 * at.0 as i32;
    let place = |n: usize| {
        let (x, y) = (n % (2 * s.width), n / (2 * s.width));
        (x as i32 - left, y as i32 - top as i32)
    };
    let dots = (0..4 * s.width * s.height).map(place).map(|(x, y)| {
        if new.at(x, y) {
            colours.0 as u16
        } else if round(x, y) {
            colours.1 as u16
        } else {
            NONE
        }
    });
    Some(Clear {
        wide: 2 * s.width,
        dots: dots.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sprite from rows: `#` ink, `,` rim, `o` a stray dot, `.` nothing.
    fn sprite(rows: &[&str]) -> Indexed {
        let mut s = Indexed::new(rows[0].len(), rows.len());
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                match c {
                    b'#' => s.set(x, y, 0xFC),
                    b',' => s.set(x, y, 0x12),
                    b'o' => s.set(x, y, 44),
                    _ => {}
                }
            }
        }
        s
    }

    /// The bank's H, five wide in ink and as high: an odd one, for a W.
    const H: [&str; 7] = [
        ".,,.,,.", ",##,##,", ",##,##,", ",#####,", ",##,##,", ",##,##,", ".,,.,,.",
    ];

    fn set(c: u8, letter: &[&str]) -> Vec<Option<Clear>> {
        let nothing = Indexed::new(1, 1);
        let mut all = vec![nothing; 3 + LETTERS];
        all[3 + (b'H' - b' ') as usize] = sprite(&H);
        all[3 + (c - b' ') as usize] = sprite(letter);
        letters(&all, &[3])
    }

    fn rows(c: &Clear) -> Vec<String> {
        let sign = |&d: &u16| match d {
            0xFC => '#',
            0x12 => ',',
            NONE => '.',
            _ => '?',
        };
        let lines = c.dots.chunks(c.wide);
        lines.map(|l| l.iter().map(sign).collect()).collect()
    }

    #[test]
    fn a_letter_is_drawn_where_its_ink_was_with_a_rim_of_its_own() {
        let all = set(b'H', &H);
        // 14 x 14, ink from (2, 2), 10 x 10: sides 3 wide, the bar 2 high in the middle.
        let h = rows(all[3 + 40].as_ref().unwrap());
        assert_eq!(h.len(), 14);
        assert_eq!(h[2], ",,###,,,,###,,");
        assert_eq!(h[6], ",,##########,,");
        assert_eq!(h[7], ",,##########,,");
        assert_eq!(h[11], h[2]);
        // The rim: two dots, its corners off.
        assert_eq!(h[0], ".,,,,,..,,,,,.");
        assert_eq!(h[1], ",,,,,,,,,,,,,,");
        // The others are none.
        assert_eq!(all.iter().filter(|c| c.is_some()).count(), 1);
    }

    #[test]
    fn a_sign_keeps_its_shape_and_loses_its_stray_dots() {
        let all = set(b'-', &["......", ".,,,,.", ",####,", ".,,,,.", "...o.."]);
        let dash = rows(all[3 + 13].as_ref().unwrap());
        assert_eq!(dash[4], ",,########,,");
        assert_eq!(dash[5], dash[4]);
        assert_eq!(dash[2], ".,,,,,,,,,,.");
        assert!(dash[8..].iter().all(|r| r == "............"), "{dash:?}");
    }

    #[test]
    fn the_plus_is_higher_than_it_was() {
        // As the bank has it: five dots by three.
        let plus = [
            "...,...", ".,,#,,.", ",#####,", ".,,#,,.", "...,...", ".....,.",
        ];
        let all = set(b'+', &plus);
        let now = rows(all[3 + 11].as_ref().unwrap());
        assert_eq!((now.len(), now[0].len()), (12, 14));
        let ink = |r: &String| r.replace(',', ".");
        let now: Vec<_> = now.iter().map(ink).collect();
        let (arm, bar) = ("......###.....", "...#########..");
        assert_eq!(now[1..9], [arm, arm, arm, bar, bar, arm, arm, arm]);
        assert!([0, 9, 10, 11].iter().all(|&y| !now[y].contains('#')));
    }

    #[test]
    fn an_empty_box_is_no_letter() {
        assert!(set(b'a', &["####", "#..#", "####"])[3 + 65].is_none());
        // Nor is there a set without its H.
        assert_eq!(letters(&[sprite(&H)], &[0]), [None]);
    }
}
