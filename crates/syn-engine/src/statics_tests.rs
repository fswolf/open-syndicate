//! Unit tests of the statics loop; expectations worked out by hand from 0x2B940.

use crate::{
    rng::Rng,
    testing::{car, flat, ped, thing},
    thing::{flag, Body, Prop, Thing},
    World,
};
use syn_formats::game::Table;

const P: (i16, i16) = (0x2080, 0x2080);

fn prop(state: u8, at: (i16, i16), base_anim: u16, health: i16) -> Thing {
    let body = Body::Static(Prop {
        event: 0,
        base_anim,
        health,
        attacker: 0,
    });
    Thing {
        state,
        ..thing(Table::Statics, 0, at, body)
    }
}

/// The static of a world built with `flat(vec![people.., cars.., prop])`.
fn it(w: &World) -> (Thing, Prop) {
    let t = w.things[w.statics.start];
    match t.body {
        Body::Static(p) => (t, p),
        _ => unreachable!(),
    }
}

#[test]
fn a_traffic_light_runs_through_its_phases() {
    let mut w = flat(vec![prop(4, (0x2090, 0x2070), 0, 0)]);
    // High up, so that sinking 8 a tick does not take it below the ground during the test.
    w.things[0].z = 2000;
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).0.facing, it(&w).1.health),
        (5, 0, 100)
    );
    // The heading byte counts ticks; a phase ends on a tick it starts at a multiple
    // of 64 — so the very first one lasts a single tick.
    w.update_statics();
    let (t, _) = it(&w);
    assert_eq!((t.state, t.facing, t.anim), (6, 1, 0x410));
    // It settled toward the middle of its tile (at most 32 a tick) and, with no
    // tile 0x76 under it in the test world, sank 8.
    assert_eq!((t.x, t.y, t.z), (0x2080, 0x2080, 1992));
    for _ in 0..63 {
        w.update_statics();
    }
    assert_eq!((it(&w).0.state, it(&w).0.facing), (6, 0x40));
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (7, 0x411));
}

#[test]
fn a_light_stops_three_approaches() {
    // Phase 6 lets the second approach go and posts bit 9 on the others: the first
    // is a box 0x80 x 0x100 centred (0x100, 0x240) from the light.
    let waiting = |dx, dy| Thing {
        x: P.0 + dx,
        y: P.1 + dy,
        ..car(0, 0, 0, 0)
    };
    let event = |w: &World| match w.things[0].body {
        Body::Car(c) => c.event,
        _ => unreachable!(),
    };
    let mut w = flat(vec![waiting(0x100, 0x240), prop(6, P, 0, 0)]);
    w.things[1].facing = 1;
    w.update_statics();
    assert_eq!(event(&w), 0x200);
    // Phase 5 lets that one go.
    let mut w = flat(vec![waiting(0x100, 0x240), prop(5, P, 0, 0)]);
    w.things[1].facing = 1;
    w.update_statics();
    assert_eq!(event(&w), 0);
    // And phase 6 does not touch the second approach (0x240, -0x100).
    let mut w = flat(vec![waiting(0x240, -0x100), prop(6, P, 0, 0)]);
    w.things[1].facing = 1;
    w.update_statics();
    assert_eq!(event(&w), 0);
}

#[test]
fn a_light_below_the_ground_is_freed() {
    let mut w = flat(vec![prop(5, P, 0, 0)]);
    w.things[0].z = 7;
    w.things[0].facing = 1;
    w.update_statics();
    assert!(it(&w).0.freed);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_door_opens_for_anyone_near_and_shuts_behind_them() {
    // Reach: half the 0x100 box plus a person's 0x20.
    let mut w = flat(vec![ped(0, (P.0 + 0xA0, P.1)), prop(0x0C, P, 700, 0)]);
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x0D, 700));
    // Opening: one frame in the test world.
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x0E, 702));
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x0E, 704));
    // The person steps one unit out of reach.
    w.things[0].x += 1;
    w.update_statics();
    assert_eq!(it(&w).0.state, 0x0F);
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).0.anim, it(&w).1.health),
        (0x0C, 706, 0x28)
    );
    // Someone who is down does not count; heading 0x40 uses the second of each pair.
    let mut w = flat(vec![ped(0, P), prop(0x0C, P, 700, 0)]);
    w.things[0].flags |= flag::DOWN;
    w.things[1].facing = 0x40;
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x0C, 701));
}

