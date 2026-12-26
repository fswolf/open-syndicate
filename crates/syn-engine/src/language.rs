//! What the original says, in every language it was sold in.
//!
//! MAIN.EXE has three languages in it, side by side for every phrase (first
//! game from 0x541A4, 0x54C00; data disk AR 0x6410C, AR 0x64BBC), and the
//! byte at 0x5A50D (AR 0x6F459) picks one. German and Spanish are programs of
//! their own, GMAIN.EXE and SMAIN.EXE: the same code compiled again with one
//! word a phrase, in the same order. What a phrase says there was taken from
//! the same place of that order (`re/tables.py` compares all of them). The
//! data disk's Spanish was gone over once more: a dozen phrases differ from
//! the first game's.
//!
//! The letters are the PC's own character set (code page 437), and the sets
//! of letters in the game's files have the few beyond the plain ones that
//! the languages need. In the source they are written as they look, and made
//! into the game's bytes as it is compiled: a letter not known here does not
//! compile.

/// The languages, in the order of the original's briefings (MISSnn.DAT for
/// English, MISS1nn.DAT to MISS4nn.DAT for the others).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English = 0,
    French = 1,
    Italian = 2,
    German = 3,
    Spanish = 4,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::French,
        Language::Italian,
        Language::German,
        Language::Spanish,
    ];

    /// By the number the original's files go by.
    pub fn numbered(n: u8) -> Option<Language> {
        Language::ALL.get(n as usize).copied()
    }
}

/// Whose words are said: a language's, and of which of the two games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tongue {
    pub language: Language,
    pub revolt: bool,
}

/// Something said, in every language, in the game's own characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phrase {
    said: [&'static [u8]; 5],
    /// The data disk's Spanish, where it is another.
    revolt: Option<&'static [u8]>,
}

impl Phrase {
    pub const fn new(said: [&'static [u8]; 5]) -> Phrase {
        Phrase { said, revolt: None }
    }

    /// The same whatever the language.
    pub const fn same(said: &'static [u8]) -> Phrase {
        Phrase::new([said; 5])
    }

    /// With other words in *American Revolt*'s Spanish.
    pub const fn revolt_spanish(self, said: &'static [u8]) -> Phrase {
        Phrase {
            revolt: Some(said),
            ..self
        }
    }
}

impl std::ops::Index<Tongue> for Phrase {
    type Output = &'static [u8];

    fn index(&self, tongue: Tongue) -> &&'static [u8] {
        match (tongue, &self.revolt) {
            #[rustfmt::skip]
            (Tongue { language: Language::Spanish, revolt: true }, Some(said)) => said,
            _ => &self.said[tongue.language as usize],
        }
    }
}

/// `phrase!["GOING", "EN ROUTE", "VAI", "UNTERWEGS", "EN RUTA"]`: a [`Phrase`],
/// in the order of [`Language`].
#[macro_export]
macro_rules! phrase {
    ($en:literal, $fr:literal, $it:literal, $de:literal, $es:literal $(,)?) => {
        $crate::language::Phrase::new([
            $crate::codes!($en),
            $crate::codes!($fr),
            $crate::codes!($it),
            $crate::codes!($de),
            $crate::codes!($es),
        ])
    };
}

/// A text in the game's own characters, `&'static [u8]`.
#[macro_export]
macro_rules! codes {
    ($text:literal) => {{
        const CODES: [u8; $crate::language::length($text)] = $crate::language::codes($text);
        &CODES as &'static [u8]
    }};
}

/// How many characters a text has.
pub const fn length(text: &str) -> usize {
    let (text, mut at, mut n) = (text.as_bytes(), 0, 0);
    while at < text.len() {
        // (All but the first byte of a character are 10xxxxxx.)
        if text[at] & 0xC0 != 0x80 {
            n += 1;
        }
        at += 1;
    }
    n
}

/// The characters of a text as code page 437 has them.
pub const fn codes<const N: usize>(text: &str) -> [u8; N] {
    let (text, mut at, mut n) = (text.as_bytes(), 0, 0);
    let mut out = [0; N];
    while at < text.len() {
        out[n] = if text[at] < 0x80 {
            text[at]
        } else {
            at += 1;
            match (text[at - 1], text[at]) {
                (0xC3, 0x84) => 0x8E, // Ä
                (0xC3, 0x96) => 0x99, // Ö
                (0xC3, 0x9C) => 0x9A, // Ü
                (0xC2, 0xA0) => 0xFF, // a blank that does not break
                _ => panic!("a character with no code here"),
            }
        };
        at += 1;
        n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_the_games_own() {
        assert_eq!(codes!("MENÜ"), b"MEN\x9A");
        assert_eq!(codes!("GRÖSSER ÄNDERN"), b"GR\x99SSER \x8ENDERN");
        assert_eq!(codes!("\u{a0}"), b"\xFF");
        assert!(codes!("").is_empty());
    }

    #[test]
    fn a_phrase_is_said_in_the_language_and_of_the_game() {
        let team = phrase!["TEAM", "EQUIPE", "SQUADRA", "TEAM", "EQUIPO"];
        let of = |phrase: Phrase, revolt| {
            Language::ALL
                .map(|language| String::from_utf8_lossy(phrase[Tongue { language, revolt }]))
        };
        assert_eq!(
            of(team, true),
            ["TEAM", "EQUIPE", "SQUADRA", "TEAM", "EQUIPO"]
        );
        let team = team.revolt_spanish(codes!("GRUPO"));
        assert_eq!(of(team, false)[4], "EQUIPO");
        assert_eq!(
            of(team, true),
            ["TEAM", "EQUIPE", "SQUADRA", "TEAM", "GRUPO"]
        );
        assert_eq!(of(Phrase::same(b"UZI"), true), ["UZI"; 5]);
    }
}
