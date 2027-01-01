//! The hand with the mouse and the keys when the orders take their time to come back, as they
//! do with others: what the panel shows and what is ordered are as with no wait at all.

use std::collections::VecDeque;
use std::rc::Rc;
use syn_engine::command::{weapon_box, Button, Mode, AGENT_BOX, GROUP_BAR};
use syn_engine::network::{Company, Event, Sent, Turn};
use syn_engine::newgame::NewGame;
use syn_engine::orders::Order;
use syn_engine::panel::weapon_picture;
use syn_engine::thing::Body;
use syn_mission::{Files, Mission, Others, Quiet};

/// Whose hand it is: the first or the second player's, in a match or in a mission of the
/// campaign with a partner, where the first has the team's first two agents and the second the
/// other two.
#[derive(Debug, Clone, Copy)]
enum Who {
    Match(usize),
    Together(usize),
    /// Nobody else: a mission of the campaign as the original plays it, each order carried out
    /// in the pass it is made in.
    Alone,
}

const ALL: [Who; 4] = [
    Who::Match(0),
    Who::Match(1),
    Who::Together(0),
    Who::Together(1),
];

/// One player and a hub so many turns away, and the other player, who is busy too.
struct Far {
    me: u8,
    /// The other's passes so far, and the other's two agents where a click on one selects it.
    other: (usize, Option<[u16; 2]>),
    turns: Vec<Turn>,
    on_its_way: VecDeque<Turn>,
    given: Vec<Sent>,
    /// The line is down: what is given goes nowhere.
    down: bool,
}

impl Far {
    /// The other player goes from one agent to the other and puts away what that one holds, all
    /// the time: nothing of it is this hand's.
    fn others_pass(&mut self) {
        let (n, Some(agents)) = self.other else {
            return;
        };
        self.other.0 += 1;
        let order = match n % 3 {
            0 => Order {
                code: 6,
                a: agents[n / 3 % 2],
                ..Order::default()
            },
            1 => Order {
                code: 0x0B,
                ..Order::default()
            },
            _ => return,
        };
        let sent = Sent { order, purse: 0 };
        let last = self.on_its_way.back_mut().expect("a line");
        last.push(Event::Order(self.me ^ 1, sent));
    }
}

impl Others for Far {
    fn come(&self) -> usize {
        self.turns.len()
    }
    fn turn(&self, n: usize) -> Turn {
        self.turns[n].clone()
    }
    fn give(&mut self, order: Sent) {
        self.given.push(order);
        if !self.down {
            let last = self.on_its_way.back_mut().expect("a line");
            last.push(Event::Order(self.me, order));
        }
    }
    fn played(&mut self, _: usize, _: u32) {}
}

struct Play {
    m: Mission,
    far: Far,
    ticks: u32,
    /// The place in the team of the first of this player's agents.
    first: usize,
    /// The places of all of them.
    own: std::ops::Range<usize>,
    alone: bool,
    /// The mission has been left: it is over.
    over: bool,
}

/// What the first agent carries, and the second.
const FIRST: [(u8, i16); 3] = [(2, 12), (3, 10), (5, 20)];
const SECOND: [(u8, i16); 2] = [(5, 20), (2, 12)];

