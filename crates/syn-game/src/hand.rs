//! A controller in the hand: what is pressed on it made into what the game knows, the mouse's
//! buttons and keys of the keyboard, by what is on. (The original knew no controllers.)
//!
//! In a mission the left stick is the mouse, A its left button and the right trigger its right
//! one; so both triggers are both buttons, which is panic. The rest saves the ways to the panel:
//! the agents, the weapons, one or all of them. On the screens between the missions the stick
//! and A are the mouse as well, and the cross goes from one button to the next. In anything of
//! this program's own that is laid over the game the cross and the stick are the arrow keys.

use syn_engine::command::Button as Mouse;
use syn_mission::Wish;
use syn_shell::pad::{Button, Heard, Stick};
use winit::keyboard::KeyCode;

/// What is on, and so takes what is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The options, the lobby, a question, a notice.
    Over,
    /// The choice of the game, the first thing there is: from there the way back is out of the
    /// program, which wants more than one press too many of the button that is back elsewhere.
    Front,
    /// A film, or the title: anything ends it.
    Film,
    /// The screens between missions.
    Screens,
    Mission,
    /// A mission that is won or lost: the space bar ends it.
    Decided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// What comes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    /// A key goes down (`again`: it is held, and does it again) or comes up.
    Key {
        code: KeyCode,
        down: bool,
        again: bool,
    },
    Mouse(Mouse, bool),
    /// The pointer to the next place that way where a click does something.
    Next(Way),
    /// One of the panel's buttons.
    Wish(Wish),
}

/// What a button that is down is, until it is up: what it was as it went down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deed {
    None,
    Key(KeyCode),
    Left,
    Right,
    /// The left button too, while the right one is down.
    Both,
    Once(Do),
    Way(Way),
}

fn deed(button: Button, place: Place) -> Deed {
    let place = match (place, button) {
        (Place::Front, Button::B) => return Deed::None,
        (Place::Front, _) => Place::Over,
        _ => place,
    };
    use Button::*;
    use Deed::Once;
    let way = match button {
        Up => Some(Way::Up),
        Down => Some(Way::Down),
        Left => Some(Way::Left),
        Right => Some(Way::Right),
        _ => None,
    };
    match (place, button) {
        (Place::Over | Place::Screens, Up | Down | Left | Right) => {
            way.map_or(Deed::None, Deed::Way)
        }
        (Place::Over, A) => Deed::Key(KeyCode::Enter),
        (Place::Over, LeftBumper) => Deed::Key(KeyCode::PageUp),
        (Place::Over, RightBumper) => Deed::Key(KeyCode::PageDown),
        (Place::Over | Place::Screens, B | Back) => Deed::Key(KeyCode::Escape),
        (Place::Over | Place::Screens, X) => Deed::Key(KeyCode::Backspace),
        (Place::Film, A | B | X | Y | Start | Back) => Deed::Key(KeyCode::Space),
        (Place::Screens, Y) => Deed::Key(KeyCode::Enter),
        (Place::Decided, Start) => Deed::Key(KeyCode::Space),
        (Place::Over | Place::Screens | Place::Mission, Start) => Deed::Key(KeyCode::F12),
        (Place::Screens | Place::Mission | Place::Decided, A) => Deed::Left,
        (Place::Screens | Place::Mission | Place::Decided, RightTrigger) => Deed::Right,
        (Place::Mission | Place::Decided, _) => match button {
            LeftTrigger => Deed::Both,
            Up => Deed::Key(KeyCode::Digit1),
            Right => Deed::Key(KeyCode::Digit2),
            Down => Deed::Key(KeyCode::Digit3),
            Left => Deed::Key(KeyCode::Digit4),
            LeftBumper => Once(Do::Wish(Wish::Arm(-1))),
            RightBumper => Once(Do::Wish(Wish::Arm(1))),
            X => Once(Do::Wish(Wish::Holster)),
            Y => Once(Do::Wish(Wish::Group)),
            B => Once(Do::Wish(Wish::Look)),
            Back => Deed::Key(KeyCode::Escape),
            _ => Deed::None,
        },
        _ => Deed::None,
    }
}

/// How long a way is held for it to be gone again, first and then, in seconds.
const AGAIN: (f32, f32) = (0.4, 0.12);
/// How far a stick is pushed to be a way or the arrow keys, and how far back to be none.
const PUSHED: (f32, f32) = (0.5, 0.3);

#[derive(Debug, Clone, Default)]
pub struct Hand {
    /// The buttons that are down.
    down: Vec<(Button, Deed)>,
    /// The mouse's buttons as they are told of.
    mouse: (bool, bool),
    /// The way gone, by the cross or by the stick, and the time until it is gone again.
    way: Option<(Way, f32)>,
    /// One pressed since the last turn. It may be up again by the next.
    tapped: Option<Way>,
    /// The stick is one.
    pushed: bool,
    /// Something came up over the game with the stick pushed, for the pointer: it is no way there
    /// before it has been let go.
    waits: bool,
    place: Option<Place>,
    /// The arrow keys that are down: with `Place::Over` one, else those that move the view.
    arrows: Vec<KeyCode>,
}

fn arrow(way: Way) -> KeyCode {
    match way {
        Way::Up => KeyCode::ArrowUp,
        Way::Down => KeyCode::ArrowDown,
        Way::Left => KeyCode::ArrowLeft,
        Way::Right => KeyCode::ArrowRight,
    }
}

fn key(code: KeyCode, down: bool) -> Do {
    Do::Key {
        code,
        down,
        again: false,
    }
}

