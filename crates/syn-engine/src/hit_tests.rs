//! Unit tests of the area-hit routine, called the way a fast vehicle calls it.

use crate::{
    testing::*,
    thing::{flag, state, Body, Status, Thing},
};

#[test]
fn a_fast_vehicle_hits_what_is_around_it() {
    // Kind-2 vehicle (state 5) at (0x2080, 0x2080); its driver does 32.
    let mut driver = Thing {
        state: 0x24,
        flags: flag::OUT,
        ..ped(0, (0x2080, 0x2080))
    };
    if let Body::Ped(p) = &mut driver.body {
        p.speed = 0x20;
    }
    let vehicle = Thing {
        state: 0x05,
        x: 0x2080,
        y: 0x2080,
        ..car(0, 0x20, 0x40, driver.ptr)
    };
    let bystander = |index, at| Thing {
        state: 0x24,
        ..ped(index, at)
    };
    // The box is 240 square (120 either side); a person's own box adds 32.
    let near = bystander(1, (0x2080 + 120 + 32, 0x2080));
    let far = bystander(2, (0x2080 + 120 + 33, 0x2080));
    let above = Thing {
        z: 128 + 0x101,
        ..bystander(3, (0x2090, 0x2090))
    };
    let mut down = bystander(4, (0x2090, 0x2090));
    down.flags |= flag::DOWN;
    let mut w = flat(vec![driver, near, far, above, down, vehicle]);
    w.update_vehicles();
    let events: Vec<u16> = (0..5).map(|i| w.ped(i).event).collect();
    // The driver (out of play), the far one, the one above the box and the one down are missed.
    assert_eq!(events, [0, 1, 0, 0, 0]);
    assert_eq!(w.ped(1).saved_facing, 0x40);
    // The person hit takes the event at its next update (state 0x13) and the blow on the one
    // after: no armour, so health -1, and it is thrown along the vehicle's heading. In this
    // world every frame ends its animation, so the flight ends at once: dying (0x18),
    // and a tick later the body lies inactive.
    w.things[1].state = state::IDLE;
    w.update_people();
    assert_eq!(w.things[1].state, 0x13);
    let x = w.things[1].x;
    w.update_people();
    let (t, p) = (w.things[1], *w.ped(1));
    assert_eq!(
        (t.state, p.health, t.facing, p.speed),
        (0x18, 0xFFFF, 0x40, 81)
    );
    assert!((160..=240).contains(&(t.x - x)) && t.flags & flag::MAY_DROP != 0);
    w.update_people();
    assert_eq!(
        (w.things[1].state, w.ped(1).status),
        (state::INACTIVE, Status::Ok)
    );
    // Below speed 32 nothing is hit.
    let mut w = flat(vec![driver, near, vehicle]);
    w.ped_mut(0).speed = 0x1F;
    w.update_vehicles();
    assert_eq!(w.ped(1).event, 0);
}
