//! GAMExx.DAT — mission state (after RNC unpack). 116010 bytes in every file.
//!
//! Layout confirmed against MAIN.EXE, which loads the file at 0x80108 and turns
//! every stored pointer p into an address with `p + 0x8810E`, i.e. file offset
//! `BASE + p` with BASE = 0x8006. Pointer 0 is null.
//!
//! | file offset | pointer | content                                             |
//! |-------------|---------|-----------------------------------------------------|
//! | 0x0000      |         | 6-byte header (meaning open)                        |
//! | 0x0006      |         | 128x128 u16 grid: first thing on each tile          |
//! | 0x8006      | 0       | null slot (2 bytes)                                 |
//! | 0x8008      | 2       | people   256 x 92                                   |
//! |             | 23554   | cars      64 x 42                                   |
//! |             | 26242   | statics  400 x 30                                   |
//! |             | 38242   | weapons  512 x 36                                   |
//! |             | 56674   | effects  256 x 30 (runtime only; zero in all files) |
//! | 0x17B68     |         | scenarios 2048 x 8                                  |
//! |             |         | 448 bytes misc (open)                               |
//! | 0x1BD28     |         | map info, 14 bytes                                  |
//! | 0x1BD36     |         | objectives, 14 bytes each, type 0 terminates        |
//!
//! Every tile's things form a doubly linked list: the grid holds the first
//! thing, +0 is the next, +2 the previous. Walking +0 from the grid reaches
//! every live thing in all 60 missions exactly once (16,653 things).
//! Grid rows 96..128 (below the 128x96 maps) hold 84 stale entries.
//!
//! Thing header (all tables): +0 next, +2 prev, +4/+6 x/y (256 per tile),
//! +8 z (128 per map layer), +0xA location, +0xE base animation, +0x10 frame,
//! +0x12 animation, +0x18 type, +0x19 state, +0x1A facing.

use crate::Error;

pub const FILE_LEN: usize = 116_010;
pub const BASE: usize = 0x8006;
pub const GRID_OFF: usize = 6;
pub const GRID_DIM: usize = 128;
pub const MAP_ROWS: usize = 96;
pub const LOC_HELD: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Table {
    People,
    Cars,
    Statics,
    Weapons,
    /// Shots, fire and blasts. Made while the game runs: the table is empty in
    /// every mission file and is not read from them.
    Effects,
}

impl Table {
    /// The tables read from a mission file.
    pub const ALL: [Table; 4] = [Table::People, Table::Cars, Table::Statics, Table::Weapons];
    /// (rel start, count, stride)
    pub const fn layout(self) -> (usize, usize, usize) {
        match self {
            Table::People => (2, 256, 92),
            Table::Cars => (23_554, 64, 42),
            Table::Statics => (26_242, 400, 30),
            Table::Weapons => (38_242, 512, 36),
            Table::Effects => (56_674, 256, 30),
        }
    }
    /// Value of the type byte (+0x18) used by live records of this table.
    pub const fn type_byte(self) -> u8 {
        match self {
            Table::People => 1,
            Table::Cars => 2,
            Table::Effects => 3,
            Table::Weapons => 4,
            Table::Statics => 5,
        }
    }
}

pub const SCENARIO_REL: usize = 64_354;
pub const SCENARIO_COUNT: usize = 2048;
pub const MAPINFO_REL: usize = 81_186;
pub const OBJECTIVES_REL: usize = 81_200;
/// Seven fit before the start-up bytes at 0x1BDA2.
pub const OBJECTIVE_MAX: usize = 7;
pub const START_AT: usize = 0x1BDA2;

/// A reference to a record, decoded from a rel pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ref {
    pub table: Table,
    pub index: usize,
}

/// Resolve a rel pointer to a record start. Returns None for 0 or for
/// pointers that do not hit the start of a record in one of the four tables.
pub fn resolve(rel: u16) -> Option<Ref> {
    resolve_in(rel, &Table::ALL)
}

/// The same with the effects table: a tile list of the running game (a copy
/// of its mission buffer) holds effects too.
pub fn resolve_any(rel: u16) -> Option<Ref> {
    const WITH_EFFECTS: [Table; 5] = [
        Table::People,
        Table::Cars,
        Table::Statics,
        Table::Weapons,
        Table::Effects,
    ];
    resolve_in(rel, &WITH_EFFECTS)
}

