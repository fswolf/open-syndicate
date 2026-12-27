use super::*;

/// The picture's own size, at a place in the window.
const AT: Rect = Rect {
    x: 100,
    y: 50,
    w: 960,
    h: 600,
};

fn start() -> (Start, Settings) {
    let mut start = Start::new(None, true);
    while start.turn().0 {}
    assert_eq!(start.light, FULL);
    (start, Settings::default())
}

/// A place in the picture as one in the window.
fn at(x: f32, y: f32) -> (f32, f32) {
    (100.0 + 3.0 * x, 50.0 + 3.0 * y)
}

#[test]
fn left_and_right_choose_the_game_and_enter_plays_it() {
    let (mut start, mut s) = start();
    let mut press = |key, s: &mut Settings| {
        start.key(key, s);
        (s.campaign, start.end)
    };
    assert_eq!(press(Key::Left, &mut s), (Campaign::Syndicate, None));
    assert_eq!(press(Key::Right, &mut s), (Campaign::Revolt, None));
    assert_eq!(press(Key::Right, &mut s), (Campaign::Revolt, None));
    assert_eq!(
        press(Key::Take, &mut s),
        (Campaign::Revolt, Some(End::Play))
    );
    // Going, it hears nothing more.
    assert_eq!(
        press(Key::Left, &mut s),
        (Campaign::Revolt, Some(End::Play))
    );
    assert_eq!(
        press(Key::Back, &mut s),
        (Campaign::Revolt, Some(End::Play))
    );
}

#[test]
fn the_languages_are_a_row_further_down() {
    let (mut start, mut s) = start();
    start.key(Key::Right, &mut s);
    start.key(Key::Down, &mut s);
    start.key(Key::Down, &mut s);
    let names = [(); 5].map(|_| {
        start.key(Key::Right, &mut s);
        s.language.label()
    });
    assert_eq!(
        names,
        ["Français", "Italiano", "Deutsch", "Español", "English"]
    );
    start.key(Key::Left, &mut s);
    assert_eq!(
        (s.language, s.campaign),
        (Language::Spanish, Campaign::Revolt)
    );
    start.key(Key::Up, &mut s);
    start.key(Key::Up, &mut s);
    start.key(Key::Left, &mut s);
    assert_eq!(
        (s.language, s.campaign),
        (Language::Spanish, Campaign::Syndicate)
    );
}

#[test]
fn the_mouse_lights_a_game_and_plays_it() {
    let (mut start, mut s) = start();
    // The window came up under it: that is no choice.
    assert!(!start.moved(at(200.0, 101.0), AT, &mut s));
    assert!(!start.moved(at(200.0, 101.0), AT, &mut s));
    assert_eq!(s.campaign, Campaign::Syndicate);
    assert!(start.moved(at(200.0, 100.0), AT, &mut s));
    assert_eq!(s.campaign, Campaign::Revolt);
    // Beside the boxes it is what it was, and a press there is none.
    assert!(!start.moved(at(155.0, 100.0), AT, &mut s));
    assert!(!start.press(at(155.0, 100.0), AT, &mut s));
    assert_eq!((s.campaign, start.end), (Campaign::Revolt, None));
    // Their first and last dots.
    for (x, y, game) in [
        (85.0, 62.0, Some(Campaign::Syndicate)),
        (151.9, 153.9, Some(Campaign::Syndicate)),
        (152.0, 100.0, None),
        (159.0, 62.0, Some(Campaign::Revolt)),
        (225.9, 153.9, Some(Campaign::Revolt)),
        (226.0, 100.0, None),
        (200.0, 154.0, None),
    ] {
        assert_eq!(start.game_at((x, y)), game, "{x} {y}");
    }
    // A language is taken by a press, not by the way there.
    for (n, &(language, ..)) in Language::ALL.iter().enumerate() {
        let middle = at(SIDE + WIDE * (n as f32 + 0.5), LINE);
        s.language = Language::ALL[(n + 1) % 5].0;
        let was = s.language;
        start.moved(middle, AT, &mut s);
        assert_eq!((s.language, start.over), (was, Some(language)));
        assert!(start.press(middle, AT, &mut s));
        assert_eq!((s.language, start.end), (language, None));
    }
    assert!(start.press(at(100.0, 100.0), AT, &mut s));
    assert_eq!(
        (s.campaign, start.end),
        (Campaign::Syndicate, Some(End::Play))
    );
}

#[test]
fn the_picture_comes_and_goes_in_the_originals_33_steps() {
    let mut start = Start::new(None, true);
    let mut s = Settings::default();
    assert!(start.picture(&s).iter().all(|&c| c == 0));
    let turns = (0..100).take_while(|_| start.turn().0).count();
    assert_eq!(turns, 32);
    start.key(Key::Back, &mut s);
    for n in 1..32 {
        assert_eq!(start.turn(), (true, None), "{n}");
    }
    assert_eq!(start.turn(), (true, Some(End::Quit)));
    assert!(start.picture(&s).iter().all(|&c| c == 0));
}

