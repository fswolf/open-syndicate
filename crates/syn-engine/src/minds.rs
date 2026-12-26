//! The computer players: MAIN.EXE 0x15B10, called once a pass of the main
//! loop, after the players' orders (0x25560) and before the tick (0x29250).
//! It thinks for every agent of every computer player and acts only through
//! the order routine (`orders`).
//!
//! Each agent has a record of 20 bytes at 0x5C368 + 20 x (8 x player + place)
//! — outside the mission buffer, so not in a saved mission:
//!
//! | at | what |
//! |---|---|
//! | +0 | the script record (0x9BEB2 + 15 x n) it is working on; 0xFF none |
//! | +1 | whom it attacks: start-up byte 6 (bits tested by 0x16260) |
//! | +2 | set when hit |
//! | +3 | state (below) |
//! | +4 | the state to go back to |
//! | +5 | set once the order of the present state has been given |
//! | +6 | an objective number |
//! | +7 | the player |
//! | +8, +9 | a count of steps, and the state before it began |
//! | +0xA | the person it is after |
//! | +0xC | the agent's own people record |
//! | +0x10 | something found for it (an address; 0 none) |
//!
//! Every pass, for an agent that is not down: its first weapon is refilled
//! to a quarter of a full load; it is made the player's selected agent
//! (order 6); and if it has just been hit (event bit 6) it either stops and
//! turns on whoever did it (state 0xC for 10 steps) or, with less than 2
//! health, blows itself up one time in twenty (state 4). The states step only
//! every `start[2]` passes (state 0xC every pass).
//!
//! | state | | |
//! |---|---|---|
//! | 0 | 0x16E40 | choose a script record (`script`) → 1 |
//! | 1 | 0x16550 | carry it out → 2 |
//! | 2 | 0x16AB0 | is it done? Then the next of its chain, or (the last) back to 0; if not, carry it out again |
//! | 3, 7 | | nothing |
//! | 4 | | order 0x10: blow up |
//! | 5 | | the agent is down: never looked at again |
//! | 6, 9, 0xA | 0x16350, 0x30E40, 0x16260, 0x163F0 | after whoever hit the agent (`script::fight`); 6 is where it goes when the count of 0xC is over |
//! | 8 | 0x16550 | carry the record out again → 2 |
//! | 0xB | | order 0x18 unless standing; forget script, target and what was found |
//! | 0xC | | count +8 down (not while being hit, people states 0x12 and 0x16); at 0 back to the state in +9 by way of state 6 |
//! | 0xD | | no agent |
//!
//! An agent's routine is left where it is (`Mind::stopped`) when it would
//! read a record that is not there (see `script`): the refill and the
//! selection still happen, nothing else does.

use crate::newgame::Recruit;
use crate::{
    orders::Order,
    script::Seat,
    thing::{flag, Body},
    world::FIRST_PERSON,
    World,
};

/// One agent's record (0x5C368 + 20 x n).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mind {
    pub script: u8,
    pub foes: u8,
    pub hit: u8,
    pub state: u8,
    pub resume: u8,
    pub ordered: u8,
    pub objective: u8,
    pub player: u8,
    pub wait: u8,
    pub before: u8,
    pub target: u16,
    /// +0xC, as the pointer of the people record.
    pub person: u16,
    /// +0x10, as a pointer (None where the original has address 0).
    pub found: Option<u16>,
    /// The state the routine was in when it could not go on.
    pub stopped: Option<u8>,
}

impl Mind {
    /// 0x155E0: all 64 records start as "no agent".
    const NONE: Mind = Mind {
        script: 0,
        foes: 0,
        hit: 0,
        state: 0x0D,
        resume: 0,
        ordered: 0,
        objective: 0,
        player: 0,
        wait: 0,
        before: 0,
        target: 0,
        person: 0,
        found: None,
        stopped: None,
    };

    /// 0x15A36: the record of a computer player's agent at mission start.
    /// (+9 is not written there; it is 0 in a game just started.)
    pub(crate) fn fresh(player: u8, foes: u8, person: u16) -> Mind {
        Mind {
            script: 0xFF,
            foes,
            state: 0,
            player,
            person,
            ..Mind::NONE
        }
    }
}

/// What the computer players' routine keeps besides the mission buffer.
#[derive(Debug, Clone)]
pub struct Brain {
    /// 0x5C368: eight records a player.
    pub minds: Vec<Mind>,
    /// Player record +0x40B: set for a player whose agents 0x15660 set up.
    pub computer: [bool; 8],
    /// Every player's roster as the mission began (+0x11D of its record):
    /// the computer players' as 0x15660 has written them.
    pub rosters: [[Recruit; 18]; 8],
    /// 0x53EB8, 0x53EBC: passes so far, and the pass of the last step.
    pub passes: u32,
    pub stepped: u32,
    /// 0x9BEB2: the mission's 128 script records.
    pub scripts: Vec<[u8; 15]>,
    /// 0x9BE3A: the mission's eight objectives, 14 bytes each (see `script`).
    pub aims: Vec<[u8; 14]>,
    /// 0x5C358: per player, whether its agents keep together on one script
    /// record, and which (0 none).
    pub squads: [(u8, u8); 8],
}

