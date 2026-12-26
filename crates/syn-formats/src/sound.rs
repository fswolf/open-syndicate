//! The sampled sounds: SOUND-0 (a mission's), SOUND-1 (the menus') and
//! GSOUND-0, each a .TAB and a .DAT.
//!
//! The .TAB is records of 32 bytes, as MAIN.EXE uses them (0x38720,
//! 0x387E0, 0x388F0): +0x12 the sample's place in the .DAT, +0x1A its
//! length, +0x1E its rank (0: never played) and +0x1F a byte the choice
//! between two sounds of one rank goes by. The first 0x12 bytes are 0 in
//! the files (the game keeps an address at +0x0E). Record 0 is not a sample:
//! its length is the .DAT's. A sound's number is its record's.
//!
//! A sample is a Creative Voice File: the 26-byte header ("Creative Voice
//! File", 0x1A, the header's length, a version and its check), then blocks —
//! a type byte and a 24-bit length. Type 1 is sound: a time constant (the
//! rate is 1,000,000 / (256 - it) a second), a packing byte (0: plain
//! 8-bit unsigned samples, the only one in the files) and the samples.
//! Type 0 ends the file. Two of the menus' samples are wrapped in type 6
//! (repeat, with a count) and type 7 (end of the repeat).

use crate::Error;

const RECORD: usize = 32;
const MAGIC: &[u8] = b"Creative Voice File\x1a";

/// One record of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub offset: u32,
    pub length: u32,
    /// +0x1E.
    pub rank: u8,
    /// +0x1F.
    pub flag: u8,
}

/// A sample ready to be played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    /// The time constant of its sound block.
    pub time_constant: u8,
    /// 8-bit unsigned, one channel.
    pub data: Vec<u8>,
    /// The count of a repeat block around the sound (0xFFFF: for ever).
    pub repeat: Option<u16>,
}

impl Sample {
    /// Samples a second.
    pub fn rate(&self) -> f64 {
        1_000_000.0 / (256 - self.time_constant as u32) as f64
    }
}

#[derive(Debug, Clone)]
pub struct SampleBank {
    pub entries: Vec<Entry>,
    dat: Vec<u8>,
}

fn bad(what: String) -> Error {
    Error::Format(format!("sounds: {what}"))
}

impl SampleBank {
    /// The bank of that name in a DATA directory.
    pub fn load(dir: &std::path::Path, name: &str) -> Result<Self, Error> {
        let (tab, dat) = crate::load_bank(dir, name)?;
        Self::new(&tab, dat)
    }

    pub fn new(tab: &[u8], dat: Vec<u8>) -> Result<Self, Error> {
        if tab.is_empty() || !tab.chunks_exact(RECORD).remainder().is_empty() {
            return Err(bad(format!("a table of {} bytes", tab.len())));
        }
        let word =
            |r: &[u8], at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]);
        let entries: Vec<Entry> = tab
            .chunks_exact(RECORD)
            .map(|r| Entry {
                offset: word(r, 0x12),
                length: word(r, 0x1A),
                rank: r[0x1E],
                flag: r[0x1F],
            })
            .collect();
        if entries[0].length as usize != dat.len() {
            return Err(bad(format!(
                "the table says {} bytes of samples, the file has {}",
                entries[0].length,
                dat.len()
            )));
        }
        for (n, e) in entries.iter().enumerate().skip(1) {
            if e.offset as usize + e.length as usize > dat.len() {
                return Err(bad(format!("sample {n} runs past the end of the file")));
            }
        }
        Ok(SampleBank { entries, dat })
    }

    /// How many records the table has, the first (no sample) included.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.len() <= 1
    }

    /// Sound `n`: `None` for 0 and for a number past the table.
    pub fn sample(&self, n: usize) -> Option<Result<Sample, Error>> {
        let e = *self.entries.get(n).filter(|_| n > 0)?;
        Some(voice(
            &self.dat[e.offset as usize..(e.offset + e.length) as usize],
        ))
    }
}