#[test]
fn the_game_that_is_not_chosen_is_dark() {
    let (start, mut s) = start();
    let sum = |s: &Settings, x: usize| {
        let c = start.picture(s)[100 * 320 + x];
        (c >> 16) + (c >> 8 & 0xFF) + (c & 0xFF)
    };
    assert!(sum(&s, 100) > 2 * sum(&s, 200));
    s.campaign = Campaign::Revolt;
    assert!(sum(&s, 200) > 2 * sum(&s, 100));
}

/// Between the games and the languages: neither game is lit, and the screen stays.
#[test]
fn the_others_are_gone_to_and_come_back_from() {
    let (mut start, mut s) = start();
    start.key(Key::Right, &mut s);
    let lit = start.picture(&s);
    start.key(Key::Down, &mut s);
    start.key(Key::Left, &mut s);
    assert_eq!((start.row, s.campaign), (Row::Others, Campaign::Revolt));
    let dark = start.picture(&s);
    let sum = |p: &[u32], x: usize| (p[100 * 320 + x] >> 8) & 0xFF;
    assert!(sum(&lit, 200) > 2 * sum(&dark, 200));
    assert_eq!(sum(&lit, 100), sum(&dark, 100));
    start.key(Key::Take, &mut s);
    assert_eq!(start.turn(), (true, Some(End::Others)));
    assert_eq!((start.turn(), start.light), ((false, None), FULL));
    // By the mouse.
    start.key(Key::Up, &mut s);
    start.moved(at(1.0, 1.0), AT, &mut s);
    assert!(start.moved(at(150.0, 174.0), AT, &mut s));
    assert_eq!(start.row, Row::Others);
    assert!(start.press(at(150.0, 174.0), AT, &mut s));
    assert_eq!(start.turn().1, Some(End::Others));
    // Back over a game that is chosen again.
    assert!(start.moved(at(200.0, 100.0), AT, &mut s));
    assert_eq!(start.row, Row::Games);
    start.key(Key::Take, &mut s);
    assert_eq!(start.end, Some(End::Play));
}

#[test]
fn one_game_is_alone_in_the_middle() {
    let mut start = Start::new(None, false);
    while start.turn().0 {}
    // (*American Revolt* was played last, and is there no more.)
    let mut s = Settings {
        campaign: Campaign::Revolt,
        ..Settings::default()
    };
    assert_eq!(start.game(&s), Campaign::Syndicate);
    let green = |s: &Settings, x: usize| start.picture(s)[100 * 320 + x] >> 8 & 0xFF;
    assert!(green(&s, 156) > 100 && green(&s, 100) < 60 && green(&s, 210) < 60);
    start.key(Key::Right, &mut s);
    assert_eq!(start.game(&s), Campaign::Syndicate);
    assert_eq!(start.game_at((100.0, 100.0)), None);
    start.press(at(156.0, 100.0), AT, &mut s);
    assert_eq!(start.end, Some(End::Play));
}

/// The original's own files, in GOG's copy.
#[test]
fn the_originals_picture_is_the_one_it_shows() {
    let front = syn_formats::data_dir_for_tests().and_then(|d| syn_formats::find::front(&d));
    let Some(dir) = front else {
        return;
    };
    let mut start = Start::new(Some(&dir), true);
    assert!(start.named);
    while start.turn().0 {}
    let mut s = Settings::default();
    let both = [Campaign::Syndicate, Campaign::Revolt].map(|c| {
        s.campaign = c;
        start.picture(&s)
    });
    // They differ in the two boxes alone, and dark is much less than half the light.
    let game = |at: usize| start.game_at(((at % 320) as f32, (at / 320) as f32));
    let light = |n: usize, of: Option<Campaign>| -> u32 {
        let dots = both[n].iter().enumerate().filter(|d| game(d.0) == of);
        dots.map(|(_, c)| (c >> 16) + (c >> 8 & 0xFF) + (c & 0xFF))
            .sum()
    };
    for (at, (a, b)) in both[0].iter().zip(&both[1]).enumerate() {
        assert!(a == b || game(at).is_some());
    }
    for (n, dark) in [Campaign::Revolt, Campaign::Syndicate]
        .into_iter()
        .enumerate()
    {
        assert!(2 * light(n, Some(dark)) < light(1 - n, Some(dark)));
    }
}

#[test]
fn it_is_drawn_in_any_window() {
    let font = Font::new();
    for (w, h) in [(0, 0), (1, 1), (320, 200), (500, 900), (3840, 1200)] {
        for rect in [AT, Rect { x: 0, y: 0, w, h }] {
            let mut buf = vec![0u32; w * h];
            let (mut start, mut s) = start();
            start.key(Key::Down, &mut s);
            start.draw(&mut buf, w, rect, &s, &font);
        }
    }
}
