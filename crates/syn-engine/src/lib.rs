//! syn-engine — deterministic fixed-tick simulation over original Syndicate missions.
//!
//! Layout. What a mission is made of:
//! * `tables`  — constant tables copied from MAIN.EXE;
//! * `math`    — pure integer routines (heading, square root, step along a heading);
//! * `rng`     — the game's random number generator;
//! * `edition` — *Syndicate* or *American Revolt*, and what differs;
//! * `surface` — the map, surface types, ground height and the step rule;
//! * `grid`    — per-tile lists of things;
//! * `thing`   — the record fields the engine keeps, flags, states, statuses;
//! * `world`   — the world's data and lookups;
//! * `start`   — mission start-up: the teams' agents equipped from their rosters.
//!
//! What a pass of it does:
//! * `orders`   — the one routine every player's commands go through;
//! * `minds`, `script` — the computer players, and the script records they work through;
//! * `people`   — the per-tick update of people, one file per group of states;
//! * `vehicles`, `weapons`, `statics`, `effects` — that of vehicles; weapons; doors, traffic
//!   lights, gates and breakable things; fire, blasts, smoke and shots;
//! * `hit`      — the area-hit routine of vehicles, weapons and effects;
//! * `airraid`  — *American Revolt*'s air raid: the planes and what they drop;
//! * `calendar`, `research` — the day that passes on the world map every 1008 passes, and the
//!   work that goes on by the hour;
//! * `ending`   — the objectives, the outcome and the clock a mission ends by;
//! * `tallies`  — what is counted for the debriefing's screen;
//! * `pace`     — how long a pass waits for the program's timer.
//!
//! What the player has of it:
//! * `command`  — the hand: the panel's buttons and the order a pass's mouse and keys give;
//! * `pick`, `pointer` — the point of the map under the mouse; the pointer's shape;
//! * `view`     — the screen's place on the map, and its moving;
//! * `screen`   — the map's part of the screen: tiles (`blocks`), things, the team's marks
//!   (`qsort`: the order the data disk draws them in; the port's own: `cutaway`, agents out of
//!   sight, `between`, the pictures between two passes, and `glow`, the light of fires and
//!   shots);
//! * `panel`, `scanner` — their pictures;
//! * `words`, `language` — the line of words under the agents; every phrase in five languages;
//! * `letters`  — the port's own clearer letters, for that line and for the screens;
//! * `sound`    — the samples asked for and played, the tune.
//!
//! About the missions: `newgame` makes a new game, `debrief` does what a mission's end does to
//! the game around it.
//!
//! For several players: `network` has the rules of the original's matches, `together` those of
//! a campaign's mission played with one team, which is the port's own. With either, `ahead` shows
//! the hand its orders as carried out while they are on their way to all.
//!
//! `report` has counts, the state's digest and the trace.
//!
//! Each ported routine names its address in MAIN.EXE. Where the original
//! itself leaves the rails (a pointer followed into the wrong table, a loop
//! without an end) the thing stops with a `Status` that says why
//! (`thing::Why`); docs/FORMATS.md lists what is left out.

pub mod ahead;
mod airraid;
#[cfg(test)]
mod airraid_tests;
pub mod between;
#[cfg(test)]
mod between_tests;
pub mod blocks;
pub mod calendar;
#[cfg(test)]
mod calendar_tests;
pub mod command;
#[cfg(test)]
mod command_tests;
pub mod cutaway;
#[cfg(test)]
mod cutaway_tests;
pub mod debrief;
pub mod edition;
mod effects;
#[cfg(test)]
mod effects_tests;
pub mod ending;
#[cfg(test)]
mod ending_tests;
pub mod glow;
pub mod grid;
mod hit;
#[cfg(test)]
mod hit_tests;
pub mod language;
pub mod letters;
pub mod math;
pub mod minds;
#[cfg(test)]
mod minds_tests;
pub mod network;
#[cfg(test)]
mod network_tests;
pub mod newgame;
pub mod orders;
#[cfg(test)]
mod orders_tests;
pub mod pace;
pub mod panel;
#[cfg(test)]
mod panel_tests;
mod people;
pub mod pick;
#[cfg(test)]
mod pick_tests;
pub mod pointer;
#[cfg(test)]
mod pointer_tests;
mod qsort;
pub mod reach;
pub mod report;
pub mod research;
pub mod rng;
pub mod scanner;
#[cfg(test)]
mod scanner_tests;
pub mod screen;
#[cfg(test)]
mod screen_tests;
mod script;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod shots_tests;
pub mod sound;
#[cfg(test)]
mod sound_tests;
pub mod start;
#[cfg(test)]
mod start_tests;
mod statics;
#[cfg(test)]
mod statics_tests;
pub mod surface;
pub mod tables;
pub mod tallies;
#[cfg(test)]
mod testing;
pub mod thing;
pub mod together;
#[cfg(test)]
mod together_tests;
mod vehicles;
#[cfg(test)]
mod vehicles_tests;
pub mod view;
#[cfg(test)]
mod view_tests;
mod weapons;
#[cfg(test)]
mod weapons_tests;
pub mod words;
#[cfg(test)]
mod words_tests;
pub mod world;

pub use edition::Edition;
pub use report::Counts;
pub use surface::Surface;
pub use thing::{Body, Ped, Status, Thing, Why};
pub use world::World;

use std::path::Path;
use syn_formats::{anim::AnimSet, game::Mission, load, map::Map, Error};

/// Animation tables only (no sprite pixels): enough to run the simulation.
pub fn load_anims(dir: &Path) -> Result<AnimSet, Error> {
    let bank = Edition::in_dir(dir).pictures();
    let sprites = load(dir, &format!("{bank}.TAB"))?.len() / 6;
    AnimSet::parse(
        &load(dir, "HSTA-0.ANI")?,
        &load(dir, "HFRA-0.ANI")?,
        &load(dir, "HELE-0.ANI")?,
        sprites,
    )
}

/// Build a world for a mission file (e.g. "GAME01.DAT") straight from the DATA directory,
/// of the game whose directory that is.
pub fn load_world(dir: &Path, game_file: &str, anims: &AnimSet) -> Result<World, Error> {
    world_of(dir, &load(dir, game_file)?, anims)
}

fn world_of(dir: &Path, mission: &[u8], anims: &AnimSet) -> Result<World, Error> {
    let mission = Mission::parse(mission)?;
    let map = Map::parse(&load(dir, &mission.map_info.file())?)?;
    let kinds = load(dir, "COL01.DAT")?;
    World::new(Edition::in_dir(dir), &mission, map, &kinds, anims)
}

/// Build a world from a copy of the original's mission buffer taken while a
/// mission runs (`re/dosmem.py dump`): the buffer has the layout of a mission
/// file, and the wind is in it (file offset 0x1BB68). The mission is under
/// way, so no start-up is to be done on it. Two things the tick needs are not
/// in the buffer: the list of people worth noticing, which is made again
/// from the people as they are (`people::notice`), and the countdown that
/// spaces the police warning, which only sound depends on.
pub fn resume_world(dir: &Path, buffer: &[u8], anims: &AnimSet) -> Result<World, Error> {
    let mut w = world_of(dir, buffer, anims)?;
    let word = |o: usize| i16::from_le_bytes([buffer[o], buffer[o + 1]]);
    w.set_wind(world::Wind {
        x: word(0x1BB68),
        y: word(0x1BB6A),
        strength: buffer[0x1BB6F],
        heading: buffer[0x1BB70],
    });
    w.passes = word(4) as u16;
    w.relist();
    Ok(w)
}
