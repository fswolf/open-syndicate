//! The light of fires and shots, on the shipped missions of both games. Skip without them.

use std::path::PathBuf;
use std::rc::Rc;
use syn_engine::{between::WHOLE, glow::Light, newgame::NewGame, screen, Edition};
use syn_mission::{Files, Mission, Quiet};

fn games() -> Vec<Rc<Files>> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let dirs = [Some(dir.clone()), syn_formats::revolt_dir(&dir)];
    let files = |dir: PathBuf| {
        let edition = Edition::in_dir(&dir);
        Rc::new(Files::load_of(&dir, edition).unwrap())
    };
    dirs.into_iter().flatten().map(files).collect()
}

fn begun(files: &Rc<Files>, number: u16, lights: bool) -> Mission {
    let start = NewGame::first_of(files.edition).start();
    let colours = std::array::from_fn(|n| n as u8);
    let mut m = Mission::begin(files.clone(), number, &start, None, colours, 0).unwrap();
    m.lights = lights;
    m
}

fn passes(m: &mut Mission, n: usize) {
    for _ in 0..n {
        if m.world.ending.running() {
            m.pass(&mut Quiet).unwrap();
        }
    }
}

/// An effect in that state so far from the first of the team.
fn set_off(m: &mut Mission, state: u8, (dx, dy): (i16, i16)) {
    let t = m.world.things[0];
    let at = (t.x + dx, t.y + dy, t.z);
    m.world.make_shot(at, (0, 0), 0, 0, state).unwrap();
}

/// How much light there is on a picture.
fn much(light: Option<&Light>) -> u64 {
    light.map_or(0, |l| l.dots.iter().map(|&d| d as u64).sum())
}

/// The state of a fire, of the largest blast, and of a rocket going off.
const FIRE: u8 = 0x07;
const BLAST: u8 = 0x0A;
const ROCKET: u8 = 0x2E;

#[test]
fn a_fire_lights_what_is_round_it_until_it_is_out() {
    for files in games() {
        let mut m = begun(&files, 1, true);
        passes(&mut m, 5);
        // Nothing burns: there is no light at all.
        assert!(m.light().is_none());
        set_off(&mut m, FIRE, (300, 0));
        passes(&mut m, 3);
        let light = m.light().unwrap().clone();
        assert!(much(Some(&light)) > 100_000);
        // None on the panel, and none far off: it is a fire, not a day.
        for (at, &d) in light.dots.iter().enumerate() {
            assert!(d == 0 || at % screen::WIDTH > 0x80);
        }
        let dark = light.dots.iter().filter(|&&d| d == 0).count();
        assert!(dark > light.dots.len() / 3, "{dark}");
        // It burns 49 ticks at the most.
        passes(&mut m, 60);
        assert_eq!(much(m.light()), 0);
    }
}

#[test]
fn a_blast_flashes_and_dies_down() {
    for files in games() {
        let mut m = begun(&files, 1, true);
        passes(&mut m, 5);
        set_off(&mut m, BLAST, (900, 0));
        let seen: Vec<u64> = (0..12)
            .map(|_| {
                passes(&mut m, 1);
                much(m.light())
            })
            .collect();
        let brightest = *seen.iter().max().unwrap();
        assert!(seen[..4].contains(&brightest), "{seen:?}");
        assert!(
            brightest > 1_000_000 && seen[11] < brightest / 2,
            "{seen:?}"
        );
    }
}

/// In the wait after a pass the light goes from that one's to the next one's.
#[test]
fn between_two_passes_it_goes_over_to_the_next() {
    for files in games() {
        let mut m = begun(&files, 1, true);
        passes(&mut m, 5);
        set_off(&mut m, ROCKET, (900, 0));
        let mut ticks = 0;
        for _ in 0..30 {
            ticks += 7;
            assert!(m.step(ticks, &mut Quiet).drawn);
            let now = much(m.light());
            assert_eq!(much(m.light_between(0).as_ref()), now);
            ticks += 1;
            assert!(!m.step(ticks, &mut Quiet).drawn);
            let end = much(m.light_between(WHOLE).as_ref());
            ticks += 7;
            assert!(m.step(ticks, &mut Quiet).drawn);
            // (The mark over the agent selected, which has no light, goes on with the drawing.)
            let next = much(m.light());
            assert!(end.abs_diff(next) <= 40 * 255, "{end} {next}");
            ticks += 1;
            m.step(ticks, &mut Quiet);
        }
    }
}

/// It is all for show: whatever burns, the same mission comes of it, and the same pictures.
#[test]
fn the_mission_knows_nothing_of_it() {
    for files in games() {
        for number in [1, 2, 9, 23, 40] {
            let (mut a, mut b) = (begun(&files, number, true), begun(&files, number, false));
            for n in 0..12 {
                for m in [&mut a, &mut b] {
                    let state = [FIRE, ROCKET, BLAST, 0x1D, 0x20, 0x2C][n % 6];
                    let off = 200 + 60 * n as i16;
                    if m.world.ending.running() {
                        set_off(m, state, (off, -off / 2));
                    }
                    passes(m, 8);
                }
                a.light_between(100);
                assert_eq!(a.world.digest(), b.world.digest());
                assert!(a.picture().pixels == b.picture().pixels);
                assert!(b.light().is_none() && b.light_between(100).is_none());
            }
        }
    }
}
