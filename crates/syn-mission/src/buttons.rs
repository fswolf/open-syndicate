//! The panel's buttons pressed by whoever has no mouse to go to them with (**not the
//! original's**): the weapon after the one in hand, one put away or taken out, orders to all or to
//! one, a look at the agent. Each is the click on the panel that does it, made when the panel can
//! take one, and the original's orders come of it. In a game with others an order takes its time
//! to come back: it all goes by the mission as the hand sees it meanwhile (`syn_engine::ahead`),
//! what is wanted next goes by what was wanted before it, and nothing is clicked twice for having
//! to be waited for.

use crate::{Mission, On};
use std::collections::VecDeque;
use syn_engine::command::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// The weapon so many after the one in hand, of those that are not spent.
    Arm(isize),
    /// The weapon in hand put away; or the one put away last taken out, or the first there is.
    Holster,
    /// Orders to one agent, or to all.
    Group,
    /// The selected agent brought into view.
    Look,
}

/// So many passes something is waited for. A panel being drawn takes no click, and nor does it
/// with a button of the mouse down.
const PATIENCE: u64 = 30;
/// There is a box for so many weapons.
const BOXES: usize = 8;

/// A weapon on its way into the hand, or out of it: which of those carried.
#[derive(Debug, Clone, Copy)]
struct Arming {
    n: usize,
    out: bool,
    /// Whose.
    agent: u16,
    /// The click that orders it is made.
    sent: bool,
    until: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Buttons {
    wishes: VecDeque<Wish>,
    /// Until when the first of them is waited for.
    until: u64,
    arming: Option<Arming>,
    /// The weapon put away last.
    away: usize,
}

impl Buttons {
    pub fn wish(&mut self, what: Wish, m: &Mission) {
        if self.wishes.is_empty() {
            self.until = m.world.tick + PATIENCE;
        }
        self.wishes.push_back(what);
    }

    /// As much of it done as can be now. To be called before each step of the mission.
    pub fn turn(&mut self, m: &mut Mission) {
        let now = m.world.tick;
        self.arm(m);
        while let Some(&what) = self.wishes.front() {
            if now <= self.until && !self.begin(what, m) {
                break;
            }
            self.wishes.pop_front();
            self.until = now + PATIENCE;
            self.arm(m);
        }
    }

    /// Whether it was begun, or there is nothing to it.
    fn begin(&mut self, what: Wish, m: &mut Mission) -> bool {
        match what {
            Wish::Arm(by) => self.next(by, m),
            Wish::Holster => self.holster(m),
            // (In the order they are wished for.)
            _ if self.arming.is_some_and(|a| !a.sent) => false,
            Wish::Group => m.click_panel(Button::Left, On::Group),
            Wish::Look => match m.ui.pick {
                n @ 1..=4 => m.click_panel(Button::Right, On::Agent(n as usize - 1)),
                _ => true,
            },
        }
    }

    /// The one in hand as it will be, and those that can be taken; `None` while an order is on
    /// its way: for that one, or for another agent to be the selected one.
    fn arms(&self, m: &mut Mission) -> Option<(Option<usize>, Vec<usize>)> {
        let on_its_way = self.arming.is_some_and(|a| a.sent);
        if on_its_way || m.ui.pick != m.world.selected() + 1 {
            return None;
        }
        let arms = m.arms();
        let good = (0..arms.len().min(BOXES)).filter(|&n| !arms[n].spent);
        let now = match self.arming {
            Some(a) => (!a.out).then_some(a.n),
            None => arms.iter().position(|a| a.in_hand),
        };
        Some((now, good.collect()))
    }

    fn next(&mut self, by: isize, m: &mut Mission) -> bool {
        let Some((now, good)) = self.arms(m) else {
            return false;
        };
        let at = now.and_then(|now| good.iter().position(|&n| n == now));
        let to = match (at, by > 0) {
            (Some(at), _) => (at as isize + by).rem_euclid(good.len() as isize) as usize,
            (None, true) => 0,
            (None, false) => good.len().wrapping_sub(1),
        };
        if let Some(&n) = good.get(to).filter(|&&n| now != Some(n)) {
            self.wanted(n, false, m);
        }
        true
    }

    fn holster(&mut self, m: &mut Mission) -> bool {
        let Some((now, good)) = self.arms(m) else {
            return false;
        };
        if let Some(n) = now {
            self.away = n;
            self.wanted(n, true, m);
        } else {
            let away = good.iter().find(|&&n| n == self.away);
            if let Some(&n) = away.or(good.first()) {
                self.wanted(n, false, m);
            }
        }
        true
    }

    fn wanted(&mut self, n: usize, out: bool, m: &Mission) {
        self.arming = Some(Arming {
            n,
            out,
            agent: m.world.selected(),
            sent: false,
            until: m.world.tick + PATIENCE,
        });
    }

    /// The box is clicked. A click on the one chosen last puts the weapon away, and on any other
    /// takes it in hand: so it is known which of the two it was, and whether there is to be
    /// another.
    fn arm(&mut self, m: &mut Mission) {
        let Some(a) = &mut self.arming else { return };
        let arms = m.arms();
        let in_hand = arms.get(a.n).is_some_and(|w| w.in_hand);
        let there = in_hand != a.out;
        let chosen = m.ui.slot as usize == a.n + 1;
        let done = there && (a.sent || !a.out || !chosen);
        let gone = a.n >= arms.len() || a.agent != m.world.selected();
        if done || gone || m.world.tick > a.until {
            self.arming = None;
            return;
        }
        // (Not while any of them is being drawn, or the one in hand is not the one chosen, which
        // it soon will be: of two that say at once that they were clicked only the first is
        // heard.)
        let boxes = &m.ui.weapon_boxes;
        let held = arms.iter().position(|w| w.in_hand);
        let settled = held.is_none_or(|n| m.ui.slot as usize == n + 1);
        let still = settled && boxes.iter().all(|b| b.redraw == 0);
        let ready = !a.sent && still && boxes[a.n].state != 0;
        if ready && m.click_panel(Button::Left, On::Weapon(a.n)) {
            a.sent = chosen == a.out;
        }
    }
}
