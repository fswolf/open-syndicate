//! Unit tests of the calendar; expectations worked out by hand from 0x18810,
//! 0x18BD0, 0x18CF0 and 0x18D80.
//!
//! The generator from state 0 gives 9439, 45342, 49341; from state 1:
//! 18816, 24159, 55966 (state × 0x24A1 + 0x24DF, 16 bits).

use crate::{
    calendar::{Calendar, Territory, MISSION_DAY, NEIGHBOURS, WORLD_FILE_LEN},
    rng::Rng,
};

/// A world of fifty territories of 46 million, tax 30, that nobody of the
/// eight players owns (owner 9); the local player is 0 and is in territory 0.
pub(crate) fn world() -> Calendar {
    let land = Territory {
        mood: 0,
        owner: 9,
        tax: 30,
        next_tax: 30,
        spare: 0,
        people: 46_000_000,
    };
    Calendar {
        territories: [land; 50],
        after: land,
        local: 0,
        money: 30_000,
        count: 0,
        day: 1,
        year: 85,
        here: 0,
        fast: false,
        passes: 0,
        taken: [0; 8],
        research: Default::default(),
    }
}

#[test]
fn a_day_is_1008_passes() {
    let mut c = world();
    let mut rng = Rng(0);
    // 1007 passes count; nothing is drawn.
    for n in 1..=1007 {
        assert!(!c.pass(&mut rng, MISSION_DAY));
        assert_eq!((c.count, c.passes), (n, n));
    }
    assert_eq!((rng, c.day), (Rng(0), 1));
    // The 1008th is midnight: the count starts again, without this pass.
    assert!(c.pass(&mut rng, MISSION_DAY));
    assert_eq!((c.count, c.passes, c.day, c.year), (0, 1007, 2, 85));
    // Fifty numbers were drawn, one for each territory's people: 500 less a
    // number below 1000 — 9439 gives +61, 45342 gives +158.
    let mut fifty = Rng(0);
    for _ in 0..50 {
        fifty.below(1000);
    }
    assert_eq!(rng, fifty);
    assert_eq!(c.territories[0].people, 46_000_061);
    assert_eq!(c.territories[1].people, 46_000_158);
    // A count already past the day (the menus count to 4032) keeps the rest.
    let mut c = world();
    c.count = 1010;
    assert!(c.pass(&mut rng, MISSION_DAY));
    assert_eq!(c.count, 3);
    let mut c = world();
    c.count = 1010;
    assert!(!c.pass(&mut rng, 0xFC0));
    assert_eq!(c.count, 1011);
    // The last day of the year.
    let mut c = world();
    (c.count, c.day) = (1007, 365);
    c.pass(&mut rng, MISSION_DAY);
    assert_eq!((c.day, c.year), (1, 86));
    // With the byte at 0x60B52 set a pass counts a ninety-sixth of a day.
    let mut c = world();
    c.fast = true;
    c.pass(&mut rng, MISSION_DAY);
    assert_eq!((c.count, c.passes), (10, 10));
}

