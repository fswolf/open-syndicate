//! The options overlay: a panel of today's kind laid over whatever the
//! window shows, for the settings of `settings.rs`. It is not the game's
//! and does not look like it.
//!
//! Where everything is comes from one reckoning (`Layout`), which the
//! drawing and the mouse both go by.

use crate::discord;
use crate::settings::{Aspect, Choice, Filter, Hidden, Language, Pointer, Scaling, Settings};
use crate::text::{mix, Font};

/// A place in the window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl R {
    pub(crate) fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub(crate) fn mid(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// The same with so much more on every side.
    pub(crate) fn wider(&self, by: f32) -> R {
        R {
            x: self.x - by,
            y: self.y - by,
            w: self.w + 2.0 * by,
            h: self.h + 2.0 * by,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Audio,
    Video,
    Game,
    Controller,
}

const PAGES: [(Page, &str); 4] = [
    (Page::Audio, "Audio"),
    (Page::Video, "Video"),
    (Page::Game, "Game"),
    (Page::Controller, "Controller"),
];

/// A line of a page: one setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Master,
    Music,
    Effects,
    Interface,
    Scaling,
    Aspect,
    Filter,
    Pointer,
    Hidden,
    Glow,
    Reach,
    Fullscreen,
    Language,
    Intro,
    Smooth,
    ClearFont,
    QuickExit,
    Discord,
    PadSpeed,
    PadHelp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Slider,
    Choice,
    Switch,
}

/// The buttons under the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Defaults,
    Quit,
    Back,
}

const BUTTONS: [(Press, &str); 3] = [
    (Press::Defaults, "Defaults"),
    (Press::Quit, "Quit"),
    (Press::Back, "Back"),
];

/// What a key or the mouse did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Done {
    /// A setting is not what it was.
    pub changed: bool,
    /// A sample to let the new loudness be heard by.
    pub hear: Option<u8>,
    /// The overlay is to go; the program is to end.
    pub close: bool,
    pub quit: bool,
}

/// A slider's step by the keys.
const STEP: isize = 5;

/// Which Open Syndicate this is, in the bottom right corner: the workspace's
/// one version, by which the packages are named too.
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

impl Page {
    /// The lines of a page.
    pub fn items(self) -> &'static [Item] {
        match self {
            Page::Audio => &[Item::Master, Item::Music, Item::Effects, Item::Interface],
            Page::Video => &[
                Item::Scaling,
                Item::Aspect,
                Item::Filter,
                Item::Pointer,
                Item::Hidden,
                Item::Glow,
                Item::Reach,
                Item::Fullscreen,
            ],
            Page::Controller => &[Item::PadSpeed, Item::PadHelp],
            Page::Game => {
                const ALL: &[Item] = &[
                    Item::Language,
                    Item::Intro,
                    Item::Smooth,
                    Item::ClearFont,
                    Item::QuickExit,
                    Item::Discord,
                ];
                // (Of Discord only where there is something for it to show.)
                match discord::application() {
                    Some(_) => ALL,
                    None => &ALL[..ALL.len() - 1],
                }
            }
        }
    }
}

impl Item {
    fn kind(self) -> Kind {
        match self {
            Item::Master | Item::Music | Item::Effects | Item::Interface | Item::PadSpeed => {
                Kind::Slider
            }
            Item::Scaling
            | Item::Aspect
            | Item::Filter
            | Item::Pointer
            | Item::Hidden
            | Item::Language => Kind::Choice,
            Item::Glow
            | Item::Reach
            | Item::Fullscreen
            | Item::Intro
            | Item::Smooth
            | Item::ClearFont
            | Item::QuickExit
            | Item::Discord
            | Item::PadHelp => Kind::Switch,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Item::Master => "Master volume",
            Item::Music => "Music",
            Item::Effects => "Sound effects",
            Item::Interface => "Interface sounds",
            Item::Scaling => "Scaling",
            Item::Aspect => "Aspect",
            Item::Filter => "Filter",
            Item::Pointer => "Mouse pointer",
            Item::Hidden => "Hidden agents",
            Item::Glow => "Fire and blast glow",
            Item::Reach => "Persuadertron range",
            Item::Fullscreen => "Fullscreen",
            Item::Language => "Language",
            Item::Intro => "Intro film",
            Item::Smooth => "Smooth movement",
            Item::ClearFont => "Clearer font",
            Item::QuickExit => "F10 quick exit",
            Item::Discord => "Show in Discord",
            Item::PadSpeed => "Pointer speed",
            Item::PadHelp => "Aim help",
        }
    }

