//! Unit tests of the weapons loop; expectations are worked out by hand from 0x3A970.

use crate::{
    testing::{flat, ped, thing},
    thing::{flag, Body, Status, Thing, Weapon},
    World,
};
use syn_formats::game::Table;

/// Thing 0 is a person at tile (0x30, 0x30); thing 1 a weapon of type `kind` at (0x20, 0x20).
fn pair(kind: u8, held: bool, in_hand: bool, firing: u8, ammo: i16) -> World {
    let mut man = Thing {
        facing: 0x40,
        aim: 3,
        ..ped(0, (0x3080, 0x3040))
    };
    let mut gun = Thing {
        state: kind,
        // A real weapon pointer: the animation choice tells weapons by it.
        ptr: Table::Weapons.layout().0 as u16,
        ..thing(
            Table::Weapons,
            0,
            (0x2080, 0x2080),
            Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo,
                holder: if held { man.ptr } else { 0 },
                beat: 0,
                status: Status::Ok,
                next: 0,
            }),
        )
    };
    if held {
        gun.flags = flag::OUT;
    }
    if let Body::Ped(p) = &mut man.body {
        p.in_hand = if in_hand { gun.ptr } else { 0 };
        p.firing = firing;
    }
    flat(vec![man, gun])
}

fn gun(w: &World) -> (Thing, Weapon) {
    match w.things[1].body {
        Body::Weapon(x) => (w.things[1], x),
        _ => unreachable!(),
    }
}

#[test]
fn a_weapon_on_the_ground_shows_its_types_animation() {
    let want = [
        (1, 0x16F),
        (2, 0x170),
        (9, 0x177),
        (0x0A, 0x178),
        (0x0B, 0x179),
        (0x0D, 0x17B),
        (0x0E, 0x2EA),
        (0x0F, 0x2EA),
        (0x10, 0x17C),
        (0x11, 0x17D),
        (0x13, 0x17D),
    ];
    for (kind, anim) in want {
        let mut w = pair(kind, false, false, 0, 5);
        w.update_weapons();
        let (t, x) = gun(&w);
        assert_eq!(
            (t.anim, t.x, t.y, x.status),
            (anim, 0x2080, 0x2080, Status::Ok),
            "type {kind}"
        );
    }
    // Type 0 and types past 0x13 are left alone.
    for kind in [0, 0x14, 0x40] {
        let mut w = pair(kind, false, false, 0, 5);
        w.update_weapons();
        assert_eq!(gun(&w).0.anim, 0);
    }
}

#[test]
fn a_held_weapon_goes_with_its_holder() {
    // In a pocket (not the one in hand): moved, turned, and still animated as lying.
    let mut w = pair(2, true, false, 0, 5);
    w.update_weapons();
    let (t, x) = gun(&w);
    assert_eq!(
        (t.x, t.y, t.z, t.facing, t.aim),
        (0x3080, 0x3040, 128, 0x40, 3)
    );
    assert_eq!((t.anim, x.ammo), (0x170, 5));
    assert_eq!(w.grid_mismatches(), 0);
    // In hand and not firing: no animation is chosen, nothing is spent.
    let mut w = pair(2, true, true, 0, 5);
    w.update_weapons();
    let (t, x) = gun(&w);
    assert_eq!((t.x, t.anim, x.ammo, x.status), (0x3080, 0, 5, Status::Ok));
    // In hand but spent (ammo below zero) counts as not in hand.
    let mut w = pair(2, true, true, 9, -1);
    w.update_weapons();
    assert_eq!((gun(&w).0.anim, gun(&w).1.status), (0x170, Status::Ok));
}

