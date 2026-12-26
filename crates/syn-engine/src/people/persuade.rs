//! Changing sides: MAIN.EXE 0x302A0, which decides whether the person an
//! event with bit 10 came from wins a person over, and the part of 0x30600
//! that acts on it. The event comes from the effect a type-1 weapon makes
//! every tick it is in hand (`effects`, state 0x32); the person it came
//! from is in +0x16, as for every hit.
//!
//! Nobody of the persuader's own eight records is won over, and no follower
//! of one of them. For the rest it goes by points: everyone not down whose
//! leader is one of the persuader's eight records counts for it. The sum,
//! times one more than the persuader's upgrade level in bits 9–10 of +0x3C,
//! plus one, has to reach 1 for a passer-by (kind bit 0) — so always —, 2
//! for kind bit 4, 4 for a guard (bit 3), 8 for police (bit 2). An agent
//! (bit 1) is won over at 32 or more, and only by more than the agent's own
//! following makes on the same reckoning.

use crate::{
    hit::{group_by_address, group_by_pointer},
    thing::{flag, kind, state, Why},
    World,
};

/// What a follower counts for: against an agent, and against anyone else.
fn worth(k: u16, against_agent: bool) -> u32 {
    let table: [(u16, u32); 5] = if against_agent {
        [(2, 5), (4, 4), (8, 3), (0x10, 2), (1, 1)]
    } else {
        [(2, 5), (4, 2), (8, 2), (0x10, 1), (1, 1)]
    };
    table
        .into_iter()
        .find(|&(bit, _)| k & bit != 0)
        .map_or(0, |(_, n)| n)
}

/// One more than the upgrade level in bits 9–10 of +0x3C.
fn weight(mods: u16) -> u32 {
    ((mods & 0x0600) >> 9) as u32 + 1
}

impl World {
    /// 0x302A0: does the person at `by` win person `i` over? `None` where
    /// `by` is no people record.
    pub(crate) fn wins_over(&self, by: u16, i: usize) -> Option<bool> {
        let persuader = *self.things[self.index_of(by)?].ped()?;
        let (me, p) = (self.things[i], *self.ped(i));
        if p.leader != 0 && group_by_address(p.leader) == group_by_address(by) {
            return Some(false);
        }
        if group_by_address(me.ptr) == group_by_address(by) {
            return Some(false);
        }
        // AR 0x318E9: someone who follows another is weighed as that other,
        // so a syndicate's followers are not to be had one by one.
        let me = if self.edition.revolt() && p.leader != 0 {
            self.things[self.index_of(p.leader)?]
        } else {
            me
        };
        let p = *me.ped()?;
        let agent = p.kind & kind::AGENT != 0;
        let (mine, theirs) = (group_by_pointer(by), group_by_pointer(me.ptr));
        // Every people record up to the last in use, whether in use or not.
        let (mut for_it, mut against) = (0u32, 0u32);
        for t in &self.things[..self.people] {
            let Some(f) = t.ped() else { continue };
            if t.flags & flag::DOWN != 0 {
                continue;
            }
            let led_by = group_by_pointer(f.leader);
            if agent && led_by == theirs {
                against += worth(f.kind, true);
            } else if led_by == mine {
                for_it += worth(f.kind, agent);
            }
        }
        let for_it = ((for_it & 0xFFFF) * weight(persuader.mods) + 1) as u16;
        if agent {
            let against = ((against & 0xFFFF) * weight(p.mods) + 1) as u16;
            return Some(for_it >= 0x20 && for_it > against);
        }
        let needed = [(0x01, 1), (0x10, 2), (0x08, 4), (0x04, 8)];
        Some(
            needed
                .into_iter()
                .any(|(bit, n)| p.kind & bit != 0 && for_it >= n),
        )
    }

    /// The end of 0x30600: an event with bit 10 and none of the bits that
    /// hurt. Won over, the person gets the one it came from for leader, flag
    /// bit 3, the sound of it (0x10360, sample 0x0E), and state 0x2C with
    /// 0x1E to follow. Gives the state to go to, if any.
    pub(crate) fn change_sides(&mut self, i: usize) -> Option<u8> {
        let by = self.ped(i).attacker;
        match self.wins_over(by, i) {
            None => {
                self.stop(i, Why::Object(by));
                None
            }
            Some(false) => None,
            Some(true) => {
                let p = self.ped_mut(i);
                (p.after, p.leader) = (state::FOLLOW_LEADER, by);
                self.things[i].flags |= flag::BUSY;
                self.ask_at(crate::sound::sample::WON_OVER, i);
                Some(0x2C)
            }
        }
    }
}
