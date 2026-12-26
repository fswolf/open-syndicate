//! The per-tick update of weapons: MAIN.EXE 0x3A970, run after the people.
//!
//! A weapon someone holds (+0x20) is put on that person's spot and takes
//! their heading. Then, by type (the state byte), it does its work if it is
//! the one in its holder's hand, and shows its lying-about animation if not.
//!
//! Ported: following the holder; every type when it is not in hand; firing
//! for types 2, 5, 9 (one bullet a tick), 4 (seven bullets, one round), 6 (five
//! bullets, five rounds), 7 (a beam) and 8 (four tongues of flame, four
//! rounds); the types that need no shot — 0x0B (tops its holder's health up to
//! 16 for one charge), 0x11..=0x13 (lose a charge a tick in hand, regain one
//! every fourth tick), 0x0C on the ground (a timer; a hit sets it off: an
//! effect of state 0x34 and the weapon is freed); type 1 in hand (effect
//! 0x32) and type 3 firing (a rocket, effect 0x2C).
//!
//! Left out: type 0x0A drains and recharges only in a network game (the
//! byte at 0x60B45, set by the network menu at 0x297D0 and by nothing
//! else). A weapon that fires asks for its sample first (0x10360).

use crate::{
    math::step_along,
    sound::sample::FIRED,
    tables::SIN,
    thing::{flag, kind, Body, Status, Weapon, Why},
    World,
};

/// The animation of each type when not in hand.
const LYING: [u16; 0x14] = [
    0, 0x16F, 0x170, 0x171, 0x172, 0x173, 0x174, 0x175, 0x176, 0x177, 0x178, 0x179, 0x17A, 0x17B,
    0x2EA, 0x2EA, 0x17C, 0x17D, 0x17D, 0x17D,
];

/// AR 0x3CAEF: the base animations of six kinds of people in the street, one
/// of which an agent behind a clone shield takes on.
const LOOKS: [u16; 6] = [0x272, 0x341, 0x6D0, 0x532, 0x601, 0x463];

/// How the weapon stands to its holder this tick.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Not the weapon in hand (or held by nobody, or spent).
    Idle,
    /// In hand.
    Ready,
    /// In hand, and the holder's +0x46 is running.
    Firing,
}

impl World {
    /// One round (or more) less.
    fn spend(&mut self, j: usize, n: i16) {
        let w = self.weapon_mut(j);
        w.ammo = w.ammo.wrapping_sub(n);
    }

    /// One shot from 128 above the weapon, its heading off by `fan` and by a
    /// random amount within `spread` (a draw only when spread is not 0).
    fn fire(&mut self, j: usize, spread: u16, fan: i16, shift: u32, state: u8) {
        let off = match spread {
            0 => 0,
            s => self.rng.below(s) as i16 - (s / 2) as i16,
        };
        let t = self.things[j];
        let heading = (t.facing as i16).wrapping_add(fan).wrapping_add(off) as u8;
        let range = (self.edition.kinds().reach[t.state as usize] >> shift) as u8;
        let from = (t.x, t.y, t.z.wrapping_add(0x80));
        let maker = self.weapon(j).holder;
        self.make_shot(from, (heading, t.aim), range, maker, state);
    }

    /// Type 8: four tongues of flame a tick, each started 160 ahead (along the
    /// nearest eighth of a turn) and 108 up, the k-th already moved on k times;
    /// a round each, whether or not a record was free.
    fn flames(&mut self, j: usize) {
        for k in 0..4 {
            let t = self.things[j];
            let eighth = t.facing.wrapping_add(0x10) & 0xE0;
            let ahead = |h: u8| ((SIN[h as usize] as i32 * 160) >> 8) as i16;
            let from = (
                t.x.wrapping_add(ahead(eighth)),
                t.y.wrapping_add(ahead(eighth.wrapping_add(64))),
                t.z.wrapping_add(0x6C),
            );
            let count = (self.edition.kinds().reach[t.state as usize] / 0x26) as u8;
            let maker = self.weapon(j).holder;
            if let Some(e) = self.make_shot(from, (t.facing, 0), count, maker, 0x20) {
                let (mut x, mut y) = (from.0, from.1);
                for _ in 0..k {
                    if let Body::Effect(f) = &mut self.things[e].body {
                        f.count = f.count.wrapping_sub(1);
                    }
                    let n = self.rng.below(0x0B) as i32 + 0x26;
                    (x, y) = step_along(x, y, t.facing, n);
                    (x, y) = (x.wrapping_add(self.wind.x), y.wrapping_add(self.wind.y));
                    if self.rng.below(3) == 0 {
                        self.anim_advance(e);
                    }
                }
                self.commit(e, x, y, from.2);
            }
            self.spend(j, 1);
        }
    }