impl Play {
    fn new(files: &Rc<Files>, away: usize, who: Who) -> Play {
        let mut new = NewGame::first();
        let roster = &mut new.rosters[0];
        let (you, first) = match who {
            Who::Match(you) => (you, 0),
            Who::Together(you) => (you, 2 * you),
            Who::Alone => (0, 0),
        };
        roster[first].weapons[..3].copy_from_slice(&FIRST);
        roster[first + 1].weapons[..2].copy_from_slice(&SECOND);
        let m = match who {
            Who::Together(_) => {
                let colours = std::array::from_fn(|n| n as u8);
                let (start, calendar) = (new.start(), new.calendar(0));
                Mission::begin_together(files.clone(), 1, &start, calendar, colours, (2, you), 0)
            }
            Who::Alone => {
                let colours = std::array::from_fn(|n| n as u8);
                let (start, calendar) = (new.start(), new.calendar(0));
                Mission::begin(files.clone(), 1, &start, Some(calendar), colours, 0)
            }
            Who::Match(_) => {
                let company = Company {
                    roster: new.rosters[0],
                    money: 100_000,
                };
                let both = [company.clone(), company];
                Mission::begin_network(files.clone(), 90, &both, you, None, 0)
            }
        };
        let far = Far {
            me: you as u8,
            other: match who {
                Who::Alone => (0, None),
                Who::Match(_) => (0, Some([0, 1])),
                Who::Together(_) => (0, Some([2 - first as u16, 3 - first as u16])),
            },
            turns: Vec::new(),
            on_its_way: vec![Vec::new(); away + 1].into(),
            given: Vec::new(),
            down: false,
        };
        let mut play = Play {
            m: m.unwrap(),
            far,
            ticks: 0,
            first,
            alone: matches!(who, Who::Alone),
            over: false,
            own: match who {
                Who::Match(_) | Who::Alone => 0..4,
                Who::Together(_) => first..first + 2,
            },
        };
        play.m.mouse = (300, 200);
        play.passes(20);
        play
    }

    fn passes(&mut self, n: usize) {
        for _ in 0..n {
            self.far.turns.extend(self.far.on_its_way.pop_front());
            self.far.on_its_way.push_back(Vec::new());
            self.far.others_pass();
            // (Many looks at it in a pass.)
            for _ in 0..12 {
                self.ticks += 2;
                let far: &mut dyn Others = &mut self.far;
                let step = match self.alone {
                    true => self.m.step(self.ticks, &mut Quiet),
                    false => self.m.step_with(self.ticks, &mut Quiet, Some(far)),
                };
                self.over |= step.out.is_some();
            }
        }
    }

    /// The button down in the middle of a box, for a pass.
    fn click(&mut self, b: Button, (x, y, w, h): (u16, u16, u16, u16)) {
        let at = (x + w / 2, y + h / 2);
        self.m.mouse = at;
        self.m.press(b, at);
        self.passes(1);
        self.m.release(b);
        self.m.mouse = (300, 200);
    }

    /// The box of the first or the second of this player's agents.
    fn agent(&self, k: usize) -> (u16, u16, u16, u16) {
        AGENT_BOX[self.first + k]
    }

    /// The weapons the panel shows, by their pictures' types, and which box is the chosen one.
    fn shown(&self) -> (Vec<u16>, Option<usize>) {
        let ui = &self.m.ui;
        let there = (0..8).filter(|&k| ui.weapon_boxes[k].state != 0);
        let pictures = there.map(|k| ui.weapon_pictures[k]).collect();
        let chosen = ui.weapon_boxes.iter().position(|b| b.state == 3);
        (pictures, chosen)
    }

    /// What the world has: which of this player's agents is selected, and which of that one's
    /// weapons is in hand.
    fn held(&self) -> (u16, Option<usize>) {
        let arms = self.m.world.arms_of_selected();
        let selected = self.m.world.selected() - self.first as u16;
        (selected, arms.iter().position(|a| a.in_hand))
    }
}

fn pictures(of: &[(u8, i16)]) -> Vec<u16> {
    of.iter().map(|w| weapon_picture(w.0)).collect()
}

/// Every weapon in hand is one its holder carries.
fn own_in_hand(p: &Play, tell: &str) {
    let w = &p.m.world;
    for i in w.team() {
        let ped = w.things[i].ped().unwrap();
        let next = |ptr: &u16| match w.thing_at(*ptr)?.body {
            Body::Weapon(g) => Some(g.next).filter(|&n| n != 0),
            _ => None,
        };
        let first = Some(ped.weapon).filter(|&n| n != 0);
        let carried: Vec<u16> = std::iter::successors(first, next).take(8).collect();
        let (held, t) = (ped.in_hand, &w.things[i]);
        // (One that is dead has let go of all it had.)
        assert!(
            held == 0 || carried.contains(&held) || ped.health as i16 <= 0,
            "{tell}: {i}: {held} of {carried:?}, health {} state {:#x}",
            ped.health,
            t.state
        );
    }
}

