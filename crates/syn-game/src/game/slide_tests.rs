//! Smooth movement in the game's own turns. Skip without game data.

use super::super::tests::Run;
use super::*;

/// In the first mission, the view on its way left and the clock at a pass.
fn scrolling(smooth: bool) -> Option<Run> {
    let mut run = Run::new()?;
    run.game.settings.smooth = smooth;
    run.turns(400);
    run.key(0x39);
    run.until_mission();
    run.turns(20);
    run.game.key(0x4B, true);
    run.turns(2);
    Some(run)
}

/// Turns in which no pass is due, a count of the timer each: whether each has a new picture.
fn between(run: &mut Run, n: u32) -> Vec<bool> {
    (0..n)
        .map(|_| {
            run.now.ticks += 1;
            run.game.turn_at(run.now)
        })
        .collect()
}

fn tick(run: &Run) -> u64 {
    run.game.mission.as_ref().unwrap().world.tick
}

#[test]
fn the_view_slides_between_two_passes() {
    let Some(mut run) = scrolling(true) else {
        return;
    };
    // A turn of seven counts is a pass: what is seen then is where it was before it.
    let drawn = |run: &Run| run.game.mission.as_ref().unwrap().picture();
    let was = drawn(&run);
    run.turns(1);
    let now = drawn(&run);
    assert!(was.pixels != now.pixels);
    let lut = run.game.colours.0.map(Game::colour);
    let seen = |p: &Indexed, i: usize| lut[p.pixels[i] as usize];
    let map = |i: &usize| i % 640 > 0x80;
    let all = || (0..640 * 400).filter(map);
    assert!(all().all(|i| run.game.picture[i] == seen(&was, i)));
    // Six turns before the next, each a step on. (That one is reckoned already, not drawn.)
    assert_eq!(between(&mut run, 6), [true; 6]);
    assert!(drawn(&run).pixels == now.pixels);
    // The last of them is six sevenths of the way: a row of the map is the pass's own, as many
    // pixels aside as are left of the 64.
    let row = 390 * 640;
    let by = 64 * (256 - 6 * 256 / 7) / 256;
    let ours = &run.game.picture[row + 200..row + 600];
    assert!((200..600).all(|x| ours[x - 200] == seen(&now, row + x + by)));
}

#[test]
fn turned_off_there_is_a_picture_a_pass() {
    let Some(mut run) = scrolling(false) else {
        return;
    };
    run.turns(1);
    assert_eq!(between(&mut run, 6), [false; 6]);
    let lut = run.game.colours.0.map(Game::colour);
    let p = run.game.mission.as_ref().unwrap().picture();
    let whole = p.pixels.iter().map(|&c| lut[c as usize]);
    assert!(whole.eq(run.game.picture.iter().copied()));
}

#[test]
fn nothing_that_stands_still_is_drawn_again() {
    let Some(mut run) = scrolling(true) else {
        return;
    };
    run.game.key(0x4B, false);
    run.turns(20);
    // Nobody walks in sight here.
    run.turns(1);
    assert_eq!(between(&mut run, 6), [false; 6]);
    // Paused it comes to rest where the last pass has it.
    run.game.key(0x4B, true);
    run.turns(2);
    run.game.key(0x19, true);
    run.turns(1);
    run.game.key(0x19, false);
    run.turns(10);
    let still = tick(&run);
    assert!(run.game.mission.as_ref().unwrap().paused());
    let lut = run.game.colours.0.map(Game::colour);
    let p = run.game.mission.as_ref().unwrap().picture();
    let whole = p.pixels.iter().map(|&c| lut[c as usize]);
    assert!(whole.eq(run.game.picture.iter().copied()));
    assert_eq!(between(&mut run, 10), [false; 10]);
    assert_eq!(tick(&run), still);
}
