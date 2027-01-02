//! Playing with others, as the window sees it: the connection, and this
//! machine's own hub if it is the one the others come to; what the lobby has to show
//! of them, and what is said over the game's picture when one of them goes.

use super::together::list;
use std::time::{Duration, Instant};
use syn_engine::network::{Sent, Turn};
use syn_engine::together;
use syn_menu::{parcel, Seat};
use syn_mission::Others;
use syn_net::client::{Client, Status, Why};
use syn_net::door::{public, Door, Doorman};
use syn_net::hub::Offer;
use syn_net::hub::GRACE;
use syn_net::message::{Copies, Lobby, No, Played, Someone};
use syn_net::serve::Server;
use syn_net::{address, PORT};
use syn_shell::lobby::{self, Act, Row, View};

/// The missions made for it: GAME90 to GAME99, by numbers from 1 in the
/// original's list (0x5B520).
pub const FIRST: u16 = 90;
pub const MISSIONS: u16 = 10;

/// How long something is said.
const SAID: Duration = Duration::from_secs(5);
/// Turns not come for so long are spoken of.
const STILL: Duration = Duration::from_millis(1500);

/// This program's version.
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Party {
    // (In this order they go: the connection first, the hub after.)
    pub client: Client,
    server: Option<Server>,
    door: Option<Doorman>,
    addresses: Vec<std::net::IpAddr>,
    /// The places in the team of the campaign played together that somebody goes along in, once
    /// that is known.
    pub placed: Option<[bool; 4]>,
    /// The lobby as it was at the last look.
    before: Lobby,
    said: Option<(String, Instant)>,
    /// How many turns there were, and since when.
    turns: (usize, Instant),
}

impl Party {
    fn new(client: Client) -> Party {
        Party {
            client,
            server: None,
            door: None,
            addresses: Vec::new(),
            placed: None,
            before: Lobby::default(),
            said: None,
            turns: (0, Instant::now()),
        }
    }

    /// What is played is known once one is let in: it is in the lobby.
    pub fn join(to: &str, name: &str, copies: Copies) -> Party {
        Party::new(Client::join(to, VERSION, copies, name, 0))
    }

    /// This machine's is the hub.
    pub fn hosts(&self) -> bool {
        self.server.is_some()
    }

    /// `open`: to others than this machine's; the router is then asked to
    /// let them in.
    pub fn host(name: &str, played: Played, copies: Copies, open: bool) -> Result<Party, String> {
        let offer = Offer {
            version: VERSION.to_string(),
            played,
            data: copies.of(played.revolt).unwrap_or(0),
            // (A campaign's mission is yet to be chosen.)
            mission: if played.together { 0 } else { FIRST },
        };
        // (Somebody else may have the port: another game of this machine's.)
        let ports = if open { PORT..PORT + 10 } else { 0..1 };
        let mut why = String::new();
        for port in ports {
            match Server::start_at(offer.clone(), port, open) {
                Ok(server) => {
                    let to = format!("127.0.0.1:{}", server.port);
                    let client = Client::join(&to, VERSION, copies, name, server.token);
                    let mut party = Party::new(client);
                    if open {
                        party.door = Some(Doorman::ask(server.port));
                        party.addresses = address::own();
                    }
                    party.server = Some(server);
                    return Ok(party);
                }
                Err(e) => why = format!("No game can be hosted here: {e}."),
            }
        }
        Err(why)
    }

    /// What has come taken in. What went wrong, if that is the end of it.
    pub fn poll(&mut self) -> Option<String> {
        self.client.poll();
        self.notice();
        match &self.client.status {
            Status::Out(why) => Some(told(why)),
            _ => None,
        }
    }

