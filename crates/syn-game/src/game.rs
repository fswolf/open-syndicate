//! The game that goes on in the window: the screens between missions
//! (`syn-menu`) and the missions (`syn-mission`) by turns, as MAIN.EXE's
//! outermost loop has them (0x101EC), with their sounds. With others it goes
//! another round (`network`).

mod held;
mod leaving;
mod network;
mod party;
mod slide;
mod together;

use crate::intro::Show;
use anyhow::{Context, Result};
use held::Down;
use leaving::{hand_over, ESCAPE, F10};
use std::{
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use syn_engine::{
    command::Button,
    glow::{lit, Light},
    pace::LOOKS,
    view, Edition,
};
use syn_formats::{
    image::{Indexed, Palette},
    sound::SampleBank,
};
use syn_menu::film::Cue;
use syn_menu::{Campaign, Clock, Entry, Language, Leave, Menu, Round, Screen, Setup};
use syn_mission::{Files, Mission, Out, Quiet, Sound};
use syn_shell::ask::Ask;
use syn_shell::audio::{self, Audio};
use syn_shell::cursor::Shape;
use syn_shell::scale;
use syn_shell::settings::{self, saves_dir, Filter, Hidden, Pointer, Settings};

/// The screens' picture; what their code reckons in is twice that.
const PAGE: (usize, usize) = (320, 200);

/// A mission's picture in the light on it. It has 16 colours, so each in each light is worked
/// out once.
fn glowing(colours: &[[u8; 3]; 256], dots: &[u8], light: &Light) -> Vec<u32> {
    let all: Vec<u32> = colours[..16]
        .iter()
        .flat_map(|&c| (0..=255).map(move |light| lit(Game::colour(c), light)))
        .collect();
    let lit = dots.iter().zip(&light.dots);
    lit.map(|(&c, &light)| all[(c as usize & 15) << 8 | light as usize])
        .collect()
}

/// The time of day as the original reads it (DOS function 0x2C), in
/// hundredths of a second within the minute. DOS has it from a clock that
/// ticks 1193180 / 65536 times a second, so it moves in steps of 5 or 6
/// hundredths — which is what makes a frame of an animation at a pace of
/// 5 last one tick. The day here begins when the program does.
fn clock(since: Duration) -> Clock {
    Clock {
        hundredths: dos_time(since),
        // The program's own timer: the same clock divided by 16384.
        ticks: (since.as_nanos() * 1_193_182 / 16_384 / 1_000_000_000) as u32,
    }
}

fn dos_time(since: Duration) -> u16 {
    let ticks = since.as_nanos() * 1_193_180 / 65_536 / 1_000_000_000;
    let hundredths = ticks * 65_536 * 100 / 1_193_180;
    (hundredths % 6000) as u16
}

/// What a screen is called in the notice.
fn name(screen: Screen) -> &'static str {
    match screen {
        Screen::MainMenu => "The main menu",
        Screen::Configure => "Configure company",
        Screen::Map => "The world map (begin mission)",
        Screen::LoadSave => "Load and save game",
        Screen::Multiplayer => "The multiplayer game",
        Screen::Restart => "Restart game",
        Screen::Quit => "Quit",
        Screen::Team => "The team",
        Screen::Debrief => "The debriefing",
        Screen::Brief => "The briefing",
        Screen::Mission => "The mission",
        Screen::Research => "Research",
    }
}

/// The one of the two games that is not on.
struct Other {
    files: Rc<Files>,
    /// Where it was left, if it has been played since the program began.
    game: Option<Campaign>,
}

/// The game that is on, as the settings have it.
fn chosen(s: &Settings) -> Edition {
    match s.campaign {
        settings::Campaign::Syndicate => Edition::Syndicate,
        settings::Campaign::Revolt => Edition::Revolt,
    }
}

/// The language the settings have.
fn spoken(s: &Settings) -> Language {
    match s.language {
        settings::Language::English => Language::English,
        settings::Language::French => Language::French,
        settings::Language::Italian => Language::Italian,
        settings::Language::German => Language::German,
        settings::Language::Spanish => Language::Spanish,
    }
}

/// The screens' setup for a game. *American Revolt* keeps its saved games
/// apart, as the original does (c:/synd/save2).
fn setup(files: &Files, language: Language, sound: bool) -> Setup {
    let saves = saves_dir().map(|dir| match files.edition {
        Edition::Syndicate => dir,
        Edition::Revolt => dir.join("american-revolt"),
    });
    Setup {
        dir: files.dir.clone(),
        saves,
        language,
        sound,
    }
}

