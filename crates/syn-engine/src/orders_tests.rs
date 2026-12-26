//! Unit tests of the order routine; expectations are worked out by hand from
//! 0x25A10, 0x258F0, 0x3A390 and 0x3A5C0.

use crate::{
    orders::{Order, Outcome, Player},
    testing::{car, flat, ped, thing},
    thing::{flag, Body, Status, Thing, Weapon, Why},
    World,
};
use syn_formats::game::Table;

/// People state 0x2B.
const FIRING: u8 = 0x2B;

pub(crate) const fn person(n: usize) -> u16 {
    (2 + 92 * n) as u16
}
pub(crate) const fn gun_at(n: usize) -> u16 {
    (38242 + 36 * n) as u16
}

/// People record `n` of kind `kind`, with its real pointer, at (x, 0x4080).
pub(crate) fn man(n: usize, kind: u16) -> Thing {
    let mut t = Thing {
        ptr: person(n),
        ..ped(n, (0x4080 + 0x100 * n as i16, 0x4080))
    };
    if let Body::Ped(p) = &mut t.body {
        p.kind = kind;
    }
    t
}

/// Weapon record `n` of a type, with its ammunition.
pub(crate) fn gun(n: usize, kind: u8, ammo: i16) -> Thing {
    let body = Body::Weapon(Weapon {
        event: 0,
        attacker: 0,
        owner: 0,
        ammo,
        holder: 0,
        beat: 0,
        status: Status::Ok,
        next: 0,
    });
    Thing {
        state: kind,
        ptr: gun_at(n),
        flags: flag::OUT,
        ..thing(Table::Weapons, n, (0x2080, 0x2080), body)
    }
}

/// Four agents of the human player in records 0..=3, a passer-by in 4, and
/// someone in 5 whose leader is agent 0. `guns[k]` = (carrier, type, ammo)
/// becomes weapon record k; each carrier's weapons are chained in that order.
pub(crate) fn squad(guns: &[(usize, u8, i16)]) -> World {
    let mut people: Vec<Thing> = (0..4).map(|n| man(n, 0x0402)).collect();
    people.push(man(4, 1));
    people.push(man(5, 1));
    if let Body::Ped(p) = &mut people[5].body {
        p.leader = person(0);
    }
    let mut weapons: Vec<Thing> = Vec::new();
    for (k, &(who, kind, ammo)) in guns.iter().enumerate() {
        let before = guns[..k].iter().rposition(|g| g.0 == who);
        match before {
            Some(b) => {
                if let Body::Weapon(w) = &mut weapons[b].body {
                    w.next = gun_at(k);
                }
            }
            None => {
                if let Body::Ped(p) = &mut people[who].body {
                    p.weapon = gun_at(k);
                }
            }
        }
        weapons.push(gun(k, kind, ammo));
    }
    people.extend(weapons);
    let mut w = flat(people);
    w.players[0] = Player {
        first: 0,
        selected: 0,
    };
    w
}

fn order(code: u8, a: u16, b: u16, c: u16) -> Order {
    Order { code, a, b, c }
}

#[test]
fn walk_order_and_who_may_take_one() {
    let mut w = squad(&[]);
    assert_eq!(w.order(0, order(3, 0x1234, 0x2345, 0x80)), Outcome::Done);
    assert_eq!((w.things[0].state, w.ped(0).after), (2, 2));
    assert_eq!(w.ped(0).target, (0x1234, 0x2345, 0x80));
    assert_eq!(w.things[1].state, 0);
    // Select agent 2 (order 6), then the same.
    w.order(0, order(6, 2, 0, 0));
    assert_eq!(w.players[0].selected, 2);
    w.order(0, order(3, 0x1111, 0x2222, 0));
    assert_eq!(
        (w.things[2].state, w.ped(2).target),
        (2, (0x1111, 0x2222, 0))
    );
    // Someone being hit (0x11) keeps the state; what comes after (+0x58) and
    // the target are set all the same.
    w.things[2].state = 0x11;
    w.order(0, order(3, 0x3333, 0x4444, 0));
    assert_eq!((w.things[2].state, w.ped(2).after), (0x11, 2));
    assert_eq!(w.ped(2).target, (0x3333, 0x4444, 0));
    // So does someone with a leader, even standing.
    w.things[2].state = 0;
    w.ped_mut(2).leader = person(0);
    w.order(0, order(3, 1, 1, 0));
    assert_eq!(w.things[2].state, 0);
    // An order for another player's agents: player 1 starts at record 8, where
    // nobody is in this world; nothing changes.
    let before: Vec<u8> = w.things.iter().map(|t| t.state).collect();
    w.order(1, order(3, 9, 9, 9));
    assert_eq!(before, w.things.iter().map(|t| t.state).collect::<Vec<_>>());
}