fn resolve_in(rel: u16, tables: &[Table]) -> Option<Ref> {
    let rel = rel as usize;
    tables.iter().copied().find_map(|t| {
        let (s, n, w) = t.layout();
        (rel >= s && rel < s + n * w && (rel - s).is_multiple_of(w)).then(|| Ref {
            table: t,
            index: (rel - s) / w,
        })
    })
}

/// 8.8 fixed-point world position: high byte = tile, low byte = sub-tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
    pub z: u16,
}

impl Pos {
    pub fn tile(self) -> (u8, u8, u8) {
        (
            (self.x >> 8) as u8,
            (self.y >> 8) as u8,
            (self.z >> 8) as u8,
        )
    }
}

/// Fields common to all four thing tables.
#[derive(Debug, Clone)]
pub struct Thing {
    pub table: Table,
    pub index: usize,
    /// +0 / +2: next and previous thing on the same tile (pointers, 0 = none).
    pub next: u16,
    pub prev: u16,
    /// +4 / +6 / +8
    pub pos: Pos,
    /// +0x18: 1 person, 2 car, 4 weapon, 5 static. 0 = free slot.
    pub type_byte: u8,
    /// +0x19: current state. For people this indexes the 45-entry state table
    /// in MAIN.EXE (0 idle, 1 fetch next scenario step, 3 walk to target,
    /// 0x1D wander, 0x28 wait at a trigger zone, ...).
    pub state: u8,
    /// +0x1A: 256 per turn, 0 = +y, 64 = +x (the game's own sine table).
    pub facing: u8,
    /// The whole record.
    pub raw: Vec<u8>,
}

impl Thing {
    /// +0xA: where the thing is. 4 = standing on the map (all tables). 5 = held:
    /// a person riding in a vehicle (all 112 have +0x24 pointing at a car at their
    /// exact x/y); a weapon being carried (lead: 1,894 of 2,110 have +0x1E pointing
    /// at a person at the same x/y). People 12/13, cars 12, statics 6/7: open.
    pub fn location(&self) -> u8 {
        self.raw[0x0A]
    }
    /// +0xE: base animation of this thing's appearance. Verified on all 7,950
    /// people in a stand/walk pose: current anim = base + dir (standing) or
    /// base + 8 + dir (walking), dir = ((facing + 16) >> 5) & 7.
    pub fn base_anim(&self) -> u16 {
        u16le(&self.raw, 0x0E)
    }
    /// +0x10: frame currently shown (index into HFRA). 0 = not drawn.
    pub fn current_frame(&self) -> u16 {
        u16le(&self.raw, 0x10)
    }
    /// +0x12: animation currently playing (index into HSTA). 0xFFFF on carried weapons.
    /// Verified: for all 8311 live people the frame lies on this animation's loop.
    pub fn current_anim(&self) -> u16 {
        u16le(&self.raw, 0x12)
    }
    pub fn is_live(&self) -> bool {
        self.type_byte == self.table.type_byte()
    }
}

/// Person-only fields (offsets verified as pointers/flag sets across all missions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedKind {
    Civilian,
    Agent,
    Police,
    Guard,
    Criminal,
    Other(u8),
}

impl PedKind {
    /// +0x1C. Only 1, 2, 4, 8, 16 occur in the shipped data. Names are leads,
    /// except Agent: slots 0..8 are kind 2 in every mission.
    pub fn from_byte(b: u8) -> Self {
        match b {
            1 => PedKind::Civilian,
            2 => PedKind::Agent,
            4 => PedKind::Police,
            8 => PedKind::Guard,
            16 => PedKind::Criminal,
            o => PedKind::Other(o),
        }
    }
}

