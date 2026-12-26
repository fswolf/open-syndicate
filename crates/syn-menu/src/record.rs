//! A saved game: the file 0x38420 writes and 0x38350 reads.
//!
//! It is a name and six pieces of the original's memory as they stand, one
//! after another:
//!
//! | at | bytes | from | what |
//! |---|---|---|---|
//! | 0 | 20 | | the name, a 0 after it |
//! | 0x14 | 8 × 1047 | 0x5E49C | the players' records |
//! | 0x20CC | 50 × 10 | 0x5539C | the world map |
//! | 0x22C0 | 20 × 501 | 0x57BF4 | the things to carry, research on each with them |
//! | 0x49E4 | 18 × 491 | 0x55780 | the things to build in, the same |
//! | 0x6C6A | 489 | 0x55594 | what research works on |
//! | 0x6E53 | 4 | 0x60AA4 | who has the team's places |
//!
//! *American Revolt*'s (AR 0x39AE0, AR 0x399C0) has 4 bytes behind the name
//! (`Network::state`), a ninth player's record
//! behind the eight — each 22 bytes longer, somewhere before +0x40B, of
//! nothing but 0 —, and before the last piece the things to carry, those to
//! build in and what research works on of the network game's player.
//!
//! The files here are the same to the byte, so that either program reads
//! the other's. What is not in one stays as it is when one is loaded: the
//! random numbers, the territory picked, the switches.
//!
//! The original takes whatever a file holds. Here one is looked through
//! first, and nothing of it taken if it holds what the game cannot have.

use crate::campaign::{Campaign, Look, Name, Network};
use crate::gear::{Gear, MODS};
use crate::world::COLOURS;
use syn_engine::calendar::Territory;
use syn_engine::newgame::{Recruit, NAMES};
use syn_engine::orders::Player;
use syn_engine::research::{Chart, Research, FUNDING, MOD_UNIT, NEXT_MOD};
use syn_engine::Edition;

/// How long a file is.
pub const LEN: usize = 20 + 8 * PLAYER + 50 * 10 + THINGS + WORK + 4;
pub const REVOLT_LEN: usize = 20 + 4 + 9 * (PLAYER + LONGER) + 50 * 10 + 2 * (THINGS + WORK) + 4;

pub fn len(edition: Edition) -> usize {
    match edition {
        Edition::Syndicate => LEN,
        Edition::Revolt => REVOLT_LEN,
    }
}

/// The length of a player's record, of a thing to carry's and of one to
/// build in's, and of what research works on.
const PLAYER: usize = 1047;
const WEAPON: usize = 501;
const MOD: usize = 491;
const WORK: usize = 489;
/// All the things.
const THINGS: usize = 20 * WEAPON + 18 * MOD;
/// What a player's record is longer by in *American Revolt*.
const LONGER: usize = 22;

/// Of a player's record: where what orders go by begins, the roster, and
/// whether the computer has had agents of it in a mission.
const FIRST: usize = 0xB5;
const ROSTER: usize = 0x11D;
const COMPUTER: usize = 0x40B;

/// A piece of the file being made, filled from its start.
struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn chart(&mut self, c: &Chart) {
        c.iter().for_each(|&w| self.u16(w));
    }
    /// Zeros up to a length.
    fn fill(&mut self, len: usize) {
        self.0.resize(len, 0);
    }
}

/// The file being read. (Its length is looked at before.)
struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (a, rest) = self.0.split_at(N);
        self.0 = rest;
        std::array::from_fn(|i| a[i])
    }
    fn u8(&mut self) -> u8 {
        self.take::<1>()[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take())
    }
    fn chart(&mut self) -> Chart {
        std::array::from_fn(|_| self.u16())
    }
}

/// The game as a file of this name.
pub fn write(game: &Campaign, name: &[u8; 20]) -> Vec<u8> {
    let edition = game.edition();
    let mut f = Out(Vec::with_capacity(len(edition)));
    f.0.extend(name);
    if let Some(n) = &game.network {
        f.u32(n.state);
    }
    for p in 0..8 {
        f.0.extend(player(game, p));
    }
    if let Some(n) = &game.network {
        f.0.extend(network_player(n));
    }
    let c = &game.calendar;
    for t in &c.territories {
        f.0.extend(t.to_bytes());
    }
    things(&mut f, &c.research);
    if let Some(n) = &game.network {
        things(&mut f, &n.research);
    }
    f.0.extend(game.slots);
    debug_assert_eq!(f.0.len(), len(edition));
    f.0
}

