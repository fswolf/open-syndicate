//! Screen 9, the briefing (MAIN.EXE 0x10E60, and 0x382E0 before it).
//!
//! Its ground is MBRIEF.DAT. The mission's words are a file of their own,
//! MISSnn.DAT (MISSlnn.DAT in the other languages): lines of what further
//! INFO costs, a line "|", lines of what a better map (ENHANCE) costs, a
//! line "|", and the words, in parts that "|" keeps apart. A part is
//! shown once its "|" has been made a space: the first by nothing, each
//! further one by INFO. A line of the map's costs can end in O or A: from
//! the level after the one marked A the map shows the people who are not
//! the player's.
//!
//! Coming in, the original reads the mission itself into the buffer the
//! mission will be played in (GAMEnn.DAT at 0x80108) and its map: the
//! little map is drawn from them. The buffer's first word is the random
//! numbers', so from here on those are the file's.
//!
//! What the player has bought of a territory's INFO and ENHANCE is kept
//! (bytes of the player's record), and paid for at once.

use syn_formats::game::Mission;
use syn_formats::map::Map;

use crate::campaign::Campaign;
use crate::deal::Deal;
use crate::input::{key, Input};
use crate::page::{fill, inside, outline, Page, Sprites, To};
use crate::pen::{Pen, ACCEPT, LETTERS, MENU, SPACING};
use crate::{Error, Language, Screen};
use syn_engine::language::Phrase;
use syn_engine::phrase;

/// 0x54570 on.
pub(crate) const TITLE: Phrase = phrase![
    "MISSION BRIEF",
    "BRIEFING MISSION",
    "PIANO MISSIONE",
    "EINSATZBESPRECHUNG",
    "OBJETO DE LA MISION"
];
const MAP_WORD: Phrase = phrase!["MAP", "CARTE", "MAPPA", "KARTE", "MAPA"];
const INFO_WORD: Phrase = phrase!["INFO", "INFO", "INFO", "INFO", "INFO"];
const ENHANCE_WORD: Phrase = phrase!["ENHANCE", "DETAILS", "DETTAGLI", "GRÖSSER", "DETALLA"];

/// The buttons as they are drawn and lit (place, width, corners both
/// outside) and as a click is taken for them — not always the same.
const MAP: [u16; 4] = [0x94, 0x15A, 0xF6, 0x172];
const MAP_CLICK: [u16; 4] = [0x94, 0x15A, 0xFC, 0x172];
const INFO: [u16; 4] = [0x1F4, 0x6C, 0x272, 0x9E];
const INFO_CLICK: [u16; 4] = [0x1F4, 0x6C, 0x270, 0x9E];
const ENHANCE: [u16; 4] = [0x1F4, 0xA2, 0x272, 0xD4];
const ENHANCE_CLICK: [u16; 4] = [0x1F4, 0xA2, 0x270, 0xD4];
/// The arrows to the page before and the next.
const BEFORE: [u16; 4] = [0x1AC, 0x13C, 0x1CA, 0x152];
const NEXT: [u16; 4] = [0x1CE, 0x13C, 0x1EC, 0x152];
/// The little map: 128 x 128 from here.
const LITTLE: (i32, i32) = (0x1F4, 0xD8);

/// The level a map's line marked A stands for when no line is: the
/// original never sets the byte it then reads (one of its stack). 31 is
/// what was in it in DOSBox, come to the briefing from the world map;
/// with it the other people are never shown.
const NO_MARK: u8 = 31;

/// How the briefing is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left {
    pub to: Screen,
    /// By a key: the pace of animations is made 0, so that the way out
    /// (MBRIEOUT.DAT) and the next screen's way in are not seen.
    pub at_once: bool,
}

#[derive(Clone)]
pub struct Brief {
    /// The file of words as it is.
    words: Vec<u8>,
    /// What has been done, until it is taken from here.
    pub(crate) deals: Vec<Deal>,
    /// The same with what has been bought disclosed, and where the words themselves begin.
    text: Vec<u8>,
    start: usize,
    /// What the next INFO and ENHANCE cost, by how many were bought; 0
    /// for none to buy.
    info_costs: [u32; 10],
    enhance_costs: [u32; 10],
    /// The level whose line was marked A.
    others_after: u8,
    /// Where each page begins, once the page before it has been drawn
    /// and did not hold everything; and the page shown.
    pages: [Option<usize>; 10],
    page: u8,
    info: u8,
    enhance: u8,
    /// The little map's middle, in tiles.
    middle: (i32, i32),
    passes: u32,
    map: Map,
    kinds: Vec<u8>,
    /// The mission's first 64 people: whether they are there (bit 1 of
    /// +0x1C) and their tile.
    people: Vec<(bool, i32, i32)>,
    signs: Vec<u8>,
}

