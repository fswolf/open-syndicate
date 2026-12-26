//! The music's two files: SYNGAME.XMI, the sequences, and SAMPLE.AD, the
//! instruments ("timbres") they are played with.
//!
//! An .XMI is an IFF file: chunks of a four-letter name, a length (most
//! significant byte first) and that many bytes; a "FORM" or "CAT " chunk
//! holds a type and more chunks. The music driver (DATA/GAMEFM.DLL, 0x127DB
//! and 0x13593) looks for the first FORM or CAT of type XMID, skipping
//! whatever comes before; a FORM is one sequence, a CAT a row of FORMs. In a
//! sequence's FORM it takes the chunks TIMB (the timbres wanted: a count,
//! then a patch and a bank each) and EVNT (the events), which ends the
//! search. The driver steps from chunk to chunk by the length alone (no
//! rounding up to an even one, which the files do not need).
//!
//! SAMPLE.AD (SAMPLE.OPL is the same file) is read by MAIN.EXE (0x3B4E0): a
//! list of six bytes each — patch, bank, where in the file — ended by a bank
//! of 0xFF; at that place a length (two bytes, counting themselves) and the
//! timbre.

use crate::Error;

fn bad(what: String) -> Error {
    Error::Format(format!("music: {what}"))
}

/// One sequence of an .XMI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    /// The timbres it asks for, as (patch, bank), in the file's order.
    pub timbres: Vec<(u8, u8)>,
    /// The EVNT chunk's bytes.
    pub events: Vec<u8>,
}

fn name(d: &[u8], at: usize) -> Option<&[u8]> {
    d.get(at..at + 4)
}

/// A chunk's length and 8 for its head: the step to the next one.
fn step(d: &[u8], at: usize) -> Option<usize> {
    let b = d.get(at + 4..at + 8)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize + 8)
}

/// Where sequence `n`'s FORM is (0x127DB), if the file has one.
fn form(d: &[u8], n: usize) -> Option<usize> {
    let mut at = 0;
    loop {
        let tag = name(d, at)?;
        if tag != b"CAT " && tag != b"FORM" {
            return None;
        }
        if name(d, at + 8)? == b"XMID" {
            break;
        }
        at += step(d, at)?;
    }
    if name(d, at)? == b"FORM" {
        return (n == 0).then_some(at);
    }
    // The CAT's length less its type and one: what is left to look through.
    let mut left = step(d, at)? as i64 - 8 - 5;
    let mut left_to_pass = n + 1;
    at += 12;
    loop {
        if name(d, at + 8)? == b"XMID" {
            left_to_pass -= 1;
            if left_to_pass == 0 {
                return Some(at);
            }
        }
        let s = step(d, at)?;
        left -= s as i64;
        if left < 0 {
            return None;
        }
        at += s;
    }
}

/// Sequence `n` of the file (0x13593), or `None` when it has fewer.
pub fn sequence(d: &[u8], n: usize) -> Result<Option<Sequence>, Error> {
    let Some(start) = form(d, n) else {
        return Ok(None);
    };
    let cut = || bad(format!("sequence {n} runs off the end of the file"));
    let mut timbres = Vec::new();
    let mut at = start + 12;
    loop {
        let s = step(d, at).ok_or_else(cut)?;
        let body = d.get(at + 8..at + s).ok_or_else(cut)?;
        match name(d, at).ok_or_else(cut)? {
            b"TIMB" => {
                let count = body.get(..2).ok_or_else(cut)?;
                let count = u16::from_le_bytes([count[0], count[1]]) as usize;
                let pairs = body.get(2..2 + count * 2).ok_or_else(cut)?;
                timbres = pairs.chunks_exact(2).map(|p| (p[0], p[1])).collect();
            }
            b"EVNT" => {
                return Ok(Some(Sequence {
                    timbres,
                    events: body.to_vec(),
                }))
            }
            _ => {}
        }
        at += s;
    }
}

/// The file's sequences, as MAIN.EXE takes them (0x3B77D): the first 8 at
/// the most.
pub fn sequences(d: &[u8]) -> Result<Vec<Sequence>, Error> {
    let mut all = Vec::new();
    while all.len() < 8 {
        match sequence(d, all.len())? {
            Some(s) => all.push(s),
            None => break,
        }
    }
    Ok(all)
}

