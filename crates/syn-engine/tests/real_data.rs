//! Engine checks against the original missions. Skips without game data.
//! Pinned numbers are measurements of the shipped data: regression guards, not targets.

use std::{collections::BTreeMap, path::PathBuf};
use syn_engine::{
    load_anims, load_world,
    thing::{flag, kind, state},
    Body, Counts, Status, Thing, World,
};
use syn_formats::anim::AnimSet;

fn setup() -> Option<(PathBuf, Vec<String>, AnimSet)> {
    let dir = syn_formats::data_dir_for_tests()?;
    let mut games: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_ascii_uppercase())
        .filter(|n| n.starts_with("GAME") && n.ends_with(".DAT"))
        .collect();
    games.sort();
    let anims = load_anims(&dir).unwrap();
    Some((dir, games, anims))
}

fn people(w: &World) -> impl Iterator<Item = &Thing> {
    w.things.iter().filter(|t| t.ped().is_some())
}

/// People in the wander or wall-following states (not agents), by the surface
/// type under them: (road family, air).
fn wanderers_on(w: &World) -> (usize, usize) {
    let (mut road, mut air) = (0, 0);
    for t in people(w).filter(|t| t.visible()) {
        let moving = matches!(t.state, state::WANDER | state::FOLLOW_L | state::FOLLOW_R);
        if moving && t.ped().unwrap().kind & kind::AGENT == 0 {
            let k = w.surface().kind_under(t.x, t.y, t.z);
            road += [6u8, 7, 8, 9, 11, 15].contains(&k) as usize;
            air += (k == 0) as usize;
        }
    }
    (road, air)
}

/// What the engine builds from a mission agrees with the file's own structure.
#[test]
fn world_is_consistent_with_the_file() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut out, mut held, mut dead, mut above) = (0, 0, 0, (0, 0));
    for g in &games {
        let w = load_world(&dir, g, &anims).unwrap();
        // Every thing flagged as linked is in the tile list its own position gives, and no other.
        assert_eq!(w.grid_mismatches(), 0, "{g}");
        // People come first and in table order: the order the original updates them in.
        let idx: Vec<usize> = people(&w).map(|t| t.id.index).collect();
        assert!(idx.windows(2).all(|p| p[0] < p[1]), "{g}");
        assert!(
            w.things[..idx.len()].iter().all(|t| t.ped().is_some()),
            "{g}"
        );
        for t in people(&w) {
            out += (t.flags & flag::OUT != 0) as usize;
            held += t.held() as usize;
            dead += (t.flags & flag::OUT != 0 && t.state == state::INACTIVE) as usize;
            // A held person is inside a vehicle.
            assert!(!t.held() || t.ped().unwrap().vehicle != 0, "{g}");
        }
        assert_eq!(
            w.surface().unanswerable_reads(),
            (0, 0),
            "{g}: building a world reads no tiles"
        );
        for t in people(&w).filter(|t| syn_engine::Surface::layer_under(t.z) >= 12) {
            above.0 += 1;
            above.1 += (t.flags & flag::OUT == 0) as usize;
        }
    }
    println!("people out of play: {out} ({held} riders, {dead} inactive)");
    println!(
        "people saved above the map's top layer: {} ({} of them in play)",
        above.0, above.1
    );
    assert_eq!((out, held, dead), (443, 112, 311));
    assert_eq!(above, (75, 38));
}

/// The ported height function, asked for the ground under each person drawn
/// on the map, should answer the person's own height.
#[test]
fn ported_height_function_agrees_with_where_people_stand() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut exact, mut all) = (0, 0);
    for g in &games {
        let w = load_world(&dir, g, &anims).unwrap();
        let none = NoVehicles;
        for t in people(&w).filter(|t| t.visible()) {
            let road_walker = t.ped().unwrap().kind & (kind::AGENT | kind::ROAD_WALKER) != 0;
            let mode = w.surface().mode_for(t.x, t.y, t.z, road_walker);
            all += 1;
            exact += (w.surface().height(t.x, t.y, t.z, mode, &none) == t.z) as usize;
        }
    }
    println!("height == person z: {exact} of {all}");
    assert_eq!((exact, all), HEIGHT);
}
struct NoVehicles;
impl syn_engine::surface::Vehicles for NoVehicles {
    fn parked_on(&self, _: usize) -> bool {
        false
    }
}
const HEIGHT: (usize, usize) = (7944, 8199);

