//! Hand-made things and worlds for unit tests.

use crate::{
    thing::{Body, Car, Level, Ped, Status, Thing},
    World,
};
use syn_formats::game::{Ref, Table};

pub(crate) const FLOOR: u8 = 5;

pub(crate) fn thing(table: Table, index: usize, (x, y): (i16, i16), body: Body) -> Thing {
    Thing {
        id: Ref { table, index },
        ptr: (0x100 + index * 0x100 + table as usize) as u16,
        x,
        y,
        z: 128,
        flags: 0,
        frame: 0,
        anim: 0,
        state: 0,
        facing: 0,
        aim: 0,
        freed: false,
        made: 0,
        body,
    }
}

pub(crate) fn level(now: u8, aim: u8) -> Level {
    Level {
        lag: aim,
        now,
        aim,
        forced: 0,
    }
}

pub(crate) fn ped(index: usize, at: (i16, i16)) -> Thing {
    let p = Ped {
        event: 0,
        base_anim: 0,
        health: 8,
        attacker: 0,
        kind: 1,
        dist_mark: 0,
        leader: 0,
        next_rider: 0,
        vehicle: 0,
        next_step: 0,
        loop_step: 0,
        quarry: 0,
        object: 0,
        target: (0, 0, 0),
        chose_at: (0, 0),
        weapon: 0,
        mods: 0,
        counter: 0,
        in_hand: 0,
        firing: 0,
        levels: [level(0x80, 0xFF); 3],
        clock: 0,
        speed: 0,
        base_speed: 32,
        own_speed: 32,
        after: 0,
        turns_left: 0,
        wall_dir: 0,
        saved_facing: 0,
        status: Status::Ok,
        legs_done: 0,
    };
    thing(Table::People, index, at, Body::Ped(p))
}

pub(crate) fn flat(things: Vec<Thing>) -> World {
    World::synthetic(|_, _| FLOOR, things)
}

/// A world with a lane of surface type `lane` along tile row y = 10, pavement elsewhere.
pub(crate) fn street(lane: u8, things: Vec<Thing>) -> World {
    World::synthetic(move |_, y| if y == 10 { lane } else { FLOOR }, things)
}

/// A car on the lane row at tile x, facing `facing`, driven by the person with pointer `driver`.
/// Call a state handler for thing `i` as the people loop does: with the
/// working position on the person.
pub(crate) fn run(w: &mut World, i: usize, handler: impl FnOnce(&mut World, usize)) {
    let t = w.things[i];
    w.g = crate::world::Work {
        x: t.x,
        y: t.y,
        z: t.z,
        dz: 0,
    };
    handler(w, i);
}

pub(crate) fn car(index: usize, tile_x: i16, facing: u8, driver: u16) -> Thing {
    let body = Body::Car(Car {
        event: 0,
        variant: 0,
        health: 100,
        attacker: 0,
        driver,
        follows: 0,
        offset: (0, 0, 0),
        top_speed: 60,
        heading: 0,
        status: Status::Ok,
    });
    Thing {
        facing,
        ..thing(
            Table::Cars,
            index,
            (tile_x * 256 + 128, 10 * 256 + 128),
            body,
        )
    }
}