    /// A charge back every fourth tick.
    fn recharge(&mut self, j: usize, full: i16) {
        let w = self.weapon_mut(j);
        if w.beat == 0 && w.ammo < full {
            w.ammo += 1;
        }
        w.beat = (w.beat + 1) & 3;
    }

    fn weapon(&self, j: usize) -> &Weapon {
        match &self.things[j].body {
            Body::Weapon(w) => w,
            _ => unreachable!("thing {j} is not a weapon"),
        }
    }

    fn weapon_mut(&mut self, j: usize) -> &mut Weapon {
        match &mut self.things[j].body {
            Body::Weapon(w) => w,
            _ => unreachable!("thing {j} is not a weapon"),
        }
    }

    fn stop_weapon(&mut self, j: usize, why: Why) {
        self.weapon_mut(j).status = Status::Stopped(why);
    }

    pub(crate) fn update_weapons(&mut self) {
        // (AR 0x1C9BB, as the scanner has been drawn.)
        if let Some(n) = &mut self.network {
            n.sight = -1;
        }
        for j in self.weapons.clone() {
            if self.things[j].freed || self.weapon(j).status != Status::Ok {
                continue;
            }
            let w = *self.weapon(j);
            let mut usage = Use::Idle;
            // How far a shot's heading may be off: 15 for a holder whose third
            // level group is at rest (0x30060).
            let mut spread = 0;
            if w.holder != 0 {
                // The original reads +0x44 and +0x46 of whatever the pointer hits.
                let Some(h) = self.thing_at(w.holder).copied() else {
                    self.stop_weapon(j, Why::Object(w.holder));
                    continue;
                };
                let Some(hp) = h.ped().copied() else {
                    self.stop_weapon(j, Why::Object(w.holder));
                    continue;
                };
                self.commit(j, h.x, h.y, h.z);
                (self.things[j].facing, self.things[j].aim) = (h.facing, h.aim);
                if hp.in_hand == self.things[j].ptr && w.ammo >= 0 {
                    usage = if hp.firing != 0 {
                        // 0x30060.
                        spread = (15 - hp.levels[2].pull(15)) as u16;
                        Use::Firing
                    } else {
                        Use::Ready
                    };
                }
            }
            let revolt = self.edition.revolt();
            let kind = self.things[j].state as usize;
            let full = self.edition.kinds().full.get(kind).copied().unwrap_or(0);
            let mut anim = 0;
            // Most types: lying about, show the animation and step its frame.
            let mut lie = |world: &mut World| {
                if usage == Use::Idle {
                    world.anim_advance(j);
                    anim = LYING[kind];
                }
            };
            match kind as u8 {
                // Makes its effect every tick it is in hand (0x3AA35): where
                // it is, with whoever holds it for maker.
                0x01 if usage == Use::Ready => {
                    let (t, holder) = (self.things[j], self.weapon(j).holder);
                    self.make_shot((t.x, t.y, t.z), (0, 0), 0, holder, 0x32);
                }
                // A rocket (effect state 0x2C), range 40, no spread.
                0x03 if usage == Use::Firing => {
                    self.ask_at(FIRED[kind], j);
                    self.fire(j, 0, 0, 7, 0x2C);
                    self.spend(j, 1);
                }
                // The air raid is called by an order (`orders`).
                crate::edition::AIR_RAID if revolt => lie(self),
                0x02 | 0x05 | 0x09 if usage == Use::Firing => {
                    self.ask_at(FIRED[kind], j);
                    self.fire(j, spread, 0, 7, 0x1D);
                    self.spend(j, 1);
                }
                0x04 if usage == Use::Firing => {
                    // Seven at once, fanned -1, -1, 0, 0, 0, 1, 1 about the heading.
                    self.ask_at(FIRED[kind], j);
                    self.spend(j, 1);
                    for pellet in -3..=3 {
                        self.fire(j, spread, pellet / 2, 7, 0x1D);
                    }
                }
                0x06 if usage == Use::Firing => {
                    self.ask_at(FIRED[kind], j);
                    for _ in 0..5 {
                        self.fire(j, spread, 0, 7, 0x1D);
                        self.spend(j, 1);
                    }
                }
                0x07 if usage == Use::Firing => {
                    self.ask_at(FIRED[kind], j);
                    self.fire(j, spread, 0, 6, 0x26);
                    self.spend(j, 1);
                }
                0x08 if usage == Use::Firing => {
                    self.ask_at(FIRED[kind], j);
                    self.flames(j);
                }
                // AR 0x3CA9A: whoever has one in hand is behind it, and an
                // agent looks like somebody else from then on (AR 0x3C110).
                0x0D..=0x0F if revolt => {
                    if usage != Use::Idle && w.ammo >= 0 {
                        self.weapon_mut(j).ammo = w.ammo - 1;
                        if let Some(i) = self.index_of(w.holder) {
                            self.things[i].flags |= flag::CLONE;
                            let p = self.ped(i);
                            if p.kind & kind::AGENT != 0 && p.base_anim == 1 {
                                let n = self.rng.below(6) as usize;
                                self.ped_mut(i).base_anim = LOOKS[n];
                            }
                        }
                    }
                    if usage == Use::Idle {
                        self.anim_advance(j);
                        anim = LYING[0x0D];
                    }
                    self.recharge(j, full);
                }
                0x0A => {
                    lie(self);
                    if self.network.is_some() {
                        if usage == Use::Ready {
                            self.scanner_runs(j);
                        }
                        self.recharge(j, full);
                    }
                }
                0x01..=0x09 | 0x0D..=0x10 => lie(self),
                0x0B => {
                    let healed = self.index_of(w.holder).filter(|_| usage == Use::Ready);
                    if let Some(hi) = healed {
                        let down = self.things[hi].flags & flag::DOWN != 0;
                        let p = self.ped_mut(hi);
                        if (p.health as i16) < 0x10 && !down {
                            p.health = 0x10;
                            self.weapon_mut(j).ammo = w.ammo.wrapping_sub(1);
                        }
                    }
                    lie(self);
                }
                0x0C if w.owner != 0 => {
                    let wm = self.weapon_mut(j);
                    (wm.event, wm.ammo) = (0, full);
                }
                0x0C => {
                    self.anim_advance(j);
                    anim = LYING[kind];
                    // 0x3A900: a hit (event bits 0xD9) sets it off at once.
                    let wm = self.weapon_mut(j);
                    let hit = std::mem::take(&mut wm.event) & 0xD9 != 0;
                    wm.ammo = if hit { -1 } else { wm.ammo };
                    wm.ammo = wm.ammo.wrapping_sub(1);
                    if wm.ammo < 0 {
                        // It goes off: an effect of state 0x34 in its place,
                        // made by whoever held it last, and the weapon is gone.
                        let (t, holder) = (self.things[j], self.weapon(j).holder);
                        if let Some(e) = self.make_effect((t.x, t.y, t.z)) {
                            (self.things[e].state, self.things[e].facing) = (0x34, 0);
                            self.things[e].flags |= flag::OUT;
                            self.effect_mut(e).owner = holder;
                        }
                        self.free(j);
                    }
                }
                0x11..=0x13 => {
                    if usage != Use::Idle && w.ammo >= 0 {
                        self.weapon_mut(j).ammo = w.ammo - 1;
                    }
                    lie(self);
                    self.recharge(j, full);
                }
                // Type 0 and anything above 0x13: nothing.
                _ => {}
            }
            if self.weapon(j).status != Status::Ok {
                continue;
            }
            self.show(j, anim);
        }
    }

    #[cfg(test)]
    pub(crate) fn weapon_beat_for_test(&mut self, j: usize) {
        self.weapon_mut(j).beat = 1;
    }

    /// The animation the loop gives a weapon that is not in hand.
    pub fn weapon_lying_animation(kind: u8) -> Option<u16> {
        LYING.get(kind as usize).copied().filter(|&a| a != 0)
    }
}
