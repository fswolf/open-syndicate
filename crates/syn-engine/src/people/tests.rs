//! Unit tests of the on-foot states on hand-made worlds. The expected values
//! are worked out from the disassembly, not taken from a DOS run.

use crate::{
    testing::*,
    thing::{flag, kind, state, Body, Level, Status, Thing, Weapon, Why},
    World,
};
use syn_formats::game::Table;

#[test]
fn commit_wraps_at_the_map_edge_and_relinks() {
    let mut w = flat(vec![ped(0, (0x1080, 0x1080)), ped(1, (0x2080, 0x1080))]);
    // Tile 0 comes out at 0x7E / 0x5E; tile 0x7F / 0x5F at 2. z keeps its low 12 bits.
    for (to, want) in [
        ((0x0080, 0x1080), (0x7E00, 0x1080)),
        ((0x7F10, 0x1080), (0x0200, 0x1080)),
        ((0x1080, 0x00F0), (0x1080, 0x5E00)),
        ((0x1080, 0x5F00), (0x1080, 0x0200)),
        ((-5, 0x1080), (0x7E00, 0x1080)),
    ] {
        w.commit(0, to.0, to.1, 0x1080);
        let t = w.things[0];
        assert_eq!(((t.x, t.y), t.z), (want, 0x080), "to {to:x?}");
        assert_eq!(w.grid_mismatches(), 0);
    }
    // Moving onto an occupied tile puts the mover at the head of its list.
    w.commit(0, 0x2010, 0x1010, 128);
    assert_eq!(w.grid().at(crate::grid::cell_of(0x2010, 0x1010)), &[0, 1]);
    // A move inside one tile leaves the list alone.
    w.commit(1, 0x20F0, 0x10F0, 128);
    assert_eq!(w.grid().at(crate::grid::cell_of(0x2010, 0x1010)), &[0, 1]);
}

#[test]
fn the_data_disk_keeps_a_bit_more_of_the_height_but_not_for_what_is_new() {
    use crate::Edition;
    let mut w = flat(vec![ped(0, (0x1080, 0x1080))]);
    w.commit(0, 0x1080, 0x1080, 4450);
    assert_eq!(w.things[0].z, 354);
    w.set_edition(Edition::Revolt);
    w.commit(0, 0x1080, 0x1080, 4450);
    assert_eq!(w.things[0].z, 4450);
    // AR 0x2A6F0: 0x1041 is 0x41 for a new effect, and the map's edge comes round;
    // *Syndicate* (0x296D0) takes what it is given.
    for (of, at, want) in [
        (
            Edition::Syndicate,
            (0x0080, 0x1080, 0x1041),
            (0x0080, 0x1080, 0x1041),
        ),
        (
            Edition::Revolt,
            (0x1080, 0x1080, 0x1041),
            (0x1080, 0x1080, 0x0041),
        ),
        (
            Edition::Revolt,
            (0x0080, 0x5F20, 0x0080),
            (0x7E00, 0x0200, 0x0080),
        ),
        (
            Edition::Revolt,
            (0x7F20, 0x0080, 0x0080),
            (0x0200, 0x5E00, 0x0080),
        ),
        // Below 0 is beyond the end here, where a move (AR 0x2A550) has 0x7E00.
        (Edition::Revolt, (-5, -5, 0x0080), (0x0200, 0x0200, 0x0080)),
    ] {
        w.set_edition(of);
        let e = w.make_effect(at).unwrap();
        let t = w.things[e];
        assert_eq!((t.x, t.y, t.z), want, "{of:?} {at:x?}");
        assert_eq!(w.grid_mismatches(), 0);
    }
}

#[test]
fn events_pick_a_state_by_priority() {
    let mut w = flat(vec![ped(0, (0x1080, 0x1080))]);
    for (ev, to) in [
        (0x80, 0x15),
        (0x88, 0x15),
        (0x48, 0x14),
        (0x41, 0x12),
        (0x11, 0x13),
        (0x10, 0x11),
    ] {
        w.things[0].flags &= !flag::BUSY;
        w.ped_mut(0).event = ev;
        assert_eq!(w.take_event(0), to, "event {ev:#x}");
        assert_eq!(
            (w.ped(0).event, w.things[0].flags & flag::BUSY),
            (0, flag::BUSY)
        );
    }
    // An event with none of the known bits is dropped; with none pending the state stays.
    w.things[0].flags &= !flag::BUSY;
    w.things[0].state = state::WANDER;
    w.ped_mut(0).event = 0x200;
    assert_eq!((w.take_event(0), w.ped(0).event), (state::WANDER, 0));
    assert_eq!(w.things[0].flags & flag::BUSY, 0);
    w.ped_mut(0).event = 0x400;
    w.take_event(0);
    assert_eq!(w.ped(0).status, Status::Stopped(Why::Object(0)));
}

