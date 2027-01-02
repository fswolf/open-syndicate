//! The campaign as it goes to the others who are to play its next mission too: a
//! saved game (`record`), and behind it what a mission reads or changes that is
//! in none. Whoever has got it goes on from where its owner is, and sees the
//! same debriefing.

use crate::campaign::Campaign;
use crate::record;
use crate::world::{NAMES, PLACES};
use syn_engine::calendar::Territory;
use syn_engine::language::{Language, Tongue};
use syn_engine::network::PLAYERS;
use syn_engine::Edition;

/// What is behind the saved game: the random numbers, the territory picked and the
/// one the player is in, the mission and the day gone on, the team's number, the
/// passes, whether time runs fast, the bytes after the map's table, the territories taken, the hour research was last at.
const MORE: usize = 2 + 1 + 1 + 2 + 4 + 1 + 4 + 1 + 10 + PLAYERS + 1;

pub fn pack(game: &Campaign) -> Vec<u8> {
    let mut b = record::write(game, &[0; 20]);
    let c = &game.calendar;
    b.extend(game.rng.0.to_le_bytes());
    b.extend([game.picked, c.here]);
    b.extend(game.mission.to_le_bytes());
    b.extend(game.went.to_le_bytes());
    b.push(game.team_count);
    b.extend(c.passes.to_le_bytes());
    b.push(c.fast as u8);
    b.extend(c.after.to_bytes());
    b.extend(c.taken);
    b.push(c.research.hour);
    b
}

/// If it is no such thing, why. (The mission in it is 0 as long as none has been gone to.)
pub fn unpack(edition: Edition, bytes: &[u8]) -> Result<Campaign, &'static str> {
    let len = record::len(edition);
    if bytes.len() != len + MORE {
        return Err("it is not as long as it should be");
    }
    let mut game = Campaign::start_of(edition);
    record::read(&mut game, &bytes[..len])?;
    let b = &bytes[len..];
    let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    let dword = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    game.rng.0 = word(0);
    (game.picked, game.mission) = (b[2], word(4));
    (game.went, game.team_count) = (dword(6), b[10]);
    let c = &mut game.calendar;
    (c.here, c.passes, c.fast) = (b[3], dword(11), b[15] != 0);
    c.after = Territory::from_bytes(&b[16..26]);
    c.taken.copy_from_slice(&b[26..34]);
    c.research.hour = b[34];
    game.allow();
    let c = &game.calendar;
    let there = (game.picked as usize) < PLACES.len()
        && (c.here as usize) < PLACES.len()
        && game.mission <= 50
        && c.after.owner < 8;
    match there {
        true => Ok(game),
        false => Err("there is no such mission"),
    }
}

/// The territory a mission is in, as the campaign counts them.
pub fn territory(mission: u16) -> Option<usize> {
    PLACES.iter().position(|p| p.mission as u16 == mission)
}

/// Where a mission is, as today's letters have it: "Western Europe".
pub fn place(mission: u16) -> Option<String> {
    let p = PLACES.iter().find(|p| p.mission as u16 == mission)?;
    let name = NAMES.get(p.name as usize)?[Tongue {
        language: Language::English,
        revolt: false,
    }];
    let words = name.split(|&c| c == b' ').map(|w| {
        let lower = w.get(1..).unwrap_or_default().to_ascii_lowercase();
        let all = [w.get(..1).unwrap_or_default(), &lower].concat();
        String::from_utf8_lossy(&all).into_owned()
    });
    Some(words.collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn_engine::calendar::MISSION_DAY;

    #[test]
    fn all_a_mission_reads_comes_out_as_it_went_in() {
        for edition in [Edition::Syndicate, Edition::Revolt] {
            let mut g = Campaign::start_of(edition);
            // Two weeks on, with something of everything changed.
            for _ in 0..14 * MISSION_DAY {
                g.calendar.pass(&mut g.rng, MISSION_DAY);
            }
            (g.picked, g.calendar.here, g.mission) = (14, 14, 2);
            (g.went, g.team_count, g.calendar.fast) = (31_000, 3, true);
            g.rosters[0][1].place = 0;
            g.rosters[0][2].health = 9;
            g.looks[0].colour = 5;
            g.looks[0].company.0[..3].copy_from_slice(b"ABC");
            g.info[14] = 2;
            g.players[2].selected = 3;
            g.computer[4] = true;
            g.calendar.after = Territory::from_bytes(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
            let mut got = unpack(edition, &pack(&g)).unwrap();
            // (What only this machine's screens have is its own.)
            got.shelf = g.shelf.clone();
            // (Too much to be printed.)
            let (a, b) = (got.into_mission(), g.into_mission());
            assert!(a.0 == b.0 && a.2 == b.2);
            assert_eq!(a.1.to_world_file(), b.1.to_world_file());
            assert!(a.1.research == b.1.research, "research");
            assert!(got.calendar == g.calendar, "calendar");
            assert_eq!(got.looks, g.looks);
            assert!(got == g);
        }
    }

    /// What a name allows is allowed on the other machine, and gives nothing there again.
    #[test]
    fn a_cheats_name_comes_along() {
        let mut g = Campaign::start();
        for (name, open, cheat) in [
            ("nuk them", true, false),
            ("DO IT AGAIN", false, true),
            ("COOPER TEAM", true, false),
            ("ACME", false, false),
        ] {
            g.looks[0].person = Default::default();
            g.looks[0].person.0[..name.len()].copy_from_slice(name.as_bytes());
            let got = unpack(Edition::Syndicate, &pack(&g)).unwrap();
            assert_eq!((got.all_open, got.cheat), (open, cheat), "{name}");
            assert_eq!(got.calendar.money, g.calendar.money);
        }
    }

    #[test]
    fn what_is_no_campaign_is_not_taken() {
        let good = pack(&{
            let mut g = Campaign::start();
            g.mission = 1;
            g
        });
        let read = |b: &[u8]| unpack(Edition::Syndicate, b).map(|g| g.mission);
        assert_eq!(read(&good), Ok(1));
        assert!(read(&good[1..]).is_err() && read(&[]).is_err());
        assert!(unpack(Edition::Revolt, &good).is_err());
        let more = record::LEN;
        for (at, v) in [(2, 50), (3, 77), (4, 51), (18, 8)] {
            let mut bad = good.clone();
            bad[more + at] = v;
            assert!(read(&bad).is_err(), "{at}");
        }
        // Whatever comes, it is looked at and not fallen over.
        for n in 0..good.len() {
            let mut b = good.clone();
            b[n] ^= 0xFF;
            let _ = read(&b);
        }
    }

    #[test]
    fn a_missions_place_has_a_name() {
        assert_eq!(place(1).as_deref(), Some("Western Europe"));
        assert!((1..=50).all(|n| place(n).is_some_and(|p| p.is_ascii())));
        assert_eq!(place(0), None);
        assert_eq!(place(90), None);
    }
}
