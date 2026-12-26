//! The team put in again in the middle of a mission (order 0x17). Expectations
//! by hand from 0x26E94 and 0x24C80, AR 0x27C87 and AR 0x2DC20.

use crate::{
    command::{Input, Mode, Ui},
    edition::Edition,
    newgame::Recruit,
    orders::{Order, Outcome},
    orders_tests::{gun_at, person, squad},
    thing::{flag, kind, Body, Level, Status},
    World,
};

/// `n` agents in places 1 to n, health 16, each with a pistol of 13 shots, but
/// the first with the leg upgrade 2 as well.
fn roster(n: usize) -> [[Recruit; 18]; 8] {
    let mut all = [[Recruit::NOBODY; 18]; 8];
    for (k, r) in all[0].iter_mut().enumerate().take(n) {
        (r.name, r.health, r.place) = (k as u8, 16, k as u8 + 1);
        r.mods = if k == 0 { 4 } else { 0 };
        r.weapons[0] = (1, 13);
    }
    all
}

/// Agent 0 with a nearly empty Uzi and the laser it picked up, that one in its
/// hand; agent 1 with one gun; 2 dead, with nothing; 3 with an empty one.
fn battered() -> World {
    let mut w = squad(&[(0, 2, 1), (0, 6, 300), (1, 2, 3), (3, 2, -1)]);
    w.set_rosters(roster(4));
    w.ped_mut(0).in_hand = gun_at(1);
    w.ped_mut(0).health = 5;
    let dead = &mut w.things[2];
    (dead.state, dead.x) = (0x10, 0x5555);
    dead.flags |= flag::DOWN | flag::BUSY;
    w.ped_mut(2).health = 0xFFFF;
    w
}

const AGAIN: Order = Order {
    code: 0x17,
    a: 0,
    b: 0,
    c: 0,
};

fn arms(w: &World, i: usize) -> Vec<(u16, u8, i16)> {
    let (mut found, mut at) = (Vec::new(), w.ped(i).weapon);
    while let Some(k) = w.index_of(at).filter(|_| at != 0) {
        let Body::Weapon(g) = w.things[k].body else {
            panic!("no weapon")
        };
        found.push((at, w.things[k].state, g.ammo));
        at = g.next;
    }
    found
}

#[test]
fn the_team_is_sound_again_where_it_is_with_what_it_brought() {
    for code in [0x17, 0x37] {
        let mut w = battered();
        assert_eq!(w.order(0, Order { code, ..AGAIN }), Outcome::Done);
        for i in 0..4 {
            assert_eq!((w.things[i].state, w.ped(i).health), (0, 16));
            assert_eq!(w.things[i].flags & (flag::DOWN | flag::BUSY), 0);
            assert_eq!(w.ped(i).kind, 2 | kind::IN_TEAM);
            // One after the other: what is let go of is there for the next.
            assert_eq!(arms(&w, i), [(gun_at(i), 1, 13)]);
        }
        assert_eq!(w.things[2].x, 0x5555);
        // 0x28, and 8 for each step of the legs.
        assert_eq!((w.ped(0).own_speed, w.ped(1).own_speed), (0x38, 0x28));
        // The hand is left alone: the laser's record is agent 1's pistol now.
        assert_eq!(w.ped(0).in_hand, gun_at(1));
        assert_eq!(w.in_hand(0), Some((1, 13)));
    }
}

#[test]
fn a_weapon_that_is_no_more_can_stay_in_the_hand() {
    let mut w = battered();
    w.set_rosters(roster(1));
    w.order(0, AGAIN);
    // Nobody else in the roster: their records are freed.
    assert!((1..4).all(|i| w.things[i].freed));
    let laser = w.index_of(gun_at(1)).unwrap();
    assert!(w.things[laser].freed && w.ped(0).in_hand == gun_at(1));
    // The original looks at the record, not at whether it is in use.
    assert_eq!(w.in_hand(0), Some((6, 300)));
    for code in [0x0F, 0x14, 8] {
        let (a, b, c) = (0x3000, 0x3000, 0x80);
        w.order(0, Order { code, a, b, c });
        (0..30).for_each(|_| w.tick());
    }
    assert_eq!(w.ped(0).status, Status::Ok);
}

#[test]
fn the_data_disk_sets_the_hand_up_again_as_well() {
    let mut w = battered();
    let (mut ui, _) = Ui::begin(&w);
    (ui.mode, ui.pick, ui.slot, ui.right_held) = (Mode::Group, 3, 2, true);
    // The first game leaves it as it is.
    assert!(!w.obey(&mut ui, AGAIN));
    assert_eq!((ui.mode, ui.pick, ui.slot), (Mode::Group, 3, 2));
    let mut w = battered();
    w.set_edition(Edition::Revolt);
    w.ped_mut(1).leader = person(0);
    w.ped_mut(1).levels[0].now = 0xFF;
    // Another player's team is no business of this one's hand.
    w.ending.local = 1;
    assert_eq!(w.order(0, AGAIN), Outcome::Done);
    w.ending.local = 0;
    assert!(w.obey(&mut ui, AGAIN));
    assert_eq!((ui.mode, ui.pick, ui.slot), (Mode::One, 1, 0));
    assert!(ui.right_held);
    let rest = Level {
        lag: 0x80,
        now: 0x80,
        aim: 0x80,
        forced: 0,
    };
    assert_eq!((w.ped(1).leader, w.ped(1).levels), (0, [rest; 3]));
}

#[test]
fn all_three_keys_ask_for_it() {
    let mut w = battered();
    let (mut ui, _) = Ui::begin(&w);
    let keys = Input {
        reinforce: true,
        ..Input::default()
    };
    assert_eq!(w.command(&mut ui, &keys).0, AGAIN);
}
