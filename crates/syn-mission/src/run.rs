//! The main loop: see the crate's head.

use std::rc::Rc;

use syn_engine::{
    ahead::fair,
    between::{Places, WHOLE},
    blocks::Blocks,
    calendar::Calendar,
    command::{weapon_box, Arm, Button, Input, Ui, AGENT_BOX, GROUP_BAR},
    cutaway::Cutaway,
    ending::{bit, PACE},
    glow::{Glow, Lamp, Light},
    network::{Company, Sent, Turn},
    orders::Order,
    pace::{Keys, Limiter, Switches},
    panel::{self, Draw},
    pick::{self, Target},
    pointer,
    reach::Hints,
    scanner,
    screen::{self, Art, Mark, Tiles},
    sound::{Playback, FIRST_PASS},
    start::Start,
    together::{Together, ENOUGH},
    view::{Arrows, EDGE},
    World,
};
use syn_formats::{game, image::Indexed, load, map::Map, Error};

use crate::Files;

/// The mission's screen.
pub const GAME: (usize, usize) = (screen::WIDTH, screen::HEIGHT);

/// The keys the loop reads itself, by the keyboard's bytes.
mod key {
    pub const ESCAPE: u8 = 0x01;
    pub const ONE: u8 = 0x02;
    pub const E: u8 = 0x12;
    pub const R: u8 = 0x13;
    pub const T: u8 = 0x14;
    pub const P: u8 = 0x19;
    pub const S: u8 = 0x1F;
    pub const D: u8 = 0x20;
    pub const C: u8 = 0x2E;
    pub const SPACE: u8 = 0x39;
    pub const F3: u8 = 0x3D;
    pub const F4: u8 = 0x3E;
    pub const F10: u8 = 0x44;
    pub const UP: u8 = 0x48;
    pub const LEFT: u8 = 0x4B;
    pub const RIGHT: u8 = 0x4D;
    pub const DOWN: u8 = 0x50;
}

/// What a mission's sounds are played on.
pub trait Sound {
    /// How the sample started last stands.
    fn status(&mut self) -> Playback;
    fn start(&mut self, sample: u8);
    /// 0x3B8A0 and 0x3BA10: this tune from its beginning unless it is the
    /// one noted (negative: none); whether it is being played.
    fn tune(&mut self, tune: i8) -> bool;
    /// The pause key: everything stopped where it is (0x3B990, 0x38890),
    /// or going on (0x3B9D0, 0x388C0).
    fn hold(&mut self, held: bool);
    /// The sample playing stopped (AR 0x39F40).
    fn silence(&mut self) {}
    /// Why the music had to be given up, if it was.
    fn music_lost(&mut self) -> Option<String> {
        None
    }
}

/// Nothing to play sounds on: a sample has played out at once.
pub struct Quiet;

impl Sound for Quiet {
    fn status(&mut self) -> Playback {
        Playback::Done
    }
    fn start(&mut self, _: u8) {}
    fn tune(&mut self, _: i8) -> bool {
        false
    }
    fn hold(&mut self, _: bool) {}
}

/// The other machines of a network game: how the orders of all come here.
pub trait Others {
    /// How many turns have come: the orders of so many passes.
    fn come(&self) -> usize;
    /// One of those.
    fn turn(&self, n: usize) -> Turn;
    /// An order of the player's here, to come back in a turn.
    fn give(&mut self, order: Sent);
    /// So many turns are played, and what the mission is by then.
    fn played(&mut self, turns: usize, digest: u32);
}

/// How the loop is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// The mission no longer runs: on to the debriefing (0x10325).
    Over,
    /// F10: back to the screens with nothing brought home (0x102FC).
    Dropped,
}

/// So many passes of a panel that is not the mission's, with nothing on its way, and it is made
/// anew. (One or two there are whenever an agent is chosen.)
const STALE: u8 = 4;

/// What a step did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// A pass was drawn.
    pub drawn: bool,
    pub out: Option<Out>,
    /// The order the hand made, the sample started, the tune changed to.
    pub order: Option<Order>,
    pub sample: Option<u8>,
    pub tune: Option<i8>,
    /// The music was given up.
    pub music_lost: Option<String>,
    /// The looks taken at the keys (`syn_engine::pace::LOOKS` to a pass).
    pub looked: u32,
}

/// Where in a pass the loop stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Top,
    /// 0x18810's keys and wait.
    Limiter,
    /// 0x105EB: the pause key, and how far its loop has got (1 to 3).
    Pause(u8),
    /// 0x10DF6: until Space and Escape are both up.
    KeysUp,
    Drawing,
}

