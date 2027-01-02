//! The overlay for playing with others: whether to host or to join, what is
//! hosted, where to join, and the lobby where the players wait for each other.
//! It looks as the options do and is, like them, not the original's: that asked
//! for the number of players and then waited for as many (AR 0x2A800), and had
//! only its own network to look on.
//!
//! What there is to show is told it afresh each time (`View`); it knows of no
//! connection itself. What is typed and chosen it keeps, and which page is up.

use crate::options::{backdrop, colour, round_box, unit, R};
use crate::settings::{Campaign, Choice};
use crate::text::Font;
use std::rc::Rc;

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
    /// Nobody to play with yet: the panel's own pages. `busy`: an address is being tried.
    /// `both`: there are two games to choose from.
    Find { busy: bool, both: bool },
    Lobby {
        /// Whose it is, what is played, and what is to be done next.
        title: String,
        what: String,
        next: String,
        rows: Vec<Row>,
        /// "Map" or "Mission", and which; and whether there are others to turn to here.
        label: &'static str,
        mission: String,
        turns: bool,
        host: bool,
        /// The buttons, the one first that Enter presses.
        buttons: Vec<(Act, &'static str)>,
        /// Where others are to come, each with what it is good for, for the hub's
        /// player; or, with blanks in it, something to be said there.
        addresses: Vec<(String, String)>,
        /// What is known of the mission, of a campaign's.
        brief: Option<Rc<Told>>,
    },
}

/// A mission's briefing, for who is in the lobby.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    /// Which; 0: none yet.
    pub mission: u16,
    /// As wide as the panel; an empty one between two paragraphs.
    lines: Vec<String>,
}

impl Told {
    pub fn new(mission: u16, paragraphs: &[String], font: &Font) -> Told {
        let mut lines: Vec<String> = Vec::new();
        for p in paragraphs {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(String::new());
            for word in p.split(' ') {
                let line = lines.last_mut().expect("just begun");
                let longer = [line.as_str(), word].join(if line.is_empty() { "" } else { " " });
                if line.is_empty() || font.width(&longer, TOLD) <= INNER {
                    *line = longer;
                } else {
                    lines.push(word.to_string());
                }
            }
        }
        Told { mission, lines }
    }
}

/// What the two ways of playing together are called.
pub fn mode(together: bool) -> &'static str {
    match together {
        true => "Co-op campaign",
        false => "Versus",
    }
}

/// And the two games.
pub fn game(revolt: bool) -> &'static str {
    match revolt {
        true => Campaign::Revolt.label(),
        false => Campaign::Syndicate.label(),
    }
}

/// What is to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Host what is chosen (`Panel::revolt`, `Panel::together`).
    Host,
    Join,
    /// No longer that address.
    Cancel,
    /// Out of the overlay, nobody having been found.
    Close,
    /// Out of the overlay, with the connection kept: to the team's screen, or to choose the
    /// campaign's mission.
    Team,
    Choose,
    /// Out of the lobby.
    Leave,
    Ready,
    Begin,
    /// Another mission.
    Turn(isize),
    /// One of the addresses, to be pasted elsewhere.
    Copy(usize),
}

/// The pages before there is a lobby.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    /// Host, or join?
    #[default]
    Door,
    Host,
    Join,
}

/// What a press on something does: some of it is the panel's own matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Act(Act),
    Page(Page),
    Revolt(bool),
    Together(bool),
    /// The next lines of the briefing, or the first again.
    More,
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
    Button(Press, String, bool),
    /// One of a few to choose from, with what there is to know of it; `true`: it is chosen.
    Card(Press, &'static str, &'static str, bool),
    Row(usize),
}

impl What {
    /// Whether the keys come to it.
    fn stops(&self) -> bool {
        matches!(self, What::Field(_) | What::Button(..) | What::Card(..))
    }
    fn press(&self) -> Option<Press> {
        match self {
            What::Button(p, ..) | What::Card(p, ..) => Some(*p),
            _ => None,
        }
    }
}

/// The longest name and address that can be typed.
const NAME: usize = 16;
const ADDRESS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Panel {
    pub open: bool,
    pub page: Page,
    /// What would be hosted: *American Revolt*; a campaign, not a match.
    pub revolt: bool,
    pub together: bool,
    pub name: String,
    pub address: String,
    /// What went wrong, or is going on: under everything.
    pub said: String,
    /// It is a controller that is told what to press.
    pub by_pad: bool,
    /// The field or button the keys are at, by its place among them.
    at: usize,
    over: Option<Press>,
    /// Which of its faces was up last, and what the keys came to on it.
    face: Option<Face>,
    stops: Vec<Option<Press>>,
    /// How often one has gone on in the briefing, and of which mission it is.
    leaf: usize,
    told: u16,
}

