//! syn-viewer — browse original Syndicate data in a window.
//!
//! Tab: switch mode (Map / Anim / Tiles)   Esc: the options, quitting among them
//! Map:   PgUp/PgDn map · N/B mission · P/O palette
//!        With no mission, or with C (the free camera) in one: arrows or a drag scroll,
//!        +/- zoom, Home recentre, G sprites · V markers · L paths.
//!        A mission is shown as the original's screen (640 x 400, as large as fits the
//!        window), made by the engine's own drawing; the mouse and the keys are the
//!        game's: the view moves with the mouse at an edge of the screen or the arrow
//!        keys; left click — walk there, go to a person, pick up a weapon, get into a
//!        vehicle (or out of it), select one of the team; right click — shoot; both
//!        buttons — panic; the panel's buttons and the scanner as in the original;
//!        1-4 select an agent; D blow up.
//!        Space run/pause · . single pass · R restart the mission · [ ] game speed
//!        Enter continue (ends a mission that is decided) · Backspace leave the mission
//!        F1 samples on/off · F2 tunes on/off · F5 the scanner's
//!        sound on/off — the original's keys. Q presses the bar that switches between
//!        one agent and the group.
//! Anim:  Left/Right file · Space pause · . step · [ ] speed
//! Tiles: P/O palette · +/- zoom · arrows scroll

mod app;
mod draw;
mod film;
mod snapshot;
mod title;

use anyhow::{Context, Result};
use app::App;
use draw::{RgbSprite, RgbTiles};
use film::AnimState;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    time::Instant,
};
use syn_engine::{command::Button, newgame::NewGame, screen, Edition, World};
use syn_formats::{
    fli,
    game::{self, Mission},
    image::Palette,
    load,
    map::Map,
    tiles::{TILE_H, TILE_W},
};
use syn_mission::{Files, Mission as Play, Quiet, Sound};
use syn_shell::{audio, scale, settings::Settings, BG};
use winit::{event_loop::EventLoop, keyboard::KeyCode};

const PALETTES: [&str; 6] = [
    "HPAL01.DAT",
    "HPAL02.DAT",
    "HPAL03.DAT",
    "HPAL04.DAT",
    "HPAL05.DAT",
    "HPALETTE.DAT",
];
/// The game's screen, in pixels.
const GAME: (usize, usize) = (screen::WIDTH, screen::HEIGHT);
// The simulation's rate: the original's main loop waits for the speed
// setting's worth of counts of its 72 Hz clock a pass (`ending::PACE`, 7, when
// a mission starts: 10.3 passes a second). The original's keys move the
// setting between 0 and 12 and below 3 it does not wait at all; here it stays
// between 3 and 12.
const PACE_RANGE: std::ops::RangeInclusive<u32> = 3..=12;
/// Each player's colour (the byte at +0xF of a player's record, which
/// chooses the agents' heads). A new game's local player has 0; the others'
/// are not known to the viewer and get their records' numbers.
const PLAYER_COLOURS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Map,
    Anim,
    Tiles,
}

struct Viewer {
    dir: PathBuf,
    mode: Mode,
    palettes: Vec<Palette>,
    pal_idx: usize,
    rgb_tiles: RgbTiles,
    maps: Vec<String>,
    map_idx: usize,
    map: Map,
    missions: Vec<String>,
    mission_idx: Option<usize>,
    mission: Option<Mission>,
    overlay: bool,
    paths: bool,
    /// What missions are run and drawn from.
    files: Rc<Files>,
    show_sprites: bool,
    animate: bool,
    next_anim_tick: Instant,
    /// Things bucketed by (tile x, tile y, layer z), so they draw inside the tile loop.
    buckets: HashMap<(usize, usize, usize), Vec<usize>>,
    /// The mission as the game runs it.
    play: Option<Play>,
    /// The game's keys pressed since its last pass.
    tapped: Vec<u8>,
    /// The window's size, for finding the game's mouse.
    win: (usize, usize),
    /// What the options overlay sets (`settings.rs`).
    settings: Settings,
    /// The mission's end has been spoken of.
    debriefed: bool,
    /// The mission's samples and what they are played on.
    audio: Option<audio::Audio>,
    /// Say on the standard output what order each pass makes and which
    /// sample it starts (SNAP_SOUNDS, for running without a window).
    talk: bool,
    /// A mission looked at with the free camera instead of as the game's
    /// screen; the mouse is then not the game's.
    free: bool,
    frame_cache: RefCell<HashMap<u16, Rc<RgbSprite>>>,
    cam: (f64, f64), // map-mode camera: top-left in world pixels
    tcam: (f64, f64),
    zoom: usize,
    keys: HashSet<KeyCode>,
    drag: Option<(f64, f64)>,
    mouse: (f64, f64),
    anim: AnimState,
    last_tick: Instant,
}

