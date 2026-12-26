//! Unit tests of following a leader; expectations worked out by hand from
//! 0x33370, 0x153A0 and the leader's part of 0x32930.
//!
//! Heading 64 is toward larger x, 0 toward larger y. Everyone is of kind 1
//! with a base speed of 32 and a first level group at 0x80.

use crate::{
    orders_tests::{gun, gun_at, man, person},
    testing::{car, flat, level, run},
    thing::{flag, Body, Status, Thing, Why},
    World,
};

/// Where the follower stands.
const X: i16 = 0x4480;
const Y: i16 = 0x4080;
const LEADER: usize = 0;
const ME: usize = 1;

fn at(record: usize, x: i16, y: i16) -> Thing {
    Thing {
        x,
        y,
        ..man(record, 1)
    }
}

/// Thing 0: the leader (record 0), 1024 behind the follower, walking to
/// (0x5080, 0x4080), level aims 0x90, 0xA0, 0xFF. Thing 1: the follower
/// (record 16) at (X, Y) facing `facing`, in state 0x1E. `more` come after.
fn band(facing: u8, more: Vec<Thing>) -> World {
    let mut things = vec![at(0, X - 0x400, Y), at(16, X, Y)];
    things.extend(more);
    let mut w = flat(things);
    let l = w.ped_mut(LEADER);
    l.target = (0x5080, 0x4080, 0);
    (l.levels[0].aim, l.levels[1].aim, l.levels[2].aim) = (0x90, 0xA0, 0xFF);
    w.things[ME].state = 0x1E;
    w.things[ME].facing = facing;
    let p = w.ped_mut(ME);
    (p.leader, p.after) = (person(0), 0x1E);
    w
}

fn follow(w: &mut World) {
    run(w, ME, World::follow);
}

#[test]
fn a_follower_walks_to_its_leaders_target() {
    let mut w = band(64, vec![]);
    (w.ped_mut(ME).in_hand, w.ped_mut(ME).speed) = (7, 0);
    follow(&mut w);
    let (t, p) = (w.things[ME], *w.ped(ME));
    // The leader's aims; with the first group now aiming at 0x90 the speed
    // is 32 * 16 / 127 = 4, and at least 12.
    assert_eq!(p.levels.map(|g| g.aim), [0x90, 0xA0, 0xFF]);
    assert_eq!((p.speed, p.target.0, p.target.1), (12, 0x5080, 0x4080));
    // The leader holds nothing that shoots: an empty hand.
    assert_eq!(p.in_hand, 0);
    // Headed for the target already: straight on.
    assert_eq!((t.state, t.facing, t.x, t.y), (0x1E, 64, X + 12, Y));

    // Turning: by the heading less the target's bearing (64). More than 16
    // off, 16 toward it. With sin 97/256 and cos 236/256 at heading 16 a
    // step of 12 is (4, 11).
    let mut w = band(0, vec![]);
    follow(&mut w);
    assert_eq!(
        (w.things[ME].facing, w.things[ME].x, w.things[ME].y),
        (16, X + 4, Y + 11)
    );
    let turned = |facing: u8| {
        let mut w = band(facing, vec![]);
        follow(&mut w);
        w.things[ME].facing
    };
    assert_eq!(turned(100), 84);
    // Within 16: from below onto the bearing — from above, the same amount
    // further away (the difference is added whatever its sign).
    assert_eq!(turned(58), 64);
    assert_eq!(turned(48), 64);
    assert_eq!(turned(70), 76);
    assert_eq!(turned(80), 96);
    assert_eq!(turned(81), 65);
}

