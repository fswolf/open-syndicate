//! Whole games over real connections on this machine. Skip without game data.

use super::*;
use std::time::{Duration, Instant};
use syn_engine::ending::bit;
use syn_menu::Screen;

/// Just started, with no sound: at the start's screen.
pub(crate) fn started() -> Option<Box<Game>> {
    let mut game = Game::new(syn_formats::data_dir_for_tests()?).unwrap();
    (game.audio, game.menu.setup.sound) = (None, false);
    Some(Box::new(game))
}

/// One of the two on, past its film: *American Revolt* only where it is.
pub(crate) fn alone(edition: Edition) -> Option<Box<Game>> {
    let mut game = started()?;
    game.files_of(edition)?;
    game.play(edition);
    game.intro = None;
    Some(game)
}

/// The pages where others are found, over whatever is on. The hub there may be is for this
/// machine alone.
pub(crate) fn seek(g: &mut Game, name: &str) {
    settle();
    g.open_others();
    let n = g.network.as_mut().unwrap();
    (n.closed, n.panel.name) = (true, name.to_string());
}

pub(crate) fn seeking(name: &str) -> Option<Box<Game>> {
    let mut g = started()?;
    seek(&mut g, name);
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
        let at = || games.iter().map(|g| (g.menu.screen(), g.in_mission()));
        let late = began.elapsed() > Duration::from_secs(40);
        assert!(!late, "{what}: {:?}", at().collect::<Vec<_>>());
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
pub(crate) fn settle() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let to = std::env::temp_dir().join(format!("open-syndicate-{}", std::process::id()));
        std::env::set_var("OPEN_SYNDICATE_SETTINGS", to.join("settings.conf"));
        std::env::set_var("OPEN_SYNDICATE_SAVES", to.join("saves"));
    });
}

/// A host and a guest in the lobby of a match.
pub(crate) fn two() -> Option<(Box<Game>, Box<Game>)> {
    let (mut a, mut b) = (seeking("Ann")?, seeking("Bob")?);
    meet(&mut a, &mut b, Edition::Syndicate, false);
    Some((a, b))
}

/// The one hosts, the other joins, and has looked at quite another thing to host.
pub(crate) fn meet(a: &mut Game, b: &mut Game, edition: Edition, together: bool) {
    let choose = |g: &mut Game, revolt, together| {
        let p = &mut g.network.as_mut().unwrap().panel;
        (p.revolt, p.together) = (revolt, together);
    };
    choose(a, edition.revolt(), together);
    choose(b, !edition.revolt(), !together);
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
        g.open_lobby(false);
    }
    until(&mut [&mut a, &mut b], "the lobby", |g| {
        g.iter().all(|g| people(g) == 2)
    });
    // And another.
    begin(&mut a, &mut b);
    // The host's program ends: Bob reads his debriefing, and is then where he began, with the
    // address to be tried again.
    drop(a);
    until(&mut [&mut b], "the end", |g| {
        g[0].mission.is_none() && g[0].menu.pointer().is_some()
    });
    assert!(!b.choosing() && b.lobby().is_none());
    b.key(0x1C, true);
    b.key(0x1C, false);
    until(&mut [&mut b], "the start", |g| g[0].choosing());
    assert_eq!(said(&b), "The host has closed the game.");
    let n = b.network.as_ref().unwrap();
    assert!(n.panel.open && n.panel.page == Page::Join && n.way.is_none());
    assert_eq!(b.act(Act::Close), None);
    assert!(b.choosing() && !b.networked());
}

/// A company goes from match to match, whoever hosted them; and what is pressed twice is done
/// once.
#[test]
fn a_company_is_kept_for_the_next_match() {
    let Some(mut g) = seeking("Ann") else { return };
    for money in [100_000, 70_000] {
        g.network.as_mut().unwrap().panel.together = false;
        g.act(Act::Host);
        let port = |g: &Game| g.network.as_ref().unwrap().party.as_ref().unwrap().port();
        let first = port(&g);
        g.act(Act::Host);
        assert_eq!(port(&g), first);
        until(&mut [&mut g], "hosting", |g| people(g[0]) == 1);
        assert_eq!(g.menu.game.calendar.money, money);
        g.menu.game.calendar.money = 70_000;
        // Nobody is there to be fought.
        g.act(Act::Begin);
        assert_eq!(said(&g), "There is nobody to fight yet.");
        g.act(Act::Leave);
        assert!(g.choosing() && g.network.as_ref().unwrap().way.is_none());
    }
}

