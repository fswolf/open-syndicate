//! Whole games over real connections on this machine. Skip without game data.

use super::*;
use std::time::{Duration, Instant};
use syn_engine::ending::bit;
use syn_menu::Screen;

pub(crate) fn game() -> Option<Box<Game>> {
    game_of(Edition::Syndicate)
}

/// The one of the two, past its film: *American Revolt* only where it is.
fn game_of(edition: Edition) -> Option<Box<Game>> {
    let mut game = Game::new(syn_formats::data_dir_for_tests()?).unwrap();
    (game.audio, game.menu.setup.sound) = (None, false);
    game.play(edition);
    game.intro = None;
    (game.files.edition == edition).then_some(())?;
    Some(Box::new(game))
}

/// A game in the lobby's overlay, with nobody yet. The hub it may have is for
/// this machine alone.
pub(crate) fn seeking(name: &str) -> Option<Box<Game>> {
    let mut g = game()?;
    g.enter_network();
    g.open_lobby();
    let n = g.network.as_mut().unwrap();
    (n.closed, n.panel.name) = (true, name.to_string());
    Some(g)
}

/// All given their turns until it is so.
pub(crate) fn until(games: &mut [&mut Game], what: &str, so: impl Fn(&[&mut Game]) -> bool) {
    let began = Instant::now();
    while !so(games) {
        for g in games.iter_mut() {
            g.turn();
            assert_eq!(g.notice, None);
        }
        assert!(began.elapsed() < Duration::from_secs(40), "{what}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

pub(crate) fn people(g: &Game) -> usize {
    match g.lobby() {
        Some((_, View::Lobby { rows, .. })) => rows.len(),
        _ => 0,
    }
}

pub(crate) fn said(g: &Game) -> &str {
    &g.network.as_ref().unwrap().panel.said
}

pub(crate) fn world(g: &Game) -> &syn_engine::World {
    &g.mission.as_ref().unwrap().world
}

/// Nothing typed is written to the settings' folder: that is told by the
/// environment, once for all tests.
fn settle() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let to = std::env::temp_dir().join(format!("open-syndicate-{}", std::process::id()));
        std::env::set_var("OPEN_SYNDICATE_SETTINGS", to.join("settings.conf"));
    });
}

/// A host and a guest in the lobby of a match.
pub(crate) fn two() -> Option<(Box<Game>, Box<Game>)> {
    let (mut a, mut b) = (seeking("Ann")?, seeking("Bob")?);
    meet(&mut a, &mut b);
    Some((a, b))
}

/// The one hosts, the other joins.
pub(crate) fn meet(a: &mut Game, b: &mut Game) {
    settle();
    a.act(Act::Host);
    until(&mut [a], "hosting", |g| people(g[0]) >= 1);
    join(a, b);
    until(&mut [a, b], "joining", |g| g.iter().all(|g| people(g) == 2));
}

pub(crate) fn join(a: &Game, b: &mut Game) {
    let port = a.network.as_ref().unwrap().party.as_ref().unwrap();
    let to = format!("127.0.0.1:{}", port.port().unwrap());
    b.network.as_mut().unwrap().panel.address = to;
    b.act(Act::Join);
}

pub(crate) fn begin(a: &mut Game, b: &mut Game) {
    a.act(Act::Begin);
    until(&mut [a, b], "the match", |g| {
        g.iter()
            .all(|g| g.mission.as_ref().is_some_and(|m| m.world.tick > 10))
    });
}

