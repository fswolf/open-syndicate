//! Unit tests of the sounds; expectations from 0x387E0, 0x10360, 0x388F0,
//! 0x10010, 0x3B8A0 and the callers, worked by hand.

use crate::{
    command::Ui,
    ending::bit,
    orders_tests::{gun, man, person},
    panel::Draw,
    sound::{Playback, LOUD},
    testing::flat,
    thing::{flag, Body, Thing},
    World,
};
use syn_formats::anim::{AnimSet, Element, Frame};

const TEAM: u16 = 0x0402;

/// The team in records 0 to 3 and `others`; samples 1 to 6 with ranks 10,
/// 20, 20, 30, 0, 20 — the third and the sixth with the second byte set.
fn world(others: Vec<Thing>) -> World {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, TEAM)).collect();
    things.extend(others);
    let mut w = flat(things);
    w.sounds.rank[1..7].copy_from_slice(&[10, 20, 20, 30, 0, 20]);
    (w.sounds.flag[3], w.sounds.flag[6]) = (1, 1);
    w.sounds.device = true;
    w
}

fn at(mut t: Thing, x: i16, y: i16) -> Thing {
    (t.x, t.y) = (x, y);
    t
}

fn marked(w: &World) -> Vec<(usize, u8)> {
    let asked = w.sounds.asked.iter().enumerate();
    asked
        .filter(|(_, a)| a.0 != 0)
        .map(|(n, a)| (n, a.1))
        .collect()
}

fn clear(w: &mut World) {
    w.sounds.asked = [(0, 0); 256];
}

#[test]
fn a_sample_asked_for() {
    let mut w = world(vec![]);
    w.ask(2, 0x40);
    assert_eq!(marked(&w), [(2, 0x40)]);
    // Again, no louder: nothing changes. Louder: the loudness.
    w.ask(2, 0x40);
    w.ask(2, 0x30);
    assert_eq!(w.sounds.asked[2], (1, 0x40));
    w.ask(2, 0x41);
    assert_eq!(w.sounds.asked[2], (1, 0x41));
    // A sample of rank 0 is not marked.
    w.ask(5, LOUD);
    w.ask(200, LOUD);
    assert_eq!(marked(&w), [(2, 0x41)]);
}

#[test]
fn asked_for_where_a_thing_is() {
    // The view at (0x80, 0x80): the screen's reckoning starts at
    // (0x4000, 0x4000). Someone at (0x4080, 0x4080, 128) — not the local
    // player's (record 8) — is at 0 across and ((0x100 / 2 - 128) >> 3) +
    // 0x10 = 0x10 down: near.
    let mut w = world(vec![man(8, 1), man(9, 1), man(10, 1), man(11, 1)]);
    w.view = (0x80, 0x80);
    let place = |w: &mut World, i: usize, x: i16, y: i16, z: i16| {
        (w.things[i].x, w.things[i].y, w.things[i].z) = (x, y, z);
    };
    let asks = |w: &mut World, i: usize| {
        clear(w);
        w.ask_at(1, i);
        !marked(w).is_empty()
    };
    place(&mut w, 4, 0x4080, 0x4080, 128);
    assert!(asks(&mut w, 4));
    // Across is (dx - dy) >> 3, near from -0x200 to 0x3FF. dx - dy = 0x2000
    // gives 0x400; eight less 0x3FF.
    place(&mut w, 4, 0x6080, 0x4080, 128);
    assert!(!asks(&mut w, 4));
    place(&mut w, 4, 0x6078, 0x4080, 128);
    assert!(asks(&mut w, 4));
    // dx - dy = -0x1000 gives -0x200, near; eight more of y gives -0x201.
    place(&mut w, 4, 0x4080, 0x5080, 128);
    assert!(asks(&mut w, 4));
    place(&mut w, 4, 0x4080, 0x5088, 128);
    assert!(!asks(&mut w, 4));
    // Down is (((dx + dy) / 2 - z) >> 3) + 0x10, near from -0x190 to 0x31F.
    // dx = dy = d, z = 0: (d >> 3) + 0x10 = 0x320 at d = 0x1880.
    place(&mut w, 4, 0x5880, 0x5880, 0);
    assert!(!asks(&mut w, 4));
    place(&mut w, 4, 0x5878, 0x5878, 0);
    assert!(asks(&mut w, 4));
    // The other way: d = -0xD00 gives -0x1A0 + 0x10 = -0x190, near; with
    // z = 8 one less.
    place(&mut w, 4, 0x3300, 0x3300, 0);
    assert!(asks(&mut w, 4));
    place(&mut w, 4, 0x3300, 0x3300, 8);
    assert!(!asks(&mut w, 4));
    // Far away with the view at 0 (down = (0x4080 >> 3) + 0x10 = 0x820):
    // not for record 8, but for any of the local player's eight records.
    w.view = (0, 0);
    place(&mut w, 4, 0x4080, 0x4080, 0);
    assert!(!asks(&mut w, 4));
    assert!(asks(&mut w, 0) && asks(&mut w, 3));
    // With another local player the team's are not its own; record 8 is.
    w.ending.local = 1;
    assert!(!asks(&mut w, 0) && asks(&mut w, 4));
}

