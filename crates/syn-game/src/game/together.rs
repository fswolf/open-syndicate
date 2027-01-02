//! A campaign played with others. It is the host's own, which goes on as ever:
//! the map, the briefing, the team, with the connection kept in the background. ACCEPT
//! on the team's screen chooses the mission and leads to the lobby, and from there all go into
//! it. Everybody comes out of it to the same debriefing; the host's campaign goes
//! on from there, and the others are back in the lobby.
//!
//! Between two missions all of them can choose the next one — the last ACCEPT counts —, on the
//! same map with the same briefings, and do something with their own agents, the host's as well
//! as the others'; with one lot of money and research for all. The campaign is with
//! everybody as its owner has it at every moment (`syn_net`); what is done to it elsewhere is
//! done here again by its owner's machine, in the order it comes, and so is as it would be had
//! it been done here (`syn_menu::deal`). Nothing begins until all are back in the lobby.
//!
//! What a mission makes of several players is `syn_engine::together`'s.

use super::network::Way;
use super::*;
use syn_engine::together::{Together, PLAYERS};
use syn_menu::deal::Deal;
use syn_menu::{parcel, Seat};
use syn_shell::lobby::{Act, Told};
use syn_shell::text::Font;

/// What the screens have been gone to for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hand {
    /// One's own agents, and research.
    Agents,
    /// The next mission: the map, the briefing, and the agents too.
    Mission,
}

/// Of a campaign with others: what is kept beside it here.
pub struct Shared {
    /// The campaign is this machine's.
    pub(super) hosted: bool,
    /// Another's campaign is on the screens here: its mission has been played along.
    along: bool,
    /// What one has gone to the screens for, if it is not the host's to go on with the campaign.
    hand: Option<Hand>,
    /// How often another's campaign had been new when it was last looked at, and who this player
    /// was of how many.
    seen: (u32, Seat),
    /// The mission chosen, as the hub was last told by its owner's machine; 0: none.
    next: u16,
    /// Begin has been pressed with somebody not back in the lobby, and it says so there.
    waits: bool,
    /// How the agents were dealt out at the last look.
    dealt: Option<Together>,
}

impl Shared {
    pub(super) fn new(hosted: bool) -> Shared {
        Shared {
            hosted,
            along: false,
            hand: None,
            seen: (0, (0, 0)),
            next: 0,
            waits: false,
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
            Some(Way::Together(s)) if s.hand.is_some() => Round::Hand,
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
            (s.along, s.hand) = (false, None);
        }
        self.come_in(Entry::Back, Campaign::start_of(self.files.edition));
    }

    /// Of how many who play this campaign this player is, and which.
    pub(super) fn seat(&self) -> Seat {
        let party = self.network.as_ref().and_then(|n| n.party.as_ref());
        let party = party.filter(|_| self.shared().is_some());
        let seat = party.and_then(|p| p.seat_of(&p.client.me()?.name));
        seat.unwrap_or((1, 0))
    }

