//! Missions run from the game's own files (SYNDICATE_DATA).

use std::{path::Path, rc::Rc};
use syn_engine::{ending::bit, newgame::NewGame, sound::Playback, Body, Edition};
use syn_mission::{Files, Mission, Out, Quiet, Sound};

/// The first mission of a new game — or none, without the files.
fn first(change: impl FnOnce(&mut NewGame)) -> Option<Mission> {
    Some(first_in(&syn_formats::data_dir_for_tests()?, change))
}

fn first_in(data: &Path, change: impl FnOnce(&mut NewGame)) -> Mission {
    let files = Rc::new(Files::load_of(data, Edition::in_dir(data)).unwrap());
    let mut game = NewGame::first();
    change(&mut game);
    let colours = std::array::from_fn(|p| p as u8);
    let calendar = Some(game.calendar(9));
    Mission::begin(files, 1, &game.start(), calendar, colours, 0).unwrap()
}

/// Steps until a pass is drawn; `true` if one was.
fn drawn(m: &mut Mission, ticks: u32, sound: &mut dyn Sound) -> bool {
    let step = m.step(ticks, sound);
    assert_eq!(step.out, None);
    step.drawn
}

#[test]
fn a_team_that_was_changed_goes_to_the_mission_as_in_the_original() {
    // re/dosmission.py: a shotgun bought for place 1, place 2's agent left
    // at home. Every record was the original's at these ticks; the random
    // numbers were 10884, 56357 and 41818.
    let Some(mut m) = first(|g| {
        g.rosters[0][0].weapons[1] = (4, 11);
        g.rosters[0][1].place = 0;
    }) else {
        return;
    };
    let gone = m.world.things[..4].iter().map(|t| t.freed);
    assert!(gone.eq([false, true, false, false]));
    for (tick, rng) in [(49, 10_884), (144, 56_357), (251, 41_818)] {
        while m.world.tick < tick {
            m.pass(&mut Quiet).unwrap();
        }
        assert_eq!(m.world.rng.0, rng, "tick {tick}");
    }
}

#[test]
fn a_pass_waits_for_the_timer_between_its_tick_and_its_drawing() {
    let Some(mut m) = first(|_| {}) else {
        return;
    };
    // The tick at once, the drawing 7 counts on.
    assert!(!drawn(&mut m, 0, &mut Quiet) && m.world.tick == 1);
    assert!(!drawn(&mut m, 6, &mut Quiet) && m.world.tick == 1);
    assert!(drawn(&mut m, 7, &mut Quiet) && !m.lit());
    assert!(!drawn(&mut m, 7, &mut Quiet) && m.world.tick == 2);
    assert!(drawn(&mut m, 14, &mut Quiet) && m.lit());
    // F4 down in the second half of a pass is looked at in the next, and
    // holds it until it is up: then a pass takes 8.
    assert!(!drawn(&mut m, 14, &mut Quiet));
    m.key(0x3E);
    assert!(drawn(&mut m, 21, &mut Quiet));
    assert!(!drawn(&mut m, 21, &mut Quiet));
    assert!(!drawn(&mut m, 60, &mut Quiet));
    m.key(0xBE);
    assert!(drawn(&mut m, 61, &mut Quiet));
    assert_eq!(m.switches().speed, 8);
    assert!(!drawn(&mut m, 61, &mut Quiet));
    assert!(!drawn(&mut m, 68, &mut Quiet));
    assert!(drawn(&mut m, 69, &mut Quiet));
}

#[derive(Default)]
struct Held(Vec<bool>);

impl Sound for Held {
    fn status(&mut self) -> Playback {
        Playback::Done
    }
    fn start(&mut self, _: u8) {}
    fn tune(&mut self, _: i8) -> bool {
        false
    }
    fn hold(&mut self, held: bool) {
        self.0.push(held);
    }
}

#[test]
fn the_pause_key_stops_the_mission_until_it_has_been_pressed_again() {
    let Some(mut m) = first(|_| {}) else {
        return;
    };
    let mut sound = Held::default();
    m.key(0x19);
    assert!(!drawn(&mut m, 0, &mut sound) && !drawn(&mut m, 7, &mut sound));
    assert_eq!(sound.0, [true]);
    m.key(0x99);
    assert!(!drawn(&mut m, 500, &mut sound));
    m.key(0x19);
    assert!(!drawn(&mut m, 501, &mut sound));
    assert_eq!(sound.0, [true]);
    m.key(0x99);
    assert!(drawn(&mut m, 502, &mut sound) && m.world.tick == 1);
    assert_eq!(sound.0, [true, false]);
}

