//! Unit tests of the bullet, the beam and the tongue of flame (effect states
//! 0x1D.., 0x26.., 0x20..), of 0x13870 and of 0x12150. Worked out by hand.
//!
//! In the test world the ground (layer 0) is floor, which is solid, and things
//! stand on it at z = 128, in layer 1, which is air. Heading 0x40 is +x: a
//! step of 128 moves x by 128 and nothing else.

use crate::{
    orders_tests::man,
    rng::Rng,
    testing::{car, flat, ped, thing, FLOOR},
    thing::{flag, kind, Body, Effect, Prop, Status, Thing, Weapon},
    World,
};
use syn_formats::game::Table;

const P: (i16, i16) = (0x2080, 0x2080);

/// The world with a shot of `state` at P heading +x with range `count`, made
/// by the LAST person in `things` (put far away unless the test says otherwise).
fn shoot(mut things: Vec<Thing>, state: u8, pitch: u8, count: i16) -> World {
    things.sort_by_key(|t| t.ped().is_none());
    let maker = things
        .iter()
        .rfind(|t| t.ped().is_some())
        .map_or(0, |t| t.ptr);
    let mut w = flat(things);
    let e = w.make_effect((P.0, P.1, 128)).unwrap();
    (w.things[e].state, w.things[e].facing, w.things[e].aim) = (state, 0x40, pitch);
    if let Body::Effect(x) = &mut w.things[e].body {
        (x.owner, x.count) = (maker, count);
    }
    w
}

fn shot(w: &World) -> (Thing, Effect) {
    let t = w.things[w.effects.start];
    match t.body {
        Body::Effect(x) => (t, x),
        _ => unreachable!(),
    }
}

fn far(index: usize) -> Thing {
    ped(index, (0x6080, 0x4080))
}

fn with(mut t: Thing, f: impl Fn(&mut crate::thing::Ped)) -> Thing {
    if let Body::Ped(p) = &mut t.body {
        f(p)
    }
    t
}

#[test]
fn solid_points() {
    let w = World::synthetic(|x, _| if x == 5 { 12 } else { FLOOR }, vec![]);
    let s = |x, z| w.surface.solid(x, 0x2080, z);
    // Floor is solid in its own layer (z / 128 = 0), not above it.
    assert_eq!(
        (s(0x2080, 0), s(0x2080, 127), s(0x2080, 128)),
        (true, true, false)
    );
    // Type 12 is not; but the points 16 further on are looked at too.
    assert_eq!(
        (s(0x0500, 0), s(0x05EF, 0), s(0x05F0, 0)),
        (false, false, true)
    );
    assert!(!s(0x2080, 0x600));
}

#[test]
fn a_bullet_flies_its_range_and_leaves_a_mark() {
    let mut w = shoot(vec![far(0)], 0x1D, 0, 5);
    w.update_effects();
    // Five steps of 128. Rng(0) then draws 31 and 30 of 64: y + 32 - 31, x + 32 - 30.
    let (t, _) = shot(&w);
    assert_eq!((t.state, t.anim, t.flags), (0x1F, 0x17E, flag::LINKED));
    assert_eq!((t.x, t.y, t.z), (P.0 + 640 + 2, P.1 + 1, 128));
    assert_eq!(w.grid_mismatches(), 0);
    // The mark plays out (one frame in the test world) and the record is freed.
    w.update_effects();
    assert!(shot(&w).0.freed);
    // Aimed straight down (pitch 0xC0) the first step is into the floor: it
    // ends where it started.
    let mut w = shoot(vec![far(0)], 0x1D, 0xC0, 5);
    w.update_effects();
    assert_eq!(
        (shot(&w).0.x, shot(&w).0.y, shot(&w).0.z),
        (P.0 + 2, P.1 + 1, 128)
    );
    // No range: no flight, but still a mark.
    let mut w = shoot(vec![far(0)], 0x1D, 0, 0);
    w.update_effects();
    assert_eq!((shot(&w).0.x, shot(&w).0.state), (P.0 + 2, 0x1F));
}

#[test]
fn a_bullet_stops_at_the_first_person_it_hits() {
    // The victim is 0x180 along: in the 128-wide box of the third step only.
    let victim = ped(0, (P.0 + 0x180, P.1));
    let behind = ped(1, (P.0 + 0x200, P.1));
    let mut w = shoot(vec![victim, behind, far(2)], 0x1D, 0, 5);
    let maker = w.things[2].ptr;
    w.update_effects();
    let (v, b) = (*w.ped(0), *w.ped(1));
    assert_eq!(
        (v.health, v.event, v.attacker, v.saved_facing),
        (7, 0x40, maker, 0x40)
    );
    assert_eq!((b.health, b.event, b.attacker), (8, 0, 0));
    assert_eq!((shot(&w).0.x, shot(&w).0.y), (P.0 + 0x180 + 2, P.1 + 1));
}

