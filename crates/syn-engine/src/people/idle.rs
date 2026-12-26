//! States in which a person does nothing, or waits.

use crate::{
    thing::{flag, state, Why},
    World,
};

impl World {
    /// 0x31F60, state 0x00.
    pub(crate) fn idle(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        self.things[i].flags &= !flag::BUSY;
        self.anim_advance(i);
        self.things[i].state = self.take_event(i);
    }

    /// 0x330D0, state 0x1A.
    pub(crate) fn inactive(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        self.things[i].flags |= flag::BUSY | flag::DOWN;
        if self.edition.revolt() {
            // AR 0x346CC: nobody's any more.
            self.ped_mut(i).leader = 0;
        }
        self.anim_advance(i);
    }

    /// 0x33B40, state 0x21 (after a lethal tile): stand until the animation
    /// reaches a frame flagged as last, then become inactive and out of play.
    pub(crate) fn dying(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        if self.anim_advance(i) {
            let t = &mut self.things[i];
            t.state = state::INACTIVE;
            t.flags |= flag::OUT;
        }
    }

    /// 0x32890, state 0x0C: stand until on the same tile as the object
    /// (+0x2C); then state 0x0D with +0x2C reused as a count of 20.
    pub(crate) fn wait_for_object(&mut self, i: usize) {
        self.ped_mut(i).speed = 0;
        let object = self.ped(i).object;
        let Some((x, y)) = self.place_of(object) else {
            return self.stop(i, Why::Object(object));
        };
        let t = self.things[i];
        if (t.x >> 8, t.y >> 8) == (x >> 8, y >> 8) {
            self.things[i].state = 0x0D;
            self.ped_mut(i).object = 0x14;
        }
        self.things[i].state = self.take_event(i);
    }

    /// 0x328E0, state 0x0D: count +0x2C down; at 0 (or with a value above
    /// 500 in it) put the weapon away and go on to the next state.
    pub(crate) fn wait_out(&mut self, i: usize) {
        let p = self.ped_mut(i);
        p.speed = 0;
        if p.object == 0 || p.object > 0x1F4 {
            (p.in_hand, p.firing) = (0, 0);
            self.state_done(i);
        } else {
            p.object -= 1;
        }
        self.things[i].state = self.take_event(i);
    }

    /// 0x33F70, state 0x2A (scenario step type 10 starts it with 50): count
    /// +0x2C down; at 0 (or above 500) state 0x0D with a count of 50.
    pub(crate) fn wait_then_wait(&mut self, i: usize) {
        let p = self.ped_mut(i);
        p.speed = 0;
        if p.object == 0 || p.object > 0x1F4 {
            p.object = 0x32;
            self.things[i].state = 0x0D;
        } else {
            p.object -= 1;
        }
        self.things[i].state = self.take_event(i);
        // 0x30600 returns the state in ax.
        self.left_in_ax = self.things[i].state as u16;
    }
}
