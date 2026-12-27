//! The debriefing: what a mission came to (MAIN.EXE 0x18FF0, screen 8).
//!
//! As it is come into, the weapons the team brought that nobody has found
//! out about go to research (`Research::hand_in`), and the day's
//! count is made the screens' again. ACCEPT goes on to the world map, MENU
//! to the main menu. The loop has no calendar in it: no time goes by here.

use crate::campaign::Campaign;
use crate::gear::{Gear, MODS, MOD_NAMES};
use crate::input::Input;
use crate::page::{key_down, outline, under, Places};
use crate::pen::{Pen, ACCEPT, LETTERS, MENU, TOLD};
use crate::Screen;
use syn_engine::ending::bit;
use syn_engine::language::Phrase;
use syn_engine::research::state;
use syn_engine::{codes, phrase};

pub(crate) const TITLE: Phrase = phrase![
    "MISSION DEBRIEFING",
    "DEBRIEFING MISSION",
    "RESOCONTO MISSIONE",
    "SCHLUSSBESPRECHUNG",
    "PARTE DE LA MISION"
];
const STATISTICS: Phrase = phrase![
    "MISSION STATISTICS",
    "STATISTIQUES MISSION",
    "DATI STATISTICI MISSIONE",
    "STATISTIK DES AUFTRAGS",
    "ESTADISTICAS MISION"
];
const STATUS: Phrase = phrase![
    "MISSION STATUS:",
    "STATUT DE LA MISSION:",
    "STATO MISSIONE",
    "AUFTRAGSSTATUS:",
    "ESTADO MISION:"
];
const COMPLETED: Phrase = phrase![
    "COMPLETED",
    "TERMINEE",
    "COMPLETATA",
    "ERLEDIGT",
    "TERMINADA"
];
const WITHDREW: Phrase = phrase![
    "WITHDREW FROM MISSION",
    "RETIRE DE LA MISSION",
    "RITIRATO DALLA MISSIONE",
    "MISSION ABGEBROCHEN",
    "MISION ABORTADA"
];
const FAILED: Phrase = phrase!["FAILED", "ECHOUEE", "FALLITA", "GESCHEITERT", "FRACASO"];
/// The lines after the status, in order (0x54888 to 0x54918; the one for
/// the value of damage, 0x548C4, is not shown).
const LINES: [Phrase; 10] = [
    phrase![
        "AGENTS USED:",
        "AGENTS UTILISES",
        "AGENTI IMPIEGATI",
        "AGENTEN BENUTZT",
        "AGENTES USADOS"
    ],
    phrase![
        "NEW AGENTS GAINED:",
        "AGENTS RECUPERES",
        "NUOVI AGENTI ACQUISITI",
        "NEUE AGENTEN ANGEWORBEN",
        "NUEVOS AGENTES GANADOS"
    ],
    phrase![
        "TIME IN MISSION:",
        "DUREE DE LA MISSION",
        "TEMPO DELLA MISSIONE",
        "ZEIT SEIT AUFTRAGSBEGINN",
        "TIEMPO DE LA MISION"
    ],
    phrase![
        "ENEMY AGENTS KILLED:",
        "AGENTS ENNEMIS TUES",
        "AGENTI NEMICI ELIMINATI",
        "GEGN. AGENTEN ZERSTÖRT",
        "AGENTES ENEM. MUERTOS"
    ]
    .revolt_spanish(codes!("AGENTES ENEMIGOS MUERTOS")),
    phrase![
        "CRIMINALS KILLED:",
        "CRIMINELS ELIMINES",
        "CRIMINALI ELIMINATI",
        "VERBRECHER AUSGESCHALTET",
        "CRIMINALES MUERTOS"
    ],
    phrase![
        "CIVILIANS KILLED",
        "CIVILS TUES",
        "CIVILI UCCISI",
        "ZIVILE VERLUSTE",
        "CIVILES MUERTOS"
    ],
    phrase![
        "POLICE KILLED:",
        "POLICIERS TUES:",
        "POLIZIOTTI UCCISI",
        "POLIZEICYBORGS ZERSTÖRT",
        "POLICIAS MUERTOS"
    ],
    phrase![
        "GUARDS KILLED:",
        "GARDES TUES",
        "GUARDIE UCCISE",
        "WACHCYBORGS ZERSTÖRT",
        "GUARDIAS MUERTOS"
    ],
    phrase![
        "PEOPLE PERSUADED:",
        "PERSONNES CONVAINCUES",
        "PERSONE CONVINTE",
        "PERSONEN ÜBERREDET",
        "PERSONAS PERSUADIDAS"
    ],
    phrase![
        "HIT ACCURACY:",
        "PRECISION DE TIR",
        "COLPI PRECISI",
        "TREFFERQUOTE",
        "ACIERTO TIRO"
    ],
];
const HOURS: Phrase = phrase!["HOURS", "HEURES", "ORE", "STUNDEN", "HORAS"];
const DAYS: Phrase = phrase!["DAYS", "JOURS", "GIORNI", "TAGE", "DIAS"];
const NO_BULLETS: Phrase = phrase![
    "NO BULLETS FIRED",
    "PAS DE BALLES UTILISEES",
    "PROIETTILI NON SPARATI",
    "KEINE SCHÜSSE ABGEFEUERT",
    "BALAS NO DISPARADAS"
];
const RESEARCH_ON: Phrase = phrase![
    "RESEARCH ON",
    "RECHERCHE SUR",
    "RICERCA ATTIVATA",
    "FORSCHUNG ERFOLGREICH:",
    "DESARROLLO DE"
];
const SUBMITTED: [Phrase; 2] = [
    phrase![
        "NEW WEAPONRY HAS BEEN SUBMITTED",
        "UNE NOUVELLE ARME A ETE SOUMISE",
        "NUOVI ARMAMENTI SOTTOPOSTI",
        "NEUE WAFFEN WURDEN IN DER",
        "HAY UNA NUEVA ARMA PRESENTADA"
    ],
    phrase![
        "TO THE RESEARCH DEPARTMENT",
        "AU DEPARTEMENT DE LA RECHERCHE",
        "AL DIPARTIMENTO DI RICERCA",
        "FORSCHUNGSABTEILUNG ENTWICKELT",
        "EN EL DEP. DE DESARROLLO"
    ],
];
const REPLAY_WORD: Phrase = phrase!["REPLAY", "REJOUER", "REPLAY", "WDH.", "REPITE"];
/// 0x5B808: the button the cheat (0x60B48) puts there after a mission that
/// was not won, back to the team.
const REPLAY: [u16; 4] = [0x94, 0x15A, 0xF8, 0x174];
/// 0x5B808: that, ACCEPT and MENU, with R, Enter and Escape.
const NONE: u8 = 3;
const PLACES: Places<4> = [
    (REPLAY, 0, 0x13),
    (ACCEPT, 1, 0x1C),
    (MENU, 2, 0x01),
    ([0; 4], NONE, 0),
];

