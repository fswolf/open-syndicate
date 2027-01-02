//! What the hub does, without a socket or a clock in it: messages and the time
//! go in, messages come out.

use crate::message::{fit, Begin, Down, Hello, Lobby, No, Played, Someone, Up, EVENTS};
use crate::patch::mend;
use crate::TURN;
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;
use syn_engine::ahead::fair;
use syn_engine::network::{Company, Event, Sent, Turn, PLAYERS};
use syn_engine::together;

/// A connection, by a number never given twice.
pub type Peer = u64;

/// How long somebody whose connection is gone may come back.
pub const GRACE: Duration = Duration::from_secs(60);
/// How long a match waits for a machine that has yet to load the mission.
const LOADING: Duration = Duration::from_secs(20);
/// How long somebody new may take to say with what agents.
const SAYING: Duration = Duration::from_secs(2);
const PING: Duration = Duration::from_secs(2);
/// Nothing heard for this long: the connection is gone.
const SILENCE: Duration = Duration::from_secs(12);
/// Orders kept for the turns to come, a player. (A hand makes one a pass.)
const QUEUE: usize = 32;
/// A turn's digests are looked at when all have come, or this many turns on.
const LATE: u32 = 600;
/// How often in a match a machine is told to play it again.
const PATIENCE: u8 = 3;

struct Person {
    name: String,
    token: u64,
    peer: Option<Peer>,
    /// Its agents; none until they have come.
    company: Option<Company>,
    ready: bool,
    /// Out of the lobby, with the agents.
    busy: bool,
    /// The mission gone to there.
    looks: u16,
    /// The number of the last of this player's doings that is in the campaign.
    dealt: u32,
    ping: u16,
    heard: Duration,
    /// Since when the connection is gone.
    gone: Option<Duration>,
    /// In the match on: the number played with.
    playing: Option<usize>,
    loaded: bool,
    waiting: VecDeque<Sent>,
    astray: u8,
}

struct Match {
    /// When it was begun, and how many turns are over.
    since: Duration,
    /// When the next turn ends; `None` until all have the mission loaded.
    next: Option<Duration>,
    begin: Begin,
    turns: Vec<Turn>,
    /// Who has left since the last turn.
    left: Vec<u8>,
    digests: BTreeMap<u32, [Option<u32>; PLAYERS]>,
}

/// What a hub is made for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The program's version: all have to have it.
    pub version: String,
    pub played: Played,
    /// The number of the hub's own copy of the game that is played.
    pub data: u64,
    /// The mission chosen at first; 0: none.
    pub mission: u16,
}

pub struct Hub {
    offer: Offer,
    /// Who shows this is the hub's own player.
    host_token: u64,
    people: Vec<Person>,
    mission: u16,
    /// The campaign it is of, if it is played together, as its owner has it now.
    campaign: Vec<u8>,
    playing: Option<Match>,
    /// The hub's player wants to begin, since when.
    begins: Option<Duration>,
    games: u32,
    pinged: Duration,
    /// Makes tokens; begun from something nobody can guess.
    seed: u64,
    out: Vec<(Peer, Down)>,
    /// Connections to be closed once what is for them is sent.
    closing: Vec<Peer>,
}

impl Hub {
    pub fn new(offer: Offer, seed: u64) -> Hub {
        let mut hub = Hub {
            mission: offer.mission,
            offer,
            host_token: 0,
            people: Vec::new(),
            campaign: Vec::new(),
            playing: None,
            begins: None,
            games: 0,
            pinged: Duration::ZERO,
            seed: seed | 1,
            out: Vec::new(),
            closing: Vec::new(),
        };
        hub.host_token = hub.token();
        hub
    }

    /// For the hub's own player's first hello.
    pub fn host_token(&self) -> u64 {
        self.host_token
    }

