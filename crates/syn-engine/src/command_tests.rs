//! Unit tests of the player's hand; expectations worked out by hand from
//! 0x2C880, 0x2D610 and the panel's button routines (0x2E7A0, 0x2E560,
//! 0x2EAD0, 0x2F7E0).
//! It is the original's hand that is tested: `Ui::exact`. What the game puts right in it
//! (`World::hand`, `World::decide`) is tested where it is played, in `syn-mission`'s `far.rs`.

use crate::{
    command::{weapon_box, Box, Button, Input, Mode, Ui, AGENT_BOX, GROUP_BAR},
    orders::Order,
    orders_tests::{gun, gun_at, man, person},
    panel::Draw,
    testing::{car, flat},
    thing::{flag, Body, Level, Thing},
    World,
};

fn to_the_letter(w: &World) -> Ui {
    let (mut ui, _) = Ui::begin(w);
    ui.exact = true;
    ui
}

const TEAM: u16 = 0x0402;
/// A place on the map part of the screen.
const MAP: (u16, u16) = (384, 200);
const CAR: u16 = 23_554;

/// The team in records 0..=3 (x = 0x4080 + 0x100 n, y = 0x4080) and others.
fn world(others: Vec<Thing>) -> World {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend(others);
    let mut w = flat(things);
    // All levels at rest, as the game leaves an agent's.
    for i in 0..4 {
        w.ped_mut(i).levels = [REST; 3];
    }
    w
}

const REST: Level = Level {
    lag: 0x80,
    now: 0x80,
    aim: 0x80,
    forced: 0,
};

/// The mouse on the map, over nothing, at a point.
fn on_map() -> Input {
    Input {
        mouse: MAP,
        at: (0x5000, 0x5100, 0x100),
        ..Input::default()
    }
}

/// One pass: the hand, its order carried out, the rest of the pass.
fn pass(w: &mut World, ui: &mut Ui, inp: &Input) -> Order {
    let (order, _) = w.command(ui, inp);
    if order.code != 0 {
        w.order(0, order);
    }
    ui.end_pass(w);
    order
}

fn code_a(o: Order) -> (u8, u16) {
    (o.code, o.a)
}

/// A world and a hand past the start of a mission: agent 1 selected, its
/// box chosen and drawn, nothing waiting.
fn settled(others: Vec<Thing>) -> (World, Ui) {
    let mut w = world(others);
    let mut ui = to_the_letter(&w);
    for _ in 0..3 {
        pass(&mut w, &mut ui, &on_map());
    }
    (w, ui)
}

fn click(ui: &mut Ui, b: Button, at: (u16, u16)) {
    ui.press(b, at);
    ui.release(b);
}

fn middle((x, y, w, h): (u16, u16, u16, u16)) -> (u16, u16) {
    (x + w / 2, y + h / 2)
}

#[test]
fn the_screen_is_set_up_on_the_first_of_the_team() {
    let w = world(vec![]);
    let (ui, asked) = Ui::begin(&w);
    assert_eq!(
        (ui.pick, ui.chosen, ui.mode, ui.slot),
        (1, true, Mode::One, 0)
    );
    assert_eq!(asked.look_at, Some((0x4080, 0x4080, w.things[0].z)));
    // The first record not in the team: the second is picked.
    let mut w = world(vec![]);
    w.ped_mut(0).kind = 2;
    let (ui, asked) = Ui::begin(&w);
    assert_eq!((ui.pick, ui.chosen), (2, true));
    assert_eq!(asked.look_at.map(|p| p.0), Some(0x4180));
}

