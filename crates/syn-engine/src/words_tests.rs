//! Unit tests of the line of words; expectations from 0x2D380, 0x2C390,
//! 0x2C280 and 0x2C510.

use crate::{
    command::Ui, ending::bit, language::Language, orders_tests::man, panel::Draw, testing::flat,
    words::Line, Edition, World,
};

fn centred(text: &str) -> Line {
    crate::words::centred(text.as_bytes())
}

fn line(text: &str) -> Line {
    assert_eq!(text.len(), 16);
    text.as_bytes().try_into().unwrap()
}

fn aim(kind: u16, status: u8) -> [u8; 14] {
    let mut o = [0u8; 14];
    o[0] = status;
    o[4..6].copy_from_slice(&kind.to_le_bytes());
    o
}

fn world() -> World {
    flat((0..4).map(|n| man(n, 0x0402)).collect())
}

#[test]
fn words_go_in_the_middle() {
    // (16 - length) / 2 spaces before, the rest after.
    assert_eq!(centred("GOING"), line("     GOING      "));
    assert_eq!(centred("ON FIRE"), line("    ON FIRE     "));
    assert_eq!(centred("AWOL"), line("      AWOL      "));
    assert_eq!(centred("MISSION COMPLETE"), line("MISSION COMPLETE"));
    assert_eq!(centred(""), line("                "));
    // Of 17 letters the first 16.
    assert_eq!(centred("UTILISER VEHICULE"), line("UTILISER VEHICUL"));
}

#[test]
fn what_the_agent_is_doing() {
    let mut w = world();
    w.brain.aims = vec![aim(2, 0)];
    w.things[1].state = 2;
    w.word_agent(1);
    assert_eq!(w.words.agent, line("     GOING      "));
    assert_eq!(w.words.aim, line("  ASSASSINATE   "));
    assert_eq!(w.words.last, line("                "));
    // States 4 and 5 by what they lead to.
    for (after, said) in [
        (6, "  USE VEHICLE   "),
        (9, " PICKUP WEAPON  "),
        (0, "     FOLLOW     "),
        (7, "     FOLLOW     "),
    ] {
        w.things[1].state = 5;
        w.ped_mut(1).after = after;
        w.word_agent(1);
        assert_eq!(w.words.agent, line(said));
    }
    for (state, said) in [
        (0, "                "),
        (9, " PICKUP WEAPON  "),
        (0x0A, "  DROP WEAPON   "),
        (0x12, " HIT BY BULLET  "),
        (0x1B, "      DEAD      "),
        (0x2C, "  CHIP REMOVED  "),
    ] {
        w.things[1].state = state;
        w.word_agent(1);
        assert_eq!(w.words.agent, line(said));
    }
    // A state with no words leaves every line as it was — the mission's
    // too.
    w.brain.aims = vec![aim(1, 0)];
    for state in [1, 6, 7, 0x0B, 0x19, 0x2D, 0xFF] {
        w.things[1].state = state;
        w.word_agent(1);
        assert_eq!(w.words.agent, line("  CHIP REMOVED  "));
        assert_eq!(w.words.aim, line("  ASSASSINATE   "));
    }
    // In French.
    w.words.language = Language::French;
    w.things[1].state = 3;
    w.word_agent(1);
    assert_eq!(w.words.agent, line("    EN ROUTE    "));
    assert_eq!(w.words.aim, line("   PERSUADER    "));
    // Longer than the line: its end is cut off.
    w.things[1].state = 4;
    w.ped_mut(1).after = 6;
    w.word_agent(1);
    assert_eq!(w.words.agent, line("UTILISER VEHICUL"));
    // In German and Spanish; the data disk's Spanish is another here.
    w.things[1].state = 0x1F;
    w.words.language = Language::German;
    w.word_agent(1);
    assert_eq!(&w.words.agent, b"   L\x8EUFT WEG    ");
    assert_eq!(&w.words.aim, b"   \x9ABERREDEN    ");
    w.things[1].state = 0x21;
    w.words.language = Language::Spanish;
    w.word_agent(1);
    assert_eq!(w.words.agent, line("   AHOGANDOSE   "));
    w.edition = Edition::Revolt;
    w.word_agent(1);
    assert_eq!(w.words.agent, line("    SE AHOGA    "));
    assert_eq!(centred("EIGHTEEN LETTERS.."), line("EIGHTEEN LETTERS"));
}

#[test]
fn what_the_mission_asks_for() {
    let mut w = world();
    assert_eq!((w.words.named, w.words.fresh), (0, 0x10));
    w.words.fresh = 0;
    // The first objective still open that has a name: one met and kinds
    // with none are passed over.
    w.brain.aims = vec![aim(2, 1), aim(4, 0), aim(0x11, 0), aim(0x10, 0), aim(1, 0)];
    w.word_agent(0);
    assert_eq!(w.words.aim, line("    EVACUATE    "));
    assert_eq!((w.words.named, w.words.fresh), (3, 0x10));
    // The same one again is nothing new.
    w.words.fresh = 0;
    w.word_agent(0);
    assert_eq!((w.words.named, w.words.fresh), (3, 0));
    for (kind, said) in [
        (1, "    PERSUADE    "),
        (2, "  ASSASSINATE   "),
        (3, "    PROTECT     "),
        (5, "  TAKE WEAPON   "),
        (0x0A, "  ASSASSINATE   "),
        (0x0B, "ELIMINATE AGENTS"),
        (0x0E, "  DESTROY CAR   "),
        (0x0F, "  USE VEHICLE   "),
    ] {
        w.brain.aims = vec![aim(kind, 0)];
        w.word_agent(0);
        assert_eq!(w.words.aim, line(said));
    }
    // None open: the line stays.
    w.brain.aims = vec![aim(2, 1)];
    w.word_agent(0);
    assert_eq!(w.words.aim, line("  USE VEHICLE   "));
}

