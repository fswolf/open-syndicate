//! Unit tests of people noticing each other; expectations are worked out by
//! hand from 0x31DF0, 0x31830, 0x316D0, 0x33120, 0x33660, 0x33740 and 0x337B0.
//!
//! Everyone stands in a row along x at y = 0x4080, so a distance is a
//! difference in x; heading 192 is toward smaller x, 64 toward larger.

use super::notice::{seen, Notable};
use crate::{
    orders_tests::{gun, gun_at, man, person},
    testing::{flat, level, run},
    thing::{flag, Body, Prop, Status, Thing, Why},
    World,
};
use syn_formats::game::Table;

const AGENT: u16 = 0x0002;
const ENEMY: u16 = 0x1002;
const POLICE: u16 = 0x0004;
const GUARD: u16 = 0x0008;
const CIVILIAN: u16 = 0x0001;

/// Where the one who reacts stands.
const HERE: i16 = 0x4880;

/// `people` are (record, kind, x), in table order: thing k is entry k.
/// `guns[k]` = (thing, type, ammo) becomes weapon record k, carried by that
/// thing; a thing's weapons are chained in that order. `extra` things come
/// after the people. All three level groups of everyone are at rest (they
/// pull nothing): a test raises the ones it needs.
fn row(people: &[(usize, u16, i16)], guns: &[(usize, u8, i16)], extra: Vec<Thing>) -> World {
    let mut things: Vec<Thing> = people
        .iter()
        .map(|&(n, kind, x)| Thing { x, ..man(n, kind) })
        .collect();
    for t in &mut things {
        if let Body::Ped(p) = &mut t.body {
            p.levels = [level(0x80, 0x80); 3];
        }
    }
    let mut weapons: Vec<Thing> = Vec::new();
    for (k, &(who, kind, ammo)) in guns.iter().enumerate() {
        match guns[..k].iter().rposition(|g| g.0 == who) {
            Some(b) => {
                if let Body::Weapon(w) = &mut weapons[b].body {
                    w.next = gun_at(k);
                }
            }
            None => {
                if let Body::Ped(p) = &mut things[who].body {
                    p.weapon = gun_at(k);
                }
            }
        }
        weapons.push(gun(k, kind, ammo));
    }
    things.extend(extra);
    things.extend(weapons);
    flat(things)
}

/// Group `g` of thing `i` pulls a quantity n by exactly n.
fn raise(w: &mut World, i: usize, g: usize) {
    w.ped_mut(i).levels[g] = level(0x80, 0xFF);
}

/// A static of a kind that is in the way of a look, at x.
fn post(x: i16) -> Thing {
    let body = Body::Static(Prop {
        event: 0,
        base_anim: 0,
        health: 10,
        attacker: 0,
    });
    Thing {
        state: 1,
        ..crate::testing::thing(Table::Statics, 0, (x, 0x4080), body)
    }
}

/// One call of 0x31830 that begins with people record `first`, with `list`
/// as the tick before left it.
fn round(w: &mut World, first: usize, list: &[(usize, u8)]) {
    w.watch = first as u16;
    w.noticed = list
        .iter()
        .map(|&(i, flags)| Notable { i, flags })
        .collect();
    w.notice();
}

/// State, +0x2A, +0x2C, +0x42 and the weapon in hand of thing `i`.
fn turn(w: &World, i: usize) -> (u8, u16, u16, u16, u16) {
    let p = w.ped(i);
    (w.things[i].state, p.quarry, p.object, p.counter, p.in_hand)
}