#[test]
fn an_agent_is_selected_through_its_box() {
    let mut w = world(vec![]);
    let mut ui = to_the_letter(&w);
    let quiet = on_map();
    // Pass 1: the agent chosen at set-up is selected (order 6) and its box
    // becomes the chosen one. Pass 2: the box, still to be redrawn, reports
    // itself, and the agent is selected once more. Pass 3: quiet.
    let got: Vec<(u8, u16)> = (0..3)
        .map(|_| code_a(pass(&mut w, &mut ui, &quiet)))
        .collect();
    assert_eq!(got, [(6, 0), (6, 0), (0, 0)]);
    assert_eq!(
        ui.agent_boxes[0],
        Box {
            state: 3,
            redraw: 0
        }
    );
    // The key 3: the pass it is read in only notes the pick; on the next the
    // third box is chosen and the first let go; on the one after it reports
    // itself and order 6 follows.
    let key = Input {
        pick_key: Some(3),
        ..quiet
    };
    assert_eq!(pass(&mut w, &mut ui, &key).code, 0);
    assert_eq!((ui.pick, ui.chosen), (3, false));
    assert_eq!(pass(&mut w, &mut ui, &quiet).code, 0);
    assert_eq!(
        (ui.agent_boxes[0], ui.agent_boxes[2]),
        (
            Box {
                state: 1,
                redraw: 1
            },
            Box {
                state: 3,
                redraw: 1
            }
        )
    );
    assert_eq!(code_a(pass(&mut w, &mut ui, &quiet)), (6, 2));
    assert_eq!(w.players[0].selected, 2);
    assert_eq!(pass(&mut w, &mut ui, &quiet).code, 0);
    // A place nobody of the team fills cannot be picked that way.
    w.ped_mut(3).kind = 2;
    let key = Input {
        pick_key: Some(4),
        ..quiet
    };
    let got: Vec<u8> = [key, quiet, quiet, quiet]
        .iter()
        .map(|i| pass(&mut w, &mut ui, i).code)
        .collect();
    assert_eq!(got, [0, 0, 0, 0]);
    assert_eq!(w.players[0].selected, 2);
}

#[test]
fn a_click_lasts_two_passes() {
    let w = world(vec![]);
    let mut ui = to_the_letter(&w);
    ui.press(Button::Left, MAP);
    assert_eq!((ui.left_click, ui.left_held, ui.click_at), (1, true, MAP));
    // Held down, a second press is not a new click.
    ui.end_pass(&w);
    ui.press(Button::Left, (1, 1));
    assert_eq!((ui.left_click, ui.click_at), (2, MAP));
    ui.end_pass(&w);
    assert_eq!((ui.left_click, ui.left_held), (0, true));
    ui.release(Button::Left);
    assert!(!ui.left_held);
}

#[test]
fn a_left_click_on_the_map() {
    // On nothing: walk to the point (order 3).
    let (mut w, mut ui) = settled(vec![man(8, 1)]);
    click(&mut ui, Button::Left, MAP);
    let o = pass(&mut w, &mut ui, &on_map());
    assert_eq!((o.code, o.a, o.b, o.c), (3, 0x5000, 0x5100, 0x100));
    assert_eq!((ui.left_click, w.things[0].state), (0, 0x02));
    // The click was used: nothing more on the next pass.
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    // On someone else: go to that one (order 4, with the last thing found).
    let other = person(8);
    let over = |person: u16, last: u16| Input {
        person,
        last,
        ..on_map()
    };
    click(&mut ui, Button::Left, MAP);
    assert_eq!(
        code_a(pass(&mut w, &mut ui, &over(other, other))),
        (4, other)
    );
    // On the selected agent itself: stop (order 0x18).
    click(&mut ui, Button::Left, MAP);
    assert_eq!(
        pass(&mut w, &mut ui, &over(person(0), person(0))).code,
        0x18
    );
    assert_eq!(w.things[0].state, 0);
    // On another of the team, one agent at a time: that agent is picked and
    // nothing ordered; its box takes the click that is still waiting (so the
    // mode stays one agent) and reports a pass later.
    click(&mut ui, Button::Left, MAP);
    assert_eq!(pass(&mut w, &mut ui, &over(person(2), person(2))).code, 0);
    assert_eq!((ui.pick, ui.left_click), (3, 2));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!((ui.left_click, ui.panel_left), (0, true));
    assert_eq!(code_a(pass(&mut w, &mut ui, &on_map())), (6, 2));
    assert_eq!((ui.mode, ui.panel_left), (Mode::One, false));
}

