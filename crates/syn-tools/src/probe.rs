//! Single routines of a mission's asked a question, for checking against the
//! original: the view, the panel, the mouse on the map and on what is there.

use crate::{
    export::{palette, write_png},
    hand::Hand,
};
use anyhow::{bail, Context, Result};
use std::path::Path;
use syn_formats::{image::Indexed, load, map::Map, sprite, tiles::TileSet};

/// The view's routines run for a copy of the original's mission buffer
/// (its limits are in it), for re/dosview.py. A line of the standard input
/// each, an answer `x y` each:
///
/// * `scroll VX VY MX MY KEYS` — 0x1E400 once from that view, with the
///   mouse there and the arrow keys of KEYS held (1 up, 2 left, 4 down,
///   8 right);
/// * `set X Y` — 0x1E300;
/// * `agent X Y Z` / `scanner X Y Z` — a point brought into view, as for an
///   agent's place and as for the scanner's point.
pub fn view(dir: &Path, buffer: &Path) -> Result<()> {
    use syn_engine::{command::Asked, view::Arrows};
    let anims = syn_engine::load_anims(dir)?;
    let w = syn_engine::resume_world(dir, &std::fs::read(buffer)?, &anims)?;
    for line in std::io::stdin().lines() {
        let line = line?;
        let mut f = line.split_whitespace();
        let what = f.next().context("an empty line")?;
        let n: Vec<i32> = f.map(str::parse).collect::<Result<_, _>>()?;
        let need = |k: usize| {
            (n.len() == k)
                .then_some(())
                .context("wrong count of numbers")
        };
        let (x, y) = match what {
            "scroll" => {
                need(5)?;
                let keys = Arrows {
                    up: n[4] & 1 != 0,
                    left: n[4] & 2 != 0,
                    down: n[4] & 4 != 0,
                    right: n[4] & 8 != 0,
                };
                w.scroll((n[0] as i16, n[1] as i16), (n[2] as u16, n[3] as u16), keys)
            }
            "set" => {
                need(2)?;
                w.view_set((n[0] as i16, n[1] as i16))
            }
            "agent" | "scanner" => {
                need(3)?;
                let asked = Asked {
                    look_at: Some((n[0] as i16, n[1] as i16, n[2] as i16)),
                    unsigned: what == "scanner",
                };
                asked.view(&w).context("no view")?
            }
            _ => anyhow::bail!("{what}?"),
        };
        println!("{x} {y}");
    }
    Ok(())
}

