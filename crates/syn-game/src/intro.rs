//! The film before the title with its own samples and tunes
//! (`syn_menu::intro`), as MAIN.EXE runs it before anything of its own.

use anyhow::{Context, Result};
use std::path::Path;
use syn_formats::load;
use syn_formats::sound::SampleBank;
use syn_menu::intro::{Cue, Intro, Step};
use syn_menu::{Clock, Language};
use syn_shell::audio::{music_files, Audio, Samples};

pub struct Show {
    pub film: Intro,
    /// ISNDS-0 and ISNDS-1, and which of them is in.
    banks: [Samples; 2],
    bank: usize,
}

impl Show {
    /// The film ready to begin, its tunes in the music driver.
    pub fn new(dir: &Path, language: Language, audio: Option<&Audio>) -> Result<Show> {
        let film = Intro::load(dir, language).context("INTRO.DAT")?;
        let mut banks = [Samples::default(), Samples::default()];
        if let Some(a) = audio.filter(|a| a.silent.is_none()) {
            for (n, bank) in banks.iter_mut().enumerate() {
                let file = |end| load(dir, &format!("ISNDS-{n}.{end}"));
                *bank = Samples::new(&SampleBank::new(&file("TAB")?, file("DAT")?)?);
            }
            if let Err(why) = a.begin_with(&music_files(dir, "INTRO.XMI")) {
                eprintln!("no music in the intro: {why}");
            }
        }
        Ok(Show {
            film,
            banks,
            bank: 0,
        })
    }

    pub fn step(&mut self, clock: Clock, audio: Option<&Audio>) -> Result<Step> {
        let step = self.film.step(clock)?;
        for cue in &step.cues {
            match (*cue, audio) {
                (Cue::Bank(n), _) => self.bank = n as usize,
                (Cue::Sample(n), Some(a)) => {
                    if let Some(bank) = self.banks.get(self.bank) {
                        a.start_from(bank, n, false);
                    }
                }
                (Cue::Silence, Some(a)) => a.silence(),
                (Cue::Tune(n), Some(a)) => {
                    a.tune(n);
                }
                (Cue::NoTune, Some(a)) => {
                    a.tune(-1);
                }
                (_, None) => {}
            }
        }
        Ok(step)
    }
}
