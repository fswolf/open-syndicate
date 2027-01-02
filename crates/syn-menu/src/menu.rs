//! The screens' loop (MAIN.EXE 0x37600) as something that can be run a
//! step at a time.
//!
//! The original does not come back from 0x37600 until a mission is to
//! start or the program to end: animations are played and the mouse waited
//! for inside it. Here the same things are set in a row (`Op`) and `step`
//! does the next: a frame of an animation, or a pass of the loop.

use std::collections::VecDeque;
use std::path::PathBuf;

use crate::brief::{self, Brief, Left};
use crate::campaign::{Campaign, Seat};
use crate::configure::Configure;
use crate::deal::Deal;
use crate::debrief::{self, Debrief};
use crate::film::{due, Cue, Film, Line, Played, NO_SCRIPT};
use crate::input::{key, Input, NO_KEY};
use crate::main_menu;
use crate::map::Map;
use crate::page::{Page, Sprites};
use crate::pen::{Pen, LEAVING, SETS};
use crate::plane::Plane;
use crate::research::{self, Lab};
use crate::saves::{self, Saves};
use crate::team::{self, Team};
use crate::world::PLACES;
use crate::{Error, Language, Screen};
use syn_engine::debrief::Verdict;
use syn_engine::ending::bit;
use syn_engine::language::{Phrase, Tongue};
use syn_engine::pace::Limiter;
use syn_engine::phrase;
use syn_engine::research::state;
use syn_engine::Edition;
use syn_formats::image::Indexed;

/// How the screens are come into (the byte at 0x55590).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// 0: straight to the main menu, with the colours as they are.
    Menu,
    /// 1: from a mission that ended with this outcome byte (0x60AFC): what
    /// it does to the world map and the game and the pictures for it
    /// (0x37F80), then by MSCRENUP.DAT to the debriefing — or to the main
    /// menu when the game is over (the byte's bit 4).
    Mission { outcome: u8 },
    /// Still 1, but from a mission dropped with F10, which goes round
    /// 0x37F80: by MSCRENUP.DAT to the debriefing. (The original has not
    /// set the screens' mode then, and shows them in the mission's.)
    Dropped,
    /// 2: by MSCRENUP.DAT to the main menu.
    Back,
    /// 3: the program's start: MTITLE.DAT, a wait for a click or a key,
    /// MSCRENUP.DAT, the main menu.
    Title,
    /// From a network game's mission.
    Network { outcome: u8 },
    /// The team's screen, on the way to a network game, or for the others of a campaign.
    Team,
    /// The world map, for those others.
    Map,
}

/// Who the screens are for: it changes where they lead.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Round {
    /// One player's campaign.
    #[default]
    Alone,
    /// A network game (AR 0x762A7).
    Match,
    /// The campaign of who plays it together with others: ACCEPT leads to them.
    Host,
    /// The debriefing of another's campaign, for whoever has played along: from
    /// there it is back to the others.
    Guest,
    /// The screens from the map to the team and research, for one who plays a campaign with
    /// others and has something to do there: from any other it is back to them. Its days do not
    /// go by here; mostly it is another's (`Menu::renew`).
    Hand,
}

/// What the screens run with, whatever game is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// The game's files.
    pub dir: PathBuf,
    /// Where saved games are kept; without it there are none.
    pub saves: Option<PathBuf>,
    pub language: Language,
    /// 0x60B4A: there is a sound card.
    pub sound: bool,
}

/// The two clocks the screens go by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Clock {
    /// The time of day in hundredths of a second within the minute, as
    /// DOS gives it (the animations' pace).
    pub hundredths: u16,
    /// Counts of the program's own timer, 1193182 / 16384 = 72.8 a second
    /// (the pace of the loops the calendar runs in).
    pub ticks: u32,
}

/// How the screens are left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// Screen 10: into the mission.
    Mission,
    /// Screen 6: out of the program.
    Quit,
    /// Screen 4: a network game, from the main menu.
    Network,
    /// Of the screens of one with others: ACCEPT, where the original has its list of
    /// maps (AR 0x2A800); and of a network game's MENU, which had led back to the game alone.
    Lobby,
    /// The same with a campaign's mission chosen, by the team's ACCEPT.
    Chosen,
}

/// What a step did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// The shown page was put on the screen (0x37E90, or a frame of an
    /// animation).
    pub show: bool,
    /// What was shown was a frame of an animation, not a pass's end.
    pub frame: bool,
    /// Samples and tunes asked for.
    pub cues: Vec<Cue>,
    /// Screen 5: a new game was begun (0x23880).
    pub new_game: bool,
    /// The screens are left.
    pub leave: Option<Leave>,
    /// The loop came to a screen whose code is not ported, and stays there.
    pub stopped: Option<Screen>,
    /// A game was not saved, or not loaded, and why.
    pub trouble: Option<String>,
    /// It ended in a pass's wait, before the pass's look at the keys.
    pub waits: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// 0x5BDF8 set.
    Pace(u32),
    /// 0x38830.
    Sample(u8),
    /// 0x3C558 with its first two arguments, and nothing for a script.
    Film(&'static str, bool, bool),
    /// The same with a script: samples, tunes and paces on its frames.
    Scripted(&'static str, bool, &'static [Line]),
    /// 0x38254: until a click, a button held or a key, or 0x870 counts of
    /// the timer from when it began.
    Linger(Option<u32>),
    /// 0x3B940.
    NoTune,
    /// 0x3778E: until a click, the button held or a key.
    Wait,
    /// The byte at 0x55591 set: the next screen come into sets the
    /// screens' own colours (MSELECT.PAL, at 0x60AA0), whatever the
    /// animations before left.
    Colours,
    /// 0x37EF0.
    Enter(Screen),
    /// 0x37E40 and 0x37DF0.
    Keep,
    Restore,
    /// The loop at 0x37883: a pass's start and the screen's code.
    Pass,
    /// The main menu's keys (0x37A42), after its click's animation.
    Keys,
    /// 0x37B3B: what follows the world map's way out when it leads to the
    /// briefing: the mission's words read for it (0x382E0).
    BriefWords,
    /// 0x37AE2 on: what every screen's pass ends with, in two halves so
    /// that the new screen's animation can run between.
    Tail,
    Finish,
    /// Out of this loop altogether.
    Gone(Leave),
}