#[test]
fn simulation_is_deterministic_and_keeps_invariants() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let mut total = Counts::default();
    let mut stopped: BTreeMap<String, usize> = BTreeMap::new();
    let (mut start, mut end) = ((0, 0), (0, 0));
    let (mut agents, mut died) = ((0, 0, 0), (0, 0));
    let (mut detours, mut zones) = (0, (0, 0));
    let mut lights_moved = 0u64;
    let mut driven = std::collections::BTreeSet::new();
    let mut roads = (0, 0, 0, 0);
    let mut riders = (0, 0, 0);
    let (mut boarded, mut run_over) = (0, 0);
    let (mut wraps, mut dodges, mut lethal, mut unanswerable) = (0, 0, 0, (0, 0));
    // Times a person went into each of the states noticing leads to:
    // 0x1C (fire at will), 0x1F (run), 0x20 (go after), 0x22 (warn).
    let mut reacted = [0usize; 4];
    let mut dropped = 0;
    for g in &games {
        let mut a = load_world(&dir, g, &anims).unwrap();
        let mut b = load_world(&dir, g, &anims).unwrap();
        let first = a.things.clone();
        assert_eq!(a.hash(), b.hash(), "{g} initial");
        let s = wanderers_on(&a);
        start = (start.0 + s.0, start.1 + s.1);
        for tick in 0..1500 {
            let before = a.things.clone();
            a.tick();
            b.tick();
            for (k, (now, old)) in a.things.iter().zip(&before).enumerate() {
                let who = format!("{g} tick {tick} person {}", now.id.index);
                let Some(p) = now.ped() else {
                    // Statics and weapons never move. A vehicle moves only with its driver,
                    // and ends the tick on the driver's spot (or, coupled, on its leader's + offset).
                    let moved = (now.x, now.y, now.z) != (old.x, old.y, old.z);
                    match now.body {
                        Body::Car(c) if moved && c.follows == 0 => {
                            let d = a.thing_at(c.driver).expect("a moving vehicle has a driver");
                            assert_eq!(
                                (now.x, now.y),
                                (d.x, d.y),
                                "{g}: vehicle {} left its driver",
                                now.id.index
                            );
                            driven.insert((g.clone(), now.id.index));
                        }
                        Body::Car(_) => {}
                        // A weapon moves only with the person holding it — or once,
                        // when the one carrying it dies and it is dropped.
                        Body::Weapon(wp) if moved && wp.owner == 0 => {
                            assert!(
                                matches!(old.body, Body::Weapon(o) if o.owner != 0),
                                "{g}: a weapon nobody carries moved"
                            );
                            dropped += 1;
                        }
                        Body::Weapon(wp) if moved => {
                            let h = a.thing_at(wp.holder).expect("a moving weapon has a holder");
                            assert_eq!(
                                (now.x, now.y, now.z),
                                (h.x, h.y, h.z),
                                "{g}: weapon left its holder"
                            );
                        }
                        Body::Weapon(_) => {}
                        // Only a traffic light (states 5..=8) moves: it settles on
                        // the middle of its tile and bobs up and down.
                        Body::Static(_) if moved => {
                            assert!(matches!(old.state, 5..=8), "{g}: a static moved");
                            assert_eq!((now.x >> 8, now.y >> 8), (old.x >> 8, old.y >> 8), "{g}");
                            lights_moved += 1;
                        }
                        Body::Static(_) => {}
                        // Shots fly and smoke drifts: people notice each other
                        // in this run, and some of them fire.
                        Body::Effect(_) => {}
                        Body::Ped(_) => unreachable!(),
                    }
                    if let Some(want) = a.vehicle_animation(k) {
                        let stopped = matches!(now.body, Body::Car(c) if c.status != Status::Ok);
                        assert!(
                            stopped || now.anim == want,
                            "{g} vehicle {} animation",
                            now.id.index
                        );
                    }
                    continue;
                };
                let (dx, dy) = (now.x as i32 - old.x as i32, now.y as i32 - old.y as i32);
                let dz = now.z as i32 - old.z as i32;
                let moved = (dx, dy) != (0, 0);
                // A move is a step of less than a tile, or a wrap to the far side of the map.
                if dx.abs() > 255 || dy.abs() > 255 {
                    assert!(
                        [0x7E00, 0x200].contains(&now.x) || [0x5E00, 0x200].contains(&now.y),
                        "{who} jumped"
                    );
                    wraps += 1;
                }
                // Wall-following commits whatever height its last probe found, as the original does.
                assert!(
                    dz.abs() <= 32
                        || now.flags & flag::MAY_DROP != 0
                        // A rider is put at its vehicle's height.
                        || now.flags & flag::OUT != 0
                        || matches!(old.state, state::FOLLOW_L | state::FOLLOW_R),
                    "{who} height jump {dz}: state {} -> {}, vehicle {}, flags {:#x}",
                    old.state,
                    now.state,
                    p.vehicle,
                    now.flags
                );
                if moved {
                    // After any move a person is on the playable tiles: 1..=0x7E by 1..=0x5E.
                    assert!(
                        (1..=0x7E).contains(&(now.x >> 8)) && (1..=0x5E).contains(&(now.y >> 8)),
                        "{who} left the map"
                    );
                }
                // Whoever is still simulated shows the animation the original would choose,
                // on a frame of that animation.
                // (Not in state 0x2A, whose animation number is whatever a register
                // held — 0x2A or 9, not a person's animation at all.)
                // (Nor on the tick the firing state 0x2B ends: its handler chooses
                // the animation for the state it leaves, and it stays for a tick.)
                let fired = old.state == 0x2B && now.state != 0x2B;
                if p.status == Status::Ok && now.state != 0x2A && !fired {
                    if let Some(want) = a.animation_for(k) {
                        assert_eq!(now.anim, want, "{who}");
                        assert!(
                            anims.frames_of(now.anim).unwrap().contains(&now.frame),
                            "{who} frame"
                        );
                    }
                }
                let walking = matches!(old.state, state::WALK_2 | state::WALK);
                detours +=
                    (walking && matches!(now.state, state::FOLLOW_L | state::FOLLOW_R)) as usize;
                dodges += (now.state == state::DODGE && old.state != state::DODGE) as usize;
                for (n, st) in [0x1C, 0x1F, 0x20, 0x22].into_iter().enumerate() {
                    reacted[n] += (now.state == st && old.state != st) as usize;
                }
                lethal +=
                    (now.state == state::LETHAL_TILE && old.state != state::LETHAL_TILE) as usize;
            }
        }
        assert_eq!(a.hash(), b.hash(), "{g} diverged");
        assert_eq!(a.grid_mismatches(), 0, "{g} grid after the run");
        assert_eq!(a.stray_makers(), 0, "{g}");
        let (off, up) = a.surface().unanswerable_reads();
        unanswerable = (unanswerable.0 + off, unanswerable.1 + up);
        let e = wanderers_on(&a);
        end = (end.0 + e.0, end.1 + e.1);
        let c = a.counts();
        total.walking += c.walking;
        total.wandering += c.wandering;
        total.dodging += c.dodging;
        total.driving += c.driving;
        total.at_zones += c.at_zones;
        total.in_vehicle += c.in_vehicle;
        total.vehicles_stopped += c.vehicles_stopped;
        total.weapons_stopped += c.weapons_stopped;
        total.effects += c.effects;
        total.effects_stopped += c.effects_stopped;
        total.people_stopped += c.people_stopped;
        total.legs_done += c.legs_done;
        for (t, was) in a.things.iter().zip(&first) {
            if let Body::Weapon(wp) = t.body {
                if let Status::Stopped(why) = wp.status {
                    *stopped
                        .entry(format!("weapon type {} {why:?}", t.state))
                        .or_insert(0) += 1;
                }
            }
            if let Body::Car(c) = t.body {
                if c.driver != 0 && c.follows == 0 {
                    let k = a.surface().kind_under(t.x, t.y, t.z);
                    let k0 = a.surface().kind_under(was.x, was.y, was.z);
                    roads.0 += 1;
                    roads.1 += [6u8, 7, 8, 9, 11, 15].contains(&k0) as usize;
                    roads.2 += [6u8, 7, 8, 9, 11, 15].contains(&k) as usize;
                    roads.3 += ((t.x >> 8, t.y >> 8) != (was.x >> 8, was.y >> 8)) as usize;
                }
                if let Status::Stopped(why) = c.status {
                    *stopped.entry(format!("vehicle {why:?}")).or_insert(0) += 1;
                }
            }
        }
        for (t, was) in people(&a).zip(&first) {
            let (p, q) = (t.ped().unwrap(), was.ped().unwrap());
            if p.kind & kind::AGENT != 0 {
                agents.0 += 1;
                agents.1 += (p.levels != q.levels) as usize;
                agents.2 += ((p.levels[0].now, p.levels[0].aim)
                    != (q.levels[0].now, q.levels[0].aim)) as usize;
            }
            boarded += (was.state == state::WANDER && t.state == state::PASSENGER) as usize;
            run_over += (t.state == 0x13) as usize;
            riders.0 += (was.state == state::PASSENGER) as usize;
            riders.1 += (was.state == state::PASSENGER && t.state == state::PASSENGER) as usize;
            riders.2 += (was.state == state::PASSENGER && p.vehicle == 0) as usize;
            zones.0 += (was.state == state::ZONE) as usize;
            zones.1 += (was.state == state::ZONE && t.state != state::ZONE) as usize;
            died.0 += (p.health == 0xFFFF && q.health != 0xFFFF) as usize;
            died.1 += (p.health == 0xFFFF
                && q.health != 0xFFFF
                && t.state == state::INACTIVE
                && t.flags & flag::OUT != 0) as usize;
            if let Status::Stopped(why) = t.ped().unwrap().status {
                *stopped.entry(format!("{why:?}")).or_insert(0) += 1;
            }
        }
    }
    println!("wanderers (road, air): at start {start:?}, after 1500 ticks {end:?}");
    println!("edge wraps: {wraps}; entered dodge: {dodges}; stepped on a lethal tile: {lethal}");
    println!("tile reads (outside the map, past the file's columns): {unanswerable:?}");
    println!("after 1500 ticks: {total:?}");
    println!("agents (all, any level moved, speed levels moved): {agents:?}; health at -1 (all, ended inactive and out of play): {died:?}");
    println!("went into states 0x1C, 0x1F, 0x20, 0x22: {reacted:?}; weapons dropped: {dropped}");
    println!("stopped: {stopped:?}");
    println!("vehicles driven: {}; with a driver (all, on a road tile at start, at end, ended on another tile): {roads:?}", driven.len());
    println!("wanderers who boarded a vehicle: {boarded}; people hit by a vehicle: {run_over}");
    println!("passengers (saved, still riding, got out): {riders:?}");
    println!("walkers that started round an obstacle: {detours}; trigger zones (saved waiting, set off): {zones:?}");
    // No ported code reads outside the map's 128 x 96 columns.
    assert_eq!(unanswerable.0, 0);
    assert_eq!(total, BASELINE);
    // Every agent is saved with all levels at rest (0x80), where the routine
    // leaves them — but five are burnt by the fires of the two rockets that
    // are fired in these runs, and a burn raises the speed level's aim (state
    // 0x14). Ten people die on a lethal tile (out of play at once); eighteen
    // more are down to -1: nine shot by guards or police who noticed them
    // (the count before rockets were ported), nine by the rockets.
    assert_eq!((agents, died), ((1844, 5, 5), (28, 10)));
    // Nobody fires at will (no agent's levels are raised in a saved mission);
    // passers-by run, guards and police warn and go after agents.
    // (300 ran until the map answered for what is above its top layer as in the original.)
    assert_eq!((reacted, dropped), ([0, 295, 460, 458], 4));
    // No saved zone is set off: nothing ported moves an agent into one.
    assert_eq!((detours, zones), (96, (196, 0)));
    // The saved passengers all stay aboard: nothing makes them get out in these runs.
    assert_eq!(riders, (20, 20, 0));
    assert_eq!((start, end), ((0, 66), (4, 65)));
    assert_eq!((wraps, dodges, lethal), (20, 3, 9));
    println!("traffic-light moves: {lights_moved}");
    assert_eq!(lights_moved, LIGHT_MOVES);
    assert_eq!((boarded, run_over), (2, 0));
    assert_eq!((driven.len(), roads), (110, (117, 98, 95, 105)));
}
const LIGHT_MOVES: u64 = 153_000;
const BASELINE: Counts = Counts {
    walking: 126,
    wandering: 5392,
    dodging: 0,
    driving: 105,
    at_zones: 199,
    in_vehicle: 0,
    people_stopped: 0,
    vehicles_stopped: 0,
    // Nothing stops any more. (Two type-3 weapons are fired in these runs;
    // until pass 37 their rockets stopped the weapons, and one more person
    // was still wandering at the end.)
    weapons_stopped: 0,
    effects: 0,
    effects_stopped: 0,
    legs_done: 201,
};