#[test]
fn who_is_worth_noticing() {
    // Thing: 0 a human player's agent, empty-handed; 1 another, firing a
    // type-2 weapon; 2 a computer player's agent holding a type-1 weapon
    // (which does not shoot); 3 a guard, empty-handed; 4 a guard with a gun
    // in hand; 5 a policeman with one, down; 6 a guard with one and a
    // leader; 7 a passer-by with one.
    let people = [
        (0, AGENT, 0x4080),
        (1, AGENT, 0x4180),
        (8, ENEMY, 0x4280),
        (16, GUARD, 0x4380),
        (17, GUARD, 0x4480),
        (18, POLICE, 0x4580),
        (19, GUARD, 0x4680),
        (20, CIVILIAN, 0x4780),
    ];
    let guns = [
        (1, 2, 10),
        (2, 1, 10),
        (4, 2, 10),
        (5, 2, 10),
        (6, 2, 10),
        (7, 2, 10),
    ];
    let mut w = row(&people, &guns, vec![]);
    for i in [1, 2, 4, 5, 6, 7] {
        w.ped_mut(i).in_hand = w.ped(i).weapon;
    }
    w.ped_mut(1).firing = 2;
    w.things[5].flags |= flag::DOWN;
    w.ped_mut(6).leader = person(0);
    // eax is left at four times the length the list had, also for someone
    // looked at and not put on it (the empty-handed guard).
    let mut left = Vec::new();
    for i in 0..5 {
        w.list_notable(i);
        left.push(w.left_in_ax);
    }
    assert_eq!(left, [0, 4, 8, 12, 12]);
    // Someone down, with a leader, or of a kind without bits 1..=3 is not
    // looked at: eax is not touched.
    w.left_in_ax = 99;
    for i in 5..8 {
        w.list_notable(i);
    }
    assert_eq!(w.left_in_ax, 99);
    let entry = |i, flags| Notable { i, flags };
    assert_eq!(
        w.noticed,
        [
            entry(0, seen::AGENT),
            entry(1, seen::AGENT | seen::ARMED | seen::FIRING),
            entry(2, seen::COMPUTER),
            entry(4, seen::ARMED),
        ]
    );
    // Weapon types 2..=9 count as armed.
    for kind in 0..0x14 {
        let mut w = row(&[(16, GUARD, HERE)], &[(0, kind, 10)], vec![]);
        w.ped_mut(0).in_hand = gun_at(0);
        w.list_notable(0);
        assert_eq!(w.noticed.len(), (2..=9).contains(&kind) as usize, "{kind}");
    }
    // A pointer below the weapon table is nothing in hand; one that is no
    // record at all cannot be followed.
    let mut w = row(&[(0, AGENT, HERE), (16, GUARD, 0x4080)], &[], vec![]);
    w.ped_mut(1).in_hand = person(0);
    w.list_notable(1);
    assert!(w.noticed.is_empty());
    w.ped_mut(1).in_hand = gun_at(0) + 1;
    w.list_notable(1);
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Object(gun_at(0) + 1)));
    // The list holds 256.
    w.noticed = vec![entry(0, seen::AGENT); 256];
    w.left_in_ax = 99;
    w.list_notable(0);
    assert_eq!((w.noticed.len(), w.left_in_ax), (256, 99));
}

#[test]
fn eight_at_a_time_round_the_table() {
    // Passers-by in records 0..=9 and a computer player's agent in 12, who
    // is on the list — nobody reacts to it, but whoever of the passers-by
    // is dealt with has its clock (+0x53) moved on by 0x2FAE0.
    let mut people: Vec<_> = (0..10).map(|n| (n, CIVILIAN, 0x4080)).collect();
    people.push((12, ENEMY, 0x4080));
    let mut w = row(&people, &[], vec![]);
    // Not dealt with, and not counted: someone in a vehicle, of a kind with
    // bit 4 or 5, with flag bits 0, 3 or 8, or with a leader.
    w.ped_mut(3).vehicle = 1;
    w.ped_mut(4).kind |= 0x10;
    w.things[5].flags |= flag::BUSY;
    w.ped_mut(6).leader = person(0);
    let clocks = |w: &World| (0..10).map(|i| w.ped(i).clock).collect::<Vec<_>>();
    // Seven can be dealt with: the round goes through all 256 records once
    // and ends where it began.
    round(&mut w, 250, &[(10, seen::COMPUTER)]);
    assert_eq!(clocks(&w), [1, 1, 1, 0, 0, 0, 0, 1, 1, 1]);
    assert_eq!((w.watch, w.noticed.len()), (250, 0));
    // With an eighth the round stops behind the eighth: 250..=255 hold
    // nobody, then records 0, 1, 2, 3, 7, 8, 9 and 12.
    w.ped_mut(3).vehicle = 0;
    round(&mut w, 250, &[(10, seen::COMPUTER)]);
    assert_eq!(clocks(&w), [2, 2, 2, 1, 0, 0, 0, 2, 2, 2]);
    assert_eq!(w.watch, 13);
    // The next begins there: 13..=255 hold nobody, then records 0..=3 and
    // 7..=9 — seven, and on to 12 for the eighth.
    round(&mut w, 13, &[(10, seen::COMPUTER)]);
    assert_eq!(clocks(&w), [3, 3, 3, 2, 0, 0, 0, 3, 3, 3]);
    assert_eq!(w.watch, 13);
    // With nothing on the list nobody is looked at. The countdown of the
    // warning (0x55302) runs all the same, down to 0.
    w.hush = 2;
    round(&mut w, 13, &[]);
    assert_eq!((clocks(&w)[0], w.watch, w.hush), (3, 13, 1));
    round(&mut w, 13, &[]);
    round(&mut w, 13, &[]);
    assert_eq!(w.hush, 0);
}