/// 0x53C28 on: the animations between screens.
const TITLE: &str = "MTITLE.DAT";
const UP: &str = "MSCRENUP.DAT";
const OUT: &str = "MOPTOUT.DAT";
const REVOLT_OUT: &str = "MULTIOUT.DAT";
const MAP_OUT: &str = "MMAPOUT.DAT";
const BRIEF_OUT: &str = "MBRIEOUT.DAT";
const DEBRIEF_OUT: &str = "MDEOUT.DAT";
const TEAM_OUT: &str = "MSELOUT.DAT";
const RESEARCH_OUT: &str = "MRESOUT.DAT";
const SAVES_OUT: &str = "MLOSAOUT.DAT";
const CONFIGURE_OUT: &str = "MCONFOUT.DAT";

/// 0x53C74 on: the animations at a mission's end — won, the whole world
/// won, lost, nobody left — with their scripts (0x5BB94 on).
const WON: &str = "MGAMEWIN.DAT";
const WORLD: &str = "MENDWIN.DAT";
const LOST: &str = "MENDLOSE.DAT";
const NOBODY: &str = "MLOSEGAM.DAT";

const fn line(frame: u16, command: u8, value: u8) -> Line {
    Line {
        frame,
        command,
        value,
    }
}
const LOST_SCRIPT: &[Line] = &[
    line(0x23, b'A', 6),
    line(0x23, b'S', 0xD),
    line(0x29, b'S', 0xB),
    line(0x53, b'S', 4),
    line(0x6C, b'A', 0xA),
    line(0x6C, b'S', 5),
    line(0x71, b'S', 6),
];
const WON_SCRIPT: &[Line] = &[
    line(1, b'S', 7),
    line(6, b'S', 8),
    line(0xF, b'S', 9),
    line(0x54, b'A', 0x78),
];
const NOBODY_SCRIPT: &[Line] = &[line(1, b'S', 0xC), line(0x28, b'S', 0xA)];
const WORLD_SCRIPT: &[Line] = &[line(1, b'S', 3), line(1, b'M', 2), line(2, b'A', 0xA)];

/// 0x54834 on: the words the screens are left with.
const LOGGING_OUT: Phrase = phrase![
    "LOGGING OUT",
    "FIN DU JEU",
    "IN USCITA",
    "VERLASSE SPIEL",
    "FIN DEL JUEGO"
];
const LOADING: Phrase = phrase![
    "LOADING GAME",
    "CHARGEMENT PARTIE",
    "CARICAMENTO GIOCO",
    "LADE SPIEL",
    "CARGANDO JUEGO"
];

/// A screen that has a loop of its own, while the loop is in it.
#[derive(Clone)]
enum Room {
    Map(Map),
    Brief(Box<Brief>),
    Team(Team),
    Research(Lab),
    Debrief(Debrief),
    Saves(Saves),
    Configure(Configure),
}

impl Room {
    /// The animation it is left by (with sample 2).
    fn way_out(&self) -> &'static str {
        match self {
            Room::Map(_) => MAP_OUT,
            Room::Brief(_) => BRIEF_OUT,
            Room::Team(_) => TEAM_OUT,
            Room::Research(_) => RESEARCH_OUT,
            Room::Debrief(_) => DEBRIEF_OUT,
            Room::Saves(_) => SAVES_OUT,
            Room::Configure(_) => CONFIGURE_OUT,
        }
    }

    /// What was done to the campaign in its last pass.
    fn deals(&mut self) -> Vec<Deal> {
        match self {
            Room::Team(team) => std::mem::take(&mut team.deals),
            Room::Research(lab) => std::mem::take(&mut lab.deals),
            Room::Map(map) => std::mem::take(&mut map.deals),
            Room::Brief(brief) => std::mem::take(&mut brief.deals),
            _ => Vec::new(),
        }
    }

    /// A pass of its loop, after the calendar's; `Some` when it is left.
    fn pass(
        &mut self,
        pen: &mut Pen,
        game: &mut Campaign,
        input: &mut Input,
        day: bool,
        trouble: &mut Option<String>,
    ) -> Result<Option<Left>, Error> {
        let to = match self {
            Room::Map(map) => map.pass(pen, game, input, day),
            Room::Brief(brief) => return brief.pass(pen, game, input),
            Room::Team(team) => team.pass(pen, game, input)?,
            Room::Research(lab) => lab.pass(pen, game, input)?,
            Room::Debrief(debrief) => debrief.pass(pen, game, input),
            Room::Configure(configure) => configure.pass(pen, game, input),
            Room::Saves(saves) => saves.pass(pen, game, input, trouble),
        };
        Ok(to.map(|to| Left { to, at_once: false }))
    }
}