impl Viewer {
    fn new(dir: PathBuf) -> Result<Self> {
        let files = Rc::new(Files::load_of(&dir, Edition::in_dir(&dir))?);
        let palettes = PALETTES
            .iter()
            .map(|n| Ok(Palette::from_vga6(&load(&dir, n)?)?))
            .collect::<Result<Vec<_>>>()?;
        let mut names: Vec<String> = std::fs::read_dir(&dir)?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_ascii_uppercase())
            .collect();
        names.sort();
        let maps: Vec<String> = names
            .iter()
            .filter(|n| n.starts_with("MAP") && n.ends_with(".DAT"))
            .cloned()
            .collect();
        let anims: Vec<String> = names
            .iter()
            .filter(|n| load(&dir, n).map(|d| fli::is_anim(&d)).unwrap_or(false))
            .cloned()
            .collect();
        anyhow::ensure!(!maps.is_empty(), "no MAPxx.DAT in {}", dir.display());
        let missions: Vec<String> = names
            .iter()
            .filter(|n| n.starts_with("GAME") && n.ends_with(".DAT"))
            .cloned()
            .collect();
        let map = Map::parse(&load(&dir, &maps[0])?)?;
        let rgb_tiles = RgbTiles::new(&files.tiles, &palettes[0]);
        let mut v = Viewer {
            mode: Mode::Map,
            rgb_tiles,
            files,
            palettes,
            pal_idx: 0,
            maps,
            map_idx: 0,
            map,
            missions,
            mission_idx: None,
            mission: None,
            overlay: false,
            paths: false,
            show_sprites: true,
            animate: true,
            next_anim_tick: Instant::now(),
            buckets: HashMap::new(),
            play: None,
            tapped: Vec::new(),
            win: (screen::WIDTH, screen::HEIGHT),
            settings: Settings::load(),
            debriefed: false,
            audio: None,
            talk: std::env::var_os("SNAP_SOUNDS").is_some(),
            free: false,
            frame_cache: RefCell::new(HashMap::new()),
            cam: (0.0, 0.0),
            tcam: (0.0, 0.0),
            zoom: 2,
            keys: HashSet::new(),
            drag: None,
            // Until the window says where the mouse is: the screen's middle
            // (in a corner it would move the view).
            mouse: (screen::WIDTH as f64 / 2.0, screen::HEIGHT as f64 / 2.0),
            anim: AnimState {
                files: anims,
                idx: 0,
                data: vec![],
                frame: 0,
                player: fli::Player::new(320, 200),
                frames_total: 0,
                paused: false,
                fps: 12.0,
                next: Instant::now(),
            },
            last_tick: Instant::now(),
            dir,
        };
        v.load_anim(0)?;
        Ok(v)
    }

    fn world(&self) -> Option<&World> {
        self.play.as_ref().map(|p| &p.world)
    }

    /// A key of the game's pressed, and let go once a pass has seen it.
    fn tap(&mut self, byte: u8) {
        self.tapped.push(byte);
    }

    // ---------- map ----------
    fn world_size(&self) -> (usize, usize) {
        let m = &self.map;
        (
            (m.size_x + m.size_y) * 32 + TILE_W,
            (m.size_x + m.size_y) * 16 + m.size_z * 16 + TILE_H,
        )
    }
    fn world_origin(&self) -> (isize, isize) {
        (self.map.size_y as isize * 32, self.map.size_z as isize * 16)
    }
    fn recentre(&mut self, vw: usize, vh: usize) {
        let (w, h) = self.world_size();
        self.cam = ((w as f64 - vw as f64) / 2.0, (h as f64 - vh as f64) / 2.0);
    }
    fn set_map(&mut self, i: usize) -> Result<()> {
        self.map_idx = i % self.maps.len();
        self.map = Map::parse(&load(&self.dir, &self.maps[self.map_idx])?)?;
        self.mission = None;
        self.mission_idx = None;
        self.buckets.clear();
        // No mission: no world, and the mouse is the viewer's again.
        self.play = None;
        if let Some(a) = &self.audio {
            a.stop();
        }
        Ok(())
    }
    /// Load mission i and switch to the map it names. Returns the world-pixel
    /// centre of the player squad (people slots 0..4) to focus the camera on.
    fn set_mission(&mut self, i: usize) -> Result<Option<(f64, f64)>> {
        if self.missions.is_empty() {
            return Ok(None);
        }
        let i = i % self.missions.len();
        let m = Mission::parse(&load(&self.dir, &self.missions[i])?)?;
        let want = m.map_info.file();
        let mi = self
            .maps
            .iter()
            .position(|n| *n == want)
            .with_context(|| format!("{want} missing"))?;
        self.set_map(mi)?;
        let number: u16 = self.missions[i]
            .trim_start_matches("GAME")
            .trim_end_matches(".DAT")
            .parse()
            .with_context(|| format!("no number in {}", self.missions[i]))?;
        // (The palettes begin with those numbered 1 to 5.)
        if let Some(n) = Files::colours_of(number) {
            self.set_palette(n as usize - 1);
        }
        let squad: Vec<(f64, f64)> = m.people[..4]
            .iter()
            .filter(|p| p.is_live())
            .map(|p| self.world_px(p.pos))
            .collect();
        // A mission as the game starts it in a new game, with the world map
        // of a new game and the player in the mission's territory, so that
        // the days go by as in the original (a mission no territory has —
        // the numbers above 50 — has no calendar). The menus' share of the
        // first day is not counted: there are none.
        self.debriefed = false;
        let new_game = NewGame::first_of(self.files.edition);
        let here = u8::try_from(number)
            .ok()
            .and_then(syn_engine::newgame::territory_of);
        let calendar = here.map(|t| new_game.calendar(t));
        let mut play = Play::begin(
            self.files.clone(),
            number,
            &new_game.start(),
            calendar,
            PLAYER_COLOURS,
            0,
        )?;
        // The mission's samples (SOUND-0), and something to play them on.
        // Without the files a mission is silent.
        match &self.files.samples {
            Ok(bank) => {
                if self.audio.is_none() {
                    let a = audio::Audio::new(bank, audio::music_files(&self.dir, "SYNGAME.XMI"));
                    if let Some(why) = &a.silent {
                        eprintln!("no sound: {why}");
                    }
                    a.set_gains(audio::Gains::of(&self.settings));
                    self.audio = Some(a);
                }
                // (The original starts the music's driver once, with the
                // program; here a mission is come into from anywhere.)
                if let Some(a) = &self.audio {
                    match a.begin() {
                        Ok(()) => play.world.sounds.music_device = true,
                        Err(why) if a.silent.is_none() => eprintln!("no music: {why}"),
                        Err(_) => {}
                    }
                }
            }
            Err(e) => eprintln!("no sound: {e}"),
        }
        self.play = Some(play);
        self.rebuild_buckets();
        self.mission = Some(m);
        self.mission_idx = Some(i);
        Ok((!squad.is_empty()).then(|| {
            let n = squad.len() as f64;
            (
                squad.iter().map(|p| p.0).sum::<f64>() / n,
                squad.iter().map(|p| p.1).sum::<f64>() / n,
            )
        }))
    }
    /// World pixel of a thing's ground point. x/y: 256 per tile; z: 128 per map
    /// layer, and a thing at z stands on the top face of layer z/128 - 1 (verified:
    /// see syn-engine `Surface::layer_under`). The top face of a tile is the diamond whose top
    /// vertex is (32, 0) in the 64x48 tile image.
    fn world_px(&self, p: game::Pos) -> (f64, f64) {
        self.world_px_u(p.x as i32, p.y as i32, p.z as i32)
    }
    fn world_px_u(&self, x: i32, y: i32, z: i32) -> (f64, f64) {
        self.world_px_f(x as f64 / 256.0, y as f64 / 256.0, z as f64 / 256.0)
    }
    /// Same, with x/y in tiles and z in units of 256.
    fn world_px_f(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let (ox, oy) = self.world_origin();
        (
            (x - y) * 32.0 + 32.0 + ox as f64,
            (x + y) * 16.0 - (z * 2.0 - 1.0) * 16.0 + oy as f64,
        )
    }

    /// Is a mission being shown as the game's screen?
    fn in_game(&self) -> bool {
        self.mode == Mode::Map && self.play.is_some() && !self.free
    }

    /// Where the game's 640 x 400 screen lies in the window, by the
    /// settings.
    fn place(&self) -> scale::Rect {
        let s = &self.settings;
        scale::place(self.win, GAME, s.scaling, s.aspect)
    }

    /// The game's mouse (0x55390, 0x55392): the window's, on the game's
    /// screen. The original's goes from 0 to 0x27E across and 0 to 0x18E
    /// down — the last column and row the view moves at (`view::EDGE`) — so
    /// a mouse beyond the picture is at its edge.
    ///
    /// With the free camera the window's mouse is the viewer's: the game's
    /// then rests in the middle of its screen, where it moves nothing.
    fn game_mouse(&self) -> (u16, u16) {
        if self.free {
            return (screen::WIDTH as u16 / 2, screen::HEIGHT as u16 / 2);
        }
        self.place().pixel(self.mouse, GAME, syn_engine::view::EDGE)
    }

    /// The arrow keys held, which move the view like the mouse at an edge
    /// (with the free camera they move that instead).
    fn arrows(&self) -> [(u8, bool); 4] {
        let held = |k| !self.free && self.keys.contains(&k);
        [
            (0x48, held(KeyCode::ArrowUp)),
            (0x4B, held(KeyCode::ArrowLeft)),
            (0x4D, held(KeyCode::ArrowRight)),
            (0x50, held(KeyCode::ArrowDown)),
        ]
    }

    /// A click on the panel at a place of the original's screen, made and
    /// let go at once.
    fn panel_click(&mut self, b: Button, at: (u16, u16)) {
        if let Some(play) = self.play.as_mut() {
            play.press(b, at);
            play.release(b);
        }
    }

    /// One pass of the game's main loop (`syn_mission`), with the window's
    /// mouse and arrow keys.
    fn pass(&mut self) {
        let (mouse, arrows) = (self.game_mouse(), self.arrows());
        let Some(play) = self.play.as_mut() else {
            return;
        };
        play.mouse = mouse;
        for (byte, down) in arrows {
            play.key(if down { byte } else { byte | 0x80 });
        }
        let mut quiet = Quiet;
        let sound: &mut dyn Sound = match self.audio.as_mut() {
            Some(a) => a,
            None => &mut quiet,
        };
        let tapped = std::mem::take(&mut self.tapped);
        tapped.iter().for_each(|&b| play.key(b));
        let step = play.pass(sound);
        tapped.iter().for_each(|&b| play.key(b | 0x80));
        let Some(step) = step else {
            // 0x10325: the debriefing — what the mission's end would do to
            // the new game's roster, money and world map. Said once, and
            // not carried anywhere: that is the game's. (The mission is
            // over: that those brought home follow nobody after it changes
            // nothing.)
            if self.talk && !self.debriefed {
                self.debriefed = true;
                let w = &mut play.world;
                let new = NewGame::first_of(w.edition());
                let mut roster = new.rosters[0];
                let mut money = w.calendar.as_ref().map_or(new.money(), |c| c.money);
                let tally = w.debrief(&mut roster, &mut money);
                let alive = roster.iter().filter(|r| r.health >= 0).count();
                println!(
                    "debriefing: outcome {:#x}; {} brought home ({} into the roster), {} paid, money {money}; {alive} agents in the roster",
                    w.ending.flags, tally.persuaded, tally.recruited, tally.paid
                );
            }
            return;
        };
        if let Some(why) = step.music_lost {
            eprintln!("music stopped: {why}");
        }
        if self.talk {
            let tick = play.world.tick;
            if let Some(o) = step.order {
                println!(
                    "pass {tick}: order {:#x} ({}, {}, {})",
                    o.code, o.a, o.b, o.c
                );
            }
            if let Some(n) = step.sample {
                println!("pass {tick}: sample {n} started");
            }
            if let Some(n) = step.tune {
                println!("pass {tick}: tune {n}");
            }
        }
    }

    /// Sort visible things into (tile x, tile y, layer) so they draw inside the tile loop.
    fn rebuild_buckets(&mut self) {
        self.buckets.clear();
        let Some(Play { world: w, .. }) = &self.play else {
            return;
        };
        for (i, a) in w.things.iter().enumerate().filter(|(_, a)| a.visible()) {
            let (x, y, l) = a.tile();
            self.buckets
                .entry((x.max(0) as usize, y.max(0) as usize, l.max(0) as usize))
                .or_default()
                .push(i);
        }
    }

    fn set_palette(&mut self, i: usize) {
        self.pal_idx = i % self.palettes.len();
        self.rgb_tiles = RgbTiles::new(&self.files.tiles, &self.palettes[self.pal_idx]);
        self.frame_cache.borrow_mut().clear();
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--snapshot") {
        return snapshot::snapshot(&args);
    }
    let dir = args.get(1).map(PathBuf::from).or_else(syn_formats::data_dir).context(
        "game data not found: pass the DATA dir as an argument, set SYNDICATE_DATA, or run from the repo root with ./syndicate/SYNDICAT/DATA present",
    )?;
    let mut app = App::new(Viewer::new(dir)?);
    EventLoop::new()?.run_app(&mut app)?;
    Ok(())
}