#[test]
fn things_on_the_map_to_use() {
    let mut vehicle = Thing {
        ptr: CAR,
        state: 0x01,
        ..car(0, 0x41, 0, 0)
    };
    let (mut w, mut ui) = settled(vec![vehicle, gun(0, 2, 12)]);
    // A vehicle: get in (order 9). A weapon: pick it up (order 5).
    let over_car = Input {
        vehicle: CAR,
        last: CAR,
        ..on_map()
    };
    click(&mut ui, Button::Left, MAP);
    assert_eq!(code_a(pass(&mut w, &mut ui, &over_car)), (9, CAR));
    let over_gun = Input {
        weapon: gun_at(0),
        last: gun_at(0),
        ..on_map()
    };
    click(&mut ui, Button::Left, MAP);
    assert_eq!(code_a(pass(&mut w, &mut ui, &over_gun)), (5, gun_at(0)));
    // The vehicle the agent is in: get out (order 0x19).
    if let Body::Car(c) = &mut vehicle.body {
        c.driver = person(0);
    }
    let (mut w, mut ui) = settled(vec![vehicle]);
    w.ped_mut(0).vehicle = CAR;
    click(&mut ui, Button::Left, MAP);
    assert_eq!(pass(&mut w, &mut ui, &over_car).code, 0x19);
}

/// The first agent carrying weapon records 0 and 1 (types, ammunition),
/// with the first in hand if asked.
fn armed(kinds: [(u8, i16); 2], in_hand: bool) -> (World, Ui) {
    let mut guns = [
        gun(0, kinds[0].0, kinds[0].1),
        gun(1, kinds[1].0, kinds[1].1),
    ];
    if let Body::Weapon(g) = &mut guns[0].body {
        g.next = gun_at(1);
    }
    let mut w = world(guns.to_vec());
    w.ped_mut(0).weapon = gun_at(0);
    if in_hand {
        w.ped_mut(0).in_hand = gun_at(0);
    }
    let mut ui = to_the_letter(&w);
    for _ in 0..4 {
        pass(&mut w, &mut ui, &on_map());
    }
    (w, ui)
}

#[test]
fn the_right_button_shoots() {
    // No weapon in hand: nothing.
    let (mut w, mut ui) = armed([(2, 12), (5, 49)], false);
    click(&mut ui, Button::Right, MAP);
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    // A pistol (type 2) in hand: one order 8 for the click — at the point,
    // at a person 128 up, at a vehicle 128 up; not at the agent itself.
    let (mut w, mut ui) = armed([(2, 12), (5, 49)], true);
    ui.press(Button::Right, MAP);
    let o = pass(&mut w, &mut ui, &on_map());
    assert_eq!((o.code, o.a, o.b, o.c), (8, 0x5000, 0x5100, 0x100));
    // Still down, but a pistol does not go on firing.
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    ui.release(Button::Right);
    w.things[0].state = 0;
    let z = w.things[2].z;
    ui.press(Button::Right, MAP);
    let at_two = Input {
        person: person(2),
        ..on_map()
    };
    let o = pass(&mut w, &mut ui, &at_two);
    assert_eq!(
        (o.code, o.a, o.b, o.c),
        (8, 0x4280, 0x4080, (z + 0x80) as u16)
    );
    ui.release(Button::Right);
    ui.end_pass(&w);
    ui.end_pass(&w);
    ui.press(Button::Right, MAP);
    let at_self = Input {
        person: person(0),
        ..on_map()
    };
    assert_eq!(pass(&mut w, &mut ui, &at_self).a, 0x5000);
    // A type-5 weapon goes on for as long as the button is down.
    let (mut w, mut ui) = armed([(5, 49), (2, 12)], true);
    ui.press(Button::Right, MAP);
    let codes: Vec<u8> = (0..3)
        .map(|_| pass(&mut w, &mut ui, &on_map()).code)
        .collect();
    assert_eq!(codes, [8, 8, 8]);
    ui.release(Button::Right);
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
}

#[test]
fn both_buttons_are_panic() {
    let (mut w, mut ui) = settled(vec![]);
    ui.press(Button::Left, MAP);
    ui.press(Button::Right, MAP);
    let o = pass(&mut w, &mut ui, &on_map());
    assert_eq!((o.code, o.a, o.b, o.c), (0x11, 0x5000, 0x5100, 0x100));
    assert_eq!((ui.left_click, ui.right_click), (0, 0));
    // All three level groups aimed at the top by that order.
    assert!(w.ped(0).levels.iter().all(|l| l.aim == 0xFF));
}

