//! The cheats that go by a name (MAIN.EXE 0x23F10): what the company is
//! called, or the player, looked at when the screens names can come from
//! are left — configure company, and load and save.

use crate::campaign::{Campaign, Name, RICHES};
use crate::gear::Gear;
use syn_engine::newgame::a_name;

/// What COOPER TEAM arms each of its agents with, by type; and in *American
/// Revolt* (AR 0x24960).
const ARMS: [u8; 8] = [6, 6, 1, 12, 17, 17, 7, 7];
const REVOLT_ARMS: [u8; 8] = [6, 6, 1, 12, 3, 3, 3, 3];

impl Campaign {
    /// Whether the company or the player is called something.
    fn called(&self) -> impl Fn(&str) -> bool {
        let look = &self.looks[self.calendar.local as usize];
        let names = [look.company, look.person];
        move |name| {
            let is = |n: &Name| n.letters().eq_ignore_ascii_case(name.as_bytes());
            names.iter().any(is)
        }
    }

    /// The word of the first cheat of a mission, and of the map's C key.
    fn again(&self) -> &'static str {
        match self.edition().revolt() {
            true => "JOLLY WOLLY",
            false => "DO IT AGAIN",
        }
    }

    /// Where these names let the player go, and whether they do C: of a campaign that has come
    /// from another machine, with nothing given again.
    pub(crate) fn allow(&mut self) {
        let called = self.called();
        let every = ["NUK THEM", "TO THE TOP", "COOPER TEAM"];
        self.all_open = every.into_iter().any(&called);
        self.cheat = called(self.again());
    }

    /// 0x23F10. What an earlier name let the player do is over, unless it
    /// is still the name; what it gave stays.
    pub(crate) fn cheats(&mut self) {
        let local = self.calendar.local as usize;
        let called = self.called();
        (self.all_open, self.calendar.fast) = (called("NUK THEM"), called("WATCH THE CLOCK"));
        (self.rich, self.cheat) = (called("ROB A BANK"), called(self.again()));
        if self.rich {
            self.calendar.money = RICHES;
        }
        let team = called("COOPER TEAM");
        let any = self.all_open || self.calendar.fast || self.rich || self.cheat;
        if let Some(n) = self
            .network
            .as_mut()
            .filter(|_| any || team || called("TO THE TOP"))
        {
            n.state = 0;
        }
        if !team && !called("TO THE TOP") {
            return;
        }
        (self.all_open, self.rich, self.calendar.money) = (true, true, RICHES);
        self.calendar.research.give_everything();
        if !team {
            return;
        }
        let arms = match self.edition().revolt() {
            true => REVOLT_ARMS,
            false => ARMS,
        };
        let full = Gear::of(self.edition()).reload_full;
        let roster = &mut self.rosters[local];
        for r in 0..roster.len() {
            let name = a_name(&mut self.rng, |n| roster.iter().any(|e| e.name == n));
            let agent = &mut roster[r];
            (agent.name, agent.health, agent.mods) = (name, 0x10, 0x1FFF);
            agent.weapons = arms.map(|kind| (kind, full[kind as usize] as i16));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(company: &str, person: &str) -> Campaign {
        let mut g = Campaign::start();
        let name = |s: &str| {
            let mut n = Name::default();
            n.0[..s.len()].copy_from_slice(s.as_bytes());
            n
        };
        (g.looks[0].company, g.looks[0].person) = (name(company), name(person));
        g.cheats();
        g
    }

    #[test]
    fn a_name_turns_its_cheat_on_and_another_off_again() {
        let g = named("EUROCORP", "");
        assert_eq!((g.all_open, g.cheat, g.rich), (false, false, false));
        let mut g = named("", "nuk them");
        assert!(g.all_open && !g.calendar.fast && !g.rich);
        g.looks[0].person = Name::default();
        g.cheats();
        assert!(!g.all_open);
        assert!(named("WATCH THE CLOCK", "").calendar.fast);
        // Two at once, one by each name.
        let g = named("DO IT AGAIN", "ROB A BANK");
        assert!(g.cheat && g.rich && !g.all_open);
        assert_eq!(g.calendar.money, 100_000_000);
        assert_eq!(g.calendar.research.known(), [1, 2, 4, 10, 11]);
    }

    #[test]
    fn to_the_top_finds_everything_and_cooper_arms_the_team() {
        let g = named("TO THE TOP", "");
        let r = &g.calendar.research;
        // All that is in the game: 1 to 13 and 17.
        assert_eq!(r.known(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 17]);
        assert_eq!(
            (r.mods, r.prices[2], r.prices[13]),
            ([0x960; 18], 50_000, -1_000)
        );
        assert_eq!(g.rosters[0], Campaign::start().rosters[0]);
        let mut g = named("", "COOPER TEAM");
        let team = &g.rosters[0];
        assert!(team.iter().all(|a| (a.health, a.mods) == (16, 0x1FFF)));
        assert_eq!(team[17].weapons[..3], [(6, 499), (6, 499), (1, 50)]);
        let mut names: Vec<u8> = team.iter().map(|a| a.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 18);
        // A new game under such a name begins rich, but with a new team.
        g.restart();
        assert_eq!(
            (g.calendar.money, g.calendar.research.weapons[2]),
            (100_000_000, 0x960)
        );
        assert_eq!(g.rosters[0][8].health, -1);
        assert!(g.looks[0].person.letters().is_empty());
    }

    #[test]
    fn the_data_disk_has_another_name_and_forgets_with_a_new_game() {
        let mut g = Campaign::start_of(syn_engine::Edition::Revolt);
        g.network.as_mut().unwrap().state = 2;
        g.looks[0].company.0[..11].copy_from_slice(b"DO IT AGAIN");
        g.cheats();
        assert!(!g.cheat && g.network.as_ref().unwrap().state == 2);
        g.looks[0].company.0[..12].copy_from_slice(b"JOLLY WOLLY\0");
        g.looks[0].person.0[..11].copy_from_slice(b"COOPER TEAM");
        g.cheats();
        assert!(g.cheat && g.rich && g.network.as_ref().unwrap().state == 0);
        // Its time bomb and its raid are found out about.
        assert_eq!(g.calendar.research.known().len(), 14);
        assert_eq!(
            g.rosters[0][17].weapons[..4],
            [(6, 499), (6, 499), (1, 50), (12, 199)]
        );
        g.restart();
        assert!(!g.cheat && !g.rich && !g.all_open);
        assert_eq!(
            (g.calendar.money, g.looks[0].company),
            (250_000, Name::default())
        );
        assert_eq!(g.calendar.research.weapons[1], 0);
    }

    #[test]
    fn the_data_disks_cooper_team_has_its_own_arms() {
        let mut g = Campaign::start_of(syn_engine::Edition::Revolt);
        g.looks[0].company.0[..11].copy_from_slice(b"COOPER TEAM");
        g.cheats();
        // As read out of the running original.
        let (uzi, persuader, bomb, gauss) = ((6, 499), (1, 50), (12, 199), (3, 2));
        let arms = [uzi, uzi, persuader, bomb, gauss, gauss, gauss, gauss];
        assert!(g.rosters[0].iter().all(|a| a.weapons == arms));
    }
}