#[test]
fn a_finished_state_hands_over() {
    let mut w = flat(vec![ped(0, (0x1080, 0x1080))]);
    let mut next = |st: u8, after: u8, leader: u16, wanderer: bool, chain: u16| {
        w.things[0].state = st;
        w.things[0].flags = if wanderer { flag::WANDERER } else { 0 };
        let p = w.ped_mut(0);
        (p.after, p.leader, p.loop_step) = (after, leader, chain);
        w.state_done(0);
        w.things[0].state
    };
    assert_eq!(next(3, 7, 0, false, 0), 7); // a different pending state wins
    assert_eq!(next(3, 3, 9, true, 8), state::FOLLOW_LEADER);
    assert_eq!(next(3, 0, 0, true, 8), state::WANDER);
    assert_eq!(next(3, 3, 0, false, 8), state::FETCH);
    assert_eq!(next(3, 3, 0, false, 0), state::IDLE);
}

#[test]
fn walking_speed() {
    let weapon = |index: usize, kind: u8, next: u16| Thing {
        state: kind,
        ..thing(
            Table::Weapons,
            index,
            (0x1080, 0x1080),
            Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo: 10,
                holder: 0,
                beat: 0,
                status: Status::Ok,
                next,
            }),
        )
    };
    let (w1, w2) = (weapon(0, 3, 0), weapon(1, 8, 0));
    let chained = Thing {
        body: Body::Weapon(Weapon {
            event: 0,
            attacker: 0,
            owner: 0,
            ammo: 10,
            holder: 0,
            beat: 0,
            status: Status::Ok,
            next: w2.ptr,
        }),
        ..w1
    };
    let mut w = flat(vec![ped(0, (0x1080, 0x1080)), chained, w2]);
    let mut speed = |levels: (u8, u8), agent: bool, carrying: u16, legs: u16| {
        let p = w.ped_mut(0);
        p.levels[0] = level(levels.0, levels.1);
        p.kind = if agent { kind::AGENT } else { 1 };
        (p.weapon, p.mods) = (carrying, legs << 3);
        w.speed_of(0)
    };
    // base * (level - rest) / (255 - rest), or / rest below it; floors 12 and 16.
    assert_eq!(speed((0x80, 0xFF), false, 0, 0), 32);
    assert_eq!(speed((0x80, 0xC0), false, 0, 0), 16);
    assert_eq!(speed((0x80, 0x80), false, 0, 0), 12);
    assert_eq!(speed((0x80, 0x40), false, 0, 0), 12);
    assert_eq!(speed((0x80, 0x90), true, 0, 0), 16);
    // Weights 3000 + 3500 against a limit of 1000: 5500 over, so the base drops to the floor of 16.
    assert_eq!(speed((0x00, 0xFF), true, chained.ptr, 0), 16);
    // One weapon of 3500 against 1000: base 32 * (1000 - 2500) / 1000 < 16 -> 16.
    assert_eq!(speed((0x00, 0xFF), true, w2.ptr, 0), 16);
    // Leg upgrade level 1 lifts the limit to 11000: no penalty.
    assert_eq!(speed((0x00, 0xFF), true, chained.ptr, 1), 32);
    // Ordinary people are not slowed by what they carry.
    assert_eq!(speed((0x00, 0xFF), false, chained.ptr, 0), 32);
    assert_eq!(w.ped(0).status, Status::Ok);
}

