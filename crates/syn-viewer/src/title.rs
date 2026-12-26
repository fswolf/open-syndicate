//! The window's title, where the state of what is shown is told.

use crate::{Mode, Viewer, PALETTES};
use syn_engine::{command, ending::bit};
use syn_formats::game::Table;

impl Viewer {
    pub(super) fn title(&self) -> String {
        match self.mode {
            Mode::Map => {
                let mis = match (&self.mission, self.mission_idx) {
                    (Some(m), Some(i)) => {
                        let sim = self.world().map_or(String::new(), |w| {
                            let c = w.counts();
                            let e = w.ending;
                            let outcome = match e.flags & (bit::DONE | bit::FAILED | bit::LEFT) {
                                0 => "open",
                                f if f & bit::LEFT != 0 => "LEFT",
                                f if f & bit::DONE != 0 => "WON",
                                _ => "LOST",
                            };
                            let hand = self.play.as_ref().map_or(String::new(), |play| {
                                let ui = &play.ui;
                                let who = match ui.mode {
                                    command::Mode::One => {
                                        let n = w.players[w.ending.local].selected + 1;
                                        format!("agent {n}")
                                    }
                                    command::Mode::Group => "the group".to_string(),
                                };
                                format!(" · orders to {who}")
                            });
                            format!(
                                "pass {}{}{} · speed {} · mission {outcome}{hand} · wandering {} patrolling {} driving {} stopped {}",
                                w.tick,
                                if self.animate { "" } else { " (paused)" },
                                if e.running() { "" } else { " (over)" },
                                e.pace,
                                c.wandering,
                                c.walking,
                                c.driving,
                                c.people_stopped
                            )
                        });
                        let peds = m
                            .on_map()
                            .iter()
                            .filter(|r| r.table == Table::People)
                            .count();
                        // The objectives with the game's own status: ✓ once met.
                        let met = |n: usize| {
                            self.world()
                                .is_some_and(|w| w.objectives().get(n).is_some_and(|a| a[0] == 1))
                        };
                        let obj: Vec<String> = m
                            .objectives
                            .iter()
                            .enumerate()
                            .map(|(n, o)| {
                                let what = objective_name(o.kind);
                                let tick = if met(n) { " ✓" } else { "" };
                                match o.target {
                                    Some(r) => format!("{what} {:?}{}{tick}", r.table, r.index),
                                    None => format!("{what}{tick}"),
                                }
                            })
                            .collect();
                        format!(
                            "{} ({}/{}) · {peds} peds · {sim} · objectives [{}] · ",
                            self.missions[i],
                            i + 1,
                            self.missions.len(),
                            obj.join(", ")
                        )
                    }
                    _ => String::new(),
                };
                format!(
                    "Open Syndicate — {mis}{} · {} · {}x   [N/B mission, Space run/pause, . step, R restart, [ ] speed, Enter continue, Backspace leave, G sprites, V markers, L paths, P palette]",
                    self.maps[self.map_idx], PALETTES[self.pal_idx], self.zoom
                )
            }
            Mode::Anim => {
                let a = &self.anim;
                format!(
                    "Open Syndicate viewer — ANIM {} ({}/{}) · frame {}/{} · {:.0} fps{}   [←/→ file, Space pause, [ ] speed]",
                    a.files.get(a.idx).map(String::as_str).unwrap_or("-"), a.idx + 1, a.files.len(),
                    a.frame, a.frames_total.saturating_sub(1), a.fps, if a.paused { " · PAUSED" } else { "" }
                )
            }
            Mode::Tiles => format!(
                "Open Syndicate viewer — TILES HBLK01 · palette {} · zoom {}x",
                PALETTES[self.pal_idx], self.zoom
            ),
        }
    }
}

/// What an objective of a kind asks for (0x105E0; FORMATS.md, "How a mission ends").
fn objective_name(kind: u16) -> &'static str {
    match kind {
        1 => "win over",
        2 => "kill",
        3 => "protect",
        5 => "fetch",
        0x0A => "clear the police",
        0x0B => "clear the enemy agents",
        0x0E => "destroy",
        0x0F => "take",
        0x10 => "reach the place",
        _ => "?",
    }
}
