//! The line of words under the agents: what the selected agent is doing and
//! what the mission asks for.
//!
//! The original keeps three lines of 16 characters (0x60554, 0x60564,
//! 0x60574). The hand writes them every pass (0x2D380, from 0x2DCCF: the
//! first by the selected agent's state, the others by 0x2C390 from the
//! objectives and the outcome), and the moment a mission is done writes the
//! last two as well (0x2C2E0, from 0x10510). The panel's drawing shows one of
//! them (0x2C510), by turns of 16 passes.
//!
//! The words are in every language of the original's (`language`).
//!
//! A network game's (`network`) are *American Revolt*'s: the first game's
//! program writes the first line and nothing else there.

use crate::language::{Language, Phrase, Tongue};
use crate::{codes, ending::bit, phrase, World};

/// A line: 16 characters.
pub type Line = [u8; 16];

/// 0x53828: sixteen spaces.
const BLANK: Phrase = Phrase::same(&[b' '; 16]);

const GOING: Phrase = phrase!["GOING", "EN ROUTE", "VAI", "UNTERWEGS", "EN RUTA"];
const FOLLOW: Phrase = phrase!["FOLLOW", "SUIVRE", "SEGUI", "FOLGEN", "SEGUIR"];
const PICKUP_WEAPON: Phrase = phrase![
    "PICKUP WEAPON",
    "PRENDRE ARME",
    "RACCOGLI ARMA",
    "WAFFE NEHMEN",
    "COGER ARMA"
];
const DROP_WEAPON: Phrase = phrase![
    "DROP WEAPON",
    "POSER ARME",
    "LASCIA ARMA",
    "WAFFE WEGLEGEN",
    "SOLTAR ARMA"
];
const HIT_BY_BULLET: Phrase = phrase![
    "HIT BY BULLET",
    "BLESSE",
    "CRIVELLATO",
    "ANGESCHOSSEN",
    "HERIDO DE BALA"
];
const HIT_BY_CAR: Phrase = phrase![
    "HIT BY CAR",
    "ACCIDENTE",
    "INVESTITO",
    "ANGEFAHREN",
    "ATROPELLADO"
];
const ON_FIRE: Phrase = phrase!["ON FIRE", "EN FEU", "INCENDIATO", "BRENNT", "INCENDIADO"];
const ENERGY_DRAIN: Phrase = phrase![
    "ENERGY DRAIN",
    "PERTE ENERGIE",
    "CALO ENERGIA",
    "ENERGIEVERLUST",
    "PERDIDA ENERGIA"
]
.revolt_spanish(codes!("PIERDE ENERGIA"));
const DEAD: Phrase = phrase!["DEAD", "MORT", "MORTO", "TOT", "MUERTO"];
const OBSERVING: Phrase = phrase![
    "OBSERVING",
    "EN OBSERVATION",
    "ESAMINA",
    "BEOBACHTET",
    "OBSERVANDO"
];
const AWOL: Phrase = phrase![
    "AWOL",
    "ABSENCE ILLEG.",
    "ASSENTE",
    "UNERLAUBT FORT",
    "FUGADO"
];
const RUNNING_AWAY: Phrase = phrase![
    "RUNNING AWAY",
    "EN FUITE",
    "SCAPPO",
    "LÄUFT WEG",
    "EN CAMINO"
];
const DROWNING: Phrase = phrase!["DROWNING", "NOYADE", "ANNEGO", "ERTRINKT", "AHOGANDOSE"]
    .revolt_spanish(codes!("SE AHOGA"));