    /// What there is to say of the others: who has gone, who is back.
    fn notice(&mut self) {
        let now = &self.client.lobby;
        if *now == self.before {
            return;
        }
        let of = |l: &Lobby, name: &str| l.people.iter().find(|p| p.name == name).cloned();
        let me = self.client.me().map(|p| p.name.clone());
        let mut said = None;
        if self.client.game.is_none() && !self.before.people.is_empty() {
            let gone = |p: &&Someone| of(now, &p.name).is_none();
            let came = |p: &&Someone| of(&self.before, &p.name).is_none();
            let left = self.before.people.iter().find(gone);
            said = left.map(|p| format!("{} has left.", p.name));
            let new = now.people.iter().find(came);
            said = new.map(|p| format!("{} has joined.", p.name)).or(said);
        }
        // (A mission somebody else has gone to on the map, out of the lobby: it is said here,
        // and to who is out of it too.)
        for p in &now.people {
            let was = of(&self.before, &p.name).map_or(0, |b| b.looks);
            let other = Some(&p.name) != me.as_ref() && p.looks != now.mission;
            if let Some(place) = parcel::place(p.looks).filter(|_| other && was != p.looks) {
                said = Some(format!("{} is looking at {place}.", p.name));
            }
        }
        let chosen = self.together() && self.before.mission != now.mission && now.mission != 0;
        if chosen && !now.on && !self.before.people.is_empty() {
            let place = parcel::place(now.mission).unwrap_or_default();
            said = Some(format!("The next mission is {place}."));
        }
        for was in &self.before.people {
            if Some(&was.name) == me.as_ref() || was.playing.is_none() {
                continue;
            }
            let name = &was.name;
            said = match of(now, name) {
                Some(p) if p.playing.is_none() => Some(format!("{name} has left.")),
                None => Some(format!("{name} has left.")),
                Some(p) if was.here && !p.here => Some(format!(
                    "{name}'s connection is gone. The place is kept for a minute."
                )),
                Some(p) if !was.here && p.here => Some(format!("{name} is back.")),
                _ => said,
            };
        }
        if let Some(words) = said {
            self.said = Some((words, Instant::now()));
        }
        self.before = now.clone();
    }

    /// Something said for a while.
    pub fn tell(&mut self, words: String) {
        self.said = Some((words, Instant::now()));
    }

    /// What there is to say between missions, with the lobby out of sight.
    pub fn news(&self) -> Option<String> {
        let (words, at) = self.said.as_ref()?;
        (at.elapsed() < SAID).then(|| words.clone())
    }

    /// A line over the picture of a mission.
    pub fn line(&mut self) -> Option<String> {
        if let Some(away) = self.client.away_for() {
            let left = GRACE.saturating_sub(away).as_secs();
            return Some(format!(
                "Your connection is gone. Trying to get back in\u{2026} {left}"
            ));
        }
        let come = self.client.game.as_ref().map_or(0, |g| g.turns.len());
        if come != self.turns.0 {
            self.turns = (come, Instant::now());
        }
        if self.turns.1.elapsed() > STILL {
            let whom = if come == 0 { "the others" } else { "the host" };
            return Some(format!("Waiting for {whom}\u{2026}"));
        }
        self.news()
    }

    /// A match begun from its first turn.
    pub fn begun(&mut self) {
        self.turns = (0, Instant::now());
        self.said = None;
    }

    /// A campaign is played together, not a match.
    fn together(&self) -> bool {
        self.client.lobby.played.together
    }

    /// How many are in the lobby.
    pub fn here(&self) -> usize {
        let people = &self.client.lobby.people;
        people.iter().filter(|p| p.here).count()
    }

    /// Who has yet to come back to the lobby.
    pub fn away(&self) -> Option<String> {
        // (This player knows it, and before the hub does.)
        let me = self.client.me()?;
        let people = self.client.lobby.people.iter();
        let away = people.filter(|p| p.busy && p.name != me.name);
        let away: Vec<&str> = away.map(|p| p.name.as_str()).collect();
        (!away.is_empty()).then(|| away.join(", "))
    }

    /// Of how many who would play if the mission began now this player is, and which.
    pub fn seat_of(&self, name: &str) -> Option<Seat> {
        // (The hub's own player is the first: `Hub::begin`.)
        let people = &self.client.lobby.people;
        let hosts = people.iter().filter(|p| p.host);
        let mut all = hosts.chain(people.iter().filter(|p| !p.host));
        Some((people.len(), all.position(|p| p.name == name)?))
    }

    /// Whose agents, by their places from 1, those of this team would then be this player's.
    pub fn agents_of(&self, name: &str, placed: [bool; 4]) -> Option<Vec<usize>> {
        let (players, n) = self.seat_of(name)?;
        let own = together::hands(placed, players, n);
        Some((0..4).filter(|&k| own[k]).map(|k| k + 1).collect())
    }

    /// Those agents in words, for the lobby.
    fn agents(&self, name: &str) -> Option<String> {
        let placed = self.placed.filter(|_| !self.client.lobby.on)?;
        let own = self.agents_of(name, placed)?;
        Some(match own[..] {
            [] => "no agent yet".to_string(),
            _ => list(&own),
        })
    }