#[test]
fn the_ways_out_of_a_mission() {
    // Escape leaves one that is not decided, at the end of its pass.
    let Some(mut m) = first(|_| {}) else {
        return;
    };
    m.key(0x01);
    assert!(!drawn(&mut m, 0, &mut Quiet));
    assert!(drawn(&mut m, 7, &mut Quiet));
    assert_eq!(m.world.ending.flags, bit::LEFT);
    assert_eq!(m.step(7, &mut Quiet).out, Some(Out::Over));

    // Space does nothing to one that is not decided; once it is, the loop
    // stands until Space is up.
    let mut m = first(|_| {}).unwrap();
    m.key(0x39);
    assert!(!drawn(&mut m, 0, &mut Quiet) && drawn(&mut m, 7, &mut Quiet));
    m.world.ending.flags |= bit::DONE;
    assert!(!drawn(&mut m, 7, &mut Quiet) && !drawn(&mut m, 14, &mut Quiet));
    assert!(!drawn(&mut m, 99, &mut Quiet));
    m.key(0xB9);
    assert!(drawn(&mut m, 100, &mut Quiet));
    assert_eq!(m.world.ending.flags, bit::DONE);
    assert_eq!(m.step(100, &mut Quiet).out, Some(Out::Over));

    // F10 drops it before the next pass.
    let mut m = first(|_| {}).unwrap();
    m.key(0x44);
    assert_eq!(m.step(0, &mut Quiet).out, Some(Out::Dropped));
    assert_eq!(m.world.tick, 0);
}

#[test]
fn the_pointer_is_what_the_screen_has_over_the_picture() {
    let Some(mut m) = first(|_| {}) else {
        return;
    };
    while !m.lit() {
        m.pass(&mut Quiet).unwrap();
    }
    // In the middle and cut by the corner.
    for mouse in [(400, 200), (639, 399), (0, 0)] {
        m.mouse = mouse;
        let (screen, mut picture) = (m.screen(), m.picture());
        let pointer = m.pointer();
        assert!(!pointer.is_empty());
        let (w, h) = (picture.width as i32, picture.height as i32);
        assert_eq!((w, h), (640, 400));
        for (x, y, c) in pointer {
            let (x, y) = (x + mouse.0 as i32, y + mouse.1 as i32);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                picture.pixels[(y * w + x) as usize] = c;
            }
        }
        assert!(picture.pixels == screen.pixels);
    }
}

/// Agents sent into the first mission's building with the flat roof, whose
/// inside is tiles numbered 4: 2 and 3 in it, 1 behind it, 4 before it.
fn indoors(show_hidden: bool) -> Option<Mission> {
    use syn_engine::orders::Order;
    let mut m = first(|_| {})?;
    m.show_hidden = show_hidden;
    let order = |m: &mut Mission, code: u8, a: i32, b: i32, c: i32| {
        let o = Order {
            code,
            a: a as u16,
            b: b as u16,
            c: c as u16,
        };
        m.world.order(m.world.ending.local, o);
    };
    m.pass(&mut Quiet).unwrap();
    for (n, x, y) in [(1, 74, 31), (2, 72, 31), (3, 74, 34), (0, 74, 29)] {
        order(&mut m, 6, n, 0, 0);
        order(&mut m, 0x11, 0, 0, 0);
        order(&mut m, 3, x * 256 + 128, y * 256 + 128, 256);
    }
    order(&mut m, 6, 2, 0, 0);
    for _ in 0..400 {
        m.pass(&mut Quiet).unwrap();
    }
    m.world.view = m.world.view_set((122, 54));
    for _ in 0..8 {
        m.pass(&mut Quiet).unwrap();
    }
    Some(m)
}

#[test]
fn agents_in_a_building_are_shown_and_nothing_else_is_other() {
    let (Some(mut open), Some(mut plain)) = (indoors(true), indoors(false)) else {
        return;
    };
    let tile = |m: &Mission, n: usize| {
        let t = &m.world.things[m.world.team().nth(n).unwrap()];
        let at = (t.x as usize / 256, t.y as usize / 256, t.z as usize / 128);
        (at, m.world.surface().map().tile(at.0, at.1, at.2))
    };
    assert_eq!(tile(&open, 2), ((72, 31, 2), 4));
    assert_eq!(tile(&open, 1), ((74, 31, 2), 4));
    // The mission is the same mission.
    let state = |m: &Mission| (m.world.rng.0, m.world.tick, format!("{:?}", m.world.things));
    assert!(state(&open) == state(&plain));
    // The pictures differ, and only where the map is open.
    let (a, b) = (open.picture(), plain.picture());
    let differ: Vec<_> = (0..a.pixels.len())
        .filter(|&i| a.pixels[i] != b.pixels[i])
        .collect();
    assert!(differ.len() > 5_000, "{}", differ.len());
    let top = |i: &usize| open.opened(((i % 640) as u16, (i / 640) as u16));
    assert!(differ.iter().all(|i| top(i) == Some(2)));
    // The mouse on the floor beside agent 3: the floor there; in the
    // original the roof is in the way.
    let t = open.world.things[open.world.team().nth(2).unwrap()];
    let (dx, dy) = (t.x as i32 - (122 << 7), t.y as i32 - (54 << 7));
    let at = |z: i32| (((dx - dy) >> 3) + 0x80, (((dx + dy) / 2 - z) >> 3) + 0x10);
    let (x, y) = at(t.z as i32);
    for m in [&mut open, &mut plain] {
        m.mouse = (x as u16, y as u16);
        m.pass(&mut Quiet).unwrap();
    }
    let p = open.point();
    assert_eq!(p.2, 256);
    assert!((p.0 - t.x).abs() < 160 && (p.1 - t.y).abs() < 160, "{p:?}");
    assert!(plain.point().2 > 256, "{:?}", plain.point());
    // A click on the floor across the room sends agent 1, who is picked, round and in.
    let (x, y) = (73 * 256 + 64, 32 * 256 + 176);
    let (dx, dy) = (x - (122 << 7), y - (54 << 7));
    let on = (
        (((dx - dy) >> 3) + 0x80) as u16,
        ((((dx + dy) / 2 - 256) >> 3) + 0x10) as u16,
    );
    assert_eq!(open.opened(on), Some(2));
    open.mouse = on;
    open.pass(&mut Quiet).unwrap();
    open.press(syn_engine::command::Button::Left, on);
    open.pass(&mut Quiet).unwrap();
    open.release(syn_engine::command::Button::Left);
    for _ in 0..150 {
        open.pass(&mut Quiet).unwrap();
    }
    let t = open.world.things[open.world.team().next().unwrap()];
    let off = ((t.x as i32 - x).abs(), (t.y as i32 - y).abs());
    assert!(off.0 < 64 && off.1 < 64 && t.z == 256, "{off:?} {}", t.z);
}

