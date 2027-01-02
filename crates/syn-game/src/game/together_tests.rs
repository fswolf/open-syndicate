//! A campaign played by several over real connections on this machine. Skip without
//! game data.

use super::super::network::tests::{
    alone, join, meet, people, said, seek, seeking, settle, until, world,
};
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

/// The campaign with the first mission there is to go to read of, and where that is.
fn gone_to(g: &Game) -> (Campaign, String) {
    let mut c = g.menu.game.clone();
    let n = (1..=50).find(|&n| c.can_choose(n)).unwrap();
    let mut there = c.clone();
    assert!(there.set_out_to(n));
    (c.mission, c.picked, c.calendar.here) = (n, there.picked, there.picked);
    (c, parcel::place(n).unwrap())
}

/// The host at the team's screen, on the way to mission 1, presses ACCEPT.
fn choose(a: &mut Game, others: &mut [&mut Game]) {
    let mut all = vec![a];
    all.extend(others.iter_mut().map(|g| &mut **g));
    if open(all[0]) {
        all[0].act(Act::Choose);
    }
    assert!(!open(all[0]));
    let (campaign, there) = gone_to(all[0]);
    all[0].come_in(Entry::Team, campaign);
    until(&mut all, "the team", |g| {
        g[0].menu.screen() == Screen::Team && g[0].menu.listens()
    });
    tap(all[0], ENTER);
    until(&mut all, "the lobby", |g| {
        g.iter().all(|g| mission(g) == there)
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
    assert_eq!(at(all[0]), Some(Act::Choose));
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
    let ready = |g: &Game| g.menu.listens();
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
    a.act(Act::Choose);
    assert!(!a.choosing() && !open(&a));
    until(&mut [&mut a, &mut b], "the menu", |g| {
        g[0].menu.screen() == Screen::MainMenu && g[0].menu.listens()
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
    // Back to the campaign: it stays chosen, unless it can be gone to no more.
    a.act(Act::Choose);
    until(&mut [&mut a, &mut b], "her at the menu", |g| {
        shown(g[0], Screen::MainMenu) && notes(g[1])[0].ends_with("getting ready")
    });
    assert_eq!(mission(&b), "Western Europe");
    let count = a.menu.game.calendar.count;
    assert!(count >= before && count < before + 400, "{count}");
    let t = a.menu.game.calendar.territories[9];
    a.menu.game.calendar.territories[9].owner = 0;
    a.menu.game.calendar.territories[9].mood = 100;
    until(&mut [&mut a, &mut b], "it taken back", |g| {
        mission(g[1]) == "Not chosen yet"
    });
    a.menu.game.calendar.territories[9] = t;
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
    until(&mut [&mut a], "the menu", |g| {
        g[0].menu.screen() == Screen::MainMenu && g[0].menu.listens()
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

/// To the shelf of saved games by the main menu's third line, and one of its buttons pressed.
fn shelf(games: &mut [&mut Game], button: (u16, u16)) {
    let shown = |g: &Game, screen| g.menu.screen() == screen && g.menu.listens();
    // (No key is heard while the way there is still being shown.)
    let mut tries = 0;
    while !shown(games[0], Screen::LoadSave) {
        if shown(games[0], Screen::MainMenu) {
            tap(games[0], 0x3D);
        }
        for _ in 0..20 {
            games.iter_mut().for_each(|g| _ = g.turn());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        tries += 1;
        assert!(tries < 200, "{:?}", games[0].menu.screen());
    }
    games[0].button(Button::Left, true, button);
    games[0].button(Button::Left, false, button);
    until(games, "the menu again", |g| shown(g[0], Screen::MainMenu));
}

/// A mission is won together and the campaign saved; both programs end. Another day the host
/// loads it, the other joins, and the next mission is played with what they had.
#[test]
fn a_campaign_is_saved_and_gone_on_with_another_day() {
    const SAVE: (u16, u16) = (99, 179);
    const LOAD: (u16, u16) = (48, 179);
    settle();
    for edition in [Edition::Syndicate, Edition::Revolt] {
        let pair = || {
            let (mut a, mut b) = (seeking("Ann")?, seeking("Bob")?);
            a.files_of(edition)?;
            meet(&mut a, &mut b, edition, true);
            Some((a, b))
        };
        let Some((mut a, mut b)) = pair() else {
            continue;
        };
        choose(&mut a, &mut [&mut b]);
        begin(&mut a, &mut b);
        same_turn(&mut a, &mut b);
        for g in [&mut a, &mut b] {
            let w = &mut g.mission.as_mut().unwrap().world;
            w.ending.flags |= bit::DONE;
        }
        for g in [&mut a, &mut b] {
            tap(g, SPACE);
        }
        until(&mut [&mut a, &mut b], "the debriefings", |g| {
            g.iter()
                .all(|g| g.mission.is_none() && g.menu.screen() == Screen::Debrief)
        });
        until(&mut [&mut a, &mut b], "it shown", |g| g[0].menu.listens());
        tap(&mut a, ESCAPE);
        // Something no new campaign has; and saved while Bob is still there.
        a.menu.game.calendar.money = 23_456;
        a.menu.game.rosters[0].swap(1, 9);
        shelf(&mut [&mut a, &mut b], SAVE);
        let c = a.menu.game.clone();
        assert_eq!(c.calendar.territories[9].owner, 0);
        drop((a, b));
        // Another day.
        let Some((mut a, mut b)) = pair() else {
            unreachable!()
        };
        a.act(Act::Choose);
        // (*American Revolt* gives the player this one from the start.)
        let new = Campaign::start_of(edition).calendar.territories[9].owner;
        assert_eq!(new == 0, edition == Edition::Revolt);
        assert_eq!(a.menu.game.calendar.territories[9].owner, new);
        assert!(a.menu.game.rosters != c.rosters);
        assert_ne!(a.menu.game.calendar.money, c.calendar.money);
        shelf(&mut [&mut a, &mut b], LOAD);
        let l = &a.menu.game;
        assert_eq!(l.calendar.territories[9].owner, 0);
        assert_eq!(l.calendar.money, c.calendar.money);
        assert_eq!(
            (l.calendar.day, l.calendar.year),
            (c.calendar.day, c.calendar.year)
        );
        assert!(l.rosters == c.rosters && l.calendar.research == c.calendar.research);
        assert_eq!((a.round(), people(&b)), (Round::Host, 2));
        // And on.
        choose(&mut a, &mut [&mut b]);
        begin(&mut a, &mut b);
        assert_eq!(world(&b).together.unwrap().you, 1);
        same_turn(&mut a, &mut b);
    }
}

/// The left button pressed on a place of the team's screen or research, in the 640 x 400 the
/// original has them in; and the pass that sees it.
fn press(g: &mut [&mut Game], who: usize, at: (u16, u16)) {
    let at = (at.0 / 2, at.1 / 2);
    g[who].moved(at);
    g[who].button(Button::Left, true, at);
    g[who].button(Button::Left, false, at);
    pass(g);
}

/// Time for a pass of everybody's screens, and for what comes of it to get around.
fn pass(g: &mut [&mut Game]) {
    let began = std::time::Instant::now();
    while began.elapsed().as_millis() < 250 {
        for g in g.iter_mut() {
            g.turn();
            assert_eq!(g.notice, None);
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}

fn shown(g: &Game, screen: Screen) -> bool {
    !open(g) && g.menu.screen() == screen && g.menu.listens()
}

fn buttons(g: &Game) -> Vec<Act> {
    match g.lobby() {
        Some((_, View::Lobby { buttons, .. })) => buttons.iter().map(|b| b.0).collect(),
        _ => Vec::new(),
    }
}

fn notes(g: &Game) -> Vec<String> {
    match g.lobby() {
        Some((_, View::Lobby { rows, .. })) => rows.into_iter().map(|r| r.note).collect(),
        _ => Vec::new(),
    }
}

/// The briefing as the lobby has it: what it is made of.
fn told(g: &Game) -> Option<(u16, u8, syn_menu::Language)> {
    let n = g.network.as_ref().unwrap();
    let View::Lobby { brief, .. } = view(g) else {
        return None;
    };
    let (mission, info, _) = n.told_for?;
    let words = match mission {
        0 => Vec::new(),
        _ => g.menu.told(mission, info).unwrap(),
    };
    assert_eq!(*brief.unwrap(), Told::new(mission, &words, &Font::new()));
    n.told_for
}

/// The agent of a place.
fn agent(g: &Game, place: usize) -> syn_engine::newgame::Recruit {
    let c = &g.menu.game;
    c.rosters[c.calendar.local as usize][c.slots[place] as usize]
}

/// Both have the same campaign, but for its clock, which only runs at its owner's.
fn same(a: &Game, b: &Game) {
    let of = |g: &Game| {
        let c = &g.menu.game;
        let r = &c.calendar.research;
        (
            c.rosters,
            c.slots,
            c.calendar.money,
            (r.kind, r.item, r.funding),
        )
    };
    assert!(of(a) == of(b));
}

// Places of the team's screen: whose agent, the tabs, a line of the list, PURCHASE, RESEARCH.
const PLACE: [(u16, u16); 4] = [(50, 117), (112, 117), (50, 195), (112, 195)];
const MODS: (u16, u16) = (80, 303);
const EQUIP: (u16, u16) = (80, 331);
const BUY: (u16, u16) = (560, 330);
const LAB: (u16, u16) = (80, 247);
/// The third line of the things to carry: the shotgun, 250 (as in the original's list).
const SHOTGUN: (u16, u16) = (560, 0x70 + 12 * 2 + 6);

/// The second thing the agent of the place picked carries.
const SECOND: (u16, u16) = (414, 324);
/// The first line of the things to build in: legs, 6000.
const LEGS: (u16, u16) = (560, 0x70 + 6);
/// Of research: the first line of what can be begun, and its RESEARCH.
const FIRST_OPEN: (u16, u16) = (80, 0x56 + 6);
const START: (u16, u16) = (80, 0xA8);

/// A thing of a list bought for the agent of the place picked.
fn buy(g: &mut [&mut Game], who: usize, tab: (u16, u16), line: (u16, u16)) {
    for at in [tab, line, BUY] {
        press(g, who, at);
    }
}

/// Between two missions both have the campaign: its money and research, and each his agents.
#[test]
fn the_guest_equips_his_own_agents_from_the_shared_money() {
    let Some((mut a, mut b)) = two() else { return };
    // Before Ann has begun one there is nothing to be done.
    assert_eq!(buttons(&b), [Act::Ready, Act::Leave]);
    a.act(Act::Choose);
    until(&mut [&mut a, &mut b], "a campaign", |g| {
        buttons(g[1]) == [Act::Ready, Act::Choose, Act::Team, Act::Leave]
    });
    assert!(notes(&b)[1].ends_with("agents 3 and 4  \u{00B7}  not ready"));
    b.act(Act::Ready);
    b.act(Act::Team);
    until(&mut [&mut a, &mut b], "the team", |g| {
        shown(g[1], Screen::Team) && shown(g[0], Screen::MainMenu)
    });
    assert_eq!(b.round(), Round::Hand);
    until(&mut [&mut a, &mut b], "whose they are", |g| {
        line(g[1]) == "Agents 3 and 4 are yours.  ACCEPT: the lobby"
    });
    let (start, gun) = (a.menu.game.calendar.money, (4, 11));
    let legs = |g: &Game, place| (agent(g, place).mods >> 1) & 3;
    // A shotgun for the agent of the place he has come to, which is his first.
    let all = &mut [&mut *a, &mut *b];
    buy(all, 1, EQUIP, SHOTGUN);
    same(all[0], all[1]);
    assert_eq!(
        (agent(all[0], 2).weapons[1], agent(all[0], 0).weapons[1]),
        (gun, (0, 0))
    );
    assert_eq!(all[0].menu.game.calendar.money, start - 250);
    // Ann's agents are not his to pick, nor to leave at home.
    press(all, 1, PLACE[0]);
    buy(all, 1, MODS, LEGS);
    let right = |g: &mut [&mut Game], who: usize, at: (u16, u16)| {
        let at = (at.0 / 2, at.1 / 2);
        g[who].button(Button::Right, true, at);
        g[who].button(Button::Right, false, at);
        pass(g);
    };
    right(all, 1, PLACE[0]);
    same(all[0], all[1]);
    assert_eq!([0, 1, 2, 3].map(|n| legs(all[0], n)), [0, 0, 1, 0]);
    assert_eq!(all[0].menu.game.placed(), [true; 4]);
    // The gun to the other of his: by the right button, held.
    let half = |at: (u16, u16)| (at.0 / 2, at.1 / 2);
    all[1].button(Button::Right, true, half(SECOND));
    all[1].moved(half(PLACE[3]));
    pass(all);
    // (Meanwhile nothing is changed under his hand: Ann buys, with him seeing it after.)
    assert!(all[1].menu.holding());
    all[0].menu.game.calendar.money = 6_100;
    pass(all);
    assert_ne!(all[1].menu.game.calendar.money, 6_100);
    assert_eq!(agent(all[0], 2).weapons[1], gun);
    all[1].button(Button::Right, false, half(PLACE[3]));
    pass(all);
    same(all[0], all[1]);
    assert_eq!(
        (agent(all[0], 2).weapons[1], agent(all[0], 3).weapons[1]),
        ((0, 0), gun)
    );
    // The money is enough for one pair of legs, and both press at once: one has them, and the
    // other sees it.
    let game = all[0].menu.game.clone();
    all[0].come_in(Entry::Team, game);
    until(all, "Ann's team", |g| shown(g[0], Screen::Team));
    // (His are not hers either, though the campaign is.)
    let before = all[0].menu.game.clone();
    for place in [PLACE[2], PLACE[3]] {
        right(all, 0, place);
        press(all, 0, place);
        press(all, 0, SECOND);
        press(all, 0, BUY);
    }
    assert!(all[0].menu.game.rosters == before.rosters);
    // One of his own can stay at home, and comes along again.
    right(all, 1, PLACE[3]);
    same(all[0], all[1]);
    assert_eq!(all[0].menu.game.placed(), [true, true, true, false]);
    right(all, 1, PLACE[3]);
    assert_eq!(all[0].menu.game.placed(), [true; 4]);
    press(all, 1, PLACE[3]);
    for who in [0, 1] {
        press(all, who, MODS);
        press(all, who, LEGS);
    }
    for g in all.iter_mut() {
        g.moved(half(BUY));
        g.button(Button::Left, true, half(BUY));
        g.button(Button::Left, false, half(BUY));
    }
    pass(all);
    pass(all);
    same(all[0], all[1]);
    assert_eq!(all[0].menu.game.calendar.money, 100);
    assert_eq!(legs(all[0], 0) + legs(all[0], 3), 1);
    // Research is everybody's: Bob begins some, Ann has it.
    press(all, 1, LAB);
    until(all, "the lab", |g| shown(g[1], Screen::Research));
    press(all, 1, FIRST_OPEN);
    press(all, 1, START);
    same(all[0], all[1]);
    assert_eq!(all[0].menu.game.calendar.research.kind, 2);
    // By ACCEPT from there to the team, and not to any of Ann's other screens.
    tap(all[1], ENTER);
    until(all, "the team again", |g| shown(g[1], Screen::Team));
    // The day is Ann's, and goes by at both.
    let day = all[1].menu.game.calendar.count;
    pass(all);
    assert_ne!(all[1].menu.game.calendar.count, day);
    // She chooses the mission: he is told, and she waits for him.
    let [host, guest] = &mut *all;
    choose_alone(host, guest);
    until(all, "him told", |g| {
        line(g[1]) == "The next mission is Western Europe."
    });
    assert!(notes(all[0])[1].ends_with("getting ready"));
    all[0].act(Act::Begin);
    assert_eq!(said(all[0]), "Not without Bob: not back in the lobby yet.");
    // What he does last is not lost by leaving at once.
    all[0].menu.game.calendar.money = 1_000;
    pass(all);
    press(all, 1, PLACE[2]);
    press(all, 1, EQUIP);
    press(all, 1, SHOTGUN);
    let at = half(BUY);
    all[1].moved(at);
    all[1].button(Button::Left, true, at);
    all[1].button(Button::Left, false, at);
    until(all, "it bought", |g| agent(g[1], 2).weapons[1] == gun);
    tap(all[1], ENTER);
    until(all, "him back", |g| {
        people(g[1]) == 2 && notes(g[0])[1].ends_with("not ready")
    });
    assert_eq!(all[0].menu.game.calendar.money, 750);
    assert_eq!(said(all[0]), "");
    begin(&mut a, &mut b);
    same_turn(&mut a, &mut b);
    // Everybody has what was bought, in the mission.
    for g in [&a, &b] {
        let (start, ..) = g.menu.game.into_mission();
        let of = |place: usize| start.rosters[0][g.menu.game.slots[place] as usize];
        assert_eq!((of(2).weapons[1], of(3).weapons[1]), (gun, gun));
        assert_eq!((of(2).mods >> 1) & 3, 1);
    }
    leave(&mut a);
    until(&mut [&mut a, &mut b], "the debriefings", |g| {
        g.iter().all(|g| g.mission.is_none())
    });
}

/// Whose the agents are goes by who is there and who is in the team.
#[test]
fn whose_they_are_changes_with_who_is_there() {
    let Some((mut a, mut b)) = two() else { return };
    a.act(Act::Choose);
    until(&mut [&mut a, &mut b], "a campaign", |g| {
        buttons(g[1]).contains(&Act::Team)
    });
    b.act(Act::Team);
    until(&mut [&mut a, &mut b], "the team", |g| {
        shown(g[1], Screen::Team)
    });
    // One more comes: Bob is left with the third alone.
    let mut c = seeking("Cid").unwrap();
    join(&a, &mut c);
    until(&mut [&mut a, &mut b, &mut c], "three", |g| {
        people(g[2]) == 3
    });
    let all = &mut [&mut *a, &mut *b, &mut *c];
    let own = |g: &Game| g.menu.game.hands(g.menu.seat);
    until(all, "the third his", |g| {
        own(g[1]) == [false, false, true, false] && line(g[1]).starts_with("Agent 3 is yours.")
    });
    assert_eq!(own(all[0]), [true, true, false, false]);
    // Ann takes all but one out of the team: whoever wants to puts one in again.
    let game = &mut all[0].menu.game;
    for place in [1, 2, 3] {
        let row = game.slots[place] as usize;
        game.rosters[0][row].place = 0;
    }
    game.team_count = 1;
    until(all, "nobody his", |g| {
        own(g[1]) == [false, true, true, true] && line(g[1]) == "ACCEPT: the lobby"
    });
    let at = (PLACE[2].0 / 2, PLACE[2].1 / 2);
    all[1].button(Button::Right, true, at);
    all[1].button(Button::Right, false, at);
    until(all, "him with one", |g| {
        g[0].menu.game.placed() == [true, false, true, false]
    });
    until(all, "it his", |g| {
        line(g[1]).starts_with("Agent 3 is yours.")
    });
    // And the host's program ends while somebody is at it.
    drop((a, c));
    until(&mut [&mut b], "the end", |g| open(g[0]) && self::own(g[0]));
    assert_eq!(said(&b), "The host has closed the game.");
}

/// The button BRIEF on the map, ACCEPT and INFO in the briefing, and more tax for a territory.
const BRIEF: (u16, u16) = (80, 359);
const INFO: (u16, u16) = (560, 133);
const MORE: (u16, u16) = (0x1BA, 0x162);
/// A territory by Western Europe, and where it is.
const NEXT: (u8, (u16, u16)) = (4, (356, 60));

/// Bob goes from the lobby over the map to a mission, and it is the one they play.
#[test]
fn the_guest_chooses_the_mission() {
    let Some((mut a, mut b)) = two() else { return };
    a.act(Act::Choose);
    until(&mut [&mut a, &mut b], "a campaign", |g| {
        buttons(g[1]).contains(&Act::Choose)
    });
    // Ann has Western Europe already, and so its neighbours can be gone to.
    let game = &mut a.menu.game;
    game.calendar.territories[9].owner = 0;
    game.calendar.territories[9].mood = 100;
    game.picked = 9;
    let (money, tax) = (game.calendar.money, game.calendar.territories[9].next_tax);
    let all = &mut [&mut *a, &mut *b];
    pass(all);
    all[1].act(Act::Choose);
    until(all, "the map", |g| shown(g[1], Screen::Map));
    assert_eq!(all[1].menu.game.picked, 9);
    // The taxes are everybody's.
    press(all, 1, MORE);
    assert_eq!(all[0].menu.game.calendar.territories[9].next_tax, tax + 1);
    // He looks elsewhere than she does, whatever she does meanwhile.
    press(all, 1, NEXT.1);
    assert_eq!(all[1].menu.game.picked, NEXT.0);
    all[0].menu.game.calendar.money -= 1;
    pass(all);
    assert_eq!(
        (all[0].menu.game.picked, all[1].menu.game.picked),
        (9, NEXT.0)
    );
    assert_eq!(all[1].menu.game.calendar.money, money - 1);
    press(all, 1, BRIEF);
    until(all, "the briefing", |g| shown(g[1], Screen::Brief));
    press(all, 1, INFO);
    pass(all);
    let info = |g: &Game| g.menu.game.info[NEXT.0 as usize];
    assert_eq!((info(all[0]), info(all[1])), (1, 1));
    assert!(all[0].menu.game.calendar.money < money - 1);
    assert_eq!(
        all[0].menu.game.calendar.money,
        all[1].menu.game.calendar.money
    );
    tap(all[1], ENTER);
    until(all, "the team", |g| shown(g[1], Screen::Team));
    assert_eq!(mission(all[1]), "");
    tap(all[1], ENTER);
    let there = parcel::place(all[1].menu.game.mission).unwrap();
    until(all, "it chosen", |g| mission(g[1]) == there);
    // Ann hears of it on her menu, and goes to the lobby.
    until(all, "her told", |g| {
        line(g[0]) == format!("The next mission is {there}.")
    });
    tap(all[0], ESCAPE);
    assert!(open(all[0]) && mission(all[0]) == there);
    until(all, "her back", |g| notes(g[1])[0].ends_with("hosting"));
    begin(&mut a, &mut b);
    same_turn(&mut a, &mut b);
    let told = b.doing();
    assert_eq!(told.details, format!("Syndicate: {there}"));
    assert_eq!(
        (told.state.as_str(), told.party),
        ("Co-op mission", Some((2, 4)))
    );
    for g in [&a, &b] {
        let game = &g.menu.game;
        assert_eq!((game.picked, game.calendar.here), (NEXT.0, NEXT.0));
        assert_eq!(
            parcel::place(g.mission.as_ref().unwrap().number),
            Some(there.clone())
        );
    }
}

/// The mission one has gone to on the map is in the other's lobby before it is accepted, whoever
/// of the two it is; and no longer once one has left it.
#[test]
fn a_mission_gone_to_is_seen_in_the_lobby_before_it_is_accepted() {
    let Some((mut a, mut b)) = two() else { return };
    a.act(Act::Choose);
    until(&mut [&mut a, &mut b], "a campaign", |g| {
        buttons(g[1]).contains(&Act::Choose)
    });
    let all = &mut [&mut *a, &mut *b];
    assert_eq!(mission(all[1]), "Not chosen yet");
    // Ann, whose campaign it is, at the team's screen on the way to a mission: Bob's lobby has it.
    let (campaign, there) = gone_to(all[0]);
    let looks = format!("{there} (not accepted yet)");
    all[0].come_in(Entry::Team, campaign);
    until(all, "the team", |g| shown(g[0], Screen::Team));
    until(all, "him told", |g| mission(g[1]) == looks);
    assert!(notes(all[1])[0].ends_with(&format!("looking at {there}")));
    let of = all[0].menu.game.mission;
    until(all, "him to read", |g| {
        told(g[1]).is_some_and(|t| t.0 == of)
    });
    assert!(all[1].menu.told(of, 0).is_some());
    // What she has bought of it, too.
    let t = parcel::territory(of).unwrap();
    all[0].menu.game.info[t] = 2;
    until(all, "him to read on", |g| {
        told(g[1]).is_some_and(|t| (t.0, t.1) == (of, 2))
    });
    all[0].menu.game.info[t] = 0;
    // At the main menu again she has none before her.
    let campaign = all[0].menu.game.clone();
    all[0].come_in(Entry::Menu, campaign);
    until(all, "the main menu", |g| shown(g[0], Screen::MainMenu));
    until(all, "him told", |g| mission(g[1]) == "Not chosen yet");
    assert!(notes(all[1])[0].ends_with("getting ready"));
    until(all, "nothing to read", |g| {
        told(g[1]).is_some_and(|t| t.0 == 0)
    });
    // Bob at the map: nothing yet. At the briefing: Ann, at her menu, is told, and her lobby
    // has it.
    all[1].act(Act::Choose);
    until(all, "the map", |g| shown(g[1], Screen::Map));
    pass(all);
    assert!(!line(all[0]).contains("looking"));
    press(all, 1, BRIEF);
    until(all, "the briefing", |g| shown(g[1], Screen::Brief));
    assert_eq!(parcel::place(all[1].menu.game.mission).unwrap(), there);
    until(all, "her told", |g| {
        line(g[0]) == format!("Bob is looking at {there}.")
    });
    tap(all[0], ESCAPE);
    assert!(open(all[0]));
    until(all, "her lobby", |g| mission(g[0]) == looks);
    assert!(notes(all[0])[1].ends_with(&format!("looking at {there}")));
    // She reads along; and what he buys of it is there for her as well.
    until(all, "her to read", |g| {
        told(g[0]).is_some_and(|t| (t.0, t.1) == (of, 0))
    });
    press(all, 1, INFO);
    until(all, "more of it", |g| {
        told(g[0]).is_some_and(|t| (t.0, t.1) == (of, 1))
    });
    // On to the team it stays; accepted, it is the one chosen and no more than that.
    tap(all[1], ENTER);
    until(all, "the team", |g| shown(g[1], Screen::Team));
    pass(all);
    assert_eq!(mission(all[0]), looks);
    tap(all[1], ENTER);
    until(all, "it chosen", |g| g.iter().all(|g| mission(g) == there));
    until(all, "both to read", |g| {
        g.iter()
            .all(|g| told(g).is_some_and(|t| (t.0, t.1) == (of, 1)))
    });
    assert!(notes(all[0])[1].ends_with("not ready"));
}

/// In *American Revolt* it is the same, and so it is after a mission: from the debriefing to the
/// lobby, with nothing begun before.
#[test]
fn after_a_mission_of_the_data_disk_too() {
    let (Some(mut a), Some(mut b)) = (seeking("Ann"), seeking("Bob")) else {
        return;
    };
    if a.files_of(Edition::Revolt).is_none() {
        return;
    }
    meet(&mut a, &mut b, Edition::Revolt, true);
    choose(&mut a, &mut [&mut b]);
    // (Its own briefing, in both lobbies: the files of the one game are not the other's.)
    let revolt = |g: &Game| g.menu.setup.dir == *g.files_of(Edition::Revolt).unwrap().dir;
    until(&mut [&mut a, &mut b], "it to read", |g| {
        g.iter()
            .all(|g| told(g).is_some_and(|t| t.0 != 0) && revolt(g))
    });
    begin(&mut a, &mut b);
    same_turn(&mut a, &mut b);
    for g in [&mut a, &mut b] {
        g.mission.as_mut().unwrap().world.ending.flags |= bit::DONE;
    }
    for g in [&mut a, &mut b] {
        tap(g, SPACE);
    }
    until(&mut [&mut a, &mut b], "the debriefings", |g| {
        let there = |g: &Game| g.mission.is_none() && shown(g, Screen::Debrief);
        there(g[0]) && there(g[1])
    });
    // Ann is through with hers, and has chosen again, with Bob at his still.
    tap(&mut a, ENTER);
    choose_alone(&mut a, &mut b);
    a.act(Act::Begin);
    assert!(said(&a).starts_with("Not without Bob"), "{}", said(&a));
    tap(&mut b, ENTER);
    until(&mut [&mut a, &mut b], "him back", |g| {
        buttons(g[1]).contains(&Act::Team) && said(g[0]).is_empty()
    });
    b.act(Act::Team);
    until(&mut [&mut a, &mut b], "the team", |g| {
        shown(g[1], Screen::Team)
    });
    let all = &mut [&mut *a, &mut *b];
    let (money, free) = (all[0].menu.game.calendar.money, |g: &Game| {
        agent(g, 2).weapons.iter().position(|w| w.0 == 0).unwrap()
    });
    let slot = free(all[0]);
    buy(all, 1, EQUIP, SHOTGUN);
    same(all[0], all[1]);
    assert_eq!(all[0].menu.game.calendar.money, money - 250);
    assert_eq!(agent(all[0], 2).weapons[slot], (4, 11));
    tap(all[1], ENTER);
    until(all, "the lobby", |g| {
        people(g[1]) == 2 && notes(g[0])[1].ends_with("not ready")
    });
    begin(&mut a, &mut b);
    same_turn(&mut a, &mut b);
}

/// The host at ACCEPT, wherever the other is.
fn choose_alone(a: &mut Game, b: &mut Game) {
    let (campaign, there) = gone_to(a);
    a.come_in(Entry::Team, campaign);
    until(&mut [a, b], "her team", |g| shown(g[0], Screen::Team));
    tap(a, ENTER);
    until(&mut [a, b], "her in the lobby", |g| mission(g[0]) == there);
}