/// States 0x24, 0x28, 0x29 and 0x2A leave 0x258F0 without a result: the
/// answer is what the caller had in ax, which for a single agent is 92 x its
/// record number — 0 only for record 0.
#[test]
fn the_unset_result_of_the_may_take_orders_routine() {
    for state in [0x24, 0x28, 0x29, 0x2A] {
        let mut w = squad(&[]);
        (w.things[0].state, w.things[1].state) = (state, state);
        w.order(0, order(3, 1, 1, 1));
        w.order(0, order(6, 1, 0, 0));
        w.order(0, order(3, 1, 1, 1));
        assert_eq!((w.things[0].state, w.things[1].state), (state, 2));
        // In the group walk (0x23) ax is the record number: the same answers.
        let mut w = squad(&[]);
        (w.things[0].state, w.things[1].state) = (state, state);
        w.order(0, order(0x23, 1, 1, 1));
        assert_eq!((w.things[0].state, w.things[1].state), (state, 2));
        // In the group go-to (0x24) it is the low word of the address the loop
        // ends at, 0x88110 + 4 x 92: never 0, so record 0 goes too.
        let mut w = squad(&[]);
        w.things[0].state = state;
        w.order(0, order(0x24, person(4), 0, 0));
        assert_eq!((w.things[0].state, w.ped(0).object), (4, person(4)));
    }
    // Any other state has a set answer.
    let mut w = squad(&[]);
    w.things[1].state = 0x1D;
    w.order(0, order(0x23, 1, 1, 1));
    assert_eq!(w.things[1].state, 0x1D);
}

#[test]
fn group_walks_stand_two_by_two() {
    let mut w = squad(&[]);
    // The passer-by in record 4 is beyond the four records; make agent 3 not
    // of the group (no bit 10) to see it left alone.
    w.ped_mut(3).kind = 2;
    w.order(0, order(0x23, 0x2345, 0x4567, 0x80));
    let targets: Vec<_> = (0..4).map(|i| w.ped(i).target).collect();
    assert_eq!(
        targets,
        [
            (0x2340, 0x4540, 0x80),
            (0x2340, 0x45C0, 0x80),
            (0x23C0, 0x4540, 0x80),
            (0, 0, 0)
        ]
    );
    assert_eq!(
        (w.things[2].state, w.things[3].state, w.things[4].state),
        (2, 0, 0)
    );
    // 0x3A: the same square opened by 512 each way.
    w.ped_mut(3).kind = 0x0402;
    w.order(0, order(0x3A, 0x2345, 0x4567, 0x80));
    let targets: Vec<_> = (0..4).map(|i| w.ped(i).target).collect();
    assert_eq!(
        targets,
        [
            (0x2140, 0x4340, 0x80),
            (0x2140, 0x47C0, 0x80),
            (0x25C0, 0x4340, 0x80),
            (0x25C0, 0x47C0, 0x80)
        ]
    );
}

#[test]
fn going_to_things() {
    // 4: state 4, then 4. 9: state 5, then 6 (get in). 5: state 5, then 9
    // (pick up) while fewer than eight weapons are carried.
    let eight: Vec<_> = (0..8).map(|_| (1, 2, 12)).collect();
    let mut w = squad(&eight);
    w.order(0, order(4, person(4), 0, 0));
    assert_eq!(
        (w.things[0].state, w.ped(0).after, w.ped(0).object),
        (4, 4, person(4))
    );
    w.order(0, order(9, 0x5C02, 0, 0));
    assert_eq!(
        (w.things[0].state, w.ped(0).after, w.ped(0).object),
        (5, 6, 0x5C02)
    );
    w.order(0, order(5, gun_at(9), 0, 0));
    assert_eq!(
        (w.things[0].state, w.ped(0).after, w.ped(0).object),
        (5, 9, gun_at(9))
    );
    // Agent 1 carries eight: what comes after is the state it is in — 5 if
    // it took the order, its old state if it could not.
    w.order(0, order(6, 1, 0, 0));
    w.order(0, order(5, gun_at(9), 0, 0));
    assert_eq!((w.things[1].state, w.ped(1).after), (5, 5));
    w.things[1].state = 0x11;
    w.order(0, order(5, gun_at(9), 0, 0));
    assert_eq!((w.things[1].state, w.ped(1).after), (0x11, 0x11));
    // The group forms: everyone of the group.
    w.order(0, order(0x29, 0x5C02, 0, 0));
    assert_eq!(
        (w.things[2].state, w.ped(2).after, w.ped(3).object),
        (5, 6, 0x5C02)
    );
    assert_eq!(w.things[4].state, 0);
}

