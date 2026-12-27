//! Open Syndicate, the game: a window on the original from the title on —
//! its screens (`syn-menu`) and its missions (`syn-mission`), by turns
//! (`game`) — with the port's own options laid over them, and the choice of
//! one of the two games before it.
//!
//! The mouse's pointer is the system's cursor in the game's shapes: it moves
//! with the mouse, not with the game's passes.
//!
//! What is the original's is in the crates this draws on. What is this
//! program's own: the window, the picture's scaling, the sound device, the
//! options (F12), the question before a mission is left, and the notice shown where the original goes into a
//! screen that is not ported yet.
//!
//! Keys: F12 the options, F11 the whole screen; every other key goes to
//! the game as the keyboard's byte for it (`keys`) — Escape is its way back
//! from a screen and, asked whether it is meant, out of a mission; F10, if
//! the settings let it (they do not at first), leaves the program from the screens and drops a mission.

// (No console window on Windows; what goes wrong is said in a box.)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod game;
mod gamedir;
mod intro;
mod keys;

use anyhow::Result;
use game::Game;
use softbuffer::{Context as SbContext, Surface};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use syn_engine::command::Button;
use syn_shell::cursor::Shape;
use syn_shell::lobby;
use syn_shell::options::{self, Options};
use syn_shell::settings::Pointer;
use syn_shell::{audio, scale, text, BG};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, KeyEvent, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorIcon, CustomCursor, Fullscreen, Icon, Window, WindowId},
};

/// How often the game is given a turn. The original's runs as
/// fast as the machine will; its screen was drawn 70 times a second.
const TURN: Duration = Duration::from_micros(1_000_000 / 70);
/// Where a mission moves smoothly it is as often as the monitor shows a picture, from so many to
/// so many times a second.
const SHOWN: std::ops::RangeInclusive<u32> = 50..=240;

struct App {
    game: Game,
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    options: Options,
    font: text::Font,
    scaler: scale::Scaler,
    /// The mouse in the window.
    mouse: (f64, f64),
    /// When the game last had a turn.
    turned: Instant,
    /// The time between two pictures of the monitor's.
    refresh: Duration,
    /// The cursor as it was set last.
    seen: Seen,
    clipboard: Option<arboard::Clipboard>,
    shift: bool,
    control: bool,
    /// The key that something laid over the game took last. Held on when that is gone, it is
    /// not the game's until it has come up.
    spent: Option<KeyCode>,
}

/// What the mouse's cursor is.
#[derive(PartialEq)]
enum Seen {
    None,
    System,
    /// The game's, for a picture shown there.
    Ours(Shape, scale::Rect),
}

impl App {
    fn win_size(&self) -> (usize, usize) {
        let size = self.window.as_ref().map(|w| w.inner_size());
        size.map_or((1, 1), |s| {
            (s.width.max(1) as usize, s.height.max(1) as usize)
        })
    }

    fn place(&self) -> scale::Rect {
        let s = &self.game.settings;
        scale::place(self.win_size(), self.game.dots(), s.scaling, s.aspect)
    }

    /// The mouse as a pixel of the picture.
    fn game_mouse(&self) -> (u16, u16) {
        let g = &self.game;
        self.place().pixel(self.mouse, g.size, g.edge())
    }

    /// Something of the program's own is laid over the game.
    fn covered(&self) -> bool {
        self.options.open
            || self.game.choosing()
            || self.game.lobby().is_some()
            || self.game.asking().is_some()
    }

    /// What monitor the window is on: how often that shows a picture.
    fn look_at_monitor(&mut self) {
        let monitor = self.window.as_ref().and_then(|w| w.current_monitor());
        // (In thousandths; some do not say.)
        let rate = monitor.and_then(|m| m.refresh_rate_millihertz());
        self.refresh = rate.map_or(TURN, |r| {
            let r = r.clamp(SHOWN.start() * 1000, SHOWN.end() * 1000);
            Duration::from_nanos(1_000_000_000_000 / r as u64)
        });
    }

