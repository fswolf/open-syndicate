//! What comes before the game: where both are there, the screen on which one of them is chosen
//! (`syn_shell::start`), as SYND.EXE has it before it starts either's MAIN.EXE. The game that is
//! chosen is the one that is on until the program ends, as there.

use super::*;
use syn_formats::find;
use syn_shell::{
    options::Key,
    start::{End, Start},
    text::Font,
};

impl Game {
    /// The screen to choose on put up, or, with nothing to choose, the game begun.
    pub(super) fn begin(&mut self) {
        if self.revolt.is_none() {
            return self.play(Edition::Syndicate);
        }
        let front = find::front(&self.files.dir);
        self.start = Some(Start::new(front.as_deref()));
        self.paint();
    }

    /// Whether it is up: nothing else is on then.
    pub fn choosing(&self) -> bool {
        self.start.is_some()
    }

    /// One of the two games begins, by its film.
    pub(super) fn play(&mut self, edition: Edition) {
        self.start = None;
        let dir = self.files.dir.clone();
        let revolt = self.revolt.take();
        if let Some(files) = revolt.filter(|_| edition == Edition::Revolt) {
            if let Err(e) = self.change_to(files) {
                self.notice = Some(format!("American Revolt does not start: {e:#}."));
                return;
            }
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

    /// The other game's files and screens in the place of the first one's.
    fn change_to(&mut self, files: Rc<Files>) -> Result<()> {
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
                self.play(chosen(&self.settings));
            }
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
