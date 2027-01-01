//! A recording of the original's hand — the mouse, the keys, what the player
//! had picked — played to the engine pass by pass, and what each pass came to
//! as a line to set beside the original's.

use anyhow::{bail, Context, Result};
use syn_engine::language::Language;

/// A recording of the original's hand, for `resume` (see `re/doshand.py`).
/// Lines of numbers. `ui`: the state, in the order of `Hand::line`.
/// `p PASS`: mouse x y, person, vehicle, weapon, last, the point x y z, the
/// D key, the key 1-4 (0 none), E, R and S together, E and T together. `e PASS`: 1 down / 0 up, 0 left / 1 right,
/// x y.
pub struct Hand {
    pub ui: syn_engine::command::Ui,
    pub passes: Vec<(u64, syn_engine::command::Input)>,
    /// For a single picture (`panel`): what was under the mouse, and the
    /// view if the map is to be drawn too.
    pub over: Option<syn_engine::command::Input>,
    pub view: Option<(i16, i16)>,
    pub events: Vec<(u64, bool, syn_engine::command::Button, (u16, u16))>,
    /// By pass: the arrow keys held and the mouse when the pass before was
    /// drawn; that the sample playing had played out
    /// when 0x388F0 asked; that the tune was no longer playing when 0x10010
    /// asked.
    pub arrows: Vec<(u64, syn_engine::view::Arrows, (u16, u16))>,
    pub played_out: Vec<u64>,
    pub tune_over: Vec<u64>,
    /// By pass: the view the original had. A key or the mouse at the
    /// screen's edge can reach the original a pass before or after the
    /// script says; where the engine's view is then a step or two off, the
    /// original's is taken (and the pass noted in the log).
    pub views: Vec<(u64, (i16, i16))>,
    /// By pass: the original's 72 Hz clock (0x60AD8) at the copy. With it
    /// and the samples' lengths the script need not say when a sample had
    /// played out: one started at a pass's clock is taken to have played
    /// out by the first pass whose clock is its length (and
    /// SYNDUMP_SOUND_LATENCY counts more, 0 if not given) on.
    pub clocks: Vec<(u64, u32)>,
    /// The samples' lengths in counts of that clock, and the clock at
    /// which the one playing ends.
    pub lengths: Vec<f64>,
    pub until: Option<f64>,
    /// What each pass asked for and played, a line a pass (SYNDUMP_SOUND_OUT).
    pub sound_log: String,
}

/// The samples marked as asked for, by number.
pub fn asked(w: &syn_engine::World) -> String {
    let marked = (1..256).filter(|&n| w.sounds.asked[n].0 != 0);
    let v: Vec<String> = marked.map(|n| n.to_string()).collect();
    v.join(",")
}

