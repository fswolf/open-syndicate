//! The files as pictures and bare bytes: palettes, tiles, sprites, films, maps.

use anyhow::{bail, Result};
use std::path::Path;
use syn_formats::{
    fli,
    image::{Indexed, Palette},
    load,
    map::Map,
    rnc, sprite,
    tiles::{self, TileSet},
};

pub fn rnc_check(dir: &Path) -> Result<()> {
    let (mut ok, mut bad) = (0, 0);
    for e in std::fs::read_dir(dir)?.flatten() {
        let d = std::fs::read(e.path())?;
        if !rnc::is_rnc(&d) {
            continue;
        }
        match rnc::unpack(&d) {
            Ok(_) => ok += 1,
            Err(err) => {
                bad += 1;
                println!("FAIL {}: {err}", e.path().display());
            }
        }
    }
    println!("RNC: {ok} ok, {bad} failed");
    Ok(())
}

pub fn unpack_all(dir: &Path, out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        std::fs::write(
            out.join(e.file_name()),
            rnc::maybe_unpack(&std::fs::read(e.path())?)?,
        )?;
    }
    Ok(())
}

pub fn palette(dir: &Path, name: &str) -> Result<Palette> {
    Ok(Palette::from_vga6(&load(dir, name)?)?)
}

/// Write an indexed image as RGBA PNG; transparent pixels get alpha 0.
pub fn write_png(path: &Path, img: &Indexed, pal: &Palette) -> Result<()> {
    let mut rgba = Vec::with_capacity(img.pixels.len() * 4);
    for (i, &c) in img.pixels.iter().enumerate() {
        let [r, g, b] = pal.rgb8(c);
        rgba.extend_from_slice(&[r, g, b, if img.opaque[i] { 255 } else { 0 }]);
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(path)?),
        img.width as u32,
        img.height as u32,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgba)?;
    Ok(())
}

fn sheet(items: &[Indexed], cols: usize, pad: usize) -> Indexed {
    let cw = items.iter().map(|i| i.width).max().unwrap_or(1) + pad;
    let ch = items.iter().map(|i| i.height).max().unwrap_or(1) + pad;
    let rows = items.len().div_ceil(cols);
    let mut out = Indexed::new(cw * cols, ch * rows);
    for (n, it) in items.iter().enumerate() {
        out.blit(it, ((n % cols) * cw) as isize, ((n / cols) * ch) as isize);
    }
    out
}

pub fn tiles(dir: &Path, pal: &str, out: &Path) -> Result<()> {
    let ts = TileSet::parse(&load(dir, "HBLK01.DAT")?)?;
    write_png(out, &sheet(&ts.tiles, 16, 2), &palette(dir, pal)?)
}

pub fn sprites(dir: &Path, bank: &str, pal: &str, out: &Path) -> Result<()> {
    let enc = match bank.to_ascii_uppercase().as_str() {
        b if b.starts_with("HSPR") || b.starts_with("HPOINTER") => sprite::Encoding::Planar8,
        b if b.starts_with("MSPR") || b.starts_with("MFNT") => sprite::Encoding::Rle,
        b => bail!("unknown sprite bank {b}"),
    };
    let b = sprite::SpriteBank::load(dir, bank, enc)?;
    let imgs = (0..b.len())
        .map(|i| b.get(i))
        .collect::<Result<Vec<_>, _>>()?;
    write_png(out, &sheet(&imgs, 40, 2), &palette(dir, pal)?)
}

pub fn anim(dir: &Path, file: &str, outdir: &Path) -> Result<()> {
    let d = load(dir, file)?;
    let a = fli::Anim::parse(&d)?;
    let mut p = fli::Player::new(a.width, a.height);
    let stem = file.split('.').next().unwrap_or(file);
    for (i, f) in a.frames.iter().enumerate() {
        p.apply(f)?;
        let mut img = Indexed::new(a.width, a.height);
        img.pixels.copy_from_slice(&p.screen);
        img.opaque.iter_mut().for_each(|o| *o = true);
        write_png(&outdir.join(format!("{stem}_{i:04}.png")), &img, &p.palette)?;
    }
    println!(
        "{file}: {}x{} {} frames, loop frame present: {}, truncated loop frame: {:?}",
        a.width,
        a.height,
        a.frame_count,
        a.frames.len() > a.frame_count,
        a.truncated_loop_frame
    );
    Ok(())
}

/// Isometric render, back-to-front. Projection is a first-pass hypothesis to
/// be confirmed against DOS: tile (x,y,z) top-left at ((x-y)*32, (x+y)*16 - z*16).
pub fn map(dir: &Path, file: &str, pal: &str, out: &Path) -> Result<()> {
    let m = Map::parse(&load(dir, file)?)?;
    let ts = TileSet::parse(&load(dir, "HBLK01.DAT")?)?;
    let w = (m.size_x + m.size_y) * 32 + tiles::TILE_W;
    let h = (m.size_x + m.size_y) * 16 + m.size_z * 16 + tiles::TILE_H;
    let (ox, oy) = (m.size_y as isize * 32, m.size_z as isize * 16);
    let mut img = Indexed::new(w, h);
    for s in 0..(m.size_x + m.size_y) {
        for z in 0..m.size_z {
            for x in 0..m.size_x {
                let Some(y) = s.checked_sub(x) else { continue };
                if y >= m.size_y {
                    continue;
                }
                let t = m.tile(x, y, z);
                if t == 0 {
                    continue;
                }
                let sx = (x as isize - y as isize) * 32 + ox;
                let sy = (x + y) as isize * 16 - z as isize * 16 + oy;
                img.blit(&ts.tiles[t as usize], sx, sy);
            }
        }
    }
    write_png(out, &img, &palette(dir, pal)?)
}

/// The first frames of `count` animations from `first`, side by side, with
/// their sizes and anchors listed: for looking at the panel's pictures.
pub fn frames(dir: &Path, pal: &str, first: usize, count: usize, out: &Path) -> Result<()> {
    let anims = syn_engine::load_anims(dir)?;
    let bank = syn_engine::Edition::in_dir(dir).pictures();
    let bank = sprite::SpriteBank::load(dir, bank, sprite::Encoding::Planar8)?;
    let mut imgs = Vec::new();
    for a in first..first + count {
        let frame = anims.anims.get(a).copied().unwrap_or(0);
        let c = anims.compose(frame, &bank)?;
        println!(
            "anim {a:#x} frame {frame}: {} x {}, anchor {:?}",
            c.image.width, c.image.height, c.anchor
        );
        imgs.push(c.image);
    }
    write_png(out, &sheet(&imgs, 8, 2), &palette(dir, pal)?)
}
