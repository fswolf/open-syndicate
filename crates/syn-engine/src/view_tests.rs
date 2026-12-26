//! Unit tests of the view; expectations from 0x1E300, 0x1E400 and 0x1E4E0
//! (and the three places 0x1E300 is called from), worked by hand.

use crate::{
    command::Asked,
    testing::flat,
    view::{Arrows, EDGE},
    World,
};

/// A world whose view may be from (78, 42) to (151, 99): the first
/// mission's limits.
fn world() -> World {
    let mut w = flat(Vec::new());
    w.view_limits = [78, 42, 151, 99];
    w
}

const NONE: Arrows = Arrows {
    up: false,
    left: false,
    down: false,
    right: false,
};

#[test]
fn the_view_set() {
    let w = world();
    // Inside the limits: made even.
    assert_eq!(w.view_set((101, 77)), (100, 76));
    assert_eq!(w.view_set((100, 76)), (100, 76));
    // Past the greatest: the greatest, made even after (151 -> 150, 99 -> 98).
    assert_eq!(w.view_set((200, 300)), (150, 98));
    // Under the least.
    assert_eq!(w.view_set((-5, 3)), (78, 42));
    // An odd least is made even too, and so falls under itself.
    let mut odd = world();
    odd.view_limits = [79, 43, 151, 99];
    assert_eq!(odd.view_set((0, 0)), (78, 42));
}

#[test]
fn a_point_brought_into_view() {
    let w = world();
    // The first mission's agents stand about (23476, 10668, 0):
    // (23476 - 2560) >> 7 = 163 -> 151 -> 150; (10668 - 512) >> 7 = 79 -> 78.
    assert_eq!(w.view_of((23476, 10668, 0)), (150, 78));
    // Height comes off both: (16000 - 2560 - 256) >> 7 = 103 -> 102;
    // (9000 - 512 - 256) >> 7 = 64.
    assert_eq!(w.view_of((16000, 9000, 256)), (102, 64));
    // A shift, not a division: (12000 - 2560) >> 7 = 73.75 -> 73, under 78.
    assert_eq!(w.view_of((12000, 9000, 0)), (78, 66));
}

#[test]
fn an_agents_place_is_signed_and_the_scanners_is_not() {
    let w = world();
    // x = -300: signed, (-300 - 2560) >> 7 = -23 -> the least. Unsigned it
    // is 65236: (65236 - 2560) >> 7 = 489 -> the greatest, 150.
    let mut asked = Asked {
        look_at: Some((-300, 9000, 0)),
        unsigned: false,
    };
    assert_eq!(asked.view(&w), Some((78, 66)));
    asked.unsigned = true;
    assert_eq!(asked.view(&w), Some((150, 66)));
    assert_eq!(Asked::default().view(&w), None);
}

#[test]
fn the_mouse_at_the_edges() {
    let w = world();
    let v = (100, 70);
    let go = |m| w.scroll(v, m, NONE);
    // Not at an edge: nothing. The edges are column 0, column 0x27E, row 0
    // and row 0x18E, exactly.
    assert_eq!(go((300, 200)), v);
    assert_eq!(go((1, 1)), v);
    assert_eq!(go((EDGE.0 - 1, EDGE.1 - 1)), v);
    // Left, right, up, down.
    assert_eq!(go((0, 200)), (99, 71));
    assert_eq!(go((EDGE.0, 200)), (101, 69));
    assert_eq!(go((300, 0)), (99, 69));
    assert_eq!(go((300, EDGE.1)), (101, 71));
    // The corners: two of one word.
    assert_eq!(go((0, 0)), (98, 70));
    assert_eq!(go((EDGE.0, 0)), (100, 68));
    assert_eq!(go((0, EDGE.1)), (100, 72));
    assert_eq!(go((EDGE.0, EDGE.1)), (102, 70));
}

#[test]
fn the_arrow_keys_move_the_mouse_to_an_edge() {
    let w = world();
    let v = (100, 70);
    let key = |up, left, down, right| Arrows {
        up,
        left,
        down,
        right,
    };
    let mid = (300, 200);
    assert_eq!(w.scroll(v, mid, key(true, false, false, false)), (99, 69));
    assert_eq!(w.scroll(v, mid, key(false, true, false, false)), (99, 71));
    assert_eq!(w.scroll(v, mid, key(false, false, true, false)), (101, 71));
    assert_eq!(w.scroll(v, mid, key(false, false, false, true)), (101, 69));
    // Two keys: a corner.
    assert_eq!(w.scroll(v, mid, key(true, true, false, false)), (98, 70));
    // Opposite keys: down is looked at after up, right after left.
    assert_eq!(w.scroll(v, mid, key(true, false, true, false)), (101, 71));
    assert_eq!(w.scroll(v, mid, key(false, true, false, true)), (101, 69));
    // A key over the mouse: the mouse in the left column, the right key.
    assert_eq!(
        w.scroll(v, (0, 200), key(false, false, false, true)),
        (101, 69)
    );
    // A key with the mouse at another edge: the corner between them.
    assert_eq!(
        w.scroll(v, (0, 200), key(true, false, false, false)),
        (98, 70)
    );
}

#[test]
fn at_a_limit_a_step_slides_along_it() {
    let w = world();
    let go = |v, m| w.scroll(v, m, NONE);
    let (left, right, up, down) = ((0, 200), (EDGE.0, 200), (300, 0), (300, EDGE.1));
    // Down: x at its greatest -> y alone, by two; else y at its greatest ->
    // x alone.
    assert_eq!(go((151, 70), down), (151, 72));
    assert_eq!(go((100, 99), down), (102, 99));
    assert_eq!(go((151, 99), down), (151, 99));
    // Up: x at its least -> y down by two; y at its least -> x.
    assert_eq!(go((78, 70), up), (78, 68));
    assert_eq!(go((100, 42), up), (98, 42));
    assert_eq!(go((78, 42), up), (78, 42));
    // Right: x at its greatest -> y down by two; y at its least -> x up.
    assert_eq!(go((151, 70), right), (151, 68));
    assert_eq!(go((100, 42), right), (102, 42));
    assert_eq!(go((151, 42), right), (151, 42));
    // Left: x at its least -> y up by two; y at its greatest -> x down.
    assert_eq!(go((78, 70), left), (78, 72));
    assert_eq!(go((100, 99), left), (98, 99));
    assert_eq!(go((78, 99), left), (78, 99));
    // The corners stop at their one limit and look at nothing else.
    assert_eq!(go((78, 70), (0, 0)), (78, 70));
    assert_eq!(go((100, 42), (EDGE.0, 0)), (100, 42));
    assert_eq!(go((100, 99), (0, EDGE.1)), (100, 99));
    assert_eq!(go((151, 70), (EDGE.0, EDGE.1)), (151, 70));
    // One short of a limit a slanting step goes past it: the limits are
    // looked at before the step, and the step is two (150 -> 152 > 151).
    assert_eq!(go((150, 70), (EDGE.0, EDGE.1)), (152, 70));
    assert_eq!(go((100, 98), (0, EDGE.1)), (100, 100));
}