#[test]
fn lethal_tile() {
    let mut w = World::synthetic(
        |x, _| if x == 0x10 { 10 } else { FLOOR },
        vec![
            ped(0, (0x1080, 0x1080)),
            ped(1, (0x1180, 0x1080)),
            ped(2, (0x1080, 0x1180)),
        ],
    );
    w.things[2].flags |= flag::OUT;
    w.things[0].state = state::WANDER;
    (0..3).for_each(|i| w.pre_update(i));
    let t = w.things[0];
    assert_eq!((t.state, w.ped(0).health), (state::LETHAL_TILE, 0xFFFF));
    assert_eq!(t.flags & (flag::BUSY | flag::DOWN), flag::BUSY | flag::DOWN);
    // Not on the tile, or already out of play: untouched.
    assert_eq!((w.things[1].state, w.ped(1).health), (0, 8));
    assert_eq!((w.things[2].state, w.ped(2).health), (0, 8));
}

#[test]
fn traffic_makes_a_person_on_the_road_dodge() {
    // Lane type 6 carries traffic facing 0xC0 (toward -x). Driver = person 1, speed 50.
    let world = |car_tile: i16, car_facing: u8, driver_speed: u8| {
        let mut driver = ped(1, (0x7080, 0x5080));
        if let Body::Ped(p) = &mut driver.body {
            p.speed = driver_speed;
        }
        let walker = Thing {
            facing: 0x40,
            ..ped(0, (0x20C0, 0x0A30))
        };
        let c = car(0, car_tile, car_facing, driver.ptr);
        street(6, vec![walker, driver, c])
    };
    // The six tiles looked at are x-1 ..= x+4 (here 0x1F ..= 0x24).
    for (tile, facing, speed, coming) in [
        (0x24, 0xC0, 50, true),
        (0x1F, 0xC0, 50, true),
        (0x25, 0xC0, 50, false),
        (0x1E, 0xC0, 50, false),
        (0x22, 0x40, 50, false),
        (0x22, 0xC0, 0, false),
    ] {
        let mut w = world(tile, facing, speed);
        assert_eq!(
            w.car_coming(0x20C0, 0x0A30, 128),
            coming,
            "car at {tile:#x}"
        );
        w.pre_update(0);
        let t = w.things[0];
        if coming {
            // x neighbours are road too; y is in the low half of the tile, so the way off is -y.
            assert_eq!(
                (t.state, t.facing, w.ped(0).saved_facing),
                (state::DODGE, 0x80, 0x40)
            );
        } else {
            assert_eq!((t.state, t.facing), (state::IDLE, 0x40));
        }
    }
    // In the high half of the tile the way off is +y; a rider never dodges.
    let mut w = world(0x22, 0xC0, 50);
    w.things[0].y = 0x0AC0;
    w.pre_update(0);
    assert_eq!(
        (w.things[0].state, w.things[0].facing),
        (state::DODGE, 0x00)
    );
    let mut w = world(0x22, 0xC0, 50);
    w.ped_mut(0).vehicle = 0x1234;
    w.pre_update(0);
    assert_eq!(w.things[0].state, state::IDLE);
}

#[test]
fn dodging_ends_at_the_kerb_or_carries_on() {
    // Person just off the lane on the +y side (tile row 11), a quarter tile in, heading +y at speed 32.
    let run = |saved: u8| {
        let mut w = street(
            6,
            vec![Thing {
                state: state::DODGE,
                facing: 0x00,
                ..ped(0, (0x2080, 0x0B40))
            }],
        );
        w.ped_mut(0).saved_facing = saved;
        w.things[0].flags |= flag::WANDERER;
        w.update_people();
        w.things[0]
    };
    // Was heading -y (across the road): turned by more than a quarter, so face the road and
    // wait. The step of this tick is still taken, along the new heading: 32 back toward the road.
    let t = run(0x80);
    assert_eq!(
        (t.state, t.facing, (t.x, t.y)),
        (state::KERB, 0x80, (0x2080, 0x0B20))
    );
    let t = run(0x10);
    // Was heading nearly +y already: carry on (a wanderer goes back to wandering) and step 32 on.
    assert_eq!((t.state, (t.x, t.y)), (state::WANDER, (0x2080, 0x0B60)));
}

#[test]
fn waiting_at_the_kerb() {
    let waiting = || Thing {
        state: state::KERB,
        facing: 0x80,
        flags: flag::WANDERER | flag::BUSY,
        ..ped(0, (0x2080, 0x0B40))
    };
    let mut driver = ped(1, (0x7080, 0x5080));
    if let Body::Ped(p) = &mut driver.body {
        p.speed = 50;
    }
    // A car is coming along the lane tile one tile ahead: keep waiting.
    let mut w = street(6, vec![waiting(), driver, car(0, 0x22, 0xC0, driver.ptr)]);
    w.update_people();
    assert_eq!(w.things[0].state, state::KERB);
    // No car: the wait is over.
    let mut w = street(6, vec![waiting()]);
    w.update_people();
    let t = w.things[0];
    assert_eq!((t.state, t.flags & flag::BUSY), (state::WANDER, 0));
}

