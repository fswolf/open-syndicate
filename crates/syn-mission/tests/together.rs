//! The campaign's missions played by several with one team, over the mission's own
//! loop. Skips without game data. SYNDICATE_LONG=1: much longer; with --release.

mod common;

use common::{Chance, End, Hub};
use std::cell::RefCell;
use std::rc::Rc;
use syn_engine::calendar::Calendar;
use syn_engine::command::Button;
use syn_engine::ending::bit;
use syn_engine::network::{Event, Sent};
use syn_engine::newgame::NewGame;
use syn_engine::orders::Order;
use syn_engine::rng::Rng;
use syn_engine::start::Start;
use syn_engine::Edition;
use syn_mission::{Files, Mission, Others, Out, Quiet};

const COLOURS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

/// The two games' files, as many as there are, with what a new game begins with.
fn games() -> Vec<(Rc<Files>, Start, Calendar)> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let new = NewGame::first();
    let mut all = vec![(
        Rc::new(Files::load(&dir).unwrap()),
        new.start(),
        new.calendar(0),
    )];
    if let Some(dir) = syn_formats::revolt_dir(&dir) {
        let files = Files::load_of(&dir, Edition::Revolt).unwrap();
        let (new, _) = NewGame::revolt(&mut Rng(0));
        all.push((Rc::new(files), new.start(), new.calendar(0)));
    }
    // It is soon midnight: a day has 1008 passes.
    all.iter_mut().for_each(|g| g.2.count = 985);
    all
}

fn long() -> bool {
    std::env::var_os("SYNDICATE_LONG").is_some()
}

/// All fifty, or some of them.
fn missions() -> impl Iterator<Item = u16> {
    (1..=50).filter(|n| long() || n % 6 == 1)
}

struct Table {
    missions: Vec<Mission>,
    ends: Vec<End>,
    hub: Rc<RefCell<Hub>>,
    ticks: u32,
}

impl Table {
    fn new((files, start, calendar): &(Rc<Files>, Start, Calendar), n: u16, of: usize) -> Table {
        let hub = Rc::new(RefCell::new(Hub::default()));
        let begin = |you| {
            let (files, calendar) = (files.clone(), calendar.clone());
            Mission::begin_together(files, n, start, calendar, COLOURS, (of, you), 0).unwrap()
        };
        let end = |me| End {
            hub: hub.clone(),
            me: me as u8,
            come: 0,
        };
        Table {
            missions: (0..of).map(begin).collect(),
            ends: (0..of).map(end).collect(),
            hub,
            ticks: 0,
        }
    }

    fn turn(&mut self) {
        self.hub.borrow_mut().turn();
        self.ticks += 7;
    }

    /// Player `n` has all the turns there are, and plays what it can at once.
    fn play(&mut self, n: usize) -> Option<Out> {
        self.ends[n].come = self.hub.borrow().turns.len();
        self.missions[n]
            .step_with(self.ticks, &mut Quiet, Some(&mut self.ends[n]))
            .out
    }

    /// A turn, played by all.
    fn all(&mut self) -> Vec<Option<Out>> {
        self.turn();
        (0..self.missions.len()).map(|n| self.play(n)).collect()
    }

    /// Everyone's mouse somewhere and a button now and then, and walks and shots at
    /// whatever the mouse would not find.
    fn hands(&mut self, chance: &mut Chance) {
        for (m, e) in self.missions.iter_mut().zip(&mut self.ends) {
            if chance.below(6) == 0 {
                m.mouse = (chance.below(639) as u16, chance.below(399) as u16);
            }
            let at = m.mouse;
            match chance.below(14) {
                0 => m.press(Button::Left, at),
                1 => m.press(Button::Right, at),
                _ => {
                    m.release(Button::Left);
                    m.release(Button::Right);
                }
            }
            let whom = 2 + 92 * chance.below(256) as u16;
            let Some(t) = m.world.thing_at(whom).filter(|_| chance.below(12) == 0) else {
                continue;
            };
            let codes = [3, 0x23, 8, 0x28, 4, 0x31, 0x3A, 9];
            let code = codes[chance.below(codes.len() as u64) as usize];
            let order = match code {
                4 | 9 => Order {
                    code: 4,
                    a: whom,
                    ..Order::default()
                },
                _ => Order {
                    code,
                    a: t.x as u16,
                    b: t.y as u16,
                    c: t.z as u16,
                },
            };
            e.give(Sent { order, purse: 0 });
        }
    }
}

