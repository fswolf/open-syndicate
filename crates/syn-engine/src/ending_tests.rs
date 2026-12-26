//! Unit tests of how a mission ends; expectations worked out by hand from
//! 0x105E0, 0x104C0 and 0x10510.

use crate::{
    ending::{bit, AFTERMATH, PACE},
    orders::Order,
    orders_tests::{gun, gun_at, man, person},
    testing::{car, flat},
    thing::{flag, state, Body, Thing},
    World,
};
use syn_formats::game::Scenario;

const TEAM: u16 = 0x0402;
/// The vehicle table's first record, as a pointer.
const CAR: u16 = 23_554;

/// The human player's team in records 0..=3 (at x = 0x4080, 0x4180, 0x4280,
/// 0x4380; y = 0x4080), and `others`: (record, kind word).
fn world(others: &[(usize, u16)]) -> World {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend(others.iter().map(|&(n, kind)| man(n, kind)));
    flat(things)
}

fn aim(w: &mut World, n: usize, met: u32, kind: u16, ptr: u16, at: (i16, i16)) {
    let r = &mut w.brain.aims[n];
    r[..4].copy_from_slice(&met.to_le_bytes());
    r[4..6].copy_from_slice(&kind.to_le_bytes());
    r[6..8].copy_from_slice(&ptr.to_le_bytes());
    r[8..10].copy_from_slice(&at.0.to_le_bytes());
    r[10..12].copy_from_slice(&at.1.to_le_bytes());
}

fn status(w: &World, n: usize) -> u32 {
    u32::from_le_bytes(w.objectives()[n][..4].try_into().unwrap())
}

fn down(w: &mut World, i: usize) {
    w.things[i].flags |= flag::DOWN;
}

/// One objective that stays open (someone to kill, in record 8), so that the
/// team alone decides.
fn open_mission() -> World {
    let mut w = world(&[(8, 1)]);
    aim(&mut w, 0, 0, 2, person(8), (0, 0));
    w
}

#[test]
fn the_team_going_down_loses_the_mission_and_it_runs_on_for_576_counts() {
    let mut w = open_mission();
    (0..3).for_each(|i| down(&mut w, i));
    w.end_pass();
    assert_eq!((w.ending.flags, w.ending.clock), (bit::RUNNING, PACE));
    // The last of the team and the target go down together.
    down(&mut w, 3);
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
    assert_eq!(w.ending.decided_at, 2 * PACE);
    // 7 counts a pass: after 82 passes 574 have gone by, after 83 passes 581,
    // the first number above 0x240 = 576.
    assert_eq!((82 * PACE, AFTERMATH, 83 * PACE), (574, 576, 581));
    (0..82).for_each(|_| w.end_pass());
    assert!(w.ending.running());
    w.end_pass();
    assert_eq!(w.ending.flags, bit::FAILED);
    // The objectives were not looked at on the pass that lost it, nor since:
    // the target's death was never marked.
    assert_eq!(status(&w, 0), 0);
}

#[test]
fn the_team_is_counted_not_matched() {
    // Two of the four records are in the team; the two that are not are
    // down: two against two loses the mission.
    let mut w = open_mission();
    for i in [2, 3] {
        w.ped_mut(i).kind = 2;
        down(&mut w, i);
    }
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
    // Nobody in the team and nobody down: none against none, lost at once.
    let mut w = open_mission();
    (0..4).for_each(|i| w.ped_mut(i).kind = 2);
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
}

#[test]
fn killing_the_target_wins_and_nothing_can_lose_it_after() {
    let mut w = open_mission();
    w.end_pass();
    // Objectives of kind 0 are marked met every pass.
    assert_eq!((status(&w, 0), status(&w, 1), status(&w, 7)), (0, 1, 1));
    assert_eq!(w.ending.flags, bit::RUNNING);
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    assert_eq!(w.ending.decided_at, 2 * PACE);
    // Decided is decided: the whole team down changes nothing, and a mission
    // that is won runs until a key ends it.
    (0..4).for_each(|i| down(&mut w, i));
    (0..200).for_each(|_| w.end_pass());
    assert_eq!(w.ending.flags, bit::RUNNING | bit::DONE);
    w.continue_key();
    assert_eq!(w.ending.flags, bit::DONE);
}

