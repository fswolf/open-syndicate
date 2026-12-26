//! The light of fires, blasts and shots on what is round them. **Not the original's**, whose
//! streets are as dark beside a burning car as anywhere. The mission knows nothing of it.
//!
//! * *What gives light* (`World::lamps`): the effects, by how much of the frame shown is glowing
//!   colours — so it flickers as the flames are drawn to, and smoke gives none —, whoever or
//!   whatever is alight, and whoever has just fired.
//! * *What it falls on:* every pixel of the map is some place of it. The tile drawn there is
//!   known (`blocks`), and taking tiles for the boxes they are drawn as, so are the point and
//!   which way it faces. The light there goes by how far off the lamp is, by the side it comes
//!   from, and by whether something solid is between them: a fire in a street does not light
//!   the next one. That is worked out once for a lamp's place (`Pool`) and kept, for the map
//!   does not change.
//! * *Things* — people, cars, trees — have the light of where they stand, all over. What is
//!   itself glowing has none, and nor have the numbers over the team's heads.
//!
//! Between two passes (`between`) the light goes over from what it was to what it is.

use crate::{
    between::{Places, Shot, WHOLE},
    blocks::{Blocks, ACROSS, DOWN, NOTHING},
    cutaway::Cutaway,
    pick::block,
    screen::{self, Art, Mark, Tiles, HEIGHT, PANEL, WIDTH},
    surface::Surface,
    thing::{flag, Body},
    World,
};
use std::collections::HashMap;
use syn_formats::{anim::AnimSet, image::Indexed, sprite::SpriteBank, tiles::TileSet};

type Point = (i32, i32, i32);

/// The highest layer of a map.
const TOP: u8 = 11;

/// Something that gives light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    at: Point,
    /// How far its light goes.
    reach: i32,
    /// 1 is a fire's.
    strength: f32,
    /// The thing it is, which it does not light.
    thing: usize,
}

/// How much of a frame glows, 1 for a fire's, and how high over the thing's place the middle
/// of that is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ember {
    strength: f32,
    height: i32,
}

/// The colours of the mission screen that flames are drawn in and how bright they are; white is
/// one of them only beside those (smoke has it too).
const GLOWING: [(u8, f32); 3] = [(0xB, 1.0), (0xE, 0.6), (0x6, 0.25)];
const WHITE: (u8, f32) = (0xC, 1.0);
/// What they come to in the first frame of a fire (animation 0xF3), about.
const FIRE: f32 = 640.0;

/// The animations of people alight, and what is left of them (`people::anim`).
const ALIGHT: std::ops::RangeInclusive<u16> = 0xD0..=0xD3;

/// Reaches, in the map's units (256 a tile): no light of a kind goes further.
mod reach {
    pub const SPARK: i32 = 288;
    pub const TONGUE: i32 = 512;
    pub const SHOT: i32 = 448;
    pub const FIRE: i32 = 832;
    pub const CAR: i32 = 960;
    pub const BLASTS: [i32; 3] = [896, 1152, 1408];
}

/// Lamps of a kind nearer to each other than this are one.
const NEAR: i32 = 64;
/// No more of them than so many, the strongest.
const MOST: usize = 48;

impl Ember {
    fn of(anims: &AnimSet, sprites: &SpriteBank, frame: u16) -> Ember {
        let none = Ember {
            strength: 0.0,
            height: 0,
        };
        let Ok(picture) = anims.compose(frame, sprites) else {
            return none;
        };
        let (image, foot) = (&picture.image, picture.anchor.1);
        let (mut sum, mut high) = (0.0, 0.0);
        let mut add = |(colour, bright): (u8, f32)| {
            let dots = image.pixels.iter().zip(&image.opaque).enumerate();
            for (at, _) in dots.filter(|(_, (&c, &there))| there && c == colour) {
                sum += bright;
                high += bright * (foot - (at / image.width) as i32) as f32;
            }
            sum
        };
        let mut all = 0.0;
        for colour in GLOWING {
            all = add(colour);
        }
        if all > 0.0 {
            all = add(WHITE);
        }
        match all > 0.0 {
            // (Eight of the map's units are a pixel. What gives light is a surface: twice as
            // wide and high is four times the dots.)
            true => Ember {
                strength: (all / FIRE).sqrt(),
                height: (high / all) as i32 * 8,
            },
            false => none,
        }
    }
}

