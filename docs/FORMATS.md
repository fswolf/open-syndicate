# Syndicate (DOS, 1993) data formats — verified findings

Source: Syndicate Plus CD, `syndicate/SYNDICAT/DATA` (439 files).
Every claim marked **verified** is enforced by `crates/syn-formats/tests/real_data.rs`
against the shipped data (`SYNDICATE_DATA=... cargo test`). Anything else is
marked **lead** or **open** and is not yet relied on.

## Compression — RNC method 1 (verified)
145 files start with `RNC\x01`. 18-byte big-endian header (unpacked size, packed size,
unpacked CRC16, packed CRC16, leeway, chunk count). CRC-16/ARC (poly 0xA001, init 0).
Both CRCs checked on every file: 145/145 pass. Implementation: `rnc.rs`, written from
the bitstream description (LE 16-bit words, LSB-first, 3 Huffman tables per chunk,
literal runs read byte-wise from the input with a bit-buffer resync).

## Palettes (verified)
768 bytes, 6-bit VGA DAC values (max 63). `HPALETTE.DAT`, `HPAL01..05.DAT`, `MSELECT.PAL`.
`COL01.DAT` (256 bytes, max 16) is per-tile surface type — see below.

## Sprite banks .TAB + .DAT (verified)
TAB: 6-byte entries `u32 LE offset, u8 width, u8 height`. Entry 0 is empty.
* **Planar8** (`HSPR-0`, `HPOINTER`): per row, per 8 px, 5 bytes
  `[mask, p0, p1, p2, p3]`, MSB = leftmost. Mask bit set = transparent. 4-bit colour.
  Bank sizes match `w*h*5/8` exactly up to the DAT end.
* **RLE** (`MSPR-0`, `MFNT-0`): per row, signed counts: `n>0` n literal bytes,
  `n<0` skip −n, `0` end of row. 8-bit colour.
  Empty entries have TAB offset 0 but still occupy a **2-byte placeholder** in the
  DAT stream (seen at MSPR-0 slot 83; matches the 2 leading bytes before entry 1).
* `HSPR-0.DAT` (RNC) and `HSPR-1.DAT` (raw) are the same bank but for 27 of its 1802
  sprites: `HSPR-1` is what Germany got (pass 71). GMAIN.EXE loads it, and GSOUND-0
  with it, where MAIN.EXE and SMAIN.EXE load HSPR-0 and SOUND-0. People who burn are
  grey smoke in it (885–899, 1001–1004), those hit have no blood (994, 995 and others).
  Ours never loads it. (`HSPR-1.INF` = `1521, 1682, 1802`, likely sprite-range
  boundaries — **lead**.)
* HPOINTER sprites are 32x33; row 0 of every pointer is an opaque solid colour-11 line.
  Whether DOS draws it — **open, DOS-match item**.

## Tiles — HBLK01.DAT (verified)
256 tiles, 64x48. Header 256×6 `u32 LE` absolute offsets, **tile-major** (`t*6+k`).
Each piece is 32x16 **Planar32**: per row, five big-endian u32 `[mask, p0..p3]`
(320 bytes). Pieces placed **column-major**: k=0..2 left column top→bottom,
k=3..5 right column. Offset 0 = empty piece. 985 distinct pieces referenced.
Visual check: renders correct isometric blocks (layout chosen by comparing 6 variants).

## Maps — MAPxx.DAT (verified)
`u32 size_x, size_y, size_z` = 128, 96, 12 for all 59 maps. Then 128×96 `u32` column
offsets relative to byte 12, then deduplicated columns of 12 tile bytes (z=0 first).
Rendered with projection `((x−y)·32, (x+y)·16 − z·16)` back-to-front: produces correct
city layouts (MAP01, MAP06 checked by eye). Exact screen origin/camera — **DOS-match item**.

## Animations — Bullfrog FLC (verified)
25 files: INTRO.DAT + 24 menu screens (M*.DAT except MCONSCR/MLOGOS/MMAPBLK/MMINLOGO).
12-byte header: `u32 12, u16 0xAF12, u16 frames, u16 w, u16 h` (all 320×200).
Then `frames` frames + 1 loop ("ring") frame. Frame: `u32 size, u16 0xF1FA, u16 chunks,
8 reserved`. Chunks used: 4 COLOR_256 (6-bit values), 7 DELTA_FLC, 15 BYTE_RUN.
* Frame 0's size field always exceeds its real chunk total (MTITLE 19132 vs 17224) — **open**.
  Frames are walked by chunk sums, which hits EOF exactly.
* MENDLOSE, MENDWIN, INTRO, MGAMEWIN and others ship a **truncated loop frame**
  (e.g. MENDLOSE: header says 64798, 792 bytes present). Parser records this; frames
  0..n play fully. All 25 files play to the end without decoder error.

## Missions — GAMExx.DAT (verified against the data and MAIN.EXE, `game.rs`)
60 files, all 116010 bytes unpacked. MAIN.EXE loads the file at 0x80108 and turns every
stored pointer `p` into an address with `p + 0x8810E`, so a pointer is a file offset
relative to **BASE = 0x8006**; pointer 0 is null. (Passes 3–5 had BASE = 0x8008 and every
record field 2 bytes too low. The offsets below are the corrected ones.)

