//! Routines several state handlers share.

use crate::{
    edition::Edition,
    grid::cell_of,
    thing::{flag, kind, state, Body, Why},
    World,
};

/// Weapon records in a mission: no chain of carried weapons can be longer.
const MAX_WEAPONS: usize = 512;

impl World {
    /// 0x29290: step the person's sprite to the next frame of its animation.
    /// Returns the "last frame" bit of the frame arrived at.
    pub(crate) fn anim_advance(&mut self, i: usize) -> bool {
        let Some(link) = self.frames.get(self.things[i].frame as usize).copied() else {
            return false;
        };
        self.things[i].frame = link.next;
        self.frames.get(link.next as usize).is_some_and(|f| f.last)
    }

    /// The end of every per-tick loop: a thing given an animation other than
    /// the one it shows starts it at its first frame. 0 means no change. (A
    /// number beyond the animation table reads other memory in the original;
    /// the frame is left alone here.)
    pub(crate) fn show(&mut self, i: usize, anim: u16) {
        if anim != 0 && anim != self.things[i].anim {
            if let Some(&first) = self.anim_first.get(anim as usize) {
                self.things[i].frame = first;
            }
            self.things[i].anim = anim;
        }
    }

    /// 0x30600: take the pending event (+0x0C), if any, and return the state it
    /// puts the person in; with no event, the state the person is already in.
    pub(crate) fn take_event(&mut self, i: usize) -> u8 {
        let ev = std::mem::take(&mut self.ped_mut(i).event);
        let hit = [
            (0x80, 0x15),
            (0x08, 0x14),
            (0x40, 0x12),
            (0x01, 0x13),
            (0x10, 0x11),
        ]
        .into_iter()
        .find(|&(bit, _)| ev & bit != 0);
        if let Some((_, to)) = hit {
            self.things[i].flags |= flag::BUSY;
            return to;
        }
        if ev & 0x0400 != 0 {
            if let Some(to) = self.change_sides(i) {
                return to;
            }
        }
        self.things[i].state
    }

    /// 0x30250: the current state is over — go to the pending one, or pick one.
    pub(crate) fn state_done(&mut self, i: usize) {
        let (st, wanderer) = (
            self.things[i].state,
            self.things[i].flags & flag::WANDERER != 0,
        );
        let p = self.ped_mut(i);
        if st == p.after || p.after == 0 {
            p.after = if p.leader != 0 {
                state::FOLLOW_LEADER
            } else if wanderer {
                state::WANDER
            } else if p.loop_step != 0 {
                state::FETCH
            } else {
                state::IDLE
            };
        }
        self.things[i].state = self.ped(i).after;
    }

    /// 0x39FB0: total weight of the weapons a person carries, as 16 bits.
    fn carried_weight(&mut self, i: usize) -> u16 {
        let weight = &self.edition.kinds().weight;
        let (mut sum, mut ptr, mut hops) = (0u16, self.ped(i).weapon, 0);
        while ptr != 0 {
            // The original reads +0x19 and +0x1C of whatever the pointer hits and
            // never stops on a loop; anything but a chain of live weapons of a
            // known type is reported instead.
            let link = match self.thing_at(ptr) {
                Some(t) if hops < MAX_WEAPONS => match t.body {
                    Body::Weapon(w) => weight.get(t.state as usize).map(|&kg| (kg, w.next)),
                    _ => None,
                },
                _ => None,
            };
            let Some((kg, next)) = link else {
                self.stop(i, Why::WeaponChain(ptr));
                break;
            };
            (sum, ptr, hops) = (sum.wrapping_add(kg), next, hops + 1);
        }
        sum
    }

