//! A new game: MAIN.EXE 0x23880, which the main loop calls once before the
//! first menu. It makes every player's roster of agents and the world map,
//! drawing 228 random numbers on the way.
//!
//! The random numbers come from the generator's state at 0x80108, which a
//! mission file later overwrites — and which is 0 when the program has just
//! started. So **every new game of the original begins the same**: the same
//! agents' names and the same world map (`NewGame::first`). That was found
//! by trying all 65,536 states against the running original's memory: state
//! 0 alone gives its fifty owners, and with it everything else agrees.
//!
//! Ported: the rosters, the world map and (`research`) the research tables;
//! the players' colours and signs are `syn-menu`'s. Not kept: the order
//! records it clears, and the money of a cheat's game (the byte at 0x60B43).

use crate::calendar::{Calendar, Territory};
use crate::orders::Player;
use crate::research::Research;
use crate::rng::Rng;
use crate::start::Start;
use crate::Edition;

/// One of the 18 places of a player's roster (40 bytes at 0x5E5B9 + 1047 ×
/// player).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recruit {
    /// +0: which of the 69 names; 0xFF where there is no agent.
    pub name: u8,
    /// +1: 16, or -1 where there is no agent.
    pub health: i16,
    /// +3: the upgrade word. A new agent's is 0 or 1.
    pub mods: u16,
    /// +5: a word nothing ported reads; 0 in a new game, and set to 0 when
    /// the agent dies.
    pub spare: u16,
    /// +7: the place in the team, 1 to 4 for the first four, else 0.
    pub place: u8,
    /// +8: eight weapons, ammunition and type; a new agent has one of
    /// type 2, full.
    pub weapons: [(u8, i16); 8],
}

impl Recruit {
    /// A place of the roster with no agent in it.
    pub const NOBODY: Recruit = Recruit {
        name: 0xFF,
        health: -1,
        mods: 0,
        spare: 0,
        place: 0,
        weapons: [(0, 0); 8],
    };

    /// From the 40 bytes of the original's record.
    pub fn from_bytes(r: &[u8]) -> Recruit {
        let word = |o: usize| u16::from_le_bytes([r[o], r[o + 1]]);
        let mut weapons = [(0, 0); 8];
        for (n, w) in weapons.iter_mut().enumerate() {
            *w = (r[10 + 4 * n], word(8 + 4 * n) as i16);
        }
        Recruit {
            name: r[0],
            health: word(1) as i16,
            mods: word(3),
            spare: word(5),
            place: r[7],
            weapons,
        }
    }

    /// As the original's 40 bytes.
    pub fn to_bytes(&self) -> [u8; 40] {
        let mut r = [0; 40];
        r[0] = self.name;
        r[1..3].copy_from_slice(&self.health.to_le_bytes());
        r[3..5].copy_from_slice(&self.mods.to_le_bytes());
        r[5..7].copy_from_slice(&self.spare.to_le_bytes());
        r[7] = self.place;
        for (n, &(kind, ammo)) in self.weapons.iter().enumerate() {
            r[8 + 4 * n..10 + 4 * n].copy_from_slice(&ammo.to_le_bytes());
            r[10 + 4 * n] = kind;
        }
        r
    }
}

/// The names there are.
pub const NAMES: u8 = 0x45;

/// 0x23540: a name drawn, and moved on, round and round, past every one
/// that is `taken`.
pub fn a_name(rng: &mut Rng, taken: impl Fn(u8) -> bool) -> u8 {
    let mut name = rng.below(NAMES as u16) as u8;
    while taken(name) {
        name = (name + 1) % NAMES;
    }
    name
}

/// 0x5A73E: a full load of the type-2 weapon.
const PISTOL: (u8, i16) = (2, 12);

/// The mission of each territory (byte +0x10 of its 19-byte record at
/// 0x5B061): every number from 1 to 50 once.
pub const MISSION: [u8; 50] = [
    17, 39, 8, 16, 20, 18, 22, 12, 21, 1, 15, 10, 9, 3, 2, 42, 5, 23, 34, 29, 28, 35, 6, 4, 50, 32,
    24, 37, 41, 33, 38, 7, 48, 26, 44, 45, 27, 40, 14, 36, 46, 31, 13, 11, 19, 43, 49, 30, 47, 25,
];

