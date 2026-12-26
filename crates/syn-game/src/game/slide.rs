//! Smooth movement: a mission's picture between two of its passes (`syn_engine::between`), for
//! every turn there is time for. By the settings, and not the original's.

use super::*;
use syn_engine::{between::WHOLE, glow::Light, reach::Hints};

/// How far the picture has got.
#[derive(Default)]
pub(super) struct Slide {
    /// The time of this turn, and of the one in which the last pass was drawn.
    pub now: Duration,
    pub pass: Duration,
    /// What part of the way the picture there is shows; `None`: no picture of a pass yet.
    shown: Option<i32>,
}

/// So many counts of the program's timer.
pub(super) fn counts(n: u32) -> Duration {
    Duration::from_nanos(n as u64 * 16_384 * 1_000_000_000 / 1_193_182)
}

impl Game {
    /// Whether the picture moves by itself between the passes.
    pub fn slides(&self) -> bool {
        self.settings.smooth && self.mission.is_some()
    }

    /// What part of the way to the next pass this turn is, if that is wanted. A pass takes as
    /// many counts of the timer as the speed is; below 3 it does not wait, and there is no time
    /// between two.
    fn part(&self) -> Option<i32> {
        let speed = self.mission.as_ref()?.switches().speed;
        if !self.slides() {
            return None;
        }
        let (gone, all) = (
            self.slide.now.saturating_sub(self.slide.pass),
            counts(speed),
        );
        let part = match speed {
            0..=2 => WHOLE as u128,
            _ => gone.as_nanos() * WHOLE as u128 / all.as_nanos(),
        };
        Some(part.min(WHOLE as u128) as i32)
    }

    /// The mission's picture as it is to be seen now, but for a pointer, the light on it, and what
    /// is shown of a Persuadertron's reach.
    pub(super) fn mission_picture(&mut self) -> Option<(Indexed, Option<Light>, Option<Hints>)> {
        let part = self.part();
        self.slide.shown = part;
        let m = self.mission.as_mut()?;
        Some(match part {
            Some(part) => (
                m.picture_between(part),
                m.light_between(part),
                m.hints_between(part),
            ),
            None => (m.picture(), m.light().cloned(), m.hints().cloned()),
        })
    }

    /// No pass was drawn in this turn: the picture moved on. Whether it is another.
    pub(super) fn slide(&mut self) -> bool {
        if self.intro.is_some() || !self.slides() || self.part() == self.slide.shown {
            return false;
        }
        let before = std::mem::take(&mut self.picture);
        self.paint();
        before != self.picture
    }
}

#[cfg(test)]
#[path = "slide_tests.rs"]
mod tests;