#[test]
fn how_the_mission_ended() {
    // Done: said at once, and by the hand each pass after.
    let mut w = world();
    w.brain.aims = vec![aim(2, 0)];
    w.words.fresh = 0;
    w.mission_done();
    assert_eq!(w.words.aim, line("MISSION COMPLETE"));
    assert_eq!(w.words.last, line("  PRESS SPACE   "));
    assert_eq!(w.words.fresh, 0x10);
    (w.words.aim, w.words.last) = ([0; 16], [0; 16]);
    w.word_agent(0);
    assert_eq!(w.words.aim, line("MISSION COMPLETE"));
    assert_eq!(w.words.last, line("  PRESS SPACE   "));
    // Lost: the hand says so on its next pass; the last line is left.
    let mut w = world();
    w.brain.aims = vec![aim(2, 0)];
    w.words.fresh = 0;
    w.mission_failed();
    assert_eq!((w.words.aim, w.words.fresh), ([0; 16], 0x10));
    w.word_agent(0);
    assert_eq!(w.words.aim, line(" MISSION FAILED "));
    assert_eq!(w.words.last, [0; 16]);
}

#[test]
fn the_lines_take_turns() {
    let mut w = world();
    let (mut ui, _) = Ui::begin(&w);
    (w.words.agent, w.words.aim, w.words.last) = ([b'A'; 16], [b'M'; 16], [b'L'; 16]);
    ui.weapon_words = [b'W'; 16];
    // What is drawn when the blink's count is `count`: the first letter and
    // the set of letters.
    let shown = |w: &World, ui: &mut Ui, count: u8| {
        ui.blink = count;
        match ui.words(w) {
            Draw::Text {
                text,
                x: 0,
                y: 0xBE,
                set,
            } => (text[0], set),
            other => panic!("{other:?}"),
        }
    };
    // Sixteen passes the mission's line (in set 2, and set 1 by turns of
    // two passes), sixteen the agent's (set 0).
    assert_eq!(shown(&w, &mut ui, 0), (b'M', 2));
    assert_eq!(shown(&w, &mut ui, 1), (b'M', 2));
    assert_eq!(shown(&w, &mut ui, 2), (b'M', 1));
    assert_eq!(shown(&w, &mut ui, 0x0F), (b'M', 1));
    assert_eq!(shown(&w, &mut ui, 0x10), (b'A', 0));
    assert_eq!(shown(&w, &mut ui, 0x1F), (b'A', 0));
    assert_eq!(shown(&w, &mut ui, 0x20), (b'M', 2));
    assert_eq!(shown(&w, &mut ui, 0x30), (b'A', 0));
    assert_eq!(shown(&w, &mut ui, 0x40), (b'M', 2));
    // A weapon under the mouse: its name alone, in sets 1 and 0.
    ui.over_weapon = true;
    assert_eq!(shown(&w, &mut ui, 0x10), (b'W', 1));
    assert_eq!(shown(&w, &mut ui, 0x12), (b'W', 0));
    ui.over_weapon = false;
    // Done: the last line has the first of the mission's two turns.
    w.ending.flags |= bit::DONE;
    assert_eq!(shown(&w, &mut ui, 0x00), (b'L', 2));
    assert_eq!(shown(&w, &mut ui, 0x10), (b'A', 0));
    assert_eq!(shown(&w, &mut ui, 0x22), (b'M', 1));
    // Lost: the mission's line alone, whatever the mouse is on.
    w.ending.flags = bit::FAILED;
    ui.over_weapon = true;
    assert_eq!(shown(&w, &mut ui, 0x10), (b'M', 2));
    assert_eq!(shown(&w, &mut ui, 0x32), (b'M', 1));
}

#[test]
fn the_hand_says_what_the_selected_agent_does() {
    use crate::command::Input;
    let mut w = world();
    w.brain.aims = vec![aim(3, 0)];
    let (mut ui, _) = Ui::begin(&w);
    let on_map = Input {
        mouse: (384, 200),
        at: (0x5000, 0x5100, 0x100),
        ..Input::default()
    };
    // The first pass picks the first of the team (order 6) and gets no
    // further; the words come with the passes after.
    let (order, _) = w.command(&mut ui, &on_map);
    assert_eq!(order.code, 6);
    assert_eq!(w.words.agent, [0; 16]);
    w.order(0, order);
    ui.end_pass(&w);
    // (And the pass after that one, while the pick is still marked.)
    for _ in 0..2 {
        let (order, _) = w.command(&mut ui, &on_map);
        if order.code != 0 {
            w.order(0, order);
        }
        ui.end_pass(&w);
    }
    let s = w.players[0].selected as usize;
    w.things[s].state = 0x1C;
    w.command(&mut ui, &on_map);
    assert_eq!(w.words.agent, line("   OBSERVING    "));
    assert_eq!(w.words.aim, line("    PROTECT     "));
}
