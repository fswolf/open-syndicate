//! The game while it is played with others: the company of its own that goes
//! from match to match, the lobby, the matches. The game alone waits meanwhile,
//! as it was.
//!
//! As in *American Revolt*: the main menu's fourth line leads to the team's
//! screen with the network game's company, ACCEPT there to where the others
//! are found (here the lobby's overlay, there a list of maps), a mission to the
//! debriefing and that to the team's screen again; MENU leads back.

use super::party::{End, Kind, Party, FIRST, MISSIONS};
use super::together::Shared;
use super::*;
use syn_engine::scanner::SIDES;
use syn_menu::Network;
use syn_net::client::Status;
use syn_shell::lobby::{Act, Panel, View};
use syn_shell::settings::Typed;

/// What is played with the others.
pub(super) enum Way {
    /// Matches, with a company for them.
    Match {
        /// The game alone.
        solo: Box<Campaign>,
        /// The company, as the last match left it.
        kept: Box<Network>,
    },
    /// A campaign (`together`).
    Together(Shared),
}

pub struct Net {
    pub(super) way: Way,
    pub panel: Panel,
    pub(super) party: Option<Party>,
    /// The match or mission that is on here, by the hub's number for it.
    pub(super) game: Option<u32>,
    /// The line over the picture.
    pub(super) line: Option<String>,
    /// The players' colours in the window's.
    colours: [u32; 8],
    /// What the lobby showed last.
    shown: Option<View>,
    /// The hub is for this machine alone, and its router let be (tests).
    pub(super) closed: bool,
}

impl Net {
    pub(super) fn new(way: Way, files: &Files) -> Net {
        let typed = Typed::load();
        let palette = files.palette(Files::NETWORK_COLOURS);
        let title = match way {
            Way::Match { .. } => "Multiplayer",
            Way::Together(_) => "Co-op campaign",
        };
        Net {
            colours: palette.map_or([0x808080; 8], |p| {
                SIDES.map(|c| Game::colour(p.0[c as usize]))
            }),
            way,
            panel: Panel::with(title, typed.name, typed.address),
            party: None,
            game: None,
            line: None,
            shown: None,
            closed: false,
        }
    }
}

impl Game {
    pub fn networked(&self) -> bool {
        self.network.is_some()
    }

    /// The lobby's overlay, while it is up.
    pub fn lobby(&self) -> Option<(&Panel, View)> {
        let n = self.network.as_ref().filter(|n| n.panel.open)?;
        Some((&n.panel, self.view(n)))
    }

    /// What is said over the picture.
    pub fn banner(&self) -> Option<&str> {
        self.network.as_ref()?.line.as_deref()
    }

    /// Something said under the lobby.
    pub fn tell(&mut self, words: &str) {
        if let Some(n) = &mut self.network {
            n.panel.said = words.to_string();
        }
    }

    pub fn lobby_key(&mut self, key: syn_shell::lobby::Key) -> Option<Act> {
        let view = self.lobby()?.1;
        self.network.as_mut()?.panel.key(key, &view)
    }
    pub fn typed(&mut self, letters: &str, pasted: bool) {
        let view = self.lobby().map(|l| l.1);
        if let (Some(view), Some(n)) = (view, &mut self.network) {
            n.panel.typed(letters, pasted, &view);
        }
    }
    pub fn lobby_press(&mut self, at: (f32, f32), win: (usize, usize)) -> Option<Act> {
        let view = self.lobby()?.1;
        self.network.as_mut()?.panel.press(at, win, &view)
    }
    pub fn lobby_moved(&mut self, at: (f32, f32), win: (usize, usize)) {
        let view = self.lobby().map(|l| l.1);
        if let (Some(view), Some(n)) = (view, &mut self.network) {
            n.panel.moved(at, win, &view);
        }
    }

    fn view(&self, n: &Net) -> View {
        let party = n.party.as_ref();
        party.map_or(View::Find { busy: false }, |p| p.view(n.colours))
    }

    /// From the options: there as soon as the main menu can be left. Whether it
    /// could.
    pub fn open_network(&mut self) -> bool {
        self.mission.is_none() && self.network.is_none() && self.menu.open_network()
    }

    /// The main menu's fourth line.
    pub(super) fn enter_network(&mut self) {
        if self.network.is_some() {
            // (A campaign is played together: its lobby is where the others are.)
            self.back();
            self.open_together();
            return;
        }
        let solo = self.menu.game.clone();
        let of_file = solo.network.as_deref().cloned();
        let kept = of_file
            .or_else(|| self.company.take())
            .unwrap_or_else(|| Network::of(self.files.edition));
        let game = solo.for_network(&kept);
        self.network = Some(Box::new(Net::new(
            Way::Match {
                solo: Box::new(solo),
                kept: Box::new(kept),
            },
            &self.files,
        )));
        self.come_in(Entry::Team, game);
    }

