//! Unit tests of the map's drawing; expectations from 0x1D450, 0x1DC01,
//! 0x1DCB0, 0x4D92B and the table at 0x5A7DC.

use crate::{
    command::Ui,
    orders_tests::man,
    panel::Draw,
    screen::{blit, in_front},
    testing::flat,
    thing::flag,
    World,
};
use syn_formats::{
    anim::{AnimSet, Element, Frame},
    image::Indexed,
    sprite::{Encoding, SpriteBank},
};

/// Sprite 1: 8 x 2 — a top row of colours 1 (left four) and 2, a bottom row
/// with only its leftmost pixel, colour 4.
fn bank() -> SpriteBank {
    let mut tab = vec![0u8; 12];
    tab[6..12].copy_from_slice(&[0, 0, 0, 0, 8, 2]);
    let dat = vec![
        0x00, 0xF0, 0x0F, 0, 0, //
        0x7F, 0, 0, 0x80, 0,
    ];
    SpriteBank::new(&tab, dat, Encoding::Planar8).unwrap()
}

fn seen(p: &Indexed) -> Vec<(usize, usize, u8)> {
    (0..p.width * p.height)
        .filter(|&i| p.opaque[i])
        .map(|i| (i % p.width, i / p.width, p.pixels[i]))
        .collect()
}

#[test]
fn a_sprite_into_the_page() {
    let bank = bank();
    let drawn = |at: (i32, i32), flags: u16| {
        let mut p = Indexed::new(640, 400);
        blit(&mut p, &bank, 1, at, flags);
        seen(&p)
    };
    let top: Vec<_> = (0..8)
        .map(|x| (16 + x, 5, if x < 4 { 1 } else { 2 }))
        .collect();
    let mut plain = top.clone();
    plain.push((16, 6, 4));
    assert_eq!(drawn((16, 5), 0), plain);
    // Bit 0: left to right. Bit 1: upside down.
    let mut turned: Vec<_> = (0..8)
        .map(|x| (16 + x, 5, if x < 4 { 2 } else { 1 }))
        .collect();
    turned.push((23, 6, 4));
    assert_eq!(drawn((16, 5), 1), turned);
    let mut over = vec![(16, 5, 4)];
    over.extend((0..8).map(|x| (16 + x, 6, if x < 4 { 1 } else { 2 })));
    assert_eq!(drawn((16, 5), 2), over);
    // Starting left of the page, or at its right edge and beyond: nothing.
    assert_eq!(drawn((-1, 5), 0), []);
    assert_eq!(drawn((640, 5), 0), []);
    // Running over the right edge: on into the next row from the left.
    let wrapped = drawn((636, 5), 0);
    assert_eq!(
        wrapped[..4],
        [(636, 5, 1), (637, 5, 1), (638, 5, 1), (639, 5, 1)]
    );
    assert_eq!(wrapped[4..8], [(0, 6, 2), (1, 6, 2), (2, 6, 2), (3, 6, 2)]);
    assert_eq!(wrapped[8], (636, 6, 4));
    // The top and the bottom cut it; wholly above or below, nothing.
    assert_eq!(drawn((16, -1), 0), [(16, 0, 4)]);
    assert_eq!(
        drawn((16, 399), 0),
        top.iter().map(|&(x, _, c)| (x, 399, c)).collect::<Vec<_>>()
    );
    assert_eq!(drawn((16, -2), 0), []);
    assert_eq!(drawn((16, 400), 0), []);
}

/// Frame 1: elements 1 (sprite 2 at (-10, -20)) and 2 (sprite 0x29, a head,
/// at (-4, -30), turned); 20 x 34. Frames 2 and 3: a mark's two, each of
/// one element (sprites 5 and 6 at (-3, -8)), following each other.
/// Animation 0x79F starts at frame 2.
fn anims() -> AnimSet {
    let el = |sprite: u16, x, y, flags, next| Element {
        sprite: sprite * 6,
        x,
        y,
        flags,
        next,
    };
    let fr = |first, width, height, next| Frame {
        first,
        width,
        height,
        flags: 0,
        next,
    };
    let mut starts = vec![0u16; 0x7A3];
    starts[0x79F] = 2;
    AnimSet {
        elements: vec![
            el(0, 0, 0, 0, 0),
            el(2, -10, -20, 0, 2),
            el(0x29, -4, -30, 1, 0),
            el(5, -3, -8, 0, 0),
            el(6, -3, -8, 0, 0),
        ],
        frames: vec![
            fr(0, 0, 0, 0),
            fr(1, 20, 34, 1),
            fr(3, 6, 8, 3),
            fr(4, 6, 8, 2),
        ],
        anims: starts,
    }
}

fn world() -> World {
    // The team at (0x4080 + 0x100 n, 0x4080, 128), frame 1.
    let mut things: Vec<_> = (0..4).map(|n| man(n, 0x0402)).collect();
    things.iter_mut().for_each(|t| t.frame = 1);
    flat(things)
}

