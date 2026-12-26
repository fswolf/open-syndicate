//! The films (MTITLE.DAT and the like), a picture at a time.

use crate::Viewer;
use anyhow::Result;
use std::time::{Duration, Instant};
use syn_formats::{fli, load};

pub(super) struct AnimState {
    pub(super) files: Vec<String>,
    pub(super) idx: usize,
    pub(super) data: Vec<u8>,
    pub(super) frame: usize,
    pub(super) player: fli::Player,
    pub(super) frames_total: usize,
    pub(super) paused: bool,
    pub(super) fps: f64,
    pub(super) next: Instant,
}

impl Viewer {
    pub(super) fn load_anim(&mut self, i: usize) -> Result<()> {
        let a = &mut self.anim;
        if a.files.is_empty() {
            return Ok(());
        }
        a.idx = i % a.files.len();
        a.data = load(&self.dir, &a.files[a.idx])?;
        let parsed = fli::Anim::parse(&a.data)?;
        a.player = fli::Player::new(parsed.width, parsed.height);
        a.frames_total = parsed.frames.len();
        a.frame = 0;
        a.player.apply(&parsed.frames[0])?;
        a.next = Instant::now() + Duration::from_secs_f64(1.0 / a.fps);
        Ok(())
    }

    pub(super) fn step_anim(&mut self) -> Result<()> {
        let a = &mut self.anim;
        if a.frames_total == 0 {
            return Ok(());
        }
        let parsed = fli::Anim::parse(&a.data)?;
        a.frame += 1;
        if a.frame >= parsed.frames.len() {
            // Loop frame present: it already transformed the last frame back into frame 1.
            // Otherwise restart cleanly from frame 0.
            if parsed.frames.len() > parsed.frame_count {
                a.frame = 1.min(parsed.frames.len() - 1);
                a.player.apply(&parsed.frames[a.frame])?;
            } else {
                a.player = fli::Player::new(parsed.width, parsed.height);
                a.frame = 0;
                a.player.apply(&parsed.frames[0])?;
                return Ok(());
            }
            return Ok(());
        }
        a.player.apply(&parsed.frames[a.frame])?;
        Ok(())
    }
}
