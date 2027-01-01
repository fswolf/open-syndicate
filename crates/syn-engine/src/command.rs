//! The player's hand on the mission: MAIN.EXE 0x2C880, called once a pass of
//! the main loop from its second pass on — before the orders are carried out
//! — and 0x2D610 inside it, which turns what the mouse and the keys are doing
//! into one order for the local player.
//!
//! The panel down the left of the original's screen (128 of 640 wide) is
//! part of this: four agent boxes, the bar that switches between one agent
//! and the group, eight weapon boxes, the scanner, and three level bars in
//! each agent box. Its buttons are small state machines (0x2E7A0, 0x2E560,
//! 0x2EAD0, kept up by 0x2F7E0) and they are ported with their places on
//! the screen, because what they report a pass or two after a click is what
//! 0x2D610 acts on. Drawing them (`panel`) counts their
//! "redraw" mark down (0x2E4A0), which the machines read.
//!
//! What the screen's owner has to supply (`Input`) is where the mouse is, in
//! the original's 640 x 400, and what it is over on the map: the things
//! (0x60B14 a person, 0x60B12 a vehicle, 0x60B1A a weapon, 0x60B10 the last
//! of them drawn) and the point (0x60B20, 0x60B1E, 0x60B1C) — in the
//! original by-products of drawing (0x1D9C0: a thing that is not down whose
//! frame's box holds the mouse; people with 4 pixels to spare, weapons with
//! 10) and of 0x11EA0.
//!
//! The mouse buttons are as the original keeps them: a click (0x60B3F left,
//! 0x60B3E right) is raised with its place (0x60B22, 0x60B24) when a button
//! goes down, and stays for up to two passes unless something uses it
//! (0x27DB0); 0x60B41 and 0x60B40 say the button is still down.
//!
//! The line of words (0x2D380) is `words`'. Left out: the network game's
//! branches, and the pass count in the mission header's third
//! word (0x8010C, which nothing else reads).

use crate::{
    orders::{Order, Outcome},
    panel::Draw,
    tables::SIN,
    thing::Body,
    world::person_ptr,
    World,
};

/// 0x5E120: orders go to the selected agent, or to the whole group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    One = 1,
    Group = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// A button of the panel: its state word (0 nothing in it, 1 up, 3 chosen;
/// 2 and 4, an animation between them, are never entered) and the mark at
/// +0x0A that asks for it to be redrawn — set to 2, counted down a pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Box {
    pub state: u8,
    pub redraw: u8,
}

/// The panel's layout, in the original's screen (tables 0x55112, 0x55190,
/// 0x55256): left, top, width, height.
pub const PANEL_WIDTH: u16 = 0x80;
pub const AGENT_BOX: [(u16, u16, u16, u16); 4] = [
    (0, 0, 64, 46),
    (64, 0, 64, 46),
    (0, 100, 64, 46),
    (64, 100, 64, 46),
];
pub const GROUP_BAR: (u16, u16, u16, u16) = (0, 90, 128, 8);
pub const fn weapon_box(n: usize) -> (u16, u16, u16, u16) {
    (32 * (n as u16 % 4), 208 + 32 * (n as u16 / 4), 32, 34)
}
/// The scanner: below this line of the panel; its middle.
pub const SCANNER_TOP: u16 = 0x110;
pub const SCANNER_MIDDLE: (u16, u16) = (0x40, 0x150);

/// A weapon box with nothing in it, as the table at 0x551B4 has all eight:
/// state 0 — and the mark set, so that the empty box is drawn.
const EMPTY_BOX: Box = Box {
    state: 0,
    redraw: 2,
};

fn inside((x, y): (u16, u16), (left, top, w, h): (u16, u16, u16, u16)) -> bool {
    (left..left + w).contains(&x) && (top..top + h).contains(&y)
}

/// What 0x2C880 and 0x2D610 keep between passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ui {
    /// 0x5E120.
    pub mode: Mode,
    /// 0x5E124: the agent wanted, 1..=4 (0 or 5: none).
    pub pick: u16,
    /// 0x5E112: an agent has just been chosen — 0x2D610 selects it (order 6).
    pub chosen: bool,
    /// 0x5E11C: the weapon box chosen, 1..=8 (0: none).
    pub slot: u16,
    /// 0x5E116, 0x5E114: the last panel button was pressed with the left,
    /// the right mouse button.
    pub panel_left: bool,
    pub panel_right: bool,
    /// **Not the original's:** the weapon box (from 1) that took a click and has yet to report
    /// itself. See `World::hand`.
    pub clicked: u16,
    /// **Not the original's:** the agent boxes that a click lit. One that is lit for the agent
    /// picked by a key, or by a click on the agent itself, has nothing to report: that agent is
    /// selected in the pass it is picked in (`World::decide`).
    pub by_click: [bool; 4],
    /// The hand to the letter, with what `World::hand` and `World::decide` put right in the
    /// original's left as it is: for comparing with the original.
    pub exact: bool,
    /// 0x60B3F, 0x60B3E: 1 for a fresh click, 2 for one a pass old.
    pub left_click: u8,
    pub right_click: u8,
    /// 0x60B22, 0x60B24: where the last click was made.
    pub click_at: (u16, u16),
    /// 0x60B41, 0x60B40.
    pub left_held: bool,
    pub right_held: bool,
    /// 0x552F8: the scanner's scale; a pixel of it is 256 / this of the map.
    pub scanner_scale: u16,
    pub agent_boxes: [Box; 4],
    pub group_bar: Box,
    pub weapon_boxes: [Box; 8],
    /// 0x5DF52 + 11 x agent: how far the drawing of a fallen agent's box has
    /// got (0, 1, 2); the weapon boxes are emptied until it is 2.
    pub fallen: [u8; 4],
    /// +0x10 of each weapon box: which picture it shows (see `panel`).
    pub weapon_pictures: [u16; 8],
    /// 0x5DF48 + 11 x agent: what the panel last drew for the agent — the
    /// three level bars (lag, now, aim, each scaled to the bar's 55 pixels;
    /// in the order of the level groups) and the health bar's height.
    /// Zeroed while the agent's box is waiting to be redrawn.
    pub shown: [[u8; 10]; 4],
    /// 0x5DF76: the length each weapon box's ammunition bar was last drawn.
    pub ammo_shown: [u8; 8],
    /// 0x60B46: counted up by every drawing of the agents' boxes; things on
    /// the scanner blink by it (0x5E394 + k is bit 0 of the count over
    /// k + 1).
    pub blink: u8,
    /// 0x53EF4: how far the ring the scanner draws about the objective has
    /// spread.
    pub pulse: u16,
    /// 0x552FF: the mouse is on a weapon lying about, and 0x60584 names it
    /// (the pointer's routine, `pointer.rs`).
    pub over_weapon: bool,
    pub weapon_words: crate::words::Line,
    /// AR 0x552FF = 2: the words about a raid stand in `weapon_words`.
    pub raid: bool,
    /// The pointer's sprite in HPOINTER (0x55324 points at its entry): see
    /// `pointer::shape`.
    pub pointer: u8,
    /// 0x53EF8: the frame of the mark over each of the team's heads (0 until
    /// first drawn).
    pub marks: [u16; 4],
}

