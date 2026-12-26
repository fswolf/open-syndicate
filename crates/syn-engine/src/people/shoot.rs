//! Shooting: MAIN.EXE 0x31EC0 (turn on a point and start firing), 0x39FF0
//! (start the firing count), 0x33FB0 (state 0x2B, firing) and 0x34030 (state
//! 0x2C).
//!
//! A person fires by being in state 0x2B with a nonzero firing count (+0x46):
//! the weapons loop makes the shots while the count runs. 0x31EC0 is called
//! by the people states 0x1C and 0x20 (`notice`), the player's orders
//! (`orders`) and the computer players (`script`).

use crate::{
    math::{atan, dist},
    thing::{flag, Body},
    World,
};

/// 0x5A6EA, by weapon type: nonzero for weapons whose holder leaves the firing
/// state at once (types 5, 6, 8 and those that do not shoot), 0 for those whose
/// holder stays in it until the firing animation ends.
pub(crate) const NO_WAIT: [u8; 0x14] = [0, 2, 0, 0, 0, 1, 1, 0, 1, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2];

pub(crate) const FIRING: u8 = 0x2B;

impl World {
    /// Type and ammunition (+0x14) of the weapon at a pointer, as everything
    /// that goes by the weapon in hand reads them (0x39FF0, 0x3A0A0, 0x3A100
    /// and their like): from the record, whether or not it is one still in use.
    /// A weapon that is no more can stay in a hand (order 0x17). `None` for no
    /// weapon record, where the original would read whatever it hits.
    pub(crate) fn weapon_at(&self, ptr: u16) -> Option<(u8, i16)> {
        let t = &self.things[self.index_of(ptr)?];
        match t.body {
            Body::Weapon(w) => Some((t.state, w.ammo)),
            _ => None,
        }
    }

    /// The same of the weapon in the person's hand; `None` with nothing there.
    pub(crate) fn in_hand(&self, i: usize) -> Option<(u8, i16)> {
        self.weapon_at(self.ped(i).in_hand)
    }

    /// 0x31EC0: with an unspent weapon in hand, face the point, set the pitch
    /// (+0x1B) from the height difference to it — taken from 128 above the
    /// person's feet — over the distance, go into the firing state and start
    /// the firing count. Nothing happens otherwise.
    pub fn shoot_at(&mut self, i: usize, (x, y, z): (i16, i16, i16)) {
        let Some((kind, ammo)) = self.in_hand(i) else {
            return;
        };
        if ammo < 0 {
            return;
        }
        let t = &mut self.things[i];
        let (dx, dy) = (x.wrapping_sub(t.x), y.wrapping_sub(t.y));
        t.facing = atan(dx, dy) as u8;
        let rise = z.wrapping_sub(t.z.wrapping_add(0x80));
        t.aim = atan(rise, dist(dx, dy) as i16) as u8;
        t.state = FIRING;
        t.flags |= flag::BUSY;
        // 0x39FF0.
        let burst = self.edition.kinds().burst;
        let burst = burst.get(kind as usize).copied().unwrap_or(0);
        self.ped_mut(i).firing = burst;
        self.choose_animation(i);
    }

    /// 0x33FB0, state 0x2B: stand still; an event takes the person out of it.
    /// Otherwise it lasts until the animation ends — or not at all for the
    /// weapons marked in 0x5A6EA — and then the animation is chosen here, for
    /// the state being left, and not again at the end of this tick.
    pub(crate) fn firing(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        self.things[i].flags &= !flag::BUSY;
        let st = self.take_event(i);
        if st != self.things[i].state {
            self.things[i].state = st;
            return;
        }
        let ended = self.anim_advance(i);
        // 0x3A0A0.
        let no_wait = self
            .in_hand(i)
            .and_then(|(kind, _)| NO_WAIT.get(kind as usize).copied())
            .unwrap_or(0);
        if !ended && no_wait == 0 {
            self.things[i].flags |= flag::BUSY;
            return;
        }
        self.choose_animation(i);
        self.state_done(i);
        self.keep_animation = true;
    }

    /// 0x34030, state 0x2C: stand still until the animation ends.
    pub(crate) fn play_out_state(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        if self.anim_advance(i) {
            self.state_done(i);
        }
    }
}
