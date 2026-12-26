//! MAIN.EXE 0x10E20: the game's random number generator. Its 16-bit state
//! lives at 0x80108, which is the first word of the loaded mission file.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng(pub u16);

impl Rng {
    /// Next number in 0..n. `n` must not be 0 (the original divides by it).
    pub fn below(&mut self, n: u16) -> u16 {
        self.0 = self.0.wrapping_mul(0x24A1).wrapping_add(0x24DF);
        self.0 % n
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    #[test]
    fn sequence() {
        let mut r = Rng(0);
        assert_eq!(r.below(3), 0x24DF % 3);
        assert_eq!(r.0, 0x24DF);
        let next = 0x24DFu16.wrapping_mul(0x24A1).wrapping_add(0x24DF);
        assert_eq!(r.below(100), next % 100);
    }
}
