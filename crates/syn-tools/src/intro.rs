//! `syndump intro`: the film before the title, page by page, for setting
//! beside the original's (`re/dosintro.py`).

use anyhow::{Context, Result};
use std::path::Path;
use syn_menu::{intro::Intro, Clock, Language};

pub fn run(dir: &Path, out: &Path, language: Option<&String>) -> Result<()> {
    let language = match language {
        None => Language::English,
        Some(n) => (n.parse().ok())
            .and_then(Language::numbered)
            .with_context(|| format!("no language {n}"))?,
    };
    std::fs::create_dir_all(out)?;
    let mut intro = Intro::load(dir, language)?;
    let mut clock = Clock::default();
    let (mut frame, mut ticks) = (0, 0u32);
    loop {
        // The time of day as DOS keeps it: 18.2 changes a second.
        clock.hundredths = (ticks * 65_536 / 11_931 % 6000) as u16;
        let step = intro.step(clock)?;
        if step.over {
            break;
        }
        ticks += 1;
        if step.show {
            frame += 1;
            let mut bytes = intro.page.shown.to_vec();
            bytes.extend(intro.page.palette.iter().flatten());
            std::fs::write(out.join(format!("{frame:04}.bin")), bytes)?;
        }
        for cue in &step.cues {
            println!("frame {frame}: {cue:?}");
        }
    }
    println!("{frame} frames, {} seconds", ticks * 65_536 / 1_193_180);
    Ok(())
}
