//! What is done to the campaign on the screens between missions: things bought, sold, filled,
//! handed on; agents put in places, and out of the team; research begun and funded; taxes set;
//! more of a briefing bought; a mission chosen. The screens (`team`, `research`, `map`, `brief`)
//! do it by the routines here, and say what they did (`Deal`).
//!
//! That is for a campaign played with others: each of them has the screens on a copy of it, and
//! what is done there is done again to the campaign itself, on its owner's machine, by the same
//! routines (`Campaign::deal`). Nothing of that is the original's; the routines are.

use crate::campaign::{Campaign, Seat};
use crate::gear::{Gear, MODS};
use syn_engine::newgame::Recruit;
use syn_engine::research::DONE;

/// The eight things an agent can carry.
type Carried = [(u8, i16); 8];

/// A place of the team, and which of the roster's agents was in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Who {
    pub place: u8,
    pub row: u8,
}

/// A thing carried: which of the eight, its type and its shots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thing {
    pub slot: u8,
    pub kind: u8,
    pub shots: i16,
}

/// Something done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deal {
    /// Bought: a thing to build in, or to carry (their numbers and 1).
    Mod(Who, u8),
    Weapon(Who, u8),
    Sell(Who, Thing),
    Reload(Who, Thing),
    ReloadAll(Who),
    /// Given to the agent of a place, which can be the same one: it is then the last.
    Give(Who, Thing, u8),
    /// Another agent of the roster into the place.
    Assign(Who, u8),
    /// The agent of the place out of the team, or into it.
    Along(Who, bool),
    /// Research begun (`Research::begin`), and funded a step more or less.
    Research(u8, u8),
    Fund(bool),
    /// A territory's tax, by so much.
    Tax(u8, i8),
    /// More of a territory's briefing: with so much of it bought before, for so much.
    Info(u8, u8, u32),
    Enhance(u8, u8, u32),
    /// A territory taken by the map's C key.
    Claim(u8),
    /// The mission to go to next. (Whoever plays the campaign with others looks after that.)
    Mission(u16),
}

/// The bytes a deal takes.
const LEN: usize = 8;

impl Deal {
    fn bytes(self) -> [u8; LEN] {
        let of = |n: u8, w: Who, b: u8| [n, w.place, w.row, b, 0, 0, 0, 0];
        let with = |n: u8, w: Who, t: Thing, b: u8| {
            let [low, high] = t.shots.to_le_bytes();
            [n, w.place, w.row, b, t.slot, t.kind, low, high]
        };
        let buys = |n: u8, t: u8, had: u8, cost: u32| {
            let [a, b, c, d] = cost.to_le_bytes();
            [n, t, had, 0, a, b, c, d]
        };
        match self {
            Deal::Mod(w, n) => of(0, w, n),
            Deal::Weapon(w, n) => of(1, w, n),
            Deal::Sell(w, t) => with(2, w, t, 0),
            Deal::Reload(w, t) => with(3, w, t, 0),
            Deal::ReloadAll(w) => of(4, w, 0),
            Deal::Give(w, t, to) => with(5, w, t, to),
            Deal::Assign(w, row) => of(6, w, row),
            Deal::Research(kind, n) => [7, kind, n, 0, 0, 0, 0, 0],
            Deal::Fund(more) => [8, more as u8, 0, 0, 0, 0, 0, 0],
            Deal::Along(w, comes) => of(9, w, comes as u8),
            Deal::Tax(t, by) => [10, t, by as u8, 0, 0, 0, 0, 0],
            Deal::Info(t, had, cost) => buys(11, t, had, cost),
            Deal::Enhance(t, had, cost) => buys(12, t, had, cost),
            Deal::Claim(t) => [13, t, 0, 0, 0, 0, 0, 0],
            Deal::Mission(n) => {
                let [low, high] = n.to_le_bytes();
                [14, low, high, 0, 0, 0, 0, 0]
            }
        }
    }

