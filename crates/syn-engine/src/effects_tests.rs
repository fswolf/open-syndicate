//! Unit tests of the effects loop and the wind; expectations are worked out
//! by hand from 0x1EB80, 0x253F0, 0x1EA30, 0x292D0 and 0x12880.

use crate::{
    testing::{flat, ped, FLOOR},
    thing::{flag, kind, Body, Effect, Status, Thing, Why},
    world::Wind,
    World,
};

const P: (i16, i16) = (0x2080, 0x2080);

fn fx(w: &World, n: usize) -> (Thing, Effect) {
    let t = w.things[w.effects.start + n];
    match t.body {
        Body::Effect(x) => (t, x),
        _ => unreachable!(),
    }
}

/// An effect in `state` at P (or at `z`), made by `maker`, with `count`.
fn lit(w: &mut World, state: u8, z: i16, maker: u16, count: i16) -> usize {
    let e = w.make_effect((P.0, P.1, z)).unwrap();
    w.things[e].state = state;
    if let Body::Effect(x) = &mut w.things[e].body {
        (x.owner, x.count) = (maker, count);
    }
    e
}

fn event(w: &World, i: usize) -> (u16, u16) {
    (w.ped(i).event, w.ped(i).attacker)
}

#[test]
fn the_wind_starts_at_heading_16_and_turns_each_tick() {
    // sin(16) = 97, cos(16) = 236 (of 256); strength 16: 97 * 16 >> 8 = 6, 236 * 16 >> 8 = 14.
    let mut w = flat(vec![]);
    assert_eq!(
        w.wind(),
        Wind {
            x: 6,
            y: 14,
            strength: 16,
            heading: 16
        }
    );
    // Rng(0) draws 0x24DF % 9 = 7: heading 16 + 7 - 2 = 21; sin 126, cos 222 → 7, 13.
    w.turn_wind();
    assert_eq!(
        w.wind(),
        Wind {
            x: 7,
            y: 13,
            strength: 16,
            heading: 21
        }
    );
}

#[test]
fn a_new_effect_takes_the_first_free_record() {
    let mut w = flat(vec![]);
    let a = w.make_effect((0x1234, 0x2345, 77)).unwrap();
    let b = w.make_effect((0x1234, 0x2345, 78)).unwrap();
    assert_eq!((a, b), (w.effects.start, w.effects.start + 1));
    let (t, _) = fx(&w, 0);
    assert_eq!(
        (t.x, t.y, t.z, t.flags, t.frame, t.anim),
        (0x1234, 0x2345, 77, flag::LINKED, 0, 0xFFFF)
    );
    assert_eq!(w.grid_mismatches(), 0);
    // A freed record is taken again and keeps its old state and maker.
    w.things[a].state = 0x33;
    w.free(a);
    assert_eq!(w.grid_mismatches(), 0);
    assert_eq!(w.make_effect((0x300, 0x300, 0)), Some(a));
    assert_eq!(fx(&w, 0).0.state, 0x33);
    // All 256 in use: none to give.
    while w.make_effect((0x300, 0x300, 0)).is_some() {}
    assert!(w.things[w.effects.clone()].iter().all(|t| !t.freed));
    assert_eq!(w.effects.len(), 256);
}