pub struct Game {
    files: Rc<Files>,
    /// The other game, if its files are there.
    other: Option<Other>,
    menu: Menu,
    /// The film before the title, while it plays; all else then waits.
    intro: Option<Show>,
    /// The mission, while one is on; the screens then wait.
    mission: Option<Mission>,
    /// "LOADING GAME" is on the page: the mission is next.
    loading: bool,
    /// The byte at 0x55590: how the screens are come into next, if a
    /// mission is dropped with F10.
    way_in: Entry,
    /// The colours of the last mission (0x55378).
    colours: Palette,
    /// Playing with others.
    network: Option<Box<network::Net>>,
    /// The first game's company for that, which no saved game has a place for:
    /// kept as long as the program runs.
    company: Option<syn_menu::Network>,
    pub audio: Option<Audio>,
    pub settings: Settings,
    began: Instant,
    /// The picture as colours, for the window, and its size.
    pub picture: Vec<u32>,
    pub size: (usize, usize),
    /// How many of the picture's dots are one of `size`, each way.
    detail: usize,
    /// The loop stopped at a screen that is not ported, or by an error.
    pub notice: Option<String>,
    /// The original is back in DOS.
    pub quit: bool,
    /// The keys that are down for the game (`held`).
    down: Vec<Down>,
    /// The timer at the last turn.
    ticks: u32,
    /// The mouse's buttons (left, right) that are down.
    held: (bool, bool),
    /// Whether the mission is to be left is being asked.
    leaving: Option<Ask>,
    /// Where the mouse is, and whether it has moved since the picture was
    /// made.
    mouse: (u16, u16),
    moved: bool,
    slide: slide::Slide,
}

impl Game {
    pub fn new(dir: PathBuf) -> Result<Game> {
        let settings = Settings::load();
        let files = Rc::new(Files::load(&dir).context("a mission's files")?);
        // The data disk's, if they are about.
        let other = syn_formats::revolt_dir(&dir).and_then(|dir| {
            let files = Files::load_of(&dir, Edition::Revolt);
            let files = files.map_err(|e| eprintln!("no American Revolt: {}: {e}", dir.display()));
            Some(Other {
                files: Rc::new(files.ok()?),
                game: None,
            })
        });
        // Without the files, or a device, there is no sound.
        let audio = match (&files.samples, SampleBank::load(&dir, "SOUND-1")) {
            (Ok(mission), Ok(screens)) => {
                let mut a = Audio::new(mission, audio::music_files(&dir, "SYNGAME.XMI"));
                a.screens_bank(&screens);
                // 0x2797B: the music's driver started, once.
                match (&a.silent, a.begin()) {
                    (Some(why), _) => eprintln!("no sound: {why}"),
                    (None, Err(why)) => eprintln!("no music: {why}"),
                    _ => {}
                }
                a.set_gains(audio::Gains::of(&settings));
                Some(a)
            }
            (Err(e), _) => {
                eprintln!("no sound: {e}");
                None
            }
            (_, Err(e)) => {
                eprintln!("no sound: {e}");
                None
            }
        };
        let sound = audio.as_ref().is_some_and(|a| a.silent.is_none());
        let language = spoken(&settings);
        // MAIN.EXE runs INTRO.EXE and only looks at its own files after:
        // without the film's the game begins at its title.
        let intro = settings
            .intro
            .then(|| Show::new(&dir, language, audio.as_ref()))
            .and_then(|show| show.map_err(|e| eprintln!("no intro: {e:#}")).ok());
        let setup = setup(&files, language, sound);
        let menu =
            Menu::new(setup, Entry::Title, Campaign::start()).context("the screens' sprites")?;
        let mut game = Game {
            other,
            colours: files.palette(1).context("a mission's colours")?,
            files,
            menu,
            intro,
            mission: None,
            loading: false,
            way_in: Entry::Title,
            network: None,
            company: None,
            audio,
            settings,
            began: Instant::now(),
            picture: vec![0; PAGE.0 * PAGE.1],
            size: PAGE,
            detail: 1,
            notice: None,
            quit: false,
            down: Vec::new(),
            ticks: 0,
            held: (false, false),
            leaving: None,
            mouse: (0, 0),
            moved: false,
            slide: slide::Slide::default(),
        };
        game.menu.others = true;
        game.change();
        Ok(game)
    }

    /// Are there two games to choose from?
    pub fn both(&self) -> bool {
        self.other.is_some()
    }

