//! What the computer players' agents do: the mission's script records and
//! objectives, as the routine at 0x15C60 works through them (`minds` has the
//! pass and the agent records).
//!
//! **A script record** (0x9BEB2 + 15 x n, 128 of them; record 0 is the
//! fallback):
//!
//! | at | what |
//! |---|---|
//! | +0 | word: the record to go on with when this one is done (0 = the end) |
//! | +2 | word: nonzero takes the record out of the choice; followed as a link when a chain is marked done |
//! | +4 | how many agents have taken it up |
//! | +5 | the player it is for (0xFF any) |
//! | +6 | bit 3: only for an agent carrying a type-0xC weapon; bit 4: done; bit 6: not in use |
//! | +7 | type; +8 a code; +9, +0xB, +0xD three words |
//!
//! | type | carried out (0x16550) | done when (0x16AB0) |
//! |---|---|---|
//! | 1 | the order with code +8 and the three words | 3: the agent stands; 4: the object is at the words; 9: the agent is in that vehicle; 0xB..=0xE, 0x14, 0x19: at once |
//! | 2 | order 0xA with the type-0xC weapon carried | at once |
//! | 3 | go for the weakest agent of player +9 | none of that player's eight records is up |
//! | 4 | the mission's objectives in turn | the last objective is met |
//! | 5 | the player's keep-together flag = +9 | at once |
//! | 6 | blow up | never |
//! | 7 | count +9 steps down, or until within 0xF00 of the human player's farthest agent | the count is 0 |
//! | 8, 9 | go for the thing +9 (9: to within 0x100, with a type-1 weapon) | 8: it is gone; 9: it follows the agent |
//! | 10 | go to the thing +9 and shoot it | it is down |
//!
//! **An objective** as read here (0x9BE3A + 14 x n): a status (nonzero once
//! met), the kind word at +4, a pointer at +6 and three words at +8. Kinds 1
//! and 2 go for a person (1 to win it over), 5 fetches a weapon, 14 shoots
//! something, 16 walks to a place.
//!
//! "Going for" someone (0x17300) walks to them (orders 0x14 and 4) and then,
//! every step, looks along the line to them (`look`, 0x30E40): 128 at a time
//! from the agent towards the target, as far as nine tenths of its first
//! weapon's reach, stopping at anything solid and at the first thing in a
//! 128-wide box (0x14620). Seeing the target it attacks (0x163F0: first weapon
//! in hand, levels (0x7F, 0x7F, 0xFF), order 8 at the target 128 up); seeing
//! someone else it may attack (0x16260), them.
//!
//! An agent's routine is left (`Mind::stopped`) where the original reads a
//! record that is not there: a script or objective number past the tables, a
//! target that is no record, a weapon chain that cannot be followed.

use crate::{
    hit::group_by_address,
    math::{atan, dist},
    minds::Mind,
    orders::Order,
    tables::SIN,
    thing::{flag, kind, Body},
    world::FIRST_PERSON,
    World,
};

/// Whose turn it is: the agent's person, its player, its place among the
/// player's records.
pub(crate) struct Seat {
    pub i: usize,
    pub player: usize,
    pub place: usize,
}

fn word(r: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([r[o], r[o + 1]])
}

/// The level aims of an agent on its way, and of one standing down.
const KEEN: (u16, u16, u16) = (0xFF, 0x7F, 0x7F);
const CALM: (u16, u16, u16) = (0x7F, 0x7F, 0x7F);
const FIGHT: (u16, u16, u16) = (0x7F, 0x7F, 0xFF);

impl World {
    fn say(&mut self, s: &Seat, code: u8, (a, b, c): (u16, u16, u16)) {
        self.order(s.player, Order { code, a, b, c });
    }

    /// Objective record `n` (0x9BE3A + 14 x n). Past the eighth the original
    /// reads on into what follows them in the mission buffer — the start-up
    /// bytes, then the script records — which happens when all eight are
    /// passed over ("record 8") and when one past the last is looked at.
    fn aim(&self, n: u8) -> Option<[u8; 14]> {
        if let Some(a) = self.brain.aims.get(n as usize) {
            return Some(*a);
        }
        let after = self.start.iter().chain(self.brain.scripts.iter().flatten());
        let bytes: Vec<u8> = after
            .skip(14 * (n as usize - 8))
            .take(14)
            .copied()
            .collect();
        bytes.try_into().ok()
    }

