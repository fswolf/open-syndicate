//! What a Persuadertron reaches, shown on the shipped missions of both games. Skip without them.

use std::rc::Rc;
use syn_engine::{between::WHOLE, newgame::NewGame, orders::Order, reach::Hint, screen, Edition};
use syn_mission::{Files, Mission, Quiet};

fn games() -> Vec<Rc<Files>> {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return Vec::new();
    };
    let dirs = [Some(dir.clone()), syn_formats::revolt_dir(&dir)];
    let files = |dir: std::path::PathBuf| {
        let edition = Edition::in_dir(&dir);
        Rc::new(Files::load_of(&dir, edition).unwrap())
    };
    dirs.into_iter().flatten().map(files).collect()
}

/// A mission a few passes on, the first agent's weapon of that type and in hand.
fn armed(files: &Rc<Files>, kind: u8, reach: bool) -> Mission {
    begun(files, 1, kind, reach)
}

fn begun(files: &Rc<Files>, number: u16, kind: u8, reach: bool) -> Mission {
    let start = NewGame::first_of(files.edition).start();
    let colours = std::array::from_fn(|n| n as u8);
    let mut m = Mission::begin(files.clone(), number, &start, None, colours, 0).unwrap();
    m.reach = reach;
    passes(&mut m, 5);
    let w = &mut m.world;
    let first = w.team().next().unwrap();
    let gun = w.things[first].ped().unwrap().weapon;
    let at = w.index_of(gun).unwrap();
    w.things[at].state = kind;
    let hold = Order {
        code: 7,
        a: gun,
        b: 0,
        c: 0,
    };
    w.order(0, hold);
    passes(&mut m, 5);
    m
}

fn passes(m: &mut Mission, n: usize) {
    (0..n).for_each(|_| _ = m.pass(&mut Quiet).unwrap());
}

fn count(m: &Mission, hint: Hint) -> usize {
    let dots = m.hints().map(|h| h.dots.as_slice()).unwrap_or(&[]);
    dots.iter().filter(|&&d| d == hint).count()
}

/// Its edge is on the ground round the agent, and on nothing else; and it is gone with the weapon.
#[test]
fn the_edge_is_round_whoever_has_one_in_hand() {
    for files in games() {
        let mut m = armed(&files, 1, true);
        let edge = count(&m, Hint::Edge);
        // A side is a quarter of the reach across the screen: 40 dots, or 136 with the best eyes,
        // which *American Revolt*'s agents have from the start. Half are gaps, some under the team.
        let first = m.world.team().next().unwrap();
        let eyes = m.world.things[first].ped().unwrap().mods as usize >> 11 & 3;
        assert_eq!(eyes, if files.edition.revolt() { 3 } else { 0 });
        let side = (160 + 128 * eyes) / 4;
        assert!((side..=2 * side).contains(&edge), "{edge} {side}");
        let dots = &m.hints().unwrap().dots;
        let there = |n: &usize| dots[*n] != Hint::None;
        let xs: Vec<_> = (0..dots.len()).filter(there).collect();
        let (left, right) = (
            xs.iter().map(|n| n % screen::WIDTH).min().unwrap(),
            xs.iter().map(|n| n % screen::WIDTH).max().unwrap(),
        );
        assert!(left > 0x80 && right - left <= 2 * side, "{left} {right}");
        let down = Order {
            code: 0xB,
            a: 0,
            b: 0,
            c: 0,
        };
        m.world.order(0, down);
        passes(&mut m, 2);
        assert!(m.hints().is_none());
        // Of a pistol there is none.
        assert!(armed(&files, 2, true).hints().is_none());
    }
}

/// The mission and its picture are the same with the hints and without.
#[test]
fn it_is_only_shown() {
    for files in games() {
        let (mut a, mut b) = (armed(&files, 1, true), armed(&files, 1, false));
        assert!(b.hints().is_none() && b.hints_between(WHOLE / 2).is_none());
        for _ in 0..40 {
            passes(&mut a, 1);
            passes(&mut b, 1);
            assert_eq!(a.world.digest(), b.world.digest());
            assert!(a.picture() == b.picture());
            assert!(a.hints_between(WHOLE / 2).is_some());
        }
    }
}

/// People who come near have a line round them, whether they would come or not.
#[test]
fn whoever_is_near_is_marked() {
    for files in games() {
        let (mut comes, mut not_yet) = (0, 0);
        for number in 1..=50 {
            let mut m = begun(&files, number, 1, true);
            for _ in 0..60 {
                passes(&mut m, 1);
                let most = |hint| count(&m, hint);
                (comes, not_yet) = (
                    comes.max(most(Hint::Comes)),
                    not_yet.max(most(Hint::NotYet)),
                );
            }
        }
        assert!(comes > 40 && not_yet > 40, "{comes} {not_yet}");
    }
}