#[test]
fn the_panel_is_the_agents_that_was_asked_for_however_far_the_others_are() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    for (away, who) in [0, 1, 2, 4, 8]
        .into_iter()
        .flat_map(|a| ALL.map(|w| (a, w)))
    {
        let mut p = Play::new(&files, away, who);
        let tell = format!("{away} away, {who:?}");
        let (rest, begun) = (away + 6, p.far.given.len());
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&FIRST), None), (0, None)),
            "{tell}"
        );
        // The second agent's box: the weapons are that one's, in the passes it takes alone.
        p.click(Button::Left, p.agent(1));
        p.passes(3);
        assert_eq!(p.shown(), (pictures(&SECOND), None), "{tell}: at once");
        p.passes(rest);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&SECOND), None), (1, None)),
            "{tell}"
        );
        // Back to the first, and a weapon of it clicked before the order can have come back.
        p.click(Button::Left, p.agent(0));
        p.passes(2);
        p.click(Button::Left, weapon_box(1));
        p.passes(2);
        assert_eq!(p.shown(), (pictures(&FIRST), Some(1)), "{tell}: at once");
        p.passes(rest);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&FIRST), Some(1)), (0, Some(1))),
            "{tell}"
        );
        own_in_hand(&p, &tell);
        // Put away and at once taken again; and put away.
        p.click(Button::Left, weapon_box(1));
        p.passes(2);
        assert_eq!(p.shown().1, None, "{tell}: at once");
        p.click(Button::Left, weapon_box(1));
        p.passes(rest);
        assert_eq!((p.shown().1, p.held()), (Some(1), (0, Some(1))), "{tell}");
        p.click(Button::Left, weapon_box(1));
        p.passes(rest);
        assert_eq!((p.shown().1, p.held()), (None, (0, None)), "{tell}");
        // The other agent by the key, and its first weapon while that is on its way.
        let key = 0x03 + p.first as u8;
        p.m.key(key);
        p.passes(2);
        p.m.key(key | 0x80);
        p.passes(1);
        p.click(Button::Left, weapon_box(0));
        p.passes(rest);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&SECOND), Some(0)), (1, Some(0))),
            "{tell}"
        );
        own_in_hand(&p, &tell);
        // And back: the first has nothing in hand, and is shown so.
        p.click(Button::Left, p.agent(0));
        p.passes(rest);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&FIRST), None), (0, None)),
            "{tell}"
        );
        // Nothing was ordered but what the clicks were: an agent chosen four times, a weapon
        // taken three times and put away twice.
        let codes: Vec<u8> = p.far.given[begun..].iter().map(|s| s.order.code).collect();
        assert_eq!(codes, [6, 6, 7, 0x0B, 7, 0x0B, 6, 7, 6], "{tell}");
        // (And the first thing of all was to select the first of this player's.)
        let first: Vec<_> = p.far.given[..begun].iter().map(|s| s.order).collect();
        assert!(
            first.iter().all(|o| (o.code, o.a) == (6, p.first as u16)),
            "{tell}: {first:?}"
        );
    }
}

