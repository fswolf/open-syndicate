//! What the player is at, in two lines, for Discord (`syn_shell::discord`). Of the others it has
//! how many there are; who they are and where stays here.

use super::*;
use syn_engine::{scanner::SIDES, together::PLAYERS};
use syn_menu::parcel;
use syn_shell::discord::{now, Activity};

/// Whether a mission was on at the last look, and since when that has been so.
pub(super) struct Doing {
    mission: bool,
    since: u64,
}

impl Default for Doing {
    fn default() -> Self {
        Doing {
            mission: false,
            since: now(),
        }
    }
}

impl Game {
    pub fn doing(&mut self) -> Activity {
        let on = self.in_mission();
        if self.doing.mission != on {
            self.doing = Doing {
                mission: on,
                since: now(),
            };
        }
        let together = self.shared().is_some();
        let party = self.network.as_ref().and_then(|n| n.party.as_ref());
        // (Before one is let in there is nobody.)
        let party = party.filter(|p| p.here() > 0).map(|p| {
            let most = if together { PLAYERS } else { SIDES.len() };
            (p.here(), most)
        });
        let game = match self.files.edition {
            Edition::Syndicate => "Syndicate",
            Edition::Revolt => "American Revolt",
        };
        let (details, state) = match (&self.mission, party) {
            // (What was on under it is of no matter to those who play with others.)
            (None, None) if self.start.is_some() => ("Choosing a game".into(), ""),
            (Some(m), _) => {
                let kind = match (party, together) {
                    (None, _) => "On a mission",
                    (_, true) => "Co-op mission",
                    (_, false) => "Versus match",
                };
                // (The maps of matches have no places.)
                let place = parcel::place(m.number);
                let details = place.map_or(game.into(), |place| format!("{game}: {place}"));
                (details, kind)
            }
            (None, Some(_)) if self.lobby().is_some() => {
                let kind = if together { "co-op" } else { "versus" };
                (format!("{game}, {kind}"), "In the lobby")
            }
            _ => (game.into(), between(self.menu.screen())),
        };
        Activity {
            details,
            state: state.into(),
            party,
            since: self.doing.since,
        }
    }
}

/// What the screens are for.
fn between(screen: Screen) -> &'static str {
    match screen {
        Screen::Map => "Choosing a mission",
        Screen::Brief => "Reading the briefing",
        Screen::Team => "Equipping the team",
        Screen::Research => "Looking after research",
        Screen::Debrief => "At the debriefing",
        Screen::Configure => "Setting up the company",
        _ => "At the main menu",
    }
}

#[cfg(test)]
#[path = "doing_tests.rs"]
mod tests;