    /// 0x30180: walking speed in position units per tick. Ordinary people get
    /// at least 12. Agents get at least 16, and are slowed when they carry more
    /// than 1000 + 10000 per leg upgrade level (+0x3C bits 3..=4).
    pub(crate) fn speed_of(&mut self, i: usize) -> u8 {
        let p = *self.ped(i);
        let mut base = p.base_speed as i32;
        let mut floor = 12;
        if p.kind & kind::AGENT_SPEED != 0 {
            floor = 16;
            let spare =
                1000 + 10000 * ((p.mods & 0x18) >> 3) as i32 - self.carried_weight(i) as i32;
            if spare < 0 {
                base = (base * (1000 + spare) / 1000) as i16 as i32;
                base = base.max(16);
            }
        }
        (p.levels[0].pull(base as u16 as i32) as i16).max(floor) as u8
    }

    /// 0x2FD20: may person `i` step to (x, y) from height z? Leaves the height
    /// change in the working globals either way.
    pub(crate) fn step_allowed(&mut self, i: usize, x: i16, y: i16, z: i16) -> bool {
        let t = &self.things[i];
        let road_walker = self.ped(i).kind & (kind::AGENT | kind::ROAD_WALKER) != 0;
        let mode = self.surface.mode_for(t.x, t.y, t.z, road_walker);
        let may_drop = t.flags & flag::MAY_DROP != 0;
        let (ok, dz) = self.surface.step((x, y, z), mode, may_drop, &self.parked());
        self.g.dz = dz;
        ok
    }

    /// 0x2FC70: try the step to the working position and take it if allowed.
    /// Returns true when the step was refused.
    pub(crate) fn step_or_refuse(&mut self, i: usize) -> bool {
        let g = self.g;
        if !self.step_allowed(i, g.x, g.y, g.z) {
            return true;
        }
        self.g.z = g.z.wrapping_add(self.g.dz);
        self.commit(i, g.x, g.y, self.g.z);
        false
    }

    /// 0x29530: put thing `i` at (x, y, z), as `on_the_map` has it. A thing that
    /// changes tile moves to the head of the new tile's list.
    pub(crate) fn commit(&mut self, i: usize, x: i16, y: i16, z: i16) {
        let (x, y, z) = on_the_map(self.edition, x, y, z);
        let t = &mut self.things[i];
        let (old, new) = (cell_of(t.x, t.y), cell_of(x, y));
        if old != new {
            if t.flags & flag::LINKED != 0 {
                self.grid.unlink(old, i as u32);
            }
            self.grid.link_front(new, i as u32);
            t.flags |= flag::LINKED;
        }
        (t.x, t.y, t.z) = (x, y, z);
    }
}

/// Where 0x29530 puts a thing told to be at a place: one on the outermost tiles
/// comes out on the far side of the map (tile 0 -> 0x7E / 0x5E; tile 0x7F /
/// 0x5F and beyond -> 2), and the height is 12 bits — 13 in *American Revolt*
/// (AR 0x2A550).
pub(crate) fn on_the_map(of: Edition, mut x: i16, mut y: i16, z: i16) -> (i16, i16, i16) {
    let (tx, ty) = (x >> 8, y >> 8);
    if tx < 1 {
        x = 0x7E00;
    }
    if ty < 1 {
        y = 0x5E00;
    }
    if tx >= 0x7F {
        x = 0x200;
    }
    if ty >= 0x5F {
        y = 0x200;
    }
    (x, y, z & if of.revolt() { 0x1FFF } else { 0x0FFF })
}

/// Where a new weapon or effect is put. *Syndicate* (0x296D0) takes the place as it is
/// given. AR 0x2A6F0 brings what is on the edge round to the other side, as above but
/// for a tile below 0, which counts as one beyond the last; and here the height has 12
/// bits, so that what is made above 0x1000 is far down.
pub(crate) fn new_on_the_map(of: Edition, (mut x, mut y, z): (i16, i16, i16)) -> (i16, i16, i16) {
    if !of.revolt() {
        return (x, y, z);
    }
    let (tx, ty) = (x as u16 >> 8, y as u16 >> 8);
    if tx < 1 {
        x = 0x7E00;
    }
    if ty < 1 {
        y = 0x5E00;
    }
    if tx >= 0x7F {
        x = 0x200;
    }
    if ty >= 0x5F {
        y = 0x200;
    }
    (x, y, z & 0x0FFF)
}
