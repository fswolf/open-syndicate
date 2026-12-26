//! Following a leader: people state 0x1E (0x33370), the leader's part of the
//! wall-following states 0x0E/0x0F (0x32964, 0x32AD4), and 0x153A0, which
//! finds one of the same following in a box.
//!
//! A follower (+0x20 = its leader) keeps the leader's level aims, has a
//! weapon in hand when the leader has one that shoots, and walks toward
//! *the leader's walk target* (+0x2E, +0x30) — not toward the leader. It
//! turns at most 16 a tick, and turns relative to any fellow found in a box
//! around the point one step ahead; the box is 64 plus the pull of the
//! leader's third level group on 192 across, at least 16.

use crate::{
    math::{atan, step_along},
    thing::{flag, state, Body, Why},
    World,
};

const GET_IN: u8 = 0x06;
const PICK_UP: u8 = 0x09;

impl World {
    /// The people record a leader pointer leads to, in use or not. Anything
    /// else stops person `i`.
    fn leader_of(&mut self, i: usize, ptr: u16) -> Option<usize> {
        let l = self
            .index_of(ptr)
            .filter(|&l| self.things[l].ped().is_some());
        if l.is_none() {
            self.stop(i, Why::Object(ptr));
        }
        l
    }

    /// What every follower takes from its leader each tick: the aims of the
    /// three level groups, and a weapon in hand (0x3A390) if the leader holds
    /// one that shoots (0x3A0D0) — an empty hand if not. False when the
    /// person had to be stopped.
    fn take_after(&mut self, i: usize, l: usize) -> bool {
        let aims = self.ped(l).levels.map(|g| g.aim);
        for (g, aim) in aims.into_iter().enumerate() {
            self.ped_mut(i).levels[g].aim = aim;
        }
        let hand = match self.armed(l) {
            None => Err(Why::Object(self.ped(l).in_hand)),
            Some(false) => Ok(0),
            Some(true) => self.pick_weapon(i, 0, None),
        };
        match hand {
            Ok(ptr) => self.ped_mut(i).in_hand = ptr,
            Err(why) => self.stop(i, why),
        }
        hand.is_ok()
    }

    /// The leader is down: no leader any more, flag bit 3 cleared, and the
    /// state ended with 0x1E to come after it. From state 0x1E that picks a
    /// new state; from wall-following it leads into 0x1E without a leader,
    /// which does nothing at all, ever.
    fn lose_leader(&mut self, i: usize) {
        let p = self.ped_mut(i);
        (p.leader, p.after) = (0, state::FOLLOW_LEADER);
        self.things[i].flags &= !flag::BUSY;
        self.state_done(i);
    }

    /// The leader's part of states 0x0E/0x0F. False when the handler is to
    /// return at once.
    pub(crate) fn wall_with_leader(&mut self, i: usize) -> bool {
        let ptr = self.ped(i).leader;
        let Some(l) = self.leader_of(i, ptr) else {
            return false;
        };
        let (mine, theirs) = (self.ped(i).target, self.ped(l).target);
        if (mine.0 >> 8, mine.1 >> 8) != (theirs.0 >> 8, theirs.1 >> 8) {
            self.state_done(i);
        }
        if !self.take_after(i, l) {
            return false;
        }
        if self.things[l].flags & flag::DOWN != 0 {
            if self.edition.revolt() {
                // AR 0x3401F: with nothing named to come next, someone with a
                // leader follows (0x1E), and finds out there.
                self.ped_mut(i).after = 0;
                self.state_done(i);
            } else {
                self.lose_leader(i);
            }
            return false;
        }
        let speed = self.speed_of(i);
        self.ped_mut(i).speed = speed;
        true
    }

    /// 0x153A0: the first person in a box who is of person `i`'s following —
    /// has the same leader, has `i` for leader, or is `i`'s leader. The box
    /// is w × d about (x, y), and takes people whose feet are within h of
    /// z. Four tile lists are gone through, from the tile of the box's
    /// corner less 128. `Err` where those lists lie beyond the grid.
    pub(crate) fn fellow_in_box(
        &self,
        i: usize,
        (x, y, z): (i16, i16, i16),
        (w, d, h): (i16, i16, i16),
    ) -> Result<Option<usize>, Why> {
        let (x, y, z, h) = (x as i32, y as i32, z as i32, h as i32);
        let (hw, hd) = (w as i32 / 2, d as i32 / 2);
        let top = y - hd - 0x80;
        if top <= 0 {
            return Ok(None);
        }
        let start = ((top & 0x7F00) >> 1 | ((x - hw - 0x80) >> 8) & 0x7F) as usize;
        let me = self.things[i];
        let leader = self.ped(i).leader;
        for cell in [start, start + 1, start + 128, start + 129] {
            if cell >= 128 * 128 {
                return Err(Why::OffGrid);
            }
            for &j in self.grid.at(cell).iter().take(0x400) {
                let j = j as usize;
                let t = &self.things[j];
                let Some(p) = t.ped() else { continue };
                let (tx, ty, tz) = (t.x as i32, t.y as i32, t.z as i32);
                if j != i
                    && t.flags & (flag::DOWN | flag::OUT) == 0
                    && tx - hw <= x + hw
                    && x - hw <= tx + hw
                    && ty - hd <= y + hd
                    && y - hd <= ty + hd
                    && z + h >= tz
                    && z <= tz + h
                    && (p.leader == leader || p.leader == me.ptr || t.ptr == leader)
                {
                    return Ok(Some(j));
                }
            }
        }
        Ok(None)
    }

