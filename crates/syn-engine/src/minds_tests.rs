//! Unit tests of the computer players' routine; expectations are worked out
//! by hand from 0x15B10 and 0x15C60.

use crate::{
    minds::Mind,
    orders_tests::{gun, gun_at, man, person},
    testing::flat,
    thing::{flag, Body, Thing},
    World,
};

/// Player 1 with two agents in people records 8 and 9, each with a type-4
/// weapon (a full load is 11) holding 11; a human player's agent in record 0.
/// The routine steps every third pass.
fn world() -> World {
    let mut things: Vec<Thing> = vec![man(0, 0x0402), man(8, 0x1402), man(9, 0x1402)];
    for (k, who) in [1, 2].into_iter().enumerate() {
        if let Body::Ped(p) = &mut things[who].body {
            p.weapon = gun_at(k);
        }
        things.push(gun(k, 4, 11));
    }
    let mut w = flat(things);
    w.start = [2, 2, 3, 0, 0, 0, 3, 0];
    w.players[1].first = 8;
    w.brain.computer[1] = true;
    for n in 0..2 {
        w.brain.minds[8 + n] = Mind {
            state: 3,
            ..Mind::fresh(1, 3, person(8 + n))
        };
    }
    w
}

fn ammo(w: &World, n: usize) -> i16 {
    match w.thing_at(gun_at(n)).unwrap().body {
        Body::Weapon(g) => g.ammo,
        _ => unreachable!(),
    }
}

#[test]
fn every_pass_refills_and_selects() {
    let mut w = world();
    w.think();
    // A quarter of 11, rounded down; the last agent looked at stays selected.
    assert_eq!((ammo(&w, 0), ammo(&w, 1), w.players[1].selected), (2, 2, 1));
    // Someone down is given up (state 5) before anything else, for good.
    let mut w = world();
    w.things[1].flags |= flag::DOWN;
    w.think();
    assert_eq!(
        (ammo(&w, 0), ammo(&w, 1), w.brain.minds[8].state),
        (11, 2, 5)
    );
    w.things[1].flags &= !flag::DOWN;
    w.think();
    assert_eq!(ammo(&w, 0), 11);
    // A player 0x15660 did not set up, or a record with no agent (0xD): nothing.
    let mut w = world();
    w.brain.computer[1] = false;
    w.think();
    assert_eq!((ammo(&w, 0), w.brain.passes), (11, 1));
}

/// With no weapon the original takes pointer 0 for one. That is inside the
/// first people record: the "type" is the high byte of its +0x16 and the
/// "ammunition" its +0x12, the animation word.
#[test]
fn an_unarmed_agent_writes_into_the_first_people_record() {
    let mut w = world();
    w.ped_mut(1).weapon = 0;
    (w.ped_mut(0).attacker, w.things[0].anim) = (0x0400, 777);
    w.think();
    assert_eq!((w.things[0].anim, ammo(&w, 0)), (2, 11));
}

#[test]
fn states_step_only_when_due() {
    // State 0xB: stop (order 0x18) and forget, unless standing already.
    let mut w = world();
    w.things[1].state = 2;
    let m = &mut w.brain.minds[8];
    (
        m.state,
        m.script,
        m.hit,
        m.ordered,
        m.objective,
        m.target,
        m.found,
    ) = (0x0B, 4, 1, 1, 2, 99, Some(77));
    w.think();
    w.think();
    assert_eq!((w.things[1].state, w.brain.minds[8].script), (2, 4));
    w.think();
    let m = w.brain.minds[8];
    assert_eq!((w.things[1].state, m.state), (0, 0x0B));
    assert_eq!(
        (m.script, m.hit, m.ordered, m.objective, m.target, m.found),
        (0xFF, 0, 0, 0, 0, None)
    );
    assert_eq!((w.brain.passes, w.brain.stepped), (3, 3));
    // Standing: left alone.
    w.brain.minds[8].target = 5;
    for _ in 0..3 {
        w.think();
    }
    assert_eq!((w.brain.minds[8].target, w.brain.stepped), (5, 6));
    // After a pointer that names no record: the agent's routine is left there,
    // but its weapon is still refilled every pass.
    let mut w = world();
    (w.brain.minds[8].state, w.brain.minds[8].target) = (6, 99);
    for _ in 0..3 {
        w.think();
    }
    assert_eq!(
        (w.brain.minds[8].stopped, w.brain.minds[9].stopped),
        (Some(6), None)
    );
    assert_eq!(w.minds_stopped().into_iter().collect::<Vec<_>>(), [(6, 1)]);
    match &mut w.things[3].body {
        Body::Weapon(g) => g.ammo = 9,
        _ => unreachable!(),
    }
    w.think();
    assert_eq!(ammo(&w, 0), 2);
}

