//! MAIN.EXE 0x33DC0, state 0x28: wait until an agent enters a zone.
//!
//! The zone is 5 tiles wide and 7 deep from the tile in the target fields
//! (+0x2E, +0x30 hold tile numbers here). One row of it is looked at per tick.
//! Any person with the agent bit standing exactly at height +0x32 ends the wait.

use crate::{grid::DIM, thing::kind, World};

impl World {
    pub(crate) fn trigger_zone(&mut self, i: usize) {
        let p = self.ped_mut(i);
        p.speed = 0;
        p.counter = if (0..=5).contains(&(p.counter as i16)) {
            p.counter + 1
        } else {
            0
        };
        let (tx, ty, z) = (p.target.0 as i32, p.target.1 as i32, p.target.2);
        let row = (ty + p.counter as i16 as i32) << 7;
        for column in 0..5 {
            // An index past the grid reads the tables that follow it in the
            // original; no saved zone reaches that far, and here it is empty.
            let Some(cell) = usize::try_from(tx + column + row)
                .ok()
                .filter(|&c| c < DIM * DIM)
            else {
                continue;
            };
            let found = self.grid.at(cell).iter().any(|&j| {
                let t = &self.things[j as usize];
                t.z == z && t.ped().is_some_and(|q| q.kind & kind::AGENT != 0)
            });
            if found {
                return self.state_done(i);
            }
        }
        self.things[i].state = self.take_event(i);
    }
}
