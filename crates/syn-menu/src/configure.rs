//! Configure company (MAIN.EXE 0x175C0, screen 1): the player's colour and
//! sign, the company's name and the player's own.
//!
//! On the left is what has been settled, on the right a menu of three
//! things or the one that is being changed. OK settles a change and CANCEL
//! goes back to the menu — but what was tried stays, and is there again when
//! the same thing is changed once more. All of it is the player's only with
//! ACCEPT; MENU forgets it.
//!
//! The port's own: ACCEPT settles what is being changed, too, and counts wherever its button is
//! drawn. The original gives the player only what OK has settled before, says nothing of the
//! rest, does nothing at all while a name is typed, and has both its buttons narrower than they
//! look: a company was easily lost there, and then missing in the saved game.
//!
//! The loop has no calendar in it: no time goes by here.

use crate::campaign::{Campaign, Name};
use crate::input::{key, Input};
use crate::page::{inside, outline, sign};
use crate::pen::{Pen, ACCEPT, CANCEL_WORD, LETTERS, MENU, TOLD, UNLIT};
use crate::typing::Line;
use crate::world::COLOURS;
use crate::Screen;
use syn_engine::language::Phrase;
use syn_engine::phrase;

const SELECT: Phrase = phrase![
    "SELECT DETAIL TO CHANGE",
    "CHOIX DU DETAIL A MODIFIER",
    "SCEGLI LE MODIFICHE",
    "WAS WOLLEN SIE ÄNDERN",
    "ELIGE QUE QUIERES CAMBIAR"
];
const COLOUR_AND_LOGO: Phrase = phrase![
    "COLOUR AND LOGO",
    "COULEUR ET LOGO",
    "COLORE E LOGO",
    "FARBE UND LOGO",
    "NOMBRE Y LOGO"
];
const COMPANY_NAME: Phrase = phrase![
    "COMPANY NAME",
    "NOM DE LA SOCIETE",
    "NOME COMPAGNIA",
    "FIRMENNAME",
    "NOM. SOCIEDAD"
];
const YOUR_NAME: Phrase = phrase![
    "YOUR NAME",
    "VOTRE NOM",
    "IL TUO NOME",
    "SPIELERNAME",
    "NOMBRE GRUPO"
];
const CHANGE_LOGO: Phrase = phrase![
    "CHANGE COLOUR AND LOGO",
    "CHANGER COULEUR ET LOGO",
    "CAMBIA COLORE E LOGO",
    "FARBE UND LOGO ÄNDERN",
    "CAMBIAR COLOR Y LOGO"
];
const COLOUR: Phrase = phrase!["COLOUR", "COULEUR", "COLORE", "FARBE", "COLOR"];
const LOGO: Phrase = phrase!["LOGO", "LOGO", "LOGO", "LOGO", "LOGO"];
const CHANGE_COMPANY: Phrase = phrase![
    "CHANGE COMPANY NAME",
    "MODIFIER NOM SOCIETE",
    "CAMBIA NOME COMPAGNIA",
    "FIRMENNAMEN ÄNDERN",
    "CAMBIAR NOMBRE GRUPO"
];
const ENTER_NAME: Phrase = phrase![
    "ENTER YOUR NAME",
    "ENTREZ VOTRE NOM",
    "INSERISCI IL NOME",
    "BITTE NAMEN EINGEBEN",
    "ESCRIBE EL NOMBRE"
];
const OK_WORD: Phrase = phrase!["OK", "OK", "OK", "OK", "OK"];

