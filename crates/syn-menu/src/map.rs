//! Screen 2, the world map (MAIN.EXE 0x27E00).
//!
//! Its ground is MMAP.DAT. Each territory has a picture of 64 x 44 in
//! MMAPBLK.DAT that says which pixels are its own; they are painted in
//! the owner's colour on the kept page when the screen is come into. A
//! pass then draws, on the shown page: the MENU button, the date, the
//! territories that can be gone to (they blink), the picked territory's
//! name and numbers, a dashed line from it to a box with the player's
//! sign, and the pointer. The calendar runs here (0x18810), so days go
//! by on this screen.
//!
//! Left click: a territory is picked; BRIEF goes to the briefing of the
//! picked one if it can be gone to; MENU goes back; the arrows beside
//! the tax move it by 1 (by 10 with the right button). Enter is BRIEF,
//! Escape is MENU.

use syn_engine::calendar::NEIGHBOURS;

use crate::campaign::Campaign;
use crate::deal::Deal;
use crate::input::{key, Input};
use crate::page::{dashes, inside, outline, Page, HEIGHT, WIDTH};
use crate::pen::{Pen, LETTERS, MENU, TOLD};
use crate::plane::Plane;
use crate::world::{BOXES, COLOURS, NAMES, PLACES};
use crate::{Error, Screen};
use syn_engine::language::Phrase;
use syn_engine::phrase;

/// A territory's picture: 64 x 44 bytes, 0 where it is not.
const MASK: (usize, usize) = (0x40, 0x2C);
/// A sign: 16 x 16 bytes.
const SIGN: usize = 0x10;

/// Lines of words here are 15 apart.
const LINE: i32 = 0xF;

/// The buttons' and arrows' places: corners, both outside.
const BRIEF: [u16; 4] = [0x10, 0x15A, 0x92, 0x174];
const LESS: [u16; 4] = [0x176, 0x158, 0x180, 0x166];
const MORE: [u16; 4] = [0x1B4, 0x158, 0x1BE, 0x166];

/// 0x5469C on, and the buttons' words (0x545AC, 0x545D0).
const POP: Phrase = phrase!["POP", "POP.", "POP.", "BEV.", "POB."];
const STAT: Phrase = phrase!["STAT", "STAT", "STAT", "STAT", "EST."];
const TAX: Phrase = phrase!["TAX", "TAXE", "TASS", "SATZ", "IMP."];
const OWN: Phrase = phrase!["OWN", "PROP", "PROP", "EIG.", "PER."];
const UNKNOWN: Phrase = phrase![
    "UNKNOWN",
    "INCONNUE",
    "SCONOSCIUTO",
    "UNBEKANNT",
    "DESCONOCIDO"
];
const MOODS: [Phrase; 6] = [
    phrase![
        "VERY HAPPY",
        "JOYEUSE",
        "MOLTO FELICE",
        "SEHR GLÜCKLICH",
        "MUY FELICES"
    ],
    phrase!["HAPPY", "GAIE", "FELICE", "GLÜCKLICH", "FELICES"],
    phrase![
        "CONTENT",
        "CONTENTE",
        "SODDISFATTO",
        "ZUFRIEDEN",
        "CONTENTOS"
    ],
    phrase![
        "UNHAPPY",
        "MECONTENTE",
        "INFELICE",
        "UNGLÜCKLICH",
        "INFELICES"
    ],
    phrase![
        "DISCONTENT",
        "FURIEUSE",
        "INSODDISFATTO",
        "UNZUFRIEDEN",
        "FURIOSOS"
    ],
    phrase![
        "REBELLIOUS",
        "REBELLE",
        "RIBELLE",
        "REBELLISCH",
        "EN REBELION"
    ],
];
const BRIEF_WORD: Phrase = phrase!["BRIEF", "BRIEFING", "PIANO", "AUFTRAG", "SUMARIO"];

#[derive(Clone)]
pub struct Map {
    /// MMAPBLK.DAT: the 50 pictures. MMINLOGO.DAT: the signs.
    masks: Vec<u8>,
    signs: Vec<u8>,
    /// The loop's two counters: one up a pass, one down.
    blink: u8,
    march: u16,
    /// What has been done, until it is taken from here.
    pub(crate) deals: Vec<Deal>,
}