#[test]
fn passers_by_run_from_the_armed() {
    // Thing 0 a guard (on the list as armed), thing 1 a passer-by `far` off
    // whose third level group is `third`.
    let react = |far: i16, third: (u8, u8), flags: u8, state: u8| {
        let mut w = row(&[(0, GUARD, HERE - far), (1, CIVILIAN, HERE)], &[], vec![]);
        w.ped_mut(1).levels[2] = level(third.0, third.1);
        w.things[1].state = state;
        round(&mut w, 1, &[(0, flags)]);
        (w.things[1].state, w.ped(1).quarry, w.ped(1).clock)
    };
    let (full, rest) = ((0x80, 0xFF), (0x80, 0x80));
    // The group fully raised pulls 0xA00 by 2560: noticed nearer than that.
    assert_eq!(react(2559, full, seen::ARMED, 0), (0x1F, person(0), 1));
    assert_eq!(react(2560, full, seen::ARMED, 0), (0, 0, 1));
    // Raised by 32 of the 127 there are: 2560 * 32 / 127 = 645.
    assert_eq!(
        react(644, (0x80, 0xA0), seen::ARMED, 0),
        (0x1F, person(0), 1)
    );
    assert_eq!(react(645, (0x80, 0xA0), seen::ARMED, 0), (0, 0, 1));
    // At rest it notices nobody; and nobody unarmed.
    assert_eq!(react(100, rest, seen::ARMED, 0), (0, 0, 1));
    assert_eq!(react(100, full, seen::AGENT, 0), (0, 0, 1));
    // Bit 7 of an entry: run, however far.
    assert_eq!(react(5000, rest, seen::ALARM, 0), (0x1F, person(0), 1));
    // Walking, yes; along a wall (agents only) or getting into a vehicle, no
    // — and then 0x2FAE0 is not called either.
    assert_eq!(react(100, full, seen::ARMED, 3), (0x1F, person(0), 1));
    assert_eq!(react(100, full, seen::ARMED, 0x0E), (0x0E, 0, 0));
    assert_eq!(react(100, full, seen::ARMED, 6), (6, 0, 0));
    // From the first on the list that fits.
    let people = [
        (0, GUARD, HERE - 200),
        (1, CIVILIAN, HERE),
        (2, GUARD, HERE - 100),
    ];
    let mut w = row(&people, &[], vec![]);
    raise(&mut w, 1, 2);
    round(&mut w, 1, &[(0, seen::ARMED), (2, seen::ARMED)]);
    assert_eq!(w.ped(1).quarry, person(0));
}

#[test]
fn guards_and_police_warn() {
    // Thing 0: a human player's agent `far` off. Thing 1: a guard or
    // policeman with a type-2 weapon (if `armed`) not in hand, the first
    // level group at 50 aiming for 178, the third fully raised.
    let react = |kind: u16, far: i16, flags: u8, armed: bool, hush: u8| {
        let guns: &[(usize, u8, i16)] = if armed { &[(1, 2, 10)] } else { &[] };
        let mut w = row(&[(0, AGENT, HERE - far), (16, kind, HERE)], guns, vec![]);
        w.ped_mut(1).levels[0] = level(50, 178);
        raise(&mut w, 1, 2);
        w.ped_mut(1).firing = 5;
        w.hush = hush;
        round(&mut w, 16, &[(0, flags)]);
        (turn(&w, 1), w.ped(1).firing, w.hush)
    };
    let nothing = ((0, 0, 0, 0, 0), 5, 0);
    // A guard notices any human player's agent within the pull on 0x800
    // (2048 here). The warning lasts 30 less the pull of the first group on
    // 30 (30 * 128 / 205 = 18), and +0x42 gets its pull on 50 (31).
    let warned = (0x22, person(0), 12, 31, gun_at(0));
    assert_eq!(react(GUARD, 2048, seen::AGENT, true, 0), (warned, 0, 0));
    assert_eq!(react(GUARD, 2049, seen::AGENT, true, 0), nothing);
    assert_eq!(
        react(GUARD, 100, seen::COMPUTER | seen::ARMED, true, 0),
        nothing
    );
    // With nothing to take in hand a guard runs.
    assert_eq!(
        react(GUARD, 1000, seen::AGENT, false, 0),
        ((0x1F, person(0), 0, 0, 0), 0, 0)
    );
    // The police only mind an agent with a weapon in hand, see as far as
    // the pull on 0xA00 but never 0xA00 or beyond — and the warning is
    // heard, at most once in 200 ticks (one is counted off before).
    assert_eq!(react(POLICE, 100, seen::AGENT, true, 0), nothing);
    assert_eq!(react(POLICE, 100, seen::ARMED, true, 0), nothing);
    let both = seen::AGENT | seen::ARMED;
    assert_eq!(react(POLICE, 2559, both, true, 0), (warned, 0, 0xC8));
    assert_eq!(react(POLICE, 2560, both, true, 0), nothing);
    assert_eq!(react(POLICE, 100, both, true, 5), (warned, 0, 4));
    assert_eq!(react(POLICE, 100, both, true, 1), (warned, 0, 0xC8));
    assert_eq!(react(GUARD, 100, both, true, 1), (warned, 0, 0));

    // The whole list is gone through: the last that fits is the one warned;
    // an entry with bit 7 ends it with running from that one.
    let people = [
        (0, AGENT, HERE - 1000),
        (1, AGENT, HERE - 900),
        (16, GUARD, HERE),
    ];
    let mut w = row(&people, &[(2, 2, 10)], vec![]);
    raise(&mut w, 2, 2);
    round(&mut w, 16, &[(0, seen::AGENT), (1, seen::AGENT)]);
    assert_eq!(turn(&w, 2), (0x22, person(1), 30, 0, gun_at(0)));
    let mut w = row(&people, &[(2, 2, 10)], vec![]);
    raise(&mut w, 2, 2);
    round(&mut w, 16, &[(0, seen::AGENT), (1, seen::ALARM)]);
    assert_eq!(turn(&w, 2), (0x1F, person(1), 30, 0, gun_at(0)));
}

