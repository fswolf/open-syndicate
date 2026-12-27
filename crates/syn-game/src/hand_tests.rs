use super::*;

const REST: (Stick, Stick) = ((0.0, 0.0), (0.0, 0.0));

fn press(hand: &mut Hand, button: Button, down: bool, place: Place) -> Vec<Do> {
    hand.hear(Heard { button, down }, place)
}

fn again(code: KeyCode) -> Do {
    Do::Key {
        code,
        down: true,
        again: true,
    }
}

#[test]
fn both_triggers_are_both_buttons_and_the_left_alone_is_none() {
    let mut h = Hand::default();
    let (left, right) = (
        |d| Do::Mouse(Mouse::Left, d),
        |d| Do::Mouse(Mouse::Right, d),
    );
    let m = Place::Mission;
    assert_eq!(press(&mut h, Button::LeftTrigger, true, m), []);
    let both = press(&mut h, Button::RightTrigger, true, m);
    assert_eq!(both, [right(true), left(true)]);
    assert_eq!(press(&mut h, Button::LeftTrigger, false, m), [left(false)]);
    assert_eq!(press(&mut h, Button::LeftTrigger, true, m), [left(true)]);
    // With A down as well the left one is down as long as either has it so.
    assert_eq!(press(&mut h, Button::A, true, m), []);
    let up = press(&mut h, Button::RightTrigger, false, m);
    assert_eq!(up, [right(false)]);
    assert_eq!(press(&mut h, Button::A, false, m), [left(false)]);
    assert_eq!(press(&mut h, Button::LeftTrigger, false, m), []);
}

#[test]
fn a_button_comes_up_as_what_it_went_down_as() {
    let mut h = Hand::default();
    let left = |d| Do::Mouse(Mouse::Left, d);
    // Clicked on the screens, and up when the lobby has come.
    assert_eq!(press(&mut h, Button::A, true, Place::Screens), [left(true)]);
    assert_eq!(press(&mut h, Button::A, false, Place::Over), [left(false)]);
    // Escape in a mission, and up over the question.
    let escape = |d| [key(KeyCode::Escape, d)];
    assert_eq!(
        press(&mut h, Button::Back, true, Place::Mission),
        escape(true)
    );
    assert_eq!(
        press(&mut h, Button::Back, false, Place::Over),
        escape(false)
    );
    // One never seen to go down is nothing.
    assert_eq!(press(&mut h, Button::B, false, Place::Mission), []);
}

#[test]
fn the_cross_is_the_agents_the_buttons_or_the_arrow_keys() {
    let mut h = Hand::default();
    for (b, code) in [
        (Button::Up, KeyCode::Digit1),
        (Button::Right, KeyCode::Digit2),
        (Button::Down, KeyCode::Digit3),
        (Button::Left, KeyCode::Digit4),
    ] {
        assert_eq!(press(&mut h, b, true, Place::Mission), [key(code, true)]);
        assert_eq!(h.turn(REST, Place::Mission, 0.1), []);
        assert_eq!(press(&mut h, b, false, Place::Mission), [key(code, false)]);
    }
    // On the screens once at once, again after a while, and then often.
    press(&mut h, Button::Down, true, Place::Screens);
    let went: Vec<bool> = (0..8)
        .map(|_| h.turn(REST, Place::Screens, 0.125) == [Do::Next(Way::Down)])
        .collect();
    assert_eq!(went, [true, false, false, false, true, true, true, true]);
    // Over the game it is a key held down.
    press(&mut h, Button::Down, false, Place::Screens);
    h.turn(REST, Place::Screens, 0.1);
    press(&mut h, Button::Left, true, Place::Over);
    let left = KeyCode::ArrowLeft;
    assert_eq!(h.turn(REST, Place::Over, 0.1), [key(left, true)]);
    assert_eq!(h.turn(REST, Place::Over, 0.3), []);
    assert_eq!(h.turn(REST, Place::Over, 0.2), [again(left)]);
    press(&mut h, Button::Left, false, Place::Over);
    assert_eq!(h.turn(REST, Place::Over, 0.1), [key(left, false)]);
}

