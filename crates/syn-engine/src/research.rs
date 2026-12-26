//! Research: how far it has come on every thing there is to build into an
//! agent or to give one to carry, and what it works on (MAIN.EXE 0x55594
//! on, with fields of the things' records). It works by the hour of the
//! calendar (0x35E20, from 0x1891C), in the screens between missions and
//! in a mission alike.
//!
//! The tables of the things themselves are `syn-menu`'s (`gear`); here are
//! those of their fields research goes by.

use crate::Edition;

/// How far research on a thing has come at the end of every hour it was
/// worked on: ten days of 24 words. The next empty word is where it goes on.
pub type Chart = [u16; 240];

/// Progress: all there is to find out; nobody can begin on it yet.
pub const DONE: u16 = 0x960;
pub const CLOSED: u16 = 0xFFFF;

/// +0 of the things to carry is 0xFE for those that are not in the game.
pub const LEFT_OUT: [usize; 6] = [13, 14, 15, 17, 18, 19];

/// 0x55594: what became of the last hour's work.
pub mod state {
    pub const GOES_ON: u8 = 0;
    /// It has come to its end, which has not been taken note of yet.
    pub const ENDED: u8 = 1;
    /// There is none.
    pub const IDLE: u8 = 2;
    /// There was not the money for it.
    pub const UNPAID: u8 = 3;
}

/// +0x1EA of the things to build in: the thing (its number, from 0; 0 none)
/// research can begin on once this one is done.
#[rustfmt::skip]
pub const NEXT_MOD: [u8; 18] = [0, 2, 0, 0, 5, 0, 0, 8, 0, 0, 11, 0, 0, 14, 0, 0, 17, 0];

/// +6: a hundredth of the most an hour's work on it costs.
#[rustfmt::skip]
pub const MOD_UNIT: [u16; 18] = [37, 185, 370, 37, 185, 370, 50, 250, 500, 29, 145, 290, 29, 145, 290, 29, 145, 290];

/// The tables research goes by that are not the same in both games.
#[derive(Debug)]
pub struct Tables {
    /// 0x5B474 and 0x5B498 (AR 0x7043E): progress in a new game.
    pub mods_at_start: [u16; 18],
    pub weapons_at_start: [u16; 20],
    /// +1 of the things to carry: what each costs — below nought until one
    /// has been handed in or found out about, which makes it a price.
    pub prices_at_first: [i32; 20],
    /// +0x1F3: the thing to carry research can begin on once this one is
    /// done, as `NEXT_MOD` has it.
    pub next_weapon: [u8; 20],
    /// +0xD: a hundredth of the most an hour's work on it costs.
    pub weapon_unit: [u16; 20],
    /// 0x5B830: +0x1F4 in a new game: what a thing to carry nobody has had
    /// in hands is called; 0: by its name.
    pub disguise: [u8; 20],
}

#[rustfmt::skip]
static TABLES: Tables = Tables {
    mods_at_start: [0x960, 0x0, 0xffff, 0x960, 0x0, 0xffff, 0x960, 0x0, 0xffff, 0x960, 0x0, 0xffff, 0x960, 0x0, 0xffff, 0x960, 0x0, 0xffff],
    weapons_at_start: [0x960, 0x960, 0xffff, 0x960, 0x0, 0xffff, 0x0, 0x0, 0xffff, 0x960, 0x960, 0xffff, 0x0, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff],
    prices_at_first: [5000, 0, -50000, 250, -750, -10000, -35000, -1500, -1000, 500, 500, -25000, -1000, -1000, -1000, 100, -8000, -6000, -7000, 1],
    next_weapon: [0, 0, 0, 0, 5, 0, 2, 8, 11, 12, 0, 0, 16, 16, 16, 0, 0, 0, 0, 0],
    weapon_unit: [1, 1, 625, 0, 4, 83, 333, 10, 6, 25, 4, 375, 83, 83, 83, 0, 125, 104, 114, 1],
    disguise: [0, 0, 2, 0, 1, 1, 2, 3, 3, 4, 0, 3, 4, 4, 4, 0, 4, 4, 4, 4],
};