#[test]
fn a_level_is_where_it_was_drawn_to_and_a_walk_is_the_new_agents() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    for (away, who) in [0, 3, 8].into_iter().flat_map(|a| ALL.map(|w| (a, w))) {
        let mut p = Play::new(&files, away, who);
        let tell = format!("{away} away, {who:?}");
        let team: Vec<usize> = p.m.world.team().skip(p.first).collect();
        let place = p.agent(0);
        // The first agent's first level, held and drawn along its bar: 40 of its 55 pixels.
        let bar = |x: u16| (place.0 + 4 + x, place.1 + 0x2E + 5);
        p.m.mouse = bar(20);
        p.m.press(Button::Left, bar(20));
        p.passes(1);
        p.m.mouse = bar(40);
        p.passes(2);
        assert_eq!(p.m.ui.shown[p.first][2], 40, "{tell}");
        p.m.release(Button::Left);
        p.m.mouse = (300, 200);
        p.passes(away + 6);
        let aim = |p: &Play| p.m.world.things[team[0]].ped().unwrap().levels[0].aim;
        assert_eq!((aim(&p), p.m.ui.shown[p.first][2]), (186, 40), "{tell}");
        // The second agent, and at once somewhere to go: it is that one who goes.
        p.click(Button::Left, p.agent(1));
        p.passes(2);
        p.click(Button::Left, (420, 220, 2, 2));
        p.passes(away + 3);
        // (To walk, or after whoever was under the mouse.)
        let goes = |i: usize| matches!(p.m.world.things[i].state, 2 | 4);
        assert_eq!((goes(team[0]), goes(team[1])), (false, true), "{tell}");
    }
}

#[test]
fn after_an_order_is_lost_the_panel_is_what_there_is() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    for who in ALL {
        let mut p = Play::new(&files, 2, who);
        let tell = format!("{who:?}");
        // The second agent and its first weapon, neither of which gets anywhere.
        p.far.down = true;
        p.click(Button::Left, p.agent(1));
        p.passes(3);
        p.click(Button::Left, weapon_box(0));
        p.passes(3);
        assert_eq!(p.shown(), (pictures(&SECOND), Some(0)), "{tell}");
        assert_eq!(p.held(), (1, None), "{tell}");
        p.far.down = false;
        // In time they are given up. The agent is asked for again and is the one; its weapon is
        // not in hand, and is not shown so.
        p.passes(80);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&SECOND), None), (1, None))
        );
        let last = p.far.given.last().unwrap().order;
        assert_eq!((last.code, last.a), (6, p.first as u16 + 1), "{tell}");
        // Nor is it given up for good: the next click takes it.
        p.click(Button::Left, weapon_box(0));
        p.passes(8);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&SECOND), Some(0)), (1, Some(0)))
        );
    }
}

/// The panel against the mission, when nothing has been asked for a while: the weapon boxes are
/// what the selected agent carries, the chosen one is what it has in hand, and the agent's box is
/// the chosen one.
fn as_it_is(p: &Play, tell: &str) {
    let w = &p.m.world;
    let selected = w.selected() as usize;
    let i = w.team().nth(selected).unwrap();
    let (t, ped) = (&w.things[i], w.things[i].ped().unwrap());
    // (One that is down, or busy with a weapon on the ground, has its boxes emptied.)
    if ped.health as i16 <= 0 || t.state != 0 {
        return;
    }
    let next = |ptr: &u16| match w.thing_at(*ptr)?.body {
        Body::Weapon(g) => Some(g.next).filter(|&n| n != 0),
        _ => None,
    };
    let first = Some(ped.weapon).filter(|&n| n != 0);
    let carried: Vec<u16> = std::iter::successors(first, next).take(8).collect();
    let kind = |ptr: &u16| weapon_picture(w.thing_at(*ptr).unwrap().state);
    let pictures: Vec<u16> = carried.iter().map(kind).collect();
    let in_hand = carried.iter().position(|&ptr| ptr == ped.in_hand);
    let n = p.far.given.len().saturating_sub(6);
    let given: Vec<(u8, u16)> = p.far.given[n..]
        .iter()
        .map(|s| (s.order.code, s.order.a))
        .collect();
    assert_eq!(
        p.shown(),
        (pictures, in_hand),
        "{tell}: the weapons; selected {selected}, carried {carried:?}, given {given:x?}"
    );
    let health: Vec<i16> = w
        .team()
        .map(|i| w.things[i].ped().unwrap().health as i16)
        .collect();
    let boxes: Vec<u8> = p.m.ui.agent_boxes.iter().map(|b| b.state).collect();
    // (The key of one who is dead picks nobody, and lights no box: the original's.)
    let picked = (p.m.ui.pick as usize).checked_sub(1);
    if picked.and_then(|k| health.get(k)).is_some_and(|&h| h > 0) {
        assert_eq!(
            picked,
            Some(selected),
            "{tell}: the agent; health {health:?} boxes {boxes:?}"
        );
    }
    assert!(p.own.contains(&selected), "{tell}: {selected} is another's");
}

