//! What the engine keeps of each record of a mission: the fields ported code
//! reads or writes, under the offsets they have in the original records.

use syn_formats::game::{Mission, Ref, Table, Thing as Record};

/// Bits of the flag word at +0x0A, named after what the ported code does with them.
pub mod flag {
    /// Out of play: set on things held by another (riders, carried weapons),
    /// on the dead (saved bodies have it) and when state 0x21 ends.
    pub const OUT: u16 = 0x0001;
    /// In a tile list of the grid (0x29530 clears and sets it when relinking).
    pub const LINKED: u16 = 0x0004;
    /// Set when an event is taken, in the inactive state and on a lethal tile.
    pub const BUSY: u16 = 0x0008;
    /// Set together with BUSY by state 0x1A and by a lethal tile.
    pub const DOWN: u16 = 0x0100;
    /// A drop of more than 32 does not refuse a step (0x2FD20).
    pub const MAY_DROP: u16 = 0x0200;
    /// Set by the wander state; 0x30250 sends such a person back to wandering.
    pub const WANDERER: u16 = 0x1000;
    /// +0x0B bit 6, *American Revolt* alone: behind a clone shield (set by
    /// AR 0x3CABA, taken away again by AR 0x35794).
    pub const CLONE: u16 = 0x4000;
}

/// Bits of the person word at +0x1C.
pub mod kind {
    pub const AGENT: u16 = 0x0002;
    /// +0x1D bit 2: one of a player's agents that is in the mission (set by
    /// 0x24C80 when the team is put in).
    pub const IN_TEAM: u16 = 0x0400;
    /// +0x1D bit 3: set or cleared by the state dispatcher before each handler;
    /// while set, the step test treats roads as floor.
    pub const ROAD_WALKER: u16 = 0x0800;
    /// Either bit selects the agent branch of the speed routine (0x30180).
    pub const AGENT_SPEED: u16 = 0x1002;
}

/// Person states (+0x19) that have ported handlers, plus the ones they hand over to.
pub mod state {
    pub const IDLE: u8 = 0x00;
    pub const FETCH: u8 = 0x01;
    pub const WALK_2: u8 = 0x02;
    pub const WALK: u8 = 0x03;
    pub const FOLLOW_L: u8 = 0x0E;
    pub const FOLLOW_R: u8 = 0x0F;
    pub const INACTIVE: u8 = 0x1A;
    pub const NO_ANIM_CHOICE: u8 = 0x2A;
    pub const WANDER: u8 = 0x1D;
    pub const FOLLOW_LEADER: u8 = 0x1E;
    pub const GET_OUT: u8 = 0x07;
    pub const PASSENGER: u8 = 0x08;
    pub const LETHAL_TILE: u8 = 0x21;
    pub const KERB: u8 = 0x26;
    pub const DODGE: u8 = 0x27;
    pub const ZONE: u8 = 0x28;
    pub const PLATFORM: u8 = 0x29;
    pub const LAST: u8 = 0x2C;
}

/// Why a thing is no longer simulated. Every routine of the tick is ported;
/// what is left are the places where the original itself leaves the rails —
/// it follows a pointer into memory the engine does not model, uses a
/// register it never set, divides by zero or never returns. The engine stops
/// the thing there and says why, rather than make something up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A state whose entry in the dispatch table has no handler. (Not
    /// reached: every state up to 0x2C has one.)
    NoHandler(u8),
    /// The vehicle this person drives has stopped.
    VehicleStopped,
    /// The original divides by zero here (state 0x16 with a speed of 0).
    DivideByZero,
    /// A scenario pointer that is not a multiple of 8 or lies outside the table.
    ScenarioPointer(u16),
    /// A pointer that should name a record of a certain kind — an object
    /// (+0x2C), a holder, an attacker, a rider — and does not. The original
    /// reads or writes whatever lies there.
    Object(u16),
    /// The original uses a register it never set here (state 8 on the leading
    /// vehicle of a train: 0x32660 reads ecx).
    Uninitialised,
    /// The original never comes back from here (a loop whose end cannot be reached).
    Hang,
    /// A vehicle coupled (+0x20) to a pointer that is not a live record.
    Coupling(u16),
    /// The chain of carried weapons (+0x3A) reaches this pointer, which is not
    /// a live weapon of a type in the weight table.
    WeaponChain(u16),
    /// Tile lists beyond the grid's 128 rows (the original reads people
    /// records as list heads there).
    OffGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Simulated normally.
    Ok,
    Stopped(Why),
}