    /// The other game put on, if it is the one chosen and no mission is on:
    /// its MAIN.EXE started, at the title — but in the game it was left in,
    /// should it have been on before.
    fn change(&mut self) {
        let wanted = chosen(&self.settings);
        let busy = self.mission.is_some() || self.loading || self.network.is_some();
        if wanted == self.files.edition || busy {
            return;
        }
        let Some(other) = &mut self.other else {
            return;
        };
        let was = &self.menu.setup;
        let setup = setup(&other.files, was.language, was.sound);
        let game = other.game.take();
        let game = game.unwrap_or_else(|| Campaign::start_of(wanted));
        let menu = Menu::new(setup, Entry::Title, game.clone());
        let (mut menu, colours) = match (menu, other.files.palette(1)) {
            (Ok(menu), Ok(colours)) => (menu, colours),
            (menu, colours) => {
                let why = menu.err().map(|e| e.to_string());
                let why = why.or(colours.err().map(|e| e.to_string()));
                eprintln!("the other game does not start: {}", why.unwrap_or_default());
                other.game = Some(game);
                return;
            }
        };
        self.down.retain(|k| !k.up);
        let keys: Vec<u8> = self.down.iter().map(|k| k.byte).collect();
        menu.hold(&keys, self.held.0, self.held.1);
        menu.others = true;
        self.company = None;
        (self.colours, self.way_in, self.notice) = (colours, Entry::Title, None);
        let before = std::mem::replace(&mut self.menu, menu);
        other.game = Some(before.game);
        std::mem::swap(&mut self.files, &mut other.files);
        if let (Some(a), Ok(samples)) = (&mut self.audio, &self.files.samples) {
            if self.intro.is_none() {
                a.silence();
                a.tune(-1);
            }
            a.mission_bank(samples);
        }
    }

    pub fn in_mission(&self) -> bool {
        self.mission.is_some()
    }

    /// The last places of the picture a mouse can be at, in its pixels.
    pub fn edge(&self) -> (u16, u16) {
        match self.size {
            PAGE => (PAGE.0 as u16 - 1, PAGE.1 as u16 - 1),
            _ => view::EDGE,
        }
    }

    /// A pixel of the picture in the 640 x 400 all the original's code
    /// reckons in, which the mission's picture has and the screens' halves.
    /// (Between the two the last picture stays a moment longer than what it
    /// was of.)
    fn reckoned(&self, at: (u16, u16)) -> (u16, u16) {
        match self.size {
            PAGE => (2 * at.0, 2 * at.1),
            _ => at,
        }
    }

    /// 6 bits of each colour made 8, as a VGA card's are.
    fn colour(c: [u8; 3]) -> u32 {
        let wide = |v: u8| ((v as u32 & 0x3F) << 2) | ((v as u32 & 0x3F) >> 4);
        wide(c[0]) << 16 | wide(c[1]) << 8 | wide(c[2])
    }

    /// The pointer for the system to show, in the picture's pixels: none
    /// where the original has none.
    pub fn pointer(&self) -> Option<Shape> {
        if self.intro.is_some() {
            return None;
        }
        if let Some(m) = &self.mission {
            let pixels = m.pointer();
            // As much as they and the mouse's own place take.
            let span = |of: fn(&(i32, i32, u8)) -> i32| {
                let all = || pixels.iter().map(of).chain([0]);
                (all().min().unwrap_or(0), all().max().unwrap_or(0))
            };
            let ((x0, x1), (y0, y1)) = (span(|p| p.0), span(|p| p.1));
            let (width, height) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
            let mut shape = Shape {
                width,
                height,
                at: (-x0 as usize, -y0 as usize),
                pixels: vec![None; width * height],
            };
            for (x, y, c) in pixels {
                let at = (y - y0) as usize * width + (x - x0) as usize;
                shape.pixels[at] = Some(Game::colour(self.colours.0[c as usize]));
            }
            return m.lit().then_some(shape);
        }
        let (s, colours) = (self.menu.pointer()?, &self.menu.page.palette);
        let pixel = |(&c, &there): (&u8, &bool)| there.then(|| Game::colour(colours[c as usize]));
        Some(Shape {
            width: s.width,
            height: s.height,
            at: (0, 0),
            pixels: s.pixels.iter().zip(&s.opaque).map(pixel).collect(),
        })
    }

