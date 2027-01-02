//! What the hub and the players' machines tell each other.

use crate::wire::{Garbled, Get, Put, LONGEST};
use syn_engine::network::{Company, Event, Sent, Turn, PLAYERS};
use syn_engine::newgame::Recruit;
use syn_engine::orders::Order;

/// What is played: the hub's own player has chosen it, and the others learn it here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Played {
    /// *American Revolt*.
    pub revolt: bool,
    /// A campaign played together, not a match.
    pub together: bool,
}

/// The games there are on a machine: for each a number made of the files a mission is read
/// from (`syn_mission::Files`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Copies {
    pub syndicate: Option<u64>,
    pub revolt: Option<u64>,
}

impl Copies {
    pub fn of(&self, revolt: bool) -> Option<u64> {
        match revolt {
            false => self.syndicate,
            true => self.revolt,
        }
    }
}

/// What a program says of itself, for the hub to see that the two can play
/// together: the same build of the engine, the same data of the game that is played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub protocol: u16,
    /// The program's version, to be shown.
    pub version: String,
    pub copies: Copies,
    pub name: String,
    /// What the hub gave when it was first joined, to come back; the hub's own
    /// player has its first from the hub itself. 0: none.
    pub token: u64,
    /// How many turns of the mission on are had already.
    pub have: u32,
}

/// Someone in the lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Someone {
    pub name: String,
    /// Whose machine is the hub.
    pub host: bool,
    pub ready: bool,
    /// Not back in the lobby: with the agents still, between two of a campaign's missions.
    pub busy: bool,
    /// The mission that one has on the screens there, not accepted yet; 0: none.
    pub looks: u16,
    /// The connection is there.
    pub here: bool,
    /// The number played with, in the match.
    pub playing: Option<u8>,
    /// To the hub and back, in thousandths of a second.
    pub ping: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lobby {
    pub played: Played,
    pub people: Vec<Someone>,
    /// The mission chosen; 0: none yet.
    pub mission: u16,
    /// A match is on.
    pub on: bool,
}

/// The longest a campaign can be. (Of *American Revolt* it is some 49,000.)
pub const CAMPAIGN: usize = 56 * 1024;

/// The longest that what a player has done to a campaign can be, at a time.
pub const DEALS: usize = 4096;

/// The most events a turn holds: the hub keeps the rest for the next.
pub const EVENTS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begin {
    /// Which match since the hub began; what comes of an older one is passed
    /// over.
    pub game: u32,
    pub mission: u16,
    /// The number of who this is sent to.
    pub you: u8,
    pub names: Vec<String>,
    pub companies: Vec<Company>,
    /// The campaign whose mission it is, if it is played together.
    pub campaign: Vec<u8>,
}

/// To the hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Up {
    Hello(Box<Hello>),
    /// The agents to play with: once it is known what is played, and whenever they have changed.
    Company(Box<Company>),
    Ready(bool),
    /// Out of the lobby for a while, or back in it: nothing begins without this player.
    Busy(bool),
    /// Out of the lobby, the mission one has gone to on the map: the others see it. 0: none.
    Looks(u16),
    /// The hub's own player only: the mission, and to begin.
    Mission(u16),
    Begin,
    /// The hub's own player only: the campaign that is played together, as it is now; and what
    /// has changed in it since (`patch`). Of whose doings it is, if of somebody's, and by which
    /// of them: the name, and the number that came with them.
    Campaign(Vec<u8>),
    Change {
        patch: Vec<u8>,
        dealt: Option<(String, u32)>,
    },
    /// The others only: what one of them has done with the agents and the money of that
    /// campaign, for its owner to do. The number goes up by one each time.
    Deals {
        number: u32,
        deals: Vec<u8>,
    },
    /// So many turns of the match are played, and what the mission is by then
    /// (`World::digest`); 0 when it is loaded.
    Played {
        game: u32,
        turns: u32,
        digest: u32,
    },
    Orders {
        game: u32,
        orders: Vec<Sent>,
    },
    /// Out of the match, and back in the lobby.
    Leave {
        game: u32,
    },
    Pong(u64),
}