#[test]
fn the_weapon_boxes() {
    let (mut w, mut ui) = armed([(2, 12), (5, 49)], false);
    // A box for each weapon carried; the rest empty.
    let states: Vec<u8> = ui.weapon_boxes.iter().map(|b| b.state).collect();
    assert_eq!(states, [1, 1, 0, 0, 0, 0, 0, 0]);
    // A left click on the second box: the box is chosen on the pass that
    // sees the click, reports itself on the next, and the weapon is taken in
    // hand (order 7).
    click(&mut ui, Button::Left, middle(weapon_box(1)));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(
        (ui.weapon_boxes[1].state, ui.panel_left, ui.left_click),
        (3, true, 0)
    );
    assert_eq!(code_a(pass(&mut w, &mut ui, &on_map())), (7, gun_at(1)));
    assert_eq!((ui.slot, w.ped(0).in_hand), (2, gun_at(1)));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    // The same box again: put away (order 0x0B), and no box chosen.
    click(&mut ui, Button::Left, middle(weapon_box(1)));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0x0B);
    assert_eq!((ui.slot, w.ped(0).in_hand), (0, 0));
    // A right click on the first box: put down (order 0x0A, the weapon).
    for _ in 0..3 {
        pass(&mut w, &mut ui, &on_map());
    }
    click(&mut ui, Button::Right, middle(weapon_box(0)));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(code_a(pass(&mut w, &mut ui, &on_map())), (0x0A, gun_at(0)));
    // An empty box takes no click.
    click(&mut ui, Button::Left, middle(weapon_box(5)));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(ui.weapon_boxes[5].state, 0);
}

#[test]
fn the_group_bar() {
    let (mut w, mut ui) = settled(vec![]);
    // Pressed: chosen on that pass; reporting itself on the next, it turns
    // the mode to the group and shows all four agent boxes chosen. From
    // then on every order has 0x20 added — "no order" too.
    click(&mut ui, Button::Left, middle(GROUP_BAR));
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(ui.mode, Mode::One);
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0x20);
    assert_eq!(ui.mode, Mode::Group);
    // (The boxes are marked for one redraw only, which the same pass does:
    // none of them reports itself, and the selected agent stays.)
    assert_eq!(
        ui.agent_boxes,
        [Box {
            state: 3,
            redraw: 0
        }; 4]
    );
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0x20);
    assert_eq!(w.players[0].selected, 0);
    // A click on the map: the group walks (0x23); on one of the team: the
    // group gathers round the point (0x3A).
    click(&mut ui, Button::Left, MAP);
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0x23);
    click(&mut ui, Button::Left, MAP);
    let over = Input {
        person: person(1),
        last: person(1),
        ..on_map()
    };
    assert_eq!(pass(&mut w, &mut ui, &over).code, 0x3A);
    // Pressed again: back to one agent.
    ui.end_pass(&w);
    ui.end_pass(&w);
    click(&mut ui, Button::Left, middle(GROUP_BAR));
    pass(&mut w, &mut ui, &on_map());
    assert_eq!(pass(&mut w, &mut ui, &on_map()).code, 0);
    assert_eq!(ui.mode, Mode::One);
}

#[test]
fn what_the_hand_does_by_itself() {
    // A spent weapon in hand is changed for another of its type (order 0x16).
    let (mut w, mut ui) = armed([(2, 12), (2, 12)], true);
    if let Body::Weapon(g) = &mut w.things[4].body {
        g.ammo = -1;
    }
    assert_eq!(code_a(pass(&mut w, &mut ui, &on_map())), (0x16, 2));
    assert_eq!(w.ped(0).in_hand, gun_at(1));
    // Standing with a weapon in hand, the second and third level groups both
    // aimed above where they are: order 0x0F towards the way the agent
    // faces — 1024 x the sine and cosine of heading 0x40 (256, 0) over 256.
    let (mut w, mut ui) = armed([(2, 12), (5, 49)], true);
    w.things[0].facing = 0x40;
    for g in [1, 2] {
        w.ped_mut(0).levels[g] = Level { aim: 0xC0, ..REST };
    }
    let o = pass(&mut w, &mut ui, &on_map());
    assert_eq!(
        (o.code, o.a, o.b, o.c),
        (0x0F, 0x4080 + 1024, 0x4080, 0x100)
    );
    // The selected agent down: the next of the team that is up is chosen.
    let (mut w, mut ui) = settled(vec![]);
    w.things[0].flags |= flag::DOWN;
    assert_eq!(code_a(pass(&mut w, &mut ui, &on_map())), (6, 1));
    assert_eq!(w.players[0].selected, 1);
    // A fallen agent's box: its first drawing marks it to be drawn once
    // more (0x2EE30), the second ends the matter. Only for those put in.
    let (mut w, mut ui) = settled(vec![]);
    w.things[2].flags |= flag::DOWN;
    ui.drawn(&w);
    assert_eq!((ui.fallen[2], ui.agent_boxes[2].redraw), (1, 1));
    ui.drawn(&w);
    assert_eq!((ui.fallen[2], ui.agent_boxes[2].redraw), (2, 0));
    w.things[3].flags |= flag::DOWN;
    w.ped_mut(3).kind &= !crate::thing::kind::IN_TEAM;
    ui.drawn(&w);
    assert_eq!((ui.fallen[3], ui.agent_boxes[3].redraw), (0, 0));
    // The D key: order 0x10, before anything else.
    let (mut w, mut ui) = settled(vec![]);
    let d = Input {
        destruct: true,
        ..on_map()
    };
    assert_eq!(pass(&mut w, &mut ui, &d).code, 0x10);
}

