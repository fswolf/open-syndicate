use super::*;
use crate::message::Copies;
use crate::PROTOCOL;
use syn_engine::newgame::Recruit;
use syn_engine::orders::Order;

const HOST: Peer = 1;

fn offer() -> Offer {
    Offer {
        version: "1".into(),
        played: Played::default(),
        data: 7,
        mission: 90,
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn hello(name: &str, token: u64, have: u32) -> Up {
    Up::Hello(Box::new(Hello {
        protocol: PROTOCOL,
        version: "1".into(),
        copies: Copies {
            syndicate: Some(7),
            revolt: Some(8),
        },
        name: name.into(),
        token,
        have,
    }))
}

fn order(code: u8, a: u16) -> Sent {
    Sent {
        order: Order {
            code,
            a,
            b: 0,
            c: 0,
        },
        purse: 0,
    }
}

/// Somebody new comes, and says with what agents.
fn come(h: &mut Hub, peer: Peer, name: &str, token: u64) {
    h.heard(peer, &hello(name, token, 0).bytes(), ms(0));
    armed(h, peer);
}

fn armed(h: &mut Hub, peer: Peer) {
    let company = Company {
        roster: [Recruit::NOBODY; 18],
        money: 1,
    };
    h.heard(peer, &Up::Company(Box::new(company)).bytes(), ms(0));
}

/// A hub with its own player and so many others in the lobby.
fn with(others: u64) -> Hub {
    let mut h = Hub::new(offer(), 5);
    let host = h.host_token();
    come(&mut h, HOST, "Host", host);
    for n in 0..others {
        come(&mut h, 2 + n, "Guest", 0);
    }
    h
}

fn sent_to(h: &mut Hub, peer: Peer) -> Vec<Down> {
    let (out, _) = h.take();
    out.into_iter()
        .filter(|o| o.0 == peer)
        .map(|o| o.1)
        .collect()
}

fn turns_of(downs: Vec<Down>) -> Vec<(u32, Turn)> {
    let mut all = Vec::new();
    for d in downs {
        if let Down::Turns { first, turns, .. } = d {
            all.extend((first..).zip(turns));
        }
    }
    all
}

/// The match begun, and loaded by all at 1 ms.
fn playing(others: u64) -> Hub {
    let mut h = with(others);
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    for peer in 1..=1 + others {
        played(&mut h, peer, 0, 0);
    }
    h.take();
    h
}

fn played(h: &mut Hub, peer: Peer, turns: u32, digest: u32) {
    let up = Up::Played {
        game: 1,
        turns,
        digest,
    };
    h.heard(peer, &up.bytes(), ms(1));
}

fn give(h: &mut Hub, peer: Peer, orders: Vec<Sent>) {
    h.heard(peer, &Up::Orders { game: 1, orders }.bytes(), ms(1));
}

#[test]
fn who_comes_is_welcomed_named_and_shown_to_all() {
    let mut h = with(2);
    let downs = sent_to(&mut h, HOST);
    let Some(Down::Lobby(l)) = downs.last() else {
        panic!("{downs:?}");
    };
    let names: Vec<_> = l.people.iter().map(|p| (&p.name[..], p.host)).collect();
    assert_eq!(
        names,
        [("Host", true), ("Guest", false), ("Guest 2", false)]
    );
}

#[test]
fn who_cannot_play_along_is_told_why() {
    let mut h = with(7);
    let why = |h: &mut Hub, peer, up: Vec<u8>| {
        h.take();
        h.heard(peer, &up, ms(0));
        let (out, closing) = h.take();
        assert_eq!(closing, [peer]);
        match &out[..] {
            [(p, Down::No(no))] if *p == peer => no.clone(),
            other => panic!("{other:?}"),
        }
    };
    let other = |change: fn(&mut Hello)| {
        let Up::Hello(mut b) = hello("x", 0, 0) else {
            unreachable!()
        };
        change(&mut b);
        Up::Hello(b).bytes()
    };
    assert_eq!(why(&mut h, 20, other(|_| ())), No::Full);
    assert_eq!(
        why(&mut h, 21, other(|h| h.version = "2".into())),
        No::Version("1".into())
    );
    assert_eq!(
        why(&mut h, 22, other(|h| h.protocol += 1)),
        No::Version("1".into())
    );
    assert_eq!(
        why(&mut h, 23, other(|h| h.copies.syndicate = None)),
        No::Without { revolt: false }
    );
    assert_eq!(
        why(&mut h, 24, other(|h| h.copies.syndicate = Some(8))),
        No::Data
    );
    assert_eq!(why(&mut h, 25, b"GET /".to_vec()), No::Garbled);
    assert_eq!(why(&mut h, 26, Up::Begin.bytes()), No::Garbled);
}

#[test]
fn only_the_hubs_player_chooses_and_begins() {
    let mut h = with(1);
    h.heard(2, &Up::Mission(95).bytes(), ms(1));
    h.heard(2, &Up::Begin.bytes(), ms(1));
    assert!(h.playing.is_none() && h.mission == 90);
    h.heard(HOST, &Up::Mission(95).bytes(), ms(1));
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    let downs = sent_to(&mut h, 2);
    let begin = downs.iter().find_map(|d| match d {
        Down::Begin(b) => Some(b),
        _ => None,
    });
    let b = begin.unwrap();
    assert_eq!((b.mission, b.you, b.names.len()), (95, 1, 2));
    // Nothing goes on before the mission is loaded everywhere.
    h.tick(ms(500));
    played(&mut h, HOST, 0, 0);
    h.tick(ms(600));
    assert!(turns_of(sent_to(&mut h, HOST)).is_empty());
    played(&mut h, 2, 0, 0);
    h.tick(ms(700));
    assert_eq!(turns_of(sent_to(&mut h, HOST)), [(0, vec![])]);
}

#[test]
fn a_turn_holds_what_has_come_and_waits_for_nobody() {
    let mut h = playing(2);
    h.tick(ms(10));
    h.take();
    give(&mut h, 2, vec![order(3, 5)]);
    give(&mut h, 3, vec![order(4, 6), order(6, 1)]);
    h.tick(ms(100));
    assert!(turns_of(sent_to(&mut h, HOST)).is_empty());
    h.tick(ms(107));
    let (out, _) = h.take();
    let want = vec![
        Event::Order(1, order(3, 5)),
        Event::Order(2, order(4, 6)),
        Event::Order(2, order(6, 1)),
    ];
    for peer in 1..=3 {
        let to = out.iter().filter(|o| o.0 == peer).map(|o| o.1.clone());
        assert_eq!(turns_of(to.collect()), [(1, want.clone())]);
    }
    // Ten a second, near enough, heard from or not; and what a stop of the
    // hub's own takes is not made up for.
    h.tick(ms(1068));
    assert_eq!(turns_of(sent_to(&mut h, 2)).len(), 10);
    h.tick(ms(9000));
    assert_eq!(turns_of(sent_to(&mut h, 2)).len(), 1);
}

#[test]
fn unfair_orders_are_passed_over() {
    let mut h = playing(1);
    h.tick(ms(10));
    // Another's agent chosen; the cheats; leaving; a level of nobody's.
    let bad = [
        order(6, 9),
        order(0x17, 0),
        order(0x1B, 0),
        order(1, 0),
        order(2, 0),
        order(0x0C, 200),
        order(0xFF, 0),
    ];
    give(&mut h, 2, bad.to_vec());
    h.take();
    h.tick(ms(107));
    assert_eq!(turns_of(sent_to(&mut h, 2)), [(1, vec![])]);
    // More than a hand can make: the last 32.
    give(&mut h, 2, (0..60).map(|n| order(3, n)).collect());
    h.tick(ms(203));
    let turns = turns_of(sent_to(&mut h, 2));
    assert_eq!(turns[0].1.len(), 32);
    assert_eq!(turns[0].1[0], Event::Order(1, order(3, 28)));
}

#[test]
fn who_is_cut_off_comes_back_to_the_turns_missed() {
    let mut h = playing(1);
    let token = h.people[1].token;
    h.tick(ms(10));
    h.gone(2, ms(20));
    give(&mut h, HOST, vec![order(3, 1)]);
    h.tick(ms(500));
    h.take();
    h.heard(9, &hello("Guest", token, 1).bytes(), ms(510));
    let downs = sent_to(&mut h, 9);
    assert!(!downs.iter().any(|d| matches!(d, Down::Begin(_))));
    let turns = turns_of(downs);
    assert_eq!((turns[0].0, turns.len()), (1, 5));
    assert_eq!(turns[0].1, [Event::Order(0, order(3, 1))]);
    // With the program started again there is no token: the name does, and
    // all of the match comes.
    h.gone(9, ms(520));
    h.take();
    h.heard(10, &hello("Guest", 0, 0).bytes(), ms(530));
    let downs = sent_to(&mut h, 10);
    assert!(downs
        .iter()
        .any(|d| matches!(d, Down::Begin(b) if b.you == 1)));
    assert_eq!(turns_of(downs).len(), 6);
    // Nobody takes the place of somebody who is there, or of the hub's.
    h.heard(11, &hello("Guest", 0, 0).bytes(), ms(530));
    h.gone(HOST, ms(530));
    h.heard(12, &hello("Host", 0, 0).bytes(), ms(530));
    let names: Vec<_> = h.people.iter().map(|p| (&p.name[..], p.peer)).collect();
    assert_eq!(
        names,
        [
            ("Host", None),
            ("Guest", Some(10)),
            ("Guest 2", Some(11)),
            ("Host 2", Some(12))
        ]
    );
}

#[test]
fn who_does_not_come_back_has_left() {
    let mut h = playing(1);
    h.tick(ms(10));
    h.gone(2, ms(20));
    let said = |h: &mut Hub| {
        let turns = turns_of(sent_to(h, HOST));
        turns.iter().any(|t| t.1.contains(&Event::Left(1)))
    };
    let mut now = 20;
    while now < 60_000 {
        now += 1000;
        h.heard(HOST, &Up::Pong(0).bytes(), ms(now));
        h.tick(ms(now));
        assert!(now > 60_000 || !said(&mut h), "{now}");
    }
    h.tick(ms(now + 200));
    assert!(h.people.len() == 1);
    // The last to leave ends the match.
    h.heard(HOST, &Up::Leave { game: 1 }.bytes(), ms(now + 300));
    assert!(h.playing.is_none());
}

#[test]
fn a_machine_that_says_nothing_is_cut_off() {
    let mut h = playing(1);
    h.heard(HOST, &Up::Pong(0).bytes(), ms(11_000));
    h.tick(ms(12_100));
    let (_, closing) = h.take();
    assert_eq!(closing, [2]);
    assert!(h.people[1].peer.is_none() && h.people[1].gone.is_some());
}

#[test]
fn whose_mission_differs_plays_it_again_and_not_for_ever() {
    let mut h = playing(2);
    for n in 0..9 {
        h.tick(ms(10 + 100 * n));
    }
    let told = |h: &mut Hub, peer| {
        sent_to(h, peer)
            .iter()
            .any(|d| matches!(d, Down::Astray { .. }))
    };
    // The hub's own is wrong when the two others agree.
    played(&mut h, HOST, 1, 5);
    played(&mut h, 2, 1, 6);
    h.take();
    played(&mut h, 3, 1, 6);
    assert!(told(&mut h, HOST));
    // All the same: nothing.
    (1..=3).for_each(|p| played(&mut h, p, 2, 9));
    assert!(h.take().0.is_empty());
    // Of three opinions the hub's is taken; the fourth time is the last.
    for turn in 3..6 {
        played(&mut h, HOST, turn, 1);
        played(&mut h, 2, turn, 1);
        played(&mut h, 3, turn, 2);
        assert!(told(&mut h, 3));
    }
    played(&mut h, HOST, 6, 1);
    played(&mut h, 2, 6, 1);
    played(&mut h, 3, 6, 2);
    let (out, closing) = h.take();
    assert!(out.contains(&(3, Down::No(No::Astray))) && closing == [3]);
    assert_eq!(h.people.len(), 2);
}

#[test]
fn a_match_over_leads_back_to_the_lobby_and_another() {
    let mut h = playing(1);
    h.heard(2, &Up::Leave { game: 1 }.bytes(), ms(2));
    h.heard(HOST, &Up::Leave { game: 1 }.bytes(), ms(2));
    h.heard(HOST, &Up::Begin.bytes(), ms(3));
    // What comes late of the first match is of no matter to the second.
    give(&mut h, 2, vec![order(3, 1)]);
    h.heard(2, &Up::Leave { game: 1 }.bytes(), ms(4));
    let m = h.playing.as_ref().unwrap();
    assert_eq!((m.begin.game, h.people[1].playing), (2, Some(1)));
    assert!(h.people[1].waiting.is_empty());
}

/// A hub for a campaign, with its own player and so many others.
fn together(others: u64) -> Hub {
    let mut h = Hub::new(
        Offer {
            played: Played {
                revolt: true,
                together: true,
            },
            data: 8,
            mission: 0,
            ..offer()
        },
        5,
    );
    // (Somebody quicker than the hub's own player.)
    come(&mut h, 2, "Guest", 0);
    let host = h.host_token();
    come(&mut h, HOST, "Host", host);
    for n in 1..others {
        come(&mut h, 2 + n, "Guest", 0);
    }
    h
}

fn chosen(h: &mut Hub, peer: Peer, mission: u16, campaign: Vec<u8>) {
    h.heard(peer, &Up::Campaign(campaign).bytes(), ms(1));
    h.heard(peer, &Up::Mission(mission).bytes(), ms(1));
}

fn begins(downs: &[Down]) -> Vec<&Begin> {
    let mut all = Vec::new();
    for d in downs {
        if let Down::Begin(b) = d {
            all.push(&**b);
        }
    }
    all
}

#[test]
fn a_campaign_is_its_owners_and_begins_with_it() {
    let mut h = together(2);
    // Without a mission there is nothing to begin.
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    // Nobody else's campaign is taken.
    chosen(&mut h, 2, 5, vec![1]);
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    assert!(begins(&sent_to(&mut h, HOST)).is_empty());
    chosen(&mut h, HOST, 7, vec![4, 5, 6]);
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    let (out, _) = h.take();
    for (peer, you, name) in [(HOST, 0, "Host"), (2, 1, "Guest"), (3, 2, "Guest 2")] {
        let downs: Vec<_> = out
            .iter()
            .filter(|o| o.0 == peer)
            .map(|o| o.1.clone())
            .collect();
        let all = begins(&downs);
        let [b] = all[..] else { panic!("{peer}") };
        assert_eq!((b.mission, b.you), (7, you));
        assert_eq!(b.campaign, [4, 5, 6]);
        // The hub's own player is the first, whoever came first.
        assert_eq!(b.names[you as usize], name);
    }
}

#[test]
fn a_mission_taken_back_is_not_begun() {
    let mut h = together(1);
    chosen(&mut h, HOST, 7, vec![4]);
    h.heard(HOST, &Up::Mission(0).bytes(), ms(1));
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    let downs = sent_to(&mut h, 2);
    assert!(begins(&downs).is_empty());
    let Some(Down::Lobby(l)) = downs.last() else {
        panic!()
    };
    assert_eq!((l.mission, l.on), (0, false));
}

/// What of the campaign somebody was sent, and the number with the last of it.
fn campaign_of(downs: &[Down], mut has: Vec<u8>) -> (Vec<u8>, u32) {
    let mut last = 0;
    for d in downs {
        match d {
            Down::Campaign { campaign, dealt } => (has, last) = (campaign.clone(), *dealt),
            Down::Change { patch, dealt } => {
                crate::patch::mend(&mut has, patch).unwrap();
                last = *dealt;
            }
            _ => {}
        }
    }
    (has, last)
}

#[test]
fn everybody_has_the_campaign_as_its_owner_has_it() {
    let mut h = together(2);
    let first = vec![7; 100];
    chosen(&mut h, HOST, 3, first.clone());
    let (out, _) = h.take();
    let of = |out: &[(Peer, Down)], peer| -> Vec<Down> {
        let his = out.iter().filter(|o| o.0 == peer);
        his.map(|o| o.1.clone()).collect()
    };
    assert_eq!(campaign_of(&of(&out, 2), vec![]), (first.clone(), 0));
    // Something one of them does goes to its owner, and to nobody else.
    let deals = Up::Deals {
        number: 1,
        deals: vec![5; 8],
    };
    h.heard(3, &deals.bytes(), ms(2));
    let (out, _) = h.take();
    let done = Down::Deals {
        name: "Guest 2".into(),
        number: 1,
        deals: vec![5; 8],
    };
    assert_eq!(out, [(HOST, done)]);
    // The owner's are changes, not doings.
    h.heard(HOST, &deals.bytes(), ms(2));
    assert!(h.take().0.is_empty());
    let mut second = first.clone();
    second[40] = 1;
    let change = |from: Peer, dealt: Option<(String, u32)>| {
        let patch = crate::patch::patch(&first, &second).unwrap();
        (from, Up::Change { patch, dealt }.bytes())
    };
    // Nobody else changes it.
    let (from, b) = change(2, None);
    h.heard(from, &b, ms(3));
    assert!(h.take().0.is_empty());
    let (from, b) = change(HOST, Some(("Guest 2".into(), 1)));
    h.heard(from, &b, ms(3));
    let (out, _) = h.take();
    assert_eq!(
        campaign_of(&of(&out, 2), first.clone()),
        (second.clone(), 0)
    );
    assert_eq!(
        campaign_of(&of(&out, 3), first.clone()),
        (second.clone(), 1)
    );
    assert!(of(&out, HOST).is_empty());
    // Who comes later has it whole; and the mission is of what it is by then.
    h.gone(2, ms(4));
    come(&mut h, 5, "Late", 0);
    let downs = sent_to(&mut h, 5);
    assert_eq!(campaign_of(&downs, vec![]), (second.clone(), 0));
    h.heard(HOST, &Up::Begin.bytes(), ms(5));
    let downs = sent_to(&mut h, 5);
    assert_eq!(begins(&downs)[0].campaign, second);
}

#[test]
fn nothing_begins_until_all_are_back_in_the_lobby() {
    let mut h = together(2);
    chosen(&mut h, HOST, 3, vec![7; 10]);
    h.heard(2, &Up::Ready(true).bytes(), ms(1));
    h.heard(2, &Up::Busy(true).bytes(), ms(1));
    let downs = sent_to(&mut h, HOST);
    let Some(Down::Lobby(l)) = downs.last() else {
        panic!()
    };
    let one = l.people.iter().find(|p| p.name == "Guest").unwrap();
    assert!(one.busy && !one.ready);
    h.heard(HOST, &Up::Begin.bytes(), ms(2));
    h.tick(ms(3000));
    assert!(begins(&sent_to(&mut h, HOST)).is_empty());
    h.heard(2, &Up::Busy(false).bytes(), ms(3001));
    // (It is not begun by itself either.)
    h.tick(ms(3002));
    assert!(begins(&sent_to(&mut h, HOST)).is_empty());
    h.heard(HOST, &Up::Begin.bytes(), ms(3003));
    assert_eq!(begins(&sent_to(&mut h, HOST)).len(), 1);
}

#[test]
fn a_campaign_is_for_four() {
    let mut h = together(3);
    h.take();
    h.heard(9, &hello("Late", 0, 0).bytes(), ms(1));
    assert_eq!(sent_to(&mut h, 9), [Down::No(No::Full)]);
}

/// Who comes has no need to know: it is in the welcome.
#[test]
fn what_is_played_is_told() {
    for (mut h, revolt, together) in [(with(0), false, false), (together(1), true, true)] {
        h.take();
        h.heard(9, &hello("Late", 0, 0).bytes(), ms(1));
        let downs = sent_to(&mut h, 9);
        let Some(Down::Welcome { lobby, .. }) = downs.first() else {
            panic!("{downs:?}")
        };
        assert_eq!(lobby.played, Played { revolt, together });
    }
}

/// Let in, and not yet said with what agents: nothing begins without them.
#[test]
fn nobody_is_taken_along_without_agents() {
    let mut h = with(1);
    h.heard(9, &hello("Late", 0, 0).bytes(), ms(1));
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    assert!(h.playing.is_none());
    armed(&mut h, 9);
    // Begin has been pressed: once is enough.
    h.tick(ms(50));
    let m = h.playing.as_ref().unwrap();
    assert_eq!((m.begin.names.len(), m.begin.companies.len()), (3, 3));
    // Nobody waits for ever.
    let mut h = with(1);
    h.heard(9, &hello("Mute", 0, 0).bytes(), ms(0));
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    h.tick(ms(1900));
    assert!(h.playing.is_none());
    h.tick(ms(2100));
    assert_eq!(h.playing.as_ref().unwrap().begin.names, ["Host", "Guest"]);
    assert!(sent_to(&mut h, 9).contains(&Down::No(No::Garbled)));
}

/// Order 2, that one has seen enough, is only for a campaign.
#[test]
fn enough_is_said_only_where_all_have_to() {
    for (mut h, want) in [(together(1), 1), (with(1), 0)] {
        chosen(&mut h, HOST, 7, vec![4]);
        h.heard(HOST, &Up::Begin.bytes(), ms(1));
        (1..=2).for_each(|p| played(&mut h, p, 0, 0));
        give(&mut h, 2, vec![order(2, 0), order(0x17, 0)]);
        h.tick(ms(500));
        let events: usize = turns_of(sent_to(&mut h, HOST))
            .iter()
            .map(|t| t.1.len())
            .sum();
        assert_eq!(events, want);
    }
}

#[test]
fn a_campaigns_mission_is_over_when_its_owner_is_out() {
    let mut h = together(2);
    chosen(&mut h, HOST, 7, vec![4]);
    h.heard(HOST, &Up::Begin.bytes(), ms(1));
    // Not again with the same: it is played.
    let lobby = |h: &mut Hub| match sent_to(h, 2).pop() {
        Some(Down::Lobby(l)) => l,
        d => panic!("{d:?}"),
    };
    let l = lobby(&mut h);
    assert_eq!((l.mission, l.on), (0, true));
    // One guest's connection is gone, the other is slow; the owner is out first.
    h.gone(3, ms(2));
    h.heard(HOST, &Up::Leave { game: 1 }.bytes(), ms(3));
    let l = lobby(&mut h);
    assert!(!l.on && l.people.iter().all(|p| p.playing.is_none()));
    chosen(&mut h, HOST, 8, vec![5]);
    // What the slow one says of the last mission is passed over.
    played(&mut h, 2, 0, 9);
    h.heard(2, &Up::Leave { game: 1 }.bytes(), ms(4));
    assert_eq!(lobby(&mut h).mission, 8);
    h.heard(HOST, &Up::Begin.bytes(), ms(5));
    let downs = sent_to(&mut h, 2);
    let all = begins(&downs);
    assert_eq!((all[0].mission, all[0].names.len()), (8, 2));
}

#[test]
fn the_mission_one_has_gone_to_is_in_the_lobby_while_one_is_out_of_it() {
    let mut h = together(2);
    let looks = |h: &mut Hub, who: &str| {
        let downs = sent_to(h, HOST);
        let Some(Down::Lobby(l)) = downs.last() else {
            panic!()
        };
        l.people.iter().find(|p| p.name == who).unwrap().looks
    };
    // In the lobby one has none.
    sent_to(&mut h, HOST);
    h.heard(2, &Up::Looks(9).bytes(), ms(1));
    assert!(sent_to(&mut h, HOST).is_empty());
    h.heard(2, &Up::Busy(true).bytes(), ms(2));
    h.heard(2, &Up::Looks(9).bytes(), ms(3));
    assert_eq!(looks(&mut h, "Guest"), 9);
    // Said again it is not news; another one is.
    h.heard(2, &Up::Looks(9).bytes(), ms(4));
    assert!(sent_to(&mut h, HOST).is_empty());
    h.heard(2, &Up::Looks(4).bytes(), ms(5));
    assert_eq!(looks(&mut h, "Guest"), 4);
    // The host's too; and back in the lobby it is gone.
    h.heard(HOST, &Up::Busy(true).bytes(), ms(6));
    h.heard(HOST, &Up::Looks(2).bytes(), ms(7));
    assert_eq!(looks(&mut h, "Host"), 2);
    h.heard(2, &Up::Busy(false).bytes(), ms(8));
    assert_eq!(looks(&mut h, "Guest"), 0);
}
