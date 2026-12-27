//! What has changed in something that everybody has: pieces of it, each with its place. A
//! campaign is some 50,000 bytes, of which a day that goes by changes a few.

use crate::wire::{Garbled, Get, Put};

/// Pieces nearer to each other than this are sent as one: a piece's place and length take as much.
const NEAR: usize = 6;

/// What makes `now` of `was`, if they are as long as each other and it is worth it.
pub fn patch(was: &[u8], now: &[u8]) -> Option<Vec<u8>> {
    if was.len() != now.len() {
        return None;
    }
    let mut p = Put::default();
    let mut put = |from: usize, to: usize| {
        // (A piece's length is in two bytes.)
        for (n, piece) in now[from..to].chunks(0xFFFF).enumerate() {
            p.u32((from + n * 0xFFFF) as u32);
            p.u16(piece.len() as u16);
            p.bytes(piece);
        }
    };
    let mut open: Option<(usize, usize)> = None;
    for n in (0..now.len()).filter(|&n| was[n] != now[n]) {
        open = match open {
            Some((from, to)) if n - to < NEAR => Some((from, n + 1)),
            _ => {
                if let Some((from, to)) = open {
                    put(from, to);
                }
                Some((n, n + 1))
            }
        };
    }
    if let Some((from, to)) = open {
        put(from, to);
    }
    (p.0.len() < now.len()).then_some(p.0)
}

/// `of` made what it is now. Nothing is done to it if the patch is none.
pub fn mend(of: &mut [u8], patch: &[u8]) -> Result<(), Garbled> {
    let mut new = of.to_vec();
    let mut g = Get(patch);
    while !g.0.is_empty() {
        let (at, n) = (g.u32()? as usize, g.u16()? as usize);
        let end = at.checked_add(n).ok_or(Garbled)?;
        let place = new.get_mut(at..end).ok_or(Garbled)?;
        place.copy_from_slice(g.bytes(n)?);
    }
    of.copy_from_slice(&new);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_is_made_what_is() {
        let was: Vec<u8> = (0..70_000u32).map(|n| (n * 7 / 5) as u8).collect();
        for at in [
            &[][..],
            &[0],
            &[3, 4, 9, 14, 15, 40],
            &[69_999],
            &[0, 69_999],
        ] {
            let mut now = was.clone();
            at.iter().for_each(|&n: &usize| now[n] ^= 0x55);
            let p = patch(&was, &now).unwrap();
            assert!(p.len() <= 7 * at.len() + NEAR * 2, "{}", p.len());
            let mut got = was.clone();
            assert_eq!(mend(&mut got, &p), Ok(()));
            assert!(got == now);
            // Cut short, or of something shorter, it is none, and nothing is done.
            for n in 1..p.len() {
                let mut got = was.clone();
                if mend(&mut got, &p[..n]).is_err() {
                    assert!(got == was);
                }
            }
            if !at.is_empty() {
                assert_eq!(mend(&mut got[..0], &p), Err(Garbled));
            }
        }
        // All of it new: no patch, nor of another length.
        let other: Vec<u8> = was.iter().map(|b| !b).collect();
        assert_eq!(patch(&was, &other), None);
        assert_eq!(patch(&was, &was[1..]), None);
    }
}