    /// The word at +0x20 of a record: a person's leader, a weapon's holder.
    pub(crate) fn link(&self, ptr: u16) -> Option<u16> {
        match self.thing_at(ptr)?.body {
            Body::Ped(p) => Some(p.leader),
            Body::Weapon(w) => Some(w.holder),
            Body::Car(c) => Some(c.follows),
            _ => None,
        }
    }

    /// The weapons the agent carries; None for an agent with none (the
    /// original then walks a chain from pointer 0) or a broken chain.
    fn kit(&self, i: usize) -> Option<Vec<usize>> {
        self.carried(i).ok().filter(|w| !w.is_empty())
    }

    /// 0x170E0: the objective to work on. The first one not met — but one of
    /// kind 5 counts as met exactly when the agent carries the thing. Then
    /// what it is about goes into `found`.
    pub(crate) fn pick_aim(&mut self, m: &mut Mind, s: &Seat) -> Option<()> {
        m.objective = 0;
        while m.objective < 8 {
            let a = self.aim(m.objective)?;
            let open = a[..4] == [0; 4];
            let taken = if word(&a, 4) == 5 {
                let ptr = word(&a, 6);
                let carried = self.kit(s.i)?.iter().any(|&j| self.things[j].ptr == ptr);
                Some(carried)
            } else {
                None
            };
            let stop = match taken {
                Some(carried) => !carried,
                None => open,
            };
            if stop {
                break;
            }
            m.objective += 1;
        }
        (m.ordered, m.found) = (0, None);
        let a = self.aim(m.objective)?;
        if matches!(word(&a, 4), 1 | 2 | 5 | 14 | 15) {
            m.found = Some(word(&a, 6));
        }
        Some(())
    }

    /// 0x172A0: an agent takes up script record `n`.
    fn take_up(&mut self, m: &mut Mind, s: &Seat, n: usize) -> Option<()> {
        let r = self.brain.scripts[n];
        match r[7] {
            3 => (m.found, m.objective, m.ordered) = (None, 0xFF, 0),
            4 => self.pick_aim(m, s)?,
            7 => m.objective = r[9],
            8..=10 => m.found = Some(word(&r, 9)),
            _ => {}
        }
        Some(())
    }

    /// 0x15E20: taking up the next record of a chain — type 4 goes straight
    /// to choosing an objective, the others through 0x172A0 (the same thing).
    pub(crate) fn take_up_next(&mut self, m: &mut Mind, s: &Seat, n: usize) -> Option<()> {
        self.brain.scripts.get(n)?;
        self.take_up(m, s, n)
    }

    /// 0x16E40, state 0: choose a script record. A player whose agents keep
    /// together takes the one they are on. Otherwise the first record in use,
    /// not done, without a link at +2, that suits the agent (0x16FB0) — first
    /// among those nobody has taken up, then among all. With none: record 0,
    /// rewritten as "walk to (0, 0, 0)" if the first four people records are
    /// all down.
    pub(crate) fn choose_script(&mut self, m: &mut Mind, s: &Seat) -> Option<()> {
        let (together, on) = self.brain.squads[s.player];
        let suits = |w: &World, r: &[u8; 15]| -> Option<bool> {
            if (r[5] != 0xFF && r[5] != m.player) || (r[7] == 3 && word(r, 9) == m.player as u16) {
                return Some(false);
            }
            if r[6] & 8 != 0 {
                // 0x3A030: does the agent carry a weapon of type 0xC?
                let has = w
                    .carried(s.i)
                    .ok()?
                    .iter()
                    .any(|&j| w.things[j].state == 0x0C);
                return Some(has);
            }
            Some(true)
        };
        let mut found = (together != 0 && on != 0).then_some(on as usize);
        for fresh in [true, false] {
            for n in 1..128 {
                if found.is_some() {
                    break;
                }
                let r = self.brain.scripts[n];
                if r[6] & 0x50 == 0 && word(&r, 2) == 0 && suits(self, &r)? && (!fresh || r[4] == 0)
                {
                    found = Some(n);
                }
            }
        }
        m.state = 1;
        let Some(n) = found else {
            (m.found, m.script, m.ordered) = (None, 0, 0);
            // 0x17580: is any of people records 0..4 not down?
            // (A record not in use has no flag set.)
            let up = (0..4).any(|k| {
                self.person(k)
                    .is_none_or(|i| self.things[i].flags & flag::DOWN == 0)
            });
            if up {
                m.objective = 0xFF;
            } else {
                self.brain.scripts[0][6..15].copy_from_slice(&[0, 1, 3, 0, 0, 0, 0, 0, 0]);
            }
            return Some(());
        };
        m.script = n as u8;
        let taken = &mut self.brain.scripts.get_mut(n)?[4];
        *taken = taken.wrapping_add(1);
        self.take_up(m, s, n)?;
        let squad = &mut self.brain.squads[s.player];
        if squad.0 != 0 && squad.1 == 0 {
            squad.1 = m.script;
        }
        Some(())
    }

