//! A mission of the campaign played by several together. None of this is the
//! original's, whose players only ever fight each other (`network`).
//!
//! The mission is the campaign's own, with its computer players, its
//! objectives and its calendar; the team is the one company's that it always is. What is
//! new is whose hand each of its four agents is in, and which one each player has
//! selected. As in a network game every machine runs all of it, and a player's
//! orders are carried out in the same pass everywhere.
//!
//! Player 0 is the one whose campaign it is. By leaving, that one ends an
//! undecided mission for all; anyone else hands the agents on. Once it is decided
//! it goes on until all have seen enough.

use crate::{
    ending::bit,
    network::{Event, Sent},
    orders::{Order, Player},
    World,
};

/// The most there can be: one for each agent.
pub const PLAYERS: usize = 4;

/// The order a player gives who wants out (2, the original's for it).
pub const ENOUGH: Order = Order {
    code: 2,
    a: 0,
    b: 0,
    c: 0,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Together {
    pub players: usize,
    /// The number of the one at this machine: nothing in the mission goes by it.
    pub you: usize,
    pub here: [bool; PLAYERS],
    /// Whose the agent of each place in the team is.
    pub owner: [Option<u8>; 4],
    /// The agent each has selected (the original's +0xB6 of a player's record).
    pub selected: [i8; PLAYERS],
    /// Who has seen enough of a mission that is decided.
    pub enough: [bool; PLAYERS],
}

/// Whose order it is: of which player's record, which agent of it is selected, and
/// which of the team are to be ordered about, if that is not all of them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hand {
    pub player: usize,
    pub at: Player,
    pub places: Option<[bool; 4]>,
    /// The number played with, of several with one team.
    pub seat: usize,
}

impl Hand {
    pub fn has(&self, place: i32) -> bool {
        let of = |p: [bool; 4]| usize::try_from(place).ok().and_then(|n| p.get(n).copied());
        self.places.is_none_or(|p| of(p) == Some(true))
    }
}

/// The agents dealt out: the four places are the players', as many to each as can be, those left
/// over to the first, each player's next to one another — whoever of the four comes along, so
/// that nobody's agent becomes another's because a third stays at home. Who would have nobody by
/// that gets the last agent of whoever has the most.
fn deal(places: &[usize], players: usize) -> [Option<u8>; 4] {
    let mut owner = [None; 4];
    let few = places.len() < players;
    for (k, &place) in places.iter().enumerate() {
        // (Fewer than there are players: one each, to the first of them.)
        let n = if few { k } else { place * players / 4 };
        owner[place] = Some(n as u8);
    }
    let has = |owner: &[Option<u8>; 4], n: usize| {
        let own = owner.iter().filter(|&&o| o == Some(n as u8));
        own.count()
    };
    for n in (0..players).filter(|_| !few) {
        if has(&owner, n) == 0 {
            // (The first of those who have as many as each other.)
            let most = (0..players).rev().max_by_key(|&m| has(&owner, m));
            let last = owner.iter().rposition(|&o| o == most.map(|m| m as u8));
            if let Some(place) = last {
                owner[place] = Some(n as u8);
            }
        }
    }
    owner
}

/// The places whose agents are player `n`'s of so many, in the mission that this team (`placed`:
/// the places somebody is in) goes into next.
pub fn hands(placed: [bool; 4], players: usize, n: usize) -> [bool; 4] {
    let filled: Vec<usize> = (0..4).filter(|&k| placed[k]).collect();
    deal(&filled, players.clamp(1, PLAYERS)).map(|o| o == Some(n as u8))
}

impl Together {
    pub fn owns(&self, n: usize, place: usize) -> bool {
        self.owner.get(place).copied().flatten() == Some(n as u8)
    }

    /// The places in the team of a player's agents, from 1.
    pub fn agents_of(&self, n: usize) -> Vec<usize> {
        (0..4).filter(|&k| self.owns(n, k)).map(|k| k + 1).collect()
    }

    /// All who are here have seen enough.
    fn all_done(&self) -> bool {
        (0..PLAYERS).all(|n| !self.here[n] || self.enough[n])
    }
}

