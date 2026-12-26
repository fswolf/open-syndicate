//! Numbers and words to bytes and back, low byte first. What comes from another
//! machine may be anything: nothing here trusts a length or a value.

use std::io::{self, Read, Write};

/// The longest message there is. (The turns of a mission so far are sent in
/// several.)
pub const LONGEST: usize = 64 * 1024;

/// What came is not what is sent here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Garbled;

#[derive(Default)]
pub struct Put(pub Vec<u8>);

impl Put {
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.0.extend(v);
    }
    /// At most 255 bytes of it.
    pub fn words(&mut self, v: &str) {
        let mut end = v.len().min(255);
        while !v.is_char_boundary(end) {
            end -= 1;
        }
        self.u8(end as u8);
        self.bytes(&v.as_bytes()[..end]);
    }
}

pub struct Get<'a>(pub &'a [u8]);

impl<'a> Get<'a> {
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], Garbled> {
        if n > self.0.len() {
            return Err(Garbled);
        }
        let (first, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(first)
    }
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Garbled> {
        self.bytes(N)?.try_into().map_err(|_| Garbled)
    }
    pub fn u8(&mut self) -> Result<u8, Garbled> {
        Ok(self.array::<1>()?[0])
    }
    pub fn u16(&mut self) -> Result<u16, Garbled> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    pub fn u32(&mut self) -> Result<u32, Garbled> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    pub fn u64(&mut self) -> Result<u64, Garbled> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    pub fn flag(&mut self) -> Result<bool, Garbled> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Garbled),
        }
    }
    /// Words to be shown: control characters are left out.
    pub fn words(&mut self) -> Result<String, Garbled> {
        let n = self.u8()? as usize;
        let s = std::str::from_utf8(self.bytes(n)?).map_err(|_| Garbled)?;
        Ok(s.chars().filter(|c| !c.is_control()).collect())
    }
    /// How many of something follow: no more than `most`.
    pub fn count(&mut self, most: usize) -> Result<usize, Garbled> {
        let n = self.u8()? as usize;
        if n > most {
            return Err(Garbled);
        }
        Ok(n)
    }
    /// Nothing may be left over.
    pub fn end(self) -> Result<(), Garbled> {
        self.0.is_empty().then_some(()).ok_or(Garbled)
    }
}

/// A message on its way: its length, then itself.
pub fn send(to: &mut impl Write, message: &[u8]) -> io::Result<()> {
    let mut all = Vec::with_capacity(message.len() + 4);
    all.extend((message.len() as u32).to_le_bytes());
    all.extend(message);
    to.write_all(&all)
}

pub fn receive(from: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    from.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut message = vec![0; n];
    from.read_exact(&mut message)?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_is_got() {
        let mut p = Put::default();
        p.u8(7);
        p.u16(0x1234);
        p.u32(0x1234_5678);
        p.u64(9);
        p.words("Zoë\n");
        assert_eq!(p.0[..7], [7, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12]);
        let mut g = Get(&p.0);
        assert_eq!((g.u8(), g.u16()), (Ok(7), Ok(0x1234)));
        assert_eq!((g.u32(), g.u64()), (Ok(0x1234_5678), Ok(9)));
        assert_eq!(g.words(), Ok("Zoë".into()));
        assert_eq!(g.end(), Ok(()));
    }

    #[test]
    fn a_length_that_lies_is_an_error() {
        assert_eq!(Get(&[200, b'a']).words(), Err(Garbled));
        assert_eq!(Get(&[2, 0xFF, 0xFF]).words(), Err(Garbled));
        assert_eq!(Get(&[9]).count(8), Err(Garbled));
        assert_eq!(Get(&[2]).flag(), Err(Garbled));
        assert_eq!(Get(&[1]).end(), Err(Garbled));
        assert!(receive(&mut &[0xFF, 0xFF, 0xFF, 0x7F, 0][..]).is_err());
        assert!(receive(&mut &[3, 0, 0, 0, 1][..]).is_err());
        assert_eq!(receive(&mut &[1, 0, 0, 0, 5][..]).unwrap(), [5]);
    }

    #[test]
    fn long_words_are_cut_between_letters() {
        let mut p = Put::default();
        p.words(&"é".repeat(200));
        assert_eq!((p.0[0], p.0.len()), (254, 255));
    }
}
