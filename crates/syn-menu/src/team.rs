//! Screen 7, the team (MAIN.EXE 0x1FBC0).
//!
//! Its ground is MSELECT.DAT. On the left the team's four places; in the
//! middle the picked place's agent, with what is built into it and the
//! eight things it carries; on the right one of three lists: TEAM (the
//! roster's 18 in their cryo chamber), MODS (what can be built in) and
//! EQUIP (what can be carried), of which a line clicked becomes a closer
//! look with PURCHASE and CANCEL. A carried thing clicked is looked at
//! the same way, with SELL and, where it has shots, RELOAD.
//!
//! The right button on a place takes its agent out of the team or back
//! in (never the last one out); on a carried thing it picks the thing up,
//! to be let go on another place's box; on RELOAD it fills everything the
//! agent carries. A click on the strip under the top two places makes
//! PURCHASE buy for everyone in the team.
//!
//! ACCEPT goes to the mission (if anyone is in the team), MENU to the
//! main menu, RESEARCH to research.

use syn_engine::language::Phrase;
use syn_engine::newgame::Recruit;
use syn_engine::research::DONE;
use syn_engine::{codes, phrase};

use crate::campaign::Campaign;
use crate::gear::{Gear, AGENT_NAMES, BODIES, MODS, MOD_NAMES, PLACES};
use crate::input::Input;
use crate::lists::{closer_mod, closer_weapon, list, list_line, LOWER, RIGHT};
use crate::page::{dashes, fill, inside, key_down, line, under};
use crate::pen::{Pen, CANCEL_WORD, LETTERS, LISTED, TOLD};
use crate::{Error, Screen};

/// 0x5457C on.
pub(crate) const TITLE: Phrase = phrase![
    "TEAM SELECTION",
    "CHOIX DE L'EQUIPE",
    "SELEZIONE SQUADRA",
    "TEAM-AUSWAHL",
    "SELECCION EQUIPO"
];
const RESEARCH_WORD: Phrase = phrase!["RESEARCH", "RECHERCHE", "RICERCA", "FORSCHEN", "LAB."]
    .revolt_spanish(codes!("LABORAT."));
const TABS: [Phrase; 3] = [
    phrase!["TEAM", "EQUIPE", "SQUADRA", "TEAM", "EQUIPO"].revolt_spanish(codes!("GRUPO")),
    phrase!["MODS", "MODIFS", "MODIF.", "KÖRPER", "CAMBIOS"].revolt_spanish(codes!("MODIFICAR")),
    phrase!["EQUIP", "EQUIPER", "EQUIPAG.", "AUSRÜST.", "ARMAS"].revolt_spanish(codes!("EQUIPO")),
];
const SELL: Phrase = phrase!["SELL", "VENDRE", "VENDI", "VERKAUF", "VENDE"];
const PURCHASE: Phrase = phrase!["PURCHASE", "ACHETER", "COMPRA", "KAUF", "COMPRA"];
const RELOAD: Phrase =
    phrase!["RELOAD", "RECHARG.", "RICAR.", "MUNIT.", "CARGA"].revolt_spanish(codes!("RECARGA"));
const RELOAD_LABEL: Phrase =
    phrase!["RELOAD", "CHARG.", "RICAR.", "NACHL.", "CARGA"].revolt_spanish(codes!("RECARGA"));
const CRYO: Phrase = phrase![
    "CRYO CHAMBER",
    "LE CHAMBRE CRYO",
    "VANI IBERNANTI",
    "IN KÜHLSCHLAF",
    "BIO CAMARA"
];
const EMPTY: Phrase = phrase!["EMPTY", "VIDE", "VUOTO", "LEER", "VACIO"];
const SPECIAL_AGENT: Phrase = phrase![
    "SPECIAL AGENT",
    "AGENT SPECIAL",
    "AGENTE SPECIALE",
    "SONDERAGENT",
    "AGENTE ESPECIAL"
];

/// The numbers of `PLACES` (0 to 3 are the team's places, 11 to 18 the
/// carried things).
const TEAM_TAB: u8 = 4;
const ACCEPT: u8 = 7;
const MENU: u8 = 8;
const CARRIED: u8 = 0xB;
const LIST: u8 = 0x15;
const RESEARCH: u8 = 0x16;
/// The strip that makes PURCHASE buy for all; not in the table.
const FOR_ALL: u8 = 0x17;
const NONE: u8 = 0x18;

