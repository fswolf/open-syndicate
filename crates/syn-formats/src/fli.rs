//! Bullfrog's FLC variant used for menu screens and the intro (M*.DAT, INTRO.DAT).
//!
//! 12-byte header: u32 LE (12), u16 magic 0xAF12, u16 frame count, u16 width,
//! u16 height. Then `frames + 1` frames (the last is the FLC loop/"ring" frame
//! that returns to frame 1). Frame: u32 size, u16 magic 0xF1FA, u16 chunk
//! count, 8 reserved bytes, then chunks (u32 size incl. 6-byte header, u16 type).
//! Chunk types seen in the data: 4 COLOR_256 (6-bit values), 7 DELTA_FLC, 15 BYTE_RUN.
//!
//! Open question: frame 0's size field is larger than the sum of its chunks in
//! every file (e.g. MTITLE 19132 vs 17224). Frames are walked by chunk sums;
//! that lands exactly on end-of-file except where the loop frame is cut short.

use crate::{image::Palette, Error};

pub const MAGIC: u16 = 0xAF12;
const FRAME_MAGIC: u16 = 0xF1FA;

#[derive(Debug, Clone)]
pub struct Chunk<'a> {
    pub kind: u16,
    pub data: &'a [u8],
}

#[derive(Debug, Clone)]
pub struct Frame<'a> {
    pub declared_size: u32,
    pub chunks: Vec<Chunk<'a>>,
}

pub struct Anim<'a> {
    pub width: usize,
    pub height: usize,
    pub frame_count: usize,
    /// frame_count frames, plus the loop frame when it is present in full.
    pub frames: Vec<Frame<'a>>,
    /// Some shipped files (e.g. MENDLOSE.DAT) cut the loop frame short.
    /// Holds the number of bytes present for it when that happens.
    pub truncated_loop_frame: Option<usize>,
}

fn u16le(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}
fn u32le(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(d[o..o + 4].try_into().unwrap())
}

pub fn is_anim(d: &[u8]) -> bool {
    d.len() >= 12 && u16le(d, 4) == MAGIC
}

impl<'a> Anim<'a> {
    pub fn parse(d: &'a [u8]) -> Result<Self, Error> {
        if !is_anim(d) {
            return Err(Error::Format("not a Bullfrog FLC".into()));
        }
        let frame_count = u16le(d, 6) as usize;
        let (width, height) = (u16le(d, 8) as usize, u16le(d, 10) as usize);
        let mut p = 12;
        let mut frames = Vec::with_capacity(frame_count + 1);
        let mut truncated_loop_frame = None;
        for i in 0..=frame_count {
            if i == frame_count && p + 16 <= d.len() && p + u32le(d, p) as usize > d.len() {
                truncated_loop_frame = Some(d.len() - p);
                p = d.len();
                break;
            }
            if p + 16 > d.len() {
                return Err(Error::Format(format!("frame {i} header past EOF")));
            }
            if u16le(d, p + 4) != FRAME_MAGIC {
                return Err(Error::Format(format!("frame {i} bad magic at {p}")));
            }
            let declared_size = u32le(d, p);
            let n = u16le(d, p + 6) as usize;
            let mut q = p + 16;
            let mut chunks = Vec::with_capacity(n);
            for c in 0..n {
                if q + 6 > d.len() {
                    return Err(Error::Format(format!("frame {i} chunk {c} past EOF")));
                }
                let sz = u32le(d, q) as usize;
                if sz < 6 || q + sz > d.len() {
                    return Err(Error::Format(format!("frame {i} chunk {c} bad size {sz}")));
                }
                chunks.push(Chunk {
                    kind: u16le(d, q + 4),
                    data: &d[q + 6..q + sz],
                });
                q += sz;
            }
            if i > 0 && q - p != declared_size as usize {
                return Err(Error::Format(format!(
                    "frame {i} size {} != chunks {}",
                    declared_size,
                    q - p
                )));
            }
            frames.push(Frame {
                declared_size,
                chunks,
            });
            p = q;
        }
        if p != d.len() {
            return Err(Error::Format(format!(
                "{} trailing bytes after loop frame",
                d.len() - p
            )));
        }
        Ok(Anim {
            width,
            height,
            frame_count,
            frames,
            truncated_loop_frame,
        })
    }
}

/// Playback state: an 8-bit framebuffer plus the current palette.
pub struct Player {
    pub width: usize,
    pub height: usize,
    pub screen: Vec<u8>,
    pub palette: Palette,
}

