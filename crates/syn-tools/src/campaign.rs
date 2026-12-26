//! What lies about the missions: the saved game a new game makes, the way to
//! its first mission, and a mission's end.

use anyhow::{bail, Context, Result};
use std::path::Path;

/// A new game's file, as `Campaign` keeps it: to hold against the same pieces
/// of the original's memory.
pub fn saved(game: &str, out: &Path) -> Result<()> {
    let edition = match game {
        "syndicate" => syn_engine::Edition::Syndicate,
        "revolt" => syn_engine::Edition::Revolt,
        _ => anyhow::bail!("{game}: syndicate or revolt"),
    };
    let new = syn_menu::Campaign::start_of(edition);
    std::fs::write(out, syn_menu::record::write(&new, &[0; 20]))?;
    println!("random-number state {:#06x}", new.rng.0);
    Ok(())
}

/// A new game and its first mission from nothing but the files, set beside a
/// copy of the running original taken after its first midnight. The one
/// thing not known is how many passes the menus counted before the mission
/// began: every count is tried, and the one after which the random numbers
/// are the copy's is the one; then the world map and the date must be the
/// copy's too.
pub fn newgame(dir: &Path, game: &str, copy: &Path) -> Result<()> {
    use syn_engine::{calendar::Calendar, newgame};
    let buffer = std::fs::read(copy)?;
    let world_path = format!("{}.world", copy.display());
    let theirs = std::fs::read(&world_path).with_context(|| world_path.clone())?;
    let want = Calendar::from_world_file(&theirs).context("the copy's world file")?;
    let seed = u16::from_le_bytes([buffer[0], buffer[1]]);
    let anims = syn_engine::load_anims(dir)?;
    let number: u8 = game
        .trim_start_matches("GAME")
        .trim_end_matches(".DAT")
        .parse()?;
    let here = newgame::territory_of(number).context("no territory has this mission")?;
    let new_game = newgame::NewGame::first_of(syn_engine::Edition::in_dir(dir));
    println!(
        "the copy: day {}, count {}, random-number state {seed:#06x}, the player in territory {} (the mission's: {here})",
        want.day, want.count, want.here
    );
    let mut found = 0;
    for count in 0..syn_engine::calendar::MISSION_DAY {
        let mut w = syn_engine::load_world(dir, game, &anims)?;
        w.begin_mission(number as u16, &new_game.start());
        let mut calendar = new_game.calendar(here);
        calendar.count = count;
        w.calendar = Some(calendar);
        // A copy is taken in the wait before its pass is counted: the
        // engine, a whole pass on, is then one count ahead.
        for pass in 1..=4000u32 {
            w.step();
            let c = w.calendar.as_ref().context("the calendar")?;
            if c.day == want.day && c.count == want.count + 1 {
                if w.rng.0 == seed {
                    found += 1;
                    let mut ours = c.clone();
                    (ours.count, ours.passes) = (want.count, want.passes);
                    let ours = ours.to_world_file();
                    let differ = ours.iter().zip(&theirs).filter(|(a, b)| a != b).count();
                    println!(
                        "the menus counted {count}: after {pass} passes the random numbers are the copy's; of the world's {} bytes {differ} differ",
                        theirs.len()
                    );
                }
                break;
            }
        }
    }
    if found == 0 {
        bail!("no count gives the copy's random numbers");
    }
    Ok(())
}

/// The debriefing of a copied mission, for setting beside the original's
/// memory after its own.
pub fn debrief(dir: &Path, copy: &Path, outcome: &str, player: &Path, out: &Path) -> Result<()> {
    use syn_engine::{calendar::Calendar, newgame::Recruit};
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::resume_world(dir, &std::fs::read(copy)?, &anims)?;
    let world_path = format!("{}.world", copy.display());
    let world = std::fs::read(&world_path).with_context(|| world_path.clone())?;
    let mut calendar = Calendar::from_world_file(&world).context("the copy's world file")?;
    w.ending.flags = match outcome.strip_prefix("0x") {
        Some(h) => u8::from_str_radix(h, 16)?,
        None => outcome.parse()?,
    };
    let mut record = std::fs::read(player)?;
    if ![1047, 1069].contains(&record.len()) {
        bail!(
            "{}: a player's record is 1047 bytes, or 1069 of the data disk",
            player.display()
        );
    }
    // The roster is at +0x11D of the record, the money at +0.
    let place = |n: usize| 0x11D + 40 * n..0x11D + 40 * n + 40;
    let mut roster: [Recruit; 18] = std::array::from_fn(|n| Recruit::from_bytes(&record[place(n)]));
    let mut money = u32::from_le_bytes(record[..4].try_into()?);
    // SYNDUMP_KILLS=N: the end of a network game's mission, with so many of the others'
    // agents killed.
    let tally = match std::env::var("SYNDUMP_KILLS") {
        Ok(n) => {
            w.tallies.enemies = n.parse()?;
            w.debrief_network(&mut roster, &mut money)
        }
        Err(_) => w.debrief(&mut roster, &mut money),
    };
    let healthy = roster.iter().any(|r| r.health > 0);
    let verdict = calendar.after_mission(w.ending.flags, healthy);
    println!(
        "brought home {}, into the roster {}, paid {}; money {money}; {verdict:?}; random-number state {:#06x}",
        tally.persuaded, tally.recruited, tally.paid, w.rng.0
    );
    record[..4].copy_from_slice(&money.to_le_bytes());
    for (n, r) in roster.iter().enumerate() {
        record[place(n)].copy_from_slice(&r.to_bytes());
    }
    record.extend(&calendar.to_world_file()[..500]);
    std::fs::write(out, record)?;
    Ok(())
}