| file offset | pointer | content |
|---|---|---|
| 0x0000 | | 6-byte header: word 0 = **RNG state** (the game's generator at 0x10E20 keeps its 16-bit state here; all 60 files differ); word 1 (0x8010A) is the number of the people record the noticing routine 0x31830 looks at next (eight people a tick; pass 32); word 2 (0x8010C) is counted up by the player's-hand routine 0x2C880 every pass from the second, and read by nothing (pass 41) |
| 0x0006 | | 128×128 `u16` grid, row-major: first thing on each tile |
| 0x8008 | 2 | people 256 × 92 |
| | 23554 | cars 64 × 42 |
| | 26242 | statics 400 × 30 |
| | 38242 | weapons 512 × 36 |
| | 56674 | effects 256 × 30 — runtime only, zero in all 60 files (read all the same: a copy of the running game's buffer has them in use) |
| 0x17B68 | | scenarios 2048 × 8 |
| 0x1BB68 | | 448 bytes. The first 12 are the **wind** (MAIN.EXE 0x9BC70): `i16 x, i16 y`, a word, a byte, `u8 strength`, `u8 heading`, 3 bytes — overwritten at mission start (0x25232: strength 16, heading 16, the word 0xD48, the bytes 0x14, 1, 0x28, 0x0A). The rest — **open** |
| 0x1BD28 | | map info 14 bytes: `u16 map`, then the view's four limits as `u16` — least x, least y, greatest x, greatest y, in units of 16 pixels (pass 48) |
| 0x1BD32 | | eight objective records of 14 bytes: `u32 status` (0 in every file; 1 once met), `u16 kind`, pointer, x, y, a word. (Earlier passes counted them from the kind, at 0x1BD36.) Kinds under "How a mission ends" |
| 0x1BDA2 | | **start-up bytes** (MAIN.EXE 0x9BEAA): number of players; agents per computer player; passes of the main loop between two steps of the computer players' routine; computer agents' upgrade level 0–3 (upgrade word 0, 0xAAA, 0x1554, 0x1FFE); they carry a type-0xC weapon (199); they carry a type-1 weapon (50); whom they attack (bits); the weapon type they are given (0 = the best-ranked type the player has researched). So at most 7 objectives fit before it |
| 0x1BDAA | | 128 **script records** of 15 bytes for the computer players' routine, to the end of the file: +0 word, the record to go on with (0 = end of the chain); +2 word, a link (nonzero takes the record out of the choice); +4 how many agents are on it; +5 the player it is for (0xFF any); +6 flags (bit 3 needs a type-0xC weapon, bit 4 done — cleared at start —, bit 6 not in use); +7 type; +8 a code; +9, +0xB, +0xD three words. Types in the table under "The computer players" |

* **Tile lists.** The things on a tile form a doubly linked list: the grid holds the first,
  **+0 = next, +2 = previous**. Walking +0 from the grid reaches every live thing in all 60
  missions exactly once: **16,653** (8,311 people, 216 cars, 5,955 statics, 2,171 weapons),
  each on its own tile, every back link consistent. (Pass 3 read this as "11,567 placed
  things" and pass 5 as "the grid holds tails"; both came from the 2-byte misalignment.)
  Grid rows 96–127 hold 84 stale entries.
* **Thing header** (all tables): +0 next, +2 prev, +4/+6 x/y (256 per tile), +8 z (128 per
  map layer), +0xA location, +0xE base animation, +0x10 frame, +0x12 animation,
  +0x18 type (**1 person, 2 car, 4 weapon, 5 static**, 0 = free), **+0x19 state**, +0x1A facing.
* **Flags (+0xA, a word; the low byte was "location" in earlier passes).** As MAIN.EXE
  uses the bits: **0x0004** in a tile list (0x29530 clears and sets it when relinking);
  **0x0001** out of play — set on held things and when state 0x21 ends, and it exempts a
  person from the lethal-tile check; **0x0008** set when an event is taken; **0x0108** set
  together by the inactive state and by a lethal tile; **0x0200** a drop of more than 32
  does not refuse a step; **0x1000** wanderer.
  In the files, people have 4 (7,844), 5 (112: all riding, +0x24 → a car at the same x/y),
  12 (24) or 13 (331; 311 of them in state 0x1A showing animation base + 206, one frame
  31 × 15 — a body lying down). Weapons carried have 5 (**lead**: 1,894 of 2,110 have
  +0x1E → a person at the same x/y). Cars 12, statics 6/7 — **open**.
* **Facing (+0x1A):** 256 per turn, **0 = +y, 64 = +x** — confirmed by the game's own sine
  table. Direction `dir = ((facing + 16) >> 5) & 7`; standing animation = base + dir,
  walking = base + 8 + dir (exact for all 7,950 people in those poses). Base animations:
  agents 1; police 833; guards 1537/833; civilians 1330, 626, 1123, 1744.
* **People:** +0x1C kind (1, 2 = agent, 4, 8, 16; names other than agent are leads),
  +0x24 vehicle, **+0x26 next scenario step, +0x28 where the chain restarts**, +0x2C object,
  +0x2E/+0x30/+0x32 walk target x/y/z, +0x3A carried weapon, +0x48/+0x49 a level pair that
  scales speed, +0x54 current speed, **+0x55 base speed (32 for 8,199 of 8,311)**,
  +0x58 state to return to, +0x5B the heading saved when getting off a road.
  **+0xC pending event** (bits 0x80, 0x08, 0x40, 0x01, 0x10 → states 0x15, 0x14, 0x12,
  0x13, 0x11; 0x400 → a change of sides, not decoded; 4 people are saved with one).
  **+0x14** is regenerated up to 16 by the agents' routine and set to −1 by a lethal tile
  (my reading: health). **+0x1D bit 3** is set or cleared by the state dispatcher before
  every handler (set for states 6, 0x11–0x17, 0x1E–0x20, 0x22; for 4/5 only with a
  leader; left alone for 0xE, 0xF, 0x2B, 0x2C); while set, the step test treats roads as
  floor, as it does for agents. **+0x3C** bits 3–4: leg upgrade level (speed), 5–6 chest
  (regeneration). A car's **+0x1C** is its driver and **+0x20** the thing it is coupled to (offsets in
  +0x22/+0x24/+0x26). A weapon's **+0x19** is its type
  (1–12, 17 in the files) and **+0x1C** the next weapon carried by the same person.
  Wall-following uses +0x1E (distance to target when the wall
  was met), +0x42 (tick budget), +0x59 (turns left), +0x5A (wall direction); +0xB bit 4 marks
  a wanderer.
* **People states (+0x19)** index a 45-entry table in MAIN.EXE (0x34054). Known: 0 idle,
  1 fetch next scenario step, 2/3 walk to target, 0xE/0xF follow a wall (left/right-handed),
  0x1A inactive (sets flag bits 0x108), 0x1D wander, 0x21 after a lethal tile (ends in
  0x1A with flag bit 0), 0x26 wait at the kerb, 0x27 get off the road, 0x28 wait at a
  trigger zone, 0x29 wait on a platform tile for a vehicle. 0x10, 0x23, 0x24, 0x25 have no
  handler; above 0x2C nothing is called.
  In the files: 4,714 people are in 0x1D, 2,111 in 0, 196 in 0x28, 166 in 3, 66 in 1.
* **Scenarios** (8 bytes): `u16 next` (byte offset in the table), `u16 object`, `u8 x, y, z`,
  `u8 type`. From MAIN.EXE 0x31FC0, a step only sets the ped's state and target, then the
  chain advances; **when `next` is 0 it restarts at +0x28, so every chain loops**:

  | type | state set | meaning |
  |---|---|---|
  | 1 | 3 | walk to (x·128+64, y·128+64, z·128) |
  | 2 | 5 (then 6) | go to and use the object (always a car, 136/136) |
  | 3 | 7 | open |
  | 4 / 5 | 0xC / 0xD | act on the object — open |
  | 6 | 5 | go to the object |
  | 7 / 11 | 0 | the mission is lost (0x104C0) / won (0x10510) the moment someone reaches this step |
  | 8 | 0x28 | wait for a trigger at tile (x/2, y/2) |
  | 9 | 0x1D | wander |
  | 10 | 0x2A | wait: +0x2C = 50, counted down in state 0x2A, then 50 more in state 0x0D |

  Unused scenario slots hold stray bytes (GAME04/05/06/11/93); only reachable chains are trusted.
* **Objectives:** kinds 1/2/3 → people, 5 → weapons, 14/15 → cars, 10/11/16 → no target;
  16 carries a position. Counts: 1:25 2:22 3:5 5:4 10:1 11:12 14:8 15:3 16:30. What each
  asks for is in "How a mission ends" (pass 39).
* **Mission → map:** the loader formats `data/map%02d.dat` from the map-info word.

## Sprite animation — HSTA/HFRA/HELE-0.ANI (verified, `anim.rs`)
* **HSTA** (1970 × u16): animation → first frame; 873 used, 1097 zero.
* **HFRA** (8948 × 8): `u16 first element, u8 w, u8 h, u16 flags, u16 next frame`.
  All 873 used animations are closed loops back to their first frame.
* **HELE** (10486 × 10): `u16 sprite` (byte offset into HSPR-0.TAB, always a multiple of 6),
  `i16 x, i16 y` (sprite top-left relative to the frame anchor), `u16 flags` (bit 0 = mirror;
  value 2 seen twice — **open**), `u16 next` (0 ends). All links in range; no cycles.
* **Draw order:** chain order, later on top. Checked on the 1846 frames where order changes
  pixels; reversed order paints solid pieces over flames (burning-car frame 1903).
* Record 0 of each table is null. Frame w/h and frame flags (0x100, small values) — **open**.
* Typical frames have 4–5 elements (head, torso, arms, legs, weapon).
* **Link to missions:** every thing has **+0x10 current frame** and **+0x12 current animation**.
  For all 8,311 live people the frame lies on the animation's loop. Exceptions in other tables:
  frame 0 (not drawn), anim 0xFFFF (carried weapons), 23 statics whose frame belongs to the
  adjacent animation (state change, e.g. doors).
* Rendering every placed thing at its saved frame on its map produces correct in-game scenes
  (agents with weapons, civilians, dropped weapons, parked cars).

## Surface types and heights — COL01.DAT (from MAIN.EXE 0x12400 / 0x2FD20)
256 bytes, one surface type per tile id. Heights count **128 per map layer**; the tile in
layer L spans L·128 … (L+1)·128 and a walker stands on its top, so a thing's layer is
`(z − 1) >> 7`. Screen point: `((x−y)·32 + 32, (x+y)·16 − layer·16)`, x and y in tiles.

| type | behaviour |
|---|---|
| 0 | air |
| 1–4 | ramps: height rises across the tile toward −y, +y, +x, −x (half a z-unit per x/y unit) |
| 5, 10, 13, 14 | floor |
| 6–9, 11, 15 | road: floor for agents and for anyone already on a road; a 256-high step for other peds, which keeps them on the pavement |
| 12 | barrier (never passable) |
| 16 | floor only while a vehicle in state 5/6/9/10 is on the tile |

**Step rule:** find the ground at the new x/y by looking in the layer above the feet, the
layer stood on, then the one below; the step is allowed when the ground is at most 32
higher, and at most 32 lower unless the ped's +0xB bit 1 is set.
**Check against the data:** asked for the ground under each of the 8,199 people standing
on the map, the ported function returns the ped's own height for **7,944**.

## Engine status — `syn-engine` (pass 50)
Ported from MAIN.EXE and running (each routine names its address in the source):
the per-tick people loop with its dispatch table; the per-tick routine 0x31340; states
0x00 idle, 0x01 scenario fetch, 0x02/0x03 walk, 0x0E/0x0F wall-following, 0x1A inactive,
0x1D wander, 0x26 wait at the kerb, 0x27 get off the road, 0x29 platform wait; the step
test and the commit (0x29530) with its edge wrap and tile-list relink; speed including the
agents' load penalty; events (0x30600); the frame advance (0x29290); **the agents' per-tick
routine (0x2FAE0) and the animation choice (0x1CD10)**; **walk avoidance (0x307B0) and
trigger zones (state 0x28)**; state 0x21; the RNG, arctangent,
sine and square-root routines.

**Animation choice (0x1CD10).** Runs at the end of each person's update. By state:
standing states use base + S[w] + dir, walking states base + W[w] + dir, where w is the
type of the weapon in hand (+0x44, 0 if none) and S / W are 20-word tables (separate
tables for base animation 1: agents). No weapon: S = 0, W = 8. Other states use fixed
offsets: 0x1A (inactive) base + 0xCE (agents 0xCC / 0xCE by heading), 0x21 base + 0xC9,
0x11 base + 0xC5, 0x12/0x13/0x15/0x16 base + 0xC1 + quarter, 0x09/0x0A base + 0xC0;
0x14/0x17 → 0xD0/0xD1, 0x19 → 0xD2, 0x1B → 0xD3, 0x23 → 0x33C, 0x2C → 0xEC. A change of
animation starts at its first frame. For state 0x2A the routine stores a register it
never set. **Check: for all 8,311 saved people the routine chooses exactly the animation
the file shows.**

**Agents' routine (0x2FAE0).** Tick counter +0x53 (kept to 0–7 while +0x49 < 10); health
(+0x14) below 16 regains a point every 128 / 64 / 32 ticks with chest upgrade 1 / 2 / 3;
then three 4-byte level groups at +0x47, +0x4B, +0x4F (`lag, now, aim, forced`) move by
0x2F990: `now` steps toward `aim` (toward 0x80 when all three agree) every 20 / 28 / 40 /
128 ticks by upgrade level (+0x3C bits 7–8, 9–10, 11–12 per group); `lag` steps toward
`aim` every 4 / 8 / 16 / 40 ticks, and once equal, `aim` and `lag` step toward `now`.
A nonzero `forced` pins `now` to it and `aim` to it + 0x80. The first group's `now` and
`aim` scale walking speed. All 1,844 saved agents have every level at 0x80, where the
routine leaves them, so it changes nothing until something sets a level.

**The per-tick routine 0x31340.** Runs for every person before its state handler, in
states 0–8, 0x16–0x1B, 0x1D, 0x1F, 0x20, 0x23. It looks at the tile the person stands on:
* surface type 10 is lethal: state 0x21, +0x14 = −1, flag bits 0x108 (unless flag bit 0 is set);
* on a road (types 6–9, 11), a person on foot checks for traffic (0x36730): six tiles of the
  lane, from one tile behind them toward where the traffic comes from, for a vehicle at the
  same height, facing the lane's direction (type 6: 0xC0, 7: 0x40, 8: 0x00, 9: 0x80; type 11
  checks all four), whose driver (+0x1C) has speed > 0. If one is found the person saves
  its heading in +0x5B, turns toward a neighbouring tile that is not road (x neighbours
  first, nearer side first) and enters state 0x27.
* State 0x27 runs at speed 32. Once a quarter tile onto the pavement: if that was more than
  a quarter turn from the old heading it turns round and waits in state 0x26 until no
  vehicle is coming on the tile ahead; otherwise it carries on.
It does not make anyone fall, and it does not choose animations (that is 0x1CD10).

**Walk avoidance (0x307B0).** Called when a walker's step toward its target is refused;
only the first such walker each tick runs it (flag 0x55300), the rest wait their turn. It
finds the wall (first compass direction, from a quarter turn left of the heading, that
refuses a step), then sends two copies of the person round it for 32 steps of 128 — one
with the wall on each side, using a looser step test (0x2FE70: up to 64 up or down). A
copy that reaches the target's tile wins at once; otherwise each copy's nearest approach
(largest of |dx|, |dy|) and the step it came at are weighed: 128 units per step of delay.
The person then follows the wall that way (state 0xE or 0xF) for up to 500 ticks. If no
direction refuses a step of the person's own speed, it turns a random eighth either side
of a diagonal and tries one step.

**Trigger zones (0x33DC0, state 0x28).** +0x2E/+0x30 hold a tile, +0x32 a height. The zone
is 5 tiles wide and 7 deep from that tile; one row is checked per tick (+0x42 counts 1…6,
then 0). Any person with the agent bit standing at exactly that height ends the wait —
enemy agents count too.

**Vehicle loop (0x39890).** Runs last in the tick. Coupled vehicles (+0x20) are put at their
leader's position plus the offset in +0x22/+0x24/+0x26. Each kind of vehicle has four
states in a row — two sound, one burning, one wreck: 1–4, 5–8, 9–0xC (trains), 0xD–0x10,
0x11–0x14, 0x1C–0x1F, 0x24–0x27, 0x28–0x2B — and each state an animation base plus the
heading (8 directions when sound, 4 quarters otherwise; trains pick a base by +0xE and
add a half-turn bit). A vehicle's +0x14 is its health and +0xC its pending damage.
**Checks: all 216 saved vehicles show exactly the animation the table gives, and all 28
coupled ones are saved exactly at leader + offset.** A vehicle whose health drops below zero blows up (health 100,
the burning state, flags 0x108, a blast effect beside it).

**Damage, burning, wreck (pass 38).** A *sound* vehicle that is not down takes its
pending event each tick (0x395D0) — unless its attacker (+0x16) is its driver, which
also holds when both are 0: nobody at the wheel and nobody to blame. Of the bits the
first found counts: bit 3 (fire) −10 health, bit 4 (beam) −300, bit 7 (blast) −300, bit 6
(a bullet, which has already cost 1 in the hit test) nothing more. Then the riders are
alarmed (0x39530; not in vehicles of the second kind, states 5 and 6): going from the
driver along the riders, the first without a leader who is a passer-by (kind bit 0) gets
out and runs from the attacker (state 0x1F), or who is police or a guard gets out and goes
after it (state 0x20) — with the aim and the forced value of all three level groups at
0xFF. Agents stay in. Of the event only bit 9 (the red light) is kept.
*Burning* (0x39730): the health word, set to 100 by the explosion, counts down a tick at
a time and below zero the wreck's state follows — 101 ticks of fire. All the while the
vehicle is down, and whoever is at the wheel is thrown out (0x394E0): out by 0x32480,
blaming the vehicle's attacker, alight (state 0x14 — death without a chest upgrade).
Both walks along the riders end at the first one that gets out, because getting out
clears the link they follow: **one rider a tick**, the next having been handed the wheel.
A burning vehicle is no longer "sound", so the events its own blast and fire give it are
never taken. *Wreck:* frames only. The points a burnt-out vehicle is worth to the local
player ([0x60AF0]) are not kept.
**Checked against the original** (first mission; RE-NOTES.md, pass 38): blown up with
an agent at the wheel, 149 of 170 copies identical through explosion, fire and wreck; a
second rider thrown out a tick after the first, 157 of 171; a passer-by driver alarmed
by a bullet's event, 106 of 106; fire damage, 52 of 52; blast damage to the explosion and
the wreck, 108 of 128 — the others copies taken mid-tick. The guard's case, riders
passed over and the order of the bits: unit tests only.

**Driving (0x37110), straight-line branch.** A person in the walk state whose +0x24 is a
vehicle drives it. With the vehicle in state 5 or 6 roads are ignored: head along whichever
axis has more tiles to go (heading kept in the vehicle's +0x29), let the other coordinate
drift up to 32 a tick toward the middle of its tile, and set speed by tiles left (0: stop;
1–2: −12, at least 12; 3: half of +0x55; more: +4 up to +0x55). Vehicle and driver are
committed to the same spot; the vehicle keeps its own height.

**Driving by road (every other vehicle state).** Lanes are surface types 6, 7, 8, 9 for
traffic facing 0xC0, 0x40, 0x00, 0x80. Each tick the driver:
* looks six tiles along its way (0x36A50). On each tile the way is chosen by 0x36EC0: turn
  toward the target's tile if it lies off to the side and the next tile that way is a lane
  for that direction; else straight on, else a quarter turn back, else a quarter on,
  whichever has a lane; straight on if none has. On the first three tiles it looks for a
  person or vehicle (not down, not out of play, same height band): behind a vehicle it
  stops, or from the second tile on matches that driver's speed less 8; for a person it
  stops or brakes by 16 (agents at the wheel ignore people). With a turn coming it brakes
  by 8 but not below half its top speed; otherwise it gains 4 up to top speed;
* drifts up to 32 toward its lane's side of the tile (offset 0x40 or 0xC0 across the lane);
* on entering a new tile (+0x34/+0x36 remember the last), chooses the way and turns the
  vehicle to it;
* stops once if bit 9 of the vehicle's +0xC is set (non-agents);
* is done when on the target's tile, if that tile is not air;
* moves vehicle and itself along the vehicle's heading.
**Run over 1,500 ticks:** 108 vehicles drive (5 of them after someone gets in); 106 end on
another tile; 98 start on a road tile and 107 end on one; two pedestrians had to get out of the
way; every vehicle that moves ends each tick on its driver's spot.

**Going to an object and getting in (people states 4/5 and 6).** States 4/5 (0x321C0)
copy the object's position (+0x2C) into the target every tick and walk there — or drive
there, if already in a vehicle; within 128 of a vehicle the state ends. State 6 (0x32300):
if the vehicle is more than 128 away across or in height, back to state 5; an empty
vehicle makes the person its driver (vehicle +0x1C = the person, person +0x24 = the
vehicle, person's top speed +0x55 = the vehicle's +0x28); an occupied one, or a train
(states 9/0xA), makes it a passenger in state 8 at the end of the chain of riders —
riders are chained through +0x22, and **a passenger's +0x24 points at the rider before
it, not at the vehicle**. Either way the person takes the vehicle's position and flag
bit 0. Both states give up if the vehicle is down, or if the person has a leader who is
on foot. In the runs 5 people get in and drive off.

**Getting out (state 7, 0x32480) and riding (state 8, 0x32560).** Getting out unhooks the
person from the chain of riders — a driver leaving hands the vehicle's +0x1C to the next
rider — restores its own top speed (+0x56 → +0x55), clears flag bit 0 and puts it one
unit along x and y. A passenger each tick: gets out (then follows its leader) if its
leader is on foot, unless it stands on tile 2; on a train that has moved since boarding
(+0x34/+0x36 ≠ the vehicle's position) gets out once the leading vehicle's driver has
speed 0, facing across the train; if it finds itself first in a vehicle that is not a
train, takes it over as driver; otherwise stays on the vehicle's spot. For a passenger on
a train's leading vehicle the original reads a register it never set (0x32660); the
engine stops such a person, and none occurs in the runs. All 20 saved passengers keep
riding for the 1,500 ticks.

**Area hit (0x12880).** `(source, x, y, z, w, d, h, bits)`: sets event bits (+0xC) on
everything whose box touches a box w × d centred on (x, y), from z up by h. It looks
through the tile lists of 3 × 3 tiles starting one tile before the box's corner (and does
nothing at all if that row would be 0 or less). Own half-width and height per kind of
thing: people 32 / 256 (not those down or out of play; +0x5B gets the source vehicle's
heading, or the direction from the source); vehicles 128 / 256; weapons in state 0xC
64 / 256; statics by state — 64 / 256 (1, 0x1A, 0x1B), 64 / 128 (4–9, 0x12, 0x13),
32 / 400 (0xB), 128 / 384 (0xC, 0xF, 0x10), 64 / 368 (0x16, 0x17), 128 / 256 (0x1C, 0x26,
0x27, 0x29); state 0x19 counts as hit but gets no event; other statics cannot be hit.
A sound vehicle calls it every tick with a box 240 × 240 × 256 and bit 0 while its driver's
speed is 32 or more — if the driver is an agent, or the vehicle is of the second kind or a
train. On a person bit 0 leads to state 0x13 (see below). Ported for sources that are
people or vehicles; for shots and blasts (type 3) the original also skips the shooter's
side and records the attacker. In the runs the three vehicles that needed it now drive
on; they hit nobody.

**Being hit (people states 0x11–0x17).** An event (+0xC) is taken by the person's own
state handler and turned into a state (0x30600). Damage depends on the chest upgrade
(+0x3C bits 5–6, read as 0 if +0x1D bit 4 is set):

| state | from event bit | what |
|---|---|---|
| 0x13 | 0 (vehicle) | damage (levels 0–1 die, 2: −8, 3: −4), then thrown along +0x5B at speed 160 |
| 0x15 | 7 | the same at speed 140 |
| 0x12 | 6 | thrown away from the attacker (+0x16) at speed 84; no damage |
| 0x11 | 4 | when the animation ends: the same damage; dead → state 0x19, else carry on |
| 0x14 | 3 | damage (level 0 dies, 1: −8, 2: −4, 3: −2), then state 0x17 |
| 0x16 | | thrown: step = speed + (random below speed + 2) / 2, speed halves each tick, a drop of more than 64 costs 1 health; when the animation ends: health < 0 → state 0x18, else turn round and carry on |
| 0x17 | | run about, heading ±7 a tick, +0x49 up by 6 a tick: 41 ticks then state 0x19 if killed, 3 ticks otherwise |

Health below zero means dead. **State 0x18** scatters the person's weapons on the ground
(0x3A1D0: each within its owner's tile or just off it — offset + random 0–254 − 100 on
each axis, pulled back by 100 past the tile's edge — at ground height, owner and chain
links cleared), plays the animation out and ends in 0x1A, the lying body. **State 0x19**
destroys the weapons instead (0x3A300: out of the tile list, type byte 0) and ends in
0x1B, which after 100 ticks becomes 0x23 (remains). Both end by marking the attacker
(+0x16) if it is of kind 1, 2 or 0x10: bit 6 of +0x1C, or bit 1 of +0x1D when the victim
is of kind 4 and the attacker is not. The kill counters at 0x60AF4–0x60AFA
(pass 60) count kills by the current player's four agents. A weapon's **+0x1E** is its owner. A dropped
weapon gets its lying-about animation from the weapons loop on the next tick.
Nobody was hit in the 1,500-tick runs when this was ported (hand-worked tests only); since pass 32 guards shoot in them.

**The map wraps for walkers** (0x29530): a move onto tile column 0 comes out at 0x7E, onto
0x7F or beyond at 2; rows 0 and 0x5F likewise (0x5E, 2). The playable area is tiles
1..=0x7E by 1..=0x5E. A thing that changes tile goes to the head of the new tile's list.

**Wander, as the original does it:** walk straight ahead at speed 16; every tick add −1, 0
or +1 to the heading from the RNG. When a step is refused, find the first refused compass
direction starting a quarter turn left of the heading (that is the wall), then walk along
it for up to 10 ticks, trying the wall side first each tick, and go back to wandering.
On tile 0x80 or 0x81 (platform edge) facing the track, stop for 100 ticks, board a vehicle
that pulls in (states 9/0xA), otherwise turn round.

Checks over all 60 missions, 1,500 ticks (`syn-engine/tests/real_data.rs`, pinned; the
numbers moved in pass 20 because the wind now draws from the RNG every tick, as it does
in the original, and in pass 32 because people now notice each other — guards leave
their rounds, passers-by run):
* every thing flagged as linked is in the tile list its own position gives, before and after;
* wanderers standing over an air tile: 66 at the start, 65 at the end; on a road tile:
  0 and 4;
* 20 walks off the edge of the map wrapped to the far side;
* 9 times someone stepped onto a lethal tile and played state 0x21; 3 had to get out of
  the way of traffic;
* every tick, every simulated person shows the animation 0x1CD10 chooses, on a frame of
  it (but for state 0x2A, and the tick on which the firing state ends);
* walkers started round an obstacle 96 times and finished 201 legs;
* at the end: 5,393 wandering, 126 on scenario legs, 199 waiting at trigger zones (none
  of the 196 saved zones is set off), 105 driving (2 wanderers boarded at platforms);
  **nobody is stopped** and no weapon or effect stops; 300 times
  someone ran, 458 warnings, 460 chases, four weapons dropped; eighteen people are down
  to −1 by violence — nine of them by the two rockets fired in these runs (pass 37),
  which also burn five agents;
* no ported code reads outside the map's columns. 75 people are saved above the map's top
  layer (38 of them in play); for them 0x31340 reads past the end of a 12-byte column in
  the original. The engine reads "air" there, so nothing happens to them.

**Weapons loop (0x3A970, pass 19).** Runs each tick after the people, over the 36-byte
weapon records; the type is the state byte (+0x19, 1–0x13). Fields: **+0x14** ammunition /
charge / timer (signed; below 0 = spent), **+0x1E** owner, **+0x20** holder, **+0x22** a
0–3 beat. A person's **+0x44** is the weapon in hand and **+0x46** a count that is nonzero
while firing; it loses one a tick (0x344A8), and an agent whose weapon in hand is spent
has it cleared (0x3A100). Thing byte **+0x1B** is copied from holder to weapon.
1. A weapon with a holder is committed (0x29530) to the holder's position and takes the
   holder's +0x1A and +0x1B. If it is the holder's weapon in hand and not spent, it is
   *ready*, or *firing* when the holder's +0x46 is nonzero; otherwise *idle*.
2. By type. Idle: animation by type — 1–0xD → 0x16F–0x17B, 0xE/0xF → 0x2EA, 0x10 → 0x17C,
   0x11–0x13 → 0x17D — and a frame advance. Firing (pass 22): every shot starts at the
   weapon's position, 128 up, with the holder's pitch and the holder as maker; its heading
   is the holder's plus *off* = random(S) − S/2, where the spread S = 15 − 0x30060(holder,
   15) and no number is drawn when S is 0. 0x30060 reads the holder's third level group
   (+0x50 now, +0x51 aim): 0 at rest, toward +15 as aim rises above now, toward −15 as it
   falls — so S runs from 0 to 30 and is 15 for everyone at rest. Range = 0x5A6C2[type] >> 7.
   | type | a tick of firing | rounds |
   |---|---|---|
   | 2, 5, 9 | one bullet (effect 0x1D), range 10 / 14 / 48 steps | 1 |
   | 3 | one rocket (effect 0x2C), range 40, no spread, no random number (pass 37) | 1 |
   | 4 | seven bullets fanned −1, −1, 0, 0, 0, +1, +1, each with its own *off*; range 8 | 1 |
   | 6 | five bullets, each with its own *off*; range 22 | 5 |
   | 7 | one beam (effect 0x26), range 0x5A6C2[7] >> 6 = 64 | 1 |
   | 8 | four tongues of flame (effect 0x20, count 512 / 38 = 13, no pitch, no spread), each started 160 ahead along the nearest eighth of a turn and 108 up; the k-th (0–3) is moved on k times at once, as the effect itself would move | 4 |
   Type 1 ready: makes effect 0x32 every tick, where the weapon is, with the holder for maker (pass 36). Type 0xA: gated by the byte at
   0x60B45 (set only by the network menu, 0x297D0: 0 in a game for one). Type 0xB ready: a holder with health below 16
   who is not down gets health 16 for one charge. Type 0xC with no owner: frame advance,
   event bits 0xD9 set the timer to −1, timer − 1, and below 0 it makes effect state 0x34
   and is freed; with an owner the timer is held at 199. Types 0x11–0x13: in hand, one
   charge less a tick; every fourth tick (beat 0) one more, up to 0x5A73A[type] (199).
3. A changed, nonzero animation starts at its first frame.
0x5A73A (full, by type) = 0, 50, 12, 2, 11, 49, 499, 4, 999, 29, 19, 0, 199, 0, 0, 0, 0,
199, 199, 199.
**Ported:** steps 1 and 3, every idle case, firing for types 2 and 4–9, types 0xB and
0x11–0x13 in full, type 1 (pass 36), type 3 and type 0xC going off (pass 37: effect
0x34 at the weapon, flag bit 0, maker = the weapon's +0x20, heading 0; the weapon's
record is freed). **Left out:** type 0xA's draining and recharging, which run only in a network game
(the byte at 0x60B45 is set by the network menu, 0x297D0, and by nothing else). (A weapon
that fires asks for its sample first — pass 49.)
**Checks against the saved data:** all 61 weapons nobody holds show exactly the
animation the loop chooses for their type; 2,107 of 2,110 held weapons are saved on their
holder's spot, and for 2 of the other 3 (GAME35, holders on tile row/column 0) one tick of
the ported loop leaves them exactly where the file has them — at (0x7E00, 0x5E00), the
commit's edge wrap. The third (GAME11) has an inactive holder and is saved at (512, 512).
36 people are saved with a weapon in hand (types 4: 2, 5: 23, 6: 5, 9: 6). With their
firing count set by hand (nothing ported sets it yet) one tick makes 68 shots —
2 × 7 + 23 + 5 × 5 + 6 — spends 56 rounds, stops no weapon and costs people 5 health.
(Since pass 32 guards and police fire in the 1,500-tick runs.)

**The wind (0x292D0, pass 20).** First thing in every tick: the heading moves by a random
−2…+6 (one RNG draw of 9) and x = sin(heading) × strength >> 8, y likewise with the cosine.
Smoke moves by (x, y) a tick. Nothing changes the strength (16).

**Effects (0x1EB80, pass 20).** 256 records of 30 bytes, type byte 3, made while the game
runs: **+0x14** a count, **+0x1A/+0x1B** heading and pitch, **+0x1C** who made it. 0x253F0
takes the first free record (flags 0, frame 0, animation 0xFFFF, into the tile list) and
leaves state, count and maker as the record's last user left them. The state byte runs
through short sequences:

| states | what |
|---|---|
| 1–6 | a frame a tick, nothing else |
| 7 → 8 → 9 | fire: 7 frees itself over an air tile, skips 0–6 frames, burns 40–49 ticks (animation 0xF3); 8 gives event bit 3 to everything in 256 × 256 × 512 each tick; 9 frees |
| 0xA → 0xB → 0xC | big blast: event bit 7 over 4 × 4 boxes of 256 × 256 × 512 (reach 512 each way), animation 0x186, then two lots of smoke a tick until the animation ends |
| 0xD → 0xE → 0xF | blast (a vehicle blowing up): 2 × 2 boxes (reach 256), ten lots of smoke a tick |
| 0x10 → 0x11 → 0x12 | small blast: one box, no smoke |
| 0x1F, 0x22, 0x28 | play the animation out, then free |
| 0x20 | animation 0x17F, then 0x21 |
| 0x29 → 0x2A | smoke (animation 0x187): moves with the wind, rises 48 a tick, event bit 3 in 64 × 64 × 64, a frame every second tick, freed when the animation ends |

The two bigger blasts hang the original near the map's far edge: the loop over their
boxes compares a 16-bit counter with x + 0x280 (big blast) or x + 0x180 (vehicle blast)
worked out in 32 bits, so for x above 0x7D7F / 0x7E7F — the last tile and a half, or the
last half tile — it can never end. The engine stops such an effect (`Why::Hang`); none of
the 214 saved vehicles stands there.

"A lot of smoke" (0x1EA30) is odd: its loop over the first 128 records does not stop at the
first free one, so **every** free record among them becomes smoke at the same point. One
blast therefore fills the first half of the table at its first random point, and the other
lots find nothing free.
**Ported:** every state — the above, the three kinds of shot below, 0x32 (pass 36) and
the rocket and the timer weapon's blast (pass 37, below). A blast's first state asks for sample 9 (pass 49).

**A freed record is no longer an effect.** Freeing (0x29270) takes a record out of its
tile list and clears its type byte, nothing else, and the area hit (0x12880) asks the
type byte whether its source is an effect (3) before it spares the maker and the maker's
side and before it names the attacker. A new fire over air (state 7) frees itself and
*runs on* into state 8 in the same tick: that one burn has no maker — it hits the maker's
own side too and records no attacker. This is how an agent is burnt by his own rocket
(its burst is 128 above the ground, so all sixteen fires start over air). Found in pass 37
against the original; before, the engine spared the maker's side there.

**The rocket (0x2C–0x30) and the timer weapon's blast (0x34) — pass 37.**

| state | at | what |
|---|---|---|
| 0x2C | 0x1F529 | flag bit 0, state 0x2D, and on in the same tick |
| 0x2D | 0x1F539 | nothing if the count (+0x14) is below 0 except state + 1. Else up to six times a tick, while the count is 0 or more: a step of (random % 0x17) + 0x78 along heading and pitch (0x293E0); inside something solid (0x12150) or a hit (0x13870 with a box of 128 × 128 × 128 at the point and **no** event bit) → count = −1 and out of the loop; otherwise a new effect at the point — state 0x2F, the rocket's maker and heading — and count − 1. After the loop: count below 0 → state 0x2E. The record is put at the point reached. A count of n is so n + 1 steps |
| 0x2E | 0x1F65E | state 0x0A (the big blast, from the next tick), flag bit 0 cleared; then sixteen times: x + (random % 0x1B8) × sin(random % 0xFF) >> 8 and y + (random % 0x1B8) × cos(random % 0xFF) >> 8 — four draws, heading before distance, x before y — and a fire (state 7, the rocket's maker) there, at the rocket's height |
| 0x2F | 0x1F754 | a puff: animation 0xF4, state 0x30, and on |
| 0x30 | 0x1F763 | moves (random % 0x1E) + 0x64 a tick against the heading it was given (0x29390); when its animation ends: state 0x31 (freed next tick) and flag bit 0 |
| 0x34 | 0x1F88C | at its own place, every new effect with its maker: (a) four of state 0x0D at 128 × sin, cos of 0, 64, 128, 192; (b) eight of state 0x10 on headings k × 32 at 284 − (random % 64); (c) sixteen on headings k × 16 at 440 − (random % 64); (d) for k = 0…31 a draw % 7, and only at 0 one on heading k × 32 & 255 at 596 − (random % 64). In (b)–(d) y gets its own distance, drawn before x's. Then the record is freed (and the first lot of smoke takes it again) |

The puffs and fires are made in the records after the rocket's, so they run in the
tick they are made in. A hit by the rocket itself costs a point of health (by the
armour rule of bullets) and names the attacker; with no event bit the person does not
react — the blast a tick later does that.
**Checked against the running original** (first mission, `re/dosorder.sh`; RE-NOTES.md,
pass 37): a rocket into a wall two steps off (65 of 85 copies identical), one flying
five ticks until its count ran out (70 of 86), one at a near target (117 of 134), the
timer weapon dropped and going off (108 of 121), and order 0x10 at chest level 3 — six
rockets, bursts at once, four agents burnt and thrown (111 of 125). Every other copy
was taken in the middle of a tick: `re/dostorn.py` shows each of its records equal to
the engine's after that tick or before it — but for one record of one copy, a smoke
caught between its move and its being freed. **Unit tests only:** a rocket stopped by a
person (the health point, the attacker, no event).

**Shots (pass 21).** Made by 0x3A8B0 with a heading, a pitch, a count and a maker.
* **Bullet, 0x1D → 0x1E → 0x1F** (weapon types 2, 4, 5, 6, 9). Its whole flight happens in
  the tick it is made: up to *count* steps of 128 along heading and pitch (0x293E0: x +=
  sin(heading)·128 >> 8, y with the cosine, z += sin(pitch)·128 >> 8 — the pitch does not
  shorten the ground distance). A step into something solid ends it at the point before; a
  step at which the hit test below stops it ends it there. The record is then put at that
  point ± 32 (animation 0x17E), plays out and is freed.
* **Beam, 0x26 → 0x27 → 0x28** (type 7): the same steps, but every step gives event bit 4 to
  all in 128 × 128 × 128 (the area hit) and nothing stops it but something solid or the end
  of its range; it ends *inside* the solid. Animation 0x185.
* **Tongue of flame, 0x20 → 0x21 → 0x22** (type 8): four moves a tick of 38–48 along the
  heading plus the wind, event bit 3 in 64 × 64 × 64 at each, a frame one time in three;
  ends inside something solid or when its count runs out.

**Solid points (0x12150).** A point is inside something solid if the tile in the layer
z / 128 under it — or under the points 16 further along y, x, or both — has a surface type
of 5–11 or 13 and up (table 0x5A510): floors and roads, not air, ramps or type 12. Nothing
is solid from z = 0x600 up.

**The bullet's hit test (0x13870)**, called with a box 128 × 128 × 256 from 128 below the
bullet and event bit 6. It goes through the tile lists the box reaches and deals with
*everything* it touches; things that are down are passed over.
* People (not out of play): one holding an unspent weapon of type 0x11 stops the bullet
  unharmed. Otherwise passed over: the maker; an agent in the maker's group of eight
  records; kinds 4/8 when the maker is of kind 4/8; and the leader ties of the area hit.
  For the rest the maker is recorded as attacker, then armour decides: chest level 0 is
  always hit, levels 1 / 2 / 3 one time in 2 / 4 / 6 (an RNG draw). A hit takes **1 health**,
  sets the event bit (→ state 0x12, pushed away) and +0x5B = the bullet's heading, and
  stops the bullet. A miss lets it fly on.
* Vehicles (half-width 128) not driven by the maker: event, attacker, 1 health; stops it.
* Weapons of type 0xC on the ground: event; stops it.
* Statics by kind, with the area hit's boxes: 1, 0xB, 0xC, 0x16, 0x1A, 0x1B, 0x1C–0x1E take
  the event, lose 1 of **+0x14** and stop it; 0x12/0x13 take the event and lose 1 but let it
  through; 0x19 only stops it; 0x26, 0x27, 0x29 take the event and the attacker and stop it.
Two tallies for the current player's agents (shots fired [0x60B02], shots that hit
[0x60AFE]) are kept since pass 60.

**Area hit, sources that are effects (0x12880).** The maker (+0x1C), if not 0, is written
to +0x16 of everything hit (people, vehicles, weapons, statics except kind 0xB). Unless
bit 7 is among the event bits, the maker itself is passed over, and so are people on its
side: an agent in the maker's group of eight people records; and, when the person or the
maker has a leader (+0x20), anyone whose leader is in the maker's group, or whose own or
whose leader's group holds the maker's leader. For a maker pointer that is not a live
person the original reads the leader from whatever record is there; the engine takes 0
and counts the case (0 in all runs).

**Checks on the data for effects** (nothing in the saved missions blows up or fires by
itself, so the tests set it off):
* all 214 sound vehicles given health −1: each makes one blast; the most records in use at
  once in a mission is 128 (a blast and 127 smoke); with the real animations every effect
  is gone by tick 30; 28 people are thrown by a blast; the tile lists stay consistent on
  every tick. Since pass 38 each burns its hundred ticks and ends a wreck; the 112
  drivers and 20 passengers are thrown out alight, one a tick;
* one level bullet of range 20 from each of the 7,854 people in play, from where they
  stand and the way they face: 3,160 fly the full range; 4,694 stop short, at something
  solid or a hit; 1,452 take health off a person or vehicle (1,579 points — a bullet hits
  everything in its box); every mark plays out and frees its record; no tile read leaves
  the map. This exercises the ported code on real maps; where a bullet really starts is
  the weapons' firing code (pass 22).
Fire (7–9), the big and small blasts, the beam and the flame: hand-worked tests only.

**Shooting (pass 23).** `0x31EC0(person, x, y, z)`: with an unspent weapon in hand the
person turns to the point, sets its pitch (+0x1B) = arctangent of the height from 128
above its feet to z over the distance, takes flag bit 3 and state **0x2B**, gets a firing
count (+0x46) from 0x5A6FE by weapon type (2 ticks; 3 for type 8; 0 for types that do not
shoot) and has its animation chosen at once. The people loop takes one off the count at
the end of the person's turn, and the weapons loop fires while it is not 0 — so one call
gives one tick of fire (two for type 8).
**State 0x2B (0x33FB0):** stand still; an event takes the person out of it; otherwise it
lasts until the firing animation ends — or ends at once for the weapons marked in 0x5A6EA
(types 5, 6, 8 and the ones that do not shoot). On leaving, the animation is chosen for
0x2B once more, the next state is picked (0x30250) and the usual choice at the end of the
turn is skipped ([0x5E12C]). **State 0x2C (0x34030):** stand until the animation ends.
**Check on the data:** the 36 people saved with a weapon in hand, ordered to shoot at a
point three tiles ahead: 68 shots that tick, as counted from the weapon types; the firing
state lasts at most 3 ticks with the real animations; nobody is left in it and nobody stops.
**Who gives the order:** the player's orders (0x25A10, pass 28), the computer players
(pass 31), and people who notice someone — states 0x1C and 0x20, pass 32, below.

**Statics loop (0x2B940, pass 25).** Runs after the effects, before the vehicles. Fields:
**+0xC** pending event bits, **+0xE** an animation number or a choice of look, **+0x14**
health or a count. By state byte:

| states | what |
|---|---|
| 1 → 2 → 3, 0x1A ⇄ 0x1B | breakable: event bits 3 / 0 / 4 / 7 take 5 / 20 / 70 / 110 health (0x2B6F0); below zero → health 100 and the next state; 2 counts that down to 3 (broken for good), 0x1B counts 50 back to 0x1A |
| 4 → 5 → 6 → 7 → 8 → 5 … | **traffic light.** The heading byte counts ticks; a phase ends when it starts a tick at a multiple of 64. Each tick the three approaches that must wait get event bit 9 in a box one tile by half a tile, 0x240 out (0x2B5C0) — the bit that makes a driver stop. The light also keeps itself over tile 0x76: z + 16 while that tile is half a layer or a layer below it, − 8 otherwise, x and y drawn to the middle of the tile; below z = 0 it is freed (0x2B780) |
| 0xC → 0xD → 0xE → 0xF → 0xC | door: opens when anyone not down is within a 256 box (0x15170), shuts when nobody is |
| 0x12, 0x13 → 0x14 → 0x15 | breaks on event bits 4, 6, 7; 0x16 → 0x17 → 0x18 on bits 3, 4, 7 or health below zero |
| 0x20, 0x21, 0x22 → 0x23 → 0x24, 0x25 | comes and goes at random: 0x20 draws 1 of 739 a tick to start, 0x25 (out of play) draws twice a tick to come back as 0x20 or 0x22 |
| 0x26 → 0x27 → 0x28 → 0x29 → 0x26 | gate: opens while a vehicle that is not down is on the 5 × 5 tiles around it (0x152E0) |
| 9, 0xA, 0xB, 0x10, 0x1F | animated only |

Animations come in pairs by heading ((heading + 0x20) >> 6 & 1). Additions to [0x60AF0]
when something breaks (1400, 40, 100, 20) are left out. **Check against the running
original (GAME06):** with this loop the engine's RNG follows the original's tick for tick
for 73 ticks, and at tick 73 all 140 statics agree in position, flags, frame, animation,
state, heading and health. In the 1,500-tick runs the 102 traffic lights bob every tick.

**Mission start-up (pass 26).** Between loading the file and the first tick (`start.rs`):
1. **Computer players** (0x15560 → 0x15660), players 1 … count − 1. A player's agents are
   the people records from the first agent at or after record 8 × player; as many records
   as the start-up bytes say are looked at, and each that is an agent gets a kit: health 16,
   the upgrade word for the mission's level, a main weapon (the forced type, else the
   best-ranked researched one: ranks 1, 3, 4, 5, 2 for types 2, 4, 5, 6, 9), optionally a
   type-0xC and a type-1 weapon.
