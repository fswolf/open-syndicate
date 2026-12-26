//! The per-tick update of people: MAIN.EXE 0x34110.
//!
//! First `notice` — 0x31830: some people react to those listed in the tick
//! before (see `notice`). Then, for every person record whose type byte is
//! set, in table order:
//! 1. copy its position into the working globals;
//! 2. `pre` — 0x31340, lethal tiles and traffic;
//! 3. agents only: `agent` — 0x2FAE0, health and the three level groups;
//! 4. set or clear +0x1D bit 3 as the state's entry in the table says, then
//!    call the state's handler;
//! 5. `list_notable` — 0x31DF0, the list of people worth noticing; then the
//!    +0x46 countdown and, for agents, 0x3A100;
//! 6. `anim` — 0x1CD10, choose the animation (skipped when a handler sets
//!    [0x5E12C]; only state 0x2B does).
//!
//! The handlers, by module:
//!
//! | states | module |
//! |---|---|
//! | 0x00 idle, 0x0C / 0x0D / 0x2A the waits, 0x1A inactive, 0x21 dying on a lethal tile | `idle` |
//! | 0x01 fetch the next scenario step | `scenario` |
//! | 0x02 / 0x03 walk — on foot (`walk`, with the avoidance routine 0x307B0 in `avoid`) or at the wheel (`drive`) | `walk`, `avoid`, `drive` |
//! | 0x04 / 0x05 go to an object, 0x06 get in, 0x07 get out, 0x08 ride | `board` |
//! | 0x09 / 0x0A / 0x0B pick up, put down, take in hand | `carry` |
//! | 0x0E / 0x0F follow a wall, 0x1D wander, 0x29 wait on a platform | `wander` |
//! | 0x11–0x17 being hit | `hurt` |
//! | 0x18 / 0x19 / 0x1B dying | `die` |
//! | 0x1C fire at will, 0x1F run away, 0x20 go after someone, 0x22 the warning | `notice` |
//! | 0x1E follow a leader (how one gets a leader: `persuade`) | `follow` |
//! | 0x26 wait at the kerb, 0x27 get off the road | `traffic` |
//! | 0x28 wait at a trigger zone | `zone` |
//! | 0x2B / 0x2C firing and its aftermath | `shoot` |
//!
//! States 0x10, 0x23, 0x24 and 0x25 have no handler in the original's table
//! and nothing is called for them; above 0x2C nothing is called either.
//! Where the original itself leaves the rails a person stops with a
//! `Status` that says why (`thing::Why`).
//!
//! Taken as given: the byte at 0x60B4E, which pauses scenario fetching when
//! set, is 0 (no code writes it directly).

mod agent;
mod anim;
mod avoid;
mod board;
mod carry;
#[cfg(test)]
mod carry_tests;
mod common;
mod die;
mod drive;
mod follow;
#[cfg(test)]
mod follow_tests;
pub(crate) use common::{new_on_the_map, on_the_map};
pub(crate) use drive::snap;
pub(crate) use shoot::NO_WAIT;
mod hurt;
mod idle;
pub(crate) mod notice;
#[cfg(test)]
mod notice_tests;
mod persuade;
#[cfg(test)]
mod persuade_tests;
mod pre;
mod scenario;
mod shoot;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_riding;
mod traffic;
mod walk;
mod wander;
mod zone;

use crate::{
    thing::{flag, kind, state, Status, Why},
    World,
};

/// What the dispatcher does to +0x1D bit 3 before calling a state's handler.
#[derive(Clone, Copy)]
enum RoadBit {
    Set,
    Clear,
    Keep,
    /// Set if the person has a leader (+0x20), else clear.
    Leader,
}
use RoadBit::{Clear as C, Keep as K, Leader as L, Set as S};

/// From the dispatch stubs behind the jump table at 0x34054, states 0x00..=0x2C.
#[rustfmt::skip]
const ROAD_BIT: [RoadBit; 0x2D] = [
    C, C, C, C, L, L, S, C, C, C, C, C, C, C, K, K, // 0x00
    C, S, S, S, S, S, S, S, C, C, C, C, C, C, S, S, // 0x10
    S, C, S, C, C, C, C, C, C, C, C, K, K,          // 0x20
];

