//! The screens against the game's own files (SYNDICATE_DATA).

use syn_menu::film::Cue;
use syn_menu::{Campaign, Clock, Entry, Language, Leave, Menu, Screen, Setup};

fn fnv(d: &[u8]) -> u64 {
    d.iter().fold(0xCBF2_9CE4_8422_2325, |h, &c| {
        (h ^ c as u64).wrapping_mul(0x100_0000_01B3)
    })
}

/// Steps until a pass shows, the loop is left or it stops; the cues on the
/// way and the frames of animations shown.
fn pass(menu: &mut Menu, now: &mut Clock) -> (syn_menu::Step, Vec<Cue>, usize) {
    let (mut cues, mut frames) = (Vec::new(), 0);
    loop {
        tick(now);
        let step = menu.step(*now).unwrap();
        cues.extend(step.cues.iter().copied());
        frames += step.frame as usize;
        if step.leave.is_some() || step.stopped.is_some() || (step.show && !step.frame) {
            return (step, cues, frames);
        }
    }
}

/// A step's time: 6 hundredths of a second, 7 counts of the timer.
fn tick(now: &mut Clock) {
    now.hundredths = (now.hundredths + 6) % 6000;
    now.ticks += 7;
}

fn menu(entry: Entry) -> Option<Menu> {
    Some(Menu::new(setup()?, entry, Campaign::start()).unwrap())
}

fn setup() -> Option<Setup> {
    Some(Setup {
        dir: syn_formats::data_dir_for_tests()?,
        saves: None,
        language: Language::English,
        sound: true,
    })
}

#[test]
fn the_main_menu_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Back) else {
        return;
    };
    let mut now = Clock::default();
    // In by MSCRENUP with sample 1, then MOPTION; the first pass has no
    // title yet: it is written on the kept page after that page was copied.
    let (_, cues, _) = pass(&mut menu, &mut now);
    assert_eq!(cues, [Cue::Sample(1)]);
    let top = menu.page.shown[..320 * 60].to_vec();
    assert_ne!(menu.page.kept[..320 * 60], top[..]);
    // The original's page (re/dosmenu.sh sets every byte beside this) after
    // the mouse was in the bottom right corner and then in the middle: the
    // third line lit, the pointer in the middle — and one pixel of the
    // pointer left in the corner, where the copy of the kept page ends
    // four bytes short.
    for mouse in [(638, 398), (320, 200)] {
        menu.moved(mouse);
        pass(&mut menu, &mut now);
    }
    assert_eq!(fnv(&menu.page.shown), 0xEF52_3CEE_3CCC_3D78);
    assert_ne!(
        menu.page.shown[199 * 320 + 319],
        menu.page.kept[199 * 320 + 319]
    );
}

#[test]
fn the_title_waits_and_the_menu_is_left_by_its_last_line() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    // The title plays and then waits: 200 steps on, nothing more happens.
    let mut now = Clock::default();
    let mut frames = 0;
    for _ in 0..400 {
        tick(&mut now);
        frames += menu.step(now).unwrap().show as usize;
    }
    let waited = frames;
    for _ in 0..50 {
        tick(&mut now);
        frames += menu.step(now).unwrap().show as usize;
    }
    assert_eq!(frames, waited);
    // A key lets it on, to the main menu.
    menu.key(0x1C);
    let (step, cues, _) = pass(&mut menu, &mut now);
    assert_eq!(
        (step.leave, step.stopped, cues),
        (None, None, vec![Cue::Sample(1)])
    );
    assert_eq!(menu.screen(), Screen::MainMenu);
    menu.key(0x9C);
    pass(&mut menu, &mut now);
    // F4: MOPTOUT with sample 2, a new game, and the menu again without
    // its animation.
    menu.key(0x3E);
    let (_, cues, out) = pass(&mut menu, &mut now);
    assert_eq!(cues, [Cue::Sample(2)]);
    assert!(out > 0);
    menu.key(0xBE);
    let (step, _, again) = pass(&mut menu, &mut now);
    assert_eq!(
        (step.new_game, again, menu.screen()),
        (true, 0, Screen::MainMenu)
    );
    // A click on the last line: MOPTOUT again, and out with the words.
    menu.press((300, 280));
    menu.release();
    let (step, cues, _) = pass(&mut menu, &mut now);
    assert_eq!((step.leave, cues), (None, vec![Cue::Sample(2)]));
    let before = menu.page.shown.clone();
    let (step, _, _) = pass(&mut menu, &mut now);
    assert_eq!(step.leave, Some(Leave::Quit));
    assert_ne!(menu.page.shown, before);
}