/// Why somebody is not let in, or is sent away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum No {
    Full,
    /// Another version: the hub's.
    Version(String),
    /// The hub plays the game that is not there.
    Without {
        revolt: bool,
    },
    /// The mission files are not the same.
    Data,
    /// The mission did not come out the same as the others' however often it
    /// was played again.
    Astray,
    /// What came made no sense.
    Garbled,
    /// The hub has closed.
    Closed,
}

/// From the hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Down {
    /// `name`: what this player is called here.
    Welcome {
        token: u64,
        name: String,
        lobby: Lobby,
    },
    No(No),
    Lobby(Lobby),
    /// The campaign that is played together, and what has changed in it; with the number of the
    /// last of this player's doings that is in it.
    Campaign {
        campaign: Vec<u8>,
        dealt: u32,
    },
    Change {
        patch: Vec<u8>,
        dealt: u32,
    },
    /// To the hub's own player: somebody's doings.
    Deals {
        name: String,
        number: u32,
        deals: Vec<u8>,
    },
    Begin(Box<Begin>),
    /// Turns of the match from number `first` on.
    Turns {
        game: u32,
        first: u32,
        turns: Vec<Turn>,
    },
    /// The mission is not what the others' is: it is to be played again.
    Astray {
        game: u32,
    },
    Ping(u64),
}

fn put_company(p: &mut Put, c: &Company) {
    p.u32(c.money);
    c.roster.iter().for_each(|r| p.bytes(&r.to_bytes()));
}

fn company(g: &mut Get) -> Result<Company, Garbled> {
    let money = g.u32()?;
    let mut roster = [Recruit::NOBODY; 18];
    for r in &mut roster {
        *r = Recruit::from_bytes(g.bytes(40)?);
    }
    Ok(Company { roster, money })
}

fn put_long(p: &mut Put, b: &[u8]) {
    p.u32(b.len() as u32);
    p.bytes(b);
}

/// So many bytes, `most` at the most.
fn long(g: &mut Get, most: usize) -> Result<Vec<u8>, Garbled> {
    match g.u32()? as usize {
        n if n <= most => Ok(g.bytes(n)?.to_vec()),
        _ => Err(Garbled),
    }
}

fn put_sent(p: &mut Put, s: &Sent) {
    p.u8(s.order.code);
    [s.order.a, s.order.b, s.order.c]
        .into_iter()
        .for_each(|w| p.u16(w));
    p.u32(s.purse);
}

fn sent(g: &mut Get) -> Result<Sent, Garbled> {
    Ok(Sent {
        order: Order {
            code: g.u8()?,
            a: g.u16()?,
            b: g.u16()?,
            c: g.u16()?,
        },
        purse: g.u32()?,
    })
}

fn put_copy(p: &mut Put, copy: Option<u64>) {
    p.u8(copy.is_some() as u8);
    p.u64(copy.unwrap_or(0));
}

fn copy(g: &mut Get) -> Result<Option<u64>, Garbled> {
    let there = g.flag()?;
    let data = g.u64()?;
    Ok(there.then_some(data))
}

fn put_lobby(p: &mut Put, l: &Lobby) {
    p.u8(l.played.revolt as u8);
    p.u8(l.played.together as u8);
    p.u16(l.mission);
    p.u8(l.on as u8);
    p.u8(l.people.len() as u8);
    for s in &l.people {
        p.words(&s.name);
        for f in [s.host, s.ready, s.busy, s.here] {
            p.u8(f as u8);
        }
        p.u8(s.playing.unwrap_or(0xFF));
        p.u16(s.ping);
        p.u16(s.looks);
    }
}

fn lobby(g: &mut Get) -> Result<Lobby, Garbled> {
    let played = Played {
        revolt: g.flag()?,
        together: g.flag()?,
    };
    let (mission, on) = (g.u16()?, g.flag()?);
    let mut people = Vec::new();
    for _ in 0..g.count(PLAYERS)? {
        people.push(Someone {
            name: g.words()?,
            host: g.flag()?,
            ready: g.flag()?,
            busy: g.flag()?,
            here: g.flag()?,
            playing: match g.u8()? {
                0xFF => None,
                n if (n as usize) < PLAYERS => Some(n),
                _ => return Err(Garbled),
            },
            ping: g.u16()?,
            looks: g.u16()?,
        });
    }
    Ok(Lobby {
        played,
        people,
        mission,
        on,
    })
}

