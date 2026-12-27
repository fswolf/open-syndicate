//! Load and save (MAIN.EXE 0x26EF0, screen 3): ten places for a saved
//! game, each called by a name that is typed there.
//!
//! A click on a place picks it and lets its name be typed over, SAVE writes
//! the game there and LOAD takes the one that is there (`record`); both go
//! back to the main menu, as MENU does. It costs: with more than 30,000 in
//! money a tenth of it is gone when a game is saved (0x38420) — from the
//! game that goes on as well as from the saved one.
//!
//! The loop has no calendar in it: no time goes by here.

use std::path::{Path, PathBuf};

use crate::campaign::Campaign;
use crate::input::Input;
use crate::page::{key_down, under, Places};
use crate::pen::{Pen, LETTERS, MENU, UNLIT};
use crate::record;
use crate::typing::Line;
use crate::Screen;
use syn_engine::language::{Phrase, Tongue};
use syn_engine::phrase;

pub(crate) const TITLE: Phrase = phrase![
    "LOAD-SAVE GAME",
    "CH/SAUV. PARTIE",
    "SALVA-CARICA GIOCO",
    "LADE/SICHERE SPIEL",
    "CARGA/SALVA JUEGO"
];
const LOAD_WORD: Phrase = phrase!["LOAD", "CHARG.", "CARICA", "LADEN", "CARGA"];
const SAVE_WORD: Phrase = phrase!["SAVE", "SAUVER", "SALVA", "SICHERN", "SALVA"];
const EMPTY: Phrase = phrase!["EMPTY", "VIDE", "VUOTO", "LEER", "VACIO"];

const LOAD: [u16; 4] = [46, 346, 146, 372];
const SAVE: [u16; 4] = [148, 346, 248, 372];
/// The ten places are one below the other, so far apart.
const fn slot(n: u16) -> [u16; 4] {
    [158, 100 + 24 * n, 538, 122 + 24 * n]
}

/// 0x5B77C.
const NONE: u8 = 0xD;
#[rustfmt::skip]
const PLACES: Places<14> = [
    (slot(0), 0, 0),
    (slot(1), 1, 0),
    (slot(2), 2, 0),
    (slot(3), 3, 0),
    (slot(4), 4, 0),
    (slot(5), 5, 0),
    (slot(6), 6, 0),
    (slot(7), 7, 0),
    (slot(8), 8, 0),
    (slot(9), 9, 0),
    (MENU, 10, 1),
    (LOAD, 11, 0),
    (SAVE, 12, 0),
    ([0; 4], NONE, 0),
];

/// The bytes there are for a name while it is typed, and how many letters
/// it can have. (Twenty go into the file, and of those the last is made a 0
/// when it is read again.)
type Typed = [u8; 25];
const LONGEST: usize = 20;

/// What the screen leaves behind for when it is come into again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    /// 0x54C4C on: the names, with what was in their places before behind
    /// their ends.
    names: [Typed; 10],
    /// 0x54D92: the place picked.
    picked: u8,
}

/// 0x53CF0: the file of a saved game. (The original's are in C:\SYND\SAVE,
/// where DOS writes the names in capitals: a file brought from there goes
/// by them still.)
fn file(dir: &Path, n: usize) -> PathBuf {
    let theirs = dir.join(format!("{n:02}.GAM"));
    match theirs.exists() {
        true => theirs,
        false => dir.join(format!("{n:02}.gam")),
    }
}

/// 0x38540: the name of the game saved in a place, or that it is empty.
fn look_up(dir: Option<&Path>, n: usize, lang: Tongue, name: &mut Typed) {
    use std::io::Read;
    name[0] = 0;
    if let Some(mut f) = dir.and_then(|d| std::fs::File::open(file(d, n)).ok()) {
        // As much of the name as there is.
        let mut at = 0;
        while let Ok(more @ 1..) = f.read(&mut name[at..20]) {
            at += more;
        }
    }
    if name[0] == 0 {
        let empty = EMPTY[lang];
        name[..empty.len()].copy_from_slice(empty);
        name[empty.len()] = 0;
    }
    name[0x13] = 0;
}

#[derive(Clone)]
pub struct Saves {
    dir: Option<PathBuf>,
    passes: u16,
    /// 0x54C48 on: in each place where typing goes on, and whether.
    at: [u16; 10],
    open: [bool; 10],
}

/// The places that are empty called so in another language. (A name typed and
/// not saved stays.)
pub(crate) fn empty_anew(shelf: &mut Shelf, from: Tongue, to: Tongue) {
    let [was, is] = [from, to].map(|l| EMPTY[l]);
    for name in &mut shelf.names {
        if name.starts_with(was) && name[was.len()] == 0 {
            name[..is.len()].copy_from_slice(is);
            name[is.len()] = 0;
        }
    }
}

