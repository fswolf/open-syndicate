//! What the team's screen and research's show alike: the list of the
//! things there are to build in or to carry (0x22EB0, 0x22FE0, found on by
//! 0x228D0), and a closer look at one (0x22A10).

use crate::brief::box_of_words;
use crate::gear::{Gear, MODS, MOD_NAMES, MOD_WORDS};
use crate::page::inside;
use crate::pen::{Pen, LISTED, SPACING, TOLD};
use crate::Error;
use syn_engine::language::Phrase;
use syn_engine::phrase;
use syn_engine::research::{Research, DONE};

const COST: Phrase = phrase!["COST", "PRIX", "COSTO", "KOSTEN", "PRECIO"];
const AMMO: Phrase = phrase!["AMMO", "MUN.", "MUN.", "MUN.", "MUNICION"];
const RANGE: Phrase = phrase!["RANGE", "PORTEE", "RAGGIO", "REICHW", "RANGO"];
const SHOT: Phrase = phrase!["SHOT", "COUPS", "COLPO", "SCHUSS", "BALA"];

/// The lowest of the buttons under a closer look.
pub(crate) const LOWER: [u16; 4] = [0x1F4, 0x13E, 0x272, 0x156];

/// A list's place: its box, where its first line begins, and whether it is
/// of what can be researched (progress from 0 to 99) or of what is done.
pub(crate) struct Place {
    pub area: [u16; 4],
    pub first: (i32, i32),
    pub open: bool,
}
pub(crate) const RIGHT: Place = Place {
    area: [0x1F4, 0x6A, 0x272, 0x156],
    first: (0x1F8, 0x70),
    open: false,
};

impl Place {
    pub fn shows(&self, progress: u16) -> bool {
        match self.open {
            true => progress < 0x64,
            false => progress == DONE,
        }
    }
}

/// The number (and 1) of the thing on a line of the list, in the order of
/// the records (0x228D0's walk). 0 for none.
fn listed(progress: &[u16], row: i32, of: &Place) -> u8 {
    let mut left = row;
    for (n, &p) in progress.iter().enumerate() {
        if left <= -1 {
            return n as u8;
        }
        if of.shows(p) {
            left -= 1;
        }
    }
    if left <= -1 {
        progress.len() as u8
    } else {
        0
    }
}

/// 0x228D0: the line of a list a place is on, and the thing on it (its
/// number and 1; 0 for none).
pub(crate) fn list_line(progress: &[u16], at: (u16, u16), of: &Place) -> Option<(i32, u8)> {
    if !inside(at, of.area) {
        return None;
    }
    let row = ((at.1 as i32 - of.first.1) / 12) as i8 as i32;
    if row >= progress.len() as i32 {
        return None;
    }
    Some((row, listed(progress, row, of)))
}

/// Where a list's lines are, but for the one of `not` (a thing's number and 1).
pub(crate) fn line_spots(progress: &[u16], of: &Place, not: u8) -> Vec<[u16; 4]> {
    let [x0, _, x1, _] = of.area;
    let shown = progress.iter().filter(|&&p| of.shows(p)).count() as i32;
    (0..shown)
        .filter(|&row| listed(progress, row, of) != not)
        .map(|row| (of.first.1 + 12 * row) as u16)
        .map(|y| [x0, y, x1, y + 12])
        .collect()
}

/// 0x22EB0, or for things to carry 0x22FE0: those research is done on, a
/// line each, and the line under the mouse lit.
pub(crate) fn list(pen: &mut Pen, carried: bool, research: &Research) -> Result<(), Error> {
    let progress: &[u16] = match carried {
        true => &research.weapons,
        false => &research.mods,
    };
    // (The original takes a carried thing's name by the byte at the head of
    // the *built-in* thing of the same number, which is that number for the
    // first 18; a nineteenth would be named by a byte that is no name.)
    if progress.iter().skip(18).any(|&p| p == DONE) {
        return Err(Error::OffTheRails(
            "a carried thing past the eighteenth in the list",
        ));
    }
    let gear = Gear::of(research.edition);
    let name = |n: usize| match carried {
        true => gear.names[n],
        false => MOD_NAMES[MODS[n].name as usize],
    };
    let lang = pen.lang;
    lines(pen, progress, &RIGHT, 0, |n| Ok(name(n)[lang]))
}

