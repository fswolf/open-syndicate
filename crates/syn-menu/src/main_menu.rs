//! Screen 0, the main menu (MAIN.EXE 0x378C3).
//!
//! Its ground is MOPTION.DAT. Five lines, 34 apart from y = 140, each lit
//! while the mouse is on it; a click on a line or its function key leaves
//! for that line's screen, by MOPTOUT.DAT with sample 2 (`menu`).

use crate::pen::{Pen, MAIN, MAIN_LIT};
use crate::Screen;
use syn_engine::language::Phrase;
use syn_engine::phrase;

/// 0x5454C: the title.
pub(crate) const TITLE: Phrase = phrase![
    "MAIN MENU",
    "MENU PRINCIPAL",
    "MENU PRINCIPALE",
    "HAUPTMENÜ",
    "MENU PRINCIPAL"
];

/// 0x54C00: the six lines there are words for. The fourth, the
/// multiplayer game, is passed over by the drawing, the mouse and the keys.
const LINES: [Phrase; 6] = [
    phrase![
        "CONFIGURE COMPANY",
        "CONFIGURER SOCIETE",
        "CONFIGURA COMPAGNIA",
        "FIRMEN-EINSTELLUNGEN",
        "CONFIGURAR EQUIPO"
    ],
    phrase![
        "BEGIN MISSION",
        "COMMENCER MISSION",
        "INIZIO MISSIONE",
        "MISSION BEGINNEN",
        "EMPEZAR MISION"
    ],
    phrase![
        "LOAD AND SAVE GAME",
        "CHARG./SAUVER PARTIE",
        "CARICA E SALVA GIOCO",
        "SPIEL LADEN/SICHERN",
        "CARGAR/SALVAR JUEGO"
    ],
    phrase![
        "MULTIPLAYER GAME",
        "JEU MULTI-JOUEURS",
        "GIOCO MULTIPLAYER",
        "MEHRSPIELER-MODUS",
        "MODO MULTIJUGADOR"
    ],
    phrase![
        "RESTART GAME",
        "NOUVELLE PARTIE",
        "RICOMINCIA PARTITA",
        "SPIEL NEU STARTEN",
        "RECOMENZAR JUEGO"
    ],
    phrase![
        "QUIT TO DOS",
        "RETOUR AU DOS",
        "ESCI AL DOS",
        "BEENDEN ZUM DOS",
        "SALIR AL DOS"
    ],
];

/// What there is of the menu: *American Revolt*'s six lines, and whether its
/// fourth leads anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lines {
    pub revolt: bool,
    pub others: bool,
}

/// The line the mouse is on, as the drawing reckons it: the row of 34 it
/// is in, counted from 90 — for a mouse between 124 and 328 down, both
/// not counted. Rows 1 to 3 are the first three lines; row 4 is the
/// fifth and row 5 the sixth (the fourth line has no row); row 6 is none.
///
/// *American Revolt* (AR 0x38E60) has all six, a row each; the fourth is lit
/// and gone to only where there is a network.
fn lit(mouse_y: u16, Lines { revolt, others }: Lines) -> Option<usize> {
    if mouse_y <= 0x7C || mouse_y >= 0x148 {
        return None;
    }
    let row = (mouse_y as usize - 0x5A) / 0x22;
    let line = if row > 3 && !revolt { row + 1 } else { row } - 1;
    Some(line).filter(|&l| l < 6 && (l != 3 || others))
}

/// A pass's drawing, in the original's order: the kept page copied to
/// the shown one (0x378A7), the title written on the kept page, the lines
/// on the shown one. The title is written every pass, and on the page the
/// copy was just taken from — so the first pass after the screen is
/// entered shows the menu without its title.
pub fn draw(pen: &mut Pen, there: Lines) {
    let revolt = there.revolt;
    pen.page.restore();
    pen.title(TITLE);
    let (lit, lang) = (lit(pen.mouse.1, there), pen.lang);
    for (row, (n, line)) in (0..).zip(LINES.iter().enumerate().filter(|l| revolt || l.0 != 3)) {
        let letters = if lit == Some(n) { MAIN_LIT } else { MAIN };
        pen.words(line[lang], (0xD0, 0x8C + 0x22 * row), 0x10, letters);
    }
}

/// Where a row of the menu leads: 1 to 3 to those screens, 4 to a new
/// game, 5 out of the program. (*American Revolt*'s two last are 5 and 6.)
fn leads(row: usize, Lines { revolt, others }: Lines) -> Option<Screen> {
    let row = match (row, revolt) {
        (4, true) => return others.then_some(Screen::Multiplayer),
        (5.., true) => row - 1,
        _ => row,
    };
    Some(match row {
        1 => Screen::Configure,
        2 => Screen::Map,
        3 => Screen::LoadSave,
        4 => Screen::Restart,
        5 => Screen::Quit,
        _ => return None,
    })
}

