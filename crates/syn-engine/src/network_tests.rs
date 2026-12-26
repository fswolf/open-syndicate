//! Expectations worked out by hand from the routines `network` names.

use crate::{
    ending::bit,
    network::{Company, Sent},
    newgame::NewGame,
    orders::Order,
    orders_tests::{gun, gun_at, man, person},
    testing::flat,
    thing::{flag, kind, Body, Thing},
    words::Raid,
    World,
};

/// Two companies of a new game in a world that has records 0 to 23.
fn two() -> World {
    let mut w = flat((0..24).map(|n| man(n, 2)).collect());
    let company = Company {
        roster: NewGame::first().rosters[0],
        money: 100_000,
    };
    w.begin_network(90, &[company.clone(), company]);
    w
}

#[test]
fn both_teams_are_put_in_and_the_other_places_emptied() {
    let w = two();
    for n in 0..24 {
        let t = w.things[w.person(n).unwrap()];
        let p = t.ped().unwrap();
        let (taken, player) = (n % 8 < 4 && n < 16, n < 16);
        assert_eq!(t.flags & flag::OUT == 0, taken, "{n}");
        assert_eq!(p.kind & kind::IN_TEAM != 0, taken, "{n}");
        if player && !taken {
            assert_eq!((p.kind, t.state), (0, 0x1A), "{n}");
        }
    }
    // The four in the quarters of the tile the player's fifth record is on:
    // record 12 stands at 0x4C80.
    let at = |n: usize| {
        let t = &w.things[w.person(8 + n).unwrap()];
        (t.x, t.y)
    };
    assert_eq!(
        [0, 1, 2, 3].map(at),
        [
            (0x4C40, 0x4040),
            (0x4C40, 0x40C0),
            (0x4CC0, 0x4040),
            (0x4CC0, 0x40C0)
        ]
    );
}

#[test]
fn who_leaves_is_taken_off_the_streets_and_only_once() {
    let mut w = two();
    w.player_leaves(1);
    for n in 8..12 {
        let t = w.things[w.person(n).unwrap()];
        assert_eq!(t.flags & 0x101, 0x101);
        assert_eq!((t.state, t.ped().unwrap().kind), (0x1A, 2));
    }
    assert_eq!(w.network.as_ref().unwrap().here[..3], [true, false, false]);
    let was = w.digest();
    w.player_leaves(1);
    w.player_leaves(7);
    assert_eq!(w.digest(), was);
}

#[test]
fn the_first_agent_killed_wins_and_four_dead_lose() {
    let mut w = two();
    w.judge();
    assert_eq!(w.ending.flags, bit::RUNNING);
    w.tallies.enemies = 1;
    w.judge();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::DONE);
    // Won stays won, and nothing ends it but a key.
    (0..4).for_each(|i| w.things[i].flags |= flag::DOWN);
    w.ending.clock += 10_000;
    w.judge();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::DONE);

    let mut w = two();
    (0..4).for_each(|i| w.things[i].flags |= flag::DOWN);
    w.tallies.enemies = 1;
    w.judge();
    assert_eq!(w.ending.flags, bit::RUNNING | bit::FAILED);
}

#[test]
fn leaving_undecided_counts_as_won_and_kills_are_paid() {
    let mut w = two();
    let mut roster = NewGame::first().rosters[0];
    let mut money = 500;
    w.tallies.enemies = 3;
    w.ending.flags = bit::LEFT;
    w.debrief_network(&mut roster, &mut money);
    assert_eq!((w.ending.flags, money), (bit::DONE, 30_500));
}

#[test]
fn the_scanner_runs_down_in_hand_and_shows_the_others() {
    let mut things: Vec<Thing> = (0..16).map(|n| man(n, 0x402)).collect();
    if let Body::Ped(p) = &mut things[8].body {
        (p.in_hand, p.weapon) = (gun_at(0), gun_at(0));
    }
    things.push(gun(0, 0x0A, 8));
    let mut w = flat(things);
    if let Body::Weapon(g) = &mut w.things[16].body {
        (g.holder, g.ammo) = (person(8), 8);
    }
    w.begin_network(90, &[]);
    w.ending.local = 1;
    let left = |w: &World| match w.things[16].body {
        Body::Weapon(g) => g.ammo,
        _ => unreachable!(),
    };
    // Beat 0: one gone and one back; then one gone in each of three.
    let seen: Vec<_> = (0..5)
        .map(|_| {
            w.update_weapons();
            (left(&w), w.network.as_ref().unwrap().sight)
        })
        .collect();
    assert_eq!(seen, [(8, 10), (7, 10), (6, 8), (5, 7), (5, 6)]);
    // Another player's scanner tells the local one nothing.
    w.ending.local = 0;
    w.update_weapons();
    assert_eq!(w.network.as_ref().unwrap().sight, -1);
}

/// The raid of player 1, on a machine whose own player is `local`.
fn raided(local: usize, purse: u32) -> World {
    let mut things: Vec<Thing> = (0..16).map(|n| man(n, 0x402)).collect();
    things.push(gun(0, 2, 5));
    let mut w = flat(things);
    w.set_edition(crate::Edition::Revolt);
    w.ending.local = local;
    let company = Company {
        roster: [crate::newgame::Recruit::NOBODY; 18],
        money: 120_000,
    };
    w.begin_network(90, &[company.clone(), company]);
    // (Nobody was put in: the team again, one of them with the raid. What lay
    // about as a pistol was made an Uzi: `mend`.)
    w.things[16].state = 2;
    for n in 8..12 {
        w.things[n] = man(n, 0x402);
    }
    if let Body::Ped(p) = &mut w.things[8].body {
        (p.in_hand, p.weapon) = (gun_at(0), gun_at(0));
    }
    if let Body::Weapon(g) = &mut w.things[16].body {
        g.holder = person(8);
    }
    let order = Order {
        code: 0x28,
        a: 0x2000,
        b: 0x2000,
        c: 0x80,
    };
    w.order_sent(1, Sent { order, purse });
    w
}

#[test]
fn a_raid_is_paid_by_who_calls_it_on_every_machine() {
    let (theirs, ours) = (raided(0, 110_000), raided(1, 110_000));
    // The money is what the order says it was; the raid is over both.
    for w in [&theirs, &ours] {
        assert_eq!(w.network.as_ref().unwrap().money[..2], [120_000, 60_000]);
    }
    assert_eq!(theirs.digest(), ours.digest());
    // Only who called it is told.
    assert_eq!(theirs.words.raid.1, Raid::None);
    assert_eq!(ours.words.raid.1, Raid::Coming);
    // Without the money there is none.
    let (theirs, ours) = (raided(0, 0), raided(1, 0));
    assert_eq!(theirs.digest(), ours.digest());
    assert_eq!(theirs.network.as_ref().unwrap().money[1], 0);
    assert_eq!(ours.words.raid.1, Raid::Unpaid);
    // Two called on a slow line, both orders made with the whole sum there: both paid.
    let mut w = raided(0, 120_000);
    let again = Order {
        code: 0x28,
        a: 0x2000,
        b: 0x2000,
        c: 0x80,
    };
    let sent = |purse| Sent {
        order: again,
        purse,
    };
    w.order_sent(1, sent(120_000));
    assert_eq!(w.network.as_ref().unwrap().money[1], 20_000);
    w.order_sent(1, sent(120_000));
    assert_eq!(w.network.as_ref().unwrap().money[1], 20_000);
}
