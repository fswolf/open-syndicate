//! The keys that are down for the game. Its loops look at most keys once a pass, and the original
//! loses a key tapped quicker than that. Here a key that is up again is let come up only when the
//! loop that is on has had its look at it, however long the pass takes.

use super::*;
use syn_engine::pace::LOOKS;

/// A key that is down for the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Down {
    pub byte: u8,
    /// The timer's count when it went down.
    since: u32,
    /// It has come up since.
    pub up: bool,
    /// The looks at the keys since it went down.
    looked: u32,
}

impl Down {
    fn new(byte: u8, since: u32) -> Down {
        Down {
            byte,
            since,
            up: false,
            looked: 0,
        }
    }
}

impl Game {
    pub(super) fn press_key(&mut self, byte: u8, down: bool) {
        let at = self.down.iter().position(|k| k.byte == byte);
        match (at, down) {
            // Down again before it was let come up: it comes up first.
            (Some(n), true) if self.down[n].up => {
                self.send(byte | 0x80);
                self.down[n] = Down::new(byte, self.ticks);
                self.send(byte);
            }
            (Some(_), true) => self.send(byte),
            (None, true) => {
                self.down.push(Down::new(byte, self.ticks));
                self.send(byte);
            }
            (Some(n), false) => {
                self.down[n].up = true;
                self.come_up();
            }
            (None, false) => {}
        }
    }

    /// The keys let come up that have been down for a pass's time and been looked at.
    pub(super) fn come_up(&mut self) {
        let speed = match &self.mission {
            Some(m) => m.switches().speed,
            None => self.menu.game.switches.speed,
        };
        let done = |byte| match &self.mission {
            Some(m) => m.done_with(byte),
            None => self.menu.done_with(byte),
        };
        let over = |k: &Down| {
            let long = self.ticks.wrapping_sub(k.since) > speed;
            k.up && long && (k.looked >= LOOKS || done(k.byte))
        };
        let (up, down): (Vec<Down>, Vec<Down>) = self.down.iter().partition(|k| over(k));
        self.down = down;
        up.iter().for_each(|k| self.send(k.byte | 0x80));
    }

    /// The loop that is on has looked at the keys so many times more.
    pub(super) fn looked(&mut self, times: u32) {
        for k in &mut self.down {
            k.looked += times;
        }
    }

    /// Another loop comes on: the keys that are up again were for the one before.
    pub(super) fn another_loop(&mut self) {
        self.down.retain(|k| !k.up);
    }

    /// All of them up at once.
    pub(super) fn all_up(&mut self) {
        for k in std::mem::take(&mut self.down) {
            self.send(k.byte | 0x80);
        }
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