#[test]
fn a_fellow_ahead_turns_the_follower() {
    // Another follower of the same leader near the point one step ahead
    // (the box is 64 + 192 across with the leader's third group raised):
    // the turn goes by its bearing less the heading, and beyond 16 it is 16
    // the other way.
    let turned = |dx: i16, dy: i16| {
        let mut w = band(64, vec![at(17, X + dx, Y + dy)]);
        w.ped_mut(2).leader = person(0);
        follow(&mut w);
        w.things[ME].facing
    };
    // Bearing 96 (ahead, to the side of smaller y): 32 off → 16 back.
    assert_eq!(turned(60, -60), 48);
    // Bearing 0 (beside, toward larger y): -64 off → 16 on.
    assert_eq!(turned(0, 60), 80);
    // Straight ahead: nothing.
    assert_eq!(turned(60, 0), 64);
    // Someone who is not of the following does not count: the target does.
    let mut w = band(0, vec![at(17, X, Y + 60)]);
    follow(&mut w);
    assert_eq!(w.things[ME].facing, 16);
}

#[test]
fn who_counts_as_a_fellow() {
    // Looking from the follower (record 16, leader record 0) at a box 64
    // square about (X, Y), 128 up and down.
    let found = |make: &dyn Fn(&mut World), x: i16, y: i16, z: i16| {
        let mut w = band(64, vec![at(17, x, y)]);
        w.things[2].z += z;
        make(&mut w);
        w.fellow_in_box(ME, (X, Y, 128), (64, 64, 0x80))
    };
    let same = |w: &mut World| w.ped_mut(2).leader = person(0);
    // Same leader; its own follower; (below) its leader. Nobody else.
    assert_eq!(found(&same, X + 10, Y, 0), Ok(Some(2)));
    assert_eq!(
        found(&|w| w.ped_mut(2).leader = person(16), X + 10, Y, 0),
        Ok(Some(2))
    );
    assert_eq!(
        found(&|w| w.ped_mut(2).leader = person(5), X + 10, Y, 0),
        Ok(None)
    );
    assert_eq!(found(&|_| {}, X + 10, Y, 0), Ok(None));
    // Half the box each way from both: 64 apart is in, 65 out.
    assert_eq!(found(&same, X + 64, Y, 0), Ok(Some(2)));
    assert_eq!(found(&same, X + 65, Y, 0), Ok(None));
    assert_eq!(found(&same, X, Y - 64, 0), Ok(Some(2)));
    assert_eq!(found(&same, X, Y - 65, 0), Ok(None));
    assert_eq!(found(&same, X, Y, 0x80), Ok(Some(2)));
    assert_eq!(found(&same, X, Y, 0x81), Ok(None));
    assert_eq!(found(&same, X, Y, -0x80), Ok(Some(2)));
    assert_eq!(found(&same, X, Y, -0x81), Ok(None));
    // Not someone down or out of play.
    for bit in [flag::DOWN, flag::OUT] {
        let make = |w: &mut World| {
            same(w);
            w.things[2].flags |= bit;
        };
        assert_eq!(found(&make, X + 10, Y, 0), Ok(None));
    }
    // The leader itself.
    let mut w = flat(vec![at(0, X + 10, Y), at(16, X, Y)]);
    w.ped_mut(1).leader = person(0);
    assert_eq!(w.fellow_in_box(1, (X, Y, 128), (64, 64, 0x80)), Ok(Some(0)));

    // Only four tiles are looked at, from the tile of the corner less 128.
    // A box 256 across at x = 0x44F0 begins in column 0x43, so someone 128
    // further on — inside the box, but in column 0x45 — is not found; from
    // x = 0x4500 he is.
    let wide = |x: i16| {
        let mut w = flat(vec![at(0, 0x4000, Y), at(16, x, Y), at(17, x + 0x80, Y)]);
        (w.ped_mut(1).leader, w.ped_mut(2).leader) = (person(0), person(0));
        w.fellow_in_box(1, (x, Y, 128), (256, 256, 0x80))
    };
    assert_eq!(wide(0x44F0), Ok(None));
    assert_eq!(wide(0x4500), Ok(Some(2)));
    // Nothing at all where the corner less 128 is at or above the map's top;
    // and in the last row the lists looked at lie beyond the grid.
    let w = band(64, vec![]);
    assert_eq!(
        w.fellow_in_box(ME, (X, 0xA0, 128), (64, 64, 0x80)),
        Ok(None)
    );
    assert_eq!(
        w.fellow_in_box(ME, (X, 0x7FC0, 128), (64, 64, 0x80)),
        Err(Why::OffGrid)
    );
}

