//! Sprite animation tables: HSTA-0.ANI (animations), HFRA-0.ANI (frames),
//! HELE-0.ANI (elements). Together they assemble HSPR-0 sprite pieces into
//! the in-game figures, vehicles and objects.
//!
//! * HSTA: u16 per animation = first frame (0 = unused slot). 1970 slots, 873 used.
//! * HFRA: 8 bytes per frame: u16 first element, u8 width, u8 height, u16 flags,
//!   u16 next frame. Every used animation is a closed loop back to its first frame.
//! * HELE: 10 bytes per element: u16 sprite (byte offset into HSPR-0.TAB, so /6
//!   gives the index), i16 x, i16 y (top-left relative to the frame anchor),
//!   u16 flags (bit 0 = mirror horizontally), u16 next element (0 = end).
//!
//! Elements are drawn in chain order, later on top (verified on 1846 frames where
//! order matters: reverse order paints solid pieces over flames/detail).
//! Record 0 of each table is a null entry. Frame width/height and frame flags
//! (0x100 and small values) are kept raw — meaning **open**.

use crate::{image::Indexed, sprite::SpriteBank, Error};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Element {
    pub sprite: u16,
    pub x: i16,
    pub y: i16,
    pub flags: u16,
    pub next: u16,
}

impl Element {
    pub fn mirrored(&self) -> bool {
        self.flags & 1 != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub first: u16,
    pub width: u8,
    pub height: u8,
    pub flags: u16,
    pub next: u16,
}

pub struct AnimSet {
    pub elements: Vec<Element>,
    pub frames: Vec<Frame>,
    pub anims: Vec<u16>,
}

/// A composed frame: image plus the anchor (the thing's ground point) inside it.
#[derive(Debug, Clone)]
pub struct Composed {
    pub image: Indexed,
    pub anchor: (i32, i32),
}

fn rd16(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

impl AnimSet {
    pub fn parse(
        hsta: &[u8],
        hfra: &[u8],
        hele: &[u8],
        sprite_count: usize,
    ) -> Result<Self, Error> {
        for (n, d, w) in [("HSTA", hsta, 2), ("HFRA", hfra, 8), ("HELE", hele, 10)] {
            if !d.len().is_multiple_of(w) {
                return Err(Error::Format(format!(
                    "{n} length {} not a multiple of {w}",
                    d.len()
                )));
            }
        }
        let elements: Vec<Element> = hele
            .chunks_exact(10)
            .map(|c| Element {
                sprite: rd16(c, 0),
                x: rd16(c, 2) as i16,
                y: rd16(c, 4) as i16,
                flags: rd16(c, 6),
                next: rd16(c, 8),
            })
            .collect();
        let frames: Vec<Frame> = hfra
            .chunks_exact(8)
            .map(|c| Frame {
                first: rd16(c, 0),
                width: c[2],
                height: c[3],
                flags: rd16(c, 4),
                next: rd16(c, 6),
            })
            .collect();
        let anims: Vec<u16> = hsta.chunks_exact(2).map(|c| rd16(c, 0)).collect();
        let set = AnimSet {
            elements,
            frames,
            anims,
        };
        // Validate every record except the null entry 0.
        for (i, e) in set.elements.iter().enumerate().skip(1) {
            if !e.sprite.is_multiple_of(6) || (e.sprite / 6) as usize >= sprite_count {
                return Err(Error::Format(format!(
                    "element {i} bad sprite offset {}",
                    e.sprite
                )));
            }
            if e.next as usize >= set.elements.len() {
                return Err(Error::Format(format!(
                    "element {i} next {} out of range",
                    e.next
                )));
            }
        }
        for (i, f) in set.frames.iter().enumerate().skip(1) {
            if f.first as usize >= set.elements.len() || f.next as usize >= set.frames.len() {
                return Err(Error::Format(format!("frame {i} link out of range")));
            }
        }
        for (i, &a) in set.anims.iter().enumerate() {
            if a as usize >= set.frames.len() {
                return Err(Error::Format(format!(
                    "anim {i} first frame {a} out of range"
                )));
            }
        }
        Ok(set)
    }

    /// Element chain of a frame, in draw order.
    pub fn elements_of(&self, frame: u16) -> Result<Vec<Element>, Error> {
        let f = self
            .frames
            .get(frame as usize)
            .ok_or_else(|| Error::Format(format!("frame {frame} out of range")))?;
        let mut out = Vec::new();
        let mut e = f.first;
        while e != 0 {
            if out.len() > self.elements.len() {
                return Err(Error::Format(format!("frame {frame} element chain cycles")));
            }
            let el = self.elements[e as usize];
            out.push(el);
            e = el.next;
        }
        Ok(out)
    }

    /// Frames of an animation, from its first frame until the loop closes.
    pub fn frames_of(&self, anim: u16) -> Result<Vec<u16>, Error> {
        let first = *self
            .anims
            .get(anim as usize)
            .ok_or_else(|| Error::Format(format!("anim {anim} out of range")))?;
        if first == 0 {
            return Ok(vec![]);
        }
        let mut out = vec![first];
        let mut f = self.frames[first as usize].next;
        while f != first {
            if f == 0 || out.contains(&f) {
                return Err(Error::Format(format!(
                    "anim {anim} does not loop back to its first frame"
                )));
            }
            out.push(f);
            f = self.frames[f as usize].next;
        }
        Ok(out)
    }

    /// Compose a frame from the HSPR-0 bank. The image is the tight bounding box
    /// of all elements; `anchor` is the frame origin inside it.
    pub fn compose(&self, frame: u16, bank: &SpriteBank) -> Result<Composed, Error> {
        let els = self.elements_of(frame)?;
        let mut parts = Vec::with_capacity(els.len());
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for e in &els {
            let mut img = bank.get((e.sprite / 6) as usize)?;
            if e.mirrored() {
                img = img.mirrored();
            }
            let (x, y) = (e.x as i32, e.y as i32);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + img.width as i32);
            y1 = y1.max(y + img.height as i32);
            parts.push((img, x, y));
        }
        if parts.is_empty() {
            return Ok(Composed {
                image: Indexed::new(0, 0),
                anchor: (0, 0),
            });
        }
        let mut image = Indexed::new((x1 - x0) as usize, (y1 - y0) as usize);
        for (img, x, y) in &parts {
            image.blit(img, (x - x0) as isize, (y - y0) as isize);
        }
        Ok(Composed {
            image,
            anchor: (-x0, -y0),
        })
    }
}