/// The timbre library, SAMPLE.AD.
#[derive(Debug, Clone)]
pub struct Timbres {
    data: Vec<u8>,
}

impl Timbres {
    pub fn new(data: Vec<u8>) -> Self {
        Timbres { data }
    }

    /// The timbre of a patch and bank as it is in the file, its two length
    /// bytes first (0x3B4E0); `None` when the list ends without it. The
    /// list's bytes are compared as signed ones, so a patch or bank above
    /// 127 is never found.
    pub fn find(&self, bank: u8, patch: u8) -> Result<Option<&[u8]>, Error> {
        let cut = || {
            bad(format!(
                "the timbres' file is cut short (patch {patch}, bank {bank})"
            ))
        };
        let mut at = 0;
        loop {
            let e = self.data.get(at..at + 6).ok_or_else(cut)?;
            at += 6;
            if e[1] == 0xFF {
                return Ok(None);
            }
            if e[1] as i8 as i32 != bank as i32 || e[0] as i8 as i32 != patch as i32 {
                continue;
            }
            let place = u32::from_le_bytes([e[2], e[3], e[4], e[5]]) as usize;
            let len = self.data.get(place..place + 2).ok_or_else(cut)?;
            let len = u16::from_le_bytes([len[0], len[1]]) as usize;
            return self.data.get(place..place + len).map(Some).ok_or_else(cut);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(tag: &[u8], body: &[u8]) -> Vec<u8> {
        let mut c = tag.to_vec();
        c.extend((body.len() as u32).to_be_bytes());
        c.extend(body);
        c
    }

    fn xmid(timbres: &[(u8, u8)], events: &[u8]) -> Vec<u8> {
        let mut body = b"XMID".to_vec();
        if !timbres.is_empty() {
            let mut t = (timbres.len() as u16).to_le_bytes().to_vec();
            timbres.iter().for_each(|&(p, b)| t.extend([p, b]));
            body.extend(chunk(b"TIMB", &t));
        }
        body.extend(chunk(b"EVNT", events));
        chunk(b"FORM", &body)
    }

    #[test]
    fn a_cat_of_two_sequences_after_a_directory() {
        let mut file = chunk(b"FORM", b"XDIRINFO\0\0\0\x02\x02\0");
        let mut cat = b"XMID".to_vec();
        cat.extend(xmid(&[(41, 0), (38, 127)], &[1, 2, 3, 4]));
        cat.extend(xmid(&[], &[9, 8]));
        file.extend(chunk(b"CAT ", &cat));
        let all = sequences(&file).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].timbres, [(41, 0), (38, 127)]);
        assert_eq!(all[0].events, [1, 2, 3, 4]);
        assert!(all[1].timbres.is_empty());
        assert_eq!(all[1].events, [9, 8]);
        assert_eq!(sequence(&file, 2).unwrap(), None);
    }

    #[test]
    fn a_lone_form_is_sequence_0_only() {
        let file = xmid(&[(1, 0)], &[7]);
        assert_eq!(sequence(&file, 0).unwrap().unwrap().events, [7]);
        assert_eq!(sequence(&file, 1).unwrap(), None);
        assert_eq!(sequence(b"RIFF\0\0\0\0WAVE", 0).unwrap(), None);
    }

    #[test]
    fn a_timbre_is_found_by_patch_and_bank() {
        // Two entries and the end; the timbres at 18 and 23.
        let mut f = vec![
            5, 0, 18, 0, 0, 0, 5, 127, 23, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0,
        ];
        f.extend([5, 0, 1, 2, 3]);
        f.extend([4, 0, 9, 9]);
        let t = Timbres::new(f);
        assert_eq!(t.find(0, 5).unwrap(), Some(&[5, 0, 1, 2, 3][..]));
        assert_eq!(t.find(127, 5).unwrap(), Some(&[4, 0, 9, 9][..]));
        assert_eq!(t.find(0, 6).unwrap(), None);
    }
}