#[test]
fn a_tap_quicker_than_a_turn_is_not_lost() {
    let mut h = Hand::default();
    for (place, went) in [
        (Place::Screens, vec![Do::Next(Way::Up)]),
        (Place::Over, vec![key(KeyCode::ArrowUp, true)]),
    ] {
        press(&mut h, Button::Up, true, place);
        press(&mut h, Button::Up, false, place);
        assert_eq!(h.turn(REST, place, 0.01), went);
        let up = h.turn(REST, place, 0.01);
        assert!(!up.contains(&Do::Next(Way::Up)) && up.len() < 2);
        assert_eq!(h.turn(REST, place, 1.0), []);
    }
}

#[test]
fn the_right_stick_moves_the_view_eight_ways() {
    let mut h = Hand::default();
    let at = |x, y| ((0.0, 0.0), (x, y));
    let (up, right) = (KeyCode::ArrowUp, KeyCode::ArrowRight);
    let m = Place::Mission;
    assert_eq!(h.turn(at(0.0, -0.4), m, 0.1), []);
    assert_eq!(h.turn(at(0.1, -0.9), m, 0.1), [key(up, true)]);
    assert_eq!(h.turn(at(0.6, -0.6), m, 0.1), [key(right, true)]);
    // It is let go a little nearer the middle than it was taken up.
    assert_eq!(h.turn(at(0.4, 0.0), m, 0.1), [key(up, false)]);
    // The options come up over it: nothing is held under them.
    assert_eq!(h.turn(at(0.9, 0.0), Place::Over, 0.1), [key(right, false)]);
}

#[test]
fn the_left_stick_is_the_arrow_keys_only_over_the_game() {
    let mut h = Hand::default();
    let at = |x, y| ((x, y), (0.0, 0.0));
    assert_eq!(h.turn(at(0.9, 0.0), Place::Mission, 0.1), []);
    assert_eq!(h.turn(at(0.9, 0.0), Place::Screens, 0.1), []);
    let (down, right) = (KeyCode::ArrowDown, KeyCode::ArrowRight);
    // Pushed for the pointer as something came up, it is let go first.
    assert_eq!(h.turn(at(0.9, 0.0), Place::Over, 0.1), []);
    assert_eq!(h.turn(at(0.4, 0.0), Place::Over, 1.0), []);
    assert_eq!(h.turn(at(0.2, 0.0), Place::Over, 0.1), []);
    let went = h.turn(at(0.9, 0.2), Place::Over, 0.1);
    assert_eq!(went, [key(right, true)]);
    let went = h.turn(at(0.2, 0.9), Place::Over, 0.1);
    assert_eq!(went, [key(right, false), key(down, true)]);
    assert_eq!(h.turn(at(0.1, 0.1), Place::Over, 0.1), [key(down, false)]);
}

#[test]
fn back_from_the_first_screen_is_not_the_button_that_is_back_elsewhere() {
    let mut h = Hand::default();
    assert_eq!(press(&mut h, Button::B, true, Place::Front), []);
    assert_eq!(press(&mut h, Button::B, false, Place::Front), []);
    let out = press(&mut h, Button::Back, true, Place::Front);
    assert_eq!(out, [key(KeyCode::Escape, true)]);
    let play = press(&mut h, Button::A, true, Place::Front);
    assert_eq!(play, [key(KeyCode::Enter, true)]);
}

#[test]
fn all_is_let_go_when_the_window_is_anothers() {
    let mut h = Hand::default();
    let m = Place::Mission;
    press(&mut h, Button::A, true, m);
    press(&mut h, Button::Up, true, m);
    h.turn(((0.0, 0.0), (1.0, 0.0)), m, 0.1);
    let mut all = h.let_go();
    all.sort_by_key(|d| format!("{d:?}"));
    let mut want = vec![
        key(KeyCode::Digit1, false),
        key(KeyCode::ArrowRight, false),
        Do::Mouse(Mouse::Left, false),
    ];
    want.sort_by_key(|d| format!("{d:?}"));
    assert_eq!(all, want);
    assert_eq!(press(&mut h, Button::A, false, m), []);
}

#[test]
fn a_little_push_is_slow_and_a_full_one_crosses_the_screen_in_a_second() {
    let (x, y) = pointed((1.0, 0.0), 50, 1.0);
    assert_eq!((x, y), (610.0, 0.0));
    let (x, _) = pointed((-0.25, 0.0), 50, 1.0);
    assert!((-40.0..-35.0).contains(&x));
    assert!(pointed((1.0, 0.0), 100, 1.0).0 > 1000.0);
    assert!(pointed((1.0, 0.0), 0, 1.0).0 > 100.0);
}