/// Everything is known but the air raid and the clone shield (after the
/// Gauss gun and the energy shield), and every price is.
#[rustfmt::skip]
static REVOLT_TABLES: Tables = Tables {
    mods_at_start: [0x960; 18],
    weapons_at_start: [0x960, 0x0, 0x960, 0x960, 0x960, 0x960, 0x960, 0x960, 0x960, 0x960, 0x960, 0x960, 0x0, 0xffff, 0xffff, 0xffff, 0x960, 0xffff, 0xffff, 0xffff],
    prices_at_first: [5000, 5000, 50000, 250, 750, 10000, 35000, 1500, 1000, 500, 500, 25000, 9000, 9000, 9000, 100, 8000, 6000, 7000, 1],
    next_weapon: [0, 0, 1, 0, 5, 0, 2, 8, 11, 12, 0, 0, 0, 16, 16, 0, 12, 0, 0, 0],
    weapon_unit: [1, 1250, 625, 0, 4, 83, 333, 10, 6, 25, 4, 375, 250, 250, 250, 0, 125, 104, 114, 1],
    disguise: [0, 2, 2, 0, 1, 1, 2, 3, 3, 4, 0, 3, 4, 4, 4, 0, 4, 4, 4, 4],
};

impl Edition {
    pub fn research(self) -> &'static Tables {
        match self {
            Edition::Syndicate => &TABLES,
            Edition::Revolt => &REVOLT_TABLES,
        }
    }
}

/// 0x5B95C: the ten steps of the funding, in units.
pub const FUNDING: [u16; 10] = [1, 2, 4, 6, 10, 15, 30, 50, 75, 100];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Research {
    pub edition: Edition,
    /// 0x55594 (`state`), 0x55595: what is worked on — 0 nothing, 1 a thing
    /// to build in, 2 a thing to carry — and 0x55596: which.
    pub state: u8,
    pub kind: u8,
    pub item: u8,
    /// 0x55597: the step of `FUNDING`, -1 for none; 0x5559B: the unit.
    pub funding: i32,
    pub unit: u16,
    /// 0x5559D: the chart of what is worked on.
    pub chart: Chart,
    /// Progress of each thing (+8, +0x11), and its chart as it was left
    /// (+0xA, +0x13).
    pub mods: [u16; 18],
    pub weapons: [u16; 20],
    pub mod_charts: [Chart; 18],
    pub weapon_charts: [Chart; 20],
    /// What the things to carry cost and are called.
    pub prices: [i32; 20],
    pub disguise: [u8; 20],
    /// 0x53EE8: the hour last seen.
    pub hour: u8,
}

impl Default for Research {
    /// A program just started.
    fn default() -> Research {
        Research::new(Edition::Syndicate)
    }
}

impl Research {
    /// What a new game has.
    pub fn new(edition: Edition) -> Research {
        let of = edition.research();
        Research {
            edition,
            state: state::IDLE,
            kind: 0,
            item: 0,
            funding: -1,
            unit: 0,
            chart: [0; 240],
            mods: of.mods_at_start,
            weapons: of.weapons_at_start,
            mod_charts: [[0; 240]; 18],
            weapon_charts: [[0; 240]; 20],
            prices: of.prices_at_first,
            disguise: of.disguise,
            hour: 0,
        }
    }
}

impl Research {
    /// The six bytes from 0x55594 that fall in a copy of the world map: the
    /// state, what is worked on, the low three of the funding.
    pub fn head(&self) -> [u8; 6] {
        let f = self.funding.to_le_bytes();
        [self.state, self.kind, self.item, f[0], f[1], f[2]]
    }

    /// The same read. What an hour costs follows from it; the charts and
    /// the progress are not in such a copy, and are a new game's.
    pub fn from_head(b: &[u8]) -> Research {
        let n = b[2] as usize;
        let unit = match b[1] {
            1 => MOD_UNIT.get(n),
            2 => TABLES.weapon_unit.get(n),
            _ => None,
        };
        Research {
            state: b[0],
            kind: if unit.is_some() { b[1] } else { 0 },
            item: b[2],
            funding: i32::from_le_bytes([0, b[3], b[4], b[5]]) >> 8,
            unit: unit.copied().unwrap_or(0),
            ..Research::default()
        }
    }

    /// The types of the things to carry that are found out about.
    pub fn known(&self) -> Vec<u8> {
        let done = (1..).zip(&self.weapons).filter(|w| *w.1 == DONE);
        done.map(|(kind, _)| kind).collect()
    }

