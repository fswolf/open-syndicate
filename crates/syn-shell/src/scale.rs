//! The game's picture put into the window: where, how big, and how the
//! pixels in between are made (`Settings`' scaling, aspect and filter).
//!
//! The picture is made one axis at a time. For each column of the window
//! there is a column of the picture and how much of the next one to blend
//! in, and the same for the rows; the picture's rows are first made as wide
//! as they will be shown, then the window's rows are made from those. The
//! work is shared out over the machine's cores.

use crate::settings::{Aspect, Filter, Scaling};

/// A place in the window. It may run past the window's right and bottom
/// (a window smaller than the picture): what does not fit is not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// Where a picture of `src` pixels goes in a window of `win`.
pub fn place(win: (usize, usize), src: (usize, usize), scaling: Scaling, aspect: Aspect) -> Rect {
    let (ww, wh) = (win.0.max(1), win.1.max(1));
    // The picture's shape, in pixels it would have at one time its size.
    let shape = match aspect {
        Aspect::Square => src,
        Aspect::Monitor => (src.0, src.1 * 6 / 5),
    };
    let (w, h) = match scaling {
        Scaling::Integer => {
            let z = (ww / shape.0).min(wh / shape.1).max(1);
            (shape.0 * z, shape.1 * z)
        }
        // The side that fills the window is the window's; the other is in
        // proportion, to the nearest pixel.
        Scaling::Fit => {
            if ww * shape.1 <= wh * shape.0 {
                (ww, ((ww * shape.1 + shape.0 / 2) / shape.0).max(1))
            } else {
                (((wh * shape.0 + shape.1 / 2) / shape.1).max(1), wh)
            }
        }
        Scaling::Stretch => (ww, wh),
    };
    Rect {
        x: ww.saturating_sub(w) / 2,
        y: wh.saturating_sub(h) / 2,
        w,
        h,
    }
}

impl Rect {
    /// The picture's pixel under a point of the window, for a picture of
    /// `src` pixels shown here; a point outside is at the nearest edge,
    /// and no further than `edge`.
    pub fn pixel(&self, at: (f64, f64), src: (usize, usize), edge: (u16, u16)) -> (u16, u16) {
        let on = |m: f64, o: usize, shown: usize, n: usize, edge: u16| {
            let p = ((m - o as f64) * n as f64 / shown.max(1) as f64).floor();
            (p.max(0.0) as u32).min(edge as u32) as u16
        };
        (
            on(at.0, self.x, self.w, src.0, edge.0),
            on(at.1, self.y, self.h, src.1, edge.1),
        )
    }
}

/// For each of `shown` pixels along an axis: the pixel of the `n` it is
/// made of, and how much (of 256) of the one after is blended in.
fn axis(n: usize, shown: usize, filter: Filter) -> Vec<(u32, u32)> {
    let scale = shown as f64 / n as f64;
    (0..shown)
        .map(|d| {
            // The middle of the shown pixel, in the picture's pixels.
            let p = (d as f64 + 0.5) / scale;
            let nearest = ((p.floor() as usize).min(n - 1) as u32, 0);
            // Measured from the middle of a pixel: between which two it
            // lies, and how far along.
            let c = p - 0.5;
            let (at, t) = (c.floor(), c - c.floor());
            let t = match filter {
                Filter::Nearest => return nearest,
                Filter::Smooth => t,
                // The blend squeezed into the one shown pixel that
                // straddles the border between two of the picture's. Made
                // smaller, a picture cannot be sharp: it is blended.
                _ if scale <= 1.0 => t,
                _ => ((t - 0.5) * scale + 0.5).clamp(0.0, 1.0),
            };
            let weight = (t * 256.0).round() as u32;
            if at < 0.0 {
                (0, 0)
            } else if at as usize >= n - 1 {
                (n as u32 - 1, 0)
            } else if weight == 256 {
                (at as u32 + 1, 0)
            } else {
                (at as u32, weight)
            }
        })
        .collect()
}

