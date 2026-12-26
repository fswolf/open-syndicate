//! Unit tests of the vehicle loop.

use crate::{
    testing::*,
    thing::{flag, kind, Body, Car, Status, Thing},
    World,
};

#[test]
fn vehicle_loop() {
    let set = |t: &mut Thing, f: &dyn Fn(&mut Car)| {
        if let Body::Car(c) = &mut t.body {
            f(c)
        }
    };
    let mut driver = ped(0, (0x7080, 0x5080));
    let lead = Thing {
        state: 0x09,
        facing: 0x35,
        ..car(0, 0x20, 0, 0)
    };
    // A carriage coupled 0x180 behind the leader in x, saved somewhere else.
    let mut wagon = Thing {
        state: 0x09,
        facing: 0x40,
        ..car(1, 0x30, 0, 0)
    };
    set(&mut wagon, &|c| {
        (c.follows, c.offset, c.variant) = (lead.ptr, (-0x180, 0, 0), 2)
    });
    // A wreck, a vehicle in a state without a rule, and one whose agent driver is moving fast.
    let wreck = Thing {
        state: 0x04,
        facing: 0x80,
        anim: 0x19E,
        ..car(2, 0x40, 0, 0)
    };
    let idle = Thing {
        state: 0x15,
        anim: 77,
        ..car(3, 0x50, 0, 0)
    };
    if let Body::Ped(p) = &mut driver.body {
        (p.kind, p.speed) = (kind::AGENT, 0x20);
    }
    let fast = Thing {
        state: 0x01,
        ..car(4, 0x60, 0, driver.ptr)
    };
    let mut hurt = Thing {
        state: 0x01,
        ..car(5, 0x70, 0, 0)
    };
    set(&mut hurt, &|c| c.health = -1);
    let mut w = flat(vec![driver, lead, wagon, wreck, idle, fast, hurt]);
    w.update_vehicles();
    let [lead, wagon, wreck, idle, fast, hurt] = [1, 2, 3, 4, 5, 6].map(|i| w.things[i]);
    // Sound states snap the heading to a quarter turn; a train shows its variant + half-turn bit.
    assert_eq!((lead.facing, lead.anim), (0x40, 0x1AC + 1));
    assert_eq!(
        ((wagon.x, wagon.y), wagon.anim),
        ((lead.x - 0x180, lead.y), 0x1B8 + 1)
    );
    assert_eq!(w.grid_mismatches(), 0);
    // Wrecks keep their heading; quarter 2 of base 0x19C is the animation it already had.
    assert_eq!((wreck.facing, wreck.anim), (0x80, 0x19E));
    assert_eq!(idle.anim, 77);
    let status = |t: Thing| match t.body {
        Body::Car(c) => c.status,
        _ => unreachable!(),
    };
    assert_eq!(status(fast), Status::Ok);
    // Health below zero: it blows up — health 100, the burning state, down and
    // busy, a blast (effect state 0x0D) one unit off; the animation is still the
    // sound state's (base 0x190, heading 0).
    assert_eq!(status(hurt), Status::Ok);
    assert!(matches!(hurt.body, Body::Car(c) if c.health == 100));
    assert_eq!(
        (
            hurt.state,
            hurt.flags & (flag::DOWN | flag::BUSY),
            hurt.anim
        ),
        (0x03, flag::DOWN | flag::BUSY, 0x190)
    );
    let blast = w.things[w.effects.start];
    assert_eq!(
        (blast.freed, blast.state, blast.x, blast.y, blast.z),
        (false, 0x0D, hurt.x + 1, hurt.y + 1, hurt.z)
    );
    // Next tick it burns: one off the count, the burning state's animation.
    w.update_vehicles();
    let hurt = w.things[6];
    assert!(matches!(hurt.body, Body::Car(c) if c.health == 99 && c.status == Status::Ok));
    assert_eq!((hurt.state, hurt.anim), (0x03, 0x198));
    assert_eq!(status(lead), Status::Ok);
}