/// Somebody at the panel who clicks whatever is there, whenever: when the clicks stop the panel
/// is what the mission is.
#[test]
fn whatever_is_clicked_the_panel_comes_to_what_there_is() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    let seeds = std::env::var("OPEN_SYNDICATE_SEEDS").ok();
    let seeds: u64 = seeds.and_then(|s| s.parse().ok()).unwrap_or(3);
    let all = [ALL[0], ALL[1], ALL[2], ALL[3], Who::Alone];
    let only = std::env::var("OPEN_SYNDICATE_WHO").ok();
    for (seed, who) in (1..=seeds).flat_map(|s| all.map(|w| (s, w))) {
        if only.as_ref().is_some_and(|o| format!("{who:?}") != *o) {
            continue;
        }
        let mut rng = seed * 0x9E37_79B9 + 1;
        let mut any = move |n: usize| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 11) as usize % n
        };
        let away = [0, 1, 2, 3, 5, 9][any(6)];
        let fixed = std::env::var("OPEN_SYNDICATE_AWAY").ok();
        let away = fixed.and_then(|s| s.parse().ok()).unwrap_or(away);
        let mut p = Play::new(&files, away, who);
        let mut done: Vec<String> = Vec::new();
        for round in 0..60 {
            for _ in 0..1 + any(6) {
                let b = [Button::Left, Button::Left, Button::Left, Button::Right][any(4)];
                let what = match any(12) {
                    0..=2 => {
                        let k = any(2);
                        p.click(b, p.agent(k));
                        if b == Button::Right {
                            p.passes(2);
                        }
                        format!("{b:?} agent {k}")
                    }
                    3 => {
                        // (Another's, or one's own third: nothing comes of it.)
                        let k = (p.first + 2) % 4 + any(2);
                        p.click(b, AGENT_BOX[k]);
                        format!("{b:?} place {k}")
                    }
                    4..=7 => {
                        // (Now and then with the right button: put down, which is waited for.
                        // What is ordered of one who is putting a weapon down is the
                        // engine's, and not looked at here.)
                        let k = any(4);
                        let b = [Button::Left, Button::Left, Button::Left, b][any(4)];
                        p.click(b, weapon_box(k));
                        if b == Button::Right {
                            p.passes(away + 14);
                        }
                        format!("{b:?} weapon {k}")
                    }
                    8 => {
                        let key = 0x02 + any(4) as u8;
                        p.m.key(key);
                        p.passes(1 + any(2));
                        p.m.key(key | 0x80);
                        format!("key {key}")
                    }
                    9 => {
                        let at = (200 + any(400) as u16, 40 + any(320) as u16, 2, 2);
                        p.click(Button::Left, at);
                        format!("to {at:?}")
                    }
                    10 => {
                        p.click(Button::Left, GROUP_BAR);
                        "group".to_string()
                    }
                    _ => "wait".to_string(),
                };
                done.push(what);
                p.passes(any(3));
            }
            // Out of the group again, by the bar, before it is looked at.
            p.passes(away + 3);
            if p.m.ui.mode == Mode::Group {
                p.click(Button::Left, GROUP_BAR);
                done.push("group off".to_string());
            }
            p.passes(away + 4);
            // (One who is shot dead meanwhile leaves the hand to another, which takes its passes.)
            // (So does a weapon picked up on the way, or the last shot of one.)
            let now = |p: &Play| {
                let w = &p.m.world;
                (w.selected(), p.m.ui.pick, w.arms_of_selected())
            };
            let before = now(&p);
            p.passes(away + 7);
            let (early, late) = (before == now(&p), now(&p));
            p.passes(1);
            if p.over {
                break;
            }
            if !early || late != now(&p) {
                continue;
            }
            let from = done.len().saturating_sub(12);
            let tell = format!(
                "seed {seed}, {who:?}, {away} away, round {round}: {:?}",
                &done[from..]
            );
            as_it_is(&p, &tell);
            own_in_hand(&p, &tell);
        }
    }
}

