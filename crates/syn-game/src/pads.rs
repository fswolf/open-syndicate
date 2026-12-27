//! The controllers and the window: what `hand` makes of them done, as if it had come from the
//! mouse and the keyboard, and the pointer a stick moves.
//!
//! Not every system lets a program put the mouse's cursor somewhere. So with a controller in
//! hand there is none, and the game's pointer is drawn over the picture instead, until the mouse
//! is moved again.

use crate::hand::{pointed, Do, Hand, Place};
use crate::{App, Pressed};
use std::time::Instant;
use syn_engine::view::EDGE;
use syn_shell::cursor::Image;
use syn_shell::pad::Pads;
use syn_shell::scale::Rect;
use syn_shell::settings::Pointer;
use winit::event_loop::ActiveEventLoop;

/// The mouse is moved, and not only nudged, from so many of the window's pixels on; or if it was
/// a moment ago, in seconds. (On a Steam Deck a thumb is on the trackpad, which is a mouse, while
/// the other hand presses buttons.)
const NUDGE: f64 = 4.0;
const MOMENT: f32 = 2.0;
/// A stick has to be pushed so far for its controller to be taken up. One that is worn does not
/// come back to the middle, and would take the pointer from the mouse for ever.
const TAKEN: f32 = 0.5;
/// The last pixel of a mission's picture where the pointer does not move the view, and the middle.
const INSIDE: (u16, u16) = (EDGE.0 - 1, EDGE.1 - 1);
const MIDDLE: (u16, u16) = (320, 200);
/// The longest a turn is taken to have been, in seconds.
const LONGEST: f32 = 0.05;

pub struct Held {
    pads: Pads,
    hand: Hand,
    /// The window has the keyboard. (Controllers are heard of whether or not it has.)
    pub ours: bool,
    turned: Option<Instant>,
    /// Where the system has the mouse's cursor, if that is in the window, and had it as a controller was taken up.
    cursor: Option<(f64, f64)>,
    moved: Option<Instant>,
    left: Option<(f64, f64)>,
}

impl Held {
    pub fn new() -> Held {
        Held {
            pads: Pads::new(),
            hand: Hand::default(),
            ours: true,
            turned: None,
            cursor: None,
            moved: None,
            left: None,
        }
    }
}

impl Held {
    /// The mouse is not in the window.
    pub fn mouse_gone(&mut self) {
        (self.cursor, self.left) = (None, None);
    }
}

impl App {
    /// What is played with now: a controller, or the mouse and the keyboard.
    pub fn taken_up(&mut self, by_pad: bool) {
        if self.game.by_pad != by_pad {
            self.pads.left = self.pads.cursor;
            self.game.by_pad = by_pad;
            let to = match (by_pad, self.pads.cursor) {
                (false, cursor) => cursor,
                // (Where the pointer was last can be a corner, or nowhere yet.)
                (true, None) => Some(self.of_picture(MIDDLE)),
                (true, _) => None,
            };
            if let Some(at) = to {
                self.mouse = at;
                let at = self.game_mouse();
                self.game.moved(at);
            }
            self.request();
        }
    }

    /// The mouse is at a place of the window: whether it has been moved there. (Lying about it
    /// is nudged, and a window that comes up under it says where it is.)
    pub fn mouse_moves(&mut self, at: (f64, f64)) -> bool {
        self.pads.cursor = Some(at);
        if self.game.by_pad {
            let left = *self.pads.left.get_or_insert(at);
            let far = (at.0 - left.0).hypot(at.1 - left.1);
            let lately = |t: Instant| t.elapsed().as_secs_f32() < MOMENT;
            if far < NUDGE && !self.pads.moved.is_some_and(lately) {
                return false;
            }
            self.taken_up(false);
        }
        self.pads.moved = Some(Instant::now());
        true
    }

    /// What is on, the options among it.
    fn pad_place(&self) -> Place {
        match self.options.open {
            true => Place::Over,
            false => self.game.place(),
        }
    }

    pub fn pads_let_go(&mut self, el: &ActiveEventLoop) {
        self.pads.ours = false;
        for what in self.pads.hand.let_go() {
            self.pad_does(what, el);
        }
    }