#[test]
fn being_hit() {
    // Event bit 6 with health to spare: stop, remember who did it, and state
    // 0xC for ten steps — which, unlike the others, steps every pass, this one
    // included.
    let mut w = world();
    w.things[1].state = 2;
    (w.ped_mut(1).event, w.ped_mut(1).attacker) = (0x40, person(0));
    w.brain.minds[8].ordered = 1;
    w.think();
    let m = w.brain.minds[8];
    assert_eq!(
        (m.hit, m.target, m.state, m.before, m.wait, m.ordered),
        (1, person(0), 0x0C, 3, 9, 0)
    );
    assert_eq!(w.things[1].state, 0);
    // Hit again while waiting: the count is not begun again.
    w.think();
    assert_eq!(w.brain.minds[8].wait, 8);
    // No counting while the person is in state 0x12 or 0x16.
    w.ped_mut(1).event = 0;
    w.things[1].state = 0x12;
    w.think();
    assert_eq!(w.brain.minds[8].wait, 8);
    w.things[1].state = 0;
    // Eight more passes: back to what it was doing (3) by way of state 6.
    for _ in 0..8 {
        assert_eq!(w.brain.minds[8].state, 0x0C);
        w.think();
    }
    let m = w.brain.minds[8];
    assert_eq!((m.state, m.resume, m.ordered, m.wait), (6, 3, 0, 0));
    // From 6, 9 or 0xA it goes straight back.
    let mut w = world();
    (w.brain.minds[8].state, w.ped_mut(1).event) = (9, 0x40);
    w.think();
    w.ped_mut(1).event = 0;
    for _ in 0..9 {
        w.think();
    }
    assert_eq!((w.brain.minds[8].state, w.brain.minds[8].resume), (9, 0));
}

/// Hit with less than 2 health: one random number below 100; under 5 the
/// agent blows itself up at once (state 4, order 0x10). From 0x0017 the
/// generator gives 0x6F56, 2 below 100; from 0x1234, 0xE793, 83.
#[test]
fn hit_and_nearly_dead() {
    let hurt = |seed: u16| {
        let mut w = world();
        w.rng.0 = seed;
        let p = w.ped_mut(1);
        (p.event, p.health, p.mods) = (0x40, 1, 0x20);
        w.things[1].state = 2;
        w.think();
        w
    };
    let w = hurt(0x1234);
    let m = w.brain.minds[8];
    assert_eq!(
        (m.state, m.hit, w.rng.0, w.ped(1).health, w.things[1].state),
        (3, 0, 0xE793, 1, 2)
    );
    // Blown up: health -10, and twenty more numbers drawn (chest level 1).
    let w = hurt(0x0017);
    assert_eq!((w.brain.minds[8].state, w.ped(1).health), (4, 0xFFF6));
    let mut after = crate::rng::Rng(0x6F56);
    for _ in 0..20 {
        after.below(2);
    }
    assert_eq!(w.rng, after);
}

/// 0x16208: an agent standing, whose script record says "walk to (x, y, z)"
/// (type 1, order 3) and who is somewhere else, goes to state 8.
#[test]
fn a_walk_not_finished_is_ordered_again() {
    let at = |x: i16, state: u8, kind: u8| {
        let mut w = world();
        w.brain.scripts[4][7..15].copy_from_slice(&[kind, 3, 0x80, 0x40, 0x80, 0x40, 0x80, 0x00]);
        w.brain.minds[8].script = 4;
        (w.things[1].x, w.things[1].y, w.things[1].z) = (x, 0x4080, 0x80);
        w.things[1].state = state;
        for _ in 0..3 {
            w.think();
        }
        w.brain.minds[8].state
    };
    assert_eq!(at(0x4180, 0, 1), 8);
    assert_eq!(at(0x4080, 0, 1), 3);
    assert_eq!(at(0x4180, 2, 1), 3);
    assert_eq!(at(0x4180, 0, 2), 3);
}

/// An agent hurt by nobody (a fire: +0x16 is 0) goes after pointer 0. The
/// flag that says "down" is then bit 8 of the first person's height: at 0x100
/// nobody is down, and given up — levels at 0x7F, back to the state before by
/// way of 8; at 0x200 nobody is up, and out of sight: state 9.
#[test]
fn going_after_nobody() {
    for (z, state, aim) in [(0x100, 8, 0x7F), (0x200, 9, 0xFF)] {
        let mut w = world();
        w.things[0].z = z;
        w.things[1].facing = 0;
        for l in &mut w.ped_mut(1).levels {
            l.aim = 0xFF;
        }
        let m = &mut w.brain.minds[8];
        (m.state, m.resume, m.target) = (6, 2, 0);
        for _ in 0..3 {
            w.think();
        }
        let m = w.brain.minds[8];
        assert_eq!((m.stopped, m.state), (None, state), "{z:#x}");
        assert_eq!(w.ped(1).levels.map(|l| l.aim), [aim; 3], "{z:#x}");
    }
}