#[test]
fn choosing_a_weapon() {
    // Agent 0: types 2 (12 rounds), 5 (10), 6 (spent), 9 (6). Ranks 4, 7, 8, 5.
    let mut w = squad(&[
        (0, 2, 12),
        (0, 5, 10),
        (0, 6, -1),
        (0, 9, 6),
        (1, 4, 3),
        (1, 9, 3),
    ]);
    assert_eq!(w.pick_weapon(0, 0, None), Ok(gun_at(1)));
    // At 0x800 type 5 (reach 0x700) is out; type 9 reaches 0x1800.
    assert_eq!(w.pick_weapon(0, 0x800, None), Ok(gun_at(3)));
    // Beyond everything: what is in hand, unless that is spent.
    assert_eq!(w.pick_weapon(0, 0x2000, None), Ok(0));
    w.ped_mut(0).in_hand = gun_at(0);
    assert_eq!(w.pick_weapon(0, 0x2000, None), Ok(gun_at(0)));
    w.ped_mut(0).in_hand = gun_at(2);
    assert_eq!(w.pick_weapon(0, 0x2000, None), Ok(0));
    // A wanted type wins over rank, if loaded; a spent one does not count.
    assert_eq!(w.pick_weapon(0, 0, Some(2)), Ok(gun_at(0)));
    assert_eq!(w.pick_weapon(0, 0, Some(6)), Ok(gun_at(1)));
    // Agent 1: types 4 and 9 rank the same (5); the later in the chain is taken.
    assert_eq!(w.pick_weapon(1, 0, None), Ok(gun_at(5)));
    // Types 0x11..=0x13 count as wanted only with a tenth of a full load (199 -> 19).
    let w = squad(&[(0, 0x11, 18), (1, 0x11, 19), (2, 0x0B, -5)]);
    assert_eq!(w.pick_weapon(0, 0, Some(0x11)), Ok(0));
    assert_eq!(w.pick_weapon(1, 0, Some(0x11)), Ok(gun_at(1)));
    // Types 1, 0xB, 0xD..=0xF count whatever they hold.
    assert_eq!(w.pick_weapon(2, 0, Some(0x0B)), Ok(gun_at(2)));
    // A chain that leaves the weapons cannot be followed.
    let mut w = squad(&[(0, 2, 12)]);
    w.ped_mut(0).weapon = person(4);
    assert_eq!(w.pick_weapon(0, 0, None), Err(Why::Object(person(4))));
}

#[test]
fn weapon_orders() {
    // Agent 0: pistol, shotgun. Agent 1: spent pistol, pistol. Agent 3: shotgun.
    let mut w = squad(&[(0, 2, 12), (0, 4, 11), (1, 2, -1), (1, 2, 5), (3, 4, 11)]);
    for i in 0..4 {
        w.ped_mut(i).firing = 9;
    }
    // 7: in hand, and the firing count cleared.
    w.order(0, order(7, gun_at(0), 0, 0));
    assert_eq!(
        (w.ped(0).in_hand, w.ped(0).firing, w.ped(1).firing),
        (gun_at(0), 0, 9)
    );
    // 0x27: the others take one of the same type (4) if they carry one.
    // Agent 1 has none (its best, the loaded pistol, is of another type):
    // nothing in hand changes. Agent 3 takes its shotgun.
    w.ped_mut(1).in_hand = gun_at(2);
    w.order(0, order(0x27, gun_at(1), 0, 0));
    let hands: Vec<_> = (0..4)
        .map(|i| (w.ped(i).in_hand, w.ped(i).firing))
        .collect();
    assert_eq!(
        hands,
        [(gun_at(1), 0), (gun_at(2), 0), (0, 0), (gun_at(4), 0)]
    );
    // 0x36: whoever holds a spent weapon changes it for a loaded one of its type.
    w.order(0, order(0x36, 0, 0, 0));
    let hands: Vec<_> = (0..4).map(|i| w.ped(i).in_hand).collect();
    assert_eq!(hands, [gun_at(1), gun_at(3), 0, gun_at(4)]);
    // 0x16: a weapon of the type asked for (selected agent, not while BUSY).
    w.order(0, order(0x16, 2, 0, 0));
    assert_eq!(w.ped(0).in_hand, gun_at(0));
    w.things[0].flags |= flag::BUSY;
    w.order(0, order(0x16, 4, 0, 0));
    assert_eq!(w.ped(0).in_hand, gun_at(0));
    // 0xB and 0x2B: nothing in hand.
    w.order(0, order(0x0B, 0, 0, 0));
    assert_eq!((w.ped(0).in_hand, w.ped(3).in_hand), (0, gun_at(4)));
    w.order(0, order(0x2B, 0, 0, 0));
    assert_eq!(w.ped(3).in_hand, 0);
    // 0x11: the best weapon, and all three levels to the top.
    w.ped_mut(0).levels[1].aim = 3;
    w.order(0, order(0x11, 0, 0, 0));
    assert_eq!(w.ped(0).in_hand, gun_at(1));
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0xFF; 3]);
}