/// With one player it is the mission played alone, to the last number: the computer
/// players, the objectives, the calendar with its days and taxes.
#[test]
fn for_one_it_is_the_mission_played_alone() {
    for game in games() {
        let (files, start, calendar) = &game;
        for number in missions() {
            let passes = if long() { 600 } else { 50 };
            let mut t = Table::new(&game, number, 1);
            let given = Some(calendar.clone());
            let mut alone =
                Mission::begin(files.clone(), number, start, given, COLOURS, 0).unwrap();
            let mut chance = Chance(number as u64);
            let mut ends = (None, None);
            for _ in 0..passes {
                // The same orders at the same passes, by two ways. (None once it is over:
                // there is no pass for them.)
                if let (0, true, Some(p)) = (
                    chance.below(40),
                    alone.world.ending.running(),
                    alone.world.thing_at(2 + 92 * chance.below(256) as u16),
                ) {
                    let order = Order {
                        code: [0x23, 0x28][chance.below(2) as usize],
                        a: p.x as u16,
                        b: p.y as u16,
                        c: p.z as u16,
                    };
                    alone.world.order(0, order);
                    let sent = Sent { order, purse: 0 };
                    t.hub.borrow_mut().given.push(Event::Order(0, sent));
                }
                t.turn();
                ends = (t.play(0), alone.step(t.ticks, &mut Quiet).out);
                let (a, b) = (&t.missions[0].world, &alone.world);
                assert_eq!(a.hash(), b.hash(), "mission {number}, pass {}", b.tick);
                assert_eq!(a.calendar, b.calendar);
                assert_eq!(a.objectives(), b.objectives());
                assert_eq!(a.ending.flags, b.ending.flags);
                assert_eq!(a.tallies, b.tallies);
                if ends.0.is_some() {
                    break;
                }
            }
            assert_eq!(ends.0, ends.1);
        }
    }
}

#[test]
fn everyones_mission_is_the_same_in_the_whole_campaign() {
    let turns = if long() { 600 } else { 60 };
    let (mut lost, mut won, mut digests, mut dead) = (0, 0, 0, 0);
    for game in games() {
        for number in missions() {
            let of = 2 + number as usize % 3;
            let mut t = Table::new(&game, number, of);
            let mut chance = Chance(number as u64 * 7919);
            let mut out = vec![None; of];
            for turn in 0..turns {
                t.hands(&mut chance);
                t.turn();
                for (n, out) in out.iter_mut().enumerate() {
                    // The first sees every turn; to the others they come late, in heaps.
                    if out.is_none() && (n == 0 || turn % (7 * n) == 0) {
                        *out = t.play(n);
                    }
                }
                if out[0].is_some() {
                    break;
                }
            }
            for (n, out) in out.iter_mut().enumerate() {
                for _ in 0..3 * turns {
                    if out.is_some() || t.missions[n].world.tick as usize == turns {
                        break;
                    }
                    t.ticks += 7;
                    *out = t.play(n);
                }
            }
            digests += t.hub.borrow().agree();
            // Over at one, over at all, and in the same way.
            assert!(out.iter().all(|o| *o == out[0]), "{number}: {out:?}");
            let ends: Vec<_> = t.missions.iter().map(|m| m.world.ending.flags).collect();
            let ticks: Vec<_> = t.missions.iter().map(|m| m.world.tick).collect();
            assert!(ends.iter().all(|e| *e == ends[0]), "{number}: {ends:?}");
            assert!(ticks.iter().all(|e| *e == ticks[0]), "{number}: {ticks:?}");
            lost += (ends[0] & bit::FAILED != 0) as u32;
            won += (ends[0] & bit::DONE != 0) as u32;
            let w = &t.missions[0].world;
            dead += w.things.iter().filter(|t| t.flags & 0x100 != 0).count();
        }
    }
    println!("{lost} lost, {won} won, {dead} down, {digests} digests");
}