/// The places a click counts in, as the code compares them. (It has ACCEPT from 0x2E to 0x90 and
/// MENU from 0x1F4 to 0x256; here they are the buttons.)
const OK: [u16; 4] = [0x122, 0x78, 0x1A2, 0x90];
const CANCEL: [u16; 4] = [0x1DA, 0x78, 0x25A, 0x90];
/// The menu's three lines, with their words' heights.
const LINES: [([u16; 4], i32, Phrase, Mode); 3] = [
    (
        [0x144, 0x40, 0x242, 0x56],
        0x46,
        COLOUR_AND_LOGO,
        Mode::Logo,
    ),
    (
        [0x144, 0x58, 0x242, 0x6E],
        0x5E,
        COMPANY_NAME,
        Mode::Company,
    ),
    ([0x144, 0x70, 0x242, 0x86], 0x76, YOUR_NAME, Mode::Person),
];
/// The arrows: colour back and on, sign back and on. The last one's click
/// (0x17FE8) begins two further left than where it is lit.
const ARROWS: [[u16; 4]; 4] = [
    [0x198, 0x38, 0x1B4, 0x4C],
    [0x1B6, 0x38, 0x1D2, 0x4C],
    [0x198, 0x5A, 0x1B4, 0x6E],
    [0x1B6, 0x5A, 0x1D2, 0x6E],
];
const SIGN_ON: [u16; 4] = [0x1B4, 0x5A, 0x1D2, 0x6E];
/// A click here lets a name be typed on.
const TYPED: [u16; 4] = [0x14C, 0x4A, 0x234, 0xC4];

/// The last colour, the last sign.
const LAST_COLOUR: u8 = 7;
const LAST_SIGN: u8 = 0x27;
/// How many letters a name can have.
const LONGEST: usize = 0x10;

/// What the right side is for (the byte at esp+0xE0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Menu = 0,
    Logo = 1,
    Person = 2,
    Company = 3,
}

/// A name while it is changed: as it was settled last and as it is typed.
#[derive(Clone)]
struct Naming {
    settled: [u8; 20],
    typed: [u8; 20],
    at: u16,
    open: bool,
}

/// As 0x3D18F copies: to the 0, and that.
fn copy(to: &mut [u8], from: &[u8]) {
    for (t, &f) in to.iter_mut().zip(from) {
        *t = f;
        if f == 0 {
            break;
        }
    }
}

impl Naming {
    fn new(name: &Name) -> Naming {
        let mut text = [0; 20];
        copy(&mut text, &name.0);
        Naming {
            settled: text,
            typed: text,
            at: 0,
            open: false,
        }
    }

    fn settle(&mut self) {
        copy(&mut self.settled, &self.typed);
    }

    /// The name typed at, where the box for it is. Enter settles it.
    fn pass(&mut self, pen: &mut Pen, input: &mut Input, passes: u8) -> bool {
        let was = self.open;
        let mut line = Line {
            text: &mut self.typed,
            at: &mut self.at,
            open: &mut self.open,
            most: LONGEST,
        };
        line.pass(pen, input, (0x136, 0x52), passes);
        let done = was && !self.open;
        if done {
            self.settle();
        }
        done
    }
}

#[derive(Clone)]
pub struct Configure {
    signs: Vec<u8>,
    mode: Mode,
    passes: u8,
    /// Colour and sign: settled, and as they are tried.
    settled: (u8, u8),
    tried: (u8, u8),
    company: Naming,
    person: Naming,
}

impl Configure {
    /// 0x175C0 to 0x177A1; `signs` is MLOGOS.DAT, `picture` MCONSCR.DAT: the
    /// kept page as it is, for the way in's last picture is not quite it.
    /// (The click noted while that ran is not forgotten.)
    pub fn new(
        signs: Vec<u8>,
        picture: &[u8],
        pen: &mut Pen,
        game: &Campaign,
        input: &mut Input,
    ) -> Configure {
        let n = picture.len().min(pen.page.kept.len());
        pen.page.kept.put(0, &picture[..n]);
        input.typing = true;
        let look = &game.looks[game.calendar.local as usize];
        let settled = (look.colour, look.sign);
        Configure {
            signs,
            mode: Mode::Menu,
            passes: 0,
            settled,
            tried: settled,
            company: Naming::new(&look.company),
            person: Naming::new(&look.person),
        }
    }