#[test]
fn an_agent_fires_on_its_own() {
    // Thing 0: a human player's agent with its second and third level
    // groups raised. Thing 1: someone of `kind` in record `n`, `far` off.
    // `guns` as in `row`; `held` is put in the agent's hand.
    let react = |n: usize, kind: u16, far: i16, flags: u8, guns: &[(usize, u8, i16)], held: u16| {
        let mut w = row(&[(0, AGENT, HERE), (n, kind, HERE - far)], guns, vec![]);
        raise(&mut w, 0, 1);
        raise(&mut w, 0, 2);
        w.ped_mut(0).in_hand = held;
        w.ped_mut(0).firing = 4;
        round(&mut w, 0, &[(1, flags)]);
        (turn(&w, 0), w.things[0].facing, w.ped(0).firing)
    };
    let pistol: &[(usize, u8, i16)] = &[(0, 2, 10)];
    let fires = |gun| ((0x1C, 0, 0, 3, gun), 192, 0);
    let foe = seen::COMPUTER | seen::ARMED;
    // An armed agent of a computer player 768 off: the type-2 weapon is
    // chosen for that distance, reaches 1280, and the line is clear.
    assert_eq!(react(8, ENEMY, 768, foe, pistol, 0), fires(gun_at(0)));
    // Unarmed it is left alone; another human player's agent is not.
    assert_eq!(
        react(8, ENEMY, 768, seen::COMPUTER, pistol, 0),
        ((0, 0, 0, 0, 0), 0, 4)
    );
    assert_eq!(
        react(8, AGENT, 768, seen::AGENT, pistol, 0),
        fires(gun_at(0))
    );
    // Not one of its own eight records.
    assert_eq!(
        react(1, AGENT, 768, seen::AGENT | seen::ARMED, pistol, 0),
        ((0, 0, 0, 0, 0), 0, 4)
    );
    // Out of the weapon's reach (it is not even chosen); 0xE00 or more off
    // not with any weapon — a type-3 one is chosen up to 0x1400 and reaches
    // 5120.
    assert_eq!(
        react(8, ENEMY, 1281, foe, pistol, 0),
        ((0, 0, 0, 0, 0), 0, 4)
    );
    let rifle: &[(usize, u8, i16)] = &[(0, 3, 10)];
    assert_eq!(react(8, ENEMY, 0xDFF, foe, rifle, 0), fires(gun_at(0)));
    assert_eq!(
        react(8, ENEMY, 0xE00, foe, rifle, 0),
        ((0, 0, 0, 0, 0), 0, 4)
    );
    // A weapon in hand that is not spent is kept (type 6 would rank
    // higher); a spent one is changed.
    let two: &[(usize, u8, i16)] = &[(0, 2, 3), (0, 6, 10)];
    assert_eq!(react(8, ENEMY, 768, foe, two, gun_at(0)), fires(gun_at(0)));
    let spent: &[(usize, u8, i16)] = &[(0, 2, -1), (0, 2, 5)];
    assert_eq!(
        react(8, ENEMY, 768, foe, spent, gun_at(0)),
        fires(gun_at(1))
    );
    // Bit 7: run.
    assert_eq!(
        react(8, ENEMY, 5000, seen::ALARM, pistol, 0),
        ((0x1F, person(8), 0, 0, 0), 0, 4)
    );

    // The second group at rest: nothing at all. The third at rest: the
    // weapon comes into the hand, and that is all.
    for (g, in_hand) in [(1, 0), (2, gun_at(0))] {
        let mut w = row(&[(0, AGENT, HERE), (8, ENEMY, HERE - 768)], pistol, vec![]);
        raise(&mut w, 0, 3 - g);
        round(&mut w, 0, &[(1, foe)]);
        assert_eq!(turn(&w, 0), (0, 0, 0, 0, in_hand), "{g}");
    }
    // Something in the way: the weapon is in hand, nothing more.
    let people = [(0, AGENT, HERE), (8, ENEMY, HERE - 768)];
    let mut w = row(&people, pistol, vec![post(HERE - 384)]);
    raise(&mut w, 0, 1);
    raise(&mut w, 0, 2);
    round(&mut w, 0, &[(1, foe)]);
    assert_eq!(turn(&w, 0), (0, 0, 0, 0, gun_at(0)));
    // Following a wall an agent still reacts; getting into a vehicle, not.
    for (state, after) in [(0x0E, 0x1C), (6, 6)] {
        let mut w = row(&people, pistol, vec![]);
        raise(&mut w, 0, 1);
        raise(&mut w, 0, 2);
        w.things[0].state = state;
        round(&mut w, 0, &[(1, foe)]);
        assert_eq!(w.things[0].state, after);
    }
}

