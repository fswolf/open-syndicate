//! Escape in a mission that is not decided: whether it is meant is asked first. The original
//! asks nothing (0x1067E), and nor does `syn-mission`: a yes is the key pressed there, as if it
//! had come from the keyboard.
//!
//! Alone, the mission stands still meanwhile. With others it goes on, and may be decided or
//! over before there is an answer: then nothing is left to be asked.

use super::{held::Down, *};
use syn_engine::ending::bit;
use syn_shell::ask::Answer;
use syn_shell::options::Key;

/// The keyboard's byte for it.
pub(super) const ESCAPE: u8 = 0x01;
/// The original's way out to DOS: at once, with nothing asked and nothing brought home. No key
/// at all unless the settings (`quick_exit`) let it be one.
pub(super) const F10: u8 = 0x44;

/// The keys that are down as a mission begins, for it to know of — but Escape, which would end
/// it unasked.
pub(super) fn hand_over(down: &[Down], m: &mut Mission) {
    let keys = down.iter().map(|k| k.byte);
    keys.filter(|&k| k != ESCAPE).for_each(|k| m.key(k));
}

impl Game {
    /// The question, while it is up.
    pub fn asking(&self) -> Option<&Ask> {
        self.leaving.as_ref()
    }

    /// Whether Escape would leave the mission. (In one that is decided it goes on to the
    /// debriefing.)
    pub(super) fn may_ask(&self) -> bool {
        let over = bit::DONE | bit::FAILED;
        let open = |m: &Mission| m.world.ending.running() && m.world.ending.flags & over == 0;
        self.intro.is_none() && self.mission.as_ref().is_some_and(open)
    }

    /// Escape in a mission that could be left by it.
    pub(super) fn ask_leaving(&mut self) {
        // (Paused, a mission looks at no key but the one that lets it go on.)
        if self.mission.as_ref().is_some_and(Mission::paused) {
            return;
        }
        // Nothing of the game's is held while it is up.
        self.let_go();
        let words = match self.mission.as_ref().and_then(|m| m.world.together) {
            Some(t) if t.you != 0 => "The others play on, and your agents go to them.",
            Some(t) if t.here[1..].contains(&true) => {
                "The campaign is yours: it ends the mission for everybody."
            }
            None if self.networked() => "You are out of this match for good.",
            _ => "Nothing is won, and the agents you have lost stay lost.",
        };
        let ask = Ask::new("Leave the mission?", words, "Leave", "Keep playing");
        self.leaving = Some(ask);
    }

    /// A question that has settled itself is taken away. Whether one was.
    pub(super) fn settle_leaving(&mut self) -> bool {
        let settled = self.leaving.is_some() && !self.may_ask();
        if settled {
            self.leaving = None;
        }
        settled
    }

    pub fn ask_key(&mut self, key: Key) {
        let answer = self.leaving.as_mut().and_then(|a| a.key(key));
        self.answered(answer);
    }

    pub fn ask_press(&mut self, at: (f32, f32), win: (usize, usize)) {
        let answer = self.leaving.as_ref().and_then(|a| a.press(at, win));
        self.answered(answer);
    }

    pub fn ask_moved(&mut self, at: (f32, f32), win: (usize, usize)) {
        if let Some(a) = &mut self.leaving {
            a.moved(at, win);
        }
    }

    fn answered(&mut self, answer: Option<Answer>) {
        if answer.is_none() {
            return;
        }
        self.leaving = None;
        // (Decided since the last turn, the key would mean something else.)
        if answer == Some(Answer::Yes) && self.may_ask() {
            self.press_key(ESCAPE, true);
            self.press_key(ESCAPE, false);
        }
    }
}

#[cfg(test)]
#[path = "leaving_tests.rs"]
mod tests;
