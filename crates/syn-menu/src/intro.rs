//! The film before the title: INTRO.EXE, a program of its own that MAIN.EXE
//! runs as it starts (0x274A0: "intro >nul:" and MAIN.EXE's own arguments).
//! Addresses here are INTRO.EXE's.
//!
//! Its player (0x11DE8) is the one MAIN.EXE has (`film`) but for a page of
//! its own that the next block is not read into, and its script (0x20ABC,
//! read by 0x105DC) knows more commands: captions along the bottom of the
//! picture (`T`, 0x10794), a bank of samples (`E`, 0x10574), a sample
//! stopped (`S` 0), the tune stopped (`X`). A key or the left button ends
//! it. When it is over, however, the sound drivers are shut (0x11DCC,
//! 0x111F0), and with them whatever still plays.

use crate::film::{due, Film, Line, Played};
use crate::page::{Page, Sprites, To, WIDTH};
use crate::{Clock, Error, Language, Tongue};
use std::path::Path;
use syn_engine::language::Phrase;
use syn_engine::phrase;
use syn_formats::load;

/// The script at 0x20ABC. Left out are its lines `L`, which read the next so
/// many bytes of the file (0x10A9C): here the file is read whole.
const SCRIPT: &[(u16, u8, u8)] = &[
    (1, b'E', 0),
    (1, b'A', 1),
    (1, b'S', 18),
    (15, b'T', 1),
    (19, b'A', 6),
    (19, b'M', 0),
    (34, b'S', 1),
    (39, b'T', 0),
    (44, b'T', 2),
    (60, b'S', 2),
    (62, b'T', 0),
    (67, b'T', 3),
    (85, b'T', 0),
    (90, b'T', 4),
    (91, b'A', 6),
    (117, b'T', 0),
    (119, b'A', 6),
    (121, b'T', 5),
    (135, b'T', 0),
    (138, b'T', 6),
    (153, b'T', 7),
    (165, b'T', 8),
    (169, b'S', 11),
    (178, b'T', 0),
    (180, b'T', 9),
    (190, b'S', 10),
    (200, b'T', 0),
    (217, b'A', 6),
    (218, b'S', 3),
    (231, b'T', 10),
    (267, b'A', 12),
    (268, b'S', 12),
    (271, b'T', 0),
    (291, b'T', 11),
    (305, b'A', 6),
    (317, b'A', 12),
    (318, b'S', 13),
    (333, b'T', 0),
    (333, b'S', 13),
    (343, b'S', 13),
    (354, b'S', 13),
    (359, b'T', 12),
    (367, b'A', 7),
    (406, b'T', 0),
    (415, b'A', 6),
    (427, b'S', 5),
    (439, b'A', 120),
    (440, b'A', 12),
    (442, b'T', 13),
    (449, b'S', 17),
    (454, b'S', 17),
    (459, b'S', 15),
    (467, b'T', 0),
    (470, b'S', 16),
    (473, b'T', 14),
    (473, b'A', 10),
    (489, b'S', 7),
    (502, b'T', 0),
    (504, b'A', 8),
    (520, b'S', 8),
    (528, b'A', 12),
    (532, b'S', 9),
    (541, b'A', 8),
    (542, b'S', 8),
    (548, b'T', 15),
    (548, b'S', 7),
    (562, b'T', 0),
    (565, b'A', 12),
    (568, b'S', 6),
    (569, b'T', 16),
    (577, b'S', 7),
    (580, b'S', 4),
    (583, b'S', 7),
    (589, b'S', 4),
    (592, b'S', 7),
    (602, b'S', 4),
    (606, b'S', 7),
    (610, b'T', 0),
    (617, b'S', 4),
    (620, b'S', 7),
    (628, b'A', 40),
    (629, b'S', 14),
    (635, b'A', 1),
    (636, b'S', 0),
    (637, b'E', 1),
    (638, b'A', 6),
    (639, b'T', 17),
    (641, b'S', 11),
    (646, b'S', 7),
    (654, b'S', 5),
    (662, b'S', 6),
    (673, b'T', 0),
    (674, b'S', 4),
    (679, b'S', 8),
    (691, b'S', 9),
    (704, b'S', 10),
    (709, b'S', 12),
    (719, b'S', 10),
    (725, b'S', 10),
    (727, b'S', 12),
    (733, b'S', 10),
    (738, b'S', 10),
    (741, b'S', 12),
    (744, b'S', 10),
    (749, b'S', 10),
    (755, b'S', 12),
    (761, b'S', 13),
    (787, b'A', 6),
    (788, b'S', 1),
    (807, b'S', 2),
    (848, b'T', 18),
    (870, b'A', 12),
    (871, b'S', 3),
    (892, b'T', 0),
    (903, b'A', 10),
    (903, b'S', 14),
    (904, b'T', 19),
    (917, b'S', 7),
    (920, b'A', 11),
    (929, b'X', 0),
    (931, b'S', 15),
    (935, b'S', 16),
    (938, b'S', 16),
    (941, b'S', 16),
    (944, b'S', 16),
    (947, b'S', 16),
    (950, b'S', 16),
    (953, b'S', 16),
    (956, b'S', 16),
    (959, b'S', 16),
    (960, b'T', 0),
    (963, b'S', 17),
    (997, b'A', 120),
    (998, b'A', 120),
];

