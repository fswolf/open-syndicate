//! The viewer's pictures: the game's screen, the map with the free camera, the marks over it,
//! the tiles.

use crate::{Viewer, BG};
use std::rc::Rc;
use syn_engine::command;
use syn_formats::{
    game::{PedKind, Table},
    image::Palette,
    tiles::{TileSet, TILE_H, TILE_W},
};

/// Tile set pre-converted to 0RGB with transparency, for one palette.
pub(super) struct RgbTiles {
    px: Vec<Vec<u32>>,
    op: Vec<Vec<bool>>,
}

impl RgbTiles {
    pub(super) fn new(ts: &TileSet, pal: &Palette) -> Self {
        let lut = lut(pal);
        RgbTiles {
            px: ts
                .tiles
                .iter()
                .map(|t| t.pixels.iter().map(|&c| lut[c as usize]).collect())
                .collect(),
            op: ts.tiles.iter().map(|t| t.opaque.clone()).collect(),
        }
    }
}

pub(super) struct RgbSprite {
    w: usize,
    h: usize,
    px: Vec<u32>,
    op: Vec<bool>,
    anchor: (i32, i32),
}

pub(super) fn lut(pal: &Palette) -> [u32; 256] {
    let mut l = [0u32; 256];
    for (i, e) in l.iter_mut().enumerate() {
        let [r, g, b] = pal.rgb8(i as u8);
        *e = (r as u32) << 16 | (g as u32) << 8 | b as u32;
    }
    l
}

impl Viewer {
    /// The game's screen, 640 x 400 in the mission's palette.
    pub(super) fn draw_screen(&mut self, buf: &mut [u32]) {
        let mouse = self.game_mouse();
        let Some(play) = self.play.as_mut() else {
            return;
        };
        play.mouse = mouse;
        let l = lut(&self.palettes[self.pal_idx]);
        for (b, &c) in buf.iter_mut().zip(&play.screen().pixels) {
            *b = l[c as usize];
        }
    }

    /// Draw the map viewport (vw x vh world pixels at self.cam) into buf.
    pub(super) fn draw_map(&self, buf: &mut [u32], vw: usize, vh: usize) {
        buf.fill(BG);
        let m = &self.map;
        let (ox, oy) = self.world_origin();
        let (cx, cy) = (self.cam.0.round() as isize, self.cam.1.round() as isize);
        for s in 0..(m.size_x + m.size_y) {
            // Whole diagonal row off-screen? (rows only move down with s; z lifts them up)
            let row_y = s as isize * 16 + oy - cy;
            if row_y - (m.size_z as isize * 16) > vh as isize {
                break;
            }
            if row_y + TILE_H as isize + 16 < 0 {
                continue;
            }
            for z in 0..m.size_z {
                for x in s.saturating_sub(m.size_y - 1)..=s.min(m.size_x - 1) {
                    let y = s - x;
                    let t = m.tile(x, y, z) as usize;
                    if t != 0 {
                        let sx = (x as isize - y as isize) * 32 + ox - cx;
                        let sy = row_y - z as isize * 16;
                        blit_rgb(
                            buf,
                            vw,
                            vh,
                            &self.rgb_tiles.px[t],
                            &self.rgb_tiles.op[t],
                            TILE_W,
                            TILE_H,
                            sx,
                            sy,
                        );
                    }
                    // Things standing in this cell draw right after its tile, so tiles
                    // further forward still cover them. Exact DOS ordering: DOS-match item.
                    if self.show_sprites {
                        if let Some(list) = self.buckets.get(&(x, y, z)) {
                            for &r in list {
                                self.draw_thing(buf, vw, vh, r);
                            }
                        }
                    }
                }
            }
        }
    }

    fn rgb_frame(&self, frame: u16) -> Option<Rc<RgbSprite>> {
        if let Some(c) = self.frame_cache.borrow().get(&frame) {
            return Some(c.clone());
        }
        let c = self.files.anims.compose(frame, &self.files.sprites).ok()?;
        let l = lut(&self.palettes[self.pal_idx]);
        let spr = Rc::new(RgbSprite {
            w: c.image.width,
            h: c.image.height,
            px: c.image.pixels.iter().map(|&p| l[p as usize]).collect(),
            op: c.image.opaque.clone(),
            anchor: c.anchor,
        });
        self.frame_cache.borrow_mut().insert(frame, spr.clone());
        Some(spr)
    }

