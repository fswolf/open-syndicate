//! Unit tests of the openings; the drawing is tested on the game's own files
//! (`syn-mission`).

use crate::{
    cutaway::{Cutaway, Opening},
    pick::{up_to, NEAR_COLUMN, NEAR_ROW},
};

#[test]
fn the_lists_without_the_layers_above() {
    for cases in [&NEAR_ROW, &NEAR_COLUMN] {
        assert_eq!(up_to(cases, 11).len(), 36);
        for top in 0..=11 {
            let by_layer: Vec<_> = cases.iter().filter(|c| c.0 <= top).copied().collect();
            assert_eq!(up_to(cases, top), by_layer, "{top}");
        }
    }
}

#[test]
fn an_opening_is_whole_within_and_frays_at_its_rim() {
    let o = Opening::whole((300, 200), 2);
    // 96 across and 56 down: out to 5/8 of the square of that all of it is
    // open, beyond all of it nothing.
    let open = |x0: i32, y: i32| (0..16).filter(|k| o.has((x0 + k % 4, y + k / 4))).count();
    assert_eq!(
        (open(298, 198), open(360, 200), open(300, 236)),
        (16, 16, 16)
    );
    assert!((1..16).contains(&open(384, 200)) && (1..16).contains(&open(300, 248)));
    assert_eq!(
        (open(396, 200), open(300, 256), open(204 - 4, 200)),
        (0, 0, 0)
    );
    // Never over the panel.
    let c = Cutaway::of([Opening::whole((130, 200), 2), o]);
    assert_eq!((c.top((127, 200)), c.top((128, 200))), (None, Some(2)));
    assert_eq!((c.top((300, 200)), c.top((300, 300))), (Some(2), None));
}