#[test]
fn armour_lets_bullets_through() {
    // Chest level 1 (+0x3C bits 5-6): hit one time in two. Rng(0) draws 1: missed —
    // but the maker is already down as the attacker — and the bullet flies on to
    // the end of its range. The mark's draws are then 30 and 61.
    let armoured = || with(ped(0, (P.0 + 0x180, P.1)), |p| p.mods = 1 << 5);
    let mut w = shoot(vec![armoured(), far(1)], 0x1D, 0, 5);
    let maker = w.things[1].ptr;
    w.update_effects();
    assert_eq!(
        (w.ped(0).health, w.ped(0).event, w.ped(0).attacker),
        (8, 0, maker)
    );
    assert_eq!((shot(&w).0.x, shot(&w).0.y), (P.0 + 640 + 32 - 61, P.1 + 2));
    // Rng(1) draws 0: hit.
    let mut w = shoot(vec![armoured(), far(1)], 0x1D, 0, 5);
    w.rng = Rng(1);
    w.update_effects();
    assert_eq!((w.ped(0).health, w.ped(0).event), (7, 0x40));
    assert_eq!(shot(&w).0.x, P.0 + 0x180 + 2);
}

#[test]
fn who_a_bullet_spares() {
    // Test pointers: people 0 and 1 are in one group of eight records, 2..=4 in the next.
    let at = |i| (P.0 + 0x180, P.1 + i as i16);
    // The maker (person 1) stands in the line of fire with a fellow agent (0),
    // and so does someone led by that agent (2).
    let fellow = with(ped(0, at(0)), |p| p.kind = kind::AGENT);
    let maker = with(ped(1, at(1)), |p| p.kind = kind::AGENT);
    let led = with(ped(2, at(2)), |p| p.leader = fellow.ptr);
    let mut w = shoot(vec![fellow, led, maker], 0x1D, 0, 5);
    assert_eq!(shot(&w).1.owner, maker.ptr);
    w.update_effects();
    assert!((0..3).all(|i| (w.ped(i).event, w.ped(i).attacker, w.ped(i).health) == (0, 0, 8)));
    assert_eq!(shot(&w).0.x, P.0 + 640 + 2);
    // People of kinds 4 and 8 spare each other; kind 1 is fair game.
    let guard = with(ped(0, at(0)), |p| p.kind = 4);
    let police = with(far(3), |p| p.kind = 8);
    let mut w = shoot(vec![guard, police], 0x1D, 0, 5);
    w.update_effects();
    assert_eq!(w.ped(0).event, 0);
    let mut w = shoot(vec![ped(0, at(0)), police], 0x1D, 0, 5);
    w.update_effects();
    assert_eq!(w.ped(0).event, 0x40);
    // Someone who is down, or out of play, is not there for a bullet.
    for bit in [flag::DOWN, flag::OUT] {
        let mut lying = ped(0, at(0));
        lying.flags |= bit;
        let mut w = shoot(vec![lying, far(3)], 0x1D, 0, 5);
        w.update_effects();
        assert_eq!((w.ped(0).event, shot(&w).0.x), (0, P.0 + 640 + 2));
    }
}

#[test]
fn a_charged_type_11_weapon_in_hand_stops_bullets() {
    let shield = |ammo| Thing {
        state: 0x11,
        flags: flag::OUT,
        ..thing(
            Table::Weapons,
            0,
            (P.0 + 0x180, P.1),
            Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo,
                holder: 0,
                beat: 0,
                status: Status::Ok,
                next: 0,
            }),
        )
    };
    for (ammo, harmed) in [(0, false), (-1, true)] {
        let s = shield(ammo);
        let holder = with(ped(0, (P.0 + 0x180, P.1)), |p| p.in_hand = s.ptr);
        let mut w = shoot(vec![holder, far(1), s], 0x1D, 0, 5);
        w.update_effects();
        // Either way the bullet ends there.
        assert_eq!(shot(&w).0.x, P.0 + 0x180 + 2);
        let p = w.ped(0);
        assert_eq!(
            (p.event != 0, p.attacker != 0, p.health == 7),
            (harmed, harmed, harmed)
        );
    }
}

#[test]
fn bullets_and_vehicles() {
    // `car` puts vehicles on tile row 10; move one into the line of fire.
    let parked = |driver| Thing {
        x: P.0 + 0x200,
        y: P.1,
        ..car(0, 0, 0, driver)
    };
    let mut w = shoot(vec![far(0), parked(0x7777)], 0x1D, 0, 8);
    let maker = w.things[0].ptr;
    w.update_effects();
    // Half-width 128: first touched by the step at +0x180 (box to +0x1C0, car from +0x180).
    assert!(
        matches!(w.things[1].body, Body::Car(c) if (c.event, c.health, c.attacker) == (0x40, 99, maker))
    );
    assert_eq!(shot(&w).0.x, P.0 + 0x180 + 2);
    // The maker's own vehicle is passed through.
    let mut w = shoot(vec![far(0), parked(maker)], 0x1D, 0, 8);
    w.update_effects();
    assert!(matches!(w.things[1].body, Body::Car(c) if (c.event, c.health) == (0, 100)));
    assert_eq!(shot(&w).0.x, P.0 + 0x400 + 2);
}

