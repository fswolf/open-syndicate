//! The research screen: MAIN.EXE 0x34AD0 (screen 11), come into from the
//! team's. What the hours do is `syn_engine::research`'s; here is what is
//! shown of it, what is picked to work on, and how it is funded.
//!
//! On the left the things that can be researched, or for one of them what
//! it costs a day at the least and at the most; in the middle the going
//! work's chart, an hour to a point and ten days wide, with a line from its
//! end to where it will be done as it is funded; on the right the team's
//! own lists of what is done, to look at.

use syn_engine::research::{Research, DONE, FUNDING, MOD_UNIT};

use crate::campaign::Campaign;
use crate::deal::Deal;
use crate::gear::{Gear, MODS, MOD_NAMES};
use crate::input::Input;
use crate::lists::{
    closer_mod, closer_weapon, line_spots, lines, list, list_line, Place, LOWER, RIGHT,
};
use crate::page::{inside, key_down, line, under, Page, Places};
use crate::pen::{Pen, CANCEL_WORD, LETTERS, LISTED, TOLD};
use crate::{Error, Screen};
use syn_engine::language::{Phrase, Tongue};
use syn_engine::{codes, phrase};

/// 0x54588, and the button at 0x545DC.
pub(crate) const TITLE: Phrase = phrase![
    "RESEARCH",
    "RECHERCHE",
    "RICERCA",
    "FORSCHUNG",
    "LABORATORIO"
]
.revolt_spanish(codes!("LABORAT."));
const RESEARCH: Phrase = phrase!["RESEARCH", "RECHERCHE", "RICERCA", "FORSCHEN", "LAB."]
    .revolt_spanish(codes!("LABORAT."));
const MORE_WORD: Phrase = phrase!["FUNDING+", "BUDGET +", "+ FONDI", "GELD +", "INVIERTE +"];
const LESS_WORD: Phrase = phrase!["FUNDING-", "BUDGET -", "- FONDI", "GELD -", "INVIERTE -"];
const MODS_WORD: Phrase =
    phrase!["MODS", "MODIFS", "MODIF.", "KÖRPER", "CAMBIOS"].revolt_spanish(codes!("MODIFICAR"));
const EQUIP_WORD: Phrase =
    phrase!["EQUIP", "EQUIPER", "EQUIPAG.", "AUSRÜST.", "ARMAS"].revolt_spanish(codes!("EQUIPO"));
const RESEARCHING: Phrase = phrase![
    "RESEARCHING",
    "RECHERCHE",
    "IN RICERCA",
    "FORSCHUNG",
    "DESARROLLO"
];
const MIN_FUNDING: Phrase = phrase![
    "MIN FUNDING",
    "BUDGET MINI",
    "FONDI MIN",
    "GELD MIN.",
    "INVERSION -"
];
const MAX_FUNDING: Phrase = phrase![
    "MAX FUNDING",
    "BUDGET MAXI",
    "FONDI MAX",
    "GELD MAX.",
    "INVERSION +"
];
/// 0x547E0 on: what a weapon nobody has had in hands is called.
const DISGUISES: [Phrase; 4] = [
    phrase![
        "AUTOMATIC",
        "AUTOMATIQUE",
        "AUTOMATICA",
        "AUTOMATIK",
        "AUTOMATICA"
    ],
    phrase![
        "HEAVY",
        "ARME LOURDE",
        "GROSSO CALIBRO",
        "SCHWERE WAFFEN",
        "PESADA"
    ],
    phrase![
        "ASSAULT",
        "ARME D'ASSAUT",
        "ASSALTO",
        "STURMWAFFEN",
        "ASALTO"
    ],
    phrase![
        "MISCELLANEOUS",
        "DIVERS",
        "VARIO TIPO",
        "VERSCHIEDENES",
        "VARIOS TIPOS"
    ],
];

