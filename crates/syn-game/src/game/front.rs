//! What comes before the game: the screen on which one of the two is chosen, or the others to
//! play with are gone to (`syn_shell::start`), as SYND.EXE has it before it starts either's
//! MAIN.EXE. The game that is chosen is the one that is on until the program ends, as there.

use super::*;
use syn_formats::find;
use syn_shell::{
    options::Key,
    start::{End, Start},
    text::Font,
};

impl Game {
    /// The files of a game, if they are there.
    pub(super) fn files_of(&self, edition: Edition) -> Option<Rc<Files>> {
        match edition {
            Edition::Syndicate => Some(self.syndicate.clone()),
            Edition::Revolt => self.revolt.clone(),
        }
    }

    /// The screen to choose on put up.
    pub(super) fn begin(&mut self) {
        let front = find::front(&self.syndicate.dir);
        self.start = Some(Start::new(front.as_deref(), self.revolt.is_some()));
        self.paint();
    }

    /// Whether it is up: nothing else is on then.
    pub fn choosing(&self) -> bool {
        self.start.is_some()
    }

    /// One of the two games begins, by its film.
    pub(super) fn play(&mut self, edition: Edition) {
        self.start = None;
        // (*American Revolt* has none of its own.)
        let dir = self.syndicate.dir.clone();
        let files = self.files_of(edition).context("its files are not there");
        if let Err(e) = files.and_then(|files| self.change_to(files)) {
            self.notice = Some(format!("The game does not start: {e:#}."));
            return;
        }
        // MAIN.EXE runs INTRO.EXE and only looks at its own files after: without the film's the
        // game begins at its title.
        let language = spoken(&self.settings);
        self.intro = self
            .settings
            .intro
            .then(|| Show::new(&dir, language, self.audio.as_ref()))
            .and_then(|show| show.map_err(|e| eprintln!("no intro: {e:#}")).ok());
        self.paint();
    }

    /// A game's files and screens in the place of those there are, with a new campaign.
    pub(super) fn change_to(&mut self, files: Rc<Files>) -> Result<()> {
        let was = &self.menu.setup;
        let setup = setup(&files, was.language, was.sound);
        let game = Campaign::start_of(files.edition);
        let mut menu = Menu::new(setup, Entry::Title, game).context("the screens' sprites")?;
        menu.others = true;
        self.colours = files.palette(1).context("a mission's colours")?;
        if let (Some(a), Ok(samples)) = (&mut self.audio, &files.samples) {
            a.mission_bank(samples);
        }
        (self.menu, self.files) = (menu, files);
        Ok(())
    }

    /// The game that is chosen.
    fn chosen(&self) -> Edition {
        let game = self.start.as_ref().map(|start| start.game(&self.settings));
        match game {
            Some(settings::Campaign::Revolt) => Edition::Revolt,
            _ => Edition::Syndicate,
        }
    }

    pub(super) fn start_turn(&mut self) -> bool {
        let Some(start) = &mut self.start else {
            return false;
        };
        let (new, end) = start.turn();
        match end {
            Some(End::Play) => {
                // The next time it begins with the same.
                if let Err(e) = self.settings.save() {
                    eprintln!("the settings were not saved: {e}");
                }
                self.play(self.chosen());
            }
            Some(End::Others) => self.open_others(),
            Some(End::Quit) => self.quit = true,
            None if new => self.paint(),
            None => {}
        }
        new
    }

    pub fn start_key(&mut self, key: Key) {
        let start = self.start.as_mut();
        if start.is_some_and(|start| start.key(key, &mut self.settings)) {
            self.paint();
        }
    }

    pub fn start_press(&mut self, at: (f32, f32), rect: scale::Rect) {
        let start = self.start.as_mut();
        if start.is_some_and(|start| start.press(at, rect, &mut self.settings)) {
            self.paint();
        }
    }

    pub fn start_moved(&mut self, at: (f32, f32), rect: scale::Rect) {
        let start = self.start.as_mut();
        if start.is_some_and(|start| start.moved(at, rect, &mut self.settings)) {
            self.paint();
        }
    }

    /// What of it is laid over its picture, in a window so wide.
    pub fn draw_start(&self, buf: &mut [u32], win: usize, rect: scale::Rect, font: &Font) {
        if let Some(start) = &self.start {
            start.draw(buf, win, rect, &self.settings, font);
        }
    }
}

#[cfg(test)]
#[path = "front_tests.rs"]
mod tests;
