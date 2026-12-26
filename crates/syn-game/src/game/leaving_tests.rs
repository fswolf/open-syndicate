//! Escape in a mission played alone. (With others: `network_tests`, `together_tests`.) Skip
//! without game data.

use super::super::tests::Run;
use super::*;

const WIN: (usize, usize) = (960, 600);

fn in_mission() -> Option<Run> {
    let mut run = Run::new()?;
    run.turns(400);
    run.key(0x39);
    run.until_mission();
    run.turns(20);
    Some(run)
}

fn tick(run: &Run) -> u64 {
    run.game.mission.as_ref().unwrap().world.tick
}

fn tap(run: &mut Run, key: u8) {
    run.game.key(key, true);
    run.game.key(key, false);
}

#[test]
fn the_mission_stands_still_and_goes_on_where_it_was() {
    let Some(mut run) = in_mission() else { return };
    let before = run.game.mission.as_ref().unwrap().world.digest();
    let at = tick(&run);
    // What was held is let go, and nothing goes down under the question.
    run.game.button(Button::Right, true, (300, 200));
    tap(&mut run, ESCAPE);
    assert!(run.game.asking().is_some());
    run.game.button(Button::Left, true, (300, 200));
    run.game.key(0x20, true);
    run.turns(200);
    assert!(run.game.down.is_empty() && run.game.held == (false, false));
    let w = &run.game.mission.as_ref().unwrap().world;
    assert_eq!((w.tick, w.digest()), (at, before));
    // Escape again is a no, by which nothing is left.
    run.game.ask_key(Key::Back);
    run.turns(20);
    assert!(run.game.asking().is_none());
    assert!(tick(&run) > at + 10 && tick(&run) <= at + 21);
    // And so is a click on the one button; beside them it is no answer.
    tap(&mut run, ESCAPE);
    run.game.ask_press((10.0, 10.0), WIN);
    assert!(run.game.asking().is_some());
    run.game.ask_press((600.0, 340.0), WIN);
    run.turns(20);
    assert!(run.game.asking().is_none() && run.game.in_mission());
    // The other leaves it.
    tap(&mut run, ESCAPE);
    run.game.ask_press((450.0, 340.0), WIN);
    run.turns(4);
    assert!(!run.game.in_mission());
    assert_eq!(run.game.menu.game.outcome, bit::LEFT);
}

#[test]
fn what_is_decided_or_paused_is_not_asked_about() {
    let Some(mut run) = in_mission() else { return };
    // Paused, Escape does nothing, as ever.
    tap(&mut run, 0x19);
    run.turns(4);
    assert!(run.game.mission.as_ref().unwrap().paused());
    tap(&mut run, ESCAPE);
    run.turns(4);
    assert!(run.game.asking().is_none() && run.game.in_mission());
    tap(&mut run, 0x19);
    run.turns(20);
    let mission = run.game.mission.as_mut().unwrap();
    assert!(!mission.paused());
    // Won: on to the debriefing.
    mission.world.ending.flags |= bit::DONE;
    run.turns(2);
    tap(&mut run, ESCAPE);
    assert!(run.game.asking().is_none());
    run.turns(6);
    assert!(!run.game.in_mission());
}

/// Escape held from the screens into a mission does not end it.
#[test]
fn a_key_held_from_before_leaves_nothing() {
    let Some(mut run) = Run::new() else { return };
    run.turns(400);
    run.key(0x39);
    for byte in [0x3C, 0x1C, 0x1C] {
        run.key(byte);
    }
    run.game.key(0x1C, true);
    run.turns(1);
    run.game.key(0x1C, false);
    let mut held = false;
    for _ in 0..300 {
        if run.game.menu.playing() && !held {
            run.game.key(ESCAPE, true);
            held = true;
        }
        run.turns(1);
        if run.game.in_mission() {
            break;
        }
    }
    assert!(held && run.game.in_mission());
    run.turns(20);
    assert!(run.game.in_mission());
}
