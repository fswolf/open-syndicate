//! Unit tests of the pointer's routine; expectations from 0x2CB40.

use crate::{
    command::{Input, Ui},
    language::Language,
    orders_tests::{gun, gun_at, man, person},
    panel::Draw,
    pointer::{pixels, shape},
    testing::{car, flat},
    thing::{flag, Thing},
    World,
};
use syn_formats::sprite::{Encoding, SpriteBank};

const TEAM: u16 = 0x0402;
const GUARD: usize = 9;
const CAR: usize = 5;

/// The team in records 0..=3 (x = 0x4080 + 0x100 n, y = 0x4080), agent 0
/// selected and carrying weapon 0 of a type (in hand or not); a guard 768
/// south of agent 0; a vehicle 512 north of it; weapon 1, a pistol, lying
/// about.
fn world(kind: u8, in_hand: bool) -> (World, Ui) {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    let mut guard = man(GUARD, 8);
    (guard.x, guard.y) = (0x4080, 0x4380);
    things.push(guard);
    let mut vehicle = car(0, 0, 0, 0);
    (vehicle.x, vehicle.y) = (0x4080, 0x3E80);
    things.push(vehicle);
    things.push(gun(0, kind, 10));
    let mut lying = gun(1, 2, 10);
    lying.flags &= !flag::OUT;
    things.push(lying);
    let mut w = flat(things);
    assert!(matches!(w.things[CAR].body, crate::thing::Body::Car(_)));
    w.ped_mut(0).weapon = gun_at(0);
    if in_hand {
        w.ped_mut(0).in_hand = gun_at(0);
    }
    let (ui, _) = Ui::begin(&w);
    w.players[0].selected = 0;
    (w, ui)
}

fn on_map() -> Input {
    Input {
        mouse: (384, 200),
        ..Input::default()
    }
}

fn shape_over(w: &mut World, ui: &mut Ui, over: Input) -> u8 {
    w.point(ui, &over);
    ui.pointer
}

#[test]
fn the_panel_and_the_bare_map() {
    let (mut w, mut ui) = world(2, true);
    assert_eq!(shape_over(&mut w, &mut ui, on_map()), shape::MAP);
    // On the panel nothing under the mouse is asked after.
    let on_panel = Input {
        mouse: (0x7F, 200),
        person: person(GUARD),
        weapon: gun_at(1),
        ..Input::default()
    };
    assert_eq!(shape_over(&mut w, &mut ui, on_panel), shape::PANEL);
    assert!(!ui.over_weapon);
    let beside = Input {
        mouse: (0x80, 200),
        ..on_panel
    };
    assert_eq!(shape_over(&mut w, &mut ui, beside), shape::IN_REACH);
}

#[test]
fn someone_else() {
    let at_guard = Input {
        person: person(GUARD),
        ..on_map()
    };
    // Nothing in hand: the white sights.
    let (mut w, mut ui) = world(2, false);
    assert_eq!(shape_over(&mut w, &mut ui, at_guard), shape::AIM);
    // A pistol reaches 1280, the guard is 768 off with nothing between.
    let (mut w, mut ui) = world(2, true);
    assert_eq!(shape_over(&mut w, &mut ui, at_guard), shape::IN_REACH);
    // A weapon of type 8 reaches 512.
    let (mut w8, mut ui8) = world(8, true);
    assert_eq!(shape_over(&mut w8, &mut ui8, at_guard), shape::AIM);
    // One of the player's own, or someone down, is as nobody: what else is
    // under the mouse counts.
    let own = Input {
        person: person(2),
        ..on_map()
    };
    assert_eq!(shape_over(&mut w, &mut ui, own), shape::MAP);
    let own_and_weapon = Input {
        weapon: gun_at(1),
        ..own
    };
    assert_eq!(shape_over(&mut w, &mut ui, own_and_weapon), shape::TAKE);
    w.things[4].flags |= flag::DOWN;
    assert_eq!(shape_over(&mut w, &mut ui, at_guard), shape::MAP);
}

#[test]
fn a_vehicle() {
    let (mut w, mut ui) = world(2, false);
    let ptr = w.things[CAR].ptr;
    let at_car = Input {
        vehicle: ptr,
        weapon: gun_at(1),
        ..on_map()
    };
    assert_eq!(shape_over(&mut w, &mut ui, at_car), shape::AIM);
    assert!(!ui.over_weapon);
    // 512 off, a pistol in hand, the line clear.
    let (mut w, mut ui) = world(2, true);
    assert_eq!(shape_over(&mut w, &mut ui, at_car), shape::IN_REACH);
    // A vehicle that is down: the arrow, and the weapon under the mouse is
    // not looked at.
    w.things[CAR].flags |= flag::DOWN;
    assert_eq!(shape_over(&mut w, &mut ui, at_car), shape::MAP);
    assert!(!ui.over_weapon);
}