2. **Vehicle health** by kind (0x23650): states 1/2 → 600, 5/6 → 100, 9/0xA → 80,
   0xD/0xE → 30, 0x11/0x12 → 40, 0x1C/0x1D → 10, 0x24/0x25 → 120, 0x28/0x29 → 115.
3. The wind (already described).
4. **The human player's team** (0x24C80), from the roster of 18 agents kept in the player
   record (40 bytes each: name, health, upgrade word, place in the team 1–8 or 0, eight
   weapons as ammunition + type). The records of places nobody fills are freed.
Putting an agent in (0x24C80): every weapon it carries in the file is freed; health and
upgrade word from the roster; kind word = 2 (human) or 0x1002 (computer) | 0x400; flags
0x109 cleared, state 0; walking speed (+0x55, +0x56) 40 / 48 / 56 / 64 by bits 1–2 of the
upgrade word; then each roster weapon is made in the first free weapon record at the
agent's position and hung on the end of its chain (0x24F60, 0x25460, 0x39F10; a ninth
weapon is left lying). A weapon's **+0x1E** is the link before it in that chain — the
person for the first weapon — and +0x20 the holder.
The rosters are outside the mission file, so they are an input (`Start`);
`Start::new_game()` is the original's state at the first mission of a new game: four
agents, places 1–4, health 16, a type-2 weapon with 12 rounds; types 1, 2, 4, 10, 11
researched. **Check against the running original, GAME06 after tick 1:** all 166 people,
19 vehicles and 140 statics agree in every compared field, and all 66 weapons are in the
same records with the same type, holder position and animation. The one difference
then seen — the 23 computer agents' weapons hold 2 rounds, not 11 — was the computer
players' own routine, now ported (pass 29, below). Other missions' start-up
is pinned but not compared with the original.

**Waiting states (pass 27).** Three states stand still, take a pending event, and use
+0x2C — elsewhere a pointer — as a plain count:
| state | routine | what |
|---|---|---|
| 0x0C | 0x32890 | until on the same tile as the object +0x2C points at; then state 0x0D with a count of 20 |
| 0x0D | 0x328E0 | count down one a tick; on finding 0 (or more than 500) put the weapon away (+0x44, +0x46 = 0) and end the state (0x30250) |
| 0x2A | 0x33F70 | count down; on finding 0 (or more than 500) state 0x0D with a count of 50 |
A scenario step of type 10 starts 0x2A with 50, so it is a wait of 102 ticks. While in
state 0x2A a person's **animation number is whatever was in a register**: the animation
routine stores ax unset. For someone the routine at 0x31DF0 passes over (down, with a
leader, or of a kind without bits 1–3) that is 9 on the tick the wait begins (the step
type − 1, or +0x28 if the step was the last of its chain) and 0x2A after — ported, and
seen on the train's driver. For the others it is four times the length of the list
0x31DF0 is building, and for an agent the 1 or 0 that 0x3A100 returns after it (weapon
in hand spent or not) — ported with 0x31DF0 in pass 32. This is the
train's timetable: its driver's steps are go to one end, wait, go to the other, wait —
and a waiting passenger may board only while the driver is in state 0x2A (0x33E60), the
first half of the stop. **Checked against the original** on GAME06 over a recording of
about 520 ticks: the leading vehicle's 289 successive positions (a full round trip),
the six vehicles coupled behind it, the driver's states, and a walker (person 163) who
waits 50 and 150 ticks between legs all follow the original exactly. The recording is
pinned in `the_train_on_game06_runs_as_in_the_original`.