impl World {
    /// What gives light now.
    pub fn lamps(&self, glow: &mut Glow, art: Art) -> Vec<Lamp> {
        let mut out = Vec::new();
        let place = |i: usize| {
            let t = &self.things[i];
            (t.x as i32, t.y as i32, t.z as i32)
        };
        for (i, t) in self.things.iter().enumerate() {
            if t.freed || t.flags & flag::LINKED == 0 {
                continue;
            }
            let (x, y, z) = place(i);
            let mut lamp = |up: i32, reach: i32, strength: f32| {
                out.push(Lamp {
                    at: (x, y, z + up),
                    reach,
                    strength,
                    thing: i,
                });
            };
            let mut ember = || glow.ember(t.frame, art);
            match t.body {
                Body::Effect(shot) => {
                    // A rocket under way is not drawn; it burns all the same.
                    if t.state == 0x2D || t.state == 0x3A && self.edition.revolt() {
                        lamp(0, reach::TONGUE, 0.6);
                    }
                    if t.flags & flag::OUT != 0 {
                        continue;
                    }
                    let e = ember();
                    match t.state {
                        // Over: its frame is the first again, but it is freed next.
                        0x09 | 0x0C | 0x0F | 0x12 => {}
                        0x0A..=0x12 => {
                            // The flash is over long before the smoke of it is gone.
                            let kind = 2 - (t.state - 0x0A) as usize / 3;
                            let left = 1.0 - self.played(i, art.anims);
                            let flash = left * left * (1.2 + 0.7 * kind as f32);
                            lamp(e.height, reach::BLASTS[kind], flash + 0.5 * e.strength);
                        }
                        0x07 | 0x08 => lamp(e.height, reach::FIRE, e.strength),
                        0x1D..=0x1F | 0x26..=0x28 => {
                            lamp(e.height, reach::SPARK, 1.5 * e.strength);
                            // Its whole flight is one tick's: whoever fired it did so just now.
                            let first = art.anims.anims.get(t.anim as usize) == Some(&t.frame);
                            let by = self.index_of(shot.owner).filter(|_| first);
                            out.extend(by.map(|by| self.muzzle(by)));
                        }
                        _ => lamp(e.height, reach::TONGUE, e.strength),
                    }
                }
                Body::Ped(_) if t.flags & flag::OUT == 0 && ALIGHT.contains(&t.anim) => {
                    let e = ember();
                    lamp(e.height, reach::FIRE, e.strength);
                }
                Body::Car(_) if self.burns(i) => {
                    let e = ember();
                    lamp(e.height, reach::CAR, 1.3 * e.strength);
                }
                _ => {}
            }
        }
        together(out)
    }

    /// How much of its animation a thing has gone through, 0 at the first frame.
    fn played(&self, i: usize, anims: &AnimSet) -> f32 {
        let t = &self.things[i];
        let Some(&first) = anims.anims.get(t.anim as usize) else {
            // (It has not begun.)
            return 0.0;
        };
        let (mut frame, mut n, mut at) = (first, 0, None);
        while let Some(f) = anims.frames.get(frame as usize).filter(|_| n < 64) {
            at = at.or((frame == t.frame).then_some(n));
            (frame, n) = (f.next, n + 1);
            if frame == first {
                break;
            }
        }
        at.map_or(0.0, |at| at as f32 / n.max(1) as f32)
    }

    /// The flash of a weapon in someone's hands: half a tile before them.
    fn muzzle(&self, i: usize) -> Lamp {
        let t = &self.things[i];
        let (x, y) = crate::math::step_along(t.x, t.y, t.facing, 0x60);
        Lamp {
            at: (x as i32, y as i32, t.z as i32 + 0x90),
            reach: reach::SHOT,
            // (Not much: some weapons do it many times a second.)
            strength: 0.55,
            thing: usize::MAX,
        }
    }
}

/// Lamps of a kind that are all but in one place made one, and the weakest left out if there are
/// too many. (A blast's smoke is a hundred records at a point.)
fn together(lamps: Vec<Lamp>) -> Vec<Lamp> {
    let mut out: Vec<Lamp> = Vec::new();
    for l in lamps.into_iter().filter(|l| l.strength > 0.02) {
        let near = |a: Point, b: Point| {
            (a.0 - b.0).abs() < NEAR && (a.1 - b.1).abs() < NEAR && (a.2 - b.2).abs() < 2 * NEAR
        };
        let same = |o: &&mut Lamp| o.reach == l.reach && near(o.at, l.at);
        match out.iter_mut().find(same) {
            Some(o) => {
                // (Two flames are half as bright again as one, not twice.)
                let sum = (o.strength * o.strength + l.strength * l.strength).sqrt();
                if l.strength > o.strength {
                    *o = l;
                }
                o.strength = sum;
            }
            None => out.push(l),
        }
    }
    out.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    out.truncate(MOST);
    out
}