/// The upper two buttons under a closer look, and the strip.
const MIDDLE: [u16; 4] = [0x1F4, 0x126, 0x272, 0x13C];
const UPPER: [u16; 4] = [0x1F4, 0x10E, 0x272, 0x126];
const STRIP: [u16; 4] = [0x14, 0x98, 0x8C, 0x9E];

fn place(id: u8) -> [u16; 4] {
    PLACES
        .iter()
        .find(|p| p.1 == id)
        .expect("a place of the table")
        .0
}

#[derive(Clone)]
pub struct Team {
    signs: Vec<u8>,
    /// The list shown: 0 TEAM, 1 MODS, 2 EQUIP.
    tab: u8,
    /// The thing looked at closer (its number and 1); 0 for the list.
    item: u8,
    /// A carried thing is what is looked at, and which.
    picked: bool,
    slot: u8,
    /// A carried thing is held by the mouse: its type and shots.
    held: Option<(u8, i16)>,
    /// PURCHASE buys for everyone in the team.
    for_all: bool,
    /// The team's place picked.
    place: u8,
    passes: u16,
}

/// The first of an agent's eight that is empty; 8 for none (0x234A0).
fn free(r: &Recruit) -> u8 {
    r.weapons.iter().position(|w| w.0 == 0).unwrap_or(8) as u8
}

/// A carried thing's sprite in the row of eight and when held.
fn small(kind: u8) -> usize {
    if kind == 0x11 {
        0x1C
    } else {
        kind as usize + 0xD
    }
}

/// 0x22850: how full a carried thing is, as a bar under its picture.
fn shots_bar(pen: &mut Pen, at: (i32, i32), full: i16, shots: i16) {
    if shots < 0 {
        return;
    }
    let shots = shots.min(full);
    let wide = if full == 0 {
        0x18
    } else {
        (shots as i32 * 24 / full as i32) & 0xFFFF
    };
    fill(pen.page, (at.0 + 4, at.1 + 0x16), (wide, 6), 0xC);
}

impl Team {
    /// 0x1FBC0's start. `signs` is MLOGOS.DAT.
    pub fn new(signs: Vec<u8>, pen: &mut Pen, game: &mut Campaign) -> Team {
        let roster = &game.rosters[game.calendar.local as usize];
        let placed = |i: usize| roster[game.slots[i] as usize].place != 0;
        game.team_count = (0..4).filter(|&i| placed(i)).count() as u8;
        let place = (0..4).find(|&i| placed(i)).unwrap_or(0) as u8;
        pen.title(TITLE);
        Team {
            signs,
            tab: 2,
            item: 0,
            picked: false,
            // (The original counts the things carried by the roster's
            // agent of the place's *number* here, not the place's agent;
            // the count is not used before it is made anew.)
            slot: free(&roster[place as usize]),
            held: None,
            for_all: false,
            place,
            passes: 0,
        }
    }