#[test]
fn the_world_map_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    let mut pass = |menu: &mut Menu| pass(menu, &mut now);
    // Past the title to the main menu, and by F2 to the map.
    menu.press((1, 1));
    menu.release();
    pass(&mut menu);
    pass(&mut menu);
    menu.moved((320, 200));
    menu.key(0x3C);
    let (_, cues, _) = pass(&mut menu);
    assert_eq!((menu.screen(), cues), (Screen::Map, vec![Cue::Sample(2)]));
    menu.key(0xBC);
    pass(&mut menu);
    // Midnight: the original's random numbers after its first are 0x799D.
    menu.game.calendar.count = 4030;
    pass(&mut menu);
    pass(&mut menu);
    assert_eq!(
        (
            menu.game.calendar.day,
            menu.game.calendar.count,
            menu.game.rng.0
        ),
        (2, 0, 0x799D)
    );
    // What was done to the original (its memory written where it has no
    // mouse to be moved by): the mouse on MENU; territory 22 picked, made
    // the player's, its tax put up 1 and down 10; territory 3 made the
    // player's and up in arms, and picked; the mouse on BRIEF.
    menu.moved((560, 360));
    pass(&mut menu);
    menu.press((369, 141));
    menu.release();
    pass(&mut menu);
    assert_eq!(menu.game.picked, 22);
    menu.game.calendar.territories[22].owner = 0;
    menu.game.calendar.territories[22].mood = 40;
    pass(&mut menu);
    menu.press((438, 348));
    menu.release();
    pass(&mut menu);
    menu.press_right((376, 348));
    menu.release_right();
    pass(&mut menu);
    let t = menu.game.calendar.territories[22];
    assert_eq!((t.tax, t.next_tax), (30, 21));
    menu.game.calendar.territories[3].owner = 0;
    menu.game.calendar.territories[3].mood = 255;
    pass(&mut menu);
    menu.press((253, 39));
    menu.release();
    pass(&mut menu);
    menu.moved((80, 360));
    pass(&mut menu);
    // The hour the original was at, and the pass of eight its line of
    // dashes was at: this page was read out of it, every byte.
    menu.game.calendar.count = 338;
    pass(&mut menu);
    assert_eq!(fnv(&menu.page.shown), 0x9245_CED4_12D8_92A7);
    // Enter: MMAPOUT with sample 2, the player in territory 3, its
    // mission 16, and the briefing's way in.
    menu.key(0x1C);
    // (The map's last pass is shown first.)
    assert_eq!(pass(&mut menu).0.stopped, None);
    let (step, cues, frames) = pass(&mut menu);
    assert_eq!(
        (step.stopped, cues, menu.screen()),
        (None, vec![Cue::Sample(2)], Screen::Brief)
    );
    assert!(frames > 0);
    assert_eq!((menu.game.calendar.here, menu.game.mission), (3, 16));
}

