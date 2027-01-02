//! The screens in every language, and the language changed on each of
//! them, in both games where their files are there.

use std::path::PathBuf;
use syn_engine::Edition;
use syn_menu::deal::Deal;
use syn_menu::{Campaign, Clock, Entry, Language, Menu, Screen, Setup};

const ALL: [Language; 5] = Language::ALL;

/// The games there are.
fn games() -> Vec<(PathBuf, Edition)> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let other = syn_formats::revolt_dir(&dir).map(|d| (d, Edition::Revolt));
    let mut games = vec![(dir, Edition::Syndicate)];
    games.extend(other);
    games
}

struct Play {
    menu: Menu,
    now: Clock,
}

impl Play {
    fn new(dir: &std::path::Path, edition: Edition, language: Language, entry: Entry) -> Play {
        let setup = Setup {
            dir: dir.into(),
            saves: None,
            language,
            sound: true,
        };
        let menu = Menu::new(setup, entry, Campaign::start_of(edition)).unwrap();
        let now = Clock::default();
        Play { menu, now }
    }

    /// Steps until a pass shows.
    fn pass(&mut self) {
        loop {
            self.now.hundredths = (self.now.hundredths + 6) % 6000;
            self.now.ticks += 7;
            let step = self.menu.step(self.now).unwrap();
            assert_eq!((step.leave, step.stopped), (None, None));
            if step.show && !step.frame {
                return;
            }
        }
    }

    fn passes(&mut self, n: u32) {
        (0..n).for_each(|_| self.pass());
    }

    fn key(&mut self, byte: u8) {
        for byte in [byte, byte | 0x80] {
            self.menu.key(byte);
            self.pass();
        }
        self.passes(2);
    }

    fn click(&mut self, at: (u16, u16)) {
        self.menu.moved(at);
        self.menu.press(at);
        self.menu.release();
        self.passes(3);
    }
}

/// To each screen, from the main menu or a mission.
const ENTER: u8 = 0x1C;
type Way = (Screen, Entry, fn(&mut Play));
const WAYS: [Way; 8] = [
    (Screen::MainMenu, Entry::Back, |_| {}),
    (Screen::Configure, Entry::Back, |p| p.key(0x3B)),
    (Screen::Map, Entry::Back, |p| p.key(0x3C)),
    (Screen::LoadSave, Entry::Back, |p| p.key(0x3D)),
    (Screen::Brief, Entry::Back, |p| {
        p.key(0x3C);
        p.key(ENTER);
    }),
    (Screen::Team, Entry::Back, |p| {
        [0x3C, ENTER, ENTER].into_iter().for_each(|k| p.key(k));
    }),
    (Screen::Research, Entry::Back, |p| {
        [0x3C, ENTER, ENTER].into_iter().for_each(|k| p.key(k));
        p.click((80, 247));
    }),
    (Screen::Debrief, Entry::Dropped, |_| {}),
];

#[test]
fn a_screen_in_another_language_is_as_if_come_into_in_it() {
    for (dir, edition) in games() {
        for (screen, entry, way) in WAYS {
            let at = |language, then: Language| {
                let mut p = Play::new(&dir, edition, language, entry);
                p.passes(3);
                way(&mut p);
                assert_eq!(p.menu.screen(), screen, "{edition:?}");
                p.menu.speak(then).unwrap();
                p.passes(2);
                p.menu.page.shown.clone()
            };
            let pages = ALL.map(|l| at(l, l));
            for (a, b) in (0..5).flat_map(|b| (0..b).map(move |a| (a, b))) {
                assert!(pages[a] != pages[b], "{edition:?} {screen:?} {a} {b}");
            }
            for (from, to) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)] {
                let page = at(ALL[from], ALL[to]);
                assert!(page == pages[to], "{edition:?} {screen:?} {from} to {to}");
            }
        }
    }
}

#[test]
fn what_was_bought_of_a_briefing_is_told_in_the_new_language() {
    for (dir, edition) in games() {
        let at = |language, then| {
            let mut p = Play::new(&dir, edition, language, Entry::Back);
            p.passes(3);
            p.key(0x3C);
            p.key(ENTER);
            // INFO and ENHANCE.
            p.click((560, 130));
            p.click((560, 180));
            let money = p.menu.game.calendar.money;
            p.menu.speak(then).unwrap();
            p.passes(2);
            assert_eq!(p.menu.game.calendar.money, money);
            p.menu.page.shown.clone()
        };
        let french = at(Language::French, Language::French);
        assert!(at(Language::English, Language::French) == french);
        assert!(at(Language::Italian, Language::French) == french);
    }
}

