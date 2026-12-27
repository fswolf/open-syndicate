//! A campaign played with others. It is the host's own, which goes on as ever:
//! the map, the briefing, the team, with the connection kept in the background. ACCEPT
//! on the team's screen leads to the lobby, and from there all go into the
//! mission. Everybody comes out of it to the same debriefing; the host's campaign goes
//! on from there, and the others are back in the lobby.
//!
//! Between two missions the others can do something with their own agents, with the campaign's
//! money and research, on its team's screen and the one of research. The campaign is with
//! everybody as its owner has it at every moment (`syn_net`); what is done to it elsewhere is
//! done here again by its owner's machine, in the order it comes, and so is as it would be had
//! it been done here (`syn_menu::deal`). Nothing begins until all are back in the lobby.
//!
//! What a mission makes of several players is `syn_engine::together`'s.

use super::network::Way;
use super::*;
use syn_engine::together::{Together, PLAYERS};
use syn_menu::deal::Deal;
use syn_menu::parcel;
use syn_shell::lobby::Act;

/// Of a campaign with others: what is kept beside it here.
pub struct Shared {
    /// The campaign is this machine's.
    pub(super) hosted: bool,
    /// Another's campaign is on the screens here: its mission has been played along.
    along: bool,
    /// It is on them for something to be done with this player's agents.
    hand: bool,
    /// How often that campaign had been new when it was last looked at, and whose its agents
    /// were then.
    seen: (u32, [bool; 4]),
    /// Begin has been pressed with somebody not back in the lobby, and it says so there.
    waits: bool,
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
            hand: false,
            seen: (0, [false; 4]),
            waits: false,
            chosen: false,
            dealt: None,
        }
    }
}

