//! The port's own letters, on the shipped files of both games. Skip without them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use syn_engine::Edition;
use syn_menu::{Campaign, Clock, Entry, Language, Menu, Plane, Screen, Setup, Sprites};

/// Where the sets of letters begin.
const SETS: [usize; 8] = [0x54, 0xDD, 0x166, 0x1EF, 0x278, 0x301, 0x38A, 0x413];
/// The set the briefing is in.
const TOLD: usize = 0x166;

fn games() -> Vec<(PathBuf, Edition)> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let other = syn_formats::revolt_dir(&dir).map(|d| (d, Edition::Revolt));
    let mut games = vec![(dir, Edition::Syndicate)];
    games.extend(other);
    games
}

fn sprites((dir, edition): &(PathBuf, Edition)) -> Sprites {
    let bank = match edition {
        Edition::Syndicate => "MSPR-0",
        Edition::Revolt => "MSPR-0-D",
    };
    Sprites::load(dir, bank, &SETS).unwrap()
}

/// Every set has all letters, and all but the titles', which has no numbers, those. (Nor has the
/// original.)
#[test]
fn every_set_is_drawn_anew() {
    for game in games() {
        let sprites = sprites(&game);
        let accents = 0x80..=0x9A;
        let accents = accents
            .filter(|c| ![0x91, 0x92].contains(c))
            .chain(0xA0..=0xA5);
        for set in SETS {
            let titles = set >= 0x38A;
            let letters = (b'A'..=b'Z').chain(accents.clone());
            for c in letters.chain((b'0'..=b'9').filter(|_| !titles)) {
                let clear = sprites.clear(set + c as usize - 0x20);
                assert!(clear.is_some(), "{:?} {set:X} {c:X}", game.1);
            }
            // The blank and the empty boxes are not letters.
            assert!(sprites.clear(set).is_none());
            assert!(sprites.clear(set + 0x5B).is_none());
        }
        // Nor is any other sprite.
        assert!((0..0x54).all(|n| sprites.clear(n).is_none()));
    }
}

#[test]
fn every_briefing_can_be_read_in_them() {
    for game in games() {
        let sprites = sprites(&game);
        let mut all = BTreeSet::new();
        for file in std::fs::read_dir(&game.0).unwrap().flatten() {
            let name = file.file_name().to_string_lossy().to_ascii_uppercase();
            if name.starts_with("MISS") && name.ends_with(".DAT") {
                all.extend(syn_formats::load(&game.0, &name).unwrap());
            }
        }
        assert!(all.len() > 40, "{all:?}");
        // (What sets a briefing out: ends of lines and pages, the bars between its parts. And
        // the data disk's last one in French says "{PAGE|11}", which nobody was to see: the
        // original has empty boxes for the braces, and so has the port.)
        let shown = all.iter().filter(|&&c| c > b' ' && !b"|\\{}".contains(&c));
        let missing = |c: &&u8| sprites.clear(TOLD + **c as usize - 0x20).is_none();
        let missing: Vec<_> = shown.filter(missing).collect();
        assert!(missing.is_empty(), "{:?} {missing:X?}", game.1);
    }
}

/// The clear page is the original's but for the letters, wherever those are drawn; and the
/// original's page has nothing of it.
#[test]
fn all_but_the_letters_is_the_originals() {
    for (dir, edition) in games() {
        for language in Language::ALL {
            let setup = Setup {
                dir: dir.clone(),
                saves: None,
                language,
                sound: false,
            };
            let mut menu = Menu::new(setup, Entry::Menu, Campaign::start_of(edition)).unwrap();
            let mut now = Clock::default();
            let mut seen = 0;
            // The main menu, the map, the briefing, the team.
            for key in [0x3Cu8, 0x1C, 0x1C, 0x1C] {
                for n in 0..150 {
                    now.hundredths = (now.hundredths + 6) % 6000;
                    now.ticks += 7;
                    menu.step(now).unwrap();
                    if n == 100 && menu.screen() == Screen::Team {
                        break;
                    }
                }
                seen += look(&menu.page.shown);
                menu.key(key);
                menu.step(now).unwrap();
                menu.key(key | 0x80);
            }
            assert!(seen > 20_000, "{edition:?} {language:?} {seen}");
        }
    }
}

/// How many dots of letters there are.
fn look(page: &Plane) -> usize {
    let clear = page.clear();
    let lettered: BTreeSet<usize> = page.letters().map(|l| l.0).collect();
    for (at, &c) in clear.iter().enumerate() {
        let of = at / 640 / 2 * 320 + at % 640 / 2;
        if !lettered.contains(&at) {
            assert_eq!(c, page.ground()[of]);
        }
    }
    // Where the two pages are not the same there is a letter of the original's: near it, in
    // the same letter's place, is one of ours.
    for (of, (a, b)) in page.iter().zip(page.ground()).enumerate() {
        // (Some of its signs have a stray dot or two of these colours beside them.)
        if a != b && ![44, 57].contains(a) {
            let (x, y) = (of % 320 * 2, of / 320 * 2);
            let near = (y.saturating_sub(8)..(y + 10).min(400))
                .flat_map(|y| (x.saturating_sub(8)..(x + 10).min(640)).map(move |x| y * 640 + x));
            assert!({ near }.any(|at| lettered.contains(&at)), "{x} {y}");
        }
    }
    lettered.len()
}