/// The captions (0x20ED8; of the German and the Spanish program 0x20A3C and
/// 0x20A48). The first is not used: `T` 0 takes the caption away.
const CAPTIONS: [Phrase; 20] = [
    phrase!["DUMMY", "DUMMY", "DUMMY", "DUMMY", "DUMMY"],
    phrase![
        "CITY NAME : NEW HESSEN EUROPE",
        "VILLE: NEW-HESSEN EUROPE",
        "NOME CITTA': NEW-HESSEN EUROPA",
        "STADT: NEU-HESSEN, EUROPA",
        "LUGAR: NEW-HESSEN, EUROPA"
    ],
    phrase![
        "DATELINE :1/85 NC (NEW CALENDER)",
        "DATE: 1/85 NC (NOUVELLE ANNEE)",
        "DATA: 1/85 NC (NOUVO CALENDARIO)",
        "DATUM. 1/85 NC (NC - NEUES CALENDARIUM)",
        "FECHA: 1/85 NC (NC - NUEVO CALENDARIO)"
    ],
    phrase![
        "TIME : 18:20 HRS",
        "HEURE: 18:20",
        "ORARIO: 18:20",
        "ZEIT: 18.20 UHR",
        "HORA: 18.20 UHR"
    ],
    phrase![
        "NEW SUBJECTS REQUIRED FOR RECRUITMENT",
        "NOUVEAUX SUJETS NECESSAIRES POUR RECRUTEMENT",
        "RICHIESTI NUOVI SOGGETTI PER RECLUTAMENTO",
        "BENÖTIGEN NEUE ZIELOBJEKTE ZWECKS ANWERBUNG",
        "NUEVOS SUJETOS REQUERIDOS PARA RECLUTAMIENTO"
    ],
    phrase![
        "POSSIBLE SUBJECT LOCATED",
        "SUJET POTENTIEL LOCALISE",
        "SOGGETTO IDONEO INDIVIDUATO",
        "MÖGLICHES OBJEKT LOKALISIERT",
        "POSIBLE SUJETO LOCALIZADO"
    ],
    phrase![
        "SUBJECT STATISTICS : MALE",
        "STATISTIQUES DU SUJET: MALE",
        "DATI STATISTICI SOGGETTO: MASCHIO",
        "OBJEKTDATEN: MÄNNLICH",
        "CARACTERISTICAS SUJETO: VARON"
    ],
    phrase![
        "SUBJECT STATISTICS : HEIGHT :1.85M",
        "STATISTIQUES DU SUJET: TAILLE: 1.85M",
        "DATI STATISTICI SOGGETTO: ALTEZZA: 1.85M",
        "OBJEKTDATEN: GRÖSSE 1,85M",
        "CARACTERISTICAS SUJETO: ALTURA 1,85M"
    ],
    phrase![
        "SUBJECT STATISTICS : WEIGHT :70KGS",
        "STATISTIQUES DU SUJET: POIDS: 70 KG",
        "DATI STATISTICI SOGGETTO: PESO: 70 KG",
        "OBJEKTDATEN: GEWICHT 70 KG",
        "CARACTERISTICAS SUJETO: PESO 70 KG"
    ],
    phrase![
        "SUBJECT ACCEPTED",
        "SUJET ACCEPTE",
        "SOGGETTO ACCETTATO",
        "OBJEKT AKZEPTIERT",
        "SUJETO ACEPTADO"
    ],
    phrase![
        "ACQUIRE SUBJECT",
        "ACQUISTITION DU SUJET",
        "SOGGETTO ACQUISITO",
        "OBJEKT ANWERBEN",
        "CAPTURAR SUJETO"
    ],
    phrase![
        "RETURN TO HEADQUARTERS",
        "RETOUR AU QUARTIER GENERAL",
        "RITORNO AL QUARTIER GENERALE",
        "RÜCKKEHR ZUM HAUPTQUARTIER",
        "RETORNAR AL CUARTEL GENERAL"
    ],
    phrase![
        "PREPARE SUBJECT FOR BIOGENETIC ENGINEERING",
        "PREPARATION DU SUJET POUR LES MODIFICATIONS BIOGENETIQUES",
        "PREPARARE SOGGETTO PER PROGETTO BIOGENETICO",
        "OBJEKT ZUR BIOGENETISCHEN UMWANDLUNG VORBEREITEN",
        "PREPARAR AL SUJETO PARA PROCESO BIOGENETICO"
    ],
    phrase![
        "LEONARDO DEVICE ACTIVATED",
        "LEONARDO ACTIVE",
        "DISPOSITIVO LEONARDO ATTIVATO",
        "LEONARDO-GERÄT AKTIVIERT",
        "DISPOSITIVO LEONARDO ACTIVADO"
    ],
    phrase![
        "GENERATING REPLACEMENT LIMB",
        "PREPARATION DU MEMBRE DE REMPLACEMENT",
        "GENERAZIONE ARTO SOSTITUTIVO",
        "ERSATZ-KÖRPERTEIL WIRD ERZEUGT",
        "REALIZANDO CAMBIO DE MIEMBRO"
    ],
    phrase![
        "OPERATION COMPLETED",
        "OPERATION TERMINEE",
        "OPERAZIONE COMPLETATA",
        "OPERATION ABGESCHLOSSEN",
        "OPERACION TERMINADA"
    ],
    phrase![
        "APPLY POLYMORPHIC RUBBER COATING",
        "APPLICATION D'UNE COUCHE DE CAOUTCHOUC POLYMORPHIQUE",
        "APPLICATO RIVESTIMENTO IN GOMMA POLIMORFA",
        "POLYMORPHEN GUMMI-ÜBERZUG AUFTRAGEN",
        "APLICANDO CAPA POLISINTETICA"
    ],
    phrase![
        "SYSTEM CHECK",
        "TESTS DU SYSTEME",
        "SISTEMA CONTROLLATO",
        "SYSTEMTEST",
        "CHEQUEO SISTEMA"
    ],
    phrase![
        "PREPARE FOR MISSION",
        "PREPAREZ-VOUS POUR LA MISSION",
        "PREPARARSI PER LA MISSIONE",
        "BEREITMACHEN ZUM EINSATZ",
        "PREPARADO PARA MISION"
    ],
    phrase![
        "BEGIN MISSION",
        "DEBUT DE LA MISSION",
        "INIZIO MISSIONE",
        "EINSATZ BEGINNT",
        "EMPEZAR MISION"
    ],
];