    /// The lobby, once one is in. `colours` are the players', by their numbers.
    pub fn view(&self, colours: [u32; 8]) -> Option<View> {
        let now = &self.client.lobby;
        let me = self.client.me()?;
        let host = now.people.iter().find(|p| p.host);
        let host = host.map_or("The host", |p| p.name.as_str());
        let rows = now.people.iter().enumerate().map(|(n, p)| Row {
            name: p.name.clone(),
            // (The number a match begun now would give.)
            colour: colours[p.playing.map_or(n, usize::from) & 7],
            note: note(p, self.together(), self.agents(&p.name)),
            good: p.ready && p.here,
            me: p.name == me.name,
        });
        let (mode, game) = (lobby::mode(self.together()), lobby::game(now.played.revolt));
        Some(View::Lobby {
            title: match me.host {
                true => "You are hosting".to_string(),
                false => format!("You have joined {host}"),
            },
            what: format!("{mode}  \u{00B7}  {game}"),
            next: self.next(me, host),
            rows: rows.collect(),
            label: if self.together() { "Mission" } else { "Map" },
            mission: self.mission(),
            turns: me.host && !now.on && !self.together(),
            host: me.host && !now.on,
            buttons: self.buttons(me),
            addresses: self.ways_in(),
            brief: None,
        })
    }

    /// What is to be done now, or waited for.
    fn next(&self, me: &Someone, host: &str) -> String {
        let lobby = &self.client.lobby;
        let unchosen = self.together() && lobby.mission == 0;
        let others = lobby.people.iter().filter(|p| !p.host);
        if lobby.on {
            return "They are still playing. You are in the next one.".into();
        }
        if !me.host {
            return match (me.ready, unchosen) {
                (true, _) => format!("You are ready. {host} starts the game."),
                (false, _) if self.placed.is_some() => match unchosen {
                    true => "Choose a mission, you or anybody else, and equip your agents.".into(),
                    false => format!("Equip your agents, press Ready, and {host} starts."),
                },
                (false, true) => format!("{host} is choosing a mission. Press Ready."),
                (false, false) => format!("Press Ready, and {host} starts the game."),
            };
        }
        let slow: Vec<&str> = others
            .clone()
            .filter(|p| !p.ready)
            .map(|p| p.name.as_str())
            .collect();
        if let (false, Some(away)) = (unchosen, self.away()) {
            return format!("Not back in the lobby yet: {away}.");
        }
        match (others.count(), unchosen) {
            (0, true) => "Send a friend one of the addresses, and choose a mission.".into(),
            (0, false) => "Send your friends one of the addresses. Nobody is here yet.".into(),
            (_, true) => "Choose a mission, you or anybody else, and equip your agents.".into(),
            _ if slow.is_empty() => "Everybody is ready: press Begin.".into(),
            _ => format!("Waiting for {} to press Ready.", slow.join(", ")),
        }
    }

    fn mission(&self) -> String {
        let lobby = &self.client.lobby;
        match (self.together(), lobby.on, lobby.mission) {
            (false, _, n) => format!("Level {} of {MISSIONS}", n.wrapping_sub(FIRST - 1)),
            (true, true, _) => "Being played".to_string(),
            // (Somebody out of the lobby has one before them; whose row says who it is.)
            (true, false, 0) => match self.looking().and_then(parcel::place) {
                Some(place) => format!("{place} (not accepted yet)"),
                None => "Not chosen yet".to_string(),
            },
            (true, false, n) => parcel::place(n).unwrap_or_default(),
        }
    }

    /// The mission that is before those out of the lobby, if it is one and the same.
    fn looking(&self) -> Option<u16> {
        let people = self.client.lobby.people.iter();
        let mut all = people.filter(|p| p.busy && p.here && p.looks != 0);
        let one = all.next()?.looks;
        all.all(|p| p.looks == one).then_some(one)
    }

    /// The mission to be told of in the lobby: the one chosen, or the one looked at; 0: none.
    /// `None`: there is nothing to tell.
    pub(super) fn of_mission(&self) -> Option<u16> {
        let lobby = &self.client.lobby;
        let of = match lobby.mission {
            0 => self.looking().unwrap_or(0),
            n => n,
        };
        (self.together() && !lobby.on).then_some(of)
    }

    fn buttons(&self, me: &Someone) -> Vec<(Act, &'static str)> {
        let lobby = &self.client.lobby;
        let ready = match me.ready {
            false => (Act::Ready, "Ready"),
            true => (Act::Ready, "Not ready yet"),
        };
        let begin = (Act::Begin, "Begin");
        let choose = match lobby.mission {
            0 => (Act::Choose, "Choose mission"),
            _ => (Act::Choose, "Change mission"),
        };
        let team = (Act::Team, "Your agents");
        let (stop, leave) = ((Act::Leave, "Stop hosting"), (Act::Leave, "Leave"));
        match (self.together(), me.host) {
            (false, true) if lobby.on => vec![(Act::Team, "Your team"), stop],
            (false, true) => vec![begin, (Act::Team, "Your team"), stop],
            (false, false) => vec![ready, (Act::Team, "Your team"), leave],
            (true, true) if self.placed.is_none() => vec![choose, stop],
            (true, true) if lobby.mission == 0 => vec![choose, team, stop],
            (true, true) => vec![begin, choose, team, stop],
            (true, false) if self.placed.is_some() && !lobby.on => {
                vec![ready, choose, team, leave]
            }
            (true, false) => vec![ready, leave],
        }
    }