/// What a pass of 0x2C880 reads from the screen and the keyboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Input {
    /// 0x5E2A4 (the D key): blow up (order 0x10).
    pub destruct: bool,
    /// 0x5E286..=0x5E289 (the keys 1 to 4): the agent to pick.
    pub pick_key: Option<u16>,
    /// 0x5E297, 0x5E296 and 0x5E2A3 together (R, E, S): the team put in
    /// again (order 0x17).
    pub reinforce: bool,
    /// E and T together with the cheat for it, in *American Revolt* (AR
    /// 0x2ECF7): a left click on the map puts the agent there.
    pub transport: bool,
    /// 0x55390, 0x55392: where the mouse is.
    pub mouse: (u16, u16),
    /// Pointers of what the mouse is over on the map, 0 for none.
    pub person: u16,
    pub vehicle: u16,
    pub weapon: u16,
    /// 0x60B10: the last of the three found while drawing.
    pub last: u16,
    /// The point of the map under the mouse.
    pub at: (i16, i16, i16),
}

/// What the pass asks of the screen besides the order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Asked {
    /// 0x1E300: bring this point of the map (x, y, z) into view.
    pub look_at: Option<(i16, i16, i16)>,
    /// The point is the scanner's (0x2DEF9), whose words are taken as
    /// unsigned ones; an agent's place (0x2C74F, 0x2D96E) is signed.
    pub unsigned: bool,
}

impl Asked {
    /// The view the pass asks for, if it asks for one (`World::view_of`).
    pub fn view(&self, w: &World) -> Option<(i16, i16)> {
        let (x, y, z) = self.look_at?;
        let wide = |v: i16| {
            if self.unsigned {
                v as u16 as i32
            } else {
                v as i32
            }
        };
        Some(w.view_of((wide(x), wide(y), wide(z))))
    }
}

impl Ui {
    /// The hand as a mission begins.
    pub fn begin(w: &World) -> (Ui, Asked) {
        let mut ui = Ui {
            mode: Mode::One,
            pick: 0,
            chosen: false,
            slot: 0,
            panel_left: false,
            panel_right: false,
            clicked: 0,
            by_click: [false; 4],
            exact: false,
            left_click: 0,
            right_click: 0,
            click_at: (0, 0),
            left_held: false,
            right_held: false,
            scanner_scale: 8,
            agent_boxes: [EMPTY_BOX; 4],
            group_bar: EMPTY_BOX,
            weapon_boxes: [EMPTY_BOX; 8],
            fallen: [0; 4],
            weapon_pictures: [crate::panel::EMPTY_WEAPON; 8],
            shown: [[0; 10]; 4],
            ammo_shown: [0; 8],
            blink: 0,
            pulse: 0,
            over_weapon: false,
            weapon_words: [0; 16],
            raid: false,
            pointer: crate::pointer::shape::PANEL,
            marks: [0; 4],
        };
        let asked = ui.set_up(w);
        (ui, asked)
    }

    /// 0x2C640, when a mission's screen is set up: one agent at a time, every
    /// box of the panel to be drawn anew, no weapon box, and the first of the
    /// local player's four records that is in the team picked, marked as chosen
    /// and brought into view. (The right button's click and what is held stay.)
    fn set_up(&mut self, w: &World) -> Asked {
        let up = Box {
            state: 1,
            redraw: 2,
        };
        (self.mode, self.pick, self.slot, self.left_click) = (Mode::One, 1, 0, 0);
        (self.agent_boxes, self.group_bar) = ([up; 4], up);
        self.weapon_boxes = [EMPTY_BOX; 8];
        self.weapon_pictures = [crate::panel::EMPTY_WEAPON; 8];
        (self.clicked, self.by_click) = (0, [false; 4]);
        (self.fallen, self.shown) = ([0; 4], [[0; 10]; 4]);
        // 0x2C81D.
        self.ammo_shown = [1; 8];
        let mut asked = Asked::default();
        for i in w.own() {
            if w.in_team(i) {
                let t = &w.things[i];
                asked.look_at = Some((t.x, t.y, t.z));
                self.chosen = true;
                break;
            }
            self.pick += 1;
        }
        asked
    }

    /// The mouse handler (0x2B2DC): a button went down at a place.
    pub fn press(&mut self, b: Button, at: (u16, u16)) {
        let (click, held) = match b {
            Button::Left => (&mut self.left_click, &mut self.left_held),
            Button::Right => (&mut self.right_click, &mut self.right_held),
        };
        if !*held && *click == 0 {
            *click = 1;
            self.click_at = at;
        }
        *held = true;
    }

    /// And came up.
    pub fn release(&mut self, b: Button) {
        match b {
            Button::Left => self.left_held = false,
            Button::Right => self.right_held = false,
        }
    }

    /// What the rest of a pass does to this: `after_tick`, then `drawn`.
    pub fn end_pass(&mut self, w: &World) {
        self.after_tick();
        self.drawn(w);
    }