    /// A pass of the loop at 0x1FD31, the calendar's turn already taken.
    /// `Some` is the screen gone to.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
    ) -> Result<Option<Screen>, Error> {
        let gear = Gear::of(game.edition());
        let mouse = input.mouse;
        let local = game.calendar.local as usize;
        self.passes = self.passes.wrapping_add(1);
        pen.page.restore();
        pen.accept();
        pen.menu();
        // RESEARCH (not in a game of several), and the three lists'.
        pen.live_button(RESEARCH_WORD, place(RESEARCH));
        for tab in [0u8, 2, 1] {
            let shown = self.tab == tab;
            pen.tab(
                TABS[tab as usize],
                place(TEAM_TAB + tab),
                shown,
                self.passes,
            );
        }
        pen.date(game);
        pen.sign(&self.signs, 0x20, game, (9, 7));
        // The four places: a number where the agent is in the team, and
        // a bar beside it.
        for (i, &(r, ..)) in PLACES.iter().enumerate().take(4) {
            let agent = game.rosters[local][game.slots[i] as usize];
            if agent.place != 0 {
                pen.sprite(i + 1, (r[0] as i32, r[1] as i32));
            }
            let x = r[0] as i32 + if i % 2 == 0 { 0x30 } else { 0x32 };
            let colour = if agent.place != 0 { 0xC } else { 0xA };
            fill(pen.page, (x, r[1] as i32 + 4), (6, 0x24), colour);
        }
        // The picked place in a box of dashes.
        let r = PLACES[self.place as usize].0;
        let (x0, y0, x1, y1) = (r[0], r[1], r[2].wrapping_sub(2), r[3].wrapping_sub(2));
        for (from, to) in [
            ((x0, y0), (x1, y0)),
            ((x0, y0), (x0, y1)),
            ((x0, y1), (x1, y1)),
            ((x1, y0), (x1, y1)),
        ] {
            dashes(pen.page, from, to, (0x58, 0xFC), self.passes);
        }
        let mine = game.slots[self.place as usize] as usize;
        let agent = game.rosters[local][mine];
        if agent.health > -1 {
            self.agent(pen, &agent);
        }
        // The lines from the names of what is built in to the picture.
        for (y, x) in [
            (0x7C, 0xFE),
            (0x84, 0x108),
            (0xAE, 0x10A),
            (0xD2, 0xFC),
            (0xE8, 0x12E),
            (0x100, 0x108),
        ] {
            line(pen.page, (0x16A, y), (x, y), 0x58);
        }
        // What the agent carries.
        for (k, &(kind, shots)) in agent.weapons.iter().enumerate() {
            let at = (0x16E + 0x20 * (k as i32 % 4), 0x134 + 0x20 * (k as i32 / 4));
            if kind == 0 {
                continue;
            }
            pen.sprite(small(kind), at);
            if gear.has_shots[kind as usize] {
                shots_bar(pen, at, gear.weapons[kind as usize - 1].shots, shots);
            }
        }
        match self.tab {
            0 => self.roster(pen, game),
            1 | 2 if self.item == 0 => list(pen, self.tab == 2, &game.calendar.research)?,
            1 => self.built_in(pen)?,
            2 => self.carried(pen, &agent, game),
            _ => {}
        }
        pen.sum(game.calendar.money, 0x58);
        if self.for_all {
            pen.sprite(0x4D, (0x14, 0x98));
        }
        // What the mouse and keys did.
        let mut id = NONE;
        if let (true, Some((kind, shots))) = (input.right_held, self.held) {
            // A thing held goes with the mouse.
            let at = (mouse.0 as i32, mouse.1 as i32);
            pen.sprite(small(kind), at);
            if gear.has_shots[kind as usize] {
                shots_bar(pen, at, gear.weapons[kind as usize - 1].shots, shots);
            }
        } else if let Some(held) = self.held.take() {
            // Let go: to the agent of the place the mouse is on, if there
            // is one with room; else back to where it came from.
            let boxes: [[u16; 4]; 4] = [
                [0x10, 0x50, 0x50, 0xA2],
                [0x50, 0x50, 0x90, 0xA2],
                [0x10, 0xA2, 0x50, 0xF6],
                [0x50, 0xA2, 0x90, 0xF6],
            ];
            let over = (0..4)
                .find(|&i| inside(mouse, boxes[i]))
                .map(|i| game.slots[i] as usize);
            let roster = &mut game.rosters[local];
            let mut to = over.filter(|&r| roster[r].name != 0xFF).unwrap_or(mine);
            if free(&roster[to]) > 7 {
                to = mine;
            }
            let k = free(&roster[to]) as usize;
            // (With no room there either the original writes past the
            // agent's eight.)
            let w = roster[to]
                .weapons
                .get_mut(k)
                .ok_or(Error::OffTheRails("a thing let go with nowhere to go"))?;
            *w = held;
            self.slot = free(&roster[mine]);
            self.item = 0;
            self.picked = false;
        } else {
            if input.click || input.right {
                input.click = false;
                id = if inside(input.at, STRIP) {
                    FOR_ALL
                } else {
                    under(&PLACES, input.at)
                };
            }
            if input.right {
                input.right = false;
                let roster = &mut game.rosters[local];
                let carried = id.wrapping_sub(CARRIED) as usize;
                if id == LIST && self.item != 0 && inside(input.at, MIDDLE) {
                    // Everything the agent carries filled, as far as the
                    // money goes.
                    for w in roster[mine].weapons.iter_mut().filter(|w| w.0 != 0) {
                        let (kind, full) = (w.0 as usize, gear.reload_full[w.0 as usize] as i32);
                        let cost = (gear.reload_price[kind] as u32)
                            .wrapping_mul((full - w.1 as i32) as u32);
                        if cost <= game.calendar.money
                            && full > w.1 as i32
                            && game.calendar.research.weapons[kind - 1] == DONE
                        {
                            game.calendar.money -= cost;
                            w.1 = full as i16;
                        }
                    }
                    id = NONE;
                } else if carried < 8 && roster[mine].weapons[carried].0 != 0 {
                    // A carried thing picked up; the rest move up.
                    let w = &mut roster[mine].weapons;
                    self.slot = carried as u8;
                    self.picked = true;
                    self.item = w[carried].0;
                    self.tab = 2;
                    self.held = Some(w[carried]);
                    w[carried] = (0, 0);
                    for k in 0..7 {
                        if w[k].0 == 0 {
                            w.swap(k, k + 1);
                        }
                    }
                    id = NONE;
                } else if id < 4 {
                    // A place's agent out of the team or into it.
                    let agent = &mut roster[game.slots[id as usize] as usize];
                    if agent.health > -1 {
                        if agent.place != 0 {
                            game.team_count = game.team_count.wrapping_sub(1);
                            if game.team_count == 0 {
                                agent.place = id + 1;
                                game.team_count = 1;
                            } else {
                                agent.place = 0;
                            }
                        } else {
                            agent.place = id + 1;
                            game.team_count = game.team_count.wrapping_add(1);
                        }
                    }
                    id = NONE;
                }
            }
        }
        if id == NONE {
            id = key_down(&PLACES, &mut input.keys);
        }
        let mut to = None;
        match id {
            0..=3 => {
                self.place = id;
                self.slot = free(&game.rosters[local][game.slots[id as usize] as usize]);
                self.picked = false;
            }
            4..=6 => {
                self.picked = false;
                self.item = 0;
                self.tab = id - TEAM_TAB;
                if self.tab == 2 {
                    self.slot = free(&game.rosters[local][mine]);
                }
            }
            ACCEPT if game.team_count > 0 => {
                // The day gone on is noted, and the day's count made a
                // mission's, whose day is a third as long.
                let c = &mut game.calendar;
                game.went = (c.year as u32).wrapping_mul(365).wrapping_add(c.day as u32);
                c.count /= 3;
                to = Some(Screen::Mission);
            }
            MENU => to = Some(Screen::MainMenu),
            0xB..=0x12 => {
                let k = (id - CARRIED) as usize;
                let kind = game.rosters[local][mine].weapons[k].0;
                if kind != 0 {
                    self.slot = k as u8;
                    self.item = kind;
                    self.picked = true;
                    self.tab = 2;
                }
            }
            LIST => self.list_clicked(game, input.at)?,
            RESEARCH => to = Some(Screen::Research),
            FOR_ALL => self.for_all = !self.for_all,
            _ => {}
        }
        pen.pointer();
        Ok(to)
    }

    /// The agent's name and picture, with what is built in and its names.
    fn agent(&self, pen: &mut Pen, agent: &Recruit) {
        let lang = pen.lang;
        let name = AGENT_NAMES.get(agent.name as usize).copied().unwrap_or("");
        let words = [SPECIAL_AGENT[lang], name.as_bytes()].join(&b' ');
        pen.words(&words, (0x9E, 0x58), 0xE, LETTERS);
        let mods = agent.mods as usize;
        let sex = mods & 1;
        let body = BODIES[sex];
        let part = |pen: &mut Pen, n: usize, at: (u16, u16, u16)| {
            pen.sprite(n, (at.1 as i32, at.2 as i32));
        };
        let named = |pen: &mut Pen, record: usize, y: i32| {
            let name = MOD_NAMES[MODS[record].name as usize][lang];
            pen.words(name, (0x16E, y), 0xE, TOLD);
        };
        let (legs, arms, chest) = ((mods >> 1) & 3, (mods >> 3) & 3, (mods >> 5) & 3);
        let (heart, brain, eyes) = ((mods >> 7) & 3, (mods >> 9) & 3, (mods >> 11) & 3);
        part(pen, body[0].0 as usize + sex, body[0]);
        part(pen, body[2].0 as usize + arms, body[2]);
        part(pen, body[1].0 as usize + legs, body[1]);
        if arms != 0 {
            named(pen, arms + 2, 0xE4);
        }
        if legs != 0 {
            named(pen, legs - 1, 0xFC);
        }
        if eyes != 0 {
            part(pen, 0x3B + eyes, body[6]);
            named(pen, eyes + 0xB, 0x8A);
        }
        if brain != 0 {
            part(pen, 0x38 + brain, body[5]);
            named(pen, brain + 0xE, 0x72);
        }
        if chest != 0 {
            part(pen, body[3].0 as usize + chest, body[3]);
            named(pen, chest + 5, 0xCE);
        }
        if heart != 0 {
            part(pen, 0x35 + heart, body[4]);
            named(pen, heart + 8, 0xA2);
        }
    }

    /// The TEAM list: the roster's 18, with the place's number before
    /// those in a place; the line under the mouse lit.
    fn roster(&self, pen: &mut Pen, game: &Campaign) {
        // (Its heading is written with a line of colour 0xFC under every
        // letter, by the words' routine's own means.)
        let lang = pen.lang;
        pen.underlined(CRYO[lang], (0x1F8, 0x6C), 0xE, TOLD, 0xFC);
        let roster = &game.rosters[game.calendar.local as usize];
        let row = |pen: &mut Pen, r: usize, letters: usize, empty: bool| {
            let y = 0x7C + 0xC * r as i32;
            for i in (0..4).filter(|&i| game.slots[i] as usize == r) {
                pen.words((i + 1).to_string(), (0x1F8, y), 0xE, letters);
            }
            let name = match roster[r].health > -1 {
                true => AGENT_NAMES
                    .get(roster[r].name as usize)
                    .map(|n| n.as_bytes()),
                false => empty.then_some(EMPTY[lang]),
            };
            pen.words(name.unwrap_or(b""), (0x208, y), 0xE, letters);
        };
        for r in 0..18 {
            row(pen, r, LISTED, true);
        }
        if inside(pen.mouse, [0x1F4, 0x76, 0x272, 0x156]) {
            let r = (pen.mouse.1 as i32 - 0x7C) / 0xC;
            if (r as u16) < 0x12 {
                row(pen, r as u16 as usize, TOLD, false);
            }
        }
    }

    /// A closer look at a thing to build in (0x22A10 with 1), with
    /// PURCHASE and CANCEL.
    fn built_in(&self, pen: &mut Pen) -> Result<(), Error> {
        rules(pen);
        closer_mod(pen, self.item)?;
        if !self.picked {
            pen.live_button(PURCHASE, LOWER);
        }
        pen.live_button(CANCEL_WORD, UPPER);
        Ok(())
    }

    /// A closer look at a thing to carry (0x22A10 with 2): for sale with
    /// PURCHASE, or the agent's own with SELL and, short of shots, what
    /// filling it costs and RELOAD.
    fn carried(&self, pen: &mut Pen, agent: &Recruit, game: &Campaign) {
        let research = &game.calendar.research;
        let gear = Gear::of(research.edition);
        rules(pen);
        let Some((n, w)) = (self.item as usize)
            .checked_sub(1)
            .and_then(|n| Some((n, gear.weapons.get(n)?)))
        else {
            return;
        };
        closer_weapon(pen, self.item, research.prices[n], gear);
        pen.live_button(CANCEL_WORD, UPPER);
        // The agent's own: its shots are those of the thing in the agent's
        // hands, the prices those of the thing looked at (the same thing,
        // unless the agent's things moved since).
        let own = self
            .picked
            .then(|| agent.weapons.get(self.slot as usize).copied())
            .flatten();
        let short = own.and_then(|(k, shots)| {
            let full = gear.weapons.get((k as usize).wrapping_sub(1))?.shots;
            (shots < full).then_some((k, shots, full))
        });
        if let Some((_, shots, full)) = short {
            pen.words(RELOAD_LABEL[pen.lang], (0x1F8, 0x100), 0xF, TOLD);
            let cost = ((full as i32 - shots as i32) as u32).wrapping_mul(w.shot_price);
            pen.words(format!(":{}", cost as i32), (0x22C, 0x100), 0xE, TOLD);
        }
        pen.live_button(if self.picked { SELL } else { PURCHASE }, LOWER);
        // RELOAD is offered for things research is done on.
        if short.is_some_and(|(k, _, _)| research.weapons[k as usize - 1] == DONE) {
            pen.live_button(RELOAD, MIDDLE);
        }
    }

    /// 0x2201C: a click in the right-hand list's box.
    fn list_clicked(&mut self, game: &mut Campaign, at: (u16, u16)) -> Result<(), Error> {
        let gear = Gear::of(game.edition());
        let local = game.calendar.local as usize;
        let mine = game.slots[self.place as usize] as usize;
        if self.item == 0 {
            match self.tab {
                0 => {
                    // A line of the roster: its agent into the picked
                    // place, unless it has a place already.
                    let row = ((at.1 as i32 / 2 - 0x3E) / 6 + 1) as u8;
                    let roster = &mut game.rosters[local];
                    let taken = (1..0x13).contains(&row) && !game.slots.contains(&(row - 1));
                    if taken && roster[row as usize - 1].health > -1 {
                        if roster[mine].place != 0 {
                            game.team_count = game.team_count.wrapping_sub(1);
                        }
                        roster[mine].place = 0;
                        game.slots[self.place as usize] = row - 1;
                        game.team_count = game.team_count.wrapping_add(1);
                        roster[row as usize - 1].place = self.place + 1;
                    }
                }
                1 => {
                    self.item =
                        list_line(&game.calendar.research.mods, at, &RIGHT).map_or(0, |l| l.1)
                }
                _ => {
                    self.item =
                        list_line(&game.calendar.research.weapons, at, &RIGHT).map_or(0, |l| l.1)
                }
            }
            return Ok(());
        }
        let everyone: Vec<u8> = if self.for_all {
            let roster = &game.rosters[local];
            (0..4u8)
                .filter(|&i| roster[game.slots[i as usize] as usize].place != 0)
                .collect()
        } else {
            vec![self.place]
        };
        if inside(at, LOWER) {
            match (self.tab, self.picked) {
                (1, false) => {
                    for &i in &everyone {
                        buy_mod(game, self.item, i);
                    }
                    self.item = 0;
                }
                (1, true) => self.item = 0,
                (2, false) => {
                    for &i in &everyone {
                        buy_weapon(game, self.item, i);
                    }
                    // (The original reckons the next empty one of the
                    // agent's eight here by a wrong agent; it is reckoned
                    // again before it is used.)
                }
                (2, true) => {
                    // Sold: for its price, or a quarter of it when it is
                    // short of shots.
                    let w = &mut game.rosters[local][mine].weapons;
                    let k = self.slot as usize;
                    let (kind, shots) = w[k];
                    let of = (self.item as usize).wrapping_sub(1);
                    let price = game.calendar.research.prices.get(of).copied().unwrap_or(0);
                    let full = gear.reload_full[kind as usize] as i32;
                    let gain = if (shots as i32) < full {
                        price.wrapping_mul(25) / 100
                    } else {
                        price
                    };
                    game.calendar.money = game.calendar.money.wrapping_add(gain as u32);
                    self.item = 0;
                    w[k] = (0, 0);
                    for k in k..7 {
                        w[k] = w[k + 1];
                        w[k + 1] = (0, 0);
                    }
                    self.slot = free(&game.rosters[local][mine]);
                    self.picked = false;
                }
                _ => {}
            }
        } else if inside(at, MIDDLE) {
            if self.picked {
                // RELOAD.
                let looked = gear.weapons.get((self.item as usize).wrapping_sub(1));
                let w = &mut game.rosters[local][mine].weapons[self.slot as usize];
                if let (Some(looked), Some(own)) =
                    (looked, gear.weapons.get((w.0 as usize).wrapping_sub(1)))
                {
                    let cost =
                        ((looked.shots as i32 - w.1 as i32) as u32).wrapping_mul(looked.shot_price);
                    let done = game.calendar.research.weapons[w.0 as usize - 1] == DONE;
                    if cost <= game.calendar.money && w.1 < own.shots && done {
                        game.calendar.money -= cost;
                        w.1 = looked.shots;
                    }
                }
            }
        } else {
            // CANCEL, or anywhere else in the box.
            self.item = 0;
            self.picked = false;
            self.slot = free(&game.rosters[local][mine]);
        }
        Ok(())
    }
}

