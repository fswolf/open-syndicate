//! The hand's orders on their way. **Not the original's**, whose machines each carry a hand's
//! order out in the pass it is made in: the hand is written for that, and what it reads a pass
//! later is the mission with its order done. With others over a network an order is carried out
//! by all in a turn to come, some passes on. Left to read the mission as it stands until then,
//! the hand sees an agent still selected that it has changed, and a weapon still in hand that it
//! has put away: the weapon boxes fill with the other agent's weapons and stay so, and a click on
//! one orders that agent's weapon into this one's hand.
//!
//! So the hand, and the panel it draws, are shown the mission as it will be: a copy in which the
//! orders on their way are carried out (`World::foreseen`), of which nothing is kept. The mission
//! itself is what the turns make of it, the same on every machine. Only who is selected, which
//! the screen asks of it (`World::mine`), goes by the last order for that on its way.
//!
//! An order can be lost: a line breaks, or too many are given at once. It is given up when a
//! later one comes back or after a while, and the hand, which has gone by it, begins again with
//! the agent it has.

use crate::{
    network::{Event, Sent},
    World,
};
use std::collections::VecDeque;

/// An order that is not back after so many passes will not be: a line broke.
const LOST: u64 = 64;

#[derive(Debug, Clone, Default)]
pub struct Ahead {
    /// Each with the pass it was given in.
    orders: VecDeque<(Sent, u64)>,
    /// One of them has been given up: the hand has seen done what is not.
    lost: bool,
}

impl Ahead {
    /// The agent the last order to select one is for.
    pub(crate) fn selected(&self) -> Option<i8> {
        let selects = |o: &&(Sent, u64)| o.0.order.code & 0x1F == 6;
        let last = self.orders.iter().rev().find(selects)?;
        Some(last.0.order.a as u8 as i8)
    }
}

impl World {
    /// The number the orders of the hand here come back under.
    fn me(&self) -> u8 {
        match &self.together {
            Some(t) => t.you as u8,
            None => self.ending.local as u8,
        }
    }

    /// The hand here has given an order for all to carry out.
    pub fn given(&mut self, sent: Sent) {
        self.ahead.orders.push_back((sent, self.tick));
    }

    /// An order of this player's is here to be carried out: it is on its way no more, and what
    /// was given before it and has not come never will.
    pub(crate) fn come_back(&mut self, e: &Event) {
        let Event::Order(n, sent) = e else { return };
        if *n != self.me() {
            return;
        }
        let ahead = &mut self.ahead;
        if let Some(at) = ahead.orders.iter().position(|o| o.0 == *sent) {
            ahead.orders.drain(..=at);
            ahead.lost |= at > 0;
        }
    }

    /// The mission as the hand is to see it. `None`: nothing is on its way, and it is as it
    /// stands.
    pub fn foreseen(&mut self) -> Option<World> {
        let now = self.tick;
        let ahead = &mut self.ahead;
        let old = |o: &(Sent, u64)| now.saturating_sub(o.1) > LOST;
        while ahead.orders.front().is_some_and(old) {
            ahead.orders.pop_front();
            ahead.lost = true;
        }
        if ahead.orders.is_empty() {
            return None;
        }
        let mut seen = self.clone();
        let me = seen.me();
        let mut put_down = false;
        for (sent, _) in std::mem::take(&mut seen.ahead.orders) {
            put_down |= sent.order.code & 0x1F == 0x0A;
            seen.take_turn(&[Event::Order(me, sent)]);
        }
        // A weapon put down (order 0x0A) leaves who carried it in the rest of the pass the
        // order is carried out in, and the hand is written for a mission where it has: until
        // then its box is there to be clicked, and the weapon ordered into a hand that no
        // longer has it. So the rest of a pass is played too, in the copy.
        if put_down {
            seen.tick();
        }
        Some(seen)
    }

    /// Whether an order was given up since this was asked last. The hand then chooses its agent
    /// again (`Ui::chosen`), by which the panel is made anew from what there is.
    pub fn lost_orders(&mut self) -> bool {
        std::mem::take(&mut self.ahead.lost)
    }

    /// What a pass of the hand on the mission foreseen leaves in the mission itself: the count of
    /// its passes, the money it took there to be, and its words (but those of a raid, which are
    /// an order's).
    pub fn hand_of(&mut self, seen: &World) {
        self.count_pass();
        self.purse = seen.purse;
        let raid = self.words.raid;
        self.words = seen.words;
        self.words.raid = raid;
    }
}

/// Is this an order that a player's hand makes in a network game, about the player's own? (The
/// cheats, and leaving, are not sent as orders.) `together`: in a mission of the campaign.
pub fn fair(s: &Sent, together: bool) -> bool {
    let o = s.order;
    match o.code {
        // (Of a campaign: that one has seen enough.)
        2 => together,
        3..=5 | 7..=0x0B | 0x0F..=0x14 | 0x16 | 0x18 | 0x19 => true,
        0x23..=0x25 | 0x27..=0x2B | 0x2F..=0x34 | 0x36 | 0x38..=0x3A => true,
        6 | 0x26 => o.a < 4,
        0x0C..=0x0E | 0x2C..=0x2E => o.a < 4 && o.b <= 0xFF,
        _ => false,
    }
}

#[cfg(test)]
#[path = "ahead_tests.rs"]
mod tests;