/// 0x1CD10 against the saved data: the animation every saved person shows is
/// the one the ported routine chooses for it.
#[test]
fn saved_people_show_the_chosen_animation() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut same, mut all, mut undefined) = (0, 0, 0);
    let mut off: BTreeMap<(u8, i32), usize> = BTreeMap::new();
    for g in &games {
        let w = load_world(&dir, g, &anims).unwrap();
        for (i, t) in w
            .things
            .iter()
            .enumerate()
            .filter(|(_, t)| t.ped().is_some())
        {
            match w.animation_for(i) {
                None => undefined += 1,
                Some(a) => {
                    all += 1;
                    same += (a == t.anim) as usize;
                    if a != t.anim {
                        *off.entry((t.state, t.anim as i32 - a as i32)).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    println!("saved animation == chosen animation: {same} of {all} ({undefined} undefined); differing (state, saved - chosen): {off:?}");
    assert_eq!((same, all, undefined), CHOSEN);
}
const CHOSEN: (usize, usize, usize) = (8311, 8311, 0);

/// The vehicle loop against the saved data: every saved vehicle shows the
/// animation the ported state table gives for its state and heading.
#[test]
fn saved_vehicles_show_the_chosen_animation() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut same, mut all, mut none, mut coupled, mut in_place) = (0, 0, 0, 0, 0);
    let mut off: BTreeMap<(u8, u8, i32), usize> = BTreeMap::new();
    for g in &games {
        let w = load_world(&dir, g, &anims).unwrap();
        for (i, t) in w.things.iter().enumerate() {
            let Body::Car(c) = t.body else { continue };
            if c.follows != 0 {
                coupled += 1;
                let lead = w.thing_at(c.follows).expect("leader is live");
                let at = (
                    lead.x.wrapping_add(c.offset.0),
                    lead.y.wrapping_add(c.offset.1),
                    lead.z.wrapping_add(c.offset.2),
                );
                in_place += (at == (t.x, t.y, t.z)) as usize;
            }
            match w.vehicle_animation(i) {
                None => none += 1,
                Some(a) => {
                    all += 1;
                    same += (a == t.anim) as usize;
                    if a != t.anim {
                        *off.entry((t.state, t.facing, t.anim as i32 - a as i32))
                            .or_insert(0) += 1;
                    }
                }
            }
        }
    }
    println!("saved vehicle animation == chosen: {same} of {all} ({none} in states that leave it alone); differing (state, facing, saved - chosen): {off:?}");
    println!("coupled vehicles: {coupled}, saved exactly at leader + offset: {in_place}");
    assert_eq!((same, all, none, coupled, in_place), VEHICLES);
}
const VEHICLES: (usize, usize, usize, usize, usize) = (216, 216, 0, 28, 28);

/// The weapons loop against the saved data: a weapon nobody holds shows the
/// lying-about animation of its type, and a held one is saved on its holder.
#[test]
fn saved_weapons_agree_with_the_weapons_loop() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut loose, mut lying, mut held, mut on_holder, mut in_hand) = (0, 0, 0, 0, 0);
    // Held weapons saved somewhere else than their holder, and how many of those
    // one tick of the weapons loop leaves exactly where they were saved.
    let (mut apart, mut apart_kept) = (0, 0);
    let mut odd: BTreeMap<(u8, u16), usize> = BTreeMap::new();
    for g in &games {
        let w = load_world(&dir, g, &anims).unwrap();
        let mut next = load_world(&dir, g, &anims).unwrap();
        next.tick();
        for (t, after) in w.things.iter().zip(&next.things) {
            let Body::Weapon(wp) = t.body else { continue };
            if t.freed {
                continue;
            }
            if wp.holder == 0 {
                loose += 1;
                let same = World::weapon_lying_animation(t.state) == Some(t.anim);
                lying += same as usize;
                if !same {
                    *odd.entry((t.state, t.anim)).or_insert(0) += 1;
                }
            } else {
                held += 1;
                let h = w.thing_at(wp.holder).expect("holder is live");
                let together = (t.x, t.y, t.z) == (h.x, h.y, h.z);
                on_holder += together as usize;
                if !together {
                    apart += 1;
                    let kept = (t.x, t.y, t.z) == (after.x, after.y, after.z);
                    apart_kept += kept as usize;
                    println!(
                        "  {g}: type {} at {:?}, holder in state {:#x} at {:?}; after a tick {:?}",
                        t.state,
                        (t.x, t.y, t.z),
                        h.state,
                        (h.x, h.y, h.z),
                        (after.x, after.y, after.z)
                    );
                }
                in_hand += (h.ped().is_some_and(|p| p.in_hand == t.ptr)) as usize;
            }
        }
    }
    println!("weapons nobody holds: {loose}, showing their type's lying animation: {lying}; others (type, animation): {odd:?}");
    println!("weapons held: {held}, saved on their holder's spot: {on_holder}, in hand: {in_hand}");
    assert_eq!((loose, lying, held, on_holder, in_hand), WEAPONS);
    assert_eq!((apart, apart_kept), (3, 2));
}
const WEAPONS: (usize, usize, usize, usize, usize) = (61, 61, 2110, 2107, 36);

/// Nothing in the saved missions blows up by itself, so this run sets it off:
/// every sound vehicle in every mission is given health below zero, and the
/// vehicle loop, the blast (effect states 0x0D..0x0F), its smoke (0x29/0x2A)
/// and what the blast does to people run on the real maps and animations.
#[test]
fn blown_up_vehicles_blast_and_smoke() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    // The animations the ported effect states ask for exist.
    for a in [0xF3, 0x17F, 0x186, 0x187] {
        assert_ne!(anims.anims[a], 0, "animation {a:#x}");
    }
    let (mut blown, mut blasts, mut peak, mut left) = (0, 0, 0, 0);
    let (mut hit, mut dead, mut last_smoke) = (0, 0, 0);
    let (mut driven, mut burnt, mut wrecks) = (0, 0, 0);
    let mut ends: BTreeMap<String, usize> = BTreeMap::new();
    for g in &games {
        let mut w = load_world(&dir, g, &anims).unwrap();
        let inactive = |w: &World| people(w).filter(|t| t.state == state::INACTIVE).count();
        let before = inactive(&w);
        let mut set_off = Vec::new();
        for (i, t) in w.things.iter_mut().enumerate() {
            if let Body::Car(c) = &mut t.body {
                // The first two states of each group of four are the sound ones.
                if matches!(
                    t.state,
                    0x01 | 0x02
                        | 0x05
                        | 0x06
                        | 0x09
                        | 0x0A
                        | 0x0D
                        | 0x0E
                        | 0x11
                        | 0x12
                        | 0x1C
                        | 0x1D
                        | 0x24
                        | 0x25
                        | 0x28
                        | 0x29
                ) {
                    c.health = -1;
                    blown += 1;
                    set_off.push(i);
                    driven += (c.driver != 0) as usize;
                }
            }
        }
        // Nobody is to notice anybody in this run (guards would open fire
        // and their shots be counted with the blasts): with the third level
        // group at rest a person sees nothing.
        for t in &mut w.things {
            if let Body::Ped(p) = &mut t.body {
                p.levels[2] = syn_engine::thing::Level {
                    lag: 0x80,
                    now: 0x80,
                    aim: 0x80,
                    forced: 0,
                };
            }
        }
        let mut struck = std::collections::BTreeSet::new();
        let mut alight = std::collections::BTreeSet::new();
        for tick in 1..=400 {
            w.tick();
            let c = w.counts();
            if tick == 1 {
                blasts += c.effects;
            }
            peak = peak.max(c.effects);
            if c.effects > 0 {
                last_smoke = last_smoke.max(tick);
            }
            for (i, t) in w.things.iter().enumerate() {
                if matches!(t.state, 0x15 | 0x16) && t.ped().is_some() {
                    struck.insert(i);
                }
                if matches!(t.state, 0x14 | 0x17) && t.ped().is_some() {
                    alight.insert(i);
                }
            }
            assert_eq!(w.grid_mismatches(), 0, "{g} tick {tick}");
        }
        let c = w.counts();
        left += c.effects;
        assert_eq!(c.effects_stopped, 0, "{g}");
        hit += struck.len();
        burnt += alight.len();
        dead += inactive(&w) - before;
        for (i, t) in w.things.iter().enumerate() {
            if let Body::Car(car) = t.body {
                wrecks += (set_off.contains(&i)
                    && matches!(
                        t.state,
                        0x04 | 0x08 | 0x0C | 0x10 | 0x14 | 0x1F | 0x27 | 0x2B
                    )
                    && car.health == -1) as usize;
                if let Status::Stopped(why) = car.status {
                    *ends.entry(format!("{why:?}")).or_insert(0) += 1;
                }
            }
        }
    }
    println!("vehicles blown up: {blown}; effect records in use after the first tick: {blasts}; most at once in a mission: {peak}; left after 400 ticks: {left}; last tick with any: {last_smoke}");
    println!("people thrown by a blast: {hit}; more people inactive at the end: {dead}; vehicles stopped: {ends:?}");
    println!("with a driver: {driven}; people alight: {burnt}; wrecks at the end: {wrecks}");
    assert_eq!((blown, blasts, peak, left, last_smoke, hit, dead), BLASTS);
    // Every one of them burns its hundred ticks down and ends a wreck; none stops.
    assert!(ends.is_empty(), "{ends:?}");
    assert_eq!(wrecks, blown);
    assert_eq!((driven, burnt), BURNT);
}
const BLASTS: (usize, usize, usize, usize, usize, usize, usize) = (214, 214, 128, 0, 30, 28, 32);
/// 112 of the vehicles have a driver, and the 20 saved passengers ride in them:
/// each is thrown out alight, one a tick.
const BURNT: (usize, usize) = (112, 132);