impl Brain {
    pub(crate) fn new(scripts: Vec<[u8; 15]>, aims: Vec<[u8; 14]>) -> Brain {
        Brain {
            minds: vec![Mind::NONE; 64],
            computer: [false; 8],
            rosters: [[Recruit::NOBODY; 18]; 8],
            passes: 0,
            stepped: 0,
            scripts,
            aims,
            squads: [(0, 0); 8],
        }
    }

    /// 0x15560, before the computer players' agents are set up: bit 4 of
    /// every script record's +6 cleared, the counts zeroed, no agents.
    pub(crate) fn begin(&mut self) {
        for s in &mut self.scripts {
            s[6] &= !0x10;
        }
        (self.passes, self.stepped) = (0, 0);
        self.minds.fill(Mind::NONE);
        // (The original leaves these two as the last mission had them and
        // sets them again for each player it sets up; a `World` is one mission.)
        (self.computer, self.squads) = ([false; 8], [(0, 0); 8]);
    }
}

impl World {
    /// 0x15B10: one pass of the computer players' routine. Call it before
    /// every `tick` of a mission begun with `begin_mission`.
    pub fn think(&mut self) {
        let [players, per_player, period, ..] = self.start;
        self.brain.passes = self.brain.passes.wrapping_add(1);
        let due = self.brain.passes.wrapping_sub(self.brain.stepped) >= period as u32;
        if due {
            self.brain.stepped = self.brain.passes;
        }
        for k in 0..(players as usize).min(8) {
            if !self.brain.computer[k] {
                continue;
            }
            // (More than eight agents a player would run into the next
            // player's records; no mission asks for that.)
            for n in 0..(per_player as usize).min(8) {
                if !matches!(self.brain.minds[8 * k + n].state, 0x0D | 5) {
                    self.think_for(8 * k + n, n, k, due);
                }
            }
        }
    }

    /// One pass and one tick: the main loop of a mission without a human
    /// player's orders.
    pub fn step(&mut self) {
        if self.tick > 0 {
            self.count_pass();
        }
        self.think();
        self.tick();
        self.end_pass();
    }

    /// What the main loop does after the tick that bears on the mission:
    /// the calendar (0x18810), which draws random numbers at midnight and
    /// holds the pass back until its share of the clock has gone by; then
    /// the look at the objectives (0x105E0, `ending`).
    pub fn end_pass(&mut self) {
        self.day_pass();
        self.judge_at(self.ending.clock.wrapping_add(self.ending.pace));
    }

    /// The first half of `end_pass`: the calendar, once the pass has been
    /// let through (`pace`).
    pub fn day_pass(&mut self) {
        if let Some(calendar) = &mut self.calendar {
            calendar.pass(&mut self.rng, crate::calendar::MISSION_DAY);
        }
    }

    /// The second half: the look at the objectives, with the program's
    /// timer (0x60AD8) at `clock`.
    pub fn judge_at(&mut self, clock: u32) {
        self.ending.clock = clock;
        self.judge();
    }