#[test]
fn the_scanner_and_the_level_bars() {
    let (mut w, mut ui) = settled(vec![]);
    let z = w.things[0].z;
    // The mouse on the scanner, 10 right of its middle and 5 above: a left
    // click walks the agent 32 a pixel from where it stands.
    let spot = (0x40 + 10, 0x150 - 5);
    let on_scanner = Input {
        mouse: spot,
        ..Input::default()
    };
    click(&mut ui, Button::Left, spot);
    let o = pass(&mut w, &mut ui, &on_scanner);
    assert_eq!(
        (o.code, o.a, o.b, o.c),
        (3, 0x4080 + 320, 0x4080 - 160, (z + 0x80) as u16)
    );
    // A right click there asks for the place to be shown.
    click(&mut ui, Button::Right, spot);
    let (order, asked) = w.command(&mut ui, &on_scanner);
    let (x, y) = (w.things[0].x, w.things[0].y);
    assert_eq!(
        (order.code, asked.look_at),
        (0, Some((x + 320, y - 160, z + 0x80)))
    );
    ui.end_pass(&w);
    ui.end_pass(&w);
    // The left button held on the top bar of the second agent's box, 27
    // pixels along: the first level group of agent 1 to 27 x 256 / 55 = 125.
    let (bx, by, _, _) = AGENT_BOX[1];
    let on_bar = |band: u16, px: u16| (bx + 4 + px, by + band);
    ui.press(Button::Left, on_bar(0x30, 27));
    let at = |mouse: (u16, u16)| Input {
        mouse,
        ..Input::default()
    };
    let o = pass(&mut w, &mut ui, &at(on_bar(0x30, 27)));
    assert_eq!((o.code, o.a, o.b), (0x0C, 1, 125));
    assert_eq!(w.ped(1).levels[0].aim, 125);
    // Dragged past the end: 255. The middle band is the third group (0x0E),
    // the bottom one the second (0x0D).
    let o = pass(&mut w, &mut ui, &at(on_bar(0x30, 0x60)));
    assert_eq!((o.code, o.b), (0x0C, 255));
    ui.release(Button::Left);
    ui.end_pass(&w);
    ui.press(Button::Left, on_bar(0x40, 0));
    assert_eq!(
        code_a(pass(&mut w, &mut ui, &at(on_bar(0x40, 0)))),
        (0x0E, 1)
    );
    ui.release(Button::Left);
    ui.end_pass(&w);
    ui.end_pass(&w);
    ui.press(Button::Left, on_bar(0x50, 0));
    assert_eq!(
        code_a(pass(&mut w, &mut ui, &at(on_bar(0x50, 0)))),
        (0x0D, 1)
    );
}

// The panel's drawing (0x2D0E0: 0x2E4A0 for the buttons, 0x2EE30 for the
// agents and the weapons' bars); expectations worked out from the listings.

fn rect(x: i32, y: i32, w: i32, h: i32, colour: u8) -> Draw {
    Draw::Rect { x, y, w, h, colour }
}