#[test]
fn wandering_steps_sixteen_and_jitters() {
    let mut w = flat(vec![Thing {
        state: state::WANDER,
        facing: 0x40,
        ..ped(0, (0x2080, 0x2080))
    }]);
    w.update_people();
    let t = w.things[0];
    // Rng(0) -> seed 0x24DF = 9439, and 9439 % 3 = 1: the heading changes by 1 - 1 = 0.
    assert_eq!(((t.x, t.y, t.z), t.facing), ((0x2090, 0x2080, 128), 0x40));
    assert_eq!(
        (w.ped(0).speed, t.flags & flag::WANDERER, w.rng.0),
        (0x10, flag::WANDERER, 0x24DF)
    );
    assert_eq!(t.state, state::WANDER);
    // From seed 0x24DF the next draw is 0, so the heading drops by one.
    w.update_people();
    assert_eq!(w.things[0].facing, 0x3F);
}

#[test]
fn road_bit_follows_the_dispatch_table() {
    let mut w = flat(vec![ped(0, (0x2080, 0x2080))]);
    for (st, before, after) in [
        (0x00, true, false), // cleared
        (0x1E, false, true), // set
        (0x24, true, false), // no handler, still cleared
    ] {
        w.things[0].state = st;
        w.ped_mut(0).status = Status::Ok;
        w.ped_mut(0).kind = 1 | if before { kind::ROAD_WALKER } else { 0 };
        w.update_people();
        assert_eq!(
            w.ped(0).kind & kind::ROAD_WALKER != 0,
            after,
            "state {st:#x}"
        );
    }
    // Every state of the table has its handler now; a number past the table
    // (the original calls nothing for it) leaves the person as it is.
    w.things[0].state = 0x2D;
    w.update_people();
    assert_eq!((w.ped(0).status, w.things[0].state), (Status::Ok, 0x2D));
}

#[test]
fn level_groups_move_as_0x2f990_does() {
    use super::agent::move_level;
    let l = |lag, now, aim, forced| Level {
        lag,
        now,
        aim,
        forced,
    };
    let run = |mut v: Level, clock: u8, upgrade: usize| {
        move_level(&mut v, clock, upgrade);
        v
    };
    // Forced: now = forced, aim = forced + 0x80, whatever the clock.
    assert_eq!(run(l(1, 2, 3, 0x90), 7, 0), l(1, 0x90, 0x10, 0x90));
    // Upgrade 0: `now` moves every 20 ticks, `lag` / `aim` every 4.
    assert_eq!(run(l(50, 60, 70, 0), 3, 0), l(50, 60, 70, 0));
    assert_eq!(run(l(50, 60, 70, 0), 4, 0), l(51, 60, 70, 0));
    assert_eq!(run(l(50, 60, 70, 0), 20, 0), l(51, 61, 70, 0));
    assert_eq!(run(l(90, 60, 70, 0), 4, 0), l(89, 60, 70, 0));
    // `lag` has caught up with `aim`: both creep toward `now`.
    assert_eq!(run(l(70, 60, 70, 0), 4, 0), l(69, 60, 69, 0));
    // All three agree: `now` drifts toward 0x80, then the others follow it.
    assert_eq!(run(l(70, 70, 70, 0), 20, 0), l(71, 71, 71, 0));
    assert_eq!(run(l(0x90, 0x90, 0x90, 0), 20, 0), l(0x8F, 0x8F, 0x8F, 0));
    assert_eq!(run(l(0x80, 0x80, 0x80, 0), 0, 0), l(0x80, 0x80, 0x80, 0));
    // Upgrade 3: periods 128 and 40.
    assert_eq!(run(l(50, 60, 70, 0), 40, 3), l(51, 60, 70, 0));
    assert_eq!(run(l(50, 60, 70, 0), 128, 3), l(50, 61, 70, 0));
}