const MORE: u8 = 0;
const LESS: u8 = 1;
const MODS_TAB: u8 = 2;
const EQUIP_TAB: u8 = 3;
const ACCEPT: u8 = 4;
const MENU: u8 = 5;
const LIST: u8 = 6;
const LEFT: u8 = 7;
const NONE: u8 = 8;

/// 0x5B6A0: the places a click can be in and their keys: the keypad's +
/// and -, F1 for either tab (the first, MODS, takes it), Enter, Escape.
const PLACES: Places<9> = [
    ([16, 210, 146, 236], MORE, 0x4E),
    ([16, 262, 146, 288], LESS, 0x4A),
    ([16, 290, 146, 316], MODS_TAB, 0x3B),
    ([16, 318, 146, 344], EQUIP_TAB, 0x3B),
    ([16, 346, 146, 372], ACCEPT, 0x1C),
    ([500, 346, 628, 372], MENU, 0x01),
    ([500, 106, 628, 344], LIST, 0),
    ([16, 80, 146, 208], LEFT, 0),
    ([0, 0, 0, 0], NONE, 0),
];

/// The list on the left, and the two buttons under what a thing costs.
const OPEN: Place = Place {
    area: [0x10, 0x50, 0x90, 0xCE],
    first: (0x14, 0x56),
    open: true,
};
const BEGIN: [u16; 4] = [0x10, 0x9E, 0x92, 0xB8];
const CLOSE: [u16; 4] = [0x10, 0xB6, 0x92, 0xD0];
/// Their words are put in the middle of a little less.
const BEGIN_WIDTH: u16 = 0x80;

/// The chart's foot, and the height its line is done at.
const FOOT: (i32, i32) = (0xCC, 0x15E);
const TOP: i32 = 0x6E;

#[derive(Clone)]
pub struct Lab {
    signs: Vec<u8>,
    /// EQUIP's lists are shown, not MODS'.
    equip: bool,
    /// The thing of the right-hand list looked at closer (its number and
    /// 1); 0 for the list.
    looked_at: u8,
    /// The thing of the left-hand list last picked, and whether what it
    /// costs is shown. (The original never sets the first: at the start it
    /// is what the stack was left with, every time 0x1F, no thing at all.)
    picked: u8,
    asked: bool,
    passes: u16,
    /// What has been done, until it is taken from here.
    pub(crate) deals: Vec<Deal>,
}

/// 0x36350: what a thing to carry is called here.
fn name(research: &Research, n: usize, lang: Tongue) -> Result<&'static [u8], Error> {
    if let Some(d) = (research.disguise[n] as usize).checked_sub(1) {
        return Ok(DISGUISES[d][lang]);
    }
    // (Name 0x0E, which no record has, would be made 0x10.)
    let gear = Gear::of(research.edition);
    gear.names
        .get(gear.weapons[n].name as usize)
        .map(|n| n[lang])
        .ok_or(Error::OffTheRails("a thing to carry that has no name"))
}

/// What a day of work costs, funded with so many units.
fn a_day(unit: u16, units: u16) -> String {
    (unit as i32 * units as i32 * 24).to_string()
}

impl Lab {
    /// 0x34AD0's start. `signs` is MLOGOS.DAT.
    pub fn new(signs: Vec<u8>, pen: &mut Pen) -> Lab {
        pen.title(TITLE);
        Lab {
            signs,
            equip: true,
            looked_at: 0,
            picked: 0x1F,
            asked: false,
            passes: 0xFFFF,
            deals: Vec::new(),
        }
    }