    /// Where the others are to come, for who hosts.
    fn ways_in(&self) -> Vec<(String, String)> {
        let (Some(server), Some(door)) = (&self.server, &self.door) else {
            return Vec::new();
        };
        let port = server.port;
        let with_port = |ip: std::net::IpAddr| match (port, ip) {
            (PORT, ip) => ip.to_string(),
            (_, ip) => std::net::SocketAddr::new(ip, port).to_string(),
        };
        let internet = match door.door() {
            Door::Asking => "Asking your router to let them in\u{2026}".to_string(),
            Door::Open(at) => with_port(at.ip()),
            Door::Behind(_) => "Not by IPv4: another router is before yours.".to_string(),
            Door::Shut => format!("Open TCP port {port} on your router by hand."),
        };
        let mut all = vec![(internet, "Over the internet".to_string())];
        for ip in &self.addresses {
            match ip {
                ip if ip.is_ipv4() => all.push((with_port(*ip), "On your network".to_string())),
                ip if public(*ip) => all.push((with_port(*ip), "Over IPv6".to_string())),
                _ => {}
            }
        }
        all
    }

    /// Another mission, for who hosts.
    pub fn turn_mission(&mut self, by: isize) {
        let now = self.client.lobby.mission.saturating_sub(FIRST) as isize;
        let to = (now + by).rem_euclid(MISSIONS as isize) as u16;
        self.client.mission(FIRST + to);
    }
}

#[cfg(test)]
impl Party {
    pub fn port(&self) -> Option<u16> {
        Some(self.server.as_ref()?.port)
    }
}

impl Drop for Party {
    /// The others are told at once, not after a minute.
    fn drop(&mut self) {
        if self.client.game.is_some() {
            self.client.leave();
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

fn note(p: &Someone, together: bool, agents: Option<String>) -> String {
    // (Out of the lobby, and gone to a mission on the map: which.)
    let looks = Some(p.looks).filter(|&n| p.busy && n != 0);
    let looks = looks.and_then(parcel::place);
    let stands = match p {
        p if !p.here => "connection gone".to_string(),
        p if p.playing.is_some() && together => "in the mission".to_string(),
        p if p.playing.is_some() => "in the match".to_string(),
        p if p.busy => match &looks {
            Some(place) => format!("looking at {place}"),
            None => "getting ready".to_string(),
        },
        p if p.host => "hosting".to_string(),
        p if p.ready => "ready".to_string(),
        _ => "not ready".to_string(),
    };
    // (There is no room for all of it: who looks at a mission is without the ping.)
    let ping = !p.host && p.ping != 0 && p.here && looks.is_none();
    let ping = ping.then(|| format!("{} ms", p.ping));
    let all = [ping, agents, Some(stands)];
    all.into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  \u{00B7}  ")
}

fn told(why: &Why) -> String {
    match why {
        Why::NotReached(words) => words.clone(),
        Why::Lost => "The connection is gone.".into(),
        Why::Refused(no) => match no {
            No::Full => "There is no place left there.".into(),
            // (Two builds on the way to a version have the same number.)
            No::Version(v) if v == VERSION => {
                "Their Open Syndicate is another build than this one: get the same.".into()
            }
            No::Version(v) => format!(
                "That is version {v} of Open Syndicate, and this is {}.",
                VERSION
            ),
            No::Without { revolt } => {
                format!("They play {}, which you do not have.", lobby::game(*revolt))
            }
            No::Data => "Their copy of the game has other missions than yours.".into(),
            No::Astray => {
                "Your mission would not stay the same as the others'. Please report it.".into()
            }
            No::Garbled => "That is not a game of Open Syndicate.".into(),
            No::Closed => "The host has closed the game.".into(),
        },
    }
}

/// A player's end of the match for the mission's loop.
pub struct End<'a>(pub &'a mut Client);

impl Others for End<'_> {
    fn come(&self) -> usize {
        self.0.game.as_ref().map_or(0, |g| g.turns.len())
    }
    fn turn(&self, n: usize) -> Turn {
        let turns = self.0.game.as_ref().map(|g| &g.turns);
        turns.and_then(|t| t.get(n)).cloned().unwrap_or_default()
    }
    fn give(&mut self, order: Sent) {
        self.0.order(order);
    }
    fn played(&mut self, turns: usize, digest: u32) {
        self.0.played(turns as u32, digest);
    }
}
