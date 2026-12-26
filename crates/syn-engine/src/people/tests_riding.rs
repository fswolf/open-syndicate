//! Unit tests of driving, getting in and out, and riding. Expected values are
//! worked out from the disassembly.

use crate::{
    testing::*,
    thing::{flag, kind, state, Body, Car, Status, Thing, Why},
    World,
};

#[test]
fn driving_straight_at_the_target() {
    let mut driver = Thing {
        state: state::WALK,
        ..ped(0, (0x2040, 0x0A50))
    };
    let vehicle = Thing {
        state: 0x05,
        x: 0x2040,
        y: 0x0A50,
        ..car(0, 0x20, 0x40, driver.ptr)
    };
    if let Body::Ped(p) = &mut driver.body {
        (p.vehicle, p.target, p.base_speed, p.after) =
            (vehicle.ptr, (0x2A80, 0x0B80, 128), 100, state::WALK);
    }
    let mut w = flat(vec![driver, vehicle]);
    // Ten tiles to go in x, one in y: head along x at speed 0 + 4, y drifts 32 toward mid-tile.
    w.tick();
    let (d, v) = (w.things[0], w.things[1]);
    assert_eq!(
        ((d.x, d.y), (v.x, v.y), w.ped(0).speed),
        ((0x2044, 0x0A70), (0x2044, 0x0A70), 4)
    );
    assert!(matches!(v.body, Body::Car(c) if c.heading == 0x40 && c.status == Status::Ok));
    assert_eq!(w.grid_mismatches(), 0);
    // It gains 4 a tick and keeps going past 32, where the vehicle loop starts hitting
    // whatever is around it.
    (0..9).for_each(|_| w.tick());
    assert_eq!(w.ped(0).speed, 40);
    assert!(matches!(w.things[1].body, Body::Car(c) if c.status == Status::Ok));
}

/// A driver in a car of the first kind, on a +x lane (type 7) along tile row 10, heading for
/// a target ten tiles on; `others` share the world.
fn on_the_road(speed: u8, others: Vec<Thing>) -> World {
    let mut driver = Thing {
        state: state::WALK,
        flags: flag::OUT,
        ..ped(0, (0x2040, 0x0A80))
    };
    let vehicle = Thing {
        state: 0x01,
        x: 0x2040,
        ..car(0, 0x20, 0x40, driver.ptr)
    };
    if let Body::Ped(p) = &mut driver.body {
        (p.vehicle, p.target, p.base_speed, p.speed, p.after) =
            (vehicle.ptr, (0x2A80, 0x0A40, 128), 100, speed, state::WALK);
    }
    let mut things = vec![driver];
    things.extend(others.iter().filter(|t| t.ped().is_some()));
    things.push(vehicle);
    things.extend(others.iter().filter(|t| t.ped().is_none()));
    street(7, things)
}

#[test]
fn driving_by_road() {
    // Clear road: gain 4, drift 32 toward the lane's side of the tile (0x40), go straight.
    let mut w = on_the_road(8, vec![]);
    w.update_people();
    let (d, v) = (w.things[0], w.things[1]);
    assert_eq!(
        ((d.x, d.y), (v.x, v.y), w.ped(0).speed),
        ((0x204C, 0x0A60), (0x204C, 0x0A60), 12)
    );
    assert_eq!((v.facing, w.ped(0).chose_at), (0x40, (0x2040, 0x0A60)));
    // A vehicle on the next tile: stop. The driver still takes the drifted position; the car stays.
    let mut w = on_the_road(8, vec![car(1, 0x21, 0x40, 0)]);
    w.update_people();
    let (d, v) = (w.things[0], w.things[1]);
    assert_eq!(
        (w.ped(0).speed, (d.x, d.y), (v.x, v.y)),
        (0, (0x2040, 0x0A60), (0x2040, 0x0A80))
    );
    // A vehicle two tiles on whose driver does 20: match it less 8.
    let mut slow = ped(1, (0x7080, 0x5080));
    if let Body::Ped(p) = &mut slow.body {
        p.speed = 20;
    }
    let mut w = on_the_road(30, vec![slow, car(1, 0x22, 0x40, slow.ptr)]);
    w.update_people();
    assert_eq!(w.ped(0).speed, 12);
    // A person two tiles on: brake by 16 — unless an agent is driving.
    let walker = || Thing {
        state: 0x24,
        ..ped(1, (0x2280, 0x0A80))
    };
    let mut w = on_the_road(30, vec![walker()]);
    w.update_people();
    assert_eq!(w.ped(0).speed, 14);
    let mut w = on_the_road(30, vec![walker()]);
    w.ped_mut(0).kind = kind::AGENT;
    w.update_people();
    assert_eq!(w.ped(0).speed, 34);
}