    /// 0x35D22 to 0x35D1C: a pass, the calendar gone on. The screen it is
    /// left for, if it is.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
    ) -> Result<Option<Screen>, Error> {
        self.passes = self.passes.wrapping_add(1);
        pen.page.restore();
        self.draw(pen, game)?;
        let mut id = NONE;
        if std::mem::take(&mut input.click) {
            id = under(&PLACES, input.at);
        }
        if id == NONE {
            id = key_down(&PLACES, &mut input.keys);
        }
        let research = &mut game.calendar.research;
        let mut to = None;
        match id {
            MORE | LESS if !self.asked && research.kind != 0 => {
                research.fund(id == MORE);
                self.deals.push(Deal::Fund(id == MORE));
            }
            MODS_TAB | EQUIP_TAB => {
                self.equip = id == EQUIP_TAB;
                (self.looked_at, self.asked) = (0, false);
            }
            ACCEPT => to = Some(Screen::Team),
            MENU => to = Some(Screen::MainMenu),
            LIST if self.looked_at != 0 => self.looked_at = 0,
            LIST => {
                let row = list_line(progress(research, self.equip), input.at, &RIGHT);
                self.looked_at = row.map_or(0, |l| l.1);
            }
            LEFT => self.left(research, input),
            _ => {}
        }
        pen.pointer();
        Ok(to)
    }

    /// `Menu::spots`.
    pub(crate) fn spots(&self, game: &Campaign) -> Vec<[u16; 4]> {
        let research = &game.calendar.research;
        let place = |id: u8| PLACES[id as usize].0;
        let mut all = vec![
            place(MODS_TAB),
            place(EQUIP_TAB),
            place(ACCEPT),
            place(MENU),
        ];
        if research.kind != 0 && !self.asked {
            all.extend([place(MORE), place(LESS)]);
        }
        let progress = progress(research, self.equip);
        match self.looked_at {
            0 => all.extend(line_spots(progress, &RIGHT, 0)),
            _ => all.push(LOWER),
        }
        match self.asked {
            true => all.extend([BEGIN, CLOSE]),
            false => all.extend(line_spots(progress, &OPEN, self.picked + 1)),
        }
        all
    }

    /// 0x359E6: a click on the left. What it is on is told by where the
    /// mouse is now, but for RESEARCH.
    fn left(&mut self, research: &mut Research, input: &Input) {
        if !self.asked {
            // The one last picked cannot be picked again.
            if let Some((_, n @ 1..)) =
                list_line(progress(research, self.equip), input.mouse, &OPEN)
            {
                if n != self.picked + 1 {
                    (self.asked, self.picked) = (true, n - 1);
                }
            }
            return;
        }
        if inside(input.at, BEGIN) {
            let kind = if self.equip { 2 } else { 1 };
            research.begin(kind, self.picked as usize);
            self.deals.push(Deal::Research(kind, self.picked));
            self.asked = false;
        }
        if inside(input.mouse, CLOSE) {
            (self.asked, self.picked) = (false, 0);
        }
    }

    /// 0x35D47 to 0x3584A: all that is shown.
    fn draw(&self, pen: &mut Pen, game: &Campaign) -> Result<(), Error> {
        let (research, lang) = (&game.calendar.research, pen.lang);
        let place = |id: u8| PLACES[id as usize].0;
        pen.accept();
        pen.menu();
        if research.kind != 0 && !self.asked {
            pen.live_button(MORE_WORD, place(MORE));
            pen.live_button(LESS_WORD, place(LESS));
        }
        pen.tab(EQUIP_WORD, place(EQUIP_TAB), self.equip, self.passes);
        pen.tab(MODS_WORD, place(MODS_TAB), !self.equip, self.passes);
        pen.date(game);
        pen.sign(&self.signs, 0x20, game, (9, 7));
        pen.sum(game.calendar.money, 0x58);
        if research.kind != 0 {
            let cost = (research.cost() as i32).wrapping_mul(24).to_string();
            pen.centred(&cost, (0x10, 0xF4), 0x82, 0x10, LETTERS);
            let n = research.item as usize;
            let what = match research.kind {
                1 => MOD_NAMES[MODS[n].name as usize][lang],
                _ => name(research, n, lang)?,
            };
            let words = [RESEARCHING[lang], b" : ", what].concat();
            pen.words(&words, (0x9E, 0x58), 0x10, LETTERS);
            chart(pen.page, research);
        }
        if self.looked_at == 0 {
            list(pen, self.equip, research)?;
        } else {
            match self.equip {
                true => {
                    let price = research.prices[self.looked_at as usize - 1];
                    closer_weapon(pen, self.looked_at, price, Gear::of(research.edition));
                }
                false => closer_mod(pen, self.looked_at)?,
            }
            line(pen.page, (0x1F4, 0x13E), (0x272, 0x13E), 0x58);
            pen.live_button(CANCEL_WORD, LOWER);
        }
        let named = |n: usize| match self.equip {
            true => name(research, n, lang),
            false => Ok(MOD_NAMES[MODS[n].name as usize][lang]),
        };
        if !self.asked {
            let progress = progress(research, self.equip);
            return lines(pen, progress, &OPEN, self.picked + 1, named);
        }
        // What the picked thing costs a day.
        let n = self.picked as usize;
        let unit = if self.equip {
            research.edition.research().weapon_unit[n]
        } else {
            MOD_UNIT[n]
        };
        let (least, most) = (a_day(unit, 1), a_day(unit, FUNDING[9]));
        let rows = [
            (MIN_FUNDING[lang], 0x6A, LISTED),
            (MAX_FUNDING[lang], 0x82, LISTED),
            (named(n)?, 0x56, TOLD),
            (least.as_bytes(), 0x76, TOLD),
            (most.as_bytes(), 0x8E, TOLD),
        ];
        for (words, y, letters) in rows {
            pen.words(words, (0x14, y), 0x10, letters);
        }
        for y in [0x64, 0x9E, 0xB6] {
            line(pen.page, (0x12, y), (0x8E, y), 0x58);
        }
        for (r, word) in [(BEGIN, RESEARCH), (CLOSE, CANCEL_WORD)] {
            let letters = pen.lit(r);
            pen.button(word, [r[0], r[1], r[0] + BEGIN_WIDTH, r[3]], letters);
        }
        Ok(())
    }
}

