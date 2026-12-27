use super::*;
use syn_engine::research::state;

/// One who has all the agents, and one of two, who has the last two.
const ALL: Seat = (1, 0);
const BACK: Seat = (2, 1);

fn agent(g: &mut Campaign, place: usize) -> &mut Recruit {
    let row = g.slots[place] as usize;
    &mut g.mine()[row]
}

fn thing(g: &mut Campaign, place: usize, slot: u8) -> Thing {
    let (kind, shots) = agent(g, place).weapons[slot as usize];
    Thing { slot, kind, shots }
}

fn start() -> Campaign {
    let mut g = Campaign::start();
    (0..4).for_each(|k| agent(&mut g, k).weapons = [(0, 0); 8]);
    g
}

#[test]
fn what_is_done_comes_back_as_it_was() {
    let w = Who { place: 3, row: 17 };
    let t = Thing {
        slot: 7,
        kind: 19,
        shots: -2,
    };
    let all = [
        Deal::Mod(w, 18),
        Deal::Weapon(w, 4),
        Deal::Sell(w, t),
        Deal::Reload(w, t),
        Deal::ReloadAll(w),
        Deal::Give(w, t, 2),
        Deal::Assign(w, 9),
        Deal::Research(2, 5),
        Deal::Fund(true),
        Deal::Fund(false),
        Deal::Along(w, true),
        Deal::Tax(49, -10),
        Deal::Info(9, 2, 1_000_000),
        Deal::Enhance(9, 0, 70_000),
        Deal::Claim(30),
        Deal::Mission(50),
    ];
    let b = Deal::pack(&all);
    assert_eq!(Deal::unpack(&b).as_deref(), Some(&all[..]));
    assert_eq!(Deal::unpack(&b[1..]), None);
    assert_eq!(Deal::unpack(&[]), Some(vec![]));
    assert_eq!(Deal::unpack(&[15; 8]), None);
}

/// A shotgun is the fourth thing, 250; it holds 11 more shots.
#[test]
fn a_thing_is_bought_handed_on_filled_and_sold() {
    let mut g = start();
    let w = g.who(2);
    g.deal(Deal::Weapon(w, 4), BACK);
    g.deal(Deal::Mod(w, 1), BACK);
    assert_eq!(agent(&mut g, 2).weapons[0], (4, 11));
    assert_eq!(g.calendar.money, 30_000 - 250 - 6000);
    let full = thing(&mut g, 2, 0);
    g.deal(Deal::Give(w, full, 3), BACK);
    assert_eq!(agent(&mut g, 2).weapons, [(0, 0); 8]);
    assert_eq!(agent(&mut g, 3).weapons[0], (4, 11));
    // It is not there any more to be handed on again, or sold.
    let before = g.clone();
    g.deal(Deal::Give(w, full, 3), BACK);
    g.deal(Deal::Sell(w, full), BACK);
    assert!(g == before);
    let w = g.who(3);
    agent(&mut g, 3).weapons[0].1 = 5;
    // (With other shots in it it is another.)
    g.deal(Deal::Reload(w, full), BACK);
    assert_eq!(agent(&mut g, 3).weapons[0].1, 5);
    let short = thing(&mut g, 3, 0);
    let money = g.calendar.money;
    g.deal(Deal::Reload(w, short), BACK);
    assert_eq!(agent(&mut g, 3).weapons[0].1, 11);
    let paid = money - g.calendar.money;
    assert!(paid > 0);
    agent(&mut g, 3).weapons[0].1 = 5;
    g.deal(Deal::ReloadAll(w), BACK);
    assert_eq!(money - g.calendar.money, 2 * paid);
    let money = g.calendar.money;
    g.deal(Deal::Sell(w, full), BACK);
    assert_eq!(agent(&mut g, 3).weapons[0], (0, 0));
    assert_eq!(g.calendar.money, money + 250);
}

