//! The game while it is played with others: the pages where they are found, the lobby, the
//! matches. (A campaign with others is `together`'s.)
//!
//! It is come to from the start's screen, or by the fourth line of *American Revolt*'s main
//! menu (which had the team's screen first, and where the others are found after it). The host
//! has chosen which game is played and how; whoever joins is told it by the hub, and the game's
//! files are put on for that, whatever was on before. Out of it, all is as it was.
//!
//! A match is as in *American Revolt*: a company of its own that goes from match to match; the
//! team's screen; a mission to the debriefing and that to the team's screen again. ACCEPT and
//! MENU there both lead to the lobby.

use super::party::{End, Party, FIRST, MISSIONS};
use super::together::Shared;
use super::*;
use syn_engine::scanner::SIDES;
use syn_menu::{Language, Network};
use syn_net::client::Status;
use syn_net::message::{Copies, Played};
use syn_shell::lobby::{Act, Page, Panel, Told, View};
use syn_shell::settings::Typed;

/// What is played with the others.
pub(super) enum Way {
    /// Matches, with a company for them, as the last match left it.
    Match(Box<Network>),
    /// A campaign (`together`).
    Together(Shared),
}

/// Where one was, and comes back to.
pub(super) enum Home {
    /// The start's screen.
    Start,
    /// The main menu, with a campaign that has been played alone.
    Menu {
        files: Rc<Files>,
        game: Box<Campaign>,
    },
}

pub struct Net {
    pub(super) home: Home,
    /// Once one is let in.
    pub(super) way: Option<Way>,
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
    /// The briefing there, and for what it was written: the mission, the parts of it bought, the
    /// language.
    pub(super) told: Option<Rc<Told>>,
    pub(super) told_for: Option<(u16, u8, Language)>,
    /// The hub is for this machine alone, and its router let be (tests).
    pub(super) closed: bool,
}

impl Game {
    pub fn networked(&self) -> bool {
        self.network.is_some()
    }

