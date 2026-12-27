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
//!
//! What is done to the campaign is in `deal`. The port's own: the screen can be another
//! player's, on a copy of the campaign, or its owner's with others there: each has the agents of
//! some of the places in hand (`hands`) and does nothing with the rest.

use syn_engine::language::Phrase;
use syn_engine::newgame::Recruit;
use syn_engine::research::DONE;
use syn_engine::{codes, phrase};

use crate::campaign::Campaign;
use crate::deal::{free, take, Deal, Thing};
use crate::gear::{Gear, AGENT_NAMES, BODIES, MODS, MOD_NAMES, PLACES};
use crate::input::Input;
use crate::lists::{closer_mod, closer_weapon, line_spots, list, list_line, LOWER, RIGHT};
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
    /// A carried thing is held by the mouse: its type and shots; and what it was taken from.
    held: Option<(u8, i16)>,
    from: Option<(crate::deal::Who, Thing)>,
    /// PURCHASE buys for everyone in the team.
    for_all: bool,
    /// The team's place picked.
    place: u8,
    passes: u16,
    /// The places whose agents are this player's to do something with.
    hands: [bool; 4],
    /// What has been done, until it is taken from here.
    pub(crate) deals: Vec<Deal>,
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
    pub fn new(signs: Vec<u8>, pen: &mut Pen, game: &mut Campaign, hands: [bool; 4]) -> Team {
        let roster = &game.rosters[game.calendar.local as usize];
        let placed = |i: usize| roster[game.slots[i] as usize].place != 0;
        game.team_count = (0..4).filter(|&i| placed(i)).count() as u8;
        let own = |i: usize| placed(i) && hands[i];
        let place = (0..4).find(|&i| own(i)).unwrap_or(0) as u8;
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
            from: None,
            for_all: false,
            place,
            passes: 0,
            hands,
            deals: Vec::new(),
        }
    }

    /// Whether something is held by the mouse, and in no agent's hands.
    pub(crate) fn holding(&self) -> bool {
        self.held.is_some()
    }

    fn own(&self, place: u8) -> bool {
        self.hands[place as usize]
    }

    /// Whose the places are now. One that is this player's no more is left for one that is.
    pub(crate) fn hand(&mut self, hands: [bool; 4]) {
        self.hands = hands;
        if !self.own(self.place) {
            self.place = (0..4).find(|&i| self.own(i)).unwrap_or(self.place);
            (self.item, self.picked) = (0, false);
        }
    }

    /// The campaign has been changed from elsewhere, having been so: if the agent looked at is
    /// not what it was, what is picked of its things is no longer that.
    pub(crate) fn disturbed(&mut self, before: &Campaign, game: &Campaign) {
        let agent = |c: &Campaign| {
            let row = c.slots[self.place as usize] as usize;
            (row, c.rosters[c.calendar.local as usize][row])
        };
        let now = agent(game);
        if agent(before) == now {
            return;
        }
        self.slot = free(&now.1);
        if self.picked {
            (self.item, self.picked) = (0, false);
        }
    }

    /// The one of the picked place's things that is looked at.
    fn thing(&self, agent: &Recruit) -> Thing {
        let (kind, shots) = agent
            .weapons
            .get(self.slot as usize)
            .copied()
            .unwrap_or((0, 0));
        Thing {
            slot: self.slot,
            kind,
            shots,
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
        // (Nobody at all may be this player's.)
        let own = self.own(self.place);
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
            if let Some((who, thing)) = self.from.take() {
                let place = game.slots.iter().position(|&s| s as usize == to);
                let to = place.map_or(who.place, |p| p as u8);
                self.deals.push(Deal::Give(who, thing, to));
            }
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
                let carried = id.wrapping_sub(CARRIED) as usize;
                if !own && id >= 4 {
                    id = NONE;
                } else if id == LIST && self.item != 0 && inside(input.at, MIDDLE) {
                    game.reload_all(mine);
                    self.deals.push(Deal::ReloadAll(game.who(self.place)));
                    id = NONE;
                } else if carried < 8 && game.rosters[local][mine].weapons[carried].0 != 0 {
                    // A carried thing picked up; the rest move up.
                    let from = game.who(self.place);
                    let w = &mut game.rosters[local][mine].weapons;
                    self.slot = carried as u8;
                    self.picked = true;
                    self.item = w[carried].0;
                    self.tab = 2;
                    let (kind, shots) = take(w, carried);
                    self.held = Some((kind, shots));
                    self.from = Some((
                        from,
                        Thing {
                            slot: carried as u8,
                            kind,
                            shots,
                        },
                    ));
                    id = NONE;
                } else if id < 4 {
                    // A place's agent out of the team or into it.
                    if self.own(id) {
                        let who = game.who(id);
                        let comes = game.rosters[local][who.row as usize].place == 0;
                        if game.along(id, comes) {
                            self.deals.push(Deal::Along(who, comes));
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
            0..=3 if !self.own(id) => {}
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
            // (What follows is `Campaign::set_out`.)
            ACCEPT if game.team_count > 0 => to = Some(Screen::Mission),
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
            LIST if own => self.list_clicked(game, input.at)?,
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
        let short = own.and_then(|w| short(gear, w));
        if let Some((_, shots, full)) = short {
            pen.words(RELOAD_LABEL[pen.lang], (0x1F8, 0x100), 0xF, TOLD);
            let cost = ((full as i32 - shots as i32) as u32).wrapping_mul(w.shot_price);
            pen.words(format!(":{}", cost as i32), (0x22C, 0x100), 0xE, TOLD);
        }
        pen.live_button(if self.picked { SELL } else { PURCHASE }, LOWER);
        // RELOAD is offered for things research is done on.
        if short.is_some_and(|(k, ..)| research.weapons[k as usize - 1] == DONE) {
            pen.live_button(RELOAD, MIDDLE);
        }
    }

    /// `Menu::spots`.
    pub(crate) fn spots(&self, game: &Campaign) -> Vec<[u16; 4]> {
        let research = &game.calendar.research;
        let roster = &game.rosters[game.calendar.local as usize];
        let agent = &roster[game.slots[self.place as usize] as usize];
        let mut ids: Vec<u8> = (0..4).filter(|&i| self.own(i)).collect();
        ids.extend([TEAM_TAB, TEAM_TAB + 1, TEAM_TAB + 2, MENU, RESEARCH]);
        if game.team_count > 0 {
            ids.push(ACCEPT);
        }
        let carried = agent.weapons.iter().enumerate().filter(|w| w.1 .0 != 0);
        ids.extend(carried.map(|(k, _)| CARRIED + k as u8));
        let mut all: Vec<[u16; 4]> = ids.into_iter().map(place).collect();
        all.push(STRIP);
        // The list on the right, or what is under a closer look.
        match (self.tab, self.item) {
            _ if !self.own(self.place) => {}
            (0, 0) => {
                let there = (0..18u8)
                    .filter(|r| roster[*r as usize].health > -1 && !game.slots.contains(r));
                let row = |r: u8| {
                    let y = 0x7C + 12 * r as u16;
                    [0x1F4, y, 0x272, y + 12]
                };
                all.extend(there.map(row));
            }
            (1, 0) => all.extend(line_spots(&research.mods, &RIGHT, 0)),
            (_, 0) => all.extend(line_spots(&research.weapons, &RIGHT, 0)),
            _ => {
                all.extend([UPPER, LOWER]);
                let thing = agent.weapons.get(self.slot as usize);
                let short = thing.and_then(|&w| short(Gear::of(research.edition), w));
                let done = |k: u8| research.weapons[k as usize - 1] == DONE;
                if self.picked && short.is_some_and(|s| done(s.0)) {
                    all.push(MIDDLE);
                }
            }
        }
        all
    }

    /// 0x2201C: a click in the right-hand list's box.
    fn list_clicked(&mut self, game: &mut Campaign, at: (u16, u16)) -> Result<(), Error> {
        let local = game.calendar.local as usize;
        let mine = game.slots[self.place as usize] as usize;
        if self.item == 0 {
            match self.tab {
                0 => {
                    // A line of the roster: its agent into the picked
                    // place, unless it has a place already.
                    let row = ((at.1 as i32 / 2 - 0x3E) / 6 + 1) as u8;
                    if (1..0x13).contains(&row) {
                        let who = game.who(self.place);
                        if game.assign(self.place, row - 1) {
                            self.deals.push(Deal::Assign(who, row - 1));
                        }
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
                .filter(|&i| roster[game.slots[i as usize] as usize].place != 0 && self.own(i))
                .collect()
        } else {
            vec![self.place]
        };
        if inside(at, LOWER) {
            match (self.tab, self.picked) {
                (1, false) => {
                    for &i in &everyone {
                        if game.buy_mod(self.item, i) {
                            self.deals.push(Deal::Mod(game.who(i), self.item));
                        }
                    }
                    self.item = 0;
                }
                (1, true) => self.item = 0,
                (2, false) => {
                    for &i in &everyone {
                        if game.buy_weapon(self.item, i) {
                            self.deals.push(Deal::Weapon(game.who(i), self.item));
                        }
                    }
                    // (The original reckons the next empty one of the
                    // agent's eight here by a wrong agent; it is reckoned
                    // again before it is used.)
                }
                (2, true) => {
                    let thing = self.thing(&game.rosters[local][mine]);
                    game.sell(mine, self.slot as usize, self.item);
                    self.deals.push(Deal::Sell(game.who(self.place), thing));
                    self.item = 0;
                    self.slot = free(&game.rosters[local][mine]);
                    self.picked = false;
                }
                _ => {}
            }
        } else if inside(at, MIDDLE) {
            if self.picked {
                let thing = self.thing(&game.rosters[local][mine]);
                if game.reload(mine, self.slot as usize, self.item) {
                    self.deals.push(Deal::Reload(game.who(self.place), thing));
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

/// A thing that has not all its shots: its type, those it has and those it can have.
fn short(gear: &Gear, (kind, shots): (u8, i16)) -> Option<(u8, i16, i16)> {
    let full = gear.weapons.get((kind as usize).wrapping_sub(1))?.shots;
    (shots < full).then_some((kind, shots, full))
}

/// The three rules across a closer look (colour 0xEA).
fn rules(pen: &mut Pen) {
    for y in [0x10E, 0x126, 0x13E] {
        line(pen.page, (0x1F6, y), (0x270, y), 0xEA);
    }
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
        game.buy_mod(1, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1, 24_000)
        );
        // The same again is not sold twice.
        game.buy_mod(1, 1);
        assert_eq!(game.calendar.money, 24_000);
        // Arms 1: 5000, bits 3-4.
        game.buy_mod(4, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1 | 1 << 3, 19_000)
        );
        // Legs 2 are 30000: not with 19000.
        game.buy_mod(2, 1);
        assert_eq!(
            (agent(&game).mods ^ before, game.calendar.money),
            (1 << 1 | 1 << 3, 19_000)
        );
        // Eyes are the bits above the brain's: eyes 2 (item 14) is 2 at
        // bit 11, brain 1 (item 16) is 1 at bit 9.
        game.calendar.money = 1_000_000;
        game.buy_mod(14, 1);
        game.buy_mod(16, 1);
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
        game.buy_weapon(4, 2);
        game.buy_weapon(4, 2);
        let w = game.rosters[local][who].weapons;
        assert_eq!(
            (w[0], w[1], w[2], game.calendar.money),
            ((4, 11), (4, 11), (0, 0), 29_500)
        );
        assert_eq!(free(&game.rosters[local][who]), 2);
        // The minigun's price is kept below nought in the table: read as
        // the original reads it, no money is enough.
        game.calendar.money = u32::MAX / 2;
        game.buy_weapon(6, 2);
        assert_eq!(free(&game.rosters[local][who]), 2);
        // The ninth has nowhere to go and is not paid for.
        game.calendar.money = 30_000;
        for _ in 0..7 {
            game.buy_weapon(4, 2);
        }
        assert_eq!(
            (free(&game.rosters[local][who]), game.calendar.money),
            (8, 28_500)
        );
    }
}