    fn draw_thing(&self, buf: &mut [u32], vw: usize, vh: usize, idx: usize) {
        let Some(a) = self.world().and_then(|w| w.things.get(idx)) else {
            return;
        };
        let Some(spr) = self.rgb_frame(a.frame) else {
            return;
        };
        let (ax, ay) = self.world_px_u(a.x as i32, a.y as i32, a.z as i32);
        let x = (ax - self.cam.0).round() as isize - spr.anchor.0 as isize;
        let y = (ay - self.cam.1).round() as isize - spr.anchor.1 as isize;
        blit_rgb(buf, vw, vh, &spr.px, &spr.op, spr.w, spr.h, x, y);
    }

    pub(super) fn draw_overlay(&self, buf: &mut [u32], vw: usize, vh: usize) {
        let Some(m) = &self.mission else { return };
        if !self.overlay {
            return;
        }
        let cam = self.cam;
        let to_view = |(x, y): (f64, f64)| ((x - cam.0) as isize, (y - cam.1) as isize);
        if self.paths {
            for p in m.people.iter().filter(|p| p.is_live()) {
                let Some(start) = p.scenario_next() else {
                    continue;
                };
                let Ok(chain) = m.scenario_chain(start) else {
                    continue;
                };
                let mut prev = to_view(self.world_px(p.pos));
                let z = p.pos.z as f64 / 256.0;
                for i in chain {
                    let sc = &m.scenarios[i];
                    if sc.b[0] == 0 && sc.b[1] == 0 {
                        continue;
                    }
                    let (tx, ty) = sc.tile_xy();
                    let pt = to_view(self.world_px_f(tx as f64, ty as f64, z));
                    line(buf, vw, vh, prev, pt, 0x50_c8_ff);
                    marker(buf, vw, vh, pt, 1, 0x50_c8_ff);
                    prev = pt;
                }
            }
        }
        let Some(w) = self.world() else { return };
        for a in w.things.iter().filter(|a| a.visible()) {
            let (r, t) = (a.id, m.get(a.id));
            let at = to_view(self.world_px_u(a.x as i32, a.y as i32, a.z as i32));
            let draw = |buf: &mut [u32], col: u32, r: isize| marker(buf, vw, vh, at, r, col);
            match r.table {
                Table::People => {
                    // The kind word as it is now (the start-up and the game
                    // change it); the file's only where that says nothing.
                    let kind = a.ped().map_or(0, |p| p.kind);
                    let col = match (r.index, t.ped_kind()) {
                        (0..=3, _) => 0x20_ff_ff,              // the player's team
                        _ if kind & 0x1000 != 0 => 0xff_30_30, // computer players' agents
                        (4..=7, _) | (_, Some(PedKind::Agent)) => 0xff_30_30,
                        (_, Some(PedKind::Police)) => 0x40_60_ff,
                        (_, Some(PedKind::Guard)) => 0xff_a0_20,
                        (_, Some(PedKind::Criminal)) => 0xc0_40_ff,
                        _ => 0xe0_e0_e0,
                    };
                    let big = r.index < 8 || kind & 0x1000 != 0;
                    draw(buf, col, if big { 4 } else { 2 });
                }
                Table::Cars => draw(buf, 0xff_ff_30, 5),
                Table::Weapons => draw(buf, 0x30_ff_60, 2),
                Table::Statics | Table::Effects => {}
            }
        }
        // The selected agent — or in group mode all of the team that is up.
        if let Some(play) = &self.play {
            let ui = &play.ui;
            let p = w.players[w.ending.local];
            for k in 0..4 {
                let chosen = match ui.mode {
                    command::Mode::One => k == p.selected as i32,
                    command::Mode::Group => true,
                };
                let ptr = (2 + 92 * (p.first as i32 + k)) as u16;
                if let Some(t) = w.thing_at(ptr).filter(|t| chosen && t.visible()) {
                    let at = to_view(self.world_px_u(t.x as i32, t.y as i32, t.z as i32));
                    ring(buf, vw, vh, at, 7, 0xff_ff_ff);
                }
            }
        }
        // The objectives as the game holds them now: a ring where the thing
        // to deal with is at this moment (or at the place to reach), magenta
        // while open, green once met.
        for a in w.objectives() {
            let word = |o: usize| u16::from_le_bytes([a[o], a[o + 1]]);
            let (met, kind, ptr) = (a[0] == 1, word(4), word(6));
            let p = match kind {
                0 => None,
                0x10 => Some(self.world_px_u(
                    word(8) as i16 as i32,
                    word(10) as i16 as i32,
                    word(12) as i16 as i32,
                )),
                _ => w
                    .thing_at(ptr)
                    .filter(|_| ptr != 0)
                    .map(|t| self.world_px_u(t.x as i32, t.y as i32, t.z as i32)),
            };
            if let Some(p) = p {
                let col = if met { 0x30_ff_60 } else { 0xff_30_ff };
                ring(buf, vw, vh, to_view(p), 9, col);
            }
        }
    }