/// Person fields (92-byte record).
#[derive(Debug, Clone, Copy)]
pub struct Ped {
    pub event: u16,     // +0x0C
    pub base_anim: u16, // +0x0E
    /// My reading: 0x2FAE0 regenerates it up to 16 and a lethal tile sets it to -1.
    pub health: u16, // +0x14
    pub attacker: u16,  // +0x16: who dealt the last blow
    pub kind: u16,      // +0x1C
    pub dist_mark: u16, // +0x1E
    pub leader: u16,    // +0x20
    /// +0x22: the next person riding in the same vehicle.
    pub next_rider: u16,
    /// +0x24: the vehicle a driver is in — or, for a passenger, the rider before it.
    pub vehicle: u16, // +0x24
    pub next_step: u16, // +0x26
    pub loop_step: u16, // +0x28
    /// +0x2A: set by orders 0x12 / 0x13 (states 0x1F / 0x20).
    pub quarry: u16,
    pub object: u16,             // +0x2C
    pub target: (i16, i16, i16), // +0x2E, +0x30, +0x32
    /// +0x34, +0x36: where a driver last chose its way; it chooses again on a new tile.
    pub chose_at: (i16, i16),
    pub weapon: u16,  // +0x3A
    pub mods: u16,    // +0x3C
    pub counter: u16, // +0x42
    pub in_hand: u16, // +0x44: the weapon in hand
    /// +0x46: nonzero while firing; counts down one a tick.
    pub firing: u8,
    /// +0x47, +0x4B, +0x4F: three 4-byte level groups. The first one's `now`
    /// and `aim` (+0x48, +0x49) scale walking speed.
    pub levels: [Level; 3],
    pub clock: u8, // +0x53: tick counter of the agents' routine
    pub speed: u8, // +0x54
    pub base_speed: u8,
    /// +0x56: the person's own top speed, put back into +0x55 on getting out.
    pub own_speed: u8, // +0x55
    pub after: u8,        // +0x58
    pub turns_left: u8,   // +0x59
    pub wall_dir: u8,     // +0x5A
    pub saved_facing: u8, // +0x5B
    pub status: Status,
    /// Walk legs finished (engine statistic, not a game field).
    pub legs_done: u32,
}

/// One of an agent's three level groups, as 0x2F990 moves them: `now` creeps
/// toward `aim` (or toward 0x80 when all three agree), `lag` creeps toward
/// `aim`, and once `lag` has caught up `aim` and `lag` creep toward `now`.
/// A nonzero `forced` pins `now` to it and `aim` to it + 0x80.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub lag: u8,    // +0
    pub now: u8,    // +1
    pub aim: u8,    // +2
    pub forced: u8, // +3
}

impl Level {
    /// How far the group pulls a quantity of `n`: 0 at rest (`aim` = `now`),
    /// toward +n as `aim` rises to 255, toward -n as it falls to 0. The original
    /// has this sum once per group it is used for: 0x30120 (first group, walking
    /// speed) and 0x30060 (third group, the spread and reach of shots).
    pub fn pull(&self, n: i32) -> i32 {
        let (now, aim) = (self.now as i32, self.aim as i32);
        match aim - now {
            0 => 0,
            d if d < 0 => n * d / now,
            d => n * d / (255 - now),
        }
    }
}