/// Either game, either way: who joins is asked nothing, whatever was looked at there.
#[test]
fn who_joins_gets_what_the_host_has_chosen() {
    for edition in [Edition::Syndicate, Edition::Revolt] {
        for together in [false, true] {
            let (Some(mut a), Some(mut b)) = (seeking("Ann"), seeking("Bob")) else {
                return;
            };
            if a.files_of(edition).is_none() {
                continue;
            }
            meet(&mut a, &mut b, edition, together);
            let word = |g: &Game| match g.lobby() {
                Some((_, View::Lobby { title, what, .. })) => (title, what),
                _ => panic!(),
            };
            let game = match edition {
                Edition::Syndicate => "Syndicate",
                Edition::Revolt => "American Revolt",
            };
            let mode = if together { "Co-op campaign" } else { "Versus" };
            let what = format!("{mode}  \u{B7}  {game}");
            assert_eq!(word(&a), ("You are hosting".to_string(), what.clone()));
            assert_eq!(word(&b), ("You have joined Ann".to_string(), what));
            for g in [&a, &b] {
                assert_eq!(g.files.edition, edition);
                assert_eq!(g.menu.game.edition(), edition);
                // The start's screen is behind it until there is something else to see.
                assert!(g.choosing());
            }
            if !together {
                begin(&mut a, &mut b);
                assert!(!a.choosing() && !b.choosing());
            }
        }
    }
}

