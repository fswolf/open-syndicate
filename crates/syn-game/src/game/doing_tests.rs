use super::super::network::tests::{alone, begin, people, seeking, started, two, until};
use super::*;
use syn_shell::lobby::Act;

fn lines(g: &mut Game) -> (String, String, Option<(usize, usize)>) {
    let a = g.doing();
    (a.details, a.state, a.party)
}

#[test]
fn alone_it_says_where_one_is() {
    let Some(mut g) = started() else { return };
    g.begin();
    assert_eq!(lines(&mut g), ("Choosing a game".into(), "".into(), None));
    let Some(mut g) = alone(Edition::Syndicate) else {
        return;
    };
    let menu = ("Syndicate".into(), "At the main menu".into(), None);
    assert_eq!(lines(&mut g), menu);
    // The time is the mission's from its beginning on.
    g.doing.since = 5;
    assert_eq!(g.doing().since, 5);
    (g.menu.game.mission, g.loading) = (1, true);
    until(&mut [&mut g], "the mission", |g| g[0].in_mission());
    let on = ("Syndicate: Western Europe".into(), "On a mission".into());
    assert_eq!(lines(&mut g), (on.0, on.1, None));
    assert!(g.doing().since > 5);
    if let Some(mut g) = alone(Edition::Revolt) {
        assert_eq!(lines(&mut g).0, "American Revolt");
    }
}

/// How many there are, and neither who nor where.
#[test]
fn with_others_it_says_how_many() {
    let Some(mut c) = seeking("Cid") else { return };
    assert_eq!(lines(&mut c).2, None);
    let Some((mut a, mut b)) = two() else { return };
    for g in [&mut a, &mut b] {
        assert_eq!(people(g), 2);
        let lobby = ("Syndicate, versus".into(), "In the lobby".into());
        assert_eq!(lines(g), (lobby.0, lobby.1, Some((2, 8))));
    }
    b.act(Act::Team);
    until(&mut [&mut a, &mut b], "the team", |g| {
        g[1].menu.screen() == Screen::Team && g[1].menu.listens()
    });
    assert_eq!(lines(&mut b).1, "Equipping the team");
    b.open_lobby(false);
    begin(&mut a, &mut b);
    let on = ("Syndicate".into(), "Versus match".into());
    assert_eq!(lines(&mut b), (on.0, on.1, Some((2, 8))));
    let told = format!("{:?}{:?}", a.doing(), b.doing());
    assert!(!told.contains("Ann") && !told.contains("Bob") && !told.contains("127."));
}