#[test]
fn types_3_and_1_make_their_effects() {
    // Type 3 fires a rocket (effect state 0x2C) from 128 above the weapon,
    // along its heading and pitch, good for 5120 >> 7 = 40 steps, the holder
    // for maker; a round is spent. No random number is drawn.
    {
        let mut w = pair(3, true, true, 4, 5);
        w.update_weapons();
        let (t, x) = gun(&w);
        assert_eq!((t.x, x.ammo, x.status), (0x3080, 4, Status::Ok));
        let made = w.things[w.effects.start];
        let Body::Effect(e) = made.body else {
            unreachable!()
        };
        assert_eq!(
            (made.state, made.x, made.y, made.z, made.facing, made.aim),
            (0x2C, 0x3080, 0x3040, 128 + 0x80, 0x40, 3)
        );
        assert_eq!((e.owner, e.count, w.rng.0), (w.things[0].ptr, 40, 0));
        // In hand and not firing: nothing is made or spent.
        let mut w = pair(3, true, true, 0, 5);
        w.update_weapons();
        assert_eq!(gun(&w).1.ammo, 5);
        assert!(w.things[w.effects.start].freed);
    }
    // Type 1 makes its effect (state 0x32) every tick it is in hand and the
    // holder is not firing: where the weapon is, the holder for maker.
    let mut w = pair(1, true, true, 0, 5);
    w.update_weapons();
    assert_eq!(gun(&w).1.status, Status::Ok);
    let made = w.things[w.effects.start];
    let Body::Effect(e) = made.body else {
        unreachable!()
    };
    assert_eq!(
        (made.state, made.x, made.y, made.freed),
        (0x32, 0x3080, 0x3040, false)
    );
    assert_eq!((e.owner, e.count, gun(&w).1.ammo), (w.things[0].ptr, 0, 5));
    let mut w = pair(1, true, true, 4, 5);
    w.update_weapons();
    assert_eq!(gun(&w).1.status, Status::Ok);
    assert!(w.things[w.effects.start].freed);
}

#[test]
fn type_0b_tops_up_its_holders_health() {
    let health = |w: &World| w.ped(0).health;
    // Health 8 (the fixture's) is below 16: set to 16 for one charge.
    let mut w = pair(0x0B, true, true, 0, 3);
    w.update_weapons();
    assert_eq!((health(&w), gun(&w).1.ammo), (0x10, 2));
    // Now 16: nothing more is spent.
    w.update_weapons();
    assert_eq!((health(&w), gun(&w).1.ammo), (0x10, 2));
    // Not when the holder is down, nor while +0x46 runs, nor from a pocket.
    let mut w = pair(0x0B, true, true, 0, 3);
    w.things[0].flags |= flag::DOWN;
    w.update_weapons();
    assert_eq!((health(&w), gun(&w).1.ammo), (8, 3));
    for (in_hand, firing) in [(true, 2), (false, 0)] {
        let mut w = pair(0x0B, true, in_hand, firing, 3);
        w.update_weapons();
        assert_eq!((health(&w), gun(&w).1.ammo), (8, 3));
    }
}

#[test]
fn types_11_to_13_drain_in_hand_and_recharge_every_fourth_tick() {
    // On the ground at charge 10: +1 on beats 0 and 4 → 12 after 8 ticks... the
    // beat goes 0,1,2,3,0,..; a charge is added when it is 0 *before* stepping.
    let mut w = pair(0x11, false, false, 0, 10);
    let seen: Vec<i16> = (0..6)
        .map(|_| {
            w.update_weapons();
            gun(&w).1.ammo
        })
        .collect();
    assert_eq!(seen, [11, 11, 11, 11, 12, 12]);
    assert_eq!(gun(&w).1.beat, 2);
    // Full (199) stays full.
    let mut w = pair(0x12, false, false, 0, 199);
    w.update_weapons();
    assert_eq!((gun(&w).1.ammo, gun(&w).1.beat), (199, 1));
    // In hand: -1 every tick, +1 on beat 0: 10 → 10, 9, 8, 7, 7.
    let mut w = pair(0x13, true, true, 0, 10);
    let seen: Vec<i16> = (0..5)
        .map(|_| {
            w.update_weapons();
            gun(&w).1.ammo
        })
        .collect();
    assert_eq!(seen, [10, 9, 8, 7, 7]);
    // Run flat in hand: at 0 it goes to -1, then counts as not in hand and comes back.
    let mut w = pair(0x13, true, true, 0, 0);
    w.weapon_beat_for_test(1);
    w.update_weapons();
    assert_eq!(gun(&w).1.ammo, -1);
    w.update_weapons();
    assert_eq!((gun(&w).1.ammo, gun(&w).0.anim), (-1, 0x17D));
}