    /// The time from a turn to the next.
    fn beat(&self) -> Duration {
        match self.game.slides() {
            true => self.refresh,
            false => TURN,
        }
    }

    fn request(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn redraw(&mut self) {
        let (ww, wh) = self.win_size();
        let rect = self.place();
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let (Some(nw), Some(nh)) = (
            std::num::NonZeroU32::new(ww as u32),
            std::num::NonZeroU32::new(wh as u32),
        ) else {
            return;
        };
        if surface.resize(nw, nh).is_err() {
            return;
        }
        let Ok(mut buf) = surface.buffer_mut() else {
            return;
        };
        let g = &self.game;
        self.scaler.show(
            &mut buf,
            (ww, wh),
            &g.picture,
            g.dots(),
            rect,
            g.settings.filter,
            BG,
        );
        g.draw_start(&mut buf, ww, rect, &self.font);
        if let Some(notice) = &g.notice {
            notice_box(&mut buf, (ww, wh), &self.font, notice);
        }
        if let Some((panel, view)) = g.lobby() {
            panel.draw(&mut buf, (ww, wh), &view, &self.font);
        } else if let Some(line) = g.banner() {
            lobby::banner(&mut buf, (ww, wh), &self.font, line);
        }
        if let Some(ask) = g.asking() {
            ask.draw(&mut buf, (ww, wh), &self.font);
        }
        if self.options.open {
            self.options
                .draw(&mut buf, (ww, wh), &g.settings, &self.font);
        }
        buf.present().ok();
    }

    /// The mouse's cursor: the game's own pointer as big as its picture is
    /// shown, the system's over the options and a notice; none where the
    /// game has none, or draws it itself.
    fn cursor(&mut self, el: &ActiveEventLoop) {
        let (rect, size) = (self.place(), self.game.size);
        let by = (rect.w as f64 / size.0 as f64, rect.h as f64 / size.1 as f64);
        let ours = match self.game.settings.pointer {
            Pointer::System => self.game.pointer(),
            Pointer::Picture => None,
        };
        let over = self.covered();
        let now = if over || self.game.notice.is_some() {
            Seen::System
        } else {
            ours.map_or(Seen::None, |shape| Seen::Ours(shape, rect))
        };
        let Some(w) = self.window.as_ref().filter(|_| self.seen != now) else {
            return;
        };
        w.set_cursor_visible(now != Seen::None);
        match &now {
            Seen::System => w.set_cursor(CursorIcon::Default),
            Seen::Ours(shape, _) => {
                let made = shape.image(by).and_then(|i| {
                    let (x, y) = i.at;
                    CustomCursor::from_rgba(i.rgba, i.width, i.height, x, y).ok()
                });
                match made {
                    Some(source) => w.set_cursor(el.create_custom_cursor(source)),
                    None => w.set_cursor(CursorIcon::Default),
                }
            }
            Seen::None => {}
        }
        self.seen = now;
    }

    fn settle(&mut self, done: options::Done, el: &ActiveEventLoop) {
        if done.changed {
            self.apply();
        }
        if let (Some(n), Some(a)) = (done.hear, &self.game.audio) {
            a.preview(n);
        }
        if done.close || done.quit {
            self.options.open = false;
            if let Err(e) = self.game.settings.save() {
                eprintln!("the settings were not saved: {e}");
            }
        }
        if done.quit {
            el.exit();
        }
    }

    fn apply(&mut self) {
        let s = self.game.settings;
        if let Some(a) = &self.game.audio {
            a.set_gains(audio::Gains::of(&s));
        }
        if let Some(w) = &self.window {
            if w.fullscreen().is_some() != s.fullscreen {
                w.set_fullscreen(s.fullscreen.then_some(Fullscreen::Borderless(None)));
            }
        }
        self.game.look_again();
    }

    fn key(&mut self, event: &KeyEvent, code: KeyCode, el: &ActiveEventLoop) {
        let (down, repeat) = (event.state == ElementState::Pressed, event.repeat);
        let covered = self.covered();
        if repeat && !covered && self.spent == Some(code) {
            return;
        }
        self.key_to(event, code, el);
        if down && !repeat {
            // (The one that brought it up is spent, too.)
            self.spent = (covered || self.covered()).then_some(code);
        }
    }

    fn key_to(&mut self, event: &KeyEvent, code: KeyCode, el: &ActiveEventLoop) {
        let (down, repeat) = (event.state == ElementState::Pressed, event.repeat);
        if down && !repeat && code == KeyCode::F11 {
            self.game.settings.fullscreen = !self.game.settings.fullscreen;
            self.apply();
            return;
        }
        // Held down it is still one press: it does not close what it opened.
        if code == KeyCode::F12 && repeat {
            return;
        }
        if down && code == KeyCode::F12 && !self.options.open {
            // Nothing of the game's is held while they are up.
            self.game.let_go();
            self.options.toggle();
            return;
        }
        // Nor does Enter or Escape do more than once what it does to anything laid over the game:
        // another page may be under it by then.
        let again = repeat
            && matches!(
                code,
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape | KeyCode::Space
            );
        if self.options.open {
            if again {
                return;
            }
            if let (true, Some(key)) = (down, overlay_key(code)) {
                let done = self.options.key(key, &mut self.game.settings);
                self.settle(done, el);
            }
            return;
        }
        if down && self.game.asking().is_some() {
            // (Held down, the Escape that asked is no answer.)
            if let (false, Some(key)) = (repeat, overlay_key(code)) {
                self.game.ask_key(key);
            }
            return;
        }
        if down && self.game.lobby().is_some() {
            // (A space can be part of a name.)
            if again && code != KeyCode::Space {
                return;
            }
            return self.lobby_key(event, code);
        }
        if down && self.game.choosing() {
            // (Held down it is one press here, too.)
            if let (false, Some(key)) = (repeat, overlay_key(code)) {
                self.game.start_key(key);
            }
            return;
        }
        if self.game.notice.is_some() && down {
            if !repeat && code == KeyCode::Enter {
                self.game.back();
            }
            return;
        }
        // The keyboard sends a held key's byte again and again, as here.
        if let Some(byte) = keys::scan(code) {
            self.game.key(byte, down);
        }
        if let (true, Some(c)) = (down, keys::letter(code, event.text.as_deref())) {
            self.game.letter(c);
        }
    }
}

impl App {
    /// A key or a letter while the lobby is up.
    fn lobby_key(&mut self, event: &KeyEvent, code: KeyCode) {
        let key = match code {
            KeyCode::Tab if self.shift => lobby::Key::Before,
            KeyCode::ArrowUp => lobby::Key::Before,
            KeyCode::Tab | KeyCode::ArrowDown => lobby::Key::Next,
            KeyCode::ArrowLeft => lobby::Key::Left,
            KeyCode::ArrowRight => lobby::Key::Right,
            KeyCode::Enter | KeyCode::NumpadEnter => lobby::Key::Take,
            KeyCode::Escape => lobby::Key::Back,
            KeyCode::Backspace => lobby::Key::Rub,
            KeyCode::KeyV if self.control => {
                if let Some(text) = self.clipboard().and_then(|c| c.get_text().ok()) {
                    self.game.typed(&text, true);
                }
                return;
            }
            _ => {
                if let Some(text) = event.text.as_deref().filter(|_| !self.control) {
                    self.game.typed(text, false);
                }
                return;
            }
        };
        if let Some(act) = self.game.lobby_key(key) {
            self.act(act);
        }
    }