/// What a pass of a loop with the calendar in it began with, for it to be
/// drawn again.
struct Before {
    page: Page,
    room: Room,
    game: Campaign,
    input: Input,
    day: bool,
}

pub struct Menu {
    pub setup: Setup,
    pub page: Page,
    pub sprites: Sprites,
    /// The game that goes on from mission to mission.
    pub game: Campaign,
    pub round: Round,
    /// No time goes by here: something of the program's own is over the screens.
    pub held: bool,
    /// Of how many who play the campaign this player is, and which: that says whose the agents
    /// are.
    pub seat: Seat,
    /// What this player has done to another's campaign, to be done to that one itself.
    deals: Vec<Deal>,
    /// There are others to play with (AR 0x6500E): the main menu's fourth
    /// line, which *American Revolt* has, can be gone to.
    pub others: bool,
    /// The screen with a loop of its own the program is in.
    room: Option<Room>,
    /// The last pass, while the next waits for its time (`look`).
    last_pass: Option<Box<Before>>,
    /// The page shown is one with a pointer on it.
    pointed: bool,
    /// The page kept as the screen was come into, before a word was on it.
    ground: Plane,
    /// The mission's words as read for the briefing (0x60C28).
    words: Vec<u8>,
    /// The loop's own: the screen (esp+4) and the one before (esp+8).
    screen: Screen,
    before: Screen,
    /// 0x5BDF8: hundredths of a second a frame of an animation stays.
    pace: u32,
    todo: VecDeque<Op>,
    /// The animation being played, the time its last frame was shown
    /// (0x5BDEC), and whether that frame's time is still running.
    film: Option<Film>,
    /// 0x5BDFC: the file of the animation begun last.
    film_name: String,
    script: &'static [Line],
    last: u16,
    shown: bool,
    input: Input,
    /// 0x55591: see `Op::Colours`.
    colours_due: bool,
    /// What holds the loops with the calendar in them back (0x18810).
    limiter: Limiter,
    stopped: Option<Screen>,
    left: Option<Leave>,
}

/// 0x37F80: what a mission's outcome does to the game (the world map's
/// part is `Calendar::after_mission`), and the pictures for it. Whether the
/// game is over.
fn ending(game: &mut Campaign, outcome: u8, network: bool, todo: &mut VecDeque<Op>) -> bool {
    // F1's and F2's switches are on again, however it ended.
    (game.switches.samples, game.switches.music) = (true, true);
    if outcome & bit::LEFT != 0 {
        return false;
    }
    let healthy = game.rosters[game.calendar.local as usize]
        .iter()
        .any(|r| r.health > 0);
    // (AR 0x396A9: the map is no matter of a network game's.)
    let verdict = match network {
        true => Verdict::GoesOn,
        false => game.calendar.after_mission(outcome, healthy),
    };
    if outcome & bit::DONE != 0 {
        todo.push_back(Op::Pace(0xA));
    }
    match verdict {
        Verdict::WorldWon => todo.extend([
            Op::Scripted(WON, false, WON_SCRIPT),
            Op::Scripted(WORLD, false, WORLD_SCRIPT),
            Op::Linger(None),
        ]),
        Verdict::NobodyLeft => {
            // A new game at once; the pictures are of the old one's end.
            game.restart();
            todo.extend([Op::Pace(0xA), Op::Scripted(NOBODY, true, NOBODY_SCRIPT)]);
        }
        Verdict::GoesOn if outcome & bit::DONE != 0 => {
            todo.push_back(Op::Scripted(WON, true, WON_SCRIPT));
        }
        Verdict::GoesOn if outcome & bit::FAILED != 0 => {
            todo.push_back(Op::Scripted(LOST, true, LOST_SCRIPT));
        }
        Verdict::GoesOn => {}
    }
    todo.extend([Op::Pace(5), Op::NoTune]);
    verdict != Verdict::GoesOn
}

impl Menu {
    /// 0x37600's start: the sprites loaded and the way in set out.
    pub fn new(setup: Setup, entry: Entry, mut game: Campaign) -> Result<Menu, Error> {
        let bank = match game.edition() {
            Edition::Syndicate => "MSPR-0",
            Edition::Revolt => "MSPR-0-D",
        };
        let sprites = Sprites::load(&setup.dir, bank, &SETS)?;
        let mut todo = VecDeque::new();
        let mut screen = Screen::MainMenu;
        match entry {
            Entry::Menu => {}
            Entry::Mission { outcome } | Entry::Network { outcome } => {
                let network = matches!(entry, Entry::Network { .. });
                let over = ending(&mut game, outcome, network, &mut todo);
                todo.extend([Op::Sample(1), Op::Film(UP, false, true), Op::Colours]);
                if !over {
                    screen = Screen::Debrief;
                }
            }
            Entry::Dropped => {
                todo.extend([Op::Sample(1), Op::Film(UP, false, true), Op::Colours]);
                screen = Screen::Debrief;
            }
            Entry::Back => todo.extend([Op::Sample(1), Op::Film(UP, false, true), Op::Colours]),
            Entry::Team | Entry::Map => {
                todo.extend([Op::Sample(1), Op::Film(UP, false, true), Op::Colours]);
                screen = match entry {
                    Entry::Map => Screen::Map,
                    _ => Screen::Team,
                };
            }
            Entry::Title => todo.extend([
                Op::Pace(0xF),
                Op::Film(TITLE, true, true),
                Op::Wait,
                Op::Pace(5),
                Op::Sample(1),
                Op::Film(UP, false, true),
                Op::Colours,
            ]),
        }
        todo.extend([Op::Enter(screen), Op::Pass]);
        Ok(Menu {
            setup,
            page: Page::blank(),
            sprites,
            game,
            round: match entry {
                Entry::Network { .. } | Entry::Team => Round::Match,
                _ => Round::Alone,
            },
            held: false,
            seat: (1, 0),
            deals: Vec::new(),
            others: false,
            room: None,
            last_pass: None,
            pointed: false,
            ground: Plane::blank(),
            words: Vec::new(),
            screen,
            before: screen,
            pace: 5,
            todo,
            film: None,
            film_name: String::new(),
            script: NO_SCRIPT,
            last: 0,
            shown: false,
            input: Input::default(),
            colours_due: false,
            limiter: Limiter::default(),
            stopped: None,
            left: None,
        })
    }