    /// The picture as it stands put into colours.
    fn paint(&mut self) {
        self.moved = false;
        let black = [[0u8; 3]; 256];
        let picture = self.mission_picture();
        let painted = |colours: &[[u8; 3]; 256], dots: &[u8]| -> Vec<u32> {
            let lut = colours.map(Game::colour);
            dots.iter().map(|&c| lut[c as usize]).collect()
        };
        (self.size, self.detail) = (PAGE, 1);
        self.picture = match self.mission.as_ref().zip(picture) {
            Some((m, picture)) => {
                self.size = syn_mission::GAME;
                let colours = if m.lit() { &self.colours.0 } else { &black };
                let (picture, light) = picture;
                let mut out = match light.filter(|_| m.lit()) {
                    Some(light) => glowing(colours, &picture.pixels, &light),
                    None => painted(colours, &picture.pixels),
                };
                if self.settings.pointer == Pointer::Picture {
                    let pointed = painted(colours, &m.pointed(picture).pixels);
                    m.pointer_at().for_each(|at| out[at] = pointed[at]);
                }
                out
            }
            None => {
                let page = match &self.intro {
                    Some(show) => &show.film.page,
                    None => &self.menu.page,
                };
                match (self.settings.clear_font, self.settings.filter) {
                    (false, _) => painted(&page.palette, &page.shown),
                    // The letters over what is behind them, that being made smooth first by a
                    // filter that would have.
                    (true, Filter::Scale2x | Filter::Scale3x) => {
                        self.detail = 2;
                        let ground = painted(&page.palette, page.shown.ground());
                        let mut out = scale::epx(&ground, PAGE.0, PAGE.1, 2);
                        for (at, c) in page.shown.letters() {
                            out[at] = Game::colour(page.palette[c as usize]);
                        }
                        out
                    }
                    (true, _) => {
                        self.detail = 2;
                        painted(&page.palette, &page.shown.clear())
                    }
                }
            }
        };
    }

    /// How many dots the picture has each way: in the clear font the screens', which are
    /// `size` for the mouse, have twice as many.
    pub fn dots(&self) -> (usize, usize) {
        (self.size.0 * self.detail, self.size.1 * self.detail)
    }

    /// The settings were changed: what of them can be seen is.
    pub fn look_again(&mut self) {
        self.paint();
    }

    /// A turn of whichever loop is on. True when there is something new to
    /// draw.
    pub fn turn(&mut self) -> bool {
        let now = self.began.elapsed();
        self.turn_of(clock(now), now)
    }

    /// The same by the clock alone, which is not as fine.
    #[cfg(test)]
    fn turn_at(&mut self, clock: Clock) -> bool {
        self.turn_of(clock, slide::counts(clock.ticks))
    }

    fn turn_of(&mut self, clock: Clock, now: Duration) -> bool {
        self.slide.now = now;
        if self.notice.is_some() || self.quit {
            return false;
        }
        self.ticks = clock.ticks;
        let settled = self.settle_leaving();
        if self.leaving.is_some() && !self.networked() {
            // Alone, the mission stands still while it is asked.
            return false;
        }
        self.change();
        if let Err(why) = self.menu.speak(spoken(&self.settings)) {
            self.notice = Some(format!("The language does not change: {why}."));
        }
        self.come_up();
        (self.menu.round, self.menu.held) = (self.round(), self.held_up());
        let told = self.network_turn(clock);
        let drawn = if self.intro.is_some() {
            self.intro_turn(clock)
        } else if self.mission.is_some() {
            self.mission_turn(clock)
        } else if std::mem::take(&mut self.loading) {
            self.go(clock)
        } else {
            self.menu_turn(clock)
        };
        drawn | told | settled || self.follow()
    }

    /// The mouse has moved and no pass has drawn since: what of the picture
    /// goes with it drawn again.
    fn follow(&mut self) -> bool {
        if self.slide() {
            return true;
        }
        if !std::mem::take(&mut self.moved) || self.intro.is_some() {
            return false;
        }
        let again = match (&self.mission, self.settings.pointer) {
            (Some(_), pointer) => pointer == Pointer::Picture,
            (None, Pointer::System) => self.menu.look(),
            (None, Pointer::Picture) => false,
        };
        if again {
            self.paint();
        }
        again
    }

    fn intro_turn(&mut self, clock: Clock) -> bool {
        self.looked(LOOKS);
        let Some(show) = &mut self.intro else {
            return false;
        };
        match show.step(clock, self.audio.as_ref()) {
            Ok(step) if !step.over => {
                if step.show {
                    self.paint();
                }
                return step.show;
            }
            Ok(_) => {}
            Err(e) => eprintln!("the intro stopped: {e:#}"),
        }
        // INTRO.EXE shuts its drivers down as it ends; MAIN.EXE then starts
        // its own.
        self.intro = None;
        if let Some(Err(why)) = self.audio.as_ref().map(Audio::begin) {
            eprintln!("no music: {why}");
        }
        self.menu_turn(clock)
    }