const DANGER_CAR: Phrase = phrase![
    "DANGER CAR",
    "DANGER!VOITURE",
    "PERICOLO AUTO",
    "VORSICHT AUTO",
    "COCHE PELIGROSO"
];
const USING_WEAPON: Phrase = phrase![
    "USING WEAPON",
    "UTILISE ARME",
    "ARMA IN USO",
    "BENUTZT WAFFE",
    "ARMA EN USO"
];
const CHIP_REMOVED: Phrase = phrase![
    "CHIP REMOVED",
    "PUCE RETIREE",
    "CHIP RIMOSSO",
    "CHIP ENTFERNT",
    "CHIP EXTRAIDO"
];
const TAKE_WEAPON: Phrase = phrase![
    "TAKE WEAPON",
    "PRENDRE ARME",
    "PRENDI ARMA",
    "WAFFE NEHMEN",
    "COGER ARMA"
];
const DESTROY_CAR: Phrase = phrase![
    "DESTROY CAR",
    "DETRUIRE VOITURE",
    "DISTRUGGI AUTO",
    "AUTO VERNICHTEN",
    "DESTRUIR COCHE"
];
const USE_VEHICLE: Phrase = phrase![
    "USE VEHICLE",
    "UTILISER VEHICULE",
    "USA IL VEICOLO",
    "FAHRZEUG BENUTZEN",
    "USAR COCHE"
];
const EVACUATE: Phrase = phrase!["EVACUATE", "EVACUER", "SGOMBERA", "EVAKUIEREN", "EVACUAR"];
const PERSUADE: Phrase = phrase![
    "PERSUADE",
    "PERSUADER",
    "CONVINCI",
    "ÜBERREDEN",
    "PERSUADIR"
];
const PROTECT: Phrase = phrase!["PROTECT", "PROTEGER", "PROTEGGI", "SCHÜTZEN", "PROTEGER"];
const ASSASSINATE: Phrase = phrase![
    "ASSASSINATE",
    "ASSASSINER",
    "UCCIDI",
    "AUSSCHALTEN",
    "ASESINAR"
];
const ELIMINATE_AGENTS: Phrase = phrase![
    "ELIMINATE AGENTS",
    "ELIMINER AGENTS",
    "ELIMINA AGENTI",
    "AGENT BESEITIGEN",
    "ELIMINAR AGENTES"
];
const MISSION_COMPLETE: Phrase = phrase![
    "MISSION COMPLETE",
    "MISSION TERMINEE",
    "MISS. COMPIUTA",
    "AUFTRAG ERLEDIGT",
    "MISION COMPLETA"
];
/// AR 0x64394 and AR 0x643A0, a network game's.
const AGENT_KILLED: Phrase = phrase![
    "AGENT KILLED",
    "AGENT TUE",
    "AGENTE UCCISO",
    "CYBORG ZERSTÖRT",
    "AGENTE MUERTO"
];
const GAME_ACTIVE: Phrase = phrase![
    "GAME ACTIVE",
    "JEU ACTIVE",
    "GIOCO ATTIVO",
    "SPIEL AKTIV",
    "JUEGO ACTIVO"
];
const PRESS_SPACE: Phrase = phrase![
    "PRESS SPACE",
    "APPUI B.ESPACE",
    "PREMI SPAZIO",
    "DRÜCKE LEERTASTE",
    "PULSE ESPACIO"
];
const MISSION_FAILED: Phrase = phrase![
    "MISSION FAILED",
    "MISSION ECHOUEE",
    "MISSIONE FALLITA",
    "DU HAST VERSAGT",
    "MISION FRACASADA"
];

/// What is said of an agent in a state (jump table 0x2D2C0); `after` is the
/// agent's +0x58, which tells the states 4 and 5 apart by what they lead to.
/// None: the state has no words, and the line is left as it was.
fn of_state(state: u8, after: u8) -> Option<Phrase> {
    Some(match state {
        0 => BLANK,
        2 | 3 => GOING,
        4 | 5 => match after {
            6 => USE_VEHICLE,
            9 => PICKUP_WEAPON,
            _ => FOLLOW,
        },
        9 => PICKUP_WEAPON,
        0x0A => DROP_WEAPON,
        0x12 => HIT_BY_BULLET,
        0x13 => HIT_BY_CAR,
        0x17 => ON_FIRE,
        0x18 => ENERGY_DRAIN,
        0x1A | 0x1B => DEAD,
        0x1C => OBSERVING,
        0x1E => AWOL,
        0x1F => RUNNING_AWAY,
        0x21 => DROWNING,
        0x26 => DANGER_CAR,
        0x2B => USING_WEAPON,
        0x2C => CHIP_REMOVED,
        _ => return None,
    })
}

/// What is said of an objective of a kind (jump table 0x2C340); None for a
/// kind that is passed over.
fn of_aim(kind: u16) -> Option<Phrase> {
    Some(match kind {
        1 => PERSUADE,
        2 | 0x0A => ASSASSINATE,
        3 => PROTECT,
        5 => TAKE_WEAPON,
        0x0B => ELIMINATE_AGENTS,
        0x0E => DESTROY_CAR,
        0x0F => USE_VEHICLE,
        0x10 => EVACUATE,
        _ => return None,
    })
}

/// 0x2C280: the words put in the middle of a line, spaces around; of words
/// longer than the line the first 16 characters.
pub(crate) fn centred(text: &[u8]) -> Line {
    let before = 16usize.saturating_sub(text.len()) / 2;
    std::array::from_fn(|k| {
        let letter = k.checked_sub(before).and_then(|k| text.get(k));
        letter.copied().unwrap_or(b' ')
    })
}

/// What is said of an air raid (*American Revolt*), in place of all else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Raid {
    #[default]
    None,
    /// How long till it comes.
    Coming,
    /// There was not the money.
    Unpaid,
}