    /// The mission's words, in English where the game was put on the disk
    /// without the language's (the original would stop).
    fn brief_words(&self) -> Result<Vec<u8>, Error> {
        let read = |l| syn_formats::load(&self.setup.dir, &brief::words_file(l, self.game.mission));
        Ok(read(self.setup.language).or_else(|_| read(Language::English))?)
    }

    /// What is known of a mission, with so many parts of it bought: for who is not at its
    /// briefing. By paragraphs, in the language that is on.
    pub fn told(&self, mission: u16, info: u8) -> Option<Vec<String>> {
        let read = |l| syn_formats::load(&self.setup.dir, &brief::words_file(l, mission));
        let words = read(self.setup.language).or_else(|_| read(Language::English));
        brief::paragraphs(words.ok()?, info)
    }

    /// Another language, on the screen that is on as well: what it has
    /// written once is written anew. (The original is told French and Italian as it
    /// is started, `/c1` or `/c2`: 0x276E6; German and Spanish are other
    /// programs.)
    pub fn speak(&mut self, language: Language) -> Result<(), Error> {
        if self.setup.language == language {
            return Ok(());
        }
        let was = self.tongue();
        self.setup.language = language;
        let is = self.tongue();
        // The last pass is not to be drawn again in the old one.
        self.last_pass = None;
        if !self.words.is_empty() {
            self.words = self.brief_words()?;
        }
        if !self.idle() {
            return Ok(());
        }
        let words = matches!(self.room, Some(Room::Brief(_))).then(|| self.brief_words());
        let title = match &mut self.room {
            None if self.screen == Screen::MainMenu => main_menu::TITLE,
            Some(Room::Brief(brief)) => {
                if let Some(words) = words {
                    brief.told_anew(words?)?;
                }
                brief::TITLE
            }
            Some(Room::Team(_)) => team::TITLE,
            Some(Room::Research(_)) => research::TITLE,
            Some(Room::Debrief(_)) => debrief::TITLE,
            Some(Room::Saves(_)) => {
                saves::empty_anew(&mut self.game.shelf, was, is);
                saves::TITLE
            }
            // Nothing of theirs is written but in their passes.
            Some(Room::Map(_) | Room::Configure(_)) | None => return Ok(()),
        };
        self.page.kept.clone_from(&self.ground);
        self.pen().title(title);
        Ok(())
    }

    /// The mouse moved (in the 640 x 400 the code reckons in).
    pub fn moved(&mut self, at: (u16, u16)) {
        self.input.mouse = at;
    }

    /// The left button went down, and up.
    pub fn press(&mut self, at: (u16, u16)) {
        self.input.press(at);
    }
    pub fn release(&mut self) {
        self.input.held = false;
    }

    /// The right button.
    pub fn press_right(&mut self, at: (u16, u16)) {
        self.input.press_right(at);
    }
    pub fn release_right(&mut self) {
        self.input.right_held = false;
    }

    /// A byte from the keyboard: a key's number when it goes down, the
    /// same with 0x80 added when it comes up.
    pub fn key(&mut self, byte: u8) {
        self.input.key(byte);
    }

    /// The letter of a key that went down, as the keyboard has it after
    /// its byte: 0 for a key without one.
    pub fn letter(&mut self, letter: u8) {
        self.input.letter_down(letter);
    }

    /// What is down as the screens are come into — the keys (0x5E284 is the
    /// whole program's; none of them counts as the keyboard's last byte)
    /// and the mouse's buttons.
    pub fn hold(&mut self, keys: &[u8], left: bool, right: bool) {
        for &k in keys {
            self.input.keys[(k & 0x7F) as usize] = true;
        }
        (self.input.held, self.input.right_held) = (left, right);
    }

    /// Whether the pass waits for this key to be up.
    pub fn done_with(&self, byte: u8) -> bool {
        self.limiter.waits_for() == Some(byte)
    }

    /// An animation is being played.
    pub fn playing(&self) -> bool {
        self.film.is_some()
    }

    /// The screen that is on has been come into, and hears of the mouse and the keys: no way to
    /// or from it is being shown, or about to be. (What is clicked before is not taken.)
    pub fn listens(&self) -> bool {
        let own = self.room.is_some() || self.screen == Screen::MainMenu;
        own && self.idle()
    }

