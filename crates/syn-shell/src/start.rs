//! The screen the program begins with: one box for *Syndicate*, one for *American Revolt* if that
//! is there, under them the way to play with others, and the language.
//!
//! The picture is the one the original's CD has for it, where the player's copy has that:
//! DATA/SELECT.DAT, shown by SYND.EXE (0x10ECE), which starts the MAIN.EXE of the one chosen. The
//! box that is not chosen is darkened as there (0x10F74): its dots looked up in LIGHT.DAT. So are
//! the keys (left, right, Enter; Escape is out) and the picture's coming and going. A copy
//! without those files gets plain boxes in the same places, and one with *Syndicate* alone, for
//! which there was no such screen, a box in the middle.
//!
//! The port's own are the way to the others, the languages, all five on this one screen — the original asked for one of
//! four, by its flag, when it was first started — and the mouse, which it had no use for here.

use crate::options::{colour, round_box, Key, R};
use crate::scale::Rect;
use crate::settings::{Campaign, Choice, Language, Settings};
use crate::text::{mix, Font};
use std::path::Path;
use syn_formats::{image::Palette, load, Error};

/// The picture.
pub const PAGE: (usize, usize) = (320, 200);
/// The two boxes in it, each from and to its first and last dot: what is darkened.
const BOXES: [(Campaign, Box); 2] = [
    (Campaign::Syndicate, ((85, 62), (151, 153))),
    (Campaign::Revolt, ((159, 62), (225, 153))),
];
/// The one there is without *American Revolt*.
const ALONE: [(Campaign, Box); 1] = [(Campaign::Syndicate, ((123, 62), (189, 153)))];
/// Under the panel they are on: "Multiplayer".
const OTHERS: Box = ((107, 168), (205, 180));
type Box = ((usize, usize), (usize, usize));
/// The row of LIGHT.DAT's 32, from dark to light, that darkens.
const DARK: usize = 12;
/// All of the picture's light, and what comes or goes in a turn: a picture of the monitor's.
const FULL: u8 = 64;
const FADE: u8 = 2;
/// The strip under the picture where the languages are: its first line, and the middle of it.
const STRIP: f32 = 184.0;
const LINE: f32 = 191.5;
/// Where the first language begins, and how wide each is.
const SIDE: f32 = 25.0;
const WIDE: f32 = 54.0;

/// What the player wants of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The game that is chosen.
    Play,
    /// To play with others. (The screen stays.)
    Others,
    /// Back to DOS.
    Quit,
}

/// Its picture and how it is darkened.
struct Art {
    dots: Vec<u8>,
    colours: Palette,
    /// The colour each is when it is dark.
    dark: [u8; 256],
}

impl Art {
    /// From the DATA directory of the program in front of both games.
    fn load(dir: &Path) -> Result<Art, Error> {
        let (page, light) = (load(dir, "SELECT.DAT")?, load(dir, "LIGHT.DAT")?);
        let dots = PAGE.0 * PAGE.1;
        let (Some((dots, colours)), Some(row)) = (
            page.split_at_checked(dots),
            light.get(DARK * 256..(DARK + 1) * 256),
        ) else {
            return Err(Error::Format("SELECT.DAT or LIGHT.DAT is too short".into()));
        };
        let mut dark = [0; 256];
        dark.copy_from_slice(row);
        Ok(Art {
            dots: dots.to_vec(),
            colours: Palette::from_vga6(colours)?,
            dark,
        })
    }

