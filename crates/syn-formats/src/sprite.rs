//! Sprite banks: a .TAB index (6 bytes/entry: u32 LE offset, u8 width, u8 height)
//! plus a .DAT pixel blob. Entry 0 is always the empty sprite.
//! HSPR/HPOINTER use planar8; MSPR/MFNT use row RLE.

use crate::{image, image::Indexed, Error};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabEntry {
    pub offset: u32,
    pub width: u8,
    pub height: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Planar8,
    Rle,
}

pub struct SpriteBank {
    pub entries: Vec<TabEntry>,
    pub data: Vec<u8>,
    pub encoding: Encoding,
}

pub fn parse_tab(tab: &[u8]) -> Result<Vec<TabEntry>, Error> {
    if !tab.len().is_multiple_of(6) {
        return Err(Error::Format(format!(
            "TAB length {} not a multiple of 6",
            tab.len()
        )));
    }
    Ok(tab
        .chunks_exact(6)
        .map(|c| TabEntry {
            offset: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            width: c[4],
            height: c[5],
        })
        .collect())
}

impl SpriteBank {
    /// The bank of that name in a DATA directory.
    pub fn load(dir: &std::path::Path, name: &str, encoding: Encoding) -> Result<Self, Error> {
        let (tab, dat) = crate::load_bank(dir, name)?;
        Self::new(&tab, dat, encoding)
    }

    pub fn new(tab: &[u8], data: Vec<u8>, encoding: Encoding) -> Result<Self, Error> {
        let entries = parse_tab(tab)?;
        for (i, e) in entries.iter().enumerate() {
            if e.offset as usize > data.len() {
                return Err(Error::Format(format!(
                    "sprite {i} offset {} past DAT end",
                    e.offset
                )));
            }
        }
        Ok(SpriteBank {
            entries,
            data,
            encoding,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, i: usize) -> Result<Indexed, Error> {
        let e = self
            .entries
            .get(i)
            .ok_or_else(|| Error::Format(format!("sprite {i} out of range")))?;
        let (w, h) = (e.width as usize, e.height as usize);
        if w == 0 || h == 0 {
            return Ok(Indexed::new(w, h));
        }
        let src = &self.data[e.offset as usize..];
        match self.encoding {
            Encoding::Planar8 => image::decode_planar8(src, w, h),
            Encoding::Rle => image::decode_rle(src, w, h).map(|(img, _)| img),
        }
    }
}
