//! What the tests of games with others share: a line that gives each player's orders
//! back to all, late or in heaps, and chance.

use std::cell::RefCell;
use std::rc::Rc;
use syn_engine::network::{Event, Sent, Turn};
use syn_mission::Others;

/// What the hub does, with no line in between.
#[derive(Default)]
pub struct Hub {
    pub turns: Vec<Turn>,
    pub given: Vec<Event>,
    pub digests: Vec<Vec<u32>>,
}

impl Hub {
    /// It ends a turn: what was given is in it.
    pub fn turn(&mut self) {
        let given = std::mem::take(&mut self.given);
        self.turns.push(given);
    }

    /// Every turn's digests are the same, as many as there are.
    pub fn agree(&self) -> usize {
        for (turn, d) in self.digests.iter().enumerate() {
            assert!(d.windows(2).all(|w| w[0] == w[1]), "turn {turn}: {d:?}");
        }
        self.digests.iter().map(Vec::len).sum()
    }
}

/// One player's end: so many turns have come.
pub struct End {
    pub hub: Rc<RefCell<Hub>>,
    pub me: u8,
    pub come: usize,
}

impl Others for End {
    fn come(&self) -> usize {
        self.come
    }
    fn turn(&self, n: usize) -> Turn {
        assert!(n < self.come);
        self.hub.borrow().turns[n].clone()
    }
    fn give(&mut self, order: Sent) {
        self.hub
            .borrow_mut()
            .given
            .push(Event::Order(self.me, order));
    }
    fn played(&mut self, turns: usize, digest: u32) {
        let digests = &mut self.hub.borrow_mut().digests;
        if digests.len() <= turns {
            digests.resize(turns + 1, Vec::new());
        }
        digests[turns].push(digest);
    }
}

/// A number at random, the same every time.
pub struct Chance(pub u64);
impl Chance {
    pub fn below(&mut self, m: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % m
    }
}