impl Map {
    /// 0x27E00's start: the two files loaded, every territory painted on
    /// the kept page (0x28580). (With the dword at 0x55034 at 0 the
    /// original would show each as it is painted; it is 1 in the program's
    /// file and nothing clears it.)
    pub fn new(
        masks: Vec<u8>,
        signs: Vec<u8>,
        page: &mut Page,
        game: &Campaign,
    ) -> Result<Map, Error> {
        if masks.len() != 50 * MASK.0 * MASK.1
            || !signs.chunks_exact(SIGN * SIGN).remainder().is_empty()
        {
            return Err(Error::Format(
                "MMAPBLK.DAT or MMINLOGO.DAT is not the size it should be".into(),
            ));
        }
        let map = Map {
            masks,
            signs,
            blink: 0,
            march: 0,
            deals: Vec::new(),
        };
        // The original paints without looking where: here every picture
        // is seen to stay on the page first.
        for t in 0..50 {
            let last = map.spots_of(t).last();
            if last.is_some_and(|at| at >= WIDTH * HEIGHT) {
                return Err(Error::OffTheRails(
                    "a territory's picture runs off the page",
                ));
            }
        }
        map.paint_all(game, page);
        Ok(map)
    }

    /// Every territory on the kept page, in its owner's colour.
    pub(crate) fn paint_all(&self, game: &Campaign, page: &mut Page) {
        for t in 0..50 {
            let colour = colour(game, game.calendar.territories[t].owner);
            self.paint(t, colour, &mut page.kept);
        }
    }

    /// Where on a page territory t's pixels are (0x28CB0's walk).
    fn spots_of(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = PLACES[t].at;
        let at = (y as usize * WIDTH) / 2 + x as usize / 2;
        let mask = &self.masks[t * MASK.0 * MASK.1..][..MASK.0 * MASK.1];
        let spot = move |i: usize| at + (i / MASK.0) * WIDTH + i % MASK.0;
        (0..mask.len()).filter(|&i| mask[i] != 0).map(spot)
    }

    /// 0x28CB0: a territory in a colour.
    fn paint(&self, t: usize, colour: u8, page: &mut Plane) {
        for at in self.spots_of(t) {
            page.set(at, colour);
        }
    }

    /// 0x28490: the territory a click is on; 50 for none.
    fn under(&self, at: (u16, u16)) -> u8 {
        for (t, place) in PLACES.iter().enumerate() {
            let (x, y) = place.at;
            let within = at.0 > x
                && (at.0 as i32) < x as i32 + 0x80
                && at.1 > y
                && (at.1 as i32) < y as i32 + 0x58;
            if within {
                let i = ((at.1 - y) as usize / 2) * MASK.0 + (at.0 - x) as usize / 2;
                if self.masks[t * MASK.0 * MASK.1 + i] != 0 {
                    return t as u8;
                }
            }
        }
        50
    }

    /// `Menu::spots`: of a territory the pixel nearest its middle that is its own.
    pub(crate) fn spots(&self, game: &Campaign) -> Vec<[u16; 4]> {
        let land = (0..50u8).filter_map(|t| {
            let at: Vec<(i32, i32)> = self
                .spots_of(t as usize)
                .map(|i| ((i % WIDTH) as i32, (i / WIDTH) as i32))
                .collect();
            let n = at.len().max(1) as i32;
            let sum = at.iter().fold((0, 0), |s, p| (s.0 + p.0, s.1 + p.1));
            let off = |p: &(i32, i32)| (p.0 - sum.0 / n).pow(2) + (p.1 - sum.1 / n).pow(2);
            let own = |p: &&(i32, i32)| self.under((2 * p.0 as u16 + 1, 2 * p.1 as u16 + 1)) == t;
            let (x, y) = at.iter().filter(own).min_by_key(|p| off(p)).copied()?;
            let (x, y) = (2 * x as u16, 2 * y as u16);
            Some([x, y, x + 2, y + 2])
        });
        let mut all: Vec<[u16; 4]> = land.collect();
        all.push(MENU);
        if game.can_go(game.picked) {
            all.push(BRIEF);
        }
        let t = game.calendar.territories[game.picked as usize];
        if t.owner == game.calendar.local && t.mood != 0xFF {
            all.extend([LESS, MORE]);
        }
        all
    }

