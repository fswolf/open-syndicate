use super::super::tests::Run;
use super::*;
use syn_engine::command::Mode;
use syn_engine::pick::What;

#[test]
fn the_next_place_is_the_nearest_that_way() {
    // Two columns of buttons, and a wide one under them.
    let spots = [
        [10, 10, 100, 30],
        [10, 40, 100, 60],
        [200, 10, 300, 30],
        [200, 45, 300, 65],
        [10, 200, 300, 220],
    ];
    let middle = |n: usize| {
        let [x0, y0, x1, y1]: [u16; 4] = spots[n];
        ((x0 + x1) / 2, (y0 + y1) / 2)
    };
    let go = |from, way| next(from, &spots, way);
    assert_eq!(go(middle(0), Way::Down), Some(middle(1)));
    assert_eq!(go(middle(0), Way::Right), Some(middle(2)));
    assert_eq!(go(middle(1), Way::Right), Some(middle(3)));
    assert_eq!(go(middle(3), Way::Down), Some(middle(4)));
    assert_eq!(go(middle(4), Way::Up), Some(middle(3)));
    assert_eq!(go(middle(0), Way::Up), None);
    assert_eq!(go(middle(0), Way::Left), None);
    // From beside them all, and with none at all.
    assert_eq!(go((150, 20), Way::Left), Some(middle(0)));
    assert_eq!(go((150, 20), Way::Right), Some(middle(2)));
    assert_eq!(next((5, 5), &[], Way::Right), None);
}

/// Every place of every screen on the way can be come to by going from one to the next, and none
/// leads to itself: by the pointer, which has half as many places as the original reckons with.
#[test]
fn every_button_can_be_gone_to() {
    let Some(mut run) = Run::new() else { return };
    run.turns(400);
    run.key(0x39);
    for byte in [0x3B, 0x01, 0x3C, 0x1C, 0x1C, 0x1C] {
        run.turns(100);
        let screen = run.game.menu.screen();
        let spots = run.game.menu.spots();
        assert!(spots.len() > 2);
        let middle = |r: &[u16; 4]| ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
        let mut seen = vec![middle(&spots[0])];
        let mut at = 0;
        while at < seen.len() {
            run.game.moved((seen[at].0 / 2, seen[at].1 / 2));
            for way in [Way::Up, Way::Down, Way::Left, Way::Right] {
                let to = run.game.next_spot(way);
                assert_ne!(to, Some(seen[at]), "{screen:?} {way:?}");
                seen.extend(to.filter(|to| !seen.contains(to)));
            }
            at += 1;
        }
        let lost = spots.iter().filter(|r| !seen.contains(&middle(r)));
        let lost: Vec<_> = lost.collect();
        assert!(lost.is_empty(), "{screen:?}: {lost:?}");
        run.key(byte);
    }
    assert!(run.game.in_mission());
}

/// The first mission, the first agent with three weapons, the second of them spent.
fn armed() -> Option<Run> {
    let mut run = Run::new()?;
    run.turns(400);
    run.key(0x39);
    let agent = &mut run.game.menu.game.rosters[0][0];
    (agent.weapons[1], agent.weapons[2]) = ((3, 0), (5, 20));
    run.until_mission();
    run.turns(30);
    let m = run.game.mission.as_mut()?;
    let arms = m.world.arms_of_selected();
    assert_eq!(arms.len(), 3, "{arms:?}");
    Some(run)
}

fn in_hand(run: &Run) -> Option<usize> {
    let w = &run.game.mission.as_ref().unwrap().world;
    w.arms_of_selected().iter().position(|a| a.in_hand)
}

#[test]
fn the_weapons_are_gone_through_and_put_away() {
    let Some(mut run) = armed() else { return };
    assert_eq!(in_hand(&run), None);
    let mut then = |what: fn(&mut Game), want: Option<usize>| {
        what(&mut run.game);
        run.turns(40);
        assert_eq!(in_hand(&run), want);
    };
    then(|g| g.wish(Wish::Arm(1)), Some(0));
    then(|g| g.wish(Wish::Arm(1)), Some(1));
    then(|g| g.wish(Wish::Arm(1)), Some(2));
    then(|g| g.wish(Wish::Arm(1)), Some(0));
    then(|g| g.wish(Wish::Arm(-1)), Some(2));
    // Pressed twice before anything has come of it, it is two on.
    let twice = |g: &mut Game| {
        g.wish(Wish::Arm(1));
        g.wish(Wish::Arm(1));
    };
    then(twice, Some(1));
    then(|g| g.wish(Wish::Holster), None);
    then(|g| g.wish(Wish::Holster), Some(1));
    then(|g| g.wish(Wish::Holster), None);
    then(|g| g.wish(Wish::Arm(-1)), Some(2));
    // With another agent, whose box was never clicked, it is put away as well.
    run.game.key(0x03, true);
    run.game.key(0x03, false);
    run.turns(20);
    run.game.wish(Wish::Arm(1));
    run.turns(40);
    assert_eq!(in_hand(&run), Some(0));
    run.game.key(0x02, true);
    run.game.key(0x02, false);
    run.turns(20);
    assert_eq!(in_hand(&run), Some(2));
    run.game.wish(Wish::Holster);
    run.turns(40);
    assert_eq!(in_hand(&run), None);
}