#[test]
fn moods() {
    let moved = |mood: i16, tax: i8| {
        let mut c = world();
        (c.territories[3].mood, c.territories[3].tax) = (mood, tax);
        c.move_mood(3);
        c.territories[3].mood
    };
    // Half the tax over 30 (toward zero), then 2 toward 30, within 0..=255.
    assert_eq!(moved(0, 30), 2);
    assert_eq!(moved(40, 30), 38);
    assert_eq!(moved(30, 30), 30);
    assert_eq!(moved(0, 50), 12);
    assert_eq!(moved(0, 31), 2);
    assert_eq!(moved(40, 29), 38);
    assert_eq!(moved(40, 27), 37);
    assert_eq!(moved(10, 0), 0);
    assert_eq!(moved(250, 90), 255);
    // A territory of the local player gains 2 for each neighbour that is not
    // the local player's. Territory 0 has neighbours 2 and 9 — read here as
    // records 2 and 9, not 1 and 8.
    assert_eq!(NEIGHBOURS[0], [2, 9, 0, 0, 0, 0, 0, 0]);
    let mut c = world();
    c.territories[0].owner = 0;
    c.move_mood(0);
    assert_eq!(c.territories[0].mood, 6);
    (c.territories[0].mood, c.territories[9].owner) = (0, 0);
    c.move_mood(0);
    assert_eq!(c.territories[0].mood, 4);
    (c.territories[0].mood, c.territories[2].owner) = (0, 0);
    (c.territories[1].owner, c.territories[8].owner) = (3, 3);
    c.move_mood(0);
    assert_eq!(c.territories[0].mood, 2);
    // Territory 32's neighbour is "50": the ten bytes after the table.
    assert_eq!(NEIGHBOURS[32][0], 50);
    let mut c = world();
    c.territories[32].owner = 0;
    c.move_mood(32);
    assert_eq!(c.territories[32].mood, 4);
    (c.territories[32].mood, c.after.owner) = (0, 0);
    c.move_mood(32);
    assert_eq!(c.territories[32].mood, 2);
}

#[test]
fn taxes() {
    // 46 millions at 30: 46 × 14 × 30 / 10; then tomorrow's rate is in force.
    let mut c = world();
    (c.territories[4].owner, c.territories[4].next_tax) = (0, 45);
    assert_eq!((c.collect(4), c.territories[4].tax), (1932, 45));
    // Not from someone else's.
    assert_eq!((c.collect(5), c.territories[5].tax), (0, 30));
    // Nothing — and no change of rate — while the territory the player is in
    // stands at 160 or more.
    let mut c = world();
    (c.territories[4].owner, c.territories[4].next_tax) = (0, 45);
    (c.here, c.territories[7].mood) = (7, 160);
    assert_eq!((c.collect(4), c.territories[4].tax), (0, 30));
    c.territories[7].mood = 159;
    assert_eq!(c.collect(4), 1932);
    // A rate below zero goes through unsigned arithmetic:
    // (46 × 14 × -10 as 32 bits) / 10.
    let mut c = world();
    (c.territories[4].owner, c.territories[4].tax) = (0, -10);
    assert_eq!(c.collect(4), 429_496_085);
    // In a day: the mood of a territory moves before its tax is taken, and
    // the money is the player's.
    let mut c = world();
    c.count = 1007;
    (c.territories[0].owner, c.territories[0].mood) = (0, 156);
    // 156 + 4 for two foreign neighbours, then 2 toward 30: 158 — under 160.
    c.pass(&mut Rng(0), MISSION_DAY);
    assert_eq!((c.territories[0].mood, c.money), (158, 31_932));
}