    /// A pass of the loop at 0x27E48, the calendar's turn (`day`: a day
    /// went by in it) already taken. `Some` is the screen gone to.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
        day: bool,
    ) -> Option<Screen> {
        pen.page.restore();
        pen.menu();
        self.blink = self.blink.wrapping_add(1);
        self.march = self.march.wrapping_sub(1);
        if day {
            // (Here the original takes note of the end of research, 0x36190:
            // `Menu::calendar` has.)
            // Each player's territory of the day, in its owner's colour —
            // the one the player struck out from, so that the one it took
            // keeps the colour it had.
            for p in 0..8 {
                let t = game.calendar.taken[p] as usize;
                if t < 50 {
                    let colour = colour(game, game.calendar.territories[t].owner);
                    self.paint(t, colour, &mut pen.page.kept);
                }
                game.calendar.taken[p] = 0xFF;
            }
        }
        pen.date(game);
        let picked = game.picked as usize;
        self.blinking(pen.page, game, picked);
        if input.keys[key::C] && game.cheat {
            game.claim(game.picked);
            self.deals.push(Deal::Claim(game.picked));
            self.paint_all(game, pen.page);
        }
        self.told(pen, game, picked);
        // The line from the sign's box to the territory, the box, the sign.
        let place = PLACES[picked];
        let (bx, by) = BOXES[place.sign as usize];
        let from = (
            bx.wrapping_add(8).wrapping_mul(2),
            by.wrapping_add(8).wrapping_mul(2),
        );
        let to = (
            place.at.0.wrapping_add(place.point.0),
            place.at.1.wrapping_add(place.point.1),
        );
        dashes(pen.page, from, to, (0x58, 0xFC), self.march);
        let corner = |v: u16, by: i16| ((v as i16).wrapping_add(by)).wrapping_mul(2);
        outline(
            pen.page,
            (corner(bx, -1), corner(by, -1)),
            (corner(bx, 0x10), corner(by, 0x10)),
            0xFC,
        );
        pen.sign(&self.signs, SIGN, game, (bx, by));
        pen.pointer();
        // The page is shown here (0x37E90); what follows is for the next.
        if input.right {
            input.right = false;
            if inside(input.at, LESS) {
                self.tax(game, -10);
            }
            if inside(input.at, MORE) {
                self.tax(game, 10);
            }
        }
        if input.keys[key::ESCAPE] {
            return Some(Screen::MainMenu);
        }
        if input.keys[key::ENTER] && game.can_go(game.picked) {
            return Some(go(game));
        }
        if !input.click {
            return None;
        }
        input.click = false;
        let t = self.under(input.at);
        if t != 50 {
            game.picked = t;
        }
        // (The original has the mouse's x over 0x10 by another way here
        // than over 0x10 at the button's drawing; they come to the same.)
        if inside(input.at, BRIEF) && game.can_go(game.picked) {
            return Some(go(game));
        }
        if inside(input.at, MENU) {
            return Some(Screen::MainMenu);
        }
        if inside(input.at, LESS) {
            self.tax(game, -1);
        }
        if inside(input.at, MORE) {
            self.tax(game, 1);
        }
        None
    }

    fn tax(&mut self, game: &mut Campaign, by: i8) {
        if game.tax(game.picked, by) {
            self.deals.push(Deal::Tax(game.picked, by));
        }
    }

    /// 0x28AF0: on the shown page, in their owners' colours and every
    /// fourth pass of eight in colour 0 — the neighbours that can be gone
    /// to of a picked territory the player has, and every territory up in
    /// arms (in the player's colour).
    fn blinking(&self, page: &mut Page, game: &Campaign, picked: usize) {
        let local = game.calendar.local;
        let dark = self.blink & 4 != 0;
        let t = game.calendar.territories[picked];
        if t.owner == local && t.mood != 0xFF {
            for n in NEIGHBOURS[picked] {
                if n == 0 {
                    continue;
                }
                let n = n as usize - 1;
                // (A neighbour numbered 50 — territory 32 has one — is
                // past the table's end in the original.)
                let Some(r) = game.calendar.territories.get(n) else {
                    continue;
                };
                let c = if dark { 0 } else { colour(game, r.owner) };
                if game.can_go(n as u8) {
                    self.paint(n, c, &mut page.shown);
                }
            }
        }
        for t in 0..50 {
            if game.calendar.territories[t].mood == 0xFF {
                let c = if dark { 0 } else { colour(game, local) };
                self.paint(t, c, &mut page.shown);
            }
        }
    }

    /// 0x28610: what is told of the picked territory.
    fn told(&self, pen: &mut Pen, game: &Campaign, picked: usize) {
        let lang = pen.lang;
        let t = game.calendar.territories[picked];
        let name = NAMES[PLACES[picked].name as usize][lang];
        pen.centred(name, (0xB8, 0x13A), 0x118, LINE, TOLD);
        pen.words(POP[lang], (0xC2, 0x14E), LINE, LETTERS);
        let people = (t.people as i32).to_string();
        pen.words(&people, (0x10C, 0x14E), LINE, TOLD);
        pen.words(TAX[lang], (0xC2, 0x15C), LINE, LETTERS);
        let known = t.owner == game.calendar.local || t.mood == 0xFF;
        let with_button = if known {
            // 0x28E90: the day's tax as the calendar reckons it, the rate
            // set for tomorrow, and the arrows that move it.
            let comes = (t.tax_at(t.next_tax) as i32).to_string();
            pen.words(&comes, (0x10C, 0x15C), LINE, TOLD);
            pen.words(format!("{}%", t.next_tax), (0x184, 0x15C), LINE, TOLD);
            pen.words("@", (0x160, 0x15C), LINE, TOLD);
            if t.owner == game.calendar.local && t.mood != 0xFF {
                pen.sprite(11, (0x176, 0x15A));
                pen.sprite(12, (0x1B4, 0x15A));
            }
            pen.words(STAT[lang], (0xC2, 0x16A), LINE, LETTERS);
            t.mood == 0xFF
        } else {
            pen.words(UNKNOWN[lang], (0x10C, 0x15C), LINE, TOLD);
            pen.words(OWN[lang], (0xC2, 0x16A), LINE, LETTERS);
            game.can_go(picked as u8)
        };
        if with_button {
            pen.live_button(BRIEF_WORD, BRIEF);
        }
        let last = if known {
            let grade = [0x2F, 0x5F, 0xA0, 0xD1, 0xFE]
                .iter()
                .position(|&top| t.mood < top);
            MOODS[grade.unwrap_or(5)][lang]
        } else {
            game.looks[t.owner as usize].company.letters()
        };
        pen.words(last, (0x10C, 0x16A), LINE, TOLD);
    }
}