    fn token(&mut self) -> u64 {
        // splitmix64
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) | 1
    }

    /// What is to be sent, and who is then to be hung up on.
    pub fn take(&mut self) -> (Vec<(Peer, Down)>, Vec<Peer>) {
        (
            std::mem::take(&mut self.out),
            std::mem::take(&mut self.closing),
        )
    }

    fn refuse(&mut self, peer: Peer, no: No) {
        self.out.push((peer, Down::No(no)));
        self.closing.push(peer);
    }

    fn lobby(&self) -> Lobby {
        let someone = |p: &Person| Someone {
            name: p.name.clone(),
            host: p.token == self.host_token,
            ready: p.ready,
            busy: p.busy,
            looks: p.looks,
            here: p.peer.is_some(),
            playing: p.playing.map(|n| n as u8),
            ping: p.ping,
        };
        Lobby {
            played: self.offer.played,
            people: self.people.iter().map(someone).collect(),
            mission: self.mission,
            on: self.playing.is_some(),
        }
    }

    fn tell_lobby(&mut self) {
        let lobby = self.lobby();
        for peer in self.people.iter().filter_map(|p| p.peer) {
            self.out.push((peer, Down::Lobby(lobby.clone())));
        }
    }

    fn who(&self, peer: Peer) -> Option<usize> {
        self.people.iter().position(|p| p.peer == Some(peer))
    }

    /// Bytes that came over a connection.
    pub fn heard(&mut self, peer: Peer, bytes: &[u8], now: Duration) {
        let up = match Up::read(bytes) {
            Ok(up) => up,
            Err(other) => {
                let no = match other {
                    Some(_) => No::Version(self.offer.version.clone()),
                    None => No::Garbled,
                };
                self.refuse(peer, no);
                return self.gone(peer, now);
            }
        };
        let Some(n) = self.who(peer) else {
            return match up {
                Up::Hello(h) => self.hello(peer, *h, now),
                _ => self.refuse(peer, No::Garbled),
            };
        };
        self.people[n].heard = now;
        let host = self.people[n].token == self.host_token;
        let game = self.games;
        match up {
            Up::Hello(_) => {
                self.refuse(peer, No::Garbled);
                self.gone(peer, now);
            }
            Up::Company(c) => self.people[n].company = Some(*c),
            Up::Ready(ready) => {
                self.people[n].ready = ready;
                self.tell_lobby();
            }
            Up::Mission(m) if host && self.playing.is_none() => {
                self.mission = m;
                self.tell_lobby();
            }
            // (A mission that is on has its own.)
            Up::Campaign(campaign) if host => {
                self.campaign = campaign;
                (0..self.people.len()).for_each(|n| self.tell_campaign(n));
            }
            Up::Change { patch, dealt } if host => self.change(patch, dealt),
            Up::Deals { number, deals } if !host && self.offer.played.together => {
                let name = self.people[n].name.clone();
                let host = self.people.iter().find(|p| p.token == self.host_token);
                if let Some(peer) = host.and_then(|p| p.peer) {
                    self.out.push((
                        peer,
                        Down::Deals {
                            name,
                            number,
                            deals,
                        },
                    ));
                }
            }
            // (With the agents one has still something to do.)
            Up::Busy(busy) if self.offer.played.together => {
                let p = &mut self.people[n];
                (p.busy, p.ready) = (busy, p.ready && !busy);
                p.looks = if busy { p.looks } else { 0 };
                self.tell_lobby();
            }
            // (And which mission one has gone to there.)
            Up::Looks(mission) if self.offer.played.together => {
                let p = &mut self.people[n];
                let looks = if p.busy { mission } else { 0 };
                if std::mem::replace(&mut p.looks, looks) != looks {
                    self.tell_lobby();
                }
            }
            Up::Begin if host && self.playing.is_none() => {
                self.begins = Some(now);
                self.begin(now);
            }
            Up::Mission(_) | Up::Begin | Up::Busy(_) | Up::Looks(_) => {}
            Up::Campaign(_) | Up::Change { .. } | Up::Deals { .. } => {}
            Up::Played {
                game: g,
                turns,
                digest,
            } if g == game => self.played(n, turns, digest),
            Up::Orders { game: g, orders } if g == game => {
                let p = &mut self.people[n];
                if p.playing.is_some() {
                    let together = self.offer.played.together;
                    p.waiting
                        .extend(orders.into_iter().filter(|s| fair(s, together)));
                    // (The oldest go: somebody holds a button down.)
                    let over = p.waiting.len().saturating_sub(QUEUE);
                    p.waiting.drain(..over);
                }
            }
            Up::Leave { game: g } if g == game => {
                self.leave(n);
                self.tell_lobby();
            }
            Up::Played { .. } | Up::Orders { .. } | Up::Leave { .. } => {}
            Up::Pong(at) => {
                let took = now.as_millis() as u64;
                self.people[n].ping = took.saturating_sub(at).min(9999) as u16;
            }
        }
    }

    fn hello(&mut self, peer: Peer, h: Hello, now: Duration) {
        let Offer {
            version, played, ..
        } = &self.offer;
        let Played { revolt, together } = *played;
        let no = match h.copies.of(revolt) {
            _ if h.version != *version => Some(No::Version(version.clone())),
            None => Some(No::Without { revolt }),
            Some(data) if data != self.offer.data => Some(No::Data),
            Some(_) => None,
        };
        if let Some(no) = no {
            return self.refuse(peer, no);
        }
        // Back again: by the token; or, the program having been started anew, by
        // the name of somebody whose connection is gone.
        let known = self
            .people
            .iter()
            .position(|p| h.token != 0 && p.token == h.token);
        let named = || {
            let gone = |p: &Person| p.peer.is_none() && p.token != self.host_token;
            self.people.iter().position(|p| gone(p) && p.name == h.name)
        };
        let (n, have) = match known.map(|n| (n, h.have)).or_else(|| Some((named()?, 0))) {
            Some((n, have)) => {
                if let Some(old) = self.people[n].peer {
                    self.closing.push(old);
                }
                (n, have)
            }
            None => {
                let most = match together {
                    true => together::PLAYERS,
                    false => PLAYERS,
                };
                if self.people.len() >= most {
                    return self.refuse(peer, No::Full);
                }
                let host = h.token == self.host_token;
                let token = if host { h.token } else { self.token() };
                self.people.push(Person {
                    name: self.a_name(&h.name),
                    token,
                    peer: None,
                    company: None,
                    ready: false,
                    busy: false,
                    looks: 0,
                    dealt: 0,
                    ping: 0,
                    heard: now,
                    gone: None,
                    playing: None,
                    loaded: false,
                    waiting: VecDeque::new(),
                    astray: 0,
                });
                (self.people.len() - 1, 0)
            }
        };
        let p = &mut self.people[n];
        (p.peer, p.gone, p.heard) = (Some(peer), None, now);
        let (token, name) = (p.token, p.name.clone());
        let lobby = self.lobby();
        self.out.push((peer, Down::Welcome { token, name, lobby }));
        self.tell_campaign(n);
        self.tell_lobby();
        if self.people[n].playing.is_some() {
            self.catch_up(n, have);
        }
    }

    /// The campaign that is played together, to one of the others.
    fn tell_campaign(&mut self, n: usize) {
        let p = &self.people[n];
        if let Some(peer) = p.peer.filter(|_| p.token != self.host_token) {
            if !self.campaign.is_empty() {
                let (campaign, dealt) = (self.campaign.clone(), p.dealt);
                self.out.push((peer, Down::Campaign { campaign, dealt }));
            }
        }
    }

    /// What has changed in the campaign, by whose doings if by somebody's; and all are told.
    fn change(&mut self, patch: Vec<u8>, dealt: Option<(String, u32)>) {
        if mend(&mut self.campaign, &patch).is_err() {
            return;
        }
        if let Some((name, number)) = dealt {
            if let Some(p) = self.people.iter_mut().find(|p| p.name == name) {
                p.dealt = number;
            }
        }
        for p in self.people.iter().filter(|p| p.token != self.host_token) {
            if let Some(peer) = p.peer {
                let (patch, dealt) = (patch.clone(), p.dealt);
                self.out.push((peer, Down::Change { patch, dealt }));
            }
        }
    }

    /// The name asked for, or it with a number if somebody has it.
    fn a_name(&self, asked: &str) -> String {
        let asked: String = asked.trim().chars().take(16).collect();
        let asked = match asked.is_empty() {
            true => "Player".to_string(),
            false => asked,
        };
        let taken = |name: &str| self.people.iter().any(|p| p.name == name);
        if !taken(&asked) {
            return asked;
        }
        let mut tries = (2..).map(|n| format!("{asked} {n}"));
        tries.find(|t| !taken(t)).expect("eight are not all names")
    }

    /// The match, for somebody who has the first `have` turns of it: if none, from its
    /// beginning.
    fn catch_up(&mut self, n: usize, have: u32) {
        let (Some(m), Some(peer)) = (&self.playing, self.people[n].peer) else {
            return;
        };
        let have = match have as usize {
            h if h <= m.turns.len() => h,
            _ => 0,
        };
        if have == 0 {
            let begin = Begin {
                you: self.people[n].playing.unwrap_or(0) as u8,
                ..m.begin.clone()
            };
            self.out.push((peer, Down::Begin(Box::new(begin))));
        }
        let mut first = have;
        while first < m.turns.len() {
            let some = fit(&m.turns[first..]);
            let turns = m.turns[first..first + some].to_vec();
            let game = m.begin.game;
            self.out.push((
                peer,
                Down::Turns {
                    game,
                    first: first as u32,
                    turns,
                },
            ));
            first += some;
        }
    }

    /// All who are here, by their order in the lobby. (Who wants to is to see to it
    /// that they are ready: the hub's player can begin without somebody.) Between a campaign's
    /// missions all have to be back in it.
    ///
    /// Somebody let in this very moment has yet to say with what agents, and is waited for;
    /// who does not say it is no player.
    fn begin(&mut self, now: Duration) {
        let Some(since) = self.begins else { return };
        let unsaid = |p: &Person| p.company.is_none();
        let mute = self.people.iter().filter(|p| unsaid(p));
        let mute: Vec<Peer> = mute.filter_map(|p| p.peer).collect();
        if !mute.is_empty() && now.saturating_sub(since) < SAYING {
            return;
        }
        self.begins = None;
        for peer in mute {
            self.refuse(peer, No::Garbled);
            self.gone(peer, now);
        }
        let away = |p: &Person| p.busy && p.peer.is_some();
        let unchosen = self.campaign.is_empty() || self.mission == 0;
        if self.offer.played.together && (unchosen || self.people.iter().any(away)) {
            return;
        }
        self.people.retain(|p| p.peer.is_some());
        // (Player 0 is whose campaign it is.)
        let host = self.host_token;
        self.people.sort_by_key(|p| p.token != host);
        self.games += 1;
        let begin = Begin {
            game: self.games,
            mission: self.mission,
            you: 0,
            names: self.people.iter().map(|p| p.name.clone()).collect(),
            companies: self
                .people
                .iter()
                .filter_map(|p| p.company.clone())
                .collect(),
            campaign: self.campaign.clone(),
        };
        if self.offer.played.together {
            // The campaign goes on from this mission: the next is yet to be chosen.
            self.mission = 0;
        }
        for (n, p) in self.people.iter_mut().enumerate() {
            (p.playing, p.loaded, p.ready, p.astray) = (Some(n), false, false, 0);
            (p.busy, p.looks) = (false, 0);
            p.waiting.clear();
        }
        self.playing = Some(Match {
            since: now,
            next: None,
            begin,
            turns: Vec::new(),
            left: Vec::new(),
            digests: BTreeMap::new(),
        });
        (0..self.people.len()).for_each(|n| self.catch_up(n, 0));
        self.tell_lobby();
    }

    fn played(&mut self, n: usize, turns: u32, digest: u32) {
        let Some(number) = self.people[n].playing else {
            return;
        };
        self.people[n].loaded = true;
        if let Some(m) = &mut self.playing {
            if turns as usize <= m.turns.len() {
                m.digests.entry(turns).or_default()[number] = Some(digest);
            }
        }
        self.compare();
    }

    /// The digests of the turns that all have played: who has another than
    /// most is told to play the match again. With as many on either side the
    /// hub's player is right, or else who has the lowest number.
    fn compare(&mut self) {
        let Some(m) = &mut self.playing else { return };
        let done = m.turns.len() as u32;
        let mut wrong = Vec::new();
        while let Some((&turn, d)) = m.digests.first_key_value() {
            let due = |p: &Person| p.peer.is_some() && p.playing.is_some_and(|k| d[k].is_none());
            if self.people.iter().any(due) && turn + LATE > done {
                break;
            }
            let votes = |v: u32| d.iter().flatten().filter(|&&o| o == v).count();
            let host = self.people.iter().find(|p| p.token == self.host_token);
            let first = host.and_then(|p| d[p.playing?]);
            let candidates = first.into_iter().chain(d.iter().copied().flatten());
            let right = favourite(candidates, votes);
            for (k, v) in d.iter().enumerate() {
                if v.is_some() && *v != right && !wrong.contains(&k) {
                    wrong.push(k);
                }
            }
            m.digests.remove(&turn);
        }
        let game = m.begin.game;
        for number in wrong {
            for m in self.playing.iter_mut().flat_map(|m| m.digests.values_mut()) {
                m[number] = None;
            }
            let Some(n) = self.people.iter().position(|p| p.playing == Some(number)) else {
                continue;
            };
            self.people[n].astray += 1;
            let Some(peer) = self.people[n].peer else {
                continue;
            };
            if self.people[n].astray > PATIENCE {
                self.refuse(peer, No::Astray);
                self.leave(n);
                self.people.remove(n);
                self.tell_lobby();
            } else {
                self.out.push((peer, Down::Astray { game }));
            }
        }
    }

    /// Out of the match.
    fn leave(&mut self, n: usize) {
        let p = &mut self.people[n];
        p.waiting.clear();
        if let (Some(number), Some(m)) = (p.playing.take(), &mut self.playing) {
            m.left.push(number as u8);
        }
        // A campaign's mission ends for all in the same turn, and then its owner
        // leaves: those behind have all its turns, and nobody is waited for.
        if self.offer.played.together && self.people[n].token == self.host_token {
            self.people.iter_mut().for_each(|p| p.playing = None);
        }
        if self.people.iter().all(|p| p.playing.is_none()) {
            self.playing = None;
        }
    }

    /// A connection is no more.
    pub fn gone(&mut self, peer: Peer, now: Duration) {
        let Some(n) = self.who(peer) else { return };
        (self.people[n].peer, self.people[n].gone) = (None, Some(now));
        if self.people[n].playing.is_none() {
            self.people.remove(n);
        }
        self.tell_lobby();
    }

    /// When `tick` wants to be called next.
    pub fn due(&self, now: Duration) -> Duration {
        let turn = self.playing.as_ref().and_then(|m| m.next);
        let soon = now + Duration::from_millis(50);
        turn.map_or(soon, |t| t.min(soon))
    }

    pub fn tick(&mut self, now: Duration) {
        if now.saturating_sub(self.pinged) >= PING {
            self.pinged = now;
            let at = now.as_millis() as u64;
            let peers: Vec<Peer> = self.people.iter().filter_map(|p| p.peer).collect();
            self.out
                .extend(peers.into_iter().map(|p| (p, Down::Ping(at))));
            self.tell_lobby();
        }
        let silent = |p: &Person| now.saturating_sub(p.heard) >= SILENCE;
        let quiet: Vec<Peer> = self
            .people
            .iter()
            .filter(|p| silent(p))
            .filter_map(|p| p.peer)
            .collect();
        for peer in quiet {
            self.closing.push(peer);
            self.gone(peer, now);
        }
        let over = |p: &Person| p.gone.is_some_and(|g| now.saturating_sub(g) >= GRACE);
        while let Some(n) = self.people.iter().position(over) {
            self.leave(n);
            self.people.remove(n);
            self.tell_lobby();
        }
        self.begin(now);
        self.turns(now);
    }

    /// The turns that are over by now.
    fn turns(&mut self, now: Duration) {
        let Some(m) = &mut self.playing else { return };
        if m.next.is_none() {
            let mut in_it = self.people.iter().filter(|p| p.playing.is_some());
            let all = in_it.all(|p| p.loaded || p.peer.is_none());
            if !all && now.saturating_sub(m.since) < LOADING {
                return;
            }
            m.next = Some(now);
        }
        while let Some(next) = m.next.filter(|&n| n <= now) {
            // (This machine stood still a while: the time is not made up for.)
            m.next = Some(match now - next > 10 * TURN {
                true => now + TURN,
                false => next + TURN,
            });
            let mut turn: Turn = m.left.drain(..).map(Event::Left).collect();
            for p in &mut self.people {
                let Some(number) = p.playing else { continue };
                // What a slow connection brings at once is given at once.
                while turn.len() < EVENTS - PLAYERS {
                    let Some(s) = p.waiting.pop_front() else {
                        break;
                    };
                    turn.push(Event::Order(number as u8, s));
                }
            }
            let first = m.turns.len() as u32;
            m.turns.push(turn.clone());
            let peers = self.people.iter().filter(|p| p.playing.is_some());
            for peer in peers.filter_map(|p| p.peer) {
                self.out.push((
                    peer,
                    Down::Turns {
                        game: m.begin.game,
                        first,
                        turns: vec![turn.clone()],
                    },
                ));
            }
        }
    }

    /// The hub is closed: everybody is told.
    pub fn close(&mut self) {
        let peers: Vec<Peer> = self.people.iter().filter_map(|p| p.peer).collect();
        peers.into_iter().for_each(|p| self.refuse(p, No::Closed));
    }
}

/// The first of those that the most are for.
fn favourite(all: impl Iterator<Item = u32>, votes: impl Fn(u32) -> usize) -> Option<u32> {
    let mut best: Option<(usize, u32)> = None;
    for v in all {
        let n = votes(v);
        if best.is_none_or(|b| n > b.0) {
            best = Some((n, v));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