/// Bullets on the real maps. Nobody fires in the saved missions, so this test
/// does: one bullet (effect state 0x1D, range 20 steps) from every person in
/// play, from where they stand and the way they face, level. It is an
/// exercise of the ported flight, solid-point test and hit test on real
/// data — not a claim about where the original starts a bullet.
#[test]
fn bullets_on_the_real_maps() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    assert_ne!(anims.anims[0x17E], 0);
    let (mut fired, mut full, mut short, mut wounded, mut worn) = (0, 0, 0, 0, 0);
    let mut reads = (0, 0);
    for g in &games {
        let w0 = load_world(&dir, g, &anims).unwrap();
        let shooters: Vec<Thing> = people(&w0)
            .filter(|t| t.flags & (flag::OUT | flag::DOWN) == 0)
            .copied()
            .collect();
        // One world per bullet would be slow: fire them one after another in the same
        // world, each resolved by its own tick of the effects alone.
        let mut w = load_world(&dir, g, &anims).unwrap();
        let before = w.surface().unanswerable_reads();
        for s in &shooters {
            let health = |w: &World| -> i64 {
                w.things
                    .iter()
                    .map(|t| match t.body {
                        Body::Ped(p) => p.health as i16 as i64,
                        Body::Car(c) => c.health as i64,
                        _ => 0,
                    })
                    .sum()
            };
            let had = health(&w);
            let e = w
                .make_shot((s.x, s.y, s.z), (s.facing, 0), 20, s.ptr, 0x1D)
                .expect("a free record");
            w.resolve_effects_for_test();
            let mark = w.things[e];
            assert_eq!(mark.state, 0x1F, "{g}");
            fired += 1;
            // How far it got, in whole steps (the mark is put up to 32 off).
            let (dx, dy) = ((mark.x - s.x) as f64, (mark.y - s.y) as f64);
            let steps = ((dx * dx + dy * dy).sqrt() / 128.0).round() as i32;
            full += (steps >= 20) as usize;
            short += (steps < 20) as usize;
            let lost = had - health(&w);
            wounded += (lost > 0) as usize;
            worn += lost;
            // Let the mark play out so the record is free again.
            for _ in 0..40 {
                w.resolve_effects_for_test();
            }
            assert!(w.things[e].freed, "{g}: the mark never ends");
            assert_eq!(w.grid_mismatches(), 0, "{g}");
        }
        let after = w.surface().unanswerable_reads();
        reads = (reads.0 + after.0 - before.0, reads.1 + after.1 - before.1);
        assert_eq!(w.stray_makers(), 0, "{g}");
    }
    println!("bullets fired: {fired}; flew the full 20 steps: {full}; stopped short: {short}; bullets that took health off someone or some vehicle: {wounded} ({worn} points)");
    println!("tile reads off the map / past its file while flying: {reads:?}");
    assert_eq!((fired, full, short, wounded, worn, reads), BULLETS);
}
const BULLETS: (usize, usize, usize, usize, i64, (u32, u32)) =
    (7854, 3160, 4694, 1452, 1579, (0, 0));

/// The 36 people saved with a weapon in hand, ordered to shoot (0x31EC0) at a
/// point three tiles ahead of them, level with the muzzle. Nothing ported gives
/// that order yet, so the test does; from there on it is the ported path: the
/// firing state, the firing count, the weapons loop, the shots.
#[test]
fn people_with_a_weapon_in_hand_fire_it() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    // weapon type → (weapons, rounds spent)
    let mut by_type: BTreeMap<u8, (usize, i64)> = BTreeMap::new();
    let (mut shots, mut longest) = (0, 0);
    let (mut armed, mut stopped, mut hurt) = (0, 0, 0);
    for g in &games {
        let mut w = load_world(&dir, g, &anims).unwrap();
        let (mut guns, mut shooters) = (Vec::new(), Vec::new());
        for i in 0..w.things.len() {
            let Body::Ped(p) = w.things[i].body else {
                continue;
            };
            let Some(j) = w.index_of(p.in_hand).filter(|_| p.in_hand != 0) else {
                continue;
            };
            let Body::Weapon(wp) = w.things[j].body else {
                panic!("{g}: +0x44 is not a weapon")
            };
            assert_eq!(
                wp.holder, w.things[i].ptr,
                "{g}: in hand but held by another"
            );
            let t = w.things[i];
            let (x, y) = syn_engine::math::step_along(t.x, t.y, t.facing, 0x300);
            w.shoot_at(i, (x, y, t.z + 0x80));
            assert_eq!(w.things[i].state, 0x2B, "{g}");
            shooters.push(i);
            guns.push((j, wp.ammo));
            armed += 1;
        }
        let health = |w: &World| -> i64 {
            people(w)
                .map(|t| t.ped().unwrap().health as i16 as i64)
                .sum()
        };
        let had = health(&w);
        w.tick();
        hurt += had - health(&w);
        shots += w.counts().effects;
        for (j, ammo) in guns {
            let Body::Weapon(wp) = w.things[j].body else {
                unreachable!()
            };
            let e = by_type.entry(w.things[j].state).or_insert((0, 0));
            e.0 += 1;
            e.1 += (ammo - wp.ammo) as i64;
            stopped += (wp.status != Status::Ok) as usize;
        }
        assert_eq!(w.grid_mismatches(), 0, "{g}");
        // How long the firing state lasts with the real animations: the stay
        // this test began. (Some fire again later: they have noticed someone.)
        let mut still: Vec<usize> = shooters.clone();
        for tick in 1..=60 {
            still.retain(|&i| w.things[i].state == 0x2B);
            if !still.is_empty() {
                longest = longest.max(tick);
            }
            for &i in &shooters {
                assert_eq!(w.things[i].ped().unwrap().status, Status::Ok, "{g}");
            }
            w.tick();
        }
        assert!(still.is_empty(), "{g}: still firing");
    }
    println!("ticks the longest stay in the firing state lasted: {longest}");
    println!("people with a weapon in hand: {armed}; by weapon type (weapons, rounds spent): {by_type:?}; shots in the air after the tick: {shots}; weapons stopped: {stopped}; health lost by people: {hurt}");
    let flat: Vec<(u8, usize, i64)> = by_type.iter().map(|(k, v)| (*k, v.0, v.1)).collect();
    assert_eq!((armed, shots, stopped, hurt, longest), FIRED);
    assert_eq!(flat, FIRED_BY_TYPE);
}
// Type 4 makes 7 bullets a round, type 6 five a tick: 14 + 23 + 25 + 6 = 68.
const FIRED: (usize, usize, usize, i64, usize) = (36, 68, 0, 3, 3);
const FIRED_BY_TYPE: &[(u8, usize, i64)] = &[(4, 2, 2), (5, 23, 23), (6, 5, 25), (9, 6, 6)];