    fn menu_turn(&mut self, clock: Clock) -> bool {
        self.menu.page.pointer = self.settings.pointer == Pointer::Picture;
        let step = match self.menu.step(clock) {
            Ok(step) => step,
            Err(e) => {
                self.notice = Some(format!("The screens stopped: {e}."));
                return true;
            }
        };
        if !step.waits {
            self.looked(LOOKS);
        }
        let on = self.menu.game.switches;
        for cue in &step.cues {
            match (cue, &self.audio) {
                // 0x38830 looks at the samples' switch, 0x3B8A0 at the
                // tunes' (F1 and F2 on the map).
                (Cue::Sample(n), Some(a)) if on.samples => a.start_screens(*n),
                (Cue::Tune(n), Some(a)) => {
                    a.tune(if on.music { *n } else { -1 });
                }
                _ => {}
            }
        }
        if let Some(screen) = step.stopped {
            self.notice = Some(format!("{} is not ported yet.", name(screen)));
        }
        if step.trouble.is_some() {
            self.notice = step.trouble;
        }
        self.quit = step.leave == Some(Leave::Quit);
        self.loading = step.leave == Some(Leave::Mission);
        match step.leave {
            Some(Leave::Network) => self.enter_network(),
            Some(Leave::Lobby) => self.open_lobby(),
            Some(Leave::Alone) => self.leave_network(),
            _ => {}
        }
        if step.show {
            self.paint();
        }
        step.show || self.notice.is_some()
    }

    /// 0x101F9 to the first pass: the mission begun.
    fn go(&mut self, clock: Clock) -> bool {
        let game = &self.menu.game;
        let number = game.mission;
        let (start, calendar, players) = game.into_mission();
        let cheat = game.cheat;
        let files = self.files.clone();
        let begun = files.colours(number).and_then(|colours| {
            let calendar = Some(calendar);
            let mission = Mission::begin(files, number, &start, calendar, players, clock.ticks)?;
            Ok((colours, mission))
        });
        match begun {
            Ok((colours, mut m)) => {
                if let Some(c) = colours {
                    self.colours = c;
                }
                m.world.sounds.music_device = self.menu.setup.sound;
                m.cheat = cheat;
                self.another_loop();
                hand_over(&self.down, &mut m);
                (m.ui.left_held, m.ui.right_held) = self.held;
                self.mission = Some(m);
                self.paint();
            }
            Err(e) => self.notice = Some(format!("Mission {number} does not start: {e}.")),
        }
        true
    }

    fn mission_turn(&mut self, clock: Clock) -> bool {
        let Some(m) = self.mission.as_mut() else {
            return false;
        };
        m.show_hidden = self.settings.hidden == Hidden::Shown;
        m.clear_font = self.settings.clear_font;
        m.lights = self.settings.glow;
        m.world.words.language = self.menu.setup.language;
        let step = if self.network.is_some() {
            self.network_step(clock)
        } else {
            let mut quiet = Quiet;
            let sound: &mut dyn Sound = match self.audio.as_mut() {
                Some(a) => a,
                None => &mut quiet,
            };
            m.step(clock.ticks, sound)
        };
        self.looked(step.looked);
        if let Some(why) = step.music_lost {
            eprintln!("music stopped: {why}");
        }
        if let Some(out) = step.out {
            match self.network.is_some() {
                true => self.network_home(out),
                false => self.home(out),
            }
            return true;
        }
        if step.drawn {
            self.slide.pass = self.slide.now;
            self.paint();
        }
        step.drawn
    }

    /// 0x102E9 to the screens again: the debriefing's reckoning, then the
    /// way in for how the mission ended.
    fn home(&mut self, out: Out) {
        let Some(mut m) = self.mission.take() else {
            return;
        };
        // 0x24FE0: the sample stopped.
        if let Some(a) = &self.audio {
            a.silence();
        }
        let mut game = self.menu.game.clone();
        let switches = m.switches();
        let outcome = m.world.ending.flags;
        game.from_mission(&mut m.world, switches, out == Out::Dropped);
        let entry = match out {
            Out::Over => Entry::Mission { outcome },
            Out::Dropped => self.way_in,
        };
        self.come_in(entry, game);
        if out == Out::Over {
            // (With the game over the byte is made 0.)
            self.way_in = match self.menu.screen() {
                Screen::Debrief => Entry::Dropped,
                _ => Entry::Menu,
            };
        }
    }

    fn come_in(&mut self, entry: Entry, game: Campaign) {
        match Menu::new(self.menu.setup.clone(), entry, game) {
            Ok(mut menu) => {
                self.another_loop();
                let keys: Vec<u8> = self.down.iter().map(|k| k.byte).collect();
                menu.hold(&keys, self.held.0, self.held.1);
                (menu.others, menu.round) = (true, self.round());
                self.menu = menu;
                self.notice = None;
            }
            Err(e) => self.notice = Some(format!("The screens stopped: {e}.")),
        }
    }