/// Its faces, as far as what can be pressed on them goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Page(Page),
    Host,
    Guest,
}

/// Things laid out from the top down.
struct Sheet {
    u: f32,
    left: f32,
    inner: f32,
    y: f32,
    all: Vec<(What, R)>,
}

/// Where what follows a name begins, as a part of the width.
const TAB: f32 = 0.3;

impl Sheet {
    fn line(&self, h: f32) -> R {
        R {
            x: self.left,
            y: self.y,
            w: self.inner,
            h: h * self.u,
        }
    }
    /// What is right of a name.
    fn control(&self, h: f32) -> R {
        R {
            x: self.left + self.inner * TAB,
            w: self.inner * (1.0 - TAB),
            ..self.line(h)
        }
    }
    fn down(&mut self, by: f32) {
        self.y += by * self.u;
    }
    fn words(&mut self, t: &str, px: f32, c: u32, h: f32) {
        let at = self.line(h);
        self.all.push((What::Words(t.to_string(), px, c), at));
    }
    fn field(&mut self, name: &str, f: Field) {
        self.words(name, 14.0, colour::DIM, 36.0);
        let at = self.control(36.0);
        self.all.push((What::Field(f), at));
    }
    /// Some side by side in a place.
    fn beside(&mut self, place: R, some: Vec<What>) {
        let gap = 10.0 * self.u;
        let n = some.len() as f32;
        let w = (place.w - gap * (n - 1.0)) / n;
        for (k, what) in some.into_iter().enumerate() {
            let x = place.x + k as f32 * (w + gap);
            self.all.push((what, R { x, w, ..place }));
        }
    }
    fn buttons(&mut self, row: &[(Press, &str)]) {
        let button = |(n, b): (usize, &(Press, &str))| What::Button(b.0, b.1.to_string(), n == 0);
        let row = row.iter().enumerate().map(button).collect();
        self.beside(self.line(36.0), row);
        self.down(48.0);
    }
    fn card(&mut self, press: Press, name: &'static str, of_it: &'static str, chosen: bool) {
        let at = self.line(CARD);
        self.all.push((What::Card(press, name, of_it, chosen), at));
        self.down(CARD + 8.0);
    }
}

const CARD: f32 = 54.0;

/// How wide what is in the panel is; and the briefing's letters, and how far its lines are apart.
const INNER: f32 = 504.0;
const TOLD: f32 = 12.5;
const LINE: f32 = 16.0;

impl Panel {
    pub fn with(name: String, address: String) -> Panel {
        Panel {
            together: true,
            name,
            address,
            ..Panel::default()
        }
    }

    pub fn show(&mut self) {
        (self.open, self.at, self.over, self.face) = (true, 0, None, None);
    }

    fn face(&self, view: &View) -> Face {
        match view {
            View::Find { .. } => Face::Page(self.page),
            View::Lobby { host: true, .. } => Face::Host,
            View::Lobby { .. } => Face::Guest,
        }
    }

    /// To be told what there is to show, whenever that may have changed: on a face just
    /// turned to, the keys are at what one wants there first. Whether it is one. On the one that
    /// was up they stay at the button they are at, whatever comes and goes before it; and if that
    /// one goes they are at the first again, not at whichever has its place now.
    pub fn turned(&mut self, view: &View) -> bool {
        if let View::Lobby { brief: Some(b), .. } = view {
            if self.told != b.mission {
                (self.told, self.leaf) = (b.mission, 0);
            }
        }
        let face = self.face(view);
        let (_, all) = self.lay((1, 1), view);
        let stops = Panel::stops(&all).iter().map(|w| w.press()).collect();
        let before = std::mem::replace(&mut self.stops, stops);
        if self.face.replace(face) != Some(face) {
            self.at = match face {
                // (Host's card; the address.)
                Face::Page(Page::Door | Page::Join) => 0,
                _ => Panel::first(&all),
            };
            return true;
        }
        if let Some(Some(press)) = before.get(self.at) {
            let there = self.stops.iter().position(|s| s.as_ref() == Some(press));
            self.at = there.unwrap_or_else(|| Panel::first(&all));
        }
        false
    }

    /// The button Enter would press, by its place among what the keys come to.
    fn first(all: &[(What, R)]) -> usize {
        let first = |w: &&What| matches!(w, What::Button(_, _, true));
        Panel::stops(all).iter().position(first).unwrap_or(0)
    }