    /// 0x17250: follow the links at +2 to the record they end at.
    pub(crate) fn linked(&self, mut n: usize) -> Option<usize> {
        for _ in 0..128 {
            match word(self.brain.scripts.get(n)?, 2) {
                0 => return Some(n),
                next => n = next as usize,
            }
        }
        None
    }

    /// 0x34590: the weakest agent of a player — of its group among the eight
    /// records from its first, not down, the one whose loaded weapons weigh
    /// least (times chest level + 1; twice with more than 4 health).
    fn weakest(&self, player: usize) -> Option<Option<u16>> {
        const WEIGHT: [u32; 10] = [0, 0, 1, 1000, 7, 3, 14, 0x70, 2, 5];
        let first = self.players.get(player)?.first as usize;
        let mut best: (u32, Option<u16>) = (10_000_000, None);
        for n in first..first + 8 {
            let Some(i) = self.person(n) else {
                continue;
            };
            let (t, p) = (self.things[i], self.ped(i));
            if p.kind & kind::IN_TEAM == 0 || t.flags & flag::DOWN != 0 {
                continue;
            }
            let mut score = 0u32;
            for j in self.carried(i).ok()? {
                if let Body::Weapon(w) = self.things[j].body {
                    if w.ammo > 0 {
                        score += WEIGHT
                            .get(self.things[j].state as usize)
                            .copied()
                            .unwrap_or(0);
                    }
                }
            }
            score *= ((p.mods & 0x60) >> 5) as u32 + 1;
            if p.health as i16 > 4 {
                score *= 2;
            }
            if score < best.0 {
                best = (score, Some(t.ptr));
            }
        }
        Some(best.1)
    }

    /// 0x34820: of a player's group among its first four records, the one
    /// not down that is farthest from person `i` (nobody at distance 0).
    fn farthest(&self, i: usize, player: usize) -> Option<usize> {
        let (me, first) = (self.things[i], self.players[player].first as usize);
        let mut best = (0, None);
        for n in first..first + 4 {
            let Some(j) = self.person(n) else {
                continue;
            };
            let t = self.things[j];
            if self.ped(j).kind & kind::IN_TEAM != 0 && t.flags & flag::DOWN == 0 {
                let d = dist(t.x.wrapping_sub(me.x), t.y.wrapping_sub(me.y));
                if d > best.0 {
                    best = (d, Some(j));
                }
            }
        }
        best.1
    }

    /// 0x310C0: step from person `i` towards the record at `to`, 128 at a
    /// time, for at most `range` (and only if it is nearer than that): true if
    /// the first thing met in a 128-wide, 256-high box is that record, before
    /// anything solid.
    pub(crate) fn clear_to(&self, i: usize, to: u16, range: i16) -> Option<bool> {
        let met = self.along(i, to, range)?;
        Some(met.is_some() && met == self.index_of(to))
    }

    /// The walk both looks share: what is met first, if anything.
    fn along(&self, i: usize, to: u16, range: i16) -> Option<Option<usize>> {
        let (me, (x, y, z)) = (self.things[i], self.seen_at(to)?.at);
        let far = dist(x.wrapping_sub(me.x), y.wrapping_sub(me.y));
        let steps = range / 128;
        if far as i16 >= range || steps < 1 {
            return Some(None);
        }
        let heading = atan(x.wrapping_sub(me.x), y.wrapping_sub(me.y)) as usize & 255;
        let pitch = atan(z.wrapping_sub(me.z), far as i16) as usize & 255;
        let step = |h: usize| ((SIN[h & 255] as i32) << 7) >> 8;
        let (mut x, mut y, mut z) = (me.x, me.y, me.z);
        for _ in 0..steps {
            if self.surface.solid(x, y, z.wrapping_add(0x80)) {
                return Some(None);
            }
            if let Some(j) = self.first_in_box(i, (x, y, z), (0x80, 0x80, 0x100)) {
                return Some(Some(j));
            }
            x = (x as i32 + step(heading)) as i16;
            y = (y as i32 + step(heading + 64)) as i16;
            z = (z as i32 + step(pitch)) as i16;
        }
        Some(None)
    }