#[test]
fn type_0c_counts_down_on_the_ground() {
    // Owned: the timer is held at its start (199) and the event cleared.
    let mut w = pair(0x0C, false, false, 0, 7);
    if let Body::Weapon(x) = &mut w.things[1].body {
        (x.owner, x.event) = (0x1234, 0x40);
    }
    w.update_weapons();
    assert_eq!(
        (gun(&w).1.ammo, gun(&w).1.event, gun(&w).0.anim),
        (199, 0, 0)
    );
    // Unowned: counts down, animated; below zero it goes off — an effect of
    // state 0x34 where it lies, flag bit 0 set, its maker the weapon's +0x20
    // (nobody here) — and the weapon's record is freed.
    let mut w = pair(0x0C, false, false, 0, 1);
    w.update_weapons();
    assert_eq!(
        (gun(&w).1.ammo, gun(&w).0.anim, gun(&w).1.status),
        (0, 0x17A, Status::Ok)
    );
    w.update_weapons();
    assert_eq!((gun(&w).1.ammo, gun(&w).0.freed), (-1, true));
    let made = w.things[w.effects.start];
    let Body::Effect(e) = made.body else {
        unreachable!()
    };
    assert_eq!(
        (
            made.state,
            made.x,
            made.y,
            made.facing,
            made.flags & flag::OUT
        ),
        (0x34, 0x2080, 0x2080, 0, flag::OUT)
    );
    assert_eq!(e.owner, gun(&w).1.holder);
    assert_eq!(w.grid_mismatches(), 0);
    // A hit (event bits 0xD9) sets it off at once; other events are just cleared.
    let mut w = pair(0x0C, false, false, 0, 150);
    if let Body::Weapon(x) = &mut w.things[1].body {
        x.event = 0x08;
    }
    w.update_weapons();
    assert!(gun(&w).0.freed);
    assert_eq!(w.things[w.effects.start].state, 0x34);
    let mut w = pair(0x0C, false, false, 0, 150);
    if let Body::Weapon(x) = &mut w.things[1].body {
        x.event = 0x26;
    }
    w.update_weapons();
    assert_eq!(
        (gun(&w).1.ammo, gun(&w).1.event, gun(&w).1.status),
        (149, 0, Status::Ok)
    );
}

#[test]
fn a_dropped_weapon_gets_its_ground_animation_next_tick() {
    // The dying test's setup in small: the holder link is cleared, as dropping does.
    let mut w = pair(3, true, true, 0, 2);
    w.things[1].anim = 0x99;
    if let Body::Weapon(x) = &mut w.things[1].body {
        x.holder = 0;
    }
    w.update_weapons();
    assert_eq!((gun(&w).0.anim, gun(&w).0.x), (0x171, 0x2080));
}

#[test]
fn the_firing_count_runs_down_and_an_agent_with_a_spent_weapon_stops() {
    // 0x344A8: +0x46 loses one a tick, stopping at 0.
    let mut w = pair(2, true, true, 2, 5);
    w.update_people();
    assert_eq!(w.ped(0).firing, 1);
    w.update_people();
    w.update_people();
    assert_eq!(w.ped(0).firing, 0);
    // 0x3A100: an agent (kind bit 1) whose weapon in hand is below zero is cleared at once...
    let mut w = pair(2, true, true, 9, -1);
    w.ped_mut(0).kind = 2;
    w.update_people();
    assert_eq!(w.ped(0).firing, 0);
    // ...anyone else just counts down, and so does an agent with ammunition left.
    let mut w = pair(2, true, true, 9, -1);
    w.update_people();
    assert_eq!(w.ped(0).firing, 8);
    let mut w = pair(2, true, true, 9, 0);
    w.ped_mut(0).kind = 2;
    w.update_people();
    assert_eq!(w.ped(0).firing, 8);
}

/// The shots weapon 1 of `w` has just made: (state, heading, pitch, count, x, y, z).
fn shots(w: &World) -> Vec<(u8, u8, u8, i16, i16, i16, i16)> {
    w.things[w.effects.clone()]
        .iter()
        .filter(|t| !t.freed)
        .map(|t| match t.body {
            Body::Effect(x) => {
                assert_eq!(x.owner, w.things[0].ptr);
                (t.state, t.facing, t.aim, x.count, t.x, t.y, t.z)
            }
            _ => unreachable!(),
        })
        .collect()
}