    /// 0x23880: a new game. The prices stay as they have become. In a
    /// `rich` one (0x60B43, a cheat's) everything is found out about.
    pub fn restart(&mut self, rich: bool) {
        let before = std::mem::replace(
            self,
            Research {
                prices: self.prices,
                hour: self.hour,
                ..Research::new(self.edition)
            },
        );
        if rich {
            // What is not in the game is passed over.
            for n in LEFT_OUT {
                self.weapons[n] = before.weapons[n];
                self.weapon_charts[n] = before.weapon_charts[n];
                self.disguise[n] = before.disguise[n];
            }
            self.find_everything();
        }
    }

    /// Everything that is in the game found out about, as 0x23CBD and the
    /// cheats of 0x23F10 have it. (What to carry is called by its first
    /// disguise again, as if it were new.)
    fn find_everything(&mut self) {
        self.mods = [DONE; 18];
        self.mod_charts = [[0; 240]; 18];
        for n in (0..20).filter(|n| !LEFT_OUT.contains(n)) {
            self.weapons[n] = DONE;
            self.weapon_charts[n] = [0; 240];
            self.disguise[n] = self.edition.research().disguise[n];
        }
    }

    /// 0x241FA: the same as the cheats have it, with a price for all of it.
    /// What is worked on goes on.
    pub fn give_everything(&mut self) {
        self.find_everything();
        for n in (0..20).filter(|n| !LEFT_OUT.contains(n)) {
            self.prices[n] = self.prices[n].abs();
        }
    }

    /// 0x1890A to 0x18943: the hour is `hour` now; a new one is worked, if
    /// there is work, and paid for.
    pub fn at_hour(&mut self, hour: u8, money: &mut u32) {
        if hour == self.hour {
            return;
        }
        self.hour = hour;
        if matches!(self.state, state::GOES_ON | state::UNPAID) {
            self.state = self.work(money);
        }
    }

    /// What an hour costs as it is funded. (With no funding the original
    /// reads the word before the table, a 0.)
    pub fn cost(&self) -> u32 {
        let step = usize::try_from(self.funding).ok();
        let units = step.and_then(|s| FUNDING.get(s)).copied().unwrap_or(0);
        units as u32 * self.unit as u32
    }

    /// 0x35E20: an hour's work; the state after it.
    fn work(&mut self, money: &mut u32) -> u8 {
        if self.kind == 0 {
            return state::IDLE;
        }
        if self.funding == -1 {
            return state::GOES_ON;
        }
        let cost = self.cost();
        if cost > *money {
            return state::UNPAID;
        }
        *money -= cost;
        // Each step of the funding is 10 more an hour. (No empty hour is left
        // in the chart of a thing found out about with the least funding,
        // all 240 hours of it, and taken up again — its price was still
        // being shown when it was done. The original then writes past the
        // chart, into that of the first thing to build in, which nothing
        // reads: the hours are paid for and never come to an end.)
        let Some(at) = self.chart.iter().position(|&w| w == 0) else {
            return state::GOES_ON;
        };
        let before = if at == 0 { 0 } else { self.chart[at - 1] };
        self.chart[at] = before.wrapping_add((self.funding + 1) as u16 * 10);
        if (self.chart[at] as i16) < DONE as i16 {
            return state::GOES_ON;
        }
        self.found_out(self.kind, self.item as usize);
        match self.kind {
            1 => self.mod_charts[self.item as usize] = self.chart,
            _ => self.weapon_charts[self.item as usize] = self.chart,
        }
        state::ENDED
    }

    /// A thing is found out about, and the one after it can be begun.
    fn found_out(&mut self, kind: u8, n: usize) {
        let (progress, next): (&mut [u16], _) = match kind {
            1 => (&mut self.mods, NEXT_MOD[n]),
            _ => (&mut self.weapons, self.edition.research().next_weapon[n]),
        };
        progress[n] = DONE;
        if next != 0 && progress[next as usize] == CLOSED {
            progress[next as usize] = 0;
        }
    }

