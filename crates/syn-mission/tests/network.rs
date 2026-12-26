//! A network game over the mission's own loop: two and more missions on the
//! ten maps. Skips without game data.

mod common;

use common::{Chance, End, Hub};
use std::cell::RefCell;
use std::rc::Rc;
use syn_engine::command::Button;
use syn_engine::network::{Company, Event, Sent};
use syn_engine::newgame::NewGame;
use syn_engine::orders::Order;
use syn_mission::{Files, Mission, Others, Out, Quiet};

fn files() -> Option<Rc<Files>> {
    let dir = syn_formats::data_dir_for_tests()?;
    Some(Rc::new(Files::load(&dir).unwrap()))
}

struct Table {
    missions: Vec<Mission>,
    ends: Vec<End>,
    hub: Rc<RefCell<Hub>>,
}

fn table(files: &Rc<Files>, map: u16, players: usize) -> Table {
    let company = Company {
        roster: NewGame::first().rosters[0],
        money: 100_000,
    };
    let companies = vec![company; players];
    let hub = Rc::new(RefCell::new(Hub::default()));
    let begin =
        |me| Mission::begin_network(files.clone(), map, &companies, me, None, 0).expect("begins");
    Table {
        missions: (0..players).map(begin).collect(),
        ends: (0..players)
            .map(|me| End {
                hub: hub.clone(),
                me: me as u8,
                come: 0,
            })
            .collect(),
        hub,
    }
}

impl Table {
    fn turn(&mut self) {
        self.hub.borrow_mut().turn();
    }

    /// Everyone's mouse somewhere, a button now and then; and orders of another's
    /// making: at the others' people, which a mouse at random seldom finds.
    fn hands(&mut self, chance: &mut Chance, war: bool) {
        let players = self.missions.len();
        for me in 0..players {
            let m = &mut self.missions[me];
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
            if !war || chance.below(10) != 0 {
                continue;
            }
            let whom = 8 * chance.below(players as u64) as usize + chance.below(4) as usize;
            let Some(t) = m.world.thing_at((2 + 92 * whom) as u16) else {
                continue;
            };
            let near =
                |c: &mut Chance, v: i16| v.wrapping_add(c.below(0x300) as i16 - 0x180) as u16;
            let code = [0x23, 0x28, 8, 3, 0x31][chance.below(5) as usize];
            let order = Order {
                code,
                a: near(chance, t.x),
                b: near(chance, t.y),
                c: t.z as u16,
            };
            let sent = Sent {
                order,
                purse: 100_000,
            };
            self.ends[me].give(sent);
        }
    }

    fn agree(&self) -> usize {
        self.hub.borrow().agree()
    }
}

/// SYNDICATE_LONG=1: eight players and much longer; with --release.
#[test]
fn everyones_mission_is_the_same_on_all_ten_maps() {
    let Some(files) = files() else { return };
    let long = std::env::var_os("SYNDICATE_LONG").is_some();
    let (players, turns) = if long { (8, 6000) } else { (2, 500) };
    let (mut dead, mut left, mut played) = (0, 0, 0);
    for map in 90..=99 {
        let mut t = table(&files, map, players);
        let mut chance = Chance(map as u64 * 7919);
        let mut ticks = 0;
        let mut in_it = [true; 8];
        for turn in 0..turns {
            t.turn();
            t.hands(&mut chance, true);
            ticks += 7;
            // (Most of it in heaps, for the time the drawing takes.)
            if turn > 40 && turn % 40 != 0 {
                continue;
            }
            for (n, (m, e)) in t.missions.iter_mut().zip(&mut t.ends).enumerate() {
                if !in_it[n] {
                    continue;
                }
                e.come = e.hub.borrow().turns.len();
                let step = m.step_with(ticks, &mut Quiet, Some(e));
                // Whoever has lost all four is out after eight seconds.
                if step.out.is_some() {
                    assert_eq!(step.out, Some(Out::Over));
                    assert!(m.world.team().all(|i| m.world.things[i].flags & 0x100 != 0));
                    in_it[n] = false;
                    left += 1;
                    e.hub.borrow_mut().given.push(Event::Left(n as u8));
                } else {
                    assert!(step.drawn);
                }
            }
        }
        played += t.agree();
        let w = &t.missions[0].world;
        let team = |n: i32| (0..4).map(move |k| 2 + 92 * (8 * n + k));
        dead += (0..players as i32)
            .flat_map(team)
            .filter(|&p| w.thing_at(p as u16).is_some_and(|t| t.flags & 0x100 != 0))
            .count();
    }
    // There was something to agree on.
    println!("{dead} dead, {left} lost, {played} digests");
    assert!(dead > 3 && played > 1_000);
}

