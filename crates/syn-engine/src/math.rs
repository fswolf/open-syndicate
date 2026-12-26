//! Integer maths ported from MAIN.EXE. Everything here is pure.

use crate::tables::{ATAN, ISQRT_GUESS, SIN};

/// Sprite direction 0..8 for a facing byte (verified on 7,950 saved people).
pub fn dir_of(facing: u8) -> u16 {
    ((facing as u16 + 16) >> 5) & 7
}

/// 0x4FAD9: heading of (dx, dy) in 256-per-turn units, 0 = +y, 64 = +x.
pub fn atan(dx: i16, dy: i16) -> u16 {
    if dx == 0 && dy == 0 {
        return 0;
    }
    let t = |a: i32, b: i32| ATAN[((a << 8) / b) as usize]; // a <= b
    let (ax, bx) = (dx as i32, -(dy as i32));
    match (ax >= 0, bx >= 0) {
        (true, true) if ax >= bx => t(bx, ax) + 0x40,
        (true, true) => 0x80 - t(ax, bx),
        (true, false) if ax >= -bx => 0x40 - t(-bx, ax),
        (true, false) => t(ax, -bx),
        (false, true) if -ax >= bx => 0xC0 - t(bx, -ax),
        (false, true) => t(-ax, bx) + 0x80,
        (false, false) if -ax >= -bx => t(-bx, -ax) + 0xC0,
        (false, false) => (0x100 - t(-ax, -bx)) & 0xFF,
    }
}

/// 0x4FC4B: integer square root by Newton's method from a table guess.
pub fn isqrt(n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let mut b = ISQRT_GUESS[n.ilog2() as usize] as u32;
    loop {
        let q = n / b;
        if q as i32 >= b as i32 {
            return b;
        }
        b = (b + q) >> 1;
    }
}

/// 0x17510: length of (dx, dy), as the 16 bits the callers keep.
pub fn dist(dx: i16, dy: i16) -> u16 {
    let (dx, dy) = (dx as i32, dy as i32);
    isqrt(dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as u32) as u16
}

/// 0x29390: (x, y) moved `speed` units along `heading`, with 16-bit wraparound.
/// The game's cosine table (0x5AD60) equals the sine table read 64 entries on.
pub fn step_along(x: i16, y: i16, heading: u8, speed: i32) -> (i16, i16) {
    let h = heading as usize;
    (
        x.wrapping_add(((SIN[h] as i32 * speed) >> 8) as i16),
        y.wrapping_add(((SIN[(h + 64) & 255] as i32 * speed) >> 8) as i16),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atan_axes_and_diagonals() {
        for (dx, dy, want) in [
            (0, 5, 0),
            (5, 5, 32),
            (5, 0, 64),
            (5, -5, 96),
            (0, -5, 128),
            (-5, -5, 160),
            (-5, 0, 192),
            (-5, 5, 224),
        ] {
            assert_eq!(atan(dx, dy), want, "({dx},{dy})");
        }
    }

    #[test]
    fn atan_tracks_true_angle_within_one_step() {
        for dx in -90i16..=90 {
            for dy in -90i16..=90 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let t = (dx as f64).atan2(dy as f64) / std::f64::consts::TAU * 256.0;
                let d = (atan(dx, dy) as f64 - t).rem_euclid(256.0);
                assert!(d.min(256.0 - d) <= 1.5, "({dx},{dy}) -> {}", atan(dx, dy));
            }
        }
    }

    #[test]
    fn sine_table_is_truncated_256_sin() {
        for (i, &v) in SIN.iter().enumerate() {
            let s = (256.0 * (i as f64 * std::f64::consts::TAU / 256.0).sin()).trunc() as i16;
            assert_eq!(v, s, "entry {i}");
        }
    }

    #[test]
    fn dir_bins() {
        let d = [0, 15, 16, 64, 239, 240].map(dir_of);
        assert_eq!(d, [0, 0, 1, 2, 7, 0]);
    }

    /// The game's routine is the exact floor square root over its whole input range.
    #[test]
    fn isqrt_is_floor_sqrt() {
        let check = |n: u32| assert_eq!(isqrt(n), n.isqrt(), "n = {n}");
        (0..=1 << 20).for_each(check);
        for bit in 20..32 {
            for d in -2000i64..=2000 {
                let n = (1i64 << bit) + d * 37;
                if (0..=u32::MAX as i64).contains(&n) {
                    check(n as u32);
                }
            }
        }
        // Every perfect square and its neighbours.
        for r in 1u32..=65535 {
            check(r * r);
            check(r * r - 1);
            check((r * r).saturating_add(1));
        }
        check(u32::MAX);
    }

    #[test]
    fn dist_does_not_overflow() {
        assert_eq!(dist(i16::MIN, i16::MIN), (2u32.pow(31).isqrt()) as u16);
        assert_eq!(dist(3, -4), 5);
    }
}
