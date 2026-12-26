//! Unit tests of the computer players' script handling; expectations are
//! worked out by hand from 0x16E40, 0x16FB0, 0x170E0, 0x172A0, 0x16550,
//! 0x16AB0, 0x17300, 0x34590 and 0x34820.

use crate::{
    minds::Mind,
    orders_tests::{gun, gun_at, man, person},
    script::Seat,
    testing::flat,
    thing::{flag, Body, Thing},
    World,
};

/// The human player's agents in people records 0..=3, player 1's in 8 and 9.
/// Weapon record k is `guns[k]` = (index into the people above, type, ammo),
/// each carrier's first weapon only.
fn world(guns: &[(usize, u8, i16)]) -> World {
    let mut things: Vec<Thing> = (0..4).map(|n| man(n, 0x0402)).collect();
    things.extend([man(8, 0x1402), man(9, 0x1402)]);
    // Passers-by in records 4..=7 (things 6..=9).
    things.extend((4..8).map(|n| man(n, 1)));
    for (k, &(who, kind, ammo)) in guns.iter().enumerate() {
        if let Body::Ped(p) = &mut things[who].body {
            p.weapon = gun_at(k);
        }
        things.push(gun(k, kind, ammo));
    }
    let mut w = flat(things);
    w.start = [2, 2, 1, 0, 0, 0, 3, 0];
    w.players[1].first = 8;
    w.brain.computer[1] = true;
    w.brain.squads[1] = (1, 0);
    for s in &mut w.brain.scripts {
        s[6] = 0x40;
    }
    for n in 0..2 {
        w.brain.minds[8 + n] = Mind::fresh(1, 3, person(8 + n));
    }
    w
}

/// Script record `n`: for a player, flags, type, code and three words.
fn script(w: &mut World, n: usize, player: u8, flags: u8, kind: u8, code: u8, words: [u16; 3]) {
    let r = &mut w.brain.scripts[n];
    *r = [0; 15];
    (r[5], r[6], r[7], r[8]) = (player, flags, kind, code);
    for (k, v) in words.into_iter().enumerate() {
        r[9 + 2 * k..11 + 2 * k].copy_from_slice(&v.to_le_bytes());
    }
}

/// The agent in people record 8 (thing 4) or 9 (thing 5).
const A: Seat = Seat {
    i: 4,
    player: 1,
    place: 0,
};
const B: Seat = Seat {
    i: 5,
    player: 1,
    place: 1,
};

#[test]
fn choosing_a_script_record() {
    let mut w = world(&[]);
    script(&mut w, 2, 0xFF, 0, 3, 0, [1, 0, 0]); // go for player 1: not for player 1's own
    script(&mut w, 3, 2, 0, 5, 0, [0; 3]); // for player 2
    script(&mut w, 4, 0xFF, 8, 5, 0, [0; 3]); // needs a type-0xC weapon
    script(&mut w, 5, 1, 0, 5, 0, [0; 3]); // suits, but someone is on it
    w.brain.scripts[5][4] = 1;
    script(&mut w, 6, 0xFF, 0, 7, 0, [9, 0, 0]); // suits, nobody on it
    script(&mut w, 7, 0xFF, 0, 5, 0, [0; 3]);
    w.brain.scripts[7][2] = 1; // linked away
    let mut a = w.brain.minds[8];
    w.choose_script(&mut a, &A).unwrap();
    // Record 6: taken up (type 7 puts its count in +6), counted, and now the
    // one the player's agents keep to.
    assert_eq!((a.script, a.state, a.objective), (6, 1, 9));
    assert_eq!((w.brain.scripts[6][4], w.brain.squads[1]), (1, (1, 6)));
    // The second agent takes the same, without looking.
    w.brain.scripts[6][6] = 0x40;
    let mut b = w.brain.minds[9];
    w.choose_script(&mut b, &B).unwrap();
    assert_eq!((b.script, w.brain.scripts[6][4]), (6, 2));
    // Not keeping together: nothing is free any more, so the first that suits.
    w.brain.squads[1] = (0, 0);
    let mut b = w.brain.minds[9];
    w.choose_script(&mut b, &B).unwrap();
    assert_eq!(
        (b.script, w.brain.scripts[5][4], w.brain.squads[1]),
        (5, 2, (0, 0))
    );
    // With a type-0xC weapon record 4 suits, and comes first.
    let mut w2 = world(&[(4, 0x0C, 199)]);
    script(&mut w2, 4, 0xFF, 8, 5, 0, [0; 3]);
    script(&mut w2, 6, 0xFF, 0, 7, 0, [9, 0, 0]);
    let mut a = w2.brain.minds[8];
    w2.choose_script(&mut a, &A).unwrap();
    assert_eq!(a.script, 4);
}

