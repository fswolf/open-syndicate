//! What the screens between missions show and change: the game that goes
//! on from mission to mission.
//!
//! In the original this is the players' records (0x5E49C, 1047 bytes
//! each), the world map's table (0x5539C) and a few bytes beside them;
//! here it is the parts of those that ported code reads.

use syn_engine::calendar::{Calendar, MISSION_DAY};
use syn_engine::debrief::Tally;
use syn_engine::network::Company;
use syn_engine::newgame::{players, NewGame, Recruit};
use syn_engine::orders::Player;
use syn_engine::pace::Switches;
use syn_engine::research::{Research, DONE};
use syn_engine::rng::Rng;
use syn_engine::start::Start;
use syn_engine::tallies::Tallies;
use syn_engine::together;
use syn_engine::{Edition, World};

use crate::saves::Shelf;
use crate::world::PLACES;
use syn_engine::calendar::NEIGHBOURS;

/// A name somebody typed, as the original keeps it: 18 bytes, a 0 after the
/// last letter, and behind that what was there before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Name(pub [u8; 18]);

impl Name {
    pub fn letters(&self) -> &[u8] {
        let end = self.0.iter().position(|&c| c == 0);
        &self.0[..end.unwrap_or(self.0.len())]
    }
}

/// What of a player's record the screens show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// +0xF: its colour, a number into `world::COLOURS`.
    pub colour: u8,
    /// +0x10: its sign, one of MMINLOGO.DAT's.
    pub sign: u8,
    /// +0x11: the player's own name; +0x23: the company's.
    pub person: Name,
    pub company: Name,
}

/// Of how many who play a campaign together, and which of them.
pub type Seat = (usize, usize);

/// Where a mission is.
fn territory(mission: u16) -> Option<u8> {
    let t = PLACES.iter().position(|p| p.mission as u16 == mission)?;
    Some(t as u8)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Campaign {
    /// The random numbers (the word at 0x80108), which the calendar draws
    /// from at every midnight.
    pub rng: Rng,
    /// The world map, the date, the money.
    pub calendar: Calendar,
    pub rosters: [[Recruit; 18]; 8],
    pub looks: [Look; 8],
    /// Of the players' records, what a mission leaves there for the next
    /// (+0xB5, +0xB6), which of them have had agents in one (+0x40B), and
    /// the last mission begun (+0xB7 of the local player's).
    pub players: [Player; 8],
    /// +0: the others' money, which nothing changes but a new game.
    pub purses: [u32; 8],
    pub computer: [bool; 8],
    pub begun: u16,
    /// 0x55030: the territory picked on the world map. 9 in a program
    /// just started; nothing but the map changes it, a new game neither.
    pub picked: u8,
    /// What the player has bought at each territory's briefing: parts of
    /// its words (+0xB9 of the record) and a better map (+0xEB).
    pub info: [u8; 50],
    pub enhance: [u8; 50],
    /// 0x60AA4: which of the roster's 18 each of the team's four places
    /// has.
    pub slots: [u8; 4],
    /// The last mission, for the debriefing: its outcome byte (0x60AFC),
    /// what it counted, who was brought home; and how many were in the team
    /// (0x55592).
    pub outcome: u8,
    pub tallies: Tallies,
    pub home: Tally,
    pub team_count: u8,
    /// 0x60A9C: the day a mission was gone on, as year x 365 + day.
    pub went: u32,
    /// 0x60B2E: the mission of the territory gone to.
    pub mission: u16,
    /// What F1 to F5 change in the loops with the calendar in them: the
    /// sounds and the speed.
    pub switches: Switches,
    /// The cheats, by the names of the company and the player (`cheats`).
    /// 0x60B48: with it the C key on the world map gives the picked
    /// territory to the player. 0x5539A: every territory can be gone to.
    /// 0x60B43: a new game begins rich and with everything found out about.
    pub cheat: bool,
    pub all_open: bool,
    pub rich: bool,
    /// The names of the saved games as they were last looked up.
    pub shelf: Shelf,
    /// *American Revolt*'s only: what it keeps by for a network game.
    pub network: Option<Box<Network>>,
}

/// AR 0x75D84, AR 0x6CB40 and AR 0x6A6CC: a player and research of its own,
/// which take the places of the player's when a network game begins
/// (`Campaign::for_network`). The saved games have it in them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// AR 0x652E4: 0 as a program just started has it, and again with every
    /// cheat; 2 once RESTART GAME has been gone to: only with 0 does a
    /// network game take what is here.
    pub state: u32,
    pub money: u32,
    pub look: Look,
    pub roster: [Recruit; 18],
    pub research: Research,
}