const AIR_RAID_T: Phrase = phrase![
    "AIR RAID T-",
    "RAID AERIEN T-",
    "RAID AEREO T-",
    "LUFTANGRIFF Z-",
    "RAID AEREO T-"
];
const NEED_MONEY: Phrase = phrase![
    "NEED 50,000",
    "COUT 50,000",
    "COSTA 50,000",
    "KOSTET 50,000",
    "CUESTA 50,000"
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Words {
    /// 0x5A50D.
    pub language: Language,
    /// 0x60554: what the selected agent is doing.
    pub agent: Line,
    /// 0x60564: what the mission asks for, or how it ended.
    pub aim: Line,
    /// 0x60574: blank, or what to press when the mission is done.
    pub last: Line,
    /// 0x5532E: the number of the objective last named.
    pub named: u16,
    /// 0x5532C: set to 0x10 when a mission starts, when another objective
    /// is named and when the mission is decided. (Nothing found reads it.)
    pub fresh: u16,
    /// AR 0x652F8, AR 0x652FA: passes a raid is still spoken of, and what is
    /// said.
    pub raid: (u16, Raid),
}

impl Default for Words {
    /// As a mission starts (0x2383C); the lines themselves are whatever was
    /// last written — nothing, in a game just started.
    fn default() -> Self {
        Words {
            language: Language::English,
            agent: [0; 16],
            aim: [0; 16],
            last: [0; 16],
            named: 0,
            fresh: 0x10,
            raid: (0, Raid::None),
        }
    }
}

impl Words {
    /// AR 0x2E844, before the line of words is drawn: the line about a raid,
    /// if one is spoken of, and a pass off its time.
    pub fn raid_line(&mut self) -> Option<Line> {
        let (left, what) = self.raid;
        if left == 0 {
            self.raid.1 = Raid::None;
            return None;
        }
        self.raid.0 -= 1;
        // (Only the data disk has raids.)
        let tongue = Tongue {
            language: self.language,
            revolt: true,
        };
        match what {
            Raid::Coming => {
                let left = (left as i16 / 17).to_string();
                Some(centred(&[AIR_RAID_T[tongue], left.as_bytes()].concat()))
            }
            Raid::Unpaid => Some(centred(NEED_MONEY[tongue])),
            Raid::None => None,
        }
    }
}

impl World {
    /// Whose words are said in this world.
    pub(crate) fn tongue(&self) -> Tongue {
        Tongue {
            language: self.words.language,
            revolt: self.edition.revolt(),
        }
    }

    fn in_language(&self, said: Phrase) -> Line {
        centred(said[self.tongue()])
    }

    /// 0x2C2E0: the mission is done.
    pub(crate) fn word_done(&mut self) {
        if self.network.is_some() {
            // AR 0x2D83B.
            self.words.aim = self.in_language(AGENT_KILLED);
            self.words.last = self.in_language(GAME_ACTIVE);
            return;
        }
        self.words.aim = self.in_language(MISSION_COMPLETE);
        self.words.last = self.in_language(PRESS_SPACE);
    }

    /// 0x2D380: the hand's words for a pass, of the selected agent — people
    /// record `i`, whatever has become of it.
    pub(crate) fn word_agent(&mut self, i: usize) {
        let Some(after) = self.things[i].ped().map(|p| p.after) else {
            return;
        };
        let Some(said) = of_state(self.things[i].state, after) else {
            return;
        };
        // 0x2C390.
        self.words.agent = self.in_language(said);
        let outcome = self.ending.flags;
        if outcome & (bit::DONE | bit::FAILED) != 0 {
            if outcome & bit::DONE != 0 {
                self.word_done();
            }
            if outcome & bit::FAILED != 0 {
                self.words.aim = self.in_language(MISSION_FAILED);
            }
            return;
        }
        if self.network.is_some() {
            // AR 0x2DA77.
            self.words.aim = self.in_language(GAME_ACTIVE);
            self.words.last = self.in_language(BLANK);
            return;
        }
        // The first objective still open that has a name.
        let open = self
            .objectives()
            .iter()
            .take(8)
            .enumerate()
            .find_map(|(n, o)| {
                let kind = u16::from_le_bytes([o[4], o[5]]);
                (o[..4] == [0; 4])
                    .then(|| of_aim(kind))
                    .flatten()
                    .map(|s| (n, s))
            });
        if let Some((n, said)) = open {
            self.words.aim = self.in_language(said);
            if self.words.named != n as u16 {
                (self.words.named, self.words.fresh) = (n as u16, 0x10);
            }
        }
        self.words.last = self.in_language(BLANK);
    }
}