fn put_turn(p: &mut Put, t: &Turn) {
    p.u8(t.len() as u8);
    for e in t {
        match e {
            Event::Order(n, s) => {
                p.u8(*n);
                put_sent(p, s);
            }
            Event::Left(n) => p.u8(0x80 | n),
        }
    }
}

fn turn(g: &mut Get) -> Result<Turn, Garbled> {
    let mut t = Vec::new();
    for _ in 0..g.count(EVENTS)? {
        let who = g.u8()?;
        if (who & 0x7F) as usize >= PLAYERS {
            return Err(Garbled);
        }
        t.push(match who & 0x80 {
            0 => Event::Order(who, sent(g)?),
            _ => Event::Left(who & 0x7F),
        });
    }
    Ok(t)
}

/// The bytes a turn takes.
fn size(t: &Turn) -> usize {
    1 + 12 * t.len()
}

/// How many of these turns go into one message.
pub fn fit(turns: &[Turn]) -> usize {
    let mut room = LONGEST - 64;
    let took = turns.iter().take(0xFFFF).take_while(|t| {
        let fits = size(t) <= room;
        room -= size(t).min(room);
        fits
    });
    took.count()
}

impl Up {
    pub fn bytes(&self) -> Vec<u8> {
        let mut p = Put::default();
        match self {
            Up::Hello(h) => {
                p.u8(0);
                // First of all, and always so: another version says so too.
                p.bytes(b"OSYN");
                p.u16(h.protocol);
                p.words(&h.version);
                put_copy(&mut p, h.copies.syndicate);
                put_copy(&mut p, h.copies.revolt);
                p.words(&h.name);
                p.u64(h.token);
                p.u32(h.have);
            }
            Up::Company(c) => {
                p.u8(1);
                put_company(&mut p, c);
            }
            Up::Ready(r) => {
                p.u8(2);
                p.u8(*r as u8);
            }
            Up::Mission(n) => {
                p.u8(3);
                p.u16(*n);
            }
            Up::Begin => p.u8(4),
            Up::Played {
                game,
                turns,
                digest,
            } => {
                p.u8(5);
                [*game, *turns, *digest].into_iter().for_each(|v| p.u32(v));
            }
            Up::Orders { game, orders } => {
                p.u8(6);
                p.u32(*game);
                p.u8(orders.len() as u8);
                orders.iter().for_each(|s| put_sent(&mut p, s));
            }
            Up::Leave { game } => {
                p.u8(7);
                p.u32(*game);
            }
            Up::Pong(at) => {
                p.u8(8);
                p.u64(*at);
            }
            Up::Campaign(campaign) => {
                p.u8(9);
                put_long(&mut p, campaign);
            }
            Up::Change { patch, dealt } => {
                p.u8(10);
                put_long(&mut p, patch);
                p.u8(dealt.is_some() as u8);
                if let Some((name, number)) = dealt {
                    p.words(name);
                    p.u32(*number);
                }
            }
            Up::Deals { number, deals } => {
                p.u8(11);
                p.u32(*number);
                put_long(&mut p, deals);
            }
            Up::Busy(b) => {
                p.u8(12);
                p.u8(*b as u8);
            }
            Up::Looks(mission) => {
                p.u8(13);
                p.u16(*mission);
            }
        }
        p.0
    }

    /// `Err(Some(protocol))`: a hello of another protocol, the rest of which
    /// cannot be read.
    pub fn read(b: &[u8]) -> Result<Up, Option<u16>> {
        let g = &mut Get(b);
        if let (Ok(0), Ok(b"OSYN"), Ok(protocol)) = (g.u8(), g.bytes(4), g.u16()) {
            if protocol != crate::PROTOCOL {
                return Err(Some(protocol));
            }
        }
        Up::parse(Get(b)).map_err(|_| None)
    }