#[test]
fn agents_tick() {
    let mut w = flat(vec![ped(0, (0x2080, 0x2080))]);
    let p = w.ped_mut(0);
    (p.kind, p.health, p.mods, p.clock) = (kind::AGENT, 5, 3 << 5, 0x1F);
    p.levels[0] = level(0x80, 0x05);
    w.agent_update(0);
    // The clock wraps at 8 while the first group's aim is below 10; chest level 3
    // gives a point of health whenever the low five bits of the clock are 0.
    assert_eq!((w.ped(0).clock, w.ped(0).health), (0, 6));
    w.ped_mut(0).health = 16;
    w.ped_mut(0).clock = 7;
    w.agent_update(0);
    assert_eq!(w.ped(0).health, 16);
    // Without a chest upgrade nothing comes back.
    let p = w.ped_mut(0);
    (p.health, p.mods, p.clock) = (5, 0, 7);
    w.agent_update(0);
    assert_eq!(w.ped(0).health, 5);
    // Ordinary people do not run the routine at all.
    w.ped_mut(0).kind = 1;
    w.things[0].state = 0x24;
    let before = w.ped(0).clock;
    w.update_people();
    assert_eq!(w.ped(0).clock, before);
}

#[test]
fn animation_choice() {
    let gun = Thing {
        state: 6,
        ptr: 38242,
        ..thing(
            Table::Weapons,
            0,
            (0x2080, 0x2080),
            Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo: 10,
                holder: 0,
                beat: 0,
                status: Status::Ok,
                next: 0,
            }),
        )
    };
    let mut w = flat(vec![ped(0, (0x2080, 0x2080)), gun]);
    let mut anim = |st: u8, facing: u8, base: u16, in_hand: u16| {
        w.things[0].state = st;
        w.things[0].facing = facing;
        let p = w.ped_mut(0);
        (p.base_anim, p.in_hand) = (base, in_hand);
        w.animation_for(0)
    };
    // Standing and walking: base + table[weapon type] + direction.
    assert_eq!(anim(0x00, 0x40, 833, 0), Some(833 + 2));
    assert_eq!(anim(0x1D, 0x40, 833, 0), Some(833 + 8 + 2));
    assert_eq!(anim(0x03, 0xF0, 833, 38242), Some(833 + 64));
    // Base animation 1 has its own tables: weapon type 6 walks at +72, stands at +32.
    assert_eq!(anim(0x03, 0x00, 1, 38242), Some(1 + 72));
    assert_eq!(anim(0x00, 0x00, 1, 38242), Some(1 + 32));
    // A pointer below the weapon table counts as no weapon.
    assert_eq!(anim(0x03, 0x00, 1, 100), Some(1 + 8));
    // Inactive: base + 0xCE, or for base 1 0xCC / 0xCE by heading.
    assert_eq!(anim(0x1A, 0x00, 833, 0), Some(833 + 0xCE));
    assert_eq!(anim(0x1A, 0x00, 1, 0), Some(1 + 0xCC));
    assert_eq!(anim(0x1A, 0x40, 1, 0), Some(1 + 0xCE));
    assert_eq!(anim(0x21, 0x00, 833, 0), Some(833 + 0xC9));
    assert_eq!(anim(0x12, 0x20, 833, 0), Some(833 + 0xC1 + 3));
    assert_eq!(anim(0x14, 0x20, 833, 0), Some(0xD1));
    assert_eq!(anim(0x23, 0x00, 833, 0), Some(0x33C));
    assert_eq!(anim(0x2D, 0x00, 833, 0), None);
    // State 0x2A stores what is in ax when the routine is called: what the
    // state's handler left (0x2A from the handler of 0x2A itself, 9 or +0x28
    // from the scenario step that starts it), or what 0x31DF0 and 0x3A100
    // left after it (see `notice_tests`).
    w.left_in_ax = 0x2A;
    w.things[0].state = 0x2A;
    assert_eq!(w.animation_for(0), Some(0x2A));
}

/// A wall of barrier tiles in tile column 0x22, rows `rows`; pavement elsewhere.
fn walled(rows: std::ops::RangeInclusive<usize>, things: Vec<Thing>) -> World {
    World::synthetic(
        move |x, y| {
            if x == 0x22 && rows.contains(&y) {
                12
            } else {
                FLOOR
            }
        },
        things,
    )
}

