//! A player's end: the connection to the hub, the lobby as the hub tells it, and the
//! match with all its turns. `poll` is called whenever there is time; nothing
//! here waits.

use crate::address;
use crate::hub::GRACE;
use crate::message::{Begin, Copies, Down, Hello, Lobby, No, Someone, Up};
use crate::patch::{mend, patch};
use crate::{wire, PROTOCOL};
use std::collections::VecDeque;
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
use syn_engine::network::{Company, Sent, Turn};

/// How long an address is tried for.
const TRY: Duration = Duration::from_secs(6);
/// Between two tries to come back into a match.
const AGAIN: Duration = Duration::from_secs(2);
/// Nothing from the hub for this long: the connection is gone.
const SILENCE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// On the way in.
    Joining,
    In,
    /// The connection is gone, in a match; it is being tried again.
    Away,
    /// It is over, and why.
    Out(Why),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Not found, or nobody there: in words.
    NotReached(String),
    Refused(No),
    /// The connection is gone.
    Lost,
}

/// The match on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub begin: Begin,
    /// All its turns so far.
    pub turns: Vec<Turn>,
    /// The mission here is not what the others' is: it is to be begun again.
    pub astray: bool,
}

/// What another player has done to this one's campaign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deals {
    pub name: String,
    pub number: u32,
    pub deals: Vec<u8>,
}

enum Net {
    /// The connection is there, to be written to; or is not to be had.
    Up(TcpStream),
    Failed(String),
    Heard(Down),
    Gone,
}

pub struct Client {
    to: String,
    hello: Hello,
    /// The agents to play with, once they have been said.
    company: Option<Company>,
    pub status: Status,
    pub lobby: Lobby,
    pub game: Option<Game>,
    /// The connection of now: what comes of it, and where to put what goes. (An
    /// older one's threads find nobody listening, and end.)
    from: Receiver<Net>,
    say: Option<Sender<Up>>,
    stream: Option<TcpStream>,
    last_heard: Instant,
    /// Since when the connection is gone, and when it is tried again.
    away: Option<(Instant, Option<Instant>)>,
    /// The campaign that is played together, as its owner has it now (nothing: not known yet),
    /// and how often it has been new.
    pub campaign: Vec<u8>,
    pub news: u32,
    /// What this player has done to it that is not in it yet, with their numbers; and the last.
    pending: Vec<(u32, Vec<u8>)>,
    done: u32,
    /// Its owner's: what the others have done, to be done and shared (`share`).
    pub deals: VecDeque<Deals>,
    /// Out of the lobby, as the hub was last told; and the mission gone to there.
    busy: bool,
    looks: u16,
    /// What the hub calls this player.
    name: String,
    /// Orders to send with the next look.
    orders: Vec<Sent>,
}

/// Connects, in a thread of its own, and then reads.
fn dial(to: String, hello: Hello) -> Receiver<Net> {
    let (net, from) = channel();
    let run = move || {
        let stream = match reach(&to) {
            Ok(s) => s,
            Err(why) => {
                let _ = net.send(Net::Failed(why));
                return;
            }
        };
        let ready = stream.set_nodelay(true).and_then(|()| {
            stream.set_write_timeout(Some(SILENCE))?;
            wire::send(&mut &stream, &Up::Hello(Box::new(hello)).bytes())?;
            stream.try_clone()
        });
        let Ok(copy) = ready else {
            let _ = net.send(Net::Gone);
            return;
        };
        if net.send(Net::Up(copy)).is_err() {
            return;
        }
        let mut from = stream;
        while let Ok(b) = wire::receive(&mut from) {
            // Nonsense from the hub: as good as gone.
            let Ok(down) = Down::read(&b) else { break };
            if net.send(Net::Heard(down)).is_err() {
                break;
            }
        }
        let _ = from.shutdown(Shutdown::Both);
        let _ = net.send(Net::Gone);
    };
    // (Without a thread the sender is gone at once, and `poll` sees that.)
    let _ = thread::Builder::new()
        .name("from the hub".into())
        .spawn(run);
    from
}

fn reach(to: &str) -> Result<TcpStream, String> {
    let mut why = String::new();
    for at in address::find(to)? {
        match TcpStream::connect_timeout(&at, TRY) {
            Ok(s) => return Ok(s),
            Err(e) => {
                why = match e.kind() {
                    std::io::ErrorKind::ConnectionRefused => {
                        format!("Nobody is hosting a game at {to}.")
                    }
                    std::io::ErrorKind::TimedOut => format!("There is no answer from {to}."),
                    _ => format!("{to} cannot be reached: {e}."),
                }
            }
        }
    }
    Err(why)
}

/// What is said is sent in a thread too: a write can wait.
fn writer(stream: TcpStream) -> Sender<Up> {
    let (say, said) = channel::<Up>();
    let run = move || {
        let mut stream = stream;
        while let Ok(up) = said.recv() {
            if wire::send(&mut stream, &up.bytes()).is_err() {
                break;
            }
        }
        let _ = stream.shutdown(Shutdown::Both);
    };
    let _ = thread::Builder::new().name("to the hub".into()).spawn(run);
    say
}