    fn parse(mut g: Get) -> Result<Up, Garbled> {
        let up = match g.u8()? {
            0 => {
                if g.bytes(4)? != b"OSYN" {
                    return Err(Garbled);
                }
                Up::Hello(Box::new(Hello {
                    protocol: g.u16()?,
                    version: g.words()?,
                    copies: Copies {
                        syndicate: copy(&mut g)?,
                        revolt: copy(&mut g)?,
                    },
                    name: g.words()?,
                    token: g.u64()?,
                    have: g.u32()?,
                }))
            }
            1 => Up::Company(Box::new(company(&mut g)?)),
            2 => Up::Ready(g.flag()?),
            3 => Up::Mission(g.u16()?),
            4 => Up::Begin,
            5 => Up::Played {
                game: g.u32()?,
                turns: g.u32()?,
                digest: g.u32()?,
            },
            6 => {
                let game = g.u32()?;
                let n = g.count(EVENTS)?;
                let orders = (0..n).map(|_| sent(&mut g)).collect::<Result<_, _>>()?;
                Up::Orders { game, orders }
            }
            7 => Up::Leave { game: g.u32()? },
            8 => Up::Pong(g.u64()?),
            9 => Up::Campaign(long(&mut g, CAMPAIGN)?),
            10 => Up::Change {
                patch: long(&mut g, CAMPAIGN)?,
                dealt: match g.flag()? {
                    true => Some((g.words()?, g.u32()?)),
                    false => None,
                },
            },
            11 => Up::Deals {
                number: g.u32()?,
                deals: long(&mut g, DEALS)?,
            },
            12 => Up::Busy(g.flag()?),
            13 => Up::Looks(g.u16()?),
            _ => return Err(Garbled),
        };
        g.end()?;
        Ok(up)
    }
}

impl Down {
    pub fn bytes(&self) -> Vec<u8> {
        let mut p = Put::default();
        match self {
            // (This one is read by every version.)
            Down::No(no) => {
                p.u8(0);
                match no {
                    No::Full => p.u8(0),
                    No::Version(v) => {
                        p.u8(1);
                        p.words(v);
                    }
                    No::Without { revolt } => {
                        p.u8(2);
                        p.u8(*revolt as u8);
                    }
                    No::Data => p.u8(3),
                    No::Astray => p.u8(4),
                    No::Garbled => p.u8(5),
                    No::Closed => p.u8(6),
                }
            }
            Down::Welcome { token, name, lobby } => {
                p.u8(1);
                p.u64(*token);
                p.words(name);
                put_lobby(&mut p, lobby);
            }
            Down::Lobby(l) => {
                p.u8(2);
                put_lobby(&mut p, l);
            }
            Down::Begin(b) => {
                p.u8(3);
                p.u32(b.game);
                p.u16(b.mission);
                p.u8(b.you);
                p.u8(b.names.len() as u8);
                for (name, c) in b.names.iter().zip(&b.companies) {
                    p.words(name);
                    put_company(&mut p, c);
                }
                put_long(&mut p, &b.campaign);
            }
            Down::Turns { game, first, turns } => {
                p.u8(4);
                p.u32(*game);
                p.u32(*first);
                p.u16(turns.len() as u16);
                turns.iter().for_each(|t| put_turn(&mut p, t));
            }
            Down::Astray { game } => {
                p.u8(5);
                p.u32(*game);
            }
            Down::Ping(at) => {
                p.u8(6);
                p.u64(*at);
            }
            Down::Campaign { campaign, dealt } => {
                p.u8(7);
                p.u32(*dealt);
                put_long(&mut p, campaign);
            }
            Down::Change { patch, dealt } => {
                p.u8(8);
                p.u32(*dealt);
                put_long(&mut p, patch);
            }
            Down::Deals {
                name,
                number,
                deals,
            } => {
                p.u8(9);
                p.words(name);
                p.u32(*number);
                put_long(&mut p, deals);
            }
        }
        p.0
    }