    /// A pass of the loop at 0x177A9. `Some` is the screen gone to.
    pub fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
    ) -> Option<Screen> {
        pen.page.restore();
        pen.accept();
        pen.menu();
        self.told(pen);
        self.changed(pen);
        // Which of them is drawn lit goes by the pass's beginning; Enter at a
        // name's end is the menu's again from here on.
        let done = match self.mode {
            Mode::Person => self.person.pass(pen, input, self.passes),
            Mode::Company => self.company.pass(pen, input, self.passes),
            Mode::Logo | Mode::Menu => {
                self.lit(pen);
                false
            }
        };
        if done {
            self.mode = Mode::Menu;
        }
        pen.pointer();
        let gone = self.act(game, input);
        self.passes = self.passes.wrapping_add(1);
        if !gone {
            return None;
        }
        // 0x181D1: the way out.
        input.typing = false;
        if let Some(n) = &mut game.network {
            // AR 0x18062: the network game's player looks the same.
            let look = &game.looks[game.calendar.local as usize];
            (n.look.colour, n.look.sign) = (look.colour, look.sign);
            copy(&mut n.look.company.0, &look.company.0);
            copy(&mut n.look.person.0, &look.person.0);
        }
        game.cheats();
        Some(Screen::MainMenu)
    }

    /// `Menu::spots`.
    pub(crate) fn spots(&self) -> Vec<[u16; 4]> {
        let of_mode: Vec<[u16; 4]> = match self.mode {
            Mode::Menu => LINES.iter().map(|l| l.0).collect(),
            Mode::Logo => [&ARROWS[..], &[OK, CANCEL]].concat(),
            Mode::Person | Mode::Company => vec![OK, CANCEL],
        };
        [of_mode, vec![ACCEPT, MENU]].concat()
    }

    /// The left side: what is settled, a box where there is no name.
    fn told(&self, pen: &mut Pen) {
        let (colour, n) = self.settled;
        self.logo(pen, colour, n, (0xE, 0xB));
        for (name, y) in [(&self.company, 0x5A), (&self.person, 0x70)] {
            if name.settled[0] != 0 {
                pen.words(letters(&name.settled), (0x1C, y + 4), 0x10, TOLD);
            } else {
                let y = y as i16;
                outline(pen.page, (0x1C, y), (0xAC, y + 0x12), 0x1E);
            }
        }
    }

    fn logo(&self, pen: &mut Pen, colour: u8, n: u8, at: (u16, u16)) {
        let colour = COLOURS[colour as usize & 7];
        sign(pen.page, &self.signs, 0x20, n, colour, at);
    }

    /// 0x18250: the right side.
    fn changed(&self, pen: &mut Pen) {
        let lang = pen.lang;
        outline(pen.page, (0x118, 0x16), (0x264, 0x96), 0x58);
        match self.mode {
            Mode::Menu => {
                pen.words(SELECT[lang], (0x12C, 0x22), 0x10, LETTERS);
                for (r, y, words, _) in LINES {
                    pen.words(words[lang], (0x16A, y), 0x10, UNLIT);
                    pen.sprite(7, (r[0] as i32, r[1] as i32));
                }
                return;
            }
            Mode::Logo => {
                pen.words(CHANGE_LOGO[lang], (0x12E, 0x22), 0x10, LETTERS);
                pen.words(COLOUR[lang], (0x1DC, 0x3C), 0x10, LETTERS);
                pen.words(LOGO[lang], (0x1DC, 0x5E), 0x10, LETTERS);
                self.logo(pen, self.tried.0, self.tried.1, (0xAA, 0x1A));
                for (i, r) in ARROWS.iter().enumerate() {
                    pen.sprite(5 + (i & 1), (r[0] as i32, r[1] as i32));
                }
            }
            Mode::Person | Mode::Company => {
                let (words, x) = match self.mode {
                    Mode::Person => (ENTER_NAME, 0x158),
                    _ => (CHANGE_COMPANY, 0x142),
                };
                pen.words(words[lang], (x, 0x22), 0x10, LETTERS);
                outline(pen.page, (0x130, 0x4A), (0x24C, 0x62), 0xEA);
            }
        }
        for r in [OK, CANCEL] {
            let [x0, y0, x1, y1] = r.map(|v| v as i16);
            outline(pen.page, (x0, y0), (x1, y1), 0xEA);
        }
        pen.live_button(OK_WORD, OK);
        pen.live_button(CANCEL_WORD, CANCEL);
    }

    /// 0x179CE, 0x17ACD: what is under the mouse drawn over, lit.
    fn lit(&self, pen: &mut Pen) {
        let mouse = pen.mouse;
        if self.mode == Mode::Logo {
            if let Some(i) = ARROWS.iter().position(|&r| inside(mouse, r)) {
                let r = ARROWS[i];
                pen.sprite(8 + (i & 1), (r[0] as i32, r[1] as i32));
            }
        } else if let Some((r, y, words, _)) = LINES.iter().find(|l| inside(mouse, l.0)) {
            pen.words(words[pen.lang], (0x16A, *y), 0x10, LETTERS);
            pen.sprite(10, (r[0] as i32, r[1] as i32));
        }
    }

    /// 0x17C25: the keys and the click, after the page is shown. Whether the
    /// screen is left.
    fn act(&mut self, game: &mut Campaign, input: &mut Input) -> bool {
        let mut gone = false;
        if input.keys[key::ENTER] && self.mode == Mode::Logo {
            self.settled = self.tried;
            input.keys[key::ENTER] = false;
            self.mode = Mode::Menu;
        }
        let clicked = |input: &Input, r| input.click && inside(input.at, r);
        if clicked(input, ACCEPT) || input.keys[key::ENTER] {
            // Not by the key while a name is typed.
            if !clicked(input, ACCEPT) && (self.person.open || self.company.open) {
                input.keys[key::ENTER] = false;
            } else {
                self.settle();
                self.accept(game);
                gone = true;
            }
            input.click = false;
        }
        if clicked(input, MENU) || input.keys[key::ESCAPE] {
            gone = true;
            input.click = false;
        }
        if std::mem::take(&mut input.click) {
            self.click(input.at);
        }
        gone
    }

    /// What is being changed is as it is tried now.
    fn settle(&mut self) {
        match self.mode {
            Mode::Logo => self.settled = self.tried,
            Mode::Person => self.person.settle(),
            Mode::Company => self.company.settle(),
            Mode::Menu => {}
        }
    }

    /// 0x17CC2: what is settled is the player's. The other player who has the
    /// colour now gets the one the player had.
    fn accept(&self, game: &mut Campaign) {
        let local = game.calendar.local as usize;
        let look = &mut game.looks[local];
        let had = look.colour;
        (look.colour, look.sign) = self.settled;
        copy(&mut look.company.0, &self.company.settled);
        copy(&mut look.person.0, &self.person.settled);
        let has = look.colour;
        if has != had {
            let others = (0..8).filter(|&p| p != local);
            if let Some(p) = others.into_iter().find(|&p| game.looks[p].colour == has) {
                game.looks[p].colour = had;
            }
        }
    }

    /// 0x17E59: a click that was neither ACCEPT's nor MENU's.
    fn click(&mut self, at: (u16, u16)) {
        match self.mode {
            Mode::Menu => {
                if let Some(&(.., mode)) = LINES.iter().find(|l| inside(at, l.0)) {
                    self.mode = mode;
                    match mode {
                        Mode::Company => self.company.open = true,
                        Mode::Person => self.person.open = true,
                        _ => {}
                    }
                }
                return;
            }
            Mode::Logo => {
                let round = |n: u8, last: u8, back, on| match (back, on) {
                    (true, _) if n == 0 => last,
                    (true, _) => n - 1,
                    (_, true) if n >= last => 0,
                    (_, true) => n + 1,
                    _ => n,
                };
                let [back, on, sign_back, _] = ARROWS.map(|r| inside(at, r));
                let (colour, n) = self.tried;
                self.tried = (
                    round(colour, LAST_COLOUR, back, on),
                    round(n, LAST_SIGN, sign_back, inside(at, SIGN_ON)),
                );
            }
            Mode::Person if inside(at, TYPED) => self.person.open = true,
            Mode::Company if inside(at, TYPED) => self.company.open = true,
            Mode::Person | Mode::Company => {}
        }
        // 0x180BA: OK and CANCEL.
        if inside(at, OK) {
            self.settle();
        } else if !inside(at, CANCEL) {
            return;
        }
        self.mode = Mode::Menu;
        (self.person.open, self.company.open) = (false, false);
    }
}