    /// Back to the game alone; the others are left.
    pub(super) fn leave_network(&mut self) {
        let Some(n) = self.network.take() else {
            return;
        };
        let Way::Match { mut solo, mut kept } = n.way else {
            return;
        };
        self.menu.game.put_by(&mut kept);
        match &mut solo.network {
            // (It is in the saved games of *American Revolt*.)
            Some(old) => *old = kept,
            None => self.company = Some(*kept),
        }
        self.come_in(Entry::Back, *solo);
    }

    /// ACCEPT on the team's screen.
    pub(super) fn open_lobby(&mut self) {
        let company = self.menu.game.company();
        let Some(n) = &mut self.network else { return };
        if let Way::Together(_) = n.way {
            return self.back_together();
        }
        if !n.panel.open {
            n.panel.show();
            if let Some(p) = &mut n.party {
                p.client.company(company);
            }
        }
    }

    /// What was pressed or chosen in the lobby. What it gives is to be put
    /// where it can be pasted from.
    pub fn act(&mut self, act: Act) -> Option<String> {
        let revolt = self.files.edition.revolt();
        let company = self.menu.game.company();
        let n = self.network.as_mut()?;
        let together = matches!(n.way, Way::Together(_));
        let (name, address) = (n.panel.name.clone(), n.panel.address.clone());
        n.panel.said.clear();
        match act {
            Act::Host | Act::Join => {
                let typed = Typed { name, address };
                if let Err(e) = typed.save() {
                    eprintln!("the name was not saved: {e}");
                }
                let kind = Kind {
                    revolt,
                    together,
                    data: self.files.digest(),
                };
                let party = match act {
                    Act::Host => Party::host(&typed.name, company, kind, !n.closed),
                    _ if typed.address.trim().is_empty() => {
                        Err("Type the address the host gave you, or host.".to_string())
                    }
                    _ => Ok(Party::join(&typed.address, &typed.name, company, kind)),
                };
                match party {
                    Ok(party) => n.party = Some(party),
                    Err(why) => n.panel.said = why,
                }
            }
            Act::Cancel => n.party = None,
            Act::Leave | Act::Team | Act::Begin if together => self.act_together(act),
            Act::Leave if n.party.is_some() => n.party = None,
            Act::Leave | Act::Team => {
                n.panel.open = false;
                let game = self.menu.game.clone();
                self.come_in(Entry::Team, game);
            }
            Act::Ready => {
                let client = &mut n.party.as_mut()?.client;
                let ready = client.me().is_some_and(|p| p.ready);
                client.ready(!ready);
            }
            Act::Begin => n.party.as_mut()?.client.begin(),
            Act::Turn(by) => n.party.as_mut()?.turn_mission(by),
            Act::Copy(which) => {
                let n = self.network.as_ref()?;
                if let View::Lobby { addresses, .. } = self.view(n) {
                    return addresses.get(which).map(|a| a.0.clone());
                }
            }
        }
        None
    }

    /// The others looked after, whatever is on the screen. Whether there is
    /// anything new to draw.
    pub(super) fn network_turn(&mut self, clock: Clock) -> bool {
        let Some(n) = &mut self.network else {
            return false;
        };
        let was = (n.line.clone(), n.panel.said.clone());
        if let Some(why) = n.party.as_mut().and_then(Party::poll) {
            n.party = None;
            n.panel.said = why;
            self.lost_together();
        }
        self.tell_together();
        let Some(n) = &mut self.network else {
            return false;
        };
        n.line = match (&self.mission, n.panel.open) {
            (Some(_), _) => n.party.as_mut().and_then(Party::line),
            (None, false) => n.party.as_ref().and_then(Party::news),
            (None, true) => None,
        };
        if let Some(words) = self.waits_together() {
            if let Some(n) = &mut self.network {
                n.line = Some(words);
            }
        }
        let Some(n) = &mut self.network else {
            return false;
        };
        let mut new = was != (n.line.clone(), n.panel.said.clone());
        let match_on = n.party.as_ref().and_then(|p| p.client.game.as_ref());
        let on = match_on.map(|g| g.begin.game);
        if on != n.game && self.mission.is_some() {
            // It is over without this player: too long away, or the hub is gone.
            self.network_home(Out::Dropped);
            new = true;
        }
        let Some(n) = &mut self.network else {
            return new;
        };
        // (The lobby goes on by itself: pings, who comes and goes.)
        let view = n.panel.open.then(|| match &n.party {
            Some(p) => p.view(n.colours),
            None => View::Find { busy: false },
        });
        if let Some(view) = &view {
            n.panel.turned(view);
        }
        if view != n.shown {
            (n.shown, new) = (view, true);
        }
        let game = n.party.as_mut().and_then(|p| p.client.game.as_mut());
        if let Some(g) = game.filter(|g| n.game != Some(g.begin.game) || g.astray) {
            g.astray = false;
            self.go_network(clock);
            new = true;
        }
        new
    }

