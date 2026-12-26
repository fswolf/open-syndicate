//! The scanner: MAIN.EXE 0x1BEC0, called from the panel's drawing (0x2D0E0)
//! for the selected agent, in a window of 128 x 128 at (0, 0x110) of the
//! screen. It is drawn afresh every pass into the screen about to be shown.
//!
//! A pixel is 256 / scale of the map: scale 8 (16 tiles across), or 4 while
//! one of the team carries a weapon of type 0x0A. The selected agent is in
//! the middle. First the ground, a square a tile by the surface type of the
//! tile in the lowest layer; then the things, tile list by tile list; a
//! black cross through the agent; the people as round spots; and a ring
//! about the first objective still open.
//!
//! The ring starting again asks for a sound (`Draw::Sound`). In a network game
//! (`network`; AR 0x1C284) everyone's people are in the colour of their player, the
//! others' only while the local player's scanner is in hand and has something
//! left, which a ring about the selected agent tells.

use crate::{
    command::Ui,
    ending::bit,
    math::dist,
    panel::Draw,
    tables::SIN,
    thing::{flag, Body},
    world::person_ptr,
    World,
};

/// The window the scanner is drawn in: left, top, width, height.
pub const WINDOW: (i32, i32, i32, i32) = (0, 0x110, 0x80, 0x80);

/// AR 0x703E8: the players' colours in a network game, who have their numbers
/// for colours there.
pub const SIDES: [u8; 8] = [6, 7, 0xE, 3, 0xB, 0xC, 0xD, 0xF];

/// AR 0x1C00C: the states of the raid's planes.
const PLANES: std::ops::RangeInclusive<u8> = 0x3C..=0x41;

/// The colour of a tile's square by its surface type (jump table 0x1BE1C);
/// none for type 0, type 12 and types above 15.
pub(crate) fn ground(kind: u8) -> Option<u8> {
    match kind {
        1..=4 | 13 => Some(0xF),
        5 | 14 => Some(7),
        6..=9 | 11 | 15 => Some(0xA),
        10 => Some(0),
        _ => None,
    }
}

impl World {
    /// 0x3A030: is there a weapon of the type in the chain the person
    /// carries? (The original reads the type and the link of whatever the
    /// chain names; here a link to anything but a weapon ends the search.)
    fn carries_type(&self, i: usize, kind: u8) -> bool {
        let Some(mut ptr) = self.things.get(i).and_then(|t| t.ped()).map(|p| p.weapon) else {
            return false;
        };
        for _ in 0..=self.weapons.len() {
            match self.thing_at(ptr).map(|t| (t.state, t.body)) {
                Some((state, Body::Weapon(w))) if ptr != 0 => {
                    if state == kind {
                        return true;
                    }
                    ptr = w.next;
                }
                _ => return false,
            }
        }
        false
    }

    /// The scanner's part of a pass's drawing: the scale is settled
    /// (0x2D1AF), then the picture made (0x1BEC0) if an agent is selected.
    /// The pieces count from the corner of `WINDOW` and are for the screen
    /// about to be shown, not for the panel's kept picture.
    pub fn scan(&self, ui: &mut Ui) -> Vec<Draw> {
        // A weapon of type 0x0A in the team makes a scale of 8 into 4; none
        // makes it 8.
        if self.team().any(|i| self.carries_type(i, 0x0A)) {
            if ui.scanner_scale == 8 {
                ui.scanner_scale = 4;
            }
        } else {
            ui.scanner_scale = 8;
        }
        let p = self.mine();
        if p.selected < 0 {
            return Vec::new();
        }
        match self.index_of(person_ptr(p.first as i32 + p.selected as i32)) {
            Some(agent) => self.scanner(ui, agent),
            None => Vec::new(),
        }
    }

