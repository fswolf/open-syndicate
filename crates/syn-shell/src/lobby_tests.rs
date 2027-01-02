use super::*;

const WIN: (usize, usize) = (960, 600);
const FIND: View = View::Find {
    busy: false,
    both: true,
};
const BUSY: View = View::Find {
    busy: true,
    both: true,
};

fn lobby(host: bool) -> View {
    let row = |name: &str| Row {
        name: name.into(),
        colour: 0xFF0000,
        note: "ready".into(),
        good: true,
        me: host,
    };
    View::Lobby {
        title: "You are hosting".into(),
        what: "Versus  \u{00B7}  Syndicate".into(),
        next: "Everybody is ready: press Begin.".into(),
        rows: vec![row("Ann"), row("Bob")],
        label: "Map",
        mission: "Level 1".into(),
        turns: host,
        host,
        buttons: vec![
            match host {
                true => (Act::Begin, "Begin"),
                false => (Act::Ready, "Ready"),
            },
            (Act::Team, "Your team"),
            (Act::Leave, "Leave"),
        ],
        addresses: match host {
            true => vec![("192.168.1.2".into(), "On your network".into())],
            false => Vec::new(),
        },
    }
}

/// A panel at one of its pages, the keys where they are at first.
fn at_page(page: Page) -> Panel {
    let mut p = Panel::with("Ann".into(), String::new());
    p.show();
    p.page = page;
    p.turned(&FIND);
    p
}

/// The middle of whatever does this.
fn at(p: &Panel, view: &View, press: Press) -> (f32, f32) {
    let (_, all) = p.lay(WIN, view);
    let is = |a: &&(What, R)| a.0.press() == Some(press);
    all.iter().find(is).expect("it is there").1.mid()
}

#[test]
fn the_keys_lead_to_hosting() {
    let mut p = at_page(Page::Door);
    // Enter on the first card.
    assert_eq!(p.key(Key::Take, &FIND), None);
    p.turned(&FIND);
    assert_eq!((p.page, p.together, p.revolt), (Page::Host, true, false));
    // The keys are at Host already; the two games and the two ways are above it.
    assert_eq!(p.clone().key(Key::Take, &FIND), Some(Act::Host));
    p.key(Key::Before, &FIND);
    p.key(Key::Take, &FIND);
    assert!(!p.together);
    (0..2).for_each(|_| assert_eq!(p.key(Key::Before, &FIND), None));
    p.key(Key::Take, &FIND);
    assert!(p.revolt);
    assert_eq!(p.key(Key::Back, &FIND), None);
    assert_eq!(p.page, Page::Door);
    p.turned(&FIND);
    assert_eq!(p.key(Key::Back, &FIND), Some(Act::Close));
}

#[test]
fn with_one_game_there_is_none_to_choose() {
    let one = View::Find {
        busy: false,
        both: false,
    };
    let p = at_page(Page::Host);
    let games = |view| {
        let (_, all) = p.lay(WIN, view);
        let game = |a: &&(What, R)| matches!(a.0.press(), Some(Press::Revolt(_)));
        all.iter().filter(game).count()
    };
    assert_eq!((games(&one), games(&FIND)), (0, 2));
}

#[test]
fn a_name_and_an_address_are_typed() {
    let mut p = at_page(Page::Door);
    // The two cards, the name.
    p.typed("x", false, &FIND);
    p.key(Key::Next, &FIND);
    p.key(Key::Next, &FIND);
    p.typed("a", false, &FIND);
    p.key(Key::Rub, &FIND);
    p.key(Key::Rub, &FIND);
    assert_eq!(p.name, "An");
    assert_eq!(p.key(Key::Take, &FIND), None);
    let mut p = at_page(Page::Join);
    p.typed("10.0.0.7 \n", false, &FIND);
    assert_eq!(p.address, "10.0.0.7");
    assert_eq!(p.key(Key::Take, &FIND), Some(Act::Join));
    assert_eq!(p.key(Key::Back, &BUSY), Some(Act::Cancel));
    p.typed(&"9".repeat(99), false, &FIND);
    assert_eq!(p.address.len(), ADDRESS);
    // A paste finds the address by itself.
    let mut p = at_page(Page::Join);
    p.key(Key::Next, &FIND);
    p.typed("house.example\r\n", true, &FIND);
    assert_eq!(p.address, "house.example");
}

