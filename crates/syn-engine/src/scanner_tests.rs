//! Unit tests of the scanner; expectations worked out by hand from 0x1BEC0.

use crate::{
    command::Ui,
    orders_tests::{gun, man, person},
    panel::Draw,
    scanner::ground,
    testing::{car, FLOOR},
    thing::{flag, Body, Thing},
    World,
};

const TEAM: u16 = 0x0402;

/// The team in records 0..=3 at (0x4080 + 0x100 n, 0x4080), agent 0
/// selected, and others; the ground by `kind_at`.
fn world(kind_at: impl Fn(usize, usize) -> u8, others: Vec<Thing>) -> (World, Ui) {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend(others);
    let mut w = World::synthetic(kind_at, things);
    let (ui, _) = Ui::begin(&w);
    w.players[0].selected = 0;
    (w, ui)
}

fn at(mut t: Thing, x: i16, y: i16) -> Thing {
    (t.x, t.y) = (x, y);
    t
}

fn square(x: i32, y: i32, side: i32, colour: u8) -> Draw {
    Draw::Rect {
        x,
        y,
        w: side,
        h: side,
        colour,
    }
}

fn spot(x: i32, y: i32, size: i32, colour: u8) -> Draw {
    Draw::Spot { x, y, size, colour }
}

#[test]
fn the_colours_of_the_ground() {
    let colours: Vec<Option<u8>> = (0..=16).map(ground).collect();
    let (w, g, n) = (Some(0xF), Some(7), Some(0xA));
    assert_eq!(
        colours,
        [
            None,
            w,
            w,
            w,
            w,
            g,
            n,
            n,
            n,
            n,
            Some(0),
            n,
            None,
            w,
            g,
            n,
            None
        ]
    );
}

#[test]
fn the_ground_and_the_team() {
    // Scale 8: a pixel is 32 of the map and 18 tiles a side are looked at,
    // from the tile of (0x4080 - 0x800) = 0x38 on; the corner is 0x80 into
    // that tile, 4 pixels, so tile t is drawn at 8 (t - 0x38) - 4.
    let kinds = |x, y| match (x, y) {
        (0x38, 0x38) => 1,
        (0x40, 0x40) => 10,
        (0x41, 0x40) => 12,
        _ => FLOOR,
    };
    let (w, mut ui) = world(kinds, vec![]);
    let pieces = w.scan(&mut ui);
    assert_eq!(ui.scanner_scale, 8);
    // 18 x 18 tiles less the one of a type with no colour, a cross, and a
    // rim and a spot for each of the four.
    assert_eq!(pieces.len(), 323 + 2 + 8);
    assert_eq!(pieces[0], square(-4, -4, 8, 0xF));
    assert_eq!(pieces[1], square(4, -4, 8, 7));
    // Tile (0x40, 0x40) is the 8 x 18 + 8 = 152nd; the next drawn is
    // (0x42, 0x40).
    assert_eq!(pieces[152], square(60, 60, 8, 0));
    assert_eq!(pieces[153], square(76, 60, 8, 7));
    assert_eq!(pieces[322], square(132, 132, 8, 7));
    // The agent is 0x80 into its tile, 4 pixels: at 8 x 8 - 4 + 4 = 64.
    let cross = [
        Draw::Upright {
            x: 64,
            y: 0,
            to: 0x80,
            colour: 0,
        },
        Draw::Across {
            x: 0,
            to: 0x80,
            y: 64,
            colour: 0,
        },
    ];
    assert_eq!(pieces[323..325], cross);
    // The team's colour is 0xB; the rim is that and 8, less 16.
    let rims: Vec<Draw> = (0..4).map(|n| spot(64 + 8 * n, 64, 4, 3)).collect();
    let spots: Vec<Draw> = (0..4).map(|n| spot(64 + 8 * n, 64, 3, 0xB)).collect();
    assert_eq!(pieces[325..329], rims);
    assert_eq!(pieces[329..], spots);
    // By turns of two passes the rim is black.
    ui.blink = 2;
    assert_eq!(w.scan(&mut ui)[325], spot(64, 64, 4, 0));
}