/// The three rules across a closer look (colour 0xEA).
fn rules(pen: &mut Pen) {
    for y in [0x10E, 0x126, 0x13E] {
        line(pen.page, (0x1F6, y), (0x270, y), 0xEA);
    }
}

/// 0x23120: a thing built into the agent of a place, if the money is
/// there and the agent has not that very thing.
fn buy_mod(game: &mut Campaign, item: u8, place: u8) {
    let Some(m) = MODS.get((item as usize).wrapping_sub(1)) else {
        return;
    };
    if m.price > game.calendar.money {
        return;
    }
    let agent =
        &mut game.rosters[game.calendar.local as usize][game.slots[place as usize] as usize];
    if agent.health <= -1 {
        return;
    }
    // Legs, arms, chest, heart, eyes, brain: three levels each, two
    // bits of the agent's word each.
    let (level, shift) = match item {
        1..=3 => (item, 1),
        4..=6 => (item - 3, 3),
        7..=9 => (item - 6, 5),
        10..=12 => (item - 9, 7),
        13..=15 => (item - 12, 11),
        _ => (item - 15, 9),
    };
    let (bits, mask) = ((level as u16) << shift, 3u16 << shift);
    if agent.mods & mask == bits {
        return;
    }
    agent.mods = (agent.mods & !mask) | bits;
    game.calendar.money -= m.price;
}