/// A walker right against the wall at tile row 0x20, heading +x for a target just behind it.
fn blocked_walker(index: usize) -> Thing {
    let mut t = Thing {
        state: state::WALK,
        facing: 0x40,
        ..ped(index, (0x21F0, 0x2080))
    };
    if let Body::Ped(p) = &mut t.body {
        (p.target, p.after) = ((0x2380, 0x2080, 128), state::WALK);
    }
    t
}

#[test]
fn a_blocked_walker_goes_round_the_short_way() {
    // The wall runs further toward -y, so the short way round is +y: wall on the right.
    let mut w = walled(0x1C..=0x21, vec![blocked_walker(0), blocked_walker(1)]);
    w.update_people();
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!(
        (t.state, t.facing, (t.x, t.y)),
        (state::FOLLOW_R, 0x00, (0x21F0, 0x2080))
    );
    assert_eq!((p.wall_dir, p.counter, p.turns_left), (0x40, 500, 4));
    // Only one person a tick runs the routine: the second stays as it was.
    assert_eq!((w.things[1].state, w.things[1].facing), (state::WALK, 0x40));
    // Next tick the first is following the wall and the second gets its turn.
    w.update_people();
    assert_eq!(
        ((w.things[0].x, w.things[0].y), w.things[1].state),
        ((0x21F0, 0x20A0), state::FOLLOW_R)
    );
    // Mirror the wall and the choice mirrors.
    let mut w = walled(0x1F..=0x24, vec![blocked_walker(0)]);
    w.update_people();
    assert_eq!(
        (w.things[0].state, w.things[0].facing),
        (state::FOLLOW_L, 0x80)
    );
}

#[test]
fn trigger_zone_looks_at_one_row_a_tick() {
    let waiting = |index| {
        let mut t = Thing {
            state: state::ZONE,
            ..ped(index, (0x1080, 0x1080))
        };
        if let Body::Ped(p) = &mut t.body {
            (p.target, p.after) = ((0x20, 0x20, 128), state::ZONE);
        }
        t
    };
    let visitor = |index, at: (i16, i16), agent: bool, z: i16| {
        let mut t = Thing {
            z,
            state: 0x24, // a state with no handler: stays put
            ..ped(index, at)
        };
        if let Body::Ped(p) = &mut t.body {
            p.kind = if agent { kind::AGENT } else { 1 };
        }
        t
    };
    // An agent on the zone's row 3, column 4: found on the third tick (the row counter starts at 1).
    let mut w = flat(vec![waiting(0), visitor(1, (0x2480, 0x2380), true, 128)]);
    w.update_people();
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).counter), (state::ZONE, 2));
    w.update_people();
    assert_eq!(w.things[0].state, state::IDLE);
    // Not an agent, at another height, or outside the 5 x 7 tiles: the wait goes on.
    for other in [
        visitor(1, (0x2480, 0x2380), false, 128),
        visitor(1, (0x2480, 0x2380), true, 129),
        visitor(1, (0x2580, 0x2380), true, 128),
        visitor(1, (0x2080, 0x2780), true, 128),
    ] {
        let mut w = flat(vec![waiting(0), other]);
        (0..14).for_each(|_| w.update_people());
        assert_eq!(w.things[0].state, state::ZONE);
    }
    // Row 0 is reached when the counter wraps, on the seventh tick.
    let mut w = flat(vec![waiting(0), visitor(1, (0x2080, 0x2080), true, 128)]);
    (0..6).for_each(|_| w.update_people());
    assert_eq!(w.things[0].state, state::ZONE);
    w.update_people();
    assert_eq!(w.things[0].state, state::IDLE);
}

#[test]
fn damage_by_armour() {
    // (state, chest level, health before) -> health after the blow lands.
    let after = |st: u8, chest: u16, health: u16| {
        let mut w = flat(vec![Thing {
            state: st,
            ..ped(0, (0x2080, 0x2080))
        }]);
        let p = w.ped_mut(0);
        (p.health, p.mods, p.speed) = (health, chest << 5, 10);
        w.update_people();
        w.ped(0).health as i16
    };
    // Hit by a vehicle (0x13), bit 7 (0x15) and bit 4 (0x11): no or light armour dies.
    for st in [0x13, 0x15, 0x11] {
        assert_eq!(
            [0, 1, 2, 3].map(|c| after(st, c, 10)),
            [-1, -1, 2, 6],
            "state {st:#x}"
        );
    }
    // Bit 3 (0x14): only no armour dies outright.
    assert_eq!([0, 1, 2, 3].map(|c| after(0x14, c, 10)), [-1, 2, 6, 8]);
    // +0x1D bit 4 switches the armour off.
    let mut w = flat(vec![Thing {
        state: 0x14,
        ..ped(0, (0x2080, 0x2080))
    }]);
    let p = w.ped_mut(0);
    (p.health, p.mods, p.kind) = (10, 3 << 5, 1 | 0x1000);
    w.update_people();
    assert_eq!(w.ped(0).health, 0xFFFF);
}

