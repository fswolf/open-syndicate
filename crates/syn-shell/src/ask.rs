//! A question laid over the picture, with a yes and a no: whether a mission is to be left.
//! The original asks nothing. It looks as the options do.
//!
//! The no is what Enter takes until another is chosen, and what Escape is: the key that
//! brought the question up, pressed once more, does nothing that cannot be taken back.

use crate::options::{backdrop, colour, round_box, unit, Key, R};
use crate::text::Font;

/// What was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub title: &'static str,
    /// What a yes brings with it.
    pub words: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    /// What Enter takes, and what the mouse is over.
    at: Answer,
    over: Option<Answer>,
}

struct Layout {
    s: f32,
    panel: R,
    buttons: [(Answer, R); 2],
}

impl Layout {
    fn new(win: (usize, usize)) -> Layout {
        let s = unit(win);
        let (w, h) = (460.0 * s, 170.0 * s);
        let panel = R {
            x: ((win.0 as f32 - w) / 2.0).round(),
            y: ((win.1 as f32 - h) / 2.0).round(),
            w,
            h,
        };
        let (pad, wide) = (28.0 * s, 140.0 * s);
        // At the right, the yes first.
        let button = |from_right: f32| R {
            x: panel.x + w - pad - from_right * wide - (from_right - 1.0) * 10.0 * s,
            y: panel.y + h - pad - 34.0 * s,
            w: wide,
            h: 34.0 * s,
        };
        Layout {
            s,
            panel,
            buttons: [(Answer::Yes, button(2.0)), (Answer::No, button(1.0))],
        }
    }

    fn under(&self, at: (f32, f32)) -> Option<Answer> {
        self.buttons.iter().find(|b| b.1.has(at)).map(|b| b.0)
    }
}

impl Ask {
    pub fn new(
        title: &'static str,
        words: &'static str,
        yes: &'static str,
        no: &'static str,
    ) -> Ask {
        Ask {
            title,
            words,
            yes,
            no,
            at: Answer::No,
            over: None,
        }
    }

    pub fn key(&mut self, key: Key) -> Option<Answer> {
        match key {
            Key::Back => return Some(Answer::No),
            Key::Take => return Some(self.at),
            Key::Left => self.at = Answer::Yes,
            Key::Right => self.at = Answer::No,
            Key::Turn | Key::TurnBack | Key::Up | Key::Down => {
                self.at = match self.at {
                    Answer::Yes => Answer::No,
                    Answer::No => Answer::Yes,
                }
            }
        }
        None
    }

    /// The left button down at a place of the window. (Beside the buttons it is nothing.)
    pub fn press(&self, at: (f32, f32), win: (usize, usize)) -> Option<Answer> {
        Layout::new(win).under(at)
    }

    pub fn moved(&mut self, at: (f32, f32), win: (usize, usize)) {
        self.over = Layout::new(win).under(at);
    }

    pub fn draw(&self, buf: &mut [u32], win: (usize, usize), font: &Font) {
        let w = win.0;
        if w == 0 || buf.len() < w {
            return;
        }
        let l = Layout::new(win);
        let u = l.s;
        backdrop(buf, w, l.panel, u);
        let x = l.panel.x + 28.0 * u;
        let line = |buf: &mut [u32], y: f32, px: f32, c: u32, t: &str| {
            font.write(buf, w, (x, l.panel.y + y * u), px * u, c, t)
        };
        line(buf, 48.0, 22.0, colour::TEXT, self.title);
        line(buf, 78.0, 14.0, colour::DIM, self.words);
        for (answer, r) in l.buttons {
            let on = answer == self.at;
            let o = 1.5 * u;
            if on {
                round_box(buf, w, r.wider(o), 9.0 * u, colour::ACCENT);
            }
            let lit = self.over == Some(answer);
            let c = if lit { colour::TRACK } else { colour::EDGE };
            round_box(buf, w, r, 8.0 * u, c);
            let t = match answer {
                Answer::Yes => self.yes,
                Answer::No => self.no,
            };
            let (mx, my) = r.mid();
            let px = 14.0 * u;
            let at = (mx - font.width(t, px) / 2.0, my + px * 0.36);
            font.write(buf, w, at, px, colour::TEXT, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Ask {
        Ask::new("Leave?", "It is over then.", "Leave", "Stay")
    }

    #[test]
    fn escape_and_a_bare_enter_change_nothing() {
        assert_eq!(ask().key(Key::Back), Some(Answer::No));
        assert_eq!(ask().key(Key::Take), Some(Answer::No));
        for to_yes in [Key::Left, Key::Turn, Key::Up, Key::Down] {
            let mut a = ask();
            assert_eq!(a.key(to_yes), None);
            // Escape stays a no whatever is chosen.
            assert_eq!(a.clone().key(Key::Back), Some(Answer::No));
            assert_eq!(a.key(Key::Take), Some(Answer::Yes));
        }
        let mut a = ask();
        a.key(Key::Left);
        a.key(Key::Right);
        assert_eq!(a.key(Key::Take), Some(Answer::No));
    }

    #[test]
    fn the_mouse_takes_the_buttons_and_nothing_else() {
        // One unit a pixel: the panel 460 x 170 in the middle, from (250, 215); the
        // buttons 140 x 34 from y 323, at x 392 and 542.
        let win = (960, 600);
        let a = ask();
        assert_eq!(a.press((392.0, 323.0), win), Some(Answer::Yes));
        assert_eq!(a.press((531.0, 356.0), win), Some(Answer::Yes));
        assert_eq!(a.press((537.0, 340.0), win), None);
        assert_eq!(a.press((542.0, 340.0), win), Some(Answer::No));
        assert_eq!(a.press((681.0, 340.0), win), Some(Answer::No));
        assert_eq!(a.press((683.0, 340.0), win), None);
        assert_eq!(a.press((10.0, 10.0), win), None);
    }

    #[test]
    fn it_is_drawn_in_any_window() {
        let font = Font::new();
        for win in [(0, 0), (1, 1), (320, 200), (960, 600), (3840, 2160)] {
            let mut buf = vec![0xFFFFFFu32; win.0 * win.1];
            ask().draw(&mut buf, win, &font);
        }
    }
}