#[test]
fn a_line_that_stops_and_starts_is_made_up_for() {
    let Some(files) = files() else { return };
    let mut t = table(&files, 90, 2);
    let mut chance = Chance(5);
    let mut ticks = 0;
    let mut drawn = 0;
    for turn in 0..1000u32 {
        t.turn();
        t.hands(&mut chance, false);
        ticks += 7;
        // The first has every turn at once; to the second they come in heaps,
        // and none for a minute.
        t.ends[0].come = turn as usize + 1;
        if turn % 5 == 0 && !(300..500).contains(&turn) {
            t.ends[1].come = turn as usize + 1;
        }
        for (n, (m, e)) in t.missions.iter_mut().zip(&mut t.ends).enumerate() {
            let step = m.step_with(ticks, &mut Quiet, Some(e));
            drawn += (n == 1 && step.drawn) as u32;
        }
    }
    let seen = t.agree();
    assert!((790..830).contains(&drawn), "{drawn}");
    // Those caught up with unseen are told of once.
    assert!(seen > 1700, "{seen}");
}

#[test]
fn a_mission_is_played_again_from_its_turns() {
    let Some(files) = files() else { return };
    let mut t = table(&files, 91, 2);
    let mut chance = Chance(11);
    for n in 1..=600 {
        t.turn();
        t.hands(&mut chance, false);
        for (m, e) in t.missions.iter_mut().zip(&mut t.ends) {
            e.come = n as usize;
            m.step_with(7 * n, &mut Quiet, Some(e));
        }
    }
    // Someone leaves; a third machine begins now, for the second player.
    t.hub.borrow_mut().given.push(Event::Left(0));
    t.turn();
    let want = {
        let (m, e) = (&mut t.missions[1], &mut t.ends[1]);
        e.come = 601;
        m.step_with(7 * 601, &mut Quiet, Some(e));
        m.world.digest()
    };
    let company = Company {
        roster: NewGame::first().rosters[0],
        money: 100_000,
    };
    let mut again =
        Mission::begin_network(files, 91, &[company.clone(), company], 1, None, 0).unwrap();
    let e = &mut t.ends[1];
    let mut steps = 0;
    while again.world.tick < 601 {
        again.step_with(9_000_000 + 7 * steps, &mut Quiet, Some(e));
        steps += 1;
    }
    assert_eq!(again.world.digest(), want);
    // 400 at once; the last as ever.
    assert!(steps < 10, "{steps}");
}

#[test]
fn keys_neither_pause_nor_hurry_it_and_escape_leaves() {
    let Some(files) = files() else { return };
    let mut t = table(&files, 90, 2);
    for key in [0x19, 0x3D, 0x3E] {
        t.missions[0].key(key);
    }
    for n in 1..=30 {
        t.turn();
        t.missions[0].key(if n % 2 == 0 { 0x3E } else { 0xBE });
        t.ends[0].come = n as usize;
        let step = t.missions[0].step_with(7 * n, &mut Quiet, Some(&mut t.ends[0]));
        assert!(step.drawn);
    }
    assert_eq!(t.missions[0].switches().speed, 7);
    t.missions[0].key(1);
    t.turn();
    t.turn();
    t.ends[0].come = 32;
    let mut out = None;
    for n in 31..34 {
        out = out.or(t.missions[0]
            .step_with(7 * n, &mut Quiet, Some(&mut t.ends[0]))
            .out);
    }
    assert_eq!(out, Some(Out::Over));
}