#[test]
fn things_by_their_kind() {
    let led = |n: usize, kind: u16, leader: usize, x: i16| {
        let mut t = at(man(n, kind), x, 0x4100);
        if let Body::Ped(p) = &mut t.body {
            p.leader = person(leader);
        }
        t
    };
    let mut lying = at(gun(0, 2, 10), 0x4340, 0x4100);
    lying.flags &= !flag::OUT;
    let mut fallen = at(man(13, 8), 0x4480, 0x4100);
    fallen.flags |= flag::DOWN;
    let mut inside = at(man(17, 2), 0x4480, 0x4100);
    inside.flags |= flag::OUT;
    let others = vec![
        at(man(8, 1), 0x4400, 0x4100),
        at(man(9, 8), 0x4500, 0x4100),
        at(man(10, 4), 0x4600, 0x4100),
        at(man(16, 2), 0x4700, 0x4100),
        led(11, 0x21, 0, 0x4800),
        led(12, 8, 16, 0x4900),
        fallen,
        inside,
        at(car(0, 0, 0, 0), 0x4200, 0x4100),
        lying,
    ];
    let (mut w, mut ui) = world(|_, _| 0, others);
    // One of the team in a vehicle is still shown.
    w.things[3].flags |= flag::OUT;
    // Row 0x41 is at 8 x 9 - 4 = 68; tile t at 8 (t - 0x38) - 4. Blink 6:
    // bit 0 of 6 / 2 is set, of 6 / 3 clear.
    ui.blink = 6;
    let pieces = w.scan(&mut ui);
    let want = vec![
        // The vehicle: 4 x 4 about (76, 68). The weapon lying 0x40 into its
        // tile, 2 pixels: 2 x 2 from (85, 67). Someone of no side.
        square(74, 66, 4, 0xC),
        square(85, 67, 2, 4),
        square(91, 67, 2, 0xC),
        Draw::Upright {
            x: 64,
            y: 0,
            to: 0x80,
            colour: 0,
        },
        Draw::Across {
            x: 0,
            to: 0x80,
            y: 64,
            colour: 0,
        },
    ];
    assert_eq!(pieces[..5], want);
    // The team; a guard; police; another player's agent; one the team has
    // persuaded; a guard another player has.
    let colours = [0xB, 0xB, 0xB, 0xB, 4, 0xF, 0xE, 0xB, 0xE];
    let places = [
        (64, 64),
        (72, 64),
        (80, 64),
        (88, 64),
        (100, 68),
        (108, 68),
        (116, 68),
        (124, 68),
        (132, 68),
    ];
    let rims: Vec<Draw> = places.iter().map(|&(x, y)| spot(x, y, 4, 0)).collect();
    let spots: Vec<Draw> = places
        .iter()
        .zip(colours)
        .map(|(&(x, y), c)| spot(x, y, 3, c))
        .collect();
    assert_eq!(pieces[5..14], rims);
    assert_eq!(pieces[14..], spots);
    // Blink 3: bit 0 of 3 / 2 and of 3 / 3 set — the persuaded one's other
    // colour.
    ui.blink = 3;
    assert_eq!(w.scan(&mut ui)[21], spot(124, 68, 3, 0xC));
    // Blink 0: what lies about and people of no side are not drawn, and
    // the rims are the colours and 8.
    ui.blink = 0;
    let pieces = w.scan(&mut ui);
    assert_eq!(pieces.len(), 1 + 2 + 18);
    assert_eq!(pieces[3], spot(64, 64, 4, 3));
    assert_eq!(pieces[7], spot(100, 68, 4, 0xC));
    assert_eq!(pieces[8], spot(108, 68, 4, 7));
    assert_eq!(pieces[9], spot(116, 68, 4, 6));
}

#[test]
fn by_the_maps_first_tiles() {
    // The corner is at (0x180 - 0x800, 0x280 - 0x800) = (-0x680, -0x580):
    // 0x80 into a tile each way (4 pixels), and the tile numbers, rounded
    // towards 0, are -6 and -5 — so tile 0 is drawn at 8 x 6 - 4 = 44
    // across and 8 x 5 - 4 = 36 down, and the agent, in tile (1, 2), at
    // 44 + 8 + 4 = 56 and 36 + 16 + 4 = 56: off the middle.
    let (mut w, mut ui) = world(|_, _| FLOOR, vec![]);
    (w.things[0].x, w.things[0].y) = (0x180, 0x280);
    let mut w = World::synthetic(|_, _| FLOOR, w.things.clone());
    w.players[0].selected = 0;
    let pieces = w.scan(&mut ui);
    assert_eq!(pieces[0], square(44, 36, 8, 7));
    // Tiles 0..=11 across (-6 + 17) and 0..=12 down.
    let tiles = pieces
        .iter()
        .filter(|d| matches!(d, Draw::Rect { .. }))
        .count();
    assert_eq!(tiles, 12 * 13);
    let upright = Draw::Upright {
        x: 56,
        y: 0,
        to: 0x80,
        colour: 0,
    };
    assert_eq!(pieces[tiles], upright);
    // Only agent 0 is within the tiles looked at.
    assert_eq!(
        pieces[tiles + 2..],
        [spot(56, 56, 4, 3), spot(56, 56, 3, 0xB)]
    );
}