    /// A turn of theirs.
    pub fn pads_turn(&mut self, now: Instant, el: &ActiveEventLoop) {
        let was = self.pads.turned.replace(now);
        let time = was.map_or(0.0, |was| now.duration_since(was).as_secs_f32());
        let time = time.min(LONGEST);
        let heard = self.pads.pads.heard();
        if !self.pads.ours {
            return;
        }
        for h in heard {
            if h.down {
                self.taken_up(true);
            }
            // (Each may bring something up that the next is for.)
            let place = self.pad_place();
            for what in self.pads.hand.hear(h, place) {
                self.pad_does(what, el);
            }
        }
        let mut sticks = self.pads.pads.sticks();
        let far = |s: (f32, f32)| s.0.hypot(s.1);
        if far(sticks.0).max(far(sticks.1)) > TAKEN {
            self.taken_up(true);
        }
        if !self.game.by_pad {
            sticks = Default::default();
        }
        let pushed = sticks != Default::default();
        let place = self.pad_place();
        for what in self.pads.hand.turn(sticks, place, time) {
            self.pad_does(what, el);
        }
        if self.game.by_pad {
            self.pad_points(sticks.0, pushed, time);
        }
    }

    /// The pointer goes where the stick is pushed, or after whomever it was left on.
    fn pad_points(&mut self, stick: (f32, f32), pushed: bool, time: f32) {
        let place = self.pad_place();
        if matches!(place, Place::Over | Place::Front | Place::Film) {
            return;
        }
        let speed = self.game.settings.pad_speed;
        let (x, y) = match stick {
            (0.0, 0.0) => self.game.goes_after(pushed, time),
            _ => {
                self.game.goes_after(true, time);
                let eased = self.game.eased();
                pointed(stick, speed, time * eased)
            }
        };
        let r = self.place();
        let of = |by: f32, shown: usize, all: usize| by as f64 * shown as f64 / all as f64;
        let (mut x, mut y) = (
            self.mouse.0 + of(x, r.w, syn_mission::GAME.0),
            self.mouse.1 + of(y, r.h, syn_mission::GAME.1),
        );
        // At a mission's edge the pointer moves the view. With the stick let go that is over: it
        // is just inside.
        if stick == (0.0, 0.0) && self.game.in_mission() {
            let ((x0, y0), (x1, y1)) = (self.of_picture((1, 1)), self.of_picture(INSIDE));
            (x, y) = (x.clamp(x0, x1.max(x0)), y.clamp(y0, y1.max(y0)));
        }
        self.pad_put((x, y));
    }

    /// The middle of a pixel of the 640 x 400 in the window.
    fn of_picture(&self, at: (u16, u16)) -> (f64, f64) {
        let r = self.place();
        let to = |v: u16, from: usize, shown: usize, all: usize| {
            from as f64 + (v as f64 + 0.5) * shown as f64 / all as f64
        };
        (
            to(at.0, r.x, r.w, syn_mission::GAME.0),
            to(at.1, r.y, r.h, syn_mission::GAME.1),
        )
    }

    /// The pointer at a place of the window, as far as the picture goes.
    fn pad_put(&mut self, to: (f64, f64)) {
        let (r, win) = (self.place(), self.win_size());
        let within = |v: f64, from: usize, shown: usize, all: usize| {
            let last = (from + shown).min(all).max(from + 1) - 1;
            v.clamp(from as f64, last as f64 + 0.5)
        };
        let to = (within(to.0, r.x, r.w, win.0), within(to.1, r.y, r.h, win.1));
        if to != self.mouse {
            self.mouse = to;
            let at = self.game_mouse();
            self.game.moved(at);
            self.request();
        }
    }

    fn pad_does(&mut self, what: Do, el: &ActiveEventLoop) {
        match what {
            Do::Key { code, down, again } => {
                let key = Pressed {
                    code,
                    down,
                    repeat: again,
                    text: None,
                };
                self.key(key, el);
            }
            Do::Mouse(b, down) => self.mouse_button(b, down, el),
            Do::Next(way) => {
                if let Some(at) = self.game.next_spot(way) {
                    self.pad_put(self.of_picture(at));
                }
            }
            Do::Wish(what) => self.game.wish(what),
        }
        self.request();
    }

    /// The pointer to be drawn over the picture, and where: with a controller in hand, unless
    /// the picture has it already or something is laid over the game.
    pub fn pad_pointer(&self, r: Rect) -> Option<(Image, (i32, i32))> {
        let g = &self.game;
        let ours = g.by_pad && g.settings.pointer == Pointer::System;
        if !ours || self.covered() || g.notice.is_some() {
            return None;
        }
        let by = (r.w as f64 / g.size.0 as f64, r.h as f64 / g.size.1 as f64);
        let image = g.pointer()?.image(by)?;
        Some((image, (self.mouse.0 as i32, self.mouse.1 as i32)))
    }
}
