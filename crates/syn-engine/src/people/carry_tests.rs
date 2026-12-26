//! Unit tests of picking up, putting down and taking in hand; expectations
//! worked out by hand from 0x32720, 0x3A130, 0x32840 and 0x32870.

use crate::{
    orders_tests::{gun, gun_at, man, person},
    testing::flat,
    thing::{flag, Body, Status, Thing, Weapon, Why},
    world::FrameLink,
    World,
};

/// An agent (thing 0, record 0) at (0x4080, 0x4080, 128) and weapon records
/// 0.. after it: `guns[k]` = (type, ammunition, carried). Those carried are
/// chained on the agent in order, held and out of play; the others lie on
/// the agent's spot. The agent's animation has three frames: 0 → 1 → 2, the
/// last one flagged.
fn carrier(guns: &[(u8, i16, bool)]) -> World {
    let mut things = vec![man(0, 2)];
    let mut before = person(0);
    for (k, &(kind, ammo, carried)) in guns.iter().enumerate() {
        let mut g = Thing {
            x: 0x4080,
            y: 0x4080,
            z: 128,
            flags: flag::LINKED,
            ..gun(k, kind, ammo)
        };
        if carried {
            g.flags |= flag::OUT;
            if let Body::Weapon(w) = &mut g.body {
                (w.owner, w.holder) = (before, person(0));
            }
            match before == person(0) {
                true => {
                    if let Body::Ped(p) = &mut things[0].body {
                        p.weapon = gun_at(k);
                    }
                }
                false => {
                    let b = things.iter_mut().find(|t| t.ptr == before).unwrap();
                    if let Body::Weapon(w) = &mut b.body {
                        w.next = gun_at(k);
                    }
                }
            }
            before = gun_at(k);
        }
        things.push(g);
    }
    let mut w = flat(things);
    let link = |next, last| FrameLink { next, last };
    w.frames = vec![link(1, false), link(2, false), link(2, true)];
    w
}

fn weapon(w: &World, k: usize) -> Weapon {
    match w.thing_at(gun_at(k)).unwrap().body {
        Body::Weapon(g) => g,
        _ => unreachable!(),
    }
}

/// Owner, next and holder of weapon record k, and whether it is out of play.
fn links(w: &World, k: usize) -> (u16, u16, u16, bool) {
    let g = weapon(w, k);
    let out = w.thing_at(gun_at(k)).unwrap().flags & flag::OUT != 0;
    (g.owner, g.next, g.holder, out)
}

fn picking(guns: &[(u8, i16, bool)], which: usize) -> World {
    let mut w = carrier(guns);
    w.things[0].state = 9;
    let p = w.ped_mut(0);
    (p.object, p.after, p.speed) = (gun_at(which), 9, 7);
    w
}

#[test]
fn picking_a_weapon_up() {
    // A type-2 weapon with 20 rounds (a full load is 12) on the agent's spot.
    let mut w = picking(&[(2, 20, false)], 0);
    // Nothing until the animation has ended.
    w.pick_up(0);
    assert_eq!(
        (w.things[0].state, w.ped(0).weapon, w.ped(0).speed),
        (9, 0, 0)
    );
    assert_eq!(links(&w, 0), (0, 0, 0, false));
    // Then it is the agent's first weapon, held and out of play, cut down to
    // a full load; the agent faces 0x20 and the state is over.
    w.pick_up(0);
    assert_eq!((w.things[0].state, w.things[0].facing), (0, 0x20));
    assert_eq!((w.ped(0).weapon, w.ped(0).after), (gun_at(0), 0));
    assert_eq!(links(&w, 0), (person(0), 0, person(0), true));
    assert_eq!(weapon(&w, 0).ammo, 12);
    // Less than a full load is left as it is, and so is a spent one.
    for ammo in [5, 12, -3] {
        let mut w = picking(&[(2, ammo, false)], 0);
        w.things[0].frame = 1;
        w.pick_up(0);
        assert_eq!((w.ped(0).weapon, weapon(&w, 0).ammo), (gun_at(0), ammo));
    }
    // With weapons carried it goes on the end of the chain.
    let mut w = picking(&[(2, 5, false), (4, 5, true), (5, 5, true)], 0);
    w.things[0].frame = 1;
    w.pick_up(0);
    assert_eq!(w.ped(0).weapon, gun_at(1));
    assert_eq!(links(&w, 1), (person(0), gun_at(2), person(0), true));
    assert_eq!(links(&w, 2), (gun_at(1), gun_at(0), person(0), true));
    assert_eq!(links(&w, 0), (gun_at(2), 0, person(0), true));
}

