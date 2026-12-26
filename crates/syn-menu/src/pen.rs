//! What a screen's pass draws with — the shown page, the sprites, the
//! language, where the mouse is — and the pieces the screens have in
//! common: buttons, the title, the date, the player's sign, a sum in the
//! middle of its box.

use crate::campaign::Campaign;
use crate::page::{inside, line, sign, Page, Sprites, To};
use crate::world::COLOURS;
use syn_engine::language::{Phrase, Tongue};
use syn_engine::phrase;

/// The letters of a button: under the mouse and else.
pub(crate) const LIT: usize = 0x166;
pub(crate) const UNLIT: usize = 0x1EF;
/// The other sets of letters: the screens' own (a button's lit ones), what
/// is told, a list's line, a title.
pub(crate) const LETTERS: usize = LIT;
pub(crate) const TOLD: usize = 0x54;
pub(crate) const LISTED: usize = 0xDD;
const TITLE: usize = 0x413;
/// The main menu's, and those of what is told between a screen and a mission.
pub(crate) const MAIN_LIT: usize = 0x278;
pub(crate) const MAIN: usize = 0x301;
pub(crate) const LEAVING: usize = 0x38A;
/// All of the bank's.
pub(crate) const SETS: [usize; 8] = [TOLD, LISTED, LIT, UNLIT, MAIN_LIT, MAIN, LEAVING, TITLE];

/// Between two letters everywhere on the screens.
pub(crate) const SPACING: i32 = -2;

/// The MENU button, bottom right (0x5B6D2), and the ACCEPT button, bottom
/// left (0x5B6C8).
pub(crate) const MENU: [u16; 4] = [0x1F4, 0x15A, 0x274, 0x174];
pub(crate) const ACCEPT: [u16; 4] = [0x10, 0x15A, 0x92, 0x174];
const MENU_WORD: Phrase = phrase!["MENU", "MENU", "MENU", "MENÜ", "MENU"];
const ACCEPT_WORD: Phrase = phrase!["ACCEPT", "ACCEPTER", "CONFERMA", "ANNEHMEN", "ACEPTA"];
pub(crate) const CANCEL_WORD: Phrase =
    phrase!["CANCEL", "ANNULER", "ANNULLA", "ABBRUCH", "CANCELA"];

pub struct Pen<'a> {
    pub(crate) page: &'a mut Page,
    pub(crate) sprites: &'a Sprites,
    pub(crate) lang: Tongue,
    pub(crate) mouse: (u16, u16),
}