impl World {
    pub(crate) fn update_people(&mut self) {
        self.notice();
        self.avoided = false;
        for i in 0..self.people {
            if self.things[i].freed || self.ped(i).status != Status::Ok {
                continue;
            }
            if self.things[i].flags & flag::CLONE != 0 {
                self.unmask(i);
            }
            let t = self.things[i];
            (self.g.x, self.g.y, self.g.z) = (t.x, t.y, t.z);
            // [0x5E12C], cleared before each person.
            self.keep_animation = false;
            self.pre_update(i);
            if self.ped(i).kind & kind::AGENT != 0 {
                self.agent_update(i);
            }
            let st = self.things[i].state;
            // Above 0x2C the original calls nothing.
            if st <= state::LAST {
                let has_leader = self.ped(i).leader != 0;
                let k = &mut self.ped_mut(i).kind;
                match ROAD_BIT[st as usize] {
                    S => *k |= kind::ROAD_WALKER,
                    C => *k &= !kind::ROAD_WALKER,
                    L if has_leader => *k |= kind::ROAD_WALKER,
                    L => *k &= !kind::ROAD_WALKER,
                    K => {}
                }
                match st {
                    state::IDLE => self.idle(i),
                    state::FETCH => self.fetch_scenario(i),
                    state::WALK_2 | state::WALK => self.walk(i),
                    0x04 | 0x05 => self.go_to_object(i),
                    0x06 => self.get_in(i),
                    0x09 => self.pick_up(i),
                    0x0A => self.put_down(i),
                    0x0B => self.hand_object(i),
                    state::GET_OUT => self.get_out(i),
                    state::PASSENGER => self.ride(i),
                    state::FOLLOW_L => self.follow_wall(i, 0xC0),
                    state::FOLLOW_R => self.follow_wall(i, 0x40),
                    0x0C => self.wait_for_object(i),
                    0x0D => self.wait_out(i),
                    0x10 | 0x23 | 0x24 | 0x25 => {}
                    0x11 => self.stricken(i),
                    0x12 => self.pushed(i),
                    0x13 => self.knocked(i, 0xA0),
                    0x14 => self.scorched(i),
                    0x15 => self.knocked(i, 0x8C),
                    0x16 => self.thrown(i),
                    0x17 => self.run_about(i),
                    0x18 => self.die(i),
                    0x19 => self.die_burning(i),
                    state::INACTIVE => self.inactive(i),
                    0x1B => self.smoulder(i),
                    0x1C => self.fire_at_will(i),
                    state::WANDER => self.wander(i),
                    state::FOLLOW_LEADER => self.follow(i),
                    0x1F => self.flee(i),
                    0x20 => self.hunt(i),
                    state::LETHAL_TILE => self.dying(i),
                    0x22 => self.warn(i),
                    state::KERB => self.kerb(i),
                    state::DODGE => self.dodge(i),
                    state::ZONE => self.trigger_zone(i),
                    state::PLATFORM => self.platform_wait(i),
                    0x2A => self.wait_then_wait(i),
                    shoot::FIRING => self.firing(i),
                    0x2C => self.play_out_state(i),
                    // Not reached: every state up to 0x2C has its arm above.
                    s => self.stop(i, Why::NoHandler(s)),
                }
            }
            self.list_notable(i);
            // The +0x46 countdown (0x344A8); an agent whose weapon in hand is
            // spent stops firing at once (0x3A100, which leaves 1 or 0 in eax).
            let agent = self.ped(i).kind & kind::AGENT != 0;
            let spent = agent && self.in_hand(i).is_some_and(|(_, ammo)| ammo < 0);
            let p = self.ped_mut(i);
            p.firing = if spent { 0 } else { p.firing.saturating_sub(1) };
            if agent {
                self.left_in_ax = spent as u16;
            }
            if !self.keep_animation {
                self.choose_animation(i);
            }
        }
    }

    /// AR 0x35794, first of all for someone behind a clone shield: without
    /// one in hand (types 0xE and 0xF are none) the agent looks like itself
    /// again.
    fn unmask(&mut self, i: usize) {
        let held = self.in_hand(i).map(|(kind, _)| kind);
        let still = held == Some(crate::edition::CLONE_SHIELD);
        if !still {
            self.ped_mut(i).base_anim = 1;
            self.things[i].flags &= !flag::CLONE;
        }
    }

    pub(crate) fn stop(&mut self, i: usize, why: Why) {
        self.ped_mut(i).status = Status::Stopped(why);
    }
}