**Orders (pass 28).** `orders.rs` is the routine every player's commands go through
(0x25A10) — the human player's input and the computer players' routine alike. An order
is three words and a code; a player record supplies the player's first people record
(+0xB5) and which agent is selected (+0xB6). A code below 0x20 is for the selected
agent, the same code + 0x20 for the group: those of the player's first four records with
bit 10 of the kind word.
| code | words | what |
|---|---|---|
| 3 | x, y, z | walk there: state 2, +0x58 = 2, target. 0x23: the group, two by two 128 apart from the tile's corner + 64; 0x3A: the same square opened by 512 each way |
| 4 | object | state 4, +0x58 = 4, +0x2C |
| 5 | object | state 5, +0x2C; +0x58 = 9 (pick up) while fewer than 8 weapons are carried, else the state the person is in |
| 6 | n | select agent n |
| 7 | weapon | +0x44, +0x46 = 0. 0x27: the others take a weapon of the same type if 0x3A5C0 finds one |
| 8 | x, y, z | shoot there (0x31EC0) with a loaded weapon in hand; then, for a human player's agent, everyone whose leader (+0x20) it is shoots too |
| 9 | vehicle | state 5, +0x58 = 6, +0x2C; the animation is chosen at once |
| 0xA | weapon | state 0x0A, +0x58 = 0x0A, the weapon in +0x44 and +0x2C (0x2A is the same, one agent) |
| 0xB | | +0x44 = 0, +0x46 = 0 |
| 0xC, 0xD, 0xE | n, level | the aim of level group 1, 2, 3 of the player's agent n; 0x2C–0x2E: of the group |
| 0xF | | state 0x1C, +0x58 = 0x1C, +0x42 = 0xFFFF, unless flag 8 is set; 0x2F: the group, only from state 0 |
| 0x10 | | blow up — see below |
| 0x11 | | the best weapon (0x3A390) in hand and all three level aims to 0xFF |
| 0x12, 0x13 | a, b | state 0x1F / 0x20, +0x58 the same, +0x2A = a, +0x2C = b, unless flag 8 (0x32, 0x33 are the same code) |
| 0x14 | l1, l2, l3 | the three level aims; 0xFFFF leaves one |
| 0x16 | type | a weapon of that type in hand (0x3A5C0); 0x36: whoever of the group holds a spent weapon changes it for another of its type |
| 0x18 | | state 0, +0x58 = 0 |
| 0x19 | | in a vehicle (+0x24) and not over a tile numbered 2: state 7, +0x58 = 7, flag 8 cleared |
| 2 | | from the local player: the mission is left — outcome bit 3 set, bit 0 cleared (pass 39) |
| 0x17 | | the team put in again (0x24C80), as at the mission's start: E, R and S held (pass 69) |
| 1 | | restart the mission (network games only): handed back to the caller, **not ported** |
Levels are not changed for someone with flag 0x100. All other codes do nothing.

*Who takes an order* (0x258F0): nobody with a leader; otherwise people in states 0, 2–5,
0xE, 0xF, 0x1C, 0x1F, 0x26 and 0x2C. One who does not keeps the state, but +0x58 and the
target or object are written all the same, so the order is carried out when the state ends.
For states 0x24, 0x28, 0x29 and 0x2A the routine returns without setting its result: the
answer is whatever the caller left in ax. For a single agent that is 92 × its record number,
so the player's first agent (record 0) cannot be ordered about from those states and every
other agent can; in the group loops it is the address the loop ends at, never 0. Ported
as it is.

*Choosing a weapon* (0x3A390; 0x3A5C0 with a wanted type): among the weapons carried, a
loaded one of the wanted type (types 0x11–0x13 need a tenth of a full load; types 1, 0xB,
0xD–0xF count empty too) — the last such in the chain; else the best-ranked loaded weapon
whose reach covers the distance asked for, the later of equals:
| type | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|
| rank | 4 | 1 | 5 | 7 | 8 | 9 | 6 | 5 |
| reach | 0x500 | 0x1400 | 0x400 | 0x700 | 0x900 | 0x1000 | 0x200 | 0x1800 |
else what is in hand, unless that is spent.

*Blowing up* (0x10, 0x30): an agent with the chest upgrade (+0x3C bits 5–6 = level 1–3),
alive and without flag 0x100. Health −10 (for 0x10 also the vehicle it is in). Then
2 × level times: an effect of state 0x2C 128 above the agent with a random heading and a
count of 1–9; a blast (effect state 0x0A) and a fire (state 7), each at a random offset of
up to level × 256 along each axis — ten random numbers a round. For 0x30 the first
effect starts 160 out along its heading.

**Checked against the running original** by writing orders into its order records
(`re/dosorder.sh`; RE-NOTES.md, "Orders"): 3, 0x23, 0x3A, 4, 0x24, 6, 7, 0x27, 8, 0x28, 9,
0xB, 0x2B, 0xC–0xE, 0xF, 0x10, 0x11, 0x31, 0x12, 0x13, 0x14, 0x34, 0x16, 0x18 and 0x19 —
every record and field compared agrees, tick for tick, for as long as nothing unported
takes part. **Unit tests only:** 5, 0x25, 0x29, 0xA, 0x2C–0x2E, 0x2F, 0x30, 0x36, 0x39 and
the unset-result case. What orders lead into is all ported now (people states 9 and
0xA: pass 33; 0x1C, 0x1F, 0x20: pass 32; the rockets of order 0x10: pass 37).

**The computer players (passes 29–31).** `minds.rs` is the routine at 0x15B10, which the
main loop calls once a pass — after the players' orders, before the tick (`World::step`
does a pass and a tick). It thinks for every agent of every computer player and acts only
through the order routine. Each agent has a 20-byte record outside the mission buffer
(0x5C368 + 20 × (8 × player + place); layout in `minds.rs`) with a state.
*Every pass*, for an agent not down: its first weapon is refilled to a quarter of a full
load; it is made its player's selected agent; and if it has just been hit (event bit 6) it
stops and remembers who did it — state 0xC for ten steps, then back by way of state 6 —
or, with less than 2 health, blows itself up one time in twenty. *Every start-up-byte-2
passes* the state steps:
| state | |
|---|---|
| 0 | choose a script record: the one the player's agents keep to, if they keep together; else the first in use, not done, unlinked, for this player (and not "go for" this player), first among those nobody is on, then among all; with none, record 0 → 1 |
| 1, 8 | carry the record out → 2 |
| 2 | done? then the next record of the chain, or at its end mark the chain done and → 0; not done: carry it out again |
| 4 | blow up (order 0x10) |
| 0xB | stand (order 0x18) and forget everything |
| 0xC | the count after a hit |
| 6 | after a hit: look for whoever did it (+0xA) — seen → 0xA, not → 9 |
| 9 | after them (levels up, order 4, once) until seen, then attack; someone else seen in the way is attacked if the mask allows |
| 0xA | attack while seen; out of sight → 9 |
In 6, 9 and 0xA a target that is down, or that the mask forbids, is given up: levels
(0x7F, 0x7F, 0x7F), hands empty, back to the state in +4.
After every step: standing, on a record that says "walk there", and somewhere else → 8.