/// AR 0x703F2: how far research has come there: as in a new game of
/// *Syndicate*, but for what the data disk has in other places.
#[rustfmt::skip]
const NETWORK_WEAPONS: [u16; 20] = [
    0x960, 0xffff, 0xffff, 0x960, 0x0, 0xffff, 0x0, 0x0, 0xffff, 0x960, 0x960,
    0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0x0, 0xffff, 0xffff, 0xffff,
];

impl Network {
    /// Of either game's program just started: the first game's has none, and
    /// gets the agents and the research of a new game with as much money.
    pub fn of(edition: Edition) -> Network {
        let (new, network) = new_game(edition, &mut Rng(0), [0; 18]);
        match network {
            Some(n) => *n,
            None => Network {
                state: 0,
                money: 100_000,
                look: new_look(0),
                roster: new.rosters[0],
                research: Research::new(edition),
            },
        }
    }

    fn new(roster: [Recruit; 18]) -> Network {
        let mut research = Research::new(Edition::Revolt);
        research.mods = Edition::Syndicate.research().mods_at_start;
        research.weapons = NETWORK_WEAPONS;
        // AR 0x24780: a price is only shown for what is done here, and is
        // below nought for what is done in the player's research alone.
        let done = Edition::Revolt.research().weapons_at_start;
        for (n, price) in research.prices.iter_mut().enumerate() {
            if research.weapons[n] != DONE && done[n] == DONE {
                *price = -*price;
            }
        }
        // (What is worked on there is all nought: AR 0x6A4E0.)
        (research.state, research.funding) = (0, 0);
        Network {
            state: 0,
            money: 100_000,
            look: new_look(0),
            roster,
            research,
        }
    }
}

impl Campaign {
    pub fn edition(&self) -> Edition {
        self.calendar.research.edition
    }

    /// A program just started: 0x23880 from random numbers at 0.
    pub fn start() -> Campaign {
        Campaign::start_of(Edition::Syndicate)
    }

    /// The same of either game.
    pub fn start_of(edition: Edition) -> Campaign {
        let mut rng = Rng(0);
        let (new, network) = new_game(edition, &mut rng, [0; 18]);
        Campaign {
            network,
            calendar: new.calendar(0),
            rosters: new.rosters,
            looks: std::array::from_fn(new_look),
            players: players(),
            purses: [new.money(); 8],
            computer: [false; 8],
            begun: 0,
            info: [0; 50],
            enhance: [0; 50],
            slots: [0, 1, 2, 3],
            outcome: 0,
            tallies: Tallies::default(),
            home: Tally::default(),
            team_count: 4,
            went: 0,
            rng,
            // AR 0x64FEC: 0.
            picked: if edition.revolt() { 0 } else { 9 },
            mission: 0,
            switches: Switches {
                // As the program's file has them; a mission's start turns
                // all three on, and a mission's end the first two again.
                samples: true,
                music: false,
                ring: false,
                speed: 7,
            },
            cheat: false,
            all_open: false,
            rich: false,
            shelf: Shelf::default(),
        }
    }