impl Saves {
    /// 0x26EF0 to 0x26F91. (The loop has looked the names up before the
    /// screen's animation, too, at 0x37AED: to the same end.)
    pub fn new(
        dir: Option<PathBuf>,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
    ) -> Saves {
        input.typing = true;
        for (n, name) in game.shelf.names.iter_mut().enumerate() {
            look_up(dir.as_deref(), n, pen.lang, name);
        }
        pen.title(TITLE);
        Saves {
            dir,
            passes: 0,
            at: [0; 10],
            open: [false; 10],
        }
    }

    /// A pass of the loop at 0x26FA4. `Some` is the screen gone to; what
    /// went wrong with a file, which the original says nothing of, goes
    /// into `trouble`.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
        trouble: &mut Option<String>,
    ) -> Option<Screen> {
        self.passes = self.passes.wrapping_add(1);
        pen.page.restore();
        pen.live_button(LOAD_WORD, LOAD);
        pen.live_button(SAVE_WORD, SAVE);
        pen.menu();
        let place = |n: usize| (PLACES[n].0[0] as i32 + 6, PLACES[n].0[1] as i32 + 6);
        let picked = game.shelf.picked as usize;
        for (n, name) in game.shelf.names.iter().enumerate() {
            let letters = if n == picked { LETTERS } else { UNLIT };
            pen.words(letters_of(name), place(n), 0x10, letters);
        }
        if let Some(name) = game.shelf.names.get_mut(picked) {
            let mut line = Line {
                text: name,
                at: &mut self.at[picked],
                open: &mut self.open[picked],
                most: LONGEST,
            };
            line.pass(pen, input, place(picked), self.passes as u8);
        }
        let mut id = NONE;
        if std::mem::take(&mut input.click) {
            id = under(&PLACES, input.at);
        }
        if id == NONE {
            id = key_down(&PLACES, &mut input.keys);
        }
        pen.pointer();
        match id {
            0..=9 => {
                if let Some(open) = self.open.get_mut(picked) {
                    *open = false;
                }
                game.shelf.picked = id;
                self.open[id as usize] = true;
                return None;
            }
            10 => {}
            11 => self.load(game, picked, trouble),
            12 => self.save(game, picked, trouble),
            _ => return None,
        }
        // 0x272C7: the way out.
        input.typing = false;
        game.cheats();
        Some(Screen::MainMenu)
    }

    /// `Menu::spots`.
    pub(crate) fn spots() -> Vec<[u16; 4]> {
        PLACES[..NONE as usize].iter().map(|p| p.0).collect()
    }

    /// 0x38350: the game of a place, if there is one.
    fn load(&self, game: &mut Campaign, n: usize, trouble: &mut Option<String>) {
        let Some(path) = self.dir.as_deref().map(|d| file(d, n)) else {
            return;
        };
        let why = match std::fs::read(&path) {
            Ok(bytes) => record::read(game, &bytes).err().map(str::to_string),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(e.to_string()),
        };
        *trouble = why.map(|why| format!("Game {} was not loaded: {why}.", n + 1));
    }

    /// 0x38420: the game written to a place, less a tenth of what money
    /// there is if it is much.
    fn save(&self, game: &mut Campaign, n: usize, trouble: &mut Option<String>) {
        let revolt = game.edition().revolt();
        let money = &mut game.calendar.money;
        // (AR 0x39AE4: whatever there is.)
        if *money > 30_000 || revolt {
            // (Ten times the money is cut to 32 bits.)
            *money -= money.wrapping_mul(10) / 100;
        }
        let name = std::array::from_fn(|i| game.shelf.names[n][i]);
        let bytes = record::write(game, &name);
        let written = match &self.dir {
            Some(dir) => put(dir, n, &bytes).map_err(|e| e.to_string()),
            None => Err("there is no place for saved games".to_string()),
        };
        if let Err(why) = written {
            *trouble = Some(format!("The game was not saved: {why}."));
        }
    }
}

/// A file written whole or not at all: beside its place first.
fn put(dir: &Path, n: usize, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let (to, new) = (file(dir, n), dir.join(format!("{n:02}.new")));
    std::fs::write(&new, bytes)?;
    std::fs::rename(new, to)
}

/// The letters of a name, to its 0.
fn letters_of(name: &Typed) -> &[u8] {
    let end = name.iter().position(|&c| c == 0);
    &name[..end.unwrap_or(name.len())]
}
