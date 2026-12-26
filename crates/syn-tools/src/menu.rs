//! `syndump menu`: the screens between missions, and the missions gone to from
//! them, without a window (see the usage for what can be done).

use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use syn_menu::{Campaign, Clock, Entry, Language, Menu, Setup};

/// The screens' loop run by a list of things to do, for setting its page
/// beside the original's.
pub fn run(dir: &Path, out: &Path, entry: &str, ops: &[String]) -> Result<()> {
    let entry = match entry {
        "menu" => Entry::Menu,
        "won" => Entry::Mission { outcome: 2 },
        "lost" => Entry::Mission { outcome: 4 },
        "left" => Entry::Mission { outcome: 8 },
        "back" => Entry::Back,
        "title" => Entry::Title,
        other => anyhow::bail!("no way in called {other}"),
    };
    let setup = Setup {
        dir: dir.to_path_buf(),
        saves: None,
        language: Language::English,
        sound: true,
    };
    let mut menu = Menu::new(
        setup,
        entry,
        Campaign::start_of(syn_engine::Edition::in_dir(dir)),
    )?;
    // A step moves the time of day on 6 hundredths (a tick of the DOS
    // clock is 5 or 6) and the program's timer 7 counts (a pass of a loop
    // with the calendar in it, at the speed of 7).
    let mut clock = Clock::default();
    let (mut steps, mut frames, mut shows) = (0usize, 0usize, 0usize);
    let mut list: Box<dyn Write> = match std::env::var("SYNDUMP_MENU_FRAMES") {
        Ok(dir) => Box::new(std::fs::File::create(format!("{dir}/list"))?),
        Err(_) => Box::new(std::io::sink()),
    };
    let mut step = |menu: &mut Menu, by: u32| -> Result<syn_menu::Step> {
        clock.hundredths = (clock.hundredths + 6) % 6000;
        clock.ticks += by;
        steps += 1;
        let step = menu.step(clock)?;
        frames += step.frame as usize;
        // SYNDUMP_MENU_FRAMES=<dir>: every page shown, as <dir>/<number>.bin,
        // its colours as <number>.pal, and in <dir>/list for each frame of an
        // animation its number here, the file, the frame's number, the pace.
        if let (true, Ok(dir)) = (step.show, std::env::var("SYNDUMP_MENU_FRAMES")) {
            shows += 1;
            std::fs::write(format!("{dir}/{shows:04}.bin"), &menu.page.shown[..])?;
            let colours: Vec<u8> = menu.page.palette.iter().flatten().copied().collect();
            std::fs::write(format!("{dir}/{shows:04}.pal"), colours)?;
            if let Some((name, frame, pace)) = menu.film() {
                writeln!(list, "{shows:04} {name} {frame} {pace}")?;
            }
        }
        for cue in &step.cues {
            let film = menu
                .film()
                .map(|(name, frame, _)| format!(", {name} {frame}"));
            let film = film.unwrap_or_default();
            println!("step {steps}: {cue:?} (after {frames} frames of animations{film})");
        }
        if step.new_game {
            println!("step {steps}: a new game");
        }
        Ok(step)
    };
    let number = |word: Option<&String>| -> Result<u16> {
        let word = word.context("a number is missing")?;
        Ok(match word.strip_prefix("0x") {
            Some(hex) => u16::from_str_radix(hex, 16)?,
            None => word.parse()?,
        })
    };
    let mut ops = ops.iter();
    let mut mission: Option<syn_mission::Mission> = None;
    while let Some(op) = ops.next() {
        match op.as_str() {
            "m" => menu.moved((number(ops.next())?, number(ops.next())?)),
            "d" => menu.press((number(ops.next())?, number(ops.next())?)),
            "u" => menu.release(),
            "rd" => menu.press_right((number(ops.next())?, number(ops.next())?)),
            "ru" => menu.release_right(),
            // The game as it stands: the count of the day, the date, the
            // money, the random numbers, the picked territory and its
            // record.
            "g" => {
                let (g, c) = (&menu.game, &menu.game.calendar);
                let t = c.territories[g.picked as usize];
                println!(
                    "count {} day {} year {} money {} rng {:04X} picked {} (mood {} owner {} tax {} next {} people {}) speed {}",
                    c.count, c.day, c.year, c.money, g.rng.0, g.picked, t.mood, t.owner, t.tax, t.next_tax, t.people, g.switches.speed
                );
                let here = c.here as usize;
                println!(
                    "here {} mission {} info {} enhance {}",
                    here, g.mission, g.info[here], g.enhance[here]
                );
            }
            "count" => menu.game.calendar.count = number(ops.next())? as u32,
            // roster FILE: the local player's 18 agents as the original's
            // 720 bytes, the team's four places, the money.
            "roster" => {
                let g = &menu.game;
                let mut bytes: Vec<u8> = g.rosters[0].iter().flat_map(|r| r.to_bytes()).collect();
                bytes.extend(g.slots);
                bytes.extend(g.calendar.money.to_le_bytes());
                std::fs::write(ops.next().context("roster wants a file")?, bytes)?;
            }
            // world FILE: the world map and the date (`Calendar`'s 529
            // bytes) and the random numbers.
            "world" => {
                let mut bytes = menu.game.calendar.to_world_file();
                bytes.extend(menu.game.rng.0.to_le_bytes());
                std::fs::write(ops.next().context("world wants a file")?, bytes)?;
            }
            // mission N FILE: the mission the team was accepted for begun
            // (or gone on with), until it has had N ticks; every record
            // as `syndump snapshot` prints them, and the world's file as
            // FILE.world.
            "mission" => {
                use syn_mission::{Files, Mission, Quiet};
                if mission.is_none() {
                    let files =
                        std::rc::Rc::new(Files::load_of(dir, syn_engine::Edition::in_dir(dir))?);
                    let (start, calendar, colours) = menu.game.into_mission();
                    let number = menu.game.mission;
                    let calendar = Some(calendar);
                    mission = Some(Mission::begin(files, number, &start, calendar, colours, 0)?);
                }
                let m = mission.as_mut().context("no mission")?;
                let ticks = number(ops.next())? as u64;
                while m.world.tick < ticks {
                    m.pass(&mut Quiet)
                        .with_context(|| format!("over at tick {}", m.world.tick))?;
                }
                let file = ops.next().context("mission wants a file")?;
                let mut text = String::new();
                m.world.snapshot(&mut text);
                std::fs::write(file, text)?;
                if let Some(c) = &m.world.calendar {
                    let mut bytes = c.to_world_file();
                    bytes.extend(m.world.rng.0.to_le_bytes());
                    std::fs::write(format!("{file}.world"), bytes)?;
                }
            }
            // tally N x 8: what the mission has counted (the bytes from
            // 0x60AF4 but 0x60AF9, the shots, the hits).
            "tally" => {
                let m = mission.as_mut().context("no mission")?;
                let mut n = [0u16; 8];
                for v in &mut n {
                    *v = number(ops.next())?;
                }
                let byte = |k: usize| n[k] as u8;
                m.world.tallies = syn_engine::tallies::Tallies {
                    civilians: byte(0),
                    police: byte(1),
                    guards: byte(2),
                    criminals: byte(3),
                    enemies: byte(4),
                    own: byte(5),
                    shots: n[6] as u32,
                    hits: n[7] as u32,
                };
            }
            // weapon POINTER TYPE: a weapon of the mission made another.
            "weapon" => {
                let m = mission.as_mut().context("no mission")?;
                let ptr = number(ops.next())?;
                let kind = number(ops.next())? as u8;
                let t = m.world.things.iter_mut().find(|t| t.ptr == ptr);
                t.context("no such weapon")?.state = kind;
            }
            // research FILE: of each thing to carry its price, how far
            // research is, what it is called by, its chart; of each to
            // build in how far it is and its chart; what is worked on
            // (0x55594 to 0x5577D), the hour (0x53EE8), the money.
            "research" => {
                let there = mission.as_ref().and_then(|m| m.world.calendar.as_ref());
                let c = there.unwrap_or(&menu.game.calendar);
                let r = &c.research;
                let words = |w: &[u16]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
                let mut bytes = Vec::new();
                for n in 0..20 {
                    bytes.extend(r.prices[n].to_le_bytes());
                    bytes.extend(r.weapons[n].to_le_bytes());
                    bytes.push(r.disguise[n]);
                    bytes.extend(words(&r.weapon_charts[n]));
                }
                for n in 0..18 {
                    bytes.extend(r.mods[n].to_le_bytes());
                    bytes.extend(words(&r.mod_charts[n]));
                }
                bytes.extend([r.state, r.kind, r.item]);
                bytes.extend(r.funding.to_le_bytes());
                bytes.extend(r.unit.to_le_bytes());
                bytes.extend(words(&r.chart));
                bytes.push(r.hour);
                bytes.extend(c.money.to_le_bytes());
                std::fs::write(ops.next().context("research wants a file")?, bytes)?;
            }
            // saves DIR: where saved games are.
            "saves" => {
                menu.setup.saves = Some(ops.next().context("saves wants a directory")?.into());
            }
            // t WORDS: typed, a letter a pass.
            "t" => {
                for c in ops.next().context("t wants words")?.bytes() {
                    menu.letter(c);
                    step(&mut menu, 7)?;
                }
            }
            // lang N: that language from here on.
            "lang" => {
                let n = ops.next().and_then(|n| n.parse().ok());
                let language = n.and_then(Language::numbered);
                menu.speak(language.context("lang wants 0 to 4")?)?;
            }
            // called COMPANY PLAYER: the names a cheat can go by.
            "called" => {
                for of in 0..2 {
                    let name = ops.next().context("called wants two names")?.as_bytes();
                    let look = &mut menu.game.looks[0];
                    let bytes = if of == 0 {
                        &mut look.company.0
                    } else {
                        &mut look.person.0
                    };
                    let room = bytes
                        .get_mut(..name.len() + 1)
                        .context("a name is too long")?;
                    room[..name.len()].copy_from_slice(name);
                    room[name.len()] = 0;
                }
            }
            // record FILE: the game as a saved one, without a name.
            "record" => {
                let bytes = syn_menu::record::write(&menu.game, &[0; 20]);
                std::fs::write(ops.next().context("record wants a file")?, bytes)?;
            }
            // carry AGENT PLACE KIND SHOTS: a thing in the hands of one of the
            // player's 18; health AGENT N: its health; known THING N: how far
            // research on a thing to carry is.
            "carry" => {
                let agent = number(ops.next())? as usize;
                let place = number(ops.next())? as usize;
                let kind = number(ops.next())? as u8;
                let shots: i16 = ops.next().context("carry wants shots")?.parse()?;
                let agent = menu.game.rosters[0].get_mut(agent);
                let w = agent.and_then(|a| a.weapons.get_mut(place));
                *w.context("no such place")? = (kind, shots);
            }
            "health" => {
                let agent = number(ops.next())? as usize;
                let health = ops.next().context("health wants a number")?.parse()?;
                let agent = menu.game.rosters[0].get_mut(agent);
                agent.context("no such agent")?.health = health;
            }
            "known" => {
                let thing = number(ops.next())? as usize;
                let far = number(ops.next())?;
                let of = menu.game.calendar.research.weapons.get_mut(thing);
                *of.context("no such thing")? = far;
            }
            // money N: as much.
            "money" => {
                let n = ops.next().context("money wants a number")?;
                menu.game.calendar.money = n.parse()?;
            }
            // dead: every agent of the roster dead, the team's in the
            // mission too.
            "dead" => {
                let m = mission.as_mut().context("no mission")?;
                for t in &mut m.world.things[..4] {
                    if let syn_engine::Body::Ped(p) = &mut t.body {
                        p.health = 0xFFFF;
                    }
                }
                menu.game.rosters[0].iter_mut().for_each(|r| r.health = -1);
            }
            // end OUTCOME: the mission over with this outcome byte, and
            // the screens come into again.
            "end" => {
                let mut m = mission.take().context("no mission to end")?;
                m.world.ending.flags = number(ops.next())? as u8;
                let mut game = menu.game.clone();
                let outcome = m.world.ending.flags;
                let switches = m.switches();
                let tally = game.from_mission(&mut m.world, switches, false);
                println!("{tally:?}");
                let entry = Entry::Mission { outcome };
                menu = Menu::new(menu.setup.clone(), entry, game)?;
            }
            // SET territory owner mood: a territory given away, for trying
            // the map with.
            "own" => {
                let t = number(ops.next())? as usize;
                let r = menu
                    .game
                    .calendar
                    .territories
                    .get_mut(t)
                    .context("no such territory")?;
                r.owner = number(ops.next())? as u8;
                r.mood = number(ops.next())? as i16;
            }
            "k" => menu.key(number(ops.next())? as u8),
            "s" => {
                for _ in 0..number(ops.next())? {
                    step(&mut menu, 7)?;
                }
            }
            // One inside the wait for the timer: what a key does then.
            "w" => {
                step(&mut menu, 0)?;
            }
            // f FILE N: to the showing of that frame of that animation.
            "f" => {
                let name = ops.next().context("f wants an animation")?;
                let frame = number(ops.next())?;
                while menu.film().map(|(n, f, _)| (n, f)) != Some((name, frame)) {
                    let step = step(&mut menu, 7)?;
                    anyhow::ensure!(!step.show || step.frame, "{name} has no frame {frame} here");
                }
            }
            // To a pass's showing, the loop's end or its stop.
            "p" => loop {
                let step = step(&mut menu, 7)?;
                if let Some(leave) = step.leave {
                    println!("left: {leave:?}");
                    break;
                }
                if let Some(screen) = step.stopped {
                    println!("stopped at a screen that is not ported: {screen:?}");
                    break;
                }
                if step.show && !step.frame {
                    break;
                }
            },
            other => anyhow::bail!("nothing to do called {other}"),
        }
    }
    println!(
        "screen {:?} after {steps} steps and {frames} frames of animations",
        menu.screen()
    );
    let mut bytes = menu.page.shown.to_vec();
    bytes.extend(menu.page.palette.iter().flatten());
    std::fs::write(out, bytes)?;
    Ok(())
}
