//! Unit tests of changing sides; expectations worked out by hand from
//! 0x302A0 and the end of 0x30600.

use crate::{
    orders_tests::{gun_at, man, person},
    testing::flat,
    thing::{flag, Status, Why},
    World,
};

const AGENT: u16 = 2;
const POLICE: u16 = 4;
const GUARD: u16 = 8;
const OTHER: u16 = 0x10;
const CIVILIAN: u16 = 1;

/// Thing 0: the persuader, an agent in record 0. Thing 1: the one to win
/// over, of `kind`, in record 16. Then the persuader's following: people of
/// the kinds in `mine`, in records 24.., each led by record 0.
fn scene(kind: u16, mine: &[u16]) -> World {
    let mut things = vec![man(0, AGENT), man(16, kind)];
    things.extend(mine.iter().enumerate().map(|(n, &k)| man(24 + n, k)));
    let mut w = flat(things);
    for i in 2..2 + mine.len() {
        w.ped_mut(i).leader = person(0);
    }
    w
}

fn won(kind: u16, mine: &[u16]) -> bool {
    scene(kind, mine).wins_over(person(0), 1).unwrap()
}

#[test]
fn points_needed_by_kind() {
    // The following's points, plus one, against 1, 2, 4 and 8.
    assert!(won(CIVILIAN, &[]));
    assert!(!won(OTHER, &[]));
    assert!(won(OTHER, &[CIVILIAN]));
    assert!(!won(GUARD, &[CIVILIAN, CIVILIAN]));
    assert!(won(GUARD, &[CIVILIAN, CIVILIAN, CIVILIAN]));
    // Against anyone but an agent a follower counts 5 as an agent, 2 as
    // police or a guard, 1 otherwise.
    assert!(won(GUARD, &[GUARD, OTHER]));
    assert!(won(GUARD, &[POLICE, CIVILIAN]));
    assert!(won(GUARD, &[AGENT]));
    assert!(!won(POLICE, &[AGENT, CIVILIAN]));
    assert!(won(POLICE, &[AGENT, GUARD]));
    // Someone of no kind at all is won over by nobody.
    assert!(!won(0, &[AGENT, AGENT, AGENT]));
    // The points are multiplied by one more than the persuader's level in
    // bits 9–10 of +0x3C: three passers-by at level 1 make 3 × 2 + 1 = 7,
    // at level 2 make 10.
    let leveled = |mods: u16| {
        let mut w = scene(POLICE, &[CIVILIAN; 3]);
        w.ped_mut(0).mods = mods;
        w.wins_over(person(0), 1).unwrap()
    };
    assert!(!leveled(0x0200));
    assert!(leveled(0x0400));
}

#[test]
fn who_counts_as_following() {
    // Led by any of the persuader's eight records; not by someone else.
    let led_by = |leader: u16, down: bool| {
        let mut w = scene(OTHER, &[CIVILIAN]);
        w.ped_mut(2).leader = leader;
        if down {
            w.things[2].flags |= flag::DOWN;
        }
        w.wins_over(person(0), 1).unwrap()
    };
    assert!(led_by(person(0), false));
    assert!(led_by(person(7), false));
    assert!(!led_by(person(8), false));
    assert!(!led_by(0, false));
    // Not someone who is down.
    assert!(!led_by(person(0), true));
}

#[test]
fn never_ones_own() {
    // Someone in the persuader's own eight records, or led by one of them.
    let mut w = flat(vec![man(0, AGENT), man(5, CIVILIAN), man(16, CIVILIAN)]);
    assert_eq!(w.wins_over(person(0), 1), Some(false));
    assert_eq!(w.wins_over(person(0), 2), Some(true));
    w.ped_mut(2).leader = person(3);
    assert_eq!(w.wins_over(person(0), 2), Some(false));
    // Led by anyone else it can be won over again.
    w.ped_mut(2).leader = person(9);
    assert_eq!(w.wins_over(person(0), 2), Some(true));
    // The persuader has to be a person.
    assert_eq!(w.wins_over(gun_at(0), 2), None);
}

#[test]
fn an_agent_takes_a_crowd() {
    // Against an agent a follower counts 5, 4, 3, 2, 1 by kind (agent,
    // police, guard, bit 4, passer-by); 32 is needed, points plus one.
    let mut crowd = vec![POLICE; 7];
    crowd.push(OTHER);
    assert!(!won(AGENT, &crowd)); // 30 + 1
    crowd[7] = GUARD;
    assert!(won(AGENT, &crowd)); // 31 + 1
                                 // And more than the agent's own following makes: its followers (led by
                                 // its eight records, 16..=23) times its own level, plus one.
    let against = |theirs: &[u16], mods: u16| {
        let mut things = vec![man(0, AGENT), man(16, AGENT)];
        things.extend((0..8).map(|n| man(24 + n, [POLICE; 8][n])));
        things.extend(theirs.iter().enumerate().map(|(n, &k)| man(40 + n, k)));
        let mut w = flat(things);
        for i in 2..10 {
            w.ped_mut(i).leader = person(0);
        }
        for i in 10..10 + theirs.len() {
            w.ped_mut(i).leader = person(20);
        }
        w.ped_mut(1).mods = mods;
        w.wins_over(person(0), 1).unwrap()
    };
    // Eight police: 33. Against 31 + 1 it is more; against 32 + 1 not.
    assert!(against(
        &[AGENT, AGENT, AGENT, AGENT, AGENT, AGENT, CIVILIAN],
        0
    ));
    assert!(!against(
        &[AGENT, AGENT, AGENT, AGENT, AGENT, AGENT, OTHER],
        0
    ));
    // The agent's level 3 in bits 9–10 counts its following four times.
    assert!(against(&[AGENT, GUARD], 0));
    assert!(!against(&[AGENT, GUARD], 0x0600));
}

#[test]
fn the_event_makes_a_follower() {
    let hit = |kind: u16, event: u16, by: u16| {
        let mut w = scene(kind, &[]);
        let p = w.ped_mut(1);
        (p.event, p.attacker) = (event, by);
        let to = w.take_event(1);
        let p = w.ped(1);
        (
            to,
            p.leader,
            p.after,
            w.things[1].flags & flag::BUSY != 0,
            p.event,
            p.status,
        )
    };
    // Won over: state 0x2C with 0x1E to follow, the persuader for leader.
    assert_eq!(
        hit(CIVILIAN, 0x400, person(0)),
        (0x2C, person(0), 0x1E, true, 0, Status::Ok)
    );
    // Not won over: nothing but the event gone.
    assert_eq!(
        hit(GUARD, 0x400, person(0)),
        (0, 0, 0, false, 0, Status::Ok)
    );
    // A hit in the same event comes first, and the rest is dropped.
    assert_eq!(
        hit(CIVILIAN, 0x440, person(0)),
        (0x12, 0, 0, true, 0, Status::Ok)
    );
    // From something that is no person the original reads other records.
    assert_eq!(
        hit(CIVILIAN, 0x400, gun_at(0)).5,
        Status::Stopped(Why::Object(gun_at(0)))
    );
    // Through the people loop: the animation of 0x2C ends, and the person
    // follows.
    let mut w = scene(CIVILIAN, &[]);
    let p = w.ped_mut(1);
    (p.event, p.attacker) = (0x400, person(0));
    w.update_people();
    assert_eq!(w.things[1].state, 0x2C);
    w.update_people();
    assert_eq!((w.things[1].state, w.ped(1).leader), (0x1E, person(0)));
}
