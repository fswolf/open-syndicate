//! Rob Northen Compression (RNC) method 1, as used by Bullfrog's Syndicate.
//!
//! Header (18 bytes, big-endian):
//!   0  "RNC"  3  method (1)  4  unpacked size u32  8  packed size u32
//!   12 unpacked CRC u16  14 packed CRC u16  16 leeway u8  17 chunk count u8
//! Bitstream: little-endian 16-bit words, LSB-first. Literal runs are copied
//! byte-wise straight out of the input, interleaved with the bitstream.
//! Both CRCs (CRC-16, poly 0xA001, init 0) are checked; nothing is trusted.

use crate::Error;

pub const HEADER_LEN: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub method: u8,
    pub unpacked_len: u32,
    pub packed_len: u32,
    pub unpacked_crc: u16,
    pub packed_crc: u16,
    pub leeway: u8,
    pub chunks: u8,
}

pub fn is_rnc(data: &[u8]) -> bool {
    data.len() >= HEADER_LEN && &data[..3] == b"RNC"
}

pub fn header(data: &[u8]) -> Result<Header, Error> {
    if !is_rnc(data) {
        return Err(Error::Format("not an RNC stream".into()));
    }
    let be32 = |o: usize| u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let be16 = |o: usize| u16::from_be_bytes([data[o], data[o + 1]]);
    Ok(Header {
        method: data[3],
        unpacked_len: be32(4),
        packed_len: be32(8),
        unpacked_crc: be16(12),
        packed_crc: be16(14),
        leeway: data[16],
        chunks: data[17],
    })
}

pub fn crc16(data: &[u8]) -> u16 {
    static TABLE: std::sync::OnceLock<[u16; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u16; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut v = i as u16;
            for _ in 0..8 {
                v = if v & 1 != 0 {
                    (v >> 1) ^ 0xA001
                } else {
                    v >> 1
                };
            }
            *e = v;
        }
        t
    });
    data.iter()
        .fold(0u16, |c, &b| t[((c ^ b as u16) & 0xFF) as usize] ^ (c >> 8))
}

/// Unpack if the buffer is RNC, otherwise return it unchanged.
pub fn maybe_unpack(data: &[u8]) -> Result<Vec<u8>, Error> {
    if is_rnc(data) {
        unpack(data)
    } else {
        Ok(data.to_vec())
    }
}

pub fn unpack(data: &[u8]) -> Result<Vec<u8>, Error> {
    let h = header(data)?;
    if h.method != 1 {
        return Err(Error::Format(format!(
            "RNC method {} unsupported",
            h.method
        )));
    }
    let end = HEADER_LEN + h.packed_len as usize;
    if data.len() < end {
        return Err(Error::Format("RNC packed data truncated".into()));
    }
    let packed = &data[HEADER_LEN..end];
    if crc16(packed) != h.packed_crc {
        return Err(Error::Crc("RNC packed CRC mismatch".into()));
    }
    let out = Decoder::new(packed).run(h.unpacked_len as usize)?;
    if crc16(&out) != h.unpacked_crc {
        return Err(Error::Crc("RNC unpacked CRC mismatch".into()));
    }
    Ok(out)
}

#[derive(Clone, Copy, Default)]
struct Leaf {
    code: u32,
    len: u8,
    value: u8,
}

struct Huff {
    leaves: Vec<Leaf>,
}

struct Decoder<'a> {
    src: &'a [u8],
    pos: usize, // byte offset of the most recently loaded word
    buf: u64,
    count: u32,
}

impl<'a> Decoder<'a> {
    fn new(src: &'a [u8]) -> Self {
        let mut d = Decoder {
            src,
            pos: 0,
            buf: 0,
            count: 0,
        };
        d.buf = d.word(0) as u64;
        d.count = 16;
        d
    }

    fn word(&self, at: usize) -> u16 {
        let b = |i: usize| *self.src.get(i).unwrap_or(&0) as u16;
        b(at) | (b(at + 1) << 8)
    }

    fn advance(&mut self, n: u32) {
        self.buf >>= n;
        self.count -= n;
        if self.count < 16 {
            self.pos += 2;
            self.buf |= (self.word(self.pos) as u64) << self.count;
            self.count += 16;
        }
    }

    fn read(&mut self, n: u32) -> u32 {
        let v = (self.buf & ((1u64 << n) - 1)) as u32;
        self.advance(n);
        v
    }

    /// Re-sync the bit buffer after literal bytes were pulled from `pos`.
    fn fix(&mut self) {
        self.count -= 16;
        self.buf &= (1u64 << self.count) - 1;
        self.buf |= (self.word(self.pos) as u64) << self.count;
        self.count += 16;
    }

    fn table(&mut self) -> Huff {
        let n = self.read(5) as usize;
        let lens: Vec<u8> = (0..n).map(|_| self.read(4) as u8).collect();
        let mut leaves = Vec::with_capacity(n);
        let mut code: u32 = 0;
        for len in 1..=16u8 {
            for (value, &l) in lens.iter().enumerate() {
                if l == len {
                    let mirrored = code.reverse_bits() >> (32 - len as u32);
                    leaves.push(Leaf {
                        code: mirrored,
                        len,
                        value: value as u8,
                    });
                    code += 1;
                }
            }
            code <<= 1;
        }
        Huff { leaves }
    }

    fn decode(&mut self, h: &Huff) -> Result<u32, Error> {
        let leaf = *h
            .leaves
            .iter()
            .find(|l| (self.buf & ((1u64 << l.len) - 1)) as u32 == l.code)
            .ok_or_else(|| Error::Format("RNC huffman decode failed".into()))?;
        self.advance(leaf.len as u32);
        let v = leaf.value as u32;
        Ok(if v >= 2 {
            let top = 1u32 << (v - 1);
            top | self.read(v - 1)
        } else {
            v
        })
    }

    fn run(mut self, out_len: usize) -> Result<Vec<u8>, Error> {
        let mut out = Vec::with_capacity(out_len);
        self.advance(2); // lock + key flags
        while out.len() < out_len {
            let raw = self.table();
            let dist = self.table();
            let len = self.table();
            let mut subchunks = self.read(16) as i32;
            loop {
                let n = self.decode(&raw)? as usize;
                if n > 0 {
                    let s = self
                        .src
                        .get(self.pos..self.pos + n)
                        .ok_or_else(|| Error::Format("RNC literal run past end of input".into()))?;
                    out.extend_from_slice(s);
                    self.pos += n;
                    self.fix();
                }
                subchunks -= 1;
                if subchunks <= 0 {
                    break;
                }
                let back = self.decode(&dist)? as usize + 1;
                let count = self.decode(&len)? as usize + 2;
                if back > out.len() {
                    return Err(Error::Format("RNC back-reference before start".into()));
                }
                for _ in 0..count {
                    out.push(out[out.len() - back]);
                }
            }
        }
        if out.len() != out_len {
            return Err(Error::Format(format!(
                "RNC produced {} bytes, header says {}",
                out.len(),
                out_len
            )));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc_known() {
        // CRC-16/ARC check value for "123456789"
        assert_eq!(crc16(b"123456789"), 0xBB3D);
    }
}