#[test]
fn picking_up_needs_the_very_spot() {
    // One off in x or y, or more than 128 above or below: go there (state 5)
    // and come back to this state.
    let tried = |dx: i16, dy: i16, dz: i16| {
        let mut w = picking(&[(2, 5, false)], 0);
        w.things[0].frame = 1;
        let t = &mut w.things[0];
        (t.x, t.y, t.z) = (t.x + dx, t.y + dy, t.z + dz);
        w.pick_up(0);
        (w.things[0].state, w.ped(0).after, w.ped(0).weapon)
    };
    assert_eq!(tried(1, 0, 0), (5, 9, 0));
    assert_eq!(tried(0, -1, 0), (5, 9, 0));
    assert_eq!(tried(0, 0, 0x81), (5, 9, 0));
    assert_eq!(tried(0, 0, -0x81), (5, 9, 0));
    assert_eq!(tried(0, 0, 0x80), (0, 0, gun_at(0)));
    // A weapon someone holds: the state is over, nothing taken.
    let mut w = picking(&[(2, 5, false)], 0);
    w.things[1].flags |= flag::OUT;
    w.pick_up(0);
    assert_eq!(
        (w.things[0].state, w.ped(0).weapon, w.things[0].frame),
        (0, 0, 0)
    );
}

/// An order given during the state puts anything in +0x2C (0x25A10 writes
/// the object whether or not the person takes orders).
#[test]
fn picking_up_what_is_no_weapon() {
    // A person on the very spot (here the agent itself): the place, the
    // height and the flag are read as from a weapon, the animation plays —
    // and only when it has ended does the original take the record for a
    // weapon's, which cannot be followed.
    let mut w = picking(&[(2, 5, false)], 0);
    w.ped_mut(0).object = person(0);
    w.pick_up(0);
    assert_eq!((w.things[0].state, w.ped(0).status), (9, Status::Ok));
    w.pick_up(0);
    assert_eq!(w.ped(0).status, Status::Stopped(Why::Object(person(0))));
    // A vehicle 100 away. State 9: not on its spot — go there, come back.
    // State 5 (0x321C0): within 128 of a vehicle it is over, without a
    // step. So the two states take turns for good and the agent stands.
    let mut things = picking(&[(2, 5, false)], 0).things;
    let mut car = crate::testing::car(0, 0, 0, 0);
    (car.x, car.y, car.z) = (0x4080 + 100, 0x4080, 128);
    car.flags = flag::LINKED;
    let at = car.ptr;
    things.push(car);
    let mut w = crate::testing::flat(things);
    w.things[0].state = 9;
    let p = w.ped_mut(0);
    (p.object, p.after) = (at, 9);
    for _ in 0..3 {
        crate::testing::run(&mut w, 0, World::pick_up);
        assert_eq!((w.things[0].state, w.ped(0).after), (5, 9));
        crate::testing::run(&mut w, 0, World::go_to_object);
        assert_eq!((w.things[0].state, w.ped(0).after), (9, 9));
        assert_eq!((w.things[0].x, w.ped(0).status), (0x4080, Status::Ok));
    }
}

#[test]
fn letting_go_of_the_weapon_in_hand() {
    let three = [(2, 5, true), (4, 5, true), (5, 5, true)];
    let gone = (0, 0, 0, false);
    let let_go = |k: usize| {
        let mut w = carrier(&three);
        (w.ped_mut(0).in_hand, w.ped_mut(0).firing) = (gun_at(k), 2);
        w.let_go(0);
        assert_eq!((w.ped(0).in_hand, w.ped(0).firing), (0, 0));
        w
    };
    // The first: the chain begins at the second.
    let w = let_go(0);
    assert_eq!(w.ped(0).weapon, gun_at(1));
    assert_eq!(links(&w, 0), gone);
    assert_eq!(links(&w, 1), (person(0), gun_at(2), person(0), true));
    // The middle one: its neighbours are joined.
    let w = let_go(1);
    assert_eq!(w.ped(0).weapon, gun_at(0));
    assert_eq!(links(&w, 0), (person(0), gun_at(2), person(0), true));
    assert_eq!(links(&w, 1), gone);
    assert_eq!(links(&w, 2), (gun_at(0), 0, person(0), true));
    // The last.
    let w = let_go(2);
    assert_eq!(links(&w, 1), (gun_at(0), 0, person(0), true));
    assert_eq!(links(&w, 2), gone);
    // The only one.
    let mut w = carrier(&[(2, 5, true)]);
    w.ped_mut(0).in_hand = gun_at(0);
    w.let_go(0);
    assert_eq!((w.ped(0).weapon, links(&w, 0)), (0, gone));
    // An empty hand: only the firing count goes.
    let mut w = carrier(&three);
    w.ped_mut(0).firing = 2;
    w.let_go(0);
    assert_eq!((w.ped(0).firing, w.ped(0).weapon), (0, gun_at(0)));
    assert_eq!(links(&w, 0), (person(0), gun_at(1), person(0), true));
}