/// The file of a mission's words (0x382E0).
pub fn words_file(language: Language, mission: u16) -> String {
    match language {
        Language::English => format!("MISS{mission:02}.DAT"),
        other => format!("MISS{}{mission:02}.DAT", other as u8),
    }
}

/// The C library's atoi, as far as these files need it: blanks, a sign,
/// digits.
fn number(text: &[u8], at: usize) -> u32 {
    let rest = text.get(at..).unwrap_or(&[]);
    let mut rest = rest
        .iter()
        .copied()
        .skip_while(|c| *c == b' ' || *c == b'\t')
        .peekable();
    let minus = rest.next_if(|c| *c == b'-' || *c == b'+') == Some(b'-');
    let mut n = 0u32;
    while let Some(c) = rest.next_if(u8::is_ascii_digit) {
        n = n.wrapping_mul(10).wrapping_add((c - b'0') as u32);
    }
    if minus {
        n.wrapping_neg()
    } else {
        n
    }
}

const RAILS: Error =
    Error::OffTheRails("a mission's words are not laid out as the briefing reads them");

/// The byte at a place of the words; past their end the 0 that the
/// original puts there.
fn at(text: &[u8], i: usize) -> u8 {
    text.get(i).copied().unwrap_or(0)
}

/// From a place to the end of its line: the line feed itself.
fn line_end(text: &[u8], mut s: usize) -> Result<usize, Error> {
    while at(text, s) != b'\n' {
        s += 1;
        if s > text.len() {
            return Err(RAILS);
        }
    }
    Ok(s)
}

/// 0x38EA0: how wide a word is: its letters up to a blank, a line feed,
/// a backslash, "|" or the end.
fn word_width(sprites: &Sprites, text: &[u8], mut s: usize, letters: usize, spacing: i32) -> i32 {
    let mut width = 0;
    while !matches!(at(text, s), 0 | b' ' | b'\n' | b'\\' | b'|') {
        width += sprites.size(letter(letters, at(text, s))).0 + spacing;
        s += 1;
    }
    width
}

/// The sprite of a letter in a set (bytes under a blank's 0x20 are
/// sprites before the set's).
fn letter(letters: usize, c: u8) -> usize {
    (letters + c as usize).wrapping_sub(0x20)
}

/// 0x38C90: words in a box, a word after the other, a new line where the
/// next would not fit. Two line feeds are a line left out; one is a
/// blank; a backslash is a new line; a tab is made a blank in the words
/// themselves. It ends at "|" or the words' end (`None`), or where the
/// next line would begin under the box (`Some` of the place it got to).
#[allow(clippy::too_many_arguments)]
pub(crate) fn box_of_words(
    page: &mut Page,
    sprites: &Sprites,
    text: &mut [u8],
    from: usize,
    (x, y): (i32, i32),
    (w, h): (i32, i32),
    letters: usize,
    line: i32,
    spacing: i32,
) -> Option<usize> {
    let mut t = from;
    let (mut cx, mut cy) = (x, y);
    if matches!(at(text, t), 0 | b'|') {
        return None;
    }
    loop {
        if at(text, t) == b'|' {
            return None;
        }
        if cx + (word_width(sprites, text, t, letters, spacing) & 0xFFFF) > x + w {
            cx = x;
            cy += line;
        }
        if (cy & 0xFFFF) > y + h {
            return Some(t);
        }
        let foot = cy + 0xC;
        while !matches!(at(text, t), 0 | b' ' | b'\n' | b'\\' | b'|') {
            if text[t] == 9 {
                text[t] = b' ';
            }
            let n = letter(letters, text[t]);
            let (wide, high) = sprites.size(n);
            page.sprite(To::Shown, sprites, n, cx & 0xFFFF, (foot - high) & 0xFFFF);
            cx += wide + spacing;
            t += 1;
        }
        // A blank's width after every word, however many blanks follow.
        cx += sprites.size(letters).0;
        loop {
            let c = at(text, t);
            if !matches!(c, b' ' | b'\n' | b'\\' | b'|') {
                break;
            }
            if c == b'\n' && at(text, t + 1) == b'\n' {
                cy += 2 * line;
                cx = x;
            }
            if c == b'\\' {
                cy += line;
                cx = x;
            }
            if c == b'|' {
                break;
            }
            t += 1;
            if at(text, t) == 0 {
                break;
            }
        }
        if at(text, t) == 0 {
            return None;
        }
    }
}