    /// 0x30E40: whom does person `i` see on the line to `target`, within
    /// `range`? The target itself; a person in the way (0x30EB0 — anything
    /// else in the way hides it); nobody. Never one of its own player's eight
    /// records, nor someone in people state 0x17. A target inside a vehicle
    /// is seen when the vehicle is (0x310C0).
    pub(crate) fn look(&self, i: usize, target: u16, range: i16) -> Option<Option<u16>> {
        let t = self.seen_at(target)?;
        if t.state == 0x17 {
            return Some(None);
        }
        // (The target is read as a people record whatever it is; for
        // anything else the routine is left.)
        let (inside, _) = t.person?;
        if inside != 0 {
            // Along +0x24 to the vehicle (or to the end of the chain).
            let mut at = inside;
            for _ in 0..self.things.len() {
                match self.thing_at(at)?.body {
                    Body::Ped(p) if p.vehicle != 0 => at = p.vehicle,
                    Body::Ped(_) | Body::Car(_) => break,
                    _ => return None,
                }
            }
            return Some(self.clear_to(i, at, range)?.then_some(target));
        }
        self.see(i, target, range)
    }

    /// 0x30EB0: is the record at `target` the first thing on the line to it
    /// from person `i`, within `range`? Gives the person met first — the
    /// target or someone in the way; nobody when anything else is met first,
    /// when the target is in people state 0x17, or, for an agent, when it is
    /// one of its own player's eight records.
    pub(crate) fn see(&self, i: usize, target: u16, range: i16) -> Option<Option<u16>> {
        let (me, t) = (self.things[i], self.seen_at(target)?);
        let agent = self.ped(i).kind & 2 != 0;
        if agent && group_by_address(me.ptr) == group_by_address(target) {
            return Some(None);
        }
        if t.state == 0x17 {
            return Some(None);
        }
        Some(match self.along(i, target, range)? {
            Some(j) if self.things[j].ped().is_some() => Some(self.things[j].ptr),
            _ => None,
        })
    }

    /// Nine tenths of the reach of the agent's first weapon. (With no weapon
    /// the original takes the type from pointer 0, as in the refill.)
    fn reach(&self, i: usize) -> Option<i16> {
        let kind = match self.ped(i).weapon {
            0 => (self.thing_at(FIRST_PERSON)?.ped()?.attacker >> 8) as u8,
            ptr => match self.thing_at(ptr)? {
                w if matches!(w.body, Body::Weapon(_)) => w.state,
                _ => return None,
            },
        };
        Some((*self.edition.kinds().reach.get(kind as usize)? as i32 * 9 / 10) as i16)
    }

    /// 0x16260: may this agent attack that person? By the person's kind
    /// against the mask in +1: kind bit 2 → mask bit 0; an agent (bit 1) of
    /// the human player → bit 1, of another computer player → bit 2, of its
    /// own never; kind bit 0 → bit 4; bit 3 → bit 5; bit 4 → bit 6; a kind
    /// with none of these, always.
    pub(crate) fn may_attack(&self, m: &Mind, s: &Seat, ptr: u16) -> Option<bool> {
        let (_, kind) = self.seen_at(ptr)?.person?;
        let mask = |bit: u8| m.foes & bit != 0;
        Some(if kind & 4 != 0 {
            mask(1)
        } else if kind & 2 != 0 {
            // The player by the record's number; player records' +0xE says
            // computer for all but the first.
            match group_by_address(ptr) {
                0 => mask(2),
                p @ 1..=7 => p as usize != s.player && mask(4),
                _ => return None,
            }
        } else if kind & 1 != 0 {
            mask(0x10)
        } else if kind & 8 != 0 {
            mask(0x20)
        } else if kind & 0x10 != 0 {
            mask(0x40)
        } else {
            true
        })
    }