/// The territory a mission is in.
pub fn territory_of(mission: u8) -> Option<u8> {
    MISSION.iter().position(|&m| m == mission).map(|t| t as u8)
}

/// The two bytes orders go by, of every player's record in a new game.
pub fn players() -> [Player; 8] {
    std::array::from_fn(|k| Player {
        first: 8 * k as u8,
        selected: 0,
    })
}

/// The world map of a new game: an owner other than the player, and 40 to
/// 59 million people, drawn for each territory.
fn territories(rng: &mut Rng) -> [Territory; 50] {
    let mut territories = [Territory::default(); 50];
    for t in &mut territories {
        *t = Territory {
            mood: 0,
            owner: rng.below(7) as u8 + 1,
            tax: 0x1E,
            next_tax: 0x1E,
            spare: 0,
            people: (rng.below(20) as u32 + 0x28) * 1_000_000,
        };
    }
    territories
}

/// AR 0x70362: the territories that are the player's when *American Revolt*
/// begins.
#[rustfmt::skip]
const OURS: [u8; 50] = [
    0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1,
    0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 1,
];

/// What 0x23880 leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGame {
    pub edition: Edition,
    /// The eight players' rosters.
    pub rosters: [[Recruit; 18]; 8],
    pub territories: [Territory; 50],
}

impl NewGame {
    /// The routine, from a state of the generator and the name bytes the
    /// local player's roster holds beforehand (in a program just started,
    /// zeros).
    ///
    /// A name is drawn and then moved on, round and round, past every name
    /// in the roster of the *local* player — player 0, which the routine has
    /// just made itself — whoever the agent is for. So player 0's agents
    /// have eight different names, none of them one that was there before;
    /// another player's only differ from player 0's, and can be alike among
    /// themselves.
    pub fn new(rng: &mut Rng, names_before: [u8; 18]) -> NewGame {
        let mut rosters = [[Recruit::NOBODY; 18]; 8];
        let mut local = names_before;
        for (player, roster) in rosters.iter_mut().enumerate() {
            for place in 0..18 {
                let mut recruit = Recruit::NOBODY;
                if place < 8 {
                    recruit.mods = rng.below(3) & 1;
                    recruit.health = 0x10;
                    recruit.name = a_name(rng, |n| local.contains(&n));
                }
                if place < 4 {
                    recruit.place = place as u8 + 1;
                }
                // Every place is given the weapon, an agent in it or not.
                recruit.weapons[0] = PISTOL;
                roster[place] = recruit;
                if player == 0 {
                    local[place] = recruit.name;
                }
            }
        }
        NewGame {
            edition: Edition::Syndicate,
            rosters,
            territories: territories(rng),
        }
    }

    /// AR 0x24240, *American Revolt*'s: every player has eight agents with
    /// everything built in and a mini-gun, and the player the Old World.
    /// Second, the roster that is kept by for a network game, made after the
    /// players' (AR 0x243A5): eight with as little as a new game of
    /// *Syndicate* gives, and a shotgun.
    ///
    /// All the records have been cleared, so that no name is taken but
    /// those given and, by the places without one yet, name 0.
    pub fn revolt(rng: &mut Rng) -> (NewGame, [Recruit; 18]) {
        let full = Edition::Revolt.kinds().full;
        let mut rosters = [[Recruit::NOBODY; 18]; 9];
        let mut local = [0; 18];
        for (player, roster) in rosters.iter_mut().enumerate() {
            let kind = if player == 8 { 4 } else { 6 };
            for place in 0..18 {
                let mut recruit = Recruit::NOBODY;
                if place < 8 {
                    recruit.mods = match player {
                        8 => rng.below(3) & 1,
                        _ => 0x1FFF,
                    };
                    recruit.health = 0x10;
                    recruit.name = a_name(rng, |n| local.contains(&n));
                }
                if place < 4 {
                    recruit.place = place as u8 + 1;
                }
                recruit.weapons[0] = (kind, full[kind as usize]);
                roster[place] = recruit;
                if player == 0 {
                    local[place] = recruit.name;
                }
            }
        }
        let mut territories = territories(rng);
        for (t, _) in territories.iter_mut().zip(OURS).filter(|t| t.1 != 0) {
            t.owner = 0;
        }
        let new = NewGame {
            edition: Edition::Revolt,
            rosters: std::array::from_fn(|p| rosters[p]),
            territories,
        };
        (new, rosters[8])
    }