/// So many pixels of the map have the same light, across and down.
const DOT: i32 = 2;

/// The light of a lamp of strength 1 where it falls: for each dot of a box of the map's picture
/// (whose pixels are counted as `between::pixel_of` does), of 255.
struct Pool {
    from: (i32, i32),
    wide: usize,
    dots: Vec<u8>,
}

/// A lamp's place and reach, and the highest layer drawn. Places as fine as a pixel or two.
type Which = (Point, i32, u8);
const FINE: i32 = 16;

/// A place of the map and which way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    at: Point,
    faces: Faces,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Faces {
    Up,
    /// Along x or along y, to where one looks from.
    X,
    Y,
}

/// What of the map is seen at a pixel of its picture where a tile is drawn: the tile's box, which
/// the pixel is on the top of or on one of the two sides one sees.
fn spot((u, v): (i32, i32), (col, row, layer): Point) -> Spot {
    let (x0, y0, z) = (col * 256, row * 256, (layer + 1) * 128);
    // On the plane of the top: x + y and x - y (`screen::across_down`).
    let (sum, apart) = (16 * (v - 16) + 2 * z, 8 * u);
    let (x, y) = ((sum + apart) / 2, (sum - apart) / 2);
    let (over_x, over_y) = (x - (x0 + 256), y - (y0 + 256));
    let down = |z: i32| z.clamp(layer * 128, (layer + 1) * 128);
    // (A pixel or two over the edge is the seam to the next tile, not a side.)
    const SEAM: i32 = 20;
    if over_x <= SEAM && over_y <= SEAM {
        Spot {
            at: (x.clamp(x0, x0 + 255), y.clamp(y0, y0 + 255), z),
            faces: Faces::Up,
        }
    } else if over_x >= over_y {
        let (x, y) = (x0 + 256, (x0 + 256 - apart).clamp(y0, y0 + 256));
        Spot {
            at: (x, y, down((x + y) / 2 - 8 * (v - 16))),
            faces: Faces::X,
        }
    } else {
        let (x, y) = ((y0 + 256 + apart).clamp(x0, x0 + 256), y0 + 256);
        Spot {
            at: (x, y, down((x + y) / 2 - 8 * (v - 16))),
            faces: Faces::Y,
        }
    }
}

fn cell((x, y, z): Point) -> Point {
    (x >> 8, y >> 8, z >> 7)
}

/// Is there nothing solid between two points? The boxes they are in themselves do not count.
fn clear(s: &Surface, from: Point, to: Point) -> bool {
    let (mut at, end) = (cell(from), cell(to));
    let way = [to.0 - from.0, to.1 - from.1, to.2 - from.2].map(|d| d as f32);
    let size = [256.0, 256.0, 128.0];
    let start = [from.0, from.1, from.2].map(|d| d as f32);
    let mut now = [at.0, at.1, at.2];
    // How much of the way it is to the next box along each axis, and from one to another.
    let mut next = [f32::INFINITY; 3];
    let mut step = [f32::INFINITY; 3];
    for n in 0..3 {
        if way[n] != 0.0 {
            let edge = (now[n] + (way[n] > 0.0) as i32) as f32 * size[n];
            next[n] = (edge - start[n]) / way[n];
            step[n] = size[n] / way[n].abs();
        }
    }
    // (No way that light goes is longer than this.)
    for _ in 0..40 {
        if at == end {
            break;
        }
        let n = (0..3)
            .min_by(|&a, &b| next[a].total_cmp(&next[b]))
            .unwrap_or(0);
        if next[n] > 1.0 {
            break;
        }
        now[n] += if way[n] > 0.0 { 1 } else { -1 };
        next[n] += step[n];
        at = (now[0], now[1], now[2]);
        if at != end && s.dark(at) {
            return false;
        }
    }
    true
}