#[test]
fn the_briefing_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    let mut pass = |menu: &mut Menu| pass(menu, &mut now);
    let click = |menu: &mut Menu, at: (u16, u16)| {
        menu.press(at);
        menu.release();
    };
    // Title, main menu, the map, and Enter on the territory of mission 1.
    click(&mut menu, (1, 1));
    pass(&mut menu);
    pass(&mut menu);
    menu.moved((320, 200));
    for key in [0x3C, 0xBC, 0x1C, 0x9C] {
        menu.key(key);
        pass(&mut menu);
    }
    pass(&mut menu);
    // The mission was read into its buffer: the random numbers are its
    // first word (the original's 0x80108 here: B5 FF).
    assert_eq!((menu.screen(), menu.game.rng.0), (Screen::Brief, 0xFFB5));
    // As was done to the original: INFO, ENHANCE, the page turned twice
    // and back once, ENHANCE twice more, INFO once, the mouse on ACCEPT.
    let (info, enhance, next, back) = ((560, 130), (560, 180), (480, 326), (440, 326));
    for at in [info, enhance] {
        menu.moved(at);
        pass(&mut menu);
        click(&mut menu, at);
        pass(&mut menu);
    }
    menu.moved(next);
    pass(&mut menu);
    for _ in 0..2 {
        click(&mut menu, (1, 1));
        pass(&mut menu);
    }
    menu.moved(back);
    pass(&mut menu);
    click(&mut menu, (1, 1));
    pass(&mut menu);
    for at in [enhance, enhance, info] {
        click(&mut menu, at);
        pass(&mut menu);
    }
    menu.moved((60, 360));
    pass(&mut menu);
    // 100 + 100 + 200 + 400 + 200 paid.
    assert_eq!(menu.game.calendar.money, 29_000);
    // The hour the original was at, the eighth pass of eight: this page
    // was read out of it, every byte.
    menu.game.calendar.count = 338;
    for _ in 0..8 {
        pass(&mut menu);
    }
    assert_eq!(fnv(&menu.page.shown), 0xD55C_135D_FD5E_B0D0);
    // ACCEPT: what was bought is the territory's, and the team's screen
    // comes.
    click(&mut menu, (32, 352));
    assert_eq!(pass(&mut menu).0.stopped, None);
    let (step, cues, frames) = pass(&mut menu);
    assert_eq!(
        (step.stopped, cues, menu.screen()),
        (None, vec![Cue::Sample(2)], Screen::Team)
    );
    assert!(frames > 0);
    assert_eq!((menu.game.info[9], menu.game.enhance[9]), (2, 3));
}

/// What re/dosteam.py does to the original and to ours, as `syndump menu`
/// takes it.
fn act(menu: &mut Menu, now: &mut Clock, ops: &str) {
    let mut ops = ops.split_whitespace();
    let at = |ops: &mut std::str::SplitWhitespace| {
        let mut n = || ops.next().unwrap().parse().unwrap();
        (n(), n())
    };
    while let Some(op) = ops.next() {
        match op {
            "m" => menu.moved(at(&mut ops)),
            "d" => menu.press(at(&mut ops)),
            "u" => menu.release(),
            "rd" => menu.press_right(at(&mut ops)),
            "ru" => menu.release_right(),
            "p" => drop(pass(menu, now)),
            // A key down and up, by its byte; a letter typed.
            "k" => {
                let byte: u8 = ops.next().unwrap().parse().unwrap();
                for byte in [byte, byte | 0x80] {
                    menu.key(byte);
                    pass(menu, now);
                }
            }
            "t" => {
                menu.letter(ops.next().unwrap().as_bytes()[0]);
                pass(menu, now);
                pass(menu, now);
            }
            "count" => menu.game.calendar.count = ops.next().unwrap().parse().unwrap(),
            other => panic!("{other}"),
        }
    }
}

#[test]
fn the_teams_screen_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    // Title, main menu, the map, the briefing of mission 1, the team.
    act(&mut menu, &mut now, "d 1 1 u p p m 320 200");
    for key in [0x3C, 0xBC, 0x1C, 0x9C, 0, 0x1C, 0x9C, 0] {
        if key != 0 {
            menu.key(key);
        }
        pass(&mut menu, &mut now);
    }
    assert_eq!(menu.screen(), Screen::Team);
    // The day the original was in.
    menu.game.calendar.count = 4030;
    act(&mut menu, &mut now, "p p");
    // An agent of the roster into place 1; place 2's out of the team;
    // legs for place 3's; two shotguns, one sold; legs for all three of
    // the team; a pistol picked up and let go on place 1.
    act(
        &mut menu,
        &mut now,
        "m 60 275 p d 60 275 u p m 540 190 p d 540 187 u p d 50 190 u p rd 100 110 ru p \
         d 60 300 u p m 540 118 p d 540 115 u p m 540 330 p d 540 330 u p d 60 330 u p \
         d 540 139 u p d 540 330 u p d 540 330 u p m 410 320 p d 410 320 u p m 540 330 p \
         d 540 330 u p d 32 154 u p d 60 300 u p d 540 115 u p d 540 330 u p d 60 330 u p \
         rd 380 320 p m 300 200 p m 40 100 ru p",
    );
    // 30000, less legs four times at 6000 and two shotguns at 250, and a
    // shotgun's 250 back: the original had 11750 too, and every byte of
    // its 18 agents and four places was ours.
    assert_eq!(menu.game.calendar.money, 11_750);
    assert_eq!(menu.game.slots, [5, 1, 2, 3]);
    // The hour the original was at, the eighth pass of eight: this page
    // was read out of it, every byte.
    menu.game.calendar.count = 5 * 168 + 2;
    for _ in 0..8 {
        pass(&mut menu, &mut now);
    }
    assert_eq!(fnv(&menu.page.shown), 0xCD3E_C183_0939_9126);
    // MENU: out by its animation to the main menu.
    act(&mut menu, &mut now, "d 560 359 u p");
    let (step, cues, frames) = pass(&mut menu, &mut now);
    assert_eq!(
        (step.stopped, cues, menu.screen()),
        (None, vec![Cue::Sample(2)], Screen::MainMenu)
    );
    assert!(frames > 0);
}