/// Where a caption's letters stand and what is cleared of the last one, in
/// the 640 x 400 the code reckons in (0x17C, 0x168).
const FOOT: i32 = 0x17C;
const HEAD: i32 = 0x168;
/// Hundredths of a second a frame till the script says otherwise (0x10399).
const PACE: u32 = 5;

/// What is to be heard on a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// ISNDS-n in the place of the bank before (0x10574).
    Bank(u8),
    Sample(u8),
    Silence,
    Tune(i8),
    NoTune,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub cues: Vec<Cue>,
    /// A frame was put on the screen.
    pub show: bool,
    pub over: bool,
}

pub struct Intro {
    pub page: Page,
    film: Film,
    script: Vec<Line>,
    letters: Sprites,
    tongue: Tongue,
    pace: u32,
    /// When the last frame was shown (0x21124).
    last: Option<u16>,
    /// 0x2174C: a key or the left button has gone down.
    input: bool,
}

impl Intro {
    /// Its files in a DATA directory: INTRO.DAT and MFNT-0.
    pub fn load(dir: &Path, language: Language) -> Result<Intro, Error> {
        let letters = Sprites::load(dir, "MFNT-0", &[0])?;
        Ok(Intro {
            page: Page::blank(),
            film: Film::new(load(dir, "INTRO.DAT")?, true, true),
            script: SCRIPT
                .iter()
                .map(|&(frame, command, value)| Line {
                    frame,
                    command,
                    value,
                })
                .collect(),
            letters,
            tongue: Tongue {
                language,
                // (Both games have the same film.)
                revolt: false,
            },
            pace: PACE,
            last: None,
            input: false,
        })
    }

    /// A key, or the left button, went down.
    pub fn stop(&mut self) {
        self.input = true;
    }