/// Vehicle fields (42-byte record).
#[derive(Debug, Clone, Copy)]
pub struct Car {
    pub event: u16, // +0x0C: pending damage, as for people
    /// +0x0E: for trains (states 9..=0x0C) which of three bodies to show.
    pub variant: u16,
    /// +0x14: below zero the vehicle blows up; while burning it counts down.
    pub health: i16,
    pub attacker: u16, // +0x16: compared with the driver before damage is taken
    pub driver: u16,   // +0x1C
    /// +0x20: the thing this vehicle is coupled to. Each tick the vehicle loop
    /// (0x39890) puts a coupled vehicle at that thing's position plus the
    /// offsets in +0x22, +0x24, +0x26.
    pub follows: u16,
    pub offset: (i16, i16, i16), // +0x22, +0x24, +0x26
    pub top_speed: u8,           // +0x28: becomes its driver's +0x55
    pub heading: u8,             // +0x29: where the driver is steering
    pub status: Status,
}

/// Weapon fields (36-byte record). The type is the record's state byte.
#[derive(Debug, Clone, Copy)]
pub struct Weapon {
    pub event: u16,    // +0x0C
    pub attacker: u16, // +0x16: whose shot or blast last hit it
    pub owner: u16,    // +0x1E: the person carrying it
    /// +0x14: ammunition, charge or a timer, by type; below zero it is spent.
    pub ammo: i16,
    /// +0x20: the person holding it; the weapon follows that person about.
    pub holder: u16,
    pub beat: u8, // +0x22: counts 0..4; recharging happens on 0
    pub status: Status,
    pub next: u16, // +0x1C: next weapon carried by the same person
}

/// Static fields (30-byte record). The kind of object is the record's state byte.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub event: u16, // +0x0C
    /// +0x0E: for some kinds the animation to show, or which of a few looks it has.
    pub base_anim: u16,
    pub health: i16,   // +0x14: a shot takes one off
    pub attacker: u16, // +0x16: whose shot or blast last hit it
}

/// Effect fields (30-byte record): a shot, a fire, a blast, a puff of smoke.
/// What it is and how far along is the record's state byte.
#[derive(Debug, Clone, Copy)]
pub struct Effect {
    /// +0x14: a count — ticks left, steps of range, or ticks between frames, by state.
    pub count: i16,
    /// +0x1C: who made it. Not cleared when a record is taken again.
    pub owner: u16,
    pub status: Status,
}

#[derive(Debug, Clone, Copy)]
pub enum Body {
    Ped(Ped),
    Car(Car),
    Weapon(Weapon),
    Static(Prop),
    Effect(Effect),
}

#[derive(Debug, Clone, Copy)]
pub struct Thing {
    pub id: Ref,
    /// The 16-bit pointer other records use for this one.
    pub ptr: u16,
    pub x: i16,     // +0x04
    pub y: i16,     // +0x06
    pub z: i16,     // +0x08
    pub flags: u16, // +0x0A
    pub frame: u16, // +0x10
    pub anim: u16,  // +0x12
    pub state: u8,  // +0x19
    pub facing: u8, // +0x1A
    pub aim: u8,    // +0x1B: a weapon copies it from its holder; shots are given it
    /// The record has been given up (the original sets its type byte, +0x18, to 0).
    pub freed: bool,
    /// How many times it has been taken again since: whether it is still the same thing. (Not
    /// the original's; only `between` asks.)
    pub made: u16,
    pub body: Body,
}

fn word(r: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([r[o], r[o + 1]])
}