    /// 0x27DB0, straight after the tick: a click is kept for one more pass.
    pub fn after_tick(&mut self) {
        for c in [&mut self.left_click, &mut self.right_click] {
            *c = match *c {
                1 => 2,
                _ => 0,
            };
        }
    }

    /// Drawing, the last thing in a pass — after the wait for the clock, so
    /// not yet done in a copy of the original taken in that wait. For a
    /// caller that shows no panel: `draw` and the scanner, the pictures
    /// thrown away — and with them the sounds they ask for (`World::hear`
    /// wants the pieces). (The pointer's routine and the line of words,
    /// `World::point`, are left out: nothing but the two reads what they
    /// set.)
    pub fn drawn(&mut self, w: &World) {
        self.draw(w);
        w.scan(self);
    }

    /// The panel's part of a pass's drawing (0x2D0E0): what is to be drawn
    /// over the panel as it stands, in order. The original draws only what
    /// has changed, and so does this — the panel's picture is whatever all
    /// the passes so far have left.
    pub fn draw(&mut self, w: &World) -> Vec<Draw> {
        let mut out = Vec::new();
        // 0x2E4A0 for the agent boxes, the weapon boxes, the group bar: a
        // button whose mark is set is drawn, and one is taken off the mark.
        // Its picture is animation 0xD4 + the button's own number + 0, 1, 2
        // or 3 for states 0 and 1, 2, 3, 4.
        let agents = (0..4).map(|n| (n, AGENT_BOX[n], 4 * n as u16));
        let weapons = (0..8).map(|n| (4 + n, weapon_box(n), 0));
        for (k, place, picture) in agents.chain(weapons).chain([(12, GROUP_BAR, 0x3D)]) {
            let (b, picture) = match k {
                0..=3 => (&mut self.agent_boxes[k], picture),
                4..=11 => (&mut self.weapon_boxes[k - 4], self.weapon_pictures[k - 4]),
                _ => (&mut self.group_bar, picture),
            };
            if b.redraw == 0 {
                continue;
            }
            b.redraw -= 1;
            out.push(Draw::Picture {
                anim: 0xD4 + picture + (b.state as u16).saturating_sub(1),
                x: place.0 as i32,
                y: place.1 as i32,
            });
        }
        // 0x2EE30: the agents put into the mission. (It counts the blink
        // first, 0x2EE4C.)
        self.blink = self.blink.wrapping_add(1);
        for (k, i) in w.team().enumerate() {
            if !w.in_team(i) {
                continue;
            }
            let (x, y) = (AGENT_BOX[k].0 as i32, AGENT_BOX[k].1 as i32);
            let figure = Draw::Figure {
                thing: i,
                x: x + 0x20,
                y: y + 0x26,
            };
            if w.is_down(i) {
                // The first drawing of a fallen agent's box marks the box
                // (once more to be drawn); nothing but the figure after.
                if self.fallen[k] == 0 {
                    self.agent_boxes[k].redraw = 1;
                }
                self.fallen[k] = (self.fallen[k] + 1).min(2);
                out.push(figure);
                continue;
            }
            let Some(p) = w.things[i].ped() else {
                continue;
            };
            // The three level bars: the first group's on top, the third's
            // in the middle, the second's below. 55 pixels for 255.
            for (g, dy, (lighter, darker)) in [
                (0, 0x30, (0xE, 6)),
                (2, 0x3E, (0xF, 7)),
                (1, 0x4C, (0xD, 5)),
            ] {
                let l = p.levels[g];
                let scaled = |v: u8| (v as i32 * 55 / 255) as u8;
                let now = [scaled(l.lag), scaled(l.now), scaled(l.aim)];
                let was = &mut self.shown[k][3 * g..3 * g + 3];
                if was == now {
                    continue;
                }
                was.copy_from_slice(&now);
                let [lag, now, aim] = now.map(|v| v as i32);
                let bar = |w: i32, colour: u8| Draw::Rect {
                    x: x + 4 + now,
                    y: y + dy,
                    w,
                    h: 10,
                    colour,
                };
                out.push(Draw::Rect {
                    x: x + 4,
                    y: y + dy,
                    w: 0x37,
                    h: 10,
                    colour: 0,
                });
                // From where the level is to where it is aimed, and to where
                // it lags: the aimed one first when it lies beyond both.
                if (now < aim && aim > lag) || (now > aim && aim < lag) {
                    out.extend([bar(aim - now, lighter), bar(lag - now, darker)]);
                } else {
                    out.extend([bar(lag - now, darker), bar(aim - now, lighter)]);
                }
                out.push(Draw::Upright {
                    x: x + 4 + now,
                    y: y + dy,
                    to: y + dy + 9,
                    colour: 0xC,
                });
            }
            // Health: 36 pixels for 16, from the bottom up; what was drawn
            // before is blacked out first. (Nothing is noted for a height
            // of 0 or less.)
            let h = p.health as i16 as i32 * 36 / 16;
            let was = self.shown[k][9] as i32;
            if was != h {
                out.push(Draw::Rect {
                    x: x + 0x34,
                    y: y + 6 + 0x24 - was,
                    w: 6,
                    h: was,
                    colour: 0,
                });
                if h > 0 {
                    out.push(Draw::Rect {
                        x: x + 0x34,
                        y: y + 6 + 0x24 - h,
                        w: 6,
                        h,
                        colour: 0xC,
                    });
                    self.shown[k][9] = h as u8;
                }
            }
            out.push(figure);
        }
        // The selected agent's weapons: a bar of 23 pixels for a full load,
        // for the types that have one (table 0x5A69A).
        let carried = w
            .index_of(w.selected_ptr())
            .and_then(|s| w.carried(s).ok())
            .unwrap_or_default();
        for (k, &j) in carried.iter().take(8).enumerate() {
            let (kind, Body::Weapon(g)) = (w.things[j].state as usize, w.things[j].body) else {
                continue;
            };
            let kinds = w.edition.kinds();
            let Some(&full) = kinds.full.get(kind).filter(|_| kinds.has_bar[kind]) else {
                continue;
            };
            let len = ((g.ammo as i32 + 1) * 23 / (full as i32 + 1)).min(23);
            let was = self.ammo_shown[k] as i32;
            if was == len {
                continue;
            }
            let (bx, by) = (weapon_box(k).0 as i32 + 4, weapon_box(k).1 as i32 + 0x18);
            let bar = |w: i32, colour: u8| Draw::Rect {
                x: bx,
                y: by,
                w,
                h: 4,
                colour,
            };
            if was > 0 {
                out.push(bar(was, 8));
            }
            if len > 0 {
                out.push(bar(len, 0xE));
            }
            self.ammo_shown[k] = len as u8;
        }
        out
    }

