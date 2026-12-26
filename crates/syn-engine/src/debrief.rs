//! What a mission's end does to the game around it: MAIN.EXE 0x246D0, which
//! the main loop calls when a mission's passes are over (0x10325), and the
//! part of the screen after it (0x37F80, from 0x3802C) that changes the
//! world map and decides whether the game goes on.
//!
//! 0x246D0 goes through the player's roster. For each agent that was in the
//! mission — a place in the team, and with it one of the player's first
//! people records — it first, in a mission that was won, takes home
//! everyone that agent leads: money for a passer-by, a guard, a policeman;
//! a place in the roster for a persuaded agent who lives. Then the agent
//! itself: dead, its roster place is emptied; alive, it is healed to 16,
//! keeps the upgrades it has in the mission, and (unless the mission was
//! left by the player) its weapons are what it carries now.
//!
//! The screen after it is `syn-menu`'s. Not here: the network game's branch
//! (0x60B45).

use crate::calendar::Calendar;
use crate::ending::bit;
use crate::newgame::{a_name, Recruit};
use crate::thing::{flag, Body};
use crate::world::person_ptr;
use crate::World;

/// What the debriefing counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// 0x60AFD: people brought home, of any kind.
    pub persuaded: u8,
    /// 0x60AFB: agents among them given a place in the roster.
    pub recruited: u8,
    /// The money they brought.
    pub paid: u32,
}

/// Where the game stands after a mission (0x3802C to 0x38224).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// On to the world map.
    GoesOn,
    /// All fifty territories are the player's and none in revolt: the
    /// outcome byte gets bit 4, and the game's last pictures are shown.
    WorldWon,
    /// The mission was lost and nobody in the roster has any health: the
    /// game is over.
    NobodyLeft,
}

/// What a person of each kind is worth, by the kind's bits in the order
/// they are looked at: a passer-by (bit 0), a guard (bit 3), a policeman
/// (bit 2), bit 4. An agent (bit 1) comes after them, and is worth a
/// place in the roster.
const WORTH: [(u16, u32); 4] = [(1, 0x32), (8, 0x96), (4, 0x96), (0x10, 0x12C)];

impl World {
    /// 0x246D0 for the local player: `roster` and `money` are its record's
    /// (0x5E5B9 and +0 at 0x5E49C). The name of a recruit is drawn from the
    /// mission's random numbers.
    pub fn debrief(&mut self, roster: &mut [Recruit; 18], money: &mut u32) -> Tally {
        let mut tally = Tally::default();
        let first = self.players[self.ending.local].first as i32;
        for r in 0..18 {
            let place = roster[r].place;
            if place == 0 {
                continue;
            }
            let ptr = person_ptr(first + place as i32 - 1);
            if self.ending.flags & bit::DONE != 0 {
                // Everyone this agent leads who is not down, in the order
                // of the people's records.
                for i in 0..self.people {
                    let t = self.things[i];
                    let Body::Ped(p) = t.body else { continue };
                    if t.freed || p.leader != ptr {
                        continue;
                    }
                    // (AR 0x25101 does not look: whoever is down there
                    // follows nobody any more.)
                    if t.flags & flag::DOWN != 0 && !self.edition.revolt() {
                        continue;
                    }
                    let worth = WORTH.iter().find(|w| p.kind & w.0 != 0);
                    if worth.is_none() && p.kind & 2 == 0 {
                        continue;
                    }
                    if let Body::Ped(p) = &mut self.things[i].body {
                        p.leader = 0;
                    }
                    tally.persuaded = tally.persuaded.wrapping_add(1);
                    if let Some(&(_, sum)) = worth {
                        *money = money.wrapping_add(sum);
                        tally.paid += sum;
                        continue;
                    }
                    // An agent: alive, it takes the first empty place of
                    // the roster — with its upgrades, full health, a name
                    // that nobody in the roster has, and no weapons.
                    if (p.health as i16) < 0 {
                        continue;
                    }
                    if let Some(free) = roster.iter().position(|e| e.name == 0xFF) {
                        tally.recruited = tally.recruited.wrapping_add(1);
                        let taken = |n| roster.iter().any(|e| e.name == n);
                        let name = a_name(&mut self.rng, taken);
                        // Its place in the team is left as it was: none.
                        roster[free] = Recruit {
                            name,
                            health: 0x10,
                            mods: p.mods,
                            spare: roster[free].spare,
                            place: roster[free].place,
                            weapons: [(0, 0); 8],
                        };
                    }
                }
            }
            // The agent itself. (A record the mission no longer has cannot
            // be read: the roster's place is left as it is.)
            let Some(Body::Ped(p)) = self.index_of(ptr).map(|i| self.things[i].body) else {
                continue;
            };
            if (p.health as i16) < 0 {
                roster[r] = Recruit::NOBODY;
                continue;
            }
            (roster[r].health, roster[r].mods) = (0x10, p.mods);
            if self.ending.flags & bit::LEFT != 0 {
                continue;
            }
            // What it carries, from the first of its chain: at most eight.
            roster[r].weapons = [(0, 0); 8];
            let mut next = p.weapon;
            for slot in 0..8 {
                if next == 0 {
                    break;
                }
                let Some(t) = self.index_of(next).map(|i| self.things[i]) else {
                    break;
                };
                let Body::Weapon(g) = t.body else { break };
                roster[r].weapons[slot] = (t.state, g.ammo);
                next = g.next;
            }
        }
        // 0x24C53: no more hits than shots.
        self.tallies.hits = self.tallies.hits.min(self.tallies.shots);
        tally
    }
}