/// A Creative Voice File's sound.
pub fn voice(v: &[u8]) -> Result<Sample, Error> {
    if v.len() < 26 || &v[..20] != MAGIC {
        return Err(bad("not a Creative Voice File".into()));
    }
    let word = |at: usize| u16::from_le_bytes([v[at], v[at + 1]]);
    // The check word is the version's complement plus 0x1234.
    if word(24) != (!word(22)).wrapping_add(0x1234) {
        return Err(bad(format!(
            "version {:#x} with check {:#x}",
            word(22),
            word(24)
        )));
    }
    let mut at = word(20) as usize;
    let mut sample: Option<Sample> = None;
    let mut repeat = None;
    loop {
        let Some(&kind) = v.get(at) else {
            return Err(bad("no end block".into()));
        };
        if kind == 0 {
            break;
        }
        if at + 4 > v.len() {
            return Err(bad("a block's head is cut off".into()));
        }
        let len = v[at + 1] as usize | (v[at + 2] as usize) << 8 | (v[at + 3] as usize) << 16;
        let body = v
            .get(at + 4..at + 4 + len)
            .ok_or_else(|| bad("a block runs past the end".into()))?;
        match kind {
            1 if len >= 2 && body[1] == 0 && sample.is_none() => {
                sample = Some(Sample {
                    time_constant: body[0],
                    data: body[2..].to_vec(),
                    repeat: None,
                });
            }
            1 => return Err(bad("a second sound block, or a packed one".into())),
            6 if len == 2 && sample.is_none() => {
                repeat = Some(u16::from_le_bytes([body[0], body[1]]))
            }
            7 if len == 0 && repeat.is_some() => {}
            _ => return Err(bad(format!("block type {kind} of {len} bytes"))),
        }
        at += 4 + len;
    }
    let mut sample = sample.ok_or_else(|| bad("no sound block".into()))?;
    sample.repeat = repeat;
    Ok(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(blocks: &[u8]) -> Vec<u8> {
        let mut v = MAGIC.to_vec();
        v.extend([0x1A, 0, 0x00, 0x01, 0x33, 0x11]);
        v.extend(blocks);
        v
    }

    #[test]
    fn a_voice_file() {
        // One sound block of three samples at time constant 156 (10,000 a
        // second), then the end.
        let v = file(&[1, 5, 0, 0, 156, 0, 0x80, 0x90, 0x70, 0]);
        let s = voice(&v).unwrap();
        assert_eq!((s.time_constant, s.repeat), (156, None));
        assert_eq!(s.data, [0x80, 0x90, 0x70]);
        assert_eq!(s.rate(), 10_000.0);
        // With a repeat about it.
        let v = file(&[6, 2, 0, 0, 0xFF, 0xFF, 1, 3, 0, 0, 206, 0, 1, 7, 0, 0, 0, 0]);
        let s = voice(&v).unwrap();
        assert_eq!((s.repeat, s.rate()), (Some(0xFFFF), 20_000.0));
        // Refused: no end, a packed block, a wrong check.
        assert!(voice(&file(&[1, 2, 0, 0, 156, 0])).is_err());
        assert!(voice(&file(&[1, 3, 0, 0, 156, 1, 9, 0])).is_err());
        let mut wrong = file(&[0]);
        wrong[24] = 0;
        assert!(voice(&wrong).is_err());
    }

    #[test]
    fn a_table() {
        let mut tab = vec![0u8; 64];
        let dat = file(&[1, 3, 0, 0, 156, 0, 7, 0]);
        tab[0x1A..0x1E].copy_from_slice(&(dat.len() as u32).to_le_bytes());
        tab[32 + 0x1A..32 + 0x1E].copy_from_slice(&(dat.len() as u32).to_le_bytes());
        (tab[32 + 0x1E], tab[32 + 0x1F]) = (90, 1);
        let bank = SampleBank::new(&tab, dat.clone()).unwrap();
        assert_eq!(bank.len(), 2);
        assert_eq!((bank.entries[1].rank, bank.entries[1].flag), (90, 1));
        assert!(bank.sample(0).is_none() && bank.sample(2).is_none());
        assert_eq!(bank.sample(1).unwrap().unwrap().data, [7]);
        // A table that does not fit its file.
        assert!(SampleBank::new(&tab, dat[..10].to_vec()).is_err());
        assert!(SampleBank::new(&tab[..40], dat).is_err());
    }
}