    /// Nothing is to be done before the next pass.
    fn idle(&self) -> bool {
        self.film.is_none() && self.todo.front() == Some(&Op::Pass)
    }

    /// Its file, how many frames it has had (0x5BDE4), and the pace.
    pub fn film(&self) -> Option<(&str, u16, u32)> {
        let film = self.film.as_ref()?;
        Some((&self.film_name, film.frames(), self.pace))
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Where on the screen that is on a click does something, in the mouse's own reckoning: what
    /// whoever has no mouse goes to from one to the next. (Not the original's; a corner's own
    /// pixels are not in it, as with its own.) None while a way to or from it is shown.
    pub fn spots(&self) -> Vec<[u16; 4]> {
        if !self.listens() {
            return Vec::new();
        }
        let game = &self.game;
        match &self.room {
            None => main_menu::spots(self.lines()),
            Some(Room::Map(map)) => map.spots(game),
            Some(Room::Brief(brief)) => brief.spots(),
            Some(Room::Team(team)) => team.spots(game),
            Some(Room::Research(lab)) => lab.spots(game),
            Some(Room::Debrief(_)) => Debrief::spots(game),
            Some(Room::Saves(_)) => Saves::spots(),
            Some(Room::Configure(configure)) => configure.spots(),
        }
    }

    /// Something is held by the mouse, and in nobody's hands: the campaign must not be changed
    /// under it.
    pub fn holding(&self) -> bool {
        matches!(&self.room, Some(Room::Team(t)) if t.holding())
    }

    /// The campaign changed from elsewhere. False: not now, as something of it is on the move.
    fn change(&mut self, with: impl FnOnce(&mut Campaign)) -> bool {
        if self.holding() {
            return false;
        }
        let before = self.game.clone();
        with(&mut self.game);
        let owners = |c: &Campaign| c.calendar.territories.map(|t| t.owner);
        match &self.room {
            Some(Room::Map(map)) if owners(&before) != owners(&self.game) => {
                map.paint_all(&self.game, &mut self.page);
                self.last_pass = None;
            }
            _ => {}
        }
        // (The pass that may be drawn again is one with the campaign as it is now.)
        let again = self.last_pass.as_mut().map(|b| {
            b.game.clone_from(&self.game);
            &mut b.room
        });
        for room in self.room.iter_mut().chain(again) {
            if let Room::Team(team) = room {
                team.hand(self.game.hands(self.seat));
                team.disturbed(&before, &self.game);
            }
        }
        true
    }

    /// Another's campaign as it is now (`Round::Hand`). Where one is looking on the map, and the
    /// mission one reads of, are one's own. False: later.
    pub fn renew(&mut self, new: Campaign) -> bool {
        self.change(|game| {
            let at = (game.picked, game.calendar.here, game.mission);
            game.renew(new);
            (game.picked, game.calendar.here, game.mission) = at;
        })
    }

    /// What another player has done done to this campaign. False: later.
    pub fn deal(&mut self, deals: &[Deal], seat: Seat) -> bool {
        // (What is bought at a briefing costs what the mission's words say, in the language of who
        // buys it: a few have other prices in one than in another. The English is the first.)
        let costs = |t: u8, info: u8, enhance: u8| -> Vec<(u32, u32)> {
            let mission = PLACES.get(t as usize).map_or(0, |p| p.mission as u16);
            let read = |&l| syn_formats::load(&self.setup.dir, &brief::words_file(l, mission));
            let texts = Language::ALL.iter().filter_map(|l| read(l).ok());
            texts
                .filter_map(|text| brief::costs(&text, info, enhance))
                .collect()
        };
        // (Nothing at all is a price only where the English has it for one.)
        let fair = |cost: u32, mut all: Vec<u32>| {
            all.truncate(if cost == 0 { 1 } else { all.len() });
            all.contains(&cost)
        };
        let honest = |d: &&Deal| match **d {
            Deal::Info(t, had, cost) => fair(cost, costs(t, had, 0).iter().map(|c| c.0).collect()),
            Deal::Enhance(t, had, cost) => {
                fair(cost, costs(t, 0, had).iter().map(|c| c.1).collect())
            }
            _ => true,
        };
        let deals: Vec<Deal> = deals.iter().filter(honest).copied().collect();
        self.change(|game| deals.iter().for_each(|&d| game.deal(d, seat)))
    }

    /// What has been done here since this was asked last.
    pub fn dealt(&mut self) -> Vec<Deal> {
        std::mem::take(&mut self.deals)
    }

    /// The pointer's picture and colours, if what is shown has a pointer: the
    /// title and a mission's pictures have none. (The original has none on
    /// the ways from screen to screen either; there it is left to be seen.)
    pub fn pointer(&self) -> Option<&Indexed> {
        self.sprites.pointer().filter(|_| self.pointed)
    }

    /// The last pass drawn again with the mouse where it is now — what is
    /// lit under it, what is held with it — and nothing done: the original
    /// draws only ten times a second on the screens the calendar runs on.
    /// Whether the page shown is another now.
    pub fn look(&mut self) -> bool {
        let Some(b) = &self.last_pass else {
            return false;
        };
        let lang = self.tongue();
        let (mut page, mut room, mut game) = (b.page.clone(), b.room.clone(), b.game.clone());
        let mut input = b.input.clone();
        input.mouse = self.input.mouse;
        let pen = &mut Pen {
            page: &mut page,
            sprites: &self.sprites,
            lang,
            mouse: input.mouse,
        };
        let drawn = room.pass(pen, &mut game, &mut input, b.day, &mut None);
        if drawn.is_err() || page.shown == self.page.shown {
            return false;
        }
        self.page.shown = page.shown;
        true
    }

    /// The next thing 0x37600 does.
    pub fn step(&mut self, clock: Clock) -> Result<Step, Error> {
        let now = clock.hundredths;
        let mut step = Step {
            leave: self.left,
            stopped: self.stopped,
            ..Step::default()
        };
        if self.left.is_some() || self.stopped.is_some() {
            return Ok(step);
        }
        loop {
            if self.film.is_some() {
                if self.frame(now, &mut step)? {
                    return Ok(step);
                }
                continue;
            }
            let Some(op) = self.todo.pop_front() else {
                return Err(Error::OffTheRails(
                    "the screens' loop has nothing left to do",
                ));
            };
            match op {
                Op::Pace(pace) => self.pace = pace,
                Op::Sample(n) => step.cues.push(Cue::Sample(n)),
                Op::Film(name, stops, colours) => {
                    self.play(name, stops, colours, NO_SCRIPT, now)?;
                }
                Op::Scripted(name, stops, script) => {
                    self.play(name, stops, true, script, now)?;
                }
                Op::Linger(None) => {
                    self.input.clear();
                    self.todo.push_front(Op::Linger(Some(clock.ticks)));
                }
                Op::Linger(Some(since)) => {
                    let i = &self.input;
                    let touched = i.touched() || i.right || i.right_held;
                    let long = clock.ticks.wrapping_sub(since) >= 0x870;
                    if !touched && !long {
                        self.todo.push_front(op);
                        return Ok(step);
                    }
                }
                Op::NoTune => step.cues.push(Cue::Tune(-1)),
                Op::Wait => {
                    if !self.input.touched() {
                        self.todo.push_front(Op::Wait);
                        return Ok(step);
                    }
                }
                Op::Colours => self.colours_due = true,
                Op::Enter(screen) => {
                    self.input.click = false;
                    if std::mem::take(&mut self.colours_due) {
                        // 0x4C136: all 256 to the screen.
                        let colours = syn_formats::load(&self.setup.dir, "MSELECT.PAL")?;
                        if colours.len() != 0x300 {
                            return Err(Error::Format("MSELECT.PAL is not 768 bytes".into()));
                        }
                        for (c, f) in self.page.palette.iter_mut().zip(colours.chunks_exact(3)) {
                            *c = [f[0], f[1], f[2]];
                        }
                    }
                    for op in [
                        Op::Restore,
                        Op::Keep,
                        Op::Film(screen.animation(self.game.edition()), false, false),
                    ] {
                        self.todo.push_front(op);
                    }
                }
                Op::Keep => {
                    self.page.keep();
                    self.ground.clone_from(&self.page.kept);
                }
                Op::Restore => self.page.restore(),
                Op::Pass => {
                    if self.pass(clock, &mut step)? {
                        return Ok(step);
                    }
                }
                Op::BriefWords => self.words = self.brief_words()?,
                Op::Keys => self.function_keys(),
                Op::Tail => self.tail(),
                Op::Gone(leave) => {
                    self.left = Some(leave);
                    step.leave = self.left;
                    return Ok(step);
                }
                Op::Finish => {
                    self.finish(&mut step);
                    return Ok(step);
                }
            }
        }
    }

    /// 0x3C558 begun.
    fn play(
        &mut self,
        name: &str,
        stops: bool,
        colours: bool,
        script: &'static [Line],
        now: u16,
    ) -> Result<(), Error> {
        let data = syn_formats::load(&self.setup.dir, name)?;
        self.film = Some(Film::new(data, stops, colours));
        self.film_name = name.to_string();
        // (The ways between screens leave the colours alone.)
        self.pointed &= !colours;
        self.script = script;
        // 0x3C56A, 0x3C5B6.
        self.input.key = NO_KEY;
        self.last = now;
        self.shown = false;
        Ok(())
    }

    /// A frame of the animation, if the last one's time is over. True when
    /// the step is done: a frame was shown, or its time is still running.
    fn frame(&mut self, now: u16, step: &mut Step) -> Result<bool, Error> {
        let film = self.film.as_mut().expect("an animation is being played");
        if self.shown {
            // 0x3CA52, then the look at the mouse and keys.
            if !due(&mut self.last, now, self.pace) {
                return Ok(true);
            }
            self.shown = false;
            film.input(self.input.click, self.input.key != NO_KEY);
        }
        let sound = self.setup.sound;
        match film.frame(&mut self.page, self.script, &mut self.pace, |l, _| {
            step.cues.extend(l.cue(sound))
        })? {
            Played::Through => {
                self.film = None;
                Ok(false)
            }
            Played::Frame { .. } => {
                self.shown = true;
                // A pace of 0 shows nothing and waits for nothing.
                step.show = self.pace != 0;
                step.frame = step.show;
                Ok(step.show)
            }
        }
    }

    /// 0x37883 to the screen's code. True when the step is done.
    fn pass(&mut self, clock: Clock, step: &mut Step) -> Result<bool, Error> {
        if self.screen == Screen::Quit || self.screen == Screen::Mission {
            self.leave(step);
            return Ok(true);
        }
        if self.room.is_some() {
            return self.in_room(clock, step);
        }
        if self.input.keys[key::F10] {
            self.screen = Screen::Quit;
        }
        self.before = self.screen;
        self.page.restore();
        Ok(match self.screen {
            // (Another's campaign is over: won, or nobody is left.)
            Screen::MainMenu if self.round == Round::Guest => {
                self.left = Some(Leave::Lobby);
                step.leave = self.left;
                true
            }
            Screen::MainMenu => {
                let there = self.lines();
                main_menu::draw(&mut self.pen(), there);
                // 0x3798C: the click, once.
                self.todo.extend([Op::Keys, Op::Tail]);
                if std::mem::take(&mut self.input.click) {
                    if let Some(to) = main_menu::click(self.input.at.1, there) {
                        self.screen = to;
                        self.leave_menu();
                    }
                }
                false
            }
            // 0x37B9E: a new game, and the main menu again without its
            // animation (the screen before is made the main menu too).
            Screen::Restart => {
                self.game.restart();
                if let Some(n) = &mut self.game.network {
                    n.state = 2;
                }
                step.new_game = true;
                self.screen = Screen::MainMenu;
                self.before = Screen::MainMenu;
                self.todo.push_back(Op::Tail);
                false
            }
            // 0x37BE6: nothing of their own.
            Screen::Quit | Screen::Mission => {
                self.todo.push_back(Op::Tail);
                false
            }
            // Those with loops of their own: 0x37B29, 0x37BBF, 0x37BB1,
            // 0x37BF1, 0x37BB8, 0x37B93, 0x37B1B.
            Screen::Map
            | Screen::Brief
            | Screen::Team
            | Screen::Research
            | Screen::Debrief
            | Screen::LoadSave
            | Screen::Configure => {
                self.todo.push_back(Op::Pass);
                if self.screen == Screen::Debrief {
                    // It waits till the mouse's buttons are up (0x19010).
                    if self.input.held || self.input.right_held {
                        return Ok(true);
                    }
                    let keys = &mut self.input.keys;
                    (keys[key::ESCAPE], keys[key::ENTER]) = (false, false);
                }
                // (Configure company alone takes a click noted on its way in.)
                if self.screen != Screen::Configure {
                    self.input.clear();
                }
                self.room = Some(self.open()?);
                false
            }
            Screen::Multiplayer => {
                self.left = Some(Leave::Network);
                step.leave = self.left;
                true
            }
        })
    }

    /// Whose words are said.
    fn tongue(&self) -> Tongue {
        Tongue {
            language: self.setup.language,
            revolt: self.game.edition().revolt(),
        }
    }

    /// What the screens draw with.
    fn pen(&mut self) -> Pen<'_> {
        let lang = self.tongue();
        Pen {
            page: &mut self.page,
            sprites: &self.sprites,
            lang,
            mouse: self.input.mouse,
        }
    }

