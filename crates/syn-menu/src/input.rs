//! The mouse and the keyboard as the screens see them, put there by the
//! original's interrupt routines and taken by whichever screen is on.

use std::collections::VecDeque;
use syn_engine::pace::Keys;

/// The keys the screens read, by the keyboard's bytes.
pub(crate) mod key {
    pub const ESCAPE: usize = 0x01;
    pub const BACKSPACE: usize = 0x0E;
    pub const ENTER: usize = 0x1C;
    pub const CTRL: usize = 0x1D;
    pub const C: usize = 0x2E;
    pub const F10: usize = 0x44;
    /// The number pad's, and so the keys' beside it.
    pub const HOME: usize = 0x47;
    pub const LEFT: usize = 0x4B;
    pub const RIGHT: usize = 0x4D;
    pub const END: usize = 0x4F;
    pub const DELETE: usize = 0x53;
}

/// The keyboard's last byte when there has been none (0x5537E).
pub(crate) const NO_KEY: u8 = 0x80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// 0x55390, 0x55392, in the 640 x 400 the code reckons in.
    pub mouse: (u16, u16),
    /// A click noted with the left button, and with the right (0x60B3F,
    /// 0x60B3E), till a screen takes it; where the last of them was
    /// (0x60B22, 0x60B24).
    pub click: bool,
    pub right: bool,
    pub at: (u16, u16),
    /// The buttons held (0x60B41, 0x60B40).
    pub held: bool,
    pub right_held: bool,
    /// 0x5537E: the keyboard's last byte; 0x5E284 on: the keys held. Some
    /// screens let a key go themselves when they have seen it.
    pub key: u8,
    pub keys: Keys,
    /// 0x60B4C: the keyboard's bytes go to the machine's own routine too,
    /// which makes letters of them.
    pub typing: bool,
    /// The letters it holds till somebody asks for one; 0 for a key that
    /// is none.
    pub letters: VecDeque<u8>,
}

/// So many letters it holds; the keys after them are lost.
const HELD: usize = 15;

impl Default for Input {
    fn default() -> Input {
        Input {
            mouse: (0, 0),
            click: false,
            right: false,
            at: (0, 0),
            held: false,
            right_held: false,
            key: NO_KEY,
            keys: [false; 0x80],
            typing: false,
            letters: VecDeque::new(),
        }
    }
}

impl Input {
    /// The left button went down (0x2B2D3): a click is noted, with its
    /// place, unless one still is or the button was down already.
    pub(crate) fn press(&mut self, at: (u16, u16)) {
        if !self.held && !self.click {
            (self.click, self.at) = (true, at);
        }
        self.held = true;
    }

    /// The same for the right button (0x2B31B).
    pub(crate) fn press_right(&mut self, at: (u16, u16)) {
        if !self.right_held && !self.right {
            (self.right, self.at) = (true, at);
        }
        self.right_held = true;
    }

    /// A byte from the keyboard: a key's number when it goes down, the
    /// same with 0x80 added when it comes up.
    pub(crate) fn key(&mut self, byte: u8) {
        self.key = byte;
        self.keys[(byte & 0x7F) as usize] = byte & 0x80 == 0;
    }

    /// The letter of a key that went down, 0 if it has none.
    pub(crate) fn letter_down(&mut self, letter: u8) {
        if self.typing && self.letters.len() < HELD {
            self.letters.push_back(letter);
        }
    }

    /// 0x4FCFA: the next letter, 0 if there is none.
    pub(crate) fn letter(&mut self) -> u8 {
        self.letters.pop_front().unwrap_or(0)
    }

    /// The clicks noted are forgotten, as most screens begin.
    pub(crate) fn clear(&mut self) {
        (self.click, self.right) = (false, false);
    }

    /// The mouse or the keyboard was used: a click, a button held, a key.
    pub(crate) fn touched(&self) -> bool {
        self.click || self.held || self.key <= 0x7F
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_is_noted_once_till_it_is_taken() {
        let mut i = Input::default();
        i.press((10, 20));
        assert_eq!((i.click, i.at, i.held), (true, (10, 20), true));
        // The button goes down again while the click waits: it is not
        // moved. Taken, but the button still held: no new one.
        i.held = false;
        i.press((30, 40));
        assert_eq!(i.at, (10, 20));
        i.click = false;
        i.press((30, 40));
        assert!(!i.click);
        i.held = false;
        i.press((30, 40));
        assert_eq!((i.click, i.at), (true, (30, 40)));
        // The right button has a click of its own, and the same place.
        i.press_right((50, 60));
        assert_eq!((i.right, i.at), (true, (50, 60)));
    }

    #[test]
    fn a_keys_byte_goes_down_and_comes_up() {
        let mut i = Input::default();
        assert!(!i.touched());
        i.key(0x1C);
        assert!(i.touched() && i.keys[key::ENTER]);
        i.key(0x9C);
        assert!(!i.touched() && !i.keys[key::ENTER]);
    }

    #[test]
    fn letters_are_held_while_there_is_typing() {
        let mut i = Input::default();
        i.letter_down(b'A');
        assert_eq!(i.letter(), 0);
        i.typing = true;
        (b'A'..=b'Z').for_each(|c| i.letter_down(c));
        let got: Vec<u8> = (0..16).map(|_| i.letter()).collect();
        assert_eq!(got, *b"ABCDEFGHIJKLMNO\0");
    }
}