    /// 0x2C510, the last of the panel's drawing (`World::point` adds it
    /// after the pointer's routine): one of the lines of words,
    /// in letters of one of three colours. The agent's line and the
    /// mission's take turns of 16 passes; a mission lost shows only that; a
    /// weapon under the mouse only its name.
    pub(crate) fn words(&self, w: &World) -> Draw {
        use crate::ending::bit;
        let outcome = w.ending.flags;
        let blink = (self.blink / 2) & 1;
        let (text, set) = if outcome & bit::FAILED != 0 {
            (w.words.aim, 2 - blink)
        } else if self.raid {
            (self.weapon_words, 1)
        } else if self.over_weapon {
            (self.weapon_words, 1 - blink)
        } else if self.blink & 0x10 != 0 {
            (w.words.agent, 0)
        } else if self.blink & 0x20 == 0 && outcome & bit::DONE != 0 {
            (w.words.last, 2 - blink)
        } else {
            (w.words.aim, 2 - blink)
        };
        Draw::Text {
            text,
            x: 0,
            y: 0xBE,
            set,
        }
    }

    /// What the mission's start puts on the panel before the first pass
    /// (0x2C7DF): the strip between the agents and the weapons, and the
    /// scanner's square filled.
    pub fn first_draws() -> Vec<Draw> {
        vec![
            Draw::Picture {
                anim: 0xD4 + 0x22,
                x: 0,
                y: 0xBE,
            },
            Draw::Rect {
                x: 0,
                y: SCANNER_TOP as i32,
                w: 0x80,
                h: 0x80,
                colour: 8,
            },
        ]
    }

    /// A press on a panel button: which mouse button it was is noted and the
    /// click is used up (0x2E891 and its like).
    fn take(&mut self, (left, right): (bool, bool)) {
        (self.panel_left, self.panel_right) = (left, right);
        if left {
            self.left_click = 0;
        }
        if right {
            self.right_click = 0;
        }
    }

    /// One button's turn in 0x2E7A0, 0x2E560 or 0x2EAD0. `clicked`: a click
    /// is waiting and lies in the button; `current`: the button is the one
    /// the caller holds chosen; `sticky`: a chosen button that is no longer
    /// current stays chosen (the agent boxes in group mode). Returns whether
    /// the button reports itself — chosen, and still to be redrawn — and
    /// whether it took the click.
    fn button(b: &mut Box, clicked: bool, current: bool, sticky: bool) -> (bool, bool) {
        let chosen = Box {
            state: 3,
            redraw: 2,
        };
        match (b.state, b.redraw) {
            (1, _) if clicked || current => {
                *b = chosen;
                (false, true)
            }
            (3, 1..) => (true, false),
            (3, 0) if clicked => {
                *b = chosen;
                (false, true)
            }
            (3, 0) if !current && !sticky => {
                *b = Box {
                    state: 1,
                    redraw: 2,
                };
                (false, false)
            }
            _ => (false, false),
        }
    }
}

/// A weapon carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arm {
    pub in_hand: bool,
    pub spent: bool,
}

impl World {
    /// The local player's order carried out, and the hand set up again where
    /// that is part of it: the panel is then to be begun anew
    /// (`Ui::first_draws`), and `true` comes back.
    pub fn obey(&mut self, ui: &mut Ui, order: Order) -> bool {
        if self.order(self.ending.local, order) != Outcome::Fielded {
            return false;
        }
        if let Some(view) = ui.set_up(self).view(self) {
            self.view = view;
        }
        true
    }

    /// The type of the n-th weapon the selected agent carries.
    pub fn weapon_of_selected(&self, n: usize) -> Option<u8> {
        let s = self.index_of(self.selected_ptr())?;
        let j = *self.carried(s).ok()?.get(n)?;
        Some(self.things[j].state)
    }

    /// Which of the team's four is selected.
    pub fn selected(&self) -> u16 {
        self.mine().selected as u16
    }

    /// What the selected agent carries, in the order of the weapon boxes.
    pub fn arms_of_selected(&self) -> Vec<Arm> {
        let agent = self.index_of(self.selected_ptr());
        let Some((s, p)) = agent.and_then(|s| Some((s, self.things[s].ped()?))) else {
            return Vec::new();
        };
        let arm = |j: usize| Arm {
            in_hand: self.things[j].ptr == p.in_hand,
            spent: matches!(self.things[j].body, Body::Weapon(w) if w.ammo < 0),
        };
        let carried = self.carried(s).unwrap_or_default();
        carried.into_iter().map(arm).collect()
    }

    /// **Not the original's.** Are the weapon boxes other than what the selected agent carries,
    /// or the lit one not the weapon in hand? Alone that does not last: the hand's order is
    /// carried out in its pass, and the boxes are kept up from there. With others the hand goes
    /// by what it foresees (`ahead`), which is not always what comes.
    pub fn panel_is_stale(&self, ui: &Ui) -> bool {
        let Some(s) = self.index_of(self.selected_ptr()) else {
            return false;
        };
        let Some(agent) = self.things[s].ped() else {
            return false;
        };
        // (Fallen, or putting a weapon down: the boxes are on their way.)
        if self.is_down(s) || matches!(self.things[s].state, 0x0A | 0x18 | 0x19) {
            return false;
        }
        let carried = self.carried(s).unwrap_or_default();
        let there = carried.iter().take(8);
        let there: Vec<(u16, bool)> = there
            .map(|&j| {
                let t = &self.things[j];
                (
                    crate::panel::weapon_picture(t.state),
                    t.ptr == agent.in_hand,
                )
            })
            .collect();
        let boxes = ui.weapon_boxes.iter().zip(ui.weapon_pictures);
        let shown: Vec<(u16, bool)> = boxes
            .take_while(|(b, _)| b.state != 0)
            .map(|(b, picture)| (picture, b.state == 3))
            .collect();
        let more = ui.weapon_boxes.iter().filter(|b| b.state != 0).count();
        there != shown || more != shown.len()
    }

