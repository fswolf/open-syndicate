//! The pictures between two passes, on the shipped missions of both games. Skip without them.
//! SYNDICATE_LONG=1: all of the missions, else every sixth.

use std::rc::Rc;
use syn_engine::{between::WHOLE, newgame::NewGame, screen, Edition};
use syn_formats::image::Indexed;
use syn_mission::{Files, Mission, Quiet};

fn games() -> Vec<Rc<Files>> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let dirs = [syn_formats::revolt_dir(&dir), Some(dir)];
    let files = |dir: std::path::PathBuf| {
        let edition = Edition::in_dir(&dir);
        Rc::new(Files::load_of(&dir, edition).unwrap())
    };
    dirs.into_iter().flatten().map(files).collect()
}

/// A mission of a new game, its team with weapons out.
fn begun(files: &Rc<Files>, number: u16) -> Mission {
    let start = NewGame::first_of(files.edition).start();
    let colours = std::array::from_fn(|n| n as u8);
    let mut m = Mission::begin(files.clone(), number, &start, None, colours, 0).unwrap();
    m.show_hidden = true;
    m
}

/// How many pixels of the map are other.
fn apart(a: &Indexed, b: &Indexed) -> usize {
    let map = |i: &usize| i % screen::WIDTH > 0x80;
    let other = |i: &usize| a.pixels[*i] != b.pixels[*i];
    (0..a.pixels.len()).filter(map).filter(other).count()
}

/// The step in which the next pass is reckoned, and the one in which it is drawn.
fn half(m: &mut Mission, ticks: &mut u32) {
    let tick = m.world.tick;
    *ticks += 1;
    assert!(!m.step(*ticks, &mut Quiet).drawn);
    assert_eq!(m.world.tick, tick + 1);
}

fn rest(m: &mut Mission, ticks: &mut u32) {
    *ticks += 7;
    assert!(m.step(*ticks, &mut Quiet).drawn);
}

fn missions() -> impl Iterator<Item = (Rc<Files>, u16)> {
    let long = std::env::var_os("SYNDICATE_LONG").is_some();
    let of = move |files: Rc<Files>| (1..=50).map(move |n| (files.clone(), n));
    let all = games().into_iter().flat_map(of);
    all.filter(move |m| long || m.1 % 6 == 1)
}

/// From the picture there is to the original's next, whatever moves there.
#[test]
fn it_begins_where_one_pass_is_and_ends_where_the_next_will_be() {
    let (mut moved, mut all) = (0, 0);
    for (files, n) in missions() {
        let mut m = begun(&files, n);
        // (An opening grows with the passes.)
        m.show_hidden = false;
        let mut ticks = 0;
        for k in 0..70 {
            rest(&mut m, &mut ticks);
            let was = m.picture();
            assert_eq!(apart(&was, &m.picture_between(0)), 0, "{n} {k}");
            half(&mut m, &mut ticks);
            // The next is reckoned; what the last pass drew stays that.
            assert!(m.picture().pixels == was.pixels);
            let end = m.picture_between(WHOLE);
            if k % 6 == 0 {
                rest(&mut m, &mut ticks);
                let next = m.picture();
                // The mark over the agent selected goes on with the drawing: no more than its
                // pixels.
                let other = apart(&end, &next);
                assert!(other <= 19, "{:?} {n} {k}: {other}", files.edition);
                moved += (apart(&was, &next) > 200) as usize;
                all += 1;
                half(&mut m, &mut ticks);
            }
        }
    }
    // (Not a test of empty streets: in more than a quarter of them somebody walks in sight.)
    assert!(all == 0 || moved * 4 > all, "{moved} of {all}");
}

/// Scrolled, the map itself goes on by even steps, and comes to be the original's picture.
#[test]
fn the_view_slides_from_one_place_to_the_next() {
    for (files, n) in missions() {
        let mut m = begun(&files, n);
        let mut ticks = 0;
        rest(&mut m, &mut ticks);
        // The mouse at an edge, and how many pixels a pass goes that way.
        for (mouse, (dx, dy)) in [
            ((0, 200), (-64, 0)),
            ((639, 200), (64, 0)),
            ((300, 0), (0, -32)),
            ((300, 399), (0, 32)),
        ] {
            m.mouse = mouse;
            for _ in 0..3 {
                let view = m.world.view;
                half(&mut m, &mut ticks);
                rest(&mut m, &mut ticks);
                assert_eq!(apart(&m.picture_between(WHOLE), &m.picture()), 0);
                let (a, b) = (view, m.world.view);
                let pixels = |v: (i16, i16)| {
                    let (x, y) = (v.0 as i32, v.1 as i32);
                    ((x - y) * 16, (x + y) * 8)
                };
                let (from, to) = (pixels(a), pixels(b));
                // (Not where it comes to one of the map's limits.)
                if (to.0 - from.0, to.1 - from.1) != (dx, dy) {
                    continue;
                }
                let whole = m.picture_between(WHOLE);
                for part in [32, 64, 128, 224] {
                    let left = |all: i32| all * (WHOLE - part) / WHOLE;
                    let now = m.picture_between(part);
                    let at = |p: &Indexed, x: i32, y: i32| {
                        p.pixels[y as usize * screen::WIDTH + x as usize]
                    };
                    let mut there = (200..560).flat_map(|x| (40..360).map(move |y| (x, y)));
                    let same = |(x, y)| at(&now, x + left(dx), y + left(dy)) == at(&whole, x, y);
                    assert!(there.all(same), "{n} {mouse:?} {part}");
                }
            }
        }
    }
}

/// It is all for show: the same mission comes of it.
#[test]
fn the_mission_knows_nothing_of_it() {
    for (files, n) in missions().step_by(3) {
        let (mut a, mut b) = (begun(&files, n), begun(&files, n));
        let mut ticks = [0; 2];
        for _ in 0..80 {
            rest(&mut a, &mut ticks[0]);
            for part in [0, 100, 200] {
                a.picture_between(part);
            }
            rest(&mut b, &mut ticks[1]);
        }
        assert_eq!(a.world.digest(), b.world.digest());
        assert_eq!(a.world.hash(), b.world.hash());
    }
}
