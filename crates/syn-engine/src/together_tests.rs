use crate::{
    command::{Button, Input, Ui, AGENT_BOX, GROUP_BAR},
    ending::bit,
    network::{Event, Sent},
    orders::Order,
    orders_tests::{man, person},
    testing::flat,
    thing::flag,
    together::{hands, ENOUGH},
    World,
};

/// The team in records 0 to 3, or as many of them, and somebody of no team.
fn world(agents: usize, players: usize, you: usize) -> World {
    let mut w = flat(
        (0..5)
            .map(|n| man(n, if n < agents { 0x402 } else { 1 }))
            .collect(),
    );
    w.begin_together(players, you);
    w
}

fn owners(w: &World) -> [Option<u8>; 4] {
    w.together.unwrap().owner
}

fn walk(code: u8) -> Order {
    Order {
        code,
        a: 0x2000,
        b: 0x2000,
        c: 0,
    }
}

fn give(w: &mut World, n: u8, order: Order) {
    w.take_turn(&[Event::Order(n, Sent { order, purse: 0 })]);
}

/// Who of the first five walks.
fn walking(w: &World) -> Vec<usize> {
    (0..5).filter(|&i| w.things[i].state == 2).collect()
}

#[test]
fn the_agents_are_dealt_out_evenly_and_side_by_side() {
    let of = |agents, players| owners(&world(agents, players, 0));
    assert_eq!(of(4, 1), [Some(0); 4]);
    assert_eq!(of(4, 2), [Some(0), Some(0), Some(1), Some(1)]);
    assert_eq!(of(4, 3), [Some(0), Some(0), Some(1), Some(2)]);
    assert_eq!(of(4, 4), [Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(of(3, 2), [Some(0), Some(0), Some(1), None]);
    // Whoever stays at home, the others are whose they were; but nobody is without.
    let placed = |places: [usize; 4]| places.map(|p| p != 0);
    assert_eq!(hands(placed([1, 1, 0, 1]), 2, 1), placed([0, 0, 0, 1]));
    assert_eq!(hands(placed([0, 1, 1, 1]), 2, 0), placed([0, 1, 0, 0]));
    assert_eq!(hands(placed([1, 1, 0, 0]), 2, 0), placed([1, 0, 0, 0]));
    assert_eq!(hands(placed([1, 1, 0, 0]), 2, 1), placed([0, 1, 0, 0]));
    assert_eq!(hands(placed([0, 0, 1, 1]), 2, 0), placed([0, 0, 0, 1]));
    assert_eq!(hands(placed([1, 1, 1, 0]), 3, 2), placed([0, 1, 0, 0]));
    for players in 1..=4 {
        for team in 0..16 {
            let placed: [bool; 4] = std::array::from_fn(|k| team >> k & 1 != 0);
            let all: Vec<_> = (0..players).map(|n| hands(placed, players, n)).collect();
            // Every agent is somebody's, and nobody has none while another has two.
            for k in 0..4 {
                assert_eq!(all.iter().filter(|h| h[k]).count(), placed[k] as usize);
            }
            let of = all.iter().map(|h| h.iter().filter(|&&o| o).count());
            let (least, most) = (of.clone().min().unwrap(), of.max().unwrap());
            assert!(least > 0 || most < 2, "{placed:?} {players}");
        }
    }
    // One too few: somebody has nobody.
    assert_eq!(of(1, 2), [Some(0), None, None, None]);
    // Each begins with the first of its own selected.
    assert_eq!(world(4, 3, 2).together.unwrap().selected[..3], [0, 2, 3]);
    assert_eq!(world(4, 3, 2).mine().selected, 3);
}

#[test]
fn an_order_is_for_ones_own_agents_alone() {
    let mut w = world(4, 2, 0);
    // To the one selected: each player's own.
    give(&mut w, 1, walk(3));
    assert_eq!(walking(&w), [2]);
    give(&mut w, 0, walk(3));
    assert_eq!(walking(&w), [0, 2]);
    // To the group: the player's half of the team.
    let mut w = world(4, 2, 0);
    give(&mut w, 1, walk(0x23));
    assert_eq!(walking(&w), [2, 3]);
    // Another's agent is not selected, nor its levels set.
    let mut w = world(4, 2, 0);
    let set = |code, a, b| Order { code, a, b, c: 0 };
    give(&mut w, 1, set(6, 0, 0));
    assert_eq!(w.together.unwrap().selected[1], 2);
    give(&mut w, 1, set(6, 3, 0));
    assert_eq!(w.together.unwrap().selected[..2], [0, 3]);
    let aim = |w: &World, i: usize| w.ped(i).levels[0].aim;
    let was = aim(&w, 0);
    give(&mut w, 1, set(0x0C, 0, 0xEE));
    give(&mut w, 1, set(0x0C, 2, 0xEE));
    assert_eq!((aim(&w, 0), aim(&w, 2)), (was, 0xEE));
    // There is no player 2, and no player 9.
    let was = w.digest();
    give(&mut w, 2, walk(3));
    give(&mut w, 9, walk(3));
    assert_eq!(w.digest(), was);
}

#[test]
fn it_is_the_same_at_every_machine() {
    let (mut a, mut b) = (world(4, 2, 0), world(4, 2, 1));
    for w in [&mut a, &mut b] {
        give(w, 0, walk(3));
        give(w, 1, walk(0x23));
    }
    assert_eq!(a.digest(), b.digest());
    give(&mut a, 1, Order { a: 3, ..walk(6) });
    assert_ne!(a.digest(), b.digest());
}

#[test]
fn who_leaves_hands_the_agents_on() {
    let mut w = world(4, 3, 0);
    w.take_turn(&[Event::Left(1)]);
    // To who has the fewest: player 2 has one, player 0 two.
    assert_eq!(owners(&w), [Some(0), Some(0), Some(2), Some(2)]);
    assert!(w.ending.running());
    // Orders of one who has left are nobody's.
    give(&mut w, 1, walk(3));
    assert_eq!(walking(&w), []);
    // The dead do not count: player 0 has none on its feet.
    let mut w = world(4, 3, 0);
    (0..2).for_each(|i| w.things[i].flags |= flag::DOWN);
    w.take_turn(&[Event::Left(1), Event::Left(1)]);
    assert_eq!(owners(&w), [Some(0), Some(0), Some(0), Some(2)]);
    // The campaign's own player gone, there is no mission.
    w.take_turn(&[Event::Left(0)]);
    assert_eq!(w.ending.flags, bit::LEFT);
}

#[test]
fn undecided_only_the_first_can_end_it_for_all() {
    let mut w = world(4, 2, 1);
    give(&mut w, 1, ENOUGH);
    assert_eq!(w.ending.flags, bit::RUNNING);
    give(&mut w, 0, ENOUGH);
    assert_eq!(w.ending.flags, bit::LEFT);
}

#[test]
fn decided_it_goes_on_until_all_have_seen_enough() {
    for flags in [bit::DONE, bit::FAILED] {
        let begin = || {
            let mut w = world(4, 3, 1);
            w.ending.flags |= flags;
            w
        };
        // The last of them goes, by either way.
        let last = Sent {
            order: ENOUGH,
            purse: 0,
        };
        for way in [Event::Order(2, last), Event::Left(2)] {
            let mut w = begin();
            give(&mut w, 1, ENOUGH);
            give(&mut w, 1, ENOUGH);
            give(&mut w, 0, ENOUGH);
            assert!(w.ending.running());
            w.take_turn(&[way]);
            assert_eq!(w.ending.flags, flags);
        }
        // The first, asking twice, waits for nobody.
        let mut w = begin();
        give(&mut w, 0, ENOUGH);
        assert!(w.ending.running());
        give(&mut w, 0, ENOUGH);
        assert_eq!(w.ending.flags, flags);
    }
}

#[test]
fn a_lost_one_is_over_by_the_clock_whatever_plays() {
    let mut w = world(4, 2, 0);
    w.sounds.music_device = true;
    (w.ending.flags, w.ending.tune_due) = (bit::RUNNING | bit::FAILED, true);
    w.judge_at(crate::ending::AFTERMATH);
    assert!(w.ending.running());
    w.judge_at(crate::ending::AFTERMATH + 1);
    assert_eq!(w.ending.flags, bit::FAILED);
}

#[test]
fn it_is_lost_with_all_four_and_not_with_ones_own() {
    let mut w = world(4, 2, 1);
    (2..4).for_each(|i| w.things[i].flags |= flag::DOWN);
    // (No objectives: done. What matters is that it is not lost.)
    w.judge();
    assert_eq!(w.ending.flags & bit::FAILED, 0);
    let mut w = world(4, 2, 1);
    (0..4).for_each(|i| w.things[i].flags |= flag::DOWN);
    w.judge();
    assert_eq!(w.ending.flags & bit::FAILED, bit::FAILED);
}

/// A pass of the hand of the player here, its order by way of a turn.
fn pass(w: &mut World, ui: &mut Ui, inp: &Input) -> (Order, bool) {
    let (order, asked) = w.command(ui, inp);
    let you = w.together.unwrap().you as u8;
    if order.code != 0 {
        give(w, you, order);
    }
    ui.end_pass(w);
    (order, asked.look_at.is_some())
}

fn settled(you: usize) -> (World, Ui) {
    let mut w = world(4, 2, you);
    let mut ui = Ui::begin(&w).0;
    for _ in 0..6 {
        pass(&mut w, &mut ui, &Input::default());
    }
    (w, ui)
}

fn click(w: &mut World, ui: &mut Ui, b: Button, at: (u16, u16), inp: Input) -> (Vec<u8>, bool) {
    ui.press(b, at);
    ui.release(b);
    let inp = Input { mouse: at, ..inp };
    let done: Vec<_> = (0..5).map(|_| pass(w, ui, &inp)).collect();
    let codes = done.iter().map(|d| d.0.code).filter(|&c| c & 0x1F != 0);
    (codes.collect(), done.iter().any(|d| d.1))
}

#[test]
fn the_hand_begins_with_its_own_and_picks_no_other() {
    let (mut w, mut ui) = settled(1);
    let selected = |w: &World| w.together.unwrap().selected;
    assert_eq!((ui.pick, selected(&w)[1]), (3, 2));
    // By key: its other one, and not another's.
    for (key, want) in [(4, 3), (1, 3), (3, 2)] {
        let inp = Input {
            pick_key: Some(key),
            ..Input::default()
        };
        for _ in 0..5 {
            pass(&mut w, &mut ui, &inp);
        }
        assert_eq!(selected(&w), [0, want, 0, 0], "{key}");
    }
    // By the boxes of the panel, and with the right button a look at another's.
    let middle = |n: usize| (AGENT_BOX[n].0 + 20, AGENT_BOX[n].1 + 20);
    let none = Input::default();
    let of = |n, b, w: &mut World, ui: &mut Ui| click(w, ui, b, middle(n), none);
    assert_eq!(of(0, Button::Left, &mut w, &mut ui), (vec![], false));
    assert_eq!(selected(&w)[1], 2);
    assert_eq!(of(0, Button::Right, &mut w, &mut ui), (vec![], true));
    assert_eq!(selected(&w)[1], 2);
    assert_eq!(of(3, Button::Left, &mut w, &mut ui).0, [6]);
    assert_eq!(selected(&w)[1], 3);
}

/// One who came with no agent left to have, and is handed one.
#[test]
fn who_had_none_takes_up_the_one_that_comes() {
    let mut w = world(2, 3, 2);
    let mut ui = Ui::begin(&w).0;
    let mut passes = |w: &mut World| {
        for _ in 0..6 {
            pass(w, &mut ui, &Input::default());
        }
    };
    passes(&mut w);
    assert_eq!(owners(&w), [Some(0), Some(1), None, None]);
    w.take_turn(&[Event::Left(1)]);
    assert_eq!(owners(&w), [Some(0), Some(2), None, None]);
    passes(&mut w);
    assert_eq!((w.together.unwrap().selected[2], ui.pick), (1, 2));
}

#[test]
fn another_players_agent_is_one_to_go_to() {
    let (mut w, mut ui) = settled(0);
    let on = |n: usize| Input {
        person: person(n),
        last: person(n),
        ..Input::default()
    };
    // One's own is picked, the other player's followed.
    let map = (384, 200);
    assert_eq!(click(&mut w, &mut ui, Button::Left, map, on(1)).0, [6]);
    assert_eq!(click(&mut w, &mut ui, Button::Left, map, on(2)).0, [4]);
    assert_eq!((w.things[1].state, w.ped(1).object), (4, person(2)));
}

#[test]
fn the_group_is_ones_own_and_so_are_the_boxes_lit() {
    let (mut w, mut ui) = settled(0);
    let bar = (GROUP_BAR.0 + 9, GROUP_BAR.1 + 3);
    click(&mut w, &mut ui, Button::Left, bar, Input::default());
    assert_eq!(ui.agent_boxes.map(|b| b.state), [3, 3, 1, 1]);
    let there = Input {
        at: (0x2000, 0x2000, 0),
        ..Input::default()
    };
    click(&mut w, &mut ui, Button::Left, (384, 200), there);
    assert_eq!(walking(&w), [0, 1]);
}

/// The computer players select theirs by order 6 too.
#[test]
fn a_computer_players_choice_is_its_own() {
    let mut w = world(4, 2, 0);
    let six = |a| Order { a, ..walk(6) };
    w.order(1, six(3));
    w.order(5, six(2));
    assert_eq!((w.players[1].selected, w.players[5].selected), (3, 2));
    assert_eq!(w.together.unwrap().selected, [0, 2, 0, 0]);
}