#[test]
fn breakable_things_take_damage_from_events() {
    // Bits 3 and 0: 5 + 20 off; bit 6 is dropped; bit 2 is nobody's and stays.
    let mut w = flat(vec![prop(1, P, 0, 30)]);
    w.prop_mut(0).event = 0x08 | 0x01 | 0x40 | 0x04;
    w.update_statics();
    assert_eq!(
        (
            it(&w).0.state,
            it(&w).1.health,
            it(&w).1.event,
            it(&w).0.anim
        ),
        (1, 5, 0x04, 0x26A)
    );
    // Bit 4 takes 70: broken — health 100 again, state 2, which counts it down.
    w.prop_mut(0).event = 0x10;
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).1.health), (2, 100));
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).1.health, it(&w).0.anim),
        (2, 99, 0x26C)
    );
    // 0x12 goes to 0x14 on bits 4, 6 or 7, plays out, and ends in 0x15.
    let mut w = flat(vec![prop(0x12, P, 0, 0)]);
    w.prop_mut(0).event = 0x40;
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x14, 0x228));
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x15, 0x22A));
    // 0x16 hit while already out of health moves on twice in one tick.
    let mut w = flat(vec![prop(0x16, P, 2, -1)]);
    w.prop_mut(0).event = 0x10;
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).1.health, it(&w).0.anim),
        (0x17, 100, 0xE6)
    );
    let mut w = flat(vec![prop(0x16, P, 2, -1)]);
    w.update_statics();
    assert_eq!(it(&w).0.state, 0x17);
}

#[test]
fn the_come_and_go_states_draw_from_the_generator() {
    // 0x20: one draw of 739 a tick; 0x25: two. Rng(0) draws 571 and then not 0 either.
    let after = |n: usize| {
        let mut r = Rng(0);
        (0..n).for_each(|_| {
            r.below(0x2E3);
        });
        r.0
    };
    let mut w = flat(vec![prop(0x20, P, 0, 0)]);
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, w.rng.0, it(&w).0.anim),
        (0x20, after(1), 0x7A7)
    );
    let mut w = flat(vec![prop(0x25, P, 0, 0)]);
    w.things[0].flags |= flag::OUT;
    w.update_statics();
    assert_eq!((it(&w).0.state, w.rng.0), (0x25, after(2)));
    // A seed whose next number is a multiple of 739: 0x20 turns into 0x21.
    let seed = (0..=u16::MAX).find(|&s| Rng(s).below(0x2E3) == 0).unwrap();
    let mut w = flat(vec![prop(0x20, P, 0, 0)]);
    w.rng = Rng(seed);
    w.update_statics();
    assert_eq!(it(&w).0.state, 0x21);
    // From 0x25 the same draw brings it back into play as 0x20.
    let mut w = flat(vec![prop(0x25, P, 0, 0)]);
    w.things[0].flags |= flag::OUT;
    w.rng = Rng(seed);
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.flags & flag::OUT), (0x20, 0));
    // 0x23 counts down past zero before moving on.
    let mut w = flat(vec![prop(0x23, P, 0, 0)]);
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).1.health), (0x23, -1));
    w.update_statics();
    assert_eq!(it(&w).0.state, 0x24);
}

#[test]
fn a_gate_opens_while_a_vehicle_is_within_two_tiles() {
    let near = |tiles: i16| Thing {
        x: P.0 + tiles * 0x100,
        y: P.1,
        ..car(0, 0, 0, 0)
    };
    // Two tiles away counts (the 5 x 5 tiles start two before the gate's own).
    let mut w = flat(vec![near(2), prop(0x26, P, 0, 0)]);
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x27, 0x18C));
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).0.flags & flag::OUT),
        (0x28, flag::OUT)
    );
    // Open for as long as the vehicle is there.
    w.update_statics();
    assert_eq!(it(&w).0.state, 0x28);
    w.things[0].flags |= flag::DOWN;
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).0.anim, it(&w).0.flags & flag::OUT),
        (0x29, 0x18D, 0)
    );
    w.update_statics();
    assert_eq!(
        (it(&w).0.state, it(&w).0.anim, it(&w).1.health),
        (0x26, 0x18B, 0x28)
    );
    // Three tiles away does not; a gate facing 0x40 uses the other set of animations.
    let mut w = flat(vec![near(3), prop(0x26, P, 0, 0)]);
    w.things[1].facing = 0x40;
    w.update_statics();
    assert_eq!((it(&w).0.state, it(&w).0.anim), (0x26, 0x188));
}
