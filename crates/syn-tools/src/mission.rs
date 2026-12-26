//! A mission run without a window: from its file, or from a copy of the
//! original's mission buffer, to be held against what the original has.

use crate::hand::{asked, Hand};
use anyhow::Result;
use std::path::Path;
use syn_engine::newgame::Recruit;

/// The mission of a GAMExx.DAT begun as in a new game.
fn begin(game: &str, w: &mut syn_engine::World) -> Result<()> {
    let start = syn_engine::newgame::NewGame::first_of(w.edition()).start();
    let number: String = game.chars().filter(char::is_ascii_digit).collect();
    w.begin_mission(number.parse()?, &start);
    Ok(())
}

/// Run the engine and print one CSV line per scenario ped per tick, then the
/// final state hash on stderr. This is the trace format DOS runs get compared with.
pub fn sim(dir: &Path, game: &str, ticks: u64) -> Result<()> {
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::load_world(dir, game, &anims)?;
    // As the original starts a mission in a new game, and a pass of its
    // main loop for each tick (the same as `snapshot`).
    begin(game, &mut w)?;
    let mut out = String::from("tick,ped,x,y,z,facing,state,speed,anim,frame,status\n");
    w.trace(&mut out);
    for _ in 0..ticks {
        w.step();
        w.trace(&mut out);
    }
    print!("{out}");
    eprintln!(
        "{game}: {ticks} ticks, {:?}, hash {:016x}",
        w.counts(),
        w.hash()
    );
    Ok(())
}