    pub fn read(b: &[u8]) -> Result<Down, Garbled> {
        let mut g = Get(b);
        let down = match g.u8()? {
            0 => Down::No(match g.u8()? {
                0 => No::Full,
                1 => No::Version(g.words()?),
                2 => No::Without { revolt: g.flag()? },
                3 => No::Data,
                4 => No::Astray,
                5 => No::Garbled,
                6 => No::Closed,
                _ => return Err(Garbled),
            }),
            1 => Down::Welcome {
                token: g.u64()?,
                name: g.words()?,
                lobby: lobby(&mut g)?,
            },
            2 => Down::Lobby(lobby(&mut g)?),
            3 => {
                let (game, mission, you) = (g.u32()?, g.u16()?, g.u8()?);
                let n = g.count(PLAYERS)?;
                if you as usize >= n {
                    return Err(Garbled);
                }
                let (mut names, mut companies) = (Vec::new(), Vec::new());
                for _ in 0..n {
                    names.push(g.words()?);
                    companies.push(company(&mut g)?);
                }
                Down::Begin(Box::new(Begin {
                    game,
                    mission,
                    you,
                    names,
                    companies,
                    campaign: long(&mut g, CAMPAIGN)?,
                }))
            }
            4 => {
                let (game, first, n) = (g.u32()?, g.u32()?, g.u16()?);
                let turns = (0..n).map(|_| turn(&mut g)).collect::<Result<_, _>>()?;
                Down::Turns { game, first, turns }
            }
            5 => Down::Astray { game: g.u32()? },
            6 => Down::Ping(g.u64()?),
            7 => Down::Campaign {
                dealt: g.u32()?,
                campaign: long(&mut g, CAMPAIGN)?,
            },
            8 => Down::Change {
                dealt: g.u32()?,
                patch: long(&mut g, CAMPAIGN)?,
            },
            9 => Down::Deals {
                name: g.words()?,
                number: g.u32()?,
                deals: long(&mut g, DEALS)?,
            },
            _ => return Err(Garbled),
        };
        g.end()?;
        Ok(down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some_company() -> Company {
        Company {
            roster: syn_engine::newgame::NewGame::first().rosters[0],
            money: 77,
        }
    }

    fn order(code: u8) -> Sent {
        Sent {
            order: Order {
                code,
                a: 1,
                b: 0xFFFF,
                c: 3,
            },
            purse: 50_000,
        }
    }

    pub(crate) fn ups() -> Vec<Up> {
        vec![
            Up::Hello(Box::new(Hello {
                protocol: crate::PROTOCOL,
                version: "0.1.0".into(),
                copies: Copies {
                    syndicate: None,
                    revolt: Some(5),
                },
                name: "Ryan".into(),
                token: 9,
                have: 4,
            })),
            Up::Company(Box::new(some_company())),
            Up::Ready(true),
            Up::Mission(91),
            Up::Begin,
            Up::Played {
                game: 1,
                turns: 2,
                digest: 3,
            },
            Up::Orders {
                game: 1,
                orders: vec![order(3), order(0x28)],
            },
            Up::Leave { game: 1 },
            Up::Pong(1 << 40),
            Up::Campaign(vec![1, 2, 3]),
            Up::Change {
                patch: vec![4, 5],
                dealt: Some(("Bob".into(), 7)),
            },
            Up::Change {
                patch: vec![],
                dealt: None,
            },
            Up::Deals {
                number: 3,
                deals: vec![6; 8],
            },
            Up::Busy(true),
            Up::Looks(17),
        ]
    }

    fn downs() -> Vec<Down> {
        let lobby = Lobby {
            played: Played {
                revolt: true,
                together: false,
            },
            people: vec![Someone {
                name: "Ann".into(),
                host: true,
                ready: false,
                busy: true,
                looks: 12,
                here: true,
                playing: Some(7),
                ping: 45,
            }],
            mission: 99,
            on: true,
        };
        let mut all = vec![
            Down::Welcome {
                token: 1,
                name: "Ann".into(),
                lobby: lobby.clone(),
            },
            Down::Lobby(lobby),
            Down::Begin(Box::new(Begin {
                game: 1,
                mission: 90,
                you: 1,
                names: vec!["a".into(), "b".into()],
                companies: vec![some_company(); 2],
                campaign: vec![9, 8, 7],
            })),
            Down::Turns {
                game: 1,
                first: 7,
                turns: vec![
                    vec![],
                    vec![Event::Order(7, order(4)), Event::Left(2)],
                    vec![Event::Order(0, order(6))],
                ],
            },
            Down::Astray { game: 3 },
            Down::Ping(8),
            Down::Campaign {
                campaign: vec![1, 2],
                dealt: 5,
            },
            Down::Change {
                patch: vec![3],
                dealt: 6,
            },
            Down::Deals {
                name: "Bob".into(),
                number: 7,
                deals: vec![8; 16],
            },
        ];
        let why = [
            No::Full,
            No::Version("2".into()),
            No::Without { revolt: true },
            No::Data,
            No::Astray,
            No::Garbled,
            No::Closed,
        ];
        all.extend(why.map(Down::No));
        all
    }

    #[test]
    fn every_message_comes_back_as_it_was_and_nothing_shorter_does() {
        for m in ups() {
            let b = m.bytes();
            assert_eq!(Up::read(&b), Ok(m.clone()));
            for n in 0..b.len() {
                assert!(Up::read(&b[..n]).is_err(), "{m:?} cut to {n}");
            }
        }
        for m in downs() {
            let b = m.bytes();
            assert_eq!(Down::read(&b), Ok(m.clone()));
            for n in 0..b.len() {
                assert!(Down::read(&b[..n]).is_err(), "{m:?} cut to {n}");
            }
        }
    }

    /// Bytes changed at random: read as something else or not at all.
    #[test]
    fn nothing_that_comes_breaks_the_reading() {
        let mut seed = 0x1234_5678_9ABC_DEF1u64;
        let mut next = |m: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % m as u64) as usize
        };
        let all: Vec<Vec<u8>> = ups()
            .iter()
            .map(Up::bytes)
            .chain(downs().iter().map(Down::bytes))
            .collect();
        for _ in 0..200_000 {
            let mut b = all[next(all.len())].clone();
            for _ in 0..=next(4) {
                let at = next(b.len());
                b[at] = next(256) as u8;
            }
            let _ = (Up::read(&b), Down::read(&b));
        }
    }