/// The words' file as 0x10F47 on reads it.
struct Layout {
    info_costs: [u32; 10],
    enhance_costs: [u32; 10],
    others_after: u8,
    start: usize,
}

fn layout(text: &[u8]) -> Result<Layout, Error> {
    // What INFO costs: a number a line, up to a line "|".
    let mut info_costs = [0u32; 10];
    let (mut s, mut n) = (0, 0);
    while at(text, s) != b'|' {
        *info_costs.get_mut(n).ok_or(RAILS)? = number(text, s);
        s = line_end(text, s)? + 1;
        n += 1;
    }
    s += 2;
    // What ENHANCE costs, and the line marked A.
    let mut enhance_costs = [0u32; 10];
    let mut others_after = NO_MARK;
    n = 0;
    while at(text, s) != b'|' {
        *enhance_costs.get_mut(n).ok_or(RAILS)? = number(text, s);
        s = line_end(text, s)?;
        // (A line marked O is noted too, at another byte of the stack,
        // and used for a flag nothing reads.)
        if s > 0 && text[s - 1] == b'A' {
            others_after = n as u8;
        }
        s += 1;
        n += 1;
    }
    Ok(Layout {
        info_costs,
        enhance_costs,
        others_after,
        start: s + 2,
    })
}

/// What the next part of a mission's words costs, and the next better map, of which so many have
/// been bought.
pub(crate) fn costs(text: &[u8], info: u8, enhance: u8) -> Option<(u32, u32)> {
    let l = layout(text).ok()?;
    let of = |all: [u32; 10], n: u8| all.get(n as usize).copied();
    Some((of(l.info_costs, info)?, of(l.enhance_costs, enhance)?))
}

/// The "|" before so many parts of the words made blanks.
///
/// **Not the original's:** no more of them than there are. Some files have fewer parts than the
/// same mission's in another language (missions 23, 25 and 26 in French, for one), and as many
/// as were bought in that one can be asked for here: after a change of language, or by another
/// player. The original, which knows one language, would go on past the words' end.
fn disclose(text: &mut [u8], start: usize, parts: u8) {
    let words = text.iter_mut().skip(start).take_while(|c| **c != 0);
    words
        .filter(|c| **c == b'|')
        .take(parts as usize)
        .for_each(|c| *c = b' ');
}

/// A mission's words outside the briefing (not the original's): what its file says with so many
/// parts bought, each paragraph by itself. `None` if it is not laid out as such a file is.
pub(crate) fn paragraphs(mut text: Vec<u8>, info: u8) -> Option<Vec<String>> {
    let start = layout(&text).ok()?.start;
    disclose(&mut text, start, info);
    let shown = text.get(start..)?;
    let shown = shown.split(|c| matches!(c, 0 | b'|')).next()?;
    // (The game's letters are all capitals, whichever the file has.)
    let words: String = shown
        .iter()
        .flat_map(|&c| character(c).to_uppercase())
        .collect();
    let all = words.split("\n\n");
    let all = all.map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "));
    Some(all.filter(|p| !p.is_empty()).collect())
}

/// A character of code page 437, as far as the game's words need it.
fn character(c: u8) -> char {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»";
    match c {
        0xE1 => 'ß',
        0x80.. => HIGH.chars().nth(c as usize - 0x80).unwrap_or(' '),
        _ => c as char,
    }
}

impl Brief {
    /// The words of another language's file in the place of these, from
    /// their first page, with as many parts shown.
    pub(crate) fn told_anew(&mut self, mut text: Vec<u8>) -> Result<(), Error> {
        let l = layout(&text)?;
        self.words.clone_from(&text);
        disclose(&mut text, l.start, self.info);
        (self.text, self.start, self.others_after) = (text, l.start, l.others_after);
        (self.info_costs, self.enhance_costs) = (l.info_costs, l.enhance_costs);
        (self.pages, self.page) = ([None; 10], 0);
        self.pages[0] = Some(l.start);
        Ok(())
    }