#[test]
fn a_scanner_carried_halves_the_scale() {
    let mut scanner = gun(0, 0x0A, 0);
    scanner.x = 0x100;
    let (mut w, mut ui) = world(|_, _| 0, vec![scanner]);
    w.ped_mut(2).weapon = w.things[4].ptr;
    let pieces = w.scan(&mut ui);
    assert_eq!(ui.scanner_scale, 4);
    // A pixel is 64 of the map: the agents are 4 apart, and their spots
    // the same size as ever.
    assert_eq!(pieces[2], spot(64, 64, 4, 3));
    assert_eq!(pieces[3], spot(68, 64, 4, 3));
    // Put down, the scale is 8 again.
    w.ped_mut(2).weapon = 0;
    w.scan(&mut ui);
    assert_eq!(ui.scanner_scale, 8);
}

#[test]
fn the_ring_about_the_objective() {
    let aim = |kind: u16, ptr: u16, x: u16, y: u16| {
        let mut o = [0u8; 14];
        o[4..6].copy_from_slice(&kind.to_le_bytes());
        o[6..8].copy_from_slice(&ptr.to_le_bytes());
        o[8..10].copy_from_slice(&x.to_le_bytes());
        o[10..12].copy_from_slice(&y.to_le_bytes());
        o
    };
    let ring = |p: &[Draw]| *p.last().unwrap();
    let (mut w, mut ui) = world(|_, _| 0, vec![at(man(8, 1), 0x4080, 0x1080)]);
    // A place 0x100 east: 8 pixels from the middle, on the scanner — a
    // ring of 3 x 8, its colour 0xE or, by turns of four passes, 6. The
    // spreading ring is counted all the same: 8 a pass.
    w.brain.aims = vec![aim(0x10, 0, 0x4180, 0x4080)];
    let place = |colour| Draw::Ring {
        x: 72,
        y: 64,
        r: 24,
        colour,
    };
    assert_eq!(ring(&w.scan(&mut ui)), place(0xE));
    assert_eq!(ui.pulse, 8);
    ui.blink = 4;
    assert_eq!(ring(&w.scan(&mut ui)), place(6));
    // It starts again at 3 once past the distance (8) and 4 x 8: 16, 24,
    // 32, 40, then 48 > 40.
    for want in [24, 32, 40, 3] {
        w.scan(&mut ui);
        assert_eq!(ui.pulse, want);
    }
    // A thing — here 0x3000 north, 384 pixels: off the scanner at
    // (64, -320) — has the spreading ring, which starts again at 0 once
    // past 384 + 32.
    w.brain.aims = vec![aim(2, person(8), 0, 0)];
    ui.pulse = 400;
    let spread = |r| Draw::Ring {
        x: 64,
        y: -320,
        r,
        colour: 0xC,
    };
    assert_eq!(ring(&w.scan(&mut ui)), spread(408));
    assert_eq!(ring(&w.scan(&mut ui)), spread(416));
    assert_eq!(ring(&w.scan(&mut ui)), spread(0));
    // An objective met is passed over for the next; a kind with nothing to
    // show ends the search; a mission decided has no ring.
    let mut met = aim(2, person(8), 0, 0);
    met[0] = 1;
    w.brain.aims = vec![met, aim(0x10, 0, 0x4180, 0x4080)];
    assert!(matches!(ring(&w.scan(&mut ui)), Draw::Ring { r: 24, .. }));
    w.brain.aims = vec![aim(4, 0, 0, 0), aim(0x10, 0, 0x4180, 0x4080)];
    assert!(matches!(ring(&w.scan(&mut ui)), Draw::Spot { .. }));
    w.brain.aims = vec![aim(0x10, 0, 0x4180, 0x4080)];
    w.mission_failed();
    assert!(matches!(ring(&w.scan(&mut ui)), Draw::Spot { .. }));
}

#[test]
fn nobody_selected_nothing_scanned() {
    let (mut w, mut ui) = world(|_, _| FLOOR, vec![]);
    w.players[0].selected = -1;
    assert!(w.scan(&mut ui).is_empty());
}