#[test]
fn the_buttons_do_what_they_say() {
    let act = Press::Act;
    for (page, view, press, want) in [
        (Page::Door, FIND, act(Act::Close), Some(Act::Close)),
        (Page::Door, FIND, Press::Page(Page::Join), None),
        (Page::Host, FIND, act(Act::Host), Some(Act::Host)),
        (Page::Host, FIND, Press::Page(Page::Door), None),
        (Page::Join, FIND, act(Act::Join), Some(Act::Join)),
        (Page::Join, BUSY, act(Act::Cancel), Some(Act::Cancel)),
        // Back from an address that is being tried is the end of that.
        (Page::Join, BUSY, Press::Page(Page::Door), Some(Act::Cancel)),
        (Page::Door, lobby(true), act(Act::Begin), Some(Act::Begin)),
        (
            Page::Door,
            lobby(true),
            act(Act::Turn(1)),
            Some(Act::Turn(1)),
        ),
        (
            Page::Door,
            lobby(true),
            act(Act::Copy(0)),
            Some(Act::Copy(0)),
        ),
        (Page::Door, lobby(false), act(Act::Ready), Some(Act::Ready)),
        (Page::Door, lobby(false), act(Act::Team), Some(Act::Team)),
    ] {
        let mut p = at_page(page);
        assert_eq!(p.press(at(&p, &view, press), WIN, &view), want, "{press:?}");
        if let Press::Page(to) = press {
            assert_eq!(p.page, to);
        }
    }
    let mut p = at_page(Page::Host);
    for press in [Press::Revolt(true), Press::Together(false)] {
        assert_eq!(p.press(at(&p, &FIND, press), WIN, &FIND), None);
    }
    assert!(p.revolt && !p.together);
    assert_eq!(p.press((1.0, 1.0), WIN, &FIND), None);
}

#[test]
fn a_lobbys_keys_choose_the_map_and_are_no_slip_out_of_it() {
    let mut p = at_page(Page::Door);
    p.turned(&lobby(true));
    assert_eq!(p.key(Key::Right, &lobby(true)), Some(Act::Turn(1)));
    assert_eq!(p.key(Key::Left, &lobby(true)), Some(Act::Turn(-1)));
    for host in [true, false] {
        assert_eq!(p.key(Key::Back, &lobby(host)), None);
    }
    // Who does not host chooses no map.
    assert_eq!(p.key(Key::Right, &lobby(false)), None);
}

#[test]
fn a_new_face_has_the_keys_at_its_first_button() {
    let mut p = at_page(Page::Door);
    p.key(Key::Next, &FIND);
    p.turned(&lobby(true));
    assert_eq!(p.key(Key::Take, &lobby(true)), Some(Act::Begin));
    p.key(Key::Next, &lobby(true));
    // Somebody more is the same face.
    p.turned(&lobby(true));
    assert_eq!(p.key(Key::Take, &lobby(true)), Some(Act::Team));
    p.turned(&lobby(false));
    assert_eq!(p.key(Key::Take, &lobby(false)), Some(Act::Ready));
}

#[test]
fn it_is_drawn_whatever_the_window() {
    let font = Font::new();
    let mut full = lobby(true);
    if let View::Lobby {
        rows, addresses, ..
    } = &mut full
    {
        rows.extend(vec![rows[0].clone(); 6]);
        addresses.extend(vec![addresses[0].clone(); 2]);
    }
    for page in [Page::Door, Page::Host, Page::Join] {
        let mut p = at_page(page);
        p.said = "There is no answer from a very long address indeed. ".repeat(4);
        for win in [(960, 600), (1, 1), (300, 200), (2560, 1440)] {
            for view in [&FIND, &BUSY, &full] {
                let mut buf = vec![0x808080; win.0 * win.1];
                p.draw(&mut buf, win, view, &font);
                banner(&mut buf, win, &font, "Bob has left.");
            }
        }
        // All eight fit into the smallest window it is meant for.
        let (panel, _) = p.lay((960, 600), &full);
        assert!(panel.h <= 600.0, "{}", panel.h);
        // And what there is to know of a card into the card.
        let (_, all) = p.lay((960, 600), &FIND);
        for (what, r) in all {
            if let What::Card(_, _, of_it, _) = what {
                assert_eq!(fitted(&font, of_it, 12.5, r.w - 32.0), of_it);
            }
        }
    }
}

/// The longest there is to say of a mission and of who looks at one, with a name as long as they
/// come: all of it can be read.
#[test]
fn the_longest_place_has_room() {
    let font = Font::new();
    let mut view = lobby(false);
    let name = "Alexander the Gr";
    if let View::Lobby { rows, mission, .. } = &mut view {
        *mission = "Northwest Territories (not accepted yet)".into();
        rows[1].name = name.into();
        rows[1].note = "agents 3 and 4  \u{00B7}  looking at Northwest Territories".into();
    }
    let (_, all) = at_page(Page::Door).lay(WIN, &view);
    let View::Lobby { rows, .. } = &view else {
        panic!()
    };
    let mut seen = 0;
    for (what, r) in &all {
        match what {
            What::Middle(words, px, _) => assert!(font.width(words, *px) <= r.w, "{words}"),
            What::Row(1) => {
                let room = r.w - 52.0 - font.width(name, 15.0);
                assert_eq!(fitted(&font, &rows[1].note, 13.0, room), rows[1].note);
            }
            _ => continue,
        }
        seen += 1;
    }
    assert!(seen >= 2);
}