pub(super) fn list(agents: &[usize]) -> String {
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
            Some(Way::Together(s)) if s.hand => Round::Hand,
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
            (s.along, s.hand) = (false, false);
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
            p.client.mission(0);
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
            Round::Hand => {
                self.hand_in();
                self.along_no_more();
            }
            _ => {
                let mission = self.menu.game.mission;
                if let Some(s) = self.shared_mut() {
                    s.chosen = true;
                }
                self.share();
                if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
                    p.client.mission(mission);
                }
            }
        }
        if let Some(n) = &mut self.network {
            // (What was said of a connection gone meanwhile stays to be read.)
            n.panel.show();
        }
    }

    /// The others are shown this machine's campaign as it is now.
    fn share(&mut self) {
        // (Not one that has not been begun or loaded yet, nor with a thing on its way from one
        // agent to another.)
        if self.start.is_some() || self.mission.is_some() || self.menu.holding() {
            return;
        }
        let (all, placed) = (parcel::pack(&self.menu.game), self.menu.game.placed());
        if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
            p.client.share(all, None);
            p.placed = Some(placed);
        }
    }

    /// What the others have done to this machine's campaign, done.
    fn take_in(&mut self) {
        let on = self.mission.is_some();
        while let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
            let Some(d) = p.client.deals.front().cloned() else {
                return;
            };
            // (In a mission the campaign stands still: it comes to nothing.)
            let mut all = p.client.campaign.clone();
            if !on {
                let hands = p.hands_of(&d.name, self.menu.game.placed());
                let deals = Deal::unpack(&d.deals).unwrap_or_default();
                if !self.menu.deal(&deals, hands) {
                    return;
                }
                all = parcel::pack(&self.menu.game);
            }
            p.client.deals.pop_front();
            p.client.share(all, Some(&d));
        }
    }

    /// What has been done here to another's campaign, to its owner.
    fn hand_in(&mut self) {
        let deals = self.menu.dealt();
        let party = self.network.as_mut().and_then(|n| n.party.as_mut());
        if let Some(p) = party.filter(|_| !deals.is_empty()) {
            p.client.deal(Deal::pack(&deals));
        }
    }

    /// Another's campaign as it is by now, what this player has done just now with it; and the
    /// places whose agents are this player's.
    fn anew(&self) -> Option<(Campaign, [bool; 4])> {
        let p = self.network.as_ref()?.party.as_ref()?;
        let mut game = parcel::unpack(self.files.edition, &p.client.campaign).ok()?;
        if p.client.lobby.mission != 0 {
            // (Its owner has been to ACCEPT: see `at_team_again`.)
            game.calendar.count *= 3;
        }
        let hands = p.hands_of(&p.client.me()?.name, game.placed());
        for deals in p.client.pending() {
            for d in Deal::unpack(deals).unwrap_or_default() {
                game.deal(d, hands);
            }
        }
        game.switches = self.menu.game.switches;
        Some((game, hands))
    }

    /// To the team's screen of another's campaign, with this player's agents.
    fn take_in_hand(&mut self) {
        let Some((game, hands)) = self.anew() else {
            return;
        };
        let Some(n) = &mut self.network else { return };
        if hands == [false; 4] {
            n.panel.said = "There is no agent for you in the team yet.".into();
            return;
        }
        n.panel.open = false;
        if let Some(s) = self.shared_mut() {
            s.hand = true;
        }
        self.start = None;
        self.come_in(Entry::Team, game.clone());
        self.menu.hand(game, hands);
    }

    /// Who was waited for is back: that is no longer said.
    fn wait_no_more(&mut self) {
        let party = self.network.as_ref().and_then(|n| n.party.as_ref());
        let back = party.is_none_or(|p| p.away().is_none());
        let waits = self.shared_mut().map(|s| &mut s.waits);
        if waits.is_some_and(|w| back && std::mem::take(w)) {
            if let Some(n) = &mut self.network {
                n.panel.said.clear();
            }
        }
    }

    /// This player's agents in words, on another's campaign's screens.
    pub(super) fn own_agents(&self) -> Option<String> {
        let hands = self.shared()?.seen.1;
        let own: Vec<usize> = (0..4).filter(|&k| hands[k]).map(|k| k + 1).collect();
        let is = if own.len() == 1 { "is" } else { "are" };
        (!own.is_empty()).then(|| format!("{} {is} yours.  ACCEPT: the lobby", list(&own)))
    }

    /// The campaign that all have kept the same everywhere, whatever is on the screen.
    pub(super) fn keep_together(&mut self) {
        let Some(s) = self.shared() else { return };
        if s.hosted {
            self.take_in();
            self.wait_no_more();
            return self.share();
        }
        let ((seen, was), hand, away) = (s.seen, s.hand, s.along || s.hand);
        let away = away && self.mission.is_none();
        if hand {
            self.hand_in();
        }
        let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) else {
            return;
        };
        p.client.busy(away);
        let news = p.client.news;
        if p.client.campaign.is_empty() {
            return;
        }
        let me = p.client.me().map(|m| m.name.clone()).unwrap_or_default();
        // (Who comes or goes changes whose they are, too.)
        let now = p.placed.map(|placed| p.hands_of(&me, placed));
        if news == seen && now == Some(was) {
            return;
        }
        let Some((game, hands)) = self.anew() else {
            return;
        };
        let placed = game.placed();
        let none = hand && hands == [false; 4];
        if hand && !none && !self.menu.hand(game, hands) {
            return;
        }
        if let Some(s) = self.shared_mut() {
            s.seen = (news, hands);
        }
        if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
            p.placed = Some(placed);
        }
        if none {
            self.along_no_more();
            if let Some(n) = &mut self.network {
                n.panel.show();
                n.panel.said = "There is no agent for you in the team any more.".into();
            }
        }
    }

    pub(super) fn act_together(&mut self, act: Act) {
        let hosted = self.shared().is_some_and(|s| s.hosted);
        let team = self.menu.game.team_count as usize;
        let Some(n) = &mut self.network else { return };
        match act {
            Act::Begin => {
                let Some(p) = &mut n.party else { return };
                let (here, away) = (p.here(), p.away());
                if here > team.min(PLAYERS) {
                    n.panel.said = format!(
                        "There are {here} of you: take an agent for each, {here} at least."
                    );
                } else if let Some(away) = away {
                    n.panel.said = format!("Not without {away}: not back in the lobby yet.");
                    if let Some(s) = self.shared_mut() {
                        s.waits = true;
                    }
                } else {
                    p.client.begin();
                }
            }
            _ if !hosted => self.take_in_hand(),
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
        let all = parcel::unpack(files.edition, &b.campaign);
        let all = all.and_then(|game| match game.mission {
            0 => Err("none has been chosen"),
            _ => Ok(game),
        });
        let begun = all.and_then(|game| {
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
                (s.along, s.hand) = (true, false);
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