#[test]
fn a_thing_on_the_screen() {
    // The view at (0x68, 0x70): 0x3400 and 0x3800 of the map. Agent 0 is
    // (0xC80, 0x880) from it: across ((0xC80 - 0x880) >> 3) + 0x80 = 256,
    // down ((0x1500 / 2 - 128) >> 3) + 0x10 = 336. Agent n is 0x100 further
    // along x: 32 n across, 16 n down.
    let mut w = world();
    let view = (0x68, 0x70);
    let all = w.things_drawn(view, &[3], &anims());
    // The body, then the head (sprite 0x29) — the player's own, 0x461 + 8 x
    // its colour — turned as its element says.
    let body = Draw::Sprite {
        sprite: 2,
        x: 256 - 10,
        y: 336 - 20,
        flags: 0,
    };
    let head = Draw::Sprite {
        sprite: 0x461 + 24,
        x: 256 - 4,
        y: 336 - 30,
        flags: 1,
    };
    assert_eq!(all[..2], [body, head]);
    // Then the tiles in front, over the frame's box: 20 x 34 from the least
    // x and y of its elements (-10, -30), counted from the panel's edge. The
    // box's lower left corner is (-10, 4) from the thing's place: 8 x 4 +
    // 4 x -10 and 8 x 4 - 4 x -10 of the map.
    let behind = |sx: i32, sy: i32, x: i16| Draw::Behind {
        at: (x, 0x4080, 128),
        offset: (-8, 72),
        left: (sx - 10 - 0x80) as i16,
        top: (sy - 30) as i16,
        right: (sx - 10 - 0x80 + 20) as i16,
        bottom: (sy - 30 + 34) as i16,
    };
    assert_eq!(all[2], behind(256, 336, 0x4080));
    assert_eq!(all[5], behind(288, 352, 0x4180));
    assert_eq!(all.len(), 12);
    // Not an agent: the head as it is.
    w.ped_mut(0).kind = 1;
    let plain = w.things_drawn(view, &[3], &anims());
    assert!(matches!(plain[1], Draw::Sprite { sprite: 0x29, .. }));
    // Flag bit 1, or a place above the map's layers: drawn, nothing put
    // back over it. Out of play: not drawn at all.
    w.things[0].flags |= 2;
    w.things[1].z = 0x600;
    w.things[2].flags |= flag::OUT;
    let all = w.things_drawn(view, &[3], &anims());
    let behinds = all
        .iter()
        .filter(|d| matches!(d, Draw::Behind { .. }))
        .count();
    assert_eq!((all.len(), behinds), (2 + 2 + 3, 1));
    // A frame that ends short of the panel's edge has no element drawn —
    // here it starts 10 left of a place 117 across and is 20 wide: 127 —
    // but the tiles in front are still looked for. One pixel on, all of it.
    let at_edge = |x: i16| {
        let mut things: Vec<_> = (0..4).map(|n| man(n, 0x0402)).collect();
        things.iter_mut().for_each(|t| t.frame = 1);
        things[0].x = x;
        let w = flat(things);
        let all = w.things_drawn(view, &[3], &anims());
        let mine = all
            .iter()
            .position(|d| matches!(d, Draw::Behind { at, .. } if at.0 == x))
            .unwrap();
        (mine, all[mine])
    };
    // 0x3400 + 0x880 - 88: (-88 >> 3) + 0x80 = 117 across.
    let (before, piece) = at_edge(0x3400 + 0x880 - 88);
    assert_eq!(before, 0);
    assert!(matches!(
        piece,
        Draw::Behind {
            left: -21,
            right: -1,
            ..
        }
    ));
    let (before, _) = at_edge(0x3400 + 0x880 - 80);
    assert_eq!(before, 2);
}

#[test]
fn how_much_counts_as_in_front() {
    // Table 0x5A7DC, sixteen entries a layer of the thing's height: 35
    // cases less 3 a layer in the first three rows, then 3 less a row.
    for layers in 0..12i32 {
        for k in 0..16i32 {
            let want = (35 - 3 * layers - 3 * (k - 2).max(0)).max(0);
            assert_eq!(
                in_front((16 * layers + k) as usize),
                want as usize,
                "{layers} {k}"
            );
        }
    }
    // Two rows more of 0; what follows is other data.
    assert!((192..224).all(|k| in_front(k) == 0));
    assert_eq!(in_front(224), 0x7F);
    assert_eq!(in_front(300), 0);
}

#[test]
fn the_marks_over_the_team() {
    let mut w = world();
    let anims = anims();
    let (mut ui, _) = Ui::begin(&w);
    w.players[0].selected = 1;
    // Agent 0 is drawn at (256, 336), agent n 32 n across and 16 n down
    // from it; a mark is 0x20 above where the thing itself is drawn.
    let view = (0x68, 0x70);
    let mark = |n: i32, sprite: u16| Draw::Sprite {
        sprite,
        x: 256 + 32 * n - 3,
        y: 336 + 16 * n - 0x20 - 8,
        flags: 0,
    };
    // Every mark starts on its animation's first frame (0x79F + n; the
    // other three have none here and show nothing).
    ui.blink = 1;
    assert_eq!(w.marks(&mut ui, view, &anims), [mark(0, 5)]);
    let mut anims = anims;
    (anims.anims[0x7A0], anims.anims[0x7A1], anims.anims[0x7A2]) = (2, 2, 2);
    ui.marks = [0; 4];
    let all = w.marks(&mut ui, view, &anims);
    assert_eq!(all, (0..4).map(|n| mark(n, 5)).collect::<Vec<_>>());
    assert_eq!(ui.marks, [2; 4]);
    // The selected agent's moves on after a drawing whose blink count is a
    // multiple of 4 — shown from the drawing after.
    ui.blink = 4;
    assert_eq!(w.marks(&mut ui, view, &anims)[1], mark(1, 5));
    assert_eq!(ui.marks, [2, 3, 2, 2]);
    ui.blink = 5;
    assert_eq!(w.marks(&mut ui, view, &anims)[1], mark(1, 6));
    assert_eq!(ui.marks, [2, 3, 2, 2]);
    // No longer selected: shown once more as it stood, then from the start.
    w.players[0].selected = 0;
    assert_eq!(w.marks(&mut ui, view, &anims)[1], mark(1, 6));
    assert_eq!(ui.marks[1], 2);
    // Down: no mark.
    w.things[2].flags |= flag::DOWN;
    assert_eq!(w.marks(&mut ui, view, &anims).len(), 3);
}