#[test]
fn turning_at_a_side_road() {
    // A +x lane along row 10 and a +y lane (type 8) up tile column 0x23 from row 11.
    let lanes = |x: usize, y: usize| match (x, y) {
        (_, 10) => 7,
        (0x23, 11..) => 8,
        _ => FLOOR,
    };
    let mut driver = Thing {
        state: state::WALK,
        flags: flag::OUT,
        ..ped(0, (0x2240, 0x0A40))
    };
    let vehicle = Thing {
        state: 0x01,
        x: 0x2240,
        y: 0x0A40,
        ..car(0, 0x22, 0x40, driver.ptr)
    };
    if let Body::Ped(p) = &mut driver.body {
        (p.vehicle, p.target, p.base_speed, p.speed, p.after) =
            (vehicle.ptr, (0x2380, 0x1480, 128), 100, 60, state::WALK);
    }
    let mut w = World::synthetic(lanes, vec![driver, vehicle]);
    // The target lies off in +y and the look-ahead sees the lane that way one tile on:
    // a turn is coming, so brake by 8 (not below half the top speed).
    w.update_people();
    assert_eq!((w.ped(0).speed, w.things[1].facing), (52, 0x40));
    // Carry on until the car is on the junction tile; there it turns to +y.
    (0..4).for_each(|_| w.update_people());
    assert_eq!((w.things[1].x >> 8, w.things[1].facing), (0x23, 0x00));
}

#[test]
fn walking_to_a_car_and_getting_in() {
    let empty = Thing {
        state: 0x01,
        ..car(0, 0x22, 0x40, 0)
    };
    let mut walker = Thing {
        state: 0x05,
        ..ped(0, (0x2080, 0x0A80))
    };
    if let Body::Ped(p) = &mut walker.body {
        (p.object, p.after, p.loop_step) = (empty.ptr, 0x06, 0);
    }
    let mut w = flat(vec![walker, empty]);
    // Walk toward the car (speed 32 with these levels) until within 128 of it; then state 6.
    w.update_people();
    assert_eq!(
        ((w.things[0].x, w.things[0].y), w.ped(0).target),
        ((0x20A0, 0x0A80), (0x2280, 0x0A80, 128))
    );
    let mut ticks = 1;
    while w.things[0].state == 0x05 {
        w.update_people();
        ticks += 1;
    }
    assert_eq!(
        (w.things[0].state, w.things[0].x, ticks),
        (0x06, 0x2220, 14)
    );
    // Getting in: the walker becomes the driver, takes the car's top speed and its position,
    // is out of play, and moves on (no chain: idle).
    w.update_people();
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!(
        (t.state, (t.x, t.y), t.flags & flag::OUT),
        (state::IDLE, (0x2280, 0x0A80), flag::OUT)
    );
    assert_eq!(
        (p.vehicle, p.base_speed, p.chose_at),
        (empty.ptr, 60, (0x2280, 0x0A80))
    );
    assert!(matches!(w.things[1].body, Body::Car(c) if c.driver == t.ptr));
    assert_eq!(w.grid_mismatches(), 0);

    // A second person boarding the same car becomes a passenger behind the driver.
    let mut second = Thing {
        state: 0x06,
        ..ped(1, (0x2270, 0x0A80))
    };
    if let Body::Ped(p) = &mut second.body {
        p.object = empty.ptr;
    }
    let driver_ptr = w.things[0].ptr;
    let mut taken = empty;
    if let Body::Car(c) = &mut taken.body {
        c.driver = driver_ptr;
    }
    let mut w2 = flat(vec![w.things[0], second, taken]);
    w2.things[0].state = 0x24;
    w2.update_people();
    assert_eq!(
        (w2.things[1].state, w2.ped(1).vehicle, w2.ped(0).next_rider),
        (0x08, driver_ptr, second.ptr)
    );
    assert_eq!(
        w2.things[1].flags & (flag::OUT | flag::BUSY),
        flag::OUT | flag::BUSY
    );

    // Too far away when the state starts: back to walking there.
    let mut far = second;
    far.x = 0x2000;
    let mut w3 = flat(vec![far, empty]);
    w3.update_people();
    assert_eq!((w3.things[0].state, w3.ped(0).after), (0x05, 0x06));
}