    fn act(&mut self, act: lobby::Act) {
        let Some(text) = self.game.act(act) else {
            return;
        };
        let done = self.clipboard().is_some_and(|c| c.set_text(text).is_ok());
        self.game.tell(match done {
            true => "Copied. Send it to the others.",
            false => "It could not be copied: type it out for them.",
        });
    }

    /// What is copied and pasted by way of. It is kept: on some systems what was
    /// copied goes with it.
    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }
}

/// What a key is to the options and to a question.
fn overlay_key(code: KeyCode) -> Option<options::Key> {
    Some(match code {
        KeyCode::ArrowUp => options::Key::Up,
        KeyCode::ArrowDown => options::Key::Down,
        KeyCode::ArrowLeft => options::Key::Left,
        KeyCode::ArrowRight => options::Key::Right,
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => options::Key::Take,
        KeyCode::Tab => options::Key::Turn,
        KeyCode::Escape | KeyCode::F12 => options::Key::Back,
        _ => return None,
    })
}

/// The notice: a box in the window's middle, in the options' own look.
fn notice_box(buf: &mut [u32], (ww, wh): (usize, usize), font: &text::Font, words: &str) {
    let px = (wh as f32 / 30.0).clamp(14.0, 28.0);
    let lines = [words, "Enter: back to the main menu.   F12: the options."];
    let wide = lines.iter().map(|l| font.width(l, px)).fold(0.0, f32::max);
    let (bw, bh) = ((wide + 3.0 * px) as usize, (5.0 * px) as usize);
    let (x0, y0) = (ww.saturating_sub(bw) / 2, wh.saturating_sub(bh) / 2);
    for y in y0..(y0 + bh).min(wh) {
        for x in x0..(x0 + bw).min(ww) {
            let edge = y == y0 || y + 1 == y0 + bh || x == x0 || x + 1 == x0 + bw;
            buf[y * ww + x] = if edge {
                options::colour::EDGE
            } else {
                options::colour::PANEL
            };
        }
    }
    for (n, (line, colour)) in lines
        .iter()
        .zip([options::colour::TEXT, options::colour::DIM])
        .enumerate()
    {
        let x = (ww as f32 - font.width(line, px)) / 2.0;
        let y = y0 as f32 + px * (2.0 + 1.6 * n as f32);
        font.write(buf, ww, (x, y), px, colour, line);
    }
}

