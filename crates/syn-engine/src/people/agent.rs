//! MAIN.EXE 0x2FAE0: runs for every agent (+0x1C bit 1) each tick, after
//! 0x31340 and before the state handler. It keeps a tick counter (+0x53),
//! regenerates health (+0x14) and moves the three level groups (0x2F990).
//! The first group's levels scale walking speed.

use crate::{
    thing::{kind, Level},
    World,
};

/// 0x2F980: for upgrade level 0..=3, how many ticks pass between moves of
/// `now` and between moves of `lag` / `aim`.
const PERIODS: [(u8, u8); 4] = [(0x14, 4), (0x1C, 8), (0x28, 0x10), (0x80, 0x28)];

fn toward(from: u8, to: u8) -> u8 {
    (to as i32 - from as i32).signum() as u8
}

/// 0x2F990.
pub(crate) fn move_level(l: &mut Level, clock: u8, upgrade: usize) {
    if l.forced != 0 {
        (l.aim, l.now) = (l.forced.wrapping_add(0x80), l.forced);
        return;
    }
    let (now_every, lag_every) = PERIODS[upgrade];
    if clock.is_multiple_of(now_every) {
        let step = if l.now == l.aim && l.now == l.lag {
            toward(l.now, 0x80)
        } else {
            toward(l.now, l.aim)
        };
        l.now = l.now.wrapping_add(step);
    }
    if clock.is_multiple_of(lag_every) {
        match toward(l.lag, l.aim) {
            0 => {
                let step = toward(l.aim, l.now);
                l.lag = l.lag.wrapping_add(step);
                l.aim = l.aim.wrapping_add(step);
            }
            step => l.lag = l.lag.wrapping_add(step),
        }
    }
}

impl World {
    pub(crate) fn agent_update(&mut self, i: usize) {
        let p = self.ped_mut(i);
        p.clock = p.clock.wrapping_add(1);
        if p.levels[0].aim < 10 {
            p.clock &= 7;
        }
        // Health below 16 comes back one point at a time, faster with a better
        // chest upgrade (+0x3C bits 5..=6); none without one.
        let every = [None, Some(0x7F), Some(0x3F), Some(0x1F)][(p.mods as usize & 0x60) >> 5];
        if (0..0x10).contains(&(p.health as i16)) && p.kind & kind::AGENT != 0 {
            if let Some(mask) = every {
                p.health += (p.clock & mask == 0) as u16;
            }
        }
        let clock = p.clock;
        for (level, shift) in p.levels.iter_mut().zip([7, 9, 11]) {
            move_level(level, clock, (p.mods as usize >> shift) & 3);
        }
    }
}
