//! Where a click does something (`Menu::spots`): on every screen of both games each of those
//! places is clicked, and compared with the same moments with the mouse there and no click.

use std::path::PathBuf;
use syn_engine::Edition;
use syn_menu::{Campaign, Clock, Entry, Language, Leave, Menu, Screen, Setup};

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
    left: Option<Leave>,
}

impl Play {
    fn new(dir: &std::path::Path, edition: Edition, entry: Entry) -> Play {
        let setup = Setup {
            dir: dir.into(),
            saves: None,
            language: Language::English,
            sound: true,
        };
        let mut menu = Menu::new(setup, entry, Campaign::start_of(edition)).unwrap();
        menu.others = true;
        let (now, left) = (Clock::default(), None);
        Play { menu, now, left }
    }

    /// Until it hears of the mouse again, a few passes at least; or it is left.
    fn on(&mut self) {
        for n in 0..4000 {
            if self.left.is_some() || n > 20 && self.menu.listens() {
                return;
            }
            self.step();
        }
        panic!("{:?} is not come into", self.menu.screen());
    }

    fn step(&mut self) {
        self.now.hundredths = (self.now.hundredths + 6) % 6000;
        self.now.ticks += 7;
        self.left = self.menu.step(self.now).unwrap().leave;
    }

    fn key(&mut self, byte: u8) {
        self.menu.key(byte);
        self.step();
        self.menu.key(byte | 0x80);
        self.on();
    }

    fn click(&mut self, at: (u16, u16)) {
        self.menu.moved(at);
        self.menu.press(at);
        self.on();
        self.menu.release();
        self.on();
    }

    fn rich(&mut self) {
        self.menu.game.calendar.money = 1_000_000;
    }
}

const ENTER: u8 = 0x1C;

fn to_team(p: &mut Play) {
    p.rich();
    [0x3C, ENTER, ENTER].into_iter().for_each(|k| p.key(k));
}

fn to_research(p: &mut Play) {
    to_team(p);
    p.click((80, 247));
}

type Way = (&'static str, Screen, Entry, fn(&mut Play));
const WAYS: [Way; 17] = [
    ("main menu", Screen::MainMenu, Entry::Back, |_| {}),
    ("configure", Screen::Configure, Entry::Back, |p| p.key(0x3B)),
    ("logo", Screen::Configure, Entry::Back, |p| {
        p.key(0x3B);
        p.click((450, 75));
    }),
    ("name", Screen::Configure, Entry::Back, |p| {
        p.key(0x3B);
        p.click((450, 123));
    }),
    ("map", Screen::Map, Entry::Back, |p| p.key(0x3C)),
    ("own territory", Screen::Map, Entry::Back, |p| {
        let c = &mut p.menu.game.calendar;
        c.territories[9].owner = c.local;
        p.key(0x3C);
    }),
    ("games", Screen::LoadSave, Entry::Back, |p| p.key(0x3D)),
    ("briefing", Screen::Brief, Entry::Back, |p| {
        p.rich();
        p.key(0x3C);
        p.key(ENTER);
    }),
    ("team", Screen::Team, Entry::Back, to_team),
    ("roster", Screen::Team, Entry::Back, |p| {
        to_team(p);
        p.click((80, 275));
    }),
    ("mods", Screen::Team, Entry::Back, |p| {
        to_team(p);
        p.click((80, 303));
    }),
    ("a mod", Screen::Team, Entry::Back, |p| {
        to_team(p);
        p.click((80, 303));
        p.click((560, 116));
    }),
    ("a weapon", Screen::Team, Entry::Back, |p| {
        to_team(p);
        p.click((560, 116));
    }),
    ("a weapon not full", Screen::Team, Entry::Back, |p| {
        p.menu.game.rosters[0]
            .iter_mut()
            .for_each(|r| r.weapons[0].1 = 3);
        to_team(p);
        p.click((380, 320));
    }),
    ("research", Screen::Research, Entry::Back, to_research),
    ("what research costs", Screen::Research, Entry::Back, |p| {
        to_research(p);
        p.click((80, 92));
    }),
    ("debriefing", Screen::Debrief, Entry::Dropped, |_| {}),
];

#[test]
fn a_click_on_each_of_them_does_something() {
    for (dir, edition) in games() {
        for (name, screen, entry, way) in WAYS {
            let come = || {
                let mut p = Play::new(&dir, edition, entry);
                p.on();
                way(&mut p);
                assert_eq!(p.menu.screen(), screen, "{edition:?} {name}");
                p
            };
            let spots = come().menu.spots();
            let mut idle = Vec::new();
            for r in &spots {
                let at = ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
                assert!(at.0 < 640 && at.1 < 400, "{edition:?} {name} {r:?}");
                let [with, without] = [true, false].map(|click| {
                    let mut p = come();
                    p.menu.moved(at);
                    if click {
                        p.menu.press(at);
                    }
                    p.on();
                    let held = p.menu.page.shown.clone();
                    p.menu.release();
                    p.on();
                    let g = &p.menu.game;
                    let c = &g.calendar;
                    let kept = (g.picked, c.money, g.slots, g.rosters[0].to_vec());
                    let r = &c.research;
                    let kept = (kept, r.kind, r.item, r.cost());
                    (
                        p.left,
                        p.menu.screen(),
                        kept,
                        held,
                        p.menu.page.shown.clone(),
                    )
                });
                if with == without {
                    idle.push(*r);
                }
            }
            // (But what is picked already: a territory, an agent and a list, a weapon.)
            let picked = match name {
                "map" | "own territory" | "a mod" | "a weapon" | "research" => 1,
                "a weapon not full" => 1,
                "team" | "roster" | "mods" => 2,
                _ => 0,
            };
            assert_eq!(idle.len(), picked, "{edition:?} {name}: {idle:?}");
        }
    }
}
