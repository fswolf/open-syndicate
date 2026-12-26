//! A line of words that can be typed into (MAIN.EXE 0x390C0): the names of
//! the saved games, and of the company and the player.

use crate::input::{key, Input};
use crate::page::line;
use crate::pen::{Pen, LETTERS, SPACING};

/// The colours of the line under the letter typing goes on at, by turns.
const CURSOR: [u8; 2] = [0xFC, 0x58];

/// What is typed into: the letters with a 0 after the last, as many as
/// there is room for and one more; the place among them typing goes on at;
/// whether it is typed into at all.
pub(crate) struct Line<'a, const N: usize> {
    pub text: &'a mut [u8; N],
    pub at: &'a mut u16,
    pub open: &'a mut bool,
    /// How many letters it takes, which is how many are shown.
    pub most: usize,
}

impl<const N: usize> Line<'_, N> {
    fn len(&self) -> usize {
        let end = self.text.iter().position(|&c| c == 0);
        end.unwrap_or(N - 1)
    }

    /// The letters from a place on moved up by one, the 0 with them.
    fn make_room(&mut self, at: usize) {
        let len = self.len();
        self.text.copy_within(at..=len, at + 1);
    }

    /// The letters after a place moved back to it, or to the front.
    fn close_up(&mut self, from: usize, to: usize) {
        let len = self.len();
        self.text.copy_within(from..=len, to);
    }

    /// A letter of the keyboard's and its last byte taken, and the line
    /// shown. `passes` counts the passes: the cursor changes colour by it.
    pub(crate) fn pass(
        &mut self,
        pen: &mut Pen,
        input: &mut Input,
        (x, y): (i32, i32),
        passes: u8,
    ) {
        self.take(input);
        self.show(pen, (x, y), passes);
    }

    fn take(&mut self, input: &mut Input) {
        // (How long it is is looked at once: End after a letter typed in
        // the same pass goes to before the last.)
        let len = self.len();
        *self.at = (*self.at).min(len as u16);
        if *self.open {
            let c = input.letter();
            if c >= 0x20 && len < self.most {
                self.make_room(*self.at as usize);
                self.text[*self.at as usize] = c.to_ascii_uppercase();
                *self.at += 1;
            }
            self.act(input, len);
        }
        // 0x392DF: taken, whatever it was, and typed into or not.
        input.key = 0;
    }

    /// 0x39164: what the last key does.
    fn act(&mut self, input: &mut Input, len: usize) {
        let at = *self.at as usize;
        let ctrl = input.keys[key::CTRL];
        match input.key as usize {
            key::ENTER => *self.open = false,
            key::HOME => *self.at = 0,
            key::END => *self.at = len as u16,
            key::LEFT => *self.at = self.at.saturating_sub(1),
            key::RIGHT if len > at => *self.at += 1,
            // With Ctrl everything from the cursor on.
            key::DELETE if len > at && ctrl => self.text[at] = 0,
            key::DELETE if len > at && self.text[at] != 0 => self.close_up(at + 1, at),
            // With Ctrl everything before it.
            key::BACKSPACE if at > 0 && ctrl => {
                self.close_up(at, 0);
                *self.at = 0;
            }
            key::BACKSPACE if at > 0 => {
                self.close_up(at, at - 1);
                *self.at -= 1;
            }
            key::RIGHT | key::DELETE | key::BACKSPACE => {}
            _ => return,
        }
        input.keys[input.key as usize] = false;
    }

    /// 0x392EB: the letters, lit, and the line under the cursor's.
    fn show(&self, pen: &mut Pen, (x, y): (i32, i32), passes: u8) {
        const DOWN: i32 = 0xF;
        // As many letters as there is room for, from the first — but for a
        // name longer than can be typed (a saved game's), in which the
        // cursor may be further on.
        let at = *self.at as usize;
        let start = at.saturating_sub(self.most);
        let (at, end) = (at - start, self.len().min(start + self.most));
        let shown = &self.text[start..end];
        pen.words(shown, (x, y), DOWN, LETTERS);
        if !*self.open {
            return;
        }
        let before = pen.width(&shown[..at.min(shown.len())], LETTERS);
        // Under the end it is as wide as the letter 0x20 before the blank.
        let c = shown.get(at).copied().unwrap_or(0) as usize;
        let wide = pen.sprites.size(LETTERS + c - 0x20).0 + SPACING;
        let (from, under) = ((x + before) as i16, (y + DOWN - 2) as i16);
        let to = (x + before + wide) as i16;
        let colour = CURSOR[(passes & 4 != 0) as usize];
        line(pen.page, (from, under), (to, under), colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of up to 5 letters, with what a pass does to it.
    struct Typed([u8; 8], u16, bool, Input);

    impl Typed {
        fn new(words: &str) -> Typed {
            let mut text = [b'.'; 8];
            text[..words.len()].copy_from_slice(words.as_bytes());
            text[words.len()] = 0;
            let input = Input {
                typing: true,
                ..Input::default()
            };
            Typed(text, 0, true, input)
        }
        fn act(&mut self) {
            let mut line = Line {
                text: &mut self.0,
                at: &mut self.1,
                open: &mut self.2,
                most: 5,
            };
            line.take(&mut self.3);
        }
        fn key(&mut self, k: usize) -> &mut Typed {
            self.3.key(k as u8);
            self.act();
            assert!(!self.3.keys[k]);
            self
        }
        fn letter(&mut self, c: u8) -> &mut Typed {
            self.3.letter_down(c);
            self.act();
            self
        }
        fn is(&self) -> (&str, u16) {
            let end = self.0.iter().position(|&c| c == 0).unwrap();
            (std::str::from_utf8(&self.0[..end]).unwrap(), self.1)
        }
    }

    #[test]
    fn letters_go_in_at_the_cursor_as_capitals() {
        let mut t = Typed::new("AB");
        assert_eq!(t.letter(b'x').is(), ("XAB", 1));
        assert_eq!(t.key(key::RIGHT).letter(b'1').is(), ("XA1B", 3));
        // No more than there is room for, and nothing that is no letter.
        assert_eq!(t.letter(8).letter(b'Z').letter(b'Q').is(), ("XA1ZB", 4));
        // Behind the 0 is what was there.
        assert_eq!(t.0[6..], *b"..");
        // Shut, nothing goes in; the letters wait.
        assert_eq!(t.key(key::BACKSPACE).key(key::ENTER).is(), ("XA1B", 3));
        assert_eq!(t.letter(b'K').is(), ("XA1B", 3));
        assert!(!t.2);
        assert_eq!(t.3.letter(), b'K');
    }

    #[test]
    fn the_cursor_moves_and_letters_go() {
        let mut t = Typed::new("ABCDE");
        assert_eq!(t.key(key::LEFT).key(key::DELETE).is(), ("BCDE", 0));
        assert_eq!(t.key(key::BACKSPACE).is(), ("BCDE", 0));
        assert_eq!(t.key(key::END).key(key::RIGHT).is(), ("BCDE", 4));
        assert_eq!(t.key(key::DELETE).key(key::BACKSPACE).is(), ("BCD", 3));
        assert_eq!(t.key(key::LEFT).key(key::BACKSPACE).is(), ("BD", 1));
        assert_eq!(t.key(key::HOME).key(key::RIGHT).is(), ("BD", 1));
        // A letter and End in one pass: End goes by the length before it.
        t.3.letter_down(b'C');
        assert_eq!(t.key(key::END).is(), ("BCD", 2));
    }

    #[test]
    fn with_ctrl_all_of_one_side_goes() {
        let mut t = Typed::new("ABCDE");
        t.3.key(key::CTRL as u8);
        t.1 = 3;
        assert_eq!(t.key(key::DELETE).is(), ("ABC", 3));
        t.1 = 2;
        assert_eq!(t.key(key::BACKSPACE).is(), ("C", 0));
    }

    #[test]
    fn a_cursor_past_the_end_comes_back_to_it() {
        let mut t = Typed::new("AB");
        t.1 = 9;
        t.act();
        assert_eq!(t.is(), ("AB", 2));
    }
}
