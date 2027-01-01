use crate::{
    ahead::fair,
    network::{Event, Sent},
    orders::Order,
    orders_tests::man,
    testing::flat,
    World,
};

/// The team in records 0 to 3 and somebody of no team, two players, the first of them here.
fn world() -> World {
    let mut w = flat(
        (0..5)
            .map(|n| man(n, if n < 4 { 0x402 } else { 1 }))
            .collect(),
    );
    w.begin_together(2, 0);
    w
}

fn to(code: u8, a: u16) -> Sent {
    let order = Order {
        code,
        a,
        ..Order::default()
    };
    Sent { order, purse: 0 }
}

/// The second agent's first level drawn to the middle.
fn level() -> Sent {
    let order = Order {
        code: 0x0C,
        a: 1,
        b: 0x80,
        ..Order::default()
    };
    Sent { order, purse: 0 }
}

fn aim(w: &World) -> u8 {
    w.ped(1).levels[0].aim
}

fn back(w: &mut World, n: u8, sent: Sent) {
    w.take_turn(&[Event::Order(n, sent)]);
}

/// The mission itself: what all machines compare, and who is selected in it.
fn itself(w: &World) -> (u32, i8) {
    (w.digest(), w.together.unwrap().selected[0])
}

#[test]
fn an_order_on_its_way_is_seen_done_and_the_mission_is_as_it_was() {
    let mut w = world();
    assert!(w.foreseen().is_none());
    let before = itself(&w);
    // The second agent, and a level of it.
    let was = aim(&w);
    assert!(was != 0x80);
    w.given(to(6, 1));
    w.given(level());
    let seen = w.foreseen().unwrap();
    assert_eq!(seen.together.unwrap().selected[0], 1);
    assert_eq!(aim(&seen), 0x80);
    assert!(seen.ahead.selected().is_none());
    // The screen is told of the agent already; the mission knows of nothing.
    assert_eq!((w.mine().selected, itself(&w)), (1, before));
    assert_eq!(aim(&w), was);
    // They come, each in its turn: what is left on its way is what is foreseen.
    back(&mut w, 0, to(6, 1));
    assert_eq!((w.mine().selected, itself(&w).1), (1, 1));
    assert_eq!(aim(&w.foreseen().unwrap()), 0x80);
    back(&mut w, 0, level());
    assert!(w.foreseen().is_none());
    assert_eq!(aim(&w), 0x80);
}

#[test]
fn the_last_agent_asked_for_is_the_one() {
    let mut w = world();
    [1, 0, 1].into_iter().for_each(|n| w.given(to(6, n)));
    for (n, now) in [(1, 1), (0, 0), (1, 1)] {
        assert_eq!(w.mine().selected, 1);
        back(&mut w, 0, to(6, n));
        assert_eq!(itself(&w).1, now);
    }
    assert_eq!(w.mine().selected, 1);
    // The group's order for it counts as well; the partner's is the partner's.
    w.given(to(0x26, 0));
    assert_eq!(w.mine().selected, 0);
    back(&mut w, 1, to(0x26, 0));
    assert!(w.foreseen().is_some());
    assert_eq!(w.together.unwrap().selected, [1, 2, 0, 0]);
}

#[test]
fn what_never_comes_back_is_forgotten() {
    let mut w = world();
    // A later one comes: those before it are lost.
    w.given(to(6, 1));
    w.given(level());
    w.given(to(0x0B, 0));
    assert!(!w.lost_orders());
    back(&mut w, 0, to(0x0B, 0));
    assert!(w.foreseen().is_none());
    assert_eq!(w.mine().selected, 0);
    assert!(w.lost_orders() && !w.lost_orders());
    // None comes: in time it is given up. (A line breaks and is mended.)
    w.given(to(6, 1));
    w.tick += 64;
    assert_eq!(w.foreseen().map(|s| s.mine().selected), Some(1));
    assert!(!w.lost_orders());
    w.tick += 1;
    assert!(w.foreseen().is_none());
    assert_eq!(w.mine().selected, 0);
    assert!(w.lost_orders());
    // Of two alike the first to come is the first that went.
    w.given(to(6, 1));
    w.given(to(6, 1));
    back(&mut w, 0, to(6, 1));
    assert!(w.foreseen().is_some());
    back(&mut w, 0, to(6, 1));
    assert!(w.foreseen().is_none());
    assert!(!w.lost_orders());
}

#[test]
fn a_match_goes_by_it_too() {
    let mut w = flat((0..5).map(|n| man(n, 0x402)).collect());
    let mut here = [false; crate::network::PLAYERS];
    here[..2].fill(true);
    w.network = Some(crate::network::Network {
        players: 2,
        here,
        money: [0; crate::network::PLAYERS],
        sight: -1,
    });
    w.given(to(6, 3));
    assert_eq!((w.mine().selected, w.players[0].selected), (3, 0));
    assert_eq!(w.foreseen().unwrap().players[0].selected, 3);
    back(&mut w, 0, to(6, 3));
    assert!(w.foreseen().is_none());
    assert_eq!(w.players[0].selected, 3);
}

#[test]
fn only_what_a_hand_orders_of_its_own_is_passed_on() {
    let all = |together| (0..=0xFFu8).filter(move |&c| fair(&to(c, 0), together));
    let codes: Vec<u8> = all(false).collect();
    // No cheats (0x15, 0x17, 0x1B), nor the orders of the game round the mission.
    for code in [
        0, 1, 2, 0x15, 0x17, 0x1A, 0x1B, 0x21, 0x22, 0x35, 0x37, 0x3B, 0x40,
    ] {
        assert!(!codes.contains(&code), "{code:#x}");
    }
    assert_eq!(codes.len(), 43);
    assert_eq!(all(true).count(), 44);
    assert!(fair(&to(2, 0), true));
    // An agent there is, and a level there can be.
    assert!(fair(&to(6, 3), false) && !fair(&to(6, 4), false));
    let level = |a, b| Sent {
        order: Order {
            code: 0x0C,
            a,
            b,
            c: 0,
        },
        purse: 0,
    };
    assert!(fair(&level(3, 0xFF), false));
    assert!(!fair(&level(4, 0), false) && !fair(&level(0, 0x100), false));
}