#[test]
fn a_language_changed_on_the_way_is_there_on_arrival() {
    for (dir, edition) in games() {
        // At every step of the way from the map into the briefing.
        let page = |change: Option<u32>| {
            let from = change.map_or(Language::Italian, |_| Language::English);
            let mut p = Play::new(&dir, edition, from, Entry::Back);
            p.passes(3);
            p.key(0x3C);
            p.menu.key(ENTER);
            for n in 0..60 {
                if change == Some(n) {
                    p.menu.speak(Language::Italian).unwrap();
                }
                p.now.hundredths += 6;
                p.now.ticks += 7;
                p.menu.step(p.now).unwrap();
                if n == 0 {
                    p.menu.key(ENTER | 0x80);
                }
            }
            assert_eq!(p.menu.screen(), Screen::Brief);
            p.menu.game.calendar.count = 338;
            p.passes(3);
            p.menu.page.shown.clone()
        };
        let straight = page(None);
        for n in 0..60 {
            assert!(
                page(Some(n)) == straight,
                "{edition:?}, changed at step {n}"
            );
        }
    }
}

#[test]
fn every_briefing_of_every_language_can_be_read_to_its_end() {
    for (dir, edition) in games() {
        for language in ALL {
            let mut p = Play::new(&dir, edition, language, Entry::Back);
            p.passes(3);
            p.menu.game.all_open = true;
            p.key(0x3C);
            let mut missions = Vec::new();
            for territory in 0..50 {
                p.menu.game.picked = territory;
                p.key(ENTER);
                assert_eq!(p.menu.screen(), Screen::Brief);
                missions.push(p.menu.game.mission);
                // All that can be bought, and page after page.
                p.menu.game.calendar.money = 10_000_000;
                (0..10).for_each(|_| p.click((560, 130)));
                (0..10).for_each(|_| p.click((480, 326)));
                // MAP.
                p.click((190, 360));
                assert_eq!(p.menu.screen(), Screen::Map);
            }
            missions.sort();
            assert!(missions.into_iter().eq(1..=50));
        }
    }
}

/// The words told outside the briefing, of every mission in every language: there, readable, and
/// more of them with every part bought.
#[test]
fn every_mission_is_told_of_outside_its_briefing() {
    for (dir, edition) in games() {
        for language in ALL {
            let p = Play::new(&dir, edition, language, Entry::Menu);
            for mission in 1..=50 {
                let tell = format!("{edition:?} {language:?} {mission}");
                let told = |info: u8| p.menu.told(mission, info);
                let first = told(0).unwrap_or_else(|| panic!("{tell}"));
                assert!(
                    !first.is_empty() && told(1) != Some(first.clone()),
                    "{tell}"
                );
                let mut before = first.join(" ");
                for info in 1..4 {
                    let Some(now) = told(info) else { break };
                    let now = now.join(" ");
                    assert!(now.starts_with(&before), "{tell}");
                    before = now;
                }
                let plain = |c: char| c.is_alphabetic() || c.is_ascii_graphic() || c == ' ';
                let odd: String = before.chars().filter(|&c| !plain(c)).collect();
                assert!(odd.chars().all(|c| "¿¡ºª«»".contains(c)), "{tell}: {odd:?}");
                assert!(!before.contains(['|', '\\']), "{tell}");
            }
        }
    }
}

/// Who buys INFO pays what it costs in their language, which for a few missions is not what it
/// costs in the host's: it is to be had all the same, and for no other price.
#[test]
fn a_part_is_bought_at_the_price_of_the_buyers_language() {
    let Some((dir, edition)) = games().into_iter().next() else {
        return;
    };
    let t = syn_menu::parcel::territory(23).unwrap();
    for (cost, had) in [(300, 1), (600, 1), (400, 0), (0, 0)] {
        let mut p = Play::new(&dir, edition, Language::English, Entry::Back);
        p.passes(3);
        p.menu.game.all_open = true;
        p.menu.game.calendar.money = 10_000;
        assert!(p.menu.deal(&[Deal::Info(t as u8, 0, cost)], (2, 1)));
        assert_eq!(p.menu.game.info[t], had, "{cost}");
        assert_eq!(p.menu.game.calendar.money, 10_000 - had as u32 * cost);
    }
}

/// As many parts as any language's file has can have been bought, by another player or before
/// the language was changed: the briefing and what is told outside it are there all the same.
#[test]
fn what_another_language_has_more_of_is_no_trouble() {
    for (dir, edition) in games() {
        for language in ALL {
            let mut p = Play::new(&dir, edition, language, Entry::Back);
            p.passes(3);
            p.menu.game.all_open = true;
            p.key(0x3C);
            for territory in 0..50 {
                p.menu.game.picked = territory;
                p.menu.game.info[territory as usize] = 9;
                p.key(ENTER);
                assert_eq!(p.menu.screen(), Screen::Brief);
                let told = p.menu.told(p.menu.game.mission, 9).unwrap();
                assert!(!told.is_empty());
                // All five, on the spot.
                for l in ALL {
                    p.menu.speak(l).unwrap();
                    p.pass();
                }
                p.menu.speak(language).unwrap();
                p.click((190, 360));
                assert_eq!(p.menu.screen(), Screen::Map);
            }
        }
    }
}