/// What Linux desktops know the program by (packaging/linux).
#[cfg(all(unix, not(target_os = "macos")))]
const NAME: &str = "open-syndicate";

/// The window's icon, where windows have one of their own.
fn icon() -> Option<Icon> {
    let file = include_bytes!("../../../icon/open-syndicate-128.png");
    let mut reader = png::Decoder::new(&file[..]).read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut rgba).ok()?;
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Open Syndicate")
            .with_window_icon(icon())
            .with_inner_size(LogicalSize::new(1280.0, 800.0));
        // Linux desktops match the window to its .desktop file by this name.
        #[cfg(all(unix, not(target_os = "macos")))]
        let attrs = {
            use winit::platform::{wayland, x11};
            let attrs = wayland::WindowAttributesExtWayland::with_name(attrs, NAME, NAME);
            x11::WindowAttributesExtX11::with_name(attrs, NAME, NAME)
        };
        let w = Rc::new(el.create_window(attrs).expect("create window"));
        let ctx = SbContext::new(w.clone()).expect("softbuffer context");
        self.surface = Some(Surface::new(&ctx, w.clone()).expect("softbuffer surface"));
        self.window = Some(w);
        self.apply();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) => {
                self.look_at_monitor();
                self.request();
            }
            WindowEvent::Moved(_)
            | WindowEvent::Focused(true)
            | WindowEvent::ScaleFactorChanged { .. } => self.look_at_monitor(),
            WindowEvent::ModifiersChanged(m) => {
                let m = m.state();
                // (The Mac's own key for it, too.)
                (self.shift, self.control) = (m.shift_key(), m.control_key() || m.super_key());
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.key(&event, code, el);
                    self.request();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let b = match button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Right => Button::Right,
                    _ => return,
                };
                if self.options.open {
                    if b == Button::Right {
                        return;
                    }
                    let at = (self.mouse.0 as f32, self.mouse.1 as f32);
                    let win = self.win_size();
                    let done = match down {
                        true => self.options.press(at, win, &mut self.game.settings),
                        false => self.options.release(),
                    };
                    self.settle(done, el);
                    self.request();
                } else if down && self.game.asking().is_some() {
                    if b == Button::Left {
                        let at = (self.mouse.0 as f32, self.mouse.1 as f32);
                        self.game.ask_press(at, self.win_size());
                        self.request();
                    }
                } else if down && self.game.lobby().is_some() {
                    if b == Button::Left {
                        let at = (self.mouse.0 as f32, self.mouse.1 as f32);
                        if let Some(act) = self.game.lobby_press(at, self.win_size()) {
                            self.act(act);
                        }
                        self.request();
                    }
                } else if down && self.game.choosing() {
                    if b == Button::Left {
                        let at = (self.mouse.0 as f32, self.mouse.1 as f32);
                        self.game.start_press(at, self.place());
                        self.request();
                    }
                } else {
                    let at = self.game_mouse();
                    self.game.button(b, down, at);
                }
            }
            WindowEvent::Focused(false) => self.game.let_go(),
            // The mouse gone from the window is not a mouse held against a
            // mission's edge, which would move the view: it rests in the
            // middle.
            WindowEvent::CursorLeft { .. } if self.game.in_mission() => {
                let (w, h) = self.win_size();
                self.mouse = (w as f64 / 2.0, h as f64 / 2.0);
                let at = self.game_mouse();
                self.game.moved(at);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x, position.y);
                if self.options.open {
                    let at = (position.x as f32, position.y as f32);
                    let win = self.win_size();
                    let done = self.options.moved(at, win, &mut self.game.settings);
                    self.settle(done, el);
                    self.request();
                } else if self.game.asking().is_some() {
                    let at = (position.x as f32, position.y as f32);
                    self.game.ask_moved(at, self.win_size());
                    self.request();
                } else if self.game.lobby().is_some() {
                    let at = (position.x as f32, position.y as f32);
                    self.game.lobby_moved(at, self.win_size());
                    self.request();
                } else if self.game.choosing() {
                    let at = (position.x as f32, position.y as f32);
                    self.game.start_moved(at, self.place());
                    self.request();
                } else {
                    let at = self.game_mouse();
                    self.game.moved(at);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // While the options are up the game stands still, as a mission
        // does in the viewer; but not one with others.
        let now = Instant::now();
        let due = now.duration_since(self.turned) >= self.beat();
        if due {
            // (On the beat, unless it has been missed altogether.)
            let next = self.turned + self.beat();
            self.turned = if now < next + self.beat() { next } else { now };
        }
        if due && (!self.options.open || self.game.networked()) {
            if self.game.turn() {
                self.request();
            }
            // The mouse can be at another place of the picture without having
            // moved: a mission's reckons otherwise than the screens', and
            // the options may have been over it.
            let at = self.game_mouse();
            self.game.moved(at);
            // "LOGGING OUT" is on the page: the original is back in DOS
            // the moment after.
            if self.game.quit {
                self.redraw();
                el.exit();
            }
        }
        self.cursor(el);
        el.set_control_flow(ControlFlow::WaitUntil(self.turned + self.beat()));
    }
}

fn run() -> Result<()> {
    // Nothing found and no folder chosen: no game.
    let Some(dir) = gamedir::find(std::env::args_os().nth(1)) else {
        return Ok(());
    };
    let game = Game::new(dir)?;
    let mut app = App {
        game,
        window: None,
        surface: None,
        options: Options::default(),
        font: text::Font::new(),
        scaler: scale::Scaler::default(),
        mouse: (0.0, 0.0),
        turned: Instant::now(),
        refresh: TURN,
        seen: Seen::System,
        clipboard: None,
        shift: false,
        control: false,
        spent: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    Ok(())
}

fn main() -> Result<()> {
    let done = run();
    if let Err(e) = &done {
        gamedir::say("Open Syndicate cannot start", &format!("{e:#}"));
    }
    done
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_has_its_icon() {
        assert!(super::icon().is_some());
    }
}
