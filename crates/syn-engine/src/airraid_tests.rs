//! *American Revolt* in the engine: the air raid, the clone shield, and the
//! words and orders that go with them. Expectations by hand from AR 0x1E9A0,
//! AR 0x1FD96 on, AR 0x26BE7, AR 0x3CA9A and AR 0x2E844.

use crate::{
    edition::Edition,
    orders::{Order, Player},
    orders_tests::{gun, gun_at, man, person},
    panel::Draw,
    testing::flat,
    thing::{flag, Body},
    words::Raid,
    World,
};

/// Two agents of the player's, each with the weapon given; the first has it
/// in hand. Money as given.
fn raiders(kinds: [u8; 2], money: u32) -> World {
    let mut things = vec![man(0, 0x0402), man(1, 0x0402)];
    for (k, kind) in kinds.into_iter().enumerate() {
        if let Body::Ped(p) = &mut things[k].body {
            (p.weapon, p.in_hand) = (gun_at(k), gun_at(k));
        }
        let mut g = gun(k, kind, 5);
        if let Body::Weapon(w) = &mut g.body {
            w.holder = person(k);
        }
        things.push(g);
    }
    let mut w = flat(things);
    w.set_edition(Edition::Revolt);
    w.players[0] = Player {
        first: 0,
        selected: 0,
    };
    let mut c = crate::calendar_tests::world();
    c.money = money;
    w.calendar = Some(c);
    w
}

fn money(w: &World) -> u32 {
    w.calendar.as_ref().unwrap().money
}

/// The states of the effects there are, least first.
fn states(w: &World) -> Vec<u8> {
    let live = w.effects.clone().filter(|&e| !w.things[e].freed);
    let mut s: Vec<u8> = live.map(|e| w.things[e].state).collect();
    s.sort();
    s
}

const POINT: (i16, i16) = (0x3000, 0x2000);

fn shoot(code: u8) -> Order {
    Order {
        code,
        a: POINT.0 as u16,
        b: POINT.1 as u16,
        c: 0x80,
    }
}

#[test]
fn a_raid_costs_fifty_thousand() {
    let mut w = raiders([2, 6], 60_000);
    w.order(0, shoot(8));
    assert_eq!(money(&w), 10_000);
    assert_eq!(w.words.raid, (0xA8, Raid::Coming));
    assert_eq!(states(&w), [0x3C; 5]);
    // 168 / 17 = 9; the time runs on by itself.
    assert_eq!(&w.words.raid_line().unwrap(), b"  AIR RAID T-9  ");
    w.words.raid.0 = 17;
    assert_eq!(&w.words.raid_line().unwrap(), b"  AIR RAID T-1  ");
    assert_eq!(&w.words.raid_line().unwrap(), b"  AIR RAID T-0  ");
    w.words.raid.0 = 0;
    assert_eq!((w.words.raid_line(), w.words.raid.1), (None, Raid::None));
    // Not enough for another.
    w.order(0, shoot(8));
    assert_eq!((money(&w), states(&w).len()), (10_000, 5));
    assert_eq!(w.words.raid, (0x32, Raid::Unpaid));
    assert_eq!(&w.words.raid_line().unwrap(), b"  NEED 50,000   ");
    // In *Syndicate* type 2 is a pistol.
    let mut w = raiders([2, 6], 60_000);
    w.set_edition(Edition::Syndicate);
    w.order(0, shoot(8));
    assert_eq!((money(&w), states(&w).len()), (60_000, 0));
    assert_eq!(w.things[0].state, 0x2B);
}

#[test]
fn a_group_calls_one_raid_and_the_rest_shoot() {
    let mut w = raiders([2, 6], 0);
    w.calendar.as_mut().unwrap().money = 120_000;
    // The money is what it was when the pass began.
    w.purse = 110_000;
    w.order(0, shoot(0x28));
    assert_eq!((money(&w), states(&w)), (60_000, vec![0x3C; 5]));
    assert_eq!((w.things[0].state, w.things[1].state), (0, 0x2B));
    // Two with a raid in hand: one raid. The second is not one to shoot
    // with, but the order is given all the same.
    let mut w = raiders([2, 2], 200_000);
    w.purse = 200_000;
    w.order(0, shoot(0x28));
    assert_eq!((money(&w), states(&w).len()), (150_000, 5));
    // A second raid while the first is being announced: the order says 0.
    w.purse = 0;
    w.order(0, shoot(0x28));
    assert_eq!((money(&w), states(&w).len()), (0, 5));
    assert_eq!(w.words.raid, (0x32, Raid::Unpaid));
}