// The holder of `pair` stands at (0x3080, 0x3040, 128) facing 0x40 with pitch 3.
// The fixture's third level group has `now` 0x80 and `aim` 0xFF: pull 15 * 127 /
// (255 - 128) = 15, so the spread is 15 - 15 = 0 and no number is drawn.
const MUZZLE: (i16, i16, i16) = (0x3080, 0x3040, 128 + 0x80);

#[test]
fn one_bullet_a_tick_for_types_2_5_and_9() {
    for (kind, range) in [(2, 10), (5, 14), (9, 48)] {
        let mut w = pair(kind, true, true, 4, 5);
        w.update_weapons();
        assert_eq!(
            shots(&w),
            [(0x1D, 0x40, 3, range, MUZZLE.0, MUZZLE.1, MUZZLE.2)],
            "type {kind}"
        );
        assert_eq!(
            (gun(&w).1.ammo, gun(&w).1.status, gun(&w).0.anim),
            (4, Status::Ok, 0)
        );
        assert_eq!(w.rng.0, 0);
    }
    // Not while the holder's firing count is 0, and not from a spent weapon.
    for (firing, ammo) in [(0, 5), (4, -1)] {
        let mut w = pair(2, true, true, firing, ammo);
        w.update_weapons();
        assert!(shots(&w).is_empty());
    }
    // The last round can be fired: 0 → -1.
    let mut w = pair(2, true, true, 4, 0);
    w.update_weapons();
    assert_eq!((shots(&w).len(), gun(&w).1.ammo), (1, -1));
}

#[test]
fn a_holder_at_rest_shoots_within_15() {
    // Third level group at rest: spread 15. Rng(0) draws 4 of 15: heading 0x40 + 4 - 7.
    let mut w = pair(2, true, true, 4, 5);
    w.ped_mut(0).levels[2] = crate::testing::level(0x80, 0x80);
    w.update_weapons();
    assert_eq!(shots(&w)[0].1, 0x3D);
    // Aim below now: 15 * (0x40 - 0x80) / 0x80 = -7 (rounded toward zero): spread 22;
    // 0x24DF % 22 = 1: heading 0x40 + 1 - 11.
    let mut w = pair(2, true, true, 4, 5);
    w.ped_mut(0).levels[2] = crate::testing::level(0x80, 0x40);
    w.update_weapons();
    assert_eq!(shots(&w)[0].1, 0x40 + 1 - 11);
}

#[test]
fn type_4_fires_seven_bullets_for_one_round() {
    let mut w = pair(4, true, true, 4, 5);
    w.update_weapons();
    let got = shots(&w);
    // Fanned -3/2 .. 3/2, rounded toward zero.
    let headings: Vec<u8> = got.iter().map(|s| s.1).collect();
    assert_eq!(headings, [0x3F, 0x3F, 0x40, 0x40, 0x40, 0x41, 0x41]);
    assert!(got
        .iter()
        .all(|s| (s.0, s.2, s.3, s.4, s.5, s.6) == (0x1D, 3, 8, MUZZLE.0, MUZZLE.1, MUZZLE.2)));
    assert_eq!(gun(&w).1.ammo, 4);
    // With spread 15 each pellet draws its own number: 4, 12, 6, 7, 12, 13, 7, less 7.
    let mut w = pair(4, true, true, 4, 5);
    w.ped_mut(0).levels[2] = crate::testing::level(0x80, 0x80);
    w.update_weapons();
    let headings: Vec<u8> = shots(&w).iter().map(|s| s.1).collect();
    assert_eq!(headings, [0x3C, 0x44, 0x3F, 0x40, 0x45, 0x47, 0x41]);
}

#[test]
fn type_6_fires_five_and_type_7_a_beam() {
    let mut w = pair(6, true, true, 4, 3);
    w.update_weapons();
    let got = shots(&w);
    assert_eq!(got.len(), 5);
    assert!(got
        .iter()
        .all(|&s| s == (0x1D, 0x40, 3, 22, MUZZLE.0, MUZZLE.1, MUZZLE.2)));
    // Five rounds, even past empty.
    assert_eq!(gun(&w).1.ammo, -2);
    let mut w = pair(7, true, true, 4, 3);
    w.update_weapons();
    assert_eq!(
        shots(&w),
        [(0x26, 0x40, 3, 64, MUZZLE.0, MUZZLE.1, MUZZLE.2)]
    );
    assert_eq!(gun(&w).1.ammo, 2);
}