    /// What another player has bought here meanwhile is shown, too; or what was not to be had
    /// after all, no more.
    fn bought(&mut self, game: &Campaign) -> Result<(), Error> {
        let here = game.calendar.here as usize;
        self.enhance = game.enhance[here];
        if self.info != game.info[here] {
            self.info = game.info[here];
            self.told_anew(self.words.clone())?;
        }
        Ok(())
    }

    /// 0x10E60's start. `mission` is GAMEnn.DAT, `load_map` reads the
    /// map it names, `kinds` is COL01.DAT, `signs` MLOGOS.DAT.
    pub fn new(
        mut text: Vec<u8>,
        mission: &[u8],
        load_map: impl FnOnce(&str) -> Result<Vec<u8>, Error>,
        kinds: Vec<u8>,
        signs: Vec<u8>,
        pen: &mut Pen,
        game: &mut Campaign,
    ) -> Result<Brief, Error> {
        // The mission into its buffer: the random numbers are its first
        // word now.
        let parsed = Mission::parse(mission)?;
        game.rng.0 = u16::from_le_bytes([mission[0], mission[1]]);
        let map = Map::parse(&load_map(&parsed.map_info.file())?)?;
        if (map.size_x, map.size_y) != (0x80, 0x60) || kinds.len() != 0x100 {
            return Err(Error::Format(
                "the mission's map is not 128 x 96, or COL01.DAT not 256 bytes".into(),
            ));
        }
        let Layout {
            info_costs,
            enhance_costs,
            others_after,
            start,
        } = layout(&text)?;
        // As many parts as INFO was bought before are shown at once.
        let here = game.calendar.here as usize;
        let (info, enhance) = (game.info[here], game.enhance[here]);
        let words = text.clone();
        disclose(&mut text, start, info);
        // The first of the mission's people is where the little map looks.
        let tile = |raw: &[u8], o: usize| i16::from_le_bytes([raw[o], raw[o + 1]]) as i32 / 256;
        let people: Vec<(bool, i32, i32)> = parsed
            .people
            .iter()
            .take(0x40)
            .map(|p| (p.raw[0x1C] & 2 != 0, tile(&p.raw, 4), tile(&p.raw, 6)))
            .collect();
        let middle = people.first().map_or((0, 0), |p| (p.1, p.2));
        pen.title(TITLE);
        let mut pages = [None; 10];
        pages[0] = Some(start);
        Ok(Brief {
            words,
            deals: Vec::new(),
            text,
            start,
            info_costs,
            enhance_costs,
            others_after,
            pages,
            page: 0,
            info,
            enhance,
            middle,
            passes: 0,
            map,
            kinds,
            people,
            signs,
        })
    }