impl Thing {
    pub fn ped_kind(&self) -> Option<PedKind> {
        (self.table == Table::People).then(|| PedKind::from_byte(self.raw[0x1C]))
    }
    /// People +0x26: the scenario step to fetch next; +0x28: where the chain
    /// restarts when a step's `next` is 0 (so every chain loops). Both are byte
    /// offsets into the scenario table, 0 = none. From MAIN.EXE 0x31FC0.
    pub fn scenario_next(&self) -> Option<u16> {
        (self.table == Table::People)
            .then(|| u16le(&self.raw, 0x26))
            .filter(|&v| v != 0)
    }
    pub fn scenario_loop(&self) -> Option<u16> {
        (self.table == Table::People)
            .then(|| u16le(&self.raw, 0x28))
            .filter(|&v| v != 0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Scenario {
    /// Byte offset of the next scenario, relative to the scenario table (multiple of 8; 0 = end).
    pub next: u16,
    /// Raw pointer of the object this step refers to (0 = none).
    pub object_ptr: u16,
    /// Object this step refers to, if any.
    pub object: Option<Ref>,
    /// Bytes 4..8: x, y (half-tile units — verified: 186/324 walkers start
    /// exactly on their first step), z (units open), step type (1..=11 seen).
    pub b: [u8; 4],
}

impl Scenario {
    /// Step position in tiles (x, y); z left raw until confirmed.
    pub fn tile_xy(&self) -> (f32, f32) {
        (self.b[0] as f32 / 2.0, self.b[1] as f32 / 2.0)
    }
    pub fn step_type(&self) -> u8 {
        self.b[3]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MapInfo {
    pub map: u16,
    /// The view's limits (MAIN.EXE 0x1E300, 0x1E400): least x, least y,
    /// greatest x, greatest y of the screen's place, in units of 16 pixels.
    pub bounds: [u16; 4],
}

impl MapInfo {
    /// The map's file. (0x2533C: a mission that names map 0 gets map 1.)
    pub fn file(&self) -> String {
        format!("MAP{:02}.DAT", self.map.max(1))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Objective {
    pub kind: u16,
    /// Target object for kinds 1/2/3 (people), 5 (weapons), 14/15 (cars).
    pub target: Option<Ref>,
    /// For kind 16 (and some others): bytes 4..14, holding an 8.8 position at 4..10.
    pub pos: Option<Pos>,
    pub raw: [u8; 14],
}

#[derive(Debug, Clone)]
pub struct Mission {
    pub header: [u8; 6],
    /// Grid heads, row-major: grid[y * 128 + x].
    pub grid: Vec<u16>,
    pub people: Vec<Thing>,
    pub cars: Vec<Thing>,
    pub statics: Vec<Thing>,
    pub weapons: Vec<Thing>,
    /// Made while the game runs: all free in the 60 mission files, in use in a
    /// copy of the running game's buffer.
    pub effects: Vec<Thing>,
    pub scenarios: Vec<Scenario>,
    pub map_info: MapInfo,
    pub objectives: Vec<Objective>,
    /// The eight bytes at file offset 0x1BDA2 (MAIN.EXE 0x9BEAA), read when the
    /// mission starts: number of players, agents per computer player, the
    /// period of their routine, the computer agents' upgrade level (0..=3),
    /// whether they carry a type-0x0C weapon, whether they carry a type-1
    /// weapon, whom they attack (bits, see `minds`), and the weapon type they are
    /// given (0 = the best the player has researched). The third byte is how
    /// many passes of the main loop lie between two steps of their routine.
    pub start: [u8; 8],
    /// Of the places a people record would be at behind the table's 256, from the
    /// first to the buffer's end: whether what is at its kind byte (+0x1C) has the
    /// bit of an agent. The original's start-up looks there (0x15693).
    pub past_people: Vec<bool>,
    /// 0x1BDAA, to the end of the file: 128 records of 15 bytes that the
    /// computer players' routine works through (see `syn-engine`, `minds`).
    pub scripts: Vec<[u8; 15]>,
    /// 0x1BD32: the objectives as the computer players' routine reads them —
    /// eight records of 14 bytes, each beginning 4 bytes before the kind word
    /// (a status the game sets when the objective is met).
    pub aims: Vec<[u8; 14]>,
}

fn u16le(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

impl Mission {
    pub fn parse(d: &[u8]) -> Result<Self, Error> {
        if d.len() != FILE_LEN {
            return Err(Error::Format(format!(
                "GAME file is {} bytes, want {FILE_LEN}",
                d.len()
            )));
        }
        let grid = (0..GRID_DIM * GRID_DIM)
            .map(|i| u16le(d, GRID_OFF + i * 2))
            .collect();
        let table = |t: Table| -> Vec<Thing> {
            let (s, n, w) = t.layout();
            (0..n)
                .map(|i| {
                    let a = BASE + s + i * w;
                    let r = &d[a..a + w];
                    Thing {
                        table: t,
                        index: i,
                        next: u16le(r, 0),
                        prev: u16le(r, 2),
                        pos: Pos {
                            x: u16le(r, 4),
                            y: u16le(r, 6),
                            z: u16le(r, 8),
                        },
                        type_byte: r[0x18],
                        state: r[0x19],
                        facing: r[0x1A],
                        raw: r.to_vec(),
                    }
                })
                .collect()
        };
        let scenarios = (0..SCENARIO_COUNT)
            .map(|i| {
                let a = BASE + SCENARIO_REL + i * 8;
                Scenario {
                    next: u16le(d, a),
                    object_ptr: u16le(d, a + 2),
                    object: resolve(u16le(d, a + 2)),
                    b: [d[a + 4], d[a + 5], d[a + 6], d[a + 7]],
                }
            })
            .collect();
        let mi = BASE + MAPINFO_REL;
        let map_info = MapInfo {
            map: u16le(d, mi),
            bounds: [
                u16le(d, mi + 2),
                u16le(d, mi + 4),
                u16le(d, mi + 6),
                u16le(d, mi + 8),
            ],
        };
        let mut objectives = Vec::new();
        for k in 0..OBJECTIVE_MAX {
            let a = BASE + OBJECTIVES_REL + k * 14;
            let kind = u16le(d, a);
            if kind == 0 {
                break;
            }
            let raw: [u8; 14] = d[a..a + 14].try_into().unwrap();
            let target = resolve(u16le(d, a + 2));
            let pos = (kind == 16).then(|| Pos {
                x: u16le(d, a + 4),
                y: u16le(d, a + 6),
                z: u16le(d, a + 8),
            });
            objectives.push(Objective {
                kind,
                target,
                pos,
                raw,
            });
        }
        Ok(Mission {
            header: d[..6].try_into().unwrap(),
            grid,
            people: table(Table::People),
            cars: table(Table::Cars),
            statics: table(Table::Statics),
            weapons: table(Table::Weapons),
            effects: table(Table::Effects),
            scenarios,
            map_info,
            start: d[START_AT..START_AT + 8].try_into().unwrap(),
            past_people: {
                let (first, count, size) = Table::People.layout();
                let behind = d.get(BASE + first + count * size + 0x1C..);
                let kinds = behind.unwrap_or_default().iter().step_by(size);
                kinds.map(|b| b & 2 != 0).collect()
            },
            aims: d[START_AT - 112..START_AT]
                .chunks_exact(14)
                .map(|c| c.try_into().unwrap())
                .collect(),
            scripts: d[START_AT + 8..START_AT + 8 + 128 * 15]
                .chunks_exact(15)
                .map(|c| c.try_into().unwrap())
                .collect(),
            objectives,
        })
    }

    pub fn get(&self, r: Ref) -> &Thing {
        match r.table {
            Table::People => &self.people[r.index],
            Table::Cars => &self.cars[r.index],
            Table::Statics => &self.statics[r.index],
            Table::Weapons => &self.weapons[r.index],
            Table::Effects => &self.effects[r.index],
        }
    }

    /// Things on tile (x, y), in list order from the grid. Errors on a bad link or cycle.
    pub fn cell(&self, x: usize, y: usize) -> Result<Vec<Ref>, Error> {
        let mut out = Vec::new();
        let mut p = self.grid[y * GRID_DIM + x];
        while p != 0 {
            let r = resolve_any(p)
                .ok_or_else(|| Error::Format(format!("tile ({x},{y}) bad pointer {p}")))?;
            if out.len() > 2048 {
                return Err(Error::Format(format!("tile ({x},{y}) list cycles")));
            }
            out.push(r);
            p = self.get(r).next;
        }
        Ok(out)
    }

    /// The pointer value that refers to a record.
    pub fn pointer_of(r: Ref) -> u16 {
        let (s, _, w) = r.table.layout();
        (s + r.index * w) as u16
    }

    /// Every live record, in table order (people, cars, statics, weapons).
    pub fn live(&self) -> Vec<Ref> {
        [&self.people, &self.cars, &self.statics, &self.weapons]
            .into_iter()
            .flat_map(|t| {
                t.iter().filter(|t| t.is_live()).map(|t| Ref {
                    table: t.table,
                    index: t.index,
                })
            })
            .collect()
    }

    /// Live things that stand on the map by themselves: everything except
    /// people riding in a vehicle.
    pub fn on_map(&self) -> Vec<Ref> {
        self.live()
            .into_iter()
            .filter(|&r| !(r.table == Table::People && self.get(r).location() == LOC_HELD))
            .collect()
    }

    /// Follow a scenario chain from a byte offset into the scenario table.
    pub fn scenario_chain(&self, start: u16) -> Result<Vec<usize>, Error> {
        let mut out = Vec::new();
        let mut v = start;
        while v != 0 {
            let i = v as usize / 8;
            if !v.is_multiple_of(8) || i >= SCENARIO_COUNT || out.contains(&i) {
                return Err(Error::Format(format!(
                    "bad scenario link {v} after {out:?}"
                )));
            }
            out.push(i);
            v = self.scenarios[i].next;
        }
        Ok(out)
    }
}