#[test]
fn who_comes_in_again_has_the_same_mission_and_the_agents_of_who_left() {
    for game in games() {
        let mut t = Table::new(&game, 2, 3);
        let mut chance = Chance(77);
        for _ in 0..300 {
            t.hands(&mut chance);
            t.all();
        }
        t.hub.borrow_mut().given.push(Event::Left(1));
        t.all();
        let owner = t.missions[0].world.together.unwrap().owner;
        assert!(
            owner.iter().all(|&o| o == Some(0) || o == Some(2)),
            "{owner:?}"
        );
        // The third's program is begun again, from nothing.
        let mut again = Table::new(&game, 2, 3);
        let mut m = again.missions.remove(2);
        let mut steps = 0;
        while m.world.tick < 301 {
            m.step_with(9_000 + 7 * steps, &mut Quiet, Some(&mut t.ends[2]));
            steps += 1;
        }
        assert_eq!(m.world.digest(), t.missions[2].world.digest());
        assert!(steps < 10, "{steps}");
        t.hub.borrow().agree();
    }
}

fn tap(t: &mut Table, n: usize, key: u8) -> Vec<Option<Out>> {
    t.missions[n].key(key);
    let mut outs = t.all();
    t.missions[n].key(key | 0x80);
    for _ in 0..3 {
        // (Whoever is out is not to be asked again.)
        t.turn();
        for (n, out) in outs.iter_mut().enumerate() {
            if out.is_none() {
                *out = t.play(n);
            }
        }
    }
    outs
}

#[test]
fn the_ways_out() {
    const ESCAPE: u8 = 1;
    const SPACE: u8 = 0x39;
    let Some(game) = games().into_iter().next() else {
        return;
    };
    let begin = |flags| {
        let mut t = Table::new(&game, 1, 2);
        (0..20).for_each(|_| drop(t.all()));
        for m in &mut t.missions {
            m.world.ending.flags |= flags;
        }
        t
    };
    let (over, dropped) = (Some(Out::Over), Some(Out::Dropped));
    // Undecided, Space is nothing, and P stops nobody; a guest goes alone.
    let mut t = begin(0);
    assert_eq!(tap(&mut t, 1, SPACE), [None, None]);
    assert_eq!(tap(&mut t, 0, 0x19), [None, None]);
    assert_eq!(tap(&mut t, 1, ESCAPE), [None, dropped]);
    // The host ends it, by Escape or F10: left, for both.
    for key in [ESCAPE, 0x44] {
        let mut t = begin(0);
        assert_eq!(tap(&mut t, 0, key), [over, over]);
        for m in &t.missions {
            assert_eq!(m.world.ending.flags, bit::LEFT);
        }
    }
    // Won, it is over when both have seen enough.
    let mut t = begin(bit::DONE);
    assert_eq!(tap(&mut t, 1, SPACE), [None, None]);
    assert_eq!(tap(&mut t, 1, SPACE), [None, None]);
    assert_eq!(tap(&mut t, 0, ESCAPE), [over, over]);
    assert_eq!(t.missions[1].world.ending.flags, bit::DONE);
    assert_eq!(t.missions[0].world.digest(), t.missions[1].world.digest());
    // Who does not want to wait does not have to.
    let mut t = begin(bit::DONE);
    assert_eq!(tap(&mut t, 1, SPACE), [None, None]);
    assert_eq!(tap(&mut t, 1, ESCAPE), [None, dropped]);
    let mut t = begin(bit::DONE);
    assert_eq!(tap(&mut t, 0, SPACE), [None, None]);
    assert_eq!(tap(&mut t, 0, ESCAPE), [over, over]);
}
