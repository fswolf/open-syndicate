//! Unit tests of the port's own letters.

use super::*;

/// The sizes there are: an H's width and height in the lists, the screens' own, the film's
/// captions, the main menu, the titles; and in the panel.
const SETS: [(usize, usize); 6] = [(6, 10), (10, 10), (8, 10), (14, 14), (22, 20), (7, 7)];

const PLAIN: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// Every letter that has an accent here.
fn with_accents() -> impl Iterator<Item = u8> {
    (0x80..=0xFF).filter(|&c| accented(c).is_some())
}

fn rows(ink: &Ink) -> Vec<String> {
    let line = |l: &[bool]| l.iter().map(|&d| if d { '#' } else { '.' }).collect();
    ink.dots.chunks(ink.wide).map(line).collect()
}

#[test]
fn a_letter_as_it_is_meant() {
    let s = Strokes::of(10, 10);
    assert_eq!((s.upright, s.level, s.high), (3, 2, 10));
    let n = letter(b'N', 12, 10, s).unwrap();
    assert_eq!(
        rows(&n),
        [
            "###......###",
            "####.....###",
            "#####....###",
            "######...###",
            "###.###..###",
            "###..###.###",
            "###...######",
            "###....#####",
            "###.....####",
            "###......###",
        ]
    );
    let b = letter(b'B', 10, 10, s).unwrap();
    assert_eq!(
        rows(&b),
        [
            "########..",
            "#########.",
            "###....###",
            "###....###",
            "#########.",
            "#########.",
            "###....###",
            "###....###",
            "#########.",
            "########..",
        ]
    );
    // The plus is as thick, and even on both sides.
    let plus = letter(b'+', 10, 8, s).unwrap();
    let (arm, bar) = ("....###...", ".#########");
    assert_eq!(rows(&plus), [arm, arm, arm, bar, bar, arm, arm, arm]);
    // An accent has two rows and a gap; the letter under it stays as high as the others if it
    // can, and is lower if it cannot.
    let e = letter(0x82, 10, 13, s).unwrap();
    assert_eq!(
        rows(&e)[..4],
        ["....###...", "..###.....", "..........", "..########"]
    );
    let plain = letter(b'E', 10, 10, s).unwrap();
    assert_eq!(rows(&e)[3..], rows(&plain));
    let low = letter(0x82, 10, 11, s).unwrap();
    assert_eq!(rows(&low)[3..], rows(&letter(b'E', 10, 8, s).unwrap()));
}

#[test]
fn every_letter_fills_its_box_and_is_like_no_other() {
    for (wide, high) in SETS {
        let s = Strokes::of(wide, high);
        let mut all: Vec<(u8, Ink)> = Vec::new();
        for &c in PLAIN {
            let ink = letter(c, wide, high, s).unwrap();
            // As wide and as high as it was asked to be, so that words stay where they are.
            let (cut, at) = ink.cut_out().unwrap();
            assert_eq!((cut.high, at.1), (high, 0), "{} {wide}x{high}", c as char);
            let narrow = b"1I".contains(&c);
            assert!(narrow || cut.wide == wide, "{} {wide}x{high}", c as char);
            if c == b'V' {
                // The two that are the likeliest to be taken for each other: at the foot one
                // is wide and the other is not.
                let foot = |ink: &Ink| ink.dots[(high - 1) * wide..].iter().filter(|&&d| d).count();
                let u = letter(b'U', wide, high, s).unwrap();
                assert!(foot(&u) >= foot(&ink) + 2, "{wide}x{high}");
            }
            for (other, was) in &all {
                // (O and 0 are the same in the original's sets, too.)
                let same = (*other, c) == (b'O', b'0');
                let apart = was.dots.iter().zip(&ink.dots).filter(|(a, b)| a != b);
                assert!(same || apart.count() >= 2, "{other} {c} {wide}x{high}");
            }
            all.push((c, ink));
        }
    }
}

#[test]
fn an_accent_is_told_from_the_others_on_its_letter() {
    for (wide, high) in SETS {
        let s = Strokes::of(wide, high);
        let more = s.level.clamp(2, 3) + 1;
        let all: Vec<_> = with_accents()
            .map(|c| {
                (
                    accented(c).unwrap(),
                    letter(c, wide, high + more, s).unwrap(),
                )
            })
            .collect();
        for ((base, accent), ink) in &all {
            assert_eq!((ink.wide, ink.high), (wide, high + more));
            if *accent != Accent::Cedilla {
                // Its letter as it always is, an empty row over it, and something over that.
                let plain = letter(*base, wide, high, s).unwrap();
                assert!(ink.dots[more * wide..] == plain.dots);
                let over = &ink.dots[..more * wide];
                assert!(over[(more - 1) * wide..].iter().all(|d| !d));
                assert!(over.iter().any(|&d| d));
            }
            for (other, was) in &all {
                assert!(
                    *other == (*base, *accent) || was != ink,
                    "{other:?} {base} {accent:?}"
                );
            }
        }
    }
}

