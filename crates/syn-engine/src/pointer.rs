//! The mouse pointer: MAIN.EXE 0x2CB40, called from the panel's drawing
//! (0x2D0E0) after the scanner and before the line of words.
//!
//! It chooses the pointer's shape — a sprite of HPOINTER — by what the
//! mouse is on: the things the pass's drawing has just found under it
//! (0x60B14, 0x60B12, 0x60B1A), and whether the selected agent could hit
//! them with what it has in hand. On a weapon lying about it also names
//! the weapon for the line of words and, by turns of five passes, shows it
//! in the selected agent's first free weapon box with a full bar.
//!
//! The pointer itself is put on the screen that is shown, not into the
//! page the pass draws (0x1D2C0, 0x4165E): the sprite's first row left out,
//! its second at 16 above the mouse, its left edge 16 to the left — so the
//! arrows' tips and the sights' middles are on the mouse. The colours are
//! the sprite's own numbers in the mission's palette. (Seen on the
//! original's screen for sprites 1, 2, 5 and 6.)

use crate::{codes, language::Phrase, phrase};
use crate::{
    command::{weapon_box, Input, Ui, PANEL_WIDTH},
    panel::{weapon_picture, Draw},
    thing::flag,
    words::centred,
    world::person_ptr,
    World,
};
use syn_formats::{sprite::SpriteBank, Error};

/// The pointer's sprite in HPOINTER.
pub mod shape {
    /// The selected agent is no record the engine has, and the choice needs
    /// one: the original reads what lies before the people records.
    pub const UNKNOWN: u8 = 0;
    /// On the panel: the yellow arrow.
    pub const PANEL: u8 = 1;
    /// On the map: the white arrow.
    pub const MAP: u8 = 2;
    /// On a weapon lying about: the hand.
    pub const TAKE: u8 = 4;
    /// On someone else, or on a vehicle: the white sights.
    pub const AIM: u8 = 5;
    /// The same within reach and in sight of the weapon in hand: the red
    /// sights.
    pub const IN_REACH: u8 = 6;
}

/// The pointer's pixels on the screen for a mouse at `mouse`: (x, y, colour
/// number). Rows 1.. of the sprite, row r at mouse y - 17 + r, column c at
/// mouse x - 16 + c. Nothing for the shape not known.
pub fn pixels(
    shape: u8,
    mouse: (i32, i32),
    bank: &SpriteBank,
) -> Result<Vec<(i32, i32, u8)>, Error> {
    if shape == shape::UNKNOWN {
        return Ok(Vec::new());
    }
    let s = bank.get(shape as usize)?;
    let mut out = Vec::new();
    for r in 1..s.height {
        for c in 0..s.width {
            if s.opaque[r * s.width + c] {
                let at = (mouse.0 - 16 + c as i32, mouse.1 - 17 + r as i32);
                out.push((at.0, at.1, s.pixels[r * s.width + c]));
            }
        }
    }
    Ok(out)
}

/// Table 0x54B10: the weapons' names by type — as they are in the original,
/// the stray ones too. (Type 0 reads what is before the table.)
const NAMES: [Phrase; 0x14] = [
    phrase![
        "BRAIN V3",
        "CERVEAU V3",
        "CERVELLO V3",
        "HIRN MOD. III",
        "CEREBRO V3"
    ],
    phrase![
        "PERSUADERTRON",
        "PERSUADOTRON",
        "PERSUADERTRON",
        "ÜBERZEUGSTRAHL",
        "PERSUASOR"
    ],
    phrase!["PISTOL", "PISTOLET", "PISTOLA", "PISTOLE", "PISTOLA"],
    phrase![
        "GAUSS GUN",
        "PISTOLET GAUSS",
        "PISTOLA GAUSS",
        "GAUSSWERFER",
        "LANZAMISILES"
    ],
    phrase!["SHOTGUN", "FUSIL", "FUCILE", "SCHROTGEWEHR", "ESCOPETA"],
    phrase!["UZI", "UZI", "UZI", "MP", "UZI"],
    phrase![
        "MINI-GUN",
        "P.M",
        "MINI-PISTOLA",
        "MINIATURGEWEHR",
        "MINIATURGEWEHR"
    ]
    .revolt_spanish(codes!("MINI-PISTOLA")),
    phrase!["LASER", "LASER", "LASER", "LASER", "LASER"],
    phrase![
        "FLAMER",
        "LANCE-FLAMMES",
        "LANCIAFIAMME",
        "FLAMMENWERFER",
        "LANZALLAMAS"
    ],
    phrase![
        "LONG RANGE",
        "LONGUE PORTEE",
        "LUNGA GITTATA",
        "FERNWAFFE",
        "FUSIL"
    ],
    phrase!["SCANNER", "SCANNER", "SCANNER", "ABTASTER", "SCANNER"],
    phrase![
        "MEDIKIT",
        "MEDIKIT",
        "KIT MEDICO",
        "MEDIPACK",
        "EQUIPO MEDICO"
    ],
    phrase![
        "TIME BOMB",
        "BOMBE A RETRD.",
        "BOMBA A TEMPO",
        "ZEITBOMBE",
        "BOMBA TIEMPO"
    ],
    phrase![
        "ACCESS CARD",
        "CARTE D'ACCES",
        "SCHEDA ACCESSO",
        "ZUGANGSKARTE",
        "TARJ. ACCESO"
    ],
    phrase!["ACCESS CARD1", ".", ".", "ZUGANGSKARTE", "TARJ. ACCESO1"],
    phrase![
        "ACCESS CARD2",
        "\u{a0}",
        ".",
        "ZUGANGSKARTE",
        "TARJ. ACCESO2"
    ],
    phrase![
        "AUTO MAPPER",
        "CARTOGRAPHE",
        "AUTO MAPPER",
        "AUTOMATIKKARTE",
        "AUTOMAPEADOR"
    ],
    phrase![
        "ENERGY SHIELD",
        "BOUCLIER",
        "SCUDO ENERGIA",
        "ENERGIESCHILD",
        "CAMPO ENERGIA"
    ],
    phrase!["SHIELD1.", ".", ".", ".", "ESCUDO1"],
    phrase!["SHIELD2.", ".", ".", ".", "ESCUDO2"],
];