/// Mission start-up against what the running original shows for GAME06 started
/// in a new game (read out of DOSBox, see docs/RE-NOTES.md): which records are
/// freed, who gets what, and in which weapon records.
#[test]
fn start_up_matches_the_original_on_game06() {
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut w = load_world(&dir, "GAME06.DAT", &anims).unwrap();
    w.begin_mission(6, &syn_engine::start::Start::new_game());
    assert_eq!(w.grid_mismatches(), 0);
    let person = |n: usize| w.thing_at((2 + 92 * n) as u16);
    let weapon = |n: usize| w.thing_at((38242 + 36 * n) as u16);
    // The player's four agents: kind 0x402, health 16, pace 40, one type-2 weapon
    // with 12 rounds each, in weapon records 0..=3.
    for n in 0..4 {
        let t = person(n).unwrap();
        let p = t.ped().unwrap();
        assert_eq!(
            (p.kind, p.health, p.base_speed, p.own_speed, t.state),
            (0x402, 16, 40, 40, 0)
        );
        assert_eq!(p.weapon as usize, 38242 + 36 * n);
        let g = weapon(n).unwrap();
        let Body::Weapon(x) = g.body else {
            unreachable!()
        };
        assert_eq!(
            (g.state, x.ammo, x.holder, x.owner, x.next),
            (2, 12, t.ptr, t.ptr, 0)
        );
        assert_eq!(
            (g.x, g.y, g.z, g.flags),
            (t.x, t.y, t.z, flag::OUT | flag::LINKED)
        );
    }
    // The other four agent records are freed.
    assert!((4..8).all(|n| person(n).is_none()));
    // Three computer players, eight records each from 8, 16 and 24; record 20 is not
    // an agent and is left alone. The rest: kind 0x1402, upgrades 0xAAA, health 16,
    // pace 48, a type-4 weapon in records 16..=38, in record order.
    let agents: Vec<usize> = (8..32).filter(|&n| n != 20).collect();
    for (k, &n) in agents.iter().enumerate() {
        let t = person(n).unwrap();
        let p = t.ped().unwrap();
        assert_eq!(
            (p.kind, p.mods, p.health, p.base_speed),
            (0x1402, 0xAAA, 16, 48),
            "person {n}"
        );
        assert_eq!(p.weapon as usize, 38242 + 36 * (16 + k), "person {n}");
        let g = weapon(16 + k).unwrap();
        let Body::Weapon(x) = g.body else {
            unreachable!()
        };
        // 11 rounds: a full load. (In the original the computer player's own
        // routine cuts it to a quarter, 2, in its first pass: `minds`.)
        assert_eq!((g.state, x.ammo, x.holder), (4, 11, t.ptr), "person {n}");
    }
    assert_eq!(person(20).unwrap().ped().unwrap().kind, 0x801);
    // Weapons in use: 66, as in the original.
    let in_use = w
        .things
        .iter()
        .filter(|t| matches!(t.body, Body::Weapon(_)) && !t.freed)
        .count();
    assert_eq!(in_use, 66);
}

/// Start-up on every mission: nothing breaks, and the totals are pinned.
#[test]
fn start_up_on_every_mission() {
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let (mut freed, mut fielded, mut computer, mut weapons) = (0, 0, 0, (0, 0));
    let (mut minds, mut refilled) = (std::collections::BTreeMap::new(), (0, 0));
    let mut endings = std::collections::BTreeMap::new();
    for g in &games {
        let mut w = load_world(&dir, g, &anims).unwrap();
        let count = |w: &World| {
            (
                people(w).filter(|t| !t.freed).count(),
                w.things
                    .iter()
                    .filter(|t| matches!(t.body, Body::Weapon(_)) && !t.freed)
                    .count(),
            )
        };
        let before = count(&w);
        w.begin_mission(0, &syn_engine::start::Start::new_game());
        let after = count(&w);
        assert_eq!(w.grid_mismatches(), 0, "{g}");
        freed += before.0 - after.0;
        weapons = (weapons.0 + before.1, weapons.1 + after.1);
        for t in people(&w).filter(|t| !t.freed) {
            let kind = t.ped().unwrap().kind;
            fielded += (kind == 0x402) as usize;
            computer += (kind == 0x1402) as usize;
        }
        for _ in 0..100 {
            w.step();
        }
        *endings.entry(w.ending.flags).or_insert(0usize) += 1;
        assert_eq!(w.grid_mismatches(), 0, "{g} after 100 ticks");
        for (state, n) in w.minds_stopped() {
            *minds.entry(state).or_insert(0) += n;
        }
        // The computer players' routine refills its agents' first weapon every pass.
        for t in people(&w).filter(|t| !t.freed && t.flags & 0x100 == 0) {
            let p = t.ped().unwrap();
            // (Bit 5 is put on a person an objective says to win over, every
            // pass: one of these agents is such a person.)
            if p.kind & !0x20 == 0x1402 {
                let gun = w.thing_at(p.weapon).unwrap();
                let Body::Weapon(g) = gun.body else {
                    panic!("{g}")
                };
                refilled.0 += 1;
                refilled.1 +=
                    (g.ammo == [0, 12, 3, 0, 2, 12, 124, 1, 249, 7][gun.state as usize]) as usize;
            }
        }
    }
    println!("computer agents' routines stopped, by state: {minds:?}; standing agents with a refilled first weapon: {refilled:?}");
    println!("outcome byte after 100 passes, missions: {endings:?}");
    // After a hundred passes with the new game's team of four standing where
    // it is put: 55 missions are open; four have no objective at all (GAME90,
    // 91, 98, 99) and are done on their first pass; and on GAME37 the team is
    // shot dead by a computer player's agent within 53 passes — lost.
    assert_eq!(
        endings.into_iter().collect::<Vec<_>>(),
        [(1, 55), (3, 4), (5, 1)]
    );
    assert_eq!(
        (minds.into_iter().collect::<Vec<_>>().as_slice(), refilled),
        MINDS
    );
    println!("agent records freed: {freed}; player agents fielded: {fielded}; computer agents: {computer}; weapons in use before and after: {weapons:?}");
    assert_eq!((freed, fielded, computer, weapons), START_UP);
}
const START_UP: (usize, usize, usize, (usize, usize)) = (240, 240, 927, (2171, 3227));
/// After 100 passes: (state, routines left there) — none —, and (computer agents up, of
/// those whose first weapon holds exactly a quarter load: one has just fired a round).
const MINDS: (&[(u8, usize)], (usize, usize)) = (&[], (923, 922));

/// The train on GAME06 against a recording of the original (804 dumps of the
/// mission buffer over about 520 ticks, `re/dosmem.py record`): the leading
/// vehicle's y took 289 different values in turn — down the line from 19200 to
/// 3060, a wait, and back — and its driver (person 170) went through the states
/// below. Waiting is states 0x2A and 0x0D, 50 ticks each.
#[test]
fn the_train_on_game06_runs_as_in_the_original() {
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut w = load_world(&dir, "GAME06.DAT", &anims).unwrap();
    w.begin_mission(6, &syn_engine::start::Start::new_game());
    let (mut ys, mut states) = (Vec::new(), Vec::new());
    for _ in 0..620 {
        w.step();
        let (car, driver) = (
            w.thing_at(23554 + 42).unwrap(),
            w.thing_at(2 + 92 * 170).unwrap(),
        );
        if ys.last() != Some(&car.y) {
            ys.push(car.y);
        }
        if states.last() != Some(&driver.state) {
            states.push(driver.state);
        }
    }
    assert!(ys.len() >= TRAIN.0);
    let hash = ys[..TRAIN.0]
        .iter()
        .flat_map(|y| y.to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        });
    assert_eq!((ys[0], ys[TRAIN.0 - 1], hash), (19200, 19200, TRAIN.1));
    assert_eq!(states[..11], [13, 1, 3, 1, 42, 13, 1, 3, 1, 42, 13]);
}
/// From the recording: how many values, and their FNV-1a hash (as little-endian words).
const TRAIN: (usize, u64) = (289, 0x7157_f96b_2dd6_ae2f);