/// The picked territory gone to: it is where the player is (0x60B36),
/// its mission the one to be told of (0x60B2E).
fn go(game: &mut Campaign) -> Screen {
    game.calendar.here = game.picked;
    game.mission = PLACES[game.picked as usize].mission as u16;
    Screen::Brief
}

/// The colour of a player on the map.
fn colour(game: &Campaign, player: u8) -> u8 {
    COLOURS[game.looks[player as usize].colour as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{line, Sprites};
    use syn_engine::language::Tongue;

    /// Where a page is not 0: (x, y, colour), in the order of the page.
    fn drawn(p: &[u8]) -> Vec<(usize, usize, u8)> {
        let at = |i: usize| (i % WIDTH, i / WIDTH, p[i]);
        (0..p.len()).filter(|&i| p[i] != 0).map(at).collect()
    }

    /// A map whose territories are each one pixel, their top left one; no
    /// sprites, so that no words are drawn.
    fn map(page: &mut Page, game: &Campaign) -> Map {
        let mut masks = vec![0; 50 * MASK.0 * MASK.1];
        for t in 0..50 {
            masks[t * MASK.0 * MASK.1] = 1;
        }
        Map::new(masks, vec![0; SIGN * SIGN], page, game).unwrap()
    }

    fn pen<'a>(page: &'a mut Page, sprites: &'a Sprites) -> Pen<'a> {
        Pen {
            page,
            sprites,
            lang: Tongue::default(),
            mouse: (0, 0),
        }
    }

    fn pressed(byte: u8) -> Input {
        let mut input = Input::default();
        input.key(byte);
        input
    }

    #[test]
    fn a_line_takes_every_second_point_of_its_longer_side() {
        // (0, 0) to (8, 2): 8 along x, 2 along y; the error starts at
        // 2 * 2 - 8 = -4, so y steps at the third point: (0, 0), (2, 0),
        // (4, 2), (6, 2), (8, 2) — on the page half of each.
        let mut p = Page::blank();
        line(&mut p, (0, 0), (8, 2), 9);
        let want = [(0, 0, 9), (1, 0, 9), (2, 1, 9), (3, 1, 9), (4, 1, 9)];
        assert_eq!(drawn(&p.shown), want);
        // The other way round it starts from the same end.
        let mut p = Page::blank();
        line(&mut p, (8, 2), (0, 0), 9);
        assert_eq!(drawn(&p.shown), want);
        // A point off the 640 x 400 is left out.
        let mut p = Page::blank();
        line(&mut p, (636, 0), (642, 0), 9);
        assert_eq!(drawn(&p.shown), [(318, 0, 9), (319, 0, 9)]);
    }

    #[test]
    fn dashes_go_by_a_count_that_runs_down_along_x_and_up_along_y() {
        // Along x from a count of 5 (bit 2 set: the second colour): the
        // first two points share the count, then 4, 3, 2.
        let mut p = Page::blank();
        dashes(&mut p, (0, 0), (8, 2), (1, 2), 5);
        assert_eq!(
            drawn(&p.shown),
            [(0, 0, 2), (1, 0, 2), (2, 1, 2), (3, 1, 1), (4, 1, 1)]
        );
        // Along y, from (2, 8) to (0, 0): it starts at (0, 0), x steps at
        // the third point; the count goes 3, 3, 4, 5, 6.
        let mut p = Page::blank();
        dashes(&mut p, (2, 8), (0, 0), (1, 2), 3);
        assert_eq!(
            drawn(&p.shown),
            [(0, 0, 1), (0, 1, 1), (1, 2, 2), (1, 3, 2), (1, 4, 2)]
        );
    }

    #[test]
    fn a_box_is_its_four_sides() {
        let mut p = Page::blank();
        outline(&mut p, (2, 2), (6, 6), 7);
        let at: Vec<(usize, usize)> = drawn(&p.shown).iter().map(|d| (d.0, d.1)).collect();
        assert_eq!(
            at,
            [
                (1, 1),
                (2, 1),
                (3, 1),
                (1, 2),
                (3, 2),
                (1, 3),
                (2, 3),
                (3, 3)
            ]
        );
    }

    #[test]
    fn where_the_player_can_go() {
        let mut game = Campaign::start();
        // A new game: the player has nothing; only the territory of
        // mission 1 (number 9) can be gone to.
        assert!(game.calendar.territories.iter().all(|t| t.owner != 0));
        let open = |game: &Campaign| (0..50).filter(|&t| game.can_go(t)).collect::<Vec<u8>>();
        assert_eq!(open(&game), [9]);
        // With territory 8, its neighbours too (numbered 2, 19, 18, 17 in
        // the table, from 1) — and not itself.
        game.calendar.territories[8].owner = 0;
        assert_eq!(open(&game), [1, 9, 16, 17, 18]);
        // Up in arms it is one to go to again, and no way to its
        // neighbours.
        game.calendar.territories[8].mood = 0xFF;
        assert_eq!(open(&game), [8, 9]);
        game.all_open = true;
        assert_eq!(open(&game).len(), 50);
    }

    #[test]
    fn the_map_is_painted_when_come_into_and_a_days_takeover_where_it_began() {
        let mut game = Campaign::start();
        let mut page = Page::blank();
        let sprites = Sprites::of(Vec::new());
        let mut map = map(&mut page, &game);
        // Territory 0 is at (46, 18), half of that on the page; a new
        // game's player 3 has it, whose colour is 3.
        let at = 9 * WIDTH + 23;
        assert_eq!(
            (game.calendar.territories[0].owner, page.kept[at]),
            (3, COLOURS[3])
        );
        assert_eq!(drawn(&page.kept).len(), 50);
        // Player 5 takes it, striking out from territory 1: a pass without
        // a day leaves the page; with the day, territory 1 is painted
        // again (in the colour it has anyway) and territory 0 is not.
        game.calendar.territories[0].owner = 5;
        game.calendar.taken = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 1, 0xFF, 0xFF];
        let mut input = Input::default();
        let before = page.kept.clone();
        assert_eq!(
            map.pass(&mut pen(&mut page, &sprites), &mut game, &mut input, true),
            None
        );
        assert_eq!(page.kept, before);
        assert_eq!(game.calendar.taken, [0xFF; 8]);
        // Had it struck out from territory 0 itself, that would be painted.
        game.calendar.taken[5] = 0;
        map.pass(&mut pen(&mut page, &sprites), &mut game, &mut input, true);
        assert_eq!(page.kept[at], COLOURS[5]);
    }

    #[test]
    fn every_territory_can_be_picked() {
        let mut game = Campaign::start();
        let mut page = Page::blank();
        let sprites = Sprites::of(Vec::new());
        let mut map = map(&mut page, &game);
        for t in 0..50 {
            game.picked = t;
            let mut pen = pen(&mut page, &sprites);
            assert_eq!(
                map.pass(&mut pen, &mut game, &mut Input::default(), true),
                None
            );
        }
        // The last of the boxes is three territories'.
        let last = |t: &&crate::world::Place| t.sign as usize == BOXES.len() - 1;
        assert_eq!(PLACES.iter().filter(last).count(), 3);
    }

    #[test]
    fn clicks_pick_a_territory_move_the_tax_and_leave() {
        let mut game = Campaign::start();
        let mut page = Page::blank();
        let sprites = Sprites::of(Vec::new());
        let mut map = map(&mut page, &game);
        let mut pass = |game: &mut Campaign, input: Input| {
            let mut input = input;
            let to = map.pass(&mut pen(&mut page, &sprites), game, &mut input, false);
            assert!(!input.click && !input.right);
            to
        };
        let click = |at: (u16, u16)| Input {
            click: true,
            at,
            ..Input::default()
        };
        let right = |at: (u16, u16)| Input {
            right: true,
            at,
            ..Input::default()
        };
        // The one pixel of territory 5 is its picture's top left, (370,
        // 20): a click just inside picks it; one on no territory picks
        // nothing new.
        assert_eq!(pass(&mut game, click((371, 21))), None);
        assert_eq!(game.picked, 5);
        assert_eq!(pass(&mut game, click((375, 25))), None);
        assert_eq!(game.picked, 5);
        // Not the player's: the arrows do nothing.
        let more = (0x1B5, 0x159);
        let less = (0x177, 0x159);
        pass(&mut game, click(more));
        assert_eq!(game.calendar.territories[5].next_tax, 30);
        // The player's: 1 with the left button, 10 with the right, kept
        // within 0 and 100; the arrows' edges are outside.
        game.calendar.territories[5].owner = 0;
        pass(&mut game, click(more));
        pass(&mut game, click((0x1B4, 0x159)));
        assert_eq!(game.calendar.territories[5].next_tax, 31);
        pass(&mut game, right(less));
        assert_eq!(game.calendar.territories[5].next_tax, 21);
        for _ in 0..3 {
            pass(&mut game, right(less));
        }
        assert_eq!(game.calendar.territories[5].next_tax, 0);
        for _ in 0..11 {
            pass(&mut game, right(more));
        }
        assert_eq!(game.calendar.territories[5].next_tax, 100);
        assert_eq!(game.calendar.territories[5].tax, 30);
        // BRIEF and Enter go nowhere from a territory the player has;
        // MENU and Escape go back.
        let brief = (0x20, 0x160);
        assert_eq!(pass(&mut game, click(brief)), None);
        assert_eq!(pass(&mut game, pressed(0x1C)), None);
        assert_eq!(
            pass(&mut game, click((0x200, 0x160))),
            Some(Screen::MainMenu)
        );
        assert_eq!(pass(&mut game, pressed(0x01)), Some(Screen::MainMenu));
        // From territory 9, mission 1, they go to its briefing.
        game.picked = 9;
        assert_eq!(pass(&mut game, click(brief)), Some(Screen::Brief));
        assert_eq!((game.calendar.here, game.mission), (9, 1));
        game.calendar.here = 0;
        assert_eq!(pass(&mut game, pressed(0x1C)), Some(Screen::Brief));
        assert_eq!(game.calendar.here, 9);
    }
}