    /// The selected agent (player record +0xB5 and +0xB6) as a pointer.
    fn selected_ptr(&self) -> u16 {
        let p = self.mine();
        person_ptr(p.first as i32 + p.selected as i32)
    }

    /// The word at +0x1C of the record a pointer names: the next weapon of a
    /// weapon. Pointer 0 lies two bytes before the people table and reads
    /// the first person's heading and pitch.
    fn word_1c(&self, ptr: u16) -> u16 {
        if ptr == 0 {
            return self.index_of(2).map_or(0, |i| {
                u16::from_le_bytes([self.things[i].facing, self.things[i].aim])
            });
        }
        match self.index_of(ptr).map(|i| self.things[i].body) {
            Some(Body::Weapon(w)) => w.next,
            Some(Body::Ped(p)) => p.kind,
            Some(Body::Car(c)) => c.driver,
            _ => 0,
        }
    }

    /// 0x39EC0: the `n`-th weapon a person carries, as a pointer — from the
    /// first (+0x3A) along +0x1C, staying on the last when there are fewer.
    /// The original does not ask whether the person carries any.
    fn nth_weapon(&self, person: usize, n: u16) -> u16 {
        let mut ptr = self.things[person].ped().map_or(0, |p| p.weapon);
        for _ in 1..n {
            match self.word_1c(ptr) {
                0 => {}
                next => ptr = next,
            }
        }
        ptr
    }

    /// 0x394A0: is the person in this vehicle — riding (+0x24 set) and found
    /// among its riders (from the vehicle's +0x1C along +0x22)?
    fn rides(&self, person: usize, vehicle: u16) -> bool {
        let Some(p) = self.things[person].ped() else {
            return false;
        };
        let Some(Body::Car(car)) = self.index_of(vehicle).map(|i| self.things[i].body) else {
            return false;
        };
        let (mut at, me) = (car.driver, self.things[person].ptr);
        for _ in 0..self.things.len() {
            if p.vehicle == 0 || at == 0 {
                return false;
            }
            if at == me {
                return true;
            }
            at = match self.index_of(at).and_then(|i| self.things[i].ped()) {
                Some(r) => r.next_rider,
                None => return false,
            };
        }
        false
    }

    /// 0x2EDA0 (`all` false: the boxes that are not chosen) and 0x2ED20:
    /// weapon boxes emptied, and no box chosen.
    fn empty_weapon_boxes(ui: &mut Ui, all: bool) {
        for k in 0..8 {
            if all || ui.weapon_boxes[k].state != 3 {
                ui.weapon_boxes[k] = EMPTY_BOX;
                ui.weapon_pictures[k] = crate::panel::EMPTY_WEAPON;
                ui.ammo_shown[k] = 0;
                if ui.clicked as usize == k + 1 {
                    ui.clicked = 0;
                }
            }
        }
        ui.slot = 0;
    }

    /// 0x2F7E0: the weapon boxes follow what the selected agent carries.
    fn weapon_boxes(&self, ui: &mut Ui) {
        let p = self.mine();
        let Some(s) = self.index_of(self.selected_ptr()) else {
            return;
        };
        let Some(agent) = self.things[s].ped().copied() else {
            return;
        };
        let state = self.things[s].state;
        let fallen = ui.fallen.get(p.selected as usize).copied().unwrap_or(2);
        if matches!(state, 0x18 | 0x19) || (self.is_down(s) && fallen < 2) {
            Self::empty_weapon_boxes(ui, true);
        }
        if state == 0x0A {
            Self::empty_weapon_boxes(ui, false);
        }
        // A box for each weapon carried, in the order of the chain. (With
        // more than eight the original runs on past its table.)
        let carried = self.carried(s).unwrap_or_default();
        for (k, &j) in carried.iter().take(8).enumerate() {
            let (in_hand, spent) = (
                self.things[j].ptr == agent.in_hand,
                matches!(self.things[j].body, Body::Weapon(w) if w.ammo < 0),
            );
            // Whenever the box is set it is given its weapon's picture.
            let picture = crate::panel::weapon_picture(self.things[j].state);
            let b = &mut ui.weapon_boxes[k];
            match (b.state, b.redraw) {
                (0, _) | (1, _) if b.state == 0 || in_hand => {
                    *b = Box {
                        state: if in_hand { 3 } else { 1 },
                        redraw: 2,
                    };
                    ui.weapon_pictures[k] = picture;
                }
                // The weapon is spent and no longer in hand: its box comes up.
                (3, 0) if agent.in_hand == 0 && spent => {
                    *b = Box {
                        state: 1,
                        redraw: 2,
                    };
                    ui.weapon_pictures[k] = picture;
                    ui.slot = 0;
                }
                _ => {}
            }
        }
    }

    /// 0x8010C, a word of the mission's own: one more each time the hand is
    /// gone to. (Only for a caller that has no hand.)
    pub fn count_pass(&mut self) {
        self.passes = self.passes.wrapping_add(1);
    }

    /// 0x2C880: one pass of the player's hand. Returns the order for the
    /// local player (code 0: none; in group mode the code has 0x20 added,
    /// whatever it is) and what the screen is asked to do.
    pub fn command(&mut self, ui: &mut Ui, inp: &Input) -> (Order, Asked) {
        self.count_pass();
        // AR 0x2DE69: what a group's order will take the money to be.
        self.purse = match (self.words.raid.1, &self.calendar) {
            (crate::words::Raid::Coming, _) | (_, None) => 0,
            (_, Some(c)) => c.money,
        };
        let out = self.hand(ui, inp);
        // 0x2EA0B, 0x2C981: while an agent's box waits to be redrawn, what
        // the panel has drawn for the agent is forgotten, so that it is all
        // drawn again over the new box.
        for n in 0..4 {
            if ui.agent_boxes[n].redraw != 0 {
                ui.shown[n] = [0; 10];
            }
        }
        // 0x2ECF9: the same for a weapon box and its bar.
        for n in 0..8 {
            if ui.weapon_boxes[n].redraw != 0 {
                ui.ammo_shown[n] = 0;
            }
        }
        out
    }