/// Thing 0: a human player's agent in state 0x1C with a weapon of `kind`
/// in hand and 3 in +0x42, second and third level groups raised.
/// `others` are (record, kind, x).
fn at_will(kind: u8, ammo: i16, others: &[(usize, u16, i16)]) -> World {
    let mut people = vec![(0, AGENT, HERE)];
    people.extend_from_slice(others);
    let mut w = row(&people, &[(0, kind, ammo)], vec![]);
    raise(&mut w, 0, 1);
    raise(&mut w, 0, 2);
    w.things[0].state = 0x1C;
    let p = w.ped_mut(0);
    (p.in_hand, p.counter, p.speed, p.firing) = (gun_at(0), 3, 9, 1);
    w
}

#[test]
fn firing_at_will() {
    const FIRING: u8 = 0x2B;
    // An unarmed agent of another player 768 off, in sight: turn on it,
    // fire (two ticks for a type-2 weapon), and count +0x42 down.
    let mut w = at_will(2, 10, &[(8, ENEMY, HERE - 768)]);
    run(&mut w, 0, World::fire_at_will);
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!((t.state, t.facing, t.aim), (FIRING, 192, 0));
    assert_eq!((p.firing, p.counter, p.speed), (2, 2, 0));
    // With the second level group at rest it only counts down.
    let mut w = at_will(2, 10, &[(8, ENEMY, HERE - 768)]);
    w.ped_mut(0).levels[1] = level(0x80, 0x80);
    run(&mut w, 0, World::fire_at_will);
    assert_eq!(
        (turn(&w, 0), w.ped(0).firing),
        ((0x1C, 0, 0, 2, gun_at(0)), 0)
    );
    // At 0 the state is over (here: back to standing), and the count wraps.
    w.ped_mut(0).counter = 0;
    w.ped_mut(0).after = 0x1C;
    run(&mut w, 0, World::fire_at_will);
    assert_eq!(
        (turn(&w, 0), w.ped(0).after),
        ((0, 0, 0, 0xFFFF, gun_at(0)), 0)
    );

    // How far it looks: the pull of the third level group on the weapon's
    // reach counted in 256s, times 256. Raised by 64 of 127, a type-2
    // weapon (1280, five 256s) gives 5 * 64 / 127 = 2, so 512 — not the 645
    // of the pull on 1280: someone 600 off is not fired at, someone 400 is.
    let shot_at = |kind: u8, third: u8, others: &[(usize, u16, i16)]| {
        let mut w = at_will(kind, 10, others);
        w.ped_mut(0).levels[2] = level(0x80, third);
        run(&mut w, 0, World::fire_at_will);
        (w.things[0].state == FIRING).then_some(w.things[0].facing)
    };
    assert_eq!(shot_at(2, 0xC0, &[(8, ENEMY, HERE - 600)]), None);
    assert_eq!(shot_at(2, 0xC0, &[(8, ENEMY, HERE - 400)]), Some(192));
    // Whom: not its own player's; a passer-by or guard only with something
    // in hand; the first in the table that can be seen.
    assert_eq!(shot_at(2, 0xFF, &[(1, AGENT, HERE - 500)]), None);
    assert_eq!(shot_at(2, 0xFF, &[(16, GUARD, HERE - 500)]), None);
    assert_eq!(
        shot_at(2, 0xFF, &[(8, ENEMY, HERE + 600), (9, ENEMY, HERE - 600)]),
        Some(64)
    );
    let mut w = at_will(
        2,
        10,
        &[(16, GUARD, HERE - 500), (17, CIVILIAN, HERE + 500)],
    );
    w.ped_mut(2).in_hand = 1;
    run(&mut w, 0, World::fire_at_will);
    assert_eq!((w.things[0].state, w.things[0].facing), (FIRING, 64));
    // Nobody down or with a leader.
    for which in 0..2 {
        let mut w = at_will(2, 10, &[(8, ENEMY, HERE - 500)]);
        if which == 0 {
            w.things[1].flags |= flag::DOWN;
        } else {
            w.ped_mut(1).leader = person(9);
        }
        run(&mut w, 0, World::fire_at_will);
        assert_eq!(w.things[0].state, 0x1C);
    }

    // A spent weapon in hand is changed for the best there is — or for
    // nothing, and then there is no shot.
    let mut w = at_will(2, -1, &[(8, ENEMY, HERE - 768)]);
    run(&mut w, 0, World::fire_at_will);
    assert_eq!(turn(&w, 0), (0x1C, 0, 0, 2, 0));
    let people = [(0, AGENT, HERE), (8, ENEMY, HERE - 768)];
    let mut w = row(&people, &[(0, 2, -1), (0, 2, 7)], vec![]);
    raise(&mut w, 0, 1);
    raise(&mut w, 0, 2);
    w.things[0].state = 0x1C;
    (w.ped_mut(0).in_hand, w.ped_mut(0).counter) = (gun_at(0), 3);
    run(&mut w, 0, World::fire_at_will);
    assert_eq!(turn(&w, 0), (FIRING, 0, 0, 2, gun_at(1)));
    // Nothing in hand: the count only.
    let mut w = at_will(2, 10, &[(8, ENEMY, HERE - 768)]);
    w.ped_mut(0).in_hand = 0;
    run(&mut w, 0, World::fire_at_will);
    assert_eq!(turn(&w, 0), (0x1C, 0, 0, 2, 0));
}