impl Hand {
    pub fn read(text: &str, w: &mut syn_engine::World) -> Result<Hand> {
        use syn_engine::command::{Box, Button, Input, Mode, Ui};
        let (mut ui, _) = Ui::begin(w);
        let (mut passes, mut events, mut over, mut view) = (Vec::new(), Vec::new(), None, None);
        let (mut arrows, mut played_out, mut tune_over) = (Vec::new(), Vec::new(), Vec::new());
        let (mut views, mut clocks) = (Vec::new(), Vec::new());
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let kind = words.next();
            let v: Vec<i64> = words.map(|x| x.parse()).collect::<Result<_, _>>()?;
            let n = |k: usize| v[k] as u16;
            match (kind, v.len()) {
                (Some("ui"), 44) => {
                    let b = |k: usize| Box {
                        state: v[k] as u8,
                        redraw: v[k + 1] as u8,
                    };
                    ui = Ui {
                        mode: if v[0] == 2 { Mode::Group } else { Mode::One },
                        pick: n(1),
                        chosen: v[2] != 0,
                        slot: n(3),
                        panel_left: v[4] != 0,
                        panel_right: v[5] != 0,
                        left_click: v[6] as u8,
                        right_click: v[7] as u8,
                        click_at: (n(8), n(9)),
                        left_held: v[10] != 0,
                        right_held: v[11] != 0,
                        scanner_scale: n(12),
                        agent_boxes: [b(13), b(15), b(17), b(19)],
                        group_bar: b(21),
                        weapon_boxes: std::array::from_fn(|k| b(23 + 2 * k)),
                        fallen: std::array::from_fn(|k| v[39 + k] as u8),
                        // (The original's slips and all: it is what this is compared with.)
                        exact: true,
                        ..ui
                    };
                    let local = w.ending.local;
                    w.players[local].selected = v[43] as i8;
                }
                // What the scanner goes by: the blink's count and how far
                // the objective's ring has spread.
                (Some("scan"), 2) => (ui.blink, ui.pulse) = (v[0] as u8, n(1)),
                // 0x60AFC, which a copy of the mission's buffer does not hold.
                (Some("outcome"), 1) => w.ending.flags = v[0] as u8,
                // A network game: how many play, what the scanner in hand has left (AR
                // 0x73C16).
                (Some("net"), 2) => {
                    use syn_engine::network::{Network, PLAYERS};
                    w.network = Some(Network {
                        players: v[0] as usize,
                        here: std::array::from_fn(|p| p < v[0] as usize),
                        money: [0; PLAYERS],
                        sight: v[1] as i16,
                    });
                }
                // The view (0x80000, 0x80002) and the frames of the marks
                // over the team's heads (0x53EF8).
                (Some("view"), 2) => view = Some((v[0] as i16, v[1] as i16)),
                // Sound as the copy has it: the three things keys turn on and
                // off (0x5537F, 0x60B4D, 0x60B4B), the rank and loudness
                // playing (0x5BBE8), the tune (0x5BBEC), whether the tune of
                // the mission's end is still due (0x5C354), and whether
                // there is anything to play tunes on (0x60B49).
                (Some("sound"), 8) => {
                    let s = &mut w.sounds;
                    (s.on, s.music_on, s.ring) = (v[0] != 0, v[1] != 0, v[2] != 0);
                    (s.playing, s.tune) = ((v[3] as u8, v[4] as u8), v[5] as i8);
                    (w.ending.tune_due, s.music_device) = (v[6] != 0, v[7] != 0);
                }
                // By pass: the arrow keys (1 up, 2 left, 4 down, 8 right)
                // and the mouse as the drawing that ended the pass before
                // had them; the sample had played out; the tune was over.
                (Some("k"), 4) => arrows.push((
                    v[0] as u64,
                    syn_engine::view::Arrows {
                        up: v[1] & 1 != 0,
                        left: v[1] & 2 != 0,
                        down: v[1] & 4 != 0,
                        right: v[1] & 8 != 0,
                    },
                    (n(2), n(3)),
                )),
                (Some("v"), 3) => views.push((v[0] as u64, (v[1] as i16, v[2] as i16))),
                (Some("c"), 2) => clocks.push((v[0] as u64, v[1] as u32)),
                (Some("out"), 1) => played_out.push(v[0] as u64),
                (Some("over_tune"), 1) => tune_over.push(v[0] as u64),
                (Some("marks"), 4) => ui.marks = std::array::from_fn(&n),
                // What the drawing of the pass found under the mouse: the
                // mouse, the person, the vehicle, the weapon.
                (Some("over"), 5) => {
                    over = Some(Input {
                        mouse: (n(0), n(1)),
                        person: n(2),
                        vehicle: n(3),
                        weapon: n(4),
                        ..Input::default()
                    })
                }
                // The pointer's own: its sprite, whether a weapon is under
                // it, and the name last written.
                (Some("pointer"), 18) => {
                    ui.pointer = v[0] as u8;
                    ui.over_weapon = v[1] != 0;
                    ui.weapon_words = std::array::from_fn(|c| v[2 + c] as u8);
                }
                // 0x5A50D: the language.
                (Some("lang"), 1) => {
                    w.words.language = Language::numbered(v[0] as u8).context("no such language")?
                }
                // The three lines of words, the objective last named and
                // the word beside it (0x5532C).
                (Some("words"), 50) => {
                    let line = |k: usize| std::array::from_fn(|c| v[16 * k + c] as u8);
                    w.words = syn_engine::words::Words {
                        agent: line(0),
                        aim: line(1),
                        last: line(2),
                        named: n(48),
                        fresh: n(49),
                        ..w.words
                    };
                }
                (Some("p"), 14) => passes.push((
                    v[0] as u64,
                    Input {
                        destruct: v[10] != 0,
                        pick_key: (v[11] != 0).then_some(n(11)),
                        reinforce: v[12] != 0,
                        transport: v[13] != 0,
                        mouse: (n(1), n(2)),
                        person: n(3),
                        vehicle: n(4),
                        weapon: n(5),
                        last: n(6),
                        at: (v[7] as i16, v[8] as i16, v[9] as i16),
                    },
                )),
                (Some("e"), 5) => events.push((
                    v[0] as u64,
                    v[1] != 0,
                    if v[2] == 0 {
                        Button::Left
                    } else {
                        Button::Right
                    },
                    (n(3), n(4)),
                )),
                _ => bail!("hand script: {line}"),
            }
        }
        Ok(Hand {
            ui,
            passes,
            over,
            view,
            events,
            arrows,
            played_out,
            tune_over,
            views,
            clocks,
            lengths: Vec::new(),
            until: None,
            sound_log: String::new(),
        })
    }

    /// A hand script does not say which picture a weapon box shows: each
    /// box that is not empty gets the picture of the weapon the selected
    /// agent carries in that place.
    pub fn weapon_pictures(&mut self, w: &syn_engine::World) {
        use syn_engine::panel;
        for k in 0..8 {
            let kind = w.weapon_of_selected(k).unwrap_or(0);
            self.ui.weapon_pictures[k] = match self.ui.weapon_boxes[k].state {
                0 => panel::EMPTY_WEAPON,
                _ => panel::weapon_picture(kind),
            };
        }
    }

    /// The drawing that ends the pass before pass `n`. What it finds under
    /// the mouse is what pass `n`'s hand is given, and what the pointer's
    /// routine goes by.
    /// It begins with the view moved (0x1E400, twice) by the mouse and the
    /// arrow keys, and it asks for sounds: the frames of the
    /// things in view, the buttons drawn, the scanner's ring.
    pub fn drawn(&mut self, n: u64, w: &mut syn_engine::World, anims: &syn_formats::anim::AnimSet) {
        let over = self.passes.iter().find(|p| p.0 == n).map(|p| p.1);
        // The mouse and the keys the drawing saw, where the script has
        // them; else the mouse of the pass's own line.
        let seen = self.arrows.iter().find(|a| a.0 == n).map(|a| (a.2, a.1));
        if let Some((mouse, keys)) = seen.or(over.map(|o| (o.mouse, Default::default()))) {
            for _ in 0..2 {
                w.view = w.scroll(w.view, mouse, keys);
            }
        }
        if let Some(&(_, theirs)) = self.views.iter().find(|v| v.0 == n) {
            let apart = (theirs.0 - w.view.0).abs().max((theirs.1 - w.view.1).abs());
            if (1..=4).contains(&apart) {
                self.sound_log += &format!(
                    "{n} view {} {} taken for {} {}\n",
                    theirs.0, theirs.1, w.view.0, w.view.1
                );
                w.view = theirs;
            }
        }
        let mut pieces = w.things_drawn(w.view, &[0], anims);
        pieces.extend(self.ui.draw(w));
        pieces.extend(w.scan(&mut self.ui));
        w.hear(&pieces, anims);
        if let Some(over) = over {
            w.point(&mut self.ui, &over);
        }
    }

    /// After pass `n`'s tick: the samples (0x388F0, from the fourth pass of
    /// a mission — a recording starts later than that) and the tune
    /// (0x10010), with what the script says of the playing.
    pub fn sounds(&mut self, n: u64, w: &mut syn_engine::World, drawing: &str) {
        use syn_engine::sound::Playback;
        let ticked = asked(w);
        let clock = self.clocks.iter().find(|c| c.0 == n).map(|c| c.1 as f64);
        let timed_out = matches!((clock, self.until), (Some(c), Some(u)) if c >= u);
        let status = match self.played_out.contains(&n) || timed_out {
            true => Playback::Done,
            false => Playback::Going,
        };
        let started = w.sound_pass(status);
        if let Some(s) = started {
            let latency: f64 = std::env::var("SYNDUMP_SOUND_LATENCY")
                .ok()
                .and_then(|l| l.parse().ok())
                .unwrap_or(0.0);
            let length = self.lengths.get(s as usize).copied().unwrap_or(0.0);
            self.until = clock.map(|c| c + length + latency);
        }
        let over = self.tune_over.contains(&n);
        w.music(|_| !over);
        self.sound_log += &format!(
            "{n} drawing [{drawing}] tick [{ticked}] started {} playing {} {} tune {} due {} view {} {}\n",
            started.unwrap_or(0),
            w.sounds.playing.0,
            w.sounds.playing.1,
            w.sounds.tune,
            w.ending.tune_due as u8,
            w.view.0,
            w.view.1,
        );
        // With the samples turned off nothing takes the marks away; a
        // recording of the original then clears them at every look, and so
        // does this.
        if !w.sounds.on {
            w.sounds.asked = [(0, 0); 256];
        }
    }

    /// Pass `n` of the script: the buttons, then 0x2C880 and its order.
    pub fn pass(&mut self, n: u64, w: &mut syn_engine::World) -> syn_engine::orders::Order {
        for &(_, down, b, at) in self.events.iter().filter(|e| e.0 == n) {
            if down {
                self.ui.press(b, at);
            } else {
                self.ui.release(b);
            }
        }
        let inp = self.passes.iter().find(|p| p.0 == n).map(|p| p.1);
        let (order, asked) = w.command(&mut self.ui, &inp.unwrap_or_default());
        if let Some(view) = asked.view(w) {
            w.view = view;
        }
        if order.code != 0 {
            w.obey(&mut self.ui, order);
        }
        order
    }

    pub fn line(&self, w: &syn_engine::World, made: syn_engine::orders::Order) -> String {
        let u = &self.ui;
        let mut v = vec![
            u.mode as i64,
            u.pick as i64,
            u.chosen as i64,
            u.slot as i64,
            u.panel_left as i64,
            u.panel_right as i64,
            u.left_click as i64,
            u.right_click as i64,
            u.click_at.0 as i64,
            u.click_at.1 as i64,
            u.left_held as i64,
            u.right_held as i64,
            u.scanner_scale as i64,
        ];
        let boxes = u.agent_boxes.iter().chain([&u.group_bar]);
        for b in boxes.chain(&u.weapon_boxes) {
            v.extend([b.state as i64, b.redraw as i64]);
        }
        v.extend(u.fallen.iter().map(|&f| f as i64));
        v.push(w.players[w.ending.local].selected as i64);
        let words: Vec<String> = v.iter().map(|x| x.to_string()).collect();
        let said = [w.words.agent, w.words.aim, w.words.last].concat();
        let said: Vec<String> = said.iter().map(|x| x.to_string()).collect();
        let name: Vec<String> = u.weapon_words.iter().map(|x| x.to_string()).collect();
        format!(
            "ui {}\norder {} {} {} {}\noutcome {}\nwords {} {} {}\npointer {} {} {}\n",
            words.join(" "),
            made.code,
            made.a,
            made.b,
            made.c,
            w.ending.flags,
            said.join(" "),
            w.words.named,
            w.words.fresh,
            u.pointer,
            u.over_weapon as u8,
            name.join(" ")
        )
    }
}