#[test]
fn the_team_accepted_leaves_the_screens_for_the_mission() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    act(&mut menu, &mut now, "d 1 1 u p p m 320 200");
    for key in [0x3C, 0xBC, 0x1C, 0x9C, 0, 0x1C, 0x9C, 0] {
        if key != 0 {
            menu.key(key);
        }
        pass(&mut menu, &mut now);
    }
    // The original went from a count of 24 to 8, and noted day 2 of year
    // 85 as 85 * 365 + 2.
    menu.game.calendar.count = 23;
    menu.game.calendar.day = 2;
    act(&mut menu, &mut now, "d 80 359 u p");
    // Out by the animation, and "LOADING GAME" on its last picture.
    let (step, cues, frames) = pass(&mut menu, &mut now);
    assert_eq!(
        (step.leave, cues, menu.screen()),
        (None, vec![Cue::Sample(2)], Screen::Mission)
    );
    assert!(frames > 0);
    assert_eq!(pass(&mut menu, &mut now).0.leave, Some(Leave::Mission));
    assert_eq!((menu.game.calendar.count, menu.game.went), (8, 31_027));
}

#[test]
fn the_debriefing_is_the_originals_page() {
    let Some(setup) = setup() else {
        return;
    };
    // The mission re/dosmission.py ended as won, after 560 passes, with
    // these counts written into it and two weapons nobody had researched.
    let mut game = Campaign::start();
    game.rosters[0][0].weapons[1] = (5, 11);
    game.rosters[0][1].place = 0;
    game.rosters[0][2].weapons[0] = (8, 12);
    (game.outcome, game.team_count) = (2, 3);
    game.calendar.passes = 560;
    game.calendar.here = 9;
    let t = &mut game.tallies;
    (t.civilians, t.police, t.guards, t.criminals) = (3, 1, 12, 200);
    (t.enemies, t.own, t.shots, t.hits) = (7, 1, 57, 19);
    let mut menu = Menu::new(setup, Entry::Dropped, game).unwrap();
    let mut now = Clock::default();
    menu.moved((560, 360));
    // The first pass has no title yet.
    act(&mut menu, &mut now, "p p");
    assert_eq!(menu.screen(), Screen::Debrief);
    assert_eq!(fnv(&menu.page.shown), 0x323C_5662_3623_B324);
    let people = menu.game.calendar.territories[9].people;
    // R does nothing without the cheat, but is taken; ACCEPT goes to the
    // map, by the way out with sample 2.
    menu.key(0x13);
    act(&mut menu, &mut now, "p");
    menu.key(0x93);
    act(&mut menu, &mut now, "d 80 360 u p");
    let (step, cues, frames) = pass(&mut menu, &mut now);
    assert_eq!(
        (step.stopped, cues, menu.screen()),
        (None, vec![Cue::Sample(2)], Screen::Map)
    );
    assert!(frames > 0);
    // 3 + 1 + 12 + 200 dead by the team's hand, a hundred each.
    assert_eq!(people - menu.game.calendar.territories[9].people, 21_600);
}