/// The second agent with its first weapon in hand, and the first selected.
fn armed(files: &Rc<Files>, who: Who, exact: bool) -> Play {
    let mut p = Play::new(files, 1, who);
    p.m.ui.exact = exact;
    p.click(Button::Left, p.agent(1));
    p.passes(6);
    p.click(Button::Left, weapon_box(0));
    p.passes(6);
    p.click(Button::Left, p.agent(0));
    p.passes(6);
    assert_eq!(p.held(), (0, None));
    p
}

/// Two slips of the original's hand (seen in the original: RE-NOTES) are put right, with others
/// and alone; and with `Ui::exact` they are as the original has them.
#[test]
fn the_slips_of_the_original_are_put_right() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    let all = [ALL[0], ALL[2], ALL[3], Who::Alone];
    // An agent's key, and a left click where there is nothing, in the pass its box reports it.
    let by_key = |who: Who, exact: bool| {
        let mut p = Play::new(&files, 1, who);
        p.m.ui.exact = exact;
        let key = 0x03 + p.first as u8;
        p.m.key(key);
        p.passes(2);
        p.m.key(key | 0x80);
        p.click(Button::Left, weapon_box(7));
        p.passes(8);
        (p.m.ui.pick as usize - p.first, p.held().0)
    };
    for who in all {
        assert_eq!(by_key(who, false), (2, 1), "{who:?}");
    }
    // (The original: the second agent's box lit, the first still the one selected. A pass here
    // is a turn, which the passes of one alone are not.)
    assert_eq!(by_key(ALL[0], true), (2, 0));
    // An agent with a weapon in hand selected, and so many passes later the right button on
    // its own box: what it holds stays where it is.
    let by_right = |who: Who, exact: bool, wait: usize| {
        let mut p = armed(&files, who, exact);
        p.click(Button::Left, p.agent(1));
        p.passes(wait);
        p.click(Button::Right, p.agent(1));
        p.passes(20);
        (p.m.world.arms_of_selected().len(), p.held())
    };
    for (who, wait) in all.into_iter().flat_map(|w| (0..6).map(move |n| (w, n))) {
        assert_eq!(
            by_right(who, false, wait),
            (2, (1, Some(0))),
            "{who:?} {wait}"
        );
    }
    // (The original puts it down.)
    assert!((0..6).any(|wait| by_right(Who::Alone, true, wait).0 == 1));
    // The same with the left button on its other weapon's box: one of the two is in hand, and
    // it is the one whose box is lit.
    let by_left = |who: Who, exact: bool, wait: usize| {
        let mut p = armed(&files, who, exact);
        p.click(Button::Left, p.agent(1));
        p.passes(wait);
        p.click(Button::Left, weapon_box(1));
        p.passes(20);
        (p.shown().1, p.held())
    };
    let mut taken = 0;
    for (who, wait) in all.into_iter().flat_map(|w| (0..6).map(move |n| (w, n))) {
        let (lit, (selected, in_hand)) = by_left(who, false, wait);
        assert_eq!((selected, lit), (1, in_hand), "{who:?} {wait}");
        assert!(in_hand.is_some(), "{who:?} {wait}");
        taken += (in_hand == Some(1)) as usize;
    }
    // (A click while the agent is being selected is lost, as it always was; the others count.)
    assert!(taken >= 12, "{taken}");
    // (The original: the one in hand put away, the other's box lit.)
    let slips = |wait| {
        let (lit, (_, in_hand)) = by_left(Who::Alone, true, wait);
        lit != in_hand
    };
    assert!((0..6).any(slips));
}

