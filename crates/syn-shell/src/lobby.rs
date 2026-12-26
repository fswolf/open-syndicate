//! The overlay where a game for several is hosted or joined, and its players
//! wait for each other. It looks as the options do and is, like them, not the
//! original's: that asked for the number of players and then waited for as
//! many (AR 0x2A800), and had only its own network to look on.
//!
//! What there is to show is told it afresh each time (`View`); it knows of no
//! connection itself. What is typed it keeps.

use crate::options::{backdrop, colour, round_box, unit, R};
use crate::text::Font;

/// Somebody in the lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    /// The colour played in.
    pub colour: u32,
    /// At the right: how the player stands.
    pub note: String,
    /// It is good.
    pub good: bool,
    pub me: bool,
}

/// What there is to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Nobody to play with yet. `busy`: an address is being tried.
    Find { busy: bool },
    Lobby {
        rows: Vec<Row>,
        /// What it is called, and which; and whether there are others to turn to here.
        what: &'static str,
        mission: String,
        turns: bool,
        host: bool,
        /// The buttons, the one first that Enter presses.
        buttons: Vec<(Act, &'static str)>,
        /// Where others are to come, each with what it is good for, for the hub's
        /// player; or, with blanks in it, something to be said there.
        addresses: Vec<(String, String)>,
    },
}

/// What is to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Host,
    Join,
    /// No longer that address.
    Cancel,
    /// Out of the overlay, with the connection kept: to the team's screen, or to choose the
    /// campaign's mission.
    Team,
    /// Out of it all.
    Leave,
    Ready,
    Begin,
    /// Another mission.
    Turn(isize),
    /// One of the addresses, to be pasted elsewhere.
    Copy(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Address,
}

/// The keys the overlay knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Next,
    Before,
    Take,
    Back,
    Rub,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    /// Words from the left; in the middle.
    Words(String, f32, u32),
    Middle(String, f32, u32),
    Field(Field),
    /// `true`: the one Enter would press.
    Button(Act, String, bool),
    Row(usize),
}

/// The longest name and address that can be typed.
const NAME: usize = 16;
const ADDRESS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Panel {
    pub open: bool,
    /// What is over everything.
    pub title: &'static str,
    pub name: String,
    pub address: String,
    /// What went wrong, or is going on: under everything.
    pub said: String,
    /// The field or button the keys are at, by its place among them.
    at: usize,
    over: Option<Act>,
    /// Which of its faces was up last.
    face: Option<Face>,
}

/// Its faces, as far as what can be pressed on them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Find,
    Host,
    Guest,
}

impl Panel {
    pub fn with(title: &'static str, name: String, address: String) -> Panel {
        Panel {
            title,
            name,
            address,
            ..Panel::default()
        }
    }

    pub fn show(&mut self) {
        (self.open, self.at, self.over, self.face) = (true, 0, None, None);
    }