/// What a pass draws for the level bar of group `g` of the first agent.
fn bar_of(l: Level, g: usize) -> Vec<Draw> {
    let mut w = world(vec![]);
    w.ped_mut(0).levels[g] = l;
    let mut ui = to_the_letter(&w);
    let dy = [0x30, 0x4C, 0x3E][g];
    ui.draw(&w)
        .into_iter()
        .filter(|d| match *d {
            Draw::Rect { x, y, .. } | Draw::Upright { x, y, .. } => x < 64 && y == dy,
            _ => false,
        })
        .collect()
}

#[test]
fn the_panel_at_the_start() {
    let mut w = world(vec![]);
    (0..4).for_each(|i| w.ped_mut(i).health = 16);
    let mut ui = to_the_letter(&w);
    let first = ui.draw(&w);
    // Thirteen buttons, all marked: the four agent boxes (pictures 0xD4, +4,
    // +8, +12; state 1 adds nothing), eight empty weapon boxes (0xD4 +
    // 0x49), the group bar (0xD4 + 0x3D), in the order of the three tables.
    let pictures: Vec<(u16, i32, i32)> = first
        .iter()
        .filter_map(|d| match *d {
            Draw::Picture { anim, x, y } => Some((anim, x, y)),
            _ => None,
        })
        .collect();
    assert_eq!(pictures.len(), 13);
    assert_eq!(
        pictures[..4],
        [(0xD4, 0, 0), (0xD8, 64, 0), (0xDC, 0, 100), (0xE0, 64, 100)]
    );
    assert_eq!(
        (pictures[4], pictures[9]),
        ((0x11D, 0, 208), (0x11D, 32, 240))
    );
    assert_eq!(pictures[12], (0x111, 0, 90));
    // Then each agent: three bars — the black ground, two boxes of no width
    // (lag, now and aim are all 0x80: 27 of the bar's 55), the mark at 4 +
    // 27 — the health bar (nothing to black out; 36 high for 16) and the
    // agent itself. For the second agent, whose box is at (64, 0):
    let second: Vec<Draw> = first.iter().skip(13 + 15).take(15).copied().collect();
    assert_eq!(
        second[..4],
        [
            rect(68, 0x30, 0x37, 10, 0),
            rect(95, 0x30, 0, 10, 6),
            rect(95, 0x30, 0, 10, 0xE),
            Draw::Upright {
                x: 95,
                y: 0x30,
                to: 0x39,
                colour: 0xC
            },
        ]
    );
    // The third level group's bar is the middle one, the second's the lowest.
    assert_eq!(
        (second[4], second[8]),
        (rect(68, 0x3E, 0x37, 10, 0), rect(68, 0x4C, 0x37, 10, 0))
    );
    assert_eq!(
        (second[5], second[9]),
        (rect(95, 0x3E, 0, 10, 7), rect(95, 0x4C, 0, 10, 5))
    );
    assert_eq!(
        second[12..],
        [
            rect(64 + 0x34, 6 + 36, 6, 0, 0),
            rect(64 + 0x34, 6, 6, 36, 0xC),
            Draw::Figure {
                thing: 1,
                x: 64 + 0x20,
                y: 0x26
            },
        ]
    );
    assert_eq!(first.len(), 13 + 4 * 15);
    // The marks were 2: the buttons once more, and nothing else that has
    // not changed — but the agents, every pass.
    let again = ui.draw(&w);
    assert_eq!(
        again
            .iter()
            .filter(|d| matches!(d, Draw::Picture { .. }))
            .count(),
        13
    );
    assert_eq!(again.len(), 13 + 4);
    assert!(ui.draw(&w).iter().all(|d| d.passing()));
    // What the start itself draws: the strip under the agents, the
    // scanner's square.
    assert_eq!(
        Ui::first_draws(),
        [
            Draw::Picture {
                anim: 0xF6,
                x: 0,
                y: 0xBE
            },
            rect(0, 0x110, 0x80, 0x80, 8)
        ]
    );
}