#[test]
fn the_research_screen_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    act(&mut menu, &mut now, "d 1 1 u p p m 320 200");
    for key in [0x3C, 0xBC, 0x1C, 0x9C, 0, 0x1C, 0x9C, 0] {
        if key != 0 {
            menu.key(key);
        }
        pass(&mut menu, &mut now);
    }
    // The team's RESEARCH button.
    act(&mut menu, &mut now, "count 40 m 80 247 d 80 247 u p p p");
    assert_eq!(menu.screen(), Screen::Research);
    // As re/doslab.py does it: HEAVY picked and begun, three hours, the
    // funding all the way up, two hours more.
    act(
        &mut menu,
        &mut now,
        "m 60 100 d 60 100 u p p m 60 170 d 60 170 u p p \
         count 166 p p p p p count 334 p p p p p count 502 p p p p p m 60 220",
    );
    for _ in 0..9 {
        act(&mut menu, &mut now, "d 60 220 u p p");
    }
    act(
        &mut menu,
        &mut now,
        "count 670 p p p p p count 838 p p p p p",
    );
    // Three hours at 333, and not the money for 33300: the original stood
    // there with every byte of its research, its money and its page ours.
    let c = &menu.game.calendar;
    let r = &c.research;
    assert_eq!((c.money, r.state, r.item, r.funding), (29_001, 3, 6, 9));
    assert_eq!(r.chart[..4], [10, 20, 30, 0]);
    assert_eq!(fnv(&menu.page.shown), 0xFD44_2BFB_1790_14F0);
    // ACCEPT: out by its animation, back to the team.
    act(&mut menu, &mut now, "m 80 359 d 80 359 u p");
    let (_, cues, frames) = pass(&mut menu, &mut now);
    assert_eq!((cues, menu.screen()), (vec![Cue::Sample(2)], Screen::Team));
    assert!(frames > 0);
}

/// A directory for saved games that is this test's own, gone after it.
struct Saves(std::path::PathBuf);