    /// To be told what there is to show, whenever that may have changed: on a face just
    /// turned to, the keys are at what one wants there first.
    pub fn turned(&mut self, view: &View) {
        let face = Some(match view {
            View::Find { .. } => Face::Find,
            View::Lobby { host: true, .. } => Face::Host,
            View::Lobby { .. } => Face::Guest,
        });
        if std::mem::replace(&mut self.face, face) == face {
            return;
        }
        let (_, all) = self.lay((1, 1), view);
        let first = |w: &&What| matches!(w, What::Button(_, _, true));
        self.at = match face {
            Some(Face::Find) => 0,
            _ => Panel::stops(&all).iter().position(first).unwrap_or(0),
        };
    }
    /// Everything and where it is, from the top down.
    fn lay(&self, win: (usize, usize), view: &View) -> (R, Vec<(What, R)>) {
        let u = unit(win);
        let (width, pad) = (560.0 * u, 28.0 * u);
        let inner = width - 2.0 * pad;
        let x0 = ((win.0 as f32 - width) / 2.0).round();
        let left = x0 + pad;
        let mut all: Vec<(What, R)> = Vec::new();
        let mut y = pad;
        let line = |y: f32, h: f32| R {
            x: left,
            y,
            w: inner,
            h: h * u,
        };
        let words = |t: &str, px: f32, c: u32| What::Words(t.to_string(), px, c);
        let button = |act, t: &str, first| What::Button(act, t.to_string(), first);
        all.push((words(self.title, 24.0, colour::TEXT), line(y, 26.0)));
        y += 44.0 * u;
        let buttons = |y: f32, row: Vec<What>, all: &mut Vec<(What, R)>| {
            let gap = 10.0 * u;
            let n = row.len() as f32;
            let w = (inner - gap * (n - 1.0)) / n;
            for (k, b) in row.into_iter().enumerate() {
                all.push((
                    b,
                    R {
                        x: left + k as f32 * (w + gap),
                        y,
                        w,
                        h: 36.0 * u,
                    },
                ));
            }
        };
        match view {
            View::Find { busy } => {
                let field = |name: &str, f, y: f32, all: &mut Vec<(What, R)>| {
                    all.push((words(name, 14.0, colour::DIM), line(y, 36.0)));
                    all.push((
                        What::Field(f),
                        R {
                            x: left + inner * 0.3,
                            w: inner * 0.7,
                            ..line(y, 36.0)
                        },
                    ));
                };
                field("Your name", Field::Name, y, &mut all);
                y += 56.0 * u;
                all.push((
                    words(
                        "Host, and give the others the address you are shown:",
                        14.0,
                        colour::DIM,
                    ),
                    line(y, 20.0),
                ));
                y += 26.0 * u;
                buttons(y, vec![button(Act::Host, "Host a game", false)], &mut all);
                y += 56.0 * u;
                field("Or an address", Field::Address, y, &mut all);
                y += 46.0 * u;
                let join = match busy {
                    true => button(Act::Cancel, "Stop trying", true),
                    false => button(Act::Join, "Join", true),
                };
                buttons(y, vec![join, button(Act::Leave, "Back", false)], &mut all);
                y += 48.0 * u;
            }
            View::Lobby {
                rows,
                what,
                mission,
                turns,
                buttons: row,
                addresses,
                ..
            } => {
                for n in 0..rows.len() {
                    all.push((What::Row(n), line(y, 28.0)));
                    y += 30.0 * u;
                }
                y += 14.0 * u;
                all.push((words(what, 14.0, colour::DIM), line(y, 30.0)));
                let control = R {
                    x: left + inner * 0.3,
                    w: inner * 0.7,
                    ..line(y, 30.0)
                };
                all.push((What::Middle(mission.clone(), 15.0, colour::TEXT), control));
                if *turns {
                    let side = 34.0 * u;
                    let at = |x| R {
                        x,
                        w: side,
                        ..control
                    };
                    all.push((button(Act::Turn(-1), "\u{2039}", false), at(control.x)));
                    let last = control.x + control.w - side;
                    all.push((button(Act::Turn(1), "\u{203A}", false), at(last)));
                }
                y += 44.0 * u;
                for (n, (address, what)) in addresses.iter().enumerate() {
                    let place = line(y, 26.0);
                    all.push((words(what, 13.0, colour::DIM), place));
                    all.push((
                        What::Words(address.clone(), 14.0, colour::TEXT),
                        R {
                            x: left + inner * 0.3,
                            ..place
                        },
                    ));
                    if !address.contains(' ') {
                        all.push((
                            button(Act::Copy(n), "Copy", false),
                            R {
                                x: left + inner - 64.0 * u,
                                w: 64.0 * u,
                                ..place
                            },
                        ));
                    }
                    y += 32.0 * u;
                }
                y += 10.0 * u;
                let row = row.iter().enumerate();
                let row = row.map(|(n, (act, t))| button(*act, t, n == 0));
                buttons(y, row.collect(), &mut all);
                y += 48.0 * u;
            }
        }
        let stays =
            matches!(view, View::Lobby { buttons, .. } if buttons.iter().all(|b| b.0 != Act::Team));
        let said = match self.said.is_empty() {
            true if stays => "Tab next  \u{00B7}  Enter take".to_string(),
            true => "Esc back  \u{00B7}  Tab next  \u{00B7}  Enter take".to_string(),
            false => self.said.clone(),
        };
        let c = match self.said.is_empty() {
            true => colour::DIM,
            false => WARN,
        };
        all.push((What::Words(said, 13.0, c), line(y, 20.0)));
        y += 20.0 * u + pad * 0.7;
        let top = ((win.1 as f32 - y) / 2.0).round().max(0.0);
        for (_, r) in &mut all {
            r.y += top;
        }
        let panel = R {
            x: x0,
            y: top,
            w: width,
            h: y,
        };
        (panel, all)
    }

    /// The fields and the buttons, in the order the keys go through them.
    fn stops(all: &[(What, R)]) -> Vec<&What> {
        let stop = |w: &&What| matches!(w, What::Field(_) | What::Button(..));
        all.iter().map(|a| &a.0).filter(stop).collect()
    }