/// How much of a lamp's light there is so far off: none at its reach.
fn falls(from: Point, to: Point, reach: i32) -> f32 {
    let square = |v: i32| v as i64 * v as i64;
    let far = square(from.0 - to.0) + square(from.1 - to.1) + square(from.2 - to.2);
    let part = 1.0 - far as f32 / square(reach) as f32;
    part.max(0.0).powi(2)
}

/// The light of a lamp of strength 1 on a spot.
fn on_spot(s: &Surface, spot: Spot, lamp: Point, reach: i32) -> f32 {
    let falls = falls(spot.at, lamp, reach);
    if falls == 0.0 {
        return 0.0;
    }
    let (x, y, z) = spot.at;
    let way = (lamp.0 - x, lamp.1 - y, lamp.2 - z);
    let far = ((way.0 * way.0 + way.1 * way.1 + way.2 * way.2) as f32)
        .sqrt()
        .max(1.0);
    // Flames are wide, and the ground is not smooth: some of it is lit however low they are.
    let (faced, just_off) = match spot.faces {
        Faces::Up => (0.45 + 0.55 * (way.2 as f32 / far).max(0.0), (x, y, z + 4)),
        Faces::X => ((way.0 as f32 / far) * 0.9 + 0.1, (x + 4, y, z)),
        Faces::Y => ((way.1 as f32 / far) * 0.9 + 0.1, (x, y + 4, z)),
    };
    if faced <= 0.0 {
        return 0.0;
    }
    // Wide, so that what is behind something solid gets dark by and by.
    const WIDE: i32 = 56;
    let points = [(0, 0), (WIDE, -WIDE), (-WIDE, WIDE)];
    let seen = points
        .iter()
        .filter(|p| clear(s, just_off, (lamp.0 + p.0, lamp.1 + p.1, lamp.2)))
        .count();
    falls * faced * seen as f32 / 3.0
}

impl Pool {
    fn new((lamp, reach, top): Which, s: &Surface, tiles: &TileSet, blocks: &mut Blocks) -> Pool {
        let (u, v) = (
            (lamp.0 - lamp.1) / 8,
            (lamp.0 + lamp.1) / 16 - lamp.2 / 8 + 16,
        );
        // As far as a ball of that size is wide and high in the picture.
        let (across, down) = (reach * 181 / 1024, reach * 157 / 1024);
        let from = |at: i32, size: i32| at.div_euclid(size) * size;
        let (u0, v0) = (from(u - across, ACROSS as i32), from(v - down, DOWN as i32));
        let (u1, v1) = (u + across, v + down);
        let wide = ((u1 - u0) / ACROSS as i32 + 1) as usize * ACROSS / DOT as usize;
        let high = ((v1 - v0) / DOWN as i32 + 1) as usize * DOWN / DOT as usize;
        let mut dots = vec![0; wide * high];
        for (by, y) in (v0..=v1).step_by(DOWN).enumerate() {
            for (bx, x) in (u0..=u1).step_by(ACROSS).enumerate() {
                let (mx, my) = ((y + x / 2) * 8, (y - x / 2) * 8);
                let on_map = |n: i32| (-0x800..0x7F00).contains(&n);
                if !on_map(mx) || !on_map(my) {
                    continue;
                }
                let (base, list) = block((mx as i16, my as i16));
                let cases = list.cases();
                let b = blocks.at((base, list, top), s, tiles);
                for n in 0..ACROSS * DOWN / (DOT * DOT) as usize {
                    let dot = DOT as usize;
                    let (px, py) = (n % (ACROSS / dot), n / (ACROSS / dot));
                    let case = b.case[(py * ACROSS + px) * dot];
                    if case == NOTHING {
                        continue;
                    }
                    let (layer, column, _) = cases[case as usize];
                    let column = base + column as i32;
                    let tile = (column & 0x7F, column >> 7, layer as i32);
                    let at = (x + (px * dot) as i32 + 1, y + (py * dot) as i32 + 1);
                    let light = on_spot(s, spot(at, tile), lamp, reach);
                    let row = by * DOWN / dot + py;
                    dots[row * wide + bx * ACROSS / dot + px] = (light * 255.0) as u8;
                }
            }
        }
        Pool {
            from: (u0 / DOT, v0 / DOT),
            wide,
            dots,
        }
    }
}

/// More than so many pools are not kept (some ten to sixty kilobytes each).
const POOLS: usize = 400;