/// 0x23370: a thing for the agent of a place to carry, full, if the
/// money is there and one of its eight is empty.
fn buy_weapon(game: &mut Campaign, item: u8, place: u8) {
    let gear = Gear::of(game.edition());
    let Some(w) = gear.weapons.get((item as usize).wrapping_sub(1)) else {
        return;
    };
    let agent =
        &mut game.rosters[game.calendar.local as usize][game.slots[place as usize] as usize];
    let k = free(agent) as usize;
    let price = game.calendar.research.prices[item as usize - 1] as u32;
    if price > game.calendar.money || k >= 8 || agent.health <= -1 {
        return;
    }
    agent.weapons[k] = (item, w.shots);
    game.calendar.money = game.calendar.money.wrapping_sub(price);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carried_things_small_picture() {
        assert_eq!(
            (small(3), small(0x10), small(0x11), small(0x12)),
            (0x10, 0x1D, 0x1C, 0x1F)
        );
    }

    #[test]
    fn a_mod_is_two_bits_of_the_agent_and_is_paid_once() {
        let mut game = Campaign::start();
        let agent = |g: &Campaign| g.rosters[g.calendar.local as usize][g.slots[1] as usize];
        let before = agent(&game).mods;
        let other = game.rosters[game.calendar.local as usize][game.slots[0] as usize].mods;
        // Legs 1: 6000 of the 30000, bits 1-2.
        buy_mod(&mut game, 1, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1, 24_000)
        );
        // The same again is not sold twice.
        buy_mod(&mut game, 1, 1);
        assert_eq!(game.calendar.money, 24_000);
        // Arms 1: 5000, bits 3-4.
        buy_mod(&mut game, 4, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1 | 1 << 3, 19_000)
        );
        // Legs 2 are 30000: not with 19000.
        buy_mod(&mut game, 2, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1 | 1 << 3, 19_000)
        );
        // Eyes are the bits above the brain's: eyes 2 (item 14) is 2 at
        // bit 11, brain 1 (item 16) is 1 at bit 9.
        game.calendar.money = 1_000_000;
        buy_mod(&mut game, 14, 1);
        buy_mod(&mut game, 16, 1);
        assert_eq!(
            agent(&game).mods ^ before,
            1 << 1 | 1 << 3 | 2 << 11 | 1 << 9
        );
        // Nobody else's.
        assert_eq!(
            game.rosters[game.calendar.local as usize][game.slots[0] as usize].mods,
            other
        );
    }

    #[test]
    fn a_thing_is_bought_full_into_the_first_empty_of_eight() {
        let mut game = Campaign::start();
        let local = game.calendar.local as usize;
        let who = game.slots[2] as usize;
        game.rosters[local][who].weapons = [(0, 0); 8];
        // A shotgun (the fourth thing): 250, 11 shots (and the one in it).
        buy_weapon(&mut game, 4, 2);
        buy_weapon(&mut game, 4, 2);
        let w = game.rosters[local][who].weapons;
        assert_eq!(
            (w[0], w[1], w[2], game.calendar.money),
            ((4, 11), (4, 11), (0, 0), 29_500)
        );
        assert_eq!(free(&game.rosters[local][who]), 2);
        // The minigun's price is kept below nought in the table: read as
        // the original reads it, no money is enough.
        game.calendar.money = u32::MAX / 2;
        buy_weapon(&mut game, 6, 2);
        assert_eq!(free(&game.rosters[local][who]), 2);
        // The ninth has nowhere to go and is not paid for.
        game.calendar.money = 30_000;
        for _ in 0..7 {
            buy_weapon(&mut game, 4, 2);
        }
        assert_eq!(
            (free(&game.rosters[local][who]), game.calendar.money),
            (8, 28_500)
        );
    }
}