    fn read(b: &[u8; LEN]) -> Option<Deal> {
        let w = Who {
            place: b[1],
            row: b[2],
        };
        let t = Thing {
            slot: b[4],
            kind: b[5],
            shots: i16::from_le_bytes([b[6], b[7]]),
        };
        let cost = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        Some(match b[0] {
            0 => Deal::Mod(w, b[3]),
            1 => Deal::Weapon(w, b[3]),
            2 => Deal::Sell(w, t),
            3 => Deal::Reload(w, t),
            4 => Deal::ReloadAll(w),
            5 => Deal::Give(w, t, b[3]),
            6 => Deal::Assign(w, b[3]),
            7 => Deal::Research(b[1], b[2]),
            8 => Deal::Fund(b[1] != 0),
            9 => Deal::Along(w, b[3] != 0),
            10 => Deal::Tax(b[1], b[2] as i8),
            11 => Deal::Info(b[1], b[2], cost),
            12 => Deal::Enhance(b[1], b[2], cost),
            13 => Deal::Claim(b[1]),
            14 => Deal::Mission(u16::from_le_bytes([b[1], b[2]])),
            _ => return None,
        })
    }

    /// Several, one after the other.
    pub fn pack(deals: &[Deal]) -> Vec<u8> {
        deals.iter().flat_map(|d| d.bytes()).collect()
    }

    /// `None` if they are no such thing.
    pub fn unpack(b: &[u8]) -> Option<Vec<Deal>> {
        let all = b.chunks(LEN);
        all.map(|c| Deal::read(c.try_into().ok()?)).collect()
    }
}

/// The first of an agent's eight that is empty; 8 for none (0x234A0).
pub(crate) fn free(r: &Recruit) -> u8 {
    r.weapons.iter().position(|w| w.0 == 0).unwrap_or(8) as u8
}

/// A thing taken from the eight; the rest move up.
pub(crate) fn take(w: &mut Carried, slot: usize) -> (u8, i16) {
    let taken = std::mem::take(&mut w[slot]);
    for k in 0..7 {
        if w[k].0 == 0 {
            w.swap(k, k + 1);
        }
    }
    taken
}

impl Campaign {
    /// The local player's agents.
    pub(crate) fn mine(&mut self) -> &mut [Recruit; 18] {
        &mut self.rosters[self.calendar.local as usize]
    }

    /// The agent of a place, as a row of the roster.
    pub(crate) fn who(&self, place: u8) -> Who {
        let row = self.slots[place as usize];
        Who { place, row }
    }

    // (Those that may come to nothing say whether they did.)

    /// 0x23120: a thing built into the agent of a place, if the money is
    /// there and the agent has not that very thing.
    pub(crate) fn buy_mod(&mut self, item: u8, place: u8) -> bool {
        let Some(m) = MODS.get((item as usize).wrapping_sub(1)) else {
            return false;
        };
        if m.price > self.calendar.money {
            return false;
        }
        let row = self.slots[place as usize] as usize;
        let agent = &mut self.mine()[row];
        if agent.health <= -1 {
            return false;
        }
        // Legs, arms, chest, heart, eyes, brain: three levels each, two
        // bits of the agent's word each.
        let (level, shift) = match item {
            1..=3 => (item, 1),
            4..=6 => (item - 3, 3),
            7..=9 => (item - 6, 5),
            10..=12 => (item - 9, 7),
            13..=15 => (item - 12, 11),
            _ => (item - 15, 9),
        };
        let (bits, mask) = ((level as u16) << shift, 3u16 << shift);
        if agent.mods & mask == bits {
            return false;
        }
        agent.mods = (agent.mods & !mask) | bits;
        self.calendar.money -= m.price;
        true
    }

    /// 0x23370: a thing for the agent of a place to carry, full, if the
    /// money is there and one of its eight is empty.
    pub(crate) fn buy_weapon(&mut self, item: u8, place: u8) -> bool {
        let gear = Gear::of(self.edition());
        let Some(w) = gear.weapons.get((item as usize).wrapping_sub(1)) else {
            return false;
        };
        let price = self.calendar.research.prices[item as usize - 1] as u32;
        let (money, row) = (self.calendar.money, self.slots[place as usize] as usize);
        let agent = &mut self.mine()[row];
        let k = free(agent) as usize;
        if price > money || k >= 8 || agent.health <= -1 {
            return false;
        }
        agent.weapons[k] = (item, w.shots);
        self.calendar.money = money.wrapping_sub(price);
        true
    }