/// The panel as the engine draws it for a copy of the original's mission
/// buffer and the hand's state beside it (a `ui` line as in a hand script,
/// see `Hand`), everything drawn afresh: for comparing with a picture of the
/// original's screen. Right where nothing drawn earlier shows through — at
/// the start of a mission, say.
pub fn panel(dir: &Path, buffer: &Path, hand: &str, pal: &str, out: &Path) -> Result<()> {
    use syn_engine::panel;
    let anims = syn_engine::load_anims(dir)?;
    let mut w = syn_engine::resume_world(dir, &std::fs::read(buffer)?, &anims)?;
    let mut h = Hand::read(&std::fs::read_to_string(hand)?, &mut w)?;
    let bank = syn_engine::Edition::in_dir(dir).pictures();
    let bank = sprite::SpriteBank::load(dir, bank, sprite::Encoding::Planar8)?;
    // A copy taken after a pass has begun but before its tick shows the
    // world a tick behind the picture that pass draws: SYNDUMP_TICKS_FIRST
    // runs that many ticks before the drawing.
    if let Ok(n) = std::env::var("SYNDUMP_TICKS_FIRST") {
        (0..n.parse::<u32>()?).for_each(|_| w.tick());
    }
    // Every button to be drawn, nothing remembered as drawn.
    let boxes = h.ui.agent_boxes.iter_mut().chain(&mut h.ui.weapon_boxes);
    boxes
        .chain([&mut h.ui.group_bar])
        .for_each(|b| b.redraw = 1);
    (h.ui.shown, h.ui.ammo_shown) = ([[0; 10]; 4], [0; 8]);
    h.weapon_pictures(&w);
    // With a view in the script the whole screen is drawn: the map's tiles,
    // the things and the team's marks first, then the panel over its left.
    let mut picture = match h.view {
        Some(_) => Indexed::new(syn_engine::screen::WIDTH, syn_engine::screen::HEIGHT),
        None => Indexed::new(panel::WIDTH, panel::HEIGHT),
    };
    let colour: u8 = std::env::var("SYNDUMP_COLOUR")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    // (In a network game a player's colour is its number: AR 0x26567.)
    let colours: Vec<u8> = match w.network {
        Some(_) => (0..8).collect(),
        None => vec![colour],
    };
    let mut pieces = syn_engine::command::Ui::first_draws();
    let blink = h.ui.blink;
    // What cannot be told from a copy: how the health bars stood when the
    // boxes were last drawn (a bar is blacked out from where it stood, and
    // the box's picture is not all black there). SYNDUMP_HEALTH_WAS gives
    // the four agents' health then: the panel is drawn with it first.
    if let Ok(v) = std::env::var("SYNDUMP_HEALTH_WAS") {
        let team: Vec<usize> = w.team().collect();
        let mut now = Vec::new();
        for (&i, was) in team.iter().zip(v.split_whitespace()) {
            if let syn_engine::Body::Ped(p) = &mut w.things[i].body {
                now.push((i, p.health));
                p.health = was.parse()?;
            }
        }
        pieces.extend(h.ui.draw(&w));
        for (i, health) in now {
            if let syn_engine::Body::Ped(p) = &mut w.things[i].body {
                p.health = health;
            }
        }
    }
    // The pass drawn is the one the copy was taken in: one count of the
    // blink, whatever was drawn to set the health bars up.
    h.ui.blink = blink;
    if let Some(view) = h.view {
        use syn_engine::screen;
        let tiles = syn_formats::tiles::TileSet::parse(&load(dir, "HBLK01.DAT")?)?;
        let mut blocks = Default::default();
        let mut tiles = screen::Tiles::new(&w.surface, &tiles, &mut blocks);
        screen::background(&mut picture, view, &mut tiles);
        let back = picture.clone();
        let things = w.things_drawn(view, &colours, &anims);
        screen::paint(&mut picture, &back, &things, &bank, &mut tiles);
        // A copy taken during the pass's drawing has the selected agent's
        // mark already moved on (if this was a pass it moves on in):
        // SYNDUMP_MARKS_BACK puts it back a frame first.
        let selected = w.players[w.ending.local].selected;
        if std::env::var("SYNDUMP_MARKS_BACK").is_ok() && h.ui.blink & 3 == 0 && selected >= 0 {
            let now = h.ui.marks[selected as usize & 3];
            let before = (0..anims.frames.len()).find(|&f| {
                anims.frames[f].next == now && anims.frames[now as usize].next == f as u16
            });
            if let Some(f) = before {
                h.ui.marks[selected as usize & 3] = f as u16;
            }
        }
        let marks = w.marks(&mut h.ui, view, &anims);
        screen::paint(&mut picture, &back, &marks, &bank, &mut tiles);
        // 0x4C32F copies the kept panel over the left 128: nothing of the
        // map shows there. (Colour 0 here until the panel's pieces come.)
        for y in 0..panel::HEIGHT {
            for x in 0..=panel::WIDTH {
                picture.set(x, y, 0);
            }
        }
    }
    pieces.extend(h.ui.draw(&w));
    let font = syn_formats::font::PanelFont::new(load(dir, "HREQ.DAT")?)?;
    let art = panel::Art {
        anims: &anims,
        bank: &bank,
        font: &font,
    };
    panel::paint(&mut picture, &pieces, &w, &colours, art)?;
    let scanned = w.scan(&mut h.ui);
    let window = syn_engine::scanner::WINDOW;
    panel::paint_in(&mut picture, window, &scanned, &w, &colours, art)?;
    // The pointer's routine and the line of words; with nothing said of the
    // mouse it is on the panel's corner.
    let pointed = w.point(&mut h.ui, &h.over.unwrap_or_default());
    panel::paint(&mut picture, &pointed, &w, &colours, art)?;
    println!("pointer {}", h.ui.pointer);
    // The colour numbers as they are, for comparing with the original's page.
    if let Ok(raw) = std::env::var("SYNDUMP_RAW") {
        std::fs::write(raw, &picture.pixels)?;
    }
    write_png(out, &picture, &palette(dir, pal)?)
}

