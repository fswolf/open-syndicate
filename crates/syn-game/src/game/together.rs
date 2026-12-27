//! A campaign played with others. It is the host's own, which goes on as ever:
//! the map, the briefing, the team, with the connection kept in the background. ACCEPT
//! on the team's screen leads to the lobby, and from there all go into the
//! mission. Everybody comes out of it to the same debriefing; the host's campaign goes
//! on from there, and the others are back in the lobby.
//!
//! What a mission makes of several players is `syn_engine::together`'s.

use super::network::Way;
use super::*;
use syn_engine::together::{Together, PLAYERS};
use syn_menu::parcel;
use syn_shell::lobby::Act;

/// Of a campaign with others: what is kept beside it here.
pub struct Shared {
    /// The campaign is this machine's.
    pub(super) hosted: bool,
    /// Another's campaign is on the screens here: its mission has been played along.
    along: bool,
    /// The host has gone into the lobby by ACCEPT: the screens are left.
    pub(super) chosen: bool,
    /// How the agents were dealt out at the last look.
    dealt: Option<Together>,
}

impl Shared {
    pub(super) fn new(hosted: bool) -> Shared {
        Shared {
            hosted,
            along: false,
            chosen: false,
            dealt: None,
        }
    }
}

fn list(agents: &[usize]) -> String {
    match agents {
        [] => "nobody".to_string(),
        [one] => format!("agent {one}"),
        [most @ .., last] => {
            let most: Vec<_> = most.iter().map(usize::to_string).collect();
            format!("agents {} and {last}", most.join(", "))
        }
    }
}

/// Who has whom.
fn hands(t: &Together, names: &[String]) -> String {
    let of = |n: usize| list(&t.agents_of(n));
    let mut words = format!("You have {}.", of(t.you));
    for n in (0..t.players).filter(|&n| n != t.you && t.here[n]) {
        let name = names.get(n).map_or("", |s| s);
        words += &format!(" {name}: {}.", of(n));
    }
    words
}

impl Game {
    /// What the screens are for.
    pub(super) fn round(&self) -> Round {
        match self.network.as_ref().and_then(|n| n.way.as_ref()) {
            None => Round::Alone,
            Some(Way::Match(_)) => Round::Match,
            Some(Way::Together(s)) if s.along => Round::Guest,
            Some(Way::Together(s)) if s.hosted => Round::Host,
            Some(Way::Together(_)) => Round::Alone,
        }
    }

    pub(super) fn shared(&self) -> Option<&Shared> {
        match self.network.as_ref()?.way.as_ref()? {
            Way::Together(s) => Some(s),
            _ => None,
        }
    }

    fn shared_mut(&mut self) -> Option<&mut Shared> {
        match self.network.as_mut()?.way.as_mut()? {
            Way::Together(s) => Some(s),
            _ => None,
        }
    }

    /// Escape on the main menu of the host's campaign: the lobby. (The original has no use for
    /// it there.) Whether that was it.
    pub(super) fn escape_to_lobby(&mut self) -> bool {
        let there = self.round() == Round::Host
            && self.mission.is_none()
            && self.menu.screen() == Screen::MainMenu;
        if there {
            self.open_others();
        }
        there
    }

    /// Another's campaign taken off a guest's screens.
    fn along_no_more(&mut self) {
        if let Some(s) = self.shared_mut() {
            s.along = false;
        }
        self.come_in(Entry::Back, Campaign::start_of(self.files.edition));
    }

    /// The team's screen as it was before ACCEPT.
    pub(super) fn at_team_again(&mut self) {
        let mut game = self.menu.game.clone();
        // (ACCEPT has made the day's count a mission's: 0x1FF6A.)
        game.calendar.count *= 3;
        self.come_in(Entry::Team, game);
    }