    /// Of 0x2201C, SELL: for the price of `item`, the thing looked at, or a quarter of it when
    /// what is sold is short of shots.
    pub(crate) fn sell(&mut self, row: usize, slot: usize, item: u8) {
        let gear = Gear::of(self.edition());
        let of = (item as usize).wrapping_sub(1);
        let prices = &self.calendar.research.prices;
        let price = prices.get(of).copied().unwrap_or(0);
        let w = &mut self.mine()[row].weapons;
        let (kind, shots) = w[slot];
        let full = gear.reload_full[kind as usize] as i32;
        let gain = if (shots as i32) < full {
            price.wrapping_mul(25) / 100
        } else {
            price
        };
        w[slot] = (0, 0);
        for k in slot..7 {
            w[k] = w[k + 1];
            w[k + 1] = (0, 0);
        }
        self.calendar.money = self.calendar.money.wrapping_add(gain as u32);
    }

    /// RELOAD: a carried thing filled as `item`, the thing looked at, is.
    pub(crate) fn reload(&mut self, row: usize, slot: usize, item: u8) -> bool {
        let gear = Gear::of(self.edition());
        let of = |kind: u8| gear.weapons.get((kind as usize).wrapping_sub(1));
        let (kind, shots) = self.mine()[row].weapons[slot];
        let (Some(looked), Some(own)) = (of(item), of(kind)) else {
            return false;
        };
        let cost = ((looked.shots as i32 - shots as i32) as u32).wrapping_mul(looked.shot_price);
        let done = self.calendar.research.weapons[kind as usize - 1] == DONE;
        let sold = cost <= self.calendar.money && shots < own.shots && done;
        if sold {
            self.calendar.money -= cost;
            self.mine()[row].weapons[slot].1 = looked.shots;
        }
        sold
    }

    /// Everything an agent carries filled, as far as the money goes.
    pub(crate) fn reload_all(&mut self, row: usize) {
        let gear = Gear::of(self.edition());
        for slot in 0..8 {
            let (kind, shots) = self.mine()[row].weapons[slot];
            if kind == 0 {
                continue;
            }
            let kind = kind as usize;
            let (full, short) = (gear.reload_full[kind], gear.reload_full[kind] as i32);
            let short = short - shots as i32;
            let cost = (gear.reload_price[kind] as u32).wrapping_mul(short as u32);
            let done = self.calendar.research.weapons[kind - 1] == DONE;
            if cost <= self.calendar.money && short > 0 && done {
                self.calendar.money -= cost;
                self.mine()[row].weapons[slot].1 = full as i16;
            }
        }
    }

    /// A line of the roster: its agent into a place, unless it has a place already.
    pub(crate) fn assign(&mut self, place: u8, row: u8) -> bool {
        let before = self.slots[place as usize] as usize;
        if row >= 18 || self.slots.contains(&row) || self.mine()[row as usize].health <= -1 {
            return false;
        }
        if self.mine()[before].place != 0 {
            self.team_count = self.team_count.wrapping_sub(1);
        }
        self.mine()[before].place = 0;
        self.slots[place as usize] = row;
        self.team_count = self.team_count.wrapping_add(1);
        self.mine()[row as usize].place = place + 1;
        true
    }

    /// A place's agent out of the team, or into it. The last one stays.
    pub(crate) fn along(&mut self, place: u8, comes: bool) -> bool {
        let row = self.slots[place as usize] as usize;
        let last = self.team_count == 1;
        let agent = &mut self.mine()[row];
        if agent.health <= -1 || (agent.place != 0) == comes || (last && !comes) {
            return false;
        }
        agent.place = if comes { place + 1 } else { 0 };
        self.team_count = match comes {
            true => self.team_count.wrapping_add(1),
            false => self.team_count.wrapping_sub(1),
        };
        true
    }

    /// 0x28FE0: a territory's tax for tomorrow, if it is the player's and in peace.
    pub(crate) fn tax(&mut self, t: u8, by: i8) -> bool {
        let local = self.calendar.local;
        let Some(t) = self.calendar.territories.get_mut(t as usize) else {
            return false;
        };
        let own = t.owner == local && t.mood != 0xFF;
        if own {
            t.next_tax = t.next_tax.wrapping_add(by).clamp(0, 100);
        }
        own
    }