fn progress(research: &Research, equip: bool) -> &[u16] {
    match equip {
        true => &research.weapons,
        false => &research.mods,
    }
}

/// 0x35006 to 0x3513A: the chart, an hour to a point, and the line from its
/// end to where the work will be done as it is funded now.
fn chart(page: &mut Page, research: &Research) {
    let short = |(x, y): (i32, i32)| (x as i16, y as i16);
    let (mut from, mut last) = (FOOT, 0);
    for (n, &w) in research.chart.iter().enumerate().take_while(|w| *w.1 != 0) {
        let to = (FOOT.0 + n as i32, FOOT.1 - w as i16 as i32 / 10);
        // Each piece begins past the last one's end, but the first.
        let begin = (from.0 + (n != 0) as i32, from.1);
        line(page, short(begin), short(to), 0xFC);
        (from, last) = (to, w as i32);
    }
    if research.funding != -1 {
        let hours = (DONE as i32 - last) / (10 * (research.funding + 1));
        let to = (from.0 + hours, TOP);
        line(page, short((from.0 + 1, from.1)), short(to), 0x58);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Sprites;
    use syn_formats::image::Indexed;

    /// A pass with the mouse at a place, and what was done.
    fn go(lab: &mut Lab, game: &mut Campaign, mut input: Input) -> (Option<Screen>, Input) {
        // Sprites enough for every letter and picture, all empty.
        let sprites = Sprites::of(vec![Indexed::new(0, 0); 0x500]);
        let mut pen = Pen {
            page: &mut Page::blank(),
            sprites: &sprites,
            lang: Tongue::default(),
            mouse: input.mouse,
        };
        let to = lab.pass(&mut pen, game, &mut input).unwrap();
        (to, input)
    }

    /// A click, the mouse there too.
    fn click(lab: &mut Lab, game: &mut Campaign, at: (u16, u16)) -> Option<Screen> {
        let mut input = Input {
            mouse: at,
            ..Input::default()
        };
        input.press(at);
        go(lab, game, input).0
    }

    fn lab() -> Lab {
        Lab {
            signs: vec![0; 0x4000],
            equip: true,
            looked_at: 0,
            picked: 0x1F,
            asked: false,
            passes: 0xFFFF,
            deals: Vec::new(),
        }
    }

    #[test]
    fn a_thing_is_picked_and_worked_on() {
        let (mut l, mut g) = (lab(), Campaign::start());
        // Weapons that can be begun: 4, 6, 7, 12. The second line, 12 down
        // from 0x56: number 6, the launcher.
        assert_eq!(click(&mut l, &mut g, (40, 0x56 + 14)), None);
        assert_eq!((l.asked, l.picked), (true, 6));
        assert_eq!(g.calendar.research.kind, 0);
        // RESEARCH.
        click(&mut l, &mut g, (40, 0xAA));
        let r = &g.calendar.research;
        assert_eq!((r.kind, r.item, r.funding, r.unit), (2, 6, 0, 333));
        assert!(!l.asked);
        // More funding, less, and none.
        click(&mut l, &mut g, (40, 220));
        assert_eq!(g.calendar.research.funding, 1);
        (0..3).for_each(|_| _ = click(&mut l, &mut g, (40, 270)));
        assert_eq!(g.calendar.research.funding, -1);
    }

    #[test]
    fn cancel_picks_nothing_and_the_last_picked_is_passed_over() {
        let (mut l, mut g) = (lab(), Campaign::start());
        // MODS; the second line is the second arms (number 4).
        click(&mut l, &mut g, (40, 300));
        assert!(!l.equip);
        click(&mut l, &mut g, (40, 0x56 + 14));
        assert_eq!((l.asked, l.picked), (true, 4));
        click(&mut l, &mut g, (40, 0xC4));
        assert_eq!((l.asked, l.picked), (false, 0));
        assert_eq!(g.calendar.research.kind, 0);
        // Begun, it is the last picked still, and no click takes it.
        click(&mut l, &mut g, (40, 0x56 + 14));
        click(&mut l, &mut g, (40, 0xAA));
        click(&mut l, &mut g, (40, 0x56 + 14));
        assert_eq!((l.asked, l.picked), (false, 4));
    }

    #[test]
    fn the_keys_do_what_the_places_do() {
        let (mut l, mut g) = (lab(), Campaign::start());
        g.calendar.research.begin(1, 1);
        let mut press = |l: &mut Lab, byte: u8| {
            let mut input = Input::default();
            input.key(byte);
            let (to, input) = go(l, &mut g, input);
            assert!(!input.keys[byte as usize]);
            (to, g.calendar.research.funding)
        };
        assert_eq!(press(&mut l, 0x4E), (None, 1));
        assert_eq!(press(&mut l, 0x4A), (None, 0));
        // F1 is both tabs' key; MODS, the first in the table, takes it.
        press(&mut l, 0x3B);
        assert!(!l.equip);
        press(&mut l, 0x3B);
        assert!(!l.equip);
        assert_eq!(press(&mut l, 0x1C).0, Some(Screen::Team));
        assert_eq!(press(&mut l, 0x01).0, Some(Screen::MainMenu));
    }

    #[test]
    fn the_chart_climbs_an_hour_a_point_and_aims_at_its_end() {
        let mut r = Research::default();
        r.begin(1, 1);
        // Two hours of 100: at 0x15E - 10 and - 20.
        r.chart[..2].copy_from_slice(&[100, 200]);
        r.funding = 9;
        let mut page = Page::blank();
        chart(&mut page, &r);
        let dot = |x: usize, y: usize| page.shown[y / 2 * 320 + x / 2];
        // The first hour's piece stands straight up from the foot.
        assert_eq!((dot(0xCC, 0x15C), dot(0xCC, 0x156)), (0xFC, 0xFC));
        // 2200 left at 100 an hour: 22 points on, at the top.
        assert_eq!(dot(0xCD + 22, 0x6E), 0x58);
        // Without funding there is no such line.
        r.funding = -1;
        let mut page = Page::blank();
        chart(&mut page, &r);
        assert!(!page.shown.contains(&0x58));
    }
}