/// A weapon put down is gone from the panel before the order is back, and what is clicked where
/// it was is the weapon that has moved up.
#[test]
fn a_weapon_put_down_is_gone_from_the_panel_at_once() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    for who in ALL {
        let mut p = Play::new(&files, 6, who);
        let tell = format!("{who:?}");
        p.click(Button::Right, weapon_box(1));
        p.passes(3);
        let left = [FIRST[0], FIRST[2]];
        assert_eq!(p.shown().0, pictures(&left), "{tell}");
        assert_eq!(
            p.m.world.arms_of_selected().len(),
            3,
            "{tell}: not yet back"
        );
        // A click while it is being put down is lost: nothing is taken, and nothing more goes.
        p.click(Button::Left, weapon_box(1));
        p.passes(24);
        assert_eq!(p.m.world.arms_of_selected().len(), 2, "{tell}");
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&left), None), (0, None)),
            "{tell}"
        );
        p.click(Button::Left, weapon_box(1));
        p.passes(12);
        assert_eq!(p.m.world.arms_of_selected().len(), 2, "{tell}");
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&left), Some(1)), (0, Some(1))),
            "{tell}"
        );
        own_in_hand(&p, &tell);
    }
    // Alone, the same. (The original, seen in it: the weapon clicked goes too.)
    for (exact, left) in [(false, 2), (true, 1)] {
        let mut p = Play::new(&files, 0, Who::Alone);
        p.m.ui.exact = exact;
        p.click(Button::Right, weapon_box(1));
        p.click(Button::Left, weapon_box(1));
        p.passes(24);
        assert_eq!(p.m.world.arms_of_selected().len(), left, "{exact}");
    }
}

/// An agent's key selects it in the pass the key is seen in (not the original's, where it takes
/// two more): what is clicked straight after is for that agent.
#[test]
fn a_key_selects_at_once() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    // The second agent's key, and in the next pass a click on the ground: who goes?
    // (`together`: key and click in one pass.)
    let walk = |who: Who, away: usize, exact: bool, together: bool| {
        let mut p = Play::new(&files, away, who);
        p.m.ui.exact = exact;
        let team: Vec<usize> = p.m.world.team().skip(p.first).collect();
        let key = 0x03 + p.first as u8;
        p.m.key(key);
        if !together {
            p.passes(1);
        }
        p.click(Button::Left, (420, 220, 2, 2));
        p.m.key(key | 0x80);
        p.passes(away + 3);
        let goes = |i: usize| matches!(p.m.world.things[i].state, 2 | 4);
        (goes(team[0]), goes(team[1]), p.held().0, p)
    };
    let all = [ALL[0], ALL[1], ALL[2], ALL[3], Who::Alone];
    for (who, away) in all.into_iter().flat_map(|w| [(w, 0), (w, 4)]) {
        let tell = format!("{who:?}, {away} away");
        let (first, second, selected, _) = walk(who, away, false, true);
        assert_eq!(
            (first, second, selected),
            (false, true, 1),
            "{tell}: in one pass"
        );
        let (first, second, selected, mut p) = walk(who, away, false, false);
        assert_eq!((first, second, selected), (false, true, 1), "{tell}");
        // Back by the first one's key, and its second weapon the pass after.
        let key = 0x02 + p.first as u8;
        p.m.key(key);
        p.passes(1);
        p.m.key(key | 0x80);
        p.click(Button::Left, weapon_box(1));
        p.passes(away + 6);
        assert_eq!(
            (p.shown(), p.held()),
            ((pictures(&FIRST), Some(1)), (0, Some(1))),
            "{tell}"
        );
        own_in_hand(&p, &tell);
    }
    // (The original: the box that lights for the key takes the click, and nobody goes.)
    let (first, second, ..) = walk(ALL[0], 0, true, false);
    assert_eq!((first, second), (false, false));
}
