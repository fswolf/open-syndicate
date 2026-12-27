//! A campaign played by several over real connections on this machine. Skip without
//! game data.

use super::super::network::tests::{alone, join, meet, people, said, seek, seeking, until, world};
use super::*;
use syn_engine::ending::bit;
use syn_shell::lobby::{Key, View};
use syn_shell::options;

const ESCAPE: u8 = 0x01;
const ENTER: u8 = 0x1C;
const SPACE: u8 = 0x39;

/// Ann hosts from the start's screen. Bob joins from a campaign of his own: of the other game,
/// where there is one.
fn two() -> Option<(Box<Game>, Box<Game>)> {
    let mut a = seeking("Ann")?;
    let mut b = alone(Edition::Revolt).or_else(|| alone(Edition::Syndicate))?;
    (b.menu.game.calendar.money, b.menu.game.calendar.day) = (77, 200);
    seek(&mut b, "Bob");
    meet(&mut a, &mut b, Edition::Syndicate, true);
    Some((a, b))
}

/// Bob's own campaign is on again.
fn own(g: &Game) -> bool {
    let c = &g.menu.game.calendar;
    let edition = g
        .files_of(Edition::Revolt)
        .map_or(Edition::Syndicate, |f| f.edition);
    g.files.edition == edition && g.menu.game.edition() == edition && (c.money, c.day) == (77, 200)
}

fn open(g: &Game) -> bool {
    g.network.as_ref().unwrap().panel.open
}

fn mission(g: &Game) -> String {
    match g.lobby() {
        Some((_, View::Lobby { mission, .. })) => mission,
        _ => String::new(),
    }
}

fn view(g: &Game) -> View {
    g.lobby().unwrap().1
}

fn tap(g: &mut Game, key: u8) {
    g.key(key, true);
    g.key(key, false);
}

/// Escape, and yes.
fn leave(g: &mut Game) {
    tap(g, ESCAPE);
    assert!(g.asking().is_some());
    g.ask_key(options::Key::Left);
    g.ask_key(options::Key::Take);
}

/// Both to where the mission can be changed by hand: at the end of the same pass, so that the
/// next of each is the first to see it. (Else one is another's mission no more, and put right.)
fn same_turn(a: &mut Game, b: &mut Game) {
    until(&mut [a, b], "the same turn", |g| {
        let done = |g: &Game| g.mission.as_ref().unwrap().between_passes();
        world(g[0]).tick == world(g[1]).tick && done(g[0]) && done(g[1])
    });
    assert_eq!(world(a).digest(), world(b).digest());
}

fn in_it(g: &Game) -> bool {
    g.mission.as_ref().is_some_and(|m| m.world.tick > 5)
}

/// The host at the team's screen, on the way to mission 1, presses ACCEPT.
fn choose(a: &mut Game, others: &mut [&mut Game]) {
    let mut all = vec![a];
    all.extend(others.iter_mut().map(|g| &mut **g));
    if open(all[0]) {
        all[0].act(Act::Team);
    }
    assert!(!open(all[0]));
    let mut campaign = all[0].menu.game.clone();
    (campaign.mission, campaign.picked, campaign.calendar.here) = (1, 9, 9);
    all[0].come_in(Entry::Team, campaign);
    until(&mut all, "the team", |g| {
        g[0].menu.screen() == Screen::Team && !g[0].menu.playing() && g[0].menu.pointer().is_some()
    });
    tap(all[0], ENTER);
    until(&mut all, "the lobby", |g| {
        g.iter().all(|g| mission(g) == "Western Europe")
    });
    // The keys are at Begin, and stay where they are put.
    let at = |g: &Game| {
        g.network
            .as_ref()
            .unwrap()
            .panel
            .clone()
            .key(Key::Take, &view(g))
    };
    assert_eq!(at(all[0]), Some(Act::Begin));
    assert_eq!(all[0].lobby_key(Key::Next), None);
    for _ in 0..5 {
        all[0].turn();
    }
    assert_eq!(at(all[0]), Some(Act::Team));
    all[0].lobby_key(Key::Before);
}

fn begin(a: &mut Game, b: &mut Game) {
    a.act(Act::Begin);
    until(&mut [a, b], "the mission", |g| g.iter().all(|g| in_it(g)));
}

fn line(g: &Game) -> &str {
    g.banner().unwrap_or("")
}