    /// A pass of the loop at 0x11079, the calendar's turn already taken.
    /// `Some` when the briefing is left with it.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
    ) -> Result<Option<Left>, Error> {
        let mouse = input.mouse;
        let here = game.calendar.here;
        self.bought(game)?;
        self.passes = self.passes.wrapping_add(1);
        pen.page.restore();
        pen.accept();
        pen.menu();
        pen.live_button(MAP_WORD, MAP);
        pen.live_button(INFO_WORD, INFO);
        pen.live_button(ENHANCE_WORD, ENHANCE);
        pen.date(game);
        pen.sign(&self.signs, 0x20, game, (9, 7));
        // The page of words; if it does not hold them all, where the next
        // begins.
        let page_no = self.page as usize;
        let from = self.pages[page_no].ok_or(RAILS)?;
        let more = box_of_words(
            pen.page,
            pen.sprites,
            &mut self.text,
            from,
            (0x18, 0x5A),
            (0x1D6, 0xD0),
            LETTERS,
            0x10,
            SPACING,
        );
        if let Some(next) = more {
            *self.pages.get_mut(page_no + 1).ok_or(RAILS)? = Some(next);
        }
        // The money, and what the next INFO and ENHANCE cost.
        pen.sum(game.calendar.money, 0x58);
        let info_cost = *self.info_costs.get(self.info as usize).ok_or(RAILS)?;
        let enhance_cost = *self.enhance_costs.get(self.enhance as usize).ok_or(RAILS)?;
        if info_cost != 0 {
            pen.sum(info_cost, 0x8E);
        }
        if enhance_cost != 0 {
            pen.sum(enhance_cost, 0xC4);
        }
        let next_page = Brief::goes_on;
        if self.page != 0 {
            let n = if inside(mouse, BEFORE) { 0x50 } else { 0x52 };
            pen.sprite(n, (BEFORE[0] as i32, BEFORE[1] as i32));
        }
        if next_page(self) {
            let n = if inside(mouse, NEXT) { 0x4F } else { 0x51 };
            pen.sprite(n, (NEXT[0] as i32, NEXT[1] as i32));
        }
        // The keys.
        let mut left = None;
        for (k, to) in [(key::ESCAPE, Screen::MainMenu), (key::ENTER, Screen::Team)] {
            if std::mem::take(&mut input.keys[k]) {
                left = Some(Left { to, at_once: true });
            }
        }
        // The button held on the little map moves its middle, towards
        // the third of it the mouse is in; a better map moves faster.
        let step = self.enhance as i32 + 1;
        if input.held && inside(mouse, [0x1F4, 0xD8, 0x274, 0x158]) {
            let (mx, my) = &mut self.middle;
            if inside(mouse, [0x1F4, 0xD8, 0x274, 0x102]) {
                *my -= step;
                if (*my as i16) < 0 {
                    *my = 0;
                }
            }
            if inside(mouse, [0x1F4, 0x12E, 0x274, 0x158]) {
                *my += step;
                if (*my as i16) >= 0x60 {
                    *my = 0x5F;
                }
            }
            if inside(mouse, [0x1F4, 0xD8, 0x21E, 0x158]) {
                *mx -= step;
                if (*mx as i16) < 0 {
                    *mx = 0;
                }
            }
            if inside(mouse, [0x24A, 0xD8, 0x274, 0x158]) {
                *mx += step;
                if (*mx as i16) >= 0x80 {
                    *mx = 0x7F;
                }
            }
        }
        if input.click {
            input.click = false;
            // The arrows go by where the mouse is now, the buttons by
            // where it was when the click was noted.
            if self.page != 0 && inside(mouse, BEFORE) {
                self.page -= 1;
            }
            if next_page(self) && inside(mouse, NEXT) {
                self.page += 1;
            }
            // (What is bought is the territory's as soon as it is paid. The original notes it
            // as the screen is left, 0x11988, and nothing asks before.)
            if inside(input.at, INFO_CLICK) {
                // The next part of the words, if there is one, and paid
                // for only then.
                let bar = (self.start..self.text.len())
                    .take_while(|&i| self.text[i] != 0)
                    .find(|&i| self.text[i] == b'|');
                if let Some(bar) = bar.filter(|_| game.buy_info(here, info_cost)) {
                    self.text[bar] = b' ';
                    self.deals.push(Deal::Info(here, self.info, info_cost));
                    self.info += 1;
                }
            }
            if inside(input.at, ENHANCE_CLICK) && game.buy_enhance(here, enhance_cost) {
                self.deals
                    .push(Deal::Enhance(here, self.enhance, enhance_cost));
                self.enhance += 1;
            }
            for (r, to) in [
                (ACCEPT, Screen::Team),
                (MENU, Screen::MainMenu),
                (MAP_CLICK, Screen::Map),
            ] {
                if inside(input.at, r) {
                    let at_once = left.is_some_and(|l: Left| l.at_once);
                    left = Some(Left { to, at_once });
                }
            }
        }
        self.little_map(pen.page)?;
        pen.pointer();
        Ok(left)
    }

    /// The words go on on another page.
    fn goes_on(&self) -> bool {
        let next = self.pages.get(self.page as usize + 1);
        next.is_some_and(Option::is_some)
    }

    /// `Menu::spots`.
    pub(crate) fn spots(&self) -> Vec<[u16; 4]> {
        let mut all = vec![ACCEPT, MENU, MAP_CLICK];
        let costs = |of: &[u32], n: u8| of.get(n as usize).is_some_and(|&c| c != 0);
        let there = [
            (costs(&self.info_costs, self.info), INFO_CLICK),
            (costs(&self.enhance_costs, self.enhance), ENHANCE_CLICK),
            (self.page != 0, BEFORE),
            (self.goes_on(), NEXT),
        ];
        all.extend(there.iter().filter(|t| t.0).map(|t| t.1));
        all
    }

    /// 0x11A70: the little map: 128 / z tiles each way at z pixels a tile
    /// (z from 10 down to 2 as the map is made better), about the middle
    /// but not off the map's edge; a tile's colour by the kind of its
    /// lowest piece; the player's people, and with the mark reached the
    /// others, as blinking tiles.
    fn little_map(&self, page: &mut Page) -> Result<(), Error> {
        let z = (5i32 - self.enhance as i32).wrapping_mul(2) & 0xFFFF;
        if z == 0 {
            return Err(Error::OffTheRails(
                "the little map at a level the original divides by 0 at",
            ));
        }
        let n = (0x80 / z) as i16 as i32;
        let first = |middle: i32, most: i32| {
            let first = (middle as i16 as i32 - n / 2) as i16 as i32;
            if first < 0 {
                0
            } else if n + first > most {
                most - n
            } else {
                first
            }
        };
        let (x0, y0) = (first(self.middle.0, 0x80), first(self.middle.1, 0x60));
        let edge = ((0x80 - n * z) / 2) as i8 as i32;
        fill(page, LITTLE, (0x80, 0x80), 8);
        let tile = |col: i32, row: i32, colour: u8, page: &mut Page| {
            fill(
                page,
                (LITTLE.0 + edge + col * z, LITTLE.1 + edge + row * z),
                (z, z),
                colour,
            );
        };
        for row in 0..n {
            for col in 0..n {
                let ty = ((y0 + row) % 0x60) as usize;
                let tx = ((x0 + col) & 0xFF) as usize;
                if tx >= 0x80 {
                    return Err(Error::OffTheRails(
                        "the little map looks past the map's side",
                    ));
                }
                let colour = match self.kinds[self.map.tile(tx, ty, 0) as usize] {
                    1..=4 | 0xD => 0xF,
                    5 | 0xE => 7,
                    6..=9 | 0xB | 0xF => 0xA,
                    0xA => 0,
                    _ => continue,
                };
                tile(col, row, colour, page);
            }
        }
        let blink = self.passes & 4 != 0;
        let others = self.enhance > self.others_after;
        for (i, &(there, px, py)) in self.people.iter().enumerate() {
            let seen = (x0..x0 + n).contains(&px) && (y0..y0 + n).contains(&py);
            if !there || !seen || (i >= 8 && !others) {
                continue;
            }
            let colour = match (blink, i < 8) {
                (true, _) => 0xE,
                (false, true) => 0xC,
                (false, false) => 6,
            };
            tile(px - x0, py - y0, colour, page);
        }
        outline(page, (0x1F4, 0xD8), (0x272, 0x156), 0x18);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn_formats::image::Indexed;

    #[test]
    fn the_files_of_words_by_language() {
        assert_eq!(words_file(Language::English, 1), "MISS01.DAT");
        assert_eq!(words_file(Language::French, 1), "MISS101.DAT");
        assert_eq!(words_file(Language::Italian, 46), "MISS246.DAT");
        assert_eq!(words_file(Language::German, 7), "MISS307.DAT");
        assert_eq!(words_file(Language::Spanish, 50), "MISS450.DAT");
    }

    #[test]
    fn numbers_are_read_as_atoi_reads_them() {
        assert_eq!(number(b"100\n", 0), 100);
        assert_eq!(number(b"100\n200O\n", 4), 200);
        assert_eq!(number(b" 12", 0), 12);
        assert_eq!(number(b"|", 0), 0);
        assert_eq!(number(b"7", 5), 0);
    }

    #[test]
    fn the_costs_and_where_the_words_begin() {
        let l = layout(b"100\n200\n|\n100\n200O\n400A\n|\nWORDS").unwrap();
        assert_eq!(l.info_costs[..3], [100, 200, 0]);
        assert_eq!(l.enhance_costs[..4], [100, 200, 400, 0]);
        // The third line of the map's costs is marked: the others are
        // shown from the level after it.
        assert_eq!(l.others_after, 2);
        assert_eq!(
            &b"100\n200\n|\n100\n200O\n400A\n|\nWORDS"[l.start..],
            b"WORDS"
        );
        // No line marked A: the byte nothing sets.
        assert_eq!(layout(b"1\n|\n2O\n|\nW").unwrap().others_after, NO_MARK);
        // Words with no "|" at all run off their end.
        assert!(layout(b"100\n200\n").is_err());
    }

    /// Sprites that are each 2 x 2 of their own number: a set of letters
    /// from sprite 1, so 'A' is sprite 34 and 'B' 35. In the code's
    /// numbers a letter is 4 wide and 4 high.
    fn sprites() -> Sprites {
        let block = |n: usize| {
            let mut s = Indexed::new(2, 2);
            for i in 0..4 {
                s.set(i % 2, i / 2, n as u8);
            }
            s
        };
        Sprites::of((0..40).map(block).collect())
    }

    /// Where a page is not 0, and not the blank's sprite (1): (x, y, colour).
    fn drawn(p: &[u8]) -> Vec<(usize, usize, u8)> {
        let at = |i: usize| (i % 320, i / 320, p[i]);
        (0..p.len()).filter(|&i| p[i] > 1).map(at).collect()
    }

    #[test]
    fn words_fill_a_box() {
        let sprites = sprites();
        let text = b"AB A\n\nB|A".to_vec();
        let boxed = |size: (i32, i32)| {
            let mut page = Page::blank();
            let mut text = text.clone();
            let next = box_of_words(&mut page, &sprites, &mut text, 0, (0, 0), size, 1, 10, -2);
            (next, drawn(&page.shown))
        };
        // Letters step 4 - 2 = 2, a blank after a word 4. "AB" at x 0
        // and 2 (the page's 0 and 1, B over A's right half), "A" at 8 (the
        // page's 4); two line feeds leave a line out: "B" at y 20. A
        // letter's foot is 12 under its line, so its top is at 8 (the
        // page's 4), and at 28 (14). "|" ends it.
        let rows = |y: usize, cells: &[(usize, u8)]| -> Vec<(usize, usize, u8)> {
            [y, y + 1]
                .iter()
                .flat_map(|&y| cells.iter().map(move |&(x, c)| (x, y, c)))
                .collect()
        };
        let first = rows(4, &[(0, 34), (1, 35), (2, 35), (4, 34), (5, 34)]);
        let all = [first.clone(), rows(14, &[(0, 35), (1, 35)])].concat();
        assert_eq!(boxed((20, 100)), (None, all));
        // A box 15 high has no room for the line at 20: it stops at "B",
        // the seventh byte.
        assert_eq!(boxed((20, 15)), (Some(6), first));
        // A box 5 wide: the second word does not fit after the first and
        // goes to the next line, at y 10 (top 18, the page's 9).
        let narrow = [
            rows(4, &[(0, 34), (1, 35), (2, 35)]),
            rows(9, &[(0, 34), (1, 34)]),
            rows(19, &[(0, 35), (1, 35)]),
        ]
        .concat();
        assert_eq!(boxed((5, 100)), (None, narrow));
        // Nothing to write.
        let mut page = Page::blank();
        assert_eq!(
            box_of_words(
                &mut page,
                &sprites,
                &mut b"|A".to_vec(),
                0,
                (0, 0),
                (20, 20),
                1,
                10,
                -2
            ),
            None
        );
        assert!(drawn(&page.shown).is_empty());
    }

    #[test]
    fn a_tab_is_made_a_blank_and_a_backslash_a_new_line() {
        let sprites = sprites();
        let mut page = Page::blank();
        let mut text = b"A\tB\\A".to_vec();
        box_of_words(
            &mut page,
            &sprites,
            &mut text,
            0,
            (0, 0),
            (100, 100),
            1,
            10,
            -2,
        );
        assert_eq!(text, b"A B\\A");
        // The tab did not end the word: "A", the blank's own sprite, "B"
        // at x 0, 2, 4; after the backslash "A" on the next line.
        let b = drawn(&page.shown);
        assert_eq!(
            b.iter()
                .filter(|d| d.1 == 4)
                .map(|d| (d.0, d.2))
                .collect::<Vec<_>>(),
            [(0, 34), (2, 35), (3, 35)]
        );
        assert_eq!(
            b.iter()
                .filter(|d| d.1 == 9)
                .map(|d| (d.0, d.2))
                .collect::<Vec<_>>(),
            [(0, 34), (1, 34)]
        );
    }
}