/// The passes of a day of the screens.
const DAY: u32 = 0xFC0;

#[derive(Clone)]
pub struct Debrief {
    signs: Vec<u8>,
    /// New weapons were handed in.
    handed_in: bool,
}

/// 0x1903D to 0x196F8: the weapons the team's living carry that research
/// wants (`Research::hand_in`), one of each kind, handed in; the rest move
/// up. Whether there were any.
fn hand_in_weapons(game: &mut Campaign) -> bool {
    let roster = &mut game.rosters[game.calendar.local as usize];
    let mut any = false;
    for slot in game.slots {
        let agent = &mut roster[slot as usize];
        if agent.place == 0 || agent.health <= 0 {
            continue;
        }
        let w = &mut agent.weapons;
        let mut k = 0;
        while k < 8 {
            let n = (w[k].0 as usize).checked_sub(1);
            if !n.is_some_and(|n| game.calendar.research.hand_in(n)) {
                k += 1;
                continue;
            }
            any = true;
            w[k] = (0, 0);
            for k in 0..7 {
                if w[k].0 == 0 {
                    w[k] = w[k + 1];
                    w[k + 1] = (0, 0);
                }
            }
        }
    }
    any
}

impl Debrief {
    /// 0x18FF0 to 0x19792.
    pub fn new(signs: Vec<u8>, pen: &mut Pen, game: &mut Campaign) -> Debrief {
        let handed_in = hand_in_weapons(game);
        game.day_of_screens();
        pen.title(TITLE);
        Debrief { signs, handed_in }
    }