/// The things to carry and to build in, and what research works on.
fn things(f: &mut Out, r: &Research) {
    let of = r.edition.research();
    for (n, w) in Gear::of(r.edition).weapons.iter().enumerate() {
        f.u8(w.name);
        f.u32(r.prices[n] as u32);
        f.u16(w.shots as u16);
        f.u32(w.shot_price);
        f.u16(w.range as u16);
        f.u32(of.weapon_unit[n] as u32);
        f.u16(r.weapons[n]);
        f.chart(&r.weapon_charts[n]);
        f.u8(of.next_weapon[n]);
        f.u8(r.disguise[n]);
    }
    for (n, m) in MODS.iter().enumerate() {
        f.u8(m.name);
        f.u32(m.price);
        f.u8(m.words);
        f.u16(MOD_UNIT[n]);
        f.u16(r.mods[n]);
        f.chart(&r.mod_charts[n]);
        f.u8(NEXT_MOD[n]);
    }
    f.0.extend([r.state, r.kind, r.item]);
    f.u32(r.funding as u32);
    f.u16(r.unit);
    f.chart(&r.chart);
}

/// A player's record (0x5E49C + 1047 × player). Where nothing is said of a
/// byte the original has never been seen to have anything but a 0 there.
fn player(game: &Campaign, p: usize) -> Vec<u8> {
    let longer = if game.edition().revolt() { LONGER } else { 0 };
    let mut f = Out(Vec::with_capacity(PLAYER + LONGER));
    let c = &game.calendar;
    let local = p == c.local as usize;
    // The money and the date of the others stay what a new game makes them.
    let (money, count, day, year) = match local {
        true => (c.money, c.count, c.day, c.year),
        false => (game.purses[p], 0, 1, 0x55),
    };
    f.u32(money);
    f.u32(count);
    f.u16(day);
    f.u16(year);
    f.u16(0);
    // +0xE: somebody plays it, or the computer does.
    f.u8(if p == 0 { 1 } else { 2 });
    let look = &game.looks[p];
    f.0.extend([look.colour, look.sign]);
    f.0.extend(look.person.0);
    f.0.extend(look.company.0);
    f.fill(FIRST);
    let Player { first, selected } = game.players[p];
    f.0.extend([first, selected as u8]);
    f.u16(if local { game.begun } else { 0 });
    // (What has been bought at the briefings is the local player's.)
    let bought = if local {
        [game.info, game.enhance]
    } else {
        [[0; 50]; 2]
    };
    f.0.extend(bought.as_flattened());
    debug_assert_eq!(f.0.len(), ROSTER);
    for r in &game.rosters[p] {
        f.0.extend(r.to_bytes());
    }
    f.fill(COMPUTER + longer);
    f.u16(game.computer[p] as u16);
    f.fill(PLAYER + longer);
    f.0
}

/// The ninth record: as a new game leaves it, but for the look the player
/// has chosen.
fn network_player(n: &Network) -> Vec<u8> {
    let mut f = Out(Vec::with_capacity(PLAYER + LONGER));
    f.u32(n.money);
    f.u32(0);
    f.u16(1);
    f.u16(0x55);
    f.u16(0);
    f.0.extend([1, n.look.colour, n.look.sign]);
    f.0.extend(n.look.person.0);
    f.0.extend(n.look.company.0);
    f.fill(ROSTER);
    for r in &n.roster {
        f.0.extend(r.to_bytes());
    }
    f.fill(PLAYER + LONGER);
    f.0
}