    /// 0x33370, state 0x1E.
    pub(crate) fn follow(&mut self, i: usize) {
        let ptr = self.ped(i).leader;
        if ptr == 0 {
            // AR 0x34C98: over, as if there had been one.
            if self.edition.revolt() {
                self.lose_leader(i);
            }
            return;
        }
        let Some(mut l) = self.leader_of(i, ptr) else {
            return;
        };
        if self.things[l].flags & flag::DOWN != 0 {
            return self.lose_leader(i);
        }
        // A leader in a vehicle: get in too. The chain of +0x24 goes through
        // the riders before it; where it ends without a vehicle, the last of
        // them is taken for the leader in what follows.
        let (mut at, mut hops) = (self.ped(l).vehicle, 0);
        while at != 0 {
            let k = self.index_of(at).filter(|&k| !self.things[k].freed);
            match k.map(|k| (k, self.things[k].body)) {
                Some((_, Body::Car(_))) => {
                    self.things[i].state = 5;
                    let p = self.ped_mut(i);
                    (p.after, p.object) = (GET_IN, at);
                    return;
                }
                Some((_, Body::Ped(_))) if hops > self.people => return self.stop(i, Why::Hang),
                Some((k, Body::Ped(p))) => (l, at, hops) = (k, p.vehicle, hops + 1),
                _ => return self.stop(i, Why::Object(at)),
            }
        }
        // Empty-handed: a loaded weapon nobody owns, lying on this tile at
        // this height, is gone for (the rest of this tick's routine still
        // runs). Else a spent first weapon is let go of.
        let first = self.ped(i).weapon;
        let me = self.things[i];
        if first == 0 {
            let found = self
                .grid
                .at(crate::grid::cell_of(me.x, me.y))
                .iter()
                .find(|&&j| {
                    let t = &self.things[j as usize];
                    matches!(t.body, Body::Weapon(w) if w.ammo > 0 && w.owner == 0) && t.z == me.z
                })
                // AR 0x34A69: one that does not shoot is left — and nothing
                // under it is looked at.
                .filter(|&&j| {
                    let kind = self.things[j as usize].state;
                    !self.edition.revolt() || self.edition.shoots(kind) == Some(true)
                });
            if let Some(&j) = found {
                let it = self.things[j as usize].ptr;
                self.things[i].state = 5;
                let p = self.ped_mut(i);
                (p.after, p.object) = (PICK_UP, it);
            }
        } else {
            match self.index_of(first).map(|j| self.things[j].body) {
                Some(Body::Weapon(w)) if w.ammo < 0 => {
                    self.ped_mut(i).in_hand = first;
                    self.let_go(i);
                }
                Some(Body::Weapon(_)) => {}
                _ => return self.stop(i, Why::WeaponChain(first)),
            }
        }
        // A leader with a leader: follow that one, from the next tick.
        let above = self.ped(l).leader;
        if above != 0 {
            self.ped_mut(i).leader = above;
            return;
        }
        let gap = (self.pull(l, 2, 0xC0) + 0x40).max(0x10) as i16;
        if !self.take_after(i, l) {
            return;
        }
        let speed = self.speed_of(i);
        let target = self.ped(l).target;
        let p = self.ped_mut(i);
        (p.speed, p.target.0, p.target.1) = (speed, target.0, target.1);
        // Who of the following is in the way one step ahead?
        let facing = self.things[i].facing;
        let (ax, ay) = step_along(self.g.x, self.g.y, facing, speed as i32);
        let fellow = match self.fellow_in_box(i, (ax, ay, self.g.z), (gap, gap, 0x80)) {
            Ok(f) => f,
            Err(why) => return self.stop(i, why),
        };
        let toward = |w: &World, (x, y): (i16, i16)| {
            let t = &w.things[i];
            atan(x.wrapping_sub(t.x), y.wrapping_sub(t.y)) as u8
        };
        // By the fellow: its bearing less the heading. By the target: the
        // heading less its bearing. Either way a difference of 1..=16 is
        // *added* to the heading whatever its sign, and beyond 16 the
        // heading moves 16 against the difference's sign.
        let off = match fellow {
            Some(k) => toward(self, (self.things[k].x, self.things[k].y)).wrapping_sub(facing),
            None => facing.wrapping_sub(toward(self, (target.0, target.1))),
        } as i8;
        let facing = match off {
            i8::MIN..=-0x11 => facing.wrapping_add(0x10),
            0x11..=i8::MAX => facing.wrapping_sub(0x10),
            _ => facing.wrapping_add(off.unsigned_abs()),
        };
        self.things[i].facing = facing;
        (self.g.x, self.g.y) = step_along(self.g.x, self.g.y, facing, speed as i32);
        if self.step_or_refuse(i) {
            // Round the obstacle: for long when headed for the target (within
            // 16 of its bearing), briefly when not.
            let off = toward(self, (target.0, target.1)).wrapping_sub(self.things[i].facing) as i8;
            let budget = if off > -0x10 && off < 0x10 {
                0x1F4
            } else {
                0x14
            };
            self.avoid(i, budget);
        }
        self.things[i].state = self.take_event(i);
        self.anim_advance(i);
    }
}