    /// 0x15C60 for one agent.
    fn think_for(&mut self, m: usize, place: usize, player: usize, due: bool) {
        let mut mind = self.brain.minds[m];
        let Some(i) = self
            .index_of(mind.person)
            .filter(|&i| self.things[i].ped().is_some())
        else {
            // The agent's record is gone: nothing to read.
            self.brain.minds[m].stopped = Some(mind.state);
            return;
        };
        if self.things[i].flags & flag::DOWN != 0 {
            self.brain.minds[m].state = 5;
            return;
        }
        // The first weapon carried (+0x3A) gets a quarter of a full load.
        let full = &self.edition.kinds().full;
        let quarter = |kind: u8| full.get(kind as usize).map(|&f| f / 4);
        match self.ped(i).weapon {
            0 => {
                // No weapon: the original takes pointer 0 for one, which lands
                // in the first people record — its type is the high byte of
                // that record's +0x16 and its ammunition the word at +0x12.
                if let Some(first) = self.index_of(FIRST_PERSON) {
                    let kind = self.things[first]
                        .ped()
                        .map_or(0, |p| (p.attacker >> 8) as u8);
                    match quarter(kind) {
                        Some(load) => self.things[first].anim = load as u16,
                        None => return self.brain.minds[m].stopped = Some(mind.state),
                    }
                }
            }
            ptr => {
                let load = self.index_of(ptr).and_then(|j| {
                    let load = quarter(self.things[j].state)?;
                    match &mut self.things[j].body {
                        Body::Weapon(w) => {
                            w.ammo = load;
                            Some(())
                        }
                        _ => None,
                    }
                });
                if load.is_none() {
                    // Not a weapon record, or a type past the table of loads.
                    return self.brain.minds[m].stopped = Some(mind.state);
                }
            }
        }
        let order = |w: &mut World, code: u8| {
            w.order(
                player,
                Order {
                    code,
                    a: place as u16,
                    ..Order::default()
                },
            );
        };
        order(self, 6);
        if mind.stopped.is_some() {
            return;
        }
        let mut step = due;
        let p = *self.ped(i);
        if p.event & 0x40 != 0 {
            if (p.health as i16) < 2 {
                if self.rng.below(100) < 5 {
                    mind.state = 4;
                    step = true;
                }
            } else {
                order(self, 0x18);
                (mind.hit, mind.target) = (1, p.attacker);
                if mind.state != 0x0C {
                    (mind.before, mind.state, mind.wait) = (mind.state, 0x0C, 10);
                }
                mind.ordered = 0;
            }
        }
        if !step && mind.state != 0x0C {
            self.brain.minds[m] = mind;
            return;
        }
        // The script record the agent is on, as the routine fixes it on entry.
        let mut cur = mind.script as usize;
        match mind.state {
            4 => order(self, 0x10),
            0x0B => {
                if self.things[i].state != 0 {
                    order(self, 0x18);
                    (mind.script, mind.hit, mind.ordered, mind.objective) = (0xFF, 0, 0, 0);
                    (mind.target, mind.found) = (0, None);
                }
            }
            0x0C => {
                if !matches!(self.things[i].state, 0x12 | 0x16) {
                    mind.wait = mind.wait.wrapping_sub(1);
                    if mind.wait == 0 {
                        mind.state = mind.before;
                        if !matches!(mind.before, 6 | 9 | 0x0A) {
                            (mind.state, mind.resume, mind.ordered) = (6, mind.before, 0);
                        }
                    }
                }
            }
            0..=2 | 6 | 8..=0x0A => {
                let seat = Seat { i, player, place };
                match self.work(&mut mind, &seat, &mut cur) {
                    Some(()) => {}
                    None => {
                        mind.stopped = Some(mind.state);
                        self.brain.minds[m] = mind;
                        return;
                    }
                }
            }
            _ => {}
        }
        // 0x16208: standing, with a script record that says "walk to" a place
        // (type 1, order 3) the agent is not at: state 8, to give the order again.
        // (For an agent that came in without one, the original looks at
        // "record 255", past the mission buffer: taken as not a walk.)
        let t = self.things[i];
        if t.state == 0 && mind.script != 0xFF {
            if let Some(s) = self.brain.scripts.get(cur) {
                let word = |o: usize| u16::from_le_bytes([s[o], s[o + 1]]) as i32;
                let there = (t.x as i32, t.y as i32, t.z as i32) == (word(9), word(11), word(13));
                if s[7] == 1 && s[8] == 3 && !there {
                    mind.state = 8;
                }
            }
        }
        self.brain.minds[m] = mind;
    }

    /// The states with work behind them. None where the routine cannot go
    /// on (see `script`).
    fn work(&mut self, mind: &mut Mind, seat: &Seat, cur: &mut usize) -> Option<()> {
        let word0 = |w: &World, n: usize| {
            Some(u16::from_le_bytes([
                w.brain.scripts.get(n)?[0],
                w.brain.scripts[n][1],
            ]))
        };
        match mind.state {
            0 => self.choose_script(mind, seat)?,
            6 | 9 | 0x0A => self.fight(mind, seat)?,
            1 => {
                mind.state = 2;
                self.carry_out(mind, seat, *cur)?;
            }
            8 => {
                self.carry_out(mind, seat, *cur)?;
                mind.state = 2;
            }
            _ => {
                let r = *self.brain.scripts.get(*cur)?;
                if r[6] & 0x10 != 0 {
                    // Someone else finished it.
                    mind.state = 0;
                    let squad = &mut self.brain.squads[seat.player];
                    if squad.0 != 0 {
                        squad.1 = 0;
                    }
                    *cur = self.linked(*cur)?;
                } else if self.script_done(mind, seat, *cur)? {
                    let next = word0(self, *cur)?;
                    if next != 0 {
                        // On to the next record of the chain.
                        (mind.script, *cur) = (next as u8, next as usize);
                        self.take_up_next(mind, seat, *cur)?;
                        self.carry_out(mind, seat, *cur)?;
                    }
                } else {
                    // Types 3, 4, 5 and 7 to 10 are carried out again every
                    // step; then all are asked once more whether they are done.
                    if matches!(r[7], 3..=5 | 7..=10) {
                        self.carry_out(mind, seat, *cur)?;
                    }
                    self.script_done(mind, seat, *cur)?;
                }
            }
        }
        Some(())
    }

    /// How many agents' routines have been left, by the state they were in.
    pub fn minds_stopped(&self) -> std::collections::BTreeMap<u8, usize> {
        let mut out = std::collections::BTreeMap::new();
        for s in self.brain.minds.iter().filter_map(|m| m.stopped) {
            *out.entry(s).or_insert(0) += 1;
        }
        out
    }
}