    /// The host is back from the lobby at the team's screen, with nothing chosen.
    fn choose_again(&mut self) {
        let Some(s) = self.shared_mut() else { return };
        if !std::mem::take(&mut s.chosen) {
            return;
        }
        if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
            p.client.campaign(0, Vec::new());
        }
        self.at_team_again();
    }

    /// The screens lead to the lobby: the host's from ACCEPT, a guest's from the
    /// debriefing.
    pub(super) fn back_together(&mut self) {
        // (Screens that are left say so at every step.)
        if self.shared().is_some_and(|s| s.chosen) {
            return;
        }
        match self.round() {
            Round::Guest => self.along_no_more(),
            _ => {
                let game = &self.menu.game;
                let (mission, all) = (game.mission, parcel::pack(game));
                if let Some(s) = self.shared_mut() {
                    s.chosen = true;
                }
                if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
                    p.client.campaign(mission, all);
                }
            }
        }
        if let Some(n) = &mut self.network {
            // (What was said of a connection gone meanwhile stays to be read.)
            n.panel.show();
        }
    }

    pub(super) fn act_together(&mut self, act: Act) {
        let team = self.menu.game.team_count as usize;
        let Some(n) = &mut self.network else { return };
        match act {
            Act::Begin => {
                let Some(p) = &mut n.party else { return };
                let here = p.here();
                if here > team.min(PLAYERS) {
                    n.panel.said = format!(
                        "There are {here} of you: take an agent for each, {here} at least."
                    );
                } else {
                    p.client.begin();
                }
            }
            // To the campaign's screens: its main menu, if they have not been up yet.
            _ => {
                n.panel.open = false;
                if self.start.take().is_some() {
                    self.back();
                }
                self.choose_again();
            }
        }
    }

    /// The mission, from its beginning.
    pub(super) fn go_together(&mut self, clock: Clock) {
        let Some(n) = &mut self.network else { return };
        let begin = n.party.as_ref().and_then(|p| p.client.game.as_ref());
        let Some(b) = begin.map(|g| g.begin.clone()) else {
            return;
        };
        let (files, you) = (self.files.clone(), b.you as usize);
        let begun = parcel::unpack(files.edition, &b.campaign).and_then(|game| {
            let (start, calendar, colours) = game.into_mission();
            let seats = (b.names.len(), you);
            let number = game.mission;
            let mission = files.colours(number).and_then(|palette| {
                let ticks = clock.ticks;
                Ok((
                    palette,
                    Mission::begin_together(
                        files, number, &start, calendar, colours, seats, ticks,
                    )?,
                ))
            });
            mission.map(|m| (game, m)).map_err(|e| {
                eprintln!("mission {number}: {e}");
                "its files cannot be read"
            })
        });
        let (game, (palette, m)) = match begun {
            Ok(all) => all,
            Err(why) => {
                n.panel.said = format!("The mission does not start: {why}.");
                n.party = None;
                return;
            }
        };
        if let Some(c) = palette {
            self.colours = c;
        }
        // The host's is on already.
        if you != 0 {
            self.menu.game = game;
            if let Some(s) = self.shared_mut() {
                s.along = true;
            }
        }
        if let Some(s) = self.shared_mut() {
            (s.chosen, s.dealt) = (false, None);
        }
        self.put_on(m, b.game);
    }

    /// Who has which agents, whenever that is new.
    pub(super) fn tell_together(&mut self) {
        let now = self.mission.as_ref().and_then(|m| m.world.together);
        let (Some(now), Some(s)) = (now, self.shared_mut()) else {
            return;
        };
        let was = s.dealt.replace(now);
        if was.is_some_and(|w| w.owner == now.owner && w.here == now.here) {
            return;
        }
        let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) else {
            return;
        };
        let names = p.client.game.as_ref().map(|g| g.begin.names.clone());
        let names = names.unwrap_or_default();
        let left = |n: &usize| was.is_some_and(|w| w.here[*n] && !now.here[*n]);
        let gone = (0..now.players).filter(left).filter_map(|n| names.get(n));
        let mut words: String = gone.map(|name| format!("{name} has left. ")).collect();
        words += &hands(&now, &names);
        p.tell(words);
    }

    /// Whom the mission still waits for, this player having seen enough of it.
    pub(super) fn waits_together(&self) -> Option<String> {
        let t = self.mission.as_ref()?.world.together?;
        if !t.enough[t.you] {
            return None;
        }
        let p = self.network.as_ref()?.party.as_ref()?;
        let names = &p.client.game.as_ref()?.begin.names;
        let slow = (0..t.players).filter(|&n| t.here[n] && !t.enough[n]);
        let slow: Vec<&str> = slow.filter_map(|n| Some(names.get(n)?.as_str())).collect();
        Some(format!(
            "Waiting for {}. Escape again: do not wait.",
            slow.join(", ")
        ))
    }

    /// From the mission to the debriefing, or for a guest who has gone alone to
    /// the lobby.
    pub(super) fn home_together(&mut self, out: Out) {
        let guest = self.round() == Round::Guest;
        if let Some(n) = &mut self.network {
            (n.game, n.line) = (None, None);
            if let Some(p) = &mut n.party {
                p.client.leave();
            }
        }
        if !guest {
            return self.home(out);
        }
        let way_in = self.way_in;
        match out {
            Out::Over => self.home(out),
            Out::Dropped => {
                self.mission = None;
                if let Some(a) = &self.audio {
                    a.silence();
                    a.tune(-1);
                }
                self.along_no_more();
                if let Some(n) = &mut self.network {
                    n.panel.show();
                }
            }
        }
        self.way_in = way_in;
    }
}

#[cfg(test)]
#[path = "together_tests.rs"]
mod tests;
