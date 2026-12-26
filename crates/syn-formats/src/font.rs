//! The letters of the mission screen's line of words: HREQ.DAT (LREQ.DAT for
//! the low-resolution screen, not read here).
//!
//! 30,720 bytes: three sets of 160 letters, one set a colour, a letter 64
//! bytes. A letter is 8 pixels wide; each of its rows is four bytes, one a
//! bit plane (the first the colour number's bit 0), the leftmost pixel a
//! byte's top bit. MAIN.EXE's routine (0x4F69B) draws the first twelve rows;
//! the last four are not used. The letter for a character is number
//! character - 0x20.

use crate::Error;

/// Letters in a set.
pub const LETTERS: usize = 160;
/// Bytes of a letter.
const LETTER: usize = 64;
/// Rows of a letter that are drawn.
pub const ROWS: usize = 12;

#[derive(Debug, Clone)]
pub struct PanelFont {
    data: Vec<u8>,
}

impl PanelFont {
    pub fn new(data: Vec<u8>) -> Result<Self, Error> {
        let sets = data.len() / (LETTERS * LETTER);
        if sets == 0 || sets * LETTERS * LETTER != data.len() {
            return Err(Error::Format(format!(
                "panel font: {} bytes is not a number of sets of {LETTERS} letters",
                data.len()
            )));
        }
        Ok(PanelFont { data })
    }

    /// How many colours the letters come in.
    pub fn sets(&self) -> usize {
        self.data.len() / (LETTERS * LETTER)
    }

    /// A letter put in the place of the one there, if there is one.
    pub fn set_letter(&mut self, set: usize, ch: u8, rows: &[[u8; 8]; ROWS]) {
        let Some(n) = (ch as usize).checked_sub(0x20).filter(|&n| n < LETTERS) else {
            return;
        };
        let at = (set * LETTERS + n) * LETTER;
        let Some(bytes) = self.data.get_mut(at..at + LETTER) else {
            return;
        };
        for (four, row) in bytes.chunks_exact_mut(4).zip(rows) {
            for (plane, byte) in four.iter_mut().enumerate() {
                let bit = |(x, px): (usize, &u8)| (px >> plane & 1) << (7 - x);
                *byte = row.iter().enumerate().map(bit).sum();
            }
        }
    }

    /// The colour numbers of a letter's twelve rows; none for a set the file
    /// does not have or a character with no letter (below 0x20, or 0xC0 and
    /// above).
    pub fn letter(&self, set: usize, ch: u8) -> Option<[[u8; 8]; ROWS]> {
        let n = (ch as usize).checked_sub(0x20).filter(|&n| n < LETTERS)?;
        let at = (set * LETTERS + n) * LETTER;
        let bytes = self.data.get(at..at + LETTER)?;
        let mut out = [[0u8; 8]; ROWS];
        for (y, row) in out.iter_mut().enumerate() {
            for (x, px) in row.iter_mut().enumerate() {
                for plane in 0..4 {
                    if bytes[y * 4 + plane] & (0x80 >> x) != 0 {
                        *px |= 1 << plane;
                    }
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_read_plane_by_plane() {
        let mut data = vec![0u8; 2 * LETTERS * LETTER];
        // Set 1, letter 'A' (0x21 letters in), row 2: plane 0 has the left
        // pixel, plane 3 the two on the right; plane 1 the left one too.
        let at = (LETTERS + 0x21) * LETTER + 2 * 4;
        data[at..at + 4].copy_from_slice(&[0x80, 0x80, 0x00, 0x03]);
        // Row 12 is not drawn.
        data[(LETTERS + 0x21) * LETTER + 12 * 4] = 0xFF;
        let font = PanelFont::new(data).unwrap();
        assert_eq!(font.sets(), 2);
        let a = font.letter(1, b'A').unwrap();
        assert_eq!(a[2], [3, 0, 0, 0, 0, 0, 8, 8]);
        assert!(a.iter().enumerate().all(|(y, r)| y == 2 || r == &[0; 8]));
        assert_eq!(font.letter(0, b'A').unwrap(), [[0; 8]; ROWS]);
        assert!(font.letter(2, b'A').is_none());
        assert!(font.letter(0, 0x1F).is_none());
        assert!(font.letter(0, 0xC0).is_none());
        assert!(font.letter(1, 0xBF).is_some());
        // Put back as another's, it is the same.
        let mut font = font;
        font.set_letter(0, b'Q', &a);
        assert_eq!(font.letter(0, b'Q'), Some(a));
        assert_eq!(font.letter(0, b'P').unwrap(), [[0; 8]; ROWS]);
        font.set_letter(2, b'Q', &a);
        font.set_letter(0, 0xC0, &a);
    }

    #[test]
    fn a_file_of_the_wrong_size_is_refused() {
        assert!(PanelFont::new(vec![0; 100]).is_err());
        assert!(PanelFont::new(Vec::new()).is_err());
    }
}
