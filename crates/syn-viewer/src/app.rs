//! The window: what the keys and the mouse do, the clock, and the drawing into it.

use crate::{draw::lut, Mode, Viewer, BG, GAME, PACE_RANGE};
use anyhow::Result;
use softbuffer::{Context as SbContext, Surface};
use std::{
    num::NonZeroU32,
    rc::Rc,
    time::{Duration, Instant},
};
use syn_engine::{
    command::{self, Button},
    ending::{CLOCK_HZ, PACE},
    screen,
};
use syn_mission::Mission as Play;
use syn_shell::{audio, options, options::Options, scale, scale::present_scaled, text};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

pub(super) struct App {
    viewer: Viewer,
    window: Option<Rc<Window>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    scratch: Vec<u32>,
    centred: bool,
    /// The options overlay, its letters, and what puts the game's picture
    /// into the window.
    options: Options,
    font: text::Font,
    scaler: scale::Scaler,
}

impl App {
    pub(super) fn new(viewer: Viewer) -> App {
        App {
            viewer,
            window: None,
            surface: None,
            scratch: vec![],
            centred: false,
            options: Options::default(),
            font: text::Font::new(),
            scaler: scale::Scaler::default(),
        }
    }

    fn win_size(&self) -> (usize, usize) {
        self.window
            .as_ref()
            .map(|w| {
                let s = w.inner_size();
                (s.width.max(1) as usize, s.height.max(1) as usize)
            })
            .unwrap_or((1, 1))
    }

    fn redraw(&mut self) {
        let (ww, wh) = self.win_size();
        let z = self.viewer.zoom.max(1);
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        // A window with no area (minimised, on some systems) has nothing to draw.
        let (Some(w), Some(h)) = (NonZeroU32::new(ww as u32), NonZeroU32::new(wh as u32)) else {
            return;
        };
        surface.resize(w, h).ok();
        let Ok(mut buf) = surface.buffer_mut() else {
            return;
        };
        let v = &mut self.viewer;
        v.win = (ww, wh);
        match v.mode {
            Mode::Map if v.in_game() => {
                self.scratch.resize(screen::WIDTH * screen::HEIGHT, 0);
                v.draw_screen(&mut self.scratch);
                let (rect, filter) = (v.place(), v.settings.filter);
                self.scaler
                    .show(&mut buf, (ww, wh), &self.scratch, GAME, rect, filter, BG);
            }
            Mode::Map | Mode::Tiles => {
                let (vw, vh) = (ww.div_ceil(z), wh.div_ceil(z));
                if !self.centred {
                    v.recentre(vw, vh);
                    self.centred = true;
                }
                self.scratch.resize(vw * vh, 0);
                if v.mode == Mode::Map {
                    v.draw_map(&mut self.scratch, vw, vh);
                    v.draw_overlay(&mut self.scratch, vw, vh);
                } else {
                    v.draw_tiles(&mut self.scratch, vw, vh)
                }
                for y in 0..wh {
                    let srow = (y / z) * vw;
                    let drow = y * ww;
                    for x in 0..ww {
                        buf[drow + x] = self.scratch[srow + x / z];
                    }
                }
            }
            Mode::Anim => {
                let p = &v.anim.player;
                let l = lut(&p.palette);
                self.scratch.clear();
                self.scratch.extend(p.screen.iter().map(|&c| l[c as usize]));
                let fit = (ww / p.width).min(wh / p.height).max(1);
                present_scaled(&mut buf, ww, wh, &self.scratch, p.width, p.height, fit);
            }
        }
        if self.options.open {
            self.options
                .draw(&mut buf, (ww, wh), &v.settings, &self.font, false);
        }
        buf.present().ok();
        if let Some(w) = &self.window {
            w.set_title(&v.title());
            // In a mission the game's own pointer is drawn — but not on
            // the options, which are not the game's.
            w.set_cursor_visible(!v.in_game() || self.options.open);
        }
    }

    fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.viewer.last_tick).as_secs_f64().min(0.1);
        self.viewer.last_tick = now;
        let v = &mut self.viewer;
        // With the options up the game stands still (its music plays on,
        // to be heard while its loudness is set); the passes missed are
        // not made up afterwards.
        if self.options.open {
            v.next_anim_tick = now;
            return false;
        }
        let mut dirty = false;
        let speed = 900.0 / v.zoom as f64
            * if v.keys.contains(&KeyCode::ShiftLeft) {
                3.0
            } else {
                1.0
            };
        // Simulation clock, at the original's rate (see PACE_RANGE).
        // Ticks are due on a fixed timeline, not "one period after the last redraw",
        // so the rate does not depend on the frame rate. After a pause or a stall
        // the timeline restarts instead of replaying the missed ticks.
        let pace = v.world().map_or(PACE, |w| w.ending.pace);
        let period = Duration::from_nanos(1_000_000_000 * pace as u64 / CLOCK_HZ as u64);
        if v.mode == Mode::Map && v.animate && now >= v.next_anim_tick && v.play.is_some() {
            if now - v.next_anim_tick > period * 4 {
                v.next_anim_tick = now;
            }
            // A pass of the main loop each — the computer players, the
            // tick, the calendar's share, the look at the objectives — for
            // as long as the mission runs, as in 0x101E0.
            let running = |v: &Viewer| v.world().is_some_and(|w| w.ending.running());
            while now >= v.next_anim_tick && running(v) {
                v.pass();
                v.next_anim_tick += period;
            }
            if !running(v) {
                v.animate = false;
            }
            v.rebuild_buckets();
            dirty = true;
        }
        let v = &mut self.viewer;
        // In the game the arrow keys are the game's (`Viewer::arrows`).
        let game = v.in_game();
        // The letters scroll too, but not on the map, where D is the game's.
        let letters = v.mode != Mode::Map;
        let held = |k: &[KeyCode], letter: KeyCode| {
            k.iter().any(|k| v.keys.contains(k)) || (letters && v.keys.contains(&letter))
        };
        let mut d = (0.0, 0.0);
        if held(&[KeyCode::ArrowLeft], KeyCode::KeyA) {
            d.0 -= 1.0;
        }
        if held(&[KeyCode::ArrowRight], KeyCode::KeyD) {
            d.0 += 1.0;
        }
        if held(&[KeyCode::ArrowUp], KeyCode::KeyW) {
            d.1 -= 1.0;
        }
        if held(&[KeyCode::ArrowDown], KeyCode::KeyS) {
            d.1 += 1.0;
        }
        if d != (0.0, 0.0) && v.mode != Mode::Anim && !game {
            let cam = if v.mode == Mode::Map {
                &mut v.cam
            } else {
                &mut v.tcam
            };
            cam.0 += d.0 * speed * dt;
            cam.1 += d.1 * speed * dt;
            dirty = true;
        }
        if v.mode == Mode::Anim && !v.anim.paused && now >= v.anim.next {
            if let Err(e) = v.step_anim() {
                eprintln!("anim: {e}");
            }
            v.anim.next = now + Duration::from_secs_f64(1.0 / v.anim.fps);
            dirty = true;
        }
        dirty
    }

    /// What a key or the mouse did on the options: the settings put to
    /// work, a sample heard, the overlay shut, the program ended.
    fn settle(&mut self, done: options::Done, el: &ActiveEventLoop) {
        if done.changed {
            self.apply();
        }
        if let (Some(n), Some(a)) = (done.hear, &self.viewer.audio) {
            a.preview(n);
        }
        if done.close || done.quit {
            self.options.open = false;
            if let Err(e) = self.viewer.settings.save() {
                eprintln!("the settings were not saved: {e}");
            }
        }
        if done.quit {
            el.exit();
        }
    }

    /// The settings as they stand, put to work: the loudness and the
    /// window. (The picture's size and filter are read at every drawing.)
    fn apply(&mut self) {
        let s = self.viewer.settings;
        if let Some(a) = &self.viewer.audio {
            a.set_gains(audio::Gains::of(&s));
        }
        if let Some(w) = &self.window {
            let full = s.fullscreen.then_some(Fullscreen::Borderless(None));
            if w.fullscreen().is_some() != s.fullscreen {
                w.set_fullscreen(full);
            }
        }
    }

    fn key(&mut self, code: KeyCode, el: &ActiveEventLoop) -> Result<()> {
        // Escape and F10 bring the options up and take them away; while
        // they are up the keys are theirs.
        if self.options.open {
            let key = match code {
                KeyCode::Escape | KeyCode::F10 => options::Key::Back,
                KeyCode::Tab => options::Key::Turn,
                KeyCode::ArrowUp => options::Key::Up,
                KeyCode::ArrowDown => options::Key::Down,
                KeyCode::ArrowLeft => options::Key::Left,
                KeyCode::ArrowRight => options::Key::Right,
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => options::Key::Take,
                _ => return Ok(()),
            };
            let done = self.options.key(key, &mut self.viewer.settings);
            self.settle(done, el);
            return Ok(());
        }
        let v = &mut self.viewer;
        match (v.mode, code) {
            (_, KeyCode::Escape | KeyCode::F10) => {
                self.options.toggle();
                // Nothing of the game's is held while they are up.
                v.keys.clear();
                v.drag = None;
                if let Some(play) = v.play.as_mut() {
                    play.release(Button::Left);
                    play.release(Button::Right);
                }
            }
            (_, KeyCode::F11) => {
                v.settings.fullscreen = !v.settings.fullscreen;
                self.apply();
                self.viewer.settings.save().ok();
                return Ok(());
            }
            (_, KeyCode::Tab) => {
                v.mode = match v.mode {
                    Mode::Map => Mode::Anim,
                    Mode::Anim => Mode::Tiles,
                    Mode::Tiles => Mode::Map,
                };
            }
            (Mode::Map | Mode::Tiles, KeyCode::KeyP) => v.set_palette(v.pal_idx + 1),
            (Mode::Map | Mode::Tiles, KeyCode::KeyO) => {
                v.set_palette(v.pal_idx + v.palettes.len() - 1)
            }
            (Mode::Map | Mode::Tiles, KeyCode::Equal | KeyCode::NumpadAdd) => self.zoom_by(1),
            (Mode::Map | Mode::Tiles, KeyCode::Minus | KeyCode::NumpadSubtract) => self.zoom_by(-1),
            (Mode::Map, KeyCode::PageDown) => {
                v.set_map(v.map_idx + 1)?;
                self.centred = false;
            }
            (Mode::Map, KeyCode::PageUp) => {
                v.set_map(v.map_idx + v.maps.len() - 1)?;
                self.centred = false;
            }
            (Mode::Map, KeyCode::Home) => self.centred = false,
            (Mode::Map, KeyCode::KeyN | KeyCode::KeyB) => {
                let n = v.missions.len().max(1);
                let i = match (v.mission_idx, code) {
                    (None, _) => 0,
                    (Some(i), KeyCode::KeyN) => i + 1,
                    (Some(i), _) => i + n - 1,
                };
                if let Some(c) = v.set_mission(i)? {
                    self.focus(c);
                } else {
                    self.centred = false;
                }
            }
            (Mode::Map, KeyCode::KeyC) => v.free = !v.free,
            (Mode::Map, KeyCode::KeyV) => v.overlay = !v.overlay,
            (Mode::Map, KeyCode::KeyG) => v.show_sprites = !v.show_sprites,
            (Mode::Map, KeyCode::Space | KeyCode::KeyF) => {
                // A mission that is over stays over: R starts it again.
                let over = v.world().is_some_and(|w| !w.ending.running());
                v.animate = !v.animate && !over;
            }
            (Mode::Map, KeyCode::Period) => {
                v.pass();
                v.rebuild_buckets();
            }
            // The original's own keys for the team.
            (Mode::Map, KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4) => {
                v.tap(match code {
                    KeyCode::Digit1 => 0x02,
                    KeyCode::Digit2 => 0x03,
                    KeyCode::Digit3 => 0x04,
                    _ => 0x05,
                });
            }
            (Mode::Map, KeyCode::KeyD) => v.tap(0x20),
            // In place of the panel: a click where the original has the
            // button. The click is made and let go at once.
            (Mode::Map, KeyCode::KeyQ) => {
                let (x, y, w, h) = command::GROUP_BAR;
                v.panel_click(Button::Left, (x + w / 2, y + h / 2));
            }
            // The original's keys (0x18826): the samples, the tunes and
            // the scanner's sound on and off (0x5537F, 0x60B4D, 0x60B4B).
            (Mode::Map, KeyCode::F1 | KeyCode::F2 | KeyCode::F5) => {
                if let Some(Play { world: w, .. }) = v.play.as_mut() {
                    let s = &mut w.sounds;
                    match code {
                        KeyCode::F1 => s.on = !s.on,
                        KeyCode::F2 => s.music_on = !s.music_on,
                        _ => s.ring = !s.ring,
                    }
                }
            }
            (Mode::Map, KeyCode::KeyR) => {
                if let Some(i) = v.mission_idx {
                    v.set_mission(i)?;
                    v.animate = true;
                }
            }
            // The game's own two keys: one ends a mission that is decided,
            // the other leaves one that is not (and ends one that is).
            (Mode::Map, KeyCode::Enter) => {
                if let Some(Play { world: w, .. }) = v.play.as_mut() {
                    w.continue_key();
                }
            }
            (Mode::Map, KeyCode::Backspace) => {
                if let Some(Play { world: w, .. }) = v.play.as_mut() {
                    w.quit_key();
                }
            }
            (Mode::Map, KeyCode::BracketLeft | KeyCode::BracketRight) => {
                if let Some(Play { world: w, .. }) = v.play.as_mut() {
                    let pace = if code == KeyCode::BracketRight {
                        w.ending.pace.saturating_sub(1)
                    } else {
                        w.ending.pace + 1
                    };
                    w.ending.pace = pace.clamp(*PACE_RANGE.start(), *PACE_RANGE.end());
                }
            }
            (Mode::Map, KeyCode::KeyL) => v.paths = !v.paths,
            (Mode::Anim, KeyCode::ArrowRight) => v.load_anim(v.anim.idx + 1)?,
            (Mode::Anim, KeyCode::ArrowLeft) => {
                v.load_anim(v.anim.idx + v.anim.files.len().max(1) - 1)?
            }
            (Mode::Anim, KeyCode::Space) => v.anim.paused = !v.anim.paused,
            (Mode::Anim, KeyCode::Period) => v.step_anim()?,
            (Mode::Anim, KeyCode::BracketRight) => v.anim.fps = (v.anim.fps + 2.0).min(60.0),
            (Mode::Anim, KeyCode::BracketLeft) => v.anim.fps = (v.anim.fps - 2.0).max(2.0),
            _ => {}
        }
        Ok(())
    }

    /// Zoom around the window centre.
    fn zoom_by(&mut self, dz: isize) {
        let (ww, wh) = self.win_size();
        let v = &mut self.viewer;
        let old = v.zoom as f64;
        v.zoom = (v.zoom as isize + dz).clamp(1, 6) as usize;
        let new = v.zoom as f64;
        let cam = if v.mode == Mode::Map {
            &mut v.cam
        } else {
            &mut v.tcam
        };
        cam.0 += ww as f64 / 2.0 / old - ww as f64 / 2.0 / new;
        cam.1 += wh as f64 / 2.0 / old - wh as f64 / 2.0 / new;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Open Syndicate viewer")
            .with_inner_size(LogicalSize::new(1280.0, 800.0));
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
            WindowEvent::Resized(_) => self.request(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        self.viewer.keys.insert(code);
                        if !event.repeat {
                            if let Err(e) = self.key(code, el) {
                                eprintln!("{e}");
                            }
                        }
                    } else {
                        self.viewer.keys.remove(&code);
                    }
                    self.request();
                }
            }
            WindowEvent::MouseInput { state, button, .. } if self.options.open => {
                let at = (self.viewer.mouse.0 as f32, self.viewer.mouse.1 as f32);
                let done = match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        let (win, s) = (self.win_size(), &mut self.viewer.settings);
                        self.options.press(at, win, s)
                    }
                    (MouseButton::Left, ElementState::Released) => self.options.release(),
                    _ => options::Done::default(),
                };
                self.settle(done, el);
                self.request();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let v = &mut self.viewer;
                // On the game's screen the left and right buttons are the
                // game's. Elsewhere the left and the middle one drag.
                let game = v.in_game();
                let hand = match button {
                    MouseButton::Left if game => Some(Button::Left),
                    MouseButton::Right if game => Some(Button::Right),
                    _ => None,
                };
                let at = v.game_mouse();
                match (hand, v.play.as_mut()) {
                    (Some(b), Some(play)) if down => play.press(b, at),
                    (Some(b), Some(play)) => play.release(b),
                    _ if !game
                        && (button == MouseButton::Middle || button == MouseButton::Left) =>
                    {
                        v.drag = down.then_some(v.mouse);
                    }
                    _ => {}
                }
            }
            // The window no longer has the keyboard: a key or a button
            // held would never be seen to come up, and the view would go
            // on moving.
            WindowEvent::Focused(false) => {
                let v = &mut self.viewer;
                v.keys.clear();
                v.drag = None;
                if let Some(play) = v.play.as_mut() {
                    play.release(Button::Left);
                    play.release(Button::Right);
                }
            }
            // The mouse gone from the window is not a mouse held against
            // the game's screen edge: it rests in the middle.
            WindowEvent::CursorLeft { .. } => {
                let (ww, wh) = self.viewer.win;
                self.viewer.mouse = (ww as f64 / 2.0, wh as f64 / 2.0);
                self.viewer.drag = None;
            }
            WindowEvent::CursorMoved { position, .. } if self.options.open => {
                self.viewer.mouse = (position.x, position.y);
                let at = (position.x as f32, position.y as f32);
                let (win, s) = (self.win_size(), &mut self.viewer.settings);
                let done = self.options.moved(at, win, s);
                self.settle(done, el);
                self.request();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = (position.x, position.y);
                if let Some(d) = self.viewer.drag {
                    let z = self.viewer.zoom as f64;
                    let v = &mut self.viewer;
                    let cam = if v.mode == Mode::Map {
                        &mut v.cam
                    } else {
                        &mut v.tcam
                    };
                    cam.0 -= (p.0 - d.0) / z;
                    cam.1 -= (p.1 - d.1) / z;
                    self.viewer.drag = Some(p);
                    self.request();
                }
                self.viewer.mouse = p;
                // The game's pointer is part of its picture: it moves
                // with the mouse, not with the passes.
                if self.viewer.in_game() {
                    self.request();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y > 0.0,
                    MouseScrollDelta::PixelDelta(p) => p.y > 0.0,
                };
                if self.viewer.mode != Mode::Anim && !self.viewer.in_game() && !self.options.open {
                    self.zoom_by(if up { 1 } else { -1 });
                    self.request();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.tick() {
            self.request();
        }
        let v = &self.viewer;
        let scrolling = !v.keys.is_empty();
        if scrolling {
            el.set_control_flow(ControlFlow::wait_duration(Duration::from_millis(8)));
        } else if v.mode == Mode::Anim && !v.anim.paused {
            el.set_control_flow(ControlFlow::WaitUntil(v.anim.next));
        } else if v.mode == Mode::Map && v.animate && v.play.is_some() {
            el.set_control_flow(ControlFlow::WaitUntil(v.next_anim_tick));
        } else {
            el.set_control_flow(ControlFlow::Wait);
        }
    }
}

impl App {
    fn focus(&mut self, (x, y): (f64, f64)) {
        let (ww, wh) = self.win_size();
        let z = self.viewer.zoom as f64;
        self.viewer.cam = (x - ww as f64 / z / 2.0, y - wh as f64 / z / 2.0);
        self.centred = true;
    }
    fn request(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