    /// The screen come into, with the files it has loaded.
    fn open(&mut self) -> Result<Room, Error> {
        let lang = self.tongue();
        let load = |name: &str| syn_formats::load(&self.setup.dir, name);
        let (game, input) = (&mut self.game, &mut self.input);
        let pen = &mut Pen {
            page: &mut self.page,
            sprites: &self.sprites,
            lang,
            mouse: input.mouse,
        };
        Ok(match self.screen {
            Screen::Map => {
                let (masks, signs) = (load("MMAPBLK.DAT")?, load("MMINLOGO.DAT")?);
                Room::Map(Map::new(masks, signs, pen.page, game)?)
            }
            // It reads the mission and its map for the little map it shows.
            Screen::Brief => {
                let mission = load(&format!("GAME{:02}.DAT", game.mission))?;
                let (kinds, signs) = (load("COL01.DAT")?, load("MLOGOS.DAT")?);
                let words = std::mem::take(&mut self.words);
                let map = |name: &str| Ok(load(name)?);
                Room::Brief(Box::new(Brief::new(
                    words, &mission, map, kinds, signs, pen, game,
                )?))
            }
            Screen::Team => {
                let (signs, hands) = (load("MLOGOS.DAT")?, game.hands(self.seat));
                Room::Team(Team::new(signs, pen, game, hands))
            }
            Screen::Research => Room::Research(Lab::new(load("MLOGOS.DAT")?, pen)),
            Screen::LoadSave => Room::Saves(Saves::new(self.setup.saves.clone(), pen, game, input)),
            Screen::Configure => {
                let (signs, picture) = (load("MLOGOS.DAT")?, load("MCONSCR.DAT")?);
                Room::Configure(Configure::new(signs, &picture, pen, game, input))
            }
            _ => Room::Debrief(Debrief::new(load("MLOGOS.DAT")?, pen, game)),
        })
    }