#[test]
fn leaders_that_cannot_be_followed_on_foot() {
    // No leader: the state does nothing, not even a frame.
    let mut w = band(64, vec![]);
    w.ped_mut(ME).leader = 0;
    w.things[ME].frame = 5;
    follow(&mut w);
    assert_eq!(
        (w.things[ME].state, w.things[ME].frame, w.things[ME].x),
        (0x1E, 5, X)
    );
    // A leader that is down: the follower is on its own again — standing,
    // or wandering if it was a wanderer — with flag bit 3 cleared.
    for (flags, state) in [(0, 0), (flag::WANDERER, 0x1D)] {
        let mut w = band(64, vec![]);
        w.things[LEADER].flags |= flag::DOWN;
        w.things[ME].flags |= flag::BUSY | flags;
        follow(&mut w);
        assert_eq!((w.things[ME].state, w.ped(ME).leader), (state, 0));
        assert_eq!(w.things[ME].flags & flag::BUSY, 0);
    }
    // A leader whose leader is someone else: that one is followed from the
    // next tick; nothing more now.
    let mut w = band(64, vec![]);
    w.ped_mut(LEADER).leader = person(9);
    follow(&mut w);
    assert_eq!(
        (w.ped(ME).leader, w.ped(ME).target.0, w.things[ME].x),
        (person(9), 0, X)
    );
    // A pointer that is no people record.
    let mut w = band(64, vec![]);
    w.ped_mut(ME).leader = gun_at(0);
    follow(&mut w);
    assert_eq!(w.ped(ME).status, Status::Stopped(Why::Object(gun_at(0))));
}

#[test]
fn a_leader_in_a_vehicle() {
    let van = || Thing {
        y: 0x4080,
        ..car(0, 0x40, 0, person(0))
    };
    // The leader drives: go to the vehicle and get in (states 5, then 6).
    let mut w = band(64, vec![van()]);
    w.ped_mut(LEADER).vehicle = van().ptr;
    follow(&mut w);
    let p = w.ped(ME);
    assert_eq!(
        (w.things[ME].state, p.after, p.object, w.things[ME].x),
        (5, 6, van().ptr, X)
    );
    // The leader rides behind someone: the chain of +0x24 leads there too.
    let mut w = band(64, vec![at(17, 0x4080, Y), van()]);
    w.ped_mut(LEADER).vehicle = person(17);
    w.ped_mut(2).vehicle = van().ptr;
    follow(&mut w);
    assert_eq!((w.things[ME].state, w.ped(ME).object), (5, van().ptr));
    // A chain that ends at someone on foot: that one is taken for the
    // leader in the rest of the routine — its target, its aims.
    let mut w = band(64, vec![at(17, 0x4080, Y)]);
    w.ped_mut(LEADER).vehicle = person(17);
    w.ped_mut(2).target = (0x3080, 0x4080, 0);
    w.ped_mut(2).levels[1] = level(0x80, 0x85);
    follow(&mut w);
    let p = w.ped(ME);
    assert_eq!(
        (p.target.0, p.levels[1].aim, w.things[ME].state),
        (0x3080, 0x85, 0x1E)
    );
    // One that leads to anything else cannot be followed.
    let mut w = band(64, vec![gun(0, 2, 5)]);
    w.ped_mut(LEADER).vehicle = gun_at(0);
    follow(&mut w);
    assert_eq!(w.ped(ME).status, Status::Stopped(Why::Object(gun_at(0))));
}