#[test]
fn thrown_and_running() {
    // Pushed away from an attacker standing to the -x side: flies +x at 84 plus a random bit.
    let attacker = ped(1, (0x1F80, 0x2080));
    let mut w = flat(vec![
        Thing {
            state: 0x12,
            ..ped(0, (0x2080, 0x2080))
        },
        Thing {
            state: 0x24,
            ..attacker
        },
    ]);
    w.ped_mut(0).attacker = attacker.ptr;
    w.ped_mut(0).health = 5;
    w.update_people();
    let (t, p) = (w.things[0], *w.ped(0));
    // Rng(0): first draw is 0x24DF % 84 = 31, so the step is (31 + 2) / 2 + 84 = 100.
    assert_eq!((t.x, p.speed), (0x2080 + 100, 43));
    // The synthetic animation ends every frame: alive, so up again, turned round, settled.
    assert_eq!(
        (t.state, t.facing, t.flags & (flag::MAY_DROP | flag::BUSY)),
        (state::IDLE, 0xC0, 0)
    );
    // Scorched and alive: run about for 3 ticks, then carry on.
    let mut w = flat(vec![Thing {
        state: 0x14,
        ..ped(0, (0x2080, 0x2080))
    }]);
    (w.ped_mut(0).health, w.ped_mut(0).mods) = (10, 3 << 5);
    let at = (w.things[0].x, w.things[0].y);
    (0..3).for_each(|_| w.update_people());
    assert_eq!(w.things[0].state, 0x17);
    assert_ne!((w.things[0].x, w.things[0].y), at);
    assert_eq!(w.ped(0).levels[0].aim, 0xFF);
    w.update_people();
    assert_eq!(
        (w.things[0].state, w.things[0].flags & flag::MAY_DROP),
        (state::IDLE, 0)
    );
    // Scorched to death: 41 ticks of running, then the other way of dying (0x19).
    let mut w = flat(vec![Thing {
        state: 0x14,
        ..ped(0, (0x2080, 0x2080))
    }]);
    (0..41).for_each(|_| w.update_people());
    assert_eq!(w.things[0].state, 0x17);
    w.update_people();
    assert_eq!(w.things[0].state, 0x19);
}

/// A person in `st` carrying two weapons, with an attacker (person 1) of the given kind.
fn armed(st: u8, victim_kind: u16, attacker_kind: u16) -> World {
    let gun = |index: usize, next: u16| Thing {
        flags: flag::OUT,
        ..thing(
            Table::Weapons,
            index,
            (0x2080, 0x2080),
            Body::Weapon(Weapon {
                event: 0,
                attacker: 0,
                owner: 0,
                ammo: 10,
                holder: 7,
                beat: 0,
                status: Status::Ok,
                next,
            }),
        )
    };
    let second = gun(1, 0);
    let first = gun(0, second.ptr);
    let mut attacker = Thing {
        state: 0x24,
        ..ped(1, (0x3080, 0x3080))
    };
    let mut victim = Thing {
        state: st,
        ..ped(0, (0x2080, 0x2080))
    };
    if let Body::Ped(p) = &mut attacker.body {
        p.kind = attacker_kind;
    }
    if let Body::Ped(p) = &mut victim.body {
        (p.weapon, p.in_hand, p.attacker, p.kind) =
            (first.ptr, first.ptr, attacker.ptr, victim_kind);
    }
    flat(vec![victim, attacker, first, second])
}