    /// From the notice back to the main menu: the screens come into
    /// afresh, the way the original comes into them by MSCRENUP.DAT.
    pub fn back(&mut self) {
        let game = self.menu.game.clone();
        self.come_in(Entry::Back, game);
    }

    /// The mouse is at a pixel of the picture.
    pub fn moved(&mut self, at: (u16, u16)) {
        if self.leaving.is_some() {
            return;
        }
        let at = self.reckoned(at);
        self.moved |= at != std::mem::replace(&mut self.mouse, at);
        match &mut self.mission {
            Some(m) => m.mouse = at,
            None => self.menu.moved(at),
        }
    }

    /// (Under the lobby or a question nothing goes down; what went down before it was there
    /// comes up.)
    pub fn button(&mut self, b: Button, down: bool, at: (u16, u16)) {
        if down && self.covered() {
            return;
        }
        match b {
            Button::Left => self.held.0 = down,
            Button::Right => self.held.1 = down,
        }
        if let Some(show) = &mut self.intro {
            if b == Button::Left && down {
                show.film.stop();
            }
            return;
        }
        let at = self.reckoned(at);
        match (&mut self.mission, b, down) {
            (Some(m), b, true) => m.press(b, at),
            (Some(m), b, false) => m.release(b),
            (None, Button::Left, true) => self.menu.press(at),
            (None, Button::Left, false) => self.menu.release(),
            (None, Button::Right, true) => self.menu.press_right(at),
            (None, Button::Right, false) => self.menu.release_right(),
        }
    }

    /// A key went down (or is held, and the keyboard says so again) or
    /// came up. (The lobby: as with the mouse's buttons.)
    pub fn key(&mut self, byte: u8, down: bool) {
        if down && (self.covered() || byte == F10 && !self.settings.quick_exit) {
            return;
        }
        if down && byte == ESCAPE && self.may_ask() {
            return self.ask_leaving();
        }
        self.press_key(byte, down);
    }

    /// Whether something else has the keys and the mouse.
    fn covered(&self) -> bool {
        self.lobby().is_some() || self.leaving.is_some()
    }

    /// The letter of a key that went down, after its byte: 0 for a key that
    /// has none.
    pub fn letter(&mut self, letter: u8) {
        if self.mission.is_none() && self.intro.is_none() {
            self.menu.letter(letter);
        }
    }

    /// The keyboard's byte to whichever loop is on.
    fn send(&mut self, byte: u8) {
        if let Some(show) = &mut self.intro {
            if byte < 0x80 {
                show.film.stop();
            }
            return;
        }
        match &mut self.mission {
            Some(m) => m.key(byte),
            None => self.menu.key(byte),
        }
    }