/// Two colours blended: `w` of 256 of `b`.
fn blend(a: u32, b: u32, w: u32) -> u32 {
    let rb = ((a & 0xFF00FF) * (256 - w) + (b & 0xFF00FF) * w) >> 8 & 0xFF00FF;
    let g = ((a & 0x00FF00) * (256 - w) + (b & 0x00FF00) * w) >> 8 & 0x00FF00;
    rb | g
}

/// Scale2x and Scale3x: each pixel made 2 x 2 or 3 x 3, its corners (and at
/// 3, its sides) taking a neighbour's colour where two neighbours that meet
/// there are the same. A pixel past the picture's edge is the edge's.
pub fn epx(src: &[u32], w: usize, h: usize, times: usize) -> Vec<u32> {
    let at = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, w as isize - 1), y.clamp(0, h as isize - 1));
        src[y as usize * w + x as usize]
    };
    let mut out = vec![0; w * times * h * times];
    for y in 0..h as isize {
        for x in 0..w as isize {
            let [a, b, c] = [at(x - 1, y - 1), at(x, y - 1), at(x + 1, y - 1)];
            let [d, e, f] = [at(x - 1, y), at(x, y), at(x + 1, y)];
            let [g, hh, i] = [at(x - 1, y + 1), at(x, y + 1), at(x + 1, y + 1)];
            let pick = |cond: bool, v: u32| if cond { v } else { e };
            let cell: [u32; 9] = if b == hh || d == f {
                [e; 9]
            } else if times == 2 {
                [
                    pick(d == b, d),
                    pick(b == f, f),
                    pick(d == hh, d),
                    pick(hh == f, f),
                    e,
                    e,
                    e,
                    e,
                    e,
                ]
            } else {
                [
                    pick(d == b, d),
                    pick((d == b && e != c) || (b == f && e != a), b),
                    pick(b == f, f),
                    pick((d == b && e != g) || (d == hh && e != a), d),
                    e,
                    pick((b == f && e != i) || (hh == f && e != c), f),
                    pick(d == hh, d),
                    pick((d == hh && e != i) || (hh == f && e != g), hh),
                    pick(hh == f, f),
                ]
            };
            for (k, &v) in cell[..times * times].iter().enumerate() {
                let (ox, oy) = (
                    x as usize * times + k % times,
                    y as usize * times + k / times,
                );
                out[oy * w * times + ox] = v;
            }
        }
    }
    out
}

/// What is kept from one showing to the next.
#[derive(Default)]
pub struct Scaler {
    /// The axes last worked out, and what for.
    made: Option<((usize, usize), Rect, Filter)>,
    cols: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
    /// The picture's rows at the width shown.
    wide: Vec<u32>,
}

/// How many threads the work is shared between.
fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8)
}

