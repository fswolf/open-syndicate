//! Unit tests of the panel's painting; expectations from 0x4276B (the
//! filled box), 0x41E2D (the upright line) and the jump table 0x2F784.

use crate::{
    panel::{paint, paint_in, weapon_picture, Art, Draw},
    testing::flat,
};
use syn_formats::{
    anim::AnimSet,
    font::PanelFont,
    image::Indexed,
    sprite::{Encoding, SpriteBank},
};

fn painted(pieces: &[Draw]) -> Vec<(usize, usize, u8)> {
    let w = flat(vec![]);
    let anims = AnimSet {
        elements: vec![],
        frames: vec![],
        anims: vec![],
    };
    let bank = SpriteBank::new(&[0; 6], vec![], Encoding::Planar8).unwrap();
    let mut p = Indexed::new(8, 8);
    let font = PanelFont::new(vec![0; 160 * 64]).unwrap();
    let art = Art {
        anims: &anims,
        bank: &bank,
        font: &font,
    };
    paint(&mut p, pieces, &w, &[], art).unwrap();
    (0..64)
        .filter(|&i| p.opaque[i])
        .map(|i| (i % 8, i / 8, p.pixels[i]))
        .collect()
}

#[test]
fn boxes_and_lines() {
    // A width below 0 runs to the left of x; a height below 0 up from y.
    let b = |x, y, w, h| Draw::Rect {
        x,
        y,
        w,
        h,
        colour: 7,
    };
    assert_eq!(
        painted(&[b(5, 1, -3, 2)]),
        [
            (2, 1, 7),
            (3, 1, 7),
            (4, 1, 7),
            (2, 2, 7),
            (3, 2, 7),
            (4, 2, 7)
        ]
    );
    assert_eq!(painted(&[b(1, 3, 1, -2)]), [(1, 1, 7), (1, 2, 7)]);
    // Nothing for a width or a height of 0; what lies outside is left off.
    assert_eq!(painted(&[b(1, 1, 0, 5), b(1, 1, 5, 0)]), []);
    assert_eq!(painted(&[b(6, 7, 9, 9)]), [(6, 7, 7), (7, 7, 7)]);
    // A line has both its ends.
    let line = Draw::Upright {
        x: 1,
        y: 2,
        to: 4,
        colour: 3,
    };
    assert_eq!(painted(&[line]), [(1, 2, 3), (1, 3, 3), (1, 4, 3)]);
}

#[test]
fn the_weapon_boxes_pictures() {
    assert_eq!([1, 2, 12].map(weapon_picture), [0x4B, 0x4F, 0x77]);
    assert_eq!(
        [13, 14, 15, 16].map(weapon_picture),
        [0x83, 0x83, 0x83, 0x87]
    );
    assert_eq!(
        [17, 18, 19, 0, 20].map(weapon_picture),
        [0x8B, 0x8B, 0x8B, 0x49, 0x49]
    );
}

#[test]
fn lines_across_spots_and_rings() {
    // A line across from x to `to`, both drawn (0x41EEE).
    let across = |x, to| Draw::Across {
        x,
        to,
        y: 2,
        colour: 5,
    };
    assert_eq!(painted(&[across(1, 3)]), [(1, 2, 5), (2, 2, 5), (3, 2, 5)]);
    // The other way round the routine swaps x with `to` + 1 and leaves the
    // new end out: from 3 back to 1 is the one pixel at 2.
    assert_eq!(painted(&[across(3, 1)]), [(2, 2, 5)]);
    assert_eq!(painted(&[across(6, 20)]), [(6, 2, 5), (7, 2, 5)]);
    // A spot of size 2: rows of 1, 3, 1 (0x1B621). Size 3: 3, 5, 5, 5, 3.
    let spot = |size| Draw::Spot {
        x: 3,
        y: 3,
        size,
        colour: 9,
    };
    let at = |v: &[(usize, usize)]| v.iter().map(|&(x, y)| (x, y, 9)).collect::<Vec<_>>();
    assert_eq!(
        painted(&[spot(2)]),
        at(&[(3, 2), (2, 3), (3, 3), (4, 3), (3, 4)])
    );
    // Sizes below 2 are 2.
    assert_eq!(painted(&[spot(0)]), painted(&[spot(2)]));
    let three = painted(&[spot(3)]);
    assert_eq!(three.len(), 21);
    assert_eq!(three[..3], at(&[(2, 1), (3, 1), (4, 1)])[..]);
    assert_eq!(
        three[3..8],
        at(&[(1, 2), (2, 2), (3, 2), (4, 2), (5, 2)])[..]
    );
    // Size 4 is 7 wide in the middle: rows of 3, 5, 7, 7, 7, 5, 3.
    assert_eq!(painted(&[spot(4)]).len(), 37);
    // A ring (0x1BBD0) of radius 2 about (4, 4): the four points 2 away
    // along the axes, then the eight a knight's move away. Radius 1: the
    // four neighbours. Radius 0: the middle.
    let ring = |r| Draw::Ring {
        x: 4,
        y: 4,
        r,
        colour: 9,
    };
    assert_eq!(
        painted(&[ring(2)]),
        at(&[
            (3, 2),
            (4, 2),
            (5, 2),
            (2, 3),
            (6, 3),
            (2, 4),
            (6, 4),
            (2, 5),
            (6, 5),
            (3, 6),
            (4, 6),
            (5, 6)
        ])
    );
    assert_eq!(painted(&[ring(1)]), at(&[(4, 3), (3, 4), (5, 4), (4, 5)]));
    assert_eq!(painted(&[ring(0)]), at(&[(4, 4)]));
    assert_eq!(painted(&[ring(-1)]), []);
    // Radius 3: (0, 3) and (1, 3) each way, then the corners (2, 2).
    assert_eq!(painted(&[ring(3)]).len(), 4 + 8 + 4);
}