impl Saves {
    fn new() -> Saves {
        let name = format!("open-syndicate-saves-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Saves(dir)
    }
}

impl Drop for Saves {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_game_is_saved_as_the_original_does_and_loaded_again() {
    let Some(mut setup) = setup() else {
        return;
    };
    let saves = Saves::new();
    setup.saves = Some(saves.0.clone());
    let mut menu = Menu::new(setup, Entry::Title, Campaign::start()).unwrap();
    let mut now = Clock::default();
    // The title, the main menu's third line; the mouse on LOAD, SAVE and
    // MENU, the third place picked, and the name of an empty place typed
    // over, as re/dossave.py has it: the original's page.
    act(
        &mut menu,
        &mut now,
        "d 1 1 u p p m 320 200 p d 320 208 u p p \
         m 96 359 p m 198 359 p m 560 359 p m 300 160 d 300 160 u p p \
         k 79 k 14 k 14 t a t b",
    );
    assert_eq!(menu.screen(), Screen::LoadSave);
    menu.letter(b' ');
    act(&mut menu, &mut now, "p p t 1 k 75 k 75 t x k 71 k 83 t z");
    assert_eq!(fnv(&menu.page.shown), 0xCDD3_2990_D9AB_33BE);
    // Other names, and 50,000 in money: a tenth goes, and the file is the
    // original's to the byte.
    menu.game.calendar.money = 50_000;
    act(
        &mut menu,
        &mut now,
        "k 79 k 14 k 14 k 14 k 14 k 14 k 14 k 14 k 14",
    );
    act(
        &mut menu,
        &mut now,
        "t E t M t P t A t B t 1 m 198 359 d 198 359 u p",
    );
    let (step, cues, _) = pass(&mut menu, &mut now);
    assert_eq!((step.trouble, cues), (None, vec![Cue::Sample(2)]));
    assert_eq!(menu.screen(), Screen::MainMenu);
    let file = std::fs::read(saves.0.join("02.gam")).unwrap();
    assert_eq!(file[..20], *b"EMPAB1\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
    assert_eq!(fnv(&file), 0x98BA_E3AA_5239_4903);
    // Loaded again: the game is what it was, and no new tenth is gone.
    let saved = menu.game.clone();
    menu.game.restart();
    act(&mut menu, &mut now, "p d 320 208 u p p d 96 359 u p p");
    assert_eq!(menu.screen(), Screen::MainMenu);
    assert_eq!(menu.game.calendar.money, 45_000);
    assert_eq!(menu.game.rosters, saved.rosters);
    // A file that is none: the game goes on as it is, and it is said why.
    std::fs::write(saves.0.join("02.gam"), &file[..28_000]).unwrap();
    let before = menu.game.clone();
    act(&mut menu, &mut now, "p d 320 208 u p p d 96 359 u");
    let (step, _, _) = pass(&mut menu, &mut now);
    assert_eq!(
        step.trouble.as_deref(),
        Some("Game 3 was not loaded: it is too short.")
    );
    assert_eq!(menu.game.calendar, before.calendar);
}

#[test]
fn configure_company_is_the_originals_page() {
    let Some(mut menu) = menu(Entry::Title) else {
        return;
    };
    let mut now = Clock::default();
    // The way re/dosconf.py goes: its pages are the original's.
    act(
        &mut menu,
        &mut now,
        "d 1 1 u p p m 320 200 p m 320 140 d 320 140 u p p m 320 300 p",
    );
    assert_eq!(menu.screen(), Screen::Configure);
    assert_eq!(fnv(&menu.page.shown), 0xD98B_CA4C_E446_2892);
    act(&mut menu, &mut now, "m 440 75 d 440 75 u p p");
    assert_eq!(fnv(&menu.page.shown), 0x226A_F8D6_5542_B5B5);
    // Three colours on, a sign back, two names, all accepted: the page of
    // the screen come into again.
    act(
        &mut menu,
        &mut now,
        "d 460 66 u p p d 460 66 u p p d 460 66 u p p d 422 100 u p p k 28 \
         m 440 99 d 440 99 u p p t r t o t b",
    );
    for word in ["a", "bank"] {
        menu.letter(b' ');
        act(&mut menu, &mut now, "p");
        word.bytes().for_each(|c| {
            menu.letter(c);
            act(&mut menu, &mut now, "p");
        });
    }
    act(
        &mut menu,
        &mut now,
        "k 28 m 440 123 d 440 123 u p p t a t n t n k 28 m 96 359 d 96 359 u p",
    );
    let (_, cues, _) = pass(&mut menu, &mut now);
    assert_eq!(cues, vec![Cue::Sample(2)]);
    assert_eq!(menu.screen(), Screen::MainMenu);
    // Player 3 has the colour now that was the player's; and the bank is
    // robbed.
    let colours = |p: usize| (menu.game.looks[p].colour, menu.game.looks[p].sign);
    assert_eq!((colours(0), colours(3)), ((3, 39), (0, 3)));
    assert_eq!(menu.game.calendar.money, 100_000_000);
    act(
        &mut menu,
        &mut now,
        "p m 320 140 d 320 140 u p p m 320 300 p",
    );
    assert_eq!(fnv(&menu.page.shown), 0x56AF_57B3_65AE_6F21);
}

#[test]
fn the_last_pass_drawn_again_is_the_pass_it_would_have_been() {
    // Three alike to the end: one is only ever looked at with the mouse
    // elsewhere, one has the mouse there before its pass, one is left alone.
    let menus = || {
        let mut m = menu(Entry::Title)?;
        m.page.pointer = false;
        let mut now = Clock::default();
        act(&mut m, &mut now, "d 1 1 u p p m 320 200");
        assert!(m.pointer().is_some() && !m.look());
        for key in [0x3C, 0xBC] {
            m.key(key);
            pass(&mut m, &mut now);
        }
        assert_eq!(m.screen(), Screen::Map);
        Some((m, now))
    };
    let Some(mut looked) = menus() else {
        return;
    };
    let (mut there, mut alone) = (menus().unwrap(), menus().unwrap());
    let state = |m: &Menu| (format!("{:?}", m.game), fnv(&m.page.kept));
    let mut check = |ops: &str, from: (u16, u16), mouse: (u16, u16), lit: bool| {
        for (m, now) in [&mut looked, &mut there, &mut alone] {
            act(m, now, ops);
        }
        for m in [&mut looked, &mut there, &mut alone] {
            m.0.moved(from);
        }
        there.0.moved(mouse);
        for (m, now) in [&mut looked, &mut there, &mut alone] {
            pass(m, now);
        }
        // Where the mouse was: nothing new. Elsewhere: what the other has.
        assert!(!looked.0.look());
        let before = state(&looked.0);
        looked.0.moved(mouse);
        assert_eq!(looked.0.look(), lit, "{ops}");
        assert!(looked.0.page.shown == there.0.page.shown, "{ops}");
        assert_eq!(state(&looked.0), before, "{ops}");
        // And back, for the next to be the same for all.
        for m in [&mut looked, &mut there] {
            m.0.moved(from);
            pass(&mut m.0, &mut m.1);
        }
        pass(&mut alone.0, &mut alone.1);
        assert!(looked.0.page.shown == alone.0.page.shown, "{ops}");
        assert_eq!(state(&looked.0), state(&alone.0), "{ops}");
        looked.0.screen()
    };
    // The map: MENU lit; nothing under the mouse.
    assert_eq!(check("p", (320, 200), (560, 360), true), Screen::Map);
    assert_eq!(check("p", (320, 200), (320, 100), false), Screen::Map);
    // The briefing, then the team, with a pistol held.
    let team = "k 28 p p d 60 300 u p rd 380 320 p";
    assert_eq!(
        check("k 28 p p", (320, 200), (560, 360), true),
        Screen::Brief
    );
    assert_eq!(check(team, (380, 320), (300, 200), true), Screen::Team);
}

/// How a mission's end is shown, up to the screens' own way in: every frame's
/// animation, number, pace, page and colours, and what is heard at which. Each
/// frame was the running original's, in both games (docs/RE-NOTES.md, pass 68).
#[test]
fn the_endings_are_the_originals() {
    let Some(setup) = setup() else { return };
    let ending = |outcome: u8, all_dead: bool, all_ours: bool| {
        let mut game = Campaign::start();
        if all_dead {
            game.rosters[0].iter_mut().for_each(|r| r.health = -1);
        }
        if all_ours {
            for t in &mut game.calendar.territories {
                (t.owner, t.mood) = (0, 0);
            }
        }
        let entry = Entry::Mission { outcome };
        let mut menu = Menu::new(setup.clone(), entry, game).unwrap();
        let (mut now, mut hash, mut frames) = (Clock::default(), 0u64, 0);
        let mut heard = Vec::new();
        loop {
            tick(&mut now);
            let step = menu.step(now).unwrap();
            let Some((name, frame, pace)) = menu.film() else {
                continue;
            };
            if name == "MSCRENUP.DAT" {
                return (frames, hash, heard);
            }
            heard.extend(step.cues.iter().map(|&c| (c, frame)));
            if step.show {
                frames += 1;
                for bytes in [
                    name.as_bytes(),
                    &frame.to_le_bytes(),
                    &pace.to_le_bytes(),
                    &menu.page.shown,
                    menu.page.palette.as_flattened(),
                ] {
                    hash = hash.rotate_left(7) ^ fnv(bytes);
                }
            }
        }
    };
    let sample = |n, frame| (Cue::Sample(n), frame);
    let won = [sample(7, 1), sample(8, 6), sample(9, 15)];
    let lost = [
        sample(13, 35),
        sample(11, 41),
        sample(4, 83),
        sample(5, 108),
        sample(6, 113),
    ];
    let nobody = [sample(12, 1), sample(10, 40)];
    let world = [&won[..], &[sample(3, 1), (Cue::Tune(2), 1)]].concat();
    assert_eq!(
        ending(2, false, false),
        (84, 0xF7A2_1A85_0395_4DED, won.to_vec())
    );
    assert_eq!(
        ending(4, false, false),
        (136, 0x1AF5_FB40_D3B2_9A81, lost.to_vec())
    );
    assert_eq!(
        ending(4, true, false),
        (65, 0xC88E_35F2_5288_1A0A, nobody.to_vec())
    );
    assert_eq!(
        ending(2, false, true),
        (84 + 1128, 0x1A8E_C4F1_BE01_5F7F, world)
    );
}