/// GAME06 for 531 and for 779 passes of the main loop. Both states were
/// compared with a recording of the original, record by record (446 records;
/// people in 29 fields): no difference, as in 752 of the 777 other states up
/// to the second (the rest were copies taken in the middle of a tick). By
/// 531 the computer players' agents have crossed the map to the player's
/// first agent, and two of them have shot it down to 2 health. On the next
/// tick a passer-by takes fright (0x31830); by 779 the agent is dead and
/// passers-by have run from the shooting.
#[test]
fn game06_is_the_original_for_779_ticks() {
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut w = load_world(&dir, "GAME06.DAT", &anims).unwrap();
    w.begin_mission(6, &syn_engine::start::Start::new_game());
    let mut seen = Vec::new();
    for tick in 1..=779 {
        w.step();
        if tick == 531 || tick == 779 {
            let mut text = String::new();
            w.snapshot(&mut text);
            let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
            });
            let health = w.thing_at(2).unwrap().ped().unwrap().health;
            println!("GAME06 after {tick}: rng {:04x}, hash {hash:016x}, first agent's health {health}, routines left {:?}", w.rng.0, w.minds_stopped());
            seen.push((w.rng.0, hash, health));
        }
    }
    assert_eq!(seen, [GAME06_531, GAME06_779]);
}
const GAME06_531: (u16, u64, u16) = (0x128D, 0xDDE6_30BC_5A1A_878C, 2);
const GAME06_779: (u16, u64, u16) = (0xCB42, 0x2BC5_5FD6_2A88_A834, 0xFFF5);

/// The player's hand shaken at random on every mission: clicks anywhere on
/// the screen, on anything and on pointers that name nothing a click could be
/// on, keys, buttons held and let go. Nothing here is a claim about the
/// original; the test is that the engine takes whatever a screen could hand
/// it — no panic, the tile lists whole — and that it is the same every time.
#[test]
fn the_hand_shaken_at_random() {
    let Some(got) = shaken(true) else { return };
    assert_eq!(got, SHAKEN);
}

/// The same, but with only what the original's own picking can name: a
/// person, a vehicle, a weapon that is drawn, each in its own place, or
/// nothing. Whoever stops here stops on orders the game itself could give.
#[test]
fn the_hand_shaken_within_reason() {
    let Some(got) = shaken(false) else { return };
    assert_eq!(got, SHAKEN_SANE);
}

/// (orders given, things stopped at the end, the hashes folded together).
fn shaken(wild: bool) -> Option<(usize, usize, u64)> {
    use syn_engine::command::{Button, Input, Ui};
    use syn_engine::Body;
    let (dir, games, anims) = setup()?;
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let (mut orders, mut stopped, mut hash) = (BTreeMap::new(), 0, 0u64);
    for g in &games {
        let mut w = load_world(&dir, g, &anims).unwrap();
        w.begin_mission(0, &syn_engine::start::Start::new_game());
        let (mut ui, _) = Ui::begin(&w);
        // (The hand to the letter: what is put right in it has its own tests, and this stays
        // the number it was.)
        ui.exact = true;
        for _ in 0..500 {
            // Something to be over. Wild: a thing of the world, whatever it
            // is, in each of the places — or a pointer made up. Otherwise a
            // drawn thing of the place's own kind (0 people, 1 vehicles,
            // 2 weapons), or nothing.
            let some = |next: &mut dyn FnMut(u64) -> u64, place: u8| {
                if wild {
                    return match next(4) {
                        0 => 0,
                        1 => next(0x1_0000) as u16,
                        _ => w.things[next(w.things.len() as u64) as usize].ptr,
                    };
                }
                let fits = |t: &&syn_engine::Thing| {
                    t.visible()
                        && match t.body {
                            Body::Ped(_) => place == 0,
                            Body::Car(_) => place == 1,
                            Body::Weapon(_) => place == 2,
                            _ => false,
                        }
                };
                let n = w.things.iter().filter(fits).count() as u64;
                match next(3) {
                    0 => 0,
                    _ if n == 0 => 0,
                    _ => {
                        w.things
                            .iter()
                            .filter(fits)
                            .nth(next(n) as usize)
                            .unwrap()
                            .ptr
                    }
                }
            };
            let (person, vehicle, weapon) =
                (some(&mut next, 0), some(&mut next, 1), some(&mut next, 2));
            // The last found while drawing is one of the three (0x60B10).
            let found: Vec<u16> = [person, vehicle, weapon]
                .into_iter()
                .filter(|&p| p != 0)
                .collect();
            let last = match (wild, found.len()) {
                (true, _) => some(&mut next, 3),
                (false, 0) => 0,
                (false, n) => found[next(n as u64) as usize],
            };
            let inp = Input {
                destruct: next(60) == 0,
                pick_key: (next(12) == 0).then(|| next(6) as u16),
                reinforce: false,
                transport: false,
                mouse: (next(640) as u16, next(400) as u16),
                person,
                vehicle,
                weapon,
                last,
                at: (next(0x8000) as i16, next(0x6000) as i16, next(0x600) as i16),
            };
            for b in [Button::Left, Button::Right] {
                match next(6) {
                    0 | 1 => ui.press(b, (next(640) as u16, next(400) as u16)),
                    2 | 3 => ui.release(b),
                    _ => {}
                }
            }
            let (order, _) = w.command(&mut ui, &inp);
            if order.code != 0 {
                *orders.entry(order.code).or_insert(0usize) += 1;
                w.order(0, order);
            }
            w.step();
            ui.end_pass(&w);
        }
        assert_eq!((w.grid_mismatches(), w.tick), (0, 500), "{g}");
        if std::env::var_os("SHAKEN_WHY").is_some() {
            for t in &w.things {
                let st = match &t.body {
                    syn_engine::Body::Ped(p) => Some(p.status),
                    _ => None,
                };
                if let Some(syn_engine::Status::Stopped(why)) = st {
                    println!("{g}: person state {:#x} {why:?}", t.state);
                }
            }
        }
        let c = w.counts();
        stopped += c.people_stopped + c.vehicles_stopped + c.weapons_stopped + c.effects_stopped;
        hash = hash.rotate_left(7) ^ w.hash();
    }
    println!(
        "wild {wild}: orders given, by code: {orders:?}; things stopped at the end: {stopped}; hash {hash:#x}"
    );
    // Pinned by the callers, so that a change in what the hand or the engine
    // does shows.
    Some((orders.values().sum(), stopped, hash))
}
// An agent told to go for something else while in a state that takes no
// orders gets the new object all the same (0x25A10 writes +0x2C for orders
// 4, 5 and 9 — see 0x25E6B, 0x261F5), so the state it is in — 6, getting in,
// or 9, picking up — can find a weapon or a person where it expects a
// vehicle, or the other way round. The states are ported to read such a
// record as the original does for as long as that reads the same from any
// record; only where a record of the wrong kind would have to be written
// does the engine stop the agent. In these runs nobody gets that far.
const SHAKEN_SANE: (usize, usize, u64) = (16_031, 0, 0x18588e2887419ca5);
const SHAKEN: (usize, usize, u64) = (15_292, 213, 0x9647b472bb21069e);

/// The point of the map under the mouse, against the running original: 620
/// places of the mouse over twelve views of the first mission's map, each
/// with what 0x11EA0 left there (`re/dospick.py rec`; tests/data).
#[test]
fn the_point_under_the_mouse_is_the_originals() {
    use syn_engine::pick::{of_screen, Picker};
    let Some(dir) = syn_formats::data_dir_for_tests() else {
        return;
    };
    let load = |f: &str| syn_formats::load(&dir, f).unwrap();
    let map = syn_formats::map::Map::parse(&load("MAP01.DAT")).unwrap();
    let surface = syn_engine::Surface::new(Default::default(), map, &load("COL01.DAT")).unwrap();
    let tiles = syn_formats::tiles::TileSet::parse(&load("HBLK01.DAT")).unwrap();
    let mut places = 0;
    for line in include_str!("data/pick_game01.txt").lines() {
        let v: Vec<i32> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let mut p = Picker {
            piece: v[4] as u16,
            ground: 0,
        };
        let at = of_screen((v[0] as i16, v[1] as i16), (v[2] as u16, v[3] as u16));
        let got = p.point(at, &surface, &tiles);
        let mine = [
            got.at.0 as i32,
            got.at.1 as i32,
            got.at.2 as i32,
            p.piece as i32,
            got.ground as i32,
        ];
        assert_eq!(mine, v[5..], "{line}");
        places += 1;
    }
    assert_eq!(places, 620);
}