#[test]
fn all_are_ordered_and_the_agent_is_looked_at() {
    let Some(mut run) = armed() else { return };
    let m = |run: &Run| {
        let m = run.game.mission.as_ref().unwrap();
        (m.ui.mode, m.world.view)
    };
    let (mode, view) = m(&run);
    assert_eq!(mode, Mode::One);
    run.game.wish(Wish::Group);
    run.turns(20);
    assert_eq!(m(&run).0, Mode::Group);
    run.game.wish(Wish::Group);
    run.turns(20);
    assert_eq!(m(&run).0, Mode::One);
    // The view moved off with the arrow keys, and brought back.
    run.game.key(0x4D, true);
    run.turns(60);
    run.game.key(0x4D, false);
    run.turns(20);
    assert!(m(&run).1 != view);
    run.game.wish(Wish::Look);
    run.turns(20);
    assert_eq!(m(&run).1, view);
}

/// Somebody who walks and is not of the team, brought into view.
fn walker(run: &mut Run) -> Option<Target> {
    let places = |run: &Run| {
        let w = &run.game.mission.as_ref().unwrap().world;
        let team: Vec<usize> = w.team().collect();
        let people = w.things.iter().enumerate();
        let people = people.filter(|(i, t)| t.ped().is_some() && !team.contains(i));
        let place = |(_, t): (usize, &syn_engine::thing::Thing)| (t.ptr, (t.x, t.y, t.z));
        people.map(place).collect::<Vec<_>>()
    };
    // (At the picture's edge the mouse would move the view.)
    run.game.moved((300, 200));
    let before = places(run);
    run.turns(20);
    for (was, (ptr, at)) in before.into_iter().zip(places(run)) {
        if was == (ptr, at) {
            continue;
        }
        let w = &mut run.game.mission.as_mut().unwrap().world;
        w.view = w.view_of((at.0 as i32, at.1 as i32, at.2 as i32));
        run.turns(10);
        let there = run.game.others_there();
        let inside = |t: &&Target| {
            let (x, y) = (t.from.0 + 6, t.from.1 + 6);
            t.ptr == ptr && (220..540).contains(&x) && (80..320).contains(&y)
        };
        let found = there.iter().find(inside).copied();
        if found.is_some_and(|t| t.what == What::Person) {
            return found;
        }
    }
    None
}

#[test]
fn the_pointer_is_slower_on_people_and_goes_with_them() {
    let Some(mut run) = armed() else { return };
    // (In the first mission nobody walks.)
    run.game.menu.game.mission = 3;
    run.game.go(run.now);
    run.turns(30);
    let t = walker(&mut run).expect("somebody walks");
    let at = (t.from.0 as u16 + 6, t.from.1 as u16 + 6);
    run.game.moved(at);
    assert_eq!(run.game.eased(), NEAR);
    run.game.settings.pad_help = false;
    assert_eq!(run.game.eased(), 1.0);
    assert_eq!(run.game.goes_after(true, 0.02), (0.0, 0.0));
    run.game.settings.pad_help = true;
    // The stick let go on somebody: on whom, the test asks where they go.
    run.game.goes_after(true, 0.02);
    let (ptr, from) = run.game.helped.on.expect("on somebody");
    let mut gone = (0.0, 0.0);
    let mut to = from;
    for _ in 0..40 {
        run.turns(1);
        let there = run.game.others_there();
        if let Some(t) = there.iter().find(|t| t.ptr == ptr) {
            to = t.at;
        }
        let go = run.game.goes_after(false, 0.1);
        gone = (gone.0 + go.0, gone.1 + go.1);
    }
    let walked = ((to.0 - from.0) as f32, (to.1 - from.1) as f32);
    assert!(run.game.helped.on.is_some());
    assert!(walked != (0.0, 0.0));
    assert!((gone.0 - walked.0).abs() < 0.01 && (gone.1 - walked.1).abs() < 0.01);
    // One's own agents are no reason to stop, and are not gone after.
    let m = run.game.mission.as_ref().unwrap();
    let own: Vec<u16> = m.world.team().map(|i| m.world.things[i].ptr).collect();
    let mine = m.targets().into_iter().find(|t| own.contains(&t.ptr));
    if let Some(t) = mine {
        run.game.moved((t.from.0 as u16 + 6, t.from.1 as u16 + 6));
        run.game.goes_after(true, 0.02);
        let on = run.game.helped.on;
        assert!(on.is_none_or(|on| !own.contains(&on.0)));
    }
}

#[test]
fn what_is_on_says_what_the_buttons_are() {
    let Some(mut run) = Run::new() else { return };
    run.turns(400);
    run.key(0x39);
    assert_eq!(run.game.place(), Place::Screens);
    run.until_mission();
    run.turns(20);
    assert_eq!(run.game.place(), Place::Mission);
    run.game.key(ESCAPE, true);
    assert_eq!(run.game.place(), Place::Over);
    run.game.key(ESCAPE, false);
    run.game.ask_key(syn_shell::options::Key::Back);
    run.turns(2);
    assert_eq!(run.game.place(), Place::Mission);
    run.game.mission.as_mut().unwrap().world.ending.flags |= bit::DONE;
    assert_eq!(run.game.place(), Place::Decided);
}