    fn text(&mut self, f: Field) -> (&mut String, usize) {
        match f {
            Field::Name => (&mut self.name, NAME),
            Field::Address => (&mut self.address, ADDRESS),
        }
    }

    /// The field the keys are at.
    fn field(&self, view: &View) -> Option<Field> {
        let (_, all) = self.lay((1, 1), view);
        match Panel::stops(&all).get(self.at) {
            Some(What::Field(f)) => Some(*f),
            _ => None,
        }
    }

    /// Letters typed, or pasted. (Into the address if no field has the keys, for a
    /// paste.)
    pub fn typed(&mut self, letters: &str, pasted: bool, view: &View) {
        let find = matches!(view, View::Find { .. });
        let field = self
            .field(view)
            .or((pasted && find).then_some(Field::Address));
        let Some(f) = field else { return };
        let (text, most) = self.text(f);
        for c in letters.trim_matches(['\r', '\n']).chars() {
            let fits = match f {
                Field::Name => !c.is_control(),
                Field::Address => c.is_ascii_graphic(),
            };
            if fits && text.chars().count() < most {
                text.push(c);
            }
        }
    }

    pub fn key(&mut self, key: Key, view: &View) -> Option<Act> {
        let (_, all) = self.lay((1, 1), view);
        let stops = Panel::stops(&all);
        let n = stops.len().max(1);
        self.at = self.at.min(n - 1);
        let here = stops.get(self.at);
        let first = || {
            stops.iter().find_map(|s| match s {
                What::Button(act, _, true) => Some(*act),
                _ => None,
            })
        };
        match key {
            Key::Next => self.at = (self.at + 1) % n,
            Key::Before => self.at = (self.at + n - 1) % n,
            Key::Left | Key::Right => {
                if let View::Lobby { turns: true, .. } = view {
                    return Some(Act::Turn(if key == Key::Left { -1 } else { 1 }));
                }
            }
            Key::Take => {
                return match here {
                    Some(What::Button(act, ..)) => Some(*act),
                    // With an address typed it is joined.
                    _ if self.address.is_empty() => None,
                    _ => first(),
                };
            }
            Key::Back => {
                return match view {
                    View::Find { busy: true } => Some(Act::Cancel),
                    View::Find { busy: false } => Some(Act::Leave),
                    // (Who has nowhere to go but away has to say so.)
                    View::Lobby { buttons, .. } => {
                        buttons.iter().map(|b| b.0).find(|a| *a == Act::Team)
                    }
                };
            }
            Key::Rub => {
                if let Some(f) = self.field(view) {
                    self.text(f).0.pop();
                }
            }
        }
        None
    }

    pub fn press(&mut self, at: (f32, f32), win: (usize, usize), view: &View) -> Option<Act> {
        let (_, all) = self.lay(win, view);
        let stop = |w: &What| matches!(w, What::Field(_) | What::Button(..));
        let mut stops = all.iter().filter(|a| stop(&a.0)).enumerate();
        let (n, (what, _)) = stops.find(|(_, a)| a.1.has(at))?;
        self.at = n;
        match what {
            What::Button(act, ..) => Some(*act),
            _ => None,
        }
    }

    pub fn moved(&mut self, at: (f32, f32), win: (usize, usize), view: &View) {
        let (_, all) = self.lay(win, view);
        self.over = all.iter().find_map(|(what, r)| match what {
            What::Button(act, ..) if r.has(at) => Some(*act),
            _ => None,
        });
    }

