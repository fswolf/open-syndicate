//! Indexed images, VGA palettes, and the bitplane encodings Syndicate uses.

use crate::Error;

/// 8-bit indexed image. `None`-style transparency is expressed by `mask`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexed {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    /// true = opaque. Same length as `pixels`.
    pub opaque: Vec<bool>,
}

impl Indexed {
    pub fn new(width: usize, height: usize) -> Self {
        Indexed {
            width,
            height,
            pixels: vec![0; width * height],
            opaque: vec![false; width * height],
        }
    }
    pub fn set(&mut self, x: usize, y: usize, c: u8) {
        let i = y * self.width + x;
        self.pixels[i] = c;
        self.opaque[i] = true;
    }
    /// Horizontal mirror.
    pub fn mirrored(&self) -> Indexed {
        let mut o = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let (a, b) = (y * self.width + x, y * self.width + self.width - 1 - x);
                o.pixels[a] = self.pixels[b];
                o.opaque[a] = self.opaque[b];
            }
        }
        o
    }
    /// Draw `src` onto self at (x, y), honouring transparency and clipping.
    pub fn blit(&mut self, src: &Indexed, x: isize, y: isize) {
        for sy in 0..src.height {
            let dy = y + sy as isize;
            if dy < 0 || dy >= self.height as isize {
                continue;
            }
            for sx in 0..src.width {
                let dx = x + sx as isize;
                if dx < 0 || dx >= self.width as isize {
                    continue;
                }
                let si = sy * src.width + sx;
                if src.opaque[si] {
                    self.set(dx as usize, dy as usize, src.pixels[si]);
                }
            }
        }
    }
}

/// 256-entry VGA palette, stored as the original 6-bit DAC values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette(pub [[u8; 3]; 256]);

impl Palette {
    pub fn from_vga6(data: &[u8]) -> Result<Self, Error> {
        if data.len() != 768 {
            return Err(Error::Format(format!(
                "palette is {} bytes, want 768",
                data.len()
            )));
        }
        if let Some(b) = data.iter().find(|&&b| b > 63) {
            return Err(Error::Format(format!(
                "palette value {b} exceeds 6-bit range"
            )));
        }
        let mut p = [[0u8; 3]; 256];
        for (i, e) in p.iter_mut().enumerate() {
            e.copy_from_slice(&data[i * 3..i * 3 + 3]);
        }
        Ok(Palette(p))
    }
    /// 6-bit DAC -> 8-bit, matching how VGA hardware widens (v << 2 | v >> 4).
    pub fn rgb8(&self, i: u8) -> [u8; 3] {
        self.0[i as usize].map(|v| (v << 2) | (v >> 4))
    }
}

/// Sprite bitplanes: per row, per 8-pixel group, 5 bytes:
/// [transparency mask, plane0, plane1, plane2, plane3]; MSB = leftmost pixel.
/// A set mask bit means transparent. Colour = 4-bit index (0..15).
pub fn decode_planar8(data: &[u8], width: usize, height: usize) -> Result<Indexed, Error> {
    if !width.is_multiple_of(8) {
        return Err(Error::Format(format!(
            "planar sprite width {width} not a multiple of 8"
        )));
    }
    let row = width / 8 * 5;
    need(data, row * height, "planar8 sprite")?;
    let mut img = Indexed::new(width, height);
    for y in 0..height {
        for g in 0..width / 8 {
            let b = &data[y * row + g * 5..y * row + g * 5 + 5];
            for x in 0..8 {
                let bit = 7 - x;
                if (b[0] >> bit) & 1 != 0 {
                    continue;
                }
                let c = (1..5).fold(0u8, |c, p| c | (((b[p] >> bit) & 1) << (p - 1)));
                img.set(g * 8 + x, y, c);
            }
        }
    }
    Ok(img)
}

/// Tile bitplanes: per row of 32 pixels, five big-endian 32-bit words:
/// [mask, plane0, plane1, plane2, plane3]. Same semantics as planar8.
pub fn decode_planar32(data: &[u8], width: usize, height: usize) -> Result<Indexed, Error> {
    if !width.is_multiple_of(32) {
        return Err(Error::Format(format!(
            "planar32 width {width} not a multiple of 32"
        )));
    }
    let row = width / 32 * 20;
    need(data, row * height, "planar32 block")?;
    let mut img = Indexed::new(width, height);
    for y in 0..height {
        for g in 0..width / 32 {
            let base = y * row + g * 20;
            let w = |k: usize| {
                u32::from_be_bytes(data[base + k * 4..base + k * 4 + 4].try_into().unwrap())
            };
            let (m, p) = (w(0), [w(1), w(2), w(3), w(4)]);
            for x in 0..32 {
                let bit = 31 - x;
                if (m >> bit) & 1 != 0 {
                    continue;
                }
                let c = (0..4).fold(0u8, |c, k| c | ((((p[k] >> bit) & 1) as u8) << k));
                img.set(g * 32 + x, y, c);
            }
        }
    }
    Ok(img)
}

/// Row RLE used by menu sprites and fonts: signed count byte per run.
/// n > 0: n literal pixels follow. n < 0: skip -n transparent pixels. 0: end of row.
/// Returns the image and the number of bytes consumed.
pub fn decode_rle(data: &[u8], width: usize, height: usize) -> Result<(Indexed, usize), Error> {
    let mut img = Indexed::new(width, height);
    let mut p = 0;
    for y in 0..height {
        let mut x = 0usize;
        loop {
            let n = *data
                .get(p)
                .ok_or_else(|| Error::Format("RLE sprite truncated".into()))?
                as i8;
            p += 1;
            match n {
                0 => break,
                n if n < 0 => x += (-(n as i16)) as usize,
                n => {
                    let n = n as usize;
                    let px = data
                        .get(p..p + n)
                        .ok_or_else(|| Error::Format("RLE run truncated".into()))?;
                    for (i, &c) in px.iter().enumerate() {
                        if x + i >= width {
                            return Err(Error::Format(format!(
                                "RLE row overflow ({} > {width})",
                                x + i + 1
                            )));
                        }
                        img.set(x + i, y, c);
                    }
                    p += n;
                    x += n;
                }
            }
            if x > width {
                return Err(Error::Format(format!(
                    "RLE skip past row end ({x} > {width})"
                )));
            }
        }
    }
    Ok((img, p))
}

pub(crate) fn need(data: &[u8], n: usize, what: &str) -> Result<(), Error> {
    if data.len() < n {
        Err(Error::Format(format!(
            "{what}: need {n} bytes, have {}",
            data.len()
        )))
    } else {
        Ok(())
    }
}