    /// A match's mission from its beginning — or, the match being on, again,
    /// for its turns to be played anew.
    fn go_network(&mut self, clock: Clock) {
        let whole = |n: &Net| matches!(n.way, Way::Together(_));
        if self.network.as_deref().is_some_and(whole) {
            return self.go_together(clock);
        }
        let Some(n) = &mut self.network else { return };
        let Some(p) = &mut n.party else { return };
        let Some(b) = p.client.game.as_ref().map(|g| g.begin.clone()) else {
            return;
        };
        // What the others know this player to have.
        let mine = &b.companies[b.you as usize];
        self.menu.game.set_company(mine);
        // (Its money is all that is looked at in it.)
        let calendar = Some(self.menu.game.calendar.clone());
        let files = self.files.clone();
        let you = b.you as usize;
        let known = (FIRST..FIRST + MISSIONS).contains(&b.mission);
        let begun = match known {
            true => {
                Mission::begin_network(files, b.mission, &b.companies, you, calendar, clock.ticks)
                    .map_err(|e| e.to_string())
            }
            false => Err("there is no such mission".to_string()),
        };
        let m = match begun {
            Ok(m) => m,
            Err(why) => {
                n.panel.said = format!("The mission does not start: {why}.");
                n.party = None;
                return;
            }
        };
        if let Ok(colours) = self.files.palette(Files::NETWORK_COLOURS) {
            self.colours = colours;
        }
        self.put_on(m, b.game);
    }

    /// A match's mission, or a campaign's, put on the screen.
    pub(super) fn put_on(&mut self, mut m: Mission, game: u32) {
        let Some(n) = &self.network else { return };
        if n.game != Some(game) {
            self.another_loop();
        }
        let Some(n) = &mut self.network else { return };
        m.world.sounds.music_device = self.menu.setup.sound;
        hand_over(&self.down, &mut m);
        if n.game != Some(game) {
            if let Some(p) = &mut n.party {
                p.begun();
            }
        } else if let Some(old) = &self.mission {
            // The same match: where one was looking, and what one had turned off.
            m.world.view = old.world.view;
            m.switch(old.switches());
        }
        m.mouse = self.mouse;
        n.game = Some(game);
        n.panel.open = false;
        self.loading = false;
        self.mission = Some(m);
        self.paint();
    }

    /// A turn of a match's mission, `sound` being there or not.
    pub(super) fn network_step(&mut self, clock: Clock) -> syn_mission::Step {
        let mut quiet = Quiet;
        let sound: &mut dyn Sound = match self.audio.as_mut() {
            Some(a) => a,
            None => &mut quiet,
        };
        let party = self.network.as_mut().and_then(|n| n.party.as_mut());
        match (self.mission.as_mut(), party) {
            (Some(m), Some(p)) => m.step_with(clock.ticks, sound, Some(&mut End(&mut p.client))),
            _ => syn_mission::Step::default(),
        }
    }

    /// From a match's mission to the debriefing.
    pub(super) fn network_home(&mut self, out: Out) {
        let whole = |n: &Net| matches!(n.way, Way::Together(_));
        if self.network.as_deref().is_some_and(whole) {
            return self.home_together(out);
        }
        let Some(mut m) = self.mission.take() else {
            return;
        };
        if let Some(a) = &self.audio {
            a.silence();
            a.tune(-1);
        }
        let mut game = self.menu.game.clone();
        let switches = m.switches();
        game.from_network(&mut m.world, switches);
        if let Some(n) = &mut self.network {
            (n.game, n.line) = (None, None);
            if let Way::Match { kept, .. } = &mut n.way {
                game.put_by(kept);
            }
            if let Some(p) = &mut n.party {
                p.client.leave();
                p.client.company(game.company());
                if matches!(p.client.status, Status::Out(_)) {
                    n.party = None;
                }
            }
        }
        let outcome = game.outcome;
        self.come_in(Entry::Network { outcome }, game);
    }
}

#[cfg(test)]
#[path = "network_tests.rs"]
pub(super) mod tests;