/// 129 passes on the way, 65 in, 33 over the point, 65 out.
#[test]
fn the_planes_come_over_the_point_and_go() {
    let mut w = raiders([2, 6], 60_000);
    w.call_raid(POINT);
    let planes = |w: &World| -> Vec<(i16, i16, u8)> {
        let of = |e| w.things[e as usize];
        let live = w.effects.clone().map(|e| of(e as u32));
        live.filter(|t| !t.freed && (0x3C..=0x41).contains(&t.state))
            .map(|t| (t.x, t.y, t.state))
            .collect()
    };
    let start = planes(&w);
    // 10240 back from the point along the heading, on a map quarter that
    // makes the heading 0x80 to 0xC0; the first is the middle one.
    let (x, y) = (start[0].0 as f64 - 12288.0, start[0].1 as f64 - 8192.0);
    assert!((x.hypot(y) - 10240.0).abs() < 90.0, "{start:?}");
    let (mut bombs, mut seen) = (0, vec![0x3C]);
    let mut nearest = f64::MAX;
    for _ in 0..400 {
        let before = states(&w).iter().filter(|&&s| s == 0x45).count();
        assert_eq!(before, 0);
        w.tick();
        let p = planes(&w);
        if let Some(&(x, y, s)) = p.first() {
            if seen.last() != Some(&s) {
                seen.push(s);
            }
            nearest = nearest.min((x as f64 - 12288.0).hypot(y as f64 - 8192.0));
        }
        bombs = bombs.max(
            states(&w)
                .iter()
                .filter(|&&s| (0x45..=0x47).contains(&s))
                .count(),
        );
    }
    assert_eq!(seen, [0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41]);
    // (The heading worked out again is up to one step of 256 off, 251 at this
    // distance; a pass is 128.)
    assert!(nearest < 400.0, "{nearest}");
    assert!(bombs >= 5, "{bombs}");
    assert!(planes(&w).is_empty());
    assert!(w.sounds.cut);
}

#[test]
fn a_clone_shield_hides_who_holds_it_and_runs_down() {
    let mut w = raiders([0x0D, 6], 0);
    if let Body::Ped(p) = &mut w.things[0].body {
        p.base_anim = 1;
    }
    w.tick();
    assert!(w.things[0].flags & flag::CLONE != 0);
    assert_ne!(w.ped(0).base_anim, 1);
    assert!(w.things[1].flags & flag::CLONE == 0);
}

#[test]
fn the_planes_are_on_the_scanner() {
    let mut w = raiders([2, 6], 0);
    let (x, y) = (w.things[0].x, w.things[0].y);
    let e = w.make_effect((x + 0x400, y, 0x700)).unwrap();
    (w.things[e].state, w.things[e].facing) = (0x3E, 0x40);
    let (mut ui, _) = crate::command::Ui::begin(&w);
    let lines: Vec<_> = w
        .scan(&mut ui)
        .into_iter()
        .filter_map(|d| match d {
            Draw::Line { from, to, colour } => Some((from, to, colour)),
            _ => None,
        })
        .collect();
    // At scale 8, 4 tiles east: (64 + 32, 64). Heading east (sin 64 = 256,
    // cos 64 = 0): the nose 4 on; the others 5 at 0x40 -+ 0x60 — 0xE0 and
    // 0xA0, whose sines are both -181 (of 256: 5 x -181 >> 8 = -4), and
    // whose cosines are 181 (3) and -181 (-4).
    let (nose, left, right) = ((100, 64), (92, 67), (92, 60));
    let c = 0xC;
    assert_eq!(lines, [(nose, left, c), (left, right, c), (nose, right, c)]);
}

#[test]
fn the_cheat_puts_agents_down_where_they_are_told() {
    let at = |w: &World, i: usize| (w.things[i].x, w.things[i].y, w.things[i].z);
    let put = |code: u8, x: i16, y: i16| Order {
        code,
        a: x as u16,
        b: y as u16,
        // (AR 0x2A550 keeps 13 bits.)
        c: 0x2100,
    };
    // Nobody in the record after the team's: it is only the place that counts.
    let mut w = raiders([2, 2], 0);
    let other = at(&w, 1);
    w.order(0, put(0x1B, 0x3012, 0x2034));
    assert_eq!((at(&w, 0), at(&w, 1)), ((0x3012, 0x2034, 0x100), other));
    w.order(0, put(0x1B, 0x7F10, 0x0010));
    assert_eq!(at(&w, 0), (0x0200, 0x5E00, 0x100));
    // The team, in the tile's corner of the first agent's place in it (1).
    w.brain.rosters[0][0].place = 1;
    w.order(0, put(0x3B, 0x3012, 0x2034));
    assert_eq!([0, 1].map(|i| at(&w, i)), [(0x3040, 0x2040, 0x100); 2]);
    // Someone in that record goes along.
    let mut w = flat((0..5).map(|n| man(n, 0x0402)).collect());
    w.set_edition(Edition::Revolt);
    w.players[0] = Player {
        first: 0,
        selected: 2,
    };
    w.order(0, put(0x1B, 0x3012, 0x2034));
    assert_eq!([2, 4].map(|i| at(&w, i)), [(0x3012, 0x2034, 0x100); 2]);
    assert_ne!(at(&w, 0), at(&w, 2));
}