    /// The map's C key.
    pub(crate) fn claim(&mut self, t: u8) {
        self.calendar.territories[t as usize].owner = self.calendar.local;
    }

    /// The next part of a briefing's words, or the next better map, if it is to be had for less
    /// than there is.
    pub(crate) fn buy_info(&mut self, t: u8, cost: u32) -> bool {
        let paid = self.pay(cost);
        self.info[t as usize] += paid as u8;
        paid
    }
    pub(crate) fn buy_enhance(&mut self, t: u8, cost: u32) -> bool {
        let paid = self.pay(cost);
        self.enhance[t as usize] += paid as u8;
        paid
    }
    fn pay(&mut self, cost: u32) -> bool {
        let paid = cost != 0 && cost < self.calendar.money;
        if paid {
            self.calendar.money -= cost;
        }
        paid
    }

    /// What another player has done to a copy of this campaign done to it: with the agents that
    /// are for that one to do something with, and with all that is everybody's. Whatever is not
    /// so (any more), or cannot be had, is passed over; the copy is put right afterwards.
    pub fn deal(&mut self, deal: Deal, seat: Seat) {
        let hands = self.hands(seat);
        let there = |c: &mut Campaign, w: Who| {
            let place = w.place as usize;
            hands.get(place) == Some(&true) && c.slots[place] == w.row
        };
        let carried = |c: &mut Campaign, w: Who, t: Thing| {
            let slot = t.slot as usize;
            t.kind != 0
                && there(c, w)
                && c.mine()[w.row as usize].weapons.get(slot) == Some(&(t.kind, t.shots))
        };
        let done = |progress: &[u16], n: u8| {
            let n = (n as usize).checked_sub(1);
            n.and_then(|n| progress.get(n)) == Some(&DONE)
        };
        match deal {
            Deal::Mod(w, n) if there(self, w) && done(&self.calendar.research.mods, n) => {
                self.buy_mod(n, w.place);
            }
            Deal::Weapon(w, n) if there(self, w) && done(&self.calendar.research.weapons, n) => {
                self.buy_weapon(n, w.place);
            }
            Deal::Sell(w, t) if carried(self, w, t) => {
                self.sell(w.row as usize, t.slot as usize, t.kind);
            }
            Deal::Reload(w, t) if carried(self, w, t) => {
                self.reload(w.row as usize, t.slot as usize, t.kind);
            }
            Deal::ReloadAll(w) if there(self, w) => self.reload_all(w.row as usize),
            Deal::Give(w, t, to) if carried(self, w, t) => {
                let held = take(&mut self.mine()[w.row as usize].weapons, t.slot as usize);
                let to = self.slots.get(to as usize).map_or(w.row, |&row| row);
                let room = |r: &Recruit| r.name != 0xFF && free(r) < 8;
                let to = if room(&self.mine()[to as usize]) {
                    to
                } else {
                    w.row
                };
                let to = &mut self.mine()[to as usize];
                // (There is room: it has just come from there.)
                let k = free(to) as usize;
                to.weapons[k] = held;
            }
            Deal::Assign(w, row) if there(self, w) => {
                self.assign(w.place, row);
            }
            Deal::Research(kind, n) => {
                let r = &mut self.calendar.research;
                let progress = match kind {
                    1 => r.mods.get(n as usize),
                    2 => r.weapons.get(n as usize),
                    _ => None,
                };
                if progress.is_some_and(|&p| p < DONE) {
                    r.begin(kind, n as usize);
                }
            }
            Deal::Along(w, comes) if there(self, w) => {
                self.along(w.place, comes);
            }
            Deal::Tax(t, by) if matches!(by, -10 | -1 | 1 | 10) => {
                self.tax(t, by);
            }
            // (What it costs is in the mission's words: `Menu::deal` looks.)
            Deal::Info(t, had, cost) if self.info.get(t as usize) == Some(&had) => {
                self.buy_info(t, cost);
            }
            Deal::Enhance(t, had, cost) if self.enhance.get(t as usize) == Some(&had) => {
                self.buy_enhance(t, cost);
            }
            Deal::Claim(t) if self.cheat && t < 50 => self.claim(t),
            Deal::Fund(more) if self.calendar.research.kind != 0 => {
                self.calendar.research.fund(more);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "deal_tests.rs"]
mod tests;