/// 0x38350: a file's game put in the place of the one that goes on. If it
/// is no such file, why.
pub fn read(game: &mut Campaign, file: &[u8]) -> Result<(), &'static str> {
    // (The original does not mind bytes after the last it reads.)
    let edition = game.edition();
    if file.len() < len(edition) {
        return Err("it is too short");
    }
    let mut f = In(&file[20..len(edition)]);
    let mut new = game.clone();
    if let Some(n) = &mut new.network {
        n.state = f.u32();
        // (With 1 the player's records are a network game's.)
        good(matches!(n.state, 0 | 2), "it is of a network game")?;
    }
    for p in 0..8 {
        let mut record: [u8; PLAYER] = f.take();
        if edition.revolt() {
            let last: [u8; LONGER] = f.take();
            let all = [record.as_slice(), &last].concat();
            record[COMPUTER..].copy_from_slice(&all[COMPUTER + LONGER..]);
        }
        read_player(&mut new, p, &record)?;
    }
    if let Some(n) = &mut new.network {
        let record: [u8; PLAYER + LONGER] = f.take();
        read_network(n, &record)?;
    }
    let c = &mut new.calendar;
    for t in &mut c.territories {
        *t = Territory::from_bytes(&f.take::<10>());
        good(t.owner < 8, "a territory is nobody's")?;
    }
    read_things(&mut f, &mut c.research)?;
    if let Some(n) = &mut new.network {
        read_things(&mut f, &mut n.research)?;
    }
    new.slots = f.take();
    good(
        new.slots.iter().all(|&s| s < 18),
        "the team is of nobody's agents",
    )?;
    *game = new;
    Ok(())
}

fn read_things(f: &mut In, r: &mut Research) -> Result<(), &'static str> {
    const OTHER: &str = "its things to buy are not this game's";
    let (of, weapons) = (r.edition.research(), &Gear::of(r.edition).weapons);
    for (n, w) in weapons.iter().enumerate() {
        let name = f.u8();
        r.prices[n] = f.u32() as i32;
        let same = (name, f.u16(), f.u32(), f.u16(), f.u32())
            == (
                w.name,
                w.shots as u16,
                w.shot_price,
                w.range as u16,
                of.weapon_unit[n] as u32,
            );
        r.weapons[n] = f.u16();
        r.weapon_charts[n] = f.chart();
        good(same && f.u8() == of.next_weapon[n], OTHER)?;
        r.disguise[n] = f.u8();
        good(r.disguise[n] <= 4, "a thing to carry has no name")?;
    }
    for (n, m) in MODS.iter().enumerate() {
        let same = (f.u8(), f.u32(), f.u8(), f.u16()) == (m.name, m.price, m.words, MOD_UNIT[n]);
        r.mods[n] = f.u16();
        r.mod_charts[n] = f.chart();
        good(same && f.u8() == NEXT_MOD[n], OTHER)?;
    }
    (r.state, r.kind, r.item) = (f.u8(), f.u8(), f.u8());
    r.funding = f.u32() as i32;
    r.unit = f.u16();
    r.chart = f.chart();
    let (item, most) = (r.item as usize, FUNDING.len() as i32);
    let research = r.state <= 3
        && match r.kind {
            0 => true,
            1 => item < MODS.len(),
            2 => item < weapons.len(),
            _ => false,
        }
        && (-1..most).contains(&r.funding);
    good(research, "there is no such research")
}

fn read_player(game: &mut Campaign, p: usize, record: &[u8; PLAYER]) -> Result<(), &'static str> {
    let mut f = In(record);
    let (money, count, day, year) = (f.u32(), f.u32(), f.u16(), f.u16());
    let c = &mut game.calendar;
    let local = p == c.local as usize;
    match local {
        true => (c.money, c.count, c.day, c.year) = (money, count, day, year),
        false => game.purses[p] = money,
    }
    // (+0xC, always 0, and who plays it.)
    f.take::<3>();
    game.looks[p] = read_look(&mut f)?;
    let mut f = In(&record[FIRST..]);
    game.players[p] = Player {
        first: f.u8(),
        selected: f.u8() as i8,
    };
    let begun = f.u16();
    let (info, enhance) = (f.take(), f.take());
    if local {
        (game.begun, game.info, game.enhance) = (begun, info, enhance);
    }
    read_roster(&mut f, &mut game.rosters[p])?;
    game.computer[p] = record[COMPUTER] != 0;
    Ok(())
}

fn read_look(f: &mut In) -> Result<Look, &'static str> {
    let look = Look {
        colour: f.u8(),
        sign: f.u8(),
        person: Name(f.take()),
        company: Name(f.take()),
    };
    let known = (look.colour as usize) < COLOURS.len();
    good(known, "a player has no colour")?;
    Ok(look)
}