#[test]
fn a_window_and_letters() {
    let w = flat(vec![]);
    let anims = AnimSet {
        elements: vec![],
        frames: vec![],
        anims: vec![],
    };
    let bank = SpriteBank::new(&[0; 6], vec![], Encoding::Planar8).unwrap();
    // 'A' in set 1: its first row all of colour 1 (plane 0), its second
    // the two left pixels of colour 8 (plane 3).
    let mut data = vec![0u8; 2 * 160 * 64];
    let a = (160 + 0x21) * 64;
    data[a] = 0xFF;
    data[a + 4 + 3] = 0xC0;
    let font = PanelFont::new(data).unwrap();
    let art = Art {
        anims: &anims,
        bank: &bank,
        font: &font,
    };
    let seen = |p: &Indexed| -> Vec<(usize, usize, u8)> {
        (0..p.width * p.height)
            .filter(|&i| p.opaque[i])
            .map(|i| (i % p.width, i / p.width, p.pixels[i]))
            .collect()
    };
    // In a window at (2, 2), 4 x 4: places count from its corner and the
    // drawing stops at its edges.
    let mut p = Indexed::new(8, 8);
    let pieces = [
        Draw::Rect {
            x: -1,
            y: -1,
            w: 3,
            h: 3,
            colour: 7,
        },
        Draw::Across {
            x: 0,
            to: 10,
            y: 3,
            colour: 5,
        },
    ];
    paint_in(&mut p, (2, 2, 4, 4), &pieces, &w, &[], art).unwrap();
    assert_eq!(
        seen(&p),
        [
            (2, 2, 7),
            (3, 2, 7),
            (2, 3, 7),
            (3, 3, 7),
            (2, 5, 5),
            (3, 5, 5),
            (4, 5, 5),
            (5, 5, 5)
        ]
    );
    // Letters: to the first 0; each starts on a multiple of 8 across and
    // fills its 8 x 12 whatever was there.
    let mut p = Indexed::new(16, 14);
    let filled = Draw::Rect {
        x: 0,
        y: 0,
        w: 16,
        h: 14,
        colour: 3,
    };
    let mut text = [0u8; 16];
    text[..2].copy_from_slice(b"AA");
    let said = Draw::Text {
        text,
        x: 5,
        y: 1,
        set: 1,
    };
    paint(&mut p, &[filled, said], &w, &[], art).unwrap();
    let px = |x: usize, y: usize| p.pixels[y * 16 + x];
    assert!((0..16).all(|x| px(x, 0) == 3 && px(x, 1) == 1 && px(x, 13) == 3));
    assert_eq!([px(0, 2), px(1, 2), px(2, 2)], [8, 8, 0]);
    assert_eq!([px(8, 2), px(9, 2), px(10, 2)], [8, 8, 0]);
    assert!((3..13).all(|y| (0..16).all(|x| px(x, y) == 0)));
    // A set the file does not have: nothing drawn.
    let mut p = Indexed::new(16, 14);
    let none = Draw::Text {
        text,
        x: 0,
        y: 0,
        set: 2,
    };
    paint(&mut p, &[none], &w, &[], art).unwrap();
    assert!(seen(&p).is_empty());
}