    /// A slider's setting.
    fn level(self, s: &mut Settings) -> Option<&mut u8> {
        Some(match self {
            Item::Master => &mut s.master,
            Item::Music => &mut s.music,
            Item::Effects => &mut s.effects,
            Item::Interface => &mut s.interface,
            Item::PadSpeed => &mut s.pad_speed,
            _ => return None,
        })
    }

    /// Whether a switch is on.
    fn on(self, s: &Settings) -> bool {
        match self {
            Item::Intro => s.intro,
            Item::Smooth => s.smooth,
            Item::Glow => s.glow,
            Item::Reach => s.reach,
            Item::ClearFont => s.clear_font,
            Item::QuickExit => s.quick_exit,
            Item::Discord => s.discord,
            Item::PadHelp => s.pad_help,
            _ => s.fullscreen,
        }
    }

    fn words(self, s: &Settings) -> String {
        let mut copy = *s;
        match self {
            Item::Scaling => s.scaling.label().into(),
            Item::Aspect => s.aspect.label().into(),
            Item::Filter => s.filter.label().into(),
            Item::Pointer => s.pointer.label().into(),
            Item::Hidden => s.hidden.label().into(),
            Item::Language => s.language.label().into(),
            Item::Glow
            | Item::Reach
            | Item::Fullscreen
            | Item::Intro
            | Item::Smooth
            | Item::ClearFont
            | Item::QuickExit
            | Item::Discord
            | Item::PadHelp => if self.on(s) { "On" } else { "Off" }.into(),
            _ => self
                .level(&mut copy)
                .map_or(String::new(), |v| v.to_string()),
        }
    }

    /// The setting moved on by so many steps: a slider by fives within 0
    /// to 100, a choice round its list, a switch over (whatever the sign).
    fn step(self, s: &mut Settings, by: isize) {
        match self {
            Item::Scaling => s.scaling = Scaling::step(s.scaling, by),
            Item::Aspect => s.aspect = Aspect::step(s.aspect, by),
            Item::Filter => s.filter = Filter::step(s.filter, by),
            Item::Pointer => s.pointer = Pointer::step(s.pointer, by),
            Item::Hidden => s.hidden = Hidden::step(s.hidden, by),
            Item::Fullscreen => s.fullscreen = !s.fullscreen,
            Item::Language => s.language = Language::step(s.language, by),
            Item::Intro => s.intro = !s.intro,
            Item::Smooth => s.smooth = !s.smooth,
            Item::Glow => s.glow = !s.glow,
            Item::Reach => s.reach = !s.reach,
            Item::ClearFont => s.clear_font = !s.clear_font,
            Item::QuickExit => s.quick_exit = !s.quick_exit,
            Item::Discord => s.discord = !s.discord,
            Item::PadHelp => s.pad_help = !s.pad_help,
            _ => {
                if let Some(v) = self.level(s) {
                    *v = (*v as isize + by * STEP).clamp(0, 100) as u8;
                }
            }
        }
    }

    /// The sample a new loudness is heard by: a pistol's shot for the
    /// effects, the click for the interface and for everything. The music
    /// is heard as it plays.
    fn hear(self) -> Option<u8> {
        match self {
            Item::Effects => Some(syn_engine::sound::sample::FIRED[2]),
            Item::Master | Item::Interface => Some(0x15),
            _ => None,
        }
    }
}

/// Where the overlay's parts are in a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// How many pixels one of the overlay's own units is.
    pub s: f32,
    pub panel: R,
    pub tabs: [(Page, R); 4],
    /// Each line of the page: the whole line, and the part that is its
    /// slider, choice or switch.
    pub rows: Vec<(Item, R, R)>,
    pub buttons: [(Press, R); 3],
}