#[test]
fn two_play_a_match_and_come_back_with_their_companies() {
    let Some((mut a, mut b)) = two() else { return };
    a.act(Act::Turn(-1));
    until(&mut [&mut a, &mut b], "the map", |g| {
        let map = |g: &Game| match g.lobby() {
            Some((_, View::Lobby { mission, .. })) => mission,
            _ => String::new(),
        };
        g.iter().all(|g| map(g) == "Level 10 of 10")
    });
    begin(&mut a, &mut b);
    assert_eq!(world(&a).ending.local, 0);
    assert_eq!(world(&b).ending.local, 1);
    assert!(!a.network.as_ref().unwrap().panel.open);
    // Bob sends his first agent somewhere; Ann sees it go.
    let first = |g: &Game, n: usize| {
        let t = world(g).thing_at((2 + 92 * n) as u16).unwrap();
        (t.x, t.y)
    };
    let from = first(&a, 8);
    let at = world(&b).thing_at(2 + 92 * 8).unwrap();
    let sent = syn_engine::network::Sent {
        order: syn_engine::orders::Order {
            code: 3,
            a: at.x.wrapping_add(0x300) as u16,
            b: at.y as u16,
            c: at.z as u16,
        },
        purse: 0,
    };
    let party = b.network.as_mut().unwrap().party.as_mut().unwrap();
    party.client.order(sent);
    until(&mut [&mut a, &mut b], "the walk", |g| {
        first(g[0], 8) != from
    });
    // Bob wins, with two agents of another's to be paid for, and leaves.
    let m = b.mission.as_mut().unwrap();
    m.world.tallies.enemies = 2;
    until(&mut [&mut a, &mut b], "the win", |g| {
        world(g[1]).ending.flags & bit::DONE != 0
    });
    let had = b.menu.game.calendar.money;
    b.key(0x39, true);
    b.key(0x39, false);
    until(&mut [&mut a, &mut b], "the way out", |g| {
        g[1].mission.is_none()
    });
    assert_eq!(b.menu.game.calendar.money, had + 20_000);
    until(&mut [&mut a, &mut b], "the word of it", |g| {
        g[0].banner() == Some("Bob has left.")
    });
    // Bob's agents are off the streets at Ann's.
    until(&mut [&mut a, &mut b], "them gone", |g| {
        world(g[0]).thing_at(2 + 92 * 8).unwrap().flags & 0x101 == 0x101
    });
    // Ann is left alone, and goes too. Both are in the lobby still.
    a.key(1, true);
    a.key(1, false);
    a.ask_key(syn_shell::options::Key::Left);
    a.ask_key(syn_shell::options::Key::Take);
    until(&mut [&mut a, &mut b], "all out", |g| g[0].mission.is_none());
    until(&mut [&mut a, &mut b], "the debriefings", |g| {
        g.iter().all(|g| g.menu.screen() == Screen::Debrief)
    });
    for g in [&mut a, &mut b] {
        g.open_lobby();
    }
    until(&mut [&mut a, &mut b], "the lobby", |g| {
        g.iter().all(|g| people(g) == 2)
    });
    // And another.
    begin(&mut a, &mut b);
    // The host's program ends: Bob is sent home.
    drop(a);
    until(&mut [&mut b], "the end", |g| g[0].mission.is_none());
    b.open_lobby();
    assert_eq!(said(&b), "The host has closed the game.");
}

/// Who answers yes is out, and the other's match goes on.
#[test]
fn a_match_is_left_when_it_is_meant() {
    use syn_shell::options::Key;
    let Some((mut a, mut b)) = two() else { return };
    begin(&mut a, &mut b);
    b.key(0x01, true);
    b.key(0x01, false);
    assert_eq!(
        b.asking().unwrap().words,
        "You are out of this match for good."
    );
    let from = world(&b).tick;
    until(&mut [&mut a, &mut b], "it going on", |g| {
        world(g[1]).tick > from + 10
    });
    b.ask_key(Key::Left);
    b.ask_key(Key::Take);
    until(&mut [&mut a, &mut b], "Bob out", |g| g[1].mission.is_none());
    let from = world(&a).tick;
    until(&mut [&mut a, &mut b], "Ann playing on", |g| {
        g[0].mission.is_some() && world(g[0]).tick > from + 10
    });
}