/// What is kept from picture to picture of a mission.
#[derive(Default)]
pub struct Glow {
    embers: HashMap<u16, Ember>,
    pools: HashMap<Which, Pool>,
}

/// How bright each pixel of the screen is lit, of 255.
#[derive(Clone, PartialEq, Eq)]
pub struct Light {
    pub dots: Vec<u8>,
}

/// Whose a pixel is: the map's; from 1 on a thing's, by its place among those drawn; nobody's
/// that would be lit.
const MAP: u8 = 0;
const UNLIT: u8 = 0xFF;

impl Glow {
    fn ember(&mut self, frame: u16, art: Art) -> Ember {
        let made = self.embers.entry(frame);
        *made.or_insert_with(|| Ember::of(art.anims, art.sprites, frame))
    }

    fn pool(&mut self, l: &Lamp, top: u8, s: &Surface, tiles: &TileSet, b: &mut Blocks) -> &Pool {
        let fine = |n: i32| n.div_euclid(FINE) * FINE + FINE / 2;
        let which = ((fine(l.at.0), fine(l.at.1), fine(l.at.2)), l.reach, top);
        let made = self.pools.entry(which);
        made.or_insert_with(|| Pool::new(which, s, tiles, b))
    }

    /// The light on the picture `World::between` makes of the same: `before` and `now` are
    /// the lamps as it was drawn last and as it is. `None` if there is none.
    #[allow(clippy::too_many_arguments)]
    pub fn light(
        &mut self,
        w: &World,
        was: &Places,
        part: i32,
        (before, now): (&[Lamp], &[Lamp]),
        cutaway: &Cutaway,
        marks: &[Mark],
        art: Art,
        blocks: &mut Blocks,
    ) -> Option<Light> {
        // A flash is there at once, near enough, and goes slower.
        let new = (part.clamp(0, WHOLE) as f32 / WHOLE as f32 * 2.0).min(1.0);
        let all = before.iter().map(|&l| (l, 1.0 - new));
        let all = all.chain(now.iter().map(|&l| (l, new)));
        let lamps: Vec<Lamp> = all
            .map(|(l, much)| Lamp {
                strength: l.strength * much,
                ..l
            })
            .filter(|l| l.strength > 0.0)
            .collect();
        let shot = w.shot(was, part);
        let lamps = in_sight(lamps, &shot);
        if lamps.is_empty() {
            return None;
        }
        if self.pools.len() >= POOLS {
            self.pools.clear();
        }
        let mut sum = self.layer(w, &shot, &lamps, None, art, blocks);
        for (top, here) in cutaway.placed(&shot.scene, shot.view) {
            let under = self.layer(w, &shot, &lamps, Some(top), art, blocks);
            for o in here {
                o.each((PAGE.0 as i32, PAGE.1 as i32), |at| sum[at] = under[at]);
            }
        }
        // The numbers over the team's heads.
        let mut own = Indexed::new(PAGE.0, PAGE.1);
        let back = own.clone();
        let marks = shot.scene.marks(marks, shot.view, art.anims);
        let tiles = &mut Tiles::new(&w.surface, art.tiles, blocks);
        screen::paint_in(&mut own, &back, &marks, art.sprites, tiles, Some(UNLIT));
        let mut dots = vec![0; WIDTH * HEIGHT];
        for y in 0..HEIGHT {
            for x in PANEL as usize + 1..WIDTH {
                let at = (y + shot.cut.1) * PAGE.0 + x + shot.cut.0;
                if own.pixels[at] != UNLIT {
                    // More and more light comes to no more than all of it.
                    dots[y * WIDTH + x] = (255.0 * (1.0 - (-0.9 * sum[at]).exp())) as u8;
                }
            }
        }
        Some(Light { dots })
    }