impl Layout {
    /// The overlay is 520 units wide and stands in the middle; a unit is a
    /// pixel in a window of 960 x 600 or less and grows with the window.
    pub fn new(win: (usize, usize), page: Page) -> Layout {
        let (ww, wh) = (win.0 as f32, win.1 as f32);
        let s = unit(win);
        let items = page.items();
        let (width, pad, row) = (520.0 * s, 28.0 * s, 46.0 * s);
        // Title, pages, lines, buttons, a line of help.
        let height = pad + 40.0 * s + 44.0 * s + row * items.len() as f32 + 76.0 * s + pad;
        let panel = R {
            x: ((ww - width) / 2.0).round(),
            y: ((wh - height) / 2.0).round(),
            w: width,
            h: height,
        };
        let inner = panel.w - 2.0 * pad;
        let tabs_y = panel.y + pad + 40.0 * s;
        let tab = |n: usize| R {
            x: panel.x + pad + n as f32 * 96.0 * s,
            y: tabs_y,
            w: 88.0 * s,
            h: 32.0 * s,
        };
        let rows_y = tabs_y + 44.0 * s;
        let rows = items.iter().enumerate().map(|(n, &item)| {
            let line = R {
                x: panel.x + pad - 10.0 * s,
                y: rows_y + n as f32 * row,
                w: inner + 20.0 * s,
                h: row - 4.0 * s,
            };
            let control = R {
                x: panel.x + pad + inner * 0.42,
                w: inner * 0.58,
                ..line
            };
            (item, line, control)
        });
        let rows: Vec<_> = rows.collect();
        let buttons_y = rows_y + items.len() as f32 * row + 14.0 * s;
        let button = |n: usize| {
            let w = 104.0 * s;
            // The first at the left, the others at the right.
            let x = match n {
                0 => panel.x + pad,
                _ => panel.x + panel.w - pad - (3 - n) as f32 * (w + 10.0 * s) + 10.0 * s,
            };
            R {
                x,
                y: buttons_y,
                w,
                h: 34.0 * s,
            }
        };
        Layout {
            s,
            panel,
            tabs: std::array::from_fn(|n| (PAGES[n].0, tab(n))),
            rows,
            buttons: [
                (BUTTONS[0].0, button(0)),
                (BUTTONS[1].0, button(1)),
                (BUTTONS[2].0, button(2)),
            ],
        }
    }

    /// A slider's track within its part of the line: room is left at its
    /// right for the number.
    fn track(&self, control: R) -> R {
        R {
            w: control.w - 44.0 * self.s,
            ..control
        }
    }
}

/// The overlay: whether it is up, and what of it is in hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub open: bool,
    pub page: Page,
    /// The line the keys change.
    pub row: usize,
    /// The slider the mouse holds, by its line.
    held: Option<usize>,
    /// What the mouse is over, for lighting it: a line, a button.
    over: (Option<usize>, Option<Press>),
}

impl Default for Options {
    fn default() -> Self {
        Options {
            open: false,
            page: Page::Audio,
            row: 0,
            held: None,
            over: (None, None),
        }
    }
}

/// The keys the overlay knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    /// Enter or the space bar.
    Take,
    /// Tab, or Page Down; Page Up.
    Turn,
    TurnBack,
    /// Escape.
    Back,
}

impl Options {
    pub fn toggle(&mut self) {
        *self = Options {
            open: !self.open,
            page: self.page,
            row: self.row,
            ..Options::default()
        };
    }

    fn turn_to(&mut self, page: Page) {
        if page != self.page {
            (self.page, self.row, self.held) = (page, 0, None);
        }
    }

    fn step(&self, item: Item, s: &mut Settings, by: isize) -> Done {
        let was = *s;
        item.step(s, by);
        Done {
            changed: *s != was,
            hear: item.hear().filter(|_| *s != was),
            ..Done::default()
        }
    }

    pub fn key(&mut self, key: Key, s: &mut Settings) -> Done {
        let items = self.page.items();
        match key {
            Key::Back => {
                return Done {
                    close: true,
                    ..Done::default()
                }
            }
            Key::Turn | Key::TurnBack => {
                let by = if key == Key::Turn { 1 } else { PAGES.len() - 1 };
                let at = PAGES.iter().position(|p| p.0 == self.page).unwrap_or(0);
                self.turn_to(PAGES[(at + by) % PAGES.len()].0);
            }
            Key::Up => self.row = (self.row + items.len() - 1) % items.len(),
            Key::Down => self.row = (self.row + 1) % items.len(),
            Key::Left => return self.step(items[self.row], s, -1),
            Key::Right => return self.step(items[self.row], s, 1),
            // A slider is not "taken"; a choice goes on, a switch over.
            Key::Take if items[self.row].kind() != Kind::Slider => {
                return self.step(items[self.row], s, 1)
            }
            Key::Take => {}
        }
        Done::default()
    }

    /// A slider set from where the mouse is along its track.
    fn slide(&self, l: &Layout, n: usize, x: f32, s: &mut Settings) -> bool {
        let (item, _, control) = l.rows[n];
        let track = l.track(control);
        let level = ((x - track.x) / track.w * 100.0).round().clamp(0.0, 100.0) as u8;
        match item.level(s) {
            Some(v) if *v != level => {
                *v = level;
                true
            }
            _ => false,
        }
    }

