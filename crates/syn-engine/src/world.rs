//! The simulated world: every live thing of a mission, advanced in fixed ticks.
//! Integer-only and order-stable: the same mission always gives the same state
//! sequence (`World::hash`).
//!
//! This file holds the data and the lookups; behaviour lives in `people`.
//! What is left out is listed in docs/FORMATS.md.

use crate::edition::Edition;
use crate::minds::Brain;
use crate::orders::Player;
use crate::people::notice::Notable;
use crate::{
    grid::{cell_of, Grid},
    rng::Rng,
    surface::{Surface, Vehicles},
    tables::SIN,
    thing::{flag, kind, Body, Ped, Thing},
};
use std::collections::HashMap;
use syn_formats::{
    anim::AnimSet,
    game::{Mission, Scenario, Table, GRID_DIM},
    map::Map,
    Error,
};

/// The globals the original's movement code works in: the position being tried
/// for the person in hand (0x60B28, 0x60B2A, 0x60B2C) and the height change of
/// the last step test (0x5E128).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub dz: i16,
}

/// The wind (0x9BC70..0x9BC7B, inside the mission buffer): smoke drifts with it.
/// Set at mission start by 0x25232, turned a little every tick by 0x292D0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wind {
    pub x: i16,       // 0x9BC70
    pub y: i16,       // 0x9BC72
    pub strength: u8, // 0x9BC77
    pub heading: u8,  // 0x9BC78
}

impl Wind {
    /// 0x25232: strength 16, heading 16.
    pub fn at_start() -> Self {
        let mut w = Wind {
            x: 0,
            y: 0,
            strength: 0x10,
            heading: 0x10,
        };
        w.blow();
        w
    }

    fn blow(&mut self) {
        let part = |h: u8| ((SIN[h as usize] as i32 * self.strength as i32) >> 8) as i16;
        (self.x, self.y) = (part(self.heading), part(self.heading.wrapping_add(64)));
    }
}

/// Appends the effects table, all free, and returns where it is.
#[cfg(test)]
fn add_effects(things: &mut Vec<Thing>) -> std::ops::Range<usize> {
    let start = things.len();
    things.extend((0..Table::Effects.layout().1).map(Thing::free_effect));
    start..things.len()
}

/// Appends the mission's effects table and returns where it is. In a mission
/// file every record is free and zero; a copy of the running game's buffer
/// has effects in use, and its free records still hold what their last users
/// left (0x253F0 keeps state, count and maker).
fn effects_of(things: &mut Vec<Thing>, mission: &Mission) -> std::ops::Range<usize> {
    let start = things.len();
    things.extend(mission.effects.iter().map(|rec| {
        let id = syn_formats::game::Ref {
            table: Table::Effects,
            index: rec.index,
        };
        Thing {
            freed: rec.type_byte == 0,
            ..Thing::from_record(rec, id, Mission::pointer_of(id))
        }
    }));
    start..things.len()
}

/// One entry of the frame table as 0x29290 uses it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameLink {
    pub next: u16,
    /// Byte +5 bit 0: the routine reports it after stepping onto the frame.
    pub last: bool,
}