impl Thing {
    pub fn from_record(rec: &Record, id: Ref, ptr: u16) -> Self {
        let r = &rec.raw;
        let body = match id.table {
            Table::People => Body::Ped(Ped {
                event: word(r, 0x0C),
                base_anim: word(r, 0x0E),
                health: word(r, 0x14),
                attacker: word(r, 0x16),
                kind: word(r, 0x1C),
                dist_mark: word(r, 0x1E),
                leader: word(r, 0x20),
                next_rider: word(r, 0x22),
                vehicle: word(r, 0x24),
                next_step: word(r, 0x26),
                loop_step: word(r, 0x28),
                quarry: word(r, 0x2A),
                object: word(r, 0x2C),
                target: (
                    word(r, 0x2E) as i16,
                    word(r, 0x30) as i16,
                    word(r, 0x32) as i16,
                ),
                chose_at: (word(r, 0x34) as i16, word(r, 0x36) as i16),
                weapon: word(r, 0x3A),
                mods: word(r, 0x3C),
                counter: word(r, 0x42),
                in_hand: word(r, 0x44),
                firing: r[0x46],
                levels: [0x47, 0x4B, 0x4F].map(|o| Level {
                    lag: r[o],
                    now: r[o + 1],
                    aim: r[o + 2],
                    forced: r[o + 3],
                }),
                clock: r[0x53],
                speed: r[0x54],
                base_speed: r[0x55],
                own_speed: r[0x56],
                after: r[0x58],
                turns_left: r[0x59],
                wall_dir: r[0x5A],
                saved_facing: r[0x5B],
                status: Status::Ok,
                legs_done: 0,
            }),
            Table::Cars => Body::Car(Car {
                event: word(r, 0x0C),
                variant: word(r, 0x0E),
                health: word(r, 0x14) as i16,
                attacker: word(r, 0x16),
                driver: word(r, 0x1C),
                follows: word(r, 0x20),
                offset: (
                    word(r, 0x22) as i16,
                    word(r, 0x24) as i16,
                    word(r, 0x26) as i16,
                ),
                top_speed: r[0x28],
                heading: r[0x29],
                status: Status::Ok,
            }),
            Table::Weapons => Body::Weapon(Weapon {
                event: word(r, 0x0C),
                attacker: word(r, 0x16),
                owner: word(r, 0x1E),
                ammo: word(r, 0x14) as i16,
                holder: word(r, 0x20),
                beat: r[0x22],
                status: Status::Ok,
                next: word(r, 0x1C),
            }),
            Table::Statics => Body::Static(Prop {
                event: word(r, 0x0C),
                base_anim: word(r, 0x0E),
                health: word(r, 0x14) as i16,
                attacker: word(r, 0x16),
            }),
            Table::Effects => Body::Effect(Effect {
                count: word(r, 0x14) as i16,
                owner: word(r, 0x1C),
                status: Status::Ok,
            }),
        };
        Thing {
            id,
            ptr,
            x: word(r, 0x04) as i16,
            y: word(r, 0x06) as i16,
            z: word(r, 0x08) as i16,
            flags: word(r, 0x0A),
            frame: word(r, 0x10),
            anim: word(r, 0x12),
            state: r[0x19],
            facing: r[0x1A],
            aim: r[0x1B],
            freed: false,
            made: 0,
            body,
        }
    }

    /// Slot `index` of the effects table, free: all zero, as in every mission file.
    pub fn free_effect(index: usize) -> Self {
        let id = Ref {
            table: Table::Effects,
            index,
        };
        Thing {
            id,
            ptr: Mission::pointer_of(id),
            x: 0,
            y: 0,
            z: 0,
            flags: 0,
            frame: 0,
            anim: 0,
            state: 0,
            facing: 0,
            aim: 0,
            freed: true,
            made: 0,
            body: Body::Effect(Effect {
                count: 0,
                owner: 0,
                status: Status::Ok,
            }),
        }
    }

    pub fn ped(&self) -> Option<&Ped> {
        match &self.body {
            Body::Ped(p) => Some(p),
            _ => None,
        }
    }

    /// Tile x, tile y and map layer the thing stands on (for drawing order).
    pub fn tile(&self) -> (i32, i32, i32) {
        (
            self.x as i32 >> 8,
            self.y as i32 >> 8,
            (self.z as i32 - 1) >> 7,
        )
    }

    /// Held by another thing (a rider, a carried weapon): the low flag byte is
    /// exactly OUT | LINKED in all saved data.
    pub fn held(&self) -> bool {
        self.flags as u8 == (flag::OUT | flag::LINKED) as u8
    }

    /// Drawn at its own position. The original's draw rule is not decoded; this
    /// one (a sprite frame is set and the thing is not held) is the viewer's.
    pub fn visible(&self) -> bool {
        self.frame != 0 && !self.held() && !self.freed
    }
}
