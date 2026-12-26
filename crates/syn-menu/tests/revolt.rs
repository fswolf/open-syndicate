//! *American Revolt* from its own files, where they are there
//! (`syn_formats::revolt_dir`). What is pinned here was first set beside the
//! running original (docs/RE-NOTES.md, pass 67).

use std::path::{Path, PathBuf};
use syn_engine::orders::Order;
use syn_engine::thing::{Status, Thing};
use syn_engine::{load_anims, load_world, Body, Edition, World};
use syn_menu::{Campaign, Clock, Entry, Language, Menu, Setup};

fn dir() -> Option<PathBuf> {
    let dir = syn_formats::revolt_dir(&syn_formats::data_dir_for_tests()?);
    if dir.is_none() {
        eprintln!("American Revolt's files are not there; skipping");
    }
    dir
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |h, &b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// The mission begun as in a game.
fn begun(dir: &Path, number: u16, game: &Campaign) -> World {
    let anims = load_anims(dir).unwrap();
    let mut w = load_world(dir, &format!("GAME{number:02}.DAT"), &anims).unwrap();
    let (start, calendar, _) = game.into_mission();
    w.begin_mission(number, &start);
    w.calendar = Some(calendar);
    w
}

/// Every record as `syndump follow` writes them beside the original's.
fn records(w: &World) -> u64 {
    let mut out = String::new();
    w.snapshot(&mut out);
    fnv(out.as_bytes())
}

#[test]
fn every_mission_runs() {
    let Some(dir) = dir() else { return };
    let new = Campaign::start_of(Edition::Revolt);
    for number in 1..=50 {
        let mut w = begun(&dir, number, &new);
        // (A pistol is an Uzi there.)
        let pistol = |t: &Thing| matches!(t.body, Body::Weapon(_)) && t.state == 2;
        assert!(!w.things.iter().any(pistol));
        (0..3000).for_each(|_| w.step());
        let stopped = w.things.iter().filter_map(|t| t.ped());
        let stopped: Vec<_> = stopped
            .map(|p| p.status)
            .filter(|s| *s != Status::Ok)
            .collect();
        assert!(stopped.is_empty(), "mission {number}: {stopped:?}");
        let minds = w.minds_stopped();
        assert!(minds.is_empty(), "mission {number}: {minds:?}");
    }
}

/// The first mission there is, Alaska's: an air raid in the first agent's
/// hand called twice, a clone shield taken in hand by the first and the
/// second. The original given the same orders after the same ticks had the
/// same in every record, 245 times of 264 up to tick 264; the rest were copies
/// taken in the middle of a tick.
#[test]
fn two_raids_and_two_clone_shields_go_as_the_originals() {
    let Some(dir) = dir() else { return };
    let mut game = Campaign::start_of(Edition::Revolt);
    let arms: [&[(u8, i16)]; 4] = [
        &[(2, 0), (6, 499)],
        &[(13, 199), (6, 499)],
        &[(8, 999)],
        &[(12, 199)],
    ];
    for (agent, arms) in game.rosters[0].iter_mut().zip(arms) {
        agent.weapons = [(0, 0); 8];
        agent.weapons[..arms.len()].copy_from_slice(arms);
    }
    let mut w = begun(&dir, 17, &game);
    let order = |code, a, b, c| Order { code, a, b, c };
    let orders = [
        (11, order(7, 39250, 0, 0)),
        (19, order(8, 8192, 12288, 128)),
        (59, order(8, 8192, 12288, 128)),
        (89, order(7, 39286, 0, 0)),
        (109, order(6, 1, 0, 0)),
        (115, order(7, 39322, 0, 0)),
    ];
    let mut seen = Vec::new();
    while w.tick < 264 {
        let now = w.tick;
        for (_, o) in orders.iter().filter(|o| o.0 == now) {
            w.order(0, *o);
        }
        w.step();
        if [213, 238, 264].contains(&w.tick) {
            seen.push((w.rng.0, records(&w)));
        }
    }
    assert_eq!(w.calendar.as_ref().unwrap().money, 150_000);
    let theirs = [
        (1758, 7_175_896_869_700_060_474),
        (36247, 1_261_621_667_412_493_683),
        (29149, 6_123_553_815_794_428_340),
    ];
    assert_eq!(seen, theirs);
}

/// The screens between missions as the original's, in all 64000 bytes: the
/// main menu with the mouse on its last line, the world map, the first
/// briefing, the team.
#[test]
fn the_screens_are_the_originals() {
    let Some(dir) = dir() else { return };
    let setup = Setup {
        dir,
        saves: None,
        language: Language::English,
        sound: true,
    };
    let game = Campaign::start_of(Edition::Revolt);
    let mut menu = Menu::new(setup, Entry::Title, game).unwrap();
    let mut now = Clock::default();
    let mut pass = |menu: &mut Menu| loop {
        now.hundredths = (now.hundredths + 6) % 6000;
        now.ticks += 7;
        let step = menu.step(now).unwrap();
        if step.show && !step.frame {
            break;
        }
    };
    menu.press((1, 1));
    menu.release();
    pass(&mut menu);
    pass(&mut menu);
    let mut seen = Vec::new();
    menu.moved((320, 310));
    pass(&mut menu);
    pass(&mut menu);
    seen.push(fnv(&menu.page.shown));
    menu.moved((320, 200));
    // F2, and Enter twice; each page an hour's start on.
    for key in [0x3C, 0x1C, 0x1C] {
        menu.key(key);
        pass(&mut menu);
        menu.key(key | 0x80);
        pass(&mut menu);
        if key == 0x1C {
            pass(&mut menu);
        }
        menu.game.calendar.count = 2;
        pass(&mut menu);
        seen.push(fnv(&menu.page.shown));
    }
    let theirs = [
        12_065_625_693_830_839_167,
        7_275_932_302_032_383_039,
        14_450_669_020_720_792_234,
        13_111_729_444_355_813_775,
    ];
    assert_eq!(seen, theirs);
}