    /// A pass of the loop of the screen the program is in (0x27E48, 0x11079,
    /// 0x1FD31, 0x35D22, 0x197A0, 0x26FA4, 0x177A9). True: the step is done.
    fn in_room(&mut self, clock: Clock, step: &mut Step) -> Result<bool, Error> {
        // Three of them have neither calendar nor wait.
        let mut day = false;
        let calendar = !matches!(
            self.screen,
            Screen::Debrief | Screen::LoadSave | Screen::Configure
        );
        if calendar {
            let Some(gone) = self.calendar(clock) else {
                self.todo.push_back(Op::Pass);
                // (Under the lobby no pass is to come.)
                step.waits = !self.held;
                return Ok(true);
            };
            day = gone;
        }
        let lang = self.tongue();
        let Some(room) = self.room.as_mut() else {
            return Ok(false);
        };
        let (game, input) = (&mut self.game, &mut self.input);
        let pen = &mut Pen {
            page: &mut self.page,
            sprites: &self.sprites,
            lang,
            mouse: input.mouse,
        };
        if let Room::Team(team) = room {
            team.hand(game.hands(self.seat));
        }
        if calendar {
            self.last_pass = Some(Box::new(Before {
                page: pen.page.clone(),
                room: room.clone(),
                game: game.clone(),
                input: input.clone(),
                day,
            }));
        }
        let left = room.pass(pen, game, input, day, &mut step.trouble)?;
        let deals = room.deals();
        if self.round == Round::Hand {
            self.deals.extend(deals);
        }
        step.show = true;
        self.pointed = true;
        let Some(Left { to, at_once }) = left else {
            self.todo.push_back(Op::Pass);
            return Ok(true);
        };
        if to == Screen::Mission && matches!(self.round, Round::Alone | Round::Match) {
            self.game.set_out();
        }
        self.last_pass = None;
        if at_once {
            self.pace = 0;
        }
        // The way out with sample 2, and its last picture kept — but for the
        // map's (0x37B3B), after which the briefing's words are read.
        self.todo
            .extend([Op::Sample(2), Op::Film(room.way_out(), false, false)]);
        // AR 0x39160, AR 0x391C8: a network game's screens lead round to the team's.
        let to = match to {
            Screen::Map if self.round == Round::Match => Screen::Team,
            to => to,
        };
        let gone = match (self.round, to) {
            (Round::Hand, Screen::Map | Screen::Brief | Screen::Team | Screen::Research) => None,
            (Round::Hand | Round::Host, Screen::Mission) => Some(Leave::Chosen),
            (Round::Guest | Round::Hand, _)
            | (Round::Match, Screen::Mission | Screen::MainMenu) => Some(Leave::Lobby),
            _ => None,
        };
        if let Some(leave) = gone {
            self.todo.push_back(Op::Gone(leave));
            self.room = None;
            self.input.click = false;
            return Ok(true);
        }
        match room {
            Room::Map(_) if to == Screen::Brief => self.todo.push_back(Op::BriefWords),
            Room::Map(_) => {}
            _ => self.todo.push_back(Op::Keep),
        }
        self.todo.push_back(Op::Tail);
        (self.room, self.screen) = (None, to);
        self.input.click = false;
        Ok(true)
    }