#[test]
fn dying_drops_the_weapons() {
    let mut w = armed(0x18, 1, 2);
    w.ped_mut(0).firing = 9;
    w.update_people();
    let (t, p) = (w.things[0], *w.ped(0));
    assert_eq!(p.firing, 0);
    // The synthetic animation ends at once: inactive, weapons off the person.
    assert_eq!(
        (t.state, p.weapon, p.in_hand, t.flags & flag::BUSY),
        (state::INACTIVE, 0, 0, flag::BUSY)
    );
    // Rng(0) draws 4, 207, 126, 172 (mod 255): each offset is 0x80 + draw - 100, and none
    // leaves the tile here.
    let spots: Vec<(i16, i16)> = [2, 3]
        .iter()
        .map(|&j| (w.things[j].x, w.things[j].y))
        .collect();
    assert_eq!(
        spots,
        [(0x2000 + 32, 0x2000 + 235), (0x2000 + 154, 0x2000 + 200)]
    );
    for j in [2, 3] {
        let g = w.things[j];
        assert!(matches!(g.body, Body::Weapon(x) if (x.owner, x.next, x.holder) == (0, 0, 0)));
        assert_eq!((g.z, g.flags & flag::OUT, g.freed), (128, 0, false));
    }
    assert_eq!(w.grid_mismatches(), 0);
    // An agent who kills an ordinary person is marked with bit 6.
    assert_eq!(w.ped(1).kind, 2 | 0x40);
    // Killing a kind-4 person marks +0x1D bit 1 instead; a kind-8 attacker is not marked.
    let mut w = armed(0x18, 4, 1);
    w.update_people();
    assert_eq!(w.ped(1).kind, 1 | 0x0200);
    let mut w = armed(0x18, 1, 8);
    w.update_people();
    assert_eq!(w.ped(1).kind, 8);
}

#[test]
fn the_other_death_destroys_them() {
    let mut w = armed(0x19, 1, 2);
    w.update_people();
    assert_eq!(
        (w.things[0].state, w.ped(0).counter, w.ped(0).weapon),
        (0x1B, 100, 0)
    );
    assert!(w.things[2].freed && w.things[3].freed);
    assert!(w.thing_at(w.things[2].ptr).is_none());
    assert_eq!(w.grid_mismatches(), 0);
    // 100 ticks later the body becomes remains (state 0x23), down and busy.
    (0..99).for_each(|_| w.update_people());
    assert_eq!(w.things[0].state, 0x1B);
    w.update_people();
    let t = w.things[0];
    assert_eq!(
        (t.state, t.flags & (flag::DOWN | flag::BUSY)),
        (0x23, flag::DOWN | flag::BUSY)
    );
}

#[test]
fn waiting_states_0c_and_0d() {
    // 0x0C: nothing until on the object's tile; then 0x0D and a count of 20 in +0x2C.
    let mut w = flat(vec![ped(0, (0x2080, 0x2080)), ped(1, (0x2180, 0x2080))]);
    w.things[0].state = 0x0C;
    w.ped_mut(0).object = w.things[1].ptr;
    w.update_people();
    assert_eq!(w.things[0].state, 0x0C);
    w.things[1].x = 0x20FF;
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).object), (0x0D, 0x14));
    // 0x0D counts it down, one a tick, and moves on the tick it finds 0.
    for left in (0..20).rev() {
        w.update_people();
        assert_eq!((w.things[0].state, w.ped(0).object), (0x0D, left));
    }
    w.ped_mut(0).in_hand = 0x1234;
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).in_hand), (state::IDLE, 0));
    // A value above 500 counts as done at once; an event takes the person out of either state.
    let mut w = flat(vec![ped(0, (0x2080, 0x2080))]);
    w.things[0].state = 0x0D;
    w.ped_mut(0).object = 501;
    w.update_people();
    assert_eq!(w.things[0].state, state::IDLE);
    let mut w = flat(vec![ped(0, (0x2080, 0x2080))]);
    w.things[0].state = 0x0D;
    (w.ped_mut(0).object, w.ped_mut(0).event) = (5, 0x40);
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).object), (0x12, 4));
}

#[test]
fn waiting_state_2a() {
    // Counts +0x2C down; the tick it finds 0 it becomes state 0x0D with 50.
    let mut w = flat(vec![ped(0, (0x2080, 0x2080))]);
    w.things[0].state = 0x2A;
    w.ped_mut(0).object = 2;
    w.update_people();
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).object), (0x2A, 0));
    w.update_people();
    assert_eq!((w.things[0].state, w.ped(0).object), (0x0D, 50));
}