#[test]
fn the_keys_and_order_2() {
    // The continue key does nothing while the mission is open; the quit key
    // leaves it (bit 3).
    let mut w = open_mission();
    w.continue_key();
    assert_eq!(w.ending.flags, bit::RUNNING);
    w.quit_key();
    assert_eq!(w.ending.flags, bit::LEFT);
    // Once decided the quit key only ends the wait.
    let mut w = open_mission();
    w.mission_failed();
    w.quit_key();
    assert_eq!(w.ending.flags, bit::FAILED);
    // Order 2 from the local player: left, whatever else is set; from
    // another player it is nothing here.
    let leave = Order {
        code: 2,
        ..Order::default()
    };
    let mut w = open_mission();
    w.order(1, leave);
    assert_eq!(w.ending.flags, bit::RUNNING);
    w.mission_done();
    w.order(0, leave);
    assert_eq!(w.ending.flags, bit::DONE | bit::LEFT);
}

#[test]
fn someone_to_win_over() {
    // Record 9 is the person; record 8 a go-between.
    let mut w = world(&[(8, 1), (9, 1)]);
    aim(&mut w, 0, 1, 1, person(9), (0, 0));
    w.end_pass();
    // Marked (kind bit 5) and, with no leader, not met — the status is
    // written afresh every pass.
    assert_eq!((w.ped(5).kind, status(&w, 0)), (0x21, 0));
    // Led by someone who is led by one of the team: met, and so the mission.
    w.ped_mut(5).leader = person(8);
    w.ped_mut(4).leader = person(1);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    // Led by someone nobody leads: not met.
    let mut w = world(&[(8, 1), (9, 1)]);
    aim(&mut w, 0, 0, 1, person(9), (0, 0));
    w.ped_mut(5).leader = person(8);
    w.end_pass();
    assert_eq!((status(&w, 0), w.ending.flags), (0, bit::RUNNING));
    // Led by one of the team directly: met.
    w.ped_mut(5).leader = person(3);
    w.end_pass();
    assert_eq!(status(&w, 0), 1);
    // The person down loses the mission.
    let mut w = world(&[(8, 1), (9, 1)]);
    aim(&mut w, 0, 0, 1, person(9), (0, 0));
    down(&mut w, 5);
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
}

#[test]
fn someone_who_must_not_die_and_a_thing_to_fetch() {
    // Kind 3 is never met here; its person down loses the mission.
    let mut w = world(&[(8, 1)]);
    aim(&mut w, 0, 0, 3, person(8), (0, 0));
    (0..10).for_each(|_| w.end_pass());
    assert_eq!((status(&w, 0), w.ending.flags), (0, bit::RUNNING));
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
    // Kind 5: the weapon's holder (+0x20) is of the team, or led by it.
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend([man(8, 1), gun(0, 2, 12)]);
    let mut w = flat(things);
    aim(&mut w, 0, 1, 5, gun_at(0), (0, 0));
    let hold = |w: &mut World, who: u16| {
        if let Body::Weapon(g) = &mut w.things[5].body {
            g.holder = who;
        }
    };
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    hold(&mut w, person(8));
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    w.ped_mut(4).leader = person(2);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.push(gun(0, 2, 12));
    let mut w = flat(things);
    aim(&mut w, 0, 0, 5, gun_at(0), (0, 0));
    if let Body::Weapon(g) = &mut w.things[4].body {
        g.holder = person(0);
    }
    w.end_pass();
    assert_eq!(status(&w, 0), 1);
}

#[test]
fn police_and_enemy_agents_to_clear() {
    // Kind 0x0A: no policeman (kind bit 2) up among the records from the
    // ninth on. One in record 5 does not count.
    let mut w = world(&[(5, 4), (8, 4), (9, 1)]);
    aim(&mut w, 0, 0, 0x0A, 0, (0, 0));
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    down(&mut w, 5);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    // Kind 0x0B: every computer player's agent (kind bit 12) down or led by
    // one of the team.
    let mut w = world(&[(8, 0x1402), (9, 0x1402)]);
    aim(&mut w, 0, 0, 0x0B, 0, (0, 0));
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    w.ped_mut(5).leader = person(8);
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    w.ped_mut(5).leader = person(0);
    w.end_pass();
    assert_eq!(status(&w, 0), 1);
    // None at all: met.
    let mut w = world(&[]);
    aim(&mut w, 0, 0, 0x0B, 0, (0, 0));
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::DONE);
}

/// The team and a vehicle in the vehicle table's first record.
fn with_car() -> World {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.push(Thing {
        ptr: CAR,
        state: 0x01,
        ..car(0, 0x20, 0, 0)
    });
    flat(things)
}