    /// Plain boxes on a panel.
    fn plain(boxes: &[(Campaign, Box)]) -> Art {
        let mut colours = [[0; 3]; 256];
        // The ground, the panel, the boxes from their top to their bottom, and those dark.
        (colours[1], colours[2], colours[3]) = ([3, 3, 5], [32, 8, 7], [44, 12, 12]);
        for n in 0..32u8 {
            let green = [2 + n / 8, 14 + n, 4 + n / 4];
            colours[16 + n as usize] = green;
            colours[48 + n as usize] = green.map(|v| (v as u32 * 2 / 5) as u8);
        }
        let mut dark: [u8; 256] = std::array::from_fn(|n| n as u8);
        (16..48).for_each(|n| dark[n] = n as u8 + 32);
        let mut dots = vec![0u8; PAGE.0 * PAGE.1];
        let mut fill = |((x0, y0), (x1, y1)): Box, of: &dyn Fn(usize) -> u8| {
            for y in y0..=y1 {
                dots[y * PAGE.0 + x0..=y * PAGE.0 + x1].fill(of(y - y0));
            }
        };
        fill(((0, 34), (319, 183)), &|_| 1);
        fill(((52, 53), (261, 166)), &|_| 3);
        fill(((54, 55), (259, 164)), &|_| 2);
        for &(_, at) in boxes {
            fill(at, &|y| 16 + (y * 32 / 92) as u8);
        }
        Art {
            dots,
            colours: Palette(colours),
            dark,
        }
    }
}

/// What the keys go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Games,
    Others,
    Languages,
}

pub struct Start {
    art: Art,
    /// The picture is the original's, with the games' names in it.
    named: bool,
    /// The games there are to choose from.
    boxes: &'static [(Campaign, Box)],
    row: Row,
    light: u8,
    /// It has been left: the picture goes, and then that is what is wanted.
    end: Option<End>,
    /// Where in the window the mouse was last seen: the window may have come up under it.
    mouse: Option<(f32, f32)>,
    /// The language it is over.
    over: Option<Language>,
}

/// A place in the window as one in the picture.
fn within(at: (f32, f32), rect: Rect) -> (f32, f32) {
    let on =
        |m: f32, o: usize, shown: usize, n: usize| (m - o as f32) * n as f32 / shown.max(1) as f32;
    (
        on(at.0, rect.x, rect.w, PAGE.0),
        on(at.1, rect.y, rect.h, PAGE.1),
    )
}

fn has(((x0, y0), (x1, y1)): Box, (x, y): (f32, f32)) -> bool {
    (x0 as f32..x1 as f32 + 1.0).contains(&x) && (y0 as f32..y1 as f32 + 1.0).contains(&y)
}

fn language_at((x, y): (f32, f32)) -> Option<Language> {
    if !(STRIP..PAGE.1 as f32).contains(&y) || x < SIDE {
        return None;
    }
    let n = ((x - SIDE) / WIDE) as usize;
    Language::ALL.get(n).map(|l| l.0)
}

impl Start {
    /// `front`: the DATA directory of the original's own such screen, if there is one.
    /// `both`: *American Revolt* is there, too.
    pub fn new(front: Option<&Path>, both: bool) -> Start {
        let boxes: &[_] = if both { &BOXES } else { &ALONE };
        // (It shows both.)
        let art = front.filter(|_| both).and_then(|dir| {
            let art = Art::load(dir);
            art.map_err(|e| eprintln!("no picture to choose a game by: {}: {e}", dir.display()))
                .ok()
        });
        Start {
            named: art.is_some(),
            art: art.unwrap_or_else(|| Art::plain(boxes)),
            boxes,
            row: Row::Games,
            light: 0,
            end: None,
            mouse: None,
            over: None,
        }
    }

    /// The game that is chosen, of those there are.
    pub fn game(&self, s: &Settings) -> Campaign {
        match self.boxes {
            [one] => one.0,
            _ => s.campaign,
        }
    }

    fn game_at(&self, at: (f32, f32)) -> Option<Campaign> {
        self.boxes.iter().find(|b| has(b.1, at)).map(|b| b.0)
    }