    fn door(&self, s: &mut Sheet) {
        s.words(
            "One of you hosts the game, the others join it.",
            14.0,
            colour::DIM,
            20.0,
        );
        s.down(32.0);
        s.card(
            Press::Page(Page::Host),
            "Host a game",
            "You choose what is played, and your friends connect to you.",
            false,
        );
        s.card(
            Press::Page(Page::Join),
            "Join a game",
            "A friend is hosting and has sent you an address.",
            false,
        );
        s.down(8.0);
        s.field("Your name", Field::Name);
        s.down(52.0);
        // (Nothing here is more to be pressed than the cards.)
        let back = What::Button(Press::Act(Act::Close), "Back".into(), false);
        s.beside(s.line(36.0), vec![back]);
        s.down(48.0);
    }

    fn hosting(&self, s: &mut Sheet, both: bool) {
        s.words("Game", 14.0, colour::DIM, 36.0);
        let place = s.control(36.0);
        if both {
            let one = |revolt: bool| {
                let chosen = self.revolt == revolt;
                What::Card(Press::Revolt(revolt), game(revolt), "", chosen)
            };
            s.beside(place, vec![one(false), one(true)]);
        } else {
            let name = game(self.revolt).to_string();
            s.all.push((What::Words(name, 15.0, colour::TEXT), place));
        }
        s.down(50.0);
        for (together, of_it) in [
            (
                true,
                "2 to 4 players share one team and play your campaign's missions together.",
            ),
            (
                false,
                "2 to 8 players, each with a team of their own, fight each other.",
            ),
        ] {
            let chosen = self.together == together;
            s.card(Press::Together(together), mode(together), of_it, chosen);
        }
        s.down(10.0);
        s.buttons(&[
            (Press::Act(Act::Host), "Host"),
            (Press::Page(Page::Door), "Back"),
        ]);
    }

    fn joining(&self, s: &mut Sheet, busy: bool) {
        s.words(
            "Type or paste the address the host has sent you.",
            14.0,
            colour::DIM,
            20.0,
        );
        s.down(32.0);
        s.field("Address", Field::Address);
        s.down(48.0);
        s.words(
            "The host has chosen the game and the mode: you get the same.",
            13.0,
            colour::DIM,
            20.0,
        );
        s.down(34.0);
        s.buttons(&[
            match busy {
                true => (Press::Act(Act::Cancel), "Stop trying"),
                false => (Press::Act(Act::Join), "Join"),
            },
            (Press::Page(Page::Door), "Back"),
        ]);
    }