    /// 0x163F0: attack — first weapon in hand, levels, shoot at it 128 up.
    fn attack(&mut self, m: &mut Mind, s: &Seat, ptr: u16) -> Option<()> {
        let (x, y, z) = self.seen_at(ptr)?.at;
        m.ordered = 0;
        self.say(s, 7, (self.ped(s.i).weapon, 0, 0));
        self.say(s, 0x14, FIGHT);
        self.say(s, 8, (x as u16, y as u16, z.wrapping_add(0x80) as u16));
        Some(())
    }

    /// 0x16380: give the target up — levels down, hands empty, back to the
    /// state in +4 (to state 8 if that is 2).
    fn drop_target(&mut self, m: &mut Mind, s: &Seat) {
        (m.target, m.hit, m.ordered, m.state) = (0, 0, 0, m.resume);
        self.say(s, 0x14, CALM);
        self.say(s, 0x0B, CALM);
        if m.state == 2 {
            m.state = 8;
        }
    }

    /// States 6, 9 and 0xA: after whoever hit the agent (+0xA).
    /// 6: look once — seen → 0xA, not → 9.
    /// 9: go after them (levels up, order 4, once) until seen, then attack;
    ///    someone else seen in the way is attacked if they may be.
    /// 0xA: attack while seen; out of sight → 9.
    /// A target that is down, or may not be attacked, is given up.
    pub(crate) fn fight(&mut self, m: &mut Mind, s: &Seat) -> Option<()> {
        let target = m.target;
        // 0x16350
        if self.seen_at(target)?.flags & flag::DOWN != 0 {
            self.drop_target(m, s);
            return Some(());
        }
        match m.state {
            6 => {
                let seen = self.look(s.i, target, self.reach(s.i)?)?;
                m.state = if seen == Some(target) { 0x0A } else { 9 };
            }
            9 => {
                if !self.may_attack(m, s, target)? {
                    self.drop_target(m, s);
                    return Some(());
                }
                match self.look(s.i, target, self.reach(s.i)?)? {
                    None => {
                        if m.ordered == 0 {
                            m.ordered = 1;
                            self.say(s, 0x14, KEEN);
                            self.say(s, 4, (target, KEEN.1, KEEN.2));
                        }
                    }
                    Some(seen) if seen == target => self.attack(m, s, seen)?,
                    Some(seen) => {
                        if self.may_attack(m, s, seen)? {
                            self.attack(m, s, seen)?;
                        }
                    }
                }
            }
            _ => match self.look(s.i, target, self.reach(s.i)?)? {
                None => {
                    if self.may_attack(m, s, target)? {
                        m.state = 9;
                    } else {
                        self.drop_target(m, s);
                    }
                }
                Some(seen) if seen == target => {
                    if self.may_attack(m, s, seen)? {
                        self.attack(m, s, seen)?;
                    } else {
                        self.drop_target(m, s);
                    }
                }
                Some(seen) => {
                    if self.may_attack(m, s, seen)? {
                        self.attack(m, s, seen)?;
                    }
                }
            },
        }
        Some(())
    }

    /// 0x17300: go for the thing in `found`. Down — forget it, hands empty,
    /// calm. Not yet on the way — set off (a step aside if standing on it).
    /// On the way — look: seeing it, attack (or with `close`, at 0x100, take
    /// the type-1 weapon in hand, 0x16480); seeing someone else who may be
    /// attacked, them; seeing nobody, set off again once standing.
    fn go_for(&mut self, m: &mut Mind, s: &Seat, close: bool) -> Option<()> {
        let target = m.found?;
        let t = self.seen_at(target)?;
        if t.flags & flag::DOWN != 0 {
            (m.found, m.ordered) = (None, 0);
            self.say(s, 0x0B, (0, 0, 0));
            self.say(s, 0x14, CALM);
            return Some(());
        }
        if m.ordered == 0 {
            let me = self.things[s.i];
            let (x, y, z) = t.at;
            if (me.x, me.y, me.z) == t.at {
                self.say(s, 3, (x.wrapping_add(0x80) as u16, y as u16, z as u16));
            } else {
                self.say(s, 0x14, KEEN);
                self.say(s, 4, (target, 0x7F, 0x7F));
            }
            m.ordered = 1;
            return Some(());
        }
        let range = if close { 0x100 } else { self.reach(s.i)? };
        let Some(seen) = self.look(s.i, target, range)? else {
            if self.things[s.i].state == 0 {
                m.ordered = 0;
            }
            return Some(());
        };
        if seen == target {
            if close {
                // The type-1 weapon if one is carried, else the last.
                let kit = self.kit(s.i)?;
                let j = kit
                    .iter()
                    .find(|&&j| self.things[j].state == 1)
                    .or(kit.last())?;
                m.ordered = 0;
                self.say(s, 7, (self.things[*j].ptr, 0, 0));
            } else {
                self.attack(m, s, seen)?;
            }
            m.ordered = 1;
        } else if !close && self.may_attack(m, s, seen)? {
            self.attack(m, s, seen)?;
            m.ordered = 1;
        }
        self.say(s, 0x14, KEEN);
        Some(())
    }