    /// 0x36190: the end is taken note of: the chart is the thing's, a thing
    /// to carry has its price, and nothing is worked on.
    pub fn note_end(&mut self) {
        let n = self.item as usize;
        match self.kind {
            1 => self.mod_charts[n] = self.chart,
            2 => {
                self.weapon_charts[n] = self.chart;
                self.prices[n] = self.prices[n].abs();
            }
            _ => {}
        }
        (self.state, self.kind, self.item) = (state::IDLE, 0, 0);
        (self.funding, self.unit, self.chart) = (-1, 0, [0; 240]);
    }

    /// 0x35AAC: work begins on a thing, where it was left, with the least
    /// funding; what was worked on is put by as it is.
    pub fn begin(&mut self, kind: u8, n: usize) {
        match self.kind {
            1 => self.mod_charts[self.item as usize] = self.chart,
            2 => self.weapon_charts[self.item as usize] = self.chart,
            _ => {}
        }
        (self.state, self.kind, self.item) = (state::GOES_ON, kind, n as u8);
        (self.unit, self.chart) = match kind {
            1 => (MOD_UNIT[n], self.mod_charts[n]),
            _ => (
                self.edition.research().weapon_unit[n],
                self.weapon_charts[n],
            ),
        };
        self.funding = 0;
    }

    /// 0x35908: a step more of funding, or one less.
    pub fn fund(&mut self, more: bool) {
        self.funding = match more {
            true => (self.funding + 1).min(9),
            false => (self.funding - 1).max(-1),
        };
    }

