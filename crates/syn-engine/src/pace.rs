//! How a loop with the calendar in it is held back: the first part of
//! MAIN.EXE 0x18810, which a mission's main loop and four of the screens
//! between missions call once a pass — five keys, then a wait for the
//! program's timer. (The rest of it is `calendar`.)
//!
//! The original waits inside the call; here the caller asks again until it
//! is let through.

/// The keyboard as the original keeps it (0x5E284 + a key's byte): held.
pub type Keys = [bool; 0x80];

/// What the keys F1 to F5 change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// 0x5537F, 0x60B4D, 0x60B4B: the samples, the tunes, the scanner's
    /// sound.
    pub samples: bool,
    pub music: bool,
    pub ring: bool,
    /// 0x55304: counts of the timer a pass takes, 0 to 12; below 3 nothing
    /// is waited for.
    pub speed: u32,
}

/// A pass looks at the keys twice, before its wait and after it, for different ones: a key
/// that has been down for this many looks, one after the other, has been seen by all of it.
pub const LOOKS: u32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Limiter {
    /// The key whose coming up is waited for.
    waits_for: Option<u8>,
    /// The keys were looked at in this pass. They are looked at once,
    /// before the wait: a key that goes down during it (most of a pass) is
    /// the loop's own to see first.
    seen: bool,
    /// The timer when the last pass was let through (0x60B50 counts from
    /// there).
    since: u32,
}

impl Limiter {
    /// A loop begins: the count from now (0x25222).
    pub fn begin(ticks: u32) -> Limiter {
        Limiter {
            since: ticks,
            ..Limiter::default()
        }
    }

    /// The key whose coming up the pass waits for.
    pub fn waits_for(&self) -> Option<u8> {
        self.waits_for
    }

    /// Whether the pass may go on; `ticks` is the timer, 1193182 / 16384 =
    /// 72.8 counts a second. Each key acts when it comes up again.
    ///
    /// With the speed at 3 or more the original waits until its timer has
    /// counted that far since the last pass — unless the count is still 0,
    /// so a machine that gets round the loop within one count of the timer
    /// would not wait at all. Here it always waits, as on the machines the
    /// game was made for (and as in DOSBox: 10.4 passes a second at 7).
    pub fn through(&mut self, keys: &Keys, ticks: u32, s: &mut Switches) -> bool {
        for scan in 0x3B..0x40u8 {
            if self.seen {
                break;
            }
            // F3 at 0 and F4 at 12 are not waited for either.
            let stuck = (scan == 0x3D && s.speed == 0) || (scan == 0x3E && s.speed >= 12);
            if self.waits_for.is_none() && keys[scan as usize] && !stuck {
                self.waits_for = Some(scan);
            }
            if self.waits_for == Some(scan) {
                if keys[scan as usize] {
                    return false;
                }
                self.waits_for = None;
                match scan {
                    0x3B => s.samples = !s.samples,
                    0x3C => s.music = !s.music,
                    0x3D => s.speed -= 1,
                    0x3E => s.speed += 1,
                    _ => s.ring = !s.ring,
                }
            }
        }
        self.seen = true;
        if s.speed >= 3 && ticks.wrapping_sub(self.since) < s.speed {
            return false;
        }
        (self.seen, self.since) = (false, ticks);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Switches = Switches {
        samples: true,
        music: true,
        ring: true,
        speed: 7,
    };

    #[test]
    fn a_pass_takes_the_speeds_counts_of_the_timer() {
        let (mut l, mut s) = (Limiter::begin(100), START);
        let keys = [false; 0x80];
        assert!(!l.through(&keys, 106, &mut s));
        assert!(l.through(&keys, 107, &mut s));
        // Seven from there, not from where it should have been.
        assert!(!l.through(&keys, 113, &mut s));
        assert!(l.through(&keys, 120, &mut s));
        assert!(!l.through(&keys, 126, &mut s));
        // Below 3 there is no wait.
        s.speed = 2;
        assert!(l.through(&keys, 120, &mut s));
    }

    #[test]
    fn a_key_acts_when_it_comes_up_and_holds_the_pass_till_then() {
        let (mut l, mut s) = (Limiter::begin(0), START);
        let mut keys = [false; 0x80];
        // F3 and F5 down: the pass stands, whatever the timer says.
        (keys[0x3D], keys[0x3F]) = (true, true);
        assert!(!l.through(&keys, 50, &mut s));
        keys[0x3D] = false;
        assert!(!l.through(&keys, 51, &mut s));
        assert_eq!((s.speed, s.ring), (6, true));
        keys[0x3F] = false;
        assert!(l.through(&keys, 52, &mut s));
        assert_eq!((s.speed, s.ring), (6, false));
        // F4 at 12 does nothing and is not waited for.
        s.speed = 12;
        keys[0x3E] = true;
        assert!(l.through(&keys, 64, &mut s));
        assert_eq!(s.speed, 12);
    }
}