    /// 0x16550: carry out script record `n`.
    pub(crate) fn carry_out(&mut self, m: &mut Mind, s: &Seat, n: usize) -> Option<()> {
        let mut r = *self.brain.scripts.get(n)?;
        match r[7] {
            1 => {
                // The level orders are for this agent's place.
                if matches!(r[8], 0x0C..=0x0E) {
                    r[9..11].copy_from_slice(&(s.place as u16).to_le_bytes());
                }
                // Into a vehicle that is no more: walk to where it is.
                if r[8] == 9 {
                    let v = self.seen_at(word(&r, 9))?;
                    if v.flags & flag::DOWN != 0 {
                        r[8] = 3;
                        for (o, w) in [(9, v.at.0), (11, v.at.1), (13, v.at.2)] {
                            r[o..o + 2].copy_from_slice(&w.to_le_bytes());
                        }
                    }
                }
                self.brain.scripts[n] = r;
                self.say(s, r[8], (word(&r, 9), word(&r, 11), word(&r, 13)));
                m.state = 2;
            }
            2 => {
                let bomb = self
                    .kit(s.i)?
                    .into_iter()
                    .find(|&j| self.things[j].state == 0x0C);
                if let Some(j) = bomb {
                    // The order record keeps the words of the order before.
                    self.say(s, 0x0A, (self.things[j].ptr, 0, 0));
                }
            }
            3 => {
                if m.found.is_some() {
                    self.go_for(m, s, false)?;
                } else {
                    if m.objective == 0xFF {
                        m.objective = r[9];
                    }
                    m.found = self.weakest(m.objective as usize)?;
                }
            }
            4 => match word(&self.aim(m.objective)?, 4) {
                1 => self.go_for(m, s, true)?,
                2 => self.go_for(m, s, false)?,
                5 => {
                    if m.ordered == 0 {
                        self.say(s, 0x14, KEEN);
                        self.say(s, 5, (m.found?, 0x7F, 0x7F));
                        m.ordered = 1;
                    } else {
                        // Someone has picked it up: shoot them.
                        let holder = self.link(m.found?)?;
                        if holder != 0 {
                            match self.look(s.i, holder, self.reach(s.i)?)? {
                                None => {
                                    if self.things[s.i].state == 0 {
                                        m.ordered = 0;
                                    }
                                }
                                Some(seen) => {
                                    if seen == holder || self.may_attack(m, s, seen)? {
                                        self.attack(m, s, seen)?;
                                    }
                                    m.ordered = 1;
                                }
                            }
                        }
                    }
                }
                14 => self.go_shoot(m, s)?,
                16 if m.ordered == 0 => {
                    let a = self.aim(m.objective)?;
                    self.say(s, 3, (word(&a, 8), word(&a, 10), word(&a, 12)));
                    m.ordered = 1;
                }
                _ => {}
            },
            5 => self.brain.squads[s.player].0 = r[9],
            6 => m.state = 4,
            7 => {
                if m.objective <= 100 {
                    m.objective = m.objective.wrapping_sub(1);
                }
                // The human player's agents ([0x60B16], player 0 here).
                if let Some(j) = self.farthest(s.i, 0) {
                    let (me, t) = (self.things[s.i], self.things[j]);
                    if dist(t.x.wrapping_sub(me.x), t.y.wrapping_sub(me.y)) < 0xF00 {
                        m.objective = 0;
                    }
                }
            }
            8 => self.go_for(m, s, false)?,
            9 => self.go_for(m, s, true)?,
            10 => self.go_shoot(m, s)?,
            _ => {}
        }
        Some(())
    }

