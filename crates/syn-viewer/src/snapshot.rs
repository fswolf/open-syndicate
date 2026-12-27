//! The same pictures without a window, into a file.

use crate::{draw::lut, Viewer, BG, GAME};
use anyhow::{Context, Result};
use std::path::PathBuf;
use syn_engine::{command::Button, screen};
use syn_formats::game::Table;
use syn_mission::Mission as Play;
use syn_shell::{options, options::Options, scale, scale::present_scaled, text};

/// Headless render through the same draw paths: `--snapshot <map|tiles|anim> <out.ppm> [DATA]`.
pub(super) fn snapshot(args: &[String]) -> Result<()> {
    let dir = args
        .get(4)
        .map(PathBuf::from)
        .or_else(syn_formats::data_dir)
        .context("no data dir")?;
    let mut v = Viewer::new(dir)?;
    let w: usize = std::env::var("SNAP_W")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(640);
    let h: usize = std::env::var("SNAP_H")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let mut buf = vec![0u32; w * h];
    match args[2].as_str() {
        "map" => {
            v.recentre(w, h);
            v.draw_map(&mut buf, w, h)
        }
        m if m.starts_with("mission") => {
            let i: usize = m.trim_start_matches("mission").parse().unwrap_or(0);
            let mut c = v.set_mission(i)?.unwrap_or((0.0, 0.0));
            if std::env::var_os("SNAP_CAR").is_some() {
                let car = v.mission.as_ref().and_then(|m| {
                    let car = m.on_map().into_iter().find(|r| r.table == Table::Cars)?;
                    Some(m.get(car).pos)
                });
                if let Some(pos) = car {
                    c = v.world_px(pos);
                }
            }
            v.cam = (c.0 - w as f64 / 2.0, c.1 - h as f64 / 2.0);
            let ticks: u32 = std::env::var("SNAP_TICKS")
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or(0);
            // The window is the picture; SNAP_MOUSE="x:y" leaves the mouse
            // at that place of it (at an edge the view moves).
            v.win = (w, h);
            v.mouse = (w as f64 / 2.0, h as f64 / 2.0);
            if let Ok(m) = std::env::var("SNAP_MOUSE") {
                let f: Vec<f64> = m.split(':').filter_map(|n| n.parse().ok()).collect();
                if let [x, y] = f[..] {
                    v.mouse = (x, y);
                }
            }
            v.free = std::env::var_os("SNAP_FREE").is_some();
            // SNAP_CLICK="pass:x:y:L,..." (or R): mouse clicks at places of
            // the picture, made before that pass — the window's mouse
            // handling without a window. A fifth number is for how many
            // passes the button stays down (a shot wants it down when the
            // pass looks: 1); without one it is let go at once.
            let clicks: Vec<(u32, f64, f64, Button, u32)> = std::env::var("SNAP_CLICK")
                .unwrap_or_default()
                .split(',')
                .filter_map(|c| {
                    let f: Vec<&str> = c.split(':').collect();
                    let b = if *f.get(3)? == "R" {
                        Button::Right
                    } else {
                        Button::Left
                    };
                    Some((
                        f[0].parse().ok()?,
                        f[1].parse().ok()?,
                        f[2].parse().ok()?,
                        b,
                        f.get(4).and_then(|h| h.parse().ok()).unwrap_or(0),
                    ))
                })
                .collect();
            for t in 0..ticks {
                for &(at_pass, x, y, b, held) in &clicks {
                    if at_pass == t {
                        v.mouse = (x, y);
                        let at = v.game_mouse();
                        if let Some(play) = v.play.as_mut() {
                            play.press(b, at);
                        }
                    }
                    if at_pass + held == t {
                        if let Some(play) = v.play.as_mut() {
                            play.release(b);
                        }
                    }
                }
                v.pass();
            }
            if let (Some(wd), true) = (v.world(), v.talk) {
                println!("view {:?}, pass {}", wd.view, wd.tick);
            }
            if let (Some(wd), false) = (v.world(), clicks.is_empty()) {
                let p = wd.players[wd.ending.local];
                let ptr = (2 + 92 * (p.first as i32 + p.selected as i32)) as u16;
                if let Some(t) = wd.thing_at(ptr) {
                    println!(
                        "selected agent {}: state {:#x} facing {} frame {} at ({}, {}, {}), view {:?}, pointing at {:?}",
                        p.selected + 1,
                        t.state,
                        t.facing,
                        t.frame,
                        t.x,
                        t.y,
                        t.z,
                        wd.view,
                        v.play.as_ref().map_or((0, 0, 0), Play::point)
                    );
                }
            }
            v.rebuild_buckets();
            if v.in_game() {
                let mut picture = vec![0u32; screen::WIDTH * screen::HEIGHT];
                v.draw_screen(&mut picture);
                let (rect, filter) = (v.place(), v.settings.filter);
                scale::Scaler::default().show(&mut buf, (w, h), &picture, GAME, rect, filter, BG);
            } else {
                v.overlay = std::env::var_os("SNAP_MARKERS").is_some();
                v.draw_map(&mut buf, w, h);
                v.draw_overlay(&mut buf, w, h);
            }
        }
        "tiles" => v.draw_tiles(&mut buf, w, h),
        _ => {
            for _ in 0..14 {
                v.step_anim()?;
            }
            let p = &v.anim.player;
            let l = lut(&p.palette);
            let src: Vec<u32> = p.screen.iter().map(|&c| l[c as usize]).collect();
            present_scaled(&mut buf, w, h, &src, p.width, p.height, 2);
        }
    }
    // SNAP_OPTIONS="audio" or "video", with ":n" for the line chosen: the
    // options overlay over the picture.
    if let Ok(which) = std::env::var("SNAP_OPTIONS") {
        let mut o = Options::default();
        o.toggle();
        let (page, row) = which.split_once(':').unwrap_or((&which, "0"));
        if page == "video" {
            o.page = options::Page::Video;
        }
        o.row = row.parse().unwrap_or(0).min(3);
        o.draw(&mut buf, (w, h), &v.settings, &text::Font::new(), false);
    }
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    for px in buf {
        out.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8]);
    }
    std::fs::write(&args[3], out)?;
    Ok(())
}