/// A list's lines; the one under the mouse lit unless it is of `not` (a
/// thing's number and 1).
pub(crate) fn lines(
    pen: &mut Pen,
    progress: &[u16],
    of: &Place,
    not: u8,
    name: impl Fn(usize) -> Result<&'static [u8], Error>,
) -> Result<(), Error> {
    let (x, mut y) = of.first;
    for (n, _) in progress.iter().enumerate().filter(|p| of.shows(*p.1)) {
        pen.words(name(n)?, (x, y), 0xE, LISTED);
        y += 0xC;
    }
    if let Some((row, thing @ 1..)) = list_line(progress, pen.mouse, of) {
        if thing != not {
            let at = (x, (row * 0xC + of.first.1) & 0xFFFF);
            let words = name(thing as usize - 1)?;
            pen.words(words, at, 0xE, TOLD);
        }
    }
    Ok(())
}

/// 0x22A10 with 1: a closer look at a thing to build in (its number and 1).
pub(crate) fn closer_mod(pen: &mut Pen, item: u8) -> Result<(), Error> {
    let m = MODS
        .get((item as usize).wrapping_sub(1))
        .ok_or(Error::OffTheRails("no such thing to build in"))?;
    let lang = pen.lang;
    pen.words(MOD_NAMES[m.name as usize][lang], (0x1F8, 0x6E), 0xE, TOLD);
    pen.words(COST[lang], (0x1F8, 0x7E), 0xF, TOLD);
    pen.words(format!(":{}", m.price as i32), (0x22C, 0x7E), 0xE, TOLD);
    let mut words = MOD_WORDS[m.words as usize][lang].to_vec();
    let (at, size) = ((0x1F8, 0x8E), (0x78, 0xEA));
    let (page, sprites) = (&mut *pen.page, pen.sprites);
    box_of_words(page, sprites, &mut words, 0, at, size, TOLD, 0xC, SPACING);
    Ok(())
}

/// 0x22A10 with 2: a closer look at a thing to carry (its number and 1).
pub(crate) fn closer_weapon(pen: &mut Pen, item: u8, price: i32, gear: &Gear) {
    let kind = item as usize;
    let Some(w) = gear.weapons.get(kind.wrapping_sub(1)) else {
        return;
    };
    let picture = if kind == 0x11 { 0x4E } else { kind + 0x3F };
    pen.sprite(picture, (0x1F6, 0x6A));
    let lang = pen.lang;
    let mut write = |words: &[u8], at: (i32, i32), line: i32| {
        pen.words(words, at, line, TOLD);
    };
    let has_shots = gear.has_shots[kind];
    let name = gear
        .names
        .get(w.name as usize)
        .map_or(&b""[..], |n| n[lang]);
    write(name, (0x1F8, 0xC4), 0xE);
    write(COST[lang], (0x1F8, 0xD0), 0xF);
    write(format!(":{price}").as_bytes(), (0x22C, 0xD0), 0xE);
    let mut y = 0xDC;
    if has_shots {
        write(AMMO[lang], (0x1F8, y), 0xF);
        write(
            format!(":{}", w.shots as i32 + 1).as_bytes(),
            (0x22C, y),
            0xE,
        );
        y = 0xE8;
    }
    write(RANGE[lang], (0x1F8, y), 0xF);
    write(format!(":{}", w.range).as_bytes(), (0x22C, y), 0xE);
    y += 0xC;
    if has_shots {
        write(SHOT[lang], (0x1F8, y), 0xF);
        write(
            format!(":{}", w.shot_price as i32).as_bytes(),
            (0x22C, y),
            0xE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_only_what_research_is_done_on() {
        let progress = [DONE, 0, DONE, 0xFFFF, DONE];
        // Lines 0, 1, 2 are the first, third and fifth; there is no fourth
        // line.
        assert_eq!(
            [0, 1, 2, 3].map(|row| listed(&progress, row, &RIGHT)),
            [1, 3, 5, 0]
        );
        // Lines are 12 high from 0x70: (139 - 112) / 12 = 2.
        assert_eq!(list_line(&progress, (540, 139), &RIGHT), Some((2, 5)));
        assert_eq!(list_line(&progress, (540, 115), &RIGHT), Some((0, 1)));
        // Left of the list (it begins at 500).
        assert_eq!(list_line(&progress, (499, 139), &RIGHT), None);
        // Line 19 of the 18 mods is no line; the list's box goes to 344.
        assert_eq!(list_line(&[DONE; 18], (540, 0x70 + 12 * 19), &RIGHT), None);
    }
}
