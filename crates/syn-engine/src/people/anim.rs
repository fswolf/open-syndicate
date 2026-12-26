//! MAIN.EXE 0x1CD10: choose a person's animation from its state, heading,
//! base animation and the weapon in hand. Runs at the end of each person's
//! update; a change of animation starts it at its first frame.

use crate::{
    math::dir_of,
    thing::{state, Why},
    World,
};
use syn_formats::game::Table;

/// Which rule each state uses (jump table 0x1CC54).
#[derive(Clone, Copy)]
enum Rule {
    Stand,
    Walk,
    /// base + this
    Plus(u16),
    /// base + 0xC1 + quarter the person faces, counted from 0xA0
    Quarter,
    /// 0xD0 + half-turn bit of the heading
    Fixed2,
    /// this, whatever the base
    Fixed(u16),
    /// agents: base + first + 2 * half-turn bit; others: base + second
    Split(u16, u16),
    State2B,
    /// State 0x2A: the original stores a register this routine never set (see below).
    Undefined,
}
use Rule::*;

#[rustfmt::skip]
const RULES: [Rule; 0x2D] = [
    Stand, Stand, Walk, Walk, Walk, Walk, Stand, Stand,                     // 0x00
    Stand, Plus(0xC0), Plus(0xC0), Stand, Stand, Stand, Walk, Walk,         // 0x08
    Stand, Plus(0xC5), Quarter, Quarter, Fixed2, Quarter, Quarter, Fixed2,  // 0x10
    Split(0xCB, 0xCD), Fixed(0xD2), Split(0xCC, 0xCE), Fixed(0xD3),         // 0x18
    Stand, Walk, Walk, Walk,                                                // 0x1C
    Walk, Plus(0xC9), Stand, Fixed(0x33C), Stand, Walk, Stand, Walk,        // 0x20
    Stand, Stand, Undefined, State2B, Fixed(0xEC),                          // 0x28
];

impl World {
    /// The animation 0x1CD10 would give person `i` now. `None` where the
    /// original's result is undefined, or the weapon in hand cannot be read.
    pub fn animation_for(&self, i: usize) -> Option<u16> {
        let t = &self.things[i];
        let p = t.ped()?;
        let rule = *RULES.get(t.state as usize)?;
        let agent = (p.base_anim == 1) as usize;
        let half = ((t.facing as u16 + 0x20) >> 6) & 1;
        // The type of the thing +0x44 points at, if it points at or beyond the
        // weapon table; 0 otherwise.
        let weapon = || {
            let first = (Table::Weapons.layout().0) as u16;
            if p.in_hand < first {
                return Some(0);
            }
            let (kind, _) = self.weapon_at(p.in_hand)?;
            (kind < 20).then_some(kind as usize)
        };
        let kinds = self.edition.kinds();
        let with_dir = |table: &[[u16; 20]; 2]| Some(table[agent][weapon()?] + dir_of(t.facing));
        let anim = match rule {
            Stand => p.base_anim.wrapping_add(with_dir(&kinds.anim_stand)?),
            Walk => p.base_anim.wrapping_add(with_dir(&kinds.anim_walk)?),
            State2B => p.base_anim.wrapping_add(with_dir(&kinds.anim_2b)?),
            Plus(n) => p.base_anim.wrapping_add(n),
            Quarter => p
                .base_anim
                .wrapping_add(0xC1 + (((t.facing as u16 + 0xA0) >> 6) & 3)),
            Fixed2 => 0xD0 + half,
            Fixed(n) => n,
            Split(a, _) if agent == 1 => p.base_anim.wrapping_add(a + 2 * half),
            Split(_, b) => p.base_anim.wrapping_add(b),
            // State 0x2A stores ax as the caller left it (`World::left_in_ax`):
            // what the state's handler returned with; for someone 0x31DF0
            // looked at, four times the length of its list; for an agent, the
            // 1 or 0 of 0x3A100.
            Undefined if t.state == 0x2A => self.left_in_ax,
            Undefined => return None,
        };
        Some(anim)
    }

    pub(crate) fn choose_animation(&mut self, i: usize) {
        let st = self.things[i].state;
        let Some(anim) = self.animation_for(i) else {
            if st <= state::LAST && st != state::NO_ANIM_CHOICE {
                let ptr = self.ped(i).in_hand;
                self.stop(i, Why::WeaponChain(ptr));
            }
            return;
        };
        if self.things[i].anim != anim {
            // A number beyond the animation table reads other memory in the
            // original; the frame is left alone here.
            if let Some(&first) = self.anim_first.get(anim as usize) {
                self.things[i].frame = first;
            }
            self.things[i].anim = anim;
        }
    }
}
