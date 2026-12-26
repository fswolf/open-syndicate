//! The panel's picture: what `Ui::draw` asks to have drawn, and the drawing.
//!
//! The original draws the panel piece by piece as things change (0x2D0E0:
//! the buttons by 0x2E4A0, the agents' boxes by 0x2EE30) onto a picture it
//! keeps; `Ui::draw` gives the pieces of a pass in order and `paint` puts
//! them on a picture the caller keeps. The pieces are frames of the sprite
//! animations (0x1E050), filled boxes (0x4276B), upright lines (0x41E2D)
//! and, in each agent's box, the agent itself as it looks at that moment
//! (0x1E1C0).
//!
//! One kind of piece is not for the picture kept: the agents in their boxes
//! (`Draw::Figure`). The original draws them every pass into the screen it
//! is about to show (0x4CEF2 writes through the pointer at 0x55368, the
//! buttons and bars through the one at 0x55374), so they belong on a copy
//! of the kept picture, made afresh for each showing.
//!
//! The scanner's pieces (`scanner`) are drawn every pass in the same way,
//! inside a window of their own (`paint_in`).
//!
//! The line of words (`words`) is the last piece of `Ui::draw`, and of the
//! same sort: letters (0x4F69B) written over the strip between the agents
//! and the weapons every pass.

use crate::{thing::Body, World};
use syn_formats::{anim::AnimSet, font::PanelFont, image::Indexed, sprite::SpriteBank, Error};

/// The panel is the left 128 of the screen's 640, and all its 400 high.
pub const WIDTH: usize = 0x80;
pub const HEIGHT: usize = 400;

/// A weapon box with nothing in it shows picture 0x49.
pub const EMPTY_WEAPON: u16 = 0x49;