    /// A turn, 70 to the second: whether there is something new to see, and what is wanted —
    /// but for the others once the picture is gone.
    pub fn turn(&mut self) -> (bool, Option<End>) {
        if self.end == Some(End::Others) {
            return (true, self.end.take());
        }
        let before = self.light;
        self.light = match self.end {
            None => (before + FADE).min(FULL),
            Some(_) => before.saturating_sub(FADE),
        };
        let gone = self.end.filter(|_| self.light == 0);
        (self.light != before, gone)
    }

    /// Of a colour, 6 bits a part, as much as there is light (0x11461).
    fn lit(&self, colour: [u8; 3]) -> [u8; 3] {
        colour.map(|v| (v as u32 * self.light as u32 / FULL as u32) as u8)
    }

    /// The picture, as colours for the window.
    pub fn picture(&self, s: &Settings) -> Vec<u32> {
        let seen = Palette(self.art.colours.0.map(|c| self.lit(c)));
        let seen: Vec<u32> = (0..=255u8)
            .map(|n| seen.rgb8(n).iter().fold(0, |all, &v| all << 8 | v as u32))
            .collect();
        let mut out: Vec<u32> = self.art.dots.iter().map(|&d| seen[d as usize]).collect();
        // (With the others chosen neither game is.)
        let on = (self.row != Row::Others).then(|| self.game(s));
        for (_, ((x0, y0), (x1, y1))) in self.boxes.iter().filter(|b| Some(b.0) != on) {
            for y in *y0..=*y1 {
                for at in y * PAGE.0 + x0..=y * PAGE.0 + x1 {
                    out[at] = seen[self.art.dark[self.art.dots[at] as usize] as usize];
                }
            }
        }
        out
    }

    /// A key went down. Whether the picture is another for it.
    pub fn key(&mut self, key: Key, s: &mut Settings) -> bool {
        if self.end.is_some() {
            return false;
        }
        match (key, self.row) {
            (Key::Take, Row::Others) => self.end = Some(End::Others),
            (Key::Take, _) => self.end = Some(End::Play),
            (Key::Back, _) => self.end = Some(End::Quit),
            (Key::Left | Key::Right, Row::Others) => {}
            (Key::Left | Key::Right, Row::Games) if self.boxes.len() == 1 => {}
            (Key::Left, Row::Games) => s.campaign = Campaign::Syndicate,
            (Key::Right, Row::Games) => s.campaign = Campaign::Revolt,
            (Key::Left, Row::Languages) => s.language = s.language.step(-1),
            (Key::Right, Row::Languages) => s.language = s.language.step(1),
            (Key::Up, Row::Games | Row::Others)
            | (Key::Turn, Row::Languages)
            | (Key::TurnBack, Row::Others) => {
                self.row = Row::Games;
            }
            (Key::Down | Key::Turn, Row::Games) | (Key::Up | Key::TurnBack, Row::Languages) => {
                self.row = Row::Others;
            }
            (Key::Down, _) | (Key::Turn, Row::Others) | (Key::TurnBack, Row::Games) => {
                self.row = Row::Languages
            }
        }
        true
    }

    /// The mouse is at a place of the window, where the picture is in `rect`. The game it is
    /// moved to is chosen, but not the one it lies on from the first; a language only lights up.
    pub fn moved(&mut self, at: (f32, f32), rect: Rect, s: &mut Settings) -> bool {
        let rests = self.mouse.replace(at).is_none_or(|was| was == at);
        if self.end.is_some() || rests {
            return false;
        }
        let at = within(at, rect);
        let (was, over) = ((s.campaign, self.row), language_at(at));
        if let Some(game) = self.game_at(at) {
            (s.campaign, self.row) = (game, Row::Games);
        } else if has(OTHERS, at) {
            self.row = Row::Others;
        }
        std::mem::replace(&mut self.over, over) != over || (s.campaign, self.row) != was
    }

