//! Read-only views of a world: counts for the UI, a state hash for
//! determinism checks, and the CSV trace DOS runs will be compared with.

use crate::{
    thing::{flag, state, Body, Prop, Status, Why},
    World,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Fetching or walking a scenario leg, including going round an obstacle.
    pub walking: usize,
    /// Wandering, following a wall or waiting on a platform.
    pub wandering: usize,
    /// Getting off the road or waiting at the kerb (states 0x27, 0x26).
    pub dodging: usize,
    /// In the walk state with a vehicle: driving it.
    pub driving: usize,
    /// Waiting at a trigger zone (state 0x28).
    pub at_zones: usize,
    /// Stopped because the vehicle they drive has stopped.
    pub in_vehicle: usize,
    /// Stopped for any other reason (see `thing::Why`).
    pub people_stopped: usize,
    /// Vehicles, weapons that have stopped.
    pub vehicles_stopped: usize,
    pub weapons_stopped: usize,
    /// Effect records in use, and those of them that have stopped.
    pub effects: usize,
    pub effects_stopped: usize,
    pub legs_done: u64,
}

impl World {
    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for t in &self.things {
            if let Body::Car(car) = t.body {
                c.vehicles_stopped += (car.status != Status::Ok) as usize;
            }
            if let Body::Effect(x) = t.body {
                c.effects += !t.freed as usize;
                c.effects_stopped += (x.status != Status::Ok && !t.freed) as usize;
            }
            if let Body::Weapon(w) = t.body {
                c.weapons_stopped += (w.status != Status::Ok && !t.freed) as usize;
            }
            let Some(p) = t.ped() else { continue };
            c.legs_done += p.legs_done as u64;
            match p.status {
                Status::Ok => match t.state {
                    state::WALK_2 | state::WALK if p.vehicle != 0 => c.driving += 1,
                    state::FETCH | state::WALK_2 | state::WALK => c.walking += 1,
                    state::WANDER | state::PLATFORM => c.wandering += 1,
                    // Both wanderers and walkers follow walls; the wanderer flag tells them apart.
                    state::FOLLOW_L | state::FOLLOW_R if t.flags & flag::WANDERER != 0 => {
                        c.wandering += 1
                    }
                    state::FOLLOW_L | state::FOLLOW_R => c.walking += 1,
                    state::DODGE | state::KERB => c.dodging += 1,
                    state::ZONE => c.at_zones += 1,
                    _ => {}
                },
                Status::Stopped(Why::VehicleStopped) => c.in_vehicle += 1,
                Status::Stopped(_) => c.people_stopped += 1,
            }
        }
        c
    }

    /// FNV-1a over everything that changes. Equal hashes = equal worlds.
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut put = |v: u64| {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        };
        let w = |v: i16| v as u16 as u64;
        put(self.tick);
        put(self.rng.0 as u64 | w(self.g.dz) << 16);
        put(w(self.wind.x) | w(self.wind.y) << 16 | (self.wind.heading as u64) << 32);
        for t in &self.things {
            put(w(t.x) | w(t.y) << 16 | w(t.z) << 32 | (t.flags as u64) << 48);
            put(t.freed as u64);
            put(t.frame as u64
                | (t.anim as u64) << 16
                | (t.state as u64) << 32
                | (t.facing as u64) << 40);
            if let Body::Car(c) = t.body {
                put(c.event as u64
                    | (c.health as u16 as u64) << 16
                    | ((c.status != Status::Ok) as u64) << 32
                    | (c.heading as u64) << 40
                    | (c.driver as u64) << 48);
            }
            if let Body::Static(Prop {
                event,
                health,
                attacker,
                ..
            }) = t.body
            {
                put(event as u64 | (attacker as u64) << 16 | (health as u16 as u64) << 32);
            }
            if let Body::Effect(x) = t.body {
                put(x.count as u16 as u64
                    | (x.owner as u64) << 16
                    | ((x.status != Status::Ok) as u64) << 32
                    | (t.aim as u64) << 40);
            }
            if let Body::Weapon(w) = t.body {
                put(w.event as u64
                    | (w.ammo as u16 as u64) << 16
                    | (w.beat as u64) << 32
                    | ((w.status != Status::Ok) as u64) << 40
                    | (w.holder as u64) << 48);
            }
            let Body::Ped(p) = t.body else { continue };
            put(p.event as u64
                | (p.health as u64) << 16
                | (p.kind as u64) << 32
                | (p.dist_mark as u64) << 48);
            put(p.next_step as u64 | (p.object as u64) << 16 | (p.counter as u64) << 32);
            put(w(p.target.0) | w(p.target.1) << 16 | w(p.target.2) << 32);
            put(w(p.chose_at.0)
                | w(p.chose_at.1) << 16
                | (p.vehicle as u64) << 32
                | (p.next_rider as u64) << 48);
            put(p.base_speed as u64);
            put(u64::from_le_bytes([
                p.speed,
                p.after,
                p.turns_left,
                p.wall_dir,
                p.saved_facing,
                0,
                0,
                0,
            ]) | (p.legs_done as u64) << 40);
            for l in p.levels {
                put(u32::from_le_bytes([l.lag, l.now, l.aim, l.forced]) as u64
                    | (p.clock as u64) << 32);
            }
            put(match p.status {
                Status::Ok => 0,
                Status::Stopped(why) => 2 | (why_code(why) as u64) << 8,
            });
        }
        h
    }

    /// The state in the shape of the original's mission buffer, for comparing
    /// with a dump of the running game (`re/dosmem.py`, `re/dosdiff.py`): a
    /// header line `tick,rng,wind x,wind y,wind heading`, then one line per
    /// record in use: `pointer,x,y,z,flags,frame,anim,state,facing,health`
    /// (health: +0x14 as a signed word — ammunition for weapons, the count for
    /// effects). People have twenty more: +0x44, +0x2C, the target (+0x2E..),
    /// +0x58, now and aim of the three level groups, +0x42, +0x2A, +0x46,
    /// +0x54, +0x3A, +0x1C, +0x20, +0x24.
    pub fn snapshot(&self, out: &mut String) {
        use std::fmt::Write;
        let w = self.wind;
        let _ = writeln!(
            out,
            "{},{},{},{},{}",
            self.tick, self.rng.0, w.x, w.y, w.heading
        );
        for t in self.things.iter().filter(|t| !t.freed) {
            let health = match t.body {
                Body::Ped(p) => p.health as i16,
                Body::Car(c) => c.health,
                Body::Weapon(g) => g.ammo,
                Body::Static(s) => s.health,
                Body::Effect(e) => e.count,
            };
            let _ = write!(
                out,
                "{},{},{},{},{},{},{},{},{},{}",
                t.ptr, t.x, t.y, t.z, t.flags, t.frame, t.anim, t.state, t.facing, health
            );
            if let Body::Ped(p) = t.body {
                let [a, b, c] = p.levels;
                let _ = write!(
                    out,
                    ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    p.in_hand,
                    p.object,
                    p.target.0,
                    p.target.1,
                    p.target.2,
                    p.after,
                    a.now,
                    a.aim,
                    b.now,
                    b.aim,
                    c.now,
                    c.aim,
                    p.counter,
                    p.quarry,
                    p.firing,
                    p.speed,
                    p.weapon,
                    p.kind,
                    p.leader,
                    p.vehicle
                );
            }
            out.push('\n');
        }
    }

    /// One CSV line per person that has a scenario chain.
    /// tick,ped,x,y,z,facing,state,speed,anim,frame,status
    pub fn trace(&self, out: &mut String) {
        use std::fmt::Write;
        for t in &self.things {
            let Some(p) = t.ped() else { continue };
            if p.loop_step == 0 && p.next_step == 0 {
                continue;
            }
            let status = match p.status {
                Status::Ok => "ok".to_string(),
                Status::Stopped(why) => format!("stopped:{why:?}"),
            };
            let _ = writeln!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{}",
                self.tick,
                t.id.index,
                t.x,
                t.y,
                t.z,
                t.facing,
                t.state,
                p.speed,
                t.anim,
                t.frame,
                status
            );
        }
    }
}

fn why_code(why: Why) -> u32 {
    match why {
        Why::NoHandler(s) => 0x1_0000 | s as u32,
        Why::VehicleStopped => 0x2_0000,
        Why::DivideByZero => 0x4_0000,
        Why::OffGrid => 0x3_0000,
        Why::ScenarioPointer(p) => 0x5_0000 | p as u32,
        Why::WeaponChain(p) => 0x7_0000 | p as u32,
        Why::Object(p) => 0xB_0000 | p as u32,
        Why::Uninitialised => 0xC_0000,
        Why::Hang => 0xE_0000,
        Why::Coupling(p) => 0xA_0000 | p as u32,
    }
}