    /// 0x18810 as the screens call it, with 0xFC0 passes to the day: its
    /// keys and its wait (`syn_engine::pace`), the calendar. `None` while it
    /// waits; else whether a day went by.
    ///
    /// The map (0x27E7B), the briefing (0x1109A) and the team (0x1FD53) all
    /// take note of the end of research (0x36190) on a day gone by, which
    /// is here; the research screen itself does at every pass.
    ///
    /// In a network game only the date goes on, and research; in another's campaign nothing.
    fn calendar(&mut self, clock: Clock) -> Option<bool> {
        if self.held
            || !self
                .limiter
                .through(&self.input.keys, clock.ticks, &mut self.game.switches)
        {
            return None;
        }
        let c = &mut self.game.calendar;
        let day = match self.round {
            Round::Hand => false,
            Round::Match => c.pass_network(0xFC0),
            _ => c.pass(&mut self.game.rng, 0xFC0),
        };
        if (day || self.screen == Screen::Research) && c.research.state == state::ENDED {
            c.research.note_end();
        }
        Some(day)
    }

    /// What there is of the main menu.
    fn lines(&self) -> main_menu::Lines {
        main_menu::Lines {
            revolt: self.game.edition().revolt(),
            others: self.others,
        }
    }

    /// 0x37A42: the main menu's function keys.
    fn function_keys(&mut self) {
        if let Some(to) = main_menu::key(self.input.key, self.lines()) {
            self.screen = to;
            self.leave_menu();
        }
    }

    /// The main menu's way out, before whatever else is to be done.
    fn leave_menu(&mut self) {
        let out = match self.game.edition() {
            Edition::Syndicate => OUT,
            Edition::Revolt => REVOLT_OUT,
        };
        for op in [
            Op::Restore,
            Op::Keep,
            Op::Film(out, false, false),
            Op::Sample(2),
        ] {
            self.todo.push_front(op);
        }
    }

    /// 0x37AE2 on: the new screen entered.
    fn tail(&mut self) {
        self.todo.push_front(Op::Finish);
        if self.screen != Screen::Mission
            && self.before != self.screen
            && self.screen != Screen::Quit
        {
            self.todo.push_front(Op::Enter(self.screen));
        }
    }

    /// 0x37C08: the pace as it was, the pointer, the page shown.
    fn finish(&mut self, step: &mut Step) {
        self.pace = 5;
        if self.screen != Screen::Mission {
            self.pen().pointer();
        }
        self.pointed = self.screen != Screen::Mission;
        step.show = true;
        self.todo.push_back(Op::Pass);
    }

    /// 0x37C36: the words the screens are left with, and the page shown.
    fn leave(&mut self, step: &mut Step) {
        let quit = self.screen == Screen::Quit;
        let words = if quit { LOGGING_OUT } else { LOADING }[self.tongue()];
        self.pen().centred(words, (0, 0xBE), 0x280, 0x10, LEAVING);
        self.left = Some(if quit { Leave::Quit } else { Leave::Mission });
        step.show = true;
        step.leave = self.left;
    }
}