    fn hand(&mut self, ui: &mut Ui, inp: &Input) -> (Order, Asked) {
        // The agent boxes: the one of the agent picked becomes the chosen
        // one, and a chosen one that has yet to be redrawn reports itself —
        // the last such is the agent chosen.
        let clicks = (ui.left_click != 0, ui.right_click != 0);
        let waiting = clicks.0 || clicks.1;
        let mut reported = 0;
        for (n, place) in AGENT_BOX.iter().enumerate() {
            // A box of a place nobody of the team fills cannot be chosen.
            let filled = self.own().nth(n).is_some_and(|i| self.in_team(i));
            if ui.agent_boxes[n].state == 1 && !filled {
                continue;
            }
            let clicked = waiting && inside(ui.click_at, *place);
            let (reports, took) = Ui::button(
                &mut ui.agent_boxes[n],
                clicked,
                ui.pick as usize == n + 1,
                ui.mode == Mode::Group,
            );
            // (The original takes a click that is waiting, wherever it was made, for a box
            // that lights for the agent picked: 0x2E891. Here it stays the click it was.)
            if took && (ui.exact || clicked) {
                ui.take(clicks);
            }
            if took {
                ui.by_click[n] = clicked;
            }
            if reports && (ui.exact || ui.by_click[n]) {
                reported = n as u16 + 1;
            }
        }
        if reported != 0 {
            // (A left click still waiting on the agent already picked
            // chooses nothing.)
            ui.chosen = !(ui.left_click != 0 && ui.pick == reported);
            ui.pick = reported;
        }
        // The group bar: reporting itself, it switches the mode; going to
        // the group, all four agent boxes are shown chosen.
        let clicks = (ui.left_click != 0, ui.right_click != 0);
        let (reports, took) = Ui::button(
            &mut ui.group_bar,
            (clicks.0 || clicks.1) && inside(ui.click_at, GROUP_BAR),
            ui.mode == Mode::Group,
            false,
        );
        if took {
            ui.take(clicks);
        }
        if reports {
            ui.mode = match ui.mode {
                Mode::Group => Mode::One,
                Mode::One => {
                    for (n, b) in ui.agent_boxes.iter_mut().enumerate() {
                        if self.together.is_none_or(|t| t.owns(t.you, n)) {
                            *b = Box {
                                state: 3,
                                redraw: 1,
                            };
                        }
                    }
                    Mode::Group
                }
            };
        }
        // **Not the original's:** a box that is the chosen one and has no more to report, of an
        // agent who is not the selected one, is chosen again. The original can be left so, with
        // one agent's box lit and another taking the orders, until an agent is chosen anew: a
        // key (0x2D65F), or a click on the agent itself, picks one two passes before its box
        // reports it, and a left click in that pass undoes the choice (0x2C8D6); and a key while
        // all go together picks one whose box, lit already, never reports.
        let lit = (ui.pick as usize).checked_sub(1);
        let lit = lit.and_then(|n| ui.agent_boxes.get(n));
        let settled = lit.is_some_and(|b| (b.state, b.redraw) == (3, 0));
        if !ui.exact && reported == 0 && ui.mode == Mode::One && settled {
            ui.chosen |= (self.mine().selected as u16).wrapping_add(1) != ui.pick;
        }
        // The weapon boxes: the first that reports itself is the box chosen.
        self.weapon_boxes(ui);
        let clicks = (ui.left_click != 0, ui.right_click != 0);
        //
        // **Not the original's:** a click is for the box it was made on. A box that comes up
        // chosen, its weapon being in the hand of an agent just selected, reports itself in two
        // passes like one that was clicked (0x2F7E0 marks it for two drawings), and the original
        // takes whatever button of the panel was clicked last for a click on it: with a click on
        // another weapon's box in those passes the weapon in hand is put away and the box
        // clicked left lit with nothing done; with the right button on the agent's own box it
        // is dropped. Here the box that took a click is kept until it reports: among several
        // its report is the one that counts, and only its report is a click's.
        let (mut reported, slot_before) = (0, ui.slot);
        for n in 0..8 {
            let clicked = (clicks.0 || clicks.1) && inside(ui.click_at, weapon_box(n));
            let current = slot_before as usize == n + 1;
            let (reports, took) = Ui::button(&mut ui.weapon_boxes[n], clicked, current, false);
            if took {
                ui.take(clicks);
                ui.clicked = if clicked { n as u16 + 1 } else { 0 };
            }
            if reports && (reported == 0 || (!ui.exact && ui.clicked as usize == n + 1)) {
                reported = n as u16 + 1;
            }
        }
        if reported != 0 {
            ui.slot = reported;
        }
        let of_the_click = reported != 0 && (ui.exact || ui.clicked == reported);
        if of_the_click {
            ui.clicked = 0;
        }
        let mut asked = Asked::default();
        // The right button on the box of an agent in another's hand: only a look.
        if self.together.is_some() && ui.right_click != 0 {
            let boxes = AGENT_BOX.iter().zip(self.team());
            let mut under = boxes.filter(|(place, _)| inside(ui.click_at, **place));
            if let Some((_, i)) = under.next().filter(|&(_, i)| self.in_team(i)) {
                let t = &self.things[i];
                asked.look_at = Some((t.x, t.y, t.z));
                ui.right_click = 0;
            }
        }
        let mut order = self.decide(ui, inp, of_the_click, slot_before, &mut asked);
        if ui.mode == Mode::Group {
            order.code = order.code.wrapping_add(0x20);
        }
        ui.chosen = false;
        (order, asked)
    }