#[test]
fn shooting_orders() {
    let guns = [(0, 2, 12), (1, 2, -1), (2, 2, 12), (5, 2, 12)];
    let armed = || {
        let mut w = squad(&guns);
        for (k, g) in guns.iter().enumerate() {
            w.ped_mut(g.0).in_hand = gun_at(k);
        }
        w
    };
    let firing = |w: &World| -> Vec<bool> { (0..6).map(|i| w.things[i].state == FIRING).collect() };
    // 8: the selected agent, and whoever has it for a leader (record 5).
    let mut w = armed();
    w.order(0, order(8, 0x4080, 0x5080, 0x80));
    assert_eq!(firing(&w), [true, false, false, false, false, true]);
    // Not free to take orders: it does not shoot, its follower still does.
    let mut w = armed();
    w.things[0].state = 0x11;
    w.order(0, order(8, 0x4080, 0x5080, 0x80));
    assert_eq!(firing(&w), [false, false, false, false, false, true]);
    // A computer player's agent (bit 12) has no followers shooting with it.
    let mut w = armed();
    w.ped_mut(0).kind = 0x1402;
    w.order(0, order(8, 0x4080, 0x5080, 0x80));
    assert_eq!(firing(&w), [true, false, false, false, false, false]);
    // 0x28: every agent of the group with a loaded weapon in hand (agent 1's
    // is spent, agent 3 has none).
    let mut w = armed();
    w.order(0, order(0x28, 0x4080, 0x5080, 0x80));
    assert_eq!(firing(&w), [true, false, true, false, false, true]);
    // One of the four records that is not of the group does not shoot — but
    // being a human player's agent, its followers do.
    let mut w = armed();
    w.ped_mut(0).kind = 2;
    w.order(0, order(0x28, 0x4080, 0x5080, 0x80));
    assert_eq!(firing(&w), [false, false, true, false, false, true]);
}