/// The panel as every mission starts: the hand's first passes with the
/// mouse on the map, then the drawing — buttons, agents, the line of words
/// and the scanner — painted with the game's own pictures and letters.
/// The first mission's is what the original was seen to draw (to the pixel,
/// in copies of its screen page: docs/RE-NOTES.md, pass 45) wherever that
/// was looked at; the rest is pinned so that a change shows.
#[test]
fn the_panel_as_every_mission_starts() {
    use syn_engine::command::{Input, Ui};
    use syn_engine::{panel, scanner};
    use syn_formats::{font::PanelFont, image::Indexed, sprite};
    let Some((dir, games, anims)) = setup() else {
        return;
    };
    let load = |f: &str| syn_formats::load(&dir, f).unwrap();
    let bank = sprite::SpriteBank::new(
        &load("HSPR-0.TAB"),
        load("HSPR-0.DAT"),
        sprite::Encoding::Planar8,
    )
    .unwrap();
    let font = PanelFont::new(load("HREQ.DAT")).unwrap();
    assert_eq!(font.sets(), 3);
    let art = panel::Art {
        anims: &anims,
        bank: &bank,
        font: &font,
    };
    let on_map = Input {
        mouse: (384, 200),
        ..Input::default()
    };
    let (mut hash, mut said) = (0xcbf2_9ce4_8422_2325u64, BTreeMap::new());
    for g in &games {
        let mut w = load_world(&dir, g, &anims).unwrap();
        w.begin_mission(0, &syn_engine::start::Start::new_game());
        let (mut ui, _) = Ui::begin(&w);
        let mut picture = Indexed::new(panel::WIDTH, panel::HEIGHT);
        panel::paint(&mut picture, &Ui::first_draws(), &w, &[0], art).unwrap();
        for pass in 0..4 {
            let (order, _) = w.command(&mut ui, &on_map);
            if order.code != 0 {
                w.order(w.ending.local, order);
            }
            ui.after_tick();
            let pieces = ui.draw(&w);
            let scanned = w.scan(&mut ui);
            // The last pass's passing pieces stay on for the hash.
            let kept: Vec<_> = pieces
                .into_iter()
                .filter(|d| pass == 3 || !d.passing())
                .collect();
            panel::paint(&mut picture, &kept, &w, &[0], art).unwrap();
            // The pointer's routine (the mouse on the bare map) and the
            // line of words.
            let pointed = w.point(&mut ui, &on_map);
            if pass == 3 {
                panel::paint_in(&mut picture, scanner::WINDOW, &scanned, &w, &[0], art).unwrap();
                panel::paint(&mut picture, &pointed, &w, &[0], art).unwrap();
                assert_eq!(ui.pointer, syn_engine::pointer::shape::MAP);
            }
        }
        if g == "GAME01.DAT" {
            assert_eq!(&w.words.agent, b"                ");
            assert_eq!(&w.words.aim, b"  ASSASSINATE   ");
            assert_eq!(ui.scanner_scale, 8);
        }
        let aim = String::from_utf8_lossy(&w.words.aim).trim().to_string();
        *said.entry(aim).or_insert(0usize) += 1;
        for &px in &picture.pixels {
            hash = (hash ^ px as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    println!("missions by what they first ask for: {said:?}; hash {hash:#x}");
    assert_eq!(hash, PANELS);
}
const PANELS: u64 = 0xe046_5ba6_0a7c_06e0;

/// The map's part of the screen 46 passes into the first mission, the
/// mouse at rest on the map: the tiles of the view the mission starts with,
/// the four agents, the marks over them. The number is the hash of the
/// original's own page at that moment (a copy taken with `re/dosshot.py`,
/// pass count 44984, random numbers 0x88A7: docs/RE-NOTES.md, pass 47) —
/// every pixel right of the panel's edge.
#[test]
fn the_first_missions_map_is_the_originals() {
    use syn_engine::command::{Input, Ui};
    use syn_engine::screen;
    use syn_formats::{image::Indexed, sprite, tiles::TileSet};
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let load = |f: &str| syn_formats::load(&dir, f).unwrap();
    let bank = sprite::SpriteBank::new(
        &load("HSPR-0.TAB"),
        load("HSPR-0.DAT"),
        sprite::Encoding::Planar8,
    )
    .unwrap();
    let tiles = TileSet::parse(&load("HBLK01.DAT")).unwrap();
    let mut w = load_world(&dir, "GAME01.DAT", &anims).unwrap();
    w.begin_mission(1, &syn_engine::start::Start::new_game());
    let (mut ui, asked) = Ui::begin(&w);
    let at_rest = Input {
        mouse: (419, 166),
        ..Input::default()
    };
    // The view the mission starts with: the first agent brought into it.
    let view = asked.view(&w).unwrap();
    assert_eq!(view, (150, 76));
    // Passes until the random numbers are the copy's.
    let mut passes = 0;
    while w.rng.0 != 0x88A7 && passes < 200 {
        if passes > 0 {
            let (order, _) = w.command(&mut ui, &at_rest);
            if order.code != 0 {
                w.order(w.ending.local, order);
            }
        }
        w.step();
        // The pass's drawing: the marks first, then the panel's.
        ui.after_tick();
        w.marks(&mut ui, view, &anims);
        ui.drawn(&w);
        passes += 1;
    }
    assert_eq!(passes, FIRST_MAP.0);
    // The copy is taken before that pass's drawing: the last one is undone
    // for the blink, and the marks stand as the copy has them (their frames
    // and the blink's count are not in a copy of the mission; the original
    // had 45 and 8650, 8233, 8238, 8242).
    assert_eq!(ui.blink, 46);
    ui.blink = 45;
    ui.marks = [8650, 8233, 8238, 8242];
    let mut page = Indexed::new(screen::WIDTH, screen::HEIGHT);
    let mut blocks = Default::default();
    let mut tiles = screen::Tiles::new(&w.surface, &tiles, &mut blocks);
    screen::background(&mut page, view, &mut tiles);
    let back = page.clone();
    let things = w.things_drawn(view, &[0], &anims);
    screen::paint(&mut page, &back, &things, &bank, &mut tiles);
    let marks = w.marks(&mut ui, view, &anims);
    screen::paint(&mut page, &back, &marks, &bank, &mut tiles);
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for y in 0..screen::HEIGHT {
        for x in 129..screen::WIDTH {
            hash = (hash ^ page.pixels[y * screen::WIDTH + x] as u64)
                .wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(hash, FIRST_MAP.1, "{hash:#x}");
}
const FIRST_MAP: (u32, u64) = (46, 0x8ff5_f201_58cd_3d92);

/// The first mission's view moved as the original moved it: three runs
/// recorded from the running game with `re/dosview.py` (docs/RE-NOTES.md,
/// pass 48), the mouse held at an edge and the view read every pass. The
/// limits are the mission file's (78, 42) to (151, 99) — and the original
/// goes a step past three of them, as here.
#[test]
fn the_first_missions_view_moves_as_the_originals() {
    use syn_engine::view::Arrows;
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let w = load_world(&dir, "GAME01.DAT", &anims).unwrap();
    assert_eq!(w.view_limits, [78, 42, 151, 99]);
    // The mouse; the view the run starts from; a view each time it has
    // changed after a pass (0x1E400 twice); and passes it then stayed for.
    type Run = ((u16, u16), (i16, i16), &'static [(i16, i16)], usize);
    let runs: [Run; 3] = [
        // The left edge: down the screen's left to the greatest y, along
        // it, and past the least x.
        (
            (0, 199),
            (138, 88),
            &[
                (136, 90),
                (134, 92),
                (132, 94),
                (130, 96),
                (128, 98),
                (125, 99),
                (121, 99),
                (117, 99),
                (113, 99),
                (109, 99),
                (105, 99),
                (101, 99),
                (97, 99),
                (93, 99),
                (89, 99),
                (85, 99),
                (81, 99),
                (77, 99),
            ],
            26,
        ),
        // The lower edge.
        (
            (299, 398),
            (90, 54),
            &[
                (92, 56),
                (94, 58),
                (96, 60),
                (98, 62),
                (100, 64),
                (102, 66),
                (104, 68),
                (106, 70),
                (108, 72),
                (110, 74),
                (112, 76),
                (114, 78),
                (116, 80),
                (118, 82),
                (120, 84),
                (122, 86),
                (124, 88),
                (126, 90),
                (128, 92),
                (130, 94),
                (132, 96),
                (134, 98),
                (137, 99),
                (141, 99),
                (145, 99),
                (149, 99),
                (151, 99),
            ],
            17,
        ),
        // The right edge, past the greatest x.
        (
            (638, 199),
            (89, 87),
            &[
                (91, 85),
                (93, 83),
                (95, 81),
                (97, 79),
                (99, 77),
                (101, 75),
                (103, 73),
                (105, 71),
                (107, 69),
                (109, 67),
                (111, 65),
                (113, 63),
                (115, 61),
                (117, 59),
                (119, 57),
                (121, 55),
                (123, 53),
                (125, 51),
                (127, 49),
                (129, 47),
                (131, 45),
                (133, 43),
                (136, 42),
                (140, 42),
                (144, 42),
                (148, 42),
                (152, 42),
            ],
            17,
        ),
    ];
    for (mouse, from, moves, stays) in runs {
        let pass = |v| {
            w.scroll(
                w.scroll(v, mouse, Arrows::default()),
                mouse,
                Arrows::default(),
            )
        };
        let mut view = from;
        for (n, &next) in moves.iter().enumerate() {
            view = pass(view);
            assert_eq!(view, next, "mouse {mouse:?}, pass {n}");
        }
        for _ in 0..stays {
            assert_eq!(pass(view), view, "mouse {mouse:?}, at rest");
        }
    }
}

/// The scanner's ring makes its sound on the original's passes. From the
/// first mission's file alone, with the mouse at rest: the engine comes to
/// the random-number state a recording of the original began with (0x79B2,
/// some 35 passes into a new mission — `re/doshand.py rec` with nothing
/// done, recording sr1; docs/RE-NOTES.md, pass 49) with the ring's spread
/// and the blink's count the original had then (0 and 34), and from there
/// the ring starts again — sample 0x11 asked for — every 34 passes. The
/// original's looks showed the mark in its passes 34, 68, 102, 136 and 170
/// after that copy; a look shows what its own pass's drawing asked for, or
/// the drawing before.
#[test]
fn the_scanners_ring_sounds_on_the_originals_passes() {
    use syn_engine::command::{Input, Ui};
    use syn_engine::panel::Draw;
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut w = load_world(&dir, "GAME01.DAT", &anims).unwrap();
    w.begin_mission(1, &syn_engine::start::Start::new_game());
    let (mut ui, asked) = Ui::begin(&w);
    w.view = asked.view(&w).unwrap();
    let at_rest = Input {
        mouse: (78, 358),
        ..Input::default()
    };
    // The passes whose drawing asks for the ring's sound, and the pass the
    // copy's random numbers are reached at.
    let (mut rings, mut copy) = (Vec::new(), None);
    for pass in 1..=220u32 {
        if pass > 1 {
            let (order, _) = w.command(&mut ui, &at_rest);
            if order.code != 0 {
                w.order(w.ending.local, order);
            }
        }
        w.step();
        ui.after_tick();
        if w.rng.0 == 0x79B2 && copy.is_none() {
            // A copy is taken before its pass's drawing.
            assert_eq!((ui.pulse, ui.blink), (0, 34));
            copy = Some(pass);
        }
        ui.draw(&w);
        if w.scan(&mut ui).contains(&Draw::Sound { sample: 0x11 }) {
            rings.push(pass);
        }
    }
    let copy = copy.expect("the copy's random numbers are reached");
    assert_eq!(copy, 35);
    let after: Vec<u32> = rings
        .iter()
        .filter(|&&p| p >= copy)
        .map(|p| p - copy)
        .collect();
    assert_eq!(after, [33, 67, 101, 135, 169], "rings at {rings:?}");
    for (drawn, look) in after.iter().zip([34, 68, 102, 136, 170]) {
        assert!(look - drawn <= 1);
    }
}

#[test]
fn a_new_game_reaches_the_originals_second_day() {
    // From nothing but the files: the new game (the generator at 0), its
    // first mission, the player's hand left alone. The original, started and
    // left alone the same way, was copied 13 passes into its second day
    // (`syndump newgame`). How many passes its menus had counted before the
    // mission began is not in any file: of the 1008 counts there can be,
    // 636 is the one with which everything below is the copy's.
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    use syn_engine::newgame::{territory_of, NewGame};
    let new_game = NewGame::first();
    let mut w = load_world(&dir, "GAME01.DAT", &anims).unwrap();
    w.begin_mission(1, &new_game.start());
    let mut calendar = new_game.calendar(territory_of(1).unwrap());
    calendar.count = 636;
    w.calendar = Some(calendar);
    (0..386).for_each(|_| w.step());
    let c = w.calendar.as_ref().unwrap();
    // The copy sits in the wait before its pass is counted: 13 there.
    assert_eq!(
        (w.rng.0, c.day, c.year, c.count, c.money),
        (0x5BF4, 2, 85, 14, 30_000)
    );
    // At midnight four territories changed hands (18, 21, 23 and 27),
    // every mood rose by 2 and every population moved by up to 500.
    let owners: Vec<u8> = c.territories.iter().map(|t| t.owner).collect();
    let expect = [
        3, 2, 5, 3, 3, 1, 2, 6, 2, 6, 7, 1, 4, 7, 6, 6, 2, 2, 2, 5, 6, 7, 7, 4, 4, 2, 4, 5, 5, 7,
        7, 3, 5, 1, 6, 1, 1, 1, 6, 5, 5, 4, 7, 5, 5, 1, 2, 6, 4, 6,
    ];
    assert_eq!(owners, expect);
    assert!(c.territories.iter().all(|t| t.mood == 2 && t.tax == 30));
    let people: Vec<u32> = c.territories.iter().map(|t| t.people).collect();
    let expect = [
        45999988, 55999509, 58000030, 39999991, 54000384, 40000113, 54000242, 56000067, 58000260,
        48000045, 50000094, 52000239, 42000008, 52000305, 41999658, 44000435, 46000236, 56000357,
        58000398, 39999727, 49999872, 39999737, 49999850, 52000043, 54000452, 39999909, 41999942,
        44000455, 57999976, 43999873, 53999746, 55999891, 57999908, 44000165, 45999726, 47999887,
        58000320, 48000249, 57999882, 39999979, 41999604, 47999661, 46000214, 48000095, 42000368,
        48000401, 58000258, 39999771, 57999540, 48000397,
    ];
    assert_eq!(people, expect);
}

#[test]
fn computer_players_keep_what_a_mission_gave_them() {
    // Mission 7 and then 12, both with one computer player of eight
    // agents: the first gives each a time bomb and better legs, arms and
    // chest, the second neither. The original's roster, read after each
    // (re/dossave.py missions), has the bomb still, and its agents carry it
    // in the second mission; the upgrades are as that one says.
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut start = syn_engine::start::Start::new_game();
    for (mission, mods) in [("GAME07.DAT", 0xAAA), ("GAME12.DAT", 0)] {
        let mut w = load_world(&dir, mission, &anims).unwrap();
        w.begin_mission(0, &start);
        let (rosters, computer) = w.sides();
        assert_eq!(computer[..3], [false, true, false]);
        let agent = rosters[1][0];
        assert_eq!((agent.health, agent.mods, agent.place), (16, mods, 1));
        assert_eq!(agent.weapons[..3], [(4, 11), (12, 199), (0, 0)]);
        let theirs = |t: &&Thing| t.ped().is_some_and(|p| p.kind & 0x1002 == 0x1002);
        let armed: Vec<u8> = people(&w)
            .filter(theirs)
            .filter_map(|t| w.index_of(t.ped()?.weapon))
            .filter_map(|i| match w.things[i].body {
                Body::Weapon(g) => w.index_of(g.next).map(|n| w.things[n].state),
                _ => None,
            })
            .collect();
        assert_eq!(armed, [12; 8]);
        start.rosters = *rosters;
    }
}

#[test]
fn players_with_no_agents_of_their_own_take_whom_the_original_takes() {
    // Mission 21 has six players and agents for four. 0x15693 goes on looking behind
    // the people, where a byte of the thing records has the agents' bit: place 289,
    // which is 33 as the byte it is kept in. From a copy of the original's memory as
    // the mission begins (re/dosrevolt.py): records 33 to 35, passers-by in the file,
    // are agents with the rest, and one of the statics has health 50 with bit 12 on it.
    let Some((dir, _, anims)) = setup() else {
        return;
    };
    let mut w = load_world(&dir, "GAME21.DAT", &anims).unwrap();
    let before = people(&w).filter(|t| t.ped().is_some_and(|p| p.kind & 2 != 0));
    assert!(before.map(|t| (t.ptr - 2) / 92).all(|n| n < 32));
    w.begin_mission(21, &syn_engine::start::Start::new_game());
    let theirs: Vec<u16> = people(&w)
        .filter(|t| t.ped().is_some_and(|p| p.kind & 0x1000 != 0))
        .map(|t| (t.ptr - 2) / 92)
        .collect();
    assert_eq!(theirs, (8..32).chain(33..36).collect::<Vec<u16>>());
    let struck = w.things.iter().filter_map(|t| match &t.body {
        Body::Static(s) if s.health > 0x1000 => Some(s.health),
        _ => None,
    });
    assert_eq!(struck.collect::<Vec<_>>(), [0x1000 | 50]);
}