impl Pen<'_> {
    /// 0x38F50, on the shown page.
    pub(crate) fn words(
        &mut self,
        words: impl AsRef<[u8]>,
        at: (i32, i32),
        line: i32,
        letters: usize,
    ) {
        self.page
            .words(To::Shown, self.sprites, words, at, line, letters, SPACING);
    }

    /// How wide words are, with the space after the last letter.
    pub(crate) fn width(&self, words: impl AsRef<[u8]>, letters: usize) -> i32 {
        Page::width(self.sprites, words, letters, SPACING)
    }

    pub(crate) fn sprite(&mut self, n: usize, at: (i32, i32)) {
        self.page.sprite(To::Shown, self.sprites, n, at.0, at.1);
    }

    /// 0x4165E: the pointer, at the mouse.
    pub(crate) fn pointer(&mut self) {
        self.page.draw_pointer(self.sprites, self.mouse);
    }

    /// Words in the middle of so much from `x` on.
    pub(crate) fn centred(
        &mut self,
        words: impl AsRef<[u8]>,
        (x, y): (i32, i32),
        width: i32,
        line: i32,
        letters: usize,
    ) {
        let words = words.as_ref();
        let wide = self.width(words, letters) & 0xFFFF;
        let x = ((width - wide) / 2 + x) & 0xFFFF;
        self.words(words, (x, y), line, letters);
    }

    /// 0x38AC0: a button's word, in the middle of its width.
    pub(crate) fn button(&mut self, word: Phrase, r: [u16; 4], letters: usize) {
        let at = (r[0] as i32, r[1] as i32 + 8);
        let width = (r[2] - r[0]) as i32;
        self.centred(word[self.lang], at, width, 0xA, letters);
    }

    /// The letters of a button of these corners.
    pub(crate) fn lit(&self, r: [u16; 4]) -> usize {
        match inside(self.mouse, r) {
            true => LIT,
            false => UNLIT,
        }
    }

    /// A button that is lit under the mouse.
    pub(crate) fn live_button(&mut self, word: Phrase, r: [u16; 4]) {
        self.button(word, r, self.lit(r));
    }

    /// A button for one of several lists: lit if it is the one shown, else
    /// every other pass while the mouse is on it.
    pub(crate) fn tab(&mut self, word: Phrase, r: [u16; 4], shown: bool, passes: u16) {
        self.button(word, r, if shown { LIT } else { UNLIT });
        if !shown && passes & 1 != 0 && inside(self.mouse, r) {
            self.button(word, r, LIT);
        }
    }

    /// 0x38BF0 and 0x38B50.
    pub(crate) fn menu(&mut self) {
        self.live_button(MENU_WORD, MENU);
    }
    pub(crate) fn accept(&mut self) {
        self.live_button(ACCEPT_WORD, ACCEPT);
    }

    /// 0x38A60: a screen's title, on the kept page, in the middle of the
    /// 640.
    pub(crate) fn title(&mut self, words: Phrase) {
        let words = words[self.lang];
        let wide = self.width(words, TITLE) & 0xFFFF;
        let at = ((0x280 - wide) / 2, 0x30);
        self.page
            .words(To::Kept, self.sprites, words, at, 0x10, TITLE, SPACING);
    }

    /// A sum, in the middle of the box on the right it is told in.
    pub(crate) fn sum(&mut self, n: u32, y: i32) {
        self.centred((n as i32).to_string(), (0x1F4, y), 0x7C, 0x10, LETTERS);
    }

    /// The local player's sign in its colour; `size` is how wide the signs
    /// of the file are.
    pub(crate) fn sign(&mut self, signs: &[u8], size: usize, game: &Campaign, at: (u16, u16)) {
        let look = &game.looks[game.calendar.local as usize];
        let colour = COLOURS[look.colour as usize];
        sign(self.page, signs, size, look.sign, colour, at);
    }

    /// 0x18F30: the hour (a 24th of the screens' day is 168 passes), the
    /// day and the year, top right.
    pub(crate) fn date(&mut self, game: &Campaign) {
        let c = &game.calendar;
        let words = format!("{:02}:{}:{}NC", hour(c.count), c.day, c.year);
        self.words(&words, (0x1F4, 0xA), 0x10, LETTERS);
    }

    /// 0x38F50 with its ninth argument: words with a line of that colour
    /// drawn before every letter, blanks too, from its left to where the
    /// next begins, two above the next line of words.
    pub(crate) fn underlined(
        &mut self,
        words: &[u8],
        at: (i32, i32),
        down: i32,
        letters: usize,
        colour: u8,
    ) {
        let (mut x, mut y) = at;
        for &c in words {
            if c == 0x0A {
                y += down;
                continue;
            }
            let n = letters + (c as usize).saturating_sub(0x20);
            let (wide, high) = self.sprites.size(n);
            let under = (y + down - 2) as i16;
            let to = (x + wide + SPACING) as i16;
            line(self.page, (x as i16, under), (to, under), colour);
            if c != 0x20 {
                self.sprite(n, (x & 0xFFFF, (y + 0xC - high) & 0xFFFF));
            }
            x += wide + SPACING;
        }
    }
}

/// The hour of the day from the count of its passes; a count at the day's
/// very end is still the last hour.
fn hour(count: u32) -> u16 {
    match (count / 0xA8) as u16 {
        0x18 => 0x17,
        hour => hour,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_is_a_24th_of_the_days_passes() {
        assert_eq!(
            (hour(167), hour(168), hour(4031), hour(4032)),
            (0, 1, 23, 23)
        );
    }
}