#[test]
fn a_full_hand_takes_nothing_more() {
    let mut g = start();
    agent(&mut g, 3).weapons = [(4, 11); 8];
    agent(&mut g, 2).weapons[..2].copy_from_slice(&[(1, 0), (4, 3)]);
    let (w, one) = (g.who(2), thing(&mut g, 2, 0));
    g.deal(Deal::Give(w, one, 3), BACK);
    // Back to where it came from, as the last there.
    assert_eq!(agent(&mut g, 2).weapons[..3], [(4, 3), (1, 0), (0, 0)]);
    // To no place at all: the same.
    let one = thing(&mut g, 2, 0);
    g.deal(Deal::Give(w, one, 200), BACK);
    assert_eq!(agent(&mut g, 2).weapons[..3], [(1, 0), (4, 3), (0, 0)]);
    let money = g.calendar.money;
    let w = g.who(3);
    g.deal(Deal::Weapon(w, 4), BACK);
    assert_eq!(g.calendar.money, money);
}

#[test]
fn only_ones_own_agents_are_dealt_with() {
    let mut g = start();
    agent(&mut g, 1).weapons[0] = (4, 5);
    let before = g.clone();
    let (w, t) = (g.who(1), thing(&mut g, 1, 0));
    let all = [
        Deal::Mod(w, 1),
        Deal::Weapon(w, 4),
        Deal::Sell(w, t),
        Deal::Reload(w, t),
        Deal::ReloadAll(w),
        Deal::Give(w, t, 2),
        // (There are eight in a new game.)
        Deal::Assign(w, 5),
    ];
    all.iter().for_each(|&d| g.deal(d, BACK));
    assert!(g == before);
    // Nor with an agent who is in the place no more.
    g.slots.swap(1, 2);
    let swapped = g.clone();
    all.iter().for_each(|&d| g.deal(d, ALL));
    assert!(g == swapped);
    // An agent who stays at home is anybody's to see to.
    g = before.clone();
    g.deal(Deal::Along(w, false), (2, 0));
    assert_eq!((agent(&mut g, 1).place, g.team_count), (0, 3));
    for d in all {
        let mut g = g.clone();
        let before = g.clone();
        g.deal(d, BACK);
        assert!(g != before, "{d:?}");
    }
    // While it is so, all of it is done.
    for d in all {
        let mut g = before.clone();
        g.deal(d, ALL);
        assert!(g != before, "{d:?}");
    }
}

#[test]
fn nothing_is_had_that_is_not_known_or_paid() {
    let mut g = start();
    g.calendar.money = 1_000_000;
    let (w, before) = (g.who(2), g.clone());
    // The minigun, legs 2, and things there are none of.
    for d in [
        Deal::Weapon(w, 6),
        Deal::Mod(w, 2),
        Deal::Weapon(w, 0),
        Deal::Weapon(w, 200),
        Deal::Mod(w, 0),
        Deal::Mod(w, 200),
        Deal::Assign(w, 18),
        Deal::Assign(w, 255),
        // (Somebody who has a place already.)
        Deal::Assign(w, g.slots[0]),
        Deal::Research(0, 0),
        Deal::Research(1, 0),
        Deal::Research(1, 2),
        Deal::Research(1, 200),
        Deal::Research(2, 200),
        Deal::Research(3, 1),
        Deal::Fund(true),
    ] {
        g.deal(d, ALL);
        assert!(g == before, "{d:?}");
    }
    g.calendar.money = 249;
    g.deal(Deal::Weapon(w, 4), ALL);
    assert_eq!(g.calendar.money, 249);
}

#[test]
fn research_is_everybodys() {
    let mut g = start();
    // (Legs 2; whoever has no agents at all could.)
    g.deal(Deal::Research(1, 1), (3, 2));
    let r = &g.calendar.research;
    assert_eq!((r.kind, r.item), (1, 1));
    assert!(r.state != state::ENDED);
    let was = r.funding;
    g.deal(Deal::Fund(true), (3, 2));
    g.deal(Deal::Fund(true), (3, 2));
    g.deal(Deal::Fund(false), (3, 2));
    assert_eq!(g.calendar.research.funding, was + 1);
}

