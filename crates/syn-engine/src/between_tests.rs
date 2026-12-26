//! Unit tests of what is between two passes; the drawing is tested on the game's own files
//! (`syn-mission`).

use crate::{
    between::{part_way, pixel_of, view_at, WHOLE},
    orders_tests::man,
    testing::flat,
    World,
};

fn at(w: &World, i: usize) -> (i16, i16, i16) {
    let t = &w.things[i];
    (t.x, t.y, t.z)
}

#[test]
fn a_part_of_the_way() {
    for (from, to) in [(0, 100), (100, 0), (-300, 7), (5, 5)] {
        assert_eq!(part_way(from, to, 0), from);
        assert_eq!(part_way(from, to, WHOLE), to);
        // Never back, never past it.
        let all: Vec<_> = (0..=WHOLE).map(|p| part_way(from, to, p)).collect();
        let on = |w: &[i32]| (w[1] - w[0]) * (to - from).signum() >= 0;
        assert!(all.windows(2).all(on));
    }
    assert_eq!(part_way(0, 100, WHOLE / 2), 50);
}

#[test]
fn a_view_and_its_pixel() {
    // Of the view (150, 76): 74 x 16 across and 226 x 8 down.
    assert_eq!(pixel_of((150, 76)), (1184, 1808));
    for x in 60..70 {
        for y in (x % 2..20).step_by(2) {
            assert_eq!(view_at(pixel_of((x, y))), ((x, y), (0, 0)));
        }
    }
    // Into the block: 31 across and 15 down is still the same one; one more is the next,
    // a step to the right (one each way) or down (one of each).
    assert_eq!(view_at((1184 + 31, 1808 + 15)), ((150, 76), (31, 15)));
    assert_eq!(view_at((1184 + 32, 1808)), ((151, 75), (0, 0)));
    assert_eq!(view_at((1184, 1808 + 16)), ((151, 77), (0, 0)));
    assert_eq!(view_at((1184 - 1, 1808)), ((149, 77), (31, 0)));
}

#[test]
fn who_went_there_is_on_the_way_and_who_did_not_is_there() {
    let mut w = flat((0..4).map(|n| man(n, 2)).collect());
    let before = w.places(w.view);
    let home: Vec<_> = (0..4).map(|i| at(&w, i)).collect();
    // One walks; one is put four tiles and a bit away; one has gone and another come in its
    // record; one stays.
    (w.things[0].x, w.things[0].y) = (home[0].0 + 20, home[0].1 - 40);
    w.things[1].x = home[1].0 + 0x401;
    (w.things[2].x, w.things[2].made) = (home[2].0 + 20, 1);
    let half = w.part_way(&before, WHOLE / 2);
    let of = |i: usize| (half.things[i].x, half.things[i].y, half.things[i].z);
    assert_eq!(of(0), (home[0].0 + 10, home[0].1 - 20, home[0].2));
    assert_eq!((of(1), of(2), of(3)), (at(&w, 1), at(&w, 2), home[3]));
    let end = w.part_way(&before, WHOLE);
    assert!((0..4).all(|i| (end.things[i].x, end.things[i].y) == (w.things[i].x, w.things[i].y)));
    // Exactly four tiles is a way that can be gone.
    w.things[1].x = home[1].0 + 0x400;
    assert_eq!(w.part_way(&before, 0).things[1].x, home[1].0);
}

/// A record taken again is another thing, however near.
#[test]
fn a_new_effect_does_not_come_from_the_last_ones_place() {
    let mut w = flat(vec![man(0, 2)]);
    let e = w.make_effect((0x1000, 0x1000, 128)).unwrap();
    let before = w.places(w.view);
    w.free(e);
    assert_eq!(w.make_effect((0x1010, 0x1000, 128)), Some(e));
    assert_eq!(w.part_way(&before, 0).things[e].x, 0x1010);
    // The one that is still there goes on.
    let before = w.places(w.view);
    w.things[e].x = 0x1020;
    assert_eq!(w.part_way(&before, 0).things[e].x, 0x1010);
}
