//! What a controller's buttons do in the game that the mouse and the keyboard have no one key
//! for (`crate::hand`; the panel's buttons are `syn_mission::Buttons`), and the pointer helped
//! along by it.

use super::*;
use crate::hand::{Place, Way};
use syn_engine::{ending::bit, pick::Target};
use syn_mission::{Buttons, Wish};

/// The pointer over somebody or something is this much slower.
const NEAR: f32 = 0.45;
/// How long the pointer takes to go where whoever it is on has gone: about a pass.
const AFTER: f32 = 0.08;
/// So near the edge of the map's part nobody is gone after: there the pointer moves the view.
const EDGE: i32 = 12;

#[derive(Default)]
pub(super) struct Helped {
    /// The panel's buttons.
    buttons: Buttons,
    /// Whom the pointer was left on, and where that was as a pass left it, and the view.
    on: Option<(u16, (i32, i32))>,
    view: (i16, i16),
    tick: u64,
    /// How far the pointer has yet to go after them.
    behind: (f32, f32),
}

impl Game {
    /// What a controller's buttons are for now.
    pub fn place(&self) -> Place {
        if self.covered() || self.notice.is_some() {
            return Place::Over;
        }
        if self.choosing() {
            return Place::Front;
        }
        if self.intro.is_some() {
            return Place::Film;
        }
        let over = bit::DONE | bit::FAILED;
        match &self.mission {
            Some(m) if m.world.ending.flags & over != 0 => Place::Decided,
            Some(_) => Place::Mission,
            None => Place::Screens,
        }
    }

    /// Where the pointer goes from where it is to be on the next place that way where a click
    /// does something, in the original's 640 x 400.
    pub fn next_spot(&self, way: Way) -> Option<(u16, u16)> {
        next(self.mouse, &self.menu.spots(), way)
    }

    /// One of the panel's buttons, for the pointer to be left where it is.
    pub fn wish(&mut self, what: Wish) {
        if let Some(m) = &self.mission {
            self.helped.buttons.wish(what, m);
        }
    }

    /// As much of what is wished for as can be done now.
    pub(super) fn wishes(&mut self) {
        if let Some(m) = &mut self.mission {
            self.helped.buttons.turn(m);
        }
    }

    /// All in a mission the pointer is helped with: everybody and everything but the player's
    /// own.
    fn others_there(&self) -> Vec<Target> {
        let Some(m) = &self.mission else {
            return Vec::new();
        };
        let w = &m.world;
        let own: Vec<u16> = w
            .team()
            .filter_map(|i| Some(w.things.get(i)?.ptr))
            .collect();
        let mut there = m.targets();
        there.retain(|t| !own.contains(&t.ptr));
        there
    }

    /// The part of its speed the pointer has where it is.
    pub fn eased(&self) -> f32 {
        let there = || self.others_there().iter().any(|t| t.has(self.mouse));
        match self.settings.pad_help && there() {
            true => NEAR,
            false => 1.0,
        }
    }

    /// How far the pointer goes by itself in so much time: with whomever it was left on, as they
    /// walk. `pushed`: one of the sticks is, and the pointer is the player's.
    pub fn goes_after(&mut self, pushed: bool, time: f32) -> (f32, f32) {
        let (view, tick) = match &self.mission {
            Some(m) if self.settings.pad_help => (m.world.view, m.world.tick),
            _ => {
                self.helped.on = None;
                return (0.0, 0.0);
            }
        };
        if pushed {
            // (The last of them is drawn over the others.)
            let there = self.others_there();
            let on = there.iter().rfind(|t| t.has(self.mouse));
            self.helped.on = on.map(|t| (t.ptr, t.at));
            (self.helped.view, self.helped.tick) = (view, tick);
            self.helped.behind = (0.0, 0.0);
            return (0.0, 0.0);
        }
        let h = &self.helped;
        if let (Some((ptr, was)), true) = (h.on, tick != h.tick) {
            let there = self.others_there();
            let (x, y) = (self.mouse.0 as i32, self.mouse.1 as i32);
            let (w, d) = (syn_mission::GAME.0 as i32, syn_mission::GAME.1 as i32);
            let left = syn_engine::command::PANEL_WIDTH as i32;
            let inside = (left + EDGE..w - EDGE).contains(&x) && (EDGE..d - EDGE).contains(&y);
            // (With the view moved they are elsewhere on the screen without having moved.)
            let now = there.iter().find(|t| t.ptr == ptr);
            let now = now.filter(|_| inside && view == h.view).map(|t| t.at);
            let h = &mut self.helped;
            if let Some(at) = now {
                h.behind.0 += (at.0 - was.0) as f32;
                h.behind.1 += (at.1 - was.1) as f32;
            }
            h.on = now.map(|at| (ptr, at));
            h.tick = tick;
        }
        let behind = &mut self.helped.behind;
        let part = (time / AFTER).min(1.0);
        let go = (behind.0 * part, behind.1 * part);
        *behind = (behind.0 - go.0, behind.1 - go.1);
        go
    }
}

/// Of some places the next one that way: the nearest, those straight on before those to the
/// side. (From the place the pointer is on, if it is on one.) Its middle.
fn next(from: (u16, u16), spots: &[[u16; 4]], way: Way) -> Option<(u16, u16)> {
    let (x, y) = (from.0 as i32, from.1 as i32);
    let of = |r: &[u16; 4]| r.map(|v| v as i32);
    // (The pointer is at an even place there: of the least of them, a corner's own.)
    let on = |r: &[i32; 4]| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
    let here = spots.iter().map(of).rfind(on).unwrap_or([x, y, x, y]);
    // The way made one to the right.
    let turned = |r: [i32; 4]| match way {
        Way::Right => r,
        Way::Left => [-r[2], r[1], -r[0], r[3]],
        Way::Down => [r[1], r[0], r[3], r[2]],
        Way::Up => [-r[3], r[0], -r[1], r[2]],
    };
    let here = turned(here);
    let middle = |r: &[i32; 4]| ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
    let far = |r: &[i32; 4]| {
        let ahead = (r[0] - here[2]).max(0);
        let beside = (r[1] - here[3]).max(here[1] - r[3]).max(0);
        let (a, b) = (middle(r), middle(&here));
        // (Of those as near, the one that is most in line.)
        let off = (a.1 - b.1).abs();
        (ahead + 3 * beside) * 4 + off + (a.0 - b.0) / 4
    };
    let on_that_way = spots.iter().map(of).filter(|&r| {
        let t = turned(r);
        // (Its middle is past ours, and it does not lie round it.)
        middle(&t).0 > middle(&here).0 && t[2] > here[2]
    });
    let (cx, cy) = middle(&on_that_way.min_by_key(|&r| far(&turned(r)))?);
    Some((cx as u16, cy as u16))
}

#[cfg(test)]
#[path = "pad_tests.rs"]
mod tests;