    /// The loop at 0x11E60, as far as it gets: the wait after the last frame
    /// (0x122BA), whether to stop, the next frame.
    pub fn step(&mut self, clock: Clock) -> Result<Step, Error> {
        let now = clock.hundredths;
        let mut step = Step::default();
        match &mut self.last {
            // Before the first frame the time is only noted.
            None => self.last = Some(now),
            Some(last) => {
                if !due(last, now, self.pace) {
                    return Ok(step);
                }
                self.film.input(false, self.input);
            }
        }
        let (letters, tongue) = (&self.letters, self.tongue);
        let cues = &mut step.cues;
        let played = self.film.frame(
            &mut self.page,
            &self.script,
            &mut self.pace,
            |l, page| match (l.command, l.value) {
                (b'E', n) => cues.push(Cue::Bank(n)),
                (b'S', 0) => cues.push(Cue::Silence),
                (b'S', n) => cues.push(Cue::Sample(n)),
                (b'M', n) => cues.push(Cue::Tune(n as i8)),
                (b'X', _) => cues.push(Cue::NoTune),
                (b'T', n) => caption(page, letters, n, tongue),
                _ => {}
            },
        )?;
        match played {
            Played::Through => step.over = true,
            Played::Frame { .. } => step.show = true,
        }
        Ok(step)
    }
}

/// 0x10794: the last caption taken away (0x1089C) and, for any but 0, the
/// next one's letters put down from the left, standing on one line; `-` and
/// `'` are held higher. The frame's picture is then drawn over it.
fn caption(page: &mut Page, letters: &Sprites, n: u8, tongue: Tongue) {
    let (from, to) = (HEAD as usize / 2 * WIDTH, FOOT as usize / 2 * WIDTH);
    page.shown.fill(from..to, 0);
    let Some(words) = CAPTIONS.get(n as usize).filter(|_| n != 0) else {
        return;
    };
    let mut x = 0;
    for &c in words[tongue] {
        let n = c as usize - 0x20;
        let (width, height) = letters.size(n);
        let up = match c {
            b' ' => {
                x += 8;
                0
            }
            b'-' => 4,
            b'\'' => 8,
            _ => 0,
        };
        if c != b' ' {
            page.sprite(To::Shown, letters, n, x, FOOT - height - up);
        }
        x += width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(hundredths: u16) -> Clock {
        Clock {
            hundredths,
            ..Clock::default()
        }
    }

    #[test]
    fn the_script_is_in_order_and_asks_for_what_there_is() {
        assert_eq!((SCRIPT.len(), SCRIPT[0]), (134, (1, b'E', 0)));
        assert!(SCRIPT.windows(2).all(|w| w[0].0 <= w[1].0));
        assert!(SCRIPT.iter().all(|&(_, c, n)| match c {
            b'T' => (n as usize) < CAPTIONS.len(),
            b'E' => n < 2,
            _ => b"ASMX".contains(&c),
        }));
    }

    #[test]
    fn a_caption_stands_on_its_line_and_is_taken_away() {
        let Some(dir) = syn_formats::data_dir_for_tests() else {
            return;
        };
        let mut intro = Intro::load(&dir, Language::English).unwrap();
        intro.page.shown.fill(0..64_000, 1);
        caption(&mut intro.page, &intro.letters, 5, Tongue::default());
        let row = |p: &Page, y: usize| p.shown[y * WIDTH..][..WIDTH].to_vec();
        // Rows 180 to 189 are the caption's: nothing above, nothing below.
        assert!(row(&intro.page, 179).iter().all(|&c| c == 1));
        assert!(row(&intro.page, 190).iter().all(|&c| c == 1));
        let marks = |p: &Page| (180..190).any(|y| row(p, y).iter().any(|&c| c != 0));
        assert!(marks(&intro.page));
        caption(&mut intro.page, &intro.letters, 0, Tongue::default());
        assert!(!marks(&intro.page));
    }

    #[test]
    fn it_keeps_its_pace_and_a_key_ends_it_after_its_frame() {
        let Some(dir) = syn_formats::data_dir_for_tests() else {
            return;
        };
        let mut intro = Intro::load(&dir, Language::English).unwrap();
        let first = intro.step(clock(100)).unwrap();
        // The script's second line makes the pace 1.
        assert_eq!(first.cues, [Cue::Bank(0), Cue::Sample(18)]);
        assert!(first.show && intro.pace == 1);
        assert_eq!(intro.step(clock(100)).unwrap(), Step::default());
        assert!(intro.step(clock(105)).unwrap().show);
        intro.stop();
        assert_eq!(intro.step(clock(105)).unwrap(), Step::default());
        let end = intro.step(clock(111)).unwrap();
        assert!(end.over && !end.show);
    }
}