/// The point of the map under the mouse (`pick.rs`), for checking against
/// the original: on each line of standard input the view's two words, the
/// mouse and the piece word (0x60B18) as it was before; out comes the point,
/// the piece word and the word at 0x60B0E.
pub fn pick(dir: &Path, map: &str) -> Result<()> {
    use syn_engine::pick::Picker;
    let surface = syn_engine::Surface::new(
        syn_engine::Edition::in_dir(dir),
        Map::parse(&load(dir, map)?)?,
        &load(dir, "COL01.DAT")?,
    )?;
    let tiles = TileSet::parse(&load(dir, "HBLK01.DAT")?)?;
    for line in std::io::stdin().lines() {
        let v: Vec<i32> = line?
            .split_whitespace()
            .map(|x| x.parse())
            .collect::<Result<_, _>>()?;
        let [vx, vy, mx, my, piece] = v[..] else {
            bail!("want: view-x view-y mouse-x mouse-y piece");
        };
        let mut p = Picker {
            piece: piece as u16,
            ground: 0,
        };
        let at = syn_engine::pick::of_screen((vx as i16, vy as i16), (mx as u16, my as u16));
        let got = p.point(at, &surface, &tiles);
        println!(
            "{} {} {} {} {}",
            got.at.0, got.at.1, got.at.2, p.piece, got.ground
        );
    }
    Ok(())
}

/// What the mouse is on (`World::over`), for checking against the original:
/// from a copy of its mission buffer, the view's two words and the mouse.
pub fn over(dir: &Path, buffer: &Path, rest: &[String]) -> Result<()> {
    let anims = syn_engine::load_anims(dir)?;
    let w = syn_engine::resume_world(dir, &std::fs::read(buffer)?, &anims)?;
    let v: Vec<i32> = rest.iter().map(|x| x.parse()).collect::<Result<_, _>>()?;
    let [vx, vy, mx, my] = v[..] else {
        bail!("want: view-x view-y mouse-x mouse-y");
    };
    let o = w.over((vx as i16, vy as i16), (mx as u16, my as u16), &anims);
    println!("{} {} {} {}", o.person, o.vehicle, o.weapon, o.last);
    Ok(())
}

/// The tune 0x10010 chooses for copies of the original's mission buffer: for
/// each `<buffer.bin> <selected agent> <outcome byte>` a line with the tune
/// — with something to play tunes on, and no tune of the mission's end due.
pub fn tune(dir: &Path, rest: &[String]) -> Result<()> {
    let anims = syn_engine::load_anims(dir)?;
    for copy in rest.chunks(3) {
        let [buffer, selected, outcome] = copy else {
            bail!("tune: <buffer.bin> <selected> <outcome> ...");
        };
        let mut w = syn_engine::resume_world(dir, &std::fs::read(buffer)?, &anims)?;
        let local = w.ending.local;
        w.players[local].selected = selected.parse()?;
        w.ending.flags = outcome.parse()?;
        w.sounds.music_device = true;
        w.music(|_| true);
        println!("{}", w.sounds.tune);
    }
    Ok(())
}

/// The music driver's register writes, for re/dromatch.py to set beside a
/// capture of the original's.
pub fn music(data: &Path, plan: &[String]) -> Result<()> {
    use syn_formats::xmidi::Timbres;
    let mut xmi = syn_formats::load(data, "SYNGAME.XMI")?;
    // SYNDUMP_MUSIC_SEQUENCE=N:FILE: FILE's bytes over the start of sequence
    // N's events, as re/dosseq.py puts them into the running original.
    if let Ok(patch) = std::env::var("SYNDUMP_MUSIC_SEQUENCE") {
        let (n, file) = patch
            .split_once(':')
            .context("SYNDUMP_MUSIC_SEQUENCE: N:FILE")?;
        let all = syn_formats::xmidi::sequences(&xmi)?;
        let old = &all
            .get(n.parse::<usize>()?)
            .context("no such sequence")?
            .events;
        let new = std::fs::read(file)?;
        let at = xmi.windows(old.len()).position(|w| w == &old[..]);
        let at = at
            .filter(|_| new.len() <= old.len())
            .context("the events do not fit")?;
        xmi[at..at + new.len()].copy_from_slice(&new);
    }
    let timbres = Timbres::new(syn_formats::load(data, "SAMPLE.AD")?);
    let mut chip: Vec<(u8, u8)> = Vec::new();
    let mut music = syn_music::Music::new(&xmi, &timbres, &mut chip)?;
    let mut step = 0u64;
    let out = |step: u64, chip: &mut Vec<(u8, u8)>| {
        for (register, value) in chip.drain(..) {
            println!("{step} {register:02x} {value:02x}");
        }
    };
    out(step, &mut chip);
    for pair in plan.chunks(2) {
        let [steps, tune] = pair else {
            bail!("music: a number of steps and a tune each time");
        };
        music.play(tune.parse()?, &mut chip);
        for _ in 0..steps.parse::<u64>()? {
            out(step, &mut chip);
            step += 1;
            music.serve(&mut chip);
        }
        out(step, &mut chip);
        if let Some(e) = &music.stopped {
            bail!("music: {e}");
        }
    }
    Ok(())
}
