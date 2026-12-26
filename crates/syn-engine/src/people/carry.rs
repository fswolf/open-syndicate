//! Picking a weapon up, putting one down, taking one in hand: people states
//! 9 (0x32720), 0x0A (0x32840) and 0x0B (0x32870), and 0x3A130, which takes
//! the weapon in hand out of the chain of weapons carried.
//!
//! The weapons a person carries are chained from the person's +0x3A through
//! each weapon's +0x1C; a weapon's +0x1E is the link before it (the person
//! for the first) and +0x20 whoever holds it. None of these states takes a
//! pending event.

use crate::{
    thing::{flag, Body, Why},
    world::FIRST_PERSON,
    World,
};

impl World {
    /// The weapon a pointer leads to, in use or not, as these routines read
    /// it. Anything else stops person `i`.
    fn weapon_of(&mut self, i: usize, ptr: u16) -> Option<usize> {
        let j = self
            .index_of(ptr)
            .filter(|&j| matches!(self.things[j].body, Body::Weapon(_)));
        if j.is_none() {
            self.stop(i, Why::Object(ptr));
        }
        j
    }

    fn gun(&mut self, j: usize) -> &mut crate::thing::Weapon {
        match &mut self.things[j].body {
            Body::Weapon(w) => w,
            _ => unreachable!("checked by weapon_of"),
        }
    }

    /// 0x32720, state 9: on the very spot of the weapon in +0x2C (and within
    /// 128 of its height) wait for the animation to end, then hang it on the
    /// end of the chain; anywhere else, go there first (state 5, then 9
    /// again). A weapon someone holds (flag bit 0) ends the state.
    ///
    /// Nothing says +0x2C is a weapon: an order given during this state
    /// puts a vehicle or a person there (0x25A10 writes the object whether
    /// or not the person takes orders). The place, the height and the flag
    /// are read the same from any record, so up to the end of the animation
    /// the thing's kind does not matter — and next to a vehicle it never
    /// comes to that: state 5 ends within 128 of a vehicle, state 9 sends
    /// the person back for not being on its very spot, and so on, a tick
    /// each, until another order. Only the taking itself needs a weapon.
    pub(crate) fn pick_up(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let ptr = self.ped(i).object;
        let Some(it) = self.thing_at(ptr).copied() else {
            return self.stop(i, Why::Object(ptr));
        };
        let me = self.things[i];
        if me.x != it.x || me.y != it.y || (me.z as i32 - it.z as i32).abs() > 0x80 {
            self.things[i].state = 5;
            self.ped_mut(i).after = 9;
            return;
        }
        if it.flags & flag::OUT != 0 {
            return self.state_done(i);
        }
        if !self.anim_advance(i) {
            return;
        }
        // From here the original writes the record as a weapon's, whatever
        // it is.
        let Some(j) = self.weapon_of(i, ptr) else {
            return;
        };
        // No more in it than a full load of its type; a spent one is not
        // looked up.
        self.gun(j).next = 0;
        if self.gun(j).ammo >= 0 {
            let Some(&full) = self.edition.kinds().full.get(it.state as usize) else {
                return self.stop(i, Why::Object(ptr));
            };
            let w = self.gun(j);
            w.ammo = w.ammo.min(full);
        }
        let first = self.ped(i).weapon;
        if first == 0 {
            self.gun(j).owner = me.ptr;
            self.ped_mut(i).weapon = ptr;
        } else {
            // The last of the chain.
            let (mut at, mut hops) = (first, 0);
            let last = loop {
                let Some(k) = self.weapon_of(i, at) else {
                    return;
                };
                let next = self.gun(k).next;
                match next {
                    0 => break k,
                    // A chain that comes back on itself is never left.
                    _ if hops > self.things.len() => return self.stop(i, Why::Hang),
                    next => (at, hops) = (next, hops + 1),
                }
            };
            self.gun(j).owner = self.things[last].ptr;
            self.gun(last).next = ptr;
        }
        self.things[j].flags |= flag::OUT;
        self.gun(j).holder = me.ptr;
        self.things[i].facing = 0x20;
        self.state_done(i);
    }

    /// 0x3A130: the weapon in hand leaves the chain and its holder — it
    /// stays where it is, in play again — and the hand is empty.
    ///
    /// The link before it (+0x1E) is taken for a weapon unless it is this
    /// very person, and its +0x1C written. So with a weapon in hand that
    /// nobody carries (order 0x0A can put any weapon there) the word lands
    /// "at pointer 0", on the heading and pitch of the first people record;
    /// and with the first weapon of someone else it lands on that person's
    /// kind word — who goes on carrying it. Ported as it is.
    pub(crate) fn let_go(&mut self, i: usize) {
        let ptr = self.ped(i).in_hand;
        if ptr != 0 {
            let Some(j) = self.weapon_of(i, ptr) else {
                return;
            };
            let (before, next) = (self.gun(j).owner, self.gun(j).next);
            if before == self.things[i].ptr {
                self.ped_mut(i).weapon = next;
            } else {
                let at = if before == 0 { FIRST_PERSON } else { before };
                let Some(b) = self.index_of(at) else {
                    return self.stop(i, Why::Object(before));
                };
                let [low, high] = next.to_le_bytes();
                match &mut self.things[b].body {
                    Body::Ped(_) if before == 0 => {
                        (self.things[b].facing, self.things[b].aim) = (low, high);
                    }
                    Body::Ped(p) => p.kind = next,
                    Body::Weapon(w) => w.next = next,
                    _ => return self.stop(i, Why::Object(before)),
                }
            }
            if next != 0 {
                let Some(n) = self.weapon_of(i, next) else {
                    return;
                };
                self.gun(n).owner = before;
            }
            let w = self.gun(j);
            (w.owner, w.next, w.holder) = (0, 0, 0);
            self.things[j].flags &= !flag::OUT;
        }
        let p = self.ped_mut(i);
        (p.firing, p.in_hand) = (0, 0);
    }

    /// 0x32840, state 0x0A: let go of the weapon in hand; over when the
    /// animation ends.
    pub(crate) fn put_down(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        self.let_go(i);
        if self.anim_advance(i) {
            self.things[i].facing = 0x20;
            self.state_done(i);
        }
    }

    /// 0x32870, state 0x0B: +0x2C becomes the weapon in hand.
    pub(crate) fn hand_object(&mut self, i: usize) {
        self.ped_mut(i).in_hand = self.ped(i).object;
        self.state_done(i);
    }
}
