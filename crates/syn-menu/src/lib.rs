//! The screens between missions: MAIN.EXE 0x37600 and what it calls.
//!
//! These screens are 320 x 200 in 256 colours (the mission's own screen is
//! 640 x 400 in 16). The code all the same reckons in the mission screen's
//! 640 x 400 — the mouse, where things are drawn, the sizes of sprites —
//! and halves everything at the last moment (0x4CFEC), so the numbers here
//! are the code's, twice what is seen.
//!
//! A screen's ground is an animation (an .FLC of the DATA directory) played
//! to its end; the picture it leaves is kept (the page at 0x55370) and
//! copied to the page that is shown (0x55368) before every drawing. Words
//! are sprites of the bank MSPR-0, a set of letters starting at some
//! sprite number for each size and colour.
//!
//! A pass of 0x37600's loop: F10 (0x5E2C8) leaves the program; the kept
//! page is copied to the shown one; the screen's own code draws and reads
//! the mouse and keys; if that chose another screen, it is entered
//! (0x37EF0: its animation played, the picture kept); the pointer is
//! drawn (0x4165E) and the page shown (0x37E90).
//!
//! What every screen has: the page and its drawing of sprites and words
//! (`page`; its dots are a `plane`, which has a second picture with the port's
//! own letters, `clear`), the pieces they share (`pen`), the mouse and keys (`input`),
//! the player of animations (`film`), the loop itself with its ways in and
//! out (`menu`), and the game carried from screen to screen (`campaign`).
//! The screens ported: the main menu (`main_menu`), the world map (`map`,
//! `world`), the briefing (`brief`), the team (`team`, `gear`), research
//! (`research`; `lists` is what it shares with the team's), the
//! debriefing (`debrief`; what the two before it do to the campaign is in `deal`), configure company (`configure`), and load and
//! save (`saves`, with the files' form in `record`); names are typed by
//! `typing`, and those that cheat are in `cheats`. Of the game for one
//! player that is all; the loop stops where the original would go into the
//! code for several.

mod brief;
mod campaign;
mod cheats;
mod clear;
mod configure;
pub mod deal;
mod debrief;
pub mod film;
mod gear;
mod input;
pub mod intro;
mod lists;
mod main_menu;
mod map;
mod menu;
mod page;
pub mod parcel;
mod pen;
mod plane;
pub mod record;
mod research;
mod saves;
mod team;
mod typing;
mod world;

/// Why something of the screens stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A file of the game's could not be read as what it should be.
    Format(String),
    /// A file ended in the middle of something.
    Cut,
    /// The original would here read or write where it has no business;
    /// nothing is made up in its place.
    OffTheRails(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Format(why) => write!(f, "{why}"),
            Error::Cut => write!(f, "a file ends early"),
            Error::OffTheRails(why) => write!(f, "the original leaves the rails here: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<syn_formats::Error> for Error {
    fn from(e: syn_formats::Error) -> Error {
        Error::Format(e.to_string())
    }
}

pub use campaign::{Campaign, Network, Seat};
pub use menu::{Clock, Entry, Leave, Menu, Round, Setup, Step};
pub use page::{Page, Sprites};
pub use plane::Plane;

pub use syn_engine::language::{Language, Tongue};

/// The screens of 0x37600, by the number its loop goes by. The animation
/// each is entered with is in the table at 0x5B4C0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// 0: the main menu (MOPTION.DAT).
    MainMenu = 0,
    /// 1: configure company (MCONFUP.DAT).
    Configure = 1,
    /// 2: the world map (MMAP.DAT).
    Map = 2,
    /// 3: load and save (MLOSA.DAT).
    LoadSave = 3,
    /// 4: the multiplayer game (MMULTI.DAT).
    Multiplayer = 4,
    /// 5: a new game asked for.
    Restart = 5,
    /// 6: leave the program.
    Quit = 6,
    /// 7: the team (MSELECT.DAT).
    Team = 7,
    /// 8: the debriefing (MDEBRIEF.DAT).
    Debrief = 8,
    /// 9: the briefing (MBRIEF.DAT).
    Brief = 9,
    /// 10: into the mission.
    Mission = 10,
    /// 11: research (MRESRCH.DAT).
    Research = 11,
}

impl Screen {
    /// 0x5B4C0: the animation a screen is entered with.
    /// *American Revolt*'s main menu (AR 0x704C0) is one with six lines.
    pub fn animation(self, edition: syn_engine::Edition) -> &'static str {
        match self {
            Screen::MainMenu | Screen::Restart | Screen::Quit if edition.revolt() => "MULTIOPT.DAT",
            Screen::Configure => "MCONFUP.DAT",
            Screen::Map => "MMAP.DAT",
            Screen::LoadSave => "MLOSA.DAT",
            Screen::Multiplayer => "MMULTI.DAT",
            Screen::Team => "MSELECT.DAT",
            Screen::Debrief => "MDEBRIEF.DAT",
            Screen::Brief => "MBRIEF.DAT",
            Screen::Research => "MRESRCH.DAT",
            Screen::MainMenu | Screen::Restart | Screen::Quit | Screen::Mission => "MOPTION.DAT",
        }
    }
}