#[test]
fn nothing_to_choose() {
    // Record 0, with +6 = 0xFF, while any of people records 0..=3 is up.
    let mut w = world(&[]);
    let mut a = Mind {
        found: Some(5),
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.choose_script(&mut a, &A).unwrap();
    assert_eq!(
        (a.script, a.state, a.objective, a.found, a.ordered),
        (0, 1, 0xFF, None, 0)
    );
    assert_eq!(w.brain.scripts[0][6..9], [0x40, 0, 0]);
    // All four down: record 0 becomes "walk to (0, 0, 0)".
    for i in 0..4 {
        w.things[i].flags |= flag::DOWN;
    }
    let mut a = w.brain.minds[8];
    w.choose_script(&mut a, &A).unwrap();
    assert_eq!((a.script, a.objective), (0, 0));
    assert_eq!(w.brain.scripts[0][6..15], [0, 1, 3, 0, 0, 0, 0, 0, 0]);
}

/// Type 3: the weakest agent of the player in +9 — loaded weapons weighed
/// (type 2 = 1, type 4 = 7), times chest level + 1, doubled above 4 health —
/// then orders 0x14 (0xFF, 0x7F, 0x7F) and 4.
#[test]
fn going_for_the_weakest() {
    // Agent 0: type 2, health 8 -> 1 x 1 x 2 = 2. Agent 1: type 4, health 4 ->
    // 7. Agent 2: type 2 and chest level 1, health 4 -> 1 x 2 = 2 (not less
    // than agent 0's). Agent 3: a spent weapon -> 0, but down.
    let mut w = world(&[(0, 2, 12), (1, 4, 11), (2, 2, 12), (3, 2, 0)]);
    (w.ped_mut(1).health, w.ped_mut(2).health, w.ped_mut(2).mods) = (4, 4, 0x20);
    w.things[3].flags |= flag::DOWN;
    script(&mut w, 1, 0xFF, 0, 3, 0, [0, 0, 0]);
    let mut a = Mind {
        script: 1,
        objective: 0xFF,
        ..w.brain.minds[8]
    };
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!((a.objective, a.found, a.ordered), (0, Some(person(0)), 0));
    // Agent 0 with 4 health scores 1: still it.  With agent 3 up, agent 3.
    w.things[3].flags &= !flag::DOWN;
    a.found = None;
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(a.found, Some(person(3)));
    // Found: set off. (The order goes to the player's selected agent; the
    // pass has selected this one.)
    w.players[1].selected = 0;
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(
        (w.things[4].state, w.ped(4).after, w.ped(4).object),
        (4, 4, person(3))
    );
    assert_eq!(
        (w.ped(4).levels.map(|l| l.aim), a.ordered),
        ([0xFF, 0x7F, 0x7F], 1)
    );
    // On the way it looks along the line to it (`on_the_way_to_a_target`);
    // here the target is far out of reach, and the agent walking.
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(a.ordered, 1);
    // The thing is down: forget it, hands empty, levels back.
    w.things[3].flags |= flag::DOWN;
    w.ped_mut(4).in_hand = 77;
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!((a.found, a.ordered, w.ped(4).in_hand), (None, 0, 0));
    assert_eq!(w.ped(4).levels.map(|l| l.aim), [0x7F; 3]);
    // Standing on the very spot: a step aside instead (order 3, 128 along x).
    let mut w = world(&[]);
    let t = w.things[0];
    (w.things[4].x, w.things[4].y, w.things[4].z) = (t.x, t.y, t.z);
    let mut a = Mind {
        found: Some(person(0)),
        ..w.brain.minds[8]
    };
    script(&mut w, 1, 0xFF, 0, 8, 0, [person(0), 0, 0]);
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(
        (w.things[4].state, w.ped(4).target),
        (2, (t.x + 0x80, t.y, t.z))
    );
}

#[test]
fn carrying_out_the_other_types() {
    let mut w = world(&[(4, 2, 12), (5, 0x0C, 199)]);
    // Type 1: the order as written; the level orders get the agent's place.
    script(&mut w, 1, 0xFF, 0, 1, 3, [0x1234, 0x2345, 0x80]);
    script(&mut w, 2, 0xFF, 0, 1, 0x0D, [7, 0x44, 0]);
    let mut b = w.brain.minds[9];
    w.players[1].selected = 1;
    w.carry_out(&mut b, &B, 1).unwrap();
    assert_eq!(
        (w.things[5].state, w.ped(5).target, b.state),
        (2, (0x1234, 0x2345, 0x80), 2)
    );
    w.carry_out(&mut b, &B, 2).unwrap();
    assert_eq!((w.ped(5).levels[1].aim, w.brain.scripts[2][9]), (0x44, 1));
    // Order 9 into a vehicle that is down becomes a walk to where it is.
    script(&mut w, 3, 0xFF, 0, 1, 9, [person(2), 0, 0]);
    w.things[2].flags |= flag::DOWN;
    let t = w.things[2];
    w.carry_out(&mut b, &B, 3).unwrap();
    assert_eq!(
        (w.brain.scripts[3][8], w.ped(5).target),
        (3, (t.x, t.y, t.z))
    );
    // Type 2: order 0xA with the type-0xC weapon carried (agent B has one).
    script(&mut w, 4, 0xFF, 0, 2, 0, [0; 3]);
    w.things[5].state = 0;
    w.carry_out(&mut b, &B, 4).unwrap();
    assert_eq!((w.things[5].state, w.ped(5).in_hand), (0x0A, gun_at(1)));
    // Type 5: the keep-together flag. Type 6: blow up (state 4).
    script(&mut w, 5, 0xFF, 0, 5, 0, [0, 0, 0]);
    script(&mut w, 6, 0xFF, 0, 6, 0, [0; 3]);
    w.carry_out(&mut b, &B, 5).unwrap();
    w.carry_out(&mut b, &B, 6).unwrap();
    assert_eq!((w.brain.squads[1].0, b.state), (0, 4));
    // Type 7: +6 counts down (not above 100), and drops to 0 once the human
    // player's farthest agent is within 0xF00. Agent 3 is 0x500 away in x.
    script(&mut w, 7, 0xFF, 0, 7, 0, [9, 0, 0]);
    b.objective = 101;
    w.things[5].x = w.things[3].x + 0x1400;
    w.carry_out(&mut b, &B, 7).unwrap();
    assert_eq!(b.objective, 101);
    b.objective = 9;
    w.carry_out(&mut b, &B, 7).unwrap();
    assert_eq!(b.objective, 8);
    w.things[5].x = w.things[0].x + 0x0EFF;
    w.carry_out(&mut b, &B, 7).unwrap();
    assert_eq!(b.objective, 0);
}

#[test]
fn objectives() {
    let aim = |w: &mut World, n: usize, met: bool, kind: u16, ptr: u16, at: [u16; 3]| {
        let r = &mut w.brain.aims[n];
        r[0] = met as u8;
        for (k, v) in [kind, ptr, at[0], at[1], at[2]].into_iter().enumerate() {
            r[4 + 2 * k..6 + 2 * k].copy_from_slice(&v.to_le_bytes());
        }
    };
    // Met; fetch a weapon the agent carries (as good as met); walk to a place.
    let mut w = world(&[(4, 2, 12)]);
    aim(&mut w, 0, true, 2, person(0), [0; 3]);
    aim(&mut w, 1, false, 5, gun_at(0), [0; 3]);
    aim(&mut w, 2, false, 16, 0, [0x3080, 0x4080, 0x80]);
    script(&mut w, 1, 0xFF, 0, 4, 0, [0; 3]);
    let mut a = Mind {
        script: 1,
        found: Some(9),
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.players[1].selected = 0;
    w.take_up_next(&mut a, &A, 1).unwrap();
    assert_eq!((a.objective, a.found, a.ordered), (2, None, 0));
    // Kind 16: order 3 to the place, once.
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(
        (w.things[4].state, w.ped(4).target, a.ordered),
        (2, (0x3080, 0x4080, 0x80), 1)
    );
    assert_eq!(w.script_done(&mut a, &A, 1), Some(false));
    // There: the objective is met, there is no next one, the record is done
    // and (being the last of its chain) forgotten.
    (w.things[4].x, w.things[4].y, w.things[4].z) = (0x3080, 0x4080, 0x80);
    assert_eq!(w.script_done(&mut a, &A, 1), Some(true));
    assert_eq!(
        (a.script, a.state, a.objective, w.brain.scripts[1][6]),
        (0xFF, 0, 0, 0x10)
    );
    // A met fetch the agent does not carry is taken up again; kinds 1, 2, 5,
    // 14 and 15 put their pointer in `found`.
    aim(&mut w, 1, true, 5, gun_at(7), [0; 3]);
    let mut a = w.brain.minds[8];
    w.take_up_next(&mut a, &A, 1).unwrap();
    assert_eq!((a.objective, a.found), (1, Some(gun_at(7))));
    // Fetching: levels up and order 5.
    w.carry_out(&mut a, &A, 1).unwrap();
    assert_eq!(
        (w.things[4].state, w.ped(4).object, a.ordered),
        (5, gun_at(7), 1)
    );
    // All eight passed over: the "ninth record" is the start-up bytes — kind
    // from bytes 4 and 5, pointer from bytes 6 and 7.
    for n in 0..8 {
        aim(&mut w, n, true, 2, 0, [0; 3]);
    }
    w.start = [2, 2, 1, 0, 1, 0, 0x34, 0x12];
    w.take_up_next(&mut a, &A, 1).unwrap();
    assert_eq!((a.objective, a.found), (8, Some(0x1234)));
    // And being "met" there moves on to the record after it, which begins
    // 6 bytes into script record 0: its kind word is bytes 10 and 11 there.
    script(&mut w, 1, 0xFF, 0, 4, 0, [0; 3]);
    w.brain.scripts[1][0] = 2;
    a.found = None;
    w.start[4] = 2; // kind 2: met when nothing is left in `found`
    w.brain.scripts[0][10] = 0;
    assert_eq!((w.script_done(&mut a, &A, 1), a.objective), (Some(true), 8));
}

#[test]
fn when_a_record_is_done() {
    let mut w = world(&[]);
    let mut a = w.brain.minds[8];
    // Order 3: when the agent stands. Order 9: when it is in that vehicle.
    // The level orders, 0xB, 0x14, 0x19: at once. Type 6: never.
    script(&mut w, 1, 0xFF, 0, 1, 3, [0; 3]);
    w.brain.scripts[1][0] = 2; // goes on to record 2
    w.things[4].state = 3;
    assert_eq!(w.script_done(&mut a, &A, 1), Some(false));
    w.things[4].state = 0;
    assert_eq!((w.script_done(&mut a, &A, 1), a.script), (Some(true), 0xFF));
    script(&mut w, 2, 0xFF, 0, 1, 9, [0x5C02, 0, 0]);
    w.brain.scripts[2][0] = 3;
    assert_eq!(w.script_done(&mut a, &A, 2), Some(false));
    w.ped_mut(4).vehicle = 0x5C02;
    assert_eq!(w.script_done(&mut a, &A, 2), Some(true));
    for (kind, code, done) in [
        (1, 0x0C, true),
        (1, 0x14, true),
        (1, 8, false),
        (2, 0, true),
        (6, 0, false),
    ] {
        script(&mut w, 3, 0xFF, 0, kind, code, [0; 3]);
        w.brain.scripts[3][0] = 4;
        assert_eq!(w.script_done(&mut a, &A, 3), Some(done), "{kind} {code}");
    }
    // Type 3: nobody of player +6 (its eight records by number) is up.
    script(&mut w, 3, 0xFF, 0, 3, 0, [0; 3]);
    a.objective = 0;
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    for i in (0..4).chain(6..9) {
        w.things[i].flags |= flag::DOWN;
    }
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    w.things[9].flags |= flag::DOWN;
    assert_eq!(w.script_done(&mut a, &A, 3), Some(true));
    // Records not in use count as nobody: player 1 has only 8 and 9, both up.
    a.objective = 1;
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    // A player number past the people table: the original reads on.
    a.objective = 32;
    assert_eq!(w.script_done(&mut a, &A, 3), None);
    // Types 7 and 8: the count is 0; nothing is left in `found`.
    script(&mut w, 3, 0xFF, 0, 7, 0, [0; 3]);
    (a.objective, a.found) = (1, Some(2));
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    w.brain.scripts[3][7] = 8;
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    (a.objective, a.found) = (0, None);
    assert_eq!(w.script_done(&mut a, &A, 3), Some(true));
    w.brain.scripts[3][7] = 7;
    assert_eq!(w.script_done(&mut a, &A, 3), Some(true));
    // Type 9: the person follows the agent — forget it, hands empty.
    w.brain.scripts[3][7] = 9;
    (a.found, w.ped_mut(4).in_hand, w.players[1].selected) = (Some(person(1)), 5, 0);
    assert_eq!(w.script_done(&mut a, &A, 3), Some(false));
    w.ped_mut(1).leader = person(8);
    assert_eq!(
        (w.script_done(&mut a, &A, 3), a.found, w.ped(4).in_hand),
        (Some(true), None, 0)
    );
    // Type 10: the thing is down.
    w.brain.scripts[3][7] = 10;
    a.found = Some(person(1));
    assert_eq!(w.script_done(&mut a, &A, 3), Some(true));
}

/// The end of a chain: every record from the one the links at +2 lead to,
/// along the words at +0, is marked done; the agent starts over; the
/// player's agents are free to choose again.
#[test]
fn the_end_of_a_chain() {
    let mut w = world(&[]);
    script(&mut w, 1, 0xFF, 0, 2, 0, [0; 3]);
    script(&mut w, 5, 0xFF, 0, 2, 0, [0; 3]);
    script(&mut w, 6, 0xFF, 0, 2, 0, [0; 3]);
    w.brain.scripts[1][2] = 5; // linked to 5,
    w.brain.scripts[5][0] = 6; // which goes on to 6
    w.brain.squads[1] = (1, 1);
    let mut a = Mind {
        script: 1,
        hit: 1,
        state: 2,
        ordered: 1,
        objective: 3,
        target: 9,
        found: Some(4),
        ..w.brain.minds[8]
    };
    assert_eq!(w.script_done(&mut a, &A, 1), Some(true));
    assert_eq!(
        (
            a.script,
            a.hit,
            a.state,
            a.ordered,
            a.objective,
            a.target,
            a.found
        ),
        (0xFF, 0, 0, 0, 0, 0, None)
    );
    let flags: Vec<u8> = [1, 5, 6].iter().map(|&n| w.brain.scripts[n][6]).collect();
    assert_eq!((flags, w.brain.squads[1]), (vec![0, 0x10, 0x10], (1, 0)));
}

/// Three steps of the routine on a "walk there" record: choose it (state 0),
/// give the order (1), and wait for the agent to stand again (2) — wherever
/// it stands; then the next record of the chain.
#[test]
fn a_script_through_the_pass() {
    let mut w = world(&[(4, 4, 11), (5, 4, 11)]);
    script(&mut w, 1, 0xFF, 0, 1, 3, [0x5080, 0x4080, 0x80]);
    w.brain.scripts[1][0] = 2;
    script(&mut w, 2, 0xFF, 0, 6, 0, [0; 3]);
    w.think();
    assert_eq!((w.brain.minds[8].state, w.brain.minds[9].state), (1, 1));
    assert_eq!((w.brain.scripts[1][4], w.brain.squads[1]), (2, (1, 1)));
    w.think();
    assert_eq!(
        (w.things[4].state, w.things[5].state, w.brain.minds[8].state),
        (2, 2, 2)
    );
    // Standing: done, on to record 2 — type 6, which blows it up at the
    // step after (state 4).
    w.things[4].state = 0;
    w.think();
    assert_eq!((w.brain.minds[8].script, w.brain.minds[8].state), (2, 4));
    assert_eq!(w.minds_stopped().len(), 0);
}

/// A row along x at y = 0x4080: `people` are (record, kind, x); the agent the
/// tests look from is record 8 (kind 0x1402, thing 0) at 0x4880, with a
/// type-2 weapon — reach 1280, so it looks 1152 far, nine steps of 128.
/// `extra` things (statics, vehicles) come after the people.
fn row(people: &[(usize, u16, i16)], extra: Vec<Thing>) -> World {
    let mut things = vec![man(8, 0x1402)];
    for &(n, kind, x) in people {
        things.push(Thing { x, ..man(n, kind) });
    }
    if let Body::Ped(p) = &mut things[0].body {
        p.weapon = gun_at(0);
    }
    things.extend(extra);
    things.push(gun(0, 2, 12));
    let mut w = flat(things);
    w.players[1].first = 8;
    w.brain.minds[8] = Mind::fresh(1, 0x7F, person(8));
    w
}
const ME: Seat = Seat {
    i: 0,
    player: 1,
    place: 0,
};

fn post(kind: u8, n: usize, x: i16) -> Thing {
    use crate::thing::Prop;
    let body = Body::Static(Prop {
        event: 0,
        base_anim: 0,
        health: 10,
        attacker: 0,
    });
    Thing {
        state: kind,
        ..crate::testing::thing(syn_formats::game::Table::Statics, n, (x, 0x4080), body)
    }
}

/// A vehicle at 0x4580 in the row.
fn van(driver: u16) -> Thing {
    Thing {
        y: 0x4080,
        ..crate::testing::car(0, 0x45, 0, driver)
    }
}

#[test]
fn the_first_thing_in_a_box() {
    // The box is 128 wide (64 each way); a person's is 32 each way: they
    // touch up to 96 apart, and from 256 below the person's feet to its feet.
    let w = row(&[(0, 0x0402, 0x4580)], vec![]);
    let find = |w: &World, x: i16, z: i16| w.first_in_box(0, (x, 0x4080, z), (0x80, 0x80, 0x100));
    assert_eq!(find(&w, 0x4580 + 96, 128), Some(1));
    assert_eq!(find(&w, 0x4580 + 97, 128), None);
    assert_eq!(
        (find(&w, 0x4580, 128 + 256), find(&w, 0x4580, 128 + 257)),
        (Some(1), None)
    );
    assert_eq!(
        (find(&w, 0x4580, 128 - 256), find(&w, 0x4580, 128 - 257)),
        (Some(1), None)
    );
    // Never the one who asks; nobody down or inside something.
    assert_eq!(find(&w, 0x4880, 128), None);
    for bit in [flag::DOWN, flag::OUT] {
        let mut w = row(&[(0, 0x0402, 0x4580)], vec![]);
        w.things[1].flags |= bit;
        assert_eq!(find(&w, 0x4580, 128), None);
    }
    // An agent does not find its own player's records (9 is one of them);
    // a guard does not find guards; nobody finds its own follower.
    let w = row(&[(9, 0x1402, 0x4580)], vec![]);
    assert_eq!(find(&w, 0x4580, 128), None);
    let mut w = row(&[(20, 8, 0x4580)], vec![]);
    assert_eq!(find(&w, 0x4580, 128), Some(1));
    w.ped_mut(0).kind = 4;
    assert_eq!(find(&w, 0x4580, 128), None);
    w.ped_mut(0).kind = 1;
    w.ped_mut(1).leader = person(8);
    assert_eq!(find(&w, 0x4580, 128), None);
    // Statics by kind: kind 1 reaches 64 each way, 0xB 32 but 0x190 up, 0xC
    // 128; kind 2 is not there at all. Vehicles 128, unless the asker drives.
    for (kind, reach, top) in [
        (1, 64 + 64, 0x100),
        (0x0B, 64 + 32, 0x190),
        (0x0C, 64 + 128, 0x180),
        (0x16, 64 + 64, 0x170),
        (0x26, 64 + 128, 0x100),
    ] {
        let w = row(&[], vec![post(kind, 0, 0x4580)]);
        assert_eq!(
            (
                find(&w, 0x4580 + reach, 128),
                find(&w, 0x4580 + reach + 1, 128)
            ),
            (Some(1), None),
            "{kind}"
        );
        assert_eq!(
            (find(&w, 0x4580, 128 + top), find(&w, 0x4580, 129 + top)),
            (Some(1), None),
            "{kind}"
        );
    }
    let w = row(&[], vec![post(2, 0, 0x4580)]);
    assert_eq!(find(&w, 0x4580, 128), None);
    let mut w = row(&[], vec![van(0)]);
    assert_eq!(find(&w, 0x4580 + 192, 128), Some(1));
    if let Body::Car(c) = &mut w.things[1].body {
        c.driver = person(8);
    }
    assert_eq!(find(&w, 0x4580, 128), None);
    // Columns of tiles are gone through from low x: of two people in the
    // box, the one in the lower column is found.
    let w = row(&[(0, 0x0402, 0x4610), (1, 0x0402, 0x45F0)], vec![]);
    assert_eq!(find(&w, 0x4600, 128), Some(2));
}

#[test]
fn looking_along_the_line() {
    // The target 768 away along -x: met on the sixth step.
    let w = row(&[(0, 0x0402, 0x4580)], vec![]);
    assert_eq!(w.look(0, person(0), 1152), Some(Some(person(0))));
    // Not nearer than the range: nobody. Nearer, but the steps (range / 128,
    // rounded down) end before the boxes touch — the sixth step is 128 short,
    // the seventh on the spot: nobody either.
    assert_eq!(w.look(0, person(0), 768), Some(None));
    assert_eq!(w.look(0, person(0), 895), Some(None));
    assert_eq!(w.look(0, person(0), 896), Some(Some(person(0))));
    // A range under one step looks nowhere; one step looks where the agent stands.
    let w = row(&[(0, 0x0402, 0x4860)], vec![]);
    assert_eq!(
        (w.look(0, person(0), 127), w.look(0, person(0), 128)),
        (Some(None), Some(Some(person(0))))
    );
    // Someone else on the way is seen instead; a static on the way hides it.
    let w = row(&[(0, 0x0402, 0x4580), (40, 1, 0x4700)], vec![]);
    assert_eq!(w.look(0, person(0), 1152), Some(Some(person(40))));
    let w = row(&[(0, 0x0402, 0x4580)], vec![post(1, 0, 0x4700)]);
    assert_eq!(w.look(0, person(0), 1152), Some(None));
    // Not one of the agent's own player's records, nor anyone in state 0x17.
    let w = row(&[(9, 0x0002, 0x4580)], vec![]);
    assert_eq!(w.look(0, person(9), 1152), Some(None));
    let mut w = row(&[(0, 0x0402, 0x4580)], vec![]);
    w.things[1].state = 0x17;
    assert_eq!(w.look(0, person(0), 1152), Some(None));
    // Someone inside a vehicle is seen when the vehicle is.
    let mut w = row(&[(0, 0x0402, 0x4580)], vec![van(person(0))]);
    w.things[1].flags |= flag::OUT;
    w.ped_mut(1).vehicle = w.things[2].ptr;
    assert_eq!(w.look(0, person(0), 1152), Some(Some(person(0))));
    // A target that is no record: the routine cannot go on.
    assert_eq!(w.look(0, 0x7777, 1152), None);
}

#[test]
fn whom_an_agent_may_attack() {
    let w = row(
        &[
            (0, 0x0402, 0x4580),
            (16, 0x1402, 0x4480),
            (9, 0x1402, 0x4380),
            (40, 1, 0x4280),
            (41, 8, 0x4180),
            (42, 4, 0x4080),
            (43, 0x10, 0x3F80),
            (44, 0x20, 0x3E80),
        ],
        vec![],
    );
    let may = |mask: u8| -> Vec<bool> {
        let m = Mind {
            foes: mask,
            ..w.brain.minds[8]
        };
        [0, 16, 9, 40, 41, 42, 43, 44]
            .iter()
            .map(|&n| w.may_attack(&m, &ME, person(n)).unwrap())
            .collect()
    };
    //            human  other  own    kind 1 kind 8 kind 4 0x10   none of them
    assert_eq!(
        may(0x00),
        [false, false, false, false, false, false, false, true]
    );
    assert_eq!(
        may(0x02),
        [true, false, false, false, false, false, false, true]
    );
    assert_eq!(
        may(0x04),
        [false, true, false, false, false, false, false, true]
    );
    assert_eq!(
        may(0x10),
        [false, false, false, true, false, false, false, true]
    );
    assert_eq!(
        may(0x20),
        [false, false, false, false, true, false, false, true]
    );
    assert_eq!(
        may(0x01),
        [false, false, false, false, false, true, false, true]
    );
    assert_eq!(
        may(0x40),
        [false, false, false, false, false, false, true, true]
    );
}

#[test]
fn after_whoever_hit_it() {
    let fresh = |x: i16| {
        let mut w = row(&[(0, 0x0402, x)], vec![]);
        w.brain.minds[8].target = person(0);
        w
    };
    // State 6: one look — seen → 0xA, not → 9.
    for (x, then) in [(0x4580, 0x0A), (0x4080, 9)] {
        let mut w = fresh(x);
        let mut m = Mind {
            state: 6,
            ..w.brain.minds[8]
        };
        w.fight(&mut m, &ME).unwrap();
        assert_eq!(m.state, then);
    }
    // State 9, out of sight: levels up and after them (order 4), once.
    let mut w = fresh(0x4080);
    let mut m = Mind {
        state: 9,
        ..w.brain.minds[8]
    };
    w.fight(&mut m, &ME).unwrap();
    assert_eq!(
        (w.things[0].state, w.ped(0).object, m.ordered),
        (4, person(0), 1)
    );
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0xFF, 0x7F, 0x7F]);
    w.things[0].state = 0;
    w.fight(&mut m, &ME).unwrap();
    assert_eq!(w.things[0].state, 0);
    // In sight: first weapon in hand, levels (0x7F, 0x7F, 0xFF), shoot (people
    // state 0x2B).
    let mut w = fresh(0x4580);
    let mut m = Mind {
        state: 9,
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.fight(&mut m, &ME).unwrap();
    assert_eq!(
        (w.things[0].state, w.ped(0).in_hand, m.ordered),
        (0x2B, gun_at(0), 0)
    );
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0x7F, 0x7F, 0xFF]);
    // Someone it may not attack: given up — back to the state in +4 (8 for 2).
    let mut m = Mind {
        state: 9,
        foes: 0,
        resume: 2,
        hit: 1,
        ..w.brain.minds[8]
    };
    w.ped_mut(0).in_hand = 0x55;
    w.fight(&mut m, &ME).unwrap();
    assert_eq!((m.state, m.target, m.hit, w.ped(0).in_hand), (8, 0, 0, 0));
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0x7F; 3]);
    // State 0xA: out of sight → 9; the target down → given up.
    let mut w = fresh(0x4080);
    let mut m = Mind {
        state: 0x0A,
        ..w.brain.minds[8]
    };
    w.fight(&mut m, &ME).unwrap();
    assert_eq!(m.state, 9);
    w.things[1].flags |= flag::DOWN;
    let mut m = Mind {
        state: 0x0A,
        resume: 3,
        ..w.brain.minds[8]
    };
    w.fight(&mut m, &ME).unwrap();
    assert_eq!((m.state, m.target), (3, 0));
    // Someone else in the way (kind 1) is shot at instead if the mask allows
    // (bit 4); if not, nothing happens.
    for (mask, then) in [(0x12, 0x2B), (0x02, 0)] {
        let mut w = row(&[(0, 0x0402, 0x4580), (40, 1, 0x4700)], vec![]);
        let mut m = Mind {
            state: 0x0A,
            foes: mask,
            target: person(0),
            ..w.brain.minds[8]
        };
        w.fight(&mut m, &ME).unwrap();
        assert_eq!((w.things[0].state, m.state), (then, 0x0A));
    }
}