    pub fn draw(&self, buf: &mut [u32], win: (usize, usize), view: &View, font: &Font) {
        let w = win.0;
        if w == 0 || buf.len() < w {
            return;
        }
        let u = unit(win);
        let (panel, all) = self.lay(win, view);
        backdrop(buf, w, panel, u);
        let words = |buf: &mut [u32], x: f32, mid: f32, px: f32, c: u32, t: &str| {
            font.write(buf, w, (x, mid + px * u * 0.36), px * u, c, t)
        };
        let mut stop = 0;
        for (what, r) in &all {
            let mid = r.mid().1;
            let here = stop == self.at;
            stop += matches!(what, What::Field(_) | What::Button(..)) as usize;
            let around = |buf: &mut [u32], c: u32| {
                round_box(buf, w, r.wider(1.5 * u), 9.0 * u, c);
            };
            match what {
                What::Words(t, px, c) => {
                    let t = fitted(font, t, px * u, panel.x + panel.w - 20.0 * u - r.x);
                    words(buf, r.x, mid, *px, *c, &t)
                }
                What::Middle(t, px, c) => words(
                    buf,
                    r.mid().0 - font.width(t, px * u) / 2.0,
                    mid,
                    *px,
                    *c,
                    t,
                ),
                What::Field(f) => {
                    if here {
                        around(buf, colour::ACCENT);
                    }
                    round_box(buf, w, *r, 8.0 * u, colour::LINE);
                    let text = match f {
                        Field::Name => &self.name,
                        Field::Address => &self.address,
                    };
                    let (px, room) = (15.0, r.w - 24.0 * u);
                    // The end of it, where it is typed.
                    let mut shown = text.as_str();
                    while font.width(shown, px * u) > room {
                        let mut c = shown.chars();
                        c.next();
                        shown = c.as_str();
                    }
                    words(buf, r.x + 12.0 * u, mid, px, colour::TEXT, shown);
                    if here {
                        let caret = R {
                            x: r.x + 13.0 * u + font.width(shown, px * u),
                            y: mid - 9.0 * u,
                            w: 1.5 * u,
                            h: 18.0 * u,
                        };
                        round_box(buf, w, caret, 0.0, colour::ACCENT);
                    }
                }
                What::Button(act, t, first) => {
                    if here {
                        around(buf, colour::ACCENT);
                    }
                    let lit = self.over == Some(*act);
                    let c = match (first, lit) {
                        (true, false) => 0x23618C,
                        (true, true) => 0x2C78AC,
                        (false, true) => colour::TRACK,
                        (false, false) => colour::EDGE,
                    };
                    round_box(buf, w, *r, 8.0 * u, c);
                    let x = r.mid().0 - font.width(t, 14.0 * u) / 2.0;
                    words(buf, x, mid, 14.0, colour::TEXT, t);
                }
                What::Row(n) => {
                    let View::Lobby { rows, .. } = view else {
                        continue;
                    };
                    let row = &rows[*n];
                    if row.me {
                        round_box(buf, w, *r, 7.0 * u, colour::LINE);
                    }
                    let dot = R {
                        x: r.x + 8.0 * u,
                        y: mid - 6.0 * u,
                        w: 12.0 * u,
                        h: 12.0 * u,
                    };
                    round_box(buf, w, dot, 6.0 * u, row.colour);
                    words(buf, r.x + 30.0 * u, mid, 15.0, colour::TEXT, &row.name);
                    let c = if row.good { GOOD } else { colour::DIM };
                    let x = r.x + r.w - 10.0 * u - font.width(&row.note, 13.0 * u);
                    words(buf, x, mid, 13.0, c, &row.note);
                }
            }
        }
    }
}

const GOOD: u32 = 0x7BD88F;
const WARN: u32 = 0xFFC46B;

/// Words cut to a width, with dots for the rest.
fn fitted(font: &Font, t: &str, px: f32, room: f32) -> String {
    if font.width(t, px) <= room {
        return t.to_string();
    }
    let mut s = t.to_string();
    while !s.is_empty() && font.width(&s, px) + font.width("\u{2026}", px) > room {
        s.pop();
    }
    s + "\u{2026}"
}