    /// The overlay, while it is up.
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
        // (From a campaign's own menu that campaign is what can be hosted.)
        let both = matches!(n.home, Home::Start) && self.revolt.is_some();
        let mut lobby = n.party.as_ref().and_then(|p| p.view(n.colours));
        if let Some(View::Lobby { brief, .. }) = &mut lobby {
            brief.clone_from(&n.told);
        }
        lobby.unwrap_or(View::Find {
            busy: n.party.is_some(),
            both,
        })
    }

    /// The pages where others are found, over what is on.
    pub(super) fn open_others(&mut self) {
        if let Some(n) = &mut self.network {
            return n.panel.show();
        }
        let (home, revolt) = match &self.start {
            Some(start) => (
                Home::Start,
                start.game(&self.settings) == settings::Campaign::Revolt,
            ),
            None => (
                Home::Menu {
                    files: self.files.clone(),
                    game: Box::new(self.menu.game.clone()),
                },
                self.files.edition.revolt(),
            ),
        };
        let typed = Typed::load();
        let mut panel = Panel::with(typed.name, typed.address);
        panel.revolt = revolt;
        panel.show();
        self.network = Some(Box::new(Net {
            home,
            way: None,
            panel,
            party: None,
            game: None,
            line: None,
            colours: [0x808080; 8],
            shown: None,
            told: None,
            told_for: None,
            closed: false,
        }));
    }

    /// The main menu's fourth line: to the others, over that menu.
    pub(super) fn enter_network(&mut self) {
        self.back();
        self.open_others();
    }

    /// The hub has let this player in: what is played there is put on here.
    fn arrive(&mut self) {
        let Some(n) = &self.network else { return };
        let Some(p) = n.party.as_ref().filter(|p| p.client.me().is_some()) else {
            return;
        };
        if n.way.is_some() {
            return;
        }
        let (Played { revolt, together }, hosted) = (p.client.lobby.played, p.hosts());
        let edition = Edition::of(revolt);
        let own = match &n.home {
            Home::Menu { game, .. } if self.files.edition == edition => Some(game.clone()),
            _ => None,
        };
        if own.is_none() {
            let put = self.files_of(edition).context("its files are not there");
            if let Err(e) = put.and_then(|files| self.change_to(files)) {
                if let Some(n) = &mut self.network {
                    (n.party, n.panel.said) = (None, format!("It does not start: {e:#}."));
                }
                return;
            }
        }
        let way = match together {
            true => Way::Together(Shared::new(hosted)),
            false => {
                // (*American Revolt*'s saved games have it.)
                let saved = own.and_then(|game| game.network.as_deref().cloned());
                let kept = saved
                    .or_else(|| self.companies[revolt as usize].take())
                    .unwrap_or_else(|| Network::of(edition));
                self.menu.game = self.menu.game.for_network(&kept);
                Way::Match(Box::new(kept))
            }
        };
        let company = self.menu.game.company();
        let palette = self.files.palette(Files::NETWORK_COLOURS);
        let Some(n) = &mut self.network else { return };
        if let Ok(p) = palette {
            n.colours = SIDES.map(|c| Game::colour(p.0[c as usize]));
        }
        n.way = Some(way);
        n.panel.said.clear();
        if let Some(p) = &mut n.party {
            p.client.company(company);
        }
    }

    /// The others are gone, or left: back to where one was, with the pages there again.
    fn go_from_others(&mut self) {
        let Some(n) = &mut self.network else { return };
        n.party = None;
        let Some(way) = n.way.take() else { return };
        let campaign = matches!(&way, Way::Together(s) if s.hosted) && self.start.is_none();
        // (Who joined can try the same address again.)
        n.panel.page = match &way {
            Way::Together(s) if s.hosted => Page::Door,
            _ if n.panel.page == Page::Host => Page::Door,
            _ => Page::Join,
        };
        match way {
            // The host's campaign has been gone on with: it is alone again from where it is.
            Way::Together(_) if campaign => {
                let game = Box::new(self.menu.game.clone());
                let files = self.files.clone();
                if let Some(n) = &mut self.network {
                    n.home = Home::Menu { files, game };
                    n.panel.show();
                }
                return;
            }
            Way::Together(_) => {}
            Way::Match(mut kept) => {
                self.menu.game.put_by(&mut kept);
                let edition = self.files.edition;
                let saved = match &mut n.home {
                    Home::Menu { files, game } if files.edition == edition => game.network.as_mut(),
                    _ => None,
                };
                match saved {
                    Some(old) => *old = kept,
                    None => self.companies[edition.revolt() as usize] = Some(*kept),
                }
            }
        }
        self.go_home();
        if let Some(n) = &mut self.network {
            n.panel.show();
        }
    }

    fn go_home(&mut self) {
        let Some(n) = &self.network else { return };
        match &n.home {
            Home::Start if self.start.is_some() => {}
            Home::Start => {
                if let Some(a) = &self.audio {
                    a.silence();
                    a.tune(-1);
                }
                self.begin();
            }
            Home::Menu { files, game } => {
                let (files, game) = (files.clone(), Campaign::clone(game));
                if let Err(e) = self.change_to(files) {
                    self.notice = Some(format!("The screens stopped: {e:#}."));
                    return;
                }
                self.come_in(Entry::Back, game);
            }
        }
    }

    /// ACCEPT or MENU on the team's screen, or the way on from the debriefing.
    pub(super) fn open_lobby(&mut self, chosen: bool) {
        let company = self.menu.game.company();
        let Some(n) = &mut self.network else { return };
        if let Some(Way::Together(_)) = n.way {
            return self.back_together(chosen);
        }
        if !n.panel.open {
            n.panel.show();
            if let Some(p) = &mut n.party {
                p.client.company(company);
            }
        }
    }

    /// The games there are on this machine.
    fn copies(&self) -> Copies {
        let of = |edition| self.files_of(edition).map(|f| f.digest());
        Copies {
            syndicate: of(Edition::Syndicate),
            revolt: of(Edition::Revolt),
        }
    }

    /// What was pressed or chosen in the overlay. What it gives is to be put
    /// where it can be pasted from.
    pub fn act(&mut self, act: Act) -> Option<String> {
        let n = self.network.as_mut()?;
        n.panel.said.clear();
        match act {
            Act::Host | Act::Join => self.seek(act == Act::Host),
            Act::Cancel => n.party = None,
            Act::Close => {
                // (The others may have gone this very moment.)
                self.go_from_others();
                self.network = None;
            }
            Act::Leave => self.go_from_others(),
            Act::Team | Act::Choose | Act::Begin if matches!(n.way, Some(Way::Together(_))) => {
                self.act_together(act);
            }
            // (There is something to choose in a campaign alone.)
            Act::Choose => {}
            Act::Team => {
                n.panel.open = false;
                self.start = None;
                let game = self.menu.game.clone();
                self.come_in(Entry::Team, game);
            }
            Act::Ready => {
                let client = &mut n.party.as_mut()?.client;
                let ready = client.me().is_some_and(|p| p.ready);
                client.ready(!ready);
            }
            Act::Begin => {
                let p = n.party.as_mut()?;
                // (Alone a match cannot be won, and is never over.)
                match p.here() {
                    0 | 1 => n.panel.said = "There is nobody to fight yet.".into(),
                    _ => p.client.begin(),
                }
            }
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

    /// To a hub: this machine's own for what is chosen, or the one at the address.
    fn seek(&mut self, host: bool) {
        // (Pressed twice before there was an answer.)
        if self.network.as_ref().is_none_or(|n| n.party.is_some()) {
            return;
        }
        let copies = self.copies();
        let Some(n) = &mut self.network else { return };
        let typed = Typed {
            name: n.panel.name.clone(),
            address: n.panel.address.clone(),
        };
        if let Err(e) = typed.save() {
            eprintln!("the name was not saved: {e}");
        }
        let played = Played {
            revolt: n.panel.revolt,
            together: n.panel.together,
        };
        let party = match host {
            true => Party::host(&typed.name, played, copies, !n.closed),
            false if typed.address.trim().is_empty() => {
                Err("Type the address the host has sent you.".to_string())
            }
            false => {
                n.panel.said = format!("Connecting to {}\u{2026}", typed.address.trim());
                Ok(Party::join(&typed.address, &typed.name, copies))
            }
        };
        match party {
            Ok(party) => n.party = Some(party),
            Err(why) => n.panel.said = why,
        }
    }

    /// What there is to be told on the screens between missions: what one is there for, and how
    /// one comes to the others.
    fn errand(&self) -> Option<String> {
        self.network.as_ref()?.party.as_ref()?;
        // (On the other screens it would lie over something, and says nothing new.)
        let words = match (self.round(), self.menu.screen()) {
            (Round::Match, Screen::Team) => "Equip your team, then ACCEPT.",
            (Round::Host, Screen::MainMenu) if self.by_pad => {
                "Co-op: load or begin a campaign, then pick a mission.  B: the lobby"
            }
            (Round::Host, Screen::MainMenu) => {
                "Co-op: load or begin a campaign, then pick a mission.  Esc: the lobby"
            }
            (Round::Host | Round::Hand, Screen::Team) if self.own_agents().is_some() => {
                let mut words = self.own_agents()?;
                words[..1].make_ascii_uppercase();
                return Some(words);
            }
            (Round::Host | Round::Hand, Screen::Brief) | (Round::Host, Screen::Team) => {
                "Co-op: pick a mission, then ACCEPT the team."
            }
            _ => return None,
        };
        Some(words.to_string())
    }

    /// The others looked after, whatever is on the screen. Whether there is
    /// anything new to draw.
    pub(super) fn network_turn(&mut self, clock: Clock) -> bool {
        let Some(n) = &mut self.network else {
            return false;
        };
        n.panel.by_pad = self.by_pad;
        let was = (n.line.clone(), n.panel.said.clone());
        if let Some(why) = n.party.as_mut().and_then(Party::poll) {
            (n.party, n.panel.said) = (None, why);
        }
        self.arrive();
        self.keep_together();
        self.tell_together();
        let errand = self.errand();
        let waits = self.waits_together();
        let debriefed = self.menu.screen() == Screen::Debrief;
        let Some(n) = &mut self.network else {
            return false;
        };
        n.line = match (&self.mission, n.panel.open) {
            (Some(_), _) => waits.or_else(|| n.party.as_mut().and_then(Party::line)),
            (None, false) => {
                let news = n.party.as_ref().and_then(Party::news);
                news.or(errand)
            }
            (None, true) => None,
        };
        let mut new = was != (n.line.clone(), n.panel.said.clone());
        let match_on = n.party.as_ref().and_then(|p| p.client.game.as_ref());
        let on = match_on.map(|g| g.begin.game);
        if on != n.game && self.mission.is_some() {
            // It is over without this player: too long away, or the hub is gone.
            self.network_home(Out::Dropped);
            new = true;
        } else if n.way.is_some() && n.party.is_none() && self.mission.is_none() {
            // (Told once the debriefing has been read.)
            if n.panel.open || !debriefed {
                self.go_from_others();
                new = true;
            }
        }
        // (The lobby goes on by itself: pings, who comes and goes.)
        self.read_brief();
        let view = self.lobby().map(|l| l.1);
        let Some(n) = &mut self.network else {
            return new;
        };
        if let Some(view) = &view {
            new |= n.panel.turned(view);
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
        if self.shared().is_some() {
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
        (self.start, self.loading) = (None, false);
        self.mission = Some(m);
        self.helped = pad::Helped::default();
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
        if self.shared().is_some() {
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
            if let Some(Way::Match(kept)) = &mut n.way {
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