/// What the lobby says is to be done, as the two go on.
#[test]
fn the_lobby_says_what_comes_next() {
    let (Some(mut a), Some(mut b)) = (seeking("Ann"), seeking("Bob")) else {
        return;
    };
    let next = |g: &Game| match g.lobby() {
        Some((_, View::Lobby { next, .. })) => next,
        _ => String::new(),
    };
    a.network.as_mut().unwrap().panel.together = false;
    a.act(Act::Host);
    until(&mut [&mut a], "hosting", |g| people(g[0]) == 1);
    assert_eq!(
        next(&a),
        "Send your friends one of the addresses. Nobody is here yet."
    );
    join(&a, &mut b);
    until(&mut [&mut a, &mut b], "joining", |g| {
        g.iter().all(|g| people(g) == 2)
    });
    assert_eq!(next(&a), "Waiting for Bob to press Ready.");
    assert_eq!(next(&b), "Press Ready, and Ann starts the game.");
    b.act(Act::Ready);
    until(&mut [&mut a, &mut b], "ready", |g| {
        next(g[0]) == "Everybody is ready: press Begin."
            && next(g[1]) == "You are ready. Ann starts the game."
    });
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

/// By *American Revolt*'s own menu, on a clock of its own: there, to the team and back.
#[test]
fn the_main_menu_leads_there_and_back() {
    let Some(mut g) = alone(Edition::Revolt) else {
        return;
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
    turns(&mut g, 400);
    press(&mut g, 0x39, &mut turns);
    assert_eq!(g.menu.screen(), Screen::MainMenu);
    g.menu.game.calendar.day = 200;
    let own = g.menu.game.clone();
    settle();
    press(&mut g, 0x3E, &mut turns);
    // Over the menu, with this game alone to be hosted. What is held as it comes is let go
    // under it, and nothing else goes down there.
    let find = View::Find {
        busy: false,
        both: false,
    };
    assert_eq!(g.lobby().map(|l| l.1), Some(find));
    assert_eq!(g.menu.screen(), Screen::MainMenu);
    assert!(!g.choosing());
    let n = g.network.as_mut().unwrap();
    assert!(n.panel.revolt);
    n.closed = true;
    n.panel.together = false;
    g.key(0x3C, true);
    g.button(Button::Right, true, (0, 0));
    turns(&mut g, 2);
    assert!(g.down.is_empty() && g.held == (false, false));
    // Out again, and nothing has changed.
    g.act(Act::Close);
    assert!(!g.networked() && g.menu.game.calendar.day == 200);
    press(&mut g, 0x3E, &mut turns);
    let n = g.network.as_mut().unwrap();
    (n.closed, n.panel.together) = (true, false);
    g.act(Act::Host);
    let began = Instant::now();
    while people(&g) == 0 {
        turns(&mut g, 1);
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(2));
    }
    // To the team; ACCEPT and MENU lead back.
    for key in [0x1C, 0x01] {
        g.act(Act::Team);
        turns(&mut g, 200);
        assert_eq!(g.menu.screen(), Screen::Team);
        assert_eq!(g.menu.game.calendar.money, 100_000);
        assert_eq!(g.banner(), Some("Equip your team, then ACCEPT."));
        press(&mut g, key, &mut turns);
        assert_eq!(people(&g), 1, "{key}");
    }
    g.menu.game.calendar.money = 70_000;
    // No longer hosting: the campaign is as it was, and has the company of the matches in it.
    g.act(Act::Leave);
    turns(&mut g, 200);
    assert_eq!(g.menu.screen(), Screen::MainMenu);
    let c = &g.menu.game;
    assert!(c.rosters == own.rosters && c.calendar.money == own.calendar.money);
    assert_eq!(c.calendar.day, 200);
    assert_eq!(c.network.as_ref().unwrap().money, 70_000);
}

/// Two programs with somebody at their keys who does not know what they do: whatever is pressed,
/// nothing stops, and nobody is left where there is no way on.
#[test]
#[ignore = "as long as it is let: OPEN_SYNDICATE_WALK, in seconds"]
fn a_random_walk_through_it_all() {
    use syn_shell::{lobby, options};
    let long = std::env::var("OPEN_SYNDICATE_WALK").ok();
    let long = Duration::from_secs(long.and_then(|s| s.parse().ok()).unwrap_or(20));
    let seed = std::env::var("OPEN_SYNDICATE_SEED").ok();
    let mut seed: u64 = seed.and_then(|s| s.parse().ok()).unwrap_or(1) * 0x9E37_79B9 + 1;
    let mut any = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as usize % n
    };
    settle();
    let fresh = || {
        let mut g = started()?;
        g.settings.intro = false;
        Some(g)
    };
    let (Some(a), Some(b)) = (fresh(), fresh()) else {
        return;
    };
    let mut games = [a, b];
    let mut now = [Clock::default(); 2];
    let mut seen = std::collections::BTreeMap::new();
    let mut last: Vec<String> = Vec::new();
    let mut alike = 0;
    let began = Instant::now();
    while began.elapsed() < long {
        let who = any(2);
        let port = |g: &Game| g.network.as_ref()?.party.as_ref()?.port();
        let to = port(&games[1 - who]).unwrap_or(9);
        let g = &mut games[who];
        let did;
        if let Some(n) = &mut g.network {
            n.closed = true;
            n.panel.address = format!("127.0.0.1:{to}");
        }
        // (Two who never meet find out little: who can join mostly does.)
        let alone = g.network.as_ref().is_some_and(|n| n.party.is_none());
        if g.lobby().is_some() && alone && to != 9 && any(3) > 0 {
            did = "joins".to_string();
            g.network.as_mut().unwrap().panel.page = Page::Join;
            g.act(Act::Join);
        } else if g.lobby().is_some() {
            use lobby::Key::*;
            let key = [Next, Before, Take, Take, Take, Back, Left, Right, Next][any(9)];
            // (Leaving is only now and then what is wanted.)
            let act = g.lobby_key(key);
            did = format!("{key:?} {act:?}");
            if let Some(act) = act.filter(|a| *a != Act::Leave || any(4) == 0) {
                *seen.entry(format!("{act:?}")).or_insert(0) += 1;
                g.act(act);
            }
        } else if g.choosing() {
            use options::Key::*;
            let key = [Left, Right, Up, Down, Down, Take, Turn][any(7)];
            did = format!("start {key:?}");
            match any(3) {
                0 => g.open_others(),
                _ => g.start_key(key),
            }
        } else if g.asking().is_some() {
            let key = [options::Key::Left, options::Key::Take, options::Key::Back][any(3)];
            did = format!("ask {key:?}");
            g.ask_key(key);
        } else if g.in_mission() && any(2) == 0 {
            // (With a controller.)
            use syn_mission::Wish::*;
            let what = [Arm(1), Arm(-1), Holster, Holster, Group, Look][any(6)];
            did = format!("{what:?}");
            g.moved((any(640) as u16, any(400) as u16));
            g.goes_after(any(2) == 0, 0.02);
            g.eased();
            g.wish(what);
            *seen.entry(did.clone()).or_insert(0) += 1;
        } else if !g.in_mission() && any(4) == 0 {
            use crate::hand::Way::*;
            let way = [Up, Down, Left, Right][any(4)];
            let to = g.next_spot(way);
            did = format!("{way:?} to {to:?} at {:?}", g.menu.screen());
            if let Some((x, y)) = to {
                g.moved((x / 2, y / 2));
                g.button(Button::Left, true, (x / 2, y / 2));
                g.button(Button::Left, false, (x / 2, y / 2));
            }
        } else if g.networked() && !g.in_mission() && any(3) > 0 {
            // (The team's screen and research have most of what is there to do with the mouse.)
            // (Its tabs, lists, PURCHASE, RESEARCH, the places, what is carried; of the map two
            // territories and more tax; INFO; and ACCEPT, which is BRIEF.)
            const THERE: [(u16, u16); 17] = [
                (40, 179),
                (178, 30),
                (157, 48),
                (221, 177),
                (280, 66),
                (40, 151),
                (40, 165),
                (280, 60),
                (280, 72),
                (280, 165),
                (280, 165),
                (40, 124),
                (40, 46),
                (40, 84),
                (56, 97),
                (25, 97),
                (207, 162),
            ];
            let at = match any(3) {
                0 => (any(320) as u16, any(200) as u16),
                _ => THERE[any(THERE.len())],
            };
            let b = [Button::Left, Button::Left, Button::Right][any(3)];
            let down = any(4) > 0;
            did = format!("{b:?} {down} {at:?} at {:?}", g.menu.screen());
            g.moved(at);
            g.button(b, down, at);
            if b == Button::Left {
                g.button(b, false, at);
            }
            if g.round() == Round::Hand {
                let n = format!("another's {:?}", g.menu.screen());
                *seen.entry(n).or_insert(0) += 1;
            }
        } else {
            let keys: &[u8] = match g.in_mission() {
                true if g.networked() => &[0x01, 0x39, 0x02, 0x03, 0, 0, 0, 0],
                true => &[0x01],
                false => &[
                    0x1C, 0x1C, 0x1C, 0x1C, 0x01, 0x39, 0x3B, 0x3C, 0x3C, 0x3D, 0x3E, 0x3F,
                ],
            };
            let key = keys[any(keys.len())];
            did = format!("key {key:#x} at {:?}", g.menu.screen());
            if key != 0 {
                g.key(key, true);
                g.key(key, false);
            }
        }
        last.push(format!("{who}: {did}"));
        let from = last.len().saturating_sub(40);
        let told = |g: &Game| last[from..].join("\n") + &format!("\n{:?}", g.notice);
        for _ in 0..1 + any(60) {
            for (g, now) in games.iter_mut().zip(&mut now) {
                now.hundredths = (now.hundredths + 6) % 6000;
                now.ticks += 7;
                g.turn_at(*now);
                let party = g.network.as_ref().and_then(|n| n.party.as_ref());
                if party.is_some_and(|p| p.client.pending().count() > 0) {
                    *seen.entry("done, and on its way".into()).or_insert(0) += 1;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1 + any(8) as u64));
        if last.len().is_multiple_of(25) {
            // Left alone for a moment, both have the same campaign.
            for g in games.iter_mut() {
                g.button(Button::Right, false, (0, 0));
            }
            for _ in 0..100 {
                for (g, now) in games.iter_mut().zip(&mut now) {
                    now.ticks += 7;
                    g.turn_at(*now);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            // (What the host's days have made of it last has to get there.)
            let hosts = |g: &Game| g.shared().is_some_and(|s| s.hosted);
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(20));
                for (g, now) in games.iter_mut().zip(&now).filter(|g| !hosts(g.0)) {
                    g.turn_at(*now);
                }
            }
            let party = |n: usize| games[n].network.as_ref()?.party.as_ref();
            if let (Some(a), Some(b)) = (party(0), party(1)) {
                let known = !a.client.campaign.is_empty() && !b.client.campaign.is_empty();
                if known && a.here() == 2 && b.here() == 2 {
                    assert!(
                        a.client.campaign == b.client.campaign,
                        "{}",
                        told(&games[0])
                    );
                    assert_eq!(a.client.pending().count() + b.client.pending().count(), 0);
                    alike += 1;
                }
            }
        }
        for (g, now) in games.iter_mut().zip(&now) {
            assert!(g.notice.is_none(), "{}", told(g));
            let left = |n: &Net| !n.panel.open && n.party.is_none();
            if g.network.as_ref().is_some_and(|n| left(n)) {
                // (That the others are gone is looked at once a turn, before the screens.)
                g.turn_at(*now);
            }
            assert!(!g.choosing() || g.mission.is_none(), "{}", told(g));
            assert_eq!(g.files.edition, g.menu.game.edition(), "{}", told(g));
            let with = |what: &str| format!("{what} {:?}", g.files.edition);
            if g.mission.is_some() {
                let what = match g.round() {
                    Round::Match => "a match",
                    Round::Host => "a campaign, hosted",
                    Round::Guest => "a campaign, joined",
                    Round::Alone => "a mission alone",
                    Round::Hand => panic!("{}", told(g)),
                };
                *seen.entry(with(what)).or_insert(0) += 1;
            }
            if people(g) == 2 {
                *seen.entry(with("two in a lobby")).or_insert(0) += 1;
            }
            match &g.network {
                None => assert_eq!(g.round(), Round::Alone),
                Some(n) if n.panel.open => assert!(g.mission.is_none(), "{}", told(g)),
                // With the pages out of sight there is somebody to come back to.
                Some(n) => assert!(
                    n.party.is_some() || g.menu.screen() == Screen::Debrief,
                    "{}",
                    told(g)
                ),
            }
            if g.quit {
                *seen.entry("quit".into()).or_insert(0) += 1;
                *g = fresh().unwrap();
            }
        }
    }
    println!("{} presses: {seen:#?}, the same {alike} times", last.len());
}