#[test]
fn a_follower_and_weapons() {
    // A weapon lying on the follower's tile, `ammo` in it, `owner` its +0x1E.
    let lying = |ammo: i16, owner: u16, dz: i16| {
        let g = Thing {
            x: X + 0x30,
            y: Y - 0x30,
            z: 128 + dz,
            flags: flag::LINKED,
            ..gun(0, 2, ammo)
        };
        let mut w = band(64, vec![g]);
        if let Body::Weapon(g) = &mut w.things[2].body {
            g.owner = owner;
        }
        follow(&mut w);
        (
            w.things[ME].state,
            w.ped(ME).after,
            w.ped(ME).object,
            w.things[ME].x,
        )
    };
    // Empty-handed, a loaded one nobody owns at this height is gone for —
    // and the step of this tick is taken all the same.
    assert_eq!(lying(5, 0, 0), (5, 9, gun_at(0), X + 12));
    assert_eq!(lying(0, 0, 0), (0x1E, 0x1E, 0, X + 12));
    assert_eq!(lying(5, person(3), 0), (0x1E, 0x1E, 0, X + 12));
    assert_eq!(lying(5, 0, 1), (0x1E, 0x1E, 0, X + 12));

    // Carrying: `ammo` in the follower's one weapon; the leader holds a
    // type-2 weapon of its own if `armed`.
    let carrying = |ammo: i16, armed: bool| {
        let mine = Thing {
            x: X,
            y: Y,
            ..gun(0, 2, ammo)
        };
        let mut w = band(64, vec![mine, gun(1, 2, 5)]);
        if let Body::Weapon(g) = &mut w.things[2].body {
            (g.owner, g.holder) = (person(16), person(16));
        }
        w.ped_mut(ME).weapon = gun_at(0);
        if armed {
            (w.ped_mut(LEADER).weapon, w.ped_mut(LEADER).in_hand) = (gun_at(1), gun_at(1));
        }
        follow(&mut w);
        let out = w.things[2].flags & flag::OUT != 0;
        (w.ped(ME).weapon, w.ped(ME).in_hand, out)
    };
    // In hand when the leader holds one that shoots, and only then.
    assert_eq!(carrying(5, true), (gun_at(0), gun_at(0), true));
    assert_eq!(carrying(5, false), (gun_at(0), 0, true));
    // A spent first weapon is let go of.
    assert_eq!(carrying(-1, true), (0, 0, false));
}

#[test]
fn along_a_wall_with_a_leader() {
    // State 0x0E with a leader, 0x1E to come after it.
    let walled = |make: &dyn Fn(&mut World)| {
        let mut w = band(64, vec![]);
        w.things[ME].state = 0x0E;
        let p = w.ped_mut(ME);
        (p.target, p.in_hand) = ((0x5080, 0x4080, 0), 7);
        make(&mut w);
        run(&mut w, ME, |w, i| w.follow_wall(i, 0xC0));
        w
    };
    // The leader's aims and hand are taken here too.
    let w = walled(&|_| {});
    let p = w.ped(ME);
    assert_eq!(
        (p.levels.map(|g| g.aim), p.in_hand, p.leader),
        ([0x90, 0xA0, 0xFF], 0, person(0))
    );
    // The leader down: no leader, and state 0x1E — which, without a leader,
    // never does anything again.
    let w = walled(&|w| w.things[LEADER].flags |= flag::DOWN);
    assert_eq!(
        (w.things[ME].state, w.ped(ME).leader, w.things[ME].x),
        (0x1E, 0, X)
    );
    // The leader bound for another tile than the one this walk was for: the
    // wall is left (back to following).
    let mut w = walled(&|w| w.ped_mut(LEADER).target = (0x5180, 0x4080, 0));
    assert_eq!(w.things[ME].state, 0x1E);
    follow(&mut w);
    assert_eq!(w.ped(ME).target.0, 0x5180);
}
