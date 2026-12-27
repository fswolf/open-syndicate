//! The game's pointer as a mouse cursor of the system's: its few pixels
//! made as big as the picture's are shown, so that whoever moves the mouse
//! sees it move at once, whatever the game is at.

/// A pointer in the picture's pixels: a colour, or nothing, each.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shape {
    pub width: usize,
    pub height: usize,
    /// The pixel that points.
    pub at: (usize, usize),
    pub pixels: Vec<Option<u32>>,
}

/// The same as the system wants it: red, green, blue, alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u16,
    pub height: u16,
    pub at: (u16, u16),
    pub rgba: Vec<u8>,
}

impl Shape {
    /// `by`: how many of the window's pixels one of the picture's is, across
    /// and down. A pixel of the window that lies on several is of each what
    /// it covers, and is there if half of it is or not at all: winit hands
    /// X a cursor's colours without its alpha worked into them, as X wants
    /// them, so that an edge half there would shine. `None` for a shape with
    /// nothing in it.
    pub fn image(&self, by: (f64, f64)) -> Option<Image> {
        let size = |n: usize, by: f64| (n as f64 * by).ceil().clamp(1.0, 2048.0) as usize;
        let (w, h) = (size(self.width, by.0), size(self.height, by.1));
        if self.pixels.iter().all(Option::is_none) {
            return None;
        }
        let (cols, rows) = (covers(self.width, w, by.0), covers(self.height, h, by.1));
        let mut rgba = Vec::with_capacity(w * h * 4);
        for row in &rows {
            for col in &cols {
                let mut sum = [0.0; 4];
                for &(y, down) in row {
                    for &(x, across) in col {
                        if let Some(c) = self.pixels[y * self.width + x] {
                            let part = across * down;
                            for (s, shift) in sum.iter_mut().zip([16, 8, 0]) {
                                *s += part * (c >> shift & 0xFF) as f64;
                            }
                            sum[3] += part;
                        }
                    }
                }
                let of = sum[3].max(f64::MIN_POSITIVE);
                rgba.extend(sum[..3].iter().map(|s| (s / of).round() as u8));
                rgba.push(if sum[3] > 0.499 { 255 } else { 0 });
            }
        }
        // The middle of the pixel that points.
        let at = |n: usize, by: f64, size: usize| ((n as f64 + 0.5) * by).min(size as f64 - 1.0);
        Some(Image {
            width: w as u16,
            height: h as u16,
            at: (at(self.at.0, by.0, w) as u16, at(self.at.1, by.1, h) as u16),
            rgba,
        })
    }
}

impl Image {
    /// Laid over a window's picture `w` wide, what it points with at a place there. What is past
    /// the edge is not drawn.
    pub fn lay(&self, buf: &mut [u32], w: usize, (x, y): (i32, i32)) {
        let (x, y) = (x - self.at.0 as i32, y - self.at.1 as i32);
        let rows = self.rgba.chunks_exact(4 * self.width.max(1) as usize);
        for (row, y) in rows.zip(y..) {
            for (dot, x) in row.chunks_exact(4).zip(x..) {
                if dot[3] == 0 || x < 0 || x >= w as i32 || y < 0 {
                    continue;
                }
                if let Some(at) = buf.get_mut(y as usize * w + x as usize) {
                    *at = dot[..3].iter().fold(0, |all, &c| all << 8 | c as u32);
                }
            }
        }
    }
}

/// For each of `size` pixels, `by` of which are one of `n`: which of those it
/// lies on and with how much of itself.
fn covers(n: usize, size: usize, by: f64) -> Vec<Vec<(usize, f64)>> {
    let of = |d: usize| {
        let (from, to) = (d as f64 / by, (d + 1) as f64 / by);
        (from as usize..n)
            .take_while(|&p| (p as f64) < to)
            .map(|p| (p, (to.min(p as f64 + 1.0) - from.max(p as f64)) * by))
            .filter(|c| c.1 > 1e-9)
            .collect()
    };
    (0..size).map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape() -> Shape {
        Shape {
            width: 2,
            height: 1,
            at: (1, 0),
            pixels: vec![Some(0xFF8000), None],
        }
    }

    #[test]
    fn whole_times_are_whole_pixels() {
        let i = shape().image((3.0, 2.0)).unwrap();
        assert_eq!((i.width, i.height, i.at), (6, 2, (4, 1)));
        let row = [[255, 128, 0, 255]; 3].concat();
        assert_eq!(i.rgba[..12], row);
        assert_eq!(i.rgba[24..36], row);
        assert!(i.rgba[12..24].iter().skip(3).step_by(4).all(|&a| a == 0));
    }

    #[test]
    fn an_edge_is_there_or_not() {
        let alphas = |by| {
            let i = shape().image((by, 1.0)).unwrap();
            assert_eq!(i.rgba[..3], [255, 128, 0]);
            let a: Vec<u8> = i.rgba[3..].iter().step_by(4).copied().collect();
            a
        };
        // The second pixel is half the first's, then less.
        assert_eq!(alphas(1.5), [255, 255, 0]);
        assert_eq!(alphas(1.25), [255, 0, 0]);
    }

    #[test]
    fn two_colours_meet_in_between() {
        let mut s = shape();
        s.pixels[1] = Some(0x0000FE);
        let i = s.image((1.5, 1.0)).unwrap();
        assert_eq!(i.rgba[4..8], [128, 64, 127, 255]);
    }

    #[test]
    fn it_is_laid_with_its_point_where_it_points() {
        let i = shape().image((1.0, 1.0)).unwrap();
        // (Its one pixel that is there is left of the one that points.)
        let mut buf = [0; 6];
        i.lay(&mut buf, 3, (2, 1));
        assert_eq!(buf, [0, 0, 0, 0, 0xFF8000, 0]);
        // Past an edge it is not on the other side.
        for at in [(0, 1), (4, 0), (1, 2), (1, -1)] {
            let mut buf = [0; 6];
            i.lay(&mut buf, 3, at);
            assert_eq!(buf, [0; 6], "{at:?}");
        }
    }

    #[test]
    fn nothing_is_no_cursor() {
        let mut s = shape();
        s.pixels = vec![None; 2];
        assert_eq!(s.image((1.0, 1.0)), None);
    }
}