    /// Everything and where it is, from the top down.
    fn lay(&self, win: (usize, usize), view: &View) -> (R, Vec<(What, R)>) {
        let u = unit(win);
        let (width, pad) = ((INNER + 56.0) * u, 28.0 * u);
        let x0 = ((win.0 as f32 - width) / 2.0).round();
        let s = &mut Sheet {
            u,
            left: x0 + pad,
            inner: width - 2.0 * pad,
            y: pad,
            all: Vec::new(),
        };
        let title = match (view, self.page) {
            (View::Lobby { title, .. }, _) => title,
            (_, Page::Door) => "Multiplayer",
            (_, Page::Host) => "Host a game",
            (_, Page::Join) => "Join a game",
        };
        s.words(title, 24.0, colour::TEXT, 26.0);
        s.down(40.0);
        match (view, self.page) {
            (View::Find { .. }, Page::Door) => self.door(s),
            (View::Find { both, .. }, Page::Host) => self.hosting(s, *both),
            (View::Find { busy, .. }, Page::Join) => self.joining(s, *busy),
            (View::Lobby { .. }, _) => lay_lobby(s, view, self.leaf, win.1 as f32 / u),
        }
        let lobby = matches!(view, View::Lobby { .. });
        let (said, c) = match self.said.is_empty() {
            true if self.by_pad => (
                match lobby {
                    true => "D-pad next  \u{00B7}  A take",
                    false => "B back  \u{00B7}  D-pad next  \u{00B7}  A take",
                },
                colour::DIM,
            ),
            true if lobby => ("Tab next  \u{00B7}  Enter take", colour::DIM),
            true => (
                "Esc back  \u{00B7}  Tab next  \u{00B7}  Enter take",
                colour::DIM,
            ),
            false => (self.said.as_str(), WARN),
        };
        s.words(said, 13.0, c, 20.0);
        s.down(20.0);
        let y = s.y + pad * 0.7;
        let top = ((win.1 as f32 - y) / 2.0).round().max(0.0);
        let mut all = std::mem::take(&mut s.all);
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
        all.iter().map(|a| &a.0).filter(|w| w.stops()).collect()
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

    /// Letters typed, or pasted. (Into the address wherever the keys are on its page, for a
    /// paste.)
    pub fn typed(&mut self, letters: &str, pasted: bool, view: &View) {
        let joining = matches!(view, View::Find { .. }) && self.page == Page::Join;
        let field = self
            .field(view)
            .or((pasted && joining).then_some(Field::Address));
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

    /// What the panel does itself is done; the rest is given on.
    fn pressed(&mut self, press: Press) -> Option<Act> {
        match press {
            Press::Act(act) => return Some(act),
            Press::Page(page) => {
                // (Whoever turns away from an address being tried is done with it.)
                let away = self.page == Page::Join;
                (self.page, self.over) = (page, None);
                self.said.clear();
                return away.then_some(Act::Cancel);
            }
            Press::Revolt(revolt) => self.revolt = revolt,
            Press::Together(together) => self.together = together,
            Press::More => self.leaf += 1,
        }
        None
    }

    pub fn key(&mut self, key: Key, view: &View) -> Option<Act> {
        let (_, all) = self.lay((1, 1), view);
        let stops = Panel::stops(&all);
        let n = stops.len().max(1);
        if self.at >= n {
            self.at = Panel::first(&all);
        }
        let turns = matches!(view, View::Lobby { turns: true, .. });
        match key {
            Key::Left if turns => return Some(Act::Turn(-1)),
            Key::Right if turns => return Some(Act::Turn(1)),
            Key::Next | Key::Right => self.at = (self.at + 1) % n,
            Key::Before | Key::Left => self.at = (self.at + n - 1) % n,
            Key::Take => {
                let here = stops.get(self.at).and_then(|w| w.press());
                let first = stops.iter().find_map(|w| match w {
                    What::Button(press, _, true) => Some(*press),
                    _ => None,
                });
                // (In a field Enter is the page's first button.)
                return self.pressed(here.or(first)?);
            }
            Key::Back => {
                return match (view, self.page) {
                    (View::Find { busy: true, .. }, _) => Some(Act::Cancel),
                    (View::Find { .. }, Page::Door) => Some(Act::Close),
                    (View::Find { .. }, _) => self.pressed(Press::Page(Page::Door)),
                    // (Who wants to go from the others has to say so.)
                    (View::Lobby { .. }, _) => None,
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
        let mut stops = all.iter().filter(|a| a.0.stops()).enumerate();
        let (n, (what, _)) = stops.find(|(_, a)| a.1.has(at))?;
        self.at = n;
        self.pressed(what.press()?)
    }

    pub fn moved(&mut self, at: (f32, f32), win: (usize, usize), view: &View) {
        let (_, all) = self.lay(win, view);
        let under = all.iter().find(|(what, r)| what.stops() && r.has(at));
        self.over = under.and_then(|(what, _)| what.press());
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
            let here = what.stops() && stop == self.at;
            stop += what.stops() as usize;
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
                        (true, false) => FIRST,
                        (true, true) => 0x2C78AC,
                        (false, true) => colour::TRACK,
                        (false, false) => colour::EDGE,
                    };
                    round_box(buf, w, *r, 8.0 * u, c);
                    let x = r.mid().0 - font.width(t, 14.0 * u) / 2.0;
                    words(buf, x, mid, 14.0, colour::TEXT, t);
                }
                What::Card(press, name, of_it, chosen) => {
                    // (Of those to choose from the one that is has the colour of what Enter
                    // would press.)
                    let lit = self.over == Some(*press);
                    let edge = match (here, chosen) {
                        (true, _) => colour::ACCENT,
                        (_, true) => FIRST,
                        _ => colour::EDGE,
                    };
                    round_box(buf, w, r.wider(1.5 * u), 9.0 * u, edge);
                    let c = match (chosen, lit) {
                        (true, _) => CHOSEN,
                        (_, true) => colour::TRACK,
                        _ => colour::LINE,
                    };
                    round_box(buf, w, *r, 8.0 * u, c);
                    if of_it.is_empty() {
                        let x = r.mid().0 - font.width(name, 14.0 * u) / 2.0;
                        words(buf, x, mid, 14.0, colour::TEXT, name);
                        continue;
                    }
                    let x = r.x + 16.0 * u;
                    words(buf, x, r.y + 18.0 * u, 15.0, colour::TEXT, name);
                    let t = fitted(font, of_it, 12.5 * u, r.w - 32.0 * u);
                    words(buf, x, r.y + 37.0 * u, 12.5, colour::DIM, &t);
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
                    // (What does not fit beside the name is cut short, not written over it.)
                    let room = r.w - 52.0 * u - font.width(&row.name, 15.0 * u);
                    let note = fitted(font, &row.note, 13.0 * u, room);
                    let x = r.x + r.w - 10.0 * u - font.width(&note, 13.0 * u);
                    words(buf, x, mid, 13.0, c, &note);
                }
            }
        }
    }
}

/// What Enter would press, and what is chosen.
const FIRST: u32 = 0x23618C;
const CHOSEN: u32 = 0x1B3A52;
const GOOD: u32 = 0x7BD88F;
const WARN: u32 = 0xFFC46B;

/// The lobby's own part, under its title.
/// (`high`: the window, in the panel's own measure.)
fn lay_lobby(s: &mut Sheet, view: &View, leaf: usize, high: f32) {
    let View::Lobby {
        what,
        next,
        rows,
        label,
        mission,
        turns,
        buttons,
        addresses,
        brief,
        ..
    } = view
    else {
        return;
    };
    s.words(what, 14.0, colour::DIM, 18.0);
    s.down(28.0);
    s.words(next, 14.0, GOOD, 18.0);
    s.down(28.0);
    for n in 0..rows.len() {
        let at = s.line(26.0);
        s.all.push((What::Row(n), at));
        s.down(28.0);
    }
    s.down(10.0);
    s.words(label, 14.0, colour::DIM, 30.0);
    let control = s.control(30.0);
    let mission = What::Middle(mission.clone(), 15.0, colour::TEXT);
    s.all.push((mission, control));
    if *turns {
        let w = 34.0 * s.u;
        let last = control.x + control.w - w;
        for (by, sign, x) in [(-1, "\u{2039}", control.x), (1, "\u{203A}", last)] {
            let turn = What::Button(Press::Act(Act::Turn(by)), sign.to_string(), false);
            s.all.push((turn, R { x, w, ..control }));
        }
    }
    s.down(40.0);
    for (n, (address, what)) in addresses.iter().enumerate() {
        s.words(what, 13.0, colour::DIM, 26.0);
        let place = s.control(26.0);
        let words = What::Words(address.clone(), 14.0, colour::TEXT);
        s.all.push((words, place));
        if !address.contains(' ') {
            let w = 64.0 * s.u;
            let copy = What::Button(Press::Act(Act::Copy(n)), "Copy".into(), false);
            let x = place.x + place.w - w;
            s.all.push((copy, R { x, w, ..place }));
        }
        s.down(30.0);
    }
    let more = brief.as_ref().and_then(|b| {
        // As much as there is room for, whatever there is to read: the buttons stay where they
        // are when it comes. In a window smaller than the panel is made for it is the briefing
        // that goes, not they.
        let high = if high < 2.0 { 600.0 } else { high.min(600.0) };
        let taken = 308.0 + 28.0 * rows.len() as f32 + 30.0 * addresses.len() as f32;
        let most = (((high - taken) / LINE) as usize).min(12);
        (most > 0).then(|| lay_brief(s, b, most, leaf))?
    });
    s.down(8.0);
    let row: Vec<_> = buttons.iter().map(|&(a, t)| (Press::Act(a), t)).collect();
    s.buttons(&row);
    // (The last that the keys come to: so they stay at the button they are at.)
    s.all.extend(more);
}

/// The briefing, so many lines of it at a time; and the button for the others, if there are any.
fn lay_brief(s: &mut Sheet, told: &Told, most: usize, leaf: usize) -> Option<(What, R)> {
    s.words("Briefing", 14.0, colour::DIM, 24.0);
    let leaves = told.lines.len().div_ceil(most).max(1);
    let leaf = leaf % leaves;
    let w = 96.0 * s.u;
    let head = s.line(24.0);
    let place = R {
        x: head.x + head.w - w,
        w,
        ..head
    };
    let more = What::Button(Press::More, format!("More  {}/{leaves}", leaf + 1), false);
    s.down(28.0);
    let top = s.y;
    if told.lines.is_empty() {
        let none = match told.mission {
            0 => "It is here to read as soon as somebody picks a mission.",
            _ => "There is none for this mission.",
        };
        s.words(none, 13.0, colour::DIM, LINE);
    }
    for line in told.lines.iter().skip(leaf * most).take(most) {
        s.words(line, TOLD, colour::TEXT, LINE);
        s.down(LINE);
    }
    s.y = top + (most as f32 * LINE + 8.0) * s.u;
    (leaves > 1).then_some((more, place))
}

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
#[path = "lobby_tests.rs"]
mod tests;
