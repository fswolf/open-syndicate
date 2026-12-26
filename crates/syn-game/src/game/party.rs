//! Playing with others, as the window sees it: the connection, and this
//! machine's own hub if it is the one the others come to; what the lobby has to show
//! of them, and what is said over the game's picture when one of them goes.

use std::time::{Duration, Instant};
use syn_engine::network::{Company, Sent, Turn};
use syn_menu::parcel;
use syn_mission::Others;
use syn_net::client::{Client, Status, Why};
use syn_net::door::{public, Door, Doorman};
use syn_net::hub::GRACE;
use syn_net::message::{Build, Lobby, No, Someone};
use syn_net::serve::Server;
use syn_net::{address, PORT, PROTOCOL};
use syn_shell::lobby::{Act, Row, View};

/// The missions made for it: GAME90 to GAME99, by numbers from 1 in the
/// original's list (0x5B520).
pub const FIRST: u16 = 90;
pub const MISSIONS: u16 = 10;

/// How long something is said.
const SAID: Duration = Duration::from_secs(5);
/// Turns not come for so long are spoken of.
const STILL: Duration = Duration::from_millis(1500);

/// Who this is for the hub: the game, and whether it is a campaign that is to be
/// played together.
#[derive(Clone, Copy)]
pub struct Kind {
    pub revolt: bool,
    pub together: bool,
    pub data: u64,
}

pub struct Party {
    /// A campaign is played together, not a match.
    together: bool,
    // (In this order they go: the connection first, the hub after.)
    pub client: Client,
    server: Option<Server>,
    door: Option<Doorman>,
    addresses: Vec<std::net::IpAddr>,
    /// The lobby as it was at the last look.
    before: Lobby,
    said: Option<(String, Instant)>,
    /// How many turns there were, and since when.
    turns: (usize, Instant),
}

fn build(kind: Kind) -> Build {
    let Kind {
        revolt,
        together,
        data,
    } = kind;
    Build {
        protocol: PROTOCOL,
        version: env!("CARGO_PKG_VERSION").to_string(),
        revolt,
        together,
        data,
    }
}

impl Party {
    fn new(client: Client, together: bool) -> Party {
        Party {
            together,
            client,
            server: None,
            door: None,
            addresses: Vec::new(),
            before: Lobby::default(),
            said: None,
            turns: (0, Instant::now()),
        }
    }

    pub fn join(to: &str, name: &str, company: Company, kind: Kind) -> Party {
        let client = Client::join(to, build(kind), name, company, 0);
        Party::new(client, kind.together)
    }

    /// This machine's is the hub.
    pub fn hosts(&self) -> bool {
        self.server.is_some()
    }

    /// `open`: to others than this machine's; the router is then asked to
    /// let them in.
    pub fn host(name: &str, company: Company, kind: Kind, open: bool) -> Result<Party, String> {
        let me = build(kind);
        // (A campaign's mission is yet to be chosen.)
        let first = if kind.together { 0 } else { FIRST };
        // (Somebody else may have the port: another game of this machine's.)
        let ports = if open { PORT..PORT + 10 } else { 0..1 };
        let mut why = String::new();
        for port in ports {
            match Server::start_at(me.clone(), first, port, open) {
                Ok(server) => {
                    let to = format!("127.0.0.1:{}", server.port);
                    let client = Client::join(&to, me, name, company, server.token);
                    let mut party = Party::new(client, kind.together);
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

    /// `colours` are the players', by their numbers.
    pub fn view(&self, colours: [u32; 8]) -> View {
        let lobby = &self.client.lobby;
        let Some(me) = self.client.me() else {
            return View::Find { busy: true };
        };
        let rows = lobby.people.iter().enumerate().map(|(n, p)| Row {
            name: p.name.clone(),
            // (The number a match begun now would give.)
            colour: colours[p.playing.map_or(n, usize::from) & 7],
            note: note(p, self.together),
            good: p.ready && p.here,
            me: p.name == me.name,
        });
        View::Lobby {
            rows: rows.collect(),
            what: if self.together { "Mission" } else { "Map" },
            mission: self.mission(me.host),
            turns: me.host && !lobby.on && !self.together,
            host: me.host && !lobby.on,
            buttons: self.buttons(me),
            addresses: self.ways_in(),
        }
    }

    fn mission(&self, host: bool) -> String {
        let lobby = &self.client.lobby;
        match (self.together, lobby.on, lobby.mission) {
            (false, true, _) => "A match is on. You are in the next one.".to_string(),
            (true, true, _) => "One is on. You are in the next one.".to_string(),
            (false, false, n) => format!("Level {} of {MISSIONS}", n.wrapping_sub(FIRST - 1)),
            (true, false, 0) if host => "Not chosen yet".to_string(),
            (true, false, 0) => "The host is choosing one".to_string(),
            (true, false, n) => parcel::place(n).unwrap_or_default(),
        }
    }

    fn buttons(&self, me: &Someone) -> Vec<(Act, &'static str)> {
        let leave = (Act::Leave, "Leave");
        let ready = match me.ready {
            false => (Act::Ready, "Ready"),
            true => (Act::Ready, "Not ready yet"),
        };
        let begin = (Act::Begin, "Begin");
        match (self.together, me.host) {
            (false, true) => vec![begin, (Act::Team, "Your team"), leave],
            (false, false) => vec![ready, (Act::Team, "Your team"), leave],
            (true, true) if self.client.lobby.mission == 0 => {
                vec![(Act::Team, "Choose a mission"), leave]
            }
            (true, true) => vec![begin, (Act::Team, "Your team"), leave],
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

fn note(p: &Someone, together: bool) -> String {
    let stands = match p {
        p if !p.here => "connection gone",
        p if p.playing.is_some() && together => "in the mission",
        p if p.playing.is_some() => "in the match",
        p if p.host => "hosting",
        p if p.ready => "ready",
        _ => "not ready",
    };
    match p.host || p.ping == 0 || !p.here {
        true => stands.to_string(),
        false => format!("{} ms  \u{00B7}  {stands}", p.ping),
    }
}

fn told(why: &Why) -> String {
    match why {
        Why::NotReached(words) => words.clone(),
        Why::Lost => "The connection is gone.".into(),
        Why::Refused(no) => match no {
            No::Full => "There is no place left there.".into(),
            // (Two builds on the way to a version have the same number.)
            No::Version(v) if v == env!("CARGO_PKG_VERSION") => {
                "Their Open Syndicate is another build than this one: get the same.".into()
            }
            No::Version(v) => format!(
                "That is version {v} of Open Syndicate, and this is {}.",
                env!("CARGO_PKG_VERSION")
            ),
            No::Campaign { revolt: true } => {
                "They play American Revolt: choose it when Open Syndicate starts.".into()
            }
            No::Campaign { revolt: false } => {
                "They play Syndicate: choose it when Open Syndicate starts.".into()
            }
            No::Together(true) => {
                "They play a campaign together: join from F12, Game, Co-op.".into()
            }
            No::Together(false) => {
                "They fight each other: join from F12, Game, Multiplayer.".into()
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