    /// The left button down at a place of the window.
    pub fn press(&mut self, at: (f32, f32), win: (usize, usize), s: &mut Settings) -> Done {
        let l = Layout::new(win, self.page);
        if let Some(&(page, _)) = l.tabs.iter().find(|t| t.1.has(at)) {
            self.turn_to(page);
            return Done::default();
        }
        if let Some(&(press, _)) = l.buttons.iter().find(|b| b.1.has(at)) {
            return match press {
                Press::Defaults => {
                    let was = *s;
                    // (Which game was played last is no matter of taste.)
                    *s = Settings {
                        campaign: was.campaign,
                        ..Settings::default()
                    };
                    Done {
                        changed: *s != was,
                        ..Done::default()
                    }
                }
                Press::Quit => Done {
                    quit: true,
                    ..Done::default()
                },
                Press::Back => Done {
                    close: true,
                    ..Done::default()
                },
            };
        }
        let Some(n) = l.rows.iter().position(|r| r.1.has(at)) else {
            return Done::default();
        };
        self.row = n;
        let (item, _, control) = l.rows[n];
        if !control.has(at) {
            return Done::default();
        }
        match item.kind() {
            Kind::Slider => {
                self.held = Some(n);
                Done {
                    changed: self.slide(&l, n, at.0, s),
                    ..Done::default()
                }
            }
            // The left third goes back, the rest goes on.
            Kind::Choice if at.0 < control.x + control.w / 3.0 => self.step(item, s, -1),
            _ => self.step(item, s, 1),
        }
    }

    /// The mouse moved: a held slider follows it; what is under it lights.
    pub fn moved(&mut self, at: (f32, f32), win: (usize, usize), s: &mut Settings) -> Done {
        let l = Layout::new(win, self.page);
        self.over = (
            l.rows.iter().position(|r| r.1.has(at)),
            l.buttons.iter().find(|b| b.1.has(at)).map(|b| b.0),
        );
        Done {
            changed: self.held.is_some_and(|n| self.slide(&l, n, at.0, s)),
            ..Done::default()
        }
    }

    /// The button let go: a slider let go is heard.
    pub fn release(&mut self) -> Done {
        let items = self.page.items();
        Done {
            hear: self.held.take().and_then(|n| items[n].hear()),
            ..Done::default()
        }
    }
}

pub mod colour {
    pub const PANEL: u32 = 0x161A22;
    pub const EDGE: u32 = 0x2C3442;
    pub const LINE: u32 = 0x222835;
    pub const TEXT: u32 = 0xE8ECF2;
    pub const DIM: u32 = 0x8A93A3;
    pub const TRACK: u32 = 0x343C4C;
    pub const ACCENT: u32 = 0x4FB6FF;
    pub const KNOB: u32 = 0xFFFFFF;
}

/// How many pixels an overlay's unit is: one in a window of 960 x 600 or less, and more with
/// a bigger one.
pub(crate) fn unit(win: (usize, usize)) -> f32 {
    (win.0 as f32 / 960.0).min(win.1 as f32 / 600.0).max(1.0)
}

/// What is behind an overlay goes dark — a quarter of its light, and a little of the
/// panel's blue — and its panel is laid on it.
pub(crate) fn backdrop(buf: &mut [u32], w: usize, panel: R, u: f32) {
    for px in buf.iter_mut() {
        *px = ((*px >> 2) & 0x3F3F3F) + 0x06080C;
    }
    round_box(buf, w, panel.wider(1.0), 15.0 * u, colour::EDGE);
    round_box(buf, w, panel, 14.0 * u, colour::PANEL);
}

/// A box with rounded corners laid over the picture, its edge softened by
/// a pixel.
pub(crate) fn round_box(buf: &mut [u32], w: usize, r: R, radius: f32, c: u32) {
    let h = buf.len() / w.max(1);
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
    let (x0, y0) = (r.x.floor().max(0.0) as usize, r.y.floor().max(0.0) as usize);
    let (x1, y1) = (
        ((r.x + r.w).ceil().max(0.0) as usize).min(w),
        ((r.y + r.h).ceil().max(0.0) as usize).min(h),
    );
    for y in y0..y1 {
        for x in x0..x1 {
            // How far the pixel's middle is inside the box: from the
            // nearest side, or in a corner from the corner's circle.
            let (px, py) = (x as f32 + 0.5 - r.x, y as f32 + 0.5 - r.y);
            let dx = (radius - px).max(px - (r.w - radius)).max(0.0);
            let dy = (radius - py).max(py - (r.h - radius)).max(0.0);
            let inside = if dx > 0.0 && dy > 0.0 {
                radius - (dx * dx + dy * dy).sqrt()
            } else {
                px.min(r.w - px).min(py).min(r.h - py)
            };
            let cover = (inside + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                let at = y * w + x;
                buf[at] = mix(buf[at], c, (cover * 255.0) as u32);
            }
        }
    }
}