#[test]
fn whatever_the_box_nothing_is_drawn_outside_it() {
    for wide in 0..30 {
        for high in 0..30 {
            let s = Strokes::of(wide, high);
            for c in 0..=0xFF {
                if let Some(ink) = letter(c, wide, high, s) {
                    assert_eq!(ink.dots.len(), wide * high);
                }
            }
        }
    }
    assert_eq!(letter(b'!', 10, 10, Strokes::of(10, 10)), None);
    assert_eq!(letter(b'a', 10, 10, Strokes::of(10, 10)), None);
    assert_eq!(letter(b'E', 10, 4, Strokes::of(10, 10)), None);
}

#[test]
fn twice_the_detail_makes_steps_slopes() {
    let of = |rows: &[&str]| Ink {
        wide: rows[0].len(),
        high: rows.len(),
        dots: rows.concat().bytes().map(|b| b == b'#').collect(),
    };
    // A block stays one; a stair is filled in and cut off at its corners.
    assert_eq!(rows(&of(&["##", "##"]).twice())[1], "####");
    let stair = of(&["..#", ".#.", "#.."]).twice();
    assert_eq!(
        rows(&stair),
        ["....##", "...###", "..###.", ".###..", "###...", "##...."]
    );
    // Where two strokes meet nothing is filled in: a plus is one, in either size, and so is a
    // corner on its inner side. (Its outer one is cut.)
    let plus = of(&["..#..", "#####", "..#.."]).twice();
    let (arm, bar) = ("....##....", "##########");
    assert_eq!(rows(&plus), [arm, arm, bar, bar, arm, arm]);
    let corner = of(&["#..", "#..", "###"]).twice();
    let up = "##....";
    assert_eq!(rows(&corner), [up, up, up, up, "######", ".#####"]);
}

#[test]
fn the_panels_letters_keep_their_place_ground_and_colours() {
    // Two sets: ink 14 on a pattern of 8s, and ink 0 on 11, which is also the first row's.
    let mut font = PanelFont::new(vec![0; 2 * 160 * 64]).unwrap();
    let of = |dot: fn(usize, usize) -> u8| -> Rows {
        std::array::from_fn(|y| std::array::from_fn(|x| dot(x, y)))
    };
    let blank = [
        of(|x, y| if (x + y) % 2 == 0 { 8 } else { 0 }),
        of(|_, y| if y == 0 { 0 } else { 11 }),
    ];
    let inks = [14, 0];
    let wide = |rows: &[&str], set: usize| {
        let mut out = blank[set];
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                if b == b'#' {
                    out[y + 3][x] = inks[set];
                }
            }
        }
        out
    };
    const H: [&str; 7] = [
        "##...##", "##...##", "##...##", "#######", "##...##", "##...##", "##...##",
    ];
    // The original's N; a sign.
    const N: [&str; 7] = [
        ".###...", "##.##..", "##..##.", "##...##", "##...##", "##...##", "##...##",
    ];
    const SIGN: [&str; 3] = ["...##..", "...##..", "...##.."];
    for (set, blank) in blank.iter().enumerate() {
        font.set_letter(set, b' ', blank);
        font.set_letter(set, b'H', &wide(&H, set));
        font.set_letter(set, b'N', &wide(&N, set));
        font.set_letter(set, b'!', &wide(&SIGN, set));
        // (One the set has not got.)
        font.set_letter(set, b'Q', blank);
    }
    let clear = panel(&font);
    for (set, blank) in blank.iter().enumerate() {
        let n = [
            "##...##", "###..##", "####.##", "##.####", "##.####", "##..###", "##...##",
        ];
        let now = clear.letter(set, b'N').unwrap();
        assert_eq!(now, wide(&n, set), "{set}");
        assert_ne!(clear.letter(set, b'N'), font.letter(set, b'N'));
        // Round it the ground is as it was, and the signs and what is not there are.
        for y in [0, 1, 2, 10, 11] {
            assert_eq!(now[y], blank[y]);
        }
        for c in *b" !Q" {
            assert_eq!(clear.letter(set, c), font.letter(set, c));
        }
    }
}