pub struct Mission {
    files: Rc<Files>,
    pub number: u16,
    pub world: World,
    pub ui: Ui,
    /// Each player's colour (+0xF of its record), which chooses the
    /// agents' heads.
    colours: [u8; 8],
    /// The mouse (0x55390, 0x55392), 0 to 0x27E and 0 to 0x18E.
    pub mouse: (u16, u16),
    /// The keys held. Most are looked at once a pass, so a tap between two
    /// looks is lost, as in the original; whoever has the keyboard can
    /// keep a key down long enough.
    keys: Keys,
    limiter: Limiter,
    at: At,
    /// The panel as the passes so far have left it.
    panel: Indexed,
    /// What is drawn over a copy of the panel each time: the agents in
    /// their boxes, the pointer's pieces; and the scanner.
    figures: Vec<Draw>,
    scanned: Vec<Draw>,
    /// The panel with all of that, as the last pass drew it.
    shown: Indexed,
    /// The map's part as the last pass drew it.
    page: Indexed,
    /// What that drawing found under the mouse (0x1D450, 0x11EA0): the next
    /// pass's hand goes by it.
    seen: Input,
    picker: pick::Picker,
    /// The map opened round agents out of sight, if that is wanted; the
    /// original does nothing of the kind.
    pub show_hidden: bool,
    /// The line of words in the port's own letters (`syn_engine::letters`).
    pub clear_font: bool,
    /// Fires, blasts and shots light what is round them (`syn_engine::glow`).
    pub lights: bool,
    /// What a Persuadertron in hand reaches, and whom, is shown (`syn_engine::reach`).
    pub reach: bool,
    /// The player goes by the name for it (0x60B48): C wins the mission. In
    /// *American Revolt* it
    /// takes that for E, R and S together, which put the team in again, and
    /// for E and T with a click, which put the agent there.
    pub cheat: bool,
    cutaway: Cutaway,
    /// The tiles drawn so far.
    blocks: Blocks,
    /// The marks over the team as the last pass drew them, and where everything was then.
    marks: Vec<Mark>,
    drawn: Places,
    glow: Glow,
    /// What gave light as the last pass was drawn, and what does by now: as of that tick.
    lamps: Vec<Lamp>,
    lamps_now: (u64, Vec<Lamp>),
    /// The light on the last pass's picture.
    light: Option<Light>,
    hints: Option<Hints>,
    /// Played with others: how far it is.
    network: Option<Pace>,
    /// Of several with one team: the player here is on the way out, alone.
    gone: bool,
    /// With others: for how many passes running the panel has not been what the mission is.
    stale: u8,
    /// Escape was down at the last look, and Space.
    were: (bool, bool),
}

/// A button of the panel: an agent's box, the bar between one and all, a weapon's box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    Agent(usize),
    Group,
    Weapon(usize),
}

/// How a network game keeps up with the turns that come.
#[derive(Debug, Clone, Copy)]
struct Pace {
    /// The turns played; whether the others have been told the mission is here.
    turns: usize,
    told: bool,
    /// The fewest there were in hand at a pass's start, of the last so many
    /// passes: more than none all the time, and it could be nearer.
    spare: usize,
    passes: u32,
}

impl Pace {
    const START: Pace = Pace {
        turns: 0,
        told: false,
        spare: usize::MAX,
        passes: 0,
    };
}

/// So many turns in hand and the pictures are left out until they are played.
const BEHIND: usize = 6;
/// As many at most in one step, for the window to be looked after between.
const AT_ONCE: usize = 400;
/// The passes over which it is seen how many turns lie waiting.
const LOOK: u32 = 64;

fn map_art<'a>(files: &'a Files, colours: &'a [u8]) -> Art<'a> {
    Art {
        colours,
        anims: &files.anims,
        sprites: &files.sprites,
        tiles: &files.tiles,
    }
}

impl Mission {
    /// Order 1, which the first pass's orders carry out: the mission's
    /// files read, the computer players' agents and the team put in, the
    /// screen set up. `ticks` is the timer now.
    pub fn begin(
        files: Rc<Files>,
        number: u16,
        start: &Start,
        calendar: Option<Calendar>,
        colours: [u8; 8],
        ticks: u32,
    ) -> Result<Mission, Error> {
        Mission::set_up(files, number, calendar, colours, ticks, |w| {
            w.begin_mission(number, start)
        })
    }