#[test]
fn the_things_that_are_the_local_players() {
    // Far from the screen (the view at 0), so only whose it is counts.
    // Things 4 and 5: people records 7 and 8. Thing 6: a weapon. Then a
    // vehicle would never be anyone's (0x10344: types 0, 2 and 5 go
    // straight to the screen test).
    let mut w = world(vec![man(7, 1), man(8, 1), gun(0, 2, 12)]);
    let asks = |w: &mut World, i: usize| {
        clear(w);
        w.ask_at(1, i);
        !marked(w).is_empty()
    };
    assert!(asks(&mut w, 4) && !asks(&mut w, 5));
    // A weapon: by who holds it (+0x20). Nobody: not.
    let hold = |w: &mut World, ptr: u16| {
        if let Body::Weapon(g) = &mut w.things[6].body {
            g.holder = ptr;
        }
    };
    assert!(!asks(&mut w, 6));
    hold(&mut w, person(7));
    assert!(asks(&mut w, 6));
    hold(&mut w, person(8));
    assert!(!asks(&mut w, 6));
    // An effect: by who made it (+0x1C).
    let e = w.make_effect((0x4080, 0x4080, 0)).unwrap();
    let made = |w: &mut World, ptr: u16| w.effect_mut(e).owner = ptr;
    made(&mut w, 0);
    assert!(!asks(&mut w, e));
    made(&mut w, person(3));
    assert!(asks(&mut w, e));
    made(&mut w, person(8));
    assert!(!asks(&mut w, e));
    // A pointer that is no people record's: (38242 - 2) / 92 / 8 = 51.
    made(&mut w, 38242);
    assert!(!asks(&mut w, e));
}

#[test]
fn one_sample_at_a_time() {
    let mut w = world(vec![]);
    // Nothing asked: nothing started.
    assert_eq!(w.sound_pass(Playback::Going), None);
    // Rank 20 over nothing; its mark is taken off.
    w.ask(2, LOUD);
    assert_eq!(w.sound_pass(Playback::Going), Some(2));
    assert_eq!((w.sounds.playing, marked(&w)), ((20, LOUD), vec![]));
    // Rank 10 against 20: not started, and its mark is gone all the same.
    w.ask(1, LOUD);
    assert_eq!(w.sound_pass(Playback::Going), None);
    assert!(marked(&w).is_empty());
    // The same rank again, second byte 0: started again.
    w.ask(2, LOUD);
    assert_eq!(w.sound_pass(Playback::Going), Some(2));
    // The same rank with the second byte set (sample 3): only if asked
    // for louder than what plays.
    w.ask(3, LOUD);
    assert_eq!(w.sound_pass(Playback::Going), None);
    w.sounds.playing.1 = 0x40;
    w.ask(3, 0x41);
    assert_eq!(w.sound_pass(Playback::Going), Some(3));
    assert_eq!(w.sounds.playing, (20, 0x41));
    // A higher rank cuts in.
    w.ask(4, 1);
    assert_eq!(w.sound_pass(Playback::Going), Some(4));
    assert_eq!(w.sounds.playing, (30, 1));
    // Played out: the rank is 0 again (the loudness stays), and rank 10
    // can be heard.
    w.ask(1, LOUD);
    assert_eq!(w.sound_pass(Playback::Done), Some(1));
    assert_eq!(w.sounds.playing, (10, LOUD));
}

#[test]
fn several_asked_for_in_one_pass() {
    // In order of their numbers, each against what the one before left:
    // 1 (rank 10) is chosen, then 2 (20), then 3 is not (20 with the second
    // byte set and no louder), 4 (30) is, 6 is not. The last chosen starts.
    let mut w = world(vec![]);
    for n in [6, 4, 3, 2, 1] {
        w.ask(n, LOUD);
    }
    assert_eq!(w.sound_pass(Playback::Going), Some(4));
    assert_eq!((w.sounds.playing, marked(&w)), ((30, LOUD), vec![]));
    // 2 and 6 at rank 20 with nothing playing: 2 is chosen, and 6 too if
    // louder — the loudness playing is by then 2's.
    w.sounds.playing = (0, LOUD);
    w.ask(2, 0x10);
    w.ask(6, 0x11);
    assert_eq!(w.sound_pass(Playback::Going), Some(6));
    assert_eq!(w.sounds.playing, (20, 0x11));
}