#[test]
fn letting_go_of_a_weapon_one_does_not_carry() {
    // A weapon nobody carries in the hand: its "link before" is pointer 0,
    // and the next-weapon word (0 here) is written at +0x1C from there —
    // the heading and pitch of the first people record (the agent's own).
    let mut w = carrier(&[(2, 5, false)]);
    (w.things[0].facing, w.things[0].aim) = (77, 5);
    w.ped_mut(0).in_hand = gun_at(0);
    w.let_go(0);
    assert_eq!(
        (w.things[0].facing, w.things[0].aim, w.ped(0).in_hand),
        (0, 0, 0)
    );
    assert_eq!(
        (w.ped(0).status, links(&w, 0)),
        (Status::Ok, (0, 0, 0, false))
    );
    // Someone else's first weapon: the word lands on that person's kind
    // (+0x1C), and that person goes on pointing at the weapon.
    let mut things = vec![man(0, 2), man(1, 0x0402)];
    let mut g = gun(0, 2, 5);
    if let Body::Weapon(g) = &mut g.body {
        (g.owner, g.holder) = (person(1), person(1));
    }
    things.push(g);
    let mut w = flat(things);
    w.ped_mut(1).weapon = gun_at(0);
    w.ped_mut(0).in_hand = gun_at(0);
    w.let_go(0);
    assert_eq!((w.ped(1).kind, w.ped(1).weapon), (0, gun_at(0)));
    assert_eq!((w.ped(0).in_hand, links(&w, 0)), (0, (0, 0, 0, false)));
}

#[test]
fn a_spent_weapon_of_any_type_is_picked_up() {
    // The full load is looked up by type only for a weapon that is not
    // spent: a type past the table's twenty stops the person otherwise.
    for (ammo, taken) in [(-1, true), (3, false)] {
        let mut w = picking(&[(0x20, ammo, false)], 0);
        w.things[0].frame = 1;
        w.pick_up(0);
        assert_eq!(w.ped(0).weapon == gun_at(0), taken, "{ammo}");
        assert_eq!(w.ped(0).status == Status::Ok, taken, "{ammo}");
    }
}

#[test]
fn putting_down_and_taking_in_hand() {
    // State 0x0A lets go at once and lasts until the animation ends.
    let mut w = carrier(&[(2, 5, true)]);
    w.things[0].state = 0x0A;
    let p = w.ped_mut(0);
    (p.in_hand, p.object, p.after, p.speed) = (gun_at(0), gun_at(0), 0x0A, 7);
    w.put_down(0);
    assert_eq!(
        (w.things[0].state, w.ped(0).weapon, w.ped(0).in_hand),
        (0x0A, 0, 0)
    );
    assert_eq!((links(&w, 0), w.ped(0).speed), ((0, 0, 0, false), 0));
    w.put_down(0);
    assert_eq!((w.things[0].state, w.things[0].facing), (0, 0x20));
    // State 0x0B: +0x2C into the hand, and over.
    let mut w = carrier(&[(2, 5, true)]);
    w.things[0].state = 0x0B;
    w.ped_mut(0).object = gun_at(0);
    w.hand_object(0);
    assert_eq!((w.things[0].state, w.ped(0).in_hand), (0, gun_at(0)));
}

/// The other way round: getting into (state 6, 0x32300) what is no vehicle.
#[test]
fn getting_into_what_is_no_vehicle() {
    // A weapon lying 300 away: too far, as from a vehicle — walk there.
    let mut w = picking(&[(2, 5, false)], 0);
    w.things[1].x += 300;
    w.things[0].state = 6;
    w.ped_mut(0).after = 6;
    crate::testing::run(&mut w, 0, World::get_in);
    assert_eq!((w.things[0].state, w.ped(0).after), (5, 6));
    assert_eq!(w.ped(0).status, Status::Ok);
    // Within 128 the original takes the weapon's +0x1C for a driver.
    w.things[1].x -= 200;
    w.things[0].state = 6;
    crate::testing::run(&mut w, 0, World::get_in);
    assert_eq!(w.ped(0).status, Status::Stopped(Why::Object(gun_at(0))));
}