impl Calendar {
    /// The part of 0x37F80 that is not a screen, for a mission that ended
    /// with the outcome byte `flags`. Won: the territory the player is in
    /// becomes the player's with a mood of 0 — or, if it was the player's
    /// and in revolt (mood 0xFF), stays so with a mood of 0xAA — and its
    /// tax 30 today and tomorrow. `healthy`: someone in the roster has
    /// health above 0.
    pub fn after_mission(&mut self, flags: u8, healthy: bool) -> Verdict {
        // A mission the player left changes nothing (0x37FE2).
        if flags & bit::LEFT != 0 {
            return Verdict::GoesOn;
        }
        let mut verdict = Verdict::GoesOn;
        if flags & bit::DONE != 0 {
            let local = self.local;
            if let Some(t) = self.territories.get_mut(self.here as usize) {
                if t.mood == 0xFF && t.owner == local {
                    t.mood = 0xAA;
                } else {
                    (t.mood, t.owner) = (0, local);
                }
                (t.tax, t.next_tax) = (0x1E, 0x1E);
            }
            let mine = |t: &&crate::calendar::Territory| t.owner == local && t.mood < 0xFF;
            if self.territories.iter().filter(mine).count() == 50 {
                verdict = Verdict::WorldWon;
            }
        }
        if flags & bit::FAILED != 0 && !healthy {
            verdict = Verdict::NobodyLeft;
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::newgame::NewGame;
    use crate::orders_tests::{gun, gun_at, man, person};
    use crate::testing::flat;
    use crate::thing::Thing;

    fn set(t: &mut Thing, with: impl FnOnce(&mut crate::thing::Ped)) {
        if let Body::Ped(p) = &mut t.body {
            with(p)
        }
    }

    /// The new game's roster and a mission with its four agents in records
    /// 0 to 3; agent 0 carries weapons 0 and 1.
    fn mission(more: Vec<Thing>) -> (World, [Recruit; 18]) {
        let mut things: Vec<Thing> = (0..4).map(|n| man(n, 0x0402)).collect();
        set(&mut things[0], |p| p.weapon = gun_at(0));
        things.extend(more);
        let mut first = gun(0, 2, 7);
        if let Body::Weapon(g) = &mut first.body {
            g.next = gun_at(1);
        }
        things.push(first);
        things.push(gun(1, 5, 30));
        let mut w = flat(things);
        w.rng.0 = 0;
        (w, NewGame::first().rosters[0])
    }

    #[test]
    fn the_living_come_home_healed_with_what_they_carry() {
        let (mut w, mut roster) = mission(vec![]);
        set(&mut w.things[0], |p| (p.health, p.mods) = (3, 0x61));
        set(&mut w.things[2], |p| p.health = 0xFFFF);
        w.ending.flags = bit::DONE;
        let before = roster;
        let mut money = 30_000;
        assert_eq!(w.debrief(&mut roster, &mut money), Tally::default());
        // Agent 0: health 16 again, the upgrades it has in the mission,
        // and its two weapons with their ammunition in place of the
        // pistol it set out with.
        assert_eq!(
            (roster[0].health, roster[0].mods, roster[0].name),
            (16, 0x61, before[0].name)
        );
        assert_eq!(roster[0].weapons[..3], [(2, 7), (5, 30), (0, 0)]);
        // Agent 1 carries nothing in this mission: nothing in the roster.
        assert_eq!(roster[1].weapons, [(0, 0); 8]);
        // Agent 2 is dead: the place is empty, and no longer in the team.
        assert_eq!(
            (roster[2].name, roster[2].health, roster[2].place),
            (0xFF, -1, 0)
        );
        assert_eq!(roster[2].weapons, [(0, 0); 8]);
        // Those who stayed at home are as they were.
        assert_eq!(roster[4..], before[4..]);
        assert_eq!(money, 30_000);
    }

    #[test]
    fn a_mission_left_keeps_the_weapons_it_was_begun_with() {
        let (mut w, mut roster) = mission(vec![]);
        set(&mut w.things[0], |p| p.health = 5);
        w.ending.flags = bit::LEFT;
        w.debrief(&mut roster, &mut 0);
        assert_eq!((roster[0].health, roster[0].weapons[0]), (16, (2, 12)));
    }

    #[test]
    fn the_persuaded_are_paid_for_and_agents_join() {
        // Led by agent 1: a passer-by, a guard, a policeman, one of kind
        // bit 4, an enemy agent alive and one dead; a passer-by who is
        // down; and a passer-by led by nobody of the team.
        let led = |n: usize, kind: u16, leader: usize| {
            let mut t = man(n, kind);
            set(&mut t, |p| p.leader = person(leader));
            t
        };
        let mut more = vec![
            led(4, 1, 1),
            led(5, 8, 1),
            led(6, 4, 1),
            led(7, 0x10, 1),
            led(8, 0x1002, 1),
            led(9, 0x1002, 1),
            led(10, 1, 1),
            led(11, 1, 9),
        ];
        set(&mut more[4], |p| (p.health, p.mods) = (2, 0xAAA));
        set(&mut more[5], |p| p.health = 0xFFFF);
        more[6].flags |= flag::DOWN;
        let (mut w, mut roster) = mission(more);
        let mut money = 100;
        // A mission that is not won brings nobody home.
        w.ending.flags = bit::FAILED;
        assert_eq!(w.debrief(&mut roster, &mut money), Tally::default());
        assert_eq!(money, 100);
        let (mut w, mut roster) = mission(w.things[4..12].to_vec());
        w.ending.flags = bit::DONE;
        let tally = w.debrief(&mut roster, &mut money);
        // 50 + 150 + 150 + 300; six brought home (the dead agent counts,
        // and joins nobody), one of them into the roster.
        assert_eq!(
            tally,
            Tally {
                persuaded: 6,
                recruited: 1,
                paid: 650
            }
        );
        assert_eq!(money, 750);
        // The first empty place is the ninth. The name: the generator at
        // 0 draws 9439, whose remainder by 69 is 55 — a name nobody has.
        let new = roster[8];
        assert_eq!(
            (new.name, new.health, new.mods, new.place),
            (55, 16, 0xAAA, 0)
        );
        assert_eq!(new.weapons, [(0, 0); 8]);
        assert_eq!(roster[9].name, 0xFF);
        // Those brought home follow nobody any more; the others still do.
        let leader = |n: usize| w.things[n].ped().unwrap().leader;
        assert_eq!([leader(4), leader(8), leader(9)], [0, 0, 0]);
        assert_eq!([leader(10), leader(11)], [person(1), person(9)]);
    }

    #[test]
    fn a_won_mission_takes_the_territory() {
        let mut c = NewGame::first().calendar(9);
        (c.territories[9].tax, c.territories[9].mood) = (55, 77);
        assert_eq!(c.territories[9].owner, 6);
        // Lost or left: nothing changes.
        let before = c.clone();
        assert_eq!(c.after_mission(bit::FAILED, true), Verdict::GoesOn);
        assert_eq!(
            c.after_mission(bit::DONE | bit::LEFT, true),
            Verdict::GoesOn
        );
        assert_eq!(c, before);
        assert_eq!(c.after_mission(bit::FAILED, false), Verdict::NobodyLeft);
        // Won: the player's, calm, taxed at 30.
        assert_eq!(c.after_mission(bit::DONE, true), Verdict::GoesOn);
        let t = c.territories[9];
        assert_eq!((t.owner, t.mood, t.tax, t.next_tax), (0, 0, 30, 30));
        // Its own territory in revolt, won back: the mood 0xAA.
        c.territories[9].mood = 0xFF;
        c.after_mission(bit::DONE, true);
        assert_eq!((c.territories[9].owner, c.territories[9].mood), (0, 0xAA));
        // The last of the fifty wins the world — unless one is in revolt.
        c.territories.iter_mut().for_each(|t| t.owner = 0);
        c.territories[3].mood = 0xFF;
        assert_eq!(c.after_mission(bit::DONE, true), Verdict::GoesOn);
        c.territories[3].mood = 0xFE;
        assert_eq!(c.after_mission(bit::DONE, true), Verdict::WorldWon);
    }
}