/// AR 0x64ACC: the three the data disk calls something else.
const REVOLT_NAMES: [Phrase; 3] = [
    phrase![
        "AIR RAID COM",
        "RAID AERIEN",
        "RAID AEREO",
        "LUFTANGRIFF",
        "PISTOLA"
    ],
    phrase![
        "CLONE SHIELD",
        "DISSIMULATOR",
        "SCHEDA ACCESSO",
        "TARNSCHILD",
        "TARJ. ACCESO"
    ],
    phrase!["ACCESS CARD2", ".", ".", "ZUGANGSKARTE", "TARJ. ACCESO2"],
];

impl World {
    /// The rest of the panel's drawing after the scanner: the pointer's
    /// routine (0x2CB40), then the line of words (0x2C510), which goes by
    /// what the routine found. `over` is what this pass's drawing of the map
    /// has found under the mouse — what the next pass's hand is given. The
    /// pieces are for the screen about to be shown.
    pub fn point(&mut self, ui: &mut Ui, over: &Input) -> Vec<Draw> {
        let mut out = self.pointer(ui, over);
        // AR 0x2E844: a raid's words where a weapon's name goes.
        ui.raid = false;
        if self.edition.revolt() {
            if let Some(line) = self.words.raid_line() {
                (ui.weapon_words, ui.raid) = (line, true);
            }
        }
        out.push(ui.words(self));
        out
    }

    /// 0x2CB40.
    fn pointer(&self, ui: &mut Ui, over: &Input) -> Vec<Draw> {
        ui.over_weapon = false;
        ui.pointer = shape::PANEL;
        if over.mouse.0 < PANEL_WIDTH {
            return Vec::new();
        }
        ui.pointer = shape::MAP;
        // The selected agent: the record at the player's first and the
        // selection, whatever is there. Nothing is read of it unless the
        // mouse is on something.
        let p = self.mine();
        let agent = self
            .index_of(person_ptr(p.first as i32 + p.selected as i32))
            .filter(|&i| self.things[i].ped().is_some());
        // What is in the agent's hand reaches how far (table 0x5A6C2 by the
        // type of whatever record the hand names).
        let reach = |i: usize| {
            let (kind, _) = self.weapon_fields(self.ped(i).in_hand)?;
            self.edition
                .kinds()
                .reach
                .get(kind as usize)
                .map(|&r| r as i16)
        };
        let down = |ptr: u16| self.thing_at(ptr).map(|t| t.flags & flag::DOWN != 0);
        // Someone of another player's eight records who is not down; else a
        // vehicle; else a weapon.
        let other = over.person != 0
            && (over.person / 92) as usize >> 3 != self.ending.local
            && down(over.person) == Some(false);
        if other || over.vehicle != 0 {
            if !other && down(over.vehicle) != Some(false) {
                return Vec::new();
            }
            let Some(i) = agent else {
                ui.pointer = shape::UNKNOWN;
                return Vec::new();
            };
            if self.ped(i).in_hand == 0 {
                ui.pointer = shape::AIM;
                return Vec::new();
            }
            // 0x30EB0 for a person — anyone met on the line will do —,
            // 0x310C0 for a vehicle.
            let seen = reach(i).and_then(|r| match other {
                true => self.see(i, over.person, r).map(|met| met.is_some()),
                false => self.clear_to(i, over.vehicle, r),
            });
            ui.pointer = match seen {
                Some(true) => shape::IN_REACH,
                Some(false) => shape::AIM,
                None => shape::UNKNOWN,
            };
            return Vec::new();
        }
        if over.weapon == 0 {
            return Vec::new();
        }
        ui.pointer = shape::TAKE;
        ui.over_weapon = true;
        // 0x3A070: how many weapons the agent carries. (A chain that leaves
        // the weapon records cannot be counted here: nothing is shown.)
        let carried = agent.and_then(|i| self.carried(i).ok()).map(|c| c.len());
        let Some(kind) = self.thing_at(over.weapon).map(|t| t.state as usize) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // 0x5E398: bit 0 of the blink's count over 5.
        let blink = (ui.blink / 5) & 1 != 0;
        if let (false, Some(n @ 0..=7), 1..=0x13) = (blink, carried, kind) {
            // The weapon's picture as a box chosen shows it, in the first
            // box that is free, and a full bar where the type has one.
            let (x, y, ..) = weapon_box(n);
            out.push(Draw::Card {
                anim: 0xD4 + weapon_picture(kind as u8) + 2,
                x: x as i32,
                y: y as i32,
            });
            if self.edition.kinds().has_bar[kind] {
                out.push(Draw::Rect {
                    x: x as i32 + 4,
                    y: y as i32 + 0x18,
                    w: 0x17,
                    h: 4,
                    colour: 0xC,
                });
            }
        }
        // (A type past the table reads on into other data: the line is
        // left as it was.)
        let names = match (self.edition.revolt(), kind) {
            (true, 2) => Some(&REVOLT_NAMES[0]),
            (true, 0xD) => Some(&REVOLT_NAMES[1]),
            (true, 0xF) => Some(&REVOLT_NAMES[2]),
            _ => NAMES.get(kind),
        };
        if let Some(names) = names {
            ui.weapon_words = centred(names[self.tongue()]);
        }
        out
    }
}