/// The letters of a name, to its 0.
fn letters(text: &[u8]) -> &[u8] {
    let end = text.iter().position(|&c| c == 0);
    &text[..end.unwrap_or(text.len())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{Page, Sprites};
    use syn_engine::language::Tongue;

    /// The screen, with nothing to draw with.
    struct At {
        page: Page,
        sprites: Sprites,
        game: Campaign,
        input: Input,
        screen: Configure,
    }

    impl At {
        fn new(game: Campaign) -> At {
            let (mut page, sprites) = (Page::blank(), Sprites::of(Vec::new()));
            let mut input = Input::default();
            let pen = &mut Pen {
                page: &mut page,
                sprites: &sprites,
                lang: Tongue::default(),
                mouse: (0, 0),
            };
            let screen = Configure::new(Vec::new(), &[7; 64_000], pen, &game, &mut input);
            assert_eq!(page.kept[63_999], 7);
            At {
                page,
                sprites,
                game,
                input,
                screen,
            }
        }
        fn pass(&mut self) -> bool {
            let pen = &mut Pen {
                page: &mut self.page,
                sprites: &self.sprites,
                lang: Tongue::default(),
                mouse: self.input.mouse,
            };
            let to = self.screen.pass(pen, &mut self.game, &mut self.input);
            to == Some(Screen::MainMenu)
        }
        fn click(&mut self, x: u16, y: u16) -> bool {
            self.input.press((x, y));
            self.input.held = false;
            let gone = self.pass();
            assert!(!self.input.click);
            gone
        }
        fn key(&mut self, k: usize) -> bool {
            self.input.key(k as u8);
            let gone = self.pass();
            self.input.key(k as u8 | 0x80);
            gone
        }
        fn letters(&mut self, words: &str) {
            for c in words.bytes() {
                self.input.letter_down(c);
                self.pass();
            }
        }
        fn colours(&self) -> [u8; 8] {
            std::array::from_fn(|p| self.game.looks[p].colour)
        }
        fn company(&self) -> &[u8] {
            self.game.looks[0].company.letters()
        }
    }

    #[test]
    fn arrows_go_round_and_the_last_begins_two_to_the_left() {
        let mut s = At::new(Campaign::start());
        s.click(440, 75);
        assert_eq!(s.screen.mode, Mode::Logo);
        s.click(0x199, 0x39);
        s.click(0x199, 0x5B);
        assert_eq!(s.screen.tried, (7, 39));
        s.click(0x1B7, 0x39);
        s.click(0x1B5, 0x5B);
        assert_eq!(s.screen.tried, (0, 0));
        // Between the two of the colours there is nothing.
        s.click(0x1B5, 0x39);
        assert_eq!(s.screen.tried, (0, 0));
    }

    #[test]
    fn a_colour_somebody_has_is_changed_for_the_players() {
        let mut s = At::new(Campaign::start());
        s.click(440, 75);
        for _ in 0..3 {
            s.click(0x1C0, 0x40);
        }
        // Tried only.
        assert_eq!((s.screen.tried.0, s.screen.settled.0), (3, 0));
        // Enter settles it; Enter again is ACCEPT.
        assert!(!s.key(key::ENTER));
        assert_eq!((s.screen.mode, s.screen.settled.0), (Mode::Menu, 3));
        assert_eq!(s.colours(), [0, 1, 2, 3, 4, 5, 6, 7]);
        assert!(s.key(key::ENTER));
        assert_eq!(s.colours(), [3, 1, 2, 0, 4, 5, 6, 7]);
        assert!(!s.input.typing);
    }

    #[test]
    fn a_name_is_settled_by_ok_or_enter_and_the_players_by_accept() {
        let mut s = At::new(Campaign::start());
        s.game.looks[0].company.0 = *b"..................";
        s.game.looks[0].company.0[0] = 0;
        s.click(440, 99);
        s.letters("abc");
        // CANCEL keeps what was typed for the next time.
        s.click(0x1E0, 0x80);
        assert_eq!(
            (s.screen.mode, s.screen.company.settled[0]),
            (Mode::Menu, 0)
        );
        s.click(440, 99);
        s.letters("d");
        s.click(0x130, 0x80);
        assert_eq!(s.company(), b"");
        assert!(s.click(0x40, 0x160));
        // To its 0; behind it is what was there.
        assert_eq!(s.game.looks[0].company.0, *b"ABCD\0.............");
        // Enter ends a name and settles it; MENU then forgets all.
        let mut s = At::new(s.game);
        s.click(440, 99);
        s.letters("x");
        assert!(!s.key(key::ENTER));
        assert_eq!(letters(&s.screen.company.settled), b"XABCD");
        assert_eq!(s.screen.mode, Mode::Menu);
        assert!(s.key(key::ESCAPE));
        assert_eq!(s.company(), b"ABCD");
    }

    /// Nothing that is on the screen is lost by ACCEPT, without OK before it.
    #[test]
    fn accept_takes_what_is_being_changed() {
        let mut s = At::new(Campaign::start());
        s.click(440, 99);
        s.letters("acme");
        // (Its left end, which the original does not look at.)
        assert!(s.click(0x12, 0x160));
        assert_eq!(s.company(), b"ACME");
        let mut s = At::new(s.game);
        s.click(440, 123);
        s.letters("ryan");
        assert!(s.click(0x40, 0x160));
        assert_eq!(s.game.looks[0].person.letters(), b"RYAN");
        let mut s = At::new(s.game);
        s.click(440, 75);
        s.click(0x1C0, 0x40);
        s.click(0x1C0, 0x60);
        assert!(s.click(0x40, 0x160));
        let look = &s.game.looks[0];
        assert_eq!((look.colour, look.sign), (1, 1));
        assert_eq!(s.company(), b"ACME");
        // What was cancelled is not taken, nor anything by MENU.
        let mut s = At::new(s.game);
        s.click(440, 99);
        s.letters("x");
        s.click(0x1E0, 0x80);
        assert!(s.click(0x40, 0x160));
        assert_eq!(s.company(), b"ACME");
        let mut s = At::new(s.game);
        s.click(440, 99);
        s.letters("x");
        assert!(s.click(0x270, 0x160));
        assert_eq!(s.company(), b"ACME");
        // And it is in the saved game.
        let file = crate::record::write(&s.game, &[0; 20]);
        let mut got = Campaign::start();
        crate::record::read(&mut got, &file).unwrap();
        assert_eq!(got.looks, s.game.looks);
    }

    #[test]
    fn a_cheats_name_works_as_it_is_accepted() {
        let mut s = At::new(Campaign::start());
        s.click(440, 123);
        s.letters("nuk them");
        s.key(key::ENTER);
        assert!(!s.game.all_open);
        s.key(key::ENTER);
        assert!(s.game.all_open);
    }

    #[test]
    fn a_name_longer_than_can_be_typed_is_shown_to_the_cursor() {
        let mut game = Campaign::start();
        game.looks[0].company.0 = *b"SEVENTEEN LETTERS\0";
        let mut s = At::new(game);
        s.click(440, 99);
        s.key(key::END);
        assert_eq!(s.screen.company.at, 17);
        // No letter more; one less, and there is room for none still.
        s.letters("Z");
        s.key(key::BACKSPACE);
        s.letters("Z");
        assert_eq!(letters(&s.screen.company.typed), b"SEVENTEEN LETTER");
    }
}
