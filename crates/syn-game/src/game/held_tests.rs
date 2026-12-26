//! A key tapped just before the machine stands still for longer than a pass is not lost. Skip
//! without game data.

use super::super::tests::Run;
use super::*;
use syn_engine::ending::bit;

const SPACE: u8 = 0x39;
const F1: u8 = 0x3B;
const F2: u8 = 0x3C;
const P: u8 = 0x19;
const ENTER: u8 = 0x1C;

/// Tapped in a pass's wait, a count of the timer later the wait goes on, and then nothing
/// for a hundred counts.
fn tap_and_stall(run: &mut Run, key: u8) {
    run.turns(1);
    let on = |run: &mut Run, counts: u32| {
        run.now.ticks += counts;
        run.now.hundredths = (run.now.hundredths + counts as u16) % 6000;
        run.game.turn_at(run.now);
    };
    on(run, 1);
    run.game.key(key, true);
    run.game.key(key, false);
    on(run, 1);
    on(run, 100);
    on(run, 1);
}

fn menu() -> Option<Run> {
    let mut run = Run::new()?;
    run.turns(400);
    run.key(SPACE);
    assert_eq!(run.game.menu.screen(), Screen::MainMenu);
    Some(run)
}

fn in_mission() -> Option<Run> {
    let mut run = menu()?;
    run.until_mission();
    run.turns(20);
    Some(run)
}

fn tick(run: &Run) -> u64 {
    run.game.mission.as_ref().unwrap().world.tick
}

#[test]
fn the_screens_see_it() {
    let Some(mut run) = menu() else { return };
    for (key, screen) in [(F2, Screen::Map), (ENTER, Screen::Brief)] {
        tap_and_stall(&mut run, key);
        run.turns(150);
        assert_eq!(run.game.menu.screen(), screen);
        assert!(run.game.down.is_empty());
    }
}

/// F1 acts as it comes up, and the pass waits for that; P is waited for twice.
#[test]
fn what_is_waited_for_comes_up() {
    let Some(mut run) = in_mission() else { return };
    let on = |run: &Run| run.game.mission.as_ref().unwrap().switches().samples;
    let before = on(&run);
    tap_and_stall(&mut run, F1);
    run.turns(10);
    assert_eq!(on(&run), !before);
    let from = tick(&run);
    run.turns(10);
    assert!(tick(&run) >= from + 9);
    for paused in [true, false] {
        tap_and_stall(&mut run, P);
        run.turns(10);
        assert_eq!(run.game.mission.as_ref().unwrap().paused(), paused);
        assert!(run.game.down.is_empty());
        let from = tick(&run);
        run.turns(10);
        assert_eq!(tick(&run) == from, paused);
    }
}

#[test]
fn the_end_of_a_mission_sees_it() {
    let Some(mut run) = in_mission() else { return };
    let mission = run.game.mission.as_mut().unwrap();
    mission.world.ending.flags |= bit::DONE;
    run.turns(5);
    assert!(run.game.in_mission());
    tap_and_stall(&mut run, SPACE);
    run.turns(5);
    assert!(!run.game.in_mission());
}

/// Held, it stays down for as long as it is held, whatever has been looked at.
#[test]
fn a_key_held_stays_down() {
    let Some(mut run) = in_mission() else { return };
    run.game.key(0x20, true);
    run.turns(30);
    assert_eq!(run.game.down.len(), 1);
    run.game.key(0x20, false);
    assert!(run.game.down.is_empty());
}