/// A click at a height of the screen (0x379A0): between 124 and 294, both
/// not counted, its row of 34 from 90.
pub fn click(y: u16, there: Lines) -> Option<Screen> {
    if y <= 0x7C || y >= if there.revolt { 0x148 } else { 0x126 } {
        return None;
    }
    leads((y as usize - 0x5A) / 0x22, there)
}

/// Where its lines are, those that lead anywhere (`Menu::spots`).
pub(crate) fn spots(there: Lines) -> Vec<[u16; 4]> {
    let rows = (1..=6u16).map(|row| 0x5A + 0x22 * row);
    rows.filter(|&y| click(y + 0x11, there).is_some())
        .map(|y| [0xD0, y, 0x1B0, y + 0x22])
        .collect()
}

/// A function key, by its scan code (0x37A42): F1 to F5 are the rows.
pub fn key(scan: u8, there: Lines) -> Option<Screen> {
    (0x3B..if there.revolt { 0x41 } else { 0x40 })
        .contains(&scan)
        .then(|| leads(scan as usize - 0x3A, there))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Lines = Lines {
        revolt: false,
        others: false,
    };
    const DISK: Lines = Lines {
        revolt: true,
        ..ONE
    };

    #[test]
    fn the_mouse_lights_a_line() {
        // Rows of 34 from 90: the first line is lit from 125 to 157.
        assert_eq!(lit(124, ONE), None);
        assert_eq!(lit(125, ONE), Some(0));
        assert_eq!(lit(157, ONE), Some(0));
        assert_eq!(lit(158, ONE), Some(1));
        assert_eq!(lit(200, ONE), Some(2));
        // The row after the third is the fifth line's, the next the
        // sixth's; the fourth line is never lit. Below that, nothing.
        assert_eq!(lit(226, ONE), Some(4));
        assert_eq!(lit(260, ONE), Some(5));
        assert_eq!(lit(294, ONE), None);
        assert_eq!(lit(327, ONE), None);
        assert_eq!(lit(328, ONE), None);
    }

    #[test]
    fn a_click_or_a_key_leaves_for_a_screen() {
        assert_eq!(click(124, ONE), None);
        assert_eq!(click(125, ONE), Some(Screen::Configure));
        assert_eq!(click(160, ONE), Some(Screen::Map));
        assert_eq!(click(200, ONE), Some(Screen::LoadSave));
        assert_eq!(click(230, ONE), Some(Screen::Restart));
        assert_eq!(click(293, ONE), Some(Screen::Quit));
        assert_eq!(click(294, ONE), None);
        assert_eq!(key(0x3B, ONE), Some(Screen::Configure));
        assert_eq!(key(0x3C, ONE), Some(Screen::Map));
        assert_eq!(key(0x3D, ONE), Some(Screen::LoadSave));
        assert_eq!(key(0x3E, ONE), Some(Screen::Restart));
        assert_eq!(key(0x3F, ONE), Some(Screen::Quit));
        assert_eq!(key(0x40, ONE), None);
        assert_eq!(key(0x3A, ONE), None);
    }

    #[test]
    fn the_data_disks_menu_has_a_row_more() {
        // 124 < y < 328: rows of 34 from 90; the fourth is dead.
        assert_eq!([lit(200, DISK), lit(226, DISK)], [Some(2), None]);
        assert_eq!([lit(260, DISK), lit(327, DISK)], [Some(4), Some(5)]);
        assert_eq!(click(230, DISK), None);
        assert_eq!(click(260, DISK), Some(Screen::Restart));
        assert_eq!(click(327, DISK), Some(Screen::Quit));
        assert_eq!(click(328, DISK), None);
        assert_eq!(key(0x3E, DISK), None);
        assert_eq!(key(0x3F, DISK), Some(Screen::Restart));
        assert_eq!(key(0x40, DISK), Some(Screen::Quit));
        assert_eq!(key(0x41, DISK), None);
        // With others to play with it is not.
        let there = Lines {
            others: true,
            ..DISK
        };
        let to = Some(Screen::Multiplayer);
        assert_eq!((lit(230, there), click(230, there)), (Some(3), to));
        assert_eq!(key(0x3E, there), to);
        // The first game's menu has no such line all the same.
        let first = Lines {
            others: true,
            ..ONE
        };
        assert_eq!(click(230, first), Some(Screen::Restart));
    }
}