/// The arrow keys a stick is: one, or two between them.
fn arrows((x, y): Stick, held: bool) -> Vec<KeyCode> {
    let far = x.hypot(y);
    if far < if held { PUSHED.1 } else { PUSHED.0 } {
        return Vec::new();
    }
    // (An eighth of the round is each one's, and each two's.)
    let much = far * (std::f32::consts::PI / 8.0).sin();
    let all = [
        (-y, Way::Up),
        (y, Way::Down),
        (-x, Way::Left),
        (x, Way::Right),
    ];
    let these = all.into_iter().filter(|a| a.0 > much);
    these.map(|a| arrow(a.1)).collect()
}

impl Hand {
    /// A button goes down or comes up.
    pub fn hear(&mut self, heard: Heard, place: Place) -> Vec<Do> {
        let mut out = Vec::new();
        let at = self.down.iter().position(|d| d.0 == heard.button);
        match (at, heard.down) {
            (None, true) => {
                let deed = deed(heard.button, place);
                self.down.push((heard.button, deed));
                match deed {
                    Deed::Key(code) => out.push(key(code, true)),
                    Deed::Once(what) => out.push(what),
                    Deed::Way(way) => self.tapped = Some(way),
                    _ => {}
                }
            }
            (Some(n), false) => {
                if let (_, Deed::Key(code)) = self.down.remove(n) {
                    out.push(key(code, false));
                }
            }
            _ => {}
        }
        self.buttons(&mut out);
        out
    }

    fn is(&self, deed: Deed) -> bool {
        self.down.iter().any(|d| d.1 == deed)
    }

    /// The mouse's buttons, if they are no longer what they were.
    fn buttons(&mut self, out: &mut Vec<Do>) {
        let right = self.is(Deed::Right);
        let left = self.is(Deed::Left) || right && self.is(Deed::Both);
        let was = std::mem::replace(&mut self.mouse, (left, right));
        if was.1 != right {
            out.push(Do::Mouse(Mouse::Right, right));
        }
        if was.0 != left {
            out.push(Do::Mouse(Mouse::Left, left));
        }
    }

    /// So much time has gone by, the sticks being where they are.
    pub fn turn(&mut self, (left, right): (Stick, Stick), place: Place, time: f32) -> Vec<Do> {
        let mut out = Vec::new();
        let place = if place == Place::Front {
            Place::Over
        } else {
            place
        };
        let came = self.place.replace(place).is_some_and(|was| was != place);
        let far = left.0.hypot(left.1);
        self.waits = far > PUSHED.1 && (self.waits || came);
        // The cross, else the stick where that is not the mouse.
        let cross = self.down.iter().rev().find_map(|d| match d.1 {
            Deed::Way(way) => Some(way),
            _ => None,
        });
        let stick = match place {
            Place::Over if !self.waits => arrows(left, self.pushed),
            _ => Vec::new(),
        };
        self.pushed = !stick.is_empty();
        let further = if left.0.abs() > left.1.abs() {
            [(left.0 < 0.0, Way::Left), (true, Way::Right)]
        } else {
            [(left.1 < 0.0, Way::Up), (true, Way::Down)]
        };
        let further = further.into_iter().find(|w| w.0).map(|w| w.1);
        let cross = cross.or(self.tapped);
        self.tapped = None;
        let way = cross.or(further.filter(|_| self.pushed));
        let way = way.filter(|_| matches!(place, Place::Over | Place::Screens));
        let (go, again) = match (way, self.way) {
            (Some(way), Some((was, left))) if way == was => {
                let due = left <= time;
                self.way = Some((way, if due { AGAIN.1 } else { left - time }));
                (due, true)
            }
            _ => {
                self.way = way.map(|w| (w, AGAIN.0));
                (way.is_some(), false)
            }
        };
        // The arrow keys: there the way that is gone, in a mission the view's.
        let held = match (place, way) {
            (Place::Over, Some(way)) => vec![arrow(way)],
            (Place::Mission | Place::Decided, _) => arrows(right, !self.arrows.is_empty()),
            _ => Vec::new(),
        };
        let was = std::mem::replace(&mut self.arrows, held);
        let up = was.iter().filter(|a| !self.arrows.contains(a));
        out.extend(up.map(|&a| key(a, false)));
        let down = self.arrows.iter().filter(|a| !was.contains(a));
        out.extend(down.map(|&a| key(a, true)));
        match (place, way) {
            (Place::Over, Some(way)) if go && again => out.push(Do::Key {
                code: arrow(way),
                down: true,
                again,
            }),
            (Place::Screens, Some(way)) if go => out.push(Do::Next(way)),
            _ => {}
        }
        out
    }

    /// All of it let go at once: the window is another's now.
    pub fn let_go(&mut self) -> Vec<Do> {
        let mut out = Vec::new();
        for (_, deed) in std::mem::take(&mut self.down) {
            if let Deed::Key(code) = deed {
                out.push(key(code, false));
            }
        }
        out.extend(self.arrows.drain(..).map(|a| key(a, false)));
        (self.way, self.tapped, self.pushed) = (None, None, false);
        self.buttons(&mut out);
        out
    }
}

/// How far the pointer goes in so much time, in the original's 640 x 400: slowly with the stick
/// pushed a little and ever faster further out. `speed` is the setting, 0 to 100.
pub fn pointed((x, y): Stick, speed: u8, time: f32) -> (f32, f32) {
    let most = 160.0 + 9.0 * speed.min(100) as f32;
    let by = x.hypot(y) * most * time;
    (x * by, y * by)
}

#[cfg(test)]
#[path = "hand_tests.rs"]
mod tests;