#[derive(Clone)]
pub struct World {
    /// Which game's program this is run by.
    pub(crate) edition: Edition,
    pub tick: u64,
    pub rng: Rng,
    /// Every live record: people first, in table order (the order the original updates them in).
    pub things: Vec<Thing>,
    pub(crate) people: usize,
    /// Vehicles follow the people in `things`: indices people..people + cars.
    pub(crate) cars: usize,
    /// Where the weapons are in `things`.
    /// Where the statics are in `things`.
    pub(crate) statics: std::ops::Range<usize>,
    pub(crate) weapons: std::ops::Range<usize>,
    /// The 256 effect records, live or free, at the end of `things`.
    pub(crate) effects: std::ops::Range<usize>,
    pub(crate) wind: Wind,
    /// Times the area hit needed the leader (+0x20) of a shot's maker that is
    /// not a live person; the original reads whatever record the pointer hits.
    pub(crate) stray_makers: u32,
    by_ptr: HashMap<u16, u32>,
    pub(crate) grid: Grid,
    pub surface: Surface,
    pub(crate) scenarios: Vec<Scenario>,
    pub(crate) anim_first: Vec<u16>,
    pub(crate) frames: Vec<FrameLink>,
    pub(crate) g: Work,
    /// 0x55300: cleared at the start of each tick's people loop; set by the
    /// first walker that runs the avoidance routine, which the rest then skip.
    pub(crate) avoided: bool,
    /// 0x5E12C: set by a state handler that has chosen the person's animation
    /// itself; the choice at the end of that person's update is then skipped.
    pub(crate) keep_animation: bool,
    /// What the handler of the person being updated left in ax, for the one
    /// place the original goes on to use it: the animation of state 0x2A.
    /// The handler of 0x2A leaves the state (0x2A); the scenario step that
    /// starts it leaves 9, or +0x28 when the step was the last of its chain.
    pub(crate) left_in_ax: u16,
    /// The world map and the date (`calendar`): not in a mission file, so
    /// `None` until it is given.
    pub calendar: Option<crate::calendar::Calendar>,
    /// What the debriefing tells of the mission (`tallies`).
    pub tallies: crate::tallies::Tallies,
    /// The mission's outcome and the clock it ends by (`ending`).
    pub ending: crate::ending::Ending,
    /// The line of words under the agents.
    pub words: crate::words::Words,
    /// 0x80000, 0x80002: the view, the screen's place on the map (`view`).
    /// Whoever moves it keeps it here: the tick's sounds ask where the
    /// screen is (0x10360).
    pub view: (i16, i16),
    /// The samples asked for and playing, and the tune (`sound`).
    pub sounds: crate::sound::Sounds,
    /// 0x9BE32: the view's limits — least x, least y, greatest x, greatest
    /// y (the four words after the map's number in the mission file).
    pub view_limits: [i16; 4],
    /// 0x60674, count 0x60AE8: the people worth noticing, listed during a
    /// tick for the start of the next (see `people::notice`). Not part of
    /// the mission buffer.
    pub(crate) noticed: Vec<Notable>,
    /// 0x8010A, the second word of a mission file: the people record
    /// 0x31830 looks at next.
    pub(crate) watch: u16,
    /// 0x8010C, the third: the passes of the mission so far. The player's
    /// hand counts them (`command`); only *American Revolt* looks at them.
    pub(crate) passes: u16,
    /// 0x55302: ticks until the police warning may sound again.
    pub(crate) hush: u8,
    /// AR 0x63E6C: passes until a blast is heard again.
    pub(crate) quiet_blasts: u16,
    /// AR 0x761C9, +0x15 of the local player's order record: the money as
    /// the pass began, or 0 (see `orders`).
    pub(crate) purse: u32,
    /// +2 of the first person's record as it was when it was given up
    /// (`place_of`).
    before_first: i16,
    /// The mission's start-up bytes (see `Mission::start`).
    pub(crate) start: [u8; 8],
    /// What lies behind the people's table, as people (see `Mission::past_people`).
    pub(crate) past_people: Vec<bool>,
    /// What orders need of the eight player records (see `orders`). A new
    /// game has player k's first people record at 8k; start-up moves a
    /// computer player's to its first agent.
    pub players: Vec<Player>,
    /// The computer players' side of things (see `minds`).
    pub(crate) brain: Brain,
    /// A network game (`network`; AR 0x762A7).
    pub network: Option<crate::network::Network>,
    /// The campaign's mission played by several with one team (`together`).
    pub together: Option<crate::together::Together>,
    /// The orders of the hand here that all have yet to carry out (`ahead`). Each machine's own:
    /// nothing in the mission goes by it.
    pub(crate) ahead: crate::ahead::Ahead,
}

/// The pointers of the first people record and the first weapon record.
pub(crate) const FIRST_PERSON: u16 = 2;

/// What is read of a thing by its pointer (`World::seen_at`).
pub(crate) struct Seen {
    pub at: (i16, i16, i16),
    pub flags: u16,
    pub car: bool,
    pub state: u8,
    /// Of a person: the vehicle (+0x24) and the kind (+0x1C, its low byte).
    pub person: Option<(u16, u8)>,
}

/// People record `n` as a pointer. The original reaches records by number
/// with plain arithmetic, so `n` may lie outside the table; the pointer then
/// names whatever is there (16 bits, as the original keeps pointers).
pub(crate) fn person_ptr(n: i32) -> u16 {
    (FIRST_PERSON as i32 + 92 * n) as u16
}
pub(crate) const FIRST_WEAPON: u16 = 38242;

/// Surface type 16 asks the grid for a vehicle in state 5, 6, 9 or 10.
pub(crate) struct Parked<'a> {
    grid: &'a Grid,
    things: &'a [Thing],
}

impl Vehicles for Parked<'_> {
    fn parked_on(&self, cell: usize) -> bool {
        self.grid.at(cell).iter().any(|&i| {
            let t = &self.things[i as usize];
            matches!(t.body, Body::Car(_)) && matches!(t.state, 5 | 6 | 9 | 10)
        })
    }
}