    /// 0x28D60: whether a territory can be gone to: not one the player
    /// has (unless it is up in arms, its mood 255); the one with mission 1;
    /// one up in arms; one next to one the player has in peace.
    pub(crate) fn can_go(&self, t: u8) -> bool {
        let local = self.calendar.local;
        let has = |t: usize| {
            let r = self.calendar.territories[t];
            r.owner == local && r.mood != 0xFF
        };
        if self.all_open {
            return true;
        }
        if has(t as usize) {
            return false;
        }
        if PLACES[t as usize].mission == 1 || self.calendar.territories[t as usize].mood == 0xFF {
            return true;
        }
        (0..50).any(|b| has(b) && NEIGHBOURS[b].iter().any(|&n| n.wrapping_sub(1) == t))
    }

    /// Whether this mission's territory can be.
    pub fn can_choose(&self, mission: u16) -> bool {
        territory(mission).is_some_and(|t| self.can_go(t))
    }

    /// 0x1FF6A, the team's ACCEPT: the day gone on is noted, and the day's count made a
    /// mission's, whose day is a third as long.
    pub(crate) fn set_out(&mut self) {
        let c = &mut self.calendar;
        self.went = (c.year as u32).wrapping_mul(365).wrapping_add(c.day as u32);
        c.count /= 3;
    }

    /// The same to a mission that somebody else may have chosen: as if the player here had gone
    /// to its territory. Whether there is such a one.
    pub fn set_out_to(&mut self, mission: u16) -> bool {
        let Some(t) = territory(mission) else {
            return false;
        };
        (self.picked, self.calendar.here, self.mission) = (t, t, mission);
        self.set_out();
        true
    }

    /// The same campaign as its owner has it now. What is this machine's own stays.
    pub fn renew(&mut self, new: Campaign) {
        let (switches, shelf) = (self.switches, std::mem::take(&mut self.shelf));
        *self = Campaign {
            switches,
            shelf,
            ..new
        };
    }

    /// The places of the team that a player can do something with: those whose agents are that
    /// one's in the next mission, and those nobody goes along in.
    pub fn hands(&self, (players, n): Seat) -> [bool; 4] {
        let placed = self.placed();
        let own = together::hands(placed, players, n);
        std::array::from_fn(|k| own[k] || !placed[k])
    }

    /// The places of the team that an agent goes along in.
    pub fn placed(&self) -> [bool; 4] {
        let roster = &self.rosters[self.calendar.local as usize];
        self.slots.map(|row| roster[row as usize].place != 0)
    }

    /// What goes into the mission gone to: the players' agents, the weapon
    /// types researched, the calendar, the players' colours.
    pub fn into_mission(&self) -> (Start, Calendar, [u8; 8]) {
        let start = Start {
            rosters: self.rosters,
            players: self.players,
            researched: self.calendar.research.known(),
        };
        // 0x23809: the passes are counted from the mission's start.
        let calendar = Calendar {
            passes: 0,
            ..self.calendar.clone()
        };
        (
            start,
            calendar,
            std::array::from_fn(|p| self.looks[p].colour),
        )
    }

    /// The game as a mission leaves it: the random numbers, the date and
    /// the money, the switches, the computer players' rosters — and, unless it was dropped with F10, the
    /// roster and the money by the debriefing (0x246D0).
    pub fn from_mission(&mut self, w: &mut World, switches: Switches, dropped: bool) -> Tally {
        if let Some(c) = &w.calendar {
            self.calendar = c.clone();
        }
        let local = self.calendar.local as usize;
        let (rosters, computer) = w.sides();
        for k in (0..8).filter(|&k| k != local) {
            self.rosters[k] = rosters[k];
            self.computer[k] |= computer[k];
        }
        self.players.copy_from_slice(&w.players);
        self.begun = self.mission;
        let roster = &mut self.rosters[local];
        let tally = match dropped {
            true => Tally::default(),
            false => w.debrief(roster, &mut self.calendar.money),
        };
        (self.rng, self.switches) = (w.rng, switches);
        (self.outcome, self.tallies, self.home) = (w.ending.flags, w.tallies, tally);
        tally
    }