/// The picture of a weapon's box by its type (jump table 0x2F784): four
/// apart from 0x4B for types 1 to 12; 13 to 15 share one, 17 to 19 another.
pub fn weapon_picture(kind: u8) -> u16 {
    match kind {
        1..=12 => 0x4B + 4 * (kind as u16 - 1),
        13..=15 => 0x83,
        16 => 0x87,
        17..=19 => 0x8B,
        _ => EMPTY_WEAPON,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Draw {
    /// The first frame of an animation, its elements placed from (x, y).
    Picture { anim: u16, x: i32, y: i32 },
    /// A thing's frame as it is now; an agent's head in its player's colour.
    Figure { thing: usize, x: i32, y: i32 },
    /// A filled box. A width or height below 0 runs the other way from
    /// (x, y); 0 draws nothing.
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        colour: u8,
    },
    /// A line from y down to `to`, both drawn.
    Upright { x: i32, y: i32, to: i32, colour: u8 },
    /// A line from x across to `to`, both drawn (0x41EEE).
    Across { x: i32, to: i32, y: i32, colour: u8 },
    /// A line from one point to another (0x1B3A0), both ends drawn.
    Line {
        from: (i32, i32),
        to: (i32, i32),
        colour: u8,
    },
    /// A filled round spot (0x1B5D0) of size 2, 3 or 4: rows of 1, 3, 1;
    /// of 3, 5, 5, 5, 3; of 3, 5, 7, 7, 7, 5, 3. (The routine has shapes up
    /// to size 8; nothing ported asks for them, and they are not drawn.)
    Spot {
        x: i32,
        y: i32,
        size: i32,
        colour: u8,
    },
    /// A ring (0x1BBD0), drawn point by point.
    Ring { x: i32, y: i32, r: i32, colour: u8 },
    /// A sprite of the bank at a place of the whole screen (0x4CEF2): the
    /// map's things and marks. `screen::paint` draws these; on a panel's
    /// picture they are passed over.
    Sprite {
        sprite: u16,
        x: i32,
        y: i32,
        flags: u16,
    },
    /// After a thing's sprites: the tiles in front of it put back over
    /// them (0x43806, with its arguments as 0x1D450 gives them: the thing's
    /// place, the map offsets of its box's lower left corner, and the box
    /// on the map's part of the screen). `screen::paint` does it.
    Behind {
        at: (i16, i16, i16),
        offset: (i16, i16),
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    },
    /// The first frame of an animation into the screen's page (0x1E110):
    /// drawn as `Picture` is, but it asks for no sound.
    Card { anim: u16, x: i32, y: i32 },
    /// A sample asked for by something drawn — the frame of a thing on the
    /// screen (0x1D748), the scanner's ring starting again. Nothing to
    /// paint: `World::hear` takes these.
    Sound { sample: u8 },
    /// A line of letters (0x4F69B) from the set of a colour: up to 16, to
    /// the first 0. Each letter fills 8 x 12 pixels whatever was there, and
    /// starts on a multiple of 8 across.
    Text {
        text: crate::words::Line,
        x: i32,
        y: i32,
        set: u8,
    },
}

impl Draw {
    /// Is this for the screen about to be shown, not for the picture kept?
    pub fn passing(&self) -> bool {
        matches!(
            self,
            Draw::Figure { .. } | Draw::Text { .. } | Draw::Sprite { .. } | Draw::Behind { .. }
        )
    }
}

/// An agent's head is drawn from sprites 0x29..=0x30; each player has eight
/// of its own from 0x461 on (0x1E242), by the colour in the player's record
/// (+0xF, 0x5E4AB).
fn head(sprite: u16, colour: Option<u8>) -> usize {
    let s = (sprite / 6) as usize;
    match colour {
        Some(c) if (0x29..0x31).contains(&s) => 0x461 + 8 * c as usize + (s - 0x29),
        _ => s,
    }
}

fn frame_onto(
    to: &mut Indexed,
    frame: u16,
    (x, y): (i32, i32),
    colour: Option<u8>,
    anims: &AnimSet,
    bank: &SpriteBank,
) -> Result<(), Error> {
    let Some(f) = anims.frames.get(frame as usize) else {
        return Ok(());
    };
    let (mut e, mut hops) = (f.first as usize, 0);
    while e != 0 && hops < anims.elements.len() {
        let el = anims.elements[e];
        if el.sprite != 0 {
            let mut img = bank.get(head(el.sprite, colour))?;
            if el.mirrored() {
                img = img.mirrored();
            }
            to.blit(&img, (x + el.x as i32) as isize, (y + el.y as i32) as isize);
        }
        (e, hops) = (el.next as usize, hops + 1);
    }
    Ok(())
}

/// 0x1B3A0: the points of a line, from the end that is less along the longer
/// way (down, if both are as long), by whole-number steps.
fn line(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let wide = (b.0 - a.0).abs() > (b.1 - a.1).abs();
    let turn = |(x, y): (i32, i32)| if wide { (x, y) } else { (y, x) };
    let (a, b) = (turn(a), turn(b));
    let ((mut at, mut off), (end, other)) = if a.0 > b.0 { (b, a) } else { (a, b) };
    let (long, short) = (end - at, (other - off).abs());
    let mut owed = 2 * short - long;
    let mut out = vec![turn((at, off))];
    while at < end {
        at += 1;
        if owed < 0 {
            owed += 2 * short;
        } else {
            off += if off > other { -1 } else { 1 };
            owed += 2 * (short - long);
        }
        out.push(turn((at, off)));
    }
    out
}

/// What the pieces are drawn from: the sprite animations, the sprites and
/// the letters (HREQ.DAT).
#[derive(Clone, Copy)]
pub struct Art<'a> {
    pub anims: &'a AnimSet,
    pub bank: &'a SpriteBank,
    pub font: &'a PanelFont,
}

/// Put a pass's pieces on the panel's picture (`WIDTH` x `HEIGHT`).
/// `colours` gives each player's colour, by the player's number.
pub fn paint(
    panel: &mut Indexed,
    pieces: &[Draw],
    w: &World,
    colours: &[u8],
    art: Art,
) -> Result<(), Error> {
    let all = (0, 0, panel.width as i32, panel.height as i32);
    paint_in(panel, all, pieces, w, colours, art)
}