    /// The next mission, for all to know.
    fn next(&mut self, mission: u16) {
        let Some(s) = self.shared_mut() else { return };
        if s.next != mission {
            s.next = mission;
            if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
                p.client.mission(mission);
            }
        }
    }

    /// The screens lead to the lobby: by ACCEPT with a mission `chosen`, from the debriefing of
    /// another's campaign, or because one has done there what one wanted to.
    pub(super) fn back_together(&mut self, chosen: bool) {
        let Some(s) = self.shared() else { return };
        let (hosted, hand, mission) = (s.hosted, s.hand, self.menu.game.mission);
        // (With one's own agents alone nothing is chosen.)
        let chosen = chosen && hand != Some(Hand::Agents);
        if hosted {
            if let Some(s) = self.shared_mut() {
                s.hand = None;
            }
            if chosen {
                self.next(mission);
            }
            self.back();
        } else {
            self.hand_in();
            if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
                if chosen {
                    p.client.deal(Deal::pack(&[Deal::Mission(mission)]));
                }
            }
            self.along_no_more();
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
            let deals = Deal::unpack(&d.deals).unwrap_or_default();
            let deals = if on { Vec::new() } else { deals };
            if let Some(seat) = p.seat_of(&d.name).filter(|_| !on) {
                if !self.menu.deal(&deals, seat) {
                    return;
                }
                all = parcel::pack(&self.menu.game);
            }
            p.client.deals.pop_front();
            p.client.share(all, Some(&d));
            let last = deals.iter().rev().find_map(|d| match d {
                Deal::Mission(n) if self.menu.game.can_choose(*n) => Some(*n),
                _ => None,
            });
            if let Some(n) = last {
                self.next(n);
            }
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

    /// Another's campaign as it is by now, with what this player has done just now to it.
    fn anew(&self) -> Option<Campaign> {
        let p = self.network.as_ref()?.party.as_ref()?;
        let mut game = parcel::unpack(self.files.edition, &p.client.campaign).ok()?;
        for deals in p.client.pending() {
            for d in Deal::unpack(deals).unwrap_or_default() {
                game.deal(d, self.seat());
            }
        }
        game.switches = self.menu.game.switches;
        Some(game)
    }

    /// To the campaign's screens, whoever's it is, for one of the two.
    fn take_in_hand(&mut self, hand: Hand) {
        let hosted = self.shared().is_some_and(|s| s.hosted);
        let game = match hosted {
            true => Some(self.menu.game.clone()),
            false => self.anew(),
        };
        let (Some(game), Some(n)) = (game, &mut self.network) else {
            return;
        };
        n.panel.open = false;
        if let Some(s) = self.shared_mut() {
            s.hand = Some(hand);
        }
        self.start = None;
        let entry = match hand {
            Hand::Agents => Entry::Team,
            Hand::Mission => Entry::Map,
        };
        self.come_in(entry, game);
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

    /// This player's agents in words, on the team's screen.
    pub(super) fn own_agents(&self) -> Option<String> {
        self.shared()?;
        let p = self.network.as_ref()?.party.as_ref()?;
        // (Alone one has them all, and knows it.)
        let own = p.agents_of(&p.client.me()?.name, self.menu.game.placed());
        let own = own.filter(|_| p.here() > 1)?;
        let is = if own.len() == 1 { "is" } else { "are" };
        Some(match own[..] {
            [] => "ACCEPT: the lobby".to_string(),
            _ => format!("{} {is} yours.  ACCEPT: the lobby", list(&own)),
        })
    }

    /// The briefing of the mission that is chosen, or looked at by another, for the lobby.
    pub(super) fn read_brief(&mut self) {
        let Some(n) = self.network.as_ref().filter(|n| n.panel.open) else {
            return;
        };
        let mission = n.party.as_ref().and_then(|p| p.of_mission());
        // (As much of it as has been bought in the campaign all have.)
        let bought = |mission: u16| {
            let t = parcel::territory(mission)?;
            let all = &n.party.as_ref()?.client.campaign;
            let game = parcel::unpack(self.files.edition, all).ok()?;
            game.info.get(t).copied()
        };
        let what = mission.map(|m| (m, bought(m).unwrap_or(0), self.menu.setup.language));
        if what == n.told_for && what.is_some() == n.told.is_some() {
            return;
        }
        let told = what.map(|(mission, info, _)| {
            let words = self.menu.told(mission, info).filter(|_| mission != 0);
            Rc::new(Told::new(mission, &words.unwrap_or_default(), &Font::new()))
        });
        if let Some(n) = &mut self.network {
            (n.told, n.told_for) = (told, what);
        }
    }

    /// The campaign that all have kept the same everywhere, whatever is on the screen.
    pub(super) fn keep_together(&mut self) {
        let Some(s) = self.shared() else { return };
        let (hosted, hand, (seen, was), next) = (s.hosted, s.hand, s.seen, s.next);
        let (seat, playing) = (self.seat(), self.mission.is_some());
        // The mission gone to on the map, with its briefing or the team before one: the others
        // see which, before it is accepted. (Research is gone to from there, and come back from.)
        let mission = self.menu.game.mission;
        let gone_to = match self.menu.screen() {
            Screen::Brief | Screen::Team if hand != Some(Hand::Agents) => Some(mission),
            Screen::Research => None,
            _ => Some(0),
        };
        let Some(n) = &mut self.network else { return };
        let Some(p) = &mut n.party else { return };
        let out = !n.panel.open && !playing;
        p.client.busy(out);
        if let Some(mission) = gone_to.filter(|_| out) {
            p.client.looks(mission);
        }
        if hosted {
            self.take_in();
            self.wait_no_more();
            // (Another campaign may have been loaded, in which it cannot be gone to.)
            if next != 0 && !playing && !self.menu.game.can_choose(next) {
                self.next(0);
            }
            return self.share();
        }
        if hand.is_some() {
            self.hand_in();
        }
        let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) else {
            return;
        };
        let news = p.client.news;
        // (Who comes or goes changes whose the agents are, too.)
        if p.client.campaign.is_empty() || (news, seat) == (seen, was) {
            return;
        }
        let Some(game) = self.anew() else { return };
        let placed = game.placed();
        self.menu.seat = seat;
        if hand.is_some() && !self.menu.renew(game) {
            return;
        }
        if let Some(s) = self.shared_mut() {
            s.seen = (news, seat);
        }
        if let Some(p) = self.network.as_mut().and_then(|n| n.party.as_mut()) {
            p.placed = Some(placed);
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
            Act::Team => self.take_in_hand(Hand::Agents),
            _ if !hosted => self.take_in_hand(Hand::Mission),
            // To the campaign: its main menu, where one can be loaded or begun.
            _ => {
                n.panel.open = false;
                if self.start.take().is_some() {
                    self.back();
                }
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
        // (It is the owner's as it stood, and all set out from there in the same way.)
        let all = all.and_then(|mut game| match game.set_out_to(b.mission) {
            true => Ok(game),
            false => Err("there is no such mission"),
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
        self.menu.game.renew(game);
        if let Some(s) = self.shared_mut() {
            (s.along, s.hand) = (!s.hosted, None);
            (s.next, s.dealt) = (0, None);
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
            "Waiting for {}. {} again: do not wait.",
            slow.join(", "),
            if self.by_pad { "Back" } else { "Escape" }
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