| script type | carried out | done when |
|---|---|---|
| 1 | the order with code +8 and the three words (level orders get the agent's place; order 9 into a destroyed vehicle becomes a walk to it) | order 3: the agent stands; 9: it is in the vehicle; 0xB–0xE, 0x14, 0x19: at once |
| 2 | order 0xA with the type-0xC weapon carried | at once |
| 3 | go for the weakest agent of player +9 | none of that player's eight records is up |
| 4 | the mission's objectives in turn (below) | the last one is met |
| 5 | the player's keep-together flag = +9 | at once |
| 6 | blow up | never |
| 7 | count +9 steps, or until within 0xF00 of the human player's farthest agent | the count is 0 |
| 8, 9 | go for the thing +9 (9: to win it over) | 8: it is gone; 9: it follows the agent |
| 10 | go to the thing +9 and shoot it | it is down |
*The weakest agent* (0x34590): of the player's group, not down, the least sum of loaded
weapons' weights (types 2–9: 1, 1000, 7, 3, 14, 112, 2, 5) × (chest level + 1), doubled
above 4 health. *Going for* someone (0x17300): levels to (0xFF, 0x7F, 0x7F) and order 4;
a step aside if standing on the very spot; hands empty and levels (0x7F, 0x7F, 0x7F)
once the target is down. Then, every step, **a look along the line** to the target
(0x30E40): from the agent towards it 128 at a time, for nine tenths of the reach of the
agent's first weapon (and only if the target is nearer than that), ending at anything
solid and at the first thing in a box 128 wide and 256 high (0x14620, "the first thing
in a box": people 32 each way — but never the agent's own player's records —, vehicles
128, statics of some kinds 32 to 128, a type-0xC weapon lying about). The target seen:
**attack** (0x163F0) — first weapon in hand, levels (0x7F, 0x7F, 0xFF), order 8 at it
128 up. Another person seen: attacked if the mask allows. Nothing seen and the agent
standing: set off again. Script types 9 and objective kind 1 look only 0x100 far and
take the type-1 weapon in hand instead; type 10 and kind 14 shoot a thing once the line
to it is clear; a fetch whose thing someone holds attacks the holder.
*Whom an agent may attack* (0x16260), by the person's kind against start-up byte 6:
kind bit 2 → mask bit 0; an agent of the human player → bit 1, of another computer
player → bit 2, of its own never; kind bit 0 → bit 4; kind bit 3 → bit 5; kind bit 4 →
bit 6; a kind with none of those bits, always.
*Objectives* are read from 0x1BD32, 14 bytes each: a status at +0 (nonzero once met —
four bytes before what this document calls the objective's kind), kind, pointer, three
words. The agent takes the first not met, except that a "fetch" (kind 5) counts as met
exactly when the agent carries the thing. Kinds 1 and 2 go for a person, 5 fetches
(order 5), 14 goes and shoots, 16 walks to the place. If all eight are passed over the
original reads a ninth record — the start-up bytes; ported as it is.
An agent with **no weapon** makes the original refill "the weapon at pointer 0", which
is inside the first people record: that person's animation word (+0x12) is overwritten
with a quarter load of the type found in the high byte of its +0x16. Ported as it is.

**Check against the original, GAME06** (two recordings from mission start): the engine
reaches the original's random-number state on every one of the first 531 ticks, and on
514 of them agrees in every record — 166 people in 29 fields each, 19 vehicles, 140
statics, 66 weapons, the effects; the other 17, scattered singly, are copies taken in
the middle of a tick. In that time the enemy agents choose record 1 ("go for player 0",
pass 15), pick the weakest agent (30), set out (45), cross the map, and from tick 525
two of them shoot the player's first agent from 16 health down to 2 — shots, pellets
and damage the same in both. The state after 531 passes is pinned
(`game06_is_the_original_for_779_ticks`). **On tick 532 the two part:** in the
original a passer-by near the shooting takes fright — the routine at 0x31830, ported in
pass 32, and with it the engine follows this recording to its end (see below). The
attack states 6, 9 and 0xA
(reached only after an agent is hit), the close look of types 9 / kind 1, and type 10
are checked by unit tests only. No agent's routine is left anywhere on any mission in
the first 100 passes.

**People noticing each other (pass 32).** `people/notice.rs`; routines 0x31DF0, 0x31830,
0x316D0 and the people states 0x1C, 0x1F, 0x20, 0x22.

*The list (0x31DF0).* After its state handler every person who is not down (flag 0x100),
has no leader and is an agent, a policeman or a guard (kind bits 1, 2, 3) is looked at:
bit 0 if the weapon in hand shoots (types 2–9, table 0x5A686), bit 3 if it is also
firing, bit 4 for a human player's agent, bit 5 for a computer player's (+0x1D bit 4).
Anyone with a bit set goes on the list (0x60674, four bytes an entry, at most 256).
Bit 7 is tested by the reader but nothing sets it.

*The round (0x31830)* is the first thing in the next tick's people loop. With an empty
list it does nothing. Otherwise it goes round the first 256 people records from where it
stopped (the second word of a mission file, 0x8010A), looking at no more than 256 and
dealing with no more than eight a tick — a record counts if it is a person on foot,
without a leader, kind bits 4/5 clear, flag bits 0, 3, 8 clear. Then the list is emptied.
Whoever is dealt with reacts only in states 0, 2–5, 0xC, 0x10, 0x1D, 0x28, 0x29 (agents
also in 0xE and 0xF), by kind:

| who | reacts to | how near | what |
|---|---|---|---|
| a human player's agent whose **second** level group is raised | listed people of other players that are armed or agents, without a leader, nearer than 0xE00 | within the reach of its weapon, pulled by the third level group, and in sight (0x30EB0) | takes a weapon for the distance unless an unspent one is in hand; state **0x1C** with +0x42 = 3, facing them. Not in sight and nothing carried: runs (0x1F) |
| police (kind bit 2) | a human player's agent with a weapon in hand | under 0xA00 and within the pull on 0xA00 | best weapon in hand, state **0x22** (the warning), +0x2A = the agent, +0x2C = 30 − pull of the first group on 30, +0x42 = its pull on 50; the warning is heard (0x10360) at most once in 200 ticks. Nothing to take in hand: runs |
| guards (bit 3) | any human player's agent | under 0xA00 and within the pull on 0x800 | the same, without the sound |
| the rest with bit 0 | anyone armed | within the pull on 0xA00 | runs: state **0x1F**, +0x2A = that one |

"Pull" is 0x30060 / 0x300C0 / 0x30120 — one routine per level group: *n* × (aim − now) /
(255 − now), or / now when the aim is lower. A person whose third group is at rest
notices nobody. Police, guards and passers-by get 0x2FAE0 (the agents' level routine)
each time they are dealt with. Agents, police and guards go through the whole list, so
the last entry that fits is the one that stands; passers-by stop at the first.

*States.* **0x1F** (0x33660): face away from +0x2A, speed 40, one step (a refused step
starts wall-following, 0x306D0 with 50); over when farther than the pull on 0xA00, or
when the record has been given up. **0x22** (0x33740): face +0x2A and count +0x2C down;
at 0 — or at once if that person has a weapon in hand — state 0x20. **0x20** (0x337B0):
best weapon in hand (none carried, quarry down, or 256 above or below: +0x42 = −1);
nearer than 128 a step back; else, with the quarry — or the vehicle at the end of its
+0x24 chain — in sight within the weapon's pulled reach: fire (0x31EC0), then state 0xD
for 50 − pull on 50 ticks (but never at someone holding a weapon of type 0x11); not in
sight: close in to 768. +0x42 counts the chase down and at −1 it ends in that wait.
**0x1C** (0x33120): stand; a spent weapon is changed; fire at the first person in table
order that is armed or an agent, not of the agent's own eight records, up, without a
leader and in sight (0x316D0) within the reach taken in whole 256s; count +0x42 down, and
at 0 the state is over.

**Check against the original (pass 32).**
* GAME06 from the start (the recording of pass 31): the engine now reaches the
  original's random-number state on **every tick to the end of the recording, 779**, and
  agrees in every record on all but the copies taken mid-tick (8 more single ticks after
  531: 754 clean ticks of 779). Passers-by taking fright near the shooting, running,
  following walls: the same.
* First mission, from copies of the original's buffer (`re/dosorder.sh`): unarmed agents
  walked up to the guards — **541 of 552 ticks** identical (the rest torn copies):
  guards notice, count their warnings down, close in, fire (one of them seven shots at
  a time), wait, fire again; two agents are shot dead. The recording of pass 28 (an armed agent; warning over in the tick it is
  given): 295 of 297. Then the same scene with order 0x31 (all levels up, weapons out):
  the agents fire at will (state 0x1C by way of 0x31830) — 174 of 179.
* Unit tests only: the police (none near on these missions), bit 7, the step back, the
  vehicle case of state 0x20 and its type-0x11 rule.
* The 1,500-tick runs of all missions: nobody is left unsimulated (the six stopped
  people of earlier passes were in these states); 300 times someone runs, 458 warnings,
  460 chases (488 and 491 before the two rockets that are fired in these runs flew).
A copy of the buffer does not hold the list; `syndump resume` makes it again from the
people as they are, which is what the original had unless an order has since changed
what someone holds.

**Picking up, putting down, taking in hand (pass 33).** `people/carry.rs`. None of the
three states takes a pending event.
| state | routine | what |
|---|---|---|
| 9 | 0x32720 | speed 0. Not on the exact x and y of the weapon in +0x2C, or more than 128 above or below it: state 5 with +0x58 = 9 (go there, come back). A weapon with flag bit 0 (someone holds it): the state is over. Else a frame a tick until the animation ends; then the weapon's ammunition is cut to a full load of its type (a spent one is left), it is hung on the end of the person's chain (+0x1E = the link before, +0x1C = 0), gets flag bit 0 and +0x20 = the person; the person faces 0x20 and the state is over |
| 0x0A | 0x32840 | speed 0; the weapon in hand is let go at once (0x3A130: out of the chain, its neighbours joined, +0x1C, +0x1E, +0x20 and flag bit 0 cleared, the hand and the firing count emptied — it stays where it is); when the animation ends: facing 0x20, over |
| 0x0B | 0x32870 | +0x44 = +0x2C, over |
**Checked against the original** (first mission, `re/dosorder.sh`): order 0xA — the
agent's weapon dropped and the state played out, 50 of 51 ticks identical; order 5 at
the weapon on the agent's own spot — picked up as the first of the chain, 50 of 51; order
5 from another agent 150 away who carries a weapon — the walk, the pick-up, the weapon
on the end of the chain, 91 of 93 (the others are copies taken mid-tick). State 0x0B, the
cut to a full load and the height rule: unit tests only.

**Following a leader (pass 34).** `people/follow.rs`. With this every one of the 45
people states has its handler.
*State 0x1E* (0x33370), for a person with a leader (+0x20); without one the state does
nothing at all, not even take an event. In order:
1. the leader is down (flag 0x100): no leader any more, flag bit 3 cleared, the state
   ended;
2. the leader is in a vehicle (its +0x24 followed through the riders before it): state 5
   with +0x58 = 6 — go there and get in. Where that chain ends without a vehicle, its
   last person is taken for the leader in what follows;
3. empty-handed, a loaded weapon nobody owns that lies on the follower's tile at its
   height is gone for (state 5, +0x58 = 9; the rest of this tick still runs); a spent
   first weapon is let go of (0x3A130);
4. a leader that has a leader: that one becomes the follower's leader, and that is all
   for this tick;
5. the aims of the leader's three level groups are copied; the best weapon comes into the
   hand if the leader holds one that shoots, else the hand is emptied;
6. the walk target (+0x2E, +0x30) is **the leader's walk target** — a follower goes where
   its leader is going, not to where it is;
7. 0x153A0 looks for one of the same following — same leader, the follower's own
   follower, or the leader — in a box about the point one step ahead (64 + the pull of
   the leader's third level group on 192 across, at least 16; 128 up and down; only
   four tile lists are looked at, so the far side of a wide box can be missed). Found:
   the turn goes by its bearing less the heading; not found: by the heading less the
   target's bearing. A difference of up to 16 is *added* to the heading whatever its
   sign; beyond 16 the heading moves 16 against the sign. (So a follower turns straight
   onto its target from one side and away from it from the other, 16 at a time.)
8. a step at its own speed; refused → the walk avoidance (0x307B0) for 500 ticks if it
   was headed within 16 of the target's bearing, else for 20.
*States 0x0E/0x0F with a leader* (0x32964): the wall is left when the leader's target is
on another tile than the one this walk was for; aims and hand as in 5; a leader that is
down ends it as in 1 — but from here that leads into state 0x1E with no leader, where
the person stands for ever.
**Checked against the original** (first mission; three of the player's agents made
followers of the fourth by writing +0x20 and the state into the game, `dosmem.py poke`):
the leader ordered to a point — 208 of 211 ticks identical, the followers going round
walls in states 0x0E/0x0F and back; the leader taking a weapon in hand, 43 of 43; the
leader walking to a vehicle under fire from guards, 370 of 381 over two stretches (see
the calendar, below); the leader getting out, 85 of 85; getting in again with the
followers after it, 190 of 190 — the others being copies taken mid-tick. Unit tests
only: a leader that is down, a leader with a leader, the chain that ends on foot, the
weapon on the tile.

**The calendar (pass 35).** `calendar.rs`; MAIN.EXE 0x18810, which the main loop calls
once a pass, after the tick. It is the game around the mission, but it draws from the
mission's random numbers. State, none of it in a mission file: the local player's record
(0x5E49C + 1047 × player: money +0, a count +4, day +8, year +0xA), fifty territories of
ten bytes at 0x5539C (+0 mood 0–255, +2 owner, +3 tax, +4 tomorrow's tax, +6 population),
their neighbours (0x5B069, eight bytes of each 19, numbered from 1), the territory the
player is in (0x60B36).
* A pass adds one to the count. When the count has reached the day's length less one —
  **1008 in a mission**, 4032 in the menus — the pass is midnight instead: the count
  drops by that much, the day moves on (365 to a year), and for each territory in turn:
  its mood moves (0x18BD0: +2 for each neighbour of a local player's territory that is
  not the local player's; then half the tax over 30; then 2 toward 30); its tax is
  collected if it is the local player's (0x18CF0: 1.4 × tax for every million people,
  nothing while the mood where the player is stands at 160 or more), and tomorrow's rate
  comes into force; its population changes by 500 less a random number below 1000.
* Then each other player in turn (0x18D80) picks one of its territories at random —
  never the last of them — and the first neighbour of it that is not its own: the local
  player's is left alone, anyone else's is taken one time in two.
* So midnight draws 50 random numbers and up to 14 more.
Two oddities ported as they are: 0x18BD0 uses the neighbour numbers as record numbers,
0x18D80 the same numbers less one; and one territory's neighbour is "50", the ten bytes
after the table.
**Checked against the original:** with the count set just short of midnight in the
running game, twice: the engine, started from a copy of the buffer with the world map
beside it (`dosmem.py order` now writes both), draws the same numbers — 84 of 85 and 66 of
67 ticks identical across midnight — and afterwards all 510 bytes of the map (moods,
three territories changing hands in the second run, fifty populations), the money, day
and year are the original's. The neighbour table in the running game is the one in the
file.

**Winning people over (pass 36).** The type-1 weapon, its effect and `people/persuade.rs`.
* *The weapon* makes an effect of state 0x32 every tick it is in hand and its holder is
  not firing. It uses nothing up.
* *The effect* (0x1F7D9) lasts one tick: event bit 10 (0x400) to everything in a box of
  256 at its place — or 2 × 2, 3 × 3, 4 × 4 such boxes, 256 apart, with the maker's
  upgrade level in bits 11–12 of +0x3C. As with every hit the maker goes into +0x16, and
  the maker's own side is passed over.
* *The event* is taken by the person's state handler (0x30600) only if no bit that hurts
  came with it. 0x302A0 then decides. Never someone of the persuader's eight records or
  led by one of them. Otherwise the persuader's following is counted — everyone not down
  whose leader is one of those eight records: an agent 5, police or a guard 2, anyone
  else 1 — multiplied by one more than the persuader's level in bits 9–10 of +0x3C, plus
  one. That has to reach **1 for a passer-by** (kind bit 0: always), **2** for kind bit
  4, **4 for a guard**, **8 for police**. Against an **agent** the following counts 5,
  4, 3, 2, 1 (agent, police, guard, bit 4, passer-by); 32 is needed, and more than the
  agent's own following makes on the same reckoning with the agent's level.
* Won over: +0x20 = the persuader, flag bit 3, state 0x2C (play the animation out) with
  0x1E to follow — and from there the person follows (pass 34).
**Checked against the original** (first mission; the first agent's weapon made a type-1
one by writing its type byte, the agent sent to a passer-by with guards firing at it):
210 of 212 ticks identical, the effects in the same records every tick, the passer-by
won over on the same tick, standing through state 0x2C and then following. The points
for guards, police and agents, the levels and the wider reach: unit tests only.

**Known gaps in what runs:**
* compared with the running original (see RE-NOTES.md, "Side by side"): identical for 827
  ticks on a quiet mission, for 779 ticks of a busy one (GAME06) with the computer
  players attacking, and for 552 ticks of guards against the player's agents;
* the byte at 0x60B4E pauses scenario fetching when set; no code writes it directly and the
  engine takes it as 0;
* the calendar runs where the world map's state is given (`World::calendar`); since
  pass 52 a new game's is made (`newgame.rs`, below) and the viewer gives it to its
  missions. What stays unknown from the files is how many passes the menus counted
  before a mission (the viewer: none). The hourly research (0x35E20, no random numbers)
  came in pass 61;
* nothing in the tick stops any more (pass 38); of what it only *counts* for the local
  player the score [0x60AF0], which nothing reads, is not kept (the sounds came in pass
  49, kills, shots and hits in pass 60).
* **orders to an agent who is busy** (pass 42): orders 4, 5 and 9 write the new object
  into +0x2C whether or not the agent takes orders (0x25E6B, 0x261F5 — only the state is
  guarded by 0x258F0), so state 9 (picking up) can find a vehicle or a person there and
  state 6 (getting in) a weapon. Both states are ported to read such a record as the
  original does while that reads the same from any record: the place, the height, the
  flags. *Seen in the original and the same in the engine:* an agent picking up who is
  sent to a vehicle walks to it and then stands beside it for good, its state going
  9, 5, 9, 5 a pass (state 5 ends within 128 of a vehicle; state 9 sends it back for not
  being on the very spot) — and takes a new order only on the passes it is in state 5.
  Where the original would go on to *write* a record of the wrong kind — the animation
  of picking up over on the very spot of a person; within 128 of a weapon to get into —
  the engine stops the agent (`Why::Object`). With the hand shaken at random over all 60
  missions nobody gets that far; in the original that has not been watched;
* a mission that has stopped running is the caller's to stop: `World::step` goes on if
  called. What comes after is `World::debrief` (pass 53) and the screens.
The viewer runs a mission as the game does (pass 40): `begin_mission` with the new game's
team, then `World::step` a pass at a time at 72 / speed passes a second while the outcome
byte says the mission runs; Enter and Backspace are the game's two keys. It has no world
map (so no calendar: past the first midnight its random numbers are not the original's),
keeps the speed between 3 and 12 (the original's 0–2 do not wait at all), and since
pass 41 takes the team's orders from the mouse and the keys through `command.rs`.

**The player's hand (pass 41).** `command.rs`; MAIN.EXE 0x2C880, called once a pass from
the second on, before the orders are carried out, and 0x2D610 inside it: the one place
the human player's orders are made. It writes the local player's order record; in group
mode 0x20 is then added to the code, whatever it is.
*The panel* is 128 of the 640 pixels wide: four agent boxes 64 × 46 at (0, 0), (64, 0),
(0, 100), (64, 100); under each three level bars (46–60, 60–74, 74–88 below the box's
top, from 4 in, 0x37 long); a bar 128 × 8 at (0, 90) that switches between one agent and
the group; eight weapon boxes 32 × 34 from (0, 208); the scanner from y = 272, its middle
at (64, 336), 32 map units a pixel. A box is a small machine — state 1 up, 3 chosen, and
a mark that asks for two redraws: a click in a box that is up (or the box being the
caller's current one) makes it chosen, notes which mouse button it was and uses the
click up; **a chosen box that is still to be redrawn reports itself**, and that report,
a pass after the click, is what acts. So: an agent box reporting → that agent is picked
and marked chosen; the group bar reporting → the mode switches; a weapon box reporting →
that box is the weapon chosen. The weapon boxes follow what the selected agent carries
(0x2F7E0), the box of the weapon in hand being chosen.
*The decision* (0x2D610), first match wins:
1. the D key → order 0x10 (blow up); the keys 1–4 note the agent to pick (its box then
   becomes current, reports a pass later, and order 6 follows);
2. a left click on one of the team: in one-agent mode that agent is picked, in group mode
   order 0x1A — as 0x3A: the group gathers round the point;
3. the selected agent down or not in the team → the first that is up is chosen;
4. an agent just chosen → **order 6** (a left press on its box also ends group mode, a
   right press brings it into view);
5. *noted, replaced by anything below:* standing with a weapon in hand and the second and
   third level groups both pulling up → **order 0x0F** towards the way it faces (this is
   where panic mode's "fire at will" comes from); a spent weapon in hand → order 0x16;
6. both buttons down → order 0x11 (panic) at the point;
7. a left click on the scanner → order 3 there; on the map: a vehicle → 9, or 0x19 if the
   agent is in it; a weapon → 5; a person → 4, or 0x18 if it is the agent itself;
   otherwise 3 at the point;
8. a right click on the scanner → the view goes there; the right button on the map with a
   weapon in hand — the click, or for as long as it is down with a weapon that keeps
   firing (types 5, 6, 8) → order 8 at the person under the mouse (128 up), else the
   vehicle, else the point;
9. a weapon box: right → order 0xA (put down); left → order 7 (take in hand), or 0xB if
   it was the box already chosen;
10. the left button held on a level bar → order 0xC, 0xE or 0xD (top, middle, bottom) for
    that agent with the mouse's place along the bar as 0–255.
A click is raised with its place when a button goes down and lives for two passes
unless used (0x27DB0).
**The viewer** draws the panel (passes 44 and 45, below) — buttons, agents, the line of
words and the scanner — and takes the mouse on it. What the mouse is on — the point of the map and
the things — is the original's since pass 43, and since pass 48 the map it is found on
is the original's screen too.

**The panel's picture (pass 44).** `panel.rs` and `Ui::draw`; MAIN.EXE 0x2D0E0, the
panel's part of a pass's drawing. The original keeps the panel's picture and draws only
what has changed:
* *The buttons* (0x2E4A0, for the agent boxes, the weapon boxes, the group bar): a
  button whose mark (+0x0A) is set is drawn and one taken off the mark. Its picture is
  the first frame of **animation 0xD4 + the button's number (+0x10) + 0, 1, 2 or 3** for
  states 0 and 1, 2, 3, 4 — the agent boxes' numbers are 0, 4, 8, 12 (pictures of 64 × 90:
  the box and the ground of its three bars), the group bar's 0x3D, an empty weapon box's
  0x49, a weapon's by its type (0x4B + 4 × (type − 1) for types 1–12; 0x83 for 13–15,
  0x87 for 16, 0x8B for 17–19). At the start of a mission (0x2C7DF) picture 0xD4 + 0x22
  goes at (0, 190) and the scanner's square is filled with colour 8.
* *Each agent put into the mission* (0x2EE30), its box at (x, y):
  three level bars at y + 0x30 (the first group), + 0x3E (the third), + 0x4C (the
  second), from x + 4, 55 pixels for 255: when lag, level or aim (each × 55 / 255) is not
  what was drawn last — the bar's ground black (0x37 × 10), a box from the level to the
  aim in the lighter colour (0xE, 0xF, 0xD) and one from the level to the lag in the
  darker (6, 7, 5) — the aim's first when it lies beyond both the level and the lag, else
  the lag's first — and an upright line of colour 0xC at the level. The health bar, 6
  wide at x + 0x34, health × 36 / 16 high from y + 6 + 36 up: when the height changes,
  what stood is blacked out and the new bar drawn in colour 0xC (nothing is noted for a
  height of 0 or less). Then, every pass, the agent itself as it looks at that moment at
  (x + 0x20, y + 0x26) — into the screen about to be shown, not the kept picture. An
  agent that is down gets only that; the first such drawing marks its box.
* *The selected agent's weapons*: for types 2–9, 11 and 17–19 a bar at (4, 0x18) in the
  box, (ammunition + 1) × 23 / (full load + 1) long, at most 23: the old length painted
  out in colour 8, the new drawn in 0xE.
* While a box waits to be drawn (its mark set), what was last drawn for its agent — or
  its weapon's bar — is forgotten by the box's routine in 0x2C880, so all of it is drawn
  again over the new box.
* *An agent's head* is drawn from sprites 0x29–0x30 of the bank; each player has eight of
  its own from 0x461 + 8 × the colour in the player's record (+0xF; 0 for the local
  player of a new game).
* *The palette of a mission* is data/hpal%02d.dat with the number from the table at
  0x54170 by mission number: for numbers below 50, the number's remainder by 5, plus 1.
**Checked against the running original** (`re/dosshot.py`: a copy of the mission buffer
and the hand's variables, and the screen a pass later; the engine's panel for the copy
compared pixel by pixel above the scanner, outside the strip of words). **No pixel
differs** at the start of the first mission (HPAL02), with another agent selected and
its weapon in hand, with all levels raised and at rest again, in group mode, with one
agent at half health (given the health it had before) and one dead. While the bars move
the screen is a pass or more behind a copy: of ten pictures taken then, nine are without
a differing pixel the panel of one of the six passes before. And the viewer, run without
a window from the mission's start with the same two clicks as the original (an agent's
box, a weapon box), shows the same panel to the pixel. One thing the comparison
corrected: a weapon box that waits to be drawn forgets its bar (0x2ECF9, found by
watching the original's bytes through its first passes). The line of words and the
scanner came with pass 45.

**The scanner (pass 45).** `scanner.rs`, `World::scan`; MAIN.EXE 0x1BEC0, called from the
panel's drawing for the selected agent with the window (0, 0x110, 0x80, 0x80). It is
drawn afresh every pass into the screen's page, never onto the kept panel.
* *Scale* (0x552F8, settled just before, 0x2D1AF): 8 — a pixel is 32 of the map, 16
  tiles across — or 4 while one of the team's four records carries a weapon of type
  0x0A. The corner is the agent's place less half the width; the tile numbers come from
  it rounded towards 0, so within 8 tiles of the map's first rows or columns the agent
  is not in the middle.
* *The ground:* a square a tile (two more tiles each way than fit), by the surface
  type of the tile in the lowest layer: types 1–4 and 13 colour 0xF, 5 and 14 colour 7,
  6–9, 11 and 15 colour 0xA, 10 colour 0, the others nothing (the square of colour 8 the
  mission's start drew shows there).
* *The things,* tile list by tile list (at most 0x12C of a list): not those DOWN, nor
  those OUT unless a people record of the local player's. A vehicle is a square of
  scale / 2 in colour 0xC; a weapon lying about 2 × 2 in colour 4, a person of no side
  2 × 2 in colour 0xC — both only on the blink (below). People with a side are kept for
  later: a guard (kind bit 3) with no leader colour 4, police (bit 2) with no leader
  0xF; otherwise the side is the leader's player, or for an agent (bit 1) its own:
  the local player's 0xB (0xB + a blink bit if led and kind bit 5), another's 0xE.
* *Then* a cross of colour 0 through the selected agent's own spot; every kept person
  as a round spot (0x1B5D0) of size 4 — black, or the colour and 8 (less 16), by turns —
  and then of size 3 in the colour, so a rim is left.
* *The ring* (0x1BBD0, a circle drawn point by point), while the outcome byte is 1: for
  the first of the eight objectives still open, kinds 1, 2, 3, 5, 0xE, 0xF the thing's
  place, kind 0x10 the place itself (kinds 4 and 6–0xD end the search). The spread
  (0x53EF4) grows by the scale each pass and starts again (at 0 for a thing, 3 for a
  place) once past the distance from the middle plus 4 × scale. A place that is on the
  scanner has a ring of 3 × scale in colour 0xE or 6 by turns; everything else the
  spreading ring in colour 0xC.
* *The blink:* 0x60B46 is counted up by every drawing of the agents' boxes; byte
  0x5E394 + k is bit 0 of the count over k + 1. The scanner uses k = 1 (things that come
  and go, the rims), k = 2 (the persuaded) and k = 3 (the place's ring).
* After the scanner a line of colour 0 is drawn down x = 0x80, the panel's edge.
Left out: the network game's branches, the sound the ring makes when it starts again.

**The line of words (pass 45).** `words.rs`, `Ui::draw`'s last piece; MAIN.EXE 0x2D380,
0x2C390, 0x2C510.
* *Three lines of 16 characters* (0x60554, 0x60564, 0x60574), words put in the middle
  (0x2C280). The hand writes them every pass it gets as far as the selected agent
  (0x2DCCF): the first by the agent's state — 0 blank, 2/3 GOING, 4/5 USE VEHICLE,
  PICKUP WEAPON or FOLLOW by +0x58 (6, 9, other), 9 PICKUP WEAPON, 0xA DROP WEAPON,
  0x12 HIT BY BULLET, 0x13 HIT BY CAR, 0x17 ON FIRE, 0x18 ENERGY DRAIN, 0x1A/0x1B DEAD,
  0x1C OBSERVING, 0x1E AWOL, 0x1F RUNNING AWAY, 0x21 DROWNING, 0x26 DANGER CAR,
  0x2B USING WEAPON, 0x2C CHIP REMOVED; any other state writes nothing at all that
  pass. The second is the first open objective's name (kind 1 PERSUADE, 2 and 0xA
  ASSASSINATE, 3 PROTECT, 5 TAKE WEAPON, 0xB ELIMINATE AGENTS, 0xE DESTROY CAR,
  0xF USE VEHICLE, 0x10 EVACUATE), or MISSION COMPLETE / MISSION FAILED once decided;
  the third blank, or PRESS SPACE when the mission is done. The moment a mission is
  done writes the last two as well (0x10510 → 0x2C2E0). All the words are in MAIN.EXE
  in English, French and Italian (byte 0x5A50D picks); in German and Spanish in GMAIN.EXE
  and SMAIN.EXE (`language.rs`).
* *Shown* (0x2C510, the last thing of the panel's drawing) at (0, 0xBE), 16 letters:
  the agent's line while bit 4 of the blink's count is set, the mission's line while it
  is clear — sixteen passes each; when done, the third line has the first of the
  mission's two turns. A mission lost shows the mission's line alone. A weapon under
  the mouse shows its name alone (a fourth line, 0x60584, written by the pointer's
  routine — pass 46, below).
* *The letters:* HREQ.DAT (see below), three sets. The agent's line is in set 0, the
  others in set 2 and, by turns of two passes, set 1; the weapon's name in sets 1 and 0.
  A letter is written over whatever was there, 8 × 12 pixels, starting on a multiple of
  8 across (0x4F69B) — into the screen's page, every pass.

**Checked against the running original (pass 45).** The game draws a pass's picture into
a page of its own (pointer at 0x55368; four bit planes of 80 × 400 bytes), so
`re/dosshot.py` now copies that page with the mission buffer: the picture of the very
pass, colour numbers and all, with none of the window's delay. `re/cmscan.sh` draws the
engine's panel for the copy and counts differing pixels.
* *The scanner:* 277 copies in the first mission — standing, walking through the town,
  beside and inside a vehicle, driving, at scale 4 (a carried weapon's type byte set to
  0x0A in the original's memory), by the map's last rows at that scale, with the mission
  lost. **265 identical in every pixel as taken.** 11 more are identical once the
  blink's count (and for some the ring's spread) is read as already counted: copies
  taken during or after the pass's drawing rather than in the wait before it. One, in
  a vehicle at speed, shows the ground a pixel or two along: a copy from the middle of
  a tick, by every sign, but that one is not proven.
* *The whole panel with the line of words,* all 128 × 400: 62 of those copies (GOING,
  blank, ASSASSINATE and MISSION FAILED in their turns and both colours) — all
  identical, the five after the mission was lost with the outcome byte given by hand.
* *What the hand writes,* pass for pass beside the original (`re/doshand.py`, which now
  records the three lines): three recordings, 267 passes; in 255 every record, hand
  variable and line is the same, and in the other 12 (copies from the middle of a tick)
  the lines are the same too. Seen: blank, GOING, DROP WEAPON, USE VEHICLE,
  HIT BY BULLET.
* *Not seen in the original:* police, other players' agents, the persuaded, a place to
  reach (kind 0x10) and its ring, the map's first rows and columns, the other states'
  words — unit tests only, their
  expectations worked out from the code. (MISSION COMPLETE, PRESS SPACE, MISSION FAILED,
  French and Italian: pass 70.)
* *Pass 46 closed the one open copy:* a copy can also be taken after a pass has begun
  and before its tick; the page then shows the world a tick on. With that tick run
  first (`SYNDUMP_TICKS_FIRST=1`) the vehicle copy is identical too — as are four such
  copies of pass 46. Of all the copies taken, none is left unexplained.

**The mouse pointer (pass 46).** `pointer.rs`, `World::point`; MAIN.EXE 0x2CB40, called
in the panel's drawing after the scanner and before the line of words. It goes by what
that pass's drawing of the map found under the mouse.
* *The shape* is a sprite of HPOINTER: **1** the yellow arrow, with the mouse on the
  panel (x below 0x80) — nothing else is looked at then; **2** the white arrow, on the
  map; **5** the white sights, on a person who is not of the local player's eight
  records and not down, or — failing such a person — on a vehicle that is not down;
  **6** the red sights, the same when the selected agent has a weapon in hand and the
  look along the line (0x30EB0 to a person — anyone met on it will do —, 0x310C0 to a
  vehicle) finds it within that weapon's reach (table 0x5A6C2); **4** the hand, on a
  weapon lying about when neither of the others is under the mouse. A vehicle that is
  down leaves the arrow, and a weapon under the mouse with it is not looked at.
  Sprite 3 is never chosen.
* *On a weapon* the routine sets the byte the line of words goes by (0x552FF) and
  writes the weapon's name (table 0x54B10 by type, three languages; types 14, 15, 18
  and 19 have stray entries in French and Italian, the MINI-GUN a German word in the first
  game's Spanish — kept as they are) into the fourth
  line. And while bit 0 of the blink's count over 5 is clear, if the selected agent
  carries fewer than eight weapons, it draws the weapon in the agent's first free box
  as a chosen box shows it (animation 0xD4 + the type's picture + 2), with a full bar
  of colour 0xC (23 × 4 at (4, 0x18) in the box) for the types that have a bar — every
  pass, into the screen's page.
* *Where the pointer is drawn* (0x1D2C0, 0x4165E — onto the screen shown, not into the
  page): the sprite's **first row is left out**, its second row is 16 above the mouse
  and its left edge 16 to the left, in the sprite's own colour numbers. That settles
  the first item of the DOS-match list.
* *Left to the caller:* with no agent selected the original reads the record before
  the player's first; where the choice needs that record the engine gives shape 0
  ("not known") and draws nothing.
**Checked against the running original:** 39 copies with the page — the mouse on the
map, the panel and the scanner, on a guard with nothing in hand (5), with a pistol and
no line to him (5), on another with the line clear (6), on the vehicle with a pistol in
hand (6) and without (5), on a pistol lying about (4, fourteen copies across both turns
of the blink: name, picture and bar). **The shape is the original's in all 39, and the
whole panel to the pixel**: 34 as taken (six of them given the health the agent had
before), one as a copy taken during the drawing, four with the tick run first. Pass for
pass beside the original (`doshand.py` now records the shape, the byte and the name):
64 passes with the mouse moved from the weapon to the map, the panel and back — the
same in 63, the other being the pass the real mouse moved between the drawing and the
copy. The pointer's place and its missing first row: read off the window's picture for
sprites 1, 2, 5 and 6 — no differing pixel in the sprite's 32 × 33 with the row left
out and the sprite a row up, 49 to 132 any other way. **Not seen:** sprite 4's place
on the screen, a person down, a vehicle down, hands full, the other types' names.
**The viewer** hides the system's pointer in a mission and draws the game's.

**The map's part of the screen (pass 47).** `screen.rs`. A pass's picture is made in this
order: the tiles; the things (0x1D450); in the panel's routine the marks over the
team's heads (0x1DCB0), the panel copied over the left 128 pixels (0x4C32F), and all
that is the panel's (above).
* *The tiles* are kept in a buffer of 32 × 16 blocks, added to at its edges as the
  view moves (0x1E400, 0x48842; the moving is pass 48's, below) and copied whole
  into the page each pass (0x1DF10). A block is made by one of two routines (0x48B60,
  0x4974E): 36 cases each, the same two lists the picking of a tile goes by (checked
  case by case by script: layer, column, piece, the limit of 4) — every case's piece
  that is there, drawn from the last to the first over colour 0 (0x43B5E). Along a
  row of blocks the two routines take turns, the column of the map moving on by −127
  after the second; a block's list and column are those `pick` finds for its upper
  left pixel. (A table of flags at 0x5E39C could end a block's list early; nothing
  writes it.) `screen::background` makes the picture for a view.
* *The things*, in the order of the sorted list (pass 43): the tile the thing stands
  in is read (x / 256, y / 256, z / 128; above or below the layers it counts as 3) —
  **in a tile numbered 4 the thing is not drawn**. Each element of its frame that has a
  sprite is drawn at the thing's place on the screen plus the element's offsets, with
  the element's flags; an agent's head sprites (0x29–0x30) are its player's own
  (0x461 + 8 × colour). An element is left out while the frame — its width from the
  least x of the elements so far — ends left of the panel's edge.
* *A sprite into the page* (0x4D92B): flag bit 0 turns it left to right, bit 1 upside
  down (two elements in the data have that). A sprite whose left edge is left of the
  page, or at 640 or beyond, is not drawn at all; one that runs over the right edge
  runs on into the next row from the left (under the panel); top and bottom cut it.
  The sprite's colour numbers are the mission palette's.
* *The tiles in front* (0x43806, called after each thing unless it has flag bit 1 —
  statics do — or stands in a tile numbered 3 (vehicles excepted) or outside the
  layers): nothing of the map is drawn again. For every block the thing's box
  touches, the block's cases are gone through from the nearest for a number that
  depends on the thing's height and the row — table 0x5A7DC: 35 less 3 for every
  layer of the thing's height (z + 127 over 128) in the three rows at its feet, 3 less
  for every row above — and wherever one of those pieces is drawn, the page's pixel
  is put back from the buffer of tiles. The row's first block and column come from
  the map place of the box's lower left corner, moved up a row at a time.
* *The marks* over the team's heads (0x1DCB0): animations 0x79F–0x7A2, drawn 0x20
  above where the agent itself is drawn, for those put into the mission and not down.
  The selected agent's moves on a frame after every drawing whose blink count is a
  multiple of 4; the others' are held at the first frame.
**Checked against the running original:** `re/dosshot.py` records the view and the
marks' frames, `syndump panel` draws the whole 640 × 400 when the script has a view,
and `re/cmhow.sh` says how a copy has to be read for the engine's picture to be the
page's, pixel for pixel and colour number for colour number. **159 copies of the first
mission** — at its start, walking into the town and through it, views all round the
agents, guards attacking, a guard shot dead and lying, twelve with a bullet's mark in
the air, agents hit and thrown, an agent walking round a wall, getting into the
vehicle, driving across the map, at the map's southern edge: **145 identical as
taken**, 5 with the pass's tick still to run, 9 taken during or after the pass's
drawing; none unexplained. (Where an agent had been hurt the panel needs the health
it had before, as in pass 44.) And from the mission's file alone: 46 passes of the
engine, then the map drawn — the hash of the original's page (a test,
`the_first_missions_map_is_the_originals`).
**What the comparison corrected:** my first drawing had no tiles in front of things
at all — 0x1D450's last call, after the test of the mouse, was not yet read; and a
copy taken during the drawing has the selected agent's mark already moved on.
(A thing in a tile numbered 4: seen in pass 65, not drawn.)
**Not seen:** elements with flag bit 1 set, sprites cut
by the top of the page or running over its right edge, a view at the map's first
rows. (The sound a frame can ask for: pass 49, below.)

**The view and its moving (pass 48).** `view.rs`. The view is two words (0x80000,
0x80002) in units of 16 pixels; the mission file's map record gives its four limits
after the map's number (0x9BE32: least x, least y, greatest x, greatest y —
`MapInfo.bounds`, `World::view_limits`; the first mission's are 78, 42, 151, 99).
* *Set* (0x1E300, `World::view_set`): cut to the greatest, then raised to the least,
  then both words made even (bit 0 cleared) and cut to a byte. Three callers, each
  for a point (x, y, z) of the map: x' = (x − 0xA00 − z) >> 7, y' = (y − 0x200 − z)
  >> 7 (`World::view_of`). The mission's start (0x2C74F) and a right press on an
  agent's box (0x2D96E) give an agent's place, its words signed; a right click on
  the scanner (0x2DEF9) gives the hand's point (0x60B20, 0x60B1E, 0x60B1C), its
  words **unsigned** (`Asked::view`).
* *Moved* (0x1E400, `World::scroll`), **twice a pass**, before the pass is drawn. An
  arrow key held puts the mouse at its edge for the routine (up: y = 0; left: x = 0;
  down: y = 0x18E; right: x = 0x27E — in that order, so down wins over up and right
  over left). Then by the mouse: column 0 left, column 0x27E right, row 0 up, row
  0x18E down, a corner both. 0x1E4E0 does the step:

  | the mouse | step | at a limit |
  |---|---|---|
  | lower edge | x+1, y+1 | x ≥ greatest: as the lower left corner; else y ≥ greatest: as the lower right |
  | upper edge | x−1, y−1 | x ≤ least: as the upper right; else y ≤ least: as the upper left |
  | right edge | x+1, y−1 | x ≥ greatest: as the upper right; else y ≤ least: as the lower right |
  | left edge | x−1, y+1 | x ≤ least: as the lower left; else y ≥ greatest: as the upper left |
  | upper left corner | x−2 | nothing if x ≤ least |
  | upper right corner | y−2 | nothing if y ≤ least |
  | lower left corner | y+2 | nothing if y ≥ greatest |
  | lower right corner | x+2 | nothing if x ≥ greatest |

  So the screen moves 32 pixels a call along an edge and 64 a pass; at a limit the
  step slides along it. A limit is looked at before a step of two, so **the view
  goes one past an odd limit** (the first mission's reaches x = 77 and 152 and
  y = 100 against limits of 78, 151 and 99), and after a slide both words can be
  odd. Each step also adds the new row or column of blocks to the tile buffer
  (0x48842, 0x48719, wrap counts at 0x60AB4 and 0x60AB8), which the engine has no
  need of: `screen::background` makes the picture for any view.

**Checked against the running original** (`re/dosview.py`, `re/viewrun.sh`): the view
read at every pass with the mouse held at each edge and corner and the arrow keys
held alone, in pairs, all four, and against the mouse — 36 recordings, **838 pairs of
passes, the view moving in 437, none different**; every limit reached and slid along,
and the steps past the odd ones. A right click on the scanner at its middle and at
ten other places: the view the game takes is the engine's for the game's point, 15
of 15 (the point of the scanner itself is the hand's, pass 42's). And the whole
screen at 17 views reached by scrolling — odd ones, and ones past the limits —
**identical to the original's page, all 17** (the drawing of pass 47 had only been
seen at views made by 0x1E300, which are even).
**Not seen in the original:** a right press on an agent's box setting the view (the
same call with the same reckoning as the mission's start, which is seen); a point
whose words would differ signed and unsigned.

**Sound (pass 49).** `sound.rs`. The engine makes no noise: it says which sample to
start and which tune is called for, and is told how the playing stands.
* *Asking* (0x387E0: sample, loudness). A mark and the loudness, two bytes a sample at
  0x61BEC; a sample of rank 0 is not marked; one marked already only takes a greater
  loudness. Every caller passes 0x7F. 0x10360 (sample, thing) asks only if the thing is
  near the screen — ((x − y) >> 3 from −0x200 to 0x3FF and (((x + y) / 2 − z) >> 3) +
  0x10 from −0x190 to 0x31F, x and y counted from the view — or is the local player's:
  one of its eight people records, an effect one of them made (+0x1C), a weapon one of
  them holds (+0x20).
* *Who asks:*

  | sample | by | |
  |---|---|---|
  | 2, 0x16, 1, 0x0B, 0x0D, 4, 5, 0x0C | a weapon of type 2 … 9 firing, once a tick, before its shots (0x3A970) | 0x10360 with the weapon |
  | 9 | the first state of each kind of blast (effect states 0x0A, 0x0D, 0x10) | always |
  | 0x16 | every round of the orders that blow an agent up (0x10, 0x30) | always |
  | 0x0E | someone won over (0x30600) | 0x10360 with the person |
  | 0x1C | the police warning (0x31830), at most once in 200 ticks | 0x10360 with the policeman |
  | 0x18, 0x17 | the mission lost, done (0x104C0, 0x10510) | always |
  | 0x11 | the scanner's ring starting again (0x1BEC0) — unless turned off (0x60B4B), and for a place to reach only while it is off the scanner | always |
  | a frame's byte +4 | every thing listed for the screen, each pass, hidden or not (0x1D748); every button's picture drawn on the panel (0x1E050) | always |

  The frames with a sample: 6 (the two animations of someone on fire, 0xD0 and 0xD1),
  0x15 (the chosen state of every button: the click), 0x1A (a timer weapon lying about),
  7 (animations 0x22A, 0x22B), 0x19 and 0x1B (animations 0x437 … 0x45C), and 0x12 – 0x14,
  which are empty samples. What a frame's low flag byte was (FORMATS, the frame table) is
  this.
* *Playing* (0x388F0, once a pass from the fourth — the main loop's count, 0 in the
  first pass, has to be above 2 — after the tick). One sample plays at a
  time. If the driver says the last one has played out, the rank playing (0x5BBE8) is 0.
  Then every mark, in order of the samples' numbers, is taken off, and its sample is
  chosen if its rank is above the rank playing — or equal, and either its second byte is
  0 or it was asked for louder than what plays (0x5BBE9); a chosen one's rank and
  loudness are what plays for the marks after it. The last chosen is started, cutting off
  what played. So a pistol (second byte 0) starts again with every shot, a shotgun
  (second byte 1) plays out first, and the scanner's ring (rank 1) is heard only in
  silence. With the samples turned off (a key, 0x5537F) the routine does nothing and the
  marks stay.
* *The tune* (0x10010, once a pass after that; 0x3B8A0 changes it): the five pieces of
  SYNGAME.XMI. **3** once the mission is lost and **4** once it is done — each until it
  has played out, which clears the word 0x5C354 that the end of a lost mission waits
  for; otherwise **1** while an agent of another player's that is in the mission, up and
  leading itself is within 0x1000 of the selected agent, and **0** if not (or if the
  selected agent is down). Piece 2 is never called for in a mission.
* *Keys* (0x18826): F1 the samples, F2 the tunes, F5 the scanner's sound — each on when
  a mission starts (0x23815).
(The tunes themselves came in pass 50, the screens' samples in 55, the pause key's
stopping and starting of both in 59.)

**Checked against the running original** (DOSBox with a Sound Blaster and the game
started without `/s`; `re/doshand.py snd` and `play`, `re/dosbox-snd.conf`).
* *What is asked for.* With the original's samples turned off nothing takes the marks
  away; the recording reads and clears them at every look, and the engine — run pass for
  pass from the same copy with the same mouse and keys — keeps what its tick asks apart
  from what its drawing asks. **17 recordings, 2,818 passes: the same samples on the
  same passes in all of them** (one pass differs in the tune only: a copy from the
  middle of a tick). Heard in both, numbers in decimal here: every weapon type's sample
  (2, 22, 1, 11, 13, 4, 5, 12 — types 3 to 9 by setting the type byte of the agent's pistol), the blast (9: a
  rocket's, a blown-up agent's, a timer weapon's), 22 from order 0x10, the scream of the
  burning (6, pass after pass while they burn), the click (21), the timer weapon lying
  (26), someone won over (14), the police warning (28: a guard's kind word set to
  police), the mission lost (24) and done (23), the ring (17). A guard firing with the
  screen far away: not asked for, in both; the same guard with the screen brought back:
  asked for; the player's own agent firing far from the screen: asked for.
* *What plays.* With the samples on, the rank and loudness playing compared at every
  copy, the engine's side told nothing of the playing but each sample's length and the
  original's clock: **516 copies in four recordings, all the same** (15 more were
  copies taken before their pass's samples were dealt with — their marks still set).
  In them: a pistol started again by a second shot, a shotgun fired five times and
  started twice, an automatic started on each of twelve passes, the blast over the
  shot, the ring waiting for silence.
* *The tune.* 0 and 1: from 998 copies of a mission with computer players (GAME06 put
  in the first mission's place) the engine's choice for the copy is the original's in
  997 — tune 1 from the pass the enemy's agents come within reach. 3 and 4: in the
  recordings above, on the same pass; the lost mission ending on the pass the original
  found its tune over (83 passes with no tunes, as pass 39 saw; some 75 with).
* *From the file alone:* `the_scanners_ring_sounds_on_the_originals_passes`.
**Not seen in the original:** samples 7, 25 and 27 (decimal; no thing showing those
frames was met), order 0x30's rounds, the ring of a place to reach, two samples of one rank asked
for with different loudness (nothing asks with any but 0x7F), the keys.

**The viewer plays the samples** (pass 49; `audio.rs`, through cpal — the "sound"
feature, on unless turned off): one voice, the sample brought to the device's rate with
a straight line between its values. Run without a window against a sound device that
writes to a file, what came out was the click, the pistol and the ring, sample for
sample. **Not heard by anyone yet:** I have no ears here.

**Music (pass 50).** A crate of its own, `syn-music`: the original's music driver
ported, and the little MAIN.EXE does with it. The driver is DATA/GAMEFM.DLL — the
Audio Interface Library's "a32adlib", for the AdLib card — which MAIN.EXE loads
once, as it starts (0x2797B → 0x3B5B0; corrected in pass 59) with SYNGAME.XMI and the timbres its sequences ask
for from SAMPLE.AD (formats: below). What the port puts out is what went to the card:
values written to the registers of its chip (a Yamaha YM3812).
* *The sequencer* (`sequence.rs`; the driver's 0x13072, served 120 times a second by a
  timer whatever the game's pace). A sequence's events are MIDI with waits between
  them in steps and a length on every note; up to 32 notes are kept with their time
  left. Controller 0x74 starts a loop (so many times round; 0: for ever), 0x75 ends
  it; four deep. The tempo and time signature in the data only count beats that
  nothing asks for: a step is always a 120th of a second. Tunes 0, 1 and 2 loop for
  ever; 3 is over after 865 steps (7.2 s), 4 after 697 (5.8 s).
* *The synthesizer* (`adlib.rs`). Nine voices of two operators. A timbre is 12 bytes:
  a transposition, the five registers of each operator and the feedback. A note takes
  the next free voice after the last one given out; with none free (0x11F6B) the
  waiting note that ranks highest takes the voice of the sounding note that ranks
  lowest, if it ranks no lower — a note ranks lower the more voices its channel has
  (controller 0x70 puts a channel above all), and a note left without a voice waits.
  The level written is the timbre's scaled by volume × expression × velocity (16
  steps of velocity, table 0x105D7); the carrier always, the modulator when the two
  are added. The pitch is the note an octave down, moved by the timbre and the wheel
  (an octave either way), in sixteenths of a semitone through a table of 12 × 16
  frequency numbers. Channel 9 plays drums: the timbre of bank 127 whose patch is the
  note. Notes sound on channels 1 to 9 only.
* *MAIN.EXE's part* (`Music`): the driver started (the chip reset: registers 1 to 0xF5
  from a table; then controllers, wheels and programs for channels 1 to 9), the
  sequences registered and their timbres installed; a tune called for (0x3B8A0) stops
  the one playing and starts from its beginning; with the music off (F2) the tune is
  stopped and none noted — **the engine had that wrong** (it left the tune noted;
  `World::tune` now notes none, as a capture of the original with the switch turned
  over shows: all keys lifted, and the tune from its first note when turned back).
  With no tune noted, "is it playing" (0x3BA10) reads the word before its table of
  handles, which nothing names and which holds 0 in the running game: tune 0's handle.
* **Not ported**, because nothing reaches it with the game's files, and said so by the
  port if it ever is (`Error::NotPorted`): the 25-byte kind of timbre; the timbre
  cache's throwing out (it holds 192; the game loads 18); a sequence's own volume and
  tempo with their fades, the beat count, channel locking (controller 0x6E), the
  controller table (0x73) and the call back (0x77) — MAIN.EXE calls for none. One
  place where the original writes outside its tables is stopped at
  (`Error::OffTheRails`): a 32nd sounding note running out while others sound; the
  game's tunes never have more than nine voices' worth.
* **Checked against the original** (`re/dosmusic.sh`, `re/dromatch.py`): DOSBox's
  capture of the card's writes, armed before a mission starts, beside the port's writes
  cut down the same way (the capture keeps only writes that change a register). The
  registers at the first note are the same, then every write, in order, with the times
  within 5 thousandths of a second: tune 0 for 146 s, round its loop (2,108 writes);
  tune 0 then 3 to its end (567); 0, then 4 to its end, then 0 again (1,553); the music
  switched off and on (129); and — the handles of two tunes changed over in the game's
  memory, so that losing plays them — sequence 1 (3,016) and sequence 2, the one
  with drums (21,576). The game's tunes never fill all nine voices and never move a
  wheel, so one more: events of my own written over tune 3's in the original's memory
  (`re/musicseq.py`, `re/dosseq.py`) — every voice taken, a note left waiting, voices
  handed over (4 times), the pitch wheel, the modulation wheel, volume, expression,
  the sustain, a drum, a channel with no timbre, the controllers reset, all notes off,
  a loop: all 306 writes the same. 29,255 writes in all, none different.
  **Not checked:** stopping a tune and going on with it (the pause key's 0x3B990 and
  0x3B9D0 — ported in `Music::pause` and `resume`, called by nothing yet); when
  sequence 2 is called for (a script player at 0x3BA60 does, outside the mission's
  loop).
* **The viewer plays the tunes** (`music.rs`): the port's writes go to an emulation
  of the chip — the `nuked-opl3` crate, Nuked OPL3 in Rust (LGPL) — and its sound is
  mixed with the sample's, at twice a sample's scale (the ratio DOSBox mixes its own
  emulated card at; a choice, until there are sliders). The driver is served every
  120th of a second of sound made. There is music only with a sound device, as the
  original has it only with a card: without one a lost mission ends by the clock as
  before. Run without a window against a device that writes to a file: 35 seconds of
  what came out are, value for value, the port's music rendered apart, but for the
  stretches where the click and the ring are mixed in. **Not heard by anyone yet.**

**A new game (pass 52).** `newgame.rs`; MAIN.EXE 0x23880, called once before the first
menu. For each of the eight players it fills a roster of 18 places (40 bytes each at
0x5E5B9 + 1047 × player: name +0, health +1, upgrade word +3, place in the team +7,
eight weapons as ammunition and type from +8): the first eight are agents — a draw
below 3, whose bit 0 is the upgrade word; health 16; a name, a draw below 69 moved on
past every name in the *local* player's roster (0x23540), whoever the agent is for —
the first four in places 1 to 4; every place, agent or not, gets a type-2 weapon with
12 rounds. Then the fifty territories: owner 1 + a draw below 7, mood 0, tax 30 today
and tomorrow, population (40 + a draw below 20) million. Money 30,000, day 1, year 85.
228 draws in all.
* **The generator stands at 0 when the program has started**, so every new game of
  the original is the same game: the same eight names, the same world map. Found by
  trying all 65,536 states against the fifty owners in the running original's memory:
  0 alone fits, and with it the fifty populations and all eight players' agents (names
  and upgrade words) are the original's too — pinned in a test.
* So the upgrade word of the first and the fourth agent is 1, not 0 as the engine had
  it (the people records' +0x3C in the running mission say the same: 1, 0, 0, 1).
  No test and no pinned run changed with it.
* A territory's mission is byte +0x10 of its 19-byte record (0x5B061; the neighbours
  are +8 to +15): the numbers 1 to 50, each once. The first mission is territory 9's.
* **From the files alone to the original's second day** (`syndump newgame`): the new
  game, the first mission begun and left alone, run across midnight — and the
  original the same, copied 13 passes into day 2. With the one thing no file has,
  the menus' count of passes (636 of a day's 1008 that time), all 529 bytes compared
  are the copy's: the world map after its first midnight — four territories changed
  hands, every mood and population moved — the money, the date, and the random-number
  state. No other count gives that. A test runs it (`a_new_game_reaches_the_originals_
  second_day`).
* The research tables came in pass 61, the players' colours in 56. **Not ported**
  of 0x23880: the cheat's rich game (0x60B43), a network game's map (0x60B51: every territory but
  the first without an owner).

**The debriefing (pass 53).** `debrief.rs`; MAIN.EXE 0x246D0, called when a mission's
passes are over, and the part of the screen after it (0x37F80) that is not a screen.
* *The roster* (0x246D0), place by place; a place whose agent was in the mission (its
  team place n: the player's people record n − 1):
  * in a mission **won**, every people record whose leader is that agent and that is
    not down, by its kind's first bit of these: a passer-by (bit 0) brings 50, a
    guard (bit 3) 150, a policeman (bit 2) 150, bit 4 300; an **agent** (bit 1) that
    is alive takes the first empty place of the roster — health 16, the upgrades it
    has, no weapons, no place in the team, and a name drawn from the mission's random
    numbers (0x23540, as in a new game). Each of them follows nobody afterwards and
    is counted (0x60AFD; recruits also at 0x60AFB);
  * then the agent itself: **dead** (health below 0), its place is emptied — name
    0xFF, health −1, no upgrades, no team place, no weapons; **alive**, it has health
    16 again and the upgrade word it has in the mission, and — unless the player left
    the mission (outcome bit 3) — its weapons are what it carries now: type and
    ammunition, along its chain, eight at the most.
* *The world map* (0x3802C), for a mission not left: **won**, the territory the
  player is in becomes the player's with mood 0 (or, if it was the player's and in
  revolt — mood 0xFF — stays so with mood 0xAA) and tax 30 today and tomorrow; with
  all fifty the player's and none in revolt the outcome byte gets bit 4 and the game
  is won. **Lost** with nobody of the roster above 0 health: the game is lost, and
  0x23880 makes a new one.
* **Checked against the original:** at one moment of the first mission the outcome
  byte was set to won and the key held, and with it — nothing of the mission running
  on — a pistol's ammunition changed, an agent made dead, and five people given
  leaders in the team: a passer-by, a guard, one made kind bit 4, one made an enemy
  agent with upgrades, and one that is down. Its debriefing and the engine's, from
  the copy of that moment: the same bytes of the player's record changed —
  money 30,500, the dead agent's place empty, the pistol at 7 rounds, the recruit
  in the ninth place with the same name (0x41) and upgrades — every one of the
  record's 1047 bytes the same but the calendar's count, which runs on; the 500
  bytes of the world map the same (territory 9 the player's); the random-number
  state after the name's draw the same; and the two counts, 4 and 1.
  **Not seen in the original:** a policeman (bit 2), a mission left, a mission lost,
  the game won or lost, a roster with no empty place.
* The viewer says what the debriefing would do when a mission ends (with
  `SNAP_SOUNDS`) and carries nothing over; the game does (pass 59).

**The viewer's options (pass 51)** are not the original's and are described in the
README: loudness for music, effects and interface sounds (`audio::Gains`, applied where
the sounds are mixed — the engine and the music driver know nothing of them), and how
the 640 × 400 picture is put into the window (`scale.rs`). With the defaults the window
shows pixel for pixel what it showed before (a test holds the old routine against the
new), and the game's mouse is found through the same reckoning that places the picture.
While the options are up no pass is run; the tune, which keeps its own time, plays on —
so a tune of the mission's end can be over sooner, counted in passes, than it would be.

**The viewer shows a mission as the original's screen** (pass 48): the 640 × 400
picture made by `screen.rs` and the panel's routines, as many times its size as fits
the window. The mouse on it is the game's mouse (0 to 0x27E and 0 to 0x18E; beyond
the picture it is at the edge), the arrow keys the game's, and a pass runs in the
original's order: the hand with what the last pass's drawing found under the mouse,
the tick, the view moved twice, the drawing, the look under the mouse. C switches
to the viewer's own free camera (any zoom, any place, the markers), where the mouse
is not the game's.

**The point of the map under the mouse (pass 43).** `pick.rs`; MAIN.EXE 0x11EA0, once a
pass, and 0x4A336. From the view (the words at 0x80000 and 0x80002: the screen's place
on the map in units of 16 pixels, always an even number apart) and the mouse, less the
panel's 0x80: two map coordinates of the pixel as if it lay on the lowest layer —
(16 × view x + mouse y + (mouse x − 0x80) / 2) × 8 and (16 × view y + mouse y − (mouse x
− 0x80) / 2) × 8 — and the pixel within a 32 × 16 piece (x & 31, y & 15). 0x4A336 then
tries, nearest the eye first, every tile whose picture can cover that pixel: 36 cases
for each half of a tile's diamond, each a layer (11 down to 0), a column of the map
counted from the one under the pixel, and one of the six pieces of the tile's picture;
a tile numbered 4 or less is never taken, and one is taken when the mask of its piece
is not clear at the pixel. The 72 cases are unrolled code (7.6 KB); the engine has them
as two tables read off the listing by script. The result is layer × 0x3000 + column, or
0, and the piece (0x60B18) — which keeps its old value when nothing is found and is
used all the same. 0x11EA0 makes the point of it: z = layer × 128 + 128; x and y the
tile's corner plus, unless the tile's surface type is 0 or 16, the pixel's place in the
picture turned back into map units ((px + 2 py) × 4 and (2 py − px) × 4, with px 32
less for the left pieces and py 16 or 32 more for the lower ones). The word at 0x60B0E
is set by surface type (3 for types 1–5 and 14, 4 for roads, 2 for type 10, 1 for 12,
5 for 13, 0 for 0 and 16).
**Checked against the running original:** the mouse put at 620 random places of the map
part of the screen over twelve views of the first mission (`re/dospick.py`): point,
piece and the ground word **the same at all 620** — every piece, five of the six ground
words (no road was in view), heights from 128 to 1280, one place where nothing is
found. The recording is kept (`tests/data/pick_game01.txt`) and is a test. The viewer
now asks this routine for the point; it draws the tiles where the routine expects them
(checked with one recorded place: same pixel, same point).

**The things under the mouse (pass 43).** `World::over`; MAIN.EXE 0x1D450, the drawing
of things, which finds them as it draws. It lists the things of the tiles in view —
forty rows across the screen from a row and a column before the view's tile (table
0x5A8BC: rows of 9 and 10 tiles by turns), at most 0x187 things, none that is out of
play (flag bit 0) — each with its place on the screen: ((x − y) >> 3) + 0x80 across,
(((x + y) / 2 − z) >> 3) + 0x10 down, x and y counted from the view × 128. The list is
sorted by x + y (statics in states 0x0A, 0x12–0x15 and 0x20–0x25 count half a tile less
each way; a bubble sort, so equals keep the order of the tile lists) and drawn in that
order. A thing's box is its frame's width and height from the least x and y of the
frame's elements. As each thing that is not down is drawn the mouse is tried against
its box — **with 4 pixels to spare all round for a person, none for a vehicle, 10 for a
weapon** — and a hit is written to the word of its kind (0x60B14 person, 0x60B12
vehicle, 0x60B1A weapon) and to 0x60B10: so of each kind the one drawn last, and the
last of all. (A thing standing on a tile numbered 4 is not drawn but is still found.)
**Checked against the running original** (`re/dosover.py`): the mouse at 630 random
places — over the whole map window, round the four agents standing close together,
round a weapon lying by them, round the vehicle — each compared with the engine working
from a copy of the mission buffer taken a pass before the original's answer: **the same
at all 630**, at 179 of which the mouse was on something (a person at 106 or more, a
weapon at 35, the vehicle at 22). Not met: a list of more than 0x187 things; a view at
the map's first rows, where the original's rows of tiles run on into the memory before
the tile lists (taken as empty in the engine).

**Checked against the running original (pass 42)** — `re/doshand.py`; RE-NOTES.md, "The
hand against the original". The original's mouse buttons and keys are set as its own
handlers set them, its mouse moved for real; the engine is given, pass by pass, where the
mouse was and what the original found under it, and replays 0x2C880. Compared every
pass: all records of the mission and the hand's own variables (mode, the agent picked
and chosen, the weapon box, the clicks, all thirteen buttons with their redraw marks,
the fallen stages, the selected agent) and the outcome byte. Seventeen recordings, 865
passes: **837 the same in everything**; 6 are a real key seen a pass apart (a key that
comes when it comes); the other 22 are single copies or pairs with agreement on both
sides — copies taken mid-tick, by their look, though not each proven so. In them, the
same order on the same pass in both: 3 (map and scanner), 0x23, 0x3A, 5, 6 (by a click
on the agent, on its box, by key and by a right press on the box), 7, 0x0B, 8, 9, 0x19,
0x0A, 0x0C / 0x0E / 0x0D from the three bars, 0x10, 0x11, the 0x0F the hand makes by
itself, 0x18, the group bar both ways and the empty 0x20 of every pass in group mode;
an agent shot dead while selected (the next one chosen, twice, as in the original); and
a midnight in the middle of one recording.
**Two things the comparison corrected:** an emptied weapon box has its redraw mark set
(the table at 0x551B4 has 2 there), and the first drawing of a fallen agent's box marks
that box (0x2EEE9). **Not seen in the original:** the right button held with a weapon
that keeps firing (types 5, 6, 8), the spent weapon's order 0x16 (order 0x17: pass 69); and that a
click is not raised while one waits or the button is down (the buttons were written
into the game by that rule, not pressed).
**The viewer** run without a window (`SNAP_CLICK`): a click on the ground walks the
selected agent there, a click on another agent selects it.

**How a mission ends (pass 39).** `ending.rs`; MAIN.EXE 0x105E0, called once a pass after
the calendar. The byte at 0x60AFC is the outcome: **bit 0** the mission runs (set at its
start, 0x237B0; the main loop goes on while it is), **bit 1** won, **bit 2** lost, **bit
3** left by the player. Once bit 1 or 2 is set neither 0x104C0 (lost) nor 0x10510 (won)
does anything more, and the objectives are not looked at again.
1. *The team.* Of the local player's four people records: how many have kind bit 10
   (put into the mission) and how many are down. **Equal counts lose the mission** — the
   whole team down, in the usual case; the two counts are not of the same records.
2. *The objectives*, records 0–7 in order, each pass:

   | kind | met when | |
   |---|---|---|
   | 0 | always (written every pass) | |
   | 1 | the person (pointer) is led by one of the team, or by someone the team leads; written afresh every pass | the person gets kind bit 5 every pass, which takes it out of the noticing round; **down: lost** |
   | 2 | the person is down | |
   | 3 | never, here | **down: lost.** Such a mission is won by a scenario step of type 11 |
   | 5 | the thing's holder (+0x20) is one of the team or led by one; written afresh every pass | |
   | 0xA | no policeman (kind bit 2) is up among the people records from the ninth on | |
   | 0xB | no computer player's agent (kind bit 12) is up there that the team does not lead | |
   | 0xE | the vehicle is down | |
   | 0xF | one of the team is at its wheel | **the vehicle down: lost**, even in the pass it is taken |
   | 0x10 | everyone of the team who is up, and — of the objectives before it — every person to win over who is up and every thing to fetch, is within 0x300 of (x, y) | looked at only on a pass in which no objective before it of kinds 2, 3, 0xA, 0xB, 0xE, 0xF was still open at its turn |

   Kinds 2, 3, 0xA, 0xB, 0xE and 0xF are skipped once met. All eight statuses at 1: **won**.
3. *After the decision.* A lost mission stops running (bit 0 cleared) when more than
   0x240 counts of the clock have gone by — 83 passes — or, where there is something to
   play tunes on (0x60B49), when the losing tune has played out (pass 49: it is the
   tune, not a spoken sample, that is waited for). A won one runs until a key. Before the decision the quit key
   sets bit 3 and stops it.
**The clock, and the tick rate.** 0x60AD8 and the frame limiter's count 0x60B50 are
stepped together by a timer the game sets up at 0x27AF0: 72 Hz through the sound
library, or without it the timer chip itself at 1193182 / 16384 = 72.8 Hz (every fourth
interrupt goes on to DOS). 0x18810 holds each pass until the count has reached the speed
setting — 7 at the start of a mission, keys move it from 0 to 12, below 3 nothing is
waited for. **A pass, and so a tick, takes 7 / 72 s: 10.3 a second.** The engine's clock
moves 7 a pass (`Ending::pace`).
**Checked against the original** (first mission, whose one objective is to kill person
8): the target killed — the status in the buffer becomes 1 on the same pass as in the
engine, all eight objective records equal in every whole copy (125), and the outcome byte
reads 3; then the whole team killed: it stays 3 and the mission runs on. In a fresh
mission the team killed: outcome 5 with the random-number state the engine has on that
pass, and bit 0 cleared **83 passes later in both** (578 counts of the original's clock).
In the running game 0x60B49 and 0x60B4A are 0 and the speed is 7. Kinds 1, 3, 5, 0xA,
0xB, 0xE, 0xF, 0x10, the keys, order 2 and scenario step 11: unit tests only. Step 7
was met in pass 42 (the first mission's target driving off): the engine loses the
mission there as the original does, though the pass was not pinned.
**On the data:** with the new game's team put in and left standing, after 100 passes 55
missions are open, four have no objective and are won on their first pass (GAME90, 91,
98, 99), and GAME37's team is shot dead within 53 passes.

## The mission screen's letters — HREQ.DAT (verified, `font.rs`)
30,720 bytes unpacked: three sets (colours) of 160 letters of 64 bytes. A letter is 8
pixels wide; a row is four bytes, one a bit plane (the first the colour number's bit 0),
the leftmost pixel a byte's top bit. MAIN.EXE (0x4F69B, font pointer 0x60ABC, loaded
from data/hreq.dat — data/lreq.dat on the low-resolution screen) draws 12 rows; the last
16 bytes of a letter are not used. Letter number = character − 0x20. Verified by the
panel's line of words matching the original's page to the pixel.

## Sampled sounds — SOUND-0, SOUND-1, GSOUND-0 (verified, `sound.rs`)
A .TAB of 32-byte records and a .DAT. Record 0 is not a sample (its length field is the
.DAT's size); a sound's number is its record's. In a record: **+0x12** `u32` the
sample's place in the .DAT, **+0x1A** `u32` its length, **+0x1E** its rank, **+0x1F** a
byte the playing goes by (below); the first 0x12 bytes are 0 (the game keeps an address
at +0x0E). Each sample is a whole Creative Voice File: 26-byte header (the text, 0x1A,
header length 0x1A, version, version's complement + 0x1234), then blocks of a type byte
and a 24-bit length — type 1: a time constant (rate = 1,000,000 / (256 − it)), a packing
byte (always 0: plain 8-bit unsigned), the samples; type 0 ends. All 68 samples of the
three banks are one sound block; two of the menus' are wrapped in a repeat (types 6, 7).
* **SOUND-0** is a mission's (MAIN.EXE's file list at 0x540C0): 28 samples, 20 with
  sound in them (203,851 bytes; 4,716 to 12,500 a second), the other eight empty with
  rank 0. **SOUND-1** is the menus' (list at 0x5BB10; loaded by 0x37600): 13 samples.
  GSOUND-0 is GMAIN.EXE's, the German program's: sample 6 is taken out (empty, with rank
  0), 4, 21, 23, 24 and 28 are others, and in the rest of those with sound a few bytes
  differ. Ours never loads it.
* The ranks of SOUND-0 (second byte in brackets where set): 1: 90 [1] · 2: 80 · 4: 99 ·
  5: 98 · 6: 98 [1] · 7: 9 · 9: 110 · 11: 98 · 12: 98 · 13: 100 · 14: 101 [1] · 17: 1 ·
  21: 79 [1] · 22: 110 · 23: 111 [1] · 24: 111 [1] · 25: 77 · 26: 78 [1] · 27: 77 ·
  28: 76 [1].

## Music — SYNGAME.XMI and SAMPLE.AD (verified, `xmidi.rs`)
**SYNGAME.XMI** is an IFF file: chunks of a four-letter name, a length (big-endian) and
that many bytes. `FORM XDIR` (an INFO chunk: the number of sequences, 5), then `CAT
XMID` holding five `FORM XMID`, each with **TIMB** — a count (`u16`, little-endian),
then a patch and a bank for every timbre the sequence wants — and **EVNT**, the events
(1724, 1252, 10386, 222 and 722 bytes; 7, 6, 14, 4 and 7 timbres, 38 in all, 18
different). The driver (0x127DB, 0x13593) skips to the first FORM or CAT of type XMID
and steps from chunk to chunk by the length alone. **Events**: MIDI messages, but a
byte below 0x80 between two messages is a wait of that many 120ths of a second (waits
add up), and a note-on (9n note velocity) is followed by its length in the same units
— 7 bits a byte, most significant first, every byte but the last with its top bit set
— and has no note-off. FF 2F 00 ends the track. The tunes use controller 7 (volume),
0x74 and 0x75 (a loop's start and end) and no other; no pitch wheel.
* The five: **0** the mission's (its events 115 s long, in a loop for ever), **1** when
  another player's agent is near (37 s, the same), **2** (120 s, the same; the only
  one with drums), **3** lost, **4** won.

**SAMPLE.AD** (and SAMPLE.OPL, byte for byte the same) is the driver's timbres, read by
MAIN.EXE (0x3B4E0): 162 entries of 6 bytes — patch, bank, `u32` place in the file —
then FF FF; at each place `u16` length (14, counting itself) and 12 bytes: **+2** the
transposition (signed; on the drum channel the note to play), **+3…+7** the
modulator's registers 0x20 (tremolo, vibrato, sustain, rate scaling, multiple), 0x40
(key scaling, level), 0x60 (attack, decay), 0x80 (sustain, release), 0xE0 (wave form),
**+8** register 0xC0 (feedback; bit 0: the operators added), **+9…+13** the carrier's
five. Bank 0 is the melodic patches, bank 127 the drums by note. MAIN.EXE's name for
the file is "DATA/SAMPLE." and the driver's own suffix, "AD".

## Not yet decoded
| File(s) | Size (unpacked) | Notes |
|---|---|---|
| MISSxx.DAT (250) | text | mission briefings, `|`-separated sections — next pass |
| MCONSCR.DAT | 64000 raw | 320×200 screen, no palette |
| MLOGOS, MMINLOGO, MMAPBLK | RNC | logo/map-block bitmaps |
| HFNT01.DAT | RNC | a font, not yet read (HREQ.DAT is the mission screen's letters — above) |
| ISNDS-n | | the intro's samples (INTRO.EXE 0x11268), laid out like SOUND-n; `syn-game/intro.rs` |
| INTRO.XMI | | the intro's music, one tune, with SYNGAME.XMI's instruments (SAMPLE.AD); `syn-game/intro.rs` |
| GAMEFM.DLL, GAMEDG.DLL | 19968, 8464 | the sound drivers MAIN.EXE loads (LX executables): AIL/32's a32adlib (music; ported, pass 50) and a32sbdg (Sound Blaster samples) |
| MAIN.EXE | 518713 | DOS/4GW LE executable — DOS-matching reference |

## DOS-match checklist (needs the running original)
1. ~~HPOINTER row 0: drawn or skipped? Cursor hotspot.~~ — pass 46: skipped; the sprite's second row is 16 above the mouse, its left edge 16 to the left.
2. ~~Map camera origin and tile draw order~~ (pass 47: `screen.rs`); ~~scroll limits~~ (pass 48: `view.rs`, the mission file's four words).
3. ~~In-game sprite colour mapping~~ — pass 47: a sprite's colour numbers are the mission palette's own.
4. ~~Which HPALxx goes with which mission~~ — pass 44: the table at 0x54170 (remainder by 5, plus 1).
5. FLC playback rate per menu animation.
6. Ped-kind names other than agent; enemy vs. player agent slots. (Objective kinds: decoded, pass 39.)
7. ~~Map-info bound units~~ — pass 48: the view's limits, 16 pixels a unit.
8. ~~Thing/tile draw order~~ — pass 47: things over the tiles in list order, then the tiles in front put back over each (0x43806).
9. ~~Tick rate~~ — found in pass 39: 72 Hz clock, 7 counts a pass.
10. Compare wandering with DOS (when is the RNG first drawn from after loading?). How the column pointer table at [0x55358] is built, to know what a read above the top layer returns. Are people with flag bit 0 drawn (bodies)?
11. Scenario types 3, 4, 5, 7, 10, 11 and the states they set.

## The screens between missions (pass 54)

Crate `syn-menu`. The M*.DAT animations (FLC, 320 x 200) are the screens'
grounds and carry their colours; MSPR-0 holds the pointer (sprite 63) and
the sets of letters (a set starts at the sprite of its space: 0x413 titles,
0x301 lines, 0x278 lit lines; the table's width and height are doubled when
loaded, and halved again when drawn). Ported: the page pair, sprites, words,
the pointer, and the main menu's drawing, lit line, click and keys.
`syndump menu <DATA> <out.bin> [<mouse x> <mouse y>]...` writes the page
(64000 bytes) and colours (768) after those passes; `re/dosmenu.sh` sets it
beside the original's.

## Animations between missions, and the game's window (pass 55)

M*.DAT as MAIN.EXE's own player reads them (`syn-menu::film`, port of
0x3C558; see RE-NOTES for its quirks): a 12-byte head (length 12, 0xAF12,
frames, width, height), then frames (0xF1FA) of parts 7 (changes), 15
(whole picture), 4 (colours). One frame more than the head's count is in
the file and is not played.

New crates: `syn-shell` (sound device and mixing, scaling, settings, the
options overlay — moved out of the viewer, which now uses it) and
`syn-game`, the program `open-syndicate`: title, main menu, the animations
between, sample cues from SOUND-1, quit. A screen that is not ported shows
a notice (the port's, not the game's) with a way back to the main menu.
`syndump menu <DATA> <out.bin> <way in> [m X Y | d X Y | u | k BYTE | s N |
p]...` runs the loop without a window.

## The world map's files (pass 56)

MMAPBLK.DAT (RNC, 140800 bytes): 50 pictures of 64 x 44 bytes, one a
territory in the order of the table at 0x5539C; a byte that is not 0 is a
pixel of the territory. A picture covers 128 x 88 of the 640 x 400 from the
territory's place (`syn-menu::world::PLACES`). MMINLOGO.DAT (RNC, 10240
bytes): 40 signs of 16 x 16 bytes, not 0 where the sign is.

`syn-menu` now carries the game between screens (`Campaign`: the calendar
and world map, the random numbers, rosters, the players' colours and signs)
and has the world map (`map`), from which the calendar runs. `open-syndicate`
shows it: BEGIN MISSION, pick a territory, BRIEF — and there the briefing is
not ported. In the game Escape is now the original's (back); the options are
on F12.

## The briefing's files (pass 57)

MISSnn.DAT (English; MISSlnn.DAT for language l = 1 French, 2 Italian, 3 German, 4 Spanish, the last two
read by programs of their own;
RNC): text. Lines of numbers, a line `|`, lines of numbers (one may end in
`O`, one in `A`), a line `|`, then the briefing's words in parts kept apart
by `|` — see RE-NOTES for how they are read. MLOGOS.DAT (RNC): the signs at
32 x 32 bytes each. The little map is drawn from the mission's own
GAMEnn.DAT (people) and MAPnn.DAT with COL01.DAT (a tile's kind).

`syn-menu::brief` is the briefing; `open-syndicate` shows it after BRIEF on
the world map. ACCEPT leads to the team's screen.

## The team's screen's files (pass 58)

MSELECT.PAL (RNC, 768 bytes): the screens' 256 colours, 6 bits each of
red, green and blue, sent whole when the screens are come into. MSELECT.DAT
and MSELOUT.DAT are its animations in and out. Its pictures are sprites of
MSPR-0 (the parts of an agent, the things carried small and large); the
agents, the mods and the things to carry are tables of MAIN.EXE (see
RE-NOTES), in `syn-menu::gear`.

`syn-menu::team` is the screen; `open-syndicate` shows it after ACCEPT in
the briefing. Its ACCEPT leaves the screens for the mission (pass 59); RESEARCH
came in pass 61.

## A mission from the screens and back (pass 59)

New crate `syn-mission`: `Files` (what every mission is run and drawn from,
read once) and `Mission` (begun from a number, a team, the calendar and the
players' colours; `step` with the program's timer, or `pass` for a caller
with its own pace; `screen`, 640 x 400 colour numbers; `Sound`, what it is
heard on). The viewer runs its missions through it too.
`syn_engine::pace` is the wait and the keys F1 to F5 of 0x18810, for the
mission and the screens alike.

A mission's colours: HPALnn.DAT, nn the byte at 0x54170 + mission — the
remainder by 5, plus 1, for 0 to 49. Mission 50's byte is 0 and there is no
HPAL00.DAT: the colours stay the last mission's, or HPAL01.DAT's, which the
program starts with.

MGAMEWIN.DAT (won), MENDWIN.DAT (all fifty territories), MENDLOSE.DAT
(lost), MLOSEGAM.DAT (nobody left): animations with colours of their own,
played with scripts (RE-NOTES). `Campaign::into_mission` and
`from_mission` carry the game across.

## The debriefing's screen (pass 60)

MDEBRIEF.DAT and MDEOUT.DAT are its animations in and out; all it shows is
MAIN.EXE's words and numbers. `syn-menu::debrief` is the screen,
`syn-engine::research` what weapons brought home change, `World::tallies`
what a mission counts. With it the game goes round without a stop: world
map, briefing, team, mission, debriefing, world map.

## Research (pass 61)

MRESRCH.DAT and MRESOUT.DAT are its screen's animations in and out; all else
is MAIN.EXE's. `syn-engine::research` is the state and what an hour does to
it — a part of `Calendar`, so that it goes on in the screens and in a mission
alike and is carried in and out with the date and the money — with the
tables of what can be researched; `syn-menu::research` is the screen,
`syn-menu::lists` the lists and the closer looks it has in common with the
team's. Load and save came in pass 62, configure company in 63; not ported still: several players.

## Saved games — NN.GAM (pass 62, verified both ways, `syn-menu/record.rs`)

`C:\SYND\SAVE\00.GAM` to `09.GAM` in the original; ours are the same files in
`~/.local/share/open-syndicate/saves` (`$XDG_DATA_HOME`, or
`$OPEN_SYNDICATE_SAVES` for the directory itself). Either program loads the
other's. 28,247 bytes, little-endian, the memory of the original one piece
after another:

| at | bytes | from | |
|---|---|---|---|
| 0 | 20 | | name, up to 19 letters and a 0 |
| 0x14 | 8 × 1047 | 0x5E49C | the players: +0 money (dword), +4 count of the day, +8 day, +0xA year, +0xE 1 played by somebody or 2, +0xF colour, +0x10 sign, +0x11 the player's name (18), +0x23 the company's (18), +0xB5 first people record, +0xB6 agent picked, +0xB7 mission last begun, +0xB9 and +0xEB 50 bytes each of what was bought at the briefings, +0x11D the roster (18 × 40, `Recruit`), +0x40B 1 once the computer has had agents of it |
| 0x20CC | 50 × 10 | 0x5539C | the world map (`Territory`) |
| 0x22C0 | 20 × 501 | 0x57BF4 | things to carry: +0 name, +1 price (dword), +5 shots less one, +7 a shot's price (dword), +0xB range, +0xD research's unit (dword), +0x11 progress, +0x13 chart (240 words), +0x1F3 the next thing, +0x1F4 disguise |
| 0x49E4 | 18 × 491 | 0x55780 | things to build in: +0 name, +1 price (dword), +5 words, +6 unit, +8 progress, +0xA chart, +0x1EA the next |
| 0x6C6A | 489 | 0x55594 | research: state, kind, thing, funding (dword), unit, chart |
| 0x6E53 | 4 | 0x60AA4 | the roster's numbers in the team's four places |

## Configure company's files (pass 63)

MCONFUP.DAT and MCONFOUT.DAT are the ways in and out, as the other screens'.
MCONSCR.DAT is the screen's ground as it is: 320 x 200 bytes, one a pixel, not
packed. MLOGOS.DAT has the 40 signs, 32 x 32 bytes each, 0 for the ground and
anything else for the player's colour.

## American Revolt's files (pass 67)

`DATADISK/DATA` has the first game's names with its own contents, but for these:

| File | |
|---|---|
| HSPR-0-D, MSPR-0-D (.TAB, .DAT) | the sprites of missions and of the screens (HSPR-1-D is GMAIN.EXE's) |
| SOUND-D, GSOUND-D | the samples of missions, the second GMAIN.EXE's; SOUND-0, SOUND-1 and GSOUND-0 lie beside them |
| MULTIOPT.DAT, MULTIOUT.DAT | the main menu's ways in and out (MOPTION, MOPTOUT are not used) |
| MMULTI.DAT, MMULTOUT.DAT | the network game's screen |

There is no HSPR-0.DAT; that and HSPR-0-D.DAT tell the two apart (`find.rs`). The formats are the
same. Missions 1 to 50 are its campaign, and GAME90 to GAME99 are not of it.

**The program in front of both** (SYND.EXE, in the folder above `SYNDICAT` and `DATADISK`) has a `DATA` of its own
(`find::front`):

| File | |
|---|---|
| TITLE, LANGUAGE, SOUNDOF, SOUNDIO, SOUNDC, SELECT (.DAT) | a screen each: 64,000 bytes, 320 x 200 of 8 bits, then 768 of its palette, 6 bits a part |
| MAIN, MAINS (.DAT) | the same, a larger choice of the two games; SYND.EXE does not name them |
| LIGHT.DAT | 32 x 256: for a brightness and a colour of SELECT.DAT's palette, the colour that is as near as there is to it, from black to its own |

`SYND/SYND.INF` is what it was answered once: the line MAIN.EXE is started with (`main /c0 /iirq7 /idma1 /iio220`).

**A saved game** has 48,843 bytes (`record.rs`):

| at | bytes | from (AR) | |
|---|---|---|---|
| 0 | 20 | | name |
| 0x14 | 4 | 0x652E4 | not 0 in a network game |
| 0x18 | 9 × 1069 | 0x73C1C | the players, 22 bytes longer than the first game's, and one more |
| 0x25AD | 50 × 10 | 0x6536C | the world map |
| 0x27A1 | 20 × 501 | 0x67BC4 | things to carry |
| 0x4EC5 | 18 × 491 | 0x65750 | things to build in |
| 0x714B | 489 | 0x65564 | research |
| 0x7334 | 10020 + 8838 + 489 | 0x6CB40, 0x6A6CC, 0x6A4E0 | the same three for a network game |
| 0xBEC7 | 4 | 0x73B88 | the roster's numbers in the team's four places |