#[test]
fn the_level_bars() {
    let l = |lag, now, aim| Level {
        lag,
        now,
        aim,
        forced: 0,
    };
    // 255 aimed for from 128: 55 and 27. The aim lies beyond the level and
    // the lag: its box (28 wide, the lighter colour) first.
    assert_eq!(
        bar_of(l(0x80, 0x80, 0xFF), 0)[1..3],
        [rect(31, 0x30, 28, 10, 0xE), rect(31, 0x30, 0, 10, 6)]
    );
    // Level 100 (21), aim 50 (10), lag 200 (43): the aim below both, the
    // same order; a box of width below 0 runs to the left.
    assert_eq!(
        bar_of(l(200, 100, 50), 2)[1..],
        [
            rect(25, 0x3E, -11, 10, 0xF),
            rect(25, 0x3E, 22, 10, 7),
            Draw::Upright {
                x: 25,
                y: 0x3E,
                to: 0x47,
                colour: 0xC
            }
        ]
    );
    // Level 21, aim 200 (43), lag 255 (55): the aim not beyond the lag —
    // the lag's box first.
    assert_eq!(
        bar_of(l(255, 100, 200), 1)[1..3],
        [rect(25, 0x4C, 34, 10, 5), rect(25, 0x4C, 22, 10, 0xD)]
    );
}

#[test]
fn health_and_the_fallen() {
    let mut w = world(vec![]);
    (0..4).for_each(|i| w.ped_mut(i).health = 16);
    let mut ui = to_the_letter(&w);
    ui.draw(&w);
    ui.draw(&w);
    // Health 8 of 16: what stood (36 high) blacked out, 18 drawn.
    w.ped_mut(0).health = 8;
    let d = ui.draw(&w);
    assert_eq!(
        d[..2],
        [rect(0x34, 6, 6, 36, 0), rect(0x34, 6 + 18, 6, 18, 0xC)]
    );
    // Below 0: blacked out, nothing drawn and nothing noted, so it is
    // blacked out again every pass.
    w.ped_mut(0).health = -1i16 as _;
    for _ in 0..2 {
        assert_eq!(ui.draw(&w)[0], rect(0x34, 6 + 18, 6, 18, 0));
    }
    // Down: the agent alone is drawn, and the first time its box is marked.
    w.things[2].flags |= flag::DOWN;
    let d = ui.draw(&w);
    assert!(d.contains(&Draw::Figure {
        thing: 2,
        x: 0x20,
        y: 100 + 0x26
    }));
    assert_eq!((ui.fallen[2], ui.agent_boxes[2].redraw), (1, 1));
    // While a box waits to be drawn, what was drawn for its agent is
    // forgotten (by the hand's part of the next pass): all of it again.
    w.ped_mut(0).health = 16;
    ui.draw(&w);
    ui.agent_boxes[0].redraw = 2;
    w.command(&mut ui, &on_map());
    assert_eq!(ui.shown[0], [0; 10]);
    assert_eq!(
        ui.draw(&w)
            .iter()
            .filter(|d| matches!(d, Draw::Rect { x, .. } if *x < 64))
            .count(),
        11
    );
}

#[test]
fn the_weapons_bars() {
    // A type-2 weapon with 5 of its 12 rounds: its box shows 6 x 23 / 13 =
    // 10. One of type 1, which has no bar: what was noted for its box (1,
    // from the start) was forgotten while the box waited to be drawn, and
    // nothing has been drawn since.
    let (mut w, mut ui) = armed([(2, 5), (1, 0)], false);
    assert_eq!(ui.ammo_shown[..2], [10, 0]);
    assert_eq!(ui.weapon_pictures[..3], [0x4F, 0x4B, 0x49]);
    // A round less: the old bar painted out in colour 8, the new one drawn.
    if let Body::Weapon(g) = &mut w.things[4].body {
        g.ammo = 3;
    }
    let d: Vec<Draw> = ui.draw(&w).into_iter().filter(|d| !d.passing()).collect();
    assert_eq!(
        d,
        [
            rect(4, 208 + 0x18, 10, 4, 8),
            rect(4, 208 + 0x18, 7, 4, 0xE)
        ]
    );
    // Spent (-1): painted out, nothing drawn, and noted as 0.
    if let Body::Weapon(g) = &mut w.things[4].body {
        g.ammo = -1;
    }
    let d: Vec<Draw> = ui.draw(&w).into_iter().filter(|d| !d.passing()).collect();
    assert_eq!(
        (d, ui.ammo_shown[0]),
        (vec![rect(4, 208 + 0x18, 7, 4, 8)], 0)
    );
    // A box that waits to be drawn forgets its bar.
    ui.ammo_shown[0] = 9;
    ui.weapon_boxes[0].redraw = 1;
    w.command(&mut ui, &on_map());
    assert_eq!(ui.ammo_shown[0], 0);
}