    /// The light on the page of a picture, drawn up to a layer.
    fn layer(
        &mut self,
        w: &World,
        shot: &Shot,
        lamps: &[Lamp],
        top: Option<u8>,
        art: Art,
        blocks: &mut Blocks,
    ) -> Vec<f32> {
        // On the map.
        let (u0, v0) = crate::between::pixel_of(shot.view);
        let (wide, high) = (PAGE.0 / DOT as usize, PAGE.1 / DOT as usize);
        let mut ground = vec![0.0; wide * high];
        for l in lamps {
            let pool = self.pool(l, top.unwrap_or(TOP), &w.surface, art.tiles, blocks);
            // Where the pool's box is on the page, in dots of both.
            let (x0, y0) = (pool.from.0 - u0 / DOT + PANEL / DOT, pool.from.1 - v0 / DOT);
            for (n, row) in pool.dots.chunks_exact(pool.wide).enumerate() {
                let y = y0 + n as i32;
                if !(0..high as i32).contains(&y) {
                    continue;
                }
                let skip = (-x0).max(0) as usize;
                let to = &mut ground[y as usize * wide..][..wide];
                let to = to.iter_mut().skip(x0.max(0) as usize);
                for (g, &d) in to.zip(row.iter().skip(skip)) {
                    *g += l.strength / 255.0 * d as f32;
                }
            }
        }
        // On the things.
        let mut whose = Indexed::new(PAGE.0, PAGE.1);
        let back = whose.clone();
        let mut on = vec![0.0; 0x100];
        let mut tiles = Tiles::new(&w.surface, art.tiles, blocks);
        if let Some(top) = top {
            tiles = tiles.up_to(top);
        }
        let mut next = MAP + 1;
        for &listed in &shot.listed {
            let t = &shot.scene.things[listed.0];
            let light = match t.body {
                Body::Effect(_) => None,
                _ => Some(on_thing(&w.surface, listed.0, (t.x, t.y, t.z), lamps)),
            };
            // (There are not so many on a screen; the last would have the light of the map.)
            let ink = match light {
                Some(_) if next == UNLIT => MAP,
                Some(light) => {
                    on[next as usize] = light;
                    next += 1;
                    next - 1
                }
                None => UNLIT,
            };
            let pieces = shot.scene.drawn(&[listed], art.looks(), top);
            screen::paint_in(
                &mut whose,
                &back,
                &pieces,
                art.sprites,
                &mut tiles,
                Some(ink),
            );
        }
        let mut out = vec![0.0; PAGE.0 * PAGE.1];
        for (at, (o, &whose)) in out.iter_mut().zip(&whose.pixels).enumerate() {
            *o = match whose {
                MAP => ground[at / PAGE.0 / DOT as usize * wide + at % PAGE.0 / DOT as usize],
                whose => on[whose as usize],
            };
        }
        out
    }
}

/// The page a picture is cut from.
const PAGE: (usize, usize) = (WIDTH + ACROSS, HEIGHT + DOWN);

/// The lamps whose light can be on a picture.
fn in_sight(lamps: Vec<Lamp>, shot: &Shot) -> Vec<Lamp> {
    let (u0, v0) = crate::between::pixel_of(shot.view);
    let near = |l: &Lamp| {
        let (x, y, z) = l.at;
        let (u, v) = ((x - y) / 8 - u0 + PANEL, (x + y) / 16 - z / 8 + 16 - v0);
        let (across, down) = (l.reach * 181 / 1024, l.reach * 157 / 1024);
        (PANEL - across..PAGE.0 as i32 + across).contains(&u)
            && (-down..PAGE.1 as i32 + down).contains(&v)
    };
    lamps.into_iter().filter(near).collect()
}

/// The light on a thing that stands there: at half a person's height, from all sides.
fn on_thing(s: &Surface, i: usize, at: (i16, i16, i16), lamps: &[Lamp]) -> f32 {
    let at = (at.0 as i32, at.1 as i32, at.2 as i32 + 0x60);
    let from = |l: &Lamp| {
        let falls = falls(at, l.at, l.reach);
        match l.thing != i && falls > 0.0 && clear(s, at, l.at) {
            true => 0.8 * falls * l.strength,
            false => 0.0,
        }
    };
    lamps.iter().map(from).sum()
}

/// A colour (red, green, blue, a byte each) so lit: more of what it is, in the light of a fire —
/// red first, then green, hardly blue. Not so much that the ground's own picture is lost in it.
pub fn lit(colour: u32, light: u8) -> u32 {
    let l = light as f32 / 255.0;
    // How many times brighter, and what even black gets.
    let more = [1.0 + 1.7 * l, 1.0 + 0.95 * l, 1.0 + 0.2 * l];
    let least = [46.0 * l, 20.0 * l, 3.0 * l];
    (0..3).fold(0, |out, n| {
        let c = (colour >> (16 - 8 * n) & 0xFF) as f32;
        out << 8 | (c * more[n] + least[n]).min(255.0) as u32
    })
}

#[cfg(test)]
#[path = "glow_tests.rs"]
mod tests;
