//! What a mission counts of the local player's agents for the debriefing's
//! screen (0x60AF4 to 0x60B02, all 0 at its start).
//!
//! "The local player's agents" are its first four people records, by the
//! address alone. The original also keeps a sum of money for what is broken
//! (0x60AF0), which nothing reads, and its bytes wrap round.

use crate::world::World;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tallies {
    /// 0x60AF4 to 0x60AF8 and 0x60AFA: the dead an agent of the player's is
    /// to blame for, by the first of these bits in their kind: 0 a
    /// passer-by, 1 an agent (of another's, or one of the four), 4 a
    /// criminal, 2 a policeman, 3 a guard.
    pub civilians: u8,
    pub police: u8,
    pub guards: u8,
    pub criminals: u8,
    pub enemies: u8,
    pub own: u8,
    /// 0x60B02 and 0x60AFE: bullets and beams made by the four, and those
    /// that hit something (a beam counts for every step that does).
    pub shots: u32,
    pub hits: u32,
}

impl World {
    /// The counting part of 0x315E0: person `i` is dead.
    pub(crate) fn count_death(&mut self, i: usize) {
        let Some(p) = self.things[i].ped() else {
            return;
        };
        let (kind, by) = (p.kind, p.attacker);
        if by == 0 || !self.of_team(by) {
            return;
        }
        let own = self.of_team(self.things[i].ptr);
        let t = &mut self.tallies;
        let count = match kind {
            k if k & 0x01 != 0 => &mut t.civilians,
            k if k & 0x02 != 0 && own => &mut t.own,
            k if k & 0x02 != 0 => &mut t.enemies,
            k if k & 0x10 != 0 => &mut t.criminals,
            k if k & 0x04 != 0 => &mut t.police,
            k if k & 0x08 != 0 => &mut t.guards,
            _ => return,
        };
        *count = count.wrapping_add(1);
    }

    /// 0x1EFCA, 0x1F2E5: a bullet or a beam of this maker's sets out.
    pub(crate) fn count_shot(&mut self, maker: u16) {
        if self.of_team(maker) {
            self.tallies.shots = self.tallies.shots.wrapping_add(1);
        }
    }

    /// 0x1F102, 0x1F3AA: it hit something.
    pub(crate) fn count_hit(&mut self, maker: u16) {
        if self.of_team(maker) {
            self.tallies.hits = self.tallies.hits.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders_tests::man;
    use crate::testing::flat;
    use crate::thing::{Body, Thing};
    use crate::world::person_ptr;

    /// Person `n` of a kind, killed by person `by`.
    fn victim(n: usize, kind: u16, by: i32) -> Thing {
        let mut t = man(n, kind);
        if let Body::Ped(p) = &mut t.body {
            p.attacker = person_ptr(by);
        }
        t
    }

    #[test]
    fn the_dead_are_counted_by_the_first_bit_of_their_kind_there_is() {
        // The team is records 0 to 3; 4 is no longer in it.
        let mut w = flat(vec![
            man(0, 0x402),
            victim(1, 0x402, 0),
            victim(8, 0x01, 3),
            victim(9, 0x1002, 0),
            victim(10, 0x14, 0),
            victim(11, 0x04, 0),
            victim(12, 0x08, 0),
            victim(13, 0x08, 4),
        ]);
        (0..w.people).for_each(|i| w.count_death(i));
        let want = Tallies {
            civilians: 1,
            own: 1,
            enemies: 1,
            // Bit 4 comes before bit 2.
            criminals: 1,
            police: 1,
            guards: 1,
            ..Tallies::default()
        };
        assert_eq!(w.tallies, want);
    }

    #[test]
    fn a_beam_can_hit_more_than_once_and_the_debriefing_cuts_the_hits() {
        // Two people in the way of it, one of the team far from it.
        let at = |n: usize, kind: u16, x: i16| Thing {
            x,
            y: 0x2080,
            ..man(n, kind)
        };
        let mut w = flat(vec![
            at(0, 0x402, 0x6080),
            at(8, 8, 0x2180),
            at(9, 8, 0x2380),
        ]);
        let e = w.make_effect((0x2080, 0x2080, 128)).unwrap();
        (w.things[e].state, w.things[e].facing) = (0x26, 0x40);
        if let Body::Effect(x) = &mut w.things[e].body {
            (x.owner, x.count) = (person_ptr(0), 10);
        }
        w.update_effects();
        // Its box reaches 64 and a person 32: at steps of 128 each of the
        // two is in it once.
        assert_eq!((w.tallies.shots, w.tallies.hits), (1, 2));
        w.tallies.hits = 5;
        let mut roster = crate::newgame::NewGame::first().rosters[0];
        w.debrief(&mut roster, &mut 0);
        assert_eq!((w.tallies.shots, w.tallies.hits), (1, 1));
    }
}