/// From a copy of the original's mission buffer: run `ticks`, giving each
/// order before the tick numbered `at` (0 = before the first). Each tick has
/// the rest of the pass before it (the calendar, the look at the objectives),
/// but not the computer players' routine: their records are not in the
/// buffer, so a copy of a mission with computer players cannot be followed.
pub fn resume(dir: &Path, buffer: &Path, rest: &[String]) -> Result<()> {
    use syn_engine::orders::Order;
    let num = |s: &String| -> Result<u64> {
        Ok(match s.strip_prefix("0x") {
            Some(h) => u64::from_str_radix(h, 16)?,
            None => s.parse()?,
        })
    };
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::resume_world(dir, &std::fs::read(buffer)?, &anims)?;
    // The local player's roster (0x5E49C + 0x11D), which order 0x17 goes by.
    if let Ok(bytes) = std::fs::read(format!("{}.roster", buffer.display())) {
        anyhow::ensure!(bytes.len() == 18 * 40, "{}.roster", buffer.display());
        let mut rosters = [[Recruit::NOBODY; 18]; 8];
        for (r, b) in rosters[w.ending.local].iter_mut().zip(bytes.chunks(40)) {
            *r = Recruit::from_bytes(b);
        }
        w.set_rosters(rosters);
    }
    // The world map and the date as they were at that moment, if a copy of
    // them lies beside the buffer (`dosmem.py order` and `world` make one).
    if let Ok(world) = std::fs::read(format!("{}.world", buffer.display())) {
        w.calendar = Some(
            syn_engine::calendar::Calendar::from_world_file(&world)
                .ok_or_else(|| anyhow::anyhow!("{}.world: not a world file", buffer.display()))?,
        );
    }
    // A copy is taken while the original sits in the calendar routine's wait
    // for the clock (0x188C2), which comes before the routine counts the
    // pass and before the look at the objectives (0x105E0): the tick of that
    // pass is in the buffer, the rest of the pass is not.
    // The outcome byte (0x60AFC) is not in the buffer either: SYNDUMP_OUTCOME
    // gives it where the mission was already decided when the copy was taken.
    if let Ok(v) = std::env::var("SYNDUMP_OUTCOME") {
        w.ending.flags = num(&v)? as u8;
    }
    let ticks = num(rest.first().ok_or_else(|| anyhow::anyhow!("ticks?"))?)?;
    let orders: Vec<Vec<u64>> = rest[1..]
        .chunks(6)
        .map(|c| c.iter().map(num).collect::<Result<_>>())
        .collect::<Result<_>>()?;
    // The player's hand (0x2C880), replayed from a recording of the
    // original: SYNDUMP_HAND names a script made by `re/doshand.py` — the
    // hand's state when the copy was taken, then for each pass what the mouse
    // and the keys were and the buttons that went down or came up before it.
    let mut hand = match std::env::var("SYNDUMP_HAND") {
        Ok(f) => Some(Hand::read(&std::fs::read_to_string(f)?, &mut w)?),
        Err(_) => None,
    };
    if let Some(h) = hand.as_mut() {
        h.weapon_pictures(&w);
        if let Some(view) = h.view {
            w.view = view;
        }
    }
    // The mission's sounds: their ranks decide what is asked for at all.
    let name = syn_engine::Edition::in_dir(dir).samples();
    let bank = syn_formats::sound::SampleBank::load(dir, name)?;
    w.load_sounds(&bank);
    if let Some(h) = hand.as_mut() {
        // How long each sample plays, in counts of the 72 Hz clock.
        h.lengths = (0..bank.len())
            .map(|n| match bank.sample(n) {
                Some(Ok(s)) => s.data.len() as f64 / s.rate() * 72.0,
                _ => 0.0,
            })
            .collect();
    }
    let mut made = syn_engine::orders::Order::default();
    // SYNDUMP_TALLIES: a line after every tick, the random numbers and what
    // has been counted since the copy.
    let tallies = std::env::var_os("SYNDUMP_TALLIES").is_some();
    for t in 0..=ticks {
        if tallies {
            let c = w.tallies;
            println!(
                "tally {t} {} {} {} {} {} {} {} {} {}",
                w.rng.0,
                c.civilians,
                c.police,
                c.guards,
                c.criminals,
                c.enemies,
                c.own,
                c.shots,
                c.hits
            );
        }
        // What is printed is the engine at the same point of a pass as a
        // copy: its tick done, the pass not counted, the objectives not yet
        // looked at, nothing drawn. So first the rest of the pass the copy
        // was taken in — or of the pass before this tick.
        let mut drawing = String::new();
        if t < ticks {
            w.end_pass();
            if let Some(h) = hand.as_mut() {
                // Drawing ends that pass; the next begins with the hand,
                // whose order is carried out with the others.
                h.drawn(t + 1, &mut w, &anims);
                // What the end of the pass asked for, apart from what the
                // next pass's tick will.
                if !w.sounds.on {
                    drawing = asked(&w);
                    w.sounds.asked = [(0, 0); 256];
                }
                made = h.pass(t + 1, &mut w);
            } else {
                w.count_pass();
            }
        }
        for o in orders.iter().filter(|o| o.len() == 6 && o[0] == t) {
            let order = Order {
                code: o[2] as u8,
                a: o[3] as u16,
                b: o[4] as u16,
                c: o[5] as u16,
            };
            w.order(o[1] as usize, order);
        }
        if t < ticks {
            w.tick();
            if let Some(h) = hand.as_mut() {
                h.ui.after_tick();
                h.sounds(t + 1, &mut w, &drawing);
            }
        }
    }
    if let (Some(h), Ok(to)) = (&hand, std::env::var("SYNDUMP_SOUND_OUT")) {
        std::fs::write(to, &h.sound_log)?;
    }
    if let (Some(h), Ok(to)) = (&hand, std::env::var("SYNDUMP_HAND_OUT")) {
        std::fs::write(to, h.line(&w, made))?;
    }
    // For checking the calendar: where SYNDUMP_WORLD_OUT names a file, the
    // world map and the date as they are now go there.
    if let (Some(c), Ok(to)) = (&w.calendar, std::env::var("SYNDUMP_WORLD_OUT")) {
        std::fs::write(to, c.to_world_file())?;
    }
    // For checking how the mission ends: where SYNDUMP_ENDING_OUT names a
    // file, the outcome byte, the clock since the decision and the objective
    // records (as hex, as they lie at 0x1BD32 of a buffer copy) go there.
    if let Ok(to) = std::env::var("SYNDUMP_ENDING_OUT") {
        let hex: String = w
            .objectives()
            .iter()
            .flatten()
            .map(|b| format!("{b:02x}"))
            .collect();
        let e = w.ending;
        std::fs::write(
            to,
            format!("{} {} {hex}\n", e.flags, e.clock.wrapping_sub(e.decided_at)),
        )?;
    }
    let mut out = String::new();
    w.snapshot(&mut out);
    print!("{out}");
    Ok(())
}

pub fn snapshot(dir: &Path, game: &str, ticks: u64) -> Result<()> {
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::load_world(dir, game, &anims)?;
    // As the original starts a mission in a new game.
    begin(game, &mut w)?;
    // The computer players' routine comes before each tick.
    (0..ticks).for_each(|_| w.step());
    let mut out = String::new();
    w.snapshot(&mut out);
    print!("{out}");
    Ok(())
}