    /// The window no longer has the keyboard or the mouse: what is held
    /// would never be seen to come up.
    pub fn let_go(&mut self) {
        self.button(Button::Left, false, (0, 0));
        self.button(Button::Right, false, (0, 0));
        self.all_up();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn_shell::options::Key;

    /// The game on a clock of its own: 6 hundredths and 7 counts a turn.
    pub(super) struct Run {
        pub game: Game,
        pub now: Clock,
    }

    impl Run {
        pub fn new() -> Option<Run> {
            let mut game = Game::new(syn_formats::data_dir_for_tests()?).unwrap();
            // No sounds, whatever the machine has.
            (game.audio, game.menu.setup.sound) = (None, false);
            game.intro = None;
            let now = Clock::default();
            Some(Run { game, now })
        }
        pub fn turns(&mut self, n: usize) {
            for _ in 0..n {
                self.now.hundredths = (self.now.hundredths + 6) % 6000;
                self.now.ticks += 7;
                self.game.turn_at(self.now);
            }
        }
        /// A key pressed for a turn, and time for the screen it leads to.
        pub fn key(&mut self, byte: u8) {
            self.game.key(byte, true);
            self.turns(1);
            self.game.key(byte, false);
            for _ in 0..150 {
                if self.game.in_mission() {
                    break;
                }
                self.turns(1);
            }
        }
        pub fn until_mission(&mut self) {
            for byte in [0x3C, 0x1C, 0x1C, 0x1C] {
                assert!(!self.game.in_mission());
                self.key(byte);
            }
            assert!(self.game.in_mission(), "{:?}", self.game.notice);
        }
    }

    #[test]
    fn a_mission_is_gone_to_and_come_back_from() {
        let Some(mut run) = Run::new() else {
            return;
        };
        // The title, a key; F2, and Enter through the map, the briefing
        // and the team.
        run.turns(400);
        run.key(0x39);
        run.until_mission();
        assert_eq!(
            (run.game.size, run.game.notice.is_some()),
            ((640, 400), false)
        );
        let mission = run.game.mission.as_mut().unwrap();
        assert_eq!((mission.number, mission.world.team().count()), (1, 4));
        // Its one objective met by hand: the mission is done, its count is
        // kept, and Space ends it once it is up.
        let day = |g: &Game| {
            let c = &g.menu.game.calendar;
            (c.day, c.count)
        };
        mission.world.ending.flags |= 2;
        run.game.key(0x39, true);
        run.turns(5);
        assert!(run.game.in_mission());
        let count = |m: &Mission| m.world.calendar.as_ref().unwrap().count;
        let counted = count(run.game.mission.as_ref().unwrap());
        run.game.key(0x39, false);
        run.turns(2);
        assert!(!run.game.in_mission());
        // Territory 9 is the player's.
        let t = run.game.menu.game.calendar.territories[9];
        assert_eq!((t.owner, t.mood, day(&run.game)), (0, 0, (1, counted)));
        // The debriefing, where the day is the screens' again; and ACCEPT
        // on to the map.
        run.turns(400);
        assert_eq!(run.game.menu.screen(), Screen::Debrief);
        assert_eq!((day(&run.game), run.game.size), ((1, 4 * counted), PAGE));
        run.key(0x1C);
        assert_eq!(
            (run.game.menu.screen(), &run.game.notice),
            (Screen::Map, &None)
        );
    }

    #[test]
    fn the_language_of_the_settings_is_spoken_everywhere() {
        let Some(mut run) = Run::new() else {
            return;
        };
        run.game.settings.language = settings::Language::English;
        run.turns(400);
        run.key(0x39);
        let english = run.game.menu.page.shown.clone();
        run.game.settings.language = settings::Language::Italian;
        run.turns(3);
        assert_eq!(run.game.menu.setup.language, Language::Italian);
        assert!(run.game.menu.page.shown != english);
        // And in a mission, where it can be changed too.
        run.until_mission();
        run.turns(10);
        let aim = |run: &Run| run.game.mission.as_ref().unwrap().world.words.aim;
        assert_eq!(&aim(&run), b"     UCCIDI     ");
        run.game.settings.language = settings::Language::French;
        run.turns(10);
        assert_eq!(&aim(&run), b"   ASSASSINER   ");
        run.game.settings.language = settings::Language::German;
        run.turns(10);
        assert_eq!(&aim(&run), b"  AUSSCHALTEN   ");
        run.game.settings.language = settings::Language::Spanish;
        run.turns(10);
        assert_eq!(&aim(&run), b"    ASESINAR    ");
        assert!(run.game.notice.is_none());
    }

    #[test]
    fn a_mission_is_left_with_escape_or_dropped_with_f10() {
        let Some(mut run) = Run::new() else {
            return;
        };
        run.turns(400);
        run.key(0x39);
        run.until_mission();
        // F10 is no key of the game's, but by the settings.
        run.turns(20);
        run.game.key(F10, true);
        run.turns(4);
        assert!(run.game.in_mission() && run.game.asking().is_none());
        // Allowed by them while it is down, it is not down for the game.
        run.game.settings.quick_exit = true;
        run.turns(4);
        run.game.key(F10, false);
        assert!(run.game.in_mission());
        // F10 in the first mission: the program's start again, by its
        // title — which the key, still down, ends — and, still down, out.
        run.game.key(F10, true);
        run.turns(2);
        assert!(!run.game.in_mission() && run.game.menu.screen() == Screen::MainMenu);
        run.game.key(F10, false);
        run.turns(400);
        run.key(0x39);
        run.until_mission();
        // Escape, tapped between two turns: nothing changes hands, nobody
        // is hurt.
        let owner = run.game.menu.game.calendar.territories[9].owner;
        run.game.key(0x01, true);
        run.game.key(0x01, false);
        run.game.ask_key(Key::Left);
        run.game.ask_key(Key::Take);
        run.turns(4);
        assert!(!run.game.in_mission());
        let game = &run.game.menu.game;
        assert_eq!(game.calendar.territories[9].owner, owner);
        assert!(game.rosters[0][..4]
            .iter()
            .all(|r| r.health == 16 && r.weapons[0] == (2, 12)));
        assert_eq!(run.game.menu.screen(), Screen::Debrief);
        // And round again, into a mission after a mission.
        run.turns(400);
        run.key(0x01);
        assert_eq!(run.game.menu.screen(), Screen::MainMenu);
        run.until_mission();
        run.turns(20);
        assert!(run.game.mission.as_ref().unwrap().world.tick > 10);
    }

    #[test]
    fn the_clear_font_is_the_same_screen_at_twice_the_detail() {
        let Some(mut run) = Run::new() else {
            return;
        };
        run.game.settings.clear_font = false;
        run.turns(400);
        run.key(0x39);
        let plain = run.game.picture.clone();
        assert_eq!((run.game.dots(), plain.len()), (PAGE, 64_000));
        // Changed while the options are up, it is seen at once. A mouse is where it was.
        let edge = run.game.edge();
        run.game.settings.clear_font = true;
        run.game.look_again();
        assert_eq!((run.game.dots(), run.game.size), ((640, 400), PAGE));
        assert_eq!((run.game.picture.len(), run.game.edge()), (256_000, edge));
        let clear = run.game.picture.clone();
        // Down the left edge there are no letters; and in the title there are.
        let four = |x: usize, y: usize| [0, 1, 640, 641].map(|n| clear[y * 1280 + x * 2 + n]);
        let same = |x: usize, y: usize| four(x, y) == [plain[y * 320 + x]; 4];
        assert!((0..200).all(|y| (0..20).all(|x| same(x, y))));
        assert!((20..40).any(|y| (0..320).any(|x| !same(x, y))));
        // A filter that would have smoothed the picture has done so behind them.
        run.game.settings.filter = Filter::Scale2x;
        run.game.look_again();
        assert_eq!(run.game.picture.len(), 256_000);
        let smooth = scale::epx(
            run.game
                .menu
                .page
                .shown
                .ground()
                .iter()
                .map(|&c| Game::colour(run.game.menu.page.palette[c as usize]))
                .collect::<Vec<_>>()
                .as_slice(),
            320,
            200,
            2,
        );
        let mut lettered = run
            .game
            .menu
            .page
            .shown
            .letters()
            .map(|l| l.0)
            .collect::<Vec<_>>();
        lettered.sort();
        for (at, c) in run.game.picture.iter().enumerate() {
            let want = if lettered.binary_search(&at).is_ok() {
                clear[at]
            } else {
                smooth[at]
            };
            assert_eq!(*c, want);
        }
        // And in a mission the line of words is in it.
        run.game.settings.filter = Filter::Sharp;
        run.until_mission();
        run.turns(30);
        assert_eq!(run.game.dots(), syn_mission::GAME);
        let line = |run: &Run| run.game.picture[640 * 0xBE..640 * 0xCA].to_vec();
        let mut seen = [Vec::new(), Vec::new()];
        for (n, clear) in [true, false].into_iter().enumerate() {
            run.game.settings.clear_font = clear;
            run.turns(2);
            for _ in 0..40 {
                run.turns(1);
                let line = line(&run);
                if !seen[n].contains(&line) {
                    seen[n].push(line);
                }
            }
        }
        // (What is nothing but ground is the same.)
        assert!(seen[0].iter().any(|l| !seen[1].contains(l)));
        assert!(seen[1].iter().any(|l| !seen[0].contains(l)));
    }

    #[test]
    fn f10_ends_the_program_only_where_it_is_allowed_to() {
        for allowed in [false, true] {
            let Some(mut run) = Run::new() else {
                return;
            };
            run.game.settings.quick_exit = allowed;
            run.turns(400);
            run.key(0x39);
            // From the main menu, and from the map.
            for screen in [Screen::MainMenu, Screen::Map] {
                assert_eq!(run.game.menu.screen(), screen);
                run.game.key(F10, true);
                run.turns(2);
                run.game.key(F10, false);
                run.turns(200);
                assert_eq!(run.game.quit, allowed);
                if allowed {
                    break;
                }
                run.key(0x3C);
            }
        }
    }

    #[test]
    fn the_time_of_day_moves_in_ticks() {
        // A tick is 54.9 ms: before the first there is no time at all.
        assert_eq!(dos_time(Duration::from_millis(54)), 0);
        // One tick is 5.49 hundredths, two 10.98, eleven 60.4.
        assert_eq!(dos_time(Duration::from_millis(55)), 5);
        assert_eq!(dos_time(Duration::from_millis(110)), 10);
        assert_eq!(dos_time(Duration::from_millis(605)), 60);
        // And round again after a minute: 60.055 s is 1093 ticks, which
        // are 6003.3 hundredths.
        assert_eq!(dos_time(Duration::from_millis(60_055)), 3);
    }
}