fn read_network(n: &mut Network, record: &[u8]) -> Result<(), &'static str> {
    n.money = In(record).u32();
    n.look = read_look(&mut In(&record[0xF..]))?;
    read_roster(&mut In(&record[ROSTER..]), &mut n.roster)
}

fn read_roster(f: &mut In, roster: &mut [Recruit; 18]) -> Result<(), &'static str> {
    for r in roster {
        *r = Recruit::from_bytes(&f.take::<40>());
        let agent = (r.name < NAMES || r.name == 0xFF)
            && (-1..=0x10).contains(&r.health)
            && r.place <= 8
            && r.weapons.iter().all(|w| w.0 <= 20);
        good(agent, "there is no such agent")?;
    }
    Ok(())
}

fn good(is: bool, else_why: &'static str) -> Result<(), &'static str> {
    is.then_some(()).ok_or(else_why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_game_is_in_the_file_where_the_original_has_it() {
        let g = Campaign::start();
        let f = write(&g, b"A NAME\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        assert_eq!(f.len(), 28_247);
        assert_eq!(f[..8], *b"A NAME\0\0");
        // Read out of the original at its first world map: the first 18
        // bytes of players 0 and 1, and the first two territories.
        let first = |at: usize| (&f[at..at + 4], &f[at + 8..at + 18]);
        let start: &[u8] = &[0x30, 0x75, 0, 0];
        assert_eq!(first(20), (start, &[1, 0, 0x55, 0, 0, 0, 1, 0, 0, 0][..]));
        assert_eq!(
            first(20 + 1047),
            (start, &[1, 0, 0x55, 0, 0, 0, 2, 1, 1, 0][..])
        );
        assert_eq!(f[20 + 1047 + 0xB5], 8);
        assert_eq!(
            f[0x20CC..0x20CC + 13],
            [0, 0, 3, 0x1E, 0x1E, 0, 0x80, 0xE7, 0xBD, 2, 0, 0, 2]
        );
        // The pistol, the second arms, no research, the places.
        assert_eq!(
            f[0x22C0 + 501..][..13],
            [1, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 5]
        );
        assert_eq!(
            f[0x49E4 + 4 * 491..][..10],
            [4, 0xA8, 0x61, 0, 0, 4, 0xB9, 0, 0, 0]
        );
        assert_eq!(f[0x6C6A..0x6C6A + 7], [2, 0, 0, 255, 255, 255, 255]);
        assert_eq!(f[0x6E53..], [0, 1, 2, 3]);
    }

    /// A game with something of its own everywhere.
    fn going() -> Campaign {
        let mut g = Campaign::start();
        let c = &mut g.calendar;
        (c.money, c.count, c.day, c.year) = (1_234_567, 3_000, 364, 0x60);
        c.territories[49].mood = -3;
        c.territories[49].next_tax = 77;
        let r = &mut c.research;
        r.begin(2, 6);
        r.fund(true);
        for h in 1..9 {
            r.at_hour(h, &mut c.money);
        }
        r.begin(1, 4);
        r.hand_in(7);
        (g.info[49], g.enhance[0]) = (3, 2);
        (g.slots, g.begun) = ([5, 0, 17, 3], 12);
        (g.players[0].selected, g.players[4].first) = (-1, 33);
        (g.computer[4], g.purses[7]) = (true, 5);
        g.rosters[7][17].weapons[7] = (12, 0xC7);
        g.rosters[0][3] = Recruit::NOBODY;
        g.looks[0].company.0[..3].copy_from_slice(b"X Y");
        g.looks[3].person.0 = *b"SEVENTEEN LETTERS\0";
        (g.looks[0].colour, g.looks[0].sign) = (6, 39);
        g
    }

    #[test]
    fn what_was_written_is_read_and_nothing_else_changed() {
        let was = going();
        let file = write(&was, &[0; 20]);
        // Into a game that is elsewhere: what no file holds is let be.
        let mut now = Campaign::start();
        (now.picked, now.mission, now.rng.0) = (31, 7, 99);
        (
            now.calendar.here,
            now.calendar.passes,
            now.calendar.research.hour,
        ) = (31, 500, 4);
        read(&mut now, &file).unwrap();
        assert_eq!((now.picked, now.mission, now.rng.0), (31, 7, 99));
        assert_eq!((now.calendar.here, now.calendar.passes), (31, 500));
        assert_eq!(now.calendar.research.hour, 4);
        (now.picked, now.mission, now.rng) = (was.picked, was.mission, was.rng);
        (now.calendar.here, now.calendar.passes) = (was.calendar.here, was.calendar.passes);
        now.calendar.research.hour = was.calendar.research.hour;
        assert_eq!(now, was);
        // Bytes behind it are nobody's.
        let mut longer = file.clone();
        longer.push(9);
        assert_eq!(read(&mut now, &longer), Ok(()));
        assert_eq!(write(&now, &[0; 20]), file);
    }

    #[test]
    fn a_file_with_what_cannot_be_is_not_taken() {
        let file = write(&going(), &[0; 20]);
        let mut g = Campaign::start();
        for (at, byte) in [
            (20 + 0xF, 8),             // a colour
            (20 + 1047 + 0x11D, 0x45), // an agent's name
            (20 + 0x11D + 1, 17),      // its health
            (20 + 0x11D + 7, 9),       // its place
            (20 + 0x11D + 10, 21),     // what it carries
            (0x20CC + 2, 8),           // an owner
            (0x22C0 + 501 + 5, 13),    // a pistol of 13 shots
            (0x22C0 + 500, 5),         // a disguise
            (0x49E4 + 1, 0x71),        // a price
            (0x6C6A, 4),               // research's state,
            (0x6C6A + 1, 3),           // kind,
            (0x6C6A + 2, 18),          // thing
            (0x6C6A + 3, 10),          // and funding
            (0x6E53 + 1, 18),          // a place of the team
        ] {
            let mut bad = file.clone();
            bad[at] = byte;
            assert!(read(&mut g, &bad).is_err(), "{at:#x}");
        }
        assert!(read(&mut g, &file[..LEN - 1]).is_err());
        assert_eq!(g, Campaign::start());
    }

    #[test]
    fn the_tables_agree_on_what_is_not_in_the_game() {
        let out: Vec<usize> = (0..20)
            .filter(|&n| Gear::of(Edition::Syndicate).weapons[n].name == 0xFE)
            .collect();
        assert_eq!(out, syn_engine::research::LEFT_OUT);
    }

    #[test]
    fn the_data_disks_file_has_the_network_games_player_too() {
        let mut g = Campaign::start_of(Edition::Revolt);
        g.restart();
        let f = write(&g, &[0; 20]);
        assert_eq!(f.len(), 48_843);
        let dword = |at: usize| u32::from_le_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]]);
        // Behind the name whose records they are, the first player's money;
        // 1069 on the second's; the ninth's.
        assert_eq!([0, 4, 1073].map(|n| dword(20 + n)), [0, 250_000, 250_000]);
        assert_eq!(dword(24 + 8 * 1069), 100_000);
        // The first thing to carry but one: the air raid, 5000, not begun
        // on; in the network game's list it is closed, and 5000 below nought.
        let things = 24 + 9 * 1069 + 500;
        let of = |list: usize| things + list * (THINGS + WORK) + WEAPON;
        assert_eq!((f[of(0)], dword(of(0) + 1), f[of(0) + 0x11]), (1, 5_000, 0));
        assert_eq!((dword(of(1) + 1) as i32, f[of(1) + 0x11]), (5_000, 0xFF));
        // The Gauss gun, done here and not there.
        assert_eq!(dword(of(1) + WEAPON + 1) as i32, -50_000);

        let mut was = g.clone();
        was.computer[3] = true;
        was.looks[0].company.0[..3].copy_from_slice(b"NEW");
        was.calendar.research.begin(2, 12);
        was.rosters[0][5].weapons[1] = (0x0D, 0xC7);
        let network = was.network.as_mut().unwrap();
        (network.state, network.look.sign) = (2, 9);
        network.research.begin(1, 1);
        let mut now = Campaign::start_of(Edition::Revolt);
        read(&mut now, &write(&was, &[0; 20])).unwrap();
        now.rng = was.rng;
        assert_eq!(now, was);
        // One game's files are not the other's.
        let ours = write(&Campaign::start(), &[0; 20]);
        assert!(read(&mut now, &ours).is_err());
        let theirs = write(&was, &[0; 20]);
        assert!(read(&mut Campaign::start(), &theirs).is_err());
    }
}
