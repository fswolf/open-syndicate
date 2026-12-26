//! Unit tests of `pick`; expectations worked out by hand from 0x11EA0 and
//! 0x4A336. The world is flat: one tile in the lowest layer of every column.

use crate::{
    orders_tests::gun,
    pick::{of_screen, Over, Picker, Pointed, Shapes},
    testing::{car, ped, FLOOR},
    thing::{flag, Thing},
    World,
};
use syn_formats::anim::{AnimSet, Element, Frame};

/// Every piece drawn at every pixel, but the pieces named.
struct But(&'static [usize]);

impl Shapes for But {
    fn drawn(&self, _: u8, piece: usize, _: usize, _: usize) -> bool {
        !self.0.contains(&piece)
    }
}

fn flat(kind: u8) -> World {
    World::synthetic(move |_, _| kind, vec![])
}

fn point(kind: u8, clear: &'static [usize], at: (i16, i16, u16, u16)) -> (Pointed, u16) {
    let w = flat(kind);
    let mut p = Picker {
        piece: 2,
        ground: 9,
    };
    (p.point(at, &w.surface, &But(clear)), p.piece)
}

#[test]
fn the_screen_in_map_units() {
    // (265 - 128) >> 1 = 68; (150 x 16 + 290 + 68) x 8 and (76 x 16 + 290 -
    // 68) x 8; the pixel within a piece is 137 & 31 and 290 & 15.
    assert_eq!(of_screen((150, 76), (265, 290)), (22064, 11504, 9, 2));
    // Left of the panel's edge the halving rounds down, as `sar` does.
    assert_eq!(of_screen((0, 0), (0x7F, 0)), (-8, 8, 31, 0));
}

#[test]
fn the_four_quarters_of_a_tile() {
    let at = |x, y, z| (x, y, z);
    // x within the tile below y, their sum below 256: the tile under the
    // pixel, its upper left piece. The pixel (24, 12) of that piece is 8
    // left of the picture's middle: (-8 + 24) x 4 and (24 + 8) x 4 on.
    let (got, piece) = point(FLOOR, &[], (0x4040, 0x4090, 24, 12));
    assert_eq!(
        (got.at, piece, got.ground),
        (at(0x4040, 0x4080, 0x80), 0, 3)
    );
    // x at or above y, the sum below 256: the same tile, upper right piece.
    let (got, piece) = point(FLOOR, &[], (0x4090, 0x4040, 8, 4));
    assert_eq!((got.at, piece), (at(0x4040, 0x4000, 0x80), 3));
    // The sum 256 or more, x below y: the next row's tile, upper right.
    let (got, piece) = point(FLOOR, &[], (0x4090, 0x40C0, 8, 4));
    assert_eq!((got.at, piece), (at(0x4040, 0x4100, 0x80), 3));
    // The sum 256 or more, x at or above y: the next column's, upper left:
    // (8 - 32 + 8) x 4 = -64 and (8 - 8 + 32) x 4 = 128.
    let (got, piece) = point(FLOOR, &[], (0x40C0, 0x4090, 8, 4));
    assert_eq!((got.at, piece), (at(0x40C0, 0x4080, 0x80), 0));
}

#[test]
fn the_next_tile_behind() {
    // The upper left piece clear at the pixel: the middle right piece of the
    // tile one column back is tried next — and gives the same place on the
    // ground: 0x3F00 + (24 + 2 x 28) x 4, 0x4000 + (2 x 28 - 24) x 4.
    let (got, piece) = point(FLOOR, &[0], (0x4040, 0x4090, 24, 12));
    assert_eq!((got.at, piece), ((0x4040, 0x4080, 0x80), 4));
    // Then the lower left piece of the tile a row and a column back.
    let (got, piece) = point(FLOOR, &[0, 4], (0x4040, 0x4090, 24, 12));
    assert_eq!((got.at, piece), ((0x4040, 0x4080, 0x80), 2));
}

#[test]
fn nothing_found() {
    // The result is 0: column 0 of row 0, the lowest layer — and the piece
    // word keeps what it had (2: 32 left, 32 down), which is used all the
    // same: (-8 + 2 x 44) x 4 and (2 x 44 + 8) x 4.
    let (got, piece) = point(FLOOR, &[0, 1, 2, 3, 4, 5], (0x4040, 0x4090, 24, 12));
    assert_eq!((got.at, piece, got.ground), ((320, 384, 0x80), 2, 3));
    // At the map's first column the columns before it are passed over.
    let (got, _) = point(FLOOR, &[0], (0x0040, 0x0090, 24, 12));
    assert_eq!(got.at, (320, 384, 0x80));
}

#[test]
fn tiles_that_give_only_their_corner() {
    // Surface type 16: the tile's corner, and the ground word 0.
    let (got, piece) = point(16, &[], (0x4040, 0x4090, 24, 12));
    assert_eq!((got.at, piece, got.ground), ((0x4000, 0x4000, 0x80), 0, 0));
    // Tiles numbered 4 and below are never found (type 3 is tile 4 here).
    let (got, piece) = point(3, &[], (0x4040, 0x4090, 24, 12));
    assert_eq!((got.at.2, piece), (0x80, 2));
    // (A type above 16, which leaves the ground word alone, cannot be made
    // in this test world: its table of types ends at 16.)
}

/// Frame 1: 10 wide, 20 high, of two elements at (-5, -18) and (-3, -20) —
/// so its box starts 5 left of and 20 above a thing's place on the screen —
/// and a third without a sprite, which does not count.
fn frames() -> AnimSet {
    let frame = |first, width, height| Frame {
        first,
        width,
        height,
        flags: 0,
        next: 0,
    };
    let el = |sprite, x, y, next| Element {
        sprite,
        x,
        y,
        flags: 0,
        next,
    };
    AnimSet {
        frames: vec![frame(0, 0, 0), frame(1, 10, 20)],
        elements: vec![
            el(0, 0, 0, 0),
            el(6, -5, -18, 2),
            el(12, -3, -20, 3),
            el(0, -90, -90, 0),
        ],
        anims: vec![],
    }
}

/// The world of the given things, each showing frame 1, seen from view
/// (0x70, 0x70): a thing at (0x4080, 0x4080, 128) is 0x880 on from the view
/// each way, so at 0x80 across and ((0x880 - 128) >> 3) + 0x10 = 272 down;
/// its box is 123..133 by 252..272.
fn seen(things: Vec<Thing>, mouse: (u16, u16)) -> Over {
    let mut w = World::synthetic(|_, _| FLOOR, things);
    w.things.iter_mut().for_each(|t| t.frame = 1);
    w.over((0x70, 0x70), mouse, &frames())
}

const HERE: (i16, i16) = (0x4080, 0x4080);

#[test]
fn the_box_a_thing_is_picked_by() {
    let man = || vec![ped(0, HERE)];
    let p = ped(0, HERE).ptr;
    let on = |o: Over| (o.person, o.vehicle, o.weapon, o.last);
    // A person: 4 pixels to spare all round — 119..137 by 248..276.
    assert_eq!(on(seen(man(), (119, 248))), (p, 0, 0, p));
    assert_eq!(on(seen(man(), (136, 275))), (p, 0, 0, p));
    for off in [(118, 248), (137, 275), (119, 247), (119, 276)] {
        assert_eq!(seen(man(), off), Over::default(), "{off:?}");
    }
    // A vehicle: the box itself.
    let mut v = car(0, 0, 0, 0);
    (v.x, v.y, v.z) = (HERE.0, HERE.1, 128);
    let c = v.ptr;
    assert_eq!(on(seen(vec![v], (123, 252))), (0, c, 0, c));
    assert_eq!(on(seen(vec![v], (132, 271))), (0, c, 0, c));
    assert_eq!(seen(vec![v], (122, 252)), Over::default());
    assert_eq!(seen(vec![v], (133, 271)), Over::default());
    // A weapon lying there: 10 to spare — 113..143 by 242..282.
    let mut g = gun(0, 2, 5);
    (g.x, g.y, g.z, g.flags) = (HERE.0, HERE.1, 128, 0);
    let k = g.ptr;
    assert_eq!(on(seen(vec![g], (113, 242))), (0, 0, k, k));
    assert_eq!(on(seen(vec![g], (142, 281))), (0, 0, k, k));
    assert_eq!(seen(vec![g], (112, 242)), Over::default());
    assert_eq!(seen(vec![g], (113, 282)), Over::default());
}

#[test]
fn the_one_drawn_last_is_the_one() {
    // Two on one tile, the second 8 to the right on the screen ((0x20 +
    // 0x20) >> 3) with the same x + y: boxes 119..137 and 127..145 with the
    // spare. Equal keys keep the tile list's order, so the second is last.
    let two = |ax: i16| vec![ped(0, (ax, HERE.1)), ped(1, (0x40A0, 0x4060))];
    let (a, b) = (ped(0, HERE).ptr, ped(1, HERE).ptr);
    assert_eq!(seen(two(0x4080), (130, 260)).person, b);
    assert_eq!(seen(two(0x4080), (120, 260)).person, a);
    // The first a little further along x: the greater x + y, drawn last. (It
    // is 2 further right on the screen: 121..139.)
    assert_eq!(seen(two(0x4090), (130, 260)).person, a);
    // Of a person and a weapon under the mouse each is found; `last` is
    // whichever was drawn last (here the weapon, later on the tile's list).
    let mut g = gun(0, 2, 5);
    (g.x, g.y, g.z, g.flags) = (HERE.0, HERE.1, 128, 0);
    let o = seen(vec![ped(0, HERE), g], (125, 260));
    assert_eq!((o.person, o.weapon, o.last), (a, g.ptr, g.ptr));
}

#[test]
fn who_is_not_found() {
    // Someone down is drawn but not found; someone out of play is not drawn.
    let mut p = ped(0, HERE);
    p.flags = flag::DOWN;
    assert_eq!(seen(vec![p], (125, 260)), Over::default());
    p.flags = flag::OUT;
    assert_eq!(seen(vec![p], (125, 260)), Over::default());
    // A tile outside the forty rows drawn from the view's: nobody there is
    // found, wherever the mouse is. (Row 0 of the map is before the first.)
    let far = ped(0, (0x4080, 0x0080));
    let mut w = World::synthetic(|_, _| FLOOR, vec![far]);
    w.things[0].frame = 1;
    let any = (0..640)
        .step_by(7)
        .flat_map(|x| (0..400).step_by(7).map(move |y| (x, y)))
        .any(|m| w.over((0x70, 0x70), m, &frames()) != Over::default());
    assert!(!any);
}