#[test]
fn with_the_samples_off_the_marks_stay() {
    let mut w = world(vec![]);
    w.ask(2, LOUD);
    w.sounds.on = false;
    assert_eq!(w.sound_pass(Playback::Done), None);
    assert_eq!((marked(&w), w.sounds.playing), (vec![(2, LOUD)], (0, 0)));
    // Back on: it is started then.
    w.sounds.on = true;
    assert_eq!(w.sound_pass(Playback::Going), Some(2));
    // Nothing to play on: the same as off.
    w.sounds.device = false;
    w.ask(4, LOUD);
    assert_eq!(w.sound_pass(Playback::Going), None);
    assert_eq!(marked(&w), [(4, LOUD)]);
}

/// Frames 1 to 3: the first asks for sample 2, the second for nothing, the
/// third for sample 5. Animations 7, 8 and 9 start at them.
fn anims() -> AnimSet {
    let fr = |flags| Frame {
        first: 0,
        width: 8,
        height: 8,
        flags,
        next: 0,
    };
    let mut starts = vec![0u16; 10];
    starts[7..10].copy_from_slice(&[1, 2, 3]);
    AnimSet {
        elements: vec![Element {
            sprite: 0,
            x: 0,
            y: 0,
            flags: 0,
            next: 0,
        }],
        // The frame's second flag byte is not the sample's.
        frames: vec![fr(0), fr(0x0102), fr(0x0100), fr(5)],
        anims: starts,
    }
}

#[test]
fn what_the_drawing_asks_for() {
    let mut w = world(vec![]);
    let pieces = [
        // A button's picture (0x1E050): its first frame's sample.
        Draw::Picture {
            anim: 7,
            x: 0,
            y: 0,
        },
        Draw::Picture {
            anim: 8,
            x: 0,
            y: 0,
        },
        // The same frame drawn by the pointer's routine (0x1E110): nothing.
        Draw::Card {
            anim: 7,
            x: 0,
            y: 0,
        },
        Draw::Sound { sample: 4 },
        // An animation the table does not have.
        Draw::Picture {
            anim: 99,
            x: 0,
            y: 0,
        },
    ];
    w.hear(&pieces[2..3], &anims());
    assert!(marked(&w).is_empty());
    w.hear(&pieces, &anims());
    assert_eq!(marked(&w), [(2, LOUD), (4, LOUD)]);
}

#[test]
fn a_thing_on_the_screen_asks_by_its_frame() {
    // The team stands in view; the first agent shows frame 1 (sample 2),
    // the second frame 3 (sample 5), the others frame 2 (none). The sound
    // comes before anything of the thing is drawn.
    let mut w = world(vec![]);
    w.view = (0x60, 0x60);
    for (i, frame) in [1, 3, 2, 2].into_iter().enumerate() {
        w.things[i].frame = frame;
    }
    let pieces = w.things_drawn(w.view, &[0], &anims());
    let sounds: Vec<u8> = pieces
        .iter()
        .filter_map(|d| match d {
            Draw::Sound { sample } => Some(*sample),
            _ => None,
        })
        .collect();
    assert_eq!(sounds, [2, 5]);
    assert!(matches!(pieces[0], Draw::Sound { sample: 2 }));
    // Out of view: not listed, so not heard.
    w.view = (0, 0);
    assert!(w.things_drawn(w.view, &[0], &anims()).is_empty());
}