#[test]
fn type_8_throws_four_tongues_of_flame() {
    let mut w = pair(8, true, true, 4, 5);
    w.update_weapons();
    // Each starts 160 along the nearest eighth of a turn (here +x) and 108 up, with
    // count 512 / 38 = 13 and no pitch. The k-th has already moved k times: Rng(0)
    // draws (39), then (44, 38), then (42, 41, 43), each move with the wind (6, 14)
    // and one count less.
    let (x, y, z) = (0x3080 + 160, 0x3040, 128 + 0x6C);
    assert_eq!(
        shots(&w),
        [
            (0x20, 0x40, 0, 13, x, y, z),
            (0x20, 0x40, 0, 12, x + 39 + 6, y + 14, z),
            (0x20, 0x40, 0, 11, x + 44 + 38 + 12, y + 28, z),
            (0x20, 0x40, 0, 10, x + 42 + 41 + 43 + 18, y + 42, z),
        ]
    );
    assert_eq!(gun(&w).1.ammo, 1);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_shot_fired_lands_the_same_tick() {
    // Weapons run before effects: the bullet made by the weapon flies in the same tick.
    let mut w = pair(2, true, true, 4, 5);
    let victim = crate::testing::ped(1, (0x3080 + 0x180, 0x3040));
    // Put a second person in by hand: `pair` has only the holder.
    let v = w.things.len();
    w.things.push(victim);
    w.grid
        .link_front(crate::grid::cell_of(victim.x, victim.y), v as u32);
    w.things[v].flags |= crate::thing::flag::LINKED;
    w.update_weapons();
    w.update_effects();
    let Body::Ped(p) = w.things[v].body else {
        unreachable!()
    };
    // Pitch 3 lifts the bullet 9 a step; at the third step it is 27 up and the
    // victim is still inside its 256-high box.
    assert_eq!(
        (p.health, p.event, p.attacker, p.saved_facing),
        (7, 0x40, w.things[0].ptr, 0x40)
    );
}

// Shooting (0x31EC0) and the firing state (0x2B).

#[test]
fn shooting_turns_aims_and_starts_the_count() {
    let mut w = pair(2, true, true, 0, 5);
    // 0x300 along +x, level with the muzzle (128 above the feet).
    w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128 + 0x80));
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!((t.state, t.facing, t.aim, p.firing), (0x2B, 0x40, 0, 2));
    assert_ne!(t.flags & flag::BUSY, 0);
    // Behind and as far above the muzzle as away: heading -x, pitch an eighth of a turn.
    w.shoot_at(0, (0x3080 - 0x300, 0x3040, 128 + 0x80 + 0x300));
    assert_eq!((w.things[0].facing, w.things[0].aim), (0xC0, 0x20));
    // Type 8 gets three ticks; a type that does not shoot goes through the motions with none.
    for (kind, count) in [(8, 3), (0x0B, 0), (0x11, 2)] {
        let mut w = pair(kind, true, true, 0, 5);
        w.shoot_at(0, (0x3080, 0x3040 + 0x300, 128 + 0x80));
        assert_eq!(
            (w.things[0].state, w.things[0].facing, w.ped(0).firing),
            (0x2B, 0, count)
        );
    }
    // Nothing in hand, or a spent weapon: nothing happens.
    for (in_hand, ammo) in [(false, 5), (true, -1)] {
        let mut w = pair(2, true, in_hand, 0, ammo);
        w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128));
        assert_eq!(
            (w.things[0].state, w.things[0].facing, w.ped(0).firing),
            (0, 0x40, 0)
        );
    }
}