#[test]
fn levels_and_states() {
    let mut w = squad(&[]);
    // 0xC..0xE: the first word is the agent's place, whoever is selected.
    w.order(0, order(0x0C, 2, 0x40, 0));
    w.order(0, order(0x0E, 1, 0x1234, 0));
    assert_eq!(
        (w.ped(2).levels[0].aim, w.ped(1).levels[2].aim),
        (0x40, 0x34)
    );
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0xFF; 3]);
    // Not for someone down (flag 0x100).
    w.things[3].flags |= flag::DOWN;
    w.order(0, order(0x0D, 3, 7, 0));
    assert_eq!(w.ped(3).levels[1].aim, 0xFF);
    // 0x2D: the second level of the whole group (but for the one down).
    w.order(0, order(0x2D, 0, 0x55, 0));
    let second: Vec<_> = (0..5).map(|i| w.ped(i).levels[1].aim).collect();
    assert_eq!(second, [0x55, 0x55, 0x55, 0xFF, 0xFF]);
    // 0x14: all three for the selected agent; 0xFFFF leaves one as it is.
    w.order(0, order(0x14, 0x10, 0xFFFF, 0x30));
    assert_eq!(w.ped(0).levels.map(|l| l.aim), [0x10, 0x55, 0x30]);
    w.order(0, order(0x34, 0xFFFF, 0x20, 0xFFFF));
    assert_eq!(w.ped(1).levels.map(|l| l.aim), [0xFF, 0x20, 0x34]);
    assert_eq!(w.ped(3).levels[1].aim, 0xFF);

    // 0xF: state 0x1C with +0x42 = 0xFFFF unless BUSY; 0x2F only from state 0.
    w.things[1].state = 2;
    w.things[2].flags |= flag::BUSY;
    w.order(0, order(0x2F, 0, 0, 0));
    let states: Vec<_> = (0..5).map(|i| w.things[i].state).collect();
    assert_eq!(states, [0x1C, 2, 0, 0x1C, 0]);
    assert_eq!(
        (w.ped(0).after, w.ped(0).counter, w.ped(1).counter),
        (0x1C, 0xFFFF, 0)
    );
    w.order(0, order(6, 1, 0, 0));
    w.order(0, order(0x0F, 0, 0, 0));
    assert_eq!((w.things[1].state, w.ped(1).after), (0x1C, 0x1C));
    // 0x12 / 0x13: states 0x1F / 0x20 with the two words in +0x2A and +0x2C.
    w.order(0, order(0x12, 0x111, 0x222, 0));
    assert_eq!((w.things[1].state, w.ped(1).after), (0x1F, 0x1F));
    assert_eq!((w.ped(1).quarry, w.ped(1).object), (0x111, 0x222));
    w.order(0, order(0x33, 0x333, 0x444, 0));
    assert_eq!(
        (w.things[1].state, w.ped(1).quarry, w.ped(1).object),
        (0x20, 0x333, 0x444)
    );
    // 0x18: stand, if free to (0x20 is not); what comes after is 0 either way.
    w.order(0, order(0x18, 0, 0, 0));
    assert_eq!((w.things[1].state, w.ped(1).after), (0x20, 0));
    w.things[1].state = 3;
    w.order(0, order(0x38, 0, 0, 0));
    assert_eq!(w.things[1].state, 0);
    // Codes with nothing behind them, and the ones for the game around the mission.
    let before: Vec<_> = w.things.iter().map(|t| (t.state, t.flags)).collect();
    for code in [0, 0x15, 0x1A, 0x20, 0x35, 0x3B, 0xFF] {
        assert_eq!(w.order(0, order(code, 1, 2, 3)), Outcome::Done);
    }
    for code in [1, 2, 0x21, 0x22] {
        assert_eq!(w.order(0, order(code, 1, 2, 3)), Outcome::Shell(code));
    }
    assert_eq!(
        before,
        w.things
            .iter()
            .map(|t| (t.state, t.flags))
            .collect::<Vec<_>>()
    );
}

#[test]
fn getting_out() {
    // Tile id 2 (surface type 1 in a hand-made world) at tile column 0x41, layer 0.
    let mut people: Vec<Thing> = (0..4).map(|n| man(n, 0x0402)).collect();
    for p in &mut people {
        p.z = 0x7F;
        p.flags |= flag::BUSY;
    }
    let mut w = World::synthetic(|x, _| if x == 0x41 { 1 } else { 5 }, people);
    w.players[0] = Player {
        first: 0,
        selected: 0,
    };
    // Not in a vehicle: nothing.
    w.order(0, order(0x19, 0, 0, 0));
    assert_eq!(
        (w.things[0].state, w.things[0].flags & flag::BUSY),
        (0, flag::BUSY)
    );
    for i in 0..3 {
        w.ped_mut(i).vehicle = 0x5C02;
    }
    w.order(0, order(0x19, 0, 0, 0));
    assert_eq!(
        (
            w.things[0].state,
            w.ped(0).after,
            w.things[0].flags & flag::BUSY
        ),
        (7, 7, 0)
    );
    // The group: agent 1 stands on tile 0x41 and stays in; agent 3 is in no vehicle.
    w.order(0, order(0x39, 0, 0, 0));
    let states: Vec<_> = (0..4).map(|i| w.things[i].state).collect();
    assert_eq!(states, [7, 0, 7, 0]);
    // One layer up (z / 128 = 1) there is no tile 2 under agent 1.
    w.things[1].z = 0x80;
    w.order(0, order(0x39, 0, 0, 0));
    assert_eq!(w.things[1].state, 7);
}

/// Effects made so far: (state, x, y, z, heading, count, maker).
fn effects(w: &World) -> Vec<(u8, i16, i16, i16, u8, i16, u16)> {
    w.things
        .iter()
        .filter(|t| !t.freed)
        .filter_map(|t| match t.body {
            Body::Effect(e) => Some((t.state, t.x, t.y, t.z, t.facing, e.count, e.owner)),
            _ => None,
        })
        .collect()
}