#[test]
fn another_of_the_roster_takes_the_place() {
    let mut g = start();
    let free = (0..18).find(|r| !g.slots.contains(r) && g.rosters[0][*r as usize].health > -1);
    let Some(row) = free else { panic!() };
    let (w, team) = (g.who(3), g.team_count);
    g.deal(Deal::Assign(w, row), BACK);
    assert_eq!((g.slots[3], g.team_count), (row, team));
    assert_eq!(g.rosters[0][row as usize].place, 4);
    assert_eq!(g.rosters[0][w.row as usize].place, 0);
    assert_eq!(g.placed(), [true; 4]);
}

#[test]
fn the_team_keeps_one_and_every_place_its_owner() {
    let mut g = start();
    let out = |g: &mut Campaign, place: u8, seat: Seat| {
        let w = g.who(place);
        g.deal(Deal::Along(w, false), seat);
    };
    // Not another's; one's own, and then the place is open to both.
    out(&mut g, 0, BACK);
    assert_eq!(g.placed(), [true; 4]);
    out(&mut g, 2, BACK);
    assert_eq!((g.placed(), g.team_count), ([true, true, false, true], 3));
    assert_eq!(g.hands((2, 0)), [true, true, true, false]);
    assert_eq!(g.hands(BACK), [false, false, true, true]);
    // Said twice it is done once.
    out(&mut g, 2, BACK);
    assert_eq!(g.team_count, 3);
    let w = g.who(2);
    g.deal(Deal::Along(w, true), (2, 0));
    assert_eq!(g.placed(), [true; 4]);
    for place in 0..4 {
        out(&mut g, place, ALL);
    }
    assert_eq!((g.placed(), g.team_count), ([false, false, false, true], 1));
}

#[test]
fn the_map_and_the_briefings_are_everybodys() {
    let mut g = start();
    g.calendar.territories[9].owner = 0;
    g.calendar.territories[9].mood = 100;
    let tax = g.calendar.territories[9].next_tax;
    g.deal(Deal::Tax(9, 10), BACK);
    g.deal(Deal::Tax(9, -1), BACK);
    assert_eq!(g.calendar.territories[9].next_tax, tax + 9);
    g.deal(Deal::Info(12, 0, 500), BACK);
    assert_eq!((g.info[12], g.calendar.money), (1, 29_500));
    // Both at once is once; and so many paid that there is no more of it.
    let before = g.clone();
    for d in [
        Deal::Info(12, 0, 500),
        Deal::Info(12, 1, 29_500),
        Deal::Info(12, 1, 0),
        Deal::Info(50, 0, 500),
        Deal::Enhance(255, 0, 500),
        Deal::Tax(10, 1),
        Deal::Tax(50, 1),
        Deal::Tax(9, 50),
        // (Without the cheat for it.)
        Deal::Claim(12),
        Deal::Mission(12),
    ] {
        g.deal(d, BACK);
        assert!(g == before, "{d:?}");
    }
    g.deal(Deal::Enhance(12, 0, 1000), BACK);
    assert_eq!((g.enhance[12], g.calendar.money), (1, 28_500));
    g.cheat = true;
    g.deal(Deal::Claim(12), BACK);
    assert_eq!(g.calendar.territories[12].owner, 0);
}

#[test]
fn whoever_chose_it_all_set_out_to_the_same_mission() {
    let mut g = start();
    assert!(g.can_choose(1) && !g.can_choose(2) && !g.can_choose(0) && !g.can_choose(90));
    (g.calendar.count, g.calendar.day) = (300, 7);
    assert!(g.set_out_to(1));
    let c = &g.calendar;
    assert_eq!((g.mission, g.picked, c.here, c.count), (1, 9, 9, 100));
    assert_eq!(g.went, 0x55 * 365 + 7);
    assert!(!g.set_out_to(0));
}