    /// The left button went down: on a game it is played, on a language that is spoken; or the
    /// others are gone to.
    pub fn press(&mut self, at: (f32, f32), rect: Rect, s: &mut Settings) -> bool {
        if self.end.is_some() {
            return false;
        }
        let at = within(at, rect);
        if let Some(game) = self.game_at(at) {
            (s.campaign, self.row, self.end) = (game, Row::Games, Some(End::Play));
        } else if has(OTHERS, at) {
            (self.row, self.end) = (Row::Others, Some(End::Others));
        } else if let Some(language) = language_at(at) {
            s.language = language;
        } else {
            return false;
        }
        true
    }

    /// What is laid over the picture in the window's own detail: the way to the others, the
    /// languages, and the games' names if the picture is without.
    pub fn draw(&self, buf: &mut [u32], win: usize, rect: Rect, s: &Settings, font: &Font) {
        if win == 0 {
            return;
        }
        let (across, down) = (rect.w as f32 / 320.0, rect.h as f32 / 200.0);
        // (Letters keep their shape, however the picture is stretched.)
        let unit = across.min(down);
        let light = |c: u32| mix(0, c, self.light as u32 * 255 / FULL as u32);
        let middle = |buf: &mut [u32], (x, y): (f32, f32), size: f32, c: u32, words: &str| {
            let px = size * unit;
            let at = (
                rect.x as f32 + x * across - font.width(words, px) / 2.0,
                rect.y as f32 + y * down + px * 0.36,
            );
            font.write(buf, win, at, px, light(c), words);
            (at.0, at.1, font.width(words, px))
        };
        let ((x0, y0), (x1, y1)) = OTHERS;
        let place = R {
            x: rect.x as f32 + x0 as f32 * across,
            y: rect.y as f32 + y0 as f32 * down,
            w: (x1 + 1 - x0) as f32 * across,
            h: (y1 + 1 - y0) as f32 * down,
        };
        // (In the panel's red.)
        let (edge, ground, c) = match self.row == Row::Others {
            true => (0xFF7A6E, 0xB8302A, colour::TEXT),
            false => (0x86241C, 0x3A100D, colour::DIM),
        };
        round_box(buf, win, place, 2.0 * unit, light(edge));
        let within = place.wider(-0.7 * unit);
        round_box(buf, win, within, 1.5 * unit, light(ground));
        let at = ((x0 + x1 + 1) as f32 / 2.0, (y0 + y1 + 1) as f32 / 2.0);
        middle(buf, at, 8.0, c, "Multiplayer");
        if !self.named {
            for &(game, ((x0, y0), (x1, _))) in self.boxes {
                let c = match game == self.game(s) && self.row != Row::Others {
                    true => colour::TEXT,
                    false => colour::DIM,
                };
                let x = (x0 + x1 + 1) as f32 / 2.0;
                for (n, word) in game.label().split(' ').enumerate() {
                    let y = y0 as f32 + 40.0 + 12.0 * n as f32;
                    middle(buf, (x, y), 10.0, c, word);
                }
            }
        }
        for (n, &(language, _, name)) in Language::ALL.iter().enumerate() {
            let spoken = language == s.language;
            let c = match (spoken, self.over == Some(language)) {
                (true, _) => colour::TEXT,
                (_, true) => colour::ACCENT,
                _ => colour::DIM,
            };
            let x = SIDE + WIDE * (n as f32 + 0.5);
            let (left, base, wide) = middle(buf, (x, LINE), 7.5, c, name);
            if !spoken {
                continue;
            }
            // The one that is spoken is underlined, in the lighter colour while the keys are its.
            let c = match self.row {
                Row::Languages => colour::ACCENT,
                Row::Games | Row::Others => colour::DIM,
            };
            let from = (base + 2.0 * unit) as usize;
            for y in from..from + (0.8 * unit).max(1.0) as usize {
                let (x0, x1) = (left.max(0.0) as usize, (left + wide) as usize);
                let (x0, x1) = (x0.min(win), x1.min(win));
                if let Some(line) = buf.get_mut(y * win + x0..y * win + x1) {
                    line.fill(light(c));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