#[test]
fn the_other_players_spread() {
    // Player 1 has territories 5 and 11. With two, the pick is 1 + a number
    // below 1: the first, 5, whose neighbours are 7, 14, 13 — records 6, 13,
    // 12 here. The first that is not its own is taken on a number below 50
    // out of 100: from state 0 the second number is 45342 → 42.
    assert_eq!(NEIGHBOURS[5], [7, 14, 13, 0, 0, 0, 0, 0]);
    let two = || {
        let mut c = world();
        (c.territories[5].owner, c.territories[11].owner) = (1, 1);
        c
    };
    let mut c = two();
    let mut rng = Rng(0);
    c.takeovers(&mut rng);
    assert_eq!(
        (c.territories[6].owner, c.taken[1], rng),
        (1, 5, Rng(45342))
    );
    assert_eq!(c.taken, [0xFF, 5, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    // From state 1 it is 24159 → 59: not taken.
    let mut c = two();
    let mut rng = Rng(1);
    c.takeovers(&mut rng);
    assert_eq!(
        (c.territories[6].owner, c.taken[1], rng),
        (9, 0xFF, Rng(24159))
    );
    // Its own neighbour is passed over for the next.
    let mut c = world();
    (c.territories[5].owner, c.territories[6].owner) = (1, 1);
    c.takeovers(&mut Rng(0));
    assert_eq!((c.territories[13].owner, c.territories[12].owner), (1, 9));
    // The local player's is left alone, with no number drawn for it, and the
    // neighbours after it are not tried.
    let mut c = two();
    c.territories[6].owner = 0;
    let mut rng = Rng(0);
    c.takeovers(&mut rng);
    assert_eq!(
        (c.territories[13].owner, c.taken[1], rng),
        (9, 0xFF, Rng(9439))
    );
    // With one territory nothing is drawn for the pick. Territory 11 has
    // the neighbour 6 (record 5): 9439 → 39, taken.
    let mut c = world();
    c.territories[11].owner = 1;
    let mut rng = Rng(0);
    c.takeovers(&mut rng);
    assert_eq!(
        (c.territories[5].owner, c.taken[1], rng),
        (1, 11, Rng(9439))
    );
    // The local player does not take part.
    let mut c = world();
    c.territories[11].owner = 0;
    let mut rng = Rng(0);
    c.takeovers(&mut rng);
    assert_eq!((c.territories[5].owner, rng), (9, Rng(0)));
    // The last of a player's territories is never the one picked: with
    // three, the pick is 1 + a number below 2.
    for seed in 0..50 {
        let mut c = world();
        for n in [20, 30, 40] {
            c.territories[n].owner = 2;
        }
        c.takeovers(&mut Rng(seed));
        assert!(matches!(c.taken[2], 0xFF | 20 | 30), "{seed}");
    }
    // A player with all fifty ends the routine: the players after it are not
    // even marked.
    let mut c = world();
    c.territories.iter_mut().for_each(|t| t.owner = 3);
    c.taken = [7; 8];
    let mut rng = Rng(0);
    c.takeovers(&mut rng);
    assert_eq!(
        (c.taken, rng),
        ([0xFF, 0xFF, 0xFF, 0xFF, 7, 7, 7, 7], Rng(0))
    );
}

#[test]
fn the_world_file() {
    let mut c = world();
    (c.territories[49].mood, c.territories[49].people) = (-2, 0x0102_0304);
    (c.here, c.passes, c.count) = (9, 248, 108);
    // What follows the table: four in the team, and research on thing 6 of
    // those to carry going on with no funding.
    c.research.begin(2, 6);
    c.research.fund(false);
    c.after = Territory::from_bytes(&[0, 0, 4, 30, 0, 2, 6, 0xFF, 0xFF, 0xFF]);
    let bytes = c.to_world_file();
    assert_eq!(bytes.len(), WORLD_FILE_LEN);
    assert_eq!(&bytes[490..500], [0xFE, 0xFF, 9, 30, 30, 0, 4, 3, 2, 1]);
    assert_eq!(&bytes[500..510], [0, 0, 4, 30, 0, 2, 6, 0xFF, 0xFF, 0xFF]);
    assert_eq!(Calendar::from_world_file(&bytes), Some(c));
    assert_eq!(Calendar::from_world_file(&bytes[1..]), None);
}

#[test]
fn research_is_worked_by_the_hour_of_whichever_day() {
    for length in [MISSION_DAY, 0xFC0] {
        let mut c = world();
        c.research.begin(1, 0);
        let mut rng = Rng(0);
        // Hour 0 was seen already; hour 1 comes at a 24th of the day, and
        // is worked by the pass that finds the count there.
        (0..length / 24).for_each(|_| _ = c.pass(&mut rng, length));
        assert_eq!((c.money, c.research.chart[0]), (30_000, 0));
        c.pass(&mut rng, length);
        assert_eq!((c.money, c.research.chart[0]), (30_000 - 37, 10));
        // A day later it is hour 1 again, the 25th.
        (0..length).for_each(|_| _ = c.pass(&mut rng, length));
        assert_eq!(
            (c.day, c.research.chart[23], c.research.chart[24]),
            (2, 240, 250)
        );
    }
}