    /// The same of a network game (`syn_engine::network`): `you` is the number
    /// of the player here. The players' colours are their numbers (AR 0x26567).
    pub fn begin_network(
        files: Rc<Files>,
        number: u16,
        companies: &[Company],
        you: usize,
        calendar: Option<Calendar>,
        ticks: u32,
    ) -> Result<Mission, Error> {
        let colours = std::array::from_fn(|n| n as u8);
        let mut m = Mission::set_up(files, number, calendar, colours, ticks, |w| {
            w.ending.local = you;
            w.begin_network(number, companies)
        })?;
        m.network = Some(Pace::START);
        Ok(m)
    }

    /// A mission of the campaign for several players with one team
    /// (`syn_engine::together`), `you` the number of the one here.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_together(
        files: Rc<Files>,
        number: u16,
        start: &Start,
        calendar: Calendar,
        colours: [u8; 8],
        (players, you): (usize, usize),
        ticks: u32,
    ) -> Result<Mission, Error> {
        let mut m = Mission::set_up(files, number, Some(calendar), colours, ticks, |w| {
            w.begin_mission(number, start);
            w.begin_together(players, you);
        })?;
        m.network = Some(Pace::START);
        Ok(m)
    }

    fn together(&self) -> Option<&Together> {
        self.world.together.as_ref()
    }

    /// The clock a mission's end goes by. Where several have to see the same end
    /// in the same pass it is what the passes make of it.
    fn clock(&self, ticks: u32) -> u32 {
        match self.together() {
            Some(_) => self.world.tick as u32 * PACE,
            None => ticks,
        }
    }

    fn set_up(
        files: Rc<Files>,
        number: u16,
        calendar: Option<Calendar>,
        colours: [u8; 8],
        ticks: u32,
        begin: impl FnOnce(&mut World),
    ) -> Result<Mission, Error> {
        let m = game::Mission::parse(&load(&files.dir, &format!("GAME{number:02}.DAT"))?)?;
        let map = Map::parse(&load(&files.dir, &m.map_info.file())?)?;
        let mut world = World::new(files.edition, &m, map, &files.kinds, &files.anims)?;
        begin(&mut world);
        world.calendar = calendar;
        world.ending.clock = ticks;
        if let Ok(bank) = &files.samples {
            world.load_sounds(bank);
        }
        // 0x2C640: the first of the team picked and brought into view (a
        // team with no such agent leaves the view where 0x1E300 would put
        // a view of 0).
        let (ui, asked) = Ui::begin(&world);
        world.view = asked.view(&world).unwrap_or_else(|| world.view_set((0, 0)));
        let mut panel = Indexed::new(panel::WIDTH, panel::HEIGHT);
        let first = Ui::first_draws();
        panel::paint(&mut panel, &first, &world, &colours, files.art(false))?;
        let drawn = world.places(world.view);
        let mut mission = Mission {
            files,
            number,
            world,
            ui,
            colours,
            mouse: (GAME.0 as u16 / 2, GAME.1 as u16 / 2),
            keys: [false; 0x80],
            limiter: Limiter::begin(ticks),
            at: At::Top,
            shown: panel.clone(),
            panel,
            figures: Vec::new(),
            scanned: Vec::new(),
            page: Indexed::new(GAME.0, GAME.1),
            seen: Input::default(),
            picker: Default::default(),
            show_hidden: false,
            clear_font: false,
            lights: false,
            reach: false,
            cheat: false,
            cutaway: Cutaway::default(),
            blocks: Blocks::default(),
            marks: Vec::new(),
            drawn,
            glow: Glow::default(),
            lamps: Vec::new(),
            lamps_now: (0, Vec::new()),
            light: None,
            hints: None,
            network: None,
            gone: false,
            stale: 0,
            were: (false, false),
        };
        mission.draw_page(false);
        Ok(mission)
    }

    /// The keyboard's byte for a key (0x27CC9): with 0x80 it comes up.
    pub fn key(&mut self, byte: u8) {
        self.keys[(byte & 0x7F) as usize] = byte & 0x80 == 0;
    }

    /// Whether the loop waits for this key to be up, or looks at it no more: nothing is
    /// to be gained by its staying down.
    pub fn done_with(&self, byte: u8) -> bool {
        match self.at {
            At::Limiter => self.limiter.waits_for() == Some(byte),
            At::Pause(n) => byte != key::P || n != 2,
            At::KeysUp => true,
            At::Top | At::Drawing => false,
        }
    }

    pub fn press(&mut self, b: Button, at: (u16, u16)) {
        self.ui.press(b, (at.0.min(EDGE.0), at.1.min(EDGE.1)));
    }

    pub fn release(&mut self, b: Button) {
        self.ui.release(b);
    }

    /// What F1 to F5 change, as it stands.
    pub fn switches(&self) -> Switches {
        let s = &self.world.sounds;
        Switches {
            samples: s.on,
            music: s.music_on,
            ring: s.ring,
            speed: self.world.ending.pace,
        }
    }

    pub fn switch(&mut self, to: Switches) {
        let s = &mut self.world.sounds;
        (s.on, s.music_on, s.ring) = (to.samples, to.music, to.ring);
        self.world.ending.pace = to.speed;
    }

    /// The loop, until it has drawn a pass, is left, or has to wait for the
    /// timer (`ticks`, 72.8 a second) or a key.
    pub fn step(&mut self, ticks: u32, sound: &mut dyn Sound) -> Step {
        self.step_with(ticks, sound, None)
    }

    /// The same with the others of a network game, which must be there if it
    /// is one. A pass is then a turn, and waits until that has come; nobody's
    /// keys pause it or change its speed.
    pub fn step_with<'o>(
        &mut self,
        ticks: u32,
        sound: &mut dyn Sound,
        mut others: Option<&mut (dyn Others + 'o)>,
    ) -> Step {
        let mut step = Step::default();
        loop {
            match self.at {
                At::Top => {
                    let f10 = self.keys[key::F10 as usize] && self.together().is_none();
                    let dropped = f10 || self.gone;
                    if f10 && self.network.is_some() {
                        self.world.quit_key();
                    }
                    if dropped || !self.world.ending.running() {
                        step.out = Some(self.leave(sound));
                        return step;
                    }
                    self.world.ending.clock = self.clock(ticks);
                    if let Some(others) = &mut others {
                        if !self.keep_up(*others) {
                            return step;
                        }
                    }
                    self.first_half(sound, &mut step, others.as_deref_mut());
                    step.looked += 1;
                    self.at = At::Limiter;
                }
                At::Limiter => {
                    let was = self.switches();
                    let (mut s, mut keys) = (was, self.keys);
                    if self.network.is_some() {
                        (keys[key::F3 as usize], keys[key::F4 as usize]) = (false, false);
                    }
                    let through = self.limiter.through(&keys, ticks, &mut s);
                    self.switch(s);
                    let hurry = others.as_ref().is_some_and(|o| self.hurries(o.come()));
                    if !through && !hurry {
                        return step;
                    }
                    if !through {
                        self.limiter = Limiter::begin(ticks);
                    }
                    step.looked += 1;
                    if let (Some(_), Some(others)) = (self.together(), &mut others) {
                        self.ways_out(*others);
                        self.rest_together();
                        self.at = At::Drawing;
                        continue;
                    }
                    if self.network.is_some() {
                        self.at = self.judge(ticks);
                        continue;
                    }
                    self.world.day_pass();
                    if self.keys[key::P as usize] {
                        sound.hold(true);
                        self.at = At::Pause(1);
                        continue;
                    }
                    self.at = self.judge(ticks);
                }
                At::Pause(n) => {
                    // Up, down again and up again.
                    match (n, self.keys[key::P as usize]) {
                        (1, false) => self.at = At::Pause(2),
                        (2, true) => self.at = At::Pause(3),
                        (3, false) => {
                            sound.hold(false);
                            self.at = self.judge(ticks);
                        }
                        _ => return step,
                    }
                }
                At::KeysUp => {
                    if self.done_keys() {
                        return step;
                    }
                    self.world.continue_key();
                    self.at = At::Drawing;
                }
                At::Drawing => {
                    self.drawing();
                    self.at = At::Top;
                    step.drawn = true;
                    return step;
                }
            }
        }
    }

    /// One whole pass with no timer, no keys of the loop's own and no wait:
    /// for a caller with its own pace (the viewer). `None` once the mission
    /// no longer runs.
    pub fn pass(&mut self, sound: &mut dyn Sound) -> Option<Step> {
        if !self.world.ending.running() {
            self.leave(sound);
            return None;
        }
        let mut step = Step::default();
        self.first_half(sound, &mut step, None);
        self.world.end_pass();
        self.drawing();
        step.drawn = true;
        Some(step)
    }

    /// 0x102E9: the tune stopped.
    fn leave(&mut self, sound: &mut dyn Sound) -> Out {
        self.world.music_stop();
        sound.tune(self.world.sounds.tune);
        match self.world.ending.running() {
            true => Out::Dropped,
            false => Out::Over,
        }
    }

    /// The pause key has stopped it: no other key is looked at.
    pub fn paused(&self) -> bool {
        matches!(self.at, At::Pause(_))
    }

    /// The last pass is all done, and no other begun.
    pub fn between_passes(&self) -> bool {
        self.at == At::Top
    }

    fn done_keys(&self) -> bool {
        self.keys[key::SPACE as usize] || self.keys[key::ESCAPE as usize]
    }

    /// 0x1067E on: Escape leaves a mission that is not decided, before the
    /// objectives are looked at; Space or Escape ends one that was decided
    /// in an earlier pass, once both are up.
    fn judge(&mut self, clock: u32) -> At {
        let decided = self.world.ending.flags & (bit::DONE | bit::FAILED) != 0;
        if !decided && self.keys[key::ESCAPE as usize] {
            self.world.ending.clock = clock;
            self.world.quit_key();
            return At::Drawing;
        }
        // 0x10D77.
        self.world.ending.win_key = self.cheat && self.keys[key::C as usize];
        self.world.judge_at(clock);
        match decided && self.done_keys() {
            true => At::KeysUp,
            false => At::Drawing,
        }
    }

    /// What ends a pass of several with one team, whether it is seen or not: the
    /// calendar and the look at the objectives, by a clock all have.
    fn rest_together(&mut self) {
        self.world.day_pass();
        let clock = self.clock(0);
        self.world.judge_at(clock);
    }

    /// Escape (or F10) and Space of a mission for several with one team. Undecided,
    /// whoever's campaign it is ends it for all, and any other goes alone; decided, each
    /// says so on having seen enough. Who has said so and presses Escape again
    /// does not wait.
    fn ways_out(&mut self, others: &mut dyn Others) {
        let held = |k: u8| self.keys[k as usize];
        let now = (held(key::ESCAPE) || held(key::F10), held(key::SPACE));
        let was = std::mem::replace(&mut self.were, now);
        let (escape, space) = (now.0 && !was.0, now.1 && !was.1);
        let Some(t) = self.together() else { return };
        let decided = self.world.ending.flags & (bit::DONE | bit::FAILED) != 0;
        let (first, said) = (t.you == 0, t.enough[t.you]);
        if escape && !first && (!decided || said) {
            self.gone = true;
        } else if escape || (space && decided && !said) {
            others.give(Sent {
                order: ENOUGH,
                purse: 0,
            });
        }
    }

    /// Whether the next turn is here; if many are, all but the last few of them
    /// played with nothing seen or heard.
    fn keep_up(&mut self, others: &mut dyn Others) -> bool {
        let Some(mut p) = self.network else {
            return true;
        };
        let come = others.come();
        if !std::mem::replace(&mut p.told, true) {
            others.played(0, self.world.digest());
        }
        if come > p.turns + BEHIND {
            let to = (come - 1).min(p.turns + AT_ONCE);
            while p.turns < to && !self.over() {
                self.replay_tick(&others.turn(p.turns));
                p.turns += 1;
                if p.turns == to {
                    others.played(p.turns, self.world.digest());
                }
                self.replay_rest();
            }
            (p.spare, p.passes) = (usize::MAX, 0);
            self.world.sounds.asked.fill((0, 0));
        }
        self.network = Some(p);
        // (There is more to be caught up with first, or none yet.)
        !self.over() && come > p.turns && come <= p.turns + BEHIND
    }

    /// Over for all of several with one team: there are no more turns to it.
    fn over(&self) -> bool {
        self.together().is_some() && !self.world.ending.running()
    }

    /// A pass of which only the mission is kept.
    fn replay_tick(&mut self, turn: &Turn) {
        let w = &mut self.world;
        if w.tick > 0 {
            w.count_pass();
        }
        w.take_turn(turn);
        if w.together.is_some() {
            w.think();
        }
        w.tick();
        w.sounds.cut = false;
        self.ui.after_tick();
    }

    fn replay_rest(&mut self) {
        if self.together().is_some() {
            return self.rest_together();
        }
        let clock = self.world.ending.clock;
        self.world.judge_at(clock);
    }

    /// Whether the pass's time is to be cut short: turns lie waiting that need not.
    fn hurries(&mut self, come: usize) -> bool {
        let Some(p) = &mut self.network else {
            return false;
        };
        let waiting = come.saturating_sub(p.turns);
        p.spare = p.spare.min(waiting);
        if waiting > 2 {
            return true;
        }
        if p.passes < LOOK {
            return false;
        }
        p.passes = 0;
        std::mem::replace(&mut p.spare, usize::MAX) > 0
    }

    /// 0x10221 to 0x10258.
    fn first_half<'o>(
        &mut self,
        sound: &mut dyn Sound,
        step: &mut Step,
        mut others: Option<&mut (dyn Others + 'o)>,
    ) {
        let w = &mut self.world;
        if w.tick > 0 {
            let down = |k: u8| self.keys[k as usize];
            let inp = Input {
                destruct: down(key::D),
                // (Each of the four writes the pick: the last wins.)
                pick_key: (1..=4).rev().find(|&n| down(key::ONE - 1 + n as u8)),
                // 0x2D6A7 (AR 0x2ECC0).
                reinforce: (self.cheat || !w.edition().revolt())
                    && [key::R, key::E, key::S].into_iter().all(down),
                // AR 0x2ECF7.
                transport: self.cheat && down(key::E) && down(key::T),
                mouse: self.mouse,
                ..self.seen
            };
            // (With others the hand sees its orders on their way as carried out: `ahead`.)
            // What the hand foresaw is not always what came: an order is lost, or is carried out
            // in a mission that is no longer the one it was made in. The hand then chooses its
            // agent again, which makes the panel anew from what there is.
            let seen = w.foreseen();
            let stale = others.is_some() && seen.is_none() && w.panel_is_stale(&self.ui);
            self.stale = if stale { self.stale + 1 } else { 0 };
            if w.lost_orders() || self.stale >= STALE {
                (self.ui.chosen, self.stale) = (true, 0);
            }
            let (order, asked) = match seen {
                Some(mut seen) => {
                    let out = seen.command(&mut self.ui, &inp);
                    w.hand_of(&seen);
                    out
                }
                None => w.command(&mut self.ui, &inp),
            };
            if order.code != 0 {
                step.order = Some(order);
                if let Some(others) = &mut others {
                    let sent = w.sent(order);
                    // (What no one would be told is not said.)
                    if fair(&sent, w.together.is_some()) {
                        others.give(sent);
                        w.given(sent);
                    }
                } else if w.obey(&mut self.ui, order) {
                    let first = Ui::first_draws();
                    let art = self.files.art(self.clear_font);
                    self.panel.pixels.fill(0);
                    // (The pictures are the ones the mission began with.)
                    let _ = panel::paint(&mut self.panel, &first, w, &self.colours, art);
                }
            }
            // 0x1E300: a place the hand asked to be brought into view.
            if let Some(view) = asked.view(w) {
                w.view = view;
            }
        }
        match (&mut others, &mut self.network) {
            (Some(others), Some(p)) => {
                w.take_turn(&others.turn(p.turns));
                if w.together.is_some() {
                    w.think();
                }
                w.tick();
                p.turns += 1;
                p.passes += 1;
                others.played(p.turns, w.digest());
            }
            _ => {
                w.think();
                w.tick();
            }
        }
        if std::mem::take(&mut w.sounds.cut) {
            sound.silence();
        }
        self.ui.after_tick();
        if w.tick >= FIRST_PASS {
            step.sample = w.sound_pass(sound.status());
            if let Some(n) = step.sample {
                sound.start(n);
            }
        }
        let before = w.sounds.tune;
        w.music(|tune| sound.tune(tune));
        sound.tune(w.sounds.tune);
        step.tune = (w.sounds.tune != before).then_some(w.sounds.tune);
        step.music_lost = sound.music_lost();
        if step.music_lost.is_some() {
            w.sounds.music_device = false;
        }
    }

    /// The drawing that ends a pass (0x1028E on): the view moved by the
    /// mouse and the arrow keys (0x1E400, twice), the map and the things,
    /// the team's marks, the panel and the scanner — and the sounds all of
    /// that asks for — then what is under the mouse, and the pointer.
    fn drawing(&mut self) {
        let held = |k: u8| self.keys[k as usize];
        let arrows = Arrows {
            up: held(key::UP),
            left: held(key::LEFT),
            down: held(key::DOWN),
            right: held(key::RIGHT),
        };
        let view = self.world.view;
        for _ in 0..2 {
            self.world.view = self.world.scroll(self.world.view, self.mouse, arrows);
        }
        self.draw_page(true);
        let files = self.files.clone();
        let (w, ui) = (&mut self.world, &mut self.ui);
        // The team's marks (0x1DCB0), before the blink is counted.
        self.marks = w.marks_shown(ui, &files.anims);
        let marks = w.marks_drawn(&self.marks, w.view, &files.anims);
        let back = self.page.clone();
        let mut tiles = Tiles::new(&w.surface, &files.tiles, &mut self.blocks);
        screen::paint(&mut self.page, &back, &marks, &files.sprites, &mut tiles);
        // The panel: the pieces that have changed, onto the picture kept.
        // (A sprite the data does not have is the only way the painting
        // fails, here and below; the piece is then left undrawn.)
        // (Of the hand's own, as the hand sees it.)
        let drawn = match w.foreseen() {
            Some(seen) => ui.draw(&seen),
            None => ui.draw(w),
        };
        w.hear(&drawn, &files.anims);
        let (figures, kept): (Vec<_>, Vec<_>) = drawn.into_iter().partition(Draw::passing);
        self.figures = figures;
        self.scanned = w.scan(ui);
        w.hear(&self.scanned, &files.anims);
        let art = files.art(self.clear_font);
        let _ = panel::paint(&mut self.panel, &kept, w, &self.colours, art);
        self.look();
        self.figures
            .extend(self.world.point(&mut self.ui, &self.seen));
        self.shown = self.panel_now();
        self.drawn = self.world.places(view);
        self.light = None;
        if self.lights {
            // (As it is drawn, not as the last pass left it: all of the way.)
            let lamps = self.shining();
            self.light = self.light_at(WHOLE, &lamps, &lamps);
            self.lamps = lamps;
        } else {
            self.lamps.clear();
        }
        self.hints = self.hints_between(WHOLE);
    }

    /// What gives light now.
    fn shining(&mut self) -> Vec<Lamp> {
        let tick = self.world.tick;
        if self.lamps_now.0 != tick {
            let art = map_art(&self.files, &self.colours);
            self.lamps_now = (tick, self.world.lamps(&mut self.glow, art));
        }
        self.lamps_now.1.clone()
    }

    fn light_at(&mut self, part: i32, before: &[Lamp], now: &[Lamp]) -> Option<Light> {
        let art = map_art(&self.files, &self.colours);
        self.glow.light(
            &self.world,
            &self.drawn,
            part,
            (before, now),
            &self.cutaway,
            &self.marks,
            art,
            &mut self.blocks,
        )
    }

    /// The light on `picture`, if there is any.
    pub fn light(&self) -> Option<&Light> {
        self.light.as_ref()
    }

    /// The light on `picture_between`.
    pub fn light_between(&mut self, part: i32) -> Option<Light> {
        if !self.lights {
            return None;
        }
        let (before, now) = (std::mem::take(&mut self.lamps), self.shining());
        let light = self.light_at(part, &before, &now);
        self.lamps = before;
        light
    }

    /// What is shown of a Persuadertron's reach on `picture`, if anything.
    pub fn hints(&self) -> Option<&Hints> {
        self.hints.as_ref()
    }

    /// The same on `picture_between`.
    pub fn hints_between(&mut self, part: i32) -> Option<Hints> {
        if !self.reach {
            return None;
        }
        let art = map_art(&self.files, &self.colours);
        let (w, blocks) = (&self.world, &mut self.blocks);
        w.hints(&self.drawn, part, &self.cutaway, art, blocks)
    }

    /// The map's part of the screen for the view (0x1DF10's tiles, 0x1D450's
    /// things). `heard`: this is a pass's drawing, and the sounds the
    /// things' frames ask for are asked for.
    fn draw_page(&mut self, heard: bool) {
        let (w, files) = (&mut self.world, &self.files);
        let mut page = Indexed::new(GAME.0, GAME.1);
        let mut tiles = Tiles::new(&w.surface, &files.tiles, &mut self.blocks);
        screen::background(&mut page, w.view, &mut tiles);
        let back = page.clone();
        let things = w.things_drawn(w.view, &self.colours, &files.anims);
        if heard {
            w.hear(&things, &files.anims);
        }
        let mut tiles = Tiles::new(&w.surface, &files.tiles, &mut self.blocks);
        screen::paint(&mut page, &back, &things, &files.sprites, &mut tiles);
        if self.show_hidden {
            let art = map_art(files, &self.colours);
            self.cutaway.pass(&mut page, w, art, &mut self.blocks);
        } else {
            self.cutaway = Cutaway::default();
        }
        self.page = page;
    }

    /// What is under the mouse on the screen as drawn: the things and the
    /// point of the map (0x1D450 and 0x11EA0).
    fn look(&mut self) {
        let w = &self.world;
        let over = w.over(w.view, self.mouse, &self.files.anims);
        let at = pick::of_screen(w.view, self.mouse);
        let (s, tiles) = (w.surface(), &self.files.tiles);
        let on = match self.cutaway.top(self.mouse) {
            Some(top) => self.picker.point_up_to(at, s, tiles, top),
            None => self.picker.point(at, s, tiles),
        };
        self.seen = Input {
            mouse: self.mouse,
            person: over.person,
            vehicle: over.vehicle,
            weapon: over.weapon,
            last: over.last,
            at: on.at,
            ..Input::default()
        };
    }

    /// What the selected agent carries, as the hand sees it: with its orders on their way to all
    /// carried out.
    pub fn arms(&mut self) -> Vec<Arm> {
        match self.world.foreseen() {
            Some(seen) => seen.arms_of_selected(),
            None => self.world.arms_of_selected(),
        }
    }

    /// All there is on the screen for the mouse to be on, as the last pass left it.
    pub fn targets(&self) -> Vec<Target> {
        let w = &self.world;
        w.targets(w.view, &self.files.anims).collect()
    }

    /// A button of the panel clicked with the mouse left where it is, for whoever has none
    /// (**not the original's**; what comes of it is). False: another click waits, or a button of
    /// the mouse is down; then nothing is done.
    pub fn click_panel(&mut self, b: Button, on: On) -> bool {
        let (x, y, w, h) = match on {
            On::Agent(n) => AGENT_BOX[n],
            On::Group => GROUP_BAR,
            On::Weapon(n) => weapon_box(n),
        };
        let ui = &mut self.ui;
        let free = ui.left_click == 0 && ui.right_click == 0 && !ui.left_held && !ui.right_held;
        if free {
            ui.press(b, (x + w / 2, y + h / 2));
            ui.release(b);
        }
        free
    }

    /// The point of the map under the mouse, as the last pass found it.
    pub fn point(&self) -> (i16, i16, i16) {
        self.seen.at
    }

    /// The highest layer of the map drawn at a pixel of the screen, where it
    /// is opened for an agent out of sight.
    pub fn opened(&self, at: (u16, u16)) -> Option<u8> {
        self.cutaway.top(at)
    }

    /// 0x1027A: the mission's colours are set in the third pass, as the
    /// second's picture is put on the screen; before that it is black.
    pub fn lit(&self) -> bool {
        self.world.tick >= 2
    }

    /// The screen: the map's part as the last pass drew it, then what
    /// 0x2D0E0 puts over it — the panel on the left, the line down its side
    /// — and the pointer at the mouse as it is now.
    pub fn screen(&self) -> Indexed {
        self.pointed(self.picture())
    }

    /// The screen without the pointer.
    pub fn picture(&self) -> Indexed {
        self.with_panel(self.page.clone())
    }

    /// The same between two passes (**not the original's**, `syn_engine::between`): with
    /// everything `part` of the way, of `between::WHOLE`, from where the last pass drew it.
    pub fn picture_between(&mut self, part: i32) -> Indexed {
        let art = map_art(&self.files, &self.colours);
        let (w, blocks) = (&self.world, &mut self.blocks);
        let page = w.between(&self.drawn, part, &self.cutaway, &self.marks, art, blocks);
        self.with_panel(page)
    }

    /// The pointer drawn over a picture.
    pub fn pointed(&self, mut out: Indexed) -> Indexed {
        let there = self.pointer_there();
        there.for_each(|(at, c)| out.pixels[at] = c);
        out
    }

    /// Its pixels on the screen: their numbers.
    pub fn pointer_at(&self) -> impl Iterator<Item = usize> {
        self.pointer_there().map(|p| p.0)
    }

    fn pointer_there(&self) -> impl Iterator<Item = (usize, u8)> {
        let mouse = (self.mouse.0 as i32, self.mouse.1 as i32);
        let place = move |(x, y, c): (i32, i32, u8)| {
            let (x, y) = (x + mouse.0, y + mouse.1);
            let inside = (0..GAME.0 as i32).contains(&x) && (0..GAME.1 as i32).contains(&y);
            inside.then_some((y as usize * GAME.0 + x as usize, c))
        };
        self.pointer().into_iter().filter_map(place)
    }

    /// The pointer's pixels, counted from the mouse.
    pub fn pointer(&self) -> Vec<(i32, i32, u8)> {
        pointer::pixels(self.ui.pointer, (0, 0), &self.files.pointers).unwrap_or_default()
    }

    fn panel_now(&self) -> Indexed {
        let (w, art) = (&self.world, || self.files.art(self.clear_font));
        let mut p = self.panel.clone();
        let _ = panel::paint(&mut p, &self.figures, w, &self.colours, art());
        let window = scanner::WINDOW;
        let _ = panel::paint_in(&mut p, window, &self.scanned, w, &self.colours, art());
        p
    }

    fn with_panel(&self, mut out: Indexed) -> Indexed {
        let p = &self.shown;
        // 0x4C32F copies the whole of the kept panel over the left, and
        // 0x2D29A draws a line of colour 0 at x = 0x80.
        for y in 0..p.height.min(out.height) {
            let row = &p.pixels[y * p.width..(y + 1) * p.width];
            out.pixels[y * out.width..][..p.width].copy_from_slice(row);
            out.pixels[y * out.width + p.width] = 0;
        }
        out
    }
}