/// A vehicle in `state` at tile column 0x20 with riders: person 0 at the
/// wheel, the others behind it in order (each one's +0x24 is the rider
/// before, the driver's the vehicle; +0x22 the rider after). `kinds` gives
/// each rider's kind word.
fn loaded(state: u8, kinds: &[u16]) -> World {
    let vehicle = Thing {
        state,
        ..car(0, 0x20, 0, 0)
    };
    let mut riders: Vec<Thing> = (0..kinds.len())
        .map(|i| ped(i, (vehicle.x, vehicle.y)))
        .collect();
    let ptrs: Vec<u16> = riders.iter().map(|t| t.ptr).collect();
    for (i, t) in riders.iter_mut().enumerate() {
        t.flags |= flag::OUT;
        t.state = if i == 0 { 0x03 } else { 0x08 };
        if let Body::Ped(p) = &mut t.body {
            p.kind = kinds[i];
            p.vehicle = if i == 0 { vehicle.ptr } else { ptrs[i - 1] };
            p.next_rider = ptrs.get(i + 1).copied().unwrap_or(0);
        }
    }
    let n = riders.len();
    riders.push(Thing {
        body: match vehicle.body {
            Body::Car(c) => Body::Car(Car {
                driver: ptrs.first().copied().unwrap_or(0),
                ..c
            }),
            b => b,
        },
        ..vehicle
    });
    let w = flat(riders);
    assert!(matches!(w.things[n].body, Body::Car(_)));
    w
}

fn the_car(w: &mut World) -> &mut Car {
    let i = w.things.iter().position(|t| matches!(t.body, Body::Car(_)));
    match &mut w.things[i.unwrap()].body {
        Body::Car(c) => c,
        _ => unreachable!(),
    }
}