/// The random numbers from state 0x1234 and the sine table give, for an agent
/// at (0x4000, 0x4000, 128) with chest level 1 (worked out outside the engine):
/// round 1: heading 123, count 7; blast at (16370, 16349); fire at (16276, 16547);
/// round 2: heading 152, count 2; blast at (16417, 16452); fire at (16160, 16320).
/// Twenty numbers are drawn: the generator ends at 0x06E0.
#[test]
fn blowing_oneself_up() {
    let make = |mods: u16| {
        let mut w = squad(&[]);
        w.rng.0 = 0x1234;
        (w.things[0].x, w.things[0].y) = (0x4000, 0x4000);
        w.ped_mut(0).mods = mods;
        w
    };
    let me = person(0);
    let mut w = make(0x20);
    w.order(0, order(0x10, 0, 0, 0));
    assert_eq!((w.ped(0).health, w.rng.0), (0xFFF6, 0x06E0));
    // A blast's count is whatever the record held (0 in a fresh one); heading too.
    let got = effects(&w);
    assert_eq!(got.len(), 6);
    assert_eq!(got[0], (0x2C, 0x4000, 0x4000, 256, 123, 7, me));
    assert_eq!(
        (got[1].0, got[1].1, got[1].2, got[1].3, got[1].6),
        (0x0A, 16370, 16349, 128, me)
    );
    assert_eq!(
        (got[2].0, got[2].1, got[2].2, got[2].6),
        (0x07, 16276, 16547, me)
    );
    assert_eq!(got[3], (0x2C, 0x4000, 0x4000, 256, 152, 2, me));
    assert_eq!((got[4].0, got[4].1, got[4].2), (0x0A, 16417, 16452));
    assert_eq!((got[5].0, got[5].1, got[5].2), (0x07, 16160, 16320));
    // The group form starts the first effect 160 out along its heading.
    let mut w = make(0x20);
    w.order(0, order(0x30, 0, 0, 0));
    let got = effects(&w);
    assert_eq!(
        (got[0].1, got[0].2, got[3].1, got[3].2),
        (16403, 16225, 16295, 16251)
    );
    assert_eq!((got[1].1, got[1].2, w.rng.0), (16370, 16349, 0x06E0));
    // Level 3 (bits 5 and 6): six rounds, sixty numbers.
    let mut w = make(0x60);
    w.order(0, order(0x10, 0, 0, 0));
    let got = effects(&w);
    assert_eq!((got.len(), w.rng.0), (18, 0x4238));
    assert_eq!((got[17].0, got[17].1, got[17].2), (0x07, 16439, 16787));
    // Without the upgrade, already dead (health below 0) or down: nothing.
    for spoil in 0..3 {
        let mut w = make(if spoil == 0 { 0x1F } else { 0x20 });
        if spoil == 1 {
            w.ped_mut(0).health = 0xFFFF;
        }
        if spoil == 2 {
            w.things[0].flags |= flag::DOWN;
        }
        w.order(0, order(0x10, 0, 0, 0));
        assert_eq!((effects(&w).len(), w.rng.0), (0, 0x1234));
    }
}

#[test]
fn blowing_up_inside_a_vehicle() {
    let build = || {
        let mut people: Vec<Thing> = (0..4).map(|n| man(n, 0x0402)).collect();
        people.push(car(0, 0x40, 0, person(1)));
        let mut w = flat(people);
        w.players[0] = Player {
            first: 0,
            selected: 0,
        };
        let van = w.things[4].ptr;
        // Agent 1 drives; agent 0 rides: its +0x24 is the rider before it,
        // whose +0x1E leads on to the vehicle.
        w.ped_mut(1).vehicle = van;
        w.ped_mut(0).vehicle = person(1);
        w.ped_mut(1).dist_mark = van;
        for i in 0..2 {
            w.ped_mut(i).mods = 0x20;
        }
        w
    };
    let health = |w: &World| match w.things[4].body {
        Body::Car(c) => c.health,
        _ => unreachable!(),
    };
    // 0x10: the vehicle goes too.
    let mut w = build();
    w.order(0, order(0x10, 0, 0, 0));
    assert_eq!(
        (health(&w), w.ped(0).health, w.ped(1).health),
        (-10, 0xFFF6, 8)
    );
    // 0x30 leaves the vehicle alone.
    let mut w = build();
    w.order(0, order(0x30, 0, 0, 0));
    assert_eq!(
        (health(&w), w.ped(0).health, w.ped(1).health),
        (100, 0xFFF6, 0xFFF6)
    );
}