    pub(super) fn draw_tiles(&self, buf: &mut [u32], vw: usize, vh: usize) {
        buf.fill(BG);
        let (cw, ch) = (TILE_W + 4, TILE_H + 4);
        for t in 0..self.files.tiles.tiles.len() {
            let sx = (t % 16 * cw) as isize - self.tcam.0 as isize + 2;
            let sy = (t / 16 * ch) as isize - self.tcam.1 as isize + 2;
            // checkerboard behind each tile so transparency is visible
            for y in 0..TILE_H as isize {
                for x in 0..TILE_W as isize {
                    let (px, py) = (sx + x, sy + y);
                    if px >= 0 && py >= 0 && (px as usize) < vw && (py as usize) < vh {
                        buf[py as usize * vw + px as usize] = if (x / 8 + y / 8) % 2 == 0 {
                            0x30_30_38
                        } else {
                            0x24_24_2c
                        };
                    }
                }
            }
            blit_rgb(
                buf,
                vw,
                vh,
                &self.rgb_tiles.px[t],
                &self.rgb_tiles.op[t],
                TILE_W,
                TILE_H,
                sx,
                sy,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_rgb(
    dst: &mut [u32],
    dw: usize,
    dh: usize,
    px: &[u32],
    op: &[bool],
    w: usize,
    h: usize,
    x: isize,
    y: isize,
) {
    if x >= dw as isize || y >= dh as isize || x + w as isize <= 0 || y + h as isize <= 0 {
        return;
    }
    let x0 = (-x).max(0) as usize;
    let y0 = (-y).max(0) as usize;
    let x1 = w.min((dw as isize - x) as usize);
    let y1 = h.min((dh as isize - y) as usize);
    for sy in y0..y1 {
        let drow = (y + sy as isize) as usize * dw;
        let srow = sy * w;
        for sx in x0..x1 {
            if op[srow + sx] {
                dst[drow + (x + sx as isize) as usize] = px[srow + sx];
            }
        }
    }
}

fn put(buf: &mut [u32], w: usize, h: usize, x: isize, y: isize, c: u32) {
    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
        buf[y as usize * w + x as usize] = c;
    }
}

/// Filled diamond with a black outline.
fn marker(buf: &mut [u32], w: usize, h: usize, (cx, cy): (isize, isize), r: isize, c: u32) {
    for dy in -(r + 1)..=(r + 1) {
        for dx in -(r + 1)..=(r + 1) {
            let d = dx.abs() + dy.abs();
            if d <= r {
                put(buf, w, h, cx + dx, cy + dy, c)
            } else if d == r + 1 {
                put(buf, w, h, cx + dx, cy + dy, 0)
            }
        }
    }
}

fn ring(buf: &mut [u32], w: usize, h: usize, (cx, cy): (isize, isize), r: isize, c: u32) {
    for a in 0..64 {
        let t = a as f64 / 64.0 * std::f64::consts::TAU;
        let (x, y) = (
            cx + (t.cos() * r as f64) as isize,
            cy + (t.sin() * r as f64 * 0.5) as isize,
        );
        put(buf, w, h, x, y, c);
        put(buf, w, h, x, y + 1, c);
    }
}

fn line(
    buf: &mut [u32],
    w: usize,
    h: usize,
    (x0, y0): (isize, isize),
    (x1, y1): (isize, isize),
    c: u32,
) {
    let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    if n > 4000 {
        return;
    }
    for i in 0..=n {
        put(buf, w, h, x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, c);
    }
}
