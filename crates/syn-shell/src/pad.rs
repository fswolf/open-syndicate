//! The controllers: what is pressed on them and where their sticks are, whichever kind they are
//! and however many. (`gilrs` knows them by SDL's list; buttons go by their place, under the
//! names an Xbox controller has for them.) What it all means is the game's to say.
//!
//! All there are are one: a button is down if it is on any of them, a stick is where it is pushed
//! furthest. So whichever is taken up is the one played with.

use gilrs::{Axis, EventType, GamepadId, Gilrs, GilrsBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    A,
    B,
    X,
    Y,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    /// The two small ones in the middle: View and Menu, Select and Start.
    Back,
    Start,
    LeftStick,
    RightStick,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub button: Button,
    pub down: bool,
}

/// A stick: right and down are more than 0, and 1 is all of the way.
pub type Stick = (f32, f32);

/// How far a trigger is pulled for it to be down, and let go for it to be up again.
const PULLED: (f32, f32) = (0.4, 0.25);
/// A stick at rest is not quite in the middle, and few come quite to the edge.
const REST: f32 = 0.18;
const EDGE: f32 = 0.95;

/// A stick as it is meant: nothing near the middle, and from there evenly on to the edge. (The
/// two ways together, so that it has no liking for going straight.)
pub fn meant((x, y): Stick) -> Stick {
    let far = x.hypot(y);
    if far <= REST {
        return (0.0, 0.0);
    }
    let by = ((far - REST) / (EDGE - REST)).min(1.0) / far;
    (x * by, y * by)
}

/// One of them.
#[derive(Debug, Clone, Default)]
struct One {
    down: Vec<Button>,
    left: Stick,
    right: Stick,
}

/// All of them, by whatever they are known by.
#[derive(Debug, Clone)]
struct All<Id> {
    ones: Vec<(Id, One)>,
}

impl<Id: PartialEq + Copy> All<Id> {
    fn one(&mut self, id: Id) -> &mut One {
        let at = self.ones.iter().position(|o| o.0 == id);
        let at = at.unwrap_or_else(|| {
            self.ones.push((id, One::default()));
            self.ones.len() - 1
        });
        &mut self.ones[at].1
    }

    fn is_down(&self, button: Button) -> bool {
        self.ones.iter().any(|(_, o)| o.down.contains(&button))
    }

    /// A button of one of them goes down or comes up: what of it is heard.
    fn button(&mut self, id: Id, button: Button, down: bool) -> Option<Heard> {
        let was = self.is_down(button);
        let one = self.one(id);
        one.down.retain(|&b| b != button);
        if down {
            one.down.push(button);
        }
        (self.is_down(button) != was).then_some(Heard { button, down })
    }

    /// One is gone: what was down on it comes up.
    fn gone(&mut self, id: Id) -> Vec<Heard> {
        let down = std::mem::take(&mut self.one(id).down);
        self.ones.retain(|o| o.0 != id);
        let up = down.into_iter().filter(|&b| !self.is_down(b));
        up.map(|button| Heard {
            button,
            down: false,
        })
        .collect()
    }

    fn sticks(&self) -> (Stick, Stick) {
        let furthest = |of: fn(&One) -> Stick| {
            let sticks = self.ones.iter().map(|(_, o)| of(o));
            let far = |s: &Stick| s.0.hypot(s.1);
            sticks
                .max_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or_default()
        };
        (furthest(|o| o.left), furthest(|o| o.right))
    }
}

/// The controllers to leave alone: Steam reads those a program it starts is played with itself,
/// gives the program one of its own instead, and says so by what SDL looks at for that
/// (`SDL_ShouldIgnoreGamepad`). On Windows Steam sees to it that the others are not found at all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct LeftAlone {
    these: Vec<(u16, u16)>,
    /// All but these, if there are any.
    but: Vec<(u16, u16)>,
}

/// Steam's own: Valve's number, and the one it has given that.
const STEAMS: (u16, u16) = (0x28DE, 0x11FF);

impl LeftAlone {
    fn told() -> LeftAlone {
        let told = |name| std::env::var(name).unwrap_or_default();
        if cfg!(windows) {
            return LeftAlone::default();
        }
        let list = |name| Self::list(&told(name));
        LeftAlone {
            these: list("SDL_GAMECONTROLLER_IGNORE_DEVICES"),
            but: list("SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT"),
        }
    }

    /// "0x28de/0x1205,0x045e/0x028e": who made it and what it is.
    fn list(text: &str) -> Vec<(u16, u16)> {
        let number = |t: &str| {
            let t = t.trim();
            let t = t.strip_prefix("0x").or(t.strip_prefix("0X")).unwrap_or(t);
            u16::from_str_radix(t, 16).ok()
        };
        let one = |t: &str| {
            let (vendor, product) = t.split_once('/')?;
            Some((number(vendor)?, number(product)?))
        };
        text.split(',').filter_map(one).collect()
    }

    fn has(&self, vendor: Option<u16>, product: Option<u16>) -> bool {
        let Some(id) = vendor.zip(product) else {
            return false;
        };
        // (SDL wants to be told of Steam's own, too, that it may be used. Here it always may: at
        // the worst it says again what another has said.)
        if id == STEAMS {
            return false;
        }
        self.these.contains(&id) || !self.but.is_empty() && !self.but.contains(&id)
    }
}

pub struct Pads {
    /// Where they are heard of. None: this system has no such thing, or does not let us.
    from: Option<Gilrs>,
    all: All<GamepadId>,
    left_alone: LeftAlone,
}

impl Default for Pads {
    fn default() -> Self {
        Pads::new()
    }
}