#[test]
fn vehicles_to_destroy_and_to_take() {
    let mut w = with_car();
    aim(&mut w, 0, 0, 0x0E, CAR, (0, 0));
    w.end_pass();
    assert_eq!(status(&w, 0), 0);
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    // Kind 0x0F: met with one of the team at the wheel.
    let drive = |w: &mut World, who: u16| {
        if let Body::Car(c) = &mut w.things[4].body {
            c.driver = who;
        }
    };
    let mut w = with_car();
    aim(&mut w, 0, 0, 0x0F, CAR, (0, 0));
    drive(&mut w, 0x1234);
    w.end_pass();
    assert_eq!((status(&w, 0), w.ending.flags), (0, bit::RUNNING));
    drive(&mut w, person(3));
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    // Wrecked in the pass it is taken: the status says met and the mission is lost.
    let mut w = with_car();
    aim(&mut w, 0, 0, 0x0F, CAR, (0, 0));
    drive(&mut w, person(3));
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), w.ending.flags),
        (1, bit::RUNNING | bit::FAILED)
    );
}

#[test]
fn a_place_to_reach() {
    // The place is the first agent's spot: the others stand 0x100, 0x200 and
    // 0x300 away — just in reach.
    let place = (0x4080, 0x4080);
    let set_up = |killed: u32| {
        let mut w = world(&[(8, 1)]);
        aim(&mut w, 0, killed, 2, person(8), (0, 0));
        aim(&mut w, 1, 0, 0x10, 0, place);
        w
    };
    // Not looked at while the objective before it is open — nor on the pass
    // that objective is met in.
    let mut w = set_up(0);
    w.end_pass();
    assert_eq!(status(&w, 1), 0);
    down(&mut w, 4);
    w.end_pass();
    assert_eq!(
        (status(&w, 0), status(&w, 1), w.ending.flags),
        (1, 0, bit::RUNNING)
    );
    w.end_pass();
    assert_eq!(
        (status(&w, 1), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
    // One of the team a step too far: not met. Down, or not in the team, it
    // does not count.
    let mut w = set_up(1);
    w.things[3].x += 1;
    w.end_pass();
    assert_eq!(status(&w, 1), 0);
    down(&mut w, 3);
    w.end_pass();
    assert_eq!(status(&w, 1), 1);
    let mut w = set_up(1);
    w.things[3].x += 1;
    w.ped_mut(3).kind = 2;
    w.end_pass();
    assert_eq!(status(&w, 1), 1);
    // A person to win over under an objective before it has to be there too
    // (unless down — which loses the mission anyway); so has a thing to fetch.
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend([man(9, 1), gun(0, 2, 12)]);
    let mut w = flat(things);
    w.ped_mut(4).leader = person(0);
    if let Body::Weapon(g) = &mut w.things[5].body {
        g.holder = person(0);
    }
    aim(&mut w, 0, 0, 1, person(9), (0, 0));
    aim(&mut w, 1, 0, 5, gun_at(0), (0, 0));
    aim(&mut w, 2, 0, 0x10, 0, place);
    // Record 9 stands at x = 0x4980 and the weapon lies at (0x2080, 0x2080): both far.
    w.end_pass();
    assert_eq!([0, 1, 2].map(|n| status(&w, n)), [1, 1, 0]);
    (w.things[4].x, w.things[4].y) = (0x4380, 0x4080);
    w.end_pass();
    assert_eq!(status(&w, 2), 0);
    (w.things[5].x, w.things[5].y) = (0x4080, 0x4380);
    w.end_pass();
    assert_eq!(
        (status(&w, 2), w.ending.flags),
        (1, bit::RUNNING | bit::DONE)
    );
}

#[test]
fn scenario_steps_7_and_11_decide_the_mission() {
    for (step, flags) in [(7, bit::FAILED), (11, bit::DONE)] {
        let mut w = open_mission();
        w.scenarios = vec![
            Scenario {
                next: 0,
                object_ptr: 0,
                object: None,
                b: [0, 0, 0, step],
            };
            2
        ];
        w.ped_mut(4).next_step = 8;
        w.things[4].state = state::FETCH;
        w.fetch_scenario(4);
        assert_eq!(w.ending.flags, bit::RUNNING | flags, "step {step}");
        assert_eq!(
            (w.things[4].state, w.ped(4).status),
            (state::IDLE, crate::thing::Status::Ok)
        );
    }
}

#[test]
fn the_key_for_it_wins_a_mission_that_is_not_lost() {
    let mut w = open_mission();
    w.ending.win_key = true;
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::DONE);
    assert_eq!(status(&w, 0), 0);
    // A team that is down has lost before the key is looked at.
    let mut w = open_mission();
    w.ending.win_key = true;
    (0..4).for_each(|i| down(&mut w, i));
    w.end_pass();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
}