    /// 0x1BEC0.
    fn scanner(&self, ui: &mut Ui, agent: usize) -> Vec<Draw> {
        let mut out = Vec::new();
        let scale = ui.scanner_scale as i32;
        let (ax, ay) = (self.things[agent].x as i32, self.things[agent].y as i32);
        let tiles = 0x80 / scale;
        let unit = 0x100 / scale;
        // The corner: half the scanner's width back from the agent, as 16
        // bits.
        let half = 0x8000 / scale / 2;
        let (x0, y0) = ((ax - half) as i16 as i32, (ay - half) as i16 as i32);
        let (sub_x, sub_y) = ((x0 & 0xFF) / unit, (y0 & 0xFF) / unit);
        let (tx0, ty0) = (x0 / 256, y0 / 256);
        // The tiles looked at: two more each way than fit; a row past the
        // map's last ends the rows, a column past it the row.
        let rows = move || {
            (ty0..=ty0 + tiles + 1)
                .take_while(|&ty| ty < 0x60)
                .filter(|&ty| ty >= 0)
        };
        let cols = move || {
            (tx0..=tx0 + tiles + 1)
                .take_while(|&tx| tx < 0x80)
                .filter(|&tx| tx >= 0)
        };
        for ty in rows() {
            for tx in cols() {
                let tile = self.surface.map().tile(tx as usize, ty as usize, 0);
                if let Some(colour) = ground(self.surface.kind_of(tile)) {
                    out.push(Draw::Rect {
                        x: (tx - tx0) * scale - sub_x,
                        y: (ty - ty0) * scale - sub_y,
                        w: scale,
                        h: scale,
                        colour,
                    });
                }
            }
        }
        // The things, at most 0x12C of a tile's list.
        let blink = |n: u8| (ui.blink / n) & 1 != 0;
        let local = self.ending.local as i32;
        // The player of a people record: its number over 8.
        let player = |ptr: u16| (ptr as i32 - 2) / 92 / 8;
        let size = (scale / 2).max(1);
        let mut spots: Vec<(i32, i32, u8)> = Vec::new();
        let mut planes: Vec<(i32, i32, u8)> = Vec::new();
        let revolt = self.edition.revolt();
        let (mut cross_x, mut cross_y) = (-1, -1);
        for ty in rows() {
            for tx in cols() {
                for &i in self.grid.at((tx + ty * 128) as usize).iter().take(0x12C) {
                    let t = &self.things[i as usize];
                    let px = (tx - tx0) * scale - sub_x + (t.x as i32 & 0xFF) * scale / 256;
                    let py = (ty - ty0) * scale - sub_y + (t.y as i32 & 0xFF) * scale / 256;
                    // AR 0x1C009: the planes of an air raid.
                    let plane = matches!(t.body, Body::Effect(_)) && PLANES.contains(&t.state);
                    if revolt && plane {
                        planes.push((px as i16 as i32, py as i16 as i32, t.facing));
                        continue;
                    }
                    if t.flags & flag::DOWN != 0
                        || (t.flags & flag::OUT != 0 && player(t.ptr) != local)
                    {
                        continue;
                    }
                    let small = |colour: u8| Draw::Rect {
                        x: px as i16 as i32 - 1,
                        y: py as i16 as i32 - 1,
                        w: 2,
                        h: 2,
                        colour,
                    };
                    match t.body {
                        Body::Car(_) => out.push(Draw::Rect {
                            x: px as i16 as i32 - size / 2,
                            y: py as i16 as i32 - size / 2,
                            w: size,
                            h: size,
                            colour: 0xC,
                        }),
                        Body::Weapon(_) if blink(2) => out.push(small(4)),
                        Body::Ped(p) => {
                            if p.kind & 8 != 0 && p.leader == 0 {
                                spots.push((px, py, 4));
                            } else if p.kind & 4 != 0 && p.leader == 0 {
                                spots.push((px, py, 0xF));
                            } else {
                                // Whose it is: an agent its own player's,
                                // anyone with a leader the leader's.
                                let side = match p.leader {
                                    0 => (p.kind & 2 != 0).then(|| player(t.ptr)),
                                    leader => Some(player(leader)),
                                };
                                // AR 0x1C4C7: not whoever rides.
                                let rides = revolt && t.flags & flag::OUT != 0;
                                let net = self.network.as_ref();
                                match side.filter(|_| !rides) {
                                    // (Somebody's, but not to be seen.)
                                    Some(s) if net.is_some_and(|n| s != local && n.sight <= 0) => {}
                                    Some(s) if net.is_some() => {
                                        spots.push((px, py, SIDES[(s & 7) as usize]))
                                    }
                                    None if net.is_some() && side.is_some() => {}
                                    None if blink(2) => out.push(small(0xC)),
                                    None => {}
                                    Some(s) if s == local => {
                                        let won = p.leader != 0 && p.kind & 0x20 != 0;
                                        spots.push((px, py, 0xB + (won && blink(3)) as u8));
                                    }
                                    Some(_) => spots.push((px, py, 0xE)),
                                }
                            }
                            if i as usize == agent {
                                (cross_x, cross_y) = (px, py);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // A cross through the selected agent (off the picture if the agent
        // was not come by), then the people: each spot's rim first (black,
        // or the spot's colour and 8, by turns), then the spots.
        out.push(Draw::Upright {
            x: cross_x as i16 as i32,
            y: 0,
            to: 0x80,
            colour: 0,
        });
        out.push(Draw::Across {
            x: 0,
            to: 0x80,
            y: cross_y as i16 as i32,
            colour: 0,
        });
        let spot = |&(x, y, colour): &(i32, i32, u8), size: i32, rim: bool| Draw::Spot {
            x: x as i16 as i32,
            y: y as i16 as i32,
            size,
            colour: match rim {
                true if blink(2) => 0,
                true => (colour + 8) & 0xF,
                false => colour,
            },
        };
        out.extend(spots.iter().map(|s| spot(s, 4, true)));
        out.extend(spots.iter().map(|s| spot(s, 3, false)));
        // AR 0x1C726: each plane a triangle, long along its way.
        for (x, y, facing) in planes {
            let ahead = |far: i32, h: u8| {
                let along = |h: u8| (SIN[h as usize] as i32 * far) >> 8;
                (x + along(h), y + along(h.wrapping_add(0x40)))
            };
            let nose = ahead(4, facing);
            let left = ahead(5, facing.wrapping_sub(0x60));
            let right = ahead(5, facing.wrapping_add(0x60));
            for (from, to) in [(nose, left), (left, right), (nose, right)] {
                let colour = 0xC;
                out.push(Draw::Line { from, to, colour });
            }
        }
        // AR 0x1C937: how much the scanner in hand has left, a ring that
        // widens as it runs down.
        if let Some(net) = &self.network {
            let full = self.edition.kinds().full[0x0A] as i32;
            let (full, left) = (full + full / 4, net.sight as i32);
            if cross_x != -1 && left > 0 {
                out.push(Draw::Ring {
                    x: cross_x as i16 as i32,
                    y: cross_y as i16 as i32,
                    r: (full - left) * 90 / full,
                    colour: 0xC,
                });
            }
            return out;
        }
        // The first objective still open, while the mission is undecided
        // (0x60AFC is 1).
        if self.ending.flags != bit::RUNNING {
            return out;
        }
        for o in self.objectives().iter().take(8) {
            let word = |at: usize| u16::from_le_bytes([o[at], o[at + 1]]);
            if o[..4] != [0; 4] {
                continue;
            }
            // Jump table 0x1BE74.
            let (tx, ty, place) = match word(4) {
                0 | 0x11.. => continue,
                // A thing: the record's place, whatever has become of it.
                1..=3 | 5 | 0xE | 0xF => match self.index_of(word(6)) {
                    Some(i) => (self.things[i].x as i32, self.things[i].y as i32, false),
                    // (A pointer that names no record: the original reads
                    // the bytes there; nothing is drawn here.)
                    None => break,
                },
                0x10 => (word(8) as i32, word(0xA) as i32, true),
                _ => break,
            };
            let (sx, sy) = ((tx - ax) / unit + 0x40, (ty - ay) / unit + 0x40);
            let (sx, sy) = (sx as i16, sy as i16);
            let on_it = (0..0x80).contains(&sx) && (0..0x80).contains(&sy);
            ui.pulse = ui.pulse.wrapping_add(scale as u16);
            let far = dist((0x40 - sx as i32) as i16, (0x40 - sy as i32) as i16);
            if ui.pulse as i32 > far as i32 + 4 * scale {
                ui.pulse = if place { 3 } else { 0 };
                // The ring starts again: its sound (0x387E0), unless that
                // is turned off (0x60B4B) — and for a place only while the
                // place is off the scanner.
                if self.sounds.ring && !(place && on_it) {
                    out.push(Draw::Sound {
                        sample: crate::sound::sample::RING,
                    });
                }
            }
            let ring = |r: i32, colour: u8| Draw::Ring {
                x: sx as i32,
                y: sy as i32,
                r,
                colour,
            };
            // A place to reach that is on the scanner has a ring of a size
            // of its own, blinking; everything else the spreading one.
            out.push(if place && on_it {
                ring(scale * 3, 0xE - 8 * blink(4) as u8)
            } else {
                ring(ui.pulse as i16 as i32, 0xC)
            });
            break;
        }
        out
    }
}