impl Scaler {
    /// A picture of `sw` x `sh` shown at `rect` of a window `dw` x `dh`;
    /// the rest of the window is `ground`.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        dst: &mut [u32],
        (dw, dh): (usize, usize),
        src: &[u32],
        (sw, sh): (usize, usize),
        rect: Rect,
        filter: Filter,
        ground: u32,
    ) {
        if dw == 0 || dh == 0 || sw == 0 || sh == 0 || rect.w == 0 || rect.h == 0 {
            dst.fill(ground);
            return;
        }
        let bigger;
        let (src, sw, sh, filter) = match filter {
            Filter::Scale2x | Filter::Scale3x => {
                let times = if filter == Filter::Scale2x { 2 } else { 3 };
                bigger = epx(src, sw, sh, times);
                (&bigger[..], sw * times, sh * times, Filter::Sharp)
            }
            _ => (src, sw, sh, filter),
        };
        if self.made != Some(((sw, sh), rect, filter)) {
            self.cols = axis(sw, rect.w, filter);
            self.rows = axis(sh, rect.h, filter);
            self.made = Some(((sw, sh), rect, filter));
        }
        // What of the place is inside the window.
        let (x0, y0) = (rect.x.min(dw), rect.y.min(dh));
        let (w, h) = (rect.w.min(dw - x0), rect.h.min(dh - y0));
        let cols = &self.cols[..w];
        let rows = &self.rows[..h];
        let share = |n: usize| n.div_ceil(threads()).max(1);
        // The picture's rows, as wide as shown.
        self.wide.resize(sh * w, 0);
        if w > 0 {
            std::thread::scope(|s| {
                let n = share(sh);
                let parts = self.wide.chunks_mut(w * n).zip(src.chunks(sw * n));
                for (wide, src) in parts {
                    s.spawn(move || {
                        for (out, row) in wide.chunks_mut(w).zip(src.chunks(sw)) {
                            for (o, &(at, weight)) in out.iter_mut().zip(cols) {
                                let at = at as usize;
                                *o = match weight {
                                    0 => row[at],
                                    _ => blend(row[at], row[at + 1], weight),
                                };
                            }
                        }
                    });
                }
            });
        }
        // The window's rows.
        let wide = &self.wide;
        std::thread::scope(|s| {
            let n = share(dh);
            for (part, lines) in dst[..dw * dh].chunks_mut(dw * n).enumerate() {
                s.spawn(move || {
                    for (y, line) in lines.chunks_mut(dw).enumerate() {
                        let y = part * n + y;
                        if y < y0 || y >= y0 + h || w == 0 {
                            line.fill(ground);
                            continue;
                        }
                        line[..x0].fill(ground);
                        line[x0 + w..].fill(ground);
                        let (at, weight) = rows[y - y0];
                        let upper = &wide[at as usize * w..][..w];
                        let out = &mut line[x0..x0 + w];
                        if weight == 0 {
                            out.copy_from_slice(upper);
                        } else {
                            let lower = &wide[(at as usize + 1) * w..][..w];
                            for ((o, &a), &b) in out.iter_mut().zip(upper).zip(lower) {
                                *o = blend(a, b, weight);
                            }
                        }
                    }
                });
            }
        });
    }
}