impl Player {
    pub fn new(width: usize, height: usize) -> Self {
        Player {
            width,
            height,
            screen: vec![0; width * height],
            palette: Palette([[0; 3]; 256]),
        }
    }

    pub fn apply(&mut self, frame: &Frame) -> Result<(), Error> {
        for c in &frame.chunks {
            match c.kind {
                4 => self.color256(c.data)?,
                7 => self.delta_flc(c.data)?,
                15 => self.byte_run(c.data)?,
                k => return Err(Error::Format(format!("unhandled FLC chunk type {k}"))),
            }
        }
        Ok(())
    }

    fn color256(&mut self, d: &[u8]) -> Result<(), Error> {
        let packets = u16le(d, 0) as usize;
        let (mut p, mut idx) = (2usize, 0usize);
        for _ in 0..packets {
            idx += d[p] as usize;
            let n = match d[p + 1] {
                0 => 256,
                n => n as usize,
            };
            p += 2;
            for _ in 0..n {
                let rgb = d
                    .get(p..p + 3)
                    .ok_or_else(|| Error::Format("COLOR_256 truncated".into()))?;
                if rgb.iter().any(|&v| v > 63) {
                    return Err(Error::Format("COLOR_256 value exceeds 6 bits".into()));
                }
                self.palette.0[idx & 0xFF] = [rgb[0], rgb[1], rgb[2]];
                idx += 1;
                p += 3;
            }
        }
        Ok(())
    }

    fn byte_run(&mut self, d: &[u8]) -> Result<(), Error> {
        let mut p = 0;
        let err = || Error::Format("BYTE_RUN truncated".into());
        for y in 0..self.height {
            p += 1; // packet count byte, unused (width-driven)
            let mut x = 0;
            while x < self.width {
                let n = *d.get(p).ok_or_else(err)? as i8;
                p += 1;
                let row = y * self.width;
                if n >= 0 {
                    let v = *d.get(p).ok_or_else(err)?;
                    p += 1;
                    for _ in 0..n {
                        self.screen[row + x] = v;
                        x += 1;
                    }
                } else {
                    let n = (-(n as i16)) as usize;
                    let s = d.get(p..p + n).ok_or_else(err)?;
                    self.screen[row + x..row + x + n].copy_from_slice(s);
                    p += n;
                    x += n;
                }
            }
            if x != self.width {
                return Err(Error::Format(format!("BYTE_RUN row {y} overran ({x})")));
            }
        }
        Ok(())
    }

    fn delta_flc(&mut self, d: &[u8]) -> Result<(), Error> {
        let err = || Error::Format("DELTA_FLC truncated".into());
        let rd16 = |p: usize| {
            d.get(p..p + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .ok_or_else(err)
        };
        let mut lines = rd16(0)? as usize;
        let (mut p, mut y) = (2usize, 0usize);
        while lines > 0 {
            let mut op = rd16(p)?;
            p += 2;
            let mut last_byte = None;
            // Opcode words precede the packet count: 11xx = line skip, 10xx = last pixel.
            while op & 0x8000 != 0 {
                if op & 0x4000 != 0 {
                    y += (-(op as i16)) as usize;
                } else {
                    last_byte = Some(op as u8);
                }
                op = rd16(p)?;
                p += 2;
            }
            if y >= self.height {
                return Err(Error::Format(format!("DELTA_FLC line {y} out of range")));
            }
            let row = y * self.width;
            let mut x = 0usize;
            for _ in 0..op {
                x += *d.get(p).ok_or_else(err)? as usize;
                let n = *d.get(p + 1).ok_or_else(err)? as i8;
                p += 2;
                if n >= 0 {
                    let n = n as usize * 2;
                    let s = d.get(p..p + n).ok_or_else(err)?;
                    if x + n > self.width {
                        return Err(Error::Format("DELTA_FLC literal overflow".into()));
                    }
                    self.screen[row + x..row + x + n].copy_from_slice(s);
                    p += n;
                    x += n;
                } else {
                    let n = (-(n as i16)) as usize;
                    let w = d.get(p..p + 2).ok_or_else(err)?;
                    if x + n * 2 > self.width {
                        return Err(Error::Format("DELTA_FLC repeat overflow".into()));
                    }
                    for _ in 0..n {
                        self.screen[row + x] = w[0];
                        self.screen[row + x + 1] = w[1];
                        x += 2;
                    }
                    p += 2;
                }
            }
            if let Some(b) = last_byte {
                self.screen[row + self.width - 1] = b;
            }
            y += 1;
            lines -= 1;
        }
        Ok(())
    }
}