impl Options {
    /// The overlay drawn over a window's picture. `by_pad`: whoever looks at it has a controller
    /// in hand.
    pub fn draw(
        &self,
        buf: &mut [u32],
        win: (usize, usize),
        s: &Settings,
        font: &Font,
        by_pad: bool,
    ) {
        let w = win.0;
        if w == 0 || buf.len() < w {
            return;
        }
        let l = Layout::new(win, self.page);
        let u = l.s;
        let words = |buf: &mut [u32], at: (f32, f32), px: f32, c: u32, t: &str| {
            font.write(buf, w, (at.0, at.1 + px * 0.36), px, c, t)
        };
        // Words with their middle, or their right end, at a place.
        let centred = |buf: &mut [u32], at: (f32, f32), px: f32, c: u32, t: &str| {
            words(buf, (at.0 - font.width(t, px) / 2.0, at.1), px, c, t)
        };
        backdrop(buf, w, l.panel, u);
        let pad = 28.0 * u;
        words(
            buf,
            (l.panel.x + pad, l.panel.y + pad + 12.0 * u),
            24.0 * u,
            colour::TEXT,
            "Options",
        );
        for (n, &(page, r)) in l.tabs.iter().enumerate() {
            let on = page == self.page;
            let c = if on { colour::TEXT } else { colour::DIM };
            words(buf, (r.x, r.mid().1), 16.0 * u, c, PAGES[n].1);
            if on {
                let under = R {
                    x: r.x,
                    y: r.y + r.h - 3.0 * u,
                    w: font.width(PAGES[n].1, 16.0 * u),
                    h: 3.0 * u,
                };
                round_box(buf, w, under, 1.5 * u, colour::ACCENT);
            }
        }
        for (n, &(item, line, control)) in l.rows.iter().enumerate() {
            if n == self.row || self.over.0 == Some(n) {
                round_box(buf, w, line, 8.0 * u, colour::LINE);
            }
            let mid = line.mid().1;
            words(
                buf,
                (line.x + 10.0 * u, mid),
                15.0 * u,
                colour::TEXT,
                item.label(),
            );
            let value = item.words(s);
            match item.kind() {
                Kind::Slider => {
                    let track = l.track(control);
                    let level = value.parse::<f32>().unwrap_or(0.0) / 100.0;
                    let bar = |x: f32, wide: f32| R {
                        x,
                        y: mid - 3.0 * u,
                        w: wide,
                        h: 6.0 * u,
                    };
                    round_box(buf, w, bar(track.x, track.w), 3.0 * u, colour::TRACK);
                    round_box(
                        buf,
                        w,
                        bar(track.x, track.w * level),
                        3.0 * u,
                        colour::ACCENT,
                    );
                    let knob = 8.0 * u;
                    let at = track.x + track.w * level;
                    round_box(
                        buf,
                        w,
                        R {
                            x: at - knob,
                            y: mid - knob,
                            w: 2.0 * knob,
                            h: 2.0 * knob,
                        },
                        knob,
                        colour::KNOB,
                    );
                    let right = control.x + control.w - font.width(&value, 14.0 * u);
                    words(buf, (right, mid), 14.0 * u, colour::DIM, &value);
                }
                Kind::Choice => {
                    centred(
                        buf,
                        (control.x + 10.0 * u, mid),
                        18.0 * u,
                        colour::DIM,
                        "\u{2039}",
                    );
                    centred(
                        buf,
                        (control.x + control.w - 10.0 * u, mid),
                        18.0 * u,
                        colour::DIM,
                        "\u{203A}",
                    );
                    centred(buf, (control.mid().0, mid), 15.0 * u, colour::TEXT, &value);
                }
                Kind::Switch => {
                    let on = item.on(s);
                    let pill = R {
                        x: control.x + control.w - 44.0 * u,
                        y: mid - 11.0 * u,
                        w: 44.0 * u,
                        h: 22.0 * u,
                    };
                    round_box(
                        buf,
                        w,
                        pill,
                        11.0 * u,
                        if on { colour::ACCENT } else { colour::TRACK },
                    );
                    let knob = 8.0 * u;
                    let at = if on {
                        pill.x + pill.w - 11.0 * u
                    } else {
                        pill.x + 11.0 * u
                    };
                    round_box(
                        buf,
                        w,
                        R {
                            x: at - knob,
                            y: mid - knob,
                            w: 2.0 * knob,
                            h: 2.0 * knob,
                        },
                        knob,
                        colour::KNOB,
                    );
                    let right = pill.x - 12.0 * u - font.width(&value, 14.0 * u);
                    words(buf, (right, mid), 14.0 * u, colour::DIM, &value);
                }
            }
        }
        for (n, &(press, r)) in l.buttons.iter().enumerate() {
            let lit = self.over.1 == Some(press);
            round_box(
                buf,
                w,
                r,
                8.0 * u,
                if lit { colour::TRACK } else { colour::EDGE },
            );
            centred(buf, r.mid(), 14.0 * u, colour::TEXT, BUTTONS[n].1);
        }
        let help = match by_pad {
            true => "B back  \u{00B7}  LB RB page  \u{00B7}  D-pad choose and change",
            false => "Esc back  \u{00B7}  Tab page  \u{00B7}  Arrow keys choose and change",
        };
        let y = l.panel.y + l.panel.h - pad + 4.0 * u;
        words(buf, (l.panel.x + pad, y), 12.0 * u, colour::DIM, help);
        let right = l.panel.x + l.panel.w - pad - font.width(VERSION, 12.0 * u);
        words(buf, (right, y), 12.0 * u, colour::DIM, VERSION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: (usize, usize) = (960, 600);

    #[test]
    fn the_overlay_stands_in_the_middle_and_grows_with_the_window() {
        let l = Layout::new(WIN, Page::Audio);
        // One unit a pixel: 520 wide; 28 + 40 + 44 + 4 x 46 + 76 + 28 = 400
        // high.
        assert_eq!(l.s, 1.0);
        assert_eq!(
            l.panel,
            R {
                x: 220.0,
                y: 100.0,
                w: 520.0,
                h: 400.0
            }
        );
        // The lines: 46 apart from 100 + 28 + 40 + 44 = 212; a line's
        // control is the right 58 hundredths of the 464 inside the edges.
        assert_eq!(l.rows.len(), 4);
        assert_eq!(l.rows[0].0, Item::Master);
        assert_eq!(
            l.rows[0].1,
            R {
                x: 238.0,
                y: 212.0,
                w: 484.0,
                h: 42.0
            }
        );
        assert_eq!(l.rows[3].1.y, 212.0 + 3.0 * 46.0);
        let c = l.rows[0].2;
        assert!((c.x - (248.0 + 464.0 * 0.42)).abs() < 0.01 && (c.x + c.w - 712.0).abs() < 0.01);
        // Buttons: one at the left edge, two at the right, 10 apart.
        assert_eq!(l.buttons[0].1.x, 248.0);
        assert_eq!(l.buttons[2].1.x + l.buttons[2].1.w, 712.0);
        assert_eq!(l.buttons[1].1.x + 104.0 + 10.0, l.buttons[2].1.x);
        // Twice the window, twice everything, still in the middle.
        let big = Layout::new((1920, 1200), Page::Audio);
        assert_eq!(big.s, 2.0);
        assert_eq!(
            big.panel,
            R {
                x: 440.0,
                y: 200.0,
                w: 1040.0,
                h: 800.0
            }
        );
        // A window wider than it is high goes by its height; a small one
        // keeps a unit at a pixel.
        assert_eq!(Layout::new((3840, 1200), Page::Video).s, 2.0);
        assert_eq!(Layout::new((640, 400), Page::Video).s, 1.0);
    }

    #[test]
    fn the_keys_choose_and_change() {
        let mut o = Options::default();
        let mut s = Settings::default();
        o.toggle();
        assert!(o.open);
        // Left on the first line: the master volume down by five, heard
        // by the click. At 100 right changes nothing and nothing is heard.
        assert_eq!(o.key(Key::Right, &mut s), Done::default());
        let d = o.key(Key::Left, &mut s);
        assert_eq!((s.master, d.changed, d.hear), (95, true, Some(0x15)));
        // Down twice: the effects, heard by the pistol; up from the top
        // goes round to the bottom.
        o.key(Key::Down, &mut s);
        o.key(Key::Down, &mut s);
        let d = o.key(Key::Left, &mut s);
        assert_eq!((s.effects, d.hear), (95, Some(2)));
        o.row = 0;
        o.key(Key::Up, &mut s);
        assert_eq!(o.row, 3);
        // Enter does nothing to a slider.
        assert_eq!(o.key(Key::Take, &mut s), Done::default());
        // The other page: its first line. Left from the first choice goes
        // round to the last; Enter goes on; nothing is heard.
        o.key(Key::Turn, &mut s);
        assert_eq!((o.page, o.row), (Page::Video, 0));
        let d = o.key(Key::Left, &mut s);
        assert_eq!((s.scaling, d.changed, d.hear), (Scaling::Fit, true, None));
        o.key(Key::Take, &mut s);
        o.key(Key::Take, &mut s);
        assert_eq!(s.scaling, Scaling::Integer);
        o.row = 3;
        o.key(Key::Take, &mut s);
        assert_eq!(s.pointer, Pointer::Picture);
        o.row = 4;
        o.key(Key::Take, &mut s);
        assert_eq!(s.hidden, Hidden::Covered);
        o.row = 5;
        o.key(Key::Take, &mut s);
        assert!(!s.glow && s.reach);
        o.row = 6;
        o.key(Key::Take, &mut s);
        assert!(!s.reach);
        o.row = 7;
        o.key(Key::Take, &mut s);
        o.key(Key::Left, &mut s);
        o.key(Key::Right, &mut s);
        assert!(s.fullscreen);
        // The third page.
        o.key(Key::Turn, &mut s);
        assert_eq!(
            (o.page, o.page.items()),
            (
                Page::Game,
                &[
                    Item::Language,
                    Item::Intro,
                    Item::Smooth,
                    Item::ClearFont,
                    Item::QuickExit,
                    Item::Discord
                ][..],
            )
        );
        o.key(Key::Take, &mut s);
        assert_eq!(
            (s.language, s.language.label()),
            (Language::French, "Français")
        );
        let names = [0; 4].map(|_| {
            o.key(Key::Take, &mut s);
            s.language.label()
        });
        assert_eq!(names, ["Italiano", "Deutsch", "Español", "English"]);
        o.key(Key::Down, &mut s);
        o.key(Key::Take, &mut s);
        assert!(!s.intro && s.smooth);
        o.key(Key::Down, &mut s);
        let d = o.key(Key::Take, &mut s);
        assert!(!s.smooth && s.clear_font && d.changed);
        o.key(Key::Down, &mut s);
        let d = o.key(Key::Take, &mut s);
        assert!(!s.clear_font && !s.quick_exit && d.changed);
        o.key(Key::Down, &mut s);
        let d = o.key(Key::Take, &mut s);
        assert!(s.quick_exit && s.discord && d.changed);
        o.key(Key::Down, &mut s);
        let d = o.key(Key::Take, &mut s);
        assert!(!s.discord && d.changed);
        // The controller's, and round to the first and back.
        o.key(Key::Turn, &mut s);
        assert_eq!(o.page.items(), [Item::PadSpeed, Item::PadHelp]);
        o.key(Key::Right, &mut s);
        o.key(Key::Down, &mut s);
        o.key(Key::Take, &mut s);
        assert_eq!((s.pad_speed, s.pad_help), (55, false));
        o.key(Key::Turn, &mut s);
        assert_eq!(o.page, Page::Audio);
        o.key(Key::TurnBack, &mut s);
        assert_eq!(o.page, Page::Controller);
        o.key(Key::TurnBack, &mut s);
        assert_eq!(o.page, Page::Game);
        o.key(Key::Turn, &mut s);
        // A slider stops at its ends.
        o.key(Key::Turn, &mut s);
        s.music = 3;
        o.row = 1;
        o.key(Key::Left, &mut s);
        assert_eq!(s.music, 0);
        assert!(!o.key(Key::Left, &mut s).changed);
        // Escape asks for the overlay to go.
        assert!(o.key(Key::Back, &mut s).close);
    }

    #[test]
    fn the_mouse_slides_chooses_and_presses() {
        let mut o = Options::default();
        let mut s = Settings::default();
        o.toggle();
        let l = Layout::new(WIN, Page::Audio);
        // The music's track: from the control's left to 44 short of its
        // right. A press a quarter of the way along sets 25 and holds
        // the slider; the mouse then moves it wherever it goes, even off
        // the line, and letting go is heard — but music is not.
        let (_, line, control) = l.rows[1];
        let track = l.track(control);
        assert_eq!(track.w, control.w - 44.0);
        let d = o.press((track.x + track.w * 0.25, line.y + 5.0), WIN, &mut s);
        assert_eq!((s.music, d.changed, o.row), (25, true, 1));
        let d = o.moved((track.x + track.w * 0.6, 5.0), WIN, &mut s);
        assert_eq!((s.music, d.changed), (60, true));
        o.moved((2000.0, 5.0), WIN, &mut s);
        assert_eq!(s.music, 100);
        o.moved((0.0, 5.0), WIN, &mut s);
        assert_eq!(s.music, 0);
        assert_eq!(o.release(), Done::default());
        // Let go, the slider no longer follows.
        assert!(!o.moved((track.x + track.w, 5.0), WIN, &mut s).changed);
        // The effects' slider let go is heard by the pistol.
        let (_, line, control) = l.rows[2];
        o.press((control.x + 1.0, line.y + 5.0), WIN, &mut s);
        assert_eq!(s.effects, 0);
        assert_eq!(o.release().hear, Some(2));
        // A press on a line's words only chooses the line.
        let d = o.press((l.rows[0].1.x + 12.0, l.rows[0].1.y + 5.0), WIN, &mut s);
        assert_eq!((d, o.row, s.master), (Done::default(), 0, 100));
        // The other page by its tab. A choice: its left third goes back,
        // the rest goes on.
        o.press(l.tabs[1].1.mid(), WIN, &mut s);
        assert_eq!(o.page, Page::Video);
        let l = Layout::new(WIN, Page::Video);
        let (_, line, control) = l.rows[2];
        o.press((control.x + control.w - 5.0, line.y + 5.0), WIN, &mut s);
        assert_eq!(s.filter, Filter::Smooth);
        o.press((control.x + 5.0, line.y + 5.0), WIN, &mut s);
        o.press((control.x + 5.0, line.y + 5.0), WIN, &mut s);
        assert_eq!(s.filter, Filter::Nearest);
        o.press(l.rows[7].2.mid(), WIN, &mut s);
        assert!(s.fullscreen);
        // The buttons.
        let d = o.press(l.buttons[0].1.mid(), WIN, &mut s);
        assert_eq!((s, d.changed), (Settings::default(), true));
        assert!(o.press(l.buttons[1].1.mid(), WIN, &mut s).quit);
        assert!(o.press(l.buttons[2].1.mid(), WIN, &mut s).close);
        // Beside the overlay: nothing.
        assert_eq!(o.press((5.0, 5.0), WIN, &mut s), Done::default());
    }

    #[test]
    fn it_is_drawn_over_the_picture_and_darkens_the_rest() {
        let font = Font::new();
        let mut buf = vec![0xFFFFFFu32; WIN.0 * WIN.1];
        let mut o = Options::default();
        o.toggle();
        o.draw(&mut buf, WIN, &Settings::default(), &font, false);
        // Outside the panel: a quarter of white and the tint.
        assert_eq!(buf[0], 0x3F3F3F + 0x06080C);
        // Well inside the panel, clear of everything: the panel's colour.
        let l = Layout::new(WIN, Page::Audio);
        let at = |x: f32, y: f32| buf[y as usize * WIN.0 + x as usize];
        assert_eq!(at(l.panel.x + 8.0, l.panel.y + 200.0), colour::PANEL);
        // The master slider at 100: its track all accent, the knob at its
        // right end.
        let (_, line, control) = l.rows[0];
        let track = l.track(control);
        assert_eq!(at(track.x + track.w / 2.0, line.mid().1), colour::ACCENT);
        assert_eq!(at(track.x + track.w, line.mid().1), colour::KNOB);
        // The chosen line is lit; another is not.
        assert_eq!(at(line.x + 4.0, line.y + 20.0), colour::LINE);
        assert_eq!(at(l.rows[1].1.x + 4.0, l.rows[1].1.y + 20.0), colour::PANEL);
        // A switch by its own setting: the film's on, the window not.
        for (page, row, colour) in [
            (Page::Game, 1, colour::ACCENT),
            (Page::Game, 2, colour::ACCENT),
            (Page::Game, 3, colour::ACCENT),
            (Page::Game, 4, colour::TRACK),
            (Page::Video, 5, colour::ACCENT),
            (Page::Video, 6, colour::ACCENT),
            (Page::Video, 7, colour::TRACK),
        ] {
            o.page = page;
            let mut buf = vec![0u32; WIN.0 * WIN.1];
            o.draw(&mut buf, WIN, &Settings::default(), &font, false);
            let (_, line, control) = Layout::new(WIN, page).rows[row];
            let middle = (control.x + control.w - 22.0) as usize;
            assert_eq!(buf[line.mid().1 as usize * WIN.0 + middle], colour);
        }
        // The version on every page, in the bottom right corner: it ends where
        // the buttons do, and the help is well clear of it.
        for (page, _) in PAGES {
            o.page = page;
            let mut buf = vec![0u32; WIN.0 * WIN.1];
            o.draw(&mut buf, WIN, &Settings::default(), &font, false);
            let l = Layout::new(WIN, page);
            let (right, foot) = (l.panel.x + l.panel.w, l.panel.y + l.panel.h);
            let inked = |x: f32| {
                let mut down = (foot - 34.0) as usize..(foot - 14.0) as usize;
                down.any(|y| buf[y * WIN.0 + x as usize] != colour::PANEL)
            };
            let left = right - 28.0 - font.width(VERSION, 12.0);
            assert!((0..4).any(|n| inked(left + n as f32)));
            assert!((1..5).any(|n| inked(right - 28.0 - n as f32)));
            assert!((0..20).all(|n| !inked(right - 26.0 + n as f32)));
            assert!((1..60).all(|n| !inked(left - n as f32)));
        }
        // The panel's own corner is rounded away.
        assert_eq!(at(l.panel.x, l.panel.y), 0x3F3F3F + 0x06080C);
    }
}