#[test]
fn running_away() {
    // Thing 1 runs from thing 0, 768 toward smaller x.
    let fled = |third: (u8, u8)| {
        let mut w = row(&[(0, GUARD, HERE - 768), (1, CIVILIAN, HERE)], &[], vec![]);
        w.ped_mut(1).levels[2] = level(third.0, third.1);
        w.things[1].state = 0x1F;
        w.ped_mut(1).quarry = person(0);
        run(&mut w, 1, World::flee);
        let t = w.things[1];
        (t.state, t.x, t.facing, w.ped(1).speed)
    };
    // A step of 40 straight away; 808 off is still within the pull on 0xA00.
    assert_eq!(fled((0x80, 0xFF)), (0x1F, HERE + 40, 64, 40));
    // Farther than the pull (645, see above): the step, and it is over.
    assert_eq!(fled((0x80, 0xA0)), (0, HERE + 40, 64, 40));

    let fresh = || {
        let mut w = row(
            &[(0, GUARD, HERE - 768), (1, CIVILIAN, HERE)],
            &[(0, 2, 10)],
            vec![],
        );
        raise(&mut w, 1, 2);
        w.things[1].state = 0x1F;
        w.ped_mut(1).quarry = person(0);
        w
    };
    // From a record that has been given up: over at once, no step.
    let mut w = fresh();
    w.things[0].freed = true;
    run(&mut w, 1, World::flee);
    assert_eq!((w.things[1].state, w.things[1].x), (0, HERE));
    // Pointer 0 reads the type byte in +0x16 of the first people record:
    // 0 there is the same; with anything else the place run from is made of
    // the words before that record's own x (0 with it at the head of its
    // tile's list) and that x.
    let mut w = fresh();
    w.ped_mut(1).quarry = 0;
    w.ped_mut(0).attacker = 0x1200;
    run(&mut w, 1, World::flee);
    assert_eq!((w.things[1].state, w.ped(1).status), (0, Status::Ok));
    let mut w = fresh();
    w.ped_mut(1).quarry = 0;
    w.ped_mut(0).attacker = 0x0012;
    let y = w.things[1].y;
    run(&mut w, 1, World::flee);
    let from = crate::math::atan(-HERE, HERE - 768 - y) as u8;
    let t = w.things[1];
    assert_eq!((w.ped(1).status, t.facing), (Status::Ok, from ^ 0x80));
    assert_ne!((t.x, t.y), (HERE, y));
    // A pointer to something that is not a person.
    let mut w = fresh();
    w.ped_mut(1).quarry = gun_at(0);
    run(&mut w, 1, World::flee);
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Object(gun_at(0))));
}