#[test]
fn burning_counts_down_and_throws_the_riders_out_one_a_tick() {
    let mut w = loaded(0x03, &[1, 1]);
    let (a, b) = (w.things[0].ptr, w.things[1].ptr);
    let at = (w.things[2].x, w.things[2].y);
    (the_car(&mut w).health, the_car(&mut w).attacker) = (2, 0x1234);
    w.update_vehicles();
    // The driver is out, one unit off, alight (state 0x14, flag bit 3) and
    // blames the vehicle's attacker; the wheel has passed to the passenger,
    // who is still aboard: getting out cleared the +0x22 the walk goes by.
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!(
        (t.state, t.x, t.y, t.flags & (flag::OUT | flag::BUSY)),
        (0x14, at.0 + 1, at.1 + 1, flag::BUSY)
    );
    assert_eq!((p.attacker, p.vehicle, p.next_rider), (0x1234, 0, 0));
    let (t, p) = (w.things[1], *w.ped(1));
    assert_eq!(
        (t.state, t.flags & flag::OUT, p.vehicle),
        (0x08, flag::OUT, w.things[2].ptr)
    );
    let c = *the_car(&mut w);
    assert_eq!((c.health, c.driver), (1, b));
    let v = w.things[2];
    assert_eq!(
        (v.state, v.flags & (flag::DOWN | flag::BUSY), v.anim),
        (0x03, flag::DOWN | flag::BUSY, 0x198)
    );
    // The second tick takes the passenger; the third ends the fire (the
    // count goes below zero) and the wreck's state follows.
    w.update_vehicles();
    assert_eq!((w.things[1].state, w.ped(1).attacker), (0x14, 0x1234));
    assert_eq!((the_car(&mut w).health, the_car(&mut w).driver), (0, 0));
    w.update_vehicles();
    assert_eq!((w.things[2].state, the_car(&mut w).health), (0x04, -1));
    // A wreck only shows its frames.
    w.update_vehicles();
    assert_eq!((w.things[2].state, the_car(&mut w).health), (0x04, -1));
    assert_eq!(the_car(&mut w).status, Status::Ok);
    assert_eq!(a, w.things[0].ptr);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn damage_to_a_sound_vehicle() {
    // (event, attacker, driver?, down?) → (health, event left)
    let cases: [(u16, u16, bool, bool, i16, u16); 9] = [
        (0x0008, 0x1234, false, false, 90, 0),      // fire
        (0x0208, 0x1234, false, false, 90, 0x0200), // bit 9 (the red light) stays
        (0x0090, 0x1234, false, false, -200, 0),    // beam and blast: 300 once
        (0x0048, 0x1234, false, false, 90, 0),      // the first bit found counts
        (0x0040, 0x1234, false, false, 100, 0),     // a bullet: nothing here
        (0x0001, 0x1234, false, false, 100, 0),     // no bit that hurts
        (0x0080, 0, false, false, 100, 0),          // nobody at the wheel, nobody to blame
        (0x0080, 0, true, false, -200, 0),          // a driver, and it was not the driver
        (0x0080, 0x1234, false, true, 100, 0x0080), // down: the event is left
    ];
    for (event, attacker, driven, down, health, left) in cases {
        let mut w = loaded(0x01, if driven { &[kind::AGENT] } else { &[] });
        let v = w.things.len() - 257;
        assert!(matches!(w.things[v].body, Body::Car(_)));
        if down {
            w.things[v].flags |= flag::DOWN;
        }
        (the_car(&mut w).event, the_car(&mut w).attacker) = (event, attacker);
        w.update_vehicles();
        let c = *the_car(&mut w);
        assert_eq!(
            (c.health, c.event, c.status),
            (health, left, Status::Ok),
            "{event:#x}"
        );
    }
    // What the driver did to its own vehicle does not count.
    let mut w = loaded(0x01, &[kind::AGENT]);
    let d = w.things[0].ptr;
    (the_car(&mut w).event, the_car(&mut w).attacker) = (0x0080, d);
    w.update_vehicles();
    assert_eq!((the_car(&mut w).health, the_car(&mut w).event), (100, 0));
}

#[test]
fn damage_alarms_the_first_rider_it_can() {
    // At the wheel an agent (passed over), then someone with a leader (passed
    // over), a passer-by, a guard.
    let mut w = loaded(0x01, &[kind::AGENT, 1, 1, 8]);
    let ptrs: Vec<u16> = (0..4).map(|i| w.things[i].ptr).collect();
    w.ped_mut(1).leader = 0x4321;
    (the_car(&mut w).event, the_car(&mut w).attacker) = (0x0040, 0x1234);
    w.update_vehicles();
    // The passer-by gets out and runs from the attacker, all three level
    // groups aimed and forced to the top. The walk ends with it: the guard
    // behind is not reached this time, and now rides behind person 1.
    let (t, p) = (w.things[2], *w.ped(2));
    assert_eq!(
        (t.state, p.after, p.quarry, p.vehicle),
        (0x1F, 0x1F, 0x1234, 0)
    );
    assert!(p.levels.iter().all(|l| (l.aim, l.forced) == (0xFF, 0xFF)));
    assert_eq!(t.flags & flag::OUT, 0);
    assert_eq!([0, 1, 3].map(|i| w.things[i].state), [0x03, 0x08, 0x08]);
    assert_eq!((w.ped(1).next_rider, w.ped(3).vehicle), (ptrs[3], ptrs[1]));
    assert_eq!(the_car(&mut w).driver, ptrs[0]);
    // Hit again: the guard gets out and goes after the attacker.
    (the_car(&mut w).event, the_car(&mut w).attacker) = (0x0008, 0x2222);
    w.update_vehicles();
    let (t, p) = (w.things[3], *w.ped(3));
    assert_eq!((t.state, p.after, p.quarry), (0x20, 0x20, 0x2222));
    assert!(p.levels.iter().all(|l| (l.aim, l.forced) == (0xFF, 0xFF)));
    assert_eq!(w.ped(1).next_rider, 0);
    // The second kind of vehicle (states 5, 6) alarms nobody.
    let mut w = loaded(0x05, &[1]);
    (the_car(&mut w).event, the_car(&mut w).attacker) = (0x0008, 0x1234);
    w.update_vehicles();
    assert_eq!((w.things[0].state, the_car(&mut w).health), (0x03, 90));
    assert_eq!(w.grid_mismatches(), 0);
}