    /// The game that goes on between network missions: the player and the
    /// research of its own in the places of this one's (AR 0x20913). The
    /// original does so in the one game it has, and back again when a mission
    /// is begun alone; here this one is left as it is.
    pub fn for_network(&self, n: &Network) -> Campaign {
        let mut game = self.clone();
        let local = game.calendar.local as usize;
        game.calendar.money = n.money;
        game.calendar.research = n.research.clone();
        game.rosters[local] = n.roster;
        game.looks[local] = n.look.clone();
        for place in 1..=4 {
            if let Some(r) = n.roster.iter().position(|r| r.place == place) {
                game.slots[place as usize - 1] = r as u8;
            }
        }
        game.team_count = n.roster.iter().filter(|r| r.place != 0).count() as u8;
        (game.all_open, game.rich, game.cheat) = (false, false, false);
        game.network = None;
        game
    }

    /// What there is of such a game put by.
    pub fn put_by(&self, n: &mut Network) {
        let local = self.calendar.local as usize;
        n.money = self.calendar.money;
        n.research = self.calendar.research.clone();
        n.roster = self.rosters[local];
    }

    /// What the player goes into a network game with; and it put back as the
    /// others have it.
    pub fn company(&self) -> Company {
        Company {
            roster: self.rosters[self.calendar.local as usize],
            money: self.calendar.money,
        }
    }
    pub fn set_company(&mut self, c: &Company) {
        self.rosters[self.calendar.local as usize] = c.roster;
        self.calendar.money = c.money;
    }

    /// `from_mission` of a network game. Nothing is won on the map (AR 0x396A9);
    /// with nobody left of the company there is a new one.
    pub fn from_network(&mut self, w: &mut World, switches: Switches) {
        let local = self.calendar.local as usize;
        // (A raid's price: the world keeps the account.)
        if let Some(c) = &w.calendar {
            self.calendar.money = c.money;
        }
        // The date and research, which go on in a mission too: here, so that no
        // account changes in one but by what everybody's machine knows of.
        self.calendar.passes = 0;
        for _ in 0..w.tick {
            self.calendar.pass_network(MISSION_DAY);
        }
        let roster = &mut self.rosters[local];
        let tally = w.debrief_network(roster, &mut self.calendar.money);
        self.switches = switches;
        (self.outcome, self.tallies, self.home) = (w.ending.flags, w.tallies, tally);
        if self.rosters[local].iter().all(|r| r.health <= 0) {
            let n = Network::of(self.edition());
            self.rosters[local] = n.roster;
            self.calendar.money = n.money;
            self.slots = [0, 1, 2, 3];
        }
    }

    /// 0x1972E: the day's count made the screens' again, whose day is four
    /// times a mission's (the way in made it a third). The debriefing's
    /// screen does this as it is come into.
    pub fn day_of_screens(&mut self) {
        let c = &mut self.calendar;
        (c.count, c.passes) = (c.count.wrapping_mul(4), c.passes.wrapping_mul(4));
    }

    /// 0x23880 again (the main menu's RESTART GAME): rosters, the map, the
    /// date and the money anew, from the random numbers as they stand.
    pub fn restart(&mut self) {
        let before = self.rosters[0].map(|r| r.name);
        let revolt = self.edition().revolt();
        if revolt {
            // AR 0x2424C: the cheats are over.
            (self.all_open, self.calendar.fast) = (false, false);
            (self.rich, self.cheat) = (false, false);
            // AR 0x2427F: the players' records cleared whole. (The first
            // game writes over what it means to, which these are not.)
            (self.begun, self.computer) = (0, [false; 8]);
        }
        let (new, network) = new_game(self.edition(), &mut self.rng, before);
        self.network = network;
        let mut research = self.calendar.research.clone();
        research.restart(self.rich);
        // (Where the player is and the passes counted, 0x60B06, are let be.)
        self.calendar = Calendar {
            passes: self.calendar.passes,
            research,
            fast: self.calendar.fast,
            ..new.calendar(self.calendar.here)
        };
        if self.rich {
            self.calendar.money = RICHES;
        }
        self.purses = [self.calendar.money; 8];
        self.rosters = new.rosters;
        for (p, look) in self.looks.iter_mut().enumerate() {
            let (mut person, mut company) = (look.person, look.company);
            match revolt {
                // AR 0x2427F: cleared, with the whole record.
                true => (person, company) = Default::default(),
                false => (person.0[0], company.0[0]) = (0, 0),
            }
            *look = Look {
                person,
                company,
                ..new_look(p)
            };
        }
        self.players = players();
        self.info = [0; 50];
        self.enhance = [0; 50];
        self.slots = [0, 1, 2, 3];
    }
}