#[test]
fn the_scanners_ring_starting_again() {
    let aim = |kind: u16, ptr: u16, x: u16, y: u16| {
        let mut o = [0u8; 14];
        o[4..6].copy_from_slice(&kind.to_le_bytes());
        o[6..8].copy_from_slice(&ptr.to_le_bytes());
        o[8..10].copy_from_slice(&x.to_le_bytes());
        o[10..12].copy_from_slice(&y.to_le_bytes());
        o
    };
    let rings = |p: &[Draw]| p.iter().any(|d| matches!(d, Draw::Sound { sample: 0x11 }));
    let mut w = world(vec![at(man(8, 1), 0x4080, 0x1080)]);
    let (mut ui, _) = Ui::begin(&w);
    w.players[0].selected = 0;
    // Someone 0x3000 north: 384 pixels from the middle. The ring spreads 8
    // a pass and starts again once past 384 + 32: at the 53rd drawing.
    w.brain.aims = vec![aim(2, person(8), 0, 0)];
    for pass in 1..=53 {
        assert_eq!(rings(&w.scan(&mut ui)), pass == 53, "pass {pass}");
    }
    assert_eq!(ui.pulse, 0);
    // With the scanner's sound turned off it starts again in silence.
    w.sounds.ring = false;
    ui.pulse = 416;
    assert!(!rings(&w.scan(&mut ui)));
    assert_eq!(ui.pulse, 0);
    // A place on the scanner (0x100 east: 8 pixels off): the ring starts
    // again at 3 past 8 + 32, and makes no sound.
    w.sounds.ring = true;
    w.brain.aims = vec![aim(0x10, 0, 0x4180, 0x4080)];
    ui.pulse = 40;
    assert!(!rings(&w.scan(&mut ui)));
    assert_eq!(ui.pulse, 3);
    // A place off the scanner (0x1000 east: 128 pixels) does.
    w.brain.aims = vec![aim(0x10, 0, 0x5080, 0x4080)];
    ui.pulse = 160;
    assert!(rings(&w.scan(&mut ui)));
    assert_eq!(ui.pulse, 3);
}

#[test]
fn the_tune() {
    // Record 8, another player's agent in the mission, 0x800 from the
    // selected agent.
    let mut w = world(vec![man(8, 0x1402)]);
    w.players[0].selected = 0;
    // Nothing to play tunes on: the tune is left alone.
    w.music(|_| true);
    assert_eq!(w.sounds.tune, -1);
    w.sounds.music_device = true;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 1);
    // 0x1000 away is not near (the first agent is at x = 0x4080).
    w.things[4].x = 0x5080;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 0);
    w.things[4].x = 0x507F;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 1);
    // Not one that follows someone, is down, or was never put in.
    w.ped_mut(4).leader = person(0);
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 0);
    w.ped_mut(4).leader = 0;
    w.things[4].flags |= flag::DOWN;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 0);
    w.things[4].flags &= !flag::DOWN;
    w.ped_mut(4).kind = 0x1002;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 0);
    w.ped_mut(4).kind = 0x1402;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 1);
    // With the tunes turned off the tune is stopped: none is noted.
    w.sounds.music_on = false;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, -1);
    w.sounds.music_on = true;
    // The selected agent down: no danger is looked for.
    w.things[4].x = 0x4880;
    w.things[0].flags |= flag::DOWN;
    w.music(|_| true);
    assert_eq!(w.sounds.tune, 0);
}

#[test]
fn the_tunes_of_the_missions_end() {
    let mut w = world(vec![man(8, 1)]);
    w.sounds.music_device = true;
    // Lost: sample 0x18 asked for (rank 0 here, so give it one), tune 3,
    // and the mission runs on for as long as the tune is played — however
    // long that is.
    w.sounds.rank[0x18] = 50;
    w.sounds.rank[0x17] = 50;
    w.mission_failed();
    assert_eq!(marked(&w), [(0x18, LOUD)]);
    assert!(w.ending.tune_due);
    for _ in 0..200 {
        w.music(|t| t == 3);
        w.end_pass();
    }
    assert_eq!(w.sounds.tune, 3);
    assert!(w.ending.running());
    // The tune over: the word is cleared, and the next look ends it.
    w.music(|_| false);
    assert!(!w.ending.tune_due && w.ending.running());
    w.end_pass();
    assert!(!w.ending.running());
    assert_eq!(w.ending.flags, bit::FAILED);
    // Done: sample 0x17 and tune 4; when it is over the tune goes by the
    // danger again, and the mission runs on.
    let mut w = world(vec![man(8, 1)]);
    w.sounds.music_device = true;
    w.sounds.rank[0x17] = 50;
    w.mission_done();
    assert_eq!(marked(&w), [(0x17, LOUD)]);
    w.music(|_| true);
    assert_eq!((w.sounds.tune, w.ending.tune_due), (4, true));
    w.music(|_| false);
    assert_eq!((w.sounds.tune, w.ending.tune_due), (4, false));
    w.music(|_| false);
    assert_eq!(w.sounds.tune, 0);
    // With the tunes turned off there is no tune to ask about (the caller
    // is asked about tune -1; `syn_music::Music::playing` has what the
    // original makes of that).
    let mut w = world(vec![man(8, 1)]);
    w.sounds.music_device = true;
    w.music(|_| true);
    w.sounds.music_on = false;
    w.mission_failed();
    let mut asked_about = -2;
    w.music(|t| {
        asked_about = t;
        true
    });
    assert_eq!((asked_about, w.ending.tune_due), (-1, true));
}