#[test]
fn a_shot_from_the_order_to_the_mark() {
    let mut w = pair(2, true, true, 0, 5);
    w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128 + 0x80));
    // Not an agent, type 2 in hand, heading +x (direction 2): firing 104 + 2, standing 24 + 2.
    let firing_anim = w.things[0].anim;
    assert_eq!(firing_anim, 106);
    w.tick();
    // People: the firing state ends with its animation (one frame in the test
    // world) and the count goes 2 → 1. Weapons: count running → one bullet, range
    // 10. Effects: it flies 10 x 128 the same tick and leaves its mark.
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!((t.state, p.firing, gun(&w).1.ammo), (0, 1, 4));
    // The animation is the one chosen while still firing, not the idle one.
    assert_eq!(t.anim, firing_anim);
    let mark = w.things[w.effects.start];
    assert_eq!(
        (mark.state, mark.z, mark.y.abs_diff(0x3040) <= 32),
        (0x1F, 128 + 0x80, true)
    );
    assert!(mark.x.abs_diff(0x3080 + 1280) <= 32);
    // Next tick the count is out: no second bullet, and the idle animation is back.
    w.tick();
    assert_eq!((w.ped(0).firing, gun(&w).1.ammo), (0, 4));
    assert_eq!(w.things[0].anim, 26);
    assert_eq!(w.counts().effects, 0);
}

#[test]
fn the_firing_state_waits_for_its_animation_unless_the_weapon_says_not() {
    use crate::world::FrameLink;
    // Three frames: 0 → 1 → 2, only the last marked as an animation's end.
    let frames = || {
        vec![
            FrameLink {
                next: 1,
                last: false,
            },
            FrameLink {
                next: 2,
                last: false,
            },
            FrameLink {
                next: 2,
                last: true,
            },
        ]
    };
    // Type 2: still firing (and busy) after one tick, done after the second.
    let mut w = pair(2, true, true, 0, 5);
    w.frames = frames();
    w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128 + 0x80));
    w.update_people();
    assert_eq!(
        (w.things[0].state, w.things[0].flags & flag::BUSY),
        (0x2B, flag::BUSY)
    );
    w.update_people();
    assert_eq!(w.things[0].state, 0);
    // Type 5 is marked in 0x5A6EA: out of the state at once.
    let mut w = pair(5, true, true, 0, 5);
    w.frames = frames();
    w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128 + 0x80));
    w.update_people();
    assert_eq!(w.things[0].state, 0);
    // An event (here bit 6: pushed) takes the person out of it whatever the weapon.
    let mut w = pair(2, true, true, 0, 5);
    w.frames = frames();
    w.shoot_at(0, (0x3080 + 0x300, 0x3040, 128 + 0x80));
    w.ped_mut(0).event = 0x40;
    w.update_people();
    assert_eq!(w.things[0].state, 0x12);
    // State 0x2C just plays its animation out.
    let mut w = pair(2, true, true, 0, 5);
    w.frames = frames();
    w.things[0].state = 0x2C;
    w.update_people();
    assert_eq!(w.things[0].state, 0x2C);
    w.update_people();
    assert_eq!(w.things[0].state, 0);
}

#[test]
fn a_weapon_that_fires_asks_for_its_sample() {
    // 0x3A970: types 2 to 9 ask for samples 2, 0x16, 1, 0x0B, 0x0D, 4, 5 and
    // 0x0C, once a tick of firing, before any shot is made.
    let want = [
        (2, 2),
        (3, 0x16),
        (4, 1),
        (5, 0x0B),
        (6, 0x0D),
        (7, 4),
        (8, 5),
        (9, 0x0C),
    ];
    let heard =
        |w: &World| -> Vec<usize> { (0..256).filter(|&n| w.sounds.asked[n].0 != 0).collect() };
    for (kind, sample) in want {
        let mut w = pair(kind, true, true, 1, 30);
        w.sounds.rank = [1; 256];
        // On the screen (the view's reckoning starts 0x80 and 0x40 from it).
        w.view = (0x60, 0x60);
        w.update_weapons();
        assert_eq!(heard(&w), [sample], "type {kind}");
        // In hand but not firing, or firing but spent: nothing.
        for (firing, ammo) in [(0, 30), (1, -1)] {
            let mut w = pair(kind, true, true, firing, ammo);
            w.sounds.rank = [1; 256];
            w.view = (0x60, 0x60);
            w.update_weapons();
            assert!(
                heard(&w).is_empty(),
                "type {kind}, firing {firing}, {ammo} rounds"
            );
        }
    }
    // The types that do not shoot ask for nothing.
    for kind in [1, 0x0A, 0x0B, 0x0C, 0x11] {
        let mut w = pair(kind, true, true, 1, 30);
        w.sounds.rank = [1; 256];
        w.view = (0x60, 0x60);
        w.update_weapons();
        assert!(heard(&w).is_empty(), "type {kind}");
    }
}