#[test]
fn a_mission_gone_astray_is_put_right() {
    let Some((mut a, mut b)) = two() else { return };
    begin(&mut a, &mut b);
    // Something is not as it should be at Bob's: one agent stands elsewhere.
    let m = b.mission.as_mut().unwrap();
    let i = m.world.index_of(2 + 92 * 9).unwrap();
    if let syn_engine::Body::Ped(p) = &mut m.world.things[i].body {
        p.health = 3;
    }
    m.world.view = (40, 40);
    let wrong = m.world.digest();
    until(&mut [&mut a, &mut b], "it put right", |g| {
        let w = world(g[1]);
        let i = w.index_of(2 + 92 * 9).unwrap();
        w.things[i].ped().unwrap().health == 16
    });
    assert!(world(&b).digest() != wrong);
    let ticks = |g: &Game| world(g).tick;
    let to = ticks(&a) + 20;
    until(&mut [&mut a, &mut b], "it going on", |g| {
        g.iter().all(|g| ticks(g) >= to)
    });
    // The view is where it was.
    assert_eq!(world(&b).view, (40, 40));
    let p = b.network.as_ref().unwrap().party.as_ref().unwrap();
    assert!(!p.client.game.as_ref().unwrap().astray);
}

/// The menus' way there and back, on a clock of its own.
#[test]
fn the_main_menu_leads_there_and_back() {
    for revolt in [false, true] {
        let edition = match revolt {
            true => Edition::Revolt,
            false => Edition::Syndicate,
        };
        let Some(mut g) = game_of(edition) else {
            continue;
        };
        let mut now = Clock::default();
        let mut turns = |g: &mut Game, n: usize| {
            for _ in 0..n {
                now.hundredths = (now.hundredths + 6) % 6000;
                now.ticks += 7;
                g.turn_at(now);
            }
        };
        let press = |g: &mut Game, key: u8, turns: &mut dyn FnMut(&mut Game, usize)| {
            g.key(key, true);
            turns(g, 1);
            g.key(key, false);
            turns(g, 200);
        };
        // Not from the title.
        turns(&mut g, 400);
        assert!(!g.open_network());
        press(&mut g, 0x39, &mut turns);
        assert_eq!(g.menu.screen(), Screen::MainMenu);
        let alone = g.menu.game.clone();
        match revolt {
            true => press(&mut g, 0x3E, &mut turns),
            false => {
                assert!(g.open_network());
                turns(&mut g, 200);
            }
        }
        assert_eq!(g.menu.screen(), Screen::Team);
        assert!(g.networked() && g.menu.game.calendar.money == 100_000);
        // ACCEPT: the lobby; Back: the team again; MENU: the main menu. What is held when the
        // lobby comes is let go under it, and nothing else goes down there.
        g.button(Button::Left, true, (0, 0));
        g.key(0x1C, true);
        turns(&mut g, 200);
        assert_eq!(g.lobby().map(|l| l.1), Some(View::Find { busy: false }));
        g.key(0x1C, false);
        g.key(0x01, true);
        g.button(Button::Left, false, (0, 0));
        g.button(Button::Right, true, (0, 0));
        turns(&mut g, 2);
        assert!(g.down.is_empty() && g.held == (false, false));
        g.menu.game.calendar.money = 70_000;
        assert_eq!(g.act(Act::Leave), None);
        turns(&mut g, 200);
        assert!(g.lobby().is_none() && g.menu.screen() == Screen::Team);
        press(&mut g, 0x01, &mut turns);
        assert_eq!(g.menu.screen(), Screen::MainMenu);
        assert!(!g.networked());
        let c = &g.menu.game;
        assert_eq!(c.rosters, alone.rosters);
        assert_eq!(c.calendar.money, alone.calendar.money);
        // The company is kept for the next time.
        assert!(g.open_network());
        turns(&mut g, 200);
        assert_eq!(g.menu.game.calendar.money, 70_000);
    }
}