    /// 0x2D610.
    fn decide(
        &mut self,
        ui: &mut Ui,
        inp: &Input,
        weapon_box: bool,
        slot_before: u16,
        asked: &mut Asked,
    ) -> Order {
        let none = Order::default();
        let at = |code: u8, (x, y, z): (i16, i16, i16)| Order {
            code,
            a: x as u16,
            b: y as u16,
            c: z as u16,
        };
        let to = |code: u8, a: u16| Order {
            code,
            a,
            ..Order::default()
        };
        if inp.destruct {
            return to(0x10, 0);
        }
        // (An agent in another's hand is not to be picked.)
        let shared = self.together;
        let ours = |n: u16| shared.is_none_or(|t| t.owns(t.you, n as usize - 1));
        // **Not the original's:** an agent picked by its key, or by a click on it, is selected
        // in this pass. The original (0x2D65F, 0x2D791) only writes 0x5E124: the agent's box
        // lights in the next pass and reports in the one after, and order 6 is made then, so
        // what is clicked until then is still for the agent before; and it picks one who is
        // dead, whose box cannot light, so that no box is lit.
        let fit = |w: &World, n: u16| {
            let agent = w.own().nth(n as usize - 1).filter(|&i| i != usize::MAX);
            agent.is_some_and(|i| w.in_team(i) && !w.is_down(i))
        };
        let selected_now = (self.mine().selected as u16).wrapping_add(1);
        let mut by_key = false;
        if let Some(n) = inp.pick_key.filter(|&n| ours(n)) {
            if ui.exact {
                ui.pick = n;
            } else if fit(self, n) {
                by_key = !ui.chosen && n != selected_now;
                (ui.pick, ui.chosen) = (n, ui.chosen || by_key);
            }
        }
        if inp.reinforce {
            return to(0x17, 0);
        }
        let team: Vec<usize> = self.own().collect();
        let place_of = |ptr: u16| {
            team.iter()
                .position(|&i| i != usize::MAX && self.things[i].ptr == ptr)
        };
        // A click on one of the team (with no weapon under the mouse): in
        // one-agent mode it picks that agent — unless it is the selected one
        // —; in group mode the group gathers round the point.
        if inp.person != 0 && ui.left_click != 0 && inp.weapon == 0 {
            if let Some(k) = place_of(inp.person) {
                match ui.mode {
                    Mode::One if inp.person != self.selected_ptr() => {
                        if ui.exact {
                            ui.pick = k as u16 + 1;
                            return none;
                        }
                        if !fit(self, k as u16 + 1) {
                            return none;
                        }
                        (ui.pick, ui.chosen, by_key) = (k as u16 + 1, true, false);
                    }
                    Mode::One => {}
                    Mode::Group => return at(0x1A, inp.at),
                }
            }
        }
        // The selected agent down, or not in the team (or in another's hand): the first
        // that is neither is picked.
        let selected = self.index_of(self.selected_ptr());
        if selected.is_none_or(|s| self.is_down(s) || !self.in_team(s) || !team.contains(&s)) {
            ui.pick = 0;
            if let Some(k) = team
                .iter()
                .position(|&i| !self.is_down(i) && self.in_team(i))
            {
                (ui.pick, ui.chosen) = (k as u16 + 1, true);
            }
        }
        // A chosen agent is selected: order 6.
        // (The record is found by counting from the player's first, whatever
        // the pick: 5, left by a set-up that found nobody, is the record
        // after the team's four.)
        let first = self.players[self.ending.local].first as u16;
        let picked = (ui.pick != 0)
            .then(|| self.index_of(person_ptr((first + ui.pick) as i32 - 1)))
            .flatten()
            .filter(|&i| self.in_team(i) && ours(ui.pick));
        if let (true, Some(i)) = (ui.chosen, picked) {
            if ui.panel_left {
                ui.mode = Mode::One;
            }
            Self::empty_weapon_boxes(ui, true);
            if ui.panel_right {
                let t = &self.things[i];
                asked.look_at = Some((t.x, t.y, t.z));
            }
            // (A click made in the pass of the agent's key waits a pass, for that agent.)
            if !by_key {
                (ui.left_click, ui.right_click) = (0, 0);
            }
            (ui.panel_left, ui.panel_right) = (false, false);
            return to(6, ui.pick - 1);
        }
        let Some(s) = selected.filter(|&s| self.things[s].ped().is_some()) else {
            // The original reads on in whatever record is there.
            return none;
        };
        let (me, p) = (self.things[s], *self.ped(s));
        let mut order = none;
        // An agent standing with a weapon in hand, the second and third
        // level groups both pulling up: fire at will (order 0x0F) towards
        // the way it faces. A later decision below replaces this.
        if me.state == 0
            && self.pull(s, 2, 10) > 0
            && self.pull(s, 1, 100) > 0
            && p.in_hand != 0
            && p.firing == 0
            // AR 0x2F0A0: with something that shoots.
            && (!self.edition.revolt() || self.armed(s) == Some(true))
        {
            let ahead = |h: u8| ((SIN[h as usize] as i32) << 10 >> 8) as i16;
            order = at(
                0x0F,
                (
                    me.x.wrapping_add(ahead(me.facing)),
                    me.y.wrapping_add(ahead(me.facing.wrapping_add(64))),
                    inp.at.2,
                ),
            );
        }
        // A spent weapon in hand is changed for another of its type (order
        // 0x16) — the selected agent's, or in group mode anyone's (the last
        // such agent's type is the one asked for).
        let spent = |w: &World, i: usize| {
            let q = w.things.get(i)?.ped()?;
            let (kind, ammo) = w.weapon_fields(q.in_hand).filter(|_| q.in_hand != 0)?;
            (ammo < 0 && w.things[i].state != 0x0A).then_some(kind)
        };
        match ui.mode {
            Mode::Group => {
                for &i in team.iter().filter(|&&i| self.in_team(i)) {
                    if let Some(kind) = spent(self, i) {
                        order = to(0x16, kind as u16);
                    }
                }
            }
            Mode::One => {
                if let Some(kind) = spent(self, s) {
                    order = to(0x16, kind as u16);
                }
            }
        }
        // On the scanner the point is worked out from the agent's place.
        let scanner = (inp.mouse.0 < PANEL_WIDTH && inp.mouse.1 >= SCANNER_TOP).then(|| {
            (
                inp.mouse.0 as i32 - SCANNER_MIDDLE.0 as i32,
                inp.mouse.1 as i32 - SCANNER_MIDDLE.1 as i32,
            )
        });
        let clicked_on_panel = ui.click_at.0 < PANEL_WIDTH;
        let point = match scanner {
            Some((dx, dy)) => {
                let step = 0x100 / ui.scanner_scale.max(1) as i32;
                let x = (me.x as i32 + step * dx) as u16;
                let y = (me.y as i32 + step * dy) as u16;
                (
                    x.clamp(0x100, 0x7F00) as i16,
                    y.clamp(0x100, 0x5F00) as i16,
                    me.z.wrapping_add(0x80),
                )
            }
            None => inp.at,
        };
        // 0x2DCCF: the words for what the selected agent is doing.
        self.word_agent(s);
        // Both buttons down: panic (order 0x11).
        if ui.left_held && ui.right_held {
            (ui.left_click, ui.right_click) = (0, 0);
            (ui.panel_left, ui.panel_right) = (false, false);
            return at(0x11, point);
        }
        // A left click on the scanner: walk there.
        if scanner.is_some() && ui.left_click != 0 {
            (ui.left_click, ui.panel_left) = (0, false);
            return at(3, point);
        }
        // A left click on the map: a vehicle — get in, or out if in it; a
        // weapon — pick it up; a person — go to it (itself: stop); else walk.
        if ui.left_click != 0 && !clicked_on_panel {
            (ui.left_click, ui.panel_left) = (0, false);
            return if inp.vehicle != 0 {
                if self.rides(s, inp.vehicle) {
                    to(0x19, 0)
                } else {
                    to(9, inp.vehicle)
                }
            } else if inp.weapon != 0 {
                to(5, inp.weapon)
            } else if inp.person != 0 {
                to(if inp.person == me.ptr { 0x18 } else { 4 }, inp.last)
            } else if inp.transport && self.edition.revolt() {
                at(0x1B, point)
            } else {
                at(3, point)
            };
        }
        // A right click on the scanner: look there.
        if scanner.is_some() && ui.right_click != 0 {
            asked.look_at = Some(point);
            asked.unsigned = true;
            (ui.right_click, ui.panel_right) = (0, false);
            return none;
        }
        // The right button on the map with a weapon in hand: shoot — on the
        // click, or for as long as it is down with a weapon that keeps
        // firing (0x3A0A0). At a person (not itself), else a vehicle, else
        // the point.
        if ui.right_held && inp.mouse.0 >= PANEL_WIDTH && p.in_hand != 0 {
            let keeps_firing = self.fires_on(s);
            if keeps_firing || ui.right_click != 0 {
                ui.right_click = 0;
                ui.panel_right = false;
                let target = [inp.person, inp.vehicle]
                    .into_iter()
                    .enumerate()
                    .find(|&(k, ptr)| ptr != 0 && (k == 1 || ptr != me.ptr))
                    .and_then(|(_, ptr)| self.index_of(ptr));
                return match target {
                    Some(i) => {
                        let t = &self.things[i];
                        at(8, (t.x, t.y, t.z.wrapping_add(0x80)))
                    }
                    None => at(8, point),
                };
            }
        }
        // A weapon box: with the right button the weapon is put down; with
        // the left it is taken in hand — or, if its box was the one already
        // chosen, put away.
        //
        // **Not the original's:** not while the agent is putting a weapon down (state 0x0A).
        // The original orders it all the same; the weapon then taken in hand is the one the
        // agent lets go of when it has done, after the one it was putting down, and both are
        // gone (seen in the original: RE-NOTES). The click is lost instead.
        if weapon_box && !ui.exact && me.state == 0x0A {
            (ui.panel_left, ui.panel_right) = (false, false);
            (ui.left_click, ui.right_click) = (0, 0);
        } else if weapon_box {
            if ui.panel_right {
                (ui.panel_right, ui.right_click) = (false, 0);
                return to(0x0A, self.nth_weapon(s, ui.slot));
            }
            if ui.panel_left {
                (ui.panel_left, ui.left_click) = (false, 0);
                if ui.slot == slot_before {
                    ui.slot = 0;
                    return to(0x0B, 0);
                }
                return to(7, self.nth_weapon(s, ui.slot));
            }
        }
        // The left button down, the click made on a level bar of an agent
        // box (three bands of the box: 46..=60 below its top the first
        // group, 60..=74 the third, 74..=88 the second): that level's aim,
        // 0..=255 along the bar's 0x37 pixels by where the mouse is now.
        if ui.left_held && clicked_on_panel {
            let (cx, cy) = (ui.click_at.0 as i32, ui.click_at.1 as i32);
            for (n, &(x, y, _, _)) in AGENT_BOX.iter().enumerate() {
                let (x, y) = (x as i32, y as i32);
                if !(x + 4..=x + 0x3B).contains(&cx) {
                    continue;
                }
                let bands = [(0x2E, 0x3C, 0x0C), (0x3C, 0x4A, 0x0E), (0x4A, 0x58, 0x0D)];
                let band = bands
                    .into_iter()
                    .find(|&(top, bottom, _)| (y + top..=y + bottom).contains(&cy));
                if let Some((_, _, code)) = band.filter(|_| ours(n as u16 + 1)) {
                    ui.left_click = 0;
                    let value = (((inp.mouse.0 as i32 - (x + 4)) << 8) / 0x37) as i16;
                    return Order {
                        code,
                        a: n as u16,
                        b: value.clamp(0, 0xFF) as u16,
                        c: 0,
                    };
                }
            }
        }
        order
    }

    /// 0x3A0A0: the entry of 0x5A6EA for the weapon in hand — nonzero for
    /// the weapons that go on firing while the button is down.
    fn fires_on(&self, i: usize) -> bool {
        self.in_hand(i)
            .and_then(|(kind, _)| crate::people::NO_WAIT.get(kind as usize).copied())
            .unwrap_or(0)
            != 0
    }
}
