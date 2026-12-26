//! MAIN.EXE 0x31FC0, state 0x01: turn the next scenario step into a state.

use crate::{
    thing::{state, Why},
    World,
};

impl World {
    /// Reads the step at +0x26, sets the state (and the state to go to after
    /// it, +0x58) and a target or object, then moves +0x26 on; a step whose
    /// `next` is 0 restarts the chain at +0x28.
    pub(crate) fn fetch_scenario(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let at = self.ped(i).next_step;
        if at == 0 {
            return;
        }
        // The original adds the pointer to the table address as it is.
        let Some(sc) = at
            .is_multiple_of(8)
            .then(|| self.scenarios.get(at as usize / 8).copied())
            .flatten()
        else {
            return self.stop(i, Why::ScenarioPointer(at));
        };
        let [bx, by, bz, step_type] = sc.b;
        let in_vehicle = self.ped(i).vehicle != 0;
        // What the step leaves in ax, where it is not its own number.
        let mut left = None;
        match step_type {
            1 => {
                self.go(i, state::WALK, state::WALK);
                self.ped_mut(i).target = (
                    (bx as i16) * 128 + 64,
                    (by as i16) * 128 + 64,
                    (bz as i16) * 128,
                );
            }
            2 if in_vehicle => {}
            2 => self.go_with_object(i, 0x05, 0x06, sc.object_ptr),
            3 => self.go(i, 0x07, 0x07),
            4 => self.go_with_object(i, 0x0C, 0x0C, sc.object_ptr),
            5 => self.go_with_object(i, 0x0D, 0x0D, sc.object_ptr),
            6 => self.go_with_object(i, 0x05, 0x05, sc.object_ptr),
            // Reaching this step decides the mission: 7 loses it (0x104C0),
            // 11 wins it (0x10510).
            7 => {
                self.go(i, state::IDLE, state::IDLE);
                self.mission_failed();
            }
            11 => {
                self.go(i, state::IDLE, state::IDLE);
                self.mission_done();
            }
            8 => {
                self.go(i, 0x28, 0x28);
                self.ped_mut(i).target = ((bx >> 1) as i16, (by >> 1) as i16, (bz as i16) * 128);
            }
            9 => self.things[i].state = state::WANDER,
            10 => {
                self.things[i].state = 0x2A;
                self.ped_mut(i).object = 0x32;
            }
            // AR 0x3370D: an air raid, on the object if no point is given.
            12 if self.edition.revolt() => {
                let at = match (bx, by, bz) {
                    (0, 0, 0) => self.thing_at(sc.object_ptr).map(|t| (t.x, t.y)),
                    _ => Some((bx as i16 * 128, by as i16 * 128)),
                };
                left = at.map(|at| self.call_raid(at));
            }
            _ => {}
        }
        let p = self.ped_mut(i);
        p.next_step = if sc.next == 0 { p.loop_step } else { sc.next };
        // 0x32003 leaves the step type - 1 in eax; 0x32117 loads +0x28 into ax.
        self.left_in_ax = if sc.next == 0 {
            p.loop_step
        } else {
            left.unwrap_or(step_type.wrapping_sub(1) as u16)
        };
    }

    /// Enter state `to`, with `after` as the state to go to when it ends (+0x58).
    fn go(&mut self, i: usize, to: u8, after: u8) {
        self.things[i].state = to;
        self.ped_mut(i).after = after;
    }

    fn go_with_object(&mut self, i: usize, to: u8, after: u8, object: u16) {
        self.go(i, to, after);
        self.ped_mut(i).object = object;
    }
}