/// The run of one table's records in a list of things (they are contiguous: table order).
fn run_of(things: &[Thing], is: impl Fn(&Thing) -> bool) -> std::ops::Range<usize> {
    let start = things.iter().position(&is).unwrap_or(things.len());
    start..start + things[start..].iter().take_while(|t| is(t)).count()
}

fn weapon_range(things: &[Thing]) -> std::ops::Range<usize> {
    run_of(things, |t| matches!(t.body, Body::Weapon(_)))
}

fn static_range(things: &[Thing]) -> std::ops::Range<usize> {
    run_of(things, |t| matches!(t.body, Body::Static(_)))
}

impl World {
    pub fn new(
        edition: Edition,
        mission: &Mission,
        map: Map,
        col: &[u8],
        anims: &AnimSet,
    ) -> Result<Self, Error> {
        let surface = Surface::new(edition, map, col)?;
        // People, vehicles and statics: the records in use, in table order. Weapons:
        // the whole table, free records too — mission start-up and (later) picking
        // up and dropping take and give back records. Effects likewise.
        let from_file = |id| Thing::from_record(mission.get(id), id, Mission::pointer_of(id));
        let live = mission.live();
        let mut things: Vec<Thing> = live
            .iter()
            .filter(|id| id.table != Table::Weapons)
            .map(|&id| from_file(id))
            .collect();
        things.extend((0..Table::Weapons.layout().1).map(|index| {
            let id = syn_formats::game::Ref {
                table: Table::Weapons,
                index,
            };
            // A free one as it was left: a hand can still hold it.
            Thing {
                freed: !mission.get(id).is_live(),
                ..from_file(id)
            }
        }));
        let people = things
            .iter()
            .take_while(|t| t.id.table == Table::People)
            .count();
        let cars = things
            .iter()
            .filter(|t| matches!(t.body, Body::Car(_)))
            .count();
        let weapons = weapon_range(&things);
        let statics = static_range(&things);
        let effects = effects_of(&mut things, mission);
        let by_ptr: HashMap<u16, u32> = things
            .iter()
            .enumerate()
            .map(|(i, t)| (t.ptr, i as u32))
            .collect();
        let mut grid = Grid::default();
        for y in 0..GRID_DIM {
            for x in 0..GRID_DIM {
                for r in mission.cell(x, y)? {
                    // Entries that point at dead records are left out.
                    match by_ptr.get(&Mission::pointer_of(r)) {
                        Some(&i) if !things[i as usize].freed => {
                            grid.push_back(y * GRID_DIM + x, i)
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(World {
            edition,
            tick: 0,
            rng: Rng(u16::from_le_bytes([mission.header[0], mission.header[1]])),
            things,
            people,
            cars,
            statics,
            weapons,
            effects,
            wind: Wind::at_start(),
            stray_makers: 0,
            by_ptr,
            grid,
            surface,
            network: None,
            together: None,
            ahead: Default::default(),
            scenarios: mission.scenarios.clone(),
            anim_first: anims.anims.clone(),
            frames: anims
                .frames
                .iter()
                .map(|f| FrameLink {
                    next: f.next,
                    last: f.flags & 0x0100 != 0,
                })
                .collect(),
            g: Work::default(),
            avoided: false,
            calendar: None,
            ending: crate::ending::Ending::default(),
            tallies: Default::default(),
            words: crate::words::Words::default(),
            view_limits: mission.map_info.bounds.map(|b| b as i16),
            view: (0, 0),
            sounds: Default::default(),
            noticed: Vec::new(),
            watch: u16::from_le_bytes([mission.header[2], mission.header[3]]),
            passes: u16::from_le_bytes([mission.header[4], mission.header[5]]),
            hush: 0,
            quiet_blasts: 0,
            purse: 0,
            before_first: 0,
            keep_animation: false,
            start: mission.start,
            past_people: mission.past_people.clone(),
            left_in_ax: 0,
            brain: Brain::new(mission.scripts.clone(), mission.aims.clone()),
            players: (0..8)
                .map(|k| Player {
                    first: 8 * k,
                    selected: 0,
                })
                .collect(),
        })
    }

    /// Advance the world by one tick, in the order of MAIN.EXE 0x29250.
    pub fn tick(&mut self) {
        self.tick += 1;
        self.turn_wind();
        self.update_people();
        self.update_weapons();
        self.update_effects();
        self.update_statics();
        self.update_vehicles();
    }

    /// 0x292D0, first in the tick: the wind's heading moves by -2..=6 and its
    /// x and y parts are worked out again.
    pub(crate) fn turn_wind(&mut self) {
        let turn = self.rng.below(9) as u8;
        self.wind.heading = self.wind.heading.wrapping_add(turn).wrapping_sub(2);
        self.wind.blow();
    }

    /// Where the thing a pointer names is, what its flags are, and whether it is
    /// a vehicle. Pointer 0 names none; the original reads on all the same,
    /// two bytes before the first person's record: for x that one's +2, which
    /// is the thing before it in its tile's list (0 at the head); for y, z and
    /// the flags its x, y and z — so that at the height of a street "nobody"
    /// is down (bit 8 of z); for the type and the state its +0x16, whoever hit
    /// it last; for the kind and the vehicle its facing and its next rider.
    pub(crate) fn seen_at(&self, ptr: u16) -> Option<Seen> {
        if ptr != 0 {
            // A record given up keeps all but its type (0x29270).
            let t = &self.things[self.index_of(ptr)?];
            return Some(Seen {
                at: (t.x, t.y, t.z),
                flags: t.flags,
                car: matches!(t.body, Body::Car(_)) && !t.freed,
                state: t.state,
                person: t.ped().map(|p| (p.vehicle, p.kind as u8)),
            });
        }
        let first = self.index_of(FIRST_PERSON)?;
        let t = &self.things[first];
        let p = t.ped()?;
        let before = match t.flags & flag::LINKED {
            0 => self.before_first,
            _ => {
                let list = self.grid.at(cell_of(t.x, t.y));
                let at = list.iter().position(|&n| n as usize == first)?;
                let before = at.checked_sub(1);
                before.map_or(0, |n| self.things[list[n] as usize].ptr as i16)
            }
        };
        Some(Seen {
            at: (before, t.x, t.y),
            flags: t.z as u16,
            car: p.attacker & 0xFF == 2,
            state: (p.attacker >> 8) as u8,
            person: Some((p.next_rider, t.facing)),
        })
    }

    /// Its x and y alone.
    pub(crate) fn place_of(&self, ptr: u16) -> Option<(i16, i16)> {
        self.seen_at(ptr).map(|s| (s.at.0, s.at.1))
    }

    /// 0x29270: give a record up — out of its tile list (0x29660), type byte 0.
    pub(crate) fn free(&mut self, j: usize) {
        if self.things[j].ptr == FIRST_PERSON {
            self.before_first = self.place_of(0).map_or(self.before_first, |p| p.0);
        }
        let t = &mut self.things[j];
        if t.flags & flag::LINKED != 0 {
            self.grid.unlink(cell_of(t.x, t.y), j as u32);
            t.flags &= !flag::LINKED;
        }
        t.freed = true;
    }

    /// The players' rosters, for a world not begun by `begin_mission`.
    pub fn set_rosters(&mut self, rosters: [[crate::newgame::Recruit; 18]; 8]) {
        self.brain.rosters = rosters;
    }

    pub fn edition(&self) -> Edition {
        self.edition
    }

    /// A hand-made world of the other game's.
    #[cfg(test)]
    pub(crate) fn set_edition(&mut self, edition: Edition) {
        self.edition = edition;
        self.surface.low_barriers = edition.revolt();
    }

    pub fn set_wind(&mut self, wind: Wind) {
        self.wind = wind;
    }

    pub fn wind(&self) -> Wind {
        self.wind
    }

    /// See the field: 0 in every run so far.
    pub fn stray_makers(&self) -> u32 {
        self.stray_makers
    }

    pub fn surface(&self) -> &Surface {
        &self.surface
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Index in `things` of people record `n`, if that record is in use.
    /// (The original reaches people by record number in many places and
    /// reads whatever is there; a record not in use has no thing here.)
    pub(crate) fn person(&self, n: usize) -> Option<usize> {
        let ptr = u16::try_from(n.checked_mul(92)?.checked_add(FIRST_PERSON as usize)?).ok()?;
        self.index_of(ptr)
            .filter(|&i| !self.things[i].freed && self.things[i].ped().is_some())
    }

    /// The local player's four people records (player record +0xB5), as
    /// indices of things. A record the mission does not use has no thing and
    /// gives `usize::MAX`, which the two tests below read as an empty record:
    /// not in the team, not down.
    pub fn team(&self) -> impl Iterator<Item = usize> + '_ {
        let first = self.players[self.ending.local].first as i32;
        (0..4).map(move |k| self.index_of(person_ptr(first + k)).unwrap_or(usize::MAX))
    }

    /// Kind bit 10: put into the mission as one of a player's agents.
    pub(crate) fn in_team(&self, i: usize) -> bool {
        self.things
            .get(i)
            .and_then(|t| t.ped())
            .is_some_and(|p| p.kind & kind::IN_TEAM != 0)
    }

    pub(crate) fn is_down(&self, i: usize) -> bool {
        self.things
            .get(i)
            .is_some_and(|t| t.flags & flag::DOWN != 0)
    }

    /// Index in `things` of the record a 16-bit pointer names, in use or not.
    pub fn index_of(&self, ptr: u16) -> Option<usize> {
        self.by_ptr.get(&ptr).map(|&i| i as usize)
    }

    /// The thing a 16-bit pointer names, if its record is in use.
    pub fn thing_at(&self, ptr: u16) -> Option<&Thing> {
        self.index_of(ptr)
            .map(|i| &self.things[i])
            .filter(|t| !t.freed)
    }

    /// Things whose flag word says they are in a tile list but which are not
    /// in the list of the cell their own position gives (0 in all shipped data).
    pub fn grid_mismatches(&self) -> usize {
        self.things
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                let listed = self.grid.at(cell_of(t.x, t.y)).contains(&(*i as u32));
                listed != (t.flags & flag::LINKED != 0)
            })
            .count()
    }

    pub(crate) fn parked(&self) -> Parked<'_> {
        Parked {
            grid: &self.grid,
            things: &self.things,
        }
    }

    /// The person at index `i`. Only the people loop calls this, with indices below `people`.
    pub(crate) fn ped(&self, i: usize) -> &Ped {
        match &self.things[i].body {
            Body::Ped(p) => p,
            _ => unreachable!("thing {i} is not a person"),
        }
    }

    pub(crate) fn ped_mut(&mut self, i: usize) -> &mut Ped {
        match &mut self.things[i].body {
            Body::Ped(p) => p,
            _ => unreachable!("thing {i} is not a person"),
        }
    }

    /// A small hand-made world for unit tests: a flat map whose ground tile at
    /// tile (x, y) has the surface type `kind_at` gives, and the given things,
    /// linked into the grid at their positions. People must come first.
    #[cfg(test)]
    pub(crate) fn synthetic(kind_at: impl Fn(usize, usize) -> u8, mut things: Vec<Thing>) -> Self {
        let live = things.len();
        let effects = add_effects(&mut things);
        let (sx, sy, sz) = (128, 96, 12);
        let mut tiles = vec![0u8; sx * sy * sz];
        for y in 0..sy {
            for x in 0..sx {
                // Tile id = surface type + 1, so id 0 stays empty.
                tiles[(y * sx + x) * sz] = kind_at(x, y) + 1;
            }
        }
        let mut col = [0u8; 256];
        (1..=17).for_each(|id| col[id] = id as u8 - 1);
        let map = Map::of_columns((sx, sy, sz), tiles);
        let mut grid = Grid::default();
        for (i, t) in things.iter_mut().enumerate().take(live) {
            t.flags |= flag::LINKED;
            grid.push_back(cell_of(t.x, t.y), i as u32);
        }
        World {
            edition: Default::default(),
            tick: 0,
            rng: Rng(0),
            people: things.iter().take_while(|t| t.ped().is_some()).count(),
            cars: things
                .iter()
                .filter(|t| matches!(t.body, Body::Car(_)))
                .count(),
            statics: static_range(&things),
            weapons: weapon_range(&things),
            effects,
            wind: Wind::at_start(),
            stray_makers: 0,
            by_ptr: things
                .iter()
                .enumerate()
                .map(|(i, t)| (t.ptr, i as u32))
                .collect(),
            things,
            grid,
            surface: Surface::new(Edition::Syndicate, map, &col).unwrap(),
            network: None,
            together: None,
            ahead: Default::default(),
            scenarios: Vec::new(),
            anim_first: Vec::new(),
            // One frame that follows itself, flagged as an animation's last.
            frames: vec![FrameLink {
                next: 0,
                last: true,
            }],
            g: Work::default(),
            avoided: false,
            calendar: None,
            ending: crate::ending::Ending::default(),
            tallies: Default::default(),
            words: crate::words::Words::default(),
            // No limits to speak of.
            view_limits: [0, 0, 254, 254],
            view: (0, 0),
            sounds: Default::default(),
            noticed: Vec::new(),
            watch: 0,
            passes: 0,
            hush: 0,
            quiet_blasts: 0,
            purse: 0,
            before_first: 0,
            keep_animation: false,
            start: [0; 8],
            past_people: Vec::new(),
            left_in_ax: 0,
            brain: Brain::new(vec![[0; 15]; 128], vec![[0; 14]; 8]),
            players: (0..8)
                .map(|k| Player {
                    first: 8 * k,
                    selected: 0,
                })
                .collect(),
        }
    }
}