/// The same inside a window of the picture (the original keeps one at
/// 0x55380: left, top, width, height): the pieces' places count from its
/// corner, and boxes, lines, spots and rings stop at its edges.
pub fn paint_in(
    panel: &mut Indexed,
    (left, top, wide, high): (i32, i32, i32, i32),
    pieces: &[Draw],
    w: &World,
    colours: &[u8],
    art: Art,
) -> Result<(), Error> {
    let (anims, bank) = (art.anims, art.bank);
    let dot = |panel: &mut Indexed, x: i32, y: i32, colour: u8| {
        let (px, py) = (x + left, y + top);
        if (0..wide).contains(&x)
            && (0..high).contains(&y)
            && (0..panel.width as i32).contains(&px)
            && (0..panel.height as i32).contains(&py)
        {
            panel.set(px as usize, py as usize, colour);
        }
    };
    for &d in pieces {
        match d {
            Draw::Picture { anim, x, y } | Draw::Card { anim, x, y } => {
                let frame = anims.anims.get(anim as usize).copied().unwrap_or(0);
                frame_onto(panel, frame, (x + left, y + top), None, anims, bank)?;
            }
            Draw::Figure { thing, x, y } => {
                let t = &w.things[thing];
                // The player is the people record's number over 8.
                let colour = match t.body {
                    Body::Ped(_) => colours.get(t.id.index / 8).copied(),
                    _ => None,
                };
                frame_onto(panel, t.frame, (x + left, y + top), colour, anims, bank)?;
            }
            Draw::Rect {
                mut x,
                mut y,
                mut w,
                mut h,
                colour,
            } => {
                if w < 0 {
                    (x, w) = (x + w, -w);
                }
                if h < 0 {
                    (y, h) = (y + h, -h);
                }
                for py in y.max(0)..(y + h).min(high) {
                    for px in x.max(0)..(x + w).min(wide) {
                        dot(panel, px, py, colour);
                    }
                }
            }
            Draw::Across { x, to, y, colour } => {
                let (x, to) = if x < to + 1 { (x, to + 1) } else { (to + 1, x) };
                for px in x.max(0)..to.min(wide) {
                    dot(panel, px, y, colour);
                }
            }
            Draw::Line { from, to, colour } => {
                for (px, py) in line(from, to) {
                    dot(panel, px, py, colour);
                }
            }
            Draw::Spot { x, y, size, colour } => {
                // Half the width of each row, from the middle one outwards.
                let rows: &[i32] = match size.clamp(2, 8) {
                    2 => &[1, 0],
                    3 => &[2, 2, 1],
                    4 => &[3, 3, 2, 1],
                    _ => &[],
                };
                for (dy, &half) in rows.iter().enumerate() {
                    for py in [y - dy as i32, y + dy as i32] {
                        for px in x - half..=x + half {
                            dot(panel, px, py, colour);
                        }
                    }
                }
            }
            Draw::Ring { x, y, r, colour } => {
                // The eight points of a step: a across and b down, and b
                // across and a down, each way.
                let eight = |panel: &mut Indexed, a: i32, b: i32| {
                    for (dx, dy) in [(a, b), (b, a)] {
                        for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                            dot(panel, x + sx * dx, y + sy * dy, colour);
                        }
                    }
                };
                let (mut a, mut b, mut d) = (0i32, r, 3 - 2 * r);
                if r as i16 > 0 {
                    loop {
                        eight(panel, a, b);
                        if (d as i16) < 0 {
                            d += 4 * a + 6;
                        } else {
                            d += 4 * (a - b) + 10;
                            b -= 1;
                        }
                        a += 1;
                        if a as i16 >= b as i16 {
                            break;
                        }
                    }
                }
                if a as i16 == b as i16 {
                    eight(panel, a, b);
                }
            }
            Draw::Upright { x, y, to, colour } => {
                let (y, to) = if y < to + 1 { (y, to + 1) } else { (to + 1, y) };
                for py in y.max(0)..to.min(high) {
                    dot(panel, x, py, colour);
                }
            }
            Draw::Sprite { .. } | Draw::Behind { .. } | Draw::Sound { .. } => {}
            Draw::Text { text, x, y, set } => {
                // The routine knows no window: only the picture's edges
                // stop it here. A character with no letter (the original
                // reads outside the set for one) is left undrawn.
                let letters = text.iter().take_while(|&&c| c != 0);
                for (k, &c) in letters.enumerate() {
                    let Some(rows) = art.font.letter(set as usize, c) else {
                        continue;
                    };
                    let cx = (x + left) / 8 * 8 + 8 * k as i32;
                    for (dy, row) in rows.iter().enumerate() {
                        for (dx, &colour) in row.iter().enumerate() {
                            let (px, py) = (cx + dx as i32, y + top + dy as i32);
                            if (0..panel.width as i32).contains(&px)
                                && (0..panel.height as i32).contains(&py)
                            {
                                panel.set(px as usize, py as usize, colour);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