/// A line over the game's picture, near its top: somebody has left, the
/// connection is gone.
pub fn banner(buf: &mut [u32], win: (usize, usize), font: &Font, words: &str) {
    let (w, u) = (win.0, unit(win));
    if w == 0 || buf.len() < w {
        return;
    }
    let px = 15.0 * u;
    let wide = font.width(words, px);
    let r = R {
        x: (w as f32 - wide) / 2.0 - 16.0 * u,
        y: 14.0 * u,
        w: wide + 32.0 * u,
        h: 34.0 * u,
    };
    round_box(buf, w, r, 9.0 * u, colour::PANEL);
    let at = (r.x + 16.0 * u, r.mid().1 + px * 0.36);
    font.write(buf, w, at, px, colour::TEXT, words);
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: (usize, usize) = (960, 600);
    const FIND: View = View::Find { busy: false };

    fn lobby(host: bool) -> View {
        let row = |name: &str| Row {
            name: name.into(),
            colour: 0xFF0000,
            note: "ready".into(),
            good: true,
            me: host,
        };
        View::Lobby {
            rows: vec![row("Ann"), row("Bob")],
            what: "Map",
            mission: "Level 1".into(),
            turns: host,
            host,
            buttons: vec![
                match host {
                    true => (Act::Begin, "Begin"),
                    false => (Act::Ready, "Ready"),
                },
                (Act::Team, "Your team"),
                (Act::Leave, "Leave"),
            ],
            addresses: match host {
                true => vec![("192.168.1.2".into(), "On your network".into())],
                false => Vec::new(),
            },
        }
    }

    /// The middle of the button for an act.
    fn at(p: &Panel, view: &View, act: Act) -> (f32, f32) {
        let (_, all) = p.lay(WIN, view);
        let is = |a: &&(What, R)| matches!(&a.0, What::Button(b, ..) if *b == act);
        all.iter().find(is).expect("it is there").1.mid()
    }

    #[test]
    fn a_name_and_an_address_are_typed() {
        let mut p = Panel::default();
        p.show();
        p.typed("Ann", false, &FIND);
        assert_eq!(p.key(Key::Take, &FIND), None);
        p.key(Key::Rub, &FIND);
        // Name, Host, the address.
        p.key(Key::Next, &FIND);
        p.typed("x", false, &FIND);
        p.key(Key::Next, &FIND);
        p.typed("10.0.0.7 \n", false, &FIND);
        assert_eq!((&p.name[..], &p.address[..]), ("An", "10.0.0.7"));
        assert_eq!(p.key(Key::Take, &FIND), Some(Act::Join));
        p.typed(&"9".repeat(99), false, &FIND);
        assert_eq!(p.address.len(), ADDRESS);
        // A paste finds the address by itself.
        let mut p = Panel::default();
        p.show();
        p.key(Key::Next, &FIND);
        p.typed("house.example\r\n", true, &FIND);
        assert_eq!(p.address, "house.example");
    }

    #[test]
    fn the_buttons_do_what_they_say() {
        let mut p = Panel::default();
        p.show();
        for (view, act) in [
            (FIND, Act::Host),
            (FIND, Act::Join),
            (FIND, Act::Leave),
            (View::Find { busy: true }, Act::Cancel),
            (lobby(true), Act::Begin),
            (lobby(true), Act::Turn(1)),
            (lobby(true), Act::Copy(0)),
            (lobby(false), Act::Ready),
            (lobby(false), Act::Team),
        ] {
            assert_eq!(p.press(at(&p, &view, act), WIN, &view), Some(act));
        }
        assert_eq!(p.press((1.0, 1.0), WIN, &FIND), None);
        // Who does not host chooses no map.
        assert_eq!(p.key(Key::Right, &lobby(false)), None);
        assert_eq!(p.key(Key::Right, &lobby(true)), Some(Act::Turn(1)));
        assert_eq!(p.key(Key::Back, &lobby(true)), Some(Act::Team));
        assert_eq!(p.key(Key::Back, &FIND), Some(Act::Leave));
        // A guest at another's campaign has no team to go to: Escape is no slip out of it.
        let mut guest = lobby(false);
        if let View::Lobby { buttons, .. } = &mut guest {
            buttons.remove(1);
        }
        assert_eq!(p.key(Key::Back, &guest), None);
        assert_eq!(
            p.press(at(&p, &guest, Act::Leave), WIN, &guest),
            Some(Act::Leave)
        );
    }

    #[test]
    fn a_new_face_has_the_keys_at_its_first_button() {
        let mut p = Panel::default();
        p.show();
        p.turned(&FIND);
        p.key(Key::Next, &FIND);
        assert_eq!(p.key(Key::Take, &FIND), Some(Act::Host));
        p.turned(&lobby(true));
        assert_eq!(p.key(Key::Take, &lobby(true)), Some(Act::Begin));
        p.key(Key::Next, &lobby(true));
        // Somebody more is the same face.
        p.turned(&lobby(true));
        assert_eq!(p.key(Key::Take, &lobby(true)), Some(Act::Team));
        p.turned(&lobby(false));
        assert_eq!(p.key(Key::Take, &lobby(false)), Some(Act::Ready));
    }

    #[test]
    fn it_is_drawn_whatever_the_window() {
        let font = Font::new();
        let mut p = Panel::default();
        p.show();
        p.said = "There is no answer from a very long address indeed. ".repeat(4);
        let mut full = lobby(true);
        if let View::Lobby { rows, .. } = &mut full {
            rows.extend(vec![rows[0].clone(); 6]);
        }
        for win in [(960, 600), (1, 1), (300, 200), (2560, 1440)] {
            for view in [&FIND, &full] {
                let mut buf = vec![0x808080; win.0 * win.1];
                p.draw(&mut buf, win, view, &font);
                banner(&mut buf, win, &font, "Bob has left.");
            }
        }
        // All eight fit into the smallest window it is meant for.
        let (panel, _) = p.lay((960, 600), &full);
        assert!(panel.h <= 600.0, "{}", panel.h);
    }
}