/// Nearest-neighbour upscale of src (sw x sh) by `z` into dst, centred, rest filled with BG.
pub fn present_scaled(
    dst: &mut [u32],
    dw: usize,
    dh: usize,
    src: &[u32],
    sw: usize,
    sh: usize,
    z: usize,
) {
    dst.fill(crate::BG);
    let (ox, oy) = (
        (dw.saturating_sub(sw * z)) / 2,
        (dh.saturating_sub(sh * z)) / 2,
    );
    for y in 0..(sh * z).min(dh) {
        let srow = (y / z) * sw;
        let drow = (y + oy) * dw;
        if y + oy >= dh {
            break;
        }
        for x in 0..(sw * z).min(dw - ox) {
            dst[drow + ox + x] = src[srow + x / z];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: (usize, usize) = (640, 400);

    #[test]
    fn where_the_picture_goes() {
        use {Aspect::*, Scaling::*};
        let r = |x, y, w, h| Rect { x, y, w, h };
        // Whole multiples: 1920 / 640 is 3, 1080 / 400 is 2: twice.
        assert_eq!(
            place((1920, 1080), GAME, Integer, Square),
            r(320, 140, 1280, 800)
        );
        // As 4:3 the picture is 640 x 480: 1080 / 480 is 2.
        assert_eq!(
            place((1920, 1080), GAME, Integer, Monitor),
            r(320, 60, 1280, 960)
        );
        // A window too small still gets the picture once, from its corner.
        assert_eq!(place((500, 300), GAME, Integer, Square), r(0, 0, 640, 400));
        // Fit: 1080 high, 1080 x 640 / 400 = 1728 wide; as 4:3, 1440.
        assert_eq!(place((1920, 1080), GAME, Fit, Square), r(96, 0, 1728, 1080));
        assert_eq!(
            place((1920, 1080), GAME, Fit, Monitor),
            r(240, 0, 1440, 1080)
        );
        // A tall window: 800 wide, 500 high.
        assert_eq!(place((800, 1000), GAME, Fit, Square), r(0, 250, 800, 500));
        assert_eq!(
            place((1920, 1080), GAME, Stretch, Monitor),
            r(0, 0, 1920, 1080)
        );
    }

    #[test]
    fn the_mouse_on_the_picture() {
        let rect = Rect {
            x: 96,
            y: 0,
            w: 1728,
            h: 1080,
        };
        let edge = (0x27E, 0x18E);
        // 2.7 window pixels to one of the picture's.
        assert_eq!(rect.pixel((96.0, 0.0), GAME, edge), (0, 0));
        assert_eq!(rect.pixel((98.6, 2.6), GAME, edge), (0, 0));
        assert_eq!(rect.pixel((98.8, 2.8), GAME, edge), (1, 1));
        assert_eq!(rect.pixel((960.0, 540.0), GAME, edge), (320, 200));
        // Outside the picture: its edge, which for the game is one short
        // of the last column and row.
        assert_eq!(rect.pixel((10.0, -5.0), GAME, edge), (0, 0));
        assert_eq!(rect.pixel((1900.0, 1079.9), GAME, edge), (0x27E, 0x18E));
    }

    fn shown(src: &[u32], sw: usize, sh: usize, w: usize, h: usize, filter: Filter) -> Vec<u32> {
        let mut out = vec![7; w * h];
        let rect = Rect { x: 0, y: 0, w, h };
        Scaler::default().show(&mut out, (w, h), src, (sw, sh), rect, filter, 0);
        out
    }

    #[test]
    fn whole_multiples_are_whole_pixels() {
        let src = [1, 2, 3, 4, 5, 6];
        let twice = [
            1, 1, 2, 2, 3, 3, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 4, 4, 5, 5, 6, 6,
        ];
        assert_eq!(shown(&src, 3, 2, 6, 4, Filter::Nearest), twice);
        // Sharp blends only a shown pixel that straddles two of the
        // picture's: at whole multiples there is none.
        let colours = [0x102030, 0xF0E0D0, 0x00FF00, 0x0000FF, 0xFF0000, 0x808080];
        for times in 1..=5 {
            let nearest = shown(&colours, 3, 2, 3 * times, 2 * times, Filter::Nearest);
            assert_eq!(
                shown(&colours, 3, 2, 3 * times, 2 * times, Filter::Sharp),
                nearest
            );
        }
        assert_eq!(shown(&colours, 3, 2, 3, 2, Filter::Smooth), colours);
    }

    #[test]
    fn in_between_is_blended() {
        // Two pixels shown as four. Smooth: the middles of the shown
        // pixels are a quarter and three quarters of the way from the
        // first's middle to the second's (64 and 192 of 256); the outer
        // two lie beyond the middles and are the pixels themselves.
        let src = [0x000000, 0xFFFFFF];
        let grey = |v: u32| v << 16 | v << 8 | v;
        let smooth = [
            grey(0),
            grey((255 * 64) >> 8),
            grey((255 * 192) >> 8),
            grey(255),
        ];
        assert_eq!(shown(&src, 2, 1, 4, 1, Filter::Smooth), smooth);
        // Two pixels shown as five, sharp: the third straddles the border
        // evenly — half and half; the others are whole.
        let sharp = [
            grey(0),
            grey(0),
            grey((255 * 128) >> 8),
            grey(255),
            grey(255),
        ];
        assert_eq!(shown(&src, 2, 1, 5, 1, Filter::Sharp), sharp);
        // Down the picture the same.
        assert_eq!(shown(&src, 1, 2, 1, 5, Filter::Sharp), sharp);
    }

    #[test]
    fn the_rest_of_the_window_is_ground() {
        let mut out = vec![7; 6 * 4];
        let rect = Rect {
            x: 1,
            y: 1,
            w: 4,
            h: 2,
        };
        Scaler::default().show(&mut out, (6, 4), &[1, 2], (2, 1), rect, Filter::Nearest, 9);
        let expect = [
            9, 9, 9, 9, 9, 9, 9, 1, 1, 2, 2, 9, 9, 1, 1, 2, 2, 9, 9, 9, 9, 9, 9, 9,
        ];
        assert_eq!(out, expect);
        // A place that runs past the window is cut off there.
        let mut out = vec![7; 3 * 2];
        let rect = Rect {
            x: 1,
            y: 1,
            w: 4,
            h: 2,
        };
        Scaler::default().show(&mut out, (3, 2), &[1, 2], (2, 1), rect, Filter::Nearest, 9);
        assert_eq!(out, [9, 9, 9, 9, 1, 1]);
    }

    #[test]
    fn whole_multiples_show_what_was_shown_before_there_were_settings() {
        // Whole multiples, square pixels, the nearest pixel: the viewer's
        // one way of old (`present_scaled`), pixel for pixel, in windows
        // bigger than the picture, of another shape, and too small.
        let (sw, sh) = (64, 40);
        let src: Vec<u32> = (0..sw * sh)
            .map(|i| (i as u32).wrapping_mul(2654435761) >> 8)
            .collect();
        for (w, h) in [(128, 80), (150, 90), (50, 30), (400, 130), (64, 40)] {
            let rect = place((w, h), (sw, sh), Scaling::Integer, Aspect::Square);
            let (mut new, mut old) = (vec![1; w * h], vec![2; w * h]);
            Scaler::default().show(
                &mut new,
                (w, h),
                &src,
                (sw, sh),
                rect,
                Filter::Nearest,
                crate::BG,
            );
            present_scaled(&mut old, w, h, &src, sw, sh, rect.w / sw);
            assert!(new == old, "{w} x {h}");
        }
    }

    #[test]
    fn scale2x_rounds_a_corner() {
        // A in a corner of B. A's neighbours above and to its left are
        // the edge, so A again; right and below are B, and they are the
        // same: the quarter of A between them becomes B. Nothing else
        // changes: each B has two opposite neighbours alike.
        let (a, b) = (1, 2);
        let twice = [a, a, b, b, a, b, b, b, b, b, b, b, b, b, b, b];
        assert_eq!(epx(&[a, b, b, b], 2, 2, 2), twice);
        // Three times, A's nine: the corner between the two Bs becomes B,
        // and so do the middles of the two sides that meet there (each
        // has a B beside it that equals the B at the corner's other side,
        // and A differs from the pixel beyond). The other six stay A.
        let thrice = epx(&[a, b, b, b], 2, 2, 3);
        assert_eq!(thrice[..6], [a, a, a, b, b, b]);
        assert_eq!(thrice[6..12], [a, a, b, b, b, b]);
        assert_eq!(thrice[12..18], [a, b, b, b, b, b]);
        assert!(thrice[18..].iter().all(|&v| v == b));
        // A flat picture stays flat.
        assert_eq!(epx(&[5; 6], 3, 2, 3), [5; 54]);
    }
}

#[cfg(test)]
mod timing {
    use super::*;

    /// How long a showing takes at 3840 x 2160: `cargo test --release -p
    /// syn-viewer timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn at_3840_by_2160() {
        let src: Vec<u32> = (0..640 * 400)
            .map(|i| (i as u32).wrapping_mul(2654435761) >> 8)
            .collect();
        let (dw, dh) = (3840, 2160);
        let mut out = vec![0u32; dw * dh];
        for filter in [
            Filter::Nearest,
            Filter::Sharp,
            Filter::Smooth,
            Filter::Scale2x,
            Filter::Scale3x,
        ] {
            for scaling in [Scaling::Integer, Scaling::Fit] {
                let rect = place((dw, dh), (640, 400), scaling, Aspect::Monitor);
                let mut scaler = Scaler::default();
                scaler.show(&mut out, (dw, dh), &src, (640, 400), rect, filter, 0);
                let start = std::time::Instant::now();
                for _ in 0..10 {
                    scaler.show(&mut out, (dw, dh), &src, (640, 400), rect, filter, 0);
                }
                println!(
                    "{filter:?} {scaling:?}: {:.1} ms",
                    start.elapsed().as_secs_f64() * 100.0
                );
            }
        }
    }
}