#[test]
fn a_weapon_lying_about() {
    let (mut w, mut ui) = world(2, false);
    let at_weapon = Input {
        weapon: gun_at(1),
        ..on_map()
    };
    // The agent carries one weapon: the second box, at (32, 208), shows the
    // pistol's picture as a chosen box has it (0xD4 + 0x4F + 2) and a full
    // bar; the name is written for the line of words.
    ui.blink = 4;
    let pieces = w.point(&mut ui, &at_weapon);
    assert_eq!((ui.pointer, ui.over_weapon), (shape::TAKE, true));
    assert_eq!(&ui.weapon_words, b"     PISTOL     ");
    let shown = [
        Draw::Card {
            anim: 0x125,
            x: 32,
            y: 208,
        },
        Draw::Rect {
            x: 36,
            y: 232,
            w: 0x17,
            h: 4,
            colour: 0xC,
        },
    ];
    assert_eq!(pieces[..2], shown);
    // The name is the line of words that pass, in sets 1 and 0 by turns.
    let name = Draw::Text {
        text: *b"     PISTOL     ",
        x: 0,
        y: 0xBE,
        set: 1,
    };
    assert_eq!(pieces[2..], [name]);
    // Five passes shown, five not (bit 0 of the blink's count over 5).
    for (blink, n) in [(0, 3), (5, 1), (9, 1), (10, 3), (15, 1)] {
        ui.blink = blink;
        assert_eq!(w.point(&mut ui, &at_weapon).len(), n, "{blink}");
    }
    // A type with no bar (the scanner, 10): its picture alone. Types 13 to
    // 15 share a picture. In French.
    ui.blink = 0;
    w.things[7].state = 10;
    let pieces = w.point(&mut ui, &at_weapon);
    assert_eq!(pieces.len(), 2);
    let scanner = Draw::Card {
        anim: 0x145,
        x: 32,
        y: 208,
    };
    assert_eq!(pieces[0], scanner);
    assert_eq!(&ui.weapon_words, b"    SCANNER     ");
    w.things[7].state = 14;
    let card = Draw::Card {
        anim: 0x159,
        x: 32,
        y: 208,
    };
    assert_eq!(w.point(&mut ui, &at_weapon)[0], card);
    assert_eq!(&ui.weapon_words, b"  ACCESS CARD1  ");
    w.words.language = Language::French;
    w.things[7].state = 3;
    w.point(&mut ui, &at_weapon);
    assert_eq!(&ui.weapon_words, b" PISTOLET GAUSS ");
    w.words.language = Language::German;
    w.things[7].state = 1;
    w.point(&mut ui, &at_weapon);
    assert_eq!(&ui.weapon_words, b" \x9ABERZEUGSTRAHL ");
    // The first game's Spanish has a German word left in it.
    w.words.language = Language::Spanish;
    w.things[7].state = 6;
    w.point(&mut ui, &at_weapon);
    assert_eq!(&ui.weapon_words, b" MINIATURGEWEHR ");
    w.things[7].state = 3;
    // Hands full: named, not shown.
    w.words.language = Language::English;
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend((0..8).map(|n| gun(n, 2, 10)));
    let mut lying = gun(8, 4, 10);
    lying.flags &= !flag::OUT;
    things.push(lying);
    let mut w = flat(things);
    w.ped_mut(0).weapon = gun_at(0);
    for n in 0..7 {
        if let crate::thing::Body::Weapon(g) = &mut w.things[4 + n].body {
            g.next = gun_at(n + 1);
        }
    }
    w.players[0].selected = 0;
    let at_ninth = Input {
        weapon: gun_at(8),
        ..on_map()
    };
    ui.blink = 0;
    assert_eq!(w.point(&mut ui, &at_ninth).len(), 1);
    assert_eq!((ui.pointer, ui.over_weapon), (shape::TAKE, true));
    assert_eq!(&ui.weapon_words, b"    SHOTGUN     ");
}

#[test]
fn nobody_selected() {
    // The original reads the record before the player's first: where that
    // matters the shape is not known here.
    let (mut w, mut ui) = world(2, true);
    w.players[0].selected = -1;
    assert_eq!(shape_over(&mut w, &mut ui, on_map()), shape::MAP);
    let at_guard = Input {
        person: person(GUARD),
        ..on_map()
    };
    assert_eq!(shape_over(&mut w, &mut ui, at_guard), shape::UNKNOWN);
    let at_weapon = Input {
        weapon: gun_at(1),
        ..on_map()
    };
    ui.blink = 0;
    assert_eq!(w.point(&mut ui, &at_weapon).len(), 1);
    assert_eq!(ui.pointer, shape::TAKE);
}

#[test]
fn where_the_pointer_is_drawn() {
    // Sprite 1, 8 x 3: a first row all of colour 1, a second with its left
    // pixel of colour 3, a third with nothing. Each row is a mask byte (set
    // = clear) and four plane bytes.
    let mut tab = vec![0u8; 12];
    tab[6..12].copy_from_slice(&[0, 0, 0, 0, 8, 3]);
    let dat = vec![
        0x00, 0xFF, 0, 0, 0, //
        0x7F, 0x80, 0x80, 0, 0, //
        0xFF, 0, 0, 0, 0,
    ];
    let bank = SpriteBank::new(&tab, dat, Encoding::Planar8).unwrap();
    // The first row is never drawn; the second is 16 above the mouse, the
    // left edge 16 to the left.
    assert_eq!(pixels(1, (100, 50), &bank).unwrap(), [(84, 34, 3)]);
    assert_eq!(pixels(shape::UNKNOWN, (100, 50), &bank).unwrap(), []);
}