/// A new game's mission run beside the copies of the original's mission buffer
/// in a folder (`dosmem.py record`): each copy whose random numbers the engine
/// has after some tick gets what the engine has then, as `<copy>.ours`. The
/// orders are given after the tick numbered. SYNDUMP_GAME: a saved game for the
/// new one's, whose agents then go; its calendar goes on.
pub fn follow(dir: &Path, game: &str, copies: &Path, ticks: u64, orders: &[String]) -> Result<()> {
    use syn_engine::command::{Input, Ui};
    let number = |s: &String| -> Result<u64> {
        Ok(match s.strip_prefix("0x") {
            Some(h) => u64::from_str_radix(h, 16)?,
            None => s.parse()?,
        })
    };
    let orders: Vec<Vec<u64>> = orders
        .chunks(6)
        .map(|c| c.iter().map(number).collect::<Result<_>>())
        .collect::<Result<_>>()?;
    let mut wanted: Vec<(u16, std::path::PathBuf)> = Vec::new();
    for e in std::fs::read_dir(copies)?.flatten() {
        if e.path().extension().is_some_and(|x| x == "bin") {
            let head = std::fs::read(e.path())?;
            wanted.push((u16::from_le_bytes([head[0], head[1]]), e.path()));
        }
    }
    wanted.sort_by(|a, b| a.1.cmp(&b.1));
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::load_world(dir, game, &anims)?;
    match std::env::var_os("SYNDUMP_GAME") {
        None => begin(game, &mut w)?,
        Some(file) => {
            let mut going = syn_menu::Campaign::start_of(syn_engine::Edition::in_dir(dir));
            let read = syn_menu::record::read(&mut going, &std::fs::read(file)?);
            read.map_err(|why| anyhow::anyhow!("the saved game: {why}"))?;
            let (start, calendar, _) = going.into_mission();
            let number: String = game.chars().filter(char::is_ascii_digit).collect();
            w.begin_mission(number.parse()?, &start);
            w.calendar = Some(calendar);
        }
    }
    // A network game (re/dosnetwork.py): the players' money and rosters, as they were in
    // memory; nobody but the players, and an order 2 is somebody leaving.
    if let Some(file) = std::env::var_os("SYNDUMP_NETWORK") {
        use syn_engine::{network::Company, newgame::Recruit};
        let all = std::fs::read(file)?;
        let company = |c: &[u8]| Company {
            money: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            roster: std::array::from_fn(|n| Recruit::from_bytes(&c[4 + 40 * n..])),
        };
        let companies: Vec<Company> = all.chunks_exact(4 + 18 * 40).map(company).collect();
        let number: String = game.chars().filter(char::is_ascii_digit).collect();
        w = syn_engine::load_world(dir, game, &anims)?;
        w.begin_network(number.parse()?, &companies);
    }
    // The player's hand with the mouse at rest on the map: it has an agent that
    // stands with its levels up fire at will (order 0x0F).
    const AHEAD: usize = 24;
    let mut next = 0;
    let (mut ui, _) = Ui::begin(&w);
    let rest = Input {
        mouse: (384, 200),
        ..Input::default()
    };
    for _ in 0..ticks {
        let now = w.tick;
        if now > 0 {
            let (order, _) = w.command(&mut ui, &rest);
            if order.code != 0 {
                w.obey(&mut ui, order);
            }
        }
        for o in orders.iter().filter(|o| o.len() == 6 && o[0] == now) {
            let order = syn_engine::orders::Order {
                code: o[2] as u8,
                a: o[3] as u16,
                b: o[4] as u16,
                c: o[5] as u16,
            };
            if w.network.is_some() {
                use syn_engine::network::{Event, Sent};
                let sent = Sent { order, purse: 0 };
                let who = o[1] as u8;
                w.take_turn(&[match order.code {
                    2 => Event::Left(who),
                    _ => Event::Order(who, sent),
                }]);
                println!("tick {now}: order {:#x} of {who}", order.code);
                continue;
            }
            match o[1] as usize == w.ending.local {
                true => drop(w.obey(&mut ui, order)),
                false => drop(w.order(o[1] as usize, order)),
            }
            println!("tick {now}: order {:#x}", order.code);
        }
        let mut before = String::new();
        w.snapshot(&mut before);
        if w.network.is_none() {
            w.think();
        }
        w.tick();
        ui.after_tick();
        w.end_pass();
        ui.drawn(&w);
        // SYNDUMP_EVERY=DIR: every tick of ours, for finding where the two part.
        if let Some(to) = std::env::var_os("SYNDUMP_EVERY") {
            let mut out = String::new();
            w.snapshot(&mut out);
            std::fs::write(Path::new(&to).join(format!("{:05}", w.tick)), out)?;
        }
        // (The numbers come round again: a copy is one of the next few only.)
        let found = wanted.iter().skip(next).take(AHEAD);
        if let Some(n) = found.map(|c| c.0).position(|r| r == w.rng.0) {
            let path = wanted[next + n].1.display();
            next += n + 1;
            let mut out = String::new();
            w.snapshot(&mut out);
            std::fs::write(format!("{path}.ours"), out)?;
            // (For telling a copy taken in the middle of this tick.)
            std::fs::write(format!("{path}.before"), before)?;
            println!("tick {}: {path}", w.tick);
        }
    }
    Ok(())
}