    /// A pass of the loop at 0x197A0. `Some` is the screen gone to.
    pub fn pass(&self, pen: &mut Pen, game: &mut Campaign, input: &mut Input) -> Option<Screen> {
        let lang = pen.lang;
        pen.page.restore();
        pen.accept();
        pen.menu();
        pen.sign(&self.signs, 0x20, game, (9, 7));
        // (Nothing is drawn of a name that is empty.)
        let company = &game.looks[game.calendar.local as usize].company;
        pen.words(company.letters(), (0x12, 0x52), 0x10, TOLD);
        let mut write = |words: &[u8], x: i32, y: i32, letters: usize| {
            pen.words(words, (x, y), 0x10, letters);
        };
        let (names, values) = (0x12, 0x140);
        write(STATUS[lang], names, 0x78, LETTERS);
        let outcome = game.outcome;
        let status = match outcome {
            o if o & bit::DONE != 0 => COMPLETED[lang],
            o if o & bit::LEFT != 0 => WITHDREW[lang],
            o if o & bit::FAILED != 0 => FAILED[lang],
            _ => b"",
        };
        write(status, values, 0x78, LETTERS);
        let (t, home) = (game.tallies, game.home);
        let passes = game.calendar.passes;
        let hours = (passes % DAY).wrapping_mul(24) / (DAY + 1);
        let accuracy = t
            .hits
            .wrapping_mul(100)
            .checked_div(t.shots)
            .map(|n| format!("{n}%").into_bytes());
        let lines = [
            game.team_count.to_string().into_bytes(),
            home.recruited.to_string().into_bytes(),
            // (Both are cut to a word.)
            [
                format!("{:02}", hours as u16).as_bytes(),
                HOURS[lang],
                ((passes / DAY) as u16).to_string().as_bytes(),
                DAYS[lang],
            ]
            .join(&b' '),
            t.enemies.to_string().into_bytes(),
            t.criminals.to_string().into_bytes(),
            t.civilians.to_string().into_bytes(),
            t.police.to_string().into_bytes(),
            t.guards.to_string().into_bytes(),
            home.persuaded.to_string().into_bytes(),
            accuracy.unwrap_or_else(|| NO_BULLETS[lang].to_vec()),
        ];
        for (n, (name, value)) in LINES.iter().zip(&lines).enumerate() {
            let y = 0x86 + 0xE * n as i32;
            write(name[lang], names, y, LETTERS);
            write(value, values, y, LETTERS);
        }
        let r = &game.calendar.research;
        if r.state == state::ENDED {
            let n = r.item as usize;
            let on = match r.kind {
                1 => MOD_NAMES[MODS[n].name as usize][lang],
                _ => {
                    let gear = Gear::of(r.edition);
                    gear.names[gear.weapons[n].name as usize][lang]
                }
            };
            let words = [RESEARCH_ON[lang], on, COMPLETED[lang]].join(&b' ');
            write(&words, names, 0x120, LETTERS);
        }
        if self.handed_in {
            write(SUBMITTED[0][lang], names, 0x138, LETTERS);
            write(SUBMITTED[1][lang], names, 0x144, LETTERS);
        }
        let heading = (0x12, 0x64);
        pen.underlined(STATISTICS[lang], heading, 0x10, LETTERS, 0xFC);
        let replay = replays(game);
        if replay {
            let [x0, y0, x1, y1] = REPLAY.map(|v| v as i16);
            outline(pen.page, (x0, y0), (x1 - 2, y1 - 2), 0xEA);
            pen.live_button(REPLAY_WORD, REPLAY);
        }
        pen.pointer();
        // A place nothing is done for still takes the click, or the key.
        let mut id = NONE;
        if std::mem::take(&mut input.click) {
            id = under(&PLACES, input.at);
        }
        if id == NONE {
            id = key_down(&PLACES, &mut input.keys);
        }
        let to = match id {
            0 if replay => Screen::Team,
            1 => Screen::Map,
            2 => Screen::MainMenu,
            _ => return None,
        };
        // 0x1A181: the way out. Research told of is over, and the people
        // of the territory are fewer by a hundred for each of the dead.
        if game.calendar.research.state == state::ENDED {
            game.calendar.research.note_end();
        }
        let dead = [t.civilians, t.police, t.guards, t.criminals]
            .map(u32::from)
            .iter()
            .sum::<u32>();
        let here = game.calendar.here as usize;
        if let Some(t) = game.calendar.territories.get_mut(here) {
            t.people = t.people.wrapping_sub(100 * dead);
        }
        Some(to)
    }

    /// `Menu::spots`.
    pub(crate) fn spots(game: &Campaign) -> Vec<[u16; 4]> {
        let mut all = vec![ACCEPT, MENU];
        if replays(game) {
            all.push(REPLAY);
        }
        all
    }
}

/// The button the cheat puts there is there.
fn replays(game: &Campaign) -> bool {
    game.cheat && game.outcome != bit::DONE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_captured_weapon_goes_to_research_and_the_rest_move_up() {
        let mut g = Campaign::start();
        // Agent 1: a pistol, an uzi (5, not begun, -750), a shotgun, a
        // second uzi. Agent 3: a minigun (6, not yet to be begun, -10000).
        let agents = &mut g.rosters[0];
        agents[0].weapons[..4].copy_from_slice(&[(2, 12), (5, 30), (4, 11), (5, 7)]);
        agents[2].weapons[..2].copy_from_slice(&[(6, 100), (2, 12)]);
        assert!(hand_in_weapons(&mut g));
        // The first uzi is gone; the second stays, for uzis have their
        // price now.
        let w = g.rosters[0][0].weapons;
        assert_eq!(w[..4], [(2, 12), (4, 11), (5, 7), (0, 0)]);
        assert_eq!(g.rosters[0][2].weapons[..2], [(2, 12), (0, 0)]);
        let r = &g.calendar.research;
        assert_eq!((r.prices[4], r.prices[5]), (750, 10_000));
        assert_eq!((r.weapons[4], r.weapons[5]), (0, 0));
        assert_eq!(r.weapon_charts[4][..2], [0x258, 0]);
        assert_eq!((r.disguise[4], r.disguise[2]), (0, 2));
        // Nothing more to hand in.
        assert!(!hand_in_weapons(&mut g));
    }

    #[test]
    fn the_dead_and_those_at_home_hand_nothing_in() {
        let mut g = Campaign::start();
        for r in 0..2 {
            g.rosters[0][r].weapons[0] = (5, 30);
        }
        g.rosters[0][0].health = 0;
        g.rosters[0][1].place = 0;
        assert!(!hand_in_weapons(&mut g));
    }
}