impl Client {
    /// `token`: a hub's own player's (`serve::Server::token`), or 0.
    ///
    /// What is played is the hub's to say: it is in the lobby once this player is in. `company`
    /// is then to be told, without which nothing begins.
    pub fn join(to: &str, version: &str, copies: Copies, name: &str, token: u64) -> Client {
        let hello = Hello {
            protocol: PROTOCOL,
            version: version.to_string(),
            copies,
            name: name.to_string(),
            token,
            have: 0,
        };
        Client {
            to: to.to_string(),
            from: dial(to.to_string(), hello.clone()),
            hello,
            company: None,
            status: Status::Joining,
            lobby: Lobby::default(),
            game: None,
            say: None,
            stream: None,
            last_heard: Instant::now(),
            away: None,
            campaign: Vec::new(),
            news: 0,
            pending: Vec::new(),
            done: 0,
            deals: VecDeque::new(),
            busy: false,
            looks: 0,
            name: String::new(),
            orders: Vec::new(),
        }
    }

    fn say(&mut self, up: Up) {
        if let Some(say) = &self.say {
            let _ = say.send(up);
        }
    }

    /// This player as the lobby has it.
    pub fn is_host(&self) -> bool {
        self.me().is_some_and(|p| p.host)
    }

    pub fn me(&self) -> Option<&Someone> {
        self.lobby.people.iter().find(|p| p.name == self.name)
    }

    pub fn ready(&mut self, ready: bool) {
        self.say(Up::Ready(ready));
    }
    pub fn mission(&mut self, number: u16) {
        self.say(Up::Mission(number));
    }
    /// Whether this player is out of the lobby: nothing begins until all are back.
    pub fn busy(&mut self, busy: bool) {
        if self.busy != busy {
            // (Back in the lobby one has no mission before one: the hub forgets it too.)
            (self.busy, self.looks) = (busy, 0);
            self.say(Up::Busy(busy));
        }
    }

    /// Out of the lobby: the mission this player has gone to on the map, for the others to see
    /// before it is accepted. 0: none.
    pub fn looks(&mut self, mission: u16) {
        let mission = if self.busy { mission } else { 0 };
        if self.looks != mission {
            self.looks = mission;
            self.say(Up::Looks(mission));
        }
    }

    /// This player's own campaign as it is now, for the others; `after` these doings of one of
    /// them, if it is that.
    pub fn share(&mut self, campaign: Vec<u8>, after: Option<&Deals>) {
        let dealt = after.map(|d| (d.name.clone(), d.number));
        match patch(&self.campaign, &campaign) {
            Some(p) if p.is_empty() && dealt.is_none() => return,
            Some(patch) => self.say(Up::Change { patch, dealt }),
            None => {
                self.say(Up::Campaign(campaign.clone()));
                if dealt.is_some() {
                    let patch = Vec::new();
                    self.say(Up::Change { patch, dealt });
                }
            }
        }
        self.campaign = campaign;
        self.news = self.news.wrapping_add(1);
    }

    /// Something done to another's campaign, for its owner to do.
    pub fn deal(&mut self, deals: Vec<u8>) {
        self.done = self.done.wrapping_add(1);
        let number = self.done;
        self.pending.push((number, deals.clone()));
        self.say(Up::Deals { number, deals });
    }

    /// What this player has done that is not yet in `campaign`.
    pub fn pending(&self) -> impl Iterator<Item = &[u8]> {
        self.pending.iter().map(|p| p.1.as_slice())
    }

    /// What the owner has made of the campaign, this player's doings up to one of them with it.
    fn anew(&mut self, dealt: u32) {
        // (The numbers go round some day.)
        self.pending
            .retain(|p| (p.0.wrapping_sub(dealt) as i32) > 0);
        self.news = self.news.wrapping_add(1);
    }
    pub fn begin(&mut self) {
        self.say(Up::Begin);
    }
    pub fn company(&mut self, company: Company) {
        self.company = Some(company.clone());
        self.say(Up::Company(Box::new(company)));
    }

    /// An order of this player's.
    pub fn order(&mut self, sent: Sent) {
        self.orders.push(sent);
    }

    /// So many turns have been played here, and what the mission is by then.
    pub fn played(&mut self, turns: u32, digest: u32) {
        let Some(game) = self.game.as_ref().map(|g| g.begin.game) else {
            return;
        };
        self.say(Up::Played {
            game,
            turns,
            digest,
        });
    }

    /// Out of the match; the lobby is still there.
    pub fn leave(&mut self) {
        if let Some(g) = self.game.take() {
            self.say(Up::Leave { game: g.begin.game });
        }
        self.orders.clear();
        if self.status == Status::Away {
            self.status = Status::Out(Why::Lost);
        }
    }