#[test]
fn bullets_and_statics() {
    let prop = |kind: u8| Thing {
        state: kind,
        ..thing(
            Table::Statics,
            0,
            (P.0 + 0x180, P.1),
            Body::Static(Prop {
                event: 0,
                base_anim: 0,
                health: 5,
                attacker: 0,
            }),
        )
    };
    // (kind, event taken, health after, attacker recorded, bullet stopped)
    let cases = [
        (0x01, true, 4, false, true),
        // Not stopped, so worn by each of the three steps whose box touches it
        // (+0x100, +0x180, +0x200).
        (0x12, true, 2, false, false),
        (0x19, false, 5, false, true),
        (0x27, true, 5, true, true),
        (0x02, false, 5, false, false),
    ];
    for (kind, event, health, blamed, stopped) in cases {
        let mut w = shoot(vec![far(0), prop(kind)], 0x1D, 0, 5);
        w.update_effects();
        let Body::Static(s) = w.things[1].body else {
            unreachable!()
        };
        assert_eq!(
            (s.event == 0x40, s.health, s.attacker != 0),
            (event, health, blamed),
            "kind {kind:#x}"
        );
        // Edges count as touching: a static 0x40 (or 0x80) wide at +0x180 is first
        // reached by the second step's box, which ends at +0x140.
        let end = if stopped { 0x100 } else { 640 };
        assert_eq!(shot(&w).0.x, P.0 + end + 2, "kind {kind:#x}");
    }
}

#[test]
fn a_beam_goes_through_people() {
    let line = |i: usize| ped(i, (P.0 + 0x100 * (i as i16 + 1), P.1));
    let mut w = shoot(vec![line(0), line(1), far(2)], 0x26, 0, 4);
    let maker = w.things[2].ptr;
    w.update_effects();
    assert_eq!([w.ped(0).event, w.ped(1).event], [0x10, 0x10]);
    assert_eq!([w.ped(0).attacker, w.ped(1).attacker], [maker, maker]);
    // Health is not touched here: the event does that in the person's own update.
    assert_eq!(w.ped(0).health, 8);
    let (t, _) = shot(&w);
    assert_eq!(
        (t.state, t.anim, t.x, t.y, t.flags),
        (0x28, 0x185, P.0 + 0x200, P.1, flag::LINKED)
    );
    w.update_effects();
    assert!(shot(&w).0.freed);
    // Into the ground it stops at the first step — inside the floor, unlike the bullet.
    let mut w = shoot(vec![far(0)], 0x26, 0xC0, 4);
    w.update_effects();
    assert_eq!((shot(&w).0.x, shot(&w).0.z), (P.0 + 0x80, 0));
}

#[test]
fn a_tongue_of_flame() {
    // Count 2. Rng(0) draws 1 (of 11), 0 (of 3), 6, 1, 0: moves of 39, 44, 38, a
    // frame after the first only; each move also takes the wind (6, 14). The third
    // move finds the count at 0: state 0x22.
    let victim = ped(0, (P.0 + 39 + 6 + 0x30, P.1 + 14));
    let mut w = shoot(vec![victim, far(1)], 0x21, 0, 2);
    let maker = w.things[1].ptr;
    w.update_effects();
    let (t, x) = shot(&w);
    assert_eq!((t.state, x.count), (0x22, -1));
    assert_eq!((t.x, t.y, t.z), (P.0 + 39 + 44 + 38 + 18, P.1 + 42, 128));
    // Burnt (event bit 3) by the 64-wide box of the first move: 0x30 away, reach 0x20 + 0x20.
    assert_eq!((w.ped(0).event, w.ped(0).attacker), (0x08, maker));
    assert_eq!(w.grid_mismatches(), 0);
    w.update_effects();
    assert!(shot(&w).0.freed);
}

#[test]
fn the_first_person_stands_in_for_the_maker_of_a_shot_nobody_made() {
    // Pointer 0 is two bytes before the first person: the kind (+0x1C) read there is that
    // one's heading (+0x1A), the leader (+0x20) how near it had come at a wall (+0x1E).
    let hit = |kind: u16, facing: u8, near: u16| {
        let first = Thing {
            facing,
            ..with(man(0, 1), |p| p.dist_mark = near)
        };
        let victim = Thing {
            x: P.0 + 0x180,
            y: P.1,
            ..man(20, kind)
        };
        let mut w = shoot(vec![first, victim], 0x1D, 0, 5);
        let e = w.effects.start;
        w.effect_mut(e).owner = 0;
        w.update_effects();
        assert_eq!(w.stray_makers(), 0);
        w.ped(1).event == 0x40
    };
    // A guard is spared when bit 2 or 3 is in the heading; anybody else never for that.
    assert_eq!(
        [0x40, 0x44, 0x48].map(|f| hit(4, f, 0)),
        [true, false, false]
    );
    assert!(hit(1, 0x44, 0));
    // With anything there for the leader, whoever has none is spared: 0 for both makes
    // them of one group ((0 - 2) / 0x2E0, unsigned: 0x13ACC).
    assert!(!hit(1, 0x40, 100));
}
