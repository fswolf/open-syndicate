//! The panel's buttons without a mouse, with a line to the others that takes its time.

use std::collections::VecDeque;
use std::rc::Rc;
use syn_engine::network::{Company, Event, Sent, Turn};
use syn_engine::newgame::NewGame;
use syn_mission::{Buttons, Files, Mission, Others, Quiet, Wish};

/// One player and a hub so many turns away.
struct Far {
    turns: Vec<Turn>,
    on_its_way: VecDeque<Turn>,
    given: usize,
}

impl Others for Far {
    fn come(&self) -> usize {
        self.turns.len()
    }
    fn turn(&self, n: usize) -> Turn {
        self.turns[n].clone()
    }
    fn give(&mut self, order: Sent) {
        self.given += 1;
        let last = self.on_its_way.back_mut().expect("a line");
        last.push(Event::Order(0, order));
    }
    fn played(&mut self, _: usize, _: u32) {}
}

struct Play {
    m: Mission,
    far: Far,
    buttons: Buttons,
    ticks: u32,
}

impl Play {
    /// The first agent has three weapons, the second one.
    fn new(files: &Rc<Files>, away: usize) -> Play {
        let mut roster = NewGame::first().rosters[0];
        roster[0].weapons[..3].copy_from_slice(&[(2, 12), (3, 10), (5, 20)]);
        roster[1].weapons[0] = (2, 12);
        let company = Company {
            roster,
            money: 100_000,
        };
        let m = Mission::begin_network(files.clone(), 90, &[company.clone(), company], 0, None, 0);
        let far = Far {
            turns: Vec::new(),
            on_its_way: vec![Vec::new(); away + 1].into(),
            given: 0,
        };
        let mut play = Play {
            m: m.unwrap(),
            far,
            buttons: Buttons::default(),
            ticks: 0,
        };
        play.passes(20);
        play
    }

    fn passes(&mut self, n: usize) {
        for _ in 0..n {
            self.far.turns.extend(self.far.on_its_way.pop_front());
            self.far.on_its_way.push_back(Vec::new());
            // (Many looks at it in a pass.)
            for _ in 0..12 {
                self.buttons.turn(&mut self.m);
                self.ticks += 2;
                let far: &mut dyn Others = &mut self.far;
                self.m.step_with(self.ticks, &mut Quiet, Some(far));
            }
        }
    }

    fn wish(&mut self, what: Wish) {
        self.buttons.wish(what, &self.m);
    }

    fn in_hand(&self) -> Option<usize> {
        let arms = self.m.world.arms_of_selected();
        arms.iter().position(|a| a.in_hand)
    }

    fn key(&mut self, byte: u8) {
        self.m.key(byte);
        self.passes(2);
        self.m.key(byte | 0x80);
    }
}

#[test]
fn a_weapon_is_taken_and_put_away_once_however_far_the_others_are() {
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    for away in [0, 1, 3, 6, 12] {
        let mut p = Play::new(&files, away);
        assert_eq!(p.m.world.arms_of_selected().len(), 3);
        let rest = 8 + away;
        let given = p.far.given;
        for (wishes, want) in [
            (&[Wish::Arm(1)][..], Some(0)),
            (&[Wish::Arm(1)], Some(1)),
            (&[Wish::Holster], None),
            (&[Wish::Holster], Some(1)),
            (&[Wish::Arm(-1)], Some(0)),
            (&[Wish::Arm(-1)], Some(2)),
            (&[Wish::Arm(1), Wish::Arm(1)], Some(1)),
            (&[Wish::Holster, Wish::Holster], Some(1)),
            (&[Wish::Arm(1), Wish::Holster], None),
        ] {
            wishes.iter().for_each(|&w| p.wish(w));
            p.passes(rest * wishes.len() + 6);
            assert_eq!(p.in_hand(), want, "{away} away: {wishes:?}");
            // And so it stays.
            p.passes(rest);
            assert_eq!(p.in_hand(), want, "{away} away, after: {wishes:?}");
        }
        assert!(p.far.given - given <= 20, "{away}: {}", p.far.given - given);
        // The agent is changed and at once a weapon asked for: it is the new one's.
        p.key(0x03);
        p.wish(Wish::Arm(1));
        p.passes(2 * rest + 6);
        assert_eq!((p.m.world.selected(), p.in_hand()), (1, Some(0)));
        p.key(0x02);
        p.passes(rest);
        assert_eq!((p.m.world.selected(), p.in_hand()), (0, None), "{away}");
    }
}

#[test]
fn what_cannot_be_done_now_is_done_when_it_can_or_forgotten() {
    use syn_engine::command::{Button, Mode};
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let files = Rc::new(Files::load(&dir).unwrap());
    let mut p = Play::new(&files, 0);
    // With a button of the mouse down the panel takes nothing.
    p.m.mouse = (300, 200);
    p.m.press(Button::Right, (300, 200));
    p.passes(3);
    p.wish(Wish::Group);
    p.passes(5);
    assert_eq!(p.m.ui.mode, Mode::One);
    p.m.release(Button::Right);
    p.passes(5);
    assert_eq!(p.m.ui.mode, Mode::Group);
    p.wish(Wish::Group);
    p.passes(5);
    assert_eq!(p.m.ui.mode, Mode::One);
    // Down for long, it is forgotten.
    p.m.press(Button::Right, (300, 200));
    p.wish(Wish::Arm(1));
    p.wish(Wish::Group);
    p.passes(40);
    p.m.release(Button::Right);
    p.passes(10);
    assert_eq!((p.in_hand(), p.m.ui.mode), (None, Mode::One));
}