/// 0x23880 or AR 0x24240. (The latter clears the names there were before
/// it draws new ones.)
fn new_game(
    edition: Edition,
    rng: &mut Rng,
    names_before: [u8; 18],
) -> (NewGame, Option<Box<Network>>) {
    match edition {
        Edition::Syndicate => (NewGame::new(rng, names_before), None),
        Edition::Revolt => {
            let (new, roster) = NewGame::revolt(rng);
            (new, Some(Box::new(Network::new(roster))))
        }
    }
}

/// The money of a cheat's game.
pub(crate) const RICHES: u32 = 100_000_000;

/// A new game's player: colour and sign its number, no name.
fn new_look(p: usize) -> Look {
    Look {
        colour: p as u8,
        sign: p as u8,
        person: Name::default(),
        company: Name::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_just_started_has_the_originals_numbers() {
        let c = Campaign::start();
        // Read out of the original standing at its world map, before its
        // first midnight: the word at 0x80108, and the table's first
        // records (00 00 03 1E 1E 00 80 E7 BD 02 / 00 00 02 1E 1E ...).
        assert_eq!(c.rng.0, 0x08DC);
        let t = c.calendar.territories[0];
        assert_eq!(
            (t.mood, t.owner, t.tax, t.next_tax, t.people),
            (0, 3, 30, 30, 0x02BD_E780)
        );
        assert_eq!(c.calendar.territories[1].owner, 2);
        assert_eq!(
            (c.calendar.money, c.calendar.day, c.calendar.year),
            (30_000, 1, 0x55)
        );
        assert_eq!((c.looks[7].colour, c.looks[7].sign), (7, 7));
    }

    /// Set beside the running original's memory at its first main menu, all
    /// a saved game holds was the same; some of it, and the state of the
    /// random numbers it had then.
    #[test]
    fn american_revolt_begins_as_the_original_does() {
        let c = Campaign::start_of(Edition::Revolt);
        assert_eq!((c.rng.0, c.picked, c.calendar.money), (0xF80C, 0, 250_000));
        let ours = c.calendar.territories.iter().filter(|t| t.owner == 0);
        assert_eq!(ours.count(), 29);
        assert_eq!(c.calendar.territories[0].people, 58_000_000);
        let first = c.rosters[0][0];
        assert_eq!((first.mods, first.weapons[0]), (0x1FFF, (6, 499)));
        assert_eq!(crate::gear::AGENT_NAMES[first.name as usize], "RIPLEY");
        let known = [1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 17];
        assert_eq!(c.calendar.research.known(), known);
    }

    /// The last mission and who had agents in it: seen in both originals
    /// after a game was lost.
    #[test]
    fn a_new_game_forgets_the_last_mission_on_the_data_disk_alone() {
        for (edition, kept) in [(Edition::Syndicate, true), (Edition::Revolt, false)] {
            let mut g = Campaign::start_of(edition);
            (g.begun, g.computer[1]) = (17, true);
            g.restart();
            assert_eq!((g.begun == 17, g.computer[1]), (kept, kept), "{edition:?}");
        }
    }
}