#[test]
fn riding_and_getting_out() {
    // A car with a driver (person 0) and one passenger (person 1) hanging off the driver.
    let vehicle = Thing {
        state: 0x01,
        ..car(0, 0x22, 0x40, 0)
    };
    let rider = |index: usize, st: u8, before: u16, next: u16| {
        let mut t = Thing {
            state: st,
            flags: flag::OUT | flag::BUSY,
            ..ped(index, (0x2280, 0x0A80))
        };
        if let Body::Ped(p) = &mut t.body {
            (p.vehicle, p.next_rider, p.base_speed, p.own_speed) = (before, next, 60, 32);
        }
        t
    };
    let build = |driver_state: u8| {
        let driver = rider(0, driver_state, vehicle.ptr, 0);
        let passenger = rider(1, state::PASSENGER, driver.ptr, 0);
        let mut driver = driver;
        if let Body::Ped(p) = &mut driver.body {
            p.next_rider = passenger.ptr;
        }
        let mut v = vehicle;
        if let Body::Car(c) = &mut v.body {
            c.driver = driver.ptr;
        }
        flat(vec![driver, passenger, v])
    };
    // The passenger stays on the vehicle's spot wherever that goes.
    let mut w = build(0x24);
    w.things[2].x = 0x2400;
    w.update_people();
    assert_eq!(
        (w.things[1].state, w.things[1].x),
        (state::PASSENGER, 0x2400)
    );
    // The driver gets out: one unit aside, in play again, own speed back; the passenger now
    // hangs off the car and the car's driver is the passenger...
    let mut w = build(state::GET_OUT);
    let (driver_ptr, passenger_ptr) = (w.things[0].ptr, w.things[1].ptr);
    w.update_people();
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!(
        ((t.x, t.y), t.flags & flag::OUT, t.state),
        ((0x2281, 0x0A81), 0, state::IDLE)
    );
    assert_eq!((p.vehicle, p.next_rider, p.base_speed), (0, 0, 32));
    assert!(matches!(w.things[2].body, Body::Car(c) if c.driver == passenger_ptr));
    // ...who, in the same tick (it comes later in the table), finds itself first in a car
    // that is not a train and takes it over, with the car's top speed.
    let (t, p) = (w.things[1], *w.ped(1));
    assert_eq!(
        (p.vehicle, p.base_speed, t.state, t.flags & flag::BUSY),
        (vehicle.ptr, 60, state::IDLE, 0)
    );
    assert_ne!(driver_ptr, passenger_ptr);
    // A passenger getting out is cut from the middle of the chain.
    let mut w = build(0x24);
    w.things[1].state = state::GET_OUT;
    w.update_people();
    assert_eq!((w.ped(0).next_rider, w.ped(1).vehicle), (0, 0));
    // Nobody to get out of: the state just ends.
    let mut w = flat(vec![Thing {
        state: state::GET_OUT,
        ..ped(0, (0x2080, 0x2080))
    }]);
    w.update_people();
    assert_eq!(
        (w.things[0].state, (w.things[0].x, w.things[0].y)),
        (state::IDLE, (0x2080, 0x2080))
    );
}