/// E, R and S down for a pass, and up again.
fn e_r_s(m: &mut Mission) {
    [0x12, 0x13, 0x1F].into_iter().for_each(|k| m.key(k));
    m.pass(&mut Quiet).unwrap();
    [0x92, 0x93, 0x9F].into_iter().for_each(|k| m.key(k));
}

fn health(m: &Mission) -> [u16; 4] {
    std::array::from_fn(|i| m.world.things[i].ped().unwrap().health)
}

fn passes(m: &mut Mission, n: u32) {
    (0..n).for_each(|_| drop(m.pass(&mut Quiet).unwrap()));
}

/// The team worn: health 5, a shot left in what is carried first.
fn wear(m: &mut Mission) {
    for i in 0..4 {
        let Body::Ped(p) = &mut m.world.things[i].body else {
            unreachable!()
        };
        p.health = 5;
        let carried = p.weapon;
        let gun = m.world.things.iter_mut().find(|t| t.ptr == carried);
        if let Some(Body::Weapon(w)) = gun.map(|t| &mut t.body) {
            w.ammo = 1;
        }
    }
}

#[test]
fn e_r_and_s_put_the_team_in_again() {
    let Some(mut m) = first(|_| {}) else {
        return;
    };
    passes(&mut m, 5);
    wear(&mut m);
    // Two of the three do nothing.
    [0x12, 0x13].into_iter().for_each(|k| m.key(k));
    passes(&mut m, 2);
    assert_eq!(health(&m), [5; 4]);
    e_r_s(&mut m);
    assert_eq!(health(&m), [16; 4]);
    // The panel shows it as if they had never been worn.
    let mut sound = first(|_| {}).unwrap();
    passes(&mut sound, 8);
    passes(&mut m, 2);
    passes(&mut sound, 2);
    assert!(m.screen().pixels == sound.screen().pixels);
}

#[test]
fn in_the_data_disk_it_takes_the_name_and_begins_the_hand_anew() {
    let Some(data) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let Some(data) = syn_formats::revolt_dir(&data) else {
        return;
    };
    let run = |cheat: bool, worn: bool| {
        let mut m = first_in(&data, |_| {});
        m.cheat = cheat;
        passes(&mut m, 5);
        let begun = m.world.view;
        // The second agent picked, the map moved on.
        m.key(0x03);
        passes(&mut m, 1);
        m.key(0x83);
        m.world.view = m.world.view_set((begun.0 + 20, begun.1 - 20));
        assert_ne!(m.world.view, begun);
        if worn {
            wear(&mut m);
        }
        passes(&mut m, 2);
        e_r_s(&mut m);
        (m, begun)
    };
    let (m, begun) = run(false, true);
    assert_eq!((health(&m), m.ui.pick), ([5; 4], 2));
    assert_ne!(m.world.view, begun);
    // With it nothing of what was before is left, on the panel either.
    let (worn, begun) = run(true, true);
    let (sound, _) = run(true, false);
    assert_eq!((health(&worn), worn.ui.pick), ([16; 4], 1));
    assert_eq!(worn.world.view, begun);
    assert!(worn.screen().pixels == sound.screen().pixels);
}

#[test]
fn c_wins_the_mission_under_the_name_for_it() {
    for cheat in [false, true] {
        let Some(mut m) = first(|_| {}) else {
            return;
        };
        m.cheat = cheat;
        m.key(0x2E);
        assert!(!drawn(&mut m, 0, &mut Quiet) && drawn(&mut m, 7, &mut Quiet));
        assert_eq!(m.world.ending.flags & bit::DONE != 0, cheat);
    }
}