    /// 0x16930: go to the thing in `found` (order 4), and once on the way
    /// shoot it as soon as the line to it is clear (0x310C0): stand, first
    /// weapon in hand, levels, order 8.
    fn go_shoot(&mut self, m: &mut Mind, s: &Seat) -> Option<()> {
        let target = m.found?;
        if m.ordered == 0 {
            // (Words 2 and 3 are what the order record last held; order 4
            // does not read them.)
            self.say(s, 4, (target, 0, 0));
            m.ordered = 1;
        } else if self.clear_to(s.i, target, self.reach(s.i)?)? {
            let (x, y, z) = self.seen_at(target)?.at;
            self.say(s, 0x18, (0, 0, 0));
            self.say(s, 7, (self.ped(s.i).weapon, 0, 0));
            self.say(s, 0x14, FIGHT);
            self.say(s, 8, (x as u16, y as u16, z.wrapping_add(0x80) as u16));
        } else if self.things[s.i].state == 0 {
            m.ordered = 0;
        }
        Some(())
    }

    /// 0x16AB0: is script record `n` done? If it is and it is the last of its
    /// chain, the agent forgets it (back to state 0), the chain is marked
    /// done and the player's agents are free to choose again.
    pub(crate) fn script_done(&mut self, m: &mut Mind, s: &Seat, n: usize) -> Option<bool> {
        let r = *self.brain.scripts.get(n)?;
        let (me, p) = (self.things[s.i], *self.ped(s.i));
        let at = |t: (i16, i16, i16), w: (u16, u16, u16)| {
            (t.0 as i32, t.1 as i32, t.2 as i32) == (w.0 as i32, w.1 as i32, w.2 as i32)
        };
        let words = (word(&r, 9), word(&r, 11), word(&r, 13));
        let down = |w: &World, ptr: u16| Some(w.seen_at(ptr)?.flags & flag::DOWN != 0);
        let done = match r[7] {
            1 => match r[8] {
                3 => me.state == 0,
                4 => {
                    let t = self.seen_at(words.0)?;
                    at(t.at, words)
                }
                9 => p.vehicle == words.0,
                0x0B..=0x0E | 0x14 | 0x19 => true,
                _ => false,
            },
            2 | 5 => true,
            3 => {
                // The eight records of player `objective`, by number: is
                // any in use and not down? (Past the people table the
                // original reads on into the vehicles.)
                let first = 8 * m.objective as usize;
                if first + 8 > 256 {
                    return None;
                }
                !(first..first + 8)
                    .filter_map(|n| self.person(n))
                    .any(|i| self.things[i].flags & flag::DOWN == 0)
            }
            4 => {
                let a = self.aim(m.objective)?;
                let met = match word(&a, 4) {
                    1 | 5 => self.link(m.found?)? == me.ptr,
                    2 => m.found.is_none(),
                    14 => down(self, m.found?)?,
                    16 => at(
                        (me.x, me.y, me.z),
                        (word(&a, 8), word(&a, 10), word(&a, 12)),
                    ),
                    _ => false,
                };
                if !met {
                    return Some(false);
                }
                // On to the next objective, if there is one.
                m.objective = m.objective.wrapping_add(1);
                if word(&self.aim(m.objective)?, 4) != 0 {
                    self.pick_aim(m, s)?;
                    return Some(false);
                }
                m.objective -= 1;
                true
            }
            7 => m.objective == 0,
            8 => m.found.is_none(),
            9 => {
                let mine = self.link(m.found?)? == me.ptr;
                if mine {
                    m.found = None;
                    self.say(s, 0x0B, (0, 0, 0));
                }
                mine
            }
            10 => down(self, m.found?)?,
            _ => false,
        };
        if done && word(&r, 0) == 0 {
            (m.script, m.hit, m.state, m.ordered, m.objective) = (0xFF, 0, 0, 0, 0);
            (m.found, m.target) = (None, 0);
            let mut last = self.linked(n)?;
            for _ in 0..=128 {
                let rec = self.brain.scripts.get_mut(last)?;
                rec[6] |= 0x10;
                match word(rec, 0) {
                    0 => break,
                    next => last = next as usize,
                }
            }
            let squad = &mut self.brain.squads[s.player];
            if squad.0 != 0 {
                squad.1 = 0;
            }
        }
        Some(done)
    }
}