impl World {
    /// After `begin_mission`: its team dealt out among so many players, of whom
    /// `you` is at this machine.
    pub fn begin_together(&mut self, players: usize, you: usize) {
        let players = players.clamp(1, PLAYERS);
        let team: Vec<usize> = self.team().collect();
        let filled: Vec<usize> = (0..4).filter(|&k| self.in_team(team[k])).collect();
        let owner = deal(&filled, players);
        let first = |n: usize| (0..4).find(|&k| owner[k] == Some(n as u8)).unwrap_or(0);
        self.together = Some(Together {
            players,
            you: you.min(players - 1),
            here: std::array::from_fn(|n| n < players),
            owner,
            selected: std::array::from_fn(|n| first(n) as i8),
            enough: [false; PLAYERS],
        });
    }

    /// The local player's record as its hand and the screen go by it.
    pub(crate) fn mine(&self) -> Player {
        let p = self.players[self.ending.local];
        let selected = match (self.ahead.selected(), &self.together) {
            // (Asked for by the hand here, and on its way to all: `ahead`.)
            (Some(wanted), _) => wanted,
            (None, Some(t)) => t.selected[t.you],
            (None, None) => p.selected,
        };
        Player { selected, ..p }
    }

    /// `team`, but that a place whose agent is in another's hand is as one that
    /// nobody fills.
    pub(crate) fn own(&self) -> impl Iterator<Item = usize> + '_ {
        self.team().enumerate().map(|(k, i)| match &self.together {
            Some(t) if !t.owns(t.you, k) => usize::MAX,
            _ => i,
        })
    }

    /// What happens in a pass, of one of the players.
    pub(crate) fn event_together(&mut self, e: Event) {
        let Some(t) = self.together else { return };
        let (Event::Order(n, _) | Event::Left(n)) = e;
        let n = n as usize;
        if n >= t.players || !t.here[n] {
            return;
        }
        match e {
            Event::Left(_) => self.partner_leaves(n),
            Event::Order(_, Sent { order, .. }) if order.code == ENOUGH.code => self.enough(n),
            Event::Order(_, Sent { order, .. }) => {
                let local = self.ending.local;
                let hand = Hand {
                    player: local,
                    at: Player {
                        selected: t.selected[n],
                        ..self.players[local]
                    },
                    places: Some(std::array::from_fn(|k| t.owns(n, k))),
                    seat: n,
                };
                self.order_from(hand, order);
            }
        }
    }

    fn decided(&self) -> bool {
        self.ending.flags & (bit::DONE | bit::FAILED) != 0
    }

    fn enough(&mut self, n: usize) {
        let decided = self.decided();
        let Some(t) = &mut self.together else { return };
        if !decided {
            // (Any other leaves by the connection: `Event::Left`.)
            if n == 0 {
                self.ending.flags |= bit::LEFT;
                self.ending.flags &= !bit::RUNNING;
            }
            return;
        }
        // The one whose campaign it is, asking again, does not wait for the others.
        let again = std::mem::replace(&mut t.enough[n], true);
        if t.all_done() || (n == 0 && again) {
            self.ending.flags &= !bit::RUNNING;
        }
    }

    /// Somebody is gone for good: each agent goes to who has the fewest then on their feet, of
    /// those with as few to the first.
    fn partner_leaves(&mut self, n: usize) {
        let team: Vec<usize> = self.team().collect();
        let up = |w: &World, k: usize| w.in_team(team[k]) && !w.is_down(team[k]);
        let Some(mut t) = self.together else { return };
        t.here[n] = false;
        let theirs: Vec<usize> = (0..4).filter(|&k| t.owns(n, k)).collect();
        for k in theirs {
            let has = |m: &usize| (0..4).filter(|&k| t.owns(*m, k) && up(self, k)).count();
            let to = (0..t.players).filter(|&m| t.here[m]).min_by_key(has);
            t.owner[k] = to.map(|m| m as u8);
        }
        self.together = Some(t);
        let decided = self.decided();
        if n == 0 && !decided {
            self.ending.flags |= bit::LEFT;
        }
        if n == 0 || (decided && t.all_done()) {
            self.ending.flags &= !bit::RUNNING;
        }
    }

    /// What `digest` has besides in such a mission.
    pub(crate) fn digest_together(&self, put: &mut impl FnMut(u64)) {
        let Some(t) = &self.together else { return };
        for n in 0..4 {
            put(t.owner[n].map_or(0xFF, u64::from)
                | (t.selected[n] as u8 as u64) << 8
                | (t.here[n] as u64) << 16
                | (t.enough[n] as u64) << 24);
        }
        self.brain.aims.iter().for_each(|a| put(a[0] as u64));
        if let Some(c) = &self.calendar {
            put(c.money as u64 | (c.count as u64) << 32);
            put(c.day as u64);
        }
    }
}
