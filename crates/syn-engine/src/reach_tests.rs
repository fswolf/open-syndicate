//! Unit tests of what is shown of a Persuadertron's reach. The numbers are the rule's
//! (`effects`, state 0x32, and `people::persuade`), both seen in the original.

use super::*;
use crate::{
    orders_tests::{gun, gun_at, man, person},
    testing::flat,
};

const GUARD: u16 = 8;
const POLICE: u16 = 4;

/// An agent of the team with a weapon of that type in hand, and somebody of a kind so far off.
fn scene(weapon: u8, mods: u16, kind: u16, (dx, dy): (i16, i16)) -> World {
    let mut me = man(0, kind::AGENT | kind::IN_TEAM);
    let mut other = man(16, kind);
    (other.x, other.y) = (me.x + dx, me.y + dy);
    if let crate::thing::Body::Ped(p) = &mut me.body {
        (p.in_hand, p.weapon, p.mods) = (gun_at(0), gun_at(0), mods);
    }
    flat(vec![me, other, gun(0, weapon, 50)])
}

fn hint(w: &World) -> Hint {
    let other = w.index_of(person(16)).unwrap();
    w.persuasion(&w.holders(), other)
}

#[test]
fn the_reach_is_the_eyes() {
    let of = |mods| scene(PERSUADER, mods, 1, (0, 0)).holders()[0].reach;
    // One box of 256 about the agent, and a person's own 32; then 2, 3 and 4 each way.
    assert_eq!(
        [of(0), of(1 << 11), of(2 << 11), of(3 << 11)],
        [160, 288, 416, 544]
    );
    // (Not the brain's.)
    assert_eq!(of(3 << 9), 160);
    // Of another weapon there is nothing to show, nor of nothing in hand.
    assert!(scene(2, 0, 1, (0, 0)).holders().is_empty());
    let mut w = scene(PERSUADER, 0, 1, (0, 0));
    w.ped_mut(0).in_hand = 0;
    assert!(w.holders().is_empty());
}

#[test]
fn who_would_come_and_who_not_yet() {
    let of = |kind, mods| hint(&scene(PERSUADER, mods, kind, (100, 0)));
    assert_eq!(of(1, 0), Hint::Comes);
    assert_eq!((of(GUARD, 0), of(POLICE, 0)), (Hint::NotYet, Hint::NotYet));
    // One of no kind that can be won.
    assert_eq!(of(0, 0), Hint::None);
    // As far as two tiles outside it, along either axis.
    let far = |at| hint(&scene(PERSUADER, 0, 1, at));
    assert_eq!(far((160 + 512, -160 - 512)), Hint::Comes);
    assert_eq!((far((673, 0)), far((0, -673))), (Hint::None, Hint::None));
    // Won, nothing more is said; nor of the dead.
    let mut w = scene(PERSUADER, 0, 1, (100, 0));
    w.ped_mut(1).leader = person(0);
    assert_eq!(hint(&w), Hint::None);
    let mut w = scene(PERSUADER, 0, 1, (100, 0));
    w.things[1].flags |= flag::DOWN;
    assert_eq!(hint(&w), Hint::None);
}