#[test]
fn a_mission_is_chosen_won_and_the_campaign_goes_on() {
    let Some((mut a, mut b)) = two() else { return };
    assert_eq!(mission(&a), "Not chosen yet");
    assert_eq!(mission(&b), "Not chosen yet");
    let money = a.menu.game.calendar.money;
    choose(&mut a, &mut [&mut b]);
    begin(&mut a, &mut b);
    for (g, you) in [(&a, 0), (&b, 1)] {
        let t = world(g).together.unwrap();
        assert_eq!((t.players, t.you), (2, you));
        assert_eq!(t.owner, [Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!(g.mission.as_ref().unwrap().number, 1);
    }
    until(&mut [&mut a, &mut b], "who has whom", |g| {
        line(g[0]) == "You have agents 1 and 2. Bob: agents 3 and 4."
            && line(g[1]) == "You have agents 3 and 4. Ann: agents 1 and 2."
    });
    // Won, by its own objectives: whoever is to be killed is down, at both in the same
    // turn.
    same_turn(&mut a, &mut b);
    for g in [&mut a, &mut b] {
        let w = &mut g.mission.as_mut().unwrap().world;
        let aims: Vec<_> = w
            .objectives()
            .iter()
            .map(|o| (o[4], [o[6], o[7]]))
            .collect();
        for (_, ptr) in aims.iter().filter(|o| o.0 == 2) {
            let i = w.index_of(u16::from_le_bytes(*ptr)).unwrap();
            w.things[i].flags |= 0x100;
        }
        assert!(aims.iter().any(|o| o.0 == 2));
    }
    until(&mut [&mut a, &mut b], "the win", |g| {
        g.iter().all(|g| world(g).ending.flags & bit::DONE != 0)
    });
    // Bob has seen enough, Ann not yet.
    tap(&mut b, SPACE);
    until(&mut [&mut a, &mut b], "Bob waits", |g| {
        line(g[1]).starts_with("Waiting for Ann.")
    });
    tap(&mut a, SPACE);
    until(&mut [&mut a, &mut b], "the debriefings", |g| {
        g.iter()
            .all(|g| g.mission.is_none() && g.menu.screen() == Screen::Debrief)
    });
    // The same campaign at both, a territory more in it.
    for g in [&a, &b] {
        assert_eq!(g.menu.game.calendar.territories[9].owner, 0);
        assert_eq!(g.menu.game.outcome, bit::DONE);
    }
    assert!(a.menu.game.calendar == b.menu.game.calendar);
    assert!(a.menu.game.rosters == b.menu.game.rosters);
    assert!(a.menu.game.calendar.money >= money);
    // Bob goes from there to the lobby, his own campaign as it was; Ann to her map.
    let ready = |g: &Game| !g.menu.playing() && g.menu.pointer().is_some();
    until(&mut [&mut a, &mut b], "them shown", |g| {
        g.iter().all(|g| ready(g))
    });
    tap(&mut a, ENTER);
    tap(&mut b, ENTER);
    until(&mut [&mut a, &mut b], "the ways on", |g| {
        g[0].menu.screen() == Screen::Map && people(g[1]) == 2
    });
    assert_ne!(b.menu.game.calendar.territories[9].owner, 0);
    assert_eq!(mission(&b), "Not chosen yet");
    // And another one, which Bob leaves alone: his agents are Ann's.
    choose(&mut a, &mut [&mut b]);
    begin(&mut a, &mut b);
    leave(&mut b);
    until(&mut [&mut a, &mut b], "Bob out", |g| {
        g[1].mission.is_none() && open(g[1])
    });
    until(&mut [&mut a, &mut b], "the word of it", |g| {
        line(g[0]) == "Bob has left. You have agents 1, 2, 3 and 4."
    });
    // Ann leaves too: nothing is won or lost.
    leave(&mut a);
    until(&mut [&mut a, &mut b], "Ann out", |g| {
        g[0].mission.is_none() && g[0].menu.screen() == Screen::Debrief
    });
    assert_eq!(a.menu.game.outcome, bit::LEFT);
    // Bob has enough of it, and has his own campaign again.
    b.act(Act::Leave);
    assert!(own(&b) && open(&b) && !b.choosing());
    b.act(Act::Close);
    assert!(own(&b) && !b.networked());
}

/// From the lobby to the campaign's main menu, and back with nothing chosen.
#[test]
fn the_host_goes_to_the_campaign_and_back() {
    let Some((mut a, mut b)) = two() else { return };
    assert!(a.choosing());
    a.act(Act::Team);
    assert!(!a.choosing() && !open(&a));
    until(&mut [&mut a, &mut b], "the menu", |g| {
        g[0].menu.screen() == Screen::MainMenu && g[0].menu.pointer().is_some()
    });
    // (Once it has been said that Bob has joined.)
    until(&mut [&mut a, &mut b], "what for", |g| {
        line(g[0]).starts_with("Co-op: load or begin a campaign")
    });
    tap(&mut a, ESCAPE);
    assert!(open(&a) && people(&a) == 2);
    // Alone Escape is nothing there.
    a.act(Act::Leave);
    a.act(Act::Close);
    until(&mut [&mut a], "it alone", |g| g[0].round() == Round::Alone);
    tap(&mut a, ESCAPE);
    assert!(!a.networked() && a.menu.screen() == Screen::MainMenu);
}

/// The mission goes on under the question; and what is decided meanwhile needs none.
#[test]
fn a_question_stops_nobody() {
    let Some((mut a, mut b)) = two() else { return };
    choose(&mut a, &mut [&mut b]);
    begin(&mut a, &mut b);
    let words = |g: &Game| g.asking().unwrap().words;
    tap(&mut a, ESCAPE);
    tap(&mut b, ESCAPE);
    assert!(words(&a).ends_with("ends the mission for everybody."));
    assert!(words(&b).ends_with("your agents go to them."));
    let from = world(&a).tick;
    until(&mut [&mut a, &mut b], "it going on", |g| {
        g.iter().all(|g| world(g).tick > from + 10)
    });
    assert!(a.asking().is_some() && b.asking().is_some());
    // No: everything is as it was.
    a.ask_key(options::Key::Back);
    assert!(a.asking().is_none() && a.mission.is_some());
    same_turn(&mut a, &mut b);
    for g in [&mut a, &mut b] {
        g.mission.as_mut().unwrap().world.ending.flags |= bit::DONE;
    }
    until(&mut [&mut a, &mut b], "it taken away", |g| {
        g[1].asking().is_none()
    });
    assert!(b.mission.is_some());
    // Escape is now for having seen enough, and is not asked about.
    tap(&mut b, ESCAPE);
    assert!(b.asking().is_none());
    until(&mut [&mut a, &mut b], "Bob waits", |g| {
        line(g[1]).starts_with("Waiting for Ann.")
    });
}

#[test]
fn the_host_thinks_again_and_leaves() {
    let Some((mut a, mut b)) = two() else { return };
    let before = a.menu.game.calendar.count;
    choose(&mut a, &mut [&mut b]);
    // Back to the team: nothing is chosen any more, and it can be again.
    a.act(Act::Team);
    until(&mut [&mut a, &mut b], "it taken back", |g| {
        mission(g[1]) == "Not chosen yet"
    });
    let count = a.menu.game.calendar.count;
    assert!(count >= before / 3 * 3 && count < before + 400, "{count}");
    choose(&mut a, &mut [&mut b]);
    // One agent is not enough for two.
    a.menu.game.team_count = 1;
    a.act(Act::Begin);
    assert!(said(&a).starts_with("There are 2 of you"), "{}", said(&a));
    // The guest is told when the host goes, and has all as before.
    a.act(Act::Leave);
    until(&mut [&mut a, &mut b], "it closed", |g| {
        said(g[1]) == "The host has closed the game."
    });
    assert!(open(&b) && own(&b));
    // The campaign goes on, played alone.
    assert_eq!(a.round(), Round::Alone);
    a.act(Act::Close);
    until(&mut [&mut a], "the team", |g| {
        g[0].menu.screen() == Screen::Team
    });
    assert!(!a.choosing() && a.menu.game.mission == 1);
    // Out of it altogether.
    b.act(Act::Close);
    assert!(!b.networked());
}

#[test]
fn the_hosts_program_ends_in_a_mission() {
    let Some((mut a, mut b)) = two() else { return };
    choose(&mut a, &mut [&mut b]);
    begin(&mut a, &mut b);
    assert_eq!(b.round(), Round::Guest);
    drop(a);
    until(&mut [&mut b], "the end", |g| {
        g[0].mission.is_none() && own(g[0])
    });
    assert!(open(&b));
    assert_eq!(said(&b), "The host has closed the game.");
    assert_eq!(b.round(), Round::Alone);
}

#[test]
fn four_play_and_a_fifth_finds_no_place() {
    let Some((mut a, mut b)) = two() else { return };
    let (mut c, mut d, mut e) = (
        seeking("Cid").unwrap(),
        seeking("Dee").unwrap(),
        seeking("Eve").unwrap(),
    );
    join(&a, &mut c);
    join(&a, &mut d);
    until(&mut [&mut a, &mut b, &mut c, &mut d], "four", |g| {
        g.iter().all(|g| people(g) == 4)
    });
    join(&a, &mut e);
    until(&mut [&mut a, &mut e], "no place", |g| {
        said(g[1]) == "There is no place left there."
    });
    choose(&mut a, &mut [&mut b, &mut c, &mut d]);
    a.act(Act::Begin);
    let all = &mut [&mut *a, &mut *b, &mut *c, &mut *d];
    until(all, "the mission", |g| g.iter().all(|g| in_it(g)));
    let t = world(&a).together.unwrap();
    assert_eq!(t.owner, [Some(0), Some(1), Some(2), Some(3)]);
    let to = world(&a).tick + 60;
    let all = &mut [&mut *a, &mut *b, &mut *c, &mut *d];
    until(all, "it going on", |g| {
        g.iter().all(|g| world(g).tick >= to)
    });
    for g in all {
        let p = g.network.as_ref().unwrap().party.as_ref().unwrap();
        assert!(!p.client.game.as_ref().unwrap().astray);
    }
}