#[test]
fn the_warning() {
    let fresh = |count: u16, held: u16| {
        let mut w = row(&[(0, AGENT, HERE - 768), (16, GUARD, HERE)], &[], vec![]);
        w.things[1].state = 0x22;
        w.ped_mut(0).in_hand = held;
        let p = w.ped_mut(1);
        (p.quarry, p.object, p.speed) = (person(0), count, 7);
        run(&mut w, 1, World::warn);
        (turn(&w, 1), w.things[1].facing, w.ped(1).speed)
    };
    // Facing the agent, counting down.
    assert_eq!(fresh(12, 0), ((0x22, person(0), 11, 0, 0), 192, 0));
    // Counted out — or the agent has something in hand: after it.
    assert_eq!(fresh(0, 0), ((0x20, person(0), 0, 0, 0), 0, 0));
    assert_eq!(fresh(12, 1), ((0x20, person(0), 12, 0, 0), 0, 0));
}

/// Thing 0: a human player's agent `far` toward smaller x. Thing 1: a guard
/// going after it (state 0x20, 31 in +0x42) with a type-2 weapon carried
/// (if `armed`), first level group 50 aiming for 178 (walks at 32 * 128 /
/// 205 = 19, pauses 50 - 31 = 19), the third fully raised.
fn chase(far: i16, armed: bool, extra: Vec<Thing>) -> World {
    let guns: &[(usize, u8, i16)] = if armed { &[(1, 2, 10)] } else { &[] };
    let mut w = row(&[(0, AGENT, HERE - far), (16, GUARD, HERE)], guns, extra);
    w.ped_mut(1).levels[0] = level(50, 178);
    raise(&mut w, 1, 2);
    w.things[1].state = 0x20;
    let p = w.ped_mut(1);
    (p.quarry, p.counter, p.firing) = (person(0), 31, 3);
    w
}

#[test]
fn going_after_someone() {
    const FIRING: u8 = 0x2B;
    let after = |w: &World| (turn(w, 1), w.things[1].x, w.ped(1).after);
    // In sight within reach (1280): weapon in hand, fire, then a wait of 19.
    let mut w = chase(768, true, vec![]);
    run(&mut w, 1, World::hunt);
    assert_eq!(
        after(&w),
        ((FIRING, person(0), 19, 31, gun_at(0)), HERE, 0x0D)
    );
    assert_eq!(
        (w.things[1].facing, w.things[1].aim, w.ped(1).firing),
        (192, 0, 2)
    );
    // Out of reach: a step toward it, and one off the count.
    let mut w = chase(2000, true, vec![]);
    run(&mut w, 1, World::hunt);
    assert_eq!(
        after(&w),
        ((0x20, person(0), 0, 30, gun_at(0)), HERE - 19, 0)
    );
    assert_eq!((w.ped(1).speed, w.ped(1).firing), (19, 0));
    // Nearer than 128: a step back.
    let mut w = chase(127, true, vec![]);
    run(&mut w, 1, World::hunt);
    assert_eq!(
        after(&w),
        ((0x20, person(0), 0, 30, gun_at(0)), HERE + 19, 0)
    );
    // Not in sight, nearer than 768: stand.
    let mut w = chase(700, true, vec![post(HERE - 350)]);
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w), ((0x20, person(0), 0, 30, gun_at(0)), HERE, 0));
    // The count stays at 0 once there.
    let mut w = chase(2000, true, vec![]);
    w.ped_mut(1).counter = 0;
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w).0, (0x20, person(0), 0, 0, gun_at(0)));

    // The chase is given up — the count set to -1, a wait of 19 at the end
    // of the routine — with no weapon carried, a quarry that is down, or
    // one 256 above. (With nothing in hand the weapon read is "pointer 0":
    // type and ammunition come out of the first people record, here 0 and
    // 0, so the reach is 0, nothing is in sight, and there is a step yet.)
    let mut w = chase(768, false, vec![]);
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w), ((0x0D, person(0), 19, 0xFFFF, 0), HERE - 19, 0));
    let mut w = chase(100, true, vec![]);
    w.things[0].flags |= flag::DOWN;
    run(&mut w, 1, World::hunt);
    assert_eq!(
        after(&w),
        ((0x0D, person(0), 19, 0xFFFF, gun_at(0)), HERE + 19, 0)
    );
    let mut w = chase(100, true, vec![]);
    w.things[0].z += 0x100;
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w).0, (0x0D, person(0), 19, 0xFFFF, gun_at(0)));
    let mut w = chase(100, true, vec![]);
    w.things[0].z += 0xFF;
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w).0, (0x20, person(0), 0, 30, gun_at(0)));

    // Someone in sight who holds a weapon of type 0x11 is not fired at, and
    // the routine ends there: no step, the count as it was.
    let people = [(0, AGENT, HERE - 768), (16, GUARD, HERE)];
    let mut w = row(&people, &[(1, 2, 10), (0, 0x11, 10)], vec![]);
    raise(&mut w, 1, 2);
    w.things[1].state = 0x20;
    w.ped_mut(0).in_hand = gun_at(1);
    (w.ped_mut(1).quarry, w.ped_mut(1).counter) = (person(0), 31);
    run(&mut w, 1, World::hunt);
    assert_eq!(after(&w), ((0x20, person(0), 0, 31, gun_at(0)), HERE, 0));
}