/// A two-vehicle train on tile row 10: a leading vehicle at tile 0x24 and a wagon coupled
/// behind it at tile 0x22, with a driver (person 0) in the lead and a passenger (person 1)
/// on the wagon or on the leading vehicle, who boarded when that vehicle stood at `boarded_at`.
fn train(driver_speed: u8, on_wagon: bool, boarded_at: (i16, i16)) -> World {
    let set = |t: &mut Thing, f: &dyn Fn(&mut Car)| {
        if let Body::Car(c) = &mut t.body {
            f(c)
        }
    };
    let mut driver = Thing {
        state: 0x24,
        flags: flag::OUT,
        ..ped(0, (0x2480, 0x0A80))
    };
    let lead = Thing {
        state: 0x09,
        facing: 0x40,
        ..car(0, 0x24, 0x40, driver.ptr)
    };
    let mut wagon = Thing {
        state: 0x09,
        facing: 0x40,
        ..car(1, 0x22, 0x40, 0)
    };
    set(&mut wagon, &|c| {
        (c.follows, c.offset) = (lead.ptr, (-0x200, 0, 0))
    });
    let own = if on_wagon { wagon } else { lead };
    let mut passenger = Thing {
        state: state::PASSENGER,
        flags: flag::OUT | flag::BUSY,
        ..ped(1, (own.x, own.y))
    };
    if let Body::Ped(p) = &mut driver.body {
        (p.vehicle, p.speed) = (lead.ptr, driver_speed);
    }
    if let Body::Ped(p) = &mut passenger.body {
        (p.vehicle, p.chose_at) = (own.ptr, boarded_at);
    }
    if on_wagon {
        set(&mut wagon, &|c| c.driver = passenger.ptr);
    }
    flat(vec![driver, passenger, lead, wagon])
}

#[test]
fn a_train_passenger_gets_out_when_the_train_has_moved_and_stopped() {
    // Boarded elsewhere, train now standing: get out, facing across the train (it faces +x).
    let mut w = train(0, true, (0x1080, 0x0A80));
    w.update_people();
    assert_eq!(
        (w.things[1].state, w.things[1].facing),
        (state::GET_OUT, 0x00)
    );
    // ...and on the next tick is out, one unit aside, off the chain.
    w.update_people();
    let (t, p) = (w.things[1], *w.ped(1));
    assert_eq!(
        ((t.x, t.y), t.flags & flag::OUT, p.vehicle),
        ((0x2281, 0x0A81), 0, 0)
    );
    assert!(matches!(w.things[3].body, Body::Car(c) if c.driver == 0));
    // A train along y is left facing +x.
    let mut w = train(0, true, (0x1080, 0x0A80));
    w.things[2].facing = 0x80;
    w.update_people();
    assert_eq!(
        (w.things[1].state, w.things[1].facing),
        (state::GET_OUT, 0x40)
    );
    // Still moving, or not moved since boarding: stay aboard, on the wagon's spot.
    for (speed, boarded_at) in [(8, (0x1080, 0x0A80)), (0, (0x2280, 0x0A80))] {
        let mut w = train(speed, true, boarded_at);
        w.update_people();
        assert_eq!(
            (w.things[1].state, w.things[1].x),
            (state::PASSENGER, 0x2280)
        );
    }
    // On the leading vehicle the original reads a register it never set.
    let mut w = train(0, false, (0x1080, 0x0A80));
    w.update_people();
    assert_eq!(w.ped(1).status, Status::Stopped(Why::Uninitialised));
}

#[test]
fn a_passenger_follows_a_leader_who_is_on_foot() {
    // The leader (person 0, here the train's driver slot reused as a walker) is on foot.
    let mut w = train(8, true, (0x2280, 0x0A80));
    let leader = w.things[0].ptr;
    w.ped_mut(0).vehicle = 0;
    w.ped_mut(1).leader = leader;
    w.update_people();
    let t = w.things[1];
    assert_eq!(
        (t.state, w.ped(1).after, t.flags & flag::BUSY),
        (state::GET_OUT, state::FOLLOW_LEADER, 0)
    );
    // With the leader aboard something, the passenger stays.
    let mut w = train(8, true, (0x2280, 0x0A80));
    w.ped_mut(1).leader = leader;
    w.update_people();
    assert_eq!(w.things[1].state, state::PASSENGER);
}