impl Pads {
    pub fn new() -> Pads {
        let from = GilrsBuilder::new()
            .with_force_feedback(false)
            .set_axis_to_btn(PULLED.0, PULLED.1)
            .build();
        Pads {
            from: from.map_err(|e| eprintln!("no controllers: {e}")).ok(),
            all: All { ones: Vec::new() },
            left_alone: LeftAlone::told(),
        }
    }

    /// What has been pressed and let go since this was asked last.
    pub fn heard(&mut self) -> Vec<Heard> {
        let mut heard = Vec::new();
        while let Some((id, event)) = self.next() {
            use EventType::*;
            match event {
                ButtonPressed(b, _) | ButtonReleased(b, _) => {
                    let down = matches!(event, ButtonPressed(..));
                    heard.extend(button(b).and_then(|b| self.all.button(id, b, down)));
                }
                AxisChanged(axis, to, _) => {
                    let one = self.all.one(id);
                    match axis {
                        Axis::LeftStickX => one.left.0 = to,
                        Axis::LeftStickY => one.left.1 = -to,
                        Axis::RightStickX => one.right.0 = to,
                        Axis::RightStickY => one.right.1 = -to,
                        _ => {}
                    }
                }
                Disconnected => heard.extend(self.all.gone(id)),
                _ => {}
            }
        }
        heard
    }

    fn next(&mut self) -> Option<(GamepadId, EventType)> {
        let from = self.from.as_mut()?;
        loop {
            let event = from.next_event()?;
            let pad = from.gamepad(event.id);
            if !self.left_alone.has(pad.vendor_id(), pad.product_id()) {
                return Some((event.id, event.event));
            }
        }
    }

    /// Where the sticks are, the left and the right, as they are meant.
    pub fn sticks(&self) -> (Stick, Stick) {
        let (left, right) = self.all.sticks();
        (meant(left), meant(right))
    }
}

fn button(b: gilrs::Button) -> Option<Button> {
    use gilrs::Button::*;
    Some(match b {
        South => Button::A,
        East => Button::B,
        West => Button::X,
        North => Button::Y,
        LeftTrigger => Button::LeftBumper,
        RightTrigger => Button::RightBumper,
        LeftTrigger2 => Button::LeftTrigger,
        RightTrigger2 => Button::RightTrigger,
        Select => Button::Back,
        Start => Button::Start,
        LeftThumb => Button::LeftStick,
        RightThumb => Button::RightStick,
        DPadUp => Button::Up,
        DPadDown => Button::Down,
        DPadLeft => Button::Left,
        DPadRight => Button::Right,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_at_rest_is_nothing_and_at_the_edge_all() {
        assert_eq!(meant((0.1, -0.1)), (0.0, 0.0));
        assert_eq!(meant((0.0, 0.0)), (0.0, 0.0));
        assert_eq!(meant((1.0, 0.0)), (1.0, 0.0));
        // Pushed into a corner of a square it is no faster than straight on.
        let (x, y) = meant((1.0, 1.0));
        assert!((x.hypot(y) - 1.0).abs() < 1e-6 && x == y);
        // Just off the rest it is just off nothing, and the way it is pushed is kept.
        let (x, y) = meant((-0.16, 0.12));
        assert!(x < 0.0 && y > 0.0 && x.hypot(y) < 0.03);
        assert!((x / y + 0.16 / 0.12).abs() < 1e-5);
    }

    #[test]
    fn all_there_are_are_one() {
        let mut all = All { ones: Vec::new() };
        let heard = |button, down| Some(Heard { button, down });
        assert_eq!(all.button(1, Button::A, true), heard(Button::A, true));
        // Down on another too it is still the one press, until both are up.
        assert_eq!(all.button(2, Button::A, true), None);
        assert_eq!(all.button(1, Button::A, false), None);
        assert_eq!(all.button(2, Button::A, false), heard(Button::A, false));
        assert_eq!(all.button(2, Button::A, false), None);
        all.one(1).left = (0.2, 0.0);
        all.one(2).left = (0.0, -0.9);
        assert_eq!(all.sticks(), ((0.0, -0.9), (0.0, 0.0)));
        // Pulled out, nothing of it stays down or pushed.
        all.button(2, Button::X, true);
        all.button(2, Button::B, true);
        all.button(1, Button::B, true);
        assert_eq!(all.gone(2), [heard(Button::X, false).unwrap()]);
        assert_eq!(all.sticks().0, (0.2, 0.0));
        assert_eq!(all.gone(1).len(), 1);
        assert_eq!(all.sticks(), Default::default());
    }

    #[test]
    fn what_steam_reads_itself_is_left_alone() {
        let list = LeftAlone::list(" 0x28de/0x1205, 0x045E/028e,rubbish,1/2/3,");
        assert_eq!(list, [(0x28DE, 0x1205), (0x045E, 0x028E)]);
        let told = LeftAlone {
            these: list.clone(),
            but: Vec::new(),
        };
        assert!(told.has(Some(0x28DE), Some(0x1205)));
        assert!(!told.has(Some(STEAMS.0), Some(STEAMS.1)) && !told.has(None, None));
        let told = LeftAlone {
            these: Vec::new(),
            but: list,
        };
        assert!(!told.has(Some(STEAMS.0), Some(STEAMS.1)));
        assert!(!told.has(Some(0x28DE), Some(0x1205)) && told.has(Some(1), Some(2)));
        assert!(!LeftAlone::default().has(Some(1), Some(2)));
    }

    /// Whether or not this computer has any, or any way to hear of them.
    #[test]
    fn a_computer_without_any_is_no_trouble() {
        let mut pads = Pads::new();
        pads.heard();
        assert!(pads.sticks().0 .0.abs() <= 1.0);
    }
}