#[test]
fn smoke_takes_every_free_record_of_the_first_128() {
    let mut w = flat(vec![]);
    let kept = w.make_effect((0x300, 0x300, 0)).unwrap();
    w.things[kept].state = 0x01;
    w.make_smoke((0x1000, 0x1100, 300), 0x4242);
    for n in 1..128 {
        let (t, x) = fx(&w, n);
        assert_eq!(
            (t.freed, t.state, t.x, t.y, t.z, x.owner),
            (false, 0x29, 0x1000, 0x1100, 300, 0x4242)
        );
    }
    assert_eq!(fx(&w, 0).0.state, 0x01);
    assert!((128..256).all(|n| fx(&w, n).0.freed));
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn smoke_drifts_rises_and_ends_with_its_animation() {
    let mut w = flat(vec![]);
    lit(&mut w, 0x29, 128, 0, 9);
    w.update_effects();
    // Wind (6, 14); up 0x30; count restarted at 0 and stepped to 1.
    let (t, x) = fx(&w, 0);
    assert_eq!(
        (t.state, t.anim, t.x, t.y, t.z, x.count),
        (0x2A, 0x187, P.0 + 6, P.1 + 14, 128 + 0x30, 1)
    );
    // Second tick: count 2 → a frame; the test world's one frame ends the animation.
    w.update_effects();
    let (t, x) = fx(&w, 0);
    assert_eq!(
        (t.freed, t.x, t.z, x.count),
        (true, P.0 + 12, 128 + 0x60, 0)
    );
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_fire_starts_burns_and_goes_out() {
    let mut w = flat(vec![]);
    lit(&mut w, 0x07, 128, 0, 0);
    w.update_effects();
    // Rng(0): 0x24DF % 7 = 3 frames, then the next draw % 10 = 2 → 42 ticks; state 8
    // runs at once and takes one off.
    let (t, x) = fx(&w, 0);
    assert_eq!((t.state, t.anim, x.count, t.freed), (0x08, 0xF3, 41, false));
    for _ in 0..41 {
        w.update_effects();
    }
    assert_eq!((fx(&w, 0).0.state, fx(&w, 0).1.count), (0x08, 0));
    w.update_effects();
    assert_eq!(
        (fx(&w, 0).0.state, fx(&w, 0).1.count, fx(&w, 0).0.freed),
        (0x09, -1, false)
    );
    w.update_effects();
    assert!(fx(&w, 0).0.freed);
    // Over air (three layers up in the test world) it is freed at once, though
    // the rest of the code still runs on the record.
    assert_eq!(FLOOR, 5);
    let mut w = flat(vec![]);
    lit(&mut w, 0x07, 128 * 4, 0, 0);
    w.update_effects();
    let (t, x) = fx(&w, 0);
    assert_eq!((t.freed, t.state, x.count), (true, 0x08, 41));
    assert_eq!(w.grid_mismatches(), 0);
}

/// People: 0 the maker (an agent), 1 an agent of the maker's group of eight
/// records, 2 an agent of another group, 3 someone led by 1, 4 a bystander,
/// 5 a bystander who is down. All stand at P.
fn crowd() -> World {
    let mut people: Vec<Thing> = (0..6).map(|i| ped(i, P)).collect();
    let leader = people[1].ptr;
    for (i, t) in people.iter_mut().enumerate() {
        if let Body::Ped(p) = &mut t.body {
            p.kind = if i < 3 { kind::AGENT } else { 1 };
            p.leader = if i == 3 { leader } else { 0 };
        }
    }
    people[5].flags |= flag::DOWN;
    flat(people)
}

#[test]
fn fire_spares_its_makers_side() {
    // The test pointers are 0x100 apart, so (ptr - 2) / 0x2E0 puts people 0 and 1
    // in group 0 and 2, 3, 4 in group 1.
    let mut w = crowd();
    let maker = w.things[0].ptr;
    lit(&mut w, 0x08, 128, maker, 5);
    w.update_effects();
    let got: Vec<(u16, u16)> = (0..6).map(|i| event(&w, i)).collect();
    assert_eq!(
        got,
        [(0, 0), (0, 0), (8, maker), (0, 0), (8, maker), (0, 0)]
    );
    assert_eq!((fx(&w, 0).1.count, w.stray_makers()), (4, 0));
    // A fire nobody made: nobody is spared but the one who is down, no attacker
    // is recorded, and for the people the leader rule is asked about (3: led)
    // the maker's own leader cannot be read.
    let mut w = crowd();
    lit(&mut w, 0x08, 128, 0, 5);
    w.update_effects();
    let got: Vec<u16> = (0..6).map(|i| event(&w, i).0).collect();
    // Maker pointer 0: by address its group is 0, so agents 0 and 1 are still spared.
    assert_eq!(got, [0, 0, 8, 8, 8, 0]);
    assert!((0..6).all(|i| event(&w, i).1 == 0));
    assert_eq!(w.stray_makers(), 3);
}

#[test]
fn a_blast_hits_everyone_in_reach_and_makes_smoke() {
    // State 0x0D: boxes centred 0x80 either side, 0x100 wide: reach 0x100 + a person's 0x20.
    let mut near = ped(0, (P.0 - 0x100, P.1 + 0x80));
    let far = ped(1, (P.0 + 0x121, P.1));
    let maker = ped(2, (P.0 + 0x120, P.1 - 0x60));
    if let Body::Ped(p) = &mut near.body {
        p.kind = kind::AGENT;
    }
    let mut w = flat(vec![near, far, maker]);
    let m = w.things[2].ptr;
    lit(&mut w, 0x0D, 128, m, 0);
    w.update_effects();
    // Bit 7: sides do not count, the maker is hit too.
    assert_eq!(
        [event(&w, 0), event(&w, 1), event(&w, 2)],
        [(0x80, m), (0, 0), (0x80, m)]
    );
    // The blast went on to 0x0E in the same tick, and its animation (one frame
    // in the test world) ended: 0x0F.
    assert_eq!((fx(&w, 0).0.state, fx(&w, 0).0.anim), (0x0F, 0x186));
    // Smoke: Rng(0) draws 4 (y) and 207 (x) of 255, less 128; 128 above. All 127
    // free records of the first 128 are taken by the first of the ten lots, and
    // being later in the table they had their first tick already: wind (6, 14), up 0x30.
    for n in 1..128 {
        let (t, x) = fx(&w, n);
        assert_eq!(
            (t.state, t.x, t.y, t.z, x.owner, x.count),
            (
                0x2A,
                P.0 + 207 - 128 + 6,
                P.1 + 4 - 128 + 14,
                128 + 0x80 + 0x30,
                m,
                1
            )
        );
    }
    assert!((128..256).all(|n| fx(&w, n).0.freed));
    // The other nine lots still drew their 18 numbers: 20 draws in all.
    let mut r = crate::rng::Rng(0);
    (0..20).for_each(|_| {
        r.below(0xFF);
    });
    assert_eq!(w.rng.0, r.0);
    w.update_effects();
    assert!(fx(&w, 0).0.freed);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn the_big_and_small_blasts() {
    // 0x0A: boxes centred -0x180, -0x80, +0x80, +0x180: reach 0x200 + 0x20.
    let mut w = flat(vec![ped(0, (P.0 + 0x220, P.1)), ped(1, (P.0 + 0x221, P.1))]);
    lit(&mut w, 0x0A, 128, 0, 0);
    w.update_effects();
    assert_eq!((event(&w, 0).0, event(&w, 1).0), (0x80, 0));
    assert_eq!((fx(&w, 0).0.state, fx(&w, 0).0.anim), (0x0C, 0x186));
    assert!(!fx(&w, 1).0.freed);
    // 0x10: one box on the spot: reach 0x80 + 0x20; no smoke; 0x11 then 0x12.
    let mut w = flat(vec![ped(0, (P.0 + 0xA0, P.1)), ped(1, (P.0 + 0xA1, P.1))]);
    lit(&mut w, 0x10, 128, 0, 0);
    w.update_effects();
    assert_eq!((event(&w, 0).0, event(&w, 1).0), (0x80, 0));
    assert_eq!((fx(&w, 0).0.state, fx(&w, 0).0.anim), (0x12, 0x186));
    assert!(fx(&w, 1).0.freed);
    w.update_effects();
    assert!(fx(&w, 0).0.freed);
}

#[test]
fn the_simple_states() {
    let mut w = flat(vec![]);
    for (n, state) in [0x03, 0x1F, 0x20, 0x31, 0x33, 0x13].into_iter().enumerate() {
        assert_eq!(lit(&mut w, state, 128, 0, 0), w.effects.start + n);
    }
    w.update_effects();
    let now: Vec<(u8, bool, Status)> = (0..6)
        .map(|n| (fx(&w, n).0.state, fx(&w, n).0.freed, fx(&w, n).1.status))
        .collect();
    assert_eq!(
        now,
        [
            (0x03, false, Status::Ok),
            (0x1F, true, Status::Ok),
            (0x21, false, Status::Ok),
            (0x31, true, Status::Ok),
            (0x33, true, Status::Ok),
            (0x13, false, Status::Ok),
        ]
    );
    assert_eq!(fx(&w, 2).0.anim, 0x17F);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_blast_at_the_far_edge_hangs_the_original() {
    // x + 0x280 (big) or x + 0x180 (vehicle) beyond 0x7FFF: the box loop cannot end.
    for (state, x, hangs) in [
        (0x0A, 0x7D7F, false),
        (0x0A, 0x7D80, true),
        (0x0D, 0x7E7F, false),
        (0x0D, 0x7E80, true),
    ] {
        let mut w = flat(vec![]);
        let e = w.make_effect((x, 0x2080, 128)).unwrap();
        w.things[e].state = state;
        w.update_effects();
        let want = if hangs {
            Status::Stopped(Why::Hang)
        } else {
            Status::Ok
        };
        assert_eq!(fx(&w, 0).1.status, want, "state {state:#x} at {x:#x}");
    }
}

#[test]
fn level_pull() {
    use crate::testing::level;
    // level(now, aim): at rest 0; aim above: n * d / (255 - now); below: n * d / now, toward zero.
    assert_eq!(level(0x80, 0x80).pull(15), 0);
    assert_eq!(level(0x80, 0xFF).pull(15), 15);
    assert_eq!(level(0x80, 0xC0).pull(15), 15 * 64 / 127);
    assert_eq!(level(0x80, 0x00).pull(15), -15);
    assert_eq!(level(0x80, 0x40).pull(15), -7);
}

#[test]
fn the_persuading_effect_reaches_by_its_makers_level() {
    // The maker (person 0, far off) has `level` in bits 11–12 of +0x3C. The
    // effect gives event bit 10 in boxes of 256: one at its place, or 2, 3,
    // 4 each way, 256 apart, about it. A person is 32 wide each way, so one
    // box reaches 160, and each level 128 more.
    let reached = |level: u16| {
        let offsets = [160, 161, 288, 289, 416, 417, 544, 545];
        let mut people = vec![ped(0, (0x6080, 0x6080))];
        people.extend((0..8).map(|n| ped(4 + n, (P.0 + offsets[n], P.1))));
        let mut w = flat(people);
        w.ped_mut(0).mods = level << 11;
        let maker = w.things[0].ptr;
        let e = lit(&mut w, 0x32, 128, maker, 0);
        w.update_effects();
        assert_eq!(
            (w.things[e].state, w.things[e].flags & flag::OUT),
            (0x33, flag::OUT)
        );
        let got: Vec<bool> = (1..9).map(|i| event(&w, i) == (0x400, maker)).collect();
        assert!((1..9).all(|i| got[i - 1] || event(&w, i) == (0, 0)));
        // Gone on the next tick.
        w.update_effects();
        assert!(w.things[e].freed);
        got.iter().filter(|&&hit| hit).count()
    };
    assert_eq!(reached(0), 1);
    assert_eq!(reached(1), 3);
    assert_eq!(reached(2), 5);
    assert_eq!(reached(3), 7);
    // The same across y: level 1 makes 2 × 2 boxes.
    let mut w = flat(vec![
        ped(0, (0x6080, 0x6080)),
        ped(4, (P.0 + 288, P.1 - 288)),
        ped(5, (P.0 - 288, P.1 + 289)),
    ]);
    w.ped_mut(0).mods = 1 << 11;
    let maker = w.things[0].ptr;
    lit(&mut w, 0x32, 128, maker, 0);
    w.update_effects();
    assert_eq!((event(&w, 1).0, event(&w, 2).0), (0x400, 0));
    // A maker that is no person cannot be read.
    let mut w = flat(vec![ped(0, P)]);
    let e = lit(&mut w, 0x32, 128, 0x7777, 0);
    w.update_effects();
    assert_eq!(fx(&w, 0).1.status, Status::Stopped(Why::Object(0x7777)));
    assert_eq!(w.things[e].state, 0x32);
}

/// The places of effects `from..to` (slots), with their states.
fn made(w: &World, slots: std::ops::Range<usize>) -> Vec<(i16, i16, u8)> {
    slots
        .map(|n| (fx(w, n).0.x, fx(w, n).0.y, fx(w, n).0.state))
        .collect()
}

#[test]
fn a_rocket_flies_six_steps_a_tick_and_leaves_puffs() {
    // Heading 0x40 (sin 256: all of a step along x), pitch 0, count 7.
    // Rng(0) gives for the steps (draw % 0x17 + 0x78): 129, 129, 126, 128,
    // 141, 136 — x = 0x2080 + 129 = 8449, 8578, 8704, 8832, 8973, 9109.
    let mut w = flat(vec![]);
    let e = lit(&mut w, 0x2C, 128, 0x1234, 7);
    w.things[e].facing = 0x40;
    w.update_effects();
    let (t, x) = fx(&w, 0);
    assert_eq!((t.state, t.x, t.y, t.z, x.count), (0x2D, 9109, P.1, 128, 1));
    assert_ne!(t.flags & flag::OUT, 0);
    // A puff at each point, in the next records; each ran in the same tick
    // (0x2F, then 0x30) and drifted back by draw % 0x1E + 0x64: 107, 114,
    // 117, 108, 113, 108. The test world's animations end at their first
    // frame, so each is already at 0x31 with flag bit 0 set.
    assert_eq!(
        made(&w, 1..7),
        [
            (8449 - 107, P.1, 0x31),
            (8578 - 114, P.1, 0x31),
            (8704 - 117, P.1, 0x31),
            (8832 - 108, P.1, 0x31),
            (8973 - 113, P.1, 0x31),
            (9109 - 108, P.1, 0x31),
        ]
    );
    assert!((1..7).all(|n| fx(&w, n).0.flags & flag::OUT != 0));
    assert!((1..7).all(|n| fx(&w, n).1.owner == 0x1234
        && fx(&w, n).0.facing == 0x40
        && fx(&w, n).0.anim == 0xF4));
    assert!(fx(&w, 7).0.freed);
    // Next tick: count 1 → 0 → -1 is two more steps (128 and 121: the rocket
    // comes before the puffs, which are freed in this tick), then the next state.
    w.update_effects();
    let (t, x) = fx(&w, 0);
    assert_eq!((t.state, t.x, x.count), (0x2E, 9109 + 128 + 121, -1));
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_rocket_stops_at_what_it_hits_and_bursts() {
    // Steps 129 and 129: at x = P + 129 a person at P + 256 is 127 away
    // (reach: half the box, 64, + 32); at P + 258 it is hit.
    let mut w = flat(vec![ped(0, (P.0 + 0x100, P.1)), ped(1, (0x4080, 0x4080))]);
    let maker = w.things[1].ptr;
    let e = lit(&mut w, 0x2C, 128, maker, 30);
    w.things[e].facing = 0x40;
    w.update_effects();
    let (t, x) = fx(&w, 0);
    assert_eq!((t.state, t.x, t.y, x.count), (0x2E, P.0 + 258, P.1, -1));
    // No event bit goes with it: a point of health, the attacker, the heading.
    let p = w.ped(0);
    assert_eq!(
        (p.event, p.health, p.attacker, p.saved_facing),
        (0, 7, maker, 0x40)
    );
    // One puff, from the first step (drifted back 121 by the third draw).
    assert_eq!(made(&w, 1..2), [(P.0 + 129 - 121, P.1, 0x31)]);
    assert!(fx(&w, 2).0.freed);
    // The burst: a big blast from the next tick on, where it stopped.
    w.update_effects();
    let t = fx(&w, 0).0;
    assert_eq!((t.state, t.x, t.flags & flag::OUT), (0x0A, P.0 + 258, 0));
}

#[test]
fn a_burst_throws_sixteen_fires() {
    // 0x2E at P with Rng(0). For each fire four draws: a heading (% 0xFF) and a
    // distance (% 0x1B8) for x = P + (distance * sin >> 8), then the same for
    // y with the cosine. Worked through the table at 0x5AB60:
    let want: [(i16, i16); 16] = [
        (8322, 8108),
        (8399, 8422),
        (8564, 8460),
        (8215, 8282),
        (8303, 7936),
        (8140, 8272),
        (8265, 8284),
        (8132, 8322),
        (8325, 8339),
        (8289, 8326),
        (8574, 8216),
        (8560, 8077),
        (7931, 8140),
        (8019, 8316),
        (8631, 8517),
        (8390, 8339),
    ];
    let mut w = flat(vec![]);
    let e = lit(&mut w, 0x2E, 128, 0x1234, -1);
    w.things[e].flags |= flag::OUT;
    w.update_effects();
    let t = fx(&w, 0).0;
    assert_eq!((t.state, t.flags & flag::OUT, t.freed), (0x0A, 0, false));
    // The fires are in the records after it, so they start burning (7 → 8)
    // in the same tick.
    let fires: Vec<(i16, i16, u8)> = want.iter().map(|&(x, y)| (x, y, 0x08)).collect();
    assert_eq!(made(&w, 1..17), fires);
    assert!((1..17).all(|n| fx(&w, n).1.owner == 0x1234 && fx(&w, n).0.z == 128));
    assert!(fx(&w, 17).0.freed);
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_timer_weapon_goes_off_in_rings() {
    // 0x34 at P with Rng(0). Four vehicle blasts 128 away (sin, cos of 0, 64,
    // 128, 192); eight small blasts at 284 - draw % 64 (y first, then x) on
    // headings 0, 32, …; sixteen at 440 - draw on headings 0, 16, …; and of
    // thirty-two places at 596 - draw (heading k * 32 & 255) those where a
    // draw % 7 is 0: here k = 7, 14, 19, 26, 27.
    let want: [(i16, i16, u8); 33] = [
        (8320, 8448, 0x0D),
        (8448, 8320, 0x0D),
        (8320, 8192, 0x0D),
        (8192, 8320, 0x0D),
        (8320, 8573, 0x10),
        (8478, 8477, 0x10),
        (8578, 8320, 0x10),
        (8481, 8159, 0x10),
        (8320, 8059, 0x10),
        (8155, 8156, 0x10),
        (8054, 8320, 0x10),
        (8153, 8486, 0x10),
        (8320, 8745, 0x10),
        (8470, 8684, 0x10),
        (8624, 8623, 0x10),
        (8688, 8471, 0x10),
        (8754, 8320, 0x10),
        (8692, 8167, 0x10),
        (8629, 8011, 0x10),
        (8474, 7944, 0x10),
        (8320, 7943, 0x10),
        (8163, 7941, 0x10),
        (8049, 8050, 0x10),
        (7936, 8162, 0x10),
        (7934, 8320, 0x10),
        (7932, 8478, 0x10),
        (8044, 8595, 0x10),
        (8159, 8709, 0x10),
        (7925, 8713, 0x10),
        (7785, 8320, 0x10),
        (8725, 7914, 0x10),
        (8871, 8320, 0x10),
        (8734, 7906, 0x10),
    ];
    let mut w = flat(vec![]);
    lit(&mut w, 0x34, 128, 0x1234, 0);
    w.update_effects();
    // They ran in the same tick: 0x0D → 0x0E and 0x10 → 0x11, and with the
    // test world's one-frame animations on to 0x0F and 0x12.
    let after: Vec<(i16, i16, u8)> = want
        .iter()
        .map(|&(x, y, s)| (x, y, if s == 0x0D { 0x0F } else { 0x12 }))
        .collect();
    assert_eq!(made(&w, 1..34), after);
    assert!((1..34).all(|n| fx(&w, n).1.owner == 0x1234 && fx(&w, n).0.z == 128));
    // Its own record was freed — and taken again by the first smoke of the
    // first vehicle blast, which has not run yet.
    assert_eq!((fx(&w, 0).0.state, fx(&w, 0).0.freed), (0x29, false));
    assert_eq!(w.grid_mismatches(), 0);
}

#[test]
fn a_fire_that_went_out_spares_nobody() {
    // Over air a new fire is freed and still burns once: with its type byte
    // gone it has no maker — the maker's own side is hit, nobody is blamed.
    let mut w = crowd();
    for i in 0..6 {
        w.things[i].z = 128 * 4;
    }
    let maker = w.things[0].ptr;
    lit(&mut w, 0x07, 128 * 4, maker, 0);
    w.update_effects();
    assert!(fx(&w, 0).0.freed);
    let got: Vec<(u16, u16)> = (0..6).map(|i| event(&w, i)).collect();
    assert_eq!(got, [(8, 0), (8, 0), (8, 0), (8, 0), (8, 0), (0, 0)]);
    // On the ground the same fire spares the maker and the maker's side.
    let mut w = crowd();
    lit(&mut w, 0x07, 128, maker, 0);
    w.update_effects();
    let got: Vec<u16> = (0..6).map(|i| event(&w, i).0).collect();
    assert_eq!(got, [0, 0, 8, 0, 8, 0]);
}