    /// What a player has to begin with.
    pub fn money(&self) -> u32 {
        match self.edition {
            Edition::Syndicate => 30_000,
            Edition::Revolt => 250_000,
        }
    }

    /// The new game of a program just started: the generator at 0.
    pub fn first() -> NewGame {
        NewGame::new(&mut Rng(0), [0; 18])
    }

    /// The same of either game.
    pub fn first_of(edition: Edition) -> NewGame {
        match edition {
            Edition::Syndicate => NewGame::first(),
            Edition::Revolt => NewGame::revolt(&mut Rng(0)).0,
        }
    }

    /// What goes into the first mission.
    pub fn start(&self) -> Start {
        Start {
            rosters: self.rosters,
            players: players(),
            researched: Research::new(self.edition).known(),
        }
    }

    /// The calendar as the routine leaves it, with the player in a
    /// territory: 30,000 in money, the first day of year 85, no pass
    /// counted — the menus on the way to a mission count theirs (4032 to a
    /// day there), which is not known here.
    pub fn calendar(&self, here: u8) -> Calendar {
        Calendar {
            territories: self.territories,
            // 0x55590: four bytes of the program's own, then what the
            // routine clears and sets at 0x55594.
            after: Territory::from_bytes(&[3, 0, 4, 0, 2, 0, 0, 0xFF, 0xFF, 0xFF]),
            local: 0,
            money: self.money(),
            count: 0,
            day: 1,
            year: 0x55,
            here,
            fast: false,
            passes: 0,
            taken: [0; 8],
            research: Research::new(self.edition),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generator by hand: state × 0x24A1 + 0x24DF, the number its
    /// remainder.
    fn draws(state: &mut u16, n: u16) -> u16 {
        *state = state.wrapping_mul(0x24A1).wrapping_add(0x24DF);
        *state % n
    }

    #[test]
    fn the_first_agent_and_the_first_territory_by_hand() {
        // From 0: 0x24DF = 9439, remainder by 3 is 1. Then 9439 × 9377 +
        // 9439 = 88,518,942, less 1350 × 65536 is 45,342 = 0xB11E, whose
        // remainder by 69 is 9.
        let mut state = 0;
        assert_eq!((draws(&mut state, 3), state), (1, 0x24DF));
        assert_eq!((draws(&mut state, 69), state), (9, 0xB11E));
        let g = NewGame::first();
        let first = g.rosters[0][0];
        assert_eq!(
            (first.mods, first.name, first.health, first.place),
            (1, 9, 16, 1)
        );
        assert_eq!(first.weapons[0], (2, 12));
        // 126 more draws for the other agents, then a territory's two.
        for _ in 0..63 {
            draws(&mut state, 3);
            draws(&mut state, 69);
        }
        let owner = draws(&mut state, 7) as u8 + 1;
        let people = (draws(&mut state, 20) as u32 + 40) * 1_000_000;
        let t = g.territories[0];
        assert_eq!(
            (t.owner, t.people, t.mood, t.tax, t.next_tax),
            (owner, people, 0, 30, 30)
        );
    }

    #[test]
    fn a_name_in_the_local_roster_is_passed_over() {
        // The same draws with 9 and 10 in the roster beforehand: the first
        // agent's name moves on to 11.
        let mut before = [0xFF; 18];
        (before[16], before[17]) = (9, 10);
        let g = NewGame::new(&mut Rng(0), before);
        assert_eq!(g.rosters[0][0].name, 11);
        // In a program just started the bytes are 0: nobody of the local
        // player's is given name 0 while a place is still unwritten.
        let g = NewGame::first();
        assert!(g.rosters[0][..8].iter().all(|r| r.name != 0));
        // The local player's eight names all differ.
        let mut names: Vec<u8> = g.rosters[0][..8].iter().map(|r| r.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 8);
    }

    #[test]
    fn the_new_game_is_the_originals() {
        // Read from the running original's memory before its first mission
        // (0x5539C and the eight player records at 0x5E49C).
        let g = NewGame::first();
        let owners: Vec<u8> = g.territories.iter().map(|t| t.owner).collect();
        let expect = [
            3, 2, 5, 3, 3, 1, 2, 6, 2, 6, 7, 1, 4, 7, 6, 6, 2, 2, 6, 5, 6, 5, 7, 5, 4, 2, 4, 1, 5,
            7, 7, 3, 5, 1, 6, 1, 1, 1, 6, 5, 5, 4, 7, 5, 5, 1, 2, 6, 4, 6,
        ];
        assert_eq!(owners, expect);
        let millions: Vec<u32> = g.territories.iter().map(|t| t.people / 1_000_000).collect();
        let expect = [
            46, 56, 58, 40, 54, 40, 54, 56, 58, 48, 50, 52, 42, 52, 42, 44, 46, 56, 58, 40, 50, 40,
            50, 52, 54, 40, 42, 44, 58, 44, 54, 56, 58, 44, 46, 48, 58, 48, 58, 40, 42, 48, 46, 48,
            42, 48, 58, 40, 58, 48,
        ];
        assert_eq!(millions, expect);
        // Each player's eight agents: name and upgrade word.
        let expect: [[(u8, u16); 8]; 8] = [
            [
                (9, 1),
                (31, 0),
                (16, 0),
                (38, 1),
                (47, 0),
                (62, 1),
                (48, 0),
                (63, 0),
            ],
            [
                (57, 0),
                (65, 1),
                (36, 1),
                (44, 1),
                (39, 0),
                (40, 0),
                (66, 1),
                (67, 1),
            ],
            [
                (49, 1),
                (56, 1),
                (68, 1),
                (64, 1),
                (43, 0),
                (30, 0),
                (42, 0),
                (29, 0),
            ],
            [
                (65, 1),
                (45, 0),
                (57, 1),
                (23, 0),
                (59, 0),
                (32, 0),
                (30, 1),
                (3, 0),
            ],
            [
                (25, 0),
                (60, 1),
                (44, 0),
                (10, 0),
                (32, 0),
                (60, 0),
                (44, 0),
                (58, 0),
            ],
            [
                (11, 0),
                (18, 1),
                (2, 0),
                (10, 1),
                (17, 0),
                (32, 0),
                (1, 0),
                (1, 0),
            ],
            [
                (64, 1),
                (2, 0),
                (27, 1),
                (34, 0),
                (28, 1),
                (14, 0),
                (39, 0),
                (25, 0),
            ],
            [
                (19, 0),
                (67, 0),
                (10, 0),
                (2, 0),
                (37, 0),
                (23, 0),
                (34, 0),
                (6, 0),
            ],
        ];
        for (player, agents) in expect.iter().enumerate() {
            let made: Vec<(u8, u16)> = g.rosters[player][..8]
                .iter()
                .map(|r| (r.name, r.mods))
                .collect();
            assert_eq!(made, agents, "player {player}");
            let rest = &g.rosters[player][8..];
            assert!(rest
                .iter()
                .all(|r| (r.name, r.health, r.place) == (0xFF, -1, 0)));
            let places: Vec<u8> = g.rosters[player].iter().map(|r| r.place).collect();
            assert_eq!(places[..5], [1, 2, 3, 4, 0]);
        }
    }

    #[test]
    fn the_first_mission_is_in_territory_9() {
        // 0x60B36 reads 9 in the original at the first mission's briefing.
        assert_eq!(territory_of(1), Some(9));
        assert_eq!(territory_of(0), None);
        let mut all = MISSION;
        all.sort();
        assert!(all.iter().copied().eq(1..=50));
        // What the local player takes along: the eight, four of them in
        // the team.
        let s = NewGame::first().start();
        let team = &s.rosters[0];
        assert_eq!(team.iter().filter(|r| r.health > 0).count(), 8);
        assert_eq!(team[..6].iter().map(|r| r.place).max(), Some(4));
        assert_eq!((team[0].mods, s.players[3].first), (1, 24));
    }
}