    #[test]
    fn another_protocol_is_told_from_nonsense() {
        let mut b = ups()[0].bytes();
        b[5] = b[5].wrapping_add(1);
        b.truncate(9);
        assert_eq!(Up::read(&b), Err(Some(crate::PROTOCOL + 1)));
        assert_eq!(Up::read(b"GET / HTTP/1.1"), Err(None));
    }

    /// The longest with four players fits into a message; a longer one is none.
    #[test]
    fn a_campaign_goes_in_one_message() {
        let begin = |n: usize| {
            Down::Begin(Box::new(Begin {
                game: 1,
                mission: 1,
                you: 0,
                names: vec!["M".repeat(255); 4],
                companies: vec![some_company(); 4],
                campaign: vec![7; n],
            }))
        };
        let b = begin(CAMPAIGN).bytes();
        assert!(b.len() <= LONGEST, "{}", b.len());
        assert_eq!(Down::read(&b), Ok(begin(CAMPAIGN)));
        assert!(Down::read(&begin(CAMPAIGN + 1).bytes()).is_err());
    }

    #[test]
    fn many_turns_are_sent_in_several() {
        let full: Vec<Turn> = vec![vec![Event::Order(1, order(3)); EVENTS]; 200];
        let n = fit(&full);
        // 769 bytes a turn, 65,472 of room.
        assert_eq!(n, 85);
        let m = Down::Turns {
            game: 0,
            first: 0,
            turns: full[..n].to_vec(),
        };
        assert!(m.bytes().len() <= LONGEST);
        assert_eq!(fit(&vec![vec![]; 70_000]), 65_472);
    }
}