#[test]
fn going_after_someone_in_a_vehicle() {
    // The agent sits in a vehicle 768 off: the vehicle is what has to be in
    // sight, and what is fired at.
    let van = || Thing {
        y: 0x4080,
        ..crate::testing::car(0, 0x45, 0, person(0))
    };
    let seated = |inside: u16| {
        let mut w = chase(768, true, vec![van()]);
        w.things[0].flags |= flag::OUT;
        w.ped_mut(0).vehicle = inside;
        run(&mut w, 1, World::hunt);
        w
    };
    let w = seated(van().ptr);
    assert_eq!(turn(&w, 1), (0x2B, person(0), 19, 31, gun_at(0)));
    assert_eq!((w.things[1].facing, w.ped(1).after), (192, 0x0D));
    // The chain of +0x24 is followed through riders to the vehicle. Where
    // it ends at someone on foot the original uses a register it never
    // set; at anything else it never comes back.
    let w = seated(person(16));
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Uninitialised));
    let w = seated(gun_at(0));
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Hang));
    // +0x2A has to lead to a person.
    let mut w = chase(768, true, vec![]);
    w.ped_mut(1).quarry = gun_at(0);
    run(&mut w, 1, World::hunt);
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Object(gun_at(0))));
}

#[test]
fn from_noticing_to_the_shot() {
    // A guard and an empty-handed agent 768 apart, tick by tick. Tick 1 puts
    // the agent on the list. Tick 2: the guard notices (warning of 12) and
    // its state counts the first one off. Ticks 3..=13 count the rest; tick
    // 14 finds 0 and goes after the agent; tick 15 fires.
    let mut w = chase(768, true, vec![]);
    w.things[1].state = 0;
    (
        w.ped_mut(1).quarry,
        w.ped_mut(1).counter,
        w.ped_mut(1).firing,
    ) = (0, 0, 0);
    w.update_people();
    assert_eq!((turn(&w, 1), w.noticed.len()), ((0, 0, 0, 0, 0), 1));
    w.update_people();
    assert_eq!(turn(&w, 1), (0x22, person(0), 11, 31, gun_at(0)));
    for _ in 3..=13 {
        w.update_people();
    }
    assert_eq!(turn(&w, 1), (0x22, person(0), 0, 31, gun_at(0)));
    w.update_people();
    assert_eq!(turn(&w, 1), (0x20, person(0), 0, 31, gun_at(0)));
    w.update_people();
    assert_eq!(turn(&w, 1), (0x2B, person(0), 19, 31, gun_at(0)));
    // With a weapon in the agent's hand the warning is over in the tick it
    // is given.
    let mut w = chase(768, true, vec![]);
    w.things[1].state = 0;
    (
        w.ped_mut(1).quarry,
        w.ped_mut(1).counter,
        w.ped_mut(1).firing,
    ) = (0, 0, 0);
    w.ped_mut(0).in_hand = 1;
    w.update_people();
    w.update_people();
    assert_eq!(turn(&w, 1), (0x20, person(0), 12, 31, gun_at(0)));
}

#[test]
fn what_state_0x2a_shows() {
    // The animation number of state 0x2A is whatever is in ax: for a guard
    // (looked at by 0x31DF0) four times the length of the list so far — the
    // agent before it makes that 4; for an agent what 0x3A100 returns, 1
    // with a spent weapon in hand and 0 otherwise.
    for (ammo, shown) in [(10, 0), (-1, 1)] {
        let mut w = row(
            &[(0, AGENT, HERE - 768), (16, GUARD, HERE)],
            &[(0, 2, ammo)],
            vec![],
        );
        w.ped_mut(0).in_hand = gun_at(0);
        for i in 0..2 {
            w.things[i].state = 0x2A;
            w.things[i].anim = 7;
            w.ped_mut(i).object = 5;
        }
        w.update_people();
        assert_eq!((w.things[0].anim, w.things[1].anim), (shown, 4));
    }
}