    fn lost(&mut self, why: Why) {
        (self.say, self.stream) = (None, None);
        let now = Instant::now();
        if self.game.is_none() {
            self.status = Status::Out(why);
            return;
        }
        let since = self.away.map_or(now, |a| a.0);
        if now - since >= GRACE {
            self.status = Status::Out(Why::Lost);
            return;
        }
        self.status = Status::Away;
        self.away = Some((since, Some(now + AGAIN)));
    }

    /// How long the connection has been gone.
    pub fn away_for(&self) -> Option<Duration> {
        self.away.map(|a| a.0.elapsed())
    }

    /// What has come is taken in, and what is to go sent.
    pub fn poll(&mut self) {
        if matches!(self.status, Status::Out(_)) {
            return;
        }
        if let Some((since, Some(again))) = self.away {
            if Instant::now() >= again {
                self.away = Some((since, None));
                self.hello.have = self.game.as_ref().map_or(0, |g| g.turns.len() as u32);
                self.from = dial(self.to.clone(), self.hello.clone());
            }
        }
        loop {
            match self.from.try_recv() {
                Ok(net) => {
                    self.last_heard = Instant::now();
                    self.take(net);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // (Between two tries there is nobody to hear of.)
                    if !matches!(self.away, Some((_, Some(_)))) {
                        self.lost(Why::Lost);
                    }
                    break;
                }
            }
            if matches!(self.status, Status::Out(_)) {
                return;
            }
        }
        if self.say.is_some() && self.last_heard.elapsed() > SILENCE {
            if let Some(s) = &self.stream {
                let _ = s.shutdown(Shutdown::Both);
            }
            self.lost(Why::Lost);
        }
        if !self.orders.is_empty() && self.say.is_some() {
            if let Some(game) = self.game.as_ref().map(|g| g.begin.game) {
                let orders = std::mem::take(&mut self.orders);
                self.say(Up::Orders { game, orders });
            }
        }
        // (What is ordered while the connection is gone is not kept long.)
        let over = self.orders.len().saturating_sub(16);
        self.orders.drain(..over);
    }

    fn take(&mut self, net: Net) {
        match net {
            Net::Up(stream) => {
                self.stream = stream.try_clone().ok();
                self.say = Some(writer(stream));
            }
            Net::Failed(why) => self.lost(Why::NotReached(why)),
            Net::Gone => self.lost(Why::Lost),
            Net::Heard(down) => self.heard(down),
        }
    }

    fn heard(&mut self, down: Down) {
        match down {
            Down::Welcome { token, name, lobby } => {
                self.hello.token = token;
                (self.name, self.lobby) = (name, lobby);
                (self.status, self.away) = (Status::In, None);
                // (Come back too late one is somebody new there.)
                if let Some(company) = self.company.clone() {
                    self.say(Up::Company(Box::new(company)));
                }
                // (What was on its way is not said again.)
                self.pending.clear();
                if self.busy {
                    self.say(Up::Busy(true));
                    self.say(Up::Looks(self.looks));
                }
                // The match went on too long without.
                if self.me().is_some_and(|p| p.playing.is_none()) {
                    self.game = None;
                }
            }
            Down::No(no) => {
                self.game = None;
                self.status = Status::Out(Why::Refused(no));
                self.say = None;
            }
            Down::Lobby(l) => self.lobby = l,
            Down::Campaign { campaign, dealt } => {
                self.campaign = campaign;
                self.anew(dealt);
            }
            // (It comes over TCP, after that which it changes.)
            Down::Change { patch, dealt } => {
                if mend(&mut self.campaign, &patch).is_ok() {
                    self.anew(dealt);
                }
            }
            Down::Deals {
                name,
                number,
                deals,
            } => self.deals.push_back(Deals {
                name,
                number,
                deals,
            }),
            Down::Begin(b) => {
                self.orders.clear();
                // The same one again: from its first turn, after which this
                // machine is asked no more what it has.
                self.game = Some(Game {
                    begin: *b,
                    turns: Vec::new(),
                    astray: false,
                });
            }
            Down::Turns { game, first, turns } => {
                let Some(g) = self.game.as_mut().filter(|g| g.begin.game == game) else {
                    return;
                };
                // (In their order, each once: what is had already is passed
                // over; one missing cannot be, over TCP.)
                let had = g.turns.len().saturating_sub(first as usize);
                if first as usize <= g.turns.len() {
                    g.turns.extend(turns.into_iter().skip(had));
                }
            }
            Down::Astray { game } => {
                if let Some(g) = self.game.as_mut().filter(|g| g.begin.game == game) {
                    g.astray = true;
                }
            }
            Down::Ping(at) => self.say(Up::Pong(at)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread that ends (or was never made) without a word is a connection lost.
    #[test]
    fn a_silent_end_is_not_waited_for() {
        let mut c = Client::join("127.0.0.1:1", "1", Copies::default(), "x", 0);
        c.from = channel().1;
        c.poll();
        assert_eq!(c.status, Status::Out(Why::Lost));
    }
}