#[test]
fn on_the_way_to_a_target() {
    // In sight: attack, and the levels end at (0xFF, 0x7F, 0x7F) again.
    let mut w = row(&[(0, 0x0402, 0x4580)], vec![]);
    script(&mut w, 1, 0xFF, 0, 8, 0, [person(0), 0, 0]);
    let mut m = Mind {
        found: Some(person(0)),
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!(
        (w.things[0].state, w.ped(0).in_hand, m.ordered),
        (0x2B, gun_at(0), 1)
    );
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0xFF, 0x7F, 0x7F]);
    // Out of sight and standing: set off again at the next step.
    let mut w = row(&[(0, 0x0402, 0x4080)], vec![]);
    script(&mut w, 1, 0xFF, 0, 8, 0, [person(0), 0, 0]);
    let mut m = Mind {
        found: Some(person(0)),
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.things[0].state = 3;
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!(m.ordered, 1);
    w.things[0].state = 0;
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!(m.ordered, 0);
    // Type 9 looks only 0x100 far, and takes the last weapon carried in hand
    // when there is none of type 1.
    let mut w = row(&[(0, 0x0402, 0x4780)], vec![]);
    script(&mut w, 1, 0xFF, 0, 9, 0, [person(0), 0, 0]);
    let mut m = Mind {
        found: Some(person(0)),
        ordered: 1,
        ..w.brain.minds[8]
    };
    w.things[0].state = 3;
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!((w.things[0].state, w.ped(0).in_hand), (3, 0));
    w.things[1].x = 0x4801;
    let mut w2 = row(&[(0, 0x0402, 0x4801)], vec![]);
    script(&mut w2, 1, 0xFF, 0, 9, 0, [person(0), 0, 0]);
    w2.things[0].state = 3;
    w2.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!(
        (w2.things[0].state, w2.ped(0).in_hand, m.ordered),
        (3, gun_at(0), 1)
    );
    // Type 10: shoot the thing as soon as the line to it is clear.
    let mut w = row(&[], vec![post(0x0C, 0, 0x4580)]);
    let target = w.things[1].ptr;
    script(&mut w, 1, 0xFF, 0, 10, 0, [target, 0, 0]);
    let mut m = Mind {
        found: Some(target),
        ..w.brain.minds[8]
    };
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!(
        (w.things[0].state, w.ped(0).object, m.ordered),
        (4, target, 1)
    );
    w.carry_out(&mut m, &ME, 1).unwrap();
    assert_eq!((w.things[0].state, w.ped(0).in_hand), (0x2B, gun_at(0)));
}