    /// 0x1910C to 0x195F5: a weapon of kind `n` brought home. If it is not
    /// sold yet (a price below nought) and not found out about, it goes to
    /// the research department (true): from then on it has its price and
    /// its name, and research on it can begin, a quarter (0x258) further.
    pub fn hand_in(&mut self, n: usize) -> bool {
        if n >= self.weapons.len() || !matches!(self.weapons[n], 0 | CLOSED) || self.prices[n] >= 0
        {
            return false;
        }
        self.prices[n] = -self.prices[n];
        self.weapons[n] = 0;
        self.disguise[n] = 0;
        // Its chart is the going one if research is on the thing of its
        // number — whichever of the two lists that is of, as the original
        // has it.
        let going = n == self.item as usize;
        let chart = match going {
            true => &mut self.chart,
            false => &mut self.weapon_charts[n],
        };
        let Some(at) = chart.iter().position(|&w| w == 0) else {
            return true;
        };
        let before = if at == 0 { 0 } else { chart[at - 1] };
        chart[at] = before.wrapping_add(0x258);
        if chart[at] as i16 >= DONE as i16 {
            self.found_out(2, n);
            if going {
                self.note_end();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_hour_is_worked_once_and_paid_for() {
        let mut r = Research::default();
        let mut money = 1_000;
        // Nothing to work on: the hours go by.
        r.at_hour(1, &mut money);
        assert_eq!((r.state, r.hour, money), (state::IDLE, 1, 1_000));
        // The second legs (185 a unit), at the third step: 4 units, 740 an
        // hour, and 30 of 2400.
        r.begin(1, 1);
        r.fund(true);
        r.fund(true);
        r.at_hour(1, &mut money);
        assert_eq!((money, r.chart[0]), (1_000, 0));
        r.at_hour(2, &mut money);
        assert_eq!((money, r.chart[..2].to_vec()), (260, vec![30, 0]));
        // Not enough for the next: it waits, and goes on with money.
        r.at_hour(3, &mut money);
        assert_eq!((r.state, money, r.chart[1]), (state::UNPAID, 260, 0));
        money = 740;
        r.at_hour(4, &mut money);
        assert_eq!((r.state, money, r.chart[1]), (state::GOES_ON, 0, 60));
        // With no funding an hour costs and brings nothing.
        (0..5).for_each(|_| r.fund(false));
        assert_eq!((r.funding, r.cost()), (-1, 0));
        r.at_hour(5, &mut money);
        assert_eq!((r.state, r.chart[2]), (state::GOES_ON, 0));
    }

    #[test]
    fn research_ends_opens_the_next_and_is_noted() {
        let mut r = Research::default();
        let mut money = 1_000_000;
        // The most, 100 of 2400 an hour: 24 hours.
        r.begin(1, 1);
        (0..12).for_each(|_| r.fund(true));
        assert_eq!((r.funding, r.cost(), r.mods[2]), (9, 18_500, CLOSED));
        for h in 0..24u8 {
            assert_eq!(r.state, state::GOES_ON);
            r.at_hour(h + 1, &mut money);
        }
        assert_eq!((r.state, money), (state::ENDED, 1_000_000 - 24 * 18_500));
        assert_eq!((r.mods[1], r.mods[2]), (DONE, 0));
        // Till it is noted no more is worked or paid.
        r.at_hour(25, &mut money);
        assert_eq!(money, 1_000_000 - 24 * 18_500);
        r.note_end();
        assert_eq!(
            (r.state, r.kind, r.funding, r.unit),
            (state::IDLE, 0, -1, 0)
        );
        assert_eq!(
            (r.mod_charts[1][23], r.mod_charts[1][24], r.chart[0]),
            (2400, 0, 0)
        );
    }

    #[test]
    fn a_thing_done_can_be_taken_up_again() {
        let mut r = Research::default();
        let mut money = 1_000_000;
        // With the most funding: the 25th hour ends it at once.
        r.begin(1, 1);
        r.funding = 9;
        (1..=24).for_each(|h| r.at_hour(h, &mut money));
        r.note_end();
        r.begin(1, 1);
        r.at_hour(25, &mut money);
        assert_eq!((r.state, r.chart[24]), (state::ENDED, 2410));
        // With the least, all 240 hours of the chart are full: every hour
        // is paid (a unit, 185) and nothing comes of it.
        r.begin(1, 4);
        (0..240).for_each(|h| r.at_hour(h % 24, &mut money));
        assert_eq!((r.state, r.chart[239]), (state::ENDED, 2400));
        r.note_end();
        r.begin(1, 4);
        let before = money;
        (0..5).for_each(|h| r.at_hour(h, &mut money));
        assert_eq!((r.state, before - money), (state::GOES_ON, 5 * 185));
    }

    #[test]
    fn what_was_worked_on_is_put_by_and_taken_up_again() {
        let mut r = Research::default();
        let mut money = 10_000;
        r.begin(2, 4);
        r.at_hour(1, &mut money);
        r.begin(1, 1);
        assert_eq!((r.weapon_charts[4][0], r.chart[0], r.unit), (10, 0, 185));
        r.at_hour(2, &mut money);
        r.begin(2, 4);
        assert_eq!(
            (r.mod_charts[1][0], r.chart[..2].to_vec(), r.funding),
            (10, vec![10, 0], 0)
        );
        // A new game forgets all of it, but not a price that was found out.
        r.hand_in(5);
        r.restart(false);
        assert_eq!((r.kind, r.weapon_charts[4][0], r.hour), (0, 0, 2));
        assert_eq!((r.prices[5], r.weapons[5]), (10_000, CLOSED));
    }

    #[test]
    fn what_a_copy_of_the_map_holds_of_it_is_read_back() {
        let mut r = Research::default();
        assert_eq!(r.head(), [2, 0, 0, 0xFF, 0xFF, 0xFF]);
        assert_eq!(Research::from_head(&r.head()), r);
        r.begin(2, 6);
        r.fund(true);
        assert_eq!(r.head(), [0, 2, 6, 1, 0, 0]);
        assert_eq!(Research::from_head(&r.head()), r);
    }

    #[test]
    fn a_weapon_handed_in_can_be_the_last_quarter() {
        // An hour's work at three quarters: 0x708 + 0x258 = 0x960. The
        // flamer (number 7) opens number 8.
        let mut r = Research::default();
        r.weapon_charts[7][0] = 0x708;
        assert!(r.hand_in(7));
        assert_eq!(r.weapon_charts[7][..3], [0x708, 0x960, 0]);
        assert_eq!((r.weapons[7], r.weapons[8], r.prices[7]), (DONE, 0, 1_500));
        // Not twice.
        assert!(!r.hand_in(7));
        // The same with work going on on it: that ends.
        let mut r = Research::default();
        r.begin(2, 7);
        r.chart[..2].copy_from_slice(&[0x100, 0x708]);
        assert!(r.hand_in(7));
        assert_eq!(r.weapon_charts[7][..4], [0x100, 0x708, 0x960, 0]);
        assert_eq!((r.state, r.kind, r.chart[0]), (state::IDLE, 0, 0));
    }
}
