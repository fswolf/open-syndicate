# MAIN.EXE notes

MAIN.EXE is a DOS/4GW LE executable (LE header at file 0x28B8). `re/le.py` loads it with
fixups applied; `re/da.py <addr> [count]` disassembles (needs `pip install capstone`).
Addresses below are in the loaded image.

| object | base | size | content |
|---|---|---|---|
| 1 | 0x10000 | 0x3FDF4 | code (jump tables are embedded in it) |
| 2 | 0x50000 | 0x13E60 | data |
| 4 | 0x80000 | 0x1C632 | mission buffer and globals |

## Data
| address | what |
|---|---|
| 0x80108 | mission file buffer (GAMExx.DAT is loaded here by 0x10E63); its first word is the RNG state |
| 0x8010E | tile grid |
| 0x8810E | pointer base: `p + 0x8810E` is the address of thing `p` |
| 0x88110 / 0x8DD10 / 0x8E790 / 0x91670 / 0x95E70 | people / cars / statics / weapons / effects |
| 0x97C70 | scenarios |
| 0x9BE30 | map info (map number) |
| 0x55358 | pointer to the table of map column pointers (0x3000 dwords); how it is filled is not found yet |
| 0x55338 | pointer to the frame table (HFRA, 8 bytes per frame) |
| 0x60AC0 | pointer to the surface-type table (COL01) |
| 0x60B28 / 2A / 2C | working x / y / z of the thing being updated |
| 0x5E128 | height change of the last step test |
| 0x5A95E | arctangent table, 257 words |
| 0x5AB60 / 0x5AD60 | sine / cosine tables, 256 words each, 256·sin truncated; cos[h] = sin[h + 64] exactly |
| 0x4FC81 | first guesses for the integer square root, 32 words |
| 0x5A7B4 | weapon weights by type, 20 words |
| 0x55300 | word cleared at the start of the people loop; set by the first avoidance of the tick |
| 0x60B4E | byte that stops scenario fetching when set; read at 0x31FDA, no direct write found |
| 0x5E12C | word cleared before each person; a handler sets it to skip the animation choice |
| 0x60AFC | the mission's outcome: bit 0 running, 1 won, 2 lost, 3 left (pass 39) |
| 0x60674 | list built by 0x31DF0 each tick, 4 bytes per entry, count at 0x60AE8 |

## Code
| address | what |
|---|---|
| 0x34110 | per-tick loop over people; state dispatch through the table at 0x34054 |
| 0x31FC0 | state 1: fetch next scenario step (jump table 0x31F8C) |
| 0x32130 | states 2/3: walk to target (vehicle branch 0x37110) |
| 0x2FC10 | set speed, take one step toward the target, set facing |
| 0x29480 | the step: snap when speed² > distance², else move along sine/cosine |
| 0x4FAD9 | arctangent of (dx, dy) |
| 0x30180 / 0x30120 | walking speed: agents' load penalty, then scaling by the level pair |
| 0x30250 | arrival: choose the next state |
| 0x2FC70 / 0x2FD20 | step test and commit (0x29530) |
| 0x122D0 / 0x12340 | ground height, modes A / B |
| 0x12400 / 0x125F0 | tile probe, modes A / B (jump tables 0x123B0 / 0x125A0) |
| 0x307B0 | walk avoidance: find the wall, try both ways round with two copies of the person, enter state 0xE/0xF; fallback 0x30BFB |
| 0x2FFF0 / 0x2FE70 | is a step of 128 refused / the copies' step test (±64) |
| 0x30DB0 | a copy's heading choice (wall side first, then away by quarters) |
| 0x29360 | larger of abs(dx), abs(dy) |
| 0x4FA93 | memcpy(src, dst, n) |
| 0x321C0 | states 4/5: go to the object in +0x2C (walk, or drive) — **ported** |
| 0x32300 | state 6: get into the vehicle in +0x2C — **ported** |
| 0x32480 / 0x32560 | states 7 (get out) / 8 (ride as a passenger) — **ported**; 0x32660 uses ecx unset when the passenger's vehicle is the head of its train |
| 0x32FC0 / 0x32F00 / 0x32F60 / 0x32CE0 / 0x32EA0 | states 0x11–0x15: what an event does to a person — **ported** |
| 0x32DC0 / 0x32C10 | states 0x16 (thrown) / 0x17 (running about) — **ported** |
| 0x33050 / 0x33090 / 0x330F0 | states 0x18 / 0x19 / 0x1B: dying — **ported** |
| 0x3A1D0 / 0x3A300 | scatter / destroy the weapons a person carries — **ported** |
| 0x29270 / 0x29660 | free a record (type byte 0) / take it out of its tile list — **ported** |
| 0x315E0 | on a death: kill counters for the current player (0x60AF4–0x60AFA, player record at 0x5E551 + player × 1047) — **ported** (pass 60); marks the attacker — **ported** |
| 0x33230 | state 0x1D wander |
| 0x306D0 | wanderer refused: find the wall, enter state 0xE/0xF |
| 0x32930 / 0x32AA0 | states 0xE / 0xF: follow a wall (turn −0x40 / +0x40); leader branch (+0x20) not decoded |
| 0x30CC0 | wall-follow heading choice |
| 0x2FF80 | is a step along a heading refused? |
| 0x29390 | move the working x/y along a heading |
| 0x17510 / 0x4FC4B | distance / integer square root |
| 0x33E60 | state 0x29: wait on a platform tile |
| 0x330D0 | state 0x1A: inactive |
| 0x10E20 | RNG: `seed = seed·0x24A1 + 0x24DF` (16-bit), result `seed % n`; seed at 0x80108 |
| 0x33DC0 | state 0x28: trigger zone, one row of 5 tiles per tick |
| 0x31340 | per-tick routine before the state handler: lethal tile (type 10), traffic on roads (jump tables 0x31244 by state, 0x312F8 by surface type) |
| 0x36730 | is a moving vehicle coming along the lane under a position (0x36440 / 0x364F0 / 0x365B0 / 0x36670: one scan per lane direction) |
| 0x36870 | is the tile road (types 6–9, 11) |
| 0x33C00 / 0x33B80 | states 0x27 (get off the road) / 0x26 (wait at the kerb) |
| 0x33B40 | state 0x21: stand still until the animation's last frame, then state 0x1A and flag bit 0 |
| 0x31F60 | state 0: clear flag 0x08, advance the frame, take an event |
| 0x29290 | advance the sprite frame (frame = frames[frame].next); returns byte +5 bit 0 of the new frame |
| 0x30600 | take the pending event (+0xC): bits → states 0x15/0x14/0x12/0x13/0x11; bit 0x400 → 0x302A0 (change of sides), not decoded |
| 0x29530 | commit a position: edge wrap, z & 0xFFF, relink into the tile list at its head |
| 0x39FB0 | weight of the weapons a person carries (table 0x5A7B4, 20 words) |
| 0x2FAE0 / 0x2F990 | agents only, every tick before the handler: tick counter +0x53, regeneration of +0x14, the three level groups (periods table 0x2F980) |
| 0x31DF0 | after the handler: builds the list at 0x60674 of people with kind bits 0xE and no leader, which 0x31830 reads the next tick — **ported** (pass 32) |
| 0x1CD10 | after the handler unless [0x5E12C] is set: chooses the animation (+0x12) by state (jump table 0x1CC54); weapon-type tables at 0x5A546 (stand), 0x5A56E (walk), 0x5A596 (state 0x2B), and 0x5A5E6 / 0x5A60E / 0x5A636 for base animation 1; 0x5A5BE and 0x5A65E are unreferenced |
| 0x55348 | pointer to the animation table (HSTA: first frame of each animation) |
| 0x104C0 / 0x10510 | the mission is lost / won: unless bit 1 or 2 of 0x60AFC is set already, set bit 2 / bit 1, [0x5C34C] = the clock, [0x5C354] = 1, speech sample 0x18 / 0x17 (0x10510 also puts up a message, 0x2C2E0) — **ported** but for sound and message (pass 39). Called by scenario steps 7 / 11 and by 0x105E0 |
| 0x3D790 | abs() |

## The tick (0x29250)
wind `0x292D0`, people `0x34110`, weapons `0x3A970`, effects `0x1EB80`, statics `0x2B940`,
vehicles `0x39890` — in that order. All six are ported (weapons and effects in full
since pass 37, vehicles since pass 38).

## Weapons and effects
| address | what |
|---|---|
| 0x3A970 | **ported** (types 1, 3 and 0xC going off since passes 36–37). Per-tick loop over weapons (36-byte records from 0x91670); jump table by type at 0x3A920 (types 0–0x13). See FORMATS.md, "Weapons loop" |
| 0x3A100 | **ported.** 1 if the person's weapon in hand (+0x44) has +0x14 below 0; the people loop then clears +0x46 (agents only) |
| 0x3A130 | put away the weapon in hand: unchains it (+0x1C/+0x1E links), clears its +0x20 and flag bit 0, clears the person's +0x44/+0x46 — **ported** (pass 33) |
| 0x3A8B0 | make a shot: 0x253F0(x, y, z), then facing, +0x1B, +0x14, state, +0x1C (the firer) — **ported** (pass 22) |
| 0x3A900 | type 0xC: take the event; bits 0xD9 set the timer to −1 — **ported** (inside the loop) |
| 0x30060 | (person, n): how far the third level group (+0x50 now, +0x51 aim) pulls a quantity of n: 0 at rest, n·(aim − now)/(255 − now) above, n·(aim − now)/now below — **ported** (used for the spread of a shot) |
| 0x10360 | (sample, thing): start a sound at the thing's place on screen, for the current player's things — left out |
| 0x253F0 | allocate an effect record (30 bytes, table 0x95E70..0x97C70) — **ported** (pass 20) |
| 0x1EB80 | per-tick loop over effects; jump table of 0x35 states at 0x1EAA8 — **ported** (passes 20 to 37). (Earlier notes took this for the weapons loop: wrong.) |
| 0x5A73A / 0x5A6C2 | by weapon type: full charge / range (used >> 7) |
| 0x60B45 | 1 in a network game: its one writer is the network menu (0x297D0, `mov byte [0x60B45], bh` with bh = 1). Gates type 0xA's work and a branch of the calendar |
| 0x39FF0 | start the firing count: if the weapon in hand is not spent, +0x46 = 0x5A6FE[type]. The only store of a nonzero value to +0x46 in the program — **ported** |
| 0x31EC0 | shoot at (x, y, z) — **ported**. Called from 0x331E9 (state 0x1C), 0x33928 and 0x33A77 (state 0x20, 0x337B0) and four places in 0x25A10 (the player's orders; that routine also sets state 0x1C at 0x26747 / 0x26793) |
| 0x33FB0 / 0x34030 | states 0x2B (firing) / 0x2C — **ported**. 0x3A0A0: 0x5A6EA[type of the weapon in hand], 0 with none — **ported** |
| 0x33120 | state 0x1C: stand and shoot. Speed 0, +0x46 = 0; n = 0x300C0(p, 100); a spent weapon in hand is changed by 0x3A390(p, 0) (same weapon back → 0x30250); reach = 0x30060(p, 0x5A6C2[type] >> 8) << 8; target = 0x316D0(p, reach, n); if any, 0x31EC0 at it, 128 up. Then a frame; +0x42 counts down and at 0 → 0x30250; the state becomes whatever 0x30600 says — **ported** (pass 32) |
| 0x31830 | before the people loop each tick: [0x55302] counts down; then up to eight people, taken in turn by the counter at 0x8010A (the mission header's second word), are checked against the list 0x60674 that 0x31DF0 builds: by state (jump table 0x31774) and kind, someone within 0xE00 who is on another side, in reach of a weapon (0x3A390 picks one) and in sight (0x30EB0) puts the person in state 0x1C facing them with +0x42 = 3; out of sight and unarmed → state 0x1F after them (+0x2A) — **ported** (pass 32; the full account is in FORMATS.md) |
| 0x300C0, 0x3A390, 0x316D0, 0x30EB0 | helpers of the two above — **ported** (passes 28, 31, 32) |
| 0x32F13, 0x3313C, 0x337EB, 0x3A1F0, 0x3A314, 0x3A1BE | the places that clear a person's +0x46: 0x32F00 pushed, 0x3A1D0 drop, 0x3A300 destroy are ported; so are 0x33120 and 0x337B0 (pass 32); 0x3A130 is not |

## Vehicles
| address | what |
|---|---|
| 0x39890 | **ported.** Per-tick loop over vehicles (42-byte records from 0x8DD10 to [0x60ADC]). A vehicle with +0x20 set is coupled: it is put at that thing's position plus +0x22/+0x24/+0x26 (0x29530). Then the state table (0x397D8, states 0–0x2B): per kind of vehicle two "sound" states (0x39660), one burning (0x39730), one wreck (frame advance only), each with an animation base and a heading rule (8 directions, 4 quarters, or for trains a base per +0xE variant plus a half-turn bit). The loop ends by setting the animation and its first frame. States 0x00, 0x15–0x1B, 0x20–0x23 do nothing. |
| 0x39660 | **ported.** Sound vehicle: health (+0x14) below 0 → health 100, next state, flags 0x108, explosion via 0x253F0. Driver moving at 32 or more (agent driver, or any driver for kinds 5/6 and trains) → 0x12880 with a 240 × 240 × 256 box and bit 0. Heading snapped to a quarter turn, frame advance, then 0x395D0. |
| 0x395D0 | **ported** (pass 38). Pending damage (+0xC) unless flags 0x100: if driver ≠ +0x16, the first of bit 3 → −10 health, bit 4 → −300, bit 7 → −300, bit 6 → nothing, each followed by 0x39530; the event keeps only bit 9. |
| 0x39730 | burning: health counts down; below 0 → next state and, if +0x16 is one of the current player's agents, the argument is added to [0x60AF0]; flags 0x108, frame advance, 0x394E0. **Ported** (pass 38) but for the score. |
| 0x37110 | **ported.** Driving, called from the walk state (0x32130) for a person whose +0x24 is a vehicle. Vehicle states 5/6: straight for the target. Others: by road — 0x36A50, lane keeping with 0x36900, a new way on each new tile (0x36EC0), then 0x29530 for the vehicle and, back in the walk state, for the driver. |
| 0x36A50 | **ported.** Look ahead n tiles (called with 6) and set the driver's speed |
| 0x36EC0 | **ported.** The way to go from the tile at 0x60B5E/5C/5A toward the target at 0x60B54/56/58 |
| 0x36C20 | **ported.** Is the next tile in a direction a lane for it (type 8 for +y, 9 for −y, 7 for +x, 6 for −x) |
| 0x36940 | **ported.** First person or vehicle on the tile at 0x60B5E/5C/5A |
| 0x369D0 / 0x36A20 | **ported.** Match another vehicle's driver's speed less n / brake by n |
| 0x36900 | **ported.** Move a coordinate toward an offset inside its tile, by at most 32 |
| 0x12880 | **ported** (for sources that are not shots): area hit — event bits to everything in a box; per-type boxes, statics by state through the table at 0x127D0; type table 0x127B8. Calls 0x127A0 (record the attacker, type-3 sources) and 0x29460 (direction) |

### Effects — survey (passes 20–21: fire, blasts, smoke, bullets, beam and flame are ported; see FORMATS.md)
Record: 30 bytes, type byte 3; 0x253F0 takes the first free one, sets x/y/z, flags 0,
frame 0, animation 0xFFFF and links it (0x296D0). +0x14 a count (range in steps for a
shot), +0x1A heading, +0x1B pitch, +0x1C who made it. The loop (0x1EB80) puts x/y/z in
the working globals, jumps by state, and ends like the other loops (a changed nonzero
animation starts at its first frame). 26 distinct handlers:

| states | handler | note |
|---|---|---|
| 1–6 | 0x1EBE5 | frame advance only |
| 9, 0xC, 0xF, 0x12, 0x2B, 0x31, 0x33 | 0x1FB07 | free the record — the last state of each sequence |
| 0, 0x13–0x1C, 0x23–0x25 | — | nothing |
| 7, 8, 0xA, 0xB, 0xD, 0xE, 0x10, 0x11 | 0x1EBF0 … 0x1EFA9 | fire and the three blasts — **ported** |
| 0x1D → 0x1E → 0x1F | 0x1EFC3, 0x1F034, 0x1F473 | **ported.** **a bullet** (weapon types 2, 4, 5, 6, 9). 0x1D: flag bit 0, state 0x1E, animation 0x17E. 0x1E, in the same tick: up to +0x14 steps of 128 along heading and pitch (0x293E0); a step into something solid (0x12150) stops at the point before; otherwise 0x13870 with a box 128 × 128 × 256 at z − 128 and bit 0x40, and a hit stops there. Then the record is put at that point ± 32 (two RNG draws), flag bit 0 cleared, state 0x1F |
| 0x20–0x22 | 0x1F1C9, 0x1F1DC, 0x1F2B8 | weapon type 8. 0x20 and 0x22 **ported**. 0x21, read: four times a tick — move 38–48 along the heading and with the wind, event bit 3 in 64 × 64 × 64, stop (state 0x22) when inside something solid (0x12150) or when +0x14 runs out, a frame one time in three; then commit. **Ported** (pass 21) |
| 0x26–0x28 | 0x1F2D8, 0x1F341, 0x1F473 | weapon type 7. 0x26/0x27, read: like the bullet but it does not stop at a hit — each step of 128 gives event bit 4 in 128 × 128 × 128 (0x12880) and it ends only inside something solid; animation 0x185. **Ported** (pass 21) |
| 0x29, 0x2A | 0x1F48A, 0x1F4A0 | smoke — **ported** |
| 0x2C–0x30 | 0x1F529 … 0x1F763 | weapon type 3's rocket and its puffs — **ported** (pass 37) |
| 0x32 | 0x1F7D9 | weapon type 1 — **ported** (pass 36) |
| 0x34 | 0x1F88C | weapon type 0xC going off — **ported** (pass 37) |

Helpers: 0x13870 (925 instructions; the bullet's hit test: type table 0x13794, armour
table 0x137AC, statics by state 0x137BC — **ported**), 0x12150 (is a point inside something
solid: table 0x5A510 by surface type, four points — **ported**), 0x3A8B0 (make a shot —
**ported**), 0x293E0 (28; step along heading and pitch: x += sin(h)·n >> 8,
y += cos(h)·n >> 8, z += sin(pitch)·n >> 8), 0x1EA30 (smoke in every free record of the
first 128 — **ported**), 0x387E0 (queue a sound — left out), 0x38AC0 (not read).
0x292D0 / 0x29330: turn the wind / add it to the working x and y — **ported**. The wind
lives at 0x9BC70..0x9BC7B, inside the mission buffer (file offset 0x1BB68), and is set at
mission start by the code at 0x25232. 0x29660 / 0x296D0: take a record out of / put it
into its tile list — **ported**. The bullet states also keep two
counters for the current player's agents ([0x60B02], [0x60AFE]) through the player record
at 0x5E551, which the engine does not have.

## Side by side with the running original (DOSBox)
The original runs headless: DOSBox 0.74 under Xvfb, driven with xdotool (`re/dos-start.sh`
goes from the intro to the brief of the first territory, `re/dos-start.sh go` starts the
mission; `re/dosmatch.sh` finds the last tick at which the engine's RNG state is among the
recorded ones and diffs that tick; `re/dos-x.sh` sends keys and clicks and takes screenshots; `re/dosbox.conf`).
`re/dosmem.py` reads the game's memory out of the DOSBox process (/proc/<pid>/mem): it
finds MAIN.EXE's data object by a string, and the mission object by two fixed-up operands
— DOS/4GW loads the objects at other distances than the file has (here the mission object
sits 0x1C000 lower relative to code and data). `syndump snapshot <DATA> <GAME> <ticks>`
prints the engine's records in the same terms and `re/dosdiff.py` compares the two.
Any mission can be put in front of the original by copying its GAMExx.DAT over
DATA/GAME01.DAT in the copy DOSBox runs from: the first territory then loads it, map and all.

First results (pass 24):
* **Mission start.** The wind is (6, 14), strength 16, heading 16, as ported from 0x25232.
  The four selected agents are people 0–3; **people 4–7 (the other agent records) are
  freed**, each agent is given a weapon (a type-2 one with 12 rounds, shown with animation
  0x170 as the weapons loop gives it) and the agents' kind word becomes 0x0402. This
  start-up routine is **not ported**: the engine still starts from the bare file.
* **GAME01, 827 ticks** (a quiet mission, nobody moves): the RNG state and the wind are
  identical tick for tick — exactly one draw a tick, the wind's — and at tick 827 every
  record the engine has agrees with the original in position, flags, frame, animation,
  state, heading and health: 10 people, the vehicle, 23 statics, 6 weapons. The only
  differences are the start-up ones above.
* **GAME06** (170 people, 101 wanderers, 19 vehicles). Before the statics loop was ported
  the original drew about two numbers a tick more than the engine. With it (pass 25) the
  RNG states are the same tick for tick up to **tick 73**; the recording goes on for some
  20 ticks more, so that is where the two part (the differences below are the candidates). At tick 73: all **140 statics** agree in every
  compared field; **11 of 19 vehicles** and **136 of 166 people** agree — every wanderer,
  walker and road driver among them. What differs, all of it unported code:
  * people 8–31, enemy agents: in the original they are in state 4 heading for person 0
    (the player's first agent) from the start; in the engine they stand. Their orders come
    from the computer players' routine 0x15C60, not from the awareness routine;
  * person 170 is in state 0x0D inside vehicle 1, the head of a train, and person 163 is
    saved in 0x0D too — ported in pass 27 (0x32890, 0x328E0, 0x33F70); both now follow
    the original for the whole recording;
  * vehicle 12 is 40 behind where the engine has it: enemy agents are crossing in front
    of it in the original;
  * start-up — ported in pass 26; after it tick 1 agrees everywhere (see below).
* The word at 0x8010A (mission header word 1) cycles 13, 11, 9, 3, 1 in GAME01: it is a
  record number the awareness routine steps through a list with, not a plain counter.
* The team screen names the first weapon types on offer: persuadertron, pistol, shotgun,
  scanner, medikit.

### Start-up and the computer players (pass 26)
| address | what |
|---|---|
| 0x25110 | mission begin: 0x235D0, 0x27C30 twice, 0x15560, 0x23650, the palette `data/hpal%02d.dat` by the table at 0x54170 indexed with the mission number, 0x25020, the wind |
| 0x235D0 | turns the map file's 0x3000 column offsets into pointers; [0x55358] = map + 12. So a read above a column's twelfth tile lands in the bytes of whatever column follows it in the file — **ported** in pass 74 (`Map::read`) |
| 0x25020 | finds the end of the people, vehicle and static records in use ([0x60AE0], [0x60ADC], [0x60AEC]) |
| 0x15560 / 0x15660 | set up the computer players' agents from the start-up bytes at 0x9BEAA — **ported** |
| 0x23650 | vehicle health by kind — **ported** |
| 0x24C80 | put a roster into the mission — **ported**; 0x24F60 / 0x25460 / 0x39F10 make a weapon and hang it on a person's chain — **ported** |
| 0x5E49C + 1047 × player | player record: +0 money (30,000 at a new game), +0xE flags (1 human, 2 computer), +0xB5 first people record, +0x11D roster of 18 × 40 bytes |
| 0x57BF4 + 501 × n | research record of weapon type n + 1; the word at +0x11 is 0x960 when researched |
| 0x53EC0 | pairs (rank, type) the computer players choose a weapon by |
| 0x15B10 / 0x15C60 | the computer players' routine — begun in pass 29, see "The computer players" below |
| 0x25A10 | the order routine — ported in pass 28, see "Orders" below |
| 0x23F10 | the cheats by name: "NUK THEM", "WATCH THE CLOCK", "DO IT AGAIN", "ROB A BANK", "TO THE TOP", "COOPER TEAM" — **ported** (pass 62) |
| 0x23880 | new game: player records, 30,000 money, eight agents with health 16 and a type-2 weapon, the first four in the team |
| 0x246D0 | mission end: persuaded people and survivors go back into the roster, money by kind of person |

### Reading a recording (pass 27)
`dosmem.py record` reads the original's memory from outside, at no fixed point of its
tick, so a dump can be **torn**: a vehicle at the head of a train already moved and the
ones behind not yet, or a person's x written and y not. Two things follow. A record must
be compared field by field as a sequence — the original's successive values of a field
have to appear, in order, among the engine's (a value may be missing where the recorder
skipped a tick) — and "all records agree at tick n" can only be asked of dumps taken
while nothing was being written. The tick-1 and tick-73 comparisons were of that kind.
Once the random streams part (on GAME06 at tick 74, until pass 30: the enemy agents were
not moving in the engine) only things that
draw no random numbers and meet nobody can be followed this way; the train is one.

### Orders (pass 28)
| address | what |
|---|---|
| 0x25A10 | the order routine — **ported** (`orders.rs`; the table of codes is in FORMATS.md). Jump table 0x25920, codes 0–0x3A |
| 0x605D4 + 14 × player | order record: words at +0, +2, +4; +6 and +8 get the first two words of the mission buffer and +0xA a count each pass (0x25580 — for keeping network games in step, my reading); the code at +0xD, cleared when done |
| 0x25560, 0x25580 | call 0x25A10 for every player, once a pass of the main loop, **before** the tick |
| 0x258F0 | may this person take an order (table 0x25830 by state) — **ported**, with its unset result |
| 0x3A070 | how many weapons a person carries — **ported** |
| 0x3A390, 0x3A5C0 | choose a weapon — **ported** |
| player record +0xB5, +0xB6 | first people record, selected agent (0x5E551, 0x5E552 for player 0) |

**How it was checked.** `dosmem.py order` stops the original, copies the mission buffer
and writes an order into the player's record in the same moment; the original carries
it out on its next pass. The engine can start from such a copy (`syndump resume`: the
buffer has the layout of a mission file), is given the same order before its first tick,
and is compared after every tick with later copies (`re/dosorder.sh`). The comparison
now also covers twenty more fields of each person (hand, object, target, +0x58, levels,
+0x42, +0x2A, +0x46, speed, chain, kind, leader, vehicle). On the first mission, one
session:
* without an order the engine follows the original from a copy for 26 of 26 ticks;
* 3 (31 ticks), 0x18, 0x23 (38), 0x14, 0x3A (37 of 39; two torn copies), 6, 0x34, 0xD, 7,
  0x27, 8 (38 of 39, the bullets included), 0xB, 0x28, 0x2B, 0x16, 0x31, 4 (51), 0xE, 0xC,
  0x24 (27 of 27): no difference in any record;
* 9: the agent's walk to the vehicle agrees for 157 ticks; then a guard notices the
  armed agents (0x31830, not ported) and the two part. The agent did get in;
* 0x19 from inside the vehicle: one tick later out, same place, same flags;
* 0x12, 0x13: +0x2A, +0x2C and (0x13) the state as written; 0x18 from state 0x20 leaves
  the state and clears +0x58; 0xA from state 0x20 does nothing — all as ported;
* 0x10, with the chest upgrade written into the agent's record first: the six effects
  are in the same records, the two blasts and two fires at exactly the same random
  places, the two others with the same headings; health −10.
Two things to know when doing this again: a copy taken in the middle of a tick is
useless as a start (every later tick is one step off — take it again); and the
selection is in the player record, not the buffer, so the engine has to be told it.

**Seen on the way, not yet followed up:**
* the game itself gives order 0xF to the selected agent once all three of its level
  aims are at the top (after order 0x11 or 0x31 — panic mode): the agent goes into
  state 0x1C counting +0x42 down from 0xFFFF. Where that order is made is **open**;
* state 0x1F (order 0x12) ended at once with state 0 and +0x58 = 0 in the case tried;
* the effect of state 0x2C becomes 0x2D or 0x2E and leaves a trail of effects in states
  0x2F / 0x30 behind it, and smoke — the flying debris of a blast, by the look of it;
* 0x31830 puts a guard (kind 8) who sees an armed agent into state 0x20 with the agent
  in +0x2A, a weapon in hand, and bit 11 added to its kind.

### The computer players (pass 29)
The main loop (0x101E0), one pass: 0x25560 (every player's order), **0x15B10**, 0x29250
(the tick), then drawing.
| address | what |
|---|---|
| 0x15560 | at mission start: bit 4 of every script record's +6 cleared; start-up bytes 0–3 copied to 0x53EB4–7; counts 0x53EB8 / 0x53EBC zeroed; all 64 agent records to state 0xD; then 0x15660 for every computer player (player record +0xE bit 1) but the local one ([0x60B16]) |
| 0x15660 | also: player record +0x40B = 1; 0x5C358 + 2 × player = (1, 0); the agent record of each agent (0x15A36) |
| 0x15B10 | the pass: count; due when start-up-byte-2 passes have gone by; 0x15C60 for every agent record not in state 0xD or 5 — **ported** |
| 0x15C60 | one agent: prefix (down, refill, select, hit) and jump table 0x15C0C by state — prefix and states 3, 4, 5, 7, 0xB, 0xC **ported** |
| 0x16260 | may this agent attack that person: by the person's kind against the mask in +1 — kind bit 2 → mask bit 0; a human player's agent → bit 1; another computer player's → bit 2; kind bit 0 → bit 4; kind bit 3 → bit 5; kind bit 4 → bit 6; never its own player's; a kind with none of those bits always. (An earlier version of this line had mask bit 0 wrong.) Ported in pass 31 |
| 0x16350, 0x16380 | the target is down: orders 0x14 (0x7F, 0x7F, 0x7F) and 0xB, back to the state in +4. **Ported** (pass 31) |
| 0x163F0 | attack: orders 7 (the first weapon), 0x14 (0x7F, 0x7F, 0xFF), 8 at the target, 128 up. **Ported** (pass 31) |
| 0x16550 | carry out a script record: type 1 is an order (walk targets taken from a person for order 9 → 3 when that person is down); types 2–10 by table 0x164E4, one of which looks up the mission's objectives (0x9BE3E). **Ported** (pass 30) |
| 0x16AB0, 0x16E40, 0x170E0, 0x17250, 0x172A0, 0x17300, 0x34590, 0x30E40 | the rest of it — **not read yet** |

**Correction.** Earlier notes said the enemy agents on GAME06 head for the player's
first agent "from the start". They do not: with the pass ported, people and weapons
agree in every field for 44 ticks, and they set out on pass 45 (level aims 0xFF, 0x7F,
0x7F, then order 4 with person 0 — the code of state 9 at 0x16106). It is this routine
that sends them, not 0x31830.

### The computer players' scripts (pass 30)
| address | what |
|---|---|
| 0x16E40 | state 0: choose a script record; 0x16FB0 does a record suit an agent; 0x3A030 does a person carry a weapon of a type; 0x17580 is any of people records 0–3 up — **ported** |
| 0x172A0, 0x170E0, 0x17200 | take up a record; choose an objective; does the agent carry a thing — **ported** |
| 0x16550 | carry out a record (types 1–10, table 0x164E4; objectives by kind, table 0x16508) — **ported** but for the looks along the line |
| 0x16AB0 | is a record done (tables 0x16A44, 0x16A68), and the end of a chain; 0x17250 follow the links at +2 — **ported** |
| 0x17300 | go for the thing in +0x10 — **ported** up to the look; 0x16930 go and shoot — likewise |
| 0x34590, 0x34820 | a player's weakest agent; the farthest of a player's first four from a person — **ported** |
| 0x9BE3A + 14 × n | the objectives as this routine reads them: status, kind (+4), pointer (+6), words |
| 0x5C358 + 2 × player | keep together (set to 1 at start, script type 5 changes it), and the record kept to |
| 0x30E40, 0x30EB0, 0x310C0 | the look along the line — ported in pass 31 (`script::look`, `clear_to`) |
| 0x16260, 0x16350, 0x16380, 0x163F0, 0x16480 | may an agent attack a person; the target is down; give up; attack; take the type-1 weapon — ported in pass 31 |

**Correction.** The enemy agents on GAME06 are sent by a script record of type 3 ("go
for player 0"), through 0x17300 — not by state 9 as the note above guessed from the
orders alone.

**The animation of state 0x2A** (0x1CD10 jumps to its end for it and stores ax): on the
way from the state's handler to that call the people loop calls 0x31DF0, which returns
at once — eax untouched — for someone down, with a leader or of a kind without bits
1–3. So ax is what the handler returned: 0x33F70 ends with 0x30600, which returns the
state (0x2A); the scenario routine 0x31FC0 leaves the step type − 1 (9), or +0x28 where
the step has no next. The train's driver shows animation 9 for a tick and 42 after in
the original; so does the engine now. This was a difference left by pass 27, found by
the comparison above.

### The look and the attack (pass 31)
| address | what |
|---|---|
| 0x14620 | the first thing in a box, on behalf of a person: tile lists gone through as in 0x13870 (columns x − w … x + w, rows y − d … y + d, at most 0x400 entries a tile); by record type (table 0x14550): people, vehicles, weapons of type 0xC, statics by kind (table 0x14568: 1, 0xB, 0xC, 0x16, 0x19, 0x1A, 0x1C, 0x26, 0x27, 0x29) — **ported** (`hit::first_in_box`) |
| 0x30EB0 | from person to person: not for an agent's own eight records, not a target in state 0x17, not at or beyond the range (16-bit signed compare); range / 128 steps of 128 along the heading (0x4FAD9 of dx, dy; the pitch from dz and the distance); at each, solid (0x12150, 128 up) ends it, and so does the first thing in a 128 × 128 × 256 box — returned if it is a person — **ported** |
| 0x310C0 | the same to any record, returning it only if it is what is met first — **ported** |
| 0x30E40 | a target inside a vehicle (+0x24, followed along +0x24 to a vehicle) is seen when 0x310C0 reaches the vehicle; else 0x30EB0 — **ported** |
| states 6, 9, 0xA | 0x15ECD, 0x1603C, 0x15F33 — **ported** (`script::fight`) |

**Check.** A second recording of GAME06 from the start (1,032 copies): see FORMATS.md.
The engine is the original for 531 ticks, the first shooting included; on 532 a
passer-by (person 93, kind 1 → 0x801, state 0xE, +0x2A = the pointer of enemy agent 24,
speed 28) starts to run in the original — 0x31830 — and from there the random streams
differ. The enemy agents' own walks stay recognisably the same for a while (their
positions follow the original's for 50 to 150 more values each) but that is not a check.

**What ended comparisons then** was 0x31830 in every case seen: the guard on the first
mission (pass 28), the passer-by here. Ported in pass 32 (below).

### Review after pass 31
Read back against the disassembly, routine by routine: 0x16260, 0x16350/0x16380, the
states at 0x15ECD–0x16208, 0x16AB0, 0x170E0, 0x17200, 0x16FB0, 0x17580, 0x16722–0x16A44,
0x34590, 0x34820 and the head and the people, weapon and vehicle cases of 0x14620. The
ports agree with it. Changed:
* **A record not in use** — the engine has no thing for a people record the mission does
  not use, and "are any of this player's eight records up?" (script type 3) took a
  missing one for something it could not read and left the agent's routine. In the
  original such a record simply is not up. Fixed; only a player number past the people
  table is still out of reach.
* **Objective numbers past 8** are read from what follows the objectives in the mission
  buffer (start-up bytes, then script records) for any number, not only "record 8".
* One way to reach a people record by number (`World::person`) instead of three; one
  table of full loads instead of two; the two table-start pointers named in one place.
* An agent's routine whose person record is gone is marked as left, not skipped silently.
* A line of this file had mask bit 0 of 0x16260 wrong; corrected above.
Not changed, and worth knowing:
* `syndump resume` (from a copy of the original's buffer) runs ticks only: the computer
  players' records are outside the buffer, so a copy of a mission with computer players
  cannot be continued faithfully.
* Reading these routines from listings with lines filtered out is how the mask slip
  happened; the review used unfiltered listings.

### People noticing each other (pass 32)
| address | what |
|---|---|
| 0x31DF0 | called for every person after its state handler (0x344A3): the list of people worth noticing — **ported** (`people/notice.rs`). Entries of 4 bytes at 0x60674 (pointer, flag word), count at 0x60AE8, cleared with the rest at 0x23866. Leaves 4 × count in eax, which is what state 0x2A then shows as an animation number |
| 0x3A0D0 | does the weapon in hand shoot (table 0x5A686: 0, 0, 1, 9, 2, 3, 8, 1, 7, 5, 0 …) |
| 0x31830 | first call of the people loop (0x34111): the round — **ported**. Jump table 0x31774 by state; agents at 0x318F4 / 0x318FE, police 0x31AE6, passers-by 0x31C13, guards 0x31CBC; the cursor is the word at 0x8010A (also copied into every order record by 0x25590, with the random-number state — a check between machines, by the look of it) |
| 0x30060, 0x300C0, 0x30120 | the pull of the third, second and first level group on a quantity (`Level::pull`) |
| 0x316D0 | first person in sight that an agent may fire at — **ported** |
| 0x33120 | state 0x1C — **ported** |
| 0x33660 | state 0x1F — **ported** |
| 0x33740 | state 0x22 — **ported** |
| 0x337B0 | state 0x20 — **ported**. Its two loose ends are kept as stops: a +0x24 chain that ends at someone on foot (edi is used unset) and one that reaches anything but a person or a vehicle (the loop never ends) |
| 0x10360 | the sound call (the police warning is sound 0x1C); 0x55302 spaces it by 200 ticks — the count is kept, the call left out |
| 0x33370 | state 0x1E, following a leader — **ported** (pass 34) |

**How it was checked.** GAME06 from the start against the recording of pass 31
(`syndump snapshot`, matched by random-number state): every tick to the end, 779. Two
of the engine's ticks have a state the generator had already passed through early in the
recording; such a tick has to be compared with the later copy of that name.
First mission: `re/dosorder.sh` with order 0x24 (all four agents to guard 9, pointer
830) from the start of the mission, 1,300 samples: 552 ticks, the guards' whole attack.
Then order 0x31 in the middle of such a scene: the agents fire at will.
The first try from a copy went wrong one tick early: the list is not in the mission
buffer, the engine began with an empty one, and the round — which only moves when the
list is not empty — was a tick behind for good. `resume_world` now makes the list from
the people as they are.

**Seen on the way:**
* a guard's first group at 50 aiming for 178 gives a warning of 12 ticks and a walk of
  19 a tick; with an agent that has a weapon in hand the warning is over in the tick it
  is given (the original showed state 0x20 with +0x2C still 12);
* the firing state chooses the animation for the state it leaves, so on the tick after a
  shot a person still shows the firing animation (the real-data invariant test had to
  learn this, and that a weapon moves once when the one carrying it dies);
* guards that go after someone get bit 11 of their kind from the state table, as noted
  in pass 28.

(The police at work were set beside the original in pass 74.)

**Still open here:** the UI's
order 0x0F in panic mode was not met in these runs (the selected agent was following a
wall); type-3 weapons stop when fired (effect state 0x2C).

### Picking up and putting down (pass 33)
| address | what |
|---|---|
| 0x32720 | state 9, pick up — **ported** (`people/carry.rs`) |
| 0x32840 | state 0x0A, put down — **ported** |
| 0x32870 | state 0x0B, +0x2C into the hand — **ported**; nothing seen yet that sets this state |
| 0x3A130 | let go of the weapon in hand — **ported** |

**How it was checked.** First mission, one session: order 6 (select agent 0) given to
the original first, then `dosorder.sh` with 0xA and the pointer of the agent's weapon
(38278, read from a copy of the buffer); then order 5 at the same weapon; then 0xA
again, order 6 for agent 1, and order 5 from there. The engine is told the selection
with an earlier order 6, as before.

### Following a leader, and the calendar (pass 34)
| address | what |
|---|---|
| 0x33370 | state 0x1E — **ported** (`people/follow.rs`) |
| 0x153A0 | (person, x, y, z, w, d, h): first of the person's following in a box — **ported** |
| 0x32964, 0x32AD4 | the leader's part of states 0x0E / 0x0F — **ported** |
| 0x18866 … 0x18B59 | **the calendar**, part of a routine the main loop calls (its start and caller not pinned down yet). The local player's record: +4 a count that goes up by one a call (0x60B06 with it), +8 the day (1–365), +0xA the year. When the count reaches a day's length (the routine's argument less 1) a day passes: for each of 50 territories 0x18BD0 and 0x18CF0 (money added to the player's +0), a random number below 1000 that moves the dword at 0x553A2 + 10 × n by 500 less it; then 0x18D80 (more random numbers: 0x18DD4, 0x18E53 — uprisings by the look of it). **Ported** (pass 35) |

**How following was checked.** `dosmem.py poke ADDR HEX …` writes bytes into the game at
one moment. For people records 1–3: byte +0x19 = 0x1E and word +0x20 = 2 (the first
agent's pointer). Then orders for agent 0 through `dosorder.sh` as before: 3 (walk), 0x16
(weapon in hand), 9 (vehicle 23554), 0x19 (out), 9 again.

**The calendar, as it was found.** In the third of those recordings the engine and the
original parted at tick 227 by one wanderer's heading. Between two copies of the buffer
the original's random-number state had moved on by 63 numbers and not one other byte
of the mission buffer had changed: something outside the tick had drawn them. Started
again from the first whole copy after it, the engine follows the recording to its end
(155 of 156). Of the callers of the generator (0x10E20) that are not mission code, the
one that draws 50 and some at a time is the day's update above. None of the earlier
recordings (up to 779 ticks from a mission's start) crossed a day.

### The calendar (pass 35)
| address | what |
|---|---|
| 0x18810 | (day's length): called from the main loop (0x1025E, with 0x3F0) and from four menu loops (0x11085, 0x1FD3E, 0x27E5E, 0x35D2A, with 0xFC0). First the keys (0x5E2BF–0x5E2C3: toggles at 0x5537F, 0x60B4D, 0x60B4B; speed down and up) and **the frame limiter**: with the speed at 0x55304 (7 in the file; the keys move it between 0 and 12) at 3 or more it waits until the counter at 0x60B50 — which the 72 Hz timer counts up (0x27A70 / 0x27A90, pass 39) — reaches it, then zeroes it. So a pass takes 7 of those counts: 10.3 passes a second. Then the count and midnight — **ported** (`calendar.rs`) |
| 0x18BD0, 0x18CF0, 0x18D80, 0x18EB0, 0x18EF0 | a territory's mood; its tax; the other players' takeovers; how many territories a player has; the n-th of them — **ported** |
| 0x35E20 | once an hour of the day (the count over a 24th of the length changes, 0x53EE8): research — money spent, no random numbers (pass 61) |
| 0x23880 | new game, the part after the players: owners 1 + a number below 7, populations at random — **ported** (pass 52) |
| 0x60B52 | set by one of the company-name cheats (0x23F28): the count moves a 96th of a day a pass |
| 0x5E13C | eight bytes: where each player struck from this midnight (read by 0x27E8E, a menu) |

**How it was checked.** `dosmem.py poke 0x5e4a0 de030000` puts the count at 990; then
`dosorder.sh` with order 6 (nothing happens in the mission) records across midnight. At
the end `dosmem.py order X.bin 0 0 0 0 0` — code 0 is no order — takes the buffer and the
world map in one moment; the engine tick with that random-number state must have that
map (`SYNDUMP_WORLD_OUT=file syndump resume …` writes the engine's).

**Where a copy is taken.** The first try came out one number late: the engine's fifty
population changes were the original's shifted by one. A copy of the buffer is nearly
always taken while the original waits in the frame limiter, which is inside 0x18810
*before* it counts the pass: the pass's tick is in the buffer, its count is not. So
`syndump resume` counts that pass first. (The same holds for the end copy: the engine's
count is then one ahead of it, or equal, and nothing else differs.)

### Review after pass 35
Read back against the disassembly: 0x32720, 0x3A130, 0x33370, 0x153A0, 0x32964,
0x18810–0x18EF0 and their ports. Changed:
* **0x3A130 with a weapon one does not carry.** The port stopped the person; the
  original writes through the weapon's "link before": at pointer 0 that is the heading
  and pitch of the first people record, and for another person's first weapon that
  person's kind word. Ported as it is (order 0x0A can put any weapon in the hand).
* **Picking up a spent weapon** no longer looks its type up in the table of full loads
  (the original only does for one that is not spent).
* `dosorder.sh` took the *first* copy with the engine's random-number state; in a long
  recording a state comes round twice and the wrong copy was compared (seen in pass 32).
  The comparison is now `re/dosfollow.sh`, which takes the first copy after the last one
  matched, and `dosorder.sh` uses it.
* One helper for calling a state handler in tests (`testing::run`) instead of two.
* With all 45 states handled, `Why::Leader` is gone and the dispatch's last arm is
  marked as not reached.
Checked again after the changes: every saved recording of passes 32–35 gives the same
counts as before.
Left as it is, and worth knowing: `World::calendar` is an `Option` — nothing warns when
a mission runs past its first midnight without one.

### Winning people over (pass 36)
| address | what |
|---|---|
| 0x3AA35 | weapon type 1 in the weapons loop: ready → 0x3A8B0 with state 0x32; idle → animation 0x16F — **ported** |
| 0x1F7D9 | effect state 0x32 — **ported**; 0x33 frees it |
| 0x302A0 | (persuader, person): does it change sides — **ported** (`people/persuade.rs`). The groups of eight are worked out twice over, by address (signed) for the two refusals and from the pointer (unsigned, so a leader of 0 is in no group) for the count |
| 0x30600, from 0x3067E | the event's bit 10: 0x302A0, then leader, flag, +0x58 = 0x1E, sound 0x0E, state 0x2C — **ported** but for the sound |

**How it was checked.** `dosmem.py poke $((0x91670+36+0x19)) 01` turns weapon record 1
(the first agent's) into a type-1 weapon; order 4 with the pointer of person 13 (1198)
walks the agent to the passer-by; then `dosorder.sh` with order 7 and the weapon (38278).

### The rocket and the timer weapon's blast (pass 37)
| address | what |
|---|---|
| 0x3AB68 | weapon type 3 firing: 0x3A8B0 from 128 above the weapon with its heading and pitch, count (0x5A6C2[3] >> 7) = 40, the holder, state 0x2C; a round less — **ported** |
| 0x3B301 | weapon type 0xC with no owner: below 0 an effect at the weapon (state 0x34, heading 0, flag bit 0, maker = +0x20) and 0x29270 on the weapon — **ported** |
| 0x1F529, 0x1F539, 0x1F65E | effect states 0x2C, 0x2D, 0x2E: the rocket — **ported** |
| 0x1F754, 0x1F763 | 0x2F, 0x30: a puff of its trail — **ported** |
| 0x1F88C | 0x34: the rings of blasts — **ported** |
| 0x29270 | free: 0x29660 (out of the tile list), then the type byte (+0x18) = 0. Nothing else is cleared |
| 0x127A0 | (source, target): target +0x16 = source +0x1C unless that is 0 — the attacker. Called in 0x12880 only for a source of type 3 |

The cosine table is its own table at 0x5AD60 (256 words after the sines at 0x5AB60);
its entries are the sines a quarter turn on, checked for all 256.

**How it was checked.** First mission, DOSBox as before; agent 0 selected with order 6.
* *Rocket:* `dosmem.py poke $((0x91670+36+0x19)) 03` (weapon record 1 becomes type 3),
  order 7 with the weapon (38278), then `dosorder.sh` with order 8 at a point:
  (22400, 10668, 256) — 117 of 134 copies identical; (23476, 4000, 1024) — into a wall
  after two steps, the agent burnt by his own fires, 65 of 85; (30000, 10668, 256) — in
  flight for five ticks, the count running 22, 16, 10, 4, −1, then the burst, 70 of 86.
* *Timer:* the same poke with 0c, order 0xA (drop it), `poke $((0x91670+36+0x14)) 1400`
  (20 ticks left), `dosorder.sh` with order 6: 108 of 121.
* *Order 0x10:* `poke $((0x88110+0x3C)) 6100` (chest level 3), `dosorder.sh` with order
  0x10: 111 of 125.

Every copy that differs is one taken in the middle of a tick. That is no longer a
guess: `re/dostorn.py NAME orders…` runs the engine to the tick before and the tick of
each such copy and counts the records equal to one or the other — all of them, in all
five recordings, but for a single smoke record in one copy (changed in the copy,
already freed in the engine's tick: caught between the two). With a hundred effects
alive a tick takes long, which is why so many copies are torn here.

**What the comparison found.** Order 0x10 at first agreed for one tick only: the
original's four agents were burnt (event bit 3, state 0x14) where the engine's were
only thrown. The cause was old, from pass 20: a fire over air frees itself and its
code runs on, and 0x12880 tells an effect by the type byte that freeing has just
cleared — so that burn spares nobody and names no attacker. The engine kept treating
the freed record as an effect with a maker. Fixed in `hit.rs` (`area_hit`); a unit
test pins both cases. Nothing in the earlier recordings met it (the fires there were
on the ground), and the pinned GAME06 run is unchanged.

**The 1,500-tick runs changed**, as they should: two guards' type-3 weapons used to
stop when fired. Their rockets now fly; nine more people end at health −1, five
agents are burnt (which raises their speed level's aim), and warnings and chases
drop from 488 / 491 to 458 / 460. The pins in `tests/real_data.rs` say so.

**Not seen in the original, unit tests only:** a rocket stopped by a person rather
than a wall (the health point and the attacker without an event). Not re-run after
this pass: the recordings of passes 32–36 other than GAME06's (the change to the area
hit touches only a source freed in the same tick).

### Burning vehicles, and damage to vehicles (pass 38)
| address | what |
|---|---|
| 0x39730 | burning — **ported** (`vehicles.rs`); the addition to [0x60AF0] is left out (it needs the player record) |
| 0x394E0 | (vehicle): from the driver along +0x22 — 0x32480 (get out), +0x16 = the vehicle's +0x16, state 0x14, flag bit 3 — **ported** |
| 0x395D0 | a sound vehicle's pending damage — **ported** |
| 0x39530 | (vehicle), not for states 5 and 6: from the driver along +0x22, a rider without a leader whose kind has bit 0 gets out (0x32480) into state 0x1F, with bits 2 or 3 into state 0x20; +0x58 the same, +0x49/+0x4A, +0x4D/+0x4E, +0x51/+0x52 = 0xFF, +0x2A = the vehicle's +0x16 — **ported** |

**One rider a tick.** Both walks read the rider's +0x22 *after* 0x32480 has run, and
getting out clears it. So the walk ends at the first rider that gets out: a burning
vehicle throws its driver out, the next rider is handed the wheel by 0x32480 and is
thrown out a tick later, and so on. Seen in the original (two riders, two ticks).

**How it was checked.** First mission, the one vehicle (23554).
* `dosmem.py order` now also takes `DOSPOKE="ADDR HEX …"` from the environment and
  writes those bytes in the same moment, *before* the copy — the engine's start has the
  poke in it, so what the poke sets off is in the comparison from its first tick.
* *Blown up with the agent at the wheel* (order 9, wait until +0x24 is set, then
  `DOSPOKE="$((0x8DD10+0x14)) ffff" dosorder.sh … 6`): 149 of 170 copies identical —
  the blast, the agent out and alight and dead (no chest upgrade), a hundred ticks of
  fire, the wreck.
* *A second rider* (a passer-by happened to board behind the agent in an earlier
  session; the copy starts a tick after the agent was thrown out, with the passer-by
  at the wheel): 157 of 171.
* *Damage with a passer-by driving* (person 13 sent to the vehicle by writing state 5,
  +0x58 = 6 and +0x2C into its record; it gets in and drives its round): event 0x40 and
  attacker 2 written into the vehicle — 106 of 106, the driver out and running from the
  agent with all levels up; event 8 — 52 of 52, health 30 → 20; event 0x80 — 108 of 128,
  the vehicle blowing up, burning and ending a wreck with nobody aboard.
* All copies that differ are mid-tick ones (`dostorn.py`), but for one where four smoke
  records had just been made by the blast and had not had their own turn yet — new in
  that tick, so equal to neither side.
A rocket fired at the moving vehicle missed (the vehicle does 100 a tick); the events
were therefore written in rather than made by a weapon. What a weapon writes into a
vehicle (0x13870, 0x12880) was ported earlier and is unit-tested, not seen here.

**Found on the way: `syndump resume` could not start from a copy with effects alive.**
The mission reader had no effects table (it is all zero in the 60 files) and gave up
at the first tile list with an effect in it. `Mission::effects` is now read like the
other tables and `World::new` takes the records from it, free ones included — a free
record keeps the state, count and maker of its last user, which 0x253F0 does not
clear. The recordings of pass 37 and one of pass 35 give the same counts as before.

**Unit tests only:** a rider with a leader and an agent being passed over, the guard's
state 0x20, vehicles of the second kind alarming nobody, the order of the damage bits,
"nobody at the wheel and nobody to blame", a vehicle that is down keeping its event.

### How a mission ends, and the clock (pass 39)
| address | what |
|---|---|
| 0x101E0 | the main loop, in full: 0x23880 once; then per mission 0x37600 (menus), 0x237B0 (counters cleared, 0x60AFC = 1, speed 7), 0x256F0; then **while bit 0 of 0x60AFC is set** a pass: orders (0x25560), computer players (0x15B10), the tick (0x29250), 0x27DB0, 0x10010 (the outcome's speech sample), the calendar (0x18810), **0x105E0**, drawing. After the loop 0x24FE0 and the debriefing (0x246D0, 0x37F80) |
| 0x105E0 | the pause key and its wait; network games; then from 0x1067E the look at the mission — **ported** (`ending.rs`). Jump tables 0x10550 (objective kinds 0–0x10) and 0x10594 (what an earlier objective asks of a place to reach) |
| 0x10D9E | after the decision: bit 2 → bit 0 cleared once the clock is more than 0x240 past [0x5C34C] (no speech) or [0x5C354] is 0 (speech over); then with bit 1 or 2 a key (0x5E2BD, 0x5E285) clears bit 0 — **ported** as `wind_up`, `continue_key`, `quit_key` |
| 0x9BE3A + 14 × n | the objectives: status dword, kind +4, pointer +6, x +8, y +0xA, a word +0xC |
| 0x25B45 | order 2: for the local player bit 3 set and bit 0 cleared — **ported** |
| 0x25A6F | order 1: only with more than one player ([0x60B0C]): everyone's team put in again — not ported |
| 0x27AF0 | sets the timer up. With sound ([0x60B4A] or [0x60B49]): 0x27A70 registered with the sound library (0x3BEDD) at 0x48 = 72 Hz (0x3C0FE). Without: the chip — 0x36 to port 0x43, then 0x00 and 0x40 to port 0x40, a divisor of 0x4000 — and interrupt 8 to 0x27A90 |
| 0x27A70 / 0x27A90 | the timer: [0x60AD8] + 1 (the clock), [0x60B50] + 1 (the frame limiter's count), [0x60B34] = 1; 0x27A90 passes every fourth interrupt on to the old handler (18.2 Hz) |
| 0x5E2B2 with 0x60B48 | the C key, which wins the mission when a cheat has set 0x60B48 — **ported** (pass 69) |

**How it was checked.** The outcome byte and the clock are outside the mission buffer,
so they are read beside it: a small loop over `dosmem.Game.read` printing the
random-number state, 0x60AFC, 0x60AD8 and the pass count 20 ms apart. The objective
records *are* in the buffer: `re/dosending.py NAME orders…` compares them copy by copy
with the engine's (`SYNDUMP_ENDING_OUT=file syndump resume …` writes the outcome, the
clock since the decision and the records).
* `DOSPOKE="$((0x88110+92*8+0xC)) 8000" dosorder.sh x0 300 0 6 0 0 0` — event bit 7 to
  the first mission's target, who has no armour: thrown, dead, down. 125 of 128 copies
  identical, the objective records equal in all 125, the first status 1 from the same
  tick; 0x60AFC = 3. Then event bit 7 poked into all four agents: still 3 after they
  are all down.
* Fresh mission, the same poke for the four agents: 103 of 103 copies; the original's
  byte reads 5 from the copy with random-number state 0x6C67, the engine's from the
  tick with that state; bit 0 goes at pass count 193 against 110, clock 3461 against
  2883 — 83 passes, 578 counts; the engine clears it 83 passes after as well.

**`syndump resume` now stops where a copy is taken.** A copy sits in 0x18810's wait:
its tick is done, the pass not counted, the objectives not looked at. `resume` used to
run the rest of the pass after each tick and so printed a state one objective-look
(and one calendar count) ahead of the copy; the first comparison showed the engine's
status a copy early. It now runs the rest of the pass *before* each tick. The saved
recordings give the same counts, and the midnight recording k1 one more (68 copies
followed instead of 67: the copy at midnight itself now has the engine's random-number
state).

**Seen on the way.** The engine's and the original's kind word of a person to win over
differ from the first pass unless the bit-5 marking is ported — no mission compared so
far has such an objective. The first mission's target is person 8, the passer-by who
boarded the vehicle behind the agent in pass 38.

### The player's hand (pass 41)
| address | what |
|---|---|
| 0x2C880 | once a pass from the second (the main loop's ebx counts passes): [0x8010C] + 1; the agent boxes (0x2E7A0), the group bar (0x2E560), the weapon boxes kept up (0x2F7E0) and read (0x2EAD0); then, if the local player's order record is free, 0x2D610, and 0x20 added to the code in group mode; 0x5E118, 0x5E110, 0x5E112 cleared — **ported** (`command.rs`) |
| 0x2D610 | (order record): mouse and keys into one order — **ported**; jump table 0x2D5FC by mode (1 and 2 alike; 0, 3, 4 are not reached from the panel) |
| 0x2C6F0 | the mission screen set up: mode 1, no weapon box, the first team record picked and brought into view — **ported** (`Ui::begin`) |
| 0x2E7A0, 0x2E560, 0x2EAD0 | the buttons of tables 0x55112 (agent boxes), 0x55190 (group bar), 0x55256 (weapon boxes; 0x551B4 is their empty state): 18 bytes a button — state, x, y, w, h, two offsets, the redraw mark (+0xA), the id (+0xB), frame and animation words — **ported** as states 1 and 3; states 2 and 4 (an animation by 0x2C240) are never entered |
| 0x2E4A0 | draws a table's buttons whose mark is not 0 and takes one off it (called for the three tables from 0x2D0E0, every pass) — the count-down **ported**, the drawing not |
| 0x2F7E0, 0x2F8F0, 0x2ED20, 0x2EDA0 | the weapon boxes against the selected agent's chain; all emptied (agent dying or just fallen), the unchosen ones emptied (state 0x0A) — **ported** |
| 0x2EE30 | draws the agent boxes; a fallen agent's goes through stages 0, 1, 2 at 0x5DF52 + 11 × agent — the stages **ported** |
| 0x2B2DC, 0x27DB0 | the mouse handler (a click with its place 0x60B22 / 0x60B24, the held flags) and the click's two-pass life — **ported** (`Ui::press`, `release`, `end_pass`) |
| 0x394A0, 0x39EC0 | is a person among a vehicle's riders; the n-th weapon a person carries — **ported** |
| 0x1D9C0 … 0x1DC00 | in the drawing of things: what the mouse is over (0x60B14 person, 0x60B12 vehicle, 0x60B1A weapon, 0x60B10 the last) — **ported** (pass 43) |
| 0x11EA0 | the point of the map under the mouse (0x60B20, 0x60B1E, 0x60B1C) from the screen and a pick of the tile drawn there — **ported** in pass 43, below |
| 0x2D380 | the status line by the agent's state — **ported** in pass 45 (`words.rs`) |

Keys are bytes at 0x5E284 + scan code: 0x5E285 Esc (quit), 0x5E286–0x5E289 the keys 1–4,
0x5E2A4 D (blow up), 0x5E2BD Space (continue), 0x5E29D P (pause), 0x5E2B2 C (the win
cheat), 0x5E296 / 0x5E297 / 0x5E2A3 E, R, S together (order 0x17).

**Two older questions answered here.** Order 0x0F "in panic mode" (passes 28, 32) is made
by 0x2D610 itself, every pass the selected agent stands with a weapon in hand and its
second and third level groups aim above where they are. And the mission header's third
word is this routine's pass count.

**How it was checked.** Unit tests (`command_tests.rs`), every expectation worked out
from the listings — one of mine was wrong and the test said so: going to group mode marks
the four agent boxes for one redraw, which the same pass's drawing uses up, so they do
*not* report themselves. And the viewer without a window: `SNAP_CLICK="5:630:360:L"
SNAP_TICKS=70 syn-viewer --snapshot mission0 out.ppm` clicks the ground and the agent
walks there; a click on another agent, then one on the ground, moves that agent.
**Not done:** driving the original's mouse (xdotool in DOSBox) to compare orders pass for
pass; and the level bars, the scanner and the right press on an agent box have no way in
from the viewer yet.

## Review after pass 41

All the code read again; what was found and changed. No behaviour changed but where said:
five saved recordings (x0, y0, w1, v1, k0) give line for line the comparison they gave
before.

* **Names that had outlived their meaning.** `Status::Unported` is `Status::Stopped`
  (nothing is unported in the tick; a thing stops where the original leaves the rails),
  `Why::State` is `Why::NoHandler`, `Why::Vehicle` is `Why::VehicleStopped`; the divide by
  zero in `hurt` has its own `Why::DivideByZero`; `Why::Effect` and `Why::Event` had no
  user left and are gone. `Counts::unported` is `people_stopped`.
* **One of each.** The team's lookups were written three times (ending, command, orders):
  now `world::person_ptr`, `World::team`, `in_team`, `is_down` and `kind::IN_TEAM`.
* **0x60B45 found.** The byte that gates weapon type 0xA and a branch of the calendar is
  the network-game flag (table above); "setter not found" is gone from the notes.
* **Viewer.** A window of no size (minimised) made `redraw` panic: it returns. Leaving a
  mission for a bare map left the mission's `Ui` behind: cleared with the world.
* **syndump.** `sim` ran bare ticks from the bare file while `snapshot` and the viewer
  begin the mission and run passes: `sim` does the same now (its output differs from
  before for that reason). The comment on `resume` said "ticks only"; it has run the
  rest of the pass since pass 39.
* **A test expectation of mine** (`persuade_tests`) was edited wrongly in the renaming
  and failed; the engine was right.
* **Two new real-data tests** (`the_hand_shaken_at_random`, `…_within_reason`): 500
  passes on each of the 60 missions with the mouse and keys driven by a fixed random
  sequence. The first hands the routine anything, pointers that name nothing included:
  no panic, the tile lists whole, 233 things stopped. The second only what the
  original's picking can name — and there **18 agents still stop**. Cause, read at
  0x25E1F and 0x261C0: orders 4, 5 and 9 write +0x2C (the object) and +0x58 whether or
  not 0x258F0 lets the person take the order; only the state byte is guarded. An agent
  in state 6 or 9 keeps its state and gets an object of another kind. The port is the
  listing's; the original then reads a weapon or person record as a vehicle (or the
  other way round), which the engine cannot follow. Not watched in the original.
* **Not read again in this review:** the format crate's parsers and the `re/` Python
  scripts beyond their use here.

## The hand against the original (pass 42)

**How.** `re/doshand.py rec NAME N actions…` and `cmp NAME`. A recording starts with one
moment's copy of the mission buffer, the world map and the hand's variables; then samples
30 ms apart, each the buffer and the hand in one moment, kept when the random-number
state has moved. The mouse is moved for real (xdotool; the window shows the 640 x 400
screen unscaled between two bars, but the game's mouse y is the window's / 1.2). Buttons
and keys are *written*: the click byte, its place and the held flag as 0x2B2DC writes
them, a key's byte at 0x5E284 + scan code — in the same stop as a sample, after its
copy. The copy's pass count (0x8010C, which 0x2C880 counts up as its first act) then
says which pass sees it first: the next. A real key or button comes when it comes, and
which of two passes saw it first cannot be told from outside (tried once: a real key,
six passes one apart, then the same again).
`cmp` writes the script `syndump resume` replays (`SYNDUMP_HAND`): the hand's state at
the start, and for every pass the mouse, the things and the point under it (0x60B14,
0x60B12, 0x60B1A, 0x60B10; 0x60B20, 0x60B1E, 0x60B1C — as the copy of that pass has
them: drawing comes after the wait a copy is taken in, so they are what 0x2C880 saw),
the keys and the buttons. `resume` now runs a pass in the original's order: the rest of
the pass before (calendar, objectives), drawing (`Ui::drawn`), the hand and its order,
the orders given on the command line, the tick, 0x27DB0 (`Ui::after_tick`).

| recording | what | passes the same |
|---|---|---|
| h0 | nothing | 17 of 17 |
| h1 | left click on the ground: order 3 | 37 of 38 |
| h2, h3 | click on another agent; on its box: picked, order 6 | 25 of 25, 25 of 25 |
| h4 | weapon box: order 7; again: 0x0B | 41 of 42 |
| h5 | weapon out, right click twice: order 8 | 55 of 55 |
| h6 | both buttons: 0x11 on two passes, then the hand's own 0x0F; a walk; 0x0F again | 60 of 63 |
| h7 | group bar; clicks: 0x23, the hand's 0x2F; **midnight on pass 60** | 85 of 85 |
| h8 | agent box in group mode (mode back to one, order 6); real keys 3 and D (0x10 on three passes) | 41 of 47 |
| h9 | keys 2, 4, 1 written: order 6 | 38 of 38 |
| h10, h11 | weapon box, right: 0x0A; click on the weapon: 5, picked up | 34 of 34, 46 of 47 |
| h12 | the three bars held: 0x0C, 0x0E, 0x0D with the place along the bar; scanner: order 3 (z 384: the roof under that point); right press on a box: order 6 | 64 of 64 |
| h15 | group mode, click on one of the team: 0x3A on two passes; 0x23 | 61 of 64 |
| c0 | click on the vehicle: 9, in; again: 0x19, out; a walk | 67 of 72 |
| c1 | weapon down, click on it (5), click on the vehicle during the pick-up (9) | 79 of 85 |
| c3 | that agent beside the vehicle, states 9 and 5 by turns; three clicks, order 3 taken on the right pass; then shot dead by a guard, the next agent chosen | 62 of 64 |

**What it found.**
* *An emptied weapon box is marked.* 0x2ED20 and 0x2EDA0 copy a box from the table at
  0x551B4, whose byte +0x0A is 2: the box is to be drawn. The engine had 0 there.
* *A fallen agent's box is marked* by its first drawing (0x2EEE9: byte +0x0A of box n
  = 1, stage = 1; only for records with kind bit 10). Missing in the engine; with it
  the random-hand test gives one order more.
* *An order to a busy agent* (the review's finding). In the original the agent who is
  picking up and is sent to the vehicle keeps state 9's +0x58, walks there in state 5
  and then stands, 9 and 5 by turns — 130 passes of it in one recording (c2, not
  usable otherwise: it began mid-tick), 17 in c3, where the engine is the same pass for
  pass. The engine used to stop such an agent at once; states 9 and 6 now read the
  record's place, height and flags whatever it is, as 0x32720 and 0x32300 do, and stop
  only where a record of the wrong kind would be written.
* *Scenario step 7 seen.* Three times the mission was lost under my hands: an agent
  walking to the vehicle crossed the target's trigger zone (tiles 63–67 by 33–39), the
  target (person 8) went to the vehicle and drove off, and its step 7 lost the mission.
  From a copy before one of these the engine loses it too, on its pass 311; the
  original had lost it by the next copy, 324 passes on (none in between: not pinned
  to the pass). `re/doscar.py` walks round the zone.
* The calendar file of a recording is NAME.bin.world; mine was first written as
  NAME.world, the engine ran without a calendar and left the original at midnight.

**A real click**, for the handler: the left button down on the map — 0x60B41 = 1, the
click's place = the mouse (450, 299), and the order record's words = the point under
it. That a click is not raised while one waits or the button is down is `Ui::press`'s
reading of 0x2B2DC and was not exercised.

## The point under the mouse (pass 43)
| address | what |
|---|---|
| 0x11EA0 | called from the main loop (0x102D1): the point of the map under the mouse into 0x60B20 / 0x60B1E / 0x60B1C, the word 0x60B0E — **ported** (`pick.rs`). Jump tables 0x11E40 (by piece: where it lies in the tile's picture) and 0x11E58 (by surface type, 17 entries) |
| 0x4A336 | (x, y, pixel x, pixel y): the first tile drawn at the pixel, into 0x60AAC as layer × 0x3000 + column, and its piece into 0x60B18. Only with bit 1 of 0x80105. By the half and the quarter of the diamond (table 0x4A3A7) it starts at the column under the pixel, the next column or the next row, and runs one of two blocks of 36 cases (0x4A3C5, 0x4B277) — **ported** as two tables |
| 0x80000, 0x80002 | the view: the screen's place in units of 16 pixels (two words before the mission buffer's object) |
| 0x55360 | the tile pictures (HBLK01.DAT): 0x18 bytes of six piece offsets a tile; a piece row is 0x14 bytes, the mask first |

**Reading 7.6 KB of unrolled code.** Each case is the same thirteen instructions: is
column + offset inside the table of 0x3000; the tile of that column at a layer; skip if
4 or less; the piece's offset, skip if 0; the mask word of the pixel's row, skip if the
pixel's bit is set; else store. A script took the 72 (offset, layer, piece, result
constant, code) out of the disassembly and checked each against the pattern: the range
test's offset is the read's, the constant is layer × 0x3000 + offset / 4, the code is
the piece, the tile limit is 4. All 72 hold; the tables in `pick.rs` are its output.

**How it was checked.** `re/dospick.py rec OUT N` moves the real mouse to random places
of the map part of the screen and writes the view, the mouse, the piece word before and
what 0x11EA0 left; `cmp OUT MAP01.DAT` runs the same through `syndump pick`. The view
was moved with right clicks on the scanner between batches. 620 of 620 the same at the
first run of the port.

**The viewer's screen.** The routine works from where the tiles are drawn. Counted
from the picture of tile (0, 0) of the lowest layer — its upper edge, its middle —
a pixel is `pick::of_picture(across, down)`; the viewer's tiles are 32 to the right of
that. One recorded place (view 150, 76; mouse 265, 290; point 22196, 11628, 256) worked
through both ways lands on the same pixel. With `SNAP_CLICK` the agent walks to the
pixel clicked.

### The things under the mouse (pass 43)
| address | what |
|---|---|
| 0x1D450 | the drawing of things. Clears 0x60B10, 0x60B0A, 0x60B12, 0x60B14, 0x60B1A; makes the list at 0x5C86C (12 bytes a thing: address, screen x, screen y, sort key) from the tile lists by table 0x5A8BC — pairs (tiles on from the last row's start, tiles in the row; a row goes one column on and one row back a tile), only rows starting inside 0x8070E..0x87B0E; a jump table (0x1D390) gives statics of some states a key half a tile less; bubble sort by key (0x1D61B); then for each: the frame's elements drawn (0x4CEF2; an agent's head by its player's colour), the box (0x1D1D0), and from 0x1DA71 the mouse against the box by kind (jump table 0x1D438) — the finding **ported** (`World::over`), the drawing not |
| 0x5C86C | the list of things drawn, at most 0x187 |

The earlier note had this at "0x1D9C0 … 0x1DC00"; that is the tail of 0x1D450.

**How it was checked.** `re/dosover.py N [SEED] [X0 X1 Y0 Y1]`: the mouse is put at a
random place and left; one moment's copy of the mission buffer, the view and the mouse
is taken; the four words are read when the pass count (0x8010C) has gone up by exactly
one — drawing is the last thing in a pass, so those words are the drawing of the copy
— and `syndump over` is asked the same of the copy. Five runs: the whole map window
(40 of 40, 3 on something), round the agents (150 of 150, 72), a wider part with an
agent walking (160 of 160, 21), round a dropped weapon (120 of 120; a person 29, the
weapon 35), round the vehicle with an agent beside it (160 of 160; the vehicle 22).

**The viewer** asks both routines now: `pick::view_about` gives a view with the mouse's
pixel near the middle of the original's map window (the two words an even number
apart) and the mouse's place on that screen. Without a window: clicks on the three
agents standing together select them, a click on the ground walks.

## The panel's picture (pass 44)
| address | what |
|---|---|
| 0x2D0E0 | the panel's part of a pass's drawing, called from the main loop (0x102CC): 0x1DCB0 and 0x4C32F (the view and the map — not read), 0x2E4A0 for tables 0x55112, 0x55256, 0x55190, then 0x2EE30; the scanner — window (0, 0x110, 0x80, 0x80), scale 4 if one of the team carries a weapon of type 0x0A, else 8, 0x1BEC0 — a line (0x41D6C) and the mouse pointer's shape (0x2CB40). The buttons and 0x2EE30 **ported** (`Ui::draw`, `panel.rs`) |
| 0x2E4A0 | (table): each button with its mark set: mark − 1; animation 0xD4 + [+0x10] + 0 / 0 / 1 / 2 / 3 by state (table 0x2E480); its first frame ([0x55348]) drawn at (+2, +4) by 0x1E050 — **ported** |
| 0x1E050 | (frame, x, y): the frame's elements, each sprite at its offsets (0x4CF23, into the page at 0x55374) — **ported** (`panel::paint`) |
| 0x1E1C0 | (thing, frame, x, y): the same into the page at 0x55368, an agent's head sprites (0x29–0x30) replaced by 0x461 + 8 × [0x5E4AB + 1047 × player] + (sprite − 0x29) — **ported** |
| 0x2EE30 | the agents' boxes: 0x60B46 counted up (and eight blink bits at 0x5E394 — read by the scanner, the line of words and the pointer, pass 45); per agent with kind bit 10 the bars, the health, the figure; then the selected agent's weapons' bars. What was drawn last is kept at 0x5DF48 + 11 × agent (lag, level, aim of the first group; of the second at +3; of the third at +6; health at +9; the fallen stage at +10) and at 0x5DF76 + box — **ported** |
| 0x4276B | (x, y, w, h, colour): a filled box in the window (0x55380…); a width or height below 0 runs back from x or y — **ported** |
| 0x41E2D | (y, y2, x, colour): an upright line, both ends — **ported** |
| 0x2ECF9, 0x2EA0B | in the weapon boxes' and the agent boxes' routines: while the mark is set the kept values are zeroed — **ported** (at the end of `World::command`) |
| 0x2C7DF | at the mission's start: table 0x55094 drawn (one button: picture 0x22 at (0, 0xBE)), the scanner's square filled with 8, 0x190 bytes from 0x5DF76 set to 1 |
| 0x2CB40 | the mouse pointer's shape by what it is on — **ported** in pass 46 |
| 0x54170 | the palette's number by mission number ([0x60B2E]): 1–5 round and round for fifty entries |

**How it was checked.** `re/dosshot.py NAME`: one moment's copy of the mission buffer,
the hand's variables (as the `ui` line of a hand script) and the local player's colour;
then the screen once the pass count has gone up (ImageMagick `import` of the X display
with the game stopped). `syndump panel <DATA> NAME.bin NAME.ui HPAL02.DAT out.png` draws
the engine's panel for the copy with everything drawn afresh. The palette was found by
trying: HPAL02 for the first mission — then the table.
* The first try had every pixel right but the weapon's bar after the first passes of
  the viewer: the box is drawn on two passes (mark 2) and the bar only when its length
  changes, so the second drawing of the box wiped it. Watching the original's box and
  0x5DF76 through its first passes showed the byte going back to 0 while the mark was
  set; the write is at 0x2ED05 with the box's number from 1 (`[eax + 0x5DF75]`), which
  a search for 0x5DF76 does not find.
* The agents in their boxes are not on the kept picture: drawn there, each new frame
  went over the last and the two showed through each other.
* The screen lags the mission buffer by a pass or more (the game's drawing comes after
  the wait a copy is taken in, and DOSBox shows it later still), so a picture taken
  while the bars move matches the panel of an earlier pass.
* A box's picture is not black everywhere under the health bar (one column), so what
  the bar's blacking-out leaves depends on how high the bar stood: `SYNDUMP_HEALTH_WAS`
  gives `syndump panel` the health to draw first.


## The scanner and the line of words (pass 45)

| Address | What |
|---|---|
| 0x2D1AF | before the scanner: 0x3A030(record, 0x0A) for the player's four records — found: 0x552FE = 1 and a scale (0x552F8) of 8 becomes 4; not found: 0x552FE = 0, scale 8 — **ported** (`World::scan`) |
| 0x1BEC0 | (agent, scale): the scanner — **ported** (`scanner.rs`), but for the network game's branches (0x60B45) and the sound 0x387E0(0x11, 0x7F) |
| 0x1BE1C | jump table by surface type 1–15: the ground's colours |
| 0x1BE5C | jump table by record type 0–5: 1 people (0x1C419), 2 vehicles (0x1C3E1), 4 weapons (0x1C795) |
| 0x1BE74 | jump table by objective kind 0–0x10: 0 next; 1, 2, 3, 5, 0xE, 0xF the thing at +6 (0x1CB44); 0x10 the place at +8, +0xA (0x1C9F7); the rest end the search |
| 0x423F8 | (x, y, w, h, colour): a filled box into the page at 0x55368 (on the low-resolution screens every number is made even) — the scanner's squares |
| 0x41EEE | (x, x2, y, colour): a line across, both ends; x and x2 + 1 are swapped when the wrong way round — **ported** (`Draw::Across`) |
| 0x41D6C | (y, y2, x, colour): an upright line into the page at 0x55368 |
| 0x1B5D0 | (x, y, size, colour): a round spot of lines across, size 2–8 by jump table 0x1B5AC; sizes 2, 3, 4 **ported** (`Draw::Spot`), the others only the network game asks for |
| 0x1BBD0 | (x, y, radius, colour): a circle point by point (0x42AEE), eight points a step, the usual midpoint rule with 3 − 2r; the step is 2 on the low-resolution screens — **ported** (`Draw::Ring`) |
| 0x42AEE | (x, y, colour): a point into the page at 0x55368, inside the window; the page is four bit planes 0x7D00 apart, a byte eight pixels, bit 0x80 the leftmost |
| 0x80105 | the screen's mode: 2 in the running game (640 × 400 in planes) |
| 0x53EF4 | the ring's spread; 0x60B30 set to −1 by every scanner |
| 0x2D29A | after the scanner: 0x41D6C(0, 0x18F, 0x80, 0) — the black line at the panel's edge |
| 0x2D380 | (agent): jump table 0x2D2C0 by state 0–0x2C → 0x2C390(words, 0x32) — **ported** (`World::word_agent`) |
| 0x2C390 | the first line; then by the outcome byte 0x2C2E0 (done) and 0x2C320 (lost), or the first open objective's name (jump table 0x2C340) into the second and blanks into the third; 0x5532E the objective named, 0x5532C = 0x10 when it changes (and at 0x104CB, 0x1051E, 0x2383C; no reader found); 0x5537C = 0x32 (no reader found) — **ported** |
| 0x2C280 | (to, words): 16 characters, the words in the middle — **ported** (`centred`) |
| 0x2C510 | which line is drawn, and in which set of letters — **ported** (`Ui::words`) |
| 0x4F69B | (text, x, y, set, count): letters from the font at [0x60ABC] + 0x2800 × set, 64 bytes a letter, 12 rows of 4 plane bytes written whole; character 0 ends, 0x0D is a new line — **ported** (`Draw::Text`, `font.rs`) |
| 0x2CB40 | the pointer's routine: also sets 0x552FF and writes the name of the weapon under the mouse to 0x60584 (table 0x54B10) — **ported** in pass 46 |
| 0x5448C… | the words: tables of three pointers (English, French, Italian), 0xC apart, from 0x54408 (objectives) to 0x54540 |

**How it was checked.** The window's picture proved too loose for this: the scanner's
rims change every second pass, and of the first shots some matched the pass of the copy
and some the one before, with DOSBox showing the page when it pleased. So the page
itself is read. 0x42AEE gave its layout; its address is a pointer in the machine's
memory, turned into a place in DOSBox's by the operand of a `mov ebx, 0x88110` in the
loaded code. `re/dosshot.py` now writes NAME.page (640 × 400 colour numbers) with the
buffer, and adds to NAME.ui the blink's count and the ring's spread (`scan`), the
outcome byte (`outcome`) and the three lines (`words`). `syndump panel` draws the whole
panel for it and, with `SYNDUMP_RAW`, writes the colour numbers; `re/cmscan.sh NAME
[take]` compares, `re/scanrun.sh PREFIX N` takes N, `re/cmwhy.sh NAME` tries a copy as
one taken during the drawing (blink counted) or after it (ring spread too).
* Walking and driving were ordered by writing orders into the original's order record
  (`dosmem.py order`), as the earlier passes did; the scale of 4 by setting the type byte
  of a carried pistol to 0x0A in the original's memory — nothing else was touched.
* The first comparison of the lost mission showed the engine's line blank: a copy of
  the mission buffer does not hold the outcome byte, and the panel tool took the mission
  for running. The byte is recorded now.
* A test of mine had a line drawn backwards cover both ends; the routine swaps x with
  x2 + 1, so (3, 1) is the one pixel at 2. The engine had it right.
* The lockstep recordings (`doshand.py rec` / `cmp`) carry the three lines and the two
  words beside them; `syndump resume` prints them as a fourth line.
* Carelessness to own up to: this pass's shots were named with one letter and a number,
  and `dosshot.py` wrote NAME.bin over the start buffers of earlier recordings of the
  same names in the scratch directory (c1–c3, e1–e7, v1, w1). What those recordings
  showed is written above as it was found; they can only be run again by recording
  again. The tool now refuses a name whose NAME.bin is not a shot of its own.

## The mouse pointer (pass 46)

| Address | What |
|---|---|
| 0x2CB40 | 0x552FF = 0; shape 1 if the mouse's x is below 0x80. Else 2, and: the person at 0x60B14, if its pointer / 92 / 8 is not the local player and it is not down — nothing in the selected agent's hand: 5; else 0x30EB0(agent, person, 0x5A6C2[type in hand]) ≠ 0: 6, else 5. Else the vehicle at 0x60B12 — down: stays 2; nothing in hand: 5; 0x310C0 likewise: 6 or 5. Else a weapon at 0x60B1A: 4, with 0x3A070(agent) kept. Then by shape (jump table 0x2CAD8): [0x55324] = [0x55308] + 6 × shape; for 4 first 0x2CCC6 — **ported** (`pointer.rs`) |
| 0x2CCC6 | 0x552FF = 1. Unless 0x5E398 (blink over 5) is set or eight weapons are carried: by the weapon's type (jump table 0x2CAF0) 0x1E110(first frame of animation 0x121 + 4 × (type − 1) for types 1–12, 0x159 for 13–15, 0x15D for 16, 0x161 for 17–19; x, y of weapon box number-carried from table 0x55256), then for the types of table 0x5A69A 0x423F8(x + 4, y + 0x18, 0x17, 4, 0xC). Always: 0x2C280(0x60584, name) — **ported** |
| 0x1E110 | (frame, x, y): a frame's elements into the page at 0x55368 (0x4CEF2) |
| 0x54B10 | the weapons' names: three pointers a type from type 1; the three before it (type 0) are the last of another table ("BRAIN V3") |
| 0x55308, 0x55324 | HPOINTER's table, and the entry of the pointer shown |
| 0x1D2C0 | from the main loop after the drawing (0x10275): the box of the pointer — (mouse − 16) to (mouse − 16 + the entry's width, height) — for what is copied to the screen; then the copying and 0x4165E, which draws the sprite at (0x5505C, 0x55060) = mouse − 16 |
| 0x5505C, 0x55060 | where the pointer was last drawn: the mouse less 16 each way |

**How it was checked.** `re/dosshot.py` adds what the drawing found under the mouse to
NAME.ui (`over`: mouse, person, vehicle, weapon — read with the page) and writes the
original's shape to NAME.shape; `syndump panel` runs the routine and prints its shape;
`re/cmscan.sh` compares both. The mouse was put on things by working out their place on
the screen from the view and searching about it until the game's own word said the
mouse was over them. A weapon was put in hand and down, and agents sent about, by
orders written into the order record as before.
* *The pointer is not in the page.* It is drawn onto the screen shown, so its place
  was read from the window's picture with the game stopped and the mouse at rest:
  background colours from the page, then every way of laying the sprite (a row up or
  down, a column left or right, with and without its first row) counted against the
  picture. One way has no differing pixel for each of sprites 1, 2, 5 and 6.
* *A third kind of copy.* Three copies of this pass differed in the scanner by a spot
  a pixel off and matched neither a copy taken in the wait nor one taken during the
  drawing. They are copies taken after the pass had begun — its count already up — but
  before its tick: the page read at the next count shows the world a tick later.
  `SYNDUMP_TICKS_FIRST=1 syndump panel …` runs that tick first; all of them, a fourth,
  and the one copy pass 45 left open are then identical.
* *The lockstep comparison* differs on one pass: the real mouse moved onto the panel
  between a pass's drawing and the copy, so the recording's mouse for that pass was
  not the one the drawing saw.
* `scanrun.sh`'s check used a back-reference my grep does not know; it is done in
  Python now.

## The map's part of the screen (pass 47)

| Address | What |
|---|---|
| 0x1028E… | the main loop's drawing, in order: 0x1E400 twice (the view moved by the mouse at the screen's edges, the tile buffer added to), 0x1DF10, 0x1D450, 0x2D0E0, 0x11EA0; at the top of the next pass 0x1D2C0 puts the page on the screen and the pointer over it |
| 0x1DF10 | the tile buffer (0x55370: blocks of 32 × 16, 20 × 25 of them, wrapping at 0x60AB8 / 0x60AB4) copied into the page (0x4F96C) |
| 0x48842 | (x, y, count, …): a row of blocks into the buffer; x, y in half tiles — the view plus the block's row and column; four ways in by their low bits (table 0x488BD), then 0x4974E and 0x48B60 by turns, the column −127 after 0x4974E — **ported** as `screen::background` (block by block from the view, not as a buffer) |
| 0x48B60, 0x4974E | a block: 36 cases, nearest first — in range, tile above 4, piece there: its address into the list at 0x48AD0; a flag of table 0x5E39C (1 << piece, by tile) ends the list. Then 0x43B5E. The cases are `pick`'s `NEAR_ROW` and `NEAR_COLUMN` (script check: all 72 the same) |
| 0x43B5E | the block cleared to 0, then the list from its last entry: page = page & mask | planes, 16 rows |
| 0x5E39C | read at 72 places, written at none found: all 0 |
| 0x1D450 (rest) | per listed thing: frame byte +4 → a sound; the tile under it; elements by 0x4CEF2 with the head's sprites for agents; the box (0x1D1D0, for what is put on the screen); the mouse (pass 43); then 0x1DC01: 0x43806 — **ported** (`World::things_drawn`) |
| 0x4CEF2 → 0x4D92B | (x, y, sprite entry, flags): 32 routines by flags & 3 and width in bytes (table 0x4D956); x >> 3 must be 0…79; rows cut at 0 and 400; mask and planes rotated into two bytes — **ported** (`screen::blit`) |
| 0x43806 | (x, a, y, b, z, left, top, right, bottom, 0): the tiles in front of a thing — **ported** (`screen::behind`). Columns left >> 5 … right >> 5, rows top >> 4 … bottom >> 4; the place (x, y) less ((rows << 7) + z − 0x100) plus (a, b); index rows + 1, less 1 if the low bytes of x and y add to 0x100 or more, plus 16 × ((z + 0x7F) >> 7); per row the limit from table 0x5A7DC at the index, the index one less, 0x43933, the place + 0x80 each way |
| 0x43933 | a row: the list and column by the place (as `pick::block`), then per block 0x442FC or 0x45136 (the two lists again, at most `limit` cases, each piece's mask gathered by 0x44164 into 0x5E144) and the block put back from the tile buffer through the mask (0x42F98) or whole (0x43513) |
| 0x5A7DC | 16 bytes a layer, 12 layers: 35 − 3 × layer in the first three, then 3 less each; zeros; other data from byte 224 |
| 0x1DCB0 | (first record, selected): the marks — **ported** (`World::marks`); frames kept at 0x53EF8 |
| 0x4C32F | the kept panel (0x55374) copied over the page's left 128 pixels |
| 0x1E400 | the view moved by the mouse — pass 48 |

**How it was checked.** `re/dosshot.py` writes `view` and `marks` into NAME.ui;
`syndump panel` then draws all 640 × 400. `re/maprun.sh` takes a run of shots, each
after a right click on the scanner (its middle — the view goes to the selected
agent — or places about it), and `re/cmhow.sh` tries the four ways a copy can stand
to the page: taken in the wait (the usual), before its pass's tick, during the
drawing (after the marks, or after the blink was counted too), after the drawing.
Orders were written into the order record as before.
* *First drawing, first shot: identical* — tiles, agents, marks at the mission's
  start. In the town it was not: a rail's pieces lay over an agent in the original.
  The call that does it is the last thing in 0x1D450's loop, past the part about the
  mouse, which is where my reading had stopped in pass 43.
* *The stipple* seen on a hidden agent is the tile's own: a rail drawn as every
  other pixel.
* *A copy between the marks and the blink* (one of 159): the selected agent's mark
  has moved on, the blink is not yet counted. `SYNDUMP_MARKS_BACK` puts it back.
* *The engine alone:* 46 passes from GAME01.DAT reach the random-number state of the
  first shot (0x88A7) with the blink counted 46 times, as the original's 45 before
  its drawing says; the map drawn then has the hash of the original's page.

## The view and its moving (pass 48)

| address | what |
|---|---|
| 0x80000, 0x80002 | the view, x and y, in units of 16 pixels |
| 0x9BE32..0x9BE38 | its limits: least x, least y, greatest x, greatest y (the four words after the map's number in the mission buffer) |
| 0x1E300 | (x, y): the view set — cut to the limits (greatest first), made even, cut to a byte; the tile buffer filled anew (25 rows by 0x48842), 0x1D180 — **ported** (`World::view_set`) |
| 0x2C74F, 0x2D96E | an agent's place brought into view: (x − 0xA00 − z) >> 7, (y − 0x200 − z) >> 7, words signed — at the mission's start, and on a right press on an agent's box |
| 0x2DEF9 | the same for the hand's point (0x60B20, 0x60B1E, 0x60B1C) on a right click on the scanner, words unsigned |
| 0x1E400 | (mouse x, mouse y): the arrow keys (bytes 0x5E2CC up, 0x5E2CF left, 0x5E2D4 down, 0x5E2D1 right) put the mouse at an edge; a direction from the mouse (1 left, 2 right, 4 up, 8 down, sums for the corners); 0x1E4E0 — **ported** (`World::scroll`). Called twice a pass (0x102A0, 0x102BA) |
| 0x1E4E0 | (direction): jump table 0x1E4B0; the eight steps (0x1E6AE left, 0x1E640 right, 0x1E5BB up, 0x1E522 down, 0x1E720, 0x1E7D4, 0x1E871, 0x1E93B the corners), each also moving the tile buffer's wrap counts (0x60AB4 rows 0..0x18, 0x60AB8 columns 0..0xF) and drawing its new strip (0x48842, 0x48719) |

**How it was checked.** `re/dosview.py watch` holds the mouse at a place (and arrow
keys down) and writes a line a pass — count, view, mouse, keys — each read with the
game stopped at the first sight of a new pass count; `check` gives each line's view,
mouse and keys to `syndump view` (0x1E400 twice) and compares with the next line.
`re/viewrun.sh` is the whole run. `look` right-clicks the scanner and compares the
view taken with the engine's for the game's own point.

* **A check that passed for nothing.** The first `check` said 0 of 709 differed —
  with a `syndump` built before the `view` command existed: it printed its usage,
  no answers came back, and nothing was compared. Seen when `look` fell over on the
  empty answer. `check` now stops unless the engine answers every line, and the run
  was made again. Worth remembering for every script here: `cargo test` does not
  rebuild the binaries the scripts run.
* *With the right binary: 4 of 709 differed,* each the first pair of a recording.
  The first line was read wherever in a pass the recording happened to start — after
  that pass's two steps, so the view did not move before the next line. The first
  line is now the next pass's first sight like the rest; recorded again: **838
  pairs, 437 moving, none different.**
* *Past the limits:* the first mission's view went to x = 77 and 152 and y = 100 in
  the original, against limits of 78, 151 and 99 — a corner's step is two and looks
  at the limit before it. The engine does the same; a unit test says so.
* *The screen at scrolled views:* 17 shots (`re/dosshot.py`, the mouse put back in
  the middle first) at views 132,94 · 110,72 · 90,92 · 77,99 (twice) · 77,47 ·
  112,42 · 78,42 · 122,42 · 152,42 · 152,94 · 152,100 (twice) · 92,100 (twice) ·
  78,46 · 130,42 — all identical as taken.
* *The window DOSBox makes* was at (80, 100) this time, not (80, 140): the scripts
  of this pass ask xdotool where it is.

**The viewer.** A mission is now the original's screen, drawn by the engine; the
viewer's reckoning of a view about the mouse (`pick::view_about`, `pick::of_picture`,
pass 43) is gone with the need for it. `--snapshot mission<i>` draws that screen;
`SNAP_MOUSE=x:y` leaves the mouse somewhere (an edge moves the view), `SNAP_FREE`
gives the free camera's picture as before. Run without a window: 30 passes with the
mouse at the left edge take the view from (150, 76) to (77, 99), where the original's
ends; a left click on the ground walks the selected agent toward it; a right click on
the scanner's middle brings the view back to (150, 76).

## Sound (pass 49)

| Address | What |
|---|---|
| 0x55350, 0x55354, 0x5534C | the table of samples and its end; the samples (SOUND-0.TAB and .DAT by the file list at 0x540C0; SOUND-1 by the list at 0x5BB10, which the menus load, 0x37643) |
| 0x38720 | once loaded: each record's +0x12 made an address, and the sound driver told of the sample |
| 0x387E0 | (sample, loudness): the mark at 0x61BEC + 2 × sample, the loudness at +1 — **ported** (`World::ask`) |
| 0x10360 | (sample, thing): by the thing's type (table 0x10344) whose it is; its place against the view; 0x387E0 with 0x7F — **ported** (`World::ask_at`) |
| 0x388F0 | from the main loop (0x10253, when its count — 0 in the first pass, one more a pass up to 3 — is above 2: from the fourth pass): nothing unless 0x60B4A and 0x5537F; status 3 from the driver → 0x5BBE8 = 0; the marks from 1 to 255 — **ported** (`World::sound_pass`) |
| 0x5BBE8, 0x5BBE9 | the rank and the loudness playing |
| 0x38830 | (sample): played at once — the menus' sounds; 13 callers, none in a mission's passes |
| 0x38890, 0x388C0 | the pause key: the sample stopped and started again (0x3B990, 0x3B9D0 the tune) — **ported** (pass 59) |
| 0x10010 | from the main loop after the samples: the tune — **ported** (`World::music`) |
| 0x3B8A0 | (tune): with 0x60B49 and 0x60B4D: if it is not the tune noted (0x5BBEC) that one is stopped and this one started. Without either: the tune noted is stopped and 0x5BBEC = -1 (pass 50; pass 49 had "nothing") — **ported** |
| 0x3BA10 | is the tune at 0x5BBEC playing (the driver's status 1) |
| 0x3B940 | when the mission's loop is left: the tune stopped, 0x5BBEC = -1 |
| 0x5C354 | 1 when the mission is decided; 0x10010 clears it when the tune of the end is not playing; 0x10D9E waits for that where there are tunes |
| 0x60B4A, 0x60B49 | there is something to play samples, tunes on (both 0 with `/s`) |
| 0x5537F, 0x60B4D, 0x60B4B | samples, tunes, the scanner's sound: 1 at a mission's start (0x23815), turned over by the keys at 0x5E2BF, 0x5E2C0, 0x5E2C3 (F1, F2, F5) in 0x18826. F3 and F4 (0x5E2C1, 0x5E2C2) are the speed |
| 0x3C39F … 0x3C48F | the sound driver's calls, each a number in eax to 0x3BB64: 0x7B and 0x7D start a sample, 0x7C its status, 0x85 at loading; 0xAA start a tune, 0xAB stop, 0xAE its status |

**The drawing asks too.** A frame's byte +4 — the low byte of what earlier passes called
the frame's flags — is a sample's number: 0x1D748 asks for it for every thing in the
sorted list, before the tile under the thing is looked at; 0x1E050 for the frame it
draws on the panel. 0x1E110 and 0x1E1C0 (the pointer's card, an agent in its box) do
not. In the engine the drawing's routines hand back `Draw::Sound`, and a button's
`Draw::Picture` is looked up by `World::hear`; the pointer's picture became `Draw::Card`.
The view moved into the world (`World::view`): the tick asks where the screen is.

**How it was checked.** The DOSBox of the earlier passes had no sound card and ran
`MAIN.EXE /s`. `re/dosbox-snd.conf` has a Sound Blaster 16 (and still no real output),
and the game without `/s` finds it: 0x60B4A and 0x60B49 are 1.
* `re/doshand.py` records the view, the playing, the tune, the three switches, the clock
  and the 512 bytes of marks with every copy, and writes NAME.asked: every look's pass
  count, its marks, and the arrow keys and the mouse.
* *Asking* is seen only with the samples turned off (`dosmem.py poke 0x5537f 00`):
  otherwise 0x388F0 has cleared the marks long before a look. The recording clears them
  itself after reading. `doshand.py snd NAME` then holds the engine's tick and drawing
  against the looks by pass count: a look of pass c can show what the drawing of c − 1
  asked, the tick of c, or the drawing of c.
* *Playing*, with the samples on: `doshand.py play NAME`. The engine's side cannot ask a
  driver, so `syndump resume` reckons: a sample started at one copy's clock has played
  out by the first copy whose clock is its length (bytes over rate, × 72) on. With no
  allowance at all that gave every copy; two counts more already lose three.
* Things done to the original for this: the type byte of the agent's pistol (types 1,
  3 to 9, 0x0C), its timer, the chest level, an event for the target, a passer-by sent
  to the agent (state 4, +0x58 = 4, +0x2C = 2), a guard's kind word made 4 (police).

**What went wrong on the way.**
* *A weapon box drawn without its click.* The replay did not know which picture a weapon
  box shows (a hand script does not say); it drew an empty box, whose frame asks for
  nothing. It takes the pictures from the weapons carried now.
* *The ring a pass early.* A first copy taken after its pass's drawing has the ring's
  spread already counted; the engine, doing that drawing itself, came a pass ahead.
  `snd` and `play` try the first copy both ways.
* *A real key.* The arrow keys held by xdotool reach the game a pass before or after
  the look that shows them, and the view was then a step off for the rest of the
  recording. The script now carries the original's view; where the engine's is within
  two steps of it the original's is taken, and counted (once in all the recordings).
  The moving itself was checked in pass 48.
* *A pass with no look in it* (a slow one) made the comparison cry wolf; it counts with
  the next that has one.
* *A click a pass apart* (se1): the whole recording ran one pass behind from its first
  order on. Recorded again.
* *A copy before the samples were dealt with* shows last pass's rank. Its marks are
  still set, which is how it is told.
* *Sixteen copies in the middle of a tick* where a blast filled the effects: as before.

**The viewer's sound against a device.** An ALSA device that writes what it is given to
a file (`pcm.!default { type file slave.pcm "null" file "/tmp/out.raw" format "raw" }`),
`SNAP_SOUNDS=1 SNAP_CLICK="5:16:225:L,20:400:250:R:1,24:400:250:R:1" syn-viewer
--snapshot mission0 …`: the file holds, in order, four clicks, two pistol shots and the
ring — each the sample's own values brought to 44,100 a second, to seven decimal
places. (Such a device takes everything at once, so nothing there is in time.) A click
let go at once does not shoot: the hand wants the right button down when it looks, so
`SNAP_CLICK` takes a fifth number, the passes it stays down.

## Review after pass 49

Passes 48 and 49 read again, and the viewer tried without a window in the ways a
window would use it.

* **The samples' routine starts a pass later than I had it.** The main loop's count is
  0 in the first pass (0x10209), so "above 2" is the fourth pass, not the third. Found
  by recording a mission from its first pass (`re/dosfirst.py NAME`:
  it waits for the outcome byte and the first count of the blink, then records): the
  first agent's box is drawn chosen in the passes 2 and 3, and the click is playing
  from pass 4 — once. The engine now has `sound::FIRST_PASS`; the viewer went by 3 and
  would have clicked a pass early (and, with a sample that short, twice).
* **The start of a mission, which no recording had shown:** the same copy, replayed —
  the hand's variables are the original's on the passes 2 and 3 (the box chosen and
  marked for two drawings, `chosen` set and cleared); the engine gives order 6 on both,
  from that state. The order's code cannot be read from outside (it is cleared in the
  pass), so that it is given twice in the original too is the routine's word, not seen.
* **The viewer's free camera let the game see the mouse and the arrow keys:** the view
  moved under it while the camera was dragged. With the free camera the game's mouse
  now rests in the middle of its screen and the arrows are the camera's alone.
* **A key held when the window lost the keyboard** was never seen to come up (the view
  would have gone on moving); the keys and buttons are let go then. **The mouse leaving
  the window** through the margin beside the picture stayed "at the edge" and moved the
  view for as long as it was away; it rests in the middle then.
* **Leaving a mission** for a bare map left its last sample playing and its page kept.
* Tidied: the viewer's pass has its drawing in a routine of its own; what it says for
  SNAP_SOUNDS is asked once, not every pass; `Ui::drawn` says that it drops the sounds.
* Looked at and left: `syndump`'s replay of a recording has grown a field for
  everything a recording can say (`Hand`); `doshand.py`'s `snd` and `play` run the
  engine in the same few lines twice; the viewer is one file of 1,800 lines, most of it
  the browsing of maps, tiles and animations. None is wrong; each wants its own tidy-up
  when next touched.

## Music (pass 50)

MAIN.EXE's side:

| Address | What |
|---|---|
| 0x2797B | the program's start (corrected in pass 59: it comes before 0x101E0, which holds the menus and every mission): 0x3B5B0("data/syngame.xmi", "data/gamefm.dll", the card's port and so on from 0x54D94…); its answer is 0x60B49. 0x279D9 → 0x3BA40 shuts the driver down when 0x101E0 is left: one driver for the whole program, so the pictures after a mission can have a tune |
| 0x3B5B0 | the driver loaded and asked what it is (0x3C24C; +4 must be 3, an XMIDI driver; +8 the suffix of its timbre file), asked whether the card is there and started (0x3C26B, 0x3C275), given room for its timbre cache (0x99 → 0x9A), "DATA/SAMPLE." + suffix opened; then for up to 8 sequences: registered (0x97; handle into 0x61E0C + 4n), and while it asks for a timbre (0x9B: bank × 256 + patch, or -1) that one read from the file (0x3B4E0) and installed (0x9C). A timbre the file lacks: answer 0, no music |
| 0x3B4E0 | (file, bank, patch): the file's list from its start, 6 bytes at a time, until the bank is 0xFF (not there) or both match (compared as signed bytes); then the 2 bytes of length at the entry's place and the rest of the timbre |
| 0x3B940, 0x3B990, 0x3B9D0, 0x3BA10 | the tune stopped and forgotten; stopped; gone on with (the driver's 0xAD); is it playing (0xAE answers 1) — the handle read at 0x61E0C + 4 × the tune, which for no tune is 0x61E08: named by nothing, 0 in the running game |
| 0x3BA60 | a script of (time, 'S' or 'M' or 'A', number) entries: plays samples and tunes by a clock (called from 0x3C63A, not from a mission's passes) — not ported; the only thing that could call for sequence 2 |

The driver, DATA/GAMEFM.DLL — an LX executable (not LE: `le.py` does not read it), one
object of 0x3C9B bytes at 0x10000, 395 fixups. Its text says what it is: "a32adlib",
"Ad Lib(R) Music Synthesizer Card", Miles Design 1991–92. MAIN.EXE calls it by number
through a table at 0x1002F (number, address):

| Number | Address | What |
|---|---|---|
| 100, 101 | 0x12560, 0x113A6 | the description; is the card there (0x11423: the chip's two timers) |
| 102, 104 | 0x13344, 0x134B1 | start: tables cleared, the chip reset (0x114B2), the synthesizer (0x11934), then for channels 1 to 9 the nine kept controllers at their starting values (tables 0x125B0, 0x125B9), the wheel at rest, the programs of 0x125C2. Shut down |
| 103 | 0x13072 | the service, 120 a second: for each playing sequence the notes' time (0x1314A), then — when its wait is over — events until the next wait (0x131BF) — **ported** (`Sequence::step`) |
| 151, 152 | 0x13593, 0x13683 | a sequence registered (0x127DB finds its FORM; TIMB, RBRN and EVNT noted; state reset by 0x12877); released |
| 153–156 | 0x1161A… | the timbre cache: its size (0xE00), its room, the next timbre a sequence lacks (0x1166A), a timbre installed (0x1183A: also made the timbre of every channel whose program and bank it is) |
| 170, 171, 173, 174 | 0x136D1, 0x1372B, 0x13779, 0x137C5 | start (from the top), stop (notes let go, 0x129D3; channels tidied, 0x12A2E), resume (0x12AD1 sends the kept controllers, wheels and programs again), status (0 stopped, 1 playing, 2 done) — **ported** |
| 175–185, 189–194 | | volume, tempo, beats, a controller's value, channel locks, the call back: MAIN.EXE's stubs for them (0x3C499 on) have no callers |
| 186 | 0x1257D | a MIDI message straight to the synthesizer |

Inside:

| Address | What |
|---|---|
| 0x1137C, 0x11341, 0x1135E | a register written (the number to port 0x388, 6 reads; the value to 0x389, 0x2A reads); the same for an operator (tables 0x1060B, 0x1062F: its place, its chip) and for a voice (0x10653) |
| 0x12378 | a MIDI message: note on (channels 1 to 9; velocity 0 is off), note off, program, wheel, controllers 1, 7, 10, 11, 0x40, 0x70, 0x71, 0x72 (bank), 0x79, 0x7B — **ported** (`AdLib::send`) |
| 0x1222D, 0x1209B | a note: its channel's timbre (channel 9: bank 127, patch = note, looked for once and remembered, 0x11271), the first free of 16 slots, the slot's fields from the timbre, then a voice — **ported** |
| 0x119F2, 0x11F6B | a voice: the next free after the last given (0x10EF8); none free: the handing out, by rank (0x7FFF, or 0xFFFF for a protected channel, less the channel's voices) — **ported** (`give_voice`, `hand_out`) |
| 0x11A59, 0x121B0, 0x12338 | a slot's voice let go; a note off (kept if the sustain is down); the kept notes let go when it lifts — asked for by the note *played*, which on the drum channel is not the note asked for, so a drum kept by the sustain stays — **ported** as it is |
| 0x11AD3 | a slot's registers written, by the bits of its byte at 0x10FF1: 0x80 register 0x20 of both operators (+0x40 while the modulation wheel is 64 or more), 0x40 the levels, 0x20 the envelopes, 0x10 the wave forms (carrier first), 8 the feedback, 1 the pitch and key — **ported** (`update_voice`, `pitch`) |
| 0x12E3A, 0x12C28, 0x12EFF, 0x12FE4 | the sequencer's note (a note-off's status goes the same way; with all 32 places taken the first is written over), controller (the loops, 0x12D57 and 0x12D86), "meta" event (the end, 0x2F; tempo and time signature for the beat count only), system message (passed over) — **ported** |

**How it was read.** `lx.py` loads the driver; the listing was read routine by routine.
Three places took care: the service's search for the next sounding note is a `repe
scasb` that, with no places left, leaves the flags of the subtraction before it — so
the 32nd place is counted down again and again until it is 0, and after a note-off
there the loop goes on with a place that is empty, writing below a table (the port
does the first and stops at the second); the pitch arithmetic is 16-bit with an 8-bit
add in the middle (the note goes into the high byte only); and the level's two
"plus one unless zero" steps (`cmp al, 1; sbb al, -1`).

**The comparison.** DOSBox writes a "raw OPL" capture (ctrl-alt-F7; under Xvfb the X
server takes that key for itself until `setxkbmap -option srvrkeys:none`): from the
first note on, the registers as they stand and then every write that changes one, with
its time. `re/dosmusic.sh` arms it before the mission starts and can lose or win the
mission (the outcome byte and 0x5C354, which is what calls for the tune — the byte
alone ends the mission in silence), change two tunes' handles over, turn the music's
switch, and write other events over a tune's (`re/dosseq.py`). `re/dromatch.py` plays
the same plan through `syndump music` and sets the two side by side; where the game
called for a tune on a step the capture cannot name, it looks for the step (a tune
stopped and started again writes much of what it would have written anyway, so the
times count there). The figures are in docs/FORMATS.md. The captures are the game's
music in another form and are not kept in the repository.

**Sound out.** `nuked-opl3` 0.1.0 (Nuked OPL3 ported to Rust; no C in the default
build). One voice of it alone: a note written as frequency number 690 in octave 3
sounds at 261.9 Hz (middle C is 261.6), a little differently on its two outputs, as
the chip does. The viewer makes one frame of it for each frame the device asks for,
and serves the driver whenever a 120th of a second of frames has gone by.

## A new game (pass 52)

| Address | What |
|---|---|
| 0x23880 | the new game: [0x60B16] = 0 (the local player); per player the order record cleared, the record's flags (+0xE: 1 for player 0, 2 for the rest), colour and number (+0xF, +0x10), count 0, day 1, year 0x55, money 30,000 (100,000,000 with 0x60B43), +0xB5 = 8 × player; the roster; then the territories, the research tables (0x55788: 18 records of 0x1EB; 0x57BF4: 20 of 0x1F5, the word at +0x11 from table 0x5B498), 0x1E9 bytes cleared at 0x55594 — rosters and territories **ported** (`newgame.rs`) |
| 0x23540 | a name: a draw below 0x45, then moved on (round at 0x45) while any of the 18 places of player [0x60B16]'s roster has it. The routine reads the local player's number, not the number of the player the agent is for |
| 0x5E5B9 + 1047 × player + 40 × place | the roster: +0 name, +1 health, +3 upgrade word, +7 place in the team, +8 eight weapons (ammunition word, type word) |
| 0x60AA4 | four bytes: the roster places of the team's four |
| 0x5B061 + 19 × n | a territory's record: +8 its eight neighbours (what earlier notes have at 0x5B069), +0x10 its mission |
| 0x60B36 | the territory the player is in: 9 at the first mission's briefing |

**How it was checked.** The DOSBox of the earlier passes taken to the first briefing
(`dos-start.sh`): the 510 bytes at 0x5539C and the eight player records read
(`dosmem.py dump`). The local player's count stood at 183 and the day at 1: no
midnight had touched the map. A script with the routine's draws was run from every
state of the generator; state 0 alone gives the fifty owners. (The generator's word is
in the mission buffer's object, zero until something is loaded there.) By the
briefing the word is 0xFFB5: the menus draw too.

Then the whole way: mission begun, nothing touched; `dosmem.py order w1.bin 0 0 0 0 0`
(code 0 is no order) once the day read 2 — buffer and world map of one moment.
`syndump newgame <DATA> GAME01.DAT w1.bin` runs the engine from the files for each
count the menus may have left, to the copy's day and count. Two counts end on the
copy's random-number state (the number of draws to that point is nearly the same
whenever midnight falls); with 635 the world differs in 87 bytes, with 636 in none.
636 fits what was seen: the count read 654 some two seconds into the mission.

## The debriefing (pass 53)

| Address | What |
|---|---|
| 0x24FE0 | after the mission's loop: the mission's files let go (0x1ACA0 for the lists at 0x53F08, 0x54144 and, with samples, 0x540C0) |
| 0x246D0 | (player): the roster after a mission — **ported** (`World::debrief`). Nothing in a network game (0x60B45) but a copy of the player's record over player 0's. At its end the hits counted (0x60AFE) are cut to the shots (0x60B02) |
| 0x60AFD, 0x60AFB | people brought home; agents among them given a roster place (both cleared at 0x237F9, read by the debriefing's screen at 0x19D85, 0x19A0E) |
| 0x37F80 | the screen after a mission. A mission left (bit 3) skips all of it. From 0x3802C the won mission's territory, the count of the player's territories (owner, and mood below 0xFF) and at fifty the game's end (outcome bit 4; data/mgamewin.dat, data/mendwin.dat); from 0x38176 the lost mission: data/mendlose.dat while anyone of the roster has health above 0, else data/mlosegam.dat, outcome bit 4 and 0x23880 — the state's part **ported** (`Calendar::after_mission`) |
| 0x10DE4 | (a correction to pass 39's note) once the mission is decided a key — Space, 0x5E2BD, or Esc, 0x5E285 — ends it, but the routine first waits **in a loop of its own** until the key is up again; no pass runs meanwhile |

**How it was checked.** `DOSPOKE="…" dosmem.py order d1.bin 0 0 0 0 0` with, in one
moment: weapon record 1's ammunition 7; people 13 (a passer-by) and 12 (a guard, its
flags made 0x104: down) led by agent 1 (+0x20 = 94), 9 (a guard) and 10 (kind word
made 0x1002, +0x3C made 0xAAA) by agent 0, 11 (kind made 0x10) by agent 3; agent 2's
health −1; the outcome byte 3; Space down. The game then sits in the key's loop:
the copy is the mission as the debriefing will find it. The player's record dumped
before (`dosmem.py dump p0.bin 0x5e49c 1047`), the key let up
(`poke 0x5e2bd 00`), record and map dumped after. `syndump debrief <DATA> d1.bin 2
p0.bin out.bin` writes the engine's record and map for the same; `cmp` shows one
byte apart, the calendar's count.

## The screens between missions (pass 54): the page, words, the main menu

`0x37600` is everything between missions. It runs in mode 1 (`0x80105`):
320 x 200, 256 colours, one byte a pixel. The code still reckons in
640 x 400 and `0x4CFEC` halves place and size as it draws.

- Pages: `[0x55368]` shown (64000 bytes), `[0x55370]` kept. `0x37DF0`
  kept -> shown, `0x37E40` shown -> kept; both copy 0x3E7F words of four,
  so **the last four bytes are never copied**: the pointer in the bottom
  right corner leaves a pixel at (319, 199) for good.
- `0x37EF0(screen)`: the screen's animation (table `0x5B4C0`: 0 moption,
  1 mconfup, 2 mmap, 3 mlosa, 4 mmulti, 5/6/10 moption, 7 mselect,
  8 mdebrief, 9 mbrief, 11 mresrch) played by `0x3C558`, the picture kept.
  The colours are the animation's.
- A pass (`0x37883`): F10 (`0x5E2C8`) -> screen 6; `0x37DF0`; the screen's
  code by the table at `0x375D0`; if it chose another screen (not 10, not
  6) `0x37EF0`; pointer `0x4165E` (sprite 63 of MSPR-0 at the mouse,
  `0x55390`/`0x55392`); `0x37E90` shows the page.
- `0x4CF80(x, y, sprite)`: a sprite of MSPR-0 (rows of runs) on the shown
  page, cut at the edges by four paths of its own.
- `0x38F50(words, x, y, line, letters, bank, spacing, 0xE, box, kept)`:
  each letter is sprite `letters + c - 0x20`, its top at `y + 12 - height`,
  then `x += width + spacing`; a space only moves; 0x0A adds `line` to y
  and leaves x. `kept` != 0 draws on the kept page. `box` != 0 calls
  `0x1B3A0` behind each letter (not read yet; the main menu passes 0).
  `0x38F00` measures a line the same way.
- Sets of letters seen: 0x413 (titles), 0x301 (a line), 0x278 (a lit line).
- Main menu (`0x378C3`): title (`0x5454C[language]`) by `0x38A60`: centred
  in 640 at y 0x30, on the kept page, every pass — after the copy, so a
  screen's first pass has no title. Lines `0x54C00[6][3 languages]` at x
  0xD0, y 0x8C + 0x22 each, index 3 (multiplayer) passed over. Lit line:
  mouse y in 0x7C..0x148 exclusive, row (y - 0x5A) / 0x22, rows over 3
  one further. Click (`0x60B3F`, at `0x60B24`): y in 0x7C..0x126, the same
  row; rows 1-3 are screens 1-3, 4 is screen 5 (restart), 5 is screen 6
  (quit). Keys 0x3B-0x3F (F1-F5) the same rows. Leaving plays
  data/moptout.dat with sample 2 (`0x38830`).
- Checked with `re/dosmenu.sh`: the original's page read out of DOSBox for
  13 places of the mouse (every line lit, none lit, the pointer over the
  right and bottom edges, the left-over corner pixel): all 64000 bytes the
  same each time. A screenshot against page + colours: every pixel the same.

## The screens' loop, animations and ways in and out (pass 55)

- **Ways in** (`0x55590`, table `0x375C0`): 0 -> screen 0 at once; 1 (from
  a mission) sample 1, `mscrenup` (colours set), screen 8 — or mode 0 and
  screen 0 if `0x60AFC` & 0x10; 2 sample 1, `mscrenup`, screen 0; 3 pace
  0xF, `mtitle` (stops on input, colours set), wait (`0x3778E`: a click,
  the button held `0x60B41`, or `0x5537E` <= 0x7F), pace 5, sample 1,
  `mscrenup`, screen 0. Then `0x37EF0(screen)` and the loop.
- **Mouse** (`0x2B2D3`): left down notes a click (`0x60B3F` = 1, place at
  `0x60B22`/`0x60B24`) unless one is still noted or the button was down;
  `0x60B41` is the button held. `0x60B3E`/`0x60B40` the same for the right.
- **Main menu's leaving a line**: `moptout` with sample 2, `0x37E40`,
  `0x37DF0`; then the keys are looked at too in the same pass. Screen 5
  (`0x37B9E`) calls `0x23880` and makes screen and screen-before 0, so the
  menu is not animated in again — but it was animated *out and in* on the
  way to screen 5 (`0x37EF0(5)` plays moption).
- **Ways out** (`0x37C36`): screen 6 or 10. Words centred at y 0xBE,
  letters 0x38A, on the shown page: `0x54834` "LOGGING OUT" (6),
  `0x54840` "LOADING MULTIPLAYER" (`0x60B45`), `0x5484C` "LOADING GAME";
  page shown; sprites and samples freed; returns 1 for quit.
- **Other screens' code**: 1 `0x175C0` (then screen 0), 2 `0x27E00`
  (returns the next screen; `mmapout` with sample 2; `0x382E0` for 9/10),
  3 `0x26EF0` (and `0x38540` x 10 before it is entered), 7 `0x1FBC0`,
  8 `0x18FF0`. None ported.
- **`0x3C558(stops, colours, script)`** plays `0x5BDFC`'s file: blocks of
  length (low word used) and kind. 0xAF12: frames, width, height. 0xF1FA:
  a frame — frames left - 1, frame number + 1, script (`0x3BA60`), parts
  (`0x3C6FA`), then if pace (`0x5BDF8`) != 0: colours if a part 4 came
  (`0x3C84A`, only with `colours` == 1: pieces of skip, count (0 = 256),
  RGB; all 768 to the card) and the page to the screen; wait (`0x3CA52`);
  end when no frames are left, or with `stops` on a click or `0x5537E` !=
  0x80 (it is set to 0x80 at the start). Any other kind ends it. Blocks are
  read into the kept page.
  - Part 7 (`0x3C8EB`): lines; word: 0xC000 set passes -n lines; 0x8000
    alone writes the line's last byte and then takes the same word as the
    number of pieces; else pieces of skip, count: > 0 that many words, <= 0
    one word -count times (0: 256 times).
  - Part 15 (`0x3C9C4`): per line a byte passed over, then count: > 0 one
    byte that many times, <= 0 -count bytes as they are (0: 256), until the
    width is used up exactly.
  - So the screens' own animations (called with colours 0) never change
    the colours: they are `mscrenup`'s (or `mtitle`'s).
- **Wait `0x3CA52`**: DOS time (int 21h/2Ch) as seconds * 100 + hundredths;
  waits until it has moved, and by `pace`; over the minute + 6000.
- **Script `0x3BA60`**: lines of frame (word), command, value from line
  `0x55398`: 'S'/'s' sample (if `0x60B4A`), 'A'/'a' pace, 'M'/'m' tune
  (`0x3B8A0`). `0x5B958`, used by all of the above, starts with frame
  0xFFFF: nothing.
- **Samples** `0x38830(n)`: with `0x60B4A` and `0x5537F`, entry n (32
  bytes) of data/sound-1 (`0x5BB10`), loaded at `0x37642`.
- Checked: `re/dosmenu.sh` now comes into ours by the title, a click and
  two passes — pages and screen colours still the same. `re/dosfilm.py`
  with F4: every frame of `moptout` (5) and `moption` (9, and its last) was
  seen in the original's page, in our order. Not checked frame by frame:
  `mtitle`, `mscrenup` (only what they leave), and the pace.

## The world map (pass 56): 0x27E00

Screen 2. Files `data/mmapblk.dat` (RNC; 50 pictures of 64 x 44, one a
territory, at `[0x5DF18]`) and `data/mminlogo.dat` (RNC; 40 signs of 16 x 16,
`[0x5DF14]`), loaded by the list at `0x54FAC`.

- Territory record `0x5B060 + 19 t`: +0/+2 where its picture is (in 640 x
  400), +4/+6 from there to the point its line ends at, +8 which sign box
  (`0x5B416`, 20 of (x, y) in 320 x 200), +9 eight neighbours (from 1),
  +0x11 mission, +0x12 name (`0x541A4`, 50 x 3 languages).
- Player record: +0xF colour number (`0x5B46A`: 06 07 0E 03 0B 0C 0D 0F),
  +0x10 sign, +0x23 name. A new game makes colour and sign the player's
  number and the names empty.
- `0x55030`: the picked territory (9 in the file; only the map changes it).
- **Start**: clicks cleared, files loaded, `0x28580` paints all 50 on the
  kept page (`0x28CB0(t, colour, page)`: page + y * 320 / 2 + x / 2, 44 rows
  of 64 where the picture is not 0). The dword at `0x55034` would make it
  show each as painted; it is 1 in the file.
- **A pass** (`0x27E48`): kept -> shown; MENU button (`0x38BF0`; a button is
  `0x38AC0`: the word centred in a width, y + 8, letters 0x166 under the
  mouse, else 0x1EF); a count up and one down; `0x18810(0xFC0)` — the
  calendar, **with its wait: this loop makes 72.8 / 7 = 10.4 passes a
  second** (and F1-F5: samples, music, speed down, speed up, `0x60B4B`; each
  on the key's coming up). If a day went by: for each player the territory
  at `0x5E13C[p]`, if under 50, painted on the kept page in its owner's
  colour and the byte made 0xFF — that is the territory the player *struck
  out from*, so the one it took keeps its old colour until the map is come
  into again. Then the date (`0x18F30`: "%02d:%d:%dNC", hour = count / 168,
  24 -> 23; at (0x1F4, 0xA), letters 0x166); the blinking (`0x28AF0`: on the
  shown page, colour 0 when bit 2 of the count up is set — the neighbours
  that can be gone to of a picked territory the player has, and every
  territory with mood 0xFF in the player's colour); with `0x60B48` and the C
  key the picked territory made the player's; what is told (`0x28610`); the
  dashed line (`0x29030`, colours 0x58 / 0xFC by bit 2 of the count down,
  which the line itself runs down a point along x and up along y) from the
  sign box's middle to the territory's point; the box's outline (`0x187A0`,
  colour 0xFC) and the local player's sign in it (`0x186F0`); pointer; show.
- **Told** (`0x28610`, letters 0x54 for what is told, 0x166 for what it is
  called, lines 15): name centred in 0x118 from 0xB8 at y 0x13A; POP and the
  people at y 0x14E; TAX at 0x15C; for a territory the player has or one
  with mood 0xFF: the day's tax (people / 1000000 x 14 x next rate / 10),
  "@", the next rate "%d%%", the arrows (sprites 11 and 12 at (0x176, 0x15A)
  and (0x1B4, 0x15A)) if the player has it in peace, STAT and the mood's
  word (< 0x2F VERY HAPPY, < 0x5F HAPPY, < 0xA0 CONTENT, < 0xD1 UNHAPPY,
  < 0xFE DISCONTENT, else REBELLIOUS); for another's: UNKNOWN, OWN and the
  owner's name. BRIEF button at (0x10, 0x15A), width 0x82, when the
  territory has mood 0xFF or, another's, can be gone to.
- **`0x28D60(t)`**, can be gone to: all with `0x5539A`; not one the player
  has in peace; the one with mission 1; one with mood 0xFF; one that is a
  neighbour of one the player has in peace.
- **Input, after the page is shown**: right click on an arrow (x 0x176..
  0x180 or 0x1B4..0x1BE, y 0x158..0x166, edges out) of a territory the
  player has in peace: next rate -10 / +10 (`0x28FE0`, kept in 0..100).
  Escape: back (returns 0). Enter: if the picked can be gone to, `0x60B36` =
  picked, `0x60B2E` = its mission, returns 9. Left click: the territory
  under it picked (`0x28490`: first whose picture has the pixel); BRIEF
  (x 0x10..0x92, y 0x15A..0x174) as Enter; MENU (x 0x1F4..0x274) returns 0;
  the arrows -1 / +1.
- **After it** (`0x37B3B`): sample 2, `mmapout`, no keeping of the page;
  for 9 or 10 `0x382E0(0x60C28, mission)` reads the briefing's words (not
  ported); then the loop's tail.
- Lines: `0x1B3A0` (and `0x29030`) take every second point along the longer
  side from the end with the smaller number there; `0x42AEE` puts a point if
  it is within 640 x 400, at half its place.
- Checked (`re/dosmap.py`): the original's page read out for eight states —
  as come into after a midnight, the mouse on MENU, a territory picked, the
  same made the player's, its tax moved by both buttons, a territory up in
  arms, it picked with the mouse on BRIEF, the map come into again — each
  the same as ours in all 64000 bytes at 12 to 28 readings, with all eight
  places of the dashes among them in seven of the eight. The random numbers
  after the first midnight (0x799D) and after a new game (0x08DC), the tax
  bytes (30, 21), Escape's way back to the main menu (page the same), and
  Enter's `0x60B36` = 3, `0x60B2E` = 16: the same.
- Not checked against the original: the C key's cheat, F1-F5 on this
  screen, the other languages, the line's dashes along y (unit test only),
  a neighbour numbered 50 (territory 32's).

## The briefing (pass 57): 0x382E0 and 0x10E60

Screen 9. After the world map's way out, `0x382E0(0x60C28, mission)` reads
the mission's words: `data/miss%02.2d.dat`, or `data/miss%01d%02.2d.dat`
with the language's number first (RNC), a 0 put after them.

- **The words' file**: lines of numbers up to a line `|` (what each further
  INFO costs), lines of numbers up to a line `|` (what each ENHANCE costs;
  the letter before a line's end can be `O` or `A`), then the words. `|`
  keeps their parts apart; a part is shown when its `|` is made a blank.
- **Start** (`0x10E60`): clicks cleared; **`data/game%02d.dat` of `0x60B2E`
  read to `0x80108`** — the buffer the mission is played in, so its first
  word is the random numbers' from here on (mission 1: 0xFFB5) — and
  `data/map%02d.dat` of its map number to `[0x5535C]` (`0x235D0` makes its
  offsets pointers, `[0x55358]`). The costs read with atoi into two lists
  of 10. The index of the line marked `O` goes to one byte of the stack,
  that of the line marked `A` to another; **neither is set when no line is
  marked** — 31 was in the `A` byte in DOSBox for mission 1 (no `A` line),
  both times the briefing was come into. Bought before (bytes +0xB9 + here
  and +0xEB + here of the player's record, zeroed by a new game): that many
  `|` made blanks at once. The little map's middle: the first person's tile.
  Title (`0x54570`) on the kept page.
- **A pass** (`0x11079`): a count up; `0x18810(0xFC0)` (so 10.4 passes a
  second here too); kept -> shown; buttons ACCEPT (`0x38B50`: at (16, 346),
  width 130), MENU, MAP ((0x94, 0x15A), 0x62), INFO ((0x1F4, 0x6C), 0x7E),
  ENHANCE ((0x1F4, 0xA2), 0x7E), lit under the mouse; the date; the
  player's sign of 32 x 32 (`data/mlogos.dat`, `[0x61BE0]`) at (9, 7); the
  page of words (`0x38C90` in the box (0x18, 0x5A) 0x1D6 x 0xD0, letters
  0x166, lines 16), which gives where the next page begins if it did not
  hold all; the money at y 0x58, the next INFO's cost at 0x8E and the next
  ENHANCE's at 0xC4 if not 0, each centred in 0x7C from 0x1F4; the arrows
  (sprites 0x52 / lit 0x50 at (0x1AC, 0x13C) if not on the first page, 0x51
  / lit 0x4F at (0x1CE, 0x13C) if a next page is known).
- **Input, before the little map is drawn**: Escape -> screen 0, Enter ->
  screen 7, both letting the key go and **making the animations' pace 0**,
  so the way out and the next screen's way in are not seen. The button held
  with the mouse on the little map (x 0x1F4..0x274, y 0xD8..0x158) moves
  its middle by the ENHANCE level + 1 a pass towards the third the mouse is
  in (x under 0x21E / over 0x24A, y under 0x102 / over 0x12E), kept within
  0..127 and 0..95. A click: the arrows by where the mouse is *now* (x
  0x1AC..0x1CA or 0x1CE..0x1EC, y 0x13C..0x152); the rest by where it was
  noted: INFO (x 0x1F4..0x270, y 0x6C..0x9E) if its cost is not 0 and
  *under* the money — the first `|` left in the words made a blank, the
  cost paid, the level up; with no `|` left nothing; ENHANCE (y 0xA2..0xD4)
  the same without words; ACCEPT (x 0x10..0x92, y 0x15A..0x174, narrower
  than the button) -> 7; MENU -> 0; MAP (x 0x94..0xFC, y ..0x172) -> 2.
- **The little map** (`0x11A70`): z = (5 - level) x 2 pixels a tile (10, 8,
  6, 4, 2), 128 / z tiles each way about the middle but not off the map; a
  box of colour 8, then per tile the kind (`[0x60AC0]`, COL01) of the
  lowest piece: 1-4 and 0xD colour 0xF, 5 and 0xE 7, 6-9, 0xB and 0xF 0xA,
  0xA 0, others not drawn; the first 64 people with bit 1 of +0x1C whose
  tile is in view: the first 8 colour 0xC, the others 6 — only with the
  level over the `A` line's index — and all 0xE while bit 2 of the count
  is set; outline colour 0x18. Boxes by `0x423F8` (place and size made
  even, half of each on the page).
- **The words' box** (`0x38C90`): a word (`0x38EA0`: up to blank, line
  feed, backslash, `|`, end) goes to the next line if it would pass the
  box's right; a line beginning under the box's foot ends the page there.
  After a word a blank's width, once. Two line feeds: a line left out; one:
  nothing more than a blank; backslash: next line; tab: made a blank in
  the words and drawn as the blank's sprite.
- **Leaving**: the levels written to the player's record; sample 2,
  `data/mbrieout.dat`, the page kept; returns the screen.
- Checked (`re/dosbrief.py`, mission 1): nine states — as come into, the
  mouse on INFO, INFO bought, ENHANCE bought, the next page, the page
  after with the mouse on the arrow back, back with more bought and the
  mouse on ACCEPT, the little map moved to the right edge, and to the
  bottom — each the same as ours in all 64000 bytes at 98 to 329 of 400
  readings. Escape's main menu: the same page. Come into again: the same
  (levels kept). MAP: the world map the same. After ACCEPT: money 29000,
  levels 2 and 3 in the record, random numbers 0xFFB5: the same.
- Not checked against the original: the other people on the little map (no
  mission tried whose `A` line can be reached), the other languages, Enter,
  backslash and tab in words (unit tests), a day going by here.

## The team's screen (pass 58): 0x1FBC0

Screen 7 of the loop at 0x37600 (`syn-menu::team`, tables in `gear`).

- **Colours.** The ways into the screens (0x377BB, 0x377F4, 0x3782F: after
  MSCRENUP.DAT) set the byte 0x55591; the next screen come into (0x37EF0)
  then sends `data/mselect.pal` (768 bytes at `[0x60AA0]`) to the screen
  whole (0x4C136) and clears it. The animations keep a copy of their own
  (0x60AA8) that their parts of colours change, so what MSELECT.PAL set is
  kept until an animation next brings colours. The team's picture of an
  agent is where it shows: 177 of the 256 differ from what MSCRENUP.DAT
  leaves. (Passes 54 to 57 had the animation's colours; the main menu, the
  map and the briefing use none of the 177 — their screens were compared in
  the window's pixels — so nothing seen was wrong before the team.)
- **An agent** (40 bytes at 0x5E5B9 + 1047·player + 40·r, 18 of them):
  name +0 (0xFF none), health word +1 (below 0: dead), mods word +3, place
  +7 (0 not in the team, else 1 to 4), eight carried things +8: shots word,
  type word. Mods word: bit 0 a woman; legs bits 1–2, arms 3–4, chest 5–6,
  heart 7–8, brain 9–10, eyes 11–12, each a level 0 to 3. The team's four
  places are bytes at 0x60AA4 (indexes of agents; 0, 1, 2, 3 at a new
  game); 0x55592 counts the places whose agent is in the team.
- **The tables** are in the image and static but for the research done: 18
  mods of 0x1EB bytes at 0x55780 (name +0, price dword +1, words +5,
  progress word +8) and 20 things to carry of 0x1F5 bytes at 0x57BF4 (name
  +0, price dword +1, shots less one +5, a shot's price dword +7, range
  +0xB, progress word +0x11). Progress 0x960 is done, 0 can be researched,
  0xFFFF not yet; a new game copies it from 0x5B474 and 0x5B498. Several
  things have prices below nought in the table (gauss gun −50000, uzi −750,
  minigun −10000, laser −35000, flamer −1500…); the buying compares without
  sign, so none can be bought as they stand — what research does to them is
  for the research screen's pass. By type also: 0x5A69A whether it has
  shots, 0x5A712 a shot's price and 0x5A73A a full one's shots as the
  reloading of everything reckons them.
- **Places on the screen** (0x5B5B0, 10 bytes: box, id, key; 0x22E20 walks
  them, mode 1 by the click's place — strictly inside — mode 0 by a key
  held, the last such winning): 0–3 the four places (keys 2–5), 4 TEAM, 5
  MODS, 6 EQUIP (F2–F4), 7 ACCEPT (Enter), 8 MENU (Escape), 0xB–0x12 the
  eight carried things, 0x15 the list (500,106)–(628,344), 0x16 RESEARCH;
  0x17 is the strip (0x14,0x98)–(0x8C,0x9E) under the first two places:
  "for all".
- **A pass** (0x1FD31): the calendar (0x18810), the kept page back, the
  buttons, the date and sign, the four places (number sprite i+1 where the
  agent is in the team, a bar of colour 0xC or 0xA), dashes round the
  picked place, then its agent: name, the picture from the seven parts of
  0x5B55C (by sex; body, arms, legs always, the others when built in) with
  the mods' names beside, six lines of colour 0x58, the eight carried
  things with a bar for their shots (0x22850: shots·24/full wide). Then
  the tab: TEAM (the 18 agents by name, the place's number before those in
  one, "CRYO CHAMBER" underlined — 0x38F50's ninth argument draws a line
  under every letter), MODS and EQUIP (the list of what research is done
  on, 0x22EB0 / 0x22FE0, or a closer look at one, 0x22A10, with CANCEL,
  PURCHASE or SELL, and RELOAD). The weapons' list reads its names' indexes
  out of the mods' records (0x22FE0 takes `b[0x55780 + 0x1EB·n]`): ported
  as it is — the number itself for the first 18; a nineteenth or twentieth
  thing done would be named by a byte that is no name, and ours stops
  there with an error.
  Then the money, the "for all" sprite 0x4D, a held thing at the mouse.
- **Clicks.** Left on the list, TEAM: line (y/2 − 0x3E)/6 + 1; an agent
  alive and in no place takes the picked place (the one there before leaves
  the team). MODS / EQUIP: the thing on the line is looked at closer.
  PURCHASE: 0x23120 (a mod: if the money is there, the agent lives and has
  not that very level; two bits set, the price paid) or 0x23370 (a thing:
  into the first empty of eight, full); with "for all" on, for each place
  whose agent is in the team. A carried thing clicked is looked at with
  SELL (the price back, a quarter of it if not full; the rest move up) and
  RELOAD (if its research is done: (full − shots) · a shot's price).
  Right: on a place, its agent out of the team or into it (the last one
  stays); on a carried thing, picked up and held while the button is
  (0x60B40) — let go over a place whose agent has room it is theirs, else
  back; on the middle button's row of a closer look, everything the agent
  carries reloaded as far as the money goes.
- **Ways out** (0x227F6: sample 2, `data/mselout.dat`, its last picture
  kept): ACCEPT with someone in the team notes year·365 + day at 0x60A9C,
  makes the calendar's count a third and returns screen 10; MENU returns
  0; RESEARCH 11.
- Checked (`re/dosteam.py`, mission 1 of a new game): fifteen states — as
  come into; the mouse on TEAM; the roster with the mouse on a line; that
  agent in place 1; place 3 picked and place 2's agent out; MODS with the
  mouse on a line; a closer look with the mouse on PURCHASE; bought; EQUIP
  and a closer look; two bought; a carried one looked at, the mouse on
  SELL; sold; a mod bought for all; a carried thing held; let go on place 1
  — each the same as ours in all 64000 bytes, at 130 to 347 of 400
  readings and in all eight places of the dashes. After them the 720 bytes
  of the 18 agents, the four places and the money (11750): the same. The
  screen's pixels as come into: the same as ours with MSELECT.PAL (but the
  dashes' place). MENU's main menu: the same page; the team come into
  again: the same. ACCEPT: count 24 → 8, 0x60A9C = 31027 = 85·365 + 2.
  One ACCEPT poked while the original was mid-pass was not taken (the
  pass's end clears the latch): the harness's, not the screen's.
- RELOAD, the keys, a dead agent, eight things carried: pass 74. RESEARCH: pass 61.

## A mission from the screens and back (pass 59)

`syn-mission` (the loop), `syn-menu::menu::ending` (0x37F80),
`syn-game::game` (the turns of the two).

- **The outermost loop** (0x101EC): 0x37600 (the screens; nonzero: out),
  0x237B0 (the mission's counters; speed 7; F1's, F2's and F5's switches
  on; 0x60B06, the passes counted, 0), 0x256F0 (which writes *order 1* for
  the local player), the mission's loop, 0x3B940 (no tune), 0x24FE0; with
  F10 (0x5E2C8) up, 0x246D0 and 0x37F80; and round again.
- **Order 1** (0x25A6F) is the mission's start, carried out by the first
  pass's orders: 0x252B0 (the files; a map number of 0 is made 1; 0x25110),
  0x24C80, 0x2C640. So GAMEnn.DAT is read again here: what the calendar
  drew from the random numbers since the briefing is undone.
- **A pass**: out if F10 is held (0x10214, before anything else); then as
  in earlier passes. The wait for the timer (0x18810) is between the tick
  and the objectives; the page drawn in a pass is shown in the next. The
  colours (0x55378) are sent in the third pass; the screen is black till
  then (0x251FF sends the emptied page as colours).
- **0x105E0's keys**: P (0x5E29D) stops the tune and the sample and stands
  until it has come up, gone down and come up again. Escape, in a pass that
  began undecided, sets outcome bit 3 and ends the mission *without* a look
  at the objectives. In a pass that began decided, Space or Escape: stands
  until both are up, then bit 0 is cleared.
- **F10** goes round 0x246D0 and 0x37F80: nothing is brought home, the
  day's count stays a mission's, and the screens are come into by the byte
  at 0x55590 as it was — 3 in the first mission, so by the title, which the
  key itself ends if still down (0x5537E), and then out of the program
  (0x37890) if it is *still* down. After a mission that byte is 1: the
  debriefing, in the mission's screen mode, which nothing has changed back
  (the port shows it properly).
- **0x37F80**, from the outcome byte. Always: F1's and F2's switches on,
  0x55590 = 1. Bit 3 (left): nothing else. Won: the territory (pass 53),
  pace 10, `mgamewin` with the script 0x5BBB4 — or, with all fifty, the
  same not to be stopped by a key, `mendwin` with 0x5BBD4, a wait
  (0x38254: click, button, key or 0x870 counts of the timer) and bit 4.
  Lost: `mendlose` with 0x5BB94 — or, with no one of the 18 above 0
  health, bit 4, pace 10, **0x23880 at once** (the new game is there before
  the old one's pictures), `mlosegam` with 0x5BBC8. Then pace 5, no tune.
  With bit 4 the screens come to the main menu, not the debriefing.
- **The scripts** (lines of frame, command, value; ended by a frame of
  0xFFFF): lost 0x23 A6 S13, 0x29 S11, 0x53 S4, 0x6C A10 S5, 0x71 S6; won
  1 S7, 6 S8, 15 S9, 0x54 A120; nobody 1 S12, 0x28 S10; the world 1 S3 M2,
  2 A10. (Tune 2, which no mission calls for, is the world's.)
- 0x23880 leaves 0x60B06 as it is (ours made it 0: found by the
  comparison). The switch of the music (0x60B4D) is 0 in the program's
  file: the music is off until the first mission, with nothing to play.
- 0x55590 and 0x55592 are among the ten bytes after the world map that one
  territory's neighbour list reads as a fifty-first territory (pass 35):
  its "owner" is how many are in the team, never the local player's 0.
- **The port's own**: a key tapped quicker than a pass is let come up only
  after a pass's time (`syn-game`; the original, which looks at most keys
  once a pass, loses such a tap). While the options are up the game stands.
- Checked (`re/dosmission.py`, `re/dosup.py`): from the original's team
  screen a shotgun bought for place 1, place 2's agent out, ACCEPT; then
  the mission buffer, the world map, the date and the random numbers copied
  at one moment, eight times a run, and ours run from the title to the same
  tick: every record of every table the same in all eight, over 300 ticks.
  Then the outcome written and Space held:
  **won, lost, everyone dead, left with Escape, the whole world won** —
  after each the 18 agents, the four places and the money (728 bytes) the
  same, and the map, date, counts and random numbers but for the bytes at
  0x55590 and 0x55592. The pictures, ours looked for among the original's
  pages: lost 186 of 191 (with `mscrenup`), won 137 of 139, nobody left 109
  of 113, all in order, and the paces the scripts set (6, 10; 120) at their
  turn. The
  whole world won: 1256 of 1260 (`mgamewin`, `mendwin`, `mscrenup`), the
  paces 10, 120, 10, 5; the order not told, as `mendwin` has pictures that
  come back (told in pass 68, frame by frame).
- **Escape and P pressed in the running original** (after pass 64): Escape
  ends an undecided mission in the pass that sees it, with no question
  (outcome 1 -> 8, the passes stand still): `mscrenup`, the debriefing
  (WITHDREW FROM MISSION, ACCEPT and MENU), Escape there the main menu. No
  way back into the mission; BEGIN MISSION leads to it from its start. P
  stops the passes and P again lets them go on. Ours does the same. In a
  mission of one player nothing else reads Escape (0x2D61A, 0x29D9C, 0x2A1FE
  and 0x2A27D are a network game's).
- Not checked against the original: F10 (read, unit test), mission 50's
  colours, a mission begun by another player's language. (Order 0x17, E, R
  and S: pass 69.)

## The debriefing's screen (pass 60): 0x18FF0

`syn-menu::debrief`, `research`; the counts: `syn-engine::tallies`.

- **What a mission counts** (0 at its start, 0x237B0), only for the local
  player's first four people records, by address:
  - deaths (0x315E0, called as the two dying states end): the attacker one
    of the four; by the first of these kind bits: 0 -> 0x60AF4 civilians;
    1 -> 0x60AFA if the victim is one of the four too (never shown), else
    0x60AF8 enemy agents; 4 -> 0x60AF7 criminals; 2 -> 0x60AF5 police;
    3 -> 0x60AF6 guards. Bytes. 0x60AF9 is cleared and read, never counted.
  - shots 0x60B02: a bullet's (effect 0x1D) and a beam's (0x26) first
    tick. Hits 0x60AFE: a bullet that 0x13870 stopped; *every step* of a
    beam at which 0x12880 hit something. 0x246D0 cuts hits to shots.
  - 0x60AF0 (the value of damage) is summed and never read; its words
    (0x548C4) are never shown.
- **As it is come into**: waits for both mouse buttons to be up; then for
  each of the four places whose agent is in the team with health above 0,
  its eight weapons: one whose research is at 0 or 0xFFFF *and* whose price
  is below 0 is handed in: price turned round, research 0 (can be begun),
  +0x1F4 (what the list calls an unknown thing; a new game's at 0x5B830) 0,
  0x258 on the next empty hour of its chart (+0x13, ten days of 24 words)
  over the hour before; the weapon gone and the rest moved up. Since the
  price is then above 0 a second of the kind is kept. At 0x960 it is done,
  and the thing at +0x1F3 (its number from 0) can be begun if it was at
  0xFFFF. If the number is the going research's (0x55596, *whichever list
  that is of*), the going chart (0x5559D) is used instead and its end is
  0x36190. Then the day's count and 0x60B06 times 4.
- **0x36190**: research told of: its chart copied to the thing's (+0xA of
  the built-in, +0x13 of the carried), a carried thing's price made above
  0; 0x55594 = 2, kind, item, chart 0, 0x55597 = -1, 0x5559B = 0.
- **A new game** (0x23880) makes research, charts and +0x1F4 as at the
  start, and leaves the prices: what was handed in before is for sale in the
  next game of the same program as soon as its research is done.
- **A pass** (0x197A0; no calendar, no wait): the kept page, ACCEPT, MENU,
  the sign, the company's name (record +0x23, at (0x12, 0x52), letters
  0x54) if there is one; all else letters 0x166, names at x 0x12, values at
  0x140: MISSION STATISTICS at 0x64 with lines of colour 0xFC; the status
  at 0x78 (bit 1 completed, else bit 3 withdrew, else bit 2 failed); every
  0xE down from 0x86 the team's number (0x55592), agents gained (0x60AFB),
  the time ("%02d HOURS %d DAYS", 0xFC0 passes to the day, passes x 24 /
  0xFC1 to the hour), enemy agents, criminals, civilians, police, guards,
  persuaded (0x60AFD), hits x 100 / shots with "%" — or NO BULLETS FIRED.
  At 0x120 research come to its end (0x55594 = 1); at 0x138 and 0x144 that
  new weapons were handed in. With the cheat, REPLAY after a mission not
  won.
- **Out** (0x5B808, by the click, else the keys): ACCEPT or Enter -> the
  world map; MENU or Escape -> the main menu; REPLAY or R -> the team, with
  the cheat. The territory's people less 100 for each of the civilians,
  police, guards, criminals; sample 2, `mdeout`, its last picture kept.
- Checked, the counts (`re/dostally.py`): a team made hard to kill sent
  among people of every kind and made to fire, with pistols and with beams:
  each reading at the tick with the same random numbers as ours: 2,173 the
  same in the first scene, none different; 1,211 in the second, one
  different (a reading from the middle of a tick: the shots not yet made).
  Civilians, police, guards, criminals, enemy agents, shots, hits — more
  hits than shots with the beams — all seen; one of the four killed by
  another: not seen (unit test).
- Checked, the screen (`re/dosmission.py won|lost|left screen`): counts
  written into the mission as it ended, a shotgun made an uzi and a pistol
  a flamer. With the mouse in the middle, on ACCEPT and on MENU the page is
  ours in all 64000 bytes, in 28 to 34 of 100 readings (the original never
  waits here, so most catch it drawing). After it: agents, places, money;
  map, date, random numbers; the 20 carried things' prices, research, names
  and charts (9740 bytes): the same. After ACCEPT the territory's people and
  the world map's page: the same, for all three endings.
- Research told of was compared in pass 61. Not checked against the original:
  agents gained and persuaded above 0 on the page, the other languages. (REPLAY
  and a company's name: pass 63.)

## Research (pass 61): 0x35E20, 0x34AD0

`syn-engine::research` (the state, its hours, the tables), `syn-menu::research`
(the screen), `syn-menu::lists` (shared with the team's screen).

- **State**: 0x55594 (0 goes on, 1 come to its end and not noted, 2 none, 3
  not paid), 0x55595 kind (0 none, 1 to build in, 2 to carry), 0x55596 which
  (from 0), 0x55597 dword the step of the funding (-1 none, 0 to 9), 0x5559B
  word what a unit costs, 0x5559D the chart (10 days x 24 words; the next
  empty word is where it goes on), 0x53EE8 the hour last seen. Of the things:
  mods (0x55780, 0x1EB each) +6 unit, +8 progress, +0xA chart, +0x1EA next;
  weapons (0x57BF4, 0x1F5 each) +1 price, +0xD unit, +0x11 progress, +0x13
  chart, +0x1F3 next, +0x1F4 what an unknown one is called.
- **An hour** (0x1890A, in 0x18810 before the count goes on, so in screens
  and missions): the count over a 24th of the length it is called with; a
  new one is noted, and with the state at 0 or 3 0x35E20 is run, its answer
  the state. No kind: 2. No funding: 0. The cost: unit x (1, 2, 4, 6, 10, 15,
  30, 50, 75, 100 at 0x5B95C by step); more than there is: 3. Else it is
  paid, and the next word is the last one's + 10 x (step + 1). At 0x960 the
  thing is done, its next can be begun if it was at 0xFFFF, the chart is
  copied to it: 1. So 24 to 240 hours, and the chart cannot run over. An
  hour of a mission costs and brings what one of the screens' does, in a
  quarter of the passes. A count made a third at ACCEPT, or four times at
  the debriefing, is another hour, and that is worked too.
- **The end noted** (0x36190): by the research screen at any pass, by map,
  briefing and team only in the pass a day went by, by the debriefing as it
  is left (which tells of it). Till then nothing more is worked or paid.
- **The screen**: starts on EQUIP. Left: the things with progress 0 to 99,
  weapons by +0x1F4 (0: the real name; AUTOMATIC, HEAVY, ASSAULT,
  MISCELLANEOUS); one picked shows its least and most cost a day (24 hours of
  1 and of 100 units), RESEARCH, CANCEL. RESEARCH puts the going chart by
  into its thing and takes up the picked one's, funding 0. Middle: name and
  cost a day; the chart, an hour to a point from (0xCC, 0x15E), a tenth of
  the word high, colour 0xFC; from its end a line of 0x58 to height 0x6E as
  many points on as hours are left at this funding. FUNDING+ and - when
  something is worked on and nothing asked. Right: the team's lists and
  closer look (0x22A10) with CANCEL.
- **Table** 0x5B6A0: keypad + and - for the funding, F1 for MODS *and* for
  EQUIP (0x22E20 lets the key go at the first, so MODS), Enter ACCEPT (the
  team), Escape MENU. F1 down as a pass begins is 0x18810's (the samples
  switch, and it stands till the key is up); down during its wait, the
  table's.
- **As it is**: the thing last picked cannot be picked again, nor is its line
  lit, until another is picked or CANCEL is clicked (which makes it number
  0, in no list); number n of the one tab stands for n of the other. The
  byte is never set at the start: 0x1F, off the stack, in six comings of six
  — no thing's number. The left side goes by where the mouse *is*, only
  RESEARCH by where the click was.
- Checked (`re/doslab.py`): 18 states of the page, F1, picked, asked, begun,
  hours on, funded, unpaid, another begun in its stead, done, taken up
  again, no funding: ours in all 64000 bytes in each. With them every byte
  of research (20 + 18 things' prices, progress, names, charts, the state,
  the hour: 18906 bytes) and the money.
- Checked (`re/doslab.py mission 23`): the same bytes with work come to its
  end in the team's screen, noted at midnight; more begun, done in a mission,
  read at eight of its passes (where a reading fell on the very pass an hour
  begins, the hour byte alone was one on: the midnight pass is a tick that
  0x60B06 does not count, so ours is taken a tick early); the debriefing that
  tells of it (28 to 33 of 100 readings), and the map after it (23 of 400,
  at seven of the eight places of its dashes).
- Not checked against the original: a weapon with no
  name of its own handed in (an error here).

## Review after pass 61

Passes 56 to 61 read again, with the original's listings where something was
in doubt, and tried by chance.

- **A crash on the world map** (pass 56): the table of the places the player's
  sign is shown in (0x5B416) has 21 entries, not 20; territories 7, 13 and 14
  use the last, and picking one ended the program. Found by random clicks.
  With it right the three pages are the original's in all 64000 bytes.
- **REPLAY's corners** (pass 60) are 0x94 to 0xF8, not to 0x1F8 (only the
  cheat 0x60B48 shows it).
- `re/tables.py` sets every table copied from MAIN.EXE beside
  the image, to its whole length: 26 tables, the
  corners. All agree now. (The words: `re/words.py`, pass 71.)
- **A thing done taken up again**: possible, if what it costs was being shown
  as it was done. With all 240 hours of its chart full (the least funding)
  0x35E20 reads the word before the end as (day 10, hour 0x18), writes into
  the first mod's chart, and so takes its money every hour for ever. Ours does
  the same but for the write, which nothing reads. (The code said it could
  not happen.)
- **Handing in while research goes on**, compared (`re/doslab.py handin`): work
  on ARMS V2, whose number 4 is the uzi's, and an uzi brought home: the quarter
  goes on the *mod's* going chart, as read; and work on the uzi itself. Prices,
  progress, names, charts, going chart and money the same in both.
- **RESTART GAME over going research**, compared (`re/doslab.py restart`): all
  18906 bytes, agents, map and date the same.
- **The screens' framework**: one `Input` (what the interrupts write) and one
  `Pen` (page, sprites, language, mouse, and the pieces all screens share) for
  all of them; `Menu` has one `Room` for the screen it is in instead of five
  options and five copies of the loop's end. 0x55592 is kept once. The old
  and the new program were given the same random clicks, keys, hours, days and
  missions: 1,960 runs, 377,000 pages and what they left of the game, no
  difference but where the old one crashed.

## Load and save (pass 62): 0x26EF0

| | |
|---|---|
| 0x37AED | the loop, when screen 3 is next: 0x38540 for all ten places, before the screen's animation. The screen does it again as it begins, so this first time changes nothing |
| 0x38540 | (buffer, n): the name of the game saved in place n: `%s/%02.2d.gam` of "c:/synd/save" (0x5B970) opened, 20 bytes read; no file or an empty name: EMPTY (0x54720). Byte 0x13 is made 0 |
| 0x26EF0 | the screen. 0x60B4C = 1 while it is on (letters, below). No calendar, no wait: no time goes by. Ways out: MENU (Escape), LOAD, SAVE, all to the main menu, by MLOSAOUT.DAT with sample 2, then 0x23F10 |
| 0x5B77C | the places to click: ten lines of 24 from y 100, MENU, LOAD (46–146), SAVE (148–248) |
| 0x54C48 + 8n | per place: where typing goes on, whether it does (both words, 0 at the way in and out), a pointer to its 25 bytes for the name. 0x54D92: the place picked, kept from one visit to the next |
| 0x390C0 | a line that is typed into; configure company has two more of them |
| 0x38350 | (n): load. Seven reads in a row into the memory below; nothing is looked at first |
| 0x38420 | (name, n): save. **With more than 30,000 in money a tenth of it goes first** (money × 10, cut to 32 bits, / 100) — from the game that goes on too, and even if no file can be made |
| 0x23F10 | the cheats, looked at whenever this screen or configure company is left |

**A saved game** is a name and the memory as it stands, 28,247 bytes: see
FORMATS.md. Not in it, and so left as they are by a load: the random numbers,
the territory picked and the one the player is in, the hour research last saw,
the passes counted, F1 to F5's switches.

**Typing** (0x390C0). A pass takes one letter from the machine's own keyboard
routine (int 0x16; the game's own passes its interrupts on to it only while
0x60B4C is set) and then looks at the keyboard's last byte. A letter from 0x20
on goes in at the cursor as a capital while there are fewer than 20. Left,
Right, Home, End, Delete, Backspace; Ctrl with Backspace takes all before the
cursor, with Delete all from it on; Enter ends the typing (a click on the line
begins it again). A place that is empty has the word EMPTY to type over.
Whether a key that is both (Ctrl and Backspace is the letter 0x7F as well; a
digit of the number pad is Home, Left ... too) is a letter first or a key first
is chance in the original: 9 times of 12 the 0x7F was left standing in the
name. Ours takes the letter first and knows no 0x7F.

**The cheats**, by the company's name (+0x23) or the player's (+0x11), capitals
or not. All of what a name lets one do is off again when the name is gone; what
it gave stays.

| name | |
|---|---|
| NUK THEM | 0x5539A: every territory can be gone to |
| WATCH THE CLOCK | 0x60B52: a day is 96 passes |
| DO IT AGAIN | 0x60B48: C on the world map gives the picked territory to the player; REPLAY at a debriefing |
| ROB A BANK | 0x60B43 and 100,000,000 in money. With 0x60B43 a new game begins so, with everything found out about |
| TO THE TOP | that, 0x5539A, and everything found out about, with its price |
| COOPER TEAM | the same, and all 18 of the roster agents with every upgrade, two miniguns, a persuadertron, a time bomb, two energy shields and two lasers |

**The players' records** (0x5E49C, 1047 bytes) are now known to the byte: money,
count, day, year, a word 0 (+0xC), who plays it (+0xE: 1 or 2), colour, sign,
two names of 18, +0xB5 first people record, +0xB6 the agent picked, +0xB7 the
mission last begun, +0xB9 and +0xEB what was bought at the briefings, +0x11D
the roster, +0x40B whether 0x15660 ever set the player up; everything else was
0 in every copy.

**A bug of ours it brought up.** 0x15660 writes the computer players' kits into
their *rosters*, and only what the mission says: so the time bomb that mission
7 gives player 1's agents is still theirs in mission 12, which gives none. Ours
made every mission's kits from nothing. The rosters now go from mission to
mission (`Start`, `World::sides`, `Campaign::from_mission`). In the original
the first agent of player 1 after mission 12 is `39 10 00 00 00 00 00 01 0B 00
04 00 C7 00 0C 00`, and in ours.

**Set beside the original** (`re/dossave.py`):

* the screen in 14 states — as come into, the mouse on each button, a place
  picked, typed into, full, cut by Ctrl, ended, come into again — and the main
  menu after it: the same pages, the cursor in both its colours;
* after saving, after an empty place, after MENU, after each of the cheats: all
  28,247 bytes a file would hold, read out of its memory, the same; its files
  and ours the same, name and what is behind the name's end too;
* loaded by both: a file of the original's, one of ours under COOPER TEAM (18
  new names drawn), one with every field made up; after each a new game, the
  file again, and the world map's page;
* a game of ours loaded into the original, missions 7 and 12 played there and
  here to the same tick (every record of the missions the same), given up,
  saved: no byte different.

1,500 made-up games (every field anything the file's check lets by) went
through the map, the briefing, the team's screen and research under random
clicks without a crash. (One was found and mended before: day 65,535.)

What is ours and not the original's: files are looked through before anything
of them is taken (it takes what there is, a short file too); a game that could
not be saved or loaded is told of; the file is written beside its place and
then moved there; the directory is made if it is missing.

## Configure company (pass 63): 0x175C0

`syn-menu::configure`. Screen 1; the last there is for one player.

| | |
|---|---|
| 0x175C0 | the screen. Letters come in (0x60B4C = 1) while it is on. No calendar, no wait for it. **data/mconscr.dat, 64,000 bytes, is read over the kept page**: the way in's last picture is 90 bytes off it. A click noted during the way in is not forgotten, as it is by every other screen. Out always to the main menu, by MCONFOUT.DAT with sample 2, then 0x23F10 (the cheats) |
| 0x18250 | the right side: 0 the menu, 1 colour and logo, 2 the player's name, 3 the company's |
| 0x18670 | the right side's frame (0x118, 0x16)–(0x264, 0x96), colour 0x58. Its part for 1, a frame that is seen to change, is not reached |
| 0x186C0, 0x187A0, 0x186F0 | that frame, any frame, a sign |

**What it keeps** (all on the stack): of colour, sign and both names what is
settled and what is tried. OK, or Enter, settles what is tried; CANCEL goes back
to the menu and *leaves what was tried*, which is there again next time. ACCEPT
(or Enter at the menu) writes the settled into the player's record: colour +0xF,
sign +0x10, the names +0x11 and +0x23, each to its 0 — what was behind that
stays. If the colour is another player's, that one gets the colour the player
had. While a name is typed ACCEPT does nothing. MENU or Escape forgets all.
**Not so in the port since 0.8.0:** ACCEPT settles what is being changed as well, and both buttons count wherever they are drawn. Saved
games turned up without a company in them: colour and logo picked by the arrows and then ACCEPT, without OK, are lost without a word.

**Its places** are compared in the code, not in a table: ACCEPT counts from
0x2E to 0x90 and MENU from 0x1F4 to 0x256, narrower than the buttons drawn; the
arrow for the next sign counts from 0x1B4 but is lit from 0x1B6. Colours go
round 0 to 7, signs 0 to 0x27. Names are 16 letters (0x390C0, as in pass 62). A
name longer than that can only come out of a file; the line then begins as many
letters on as the cursor is past the sixteenth (ported now; pass 62 had it that
this could not be).

**Set beside the original** (`re/dosconf.py`):

* the screen in 27 states (each line lit, arrows both ways round, OK and CANCEL
  under the mouse, names typed, full, cancelled, come back to, ended with Enter,
  ACCEPT while typing, come into again): the same pages;
* after MENU, after ACCEPT (player 3's colour taken, ROB A BANK), after a name
  taken away: all 28,247 bytes a saved game would hold the same;
* `again`: the company called DO IT AGAIN, the first mission left: the
  debriefing with its name and with REPLAY lit, and the team's screen REPLAY
  leads to: the same pages. (Open since pass 60.)
* `words`: this screen in all four forms, load and save and the main menu in
  **French and Italian**: the same pages.

800 made-up games under random clicks and keys: no crash.

**My mistake on the way**: the picture was at first left out, as not in the
game's files; it is there, the search was for the wrong letters. The 90 bytes
showed it in the first comparison.

The other screens in French and Italian: pass 70.

## The pointer and the window (pass 64)

Nothing new of the original's; where the port shows it otherwise, by choice.

* **The pointer** is drawn by the original as part of a pass: on the map, the
  briefing, the team and research about ten times a second (the calendar's
  limiter). `syn-game` now has it as the system's cursor, made of the game's own
  sprite and colours at the picture's scale (`syn-shell/cursor.rs`), and the
  pages without it (`Page::pointer`). "As in 1993" in the options draws it as
  before; the tools and tests always do, so every comparison stands as it was.
* **Between two passes** of those four screens `Menu::look` draws the last pass
  again with only the mouse changed, on copies of the page, the screen and the
  game: what is lit and what is held go with the mouse. A test has it the same
  page as a real pass with the mouse there, and the game, its random numbers and
  the passes after it unchanged. Clicks are still taken by the passes alone.
* **A mission** no longer paints its whole picture for every event of the mouse.
* On the ways from screen to screen the original has no pointer; there it is
  left to be seen. The title and a mission's pictures have none, as before.
* **The window** is filled by default. Settings files from before (no `version`)
  have the old defaults written out in them as if chosen; those two are read as
  today's.
* winit 0.30.13 gives X a cursor's colours without its alpha worked in (Wayland's
  it does): a cursor's pixels are therefore there or not, never half.

## Agents out of sight (pass 65)

**What the original does**: nothing to show them. A building's inside is filled
with tiles numbered 4, and 0x1D803 / 0x1DA38 / 0x1DC1C leave a thing that
stands in one undrawn; anyone behind something has the tiles in front put back
over it (0x43806). The map's tiles are drawn by the view alone (0x48B60,
0x4974E: nothing but the map is read there). What is left of the team is the
marks over their heads (0x1DCB0) and the scanner.

Set beside the running original: mission 1, agents 2 and 3 sent into the
building with the flat roof (tiles 71 to 75, 31 to 32, layer 2), 1 behind it, 4
before it; six shots of `re/dosshot.py`: the roof whole, the four numbers over
it. The map's part (from x = 129) is ours in every pixel in all six, read as
taken. The panels differ, one agent's health bar among it (he had been hurt, as
in pass 44); the rest of that was not followed up.

**What the port adds, by choice** (`syn-engine/cutaway.rs`, "Hidden agents" in
the options; off in the tools, the viewer and every comparison): round an agent
of the team of whom less than half is left to be seen, the map is drawn again
without the layers above the one the agent stands in, those in tiles numbered 4
drawn too, and shown in an ellipse of 96 by 56 pixels with a frayed rim. It opens
in four passes, and shuts when three quarters are to be seen. The lists of
cases go from the top layer down, three a layer, so leaving layers out is
leaving out the beginning of a list: the drawing, the tiles in front and the
finding of the point under the mouse are the original's routines on the rest of
it. A click in an opening is on the floor seen there.

* The mission does not know of it: a test runs one with and one without to the
  same records and random numbers, and has the pictures the same outside the
  openings.
* Whoever else is in the opening is seen too (the scanner shows them anyway).

## The film before the title (pass 66)

MAIN.EXE begins (0x274A0) by putting its own arguments after "intro >nul:" and
running that: INTRO.EXE, a program of its own (45,170 bytes, the same in the data
disk). Its addresses here; code from 0x10000, data from 0x20000.

| Address | |
|---|---|
| 0x101AC | main: `/s`, `/c N` and the card's numbers as MAIN.EXE takes them; MFNT-0, INTRO.XMI with GAMEFM.DLL, ISNDS; mode 0x13; the pace made 5 (0x21130); the film; all shut again (0x105C8, 0x11DCC, 0x111F0) |
| 0x11DE8 | the player: MAIN.EXE's 0x3C558 but for the page (0x216B0 is drawn on and then copied to the screen whole; blocks are read to 0x216B4). Script, picture, show, wait, then a look at 0x2174C |
| 0x2174C | made 1 by any key going down (0x10477) and by the left button (0x108F7): the film ends after the frame it is on, its wait and all |
| 0x105DC | the script, 7 bytes a line (word frame, byte command, dword value) at 0x20ABC, 149 of them and an end no frame comes to |
| 0x10794, 0x1089C | the captions: rows 180 to 189 of the page cleared, then MFNT-0's letters from the left, standing on row 190, a space 4 wide, `-` 2 and `'` 4 rows higher. They go on the page before the frame's picture |
| 0x20ED8 | the captions, 20 of 12 bytes: English, French, Italian; the first is "DUMMY" |

The script's commands: `A` the pace; `E` a bank of samples (ISNDS-n in the last
one's place); `M` a tune, `X` none; `S` a sample, 0 the last one stopped; `T` a
caption, 0 none; `L` the next so many bytes of the file read ahead (0x10A9C) —
the port has the file whole and leaves these 15 out.

`syn-menu/intro.rs` is the film (its player is `film.rs`, which now hands a
script's lines on before it draws, as both programs do), `syn-game/intro.rs` its
sounds, "Intro film" in the options whether it is played at all, which is the
port's.

Set beside the running INTRO.EXE (`re/dosintro.py`: its frame number, page and
colours read from DOSBox some 36,000 times through one showing, against
`syndump intro`): in English 971 of 971 frames caught are the same in every pixel
and colour (the first 26 go by before the program is found in memory). In French 968 of 971;
of the other three (331, 812, 956) no reading was like ours, and as they are the
same in English but for a caption that is right on the frames about them, a
reading in the middle of a drawing is what is left. Italian: pass 70. The
sounds were not heard.

## American Revolt (pass 67)

The data disk has a MAIN.EXE of its own: 553,529 bytes against 518,713, built from the
same source some months on. Its addresses are given as "AR 0x…". Code from 0x10000,
data from 0x60000, the mission's object from 0x90000 (0x80000 there).

**How it was gone through.** The routines of the two programs were paired by what they do
and by who calls them, with addresses taken out: 512 are the same, some 140 changed, about
50 new (the network game's most of them). Every changed one was read; then the jump tables of
all pairs were set beside each other, which is where the barriers below were found.
One program is one engine still: `syn-engine/edition.rs` says which game is on, and where
a routine differs the port asks it, with the AR address in a comment.

What differs in a mission:

| AR | |
|---|---|
| 0x1E9A0, 0x1EC34, 0x1FD96 | **air raid** (weapon type 2, the first game's pistol): five planes, effects 0x35 to 0x47, `airraid.rs`. 0x26BE7 and 0x26D5F: orders 8 and 0x28 call one for 50,000 when that is in hand |
| 0x3CA9A, 0x3C110, 0x35794 | **clone shield** (type 0xD, the access card): whoever holds one has flag 0x4000 and a passer-by's look; 0x333C0, 0x32C70, 0x34F79, 0x350B7: it is not noticed or shot at |
| 0x264A0 | orders: 0x1B, 0x3B put agents down somewhere (E and T together, with the cheat for it) |
| 0x1ED60 | a blast is felt twice as high and again in its second state; its sample at most every eighth pass; fires do not smoke |
| 0x123F0, 0x125C0 | surface type 12 is ordinary floor |
| 0x34C98, 0x3401F | someone whose leader is 0 or down is done with following |
| 0x32C70 | an agent looks about in one pass of four |
| 0x33A59 | in a train, who drives goes by the coupling, not the kind |
| 0x34580, 0x344C0 | a rocket's blast kills whatever the armour; the other hurts more |
| 0x3EF24 | the list of what is under the mouse is put in order by a qsort of the library's, which changes who comes first among equals (`qsort.rs`) |
| 0x1B3A0, 0x1C009 | lines on the panel; planes on the scanner |
| 0x2A550 | a place is committed (0x29530) with 13 bits of its height, not 12 (pass 74) |
| 0x2A6F0 | a new effect or weapon is put on the map (0x296D0) with the edge brought round to the other side and 12 bits of height; the first game takes the place as it is (pass 74) |
| 0x33490, 0x3C1B2, 0x3C087 | whoever shoots keeps the tile aimed at (+0x40), and the shot gets it (+0x16); nothing reads it there. Not ported |
| the start | missions 8 and 26 have tiles put right, pistols become Uzis, whoever was to have type 7 a weapon at random |

Between missions: a main menu of six lines (MULTIPLAYER GAME does nothing here, as there is no
network game), its own prices, research, names and new game (year 85, 250,000, agents
with everything built in), a saved game of 48,843 bytes in C:\SYND\SAVE2 (`FORMATS.md`), a tenth of the
money for saving whatever it is, JOLLY WOLLY for DO IT AGAIN.

**Pointer 0 again.** Three missions stopped somebody of ours who was after nobody (14, 39,
47), and mission 49 a computer player's agent. The original takes the pointer 0 for a record and reads the two
bytes before the first person and most of that person, shifted by two: its x is the
thing before in the tile's list, its y and z that one's x and y, its flags the z. At the height of a street
(0x100) bit 8 is set, so nobody is *down*, and an agent hurt by a fire gives
up looking for who did it. `World::seen_at` reads it so now, for both games. It also reads a
record that has been given up, of which only the type byte is cleared (0x29270). `the_hand_shaken_at_random` has a new
number for this; with both readings turned off it has the old one to the bit. 17 fewer
people stand still at its end.

**A slip that is not ported.** AR 0x27EC4, coming into load and save: the loop that sets
ten words on the stack to 2 takes their number from dx, which nobody has set, so one word
somewhere beyond the stack gets the 2 ten times. In DOSBox that is the page: four pixels at
(64, 145), to be seen. Where it goes is chance. `re/dossave.py` passes over those four.

**Set beside the running original** (the scripts of `re/` with DOSGAME=revolt; the
addresses they are given stay the first game's, `dosmem.py` has the table):

* A new game: all 48,843 bytes, and after each cheat. The main menu, world map, briefing, team, research, load
  and save, configure company, the debriefing and REPLAY: no pixel different in the states
  looked at, and nothing in the saved game after them.
* Missions, played from the team's screen with orders given (`re/dosrevolt.py`). "The same" is
  every record of people, cars, statics, weapons and effects. Copies are taken while the program
  runs, so some are of the middle of a tick; these stand alone between good ones, and each run is the same again to its end.

  | Mission | copies at a tick of ours | the same |
  |---|---|---|
  | 1 | 456 | 442 |
  | 8 | 456 | 453 |
  | 17 | 201 | 184 |
  | 17, two air raids and clone shields | 264 | 245 |
  | 26 | 455 | 452 |
  | 29 | 305 | 291 |
  | 32 | 359 | 359 |
  | 36 | 350 | 260 |
  | 44 | 456 | 445 |
  | 46 | 456 | 449 |
  | 49 | 399 | 399 |
  | 50 | 456 | 429 |

* A game loaded with every territory open, two missions of it begun and left, saved again: the
  states looked at on the way and both programs' files the same.
* By the engine alone, all fifty run 3000 ticks with nobody stopped, neither a person nor a
  computer player's agent.

(The cheat that moves agents, order 0x1B: pass 69. The campaign won and
lost: pass 68.) The network game (over
NetBIOS) is not there.

## The endings, frame by frame (pass 68)

What pass 59 left open in the first game, and all of it in the data disk's: how a mission won or
lost, the whole world won and nobody left are shown, heard, and what they leave.

* **The program.** AR 0x395F0 is 0x37F80: the same films, scripts (0x70B7C on), samples (SOUND-1)
  and tune, the files themselves the same byte for byte. Two things are its own. In a
  network game nothing is won on the map; and the new game that follows nobody left
  (AR 0x24240) **clears the players' records whole** first (0x2595 bytes, AR 0x2427F), so the last mission
  begun (+0xB7) and who had agents in it (+0x421) are 0 again. The first game's 0x23880 leaves both.
  Ours left them in both; found by the comparison, three bytes of the saved game.
* **Samples that repeat.** The sound driver (GAMEDG.DLL 0x10A89, 0x10AB7) plays what stands between a
  voice file's blocks 6 and 7 as many times *more* as block 6 says, and for ever if that is
  0xFFFF. Two samples have it, 7 and 9 of SOUND-1, with 99: the ones of a mission won, 6.7 s long. 9 begins
  on frame 15 and is heard a second time before `mscrenup`'s sample cuts it off. Our mixer played it once, so
  the last two seconds of a win were silent (`syn-shell/audio.rs`). Found in a recording.

Set beside the running originals (`re/dosends.py`): from the main menu into the first mission
offered, the outcome written there (3 or 5; the 50 territories the player's; all 18 agents and
the team dead) while Space is held, ours run to the same tick, Space let go. Then the
animation's name, the frame's number, the page, the colours, the pace, the tune and the timer are read
in one moment, some eight times a frame, and each frame set beside ours of the same name and number.

| | frames | |
|---|---|---|
| won | `mgamewin` 84 | the debriefing after it |
| lost | `mendlose` 136 | the same |
| nobody left | `mlosegam` 65 | the main menu, and a new game |
| the world won | `mgamewin` 84, `mendwin` 1128 | the last picture 30.2 s (0x870 counts), the main menu |

* In both games every frame was caught and is ours in all 64,000 bytes and 256 colours, in the
  same turn, with the paces at the same frames; so are the 36 of `mscrenup`, the way into the next screen,
  that screen and the world map. (A first frame has now and then only a reading from before it was drawn, and
  is there in another run.)
* The game that is left is the same in all bytes of a saved one (28,247 and 48,843), with the same
  random numbers, after each of the four.
* A key on frame 20 (the data disk's): `mgamewin` ends with that frame, in the original and in ours;
  with the world won it plays on, in both.
* **Heard:** DOSBox's own recording, searched for every sample of the bank (`re/dosheard.py`).
  Every sample our script asks for is in it within 35 thousandths of a second of its frame, sample 9's
  second time too, and no other, in all four endings of both games. The tune: none until frame 1 of `mendwin`,
  then 2 until its wait is over (the byte at 0x5BBEC).
* `the_endings_are_the_originals` holds all these frames, paces and cues fast.

Not looked at: a key, a click or the right button ending the last picture's wait (read, and the port does
it), the endings in French and Italian (they have no words).

## The cheats of a mission (pass 69)

Three things the keyboard does in a mission that no manual tells of. All were tried in the running
originals first: they are in the released games.

* **E, R and S together: the team put in again.** 0x2D6A7 (bytes 0x5E296, 0x5E297, 0x5E2A3) gives
  order 0x17, group mode 0x37, in every pass they are down. In the first game nothing else is asked for; AR 0x2ECC0 wants
  the name `JOLLY WOLLY` too (0x60B48). 0x26E94 calls what a mission begins with, 0x24C80(player, 2): of
  each filled place the weapons are given up, health and upgrades are the roster's, the kind word 0x402, flags
  0x109 off, state 0, and new weapons come from the first free records. **It leaves** the place, the vehicle and
  the weapon in hand (+0x44) alone. So a hand can hold a weapon that is no more, or by then is somebody else's.
  The data disk's (AR 0x27C87) also calls AR 0x2DC20 for the local player, 0x2C640 of a mission's
  start: one agent at a time, the first that is there picked and brought into view, no weapon chosen, the panel painted anew. The
  right button's click, what is held, the scanner's scale, the marks and the words stay.
* **A weapon that is no more.** The original never asks whether the record +0x44 points at is in use (0x39FF0,
  0x3A0A0, 0x3A0D0, 0x3A100, 0x1CD10). Ours did in ten places and would have stopped the agent;
  now all read it with `World::weapon_at`. A copy of a running game's free weapon records is read as it is too (`World::new`), as the
  effects' were.
* **C: the mission won** (0x10D77, AR 0x10E00), with the name `DO IT AGAIN`, in the data disk `JOLLY WOLLY`. Looked at after the
  objectives, and only while the mission is not decided: a team that is down has lost first.
* **E and T with a left click: the agent put there** (AR 0x2ECF7, order 0x1B, 0x3B for the group), the
  data disk's alone. AR 0x27CB9 puts the record after the team's four there first and the agent where that then
  is. **A bug of ours:** with nobody in that record, which is how nearly every mission is, nothing was moved at all. Pass 67 had only read
  this one; the first comparison showed it.

Set beside the originals:

| | | |
|---|---|---|
| `doshand.py` (keys e, r, s, t; `NAME.bin.roster`), first game | an agent hurt with a shot left, one dead, one with a freed laser in hand and later firing a freed Uzi, one driving; the keys three times | 157 of 162 passes the same in every record and in the hand |
| the same, data disk | the keys with the third agent picked; E and T twice | the same up to where the other side's team comes in, which a copy does not hold |
| `dosrevolt.py`, data disk | orders 0x17 twice and 0x1B, 0x3B, with a fight on | 108 of 112 and 133 of 138 copies |
| `dosshot.py`, `cmscan.sh`, both games | the screen after the keys, the bars worn low before | all 256,000 pixels |

The copies left over were taken in the middle of a tick (some of the records a step behind, the ones after them the
same again). The view went back from (0x90, 0x26) to (0x66, 0x50), where the mission began. C was tried in
both, with the name and in the first game without.

## French and Italian (pass 70)

* **How the original is told.** Its argument `/cN` (0x276E6: atoi, and 3 or more is made 0) writes 0x5A50D: 0
  English, 1 French, 2 Italian. MAIN.EXE hands its arguments on to INTRO.EXE, which takes the same one. The launcher SYND.EXE asks once and keeps
  the answer in C:\SYND\SYND.INF. 169 places read the byte, 178 in the data disk's; each takes one of three
  pointers side by side, but for the briefing's words, which are a file of their own (0x382E0).
* **Spanish and German** are programs of their own, with one language in each: SMAIN.EXE and SINTRO.EXE, and in GOG's
  copy GMAIN.EXE and GINTRO.EXE. MISS4nn.DAT and MISS3nn.DAT are their briefings. Pass 71.
* **Ours** has it among the options, and it can be changed at any time. What a screen writes on the kept page as
  it is come into (its title, the briefing's words, EMPTY for a place without a saved game) is written anew
  (`Menu::speak`). A mission goes by `Words::language`, which nothing had set until now: missions would have stayed in
  English. A briefing whose file is not there is read in English.
* Of the data disk's briefings 22 are its own in English, 31 in French and 24 in Italian; the others are the first game's files, for
  missions its campaign does not use, or the same mission with the text gone over again.
* `centred` (0x2C280) left out the first letter of words of 18 letters or more. The longest there are have 17
  (UTILISER VEHICULE, whose last is cut off, in the original too).

Set beside the running originals, started with `/c1` and `/c2` (the scripts of `re/` with DOSLANG=1 or 2):

| | states or frames of each language and game | |
|---|---|---|
| world map, briefing, team, research | 7, 7, 15, 18 | every page the same in all 64,000 bytes |
| main menu, configure company in its four forms, load and save | 7 | the same |
| the debriefing | 3, and the map after it (first game); with REPLAY 2, and the team after it (data disk) | the same |
| a mission: under way, done, failed | 3, 4, 4 or 5 | the whole screen the same; the words pass by pass too (`doshand.py`) |
| INTRO.EXE in Italian (`/c2`) | 971 frames caught in 37,171 readings | all the same, colours too |

A few of the missions' shots were taken while the page was being drawn (`cmhow.sh` says which and how).
Not looked at: ACCESS CARD2's French name in the first game, a byte 0xFF of which there is no such weapon to see.

## German and Spanish (pass 71)

* **The programs.** GMAIN.EXE and SMAIN.EXE are MAIN.EXE's source compiled again with one word a phrase in place of
  three. The two have the same code to the byte but for the addresses of data, in either game. Against MAIN.EXE the
  compiler has put registers and places on the stack elsewhere; with those left out some 800 of the first game's functions
  come to the same, and what is left was read: the same things done in another order, functions that `da.py` cut at
  different places, and one difference: `/cN` (0x276E6) makes 1 or more 0, not 3 or more.
  The data is the same byte for byte, all corners and tables with it, but for the words, the names of the briefings
  and of the intro's program, and in GMAIN.EXE of two files (below).
* **The words** are in the same order in all three: 220 phrases and the main menu's 6 in the first game (0x541A4,
  0x54C00; SMAIN 0x520BC, 0x52430; GMAIN 0x52120, 0x52494), 227 and 6 in the data disk (AR 0x6410C, AR 0x64BBC;
  0x61F4C, 0x622DC; 0x61FB4, 0x62344). So a phrase is found by its number and nothing had to be translated or matched by
  its sense. `re/words.py` sets all of the source's beside the programs again: 273, none wrong.
* **What three languages had hidden.** RESEARCH is two phrases: the screen's title (0x54588) and the button (0x545DC),
  the same in English, French and Italian, not in German (FORSCHUNG, FORSCHEN) or Spanish.
* **The data disk's Spanish** was gone over again: 10 phrases are others (TEAM is GRUPO, not EQUIPO, which is now EQUIP),
  and MINI-GUN, a German word in the first game (MINIATURGEWEHR), is MINI-PISTOLA. Its air raid is still called PISTOLA and its
  clone shield TARJ. ACCESO: those two names were not told to the translator. German has no such differences.
* **The letters** beyond the plain ones are code page 437's: Ä 0x8E, Ö 0x99, Ü 0x9A, in the briefings ä ö ü too, which the
  screens' letters have as small ones. The Spanish has no accents anywhere. `language.rs` turns the source's words into these
  codes as it is compiled.
* **The German version is cut.** GMAIN.EXE loads HSPR-1 and GSOUND-0 (AR HSPR-1-D, GSOUND-D) for HSPR-0 and SOUND-0: see
  FORMATS. And its words are others: agents, police and guards are cyborgs (WACHCYBORGS ZERSTÖRT), in the briefings too.
  Ours has the words and not the cuts, by Ryan's decision: the pictures and samples are the same in every language.
* **SINTRO.EXE and GINTRO.EXE** are the same files in both games. The script is INTRO.EXE's (0x20ABC, 1050 bytes the
  same; SINTRO 0x2062C, GINTRO 0x20620), a caption has still twelve bytes in the table, the last eight 0.
* Of the data disk's briefings 21 are its own in German and 21 in Spanish.

Set beside the running GMAIN.EXE, SMAIN.EXE, GINTRO.EXE and SINTRO.EXE in both games (the scripts of `re/` with DOSLANG=3
or 4, which has `dosmem.py` find MAIN.EXE's addresses in them):

| | states or frames of each language and game | |
|---|---|---|
| world map, briefing, team, research | 7, 7, 15, 18 | every page the same in all 64,000 bytes; research and money 0 of 18,910 bytes different |
| main menu, configure company in its four forms, load and save | 7 | the same |
| the debriefing | 3, and the map after it (first game); with REPLAY 2, and the team after it (data disk) | the same |
| a mission: under way, done, failed | 3, 4, 4 or 5 | the whole screen the same but for 4 shots taken while the page was being drawn (the mission left already in a few more) |
| GINTRO.EXE, SINTRO.EXE | 970 and 971 frames caught in 37,129 and 37,278 readings | all the same, colours too |

Not looked at: a mission with people burning or bleeding in German, which is not to be the same.

## The network game (pass 72)

**Two halves.** The first game's MAIN.EXE has a network game nothing in it leads to: its menu (0x29790,
ten maps by the table at 0x5B520) has no caller, a match has no end but everybody's leaving (0x10653 passes
over the look at the objectives), and F9 (0x25610) writes player, seed and turn over the picture. *American
Revolt* finished it, and its rules are ported for both games (`syn-engine/network.rs`). Ten maps, GAME90 to
GAME99, are in the shipped data of both. (0x60B45 is AR 0x762A7: the match's flag.)

| AR | What |
|---|---|
| 0x2AC70, 0x6500E | is there a network: only then is the main menu's fourth line lit and gone to |
| 0x3913E, 0x391C4 | that line: the flag set, and on to the team's screen; from the debriefing's ACCEPT the same |
| 0x20913, 0x28E38 | the network game's company (money 100,000, eight agents, research: AR 0x75D84, 0x6CB40, 0x6A6CC, 0x6A4E0) changes places with the player's, and back when a mission is begun alone. Not so after RESTART GAME (0x652E4 = 2), which looks like a slip: ours has it always |
| 0x2A800 | the list of maps and the number of players, 2 to 8 |
| 0x264EF | order 1: 0x25510 for each player, the colours their numbers (0x26567), the records of players there are none of marked gone; the palette always HPAL01 (0x25A7F); no computer players (0x25A53) |
| 0x25566, 0x256A8 | an agent put in goes to a quarter, by its place, of the tile that the player's **fifth** record is on; a place nobody fills keeps its record, as state 0x1A of no kind (0x25820) |
| 0x26150 | a pass: 0x2AC40 (the orders sent and waited for, NetBIOS 0x94 and 0x95), then a white flash if the count at +0x13 of somebody's order record is not one's own, then all orders |
| 0x26648 | order 2 of another: its four get out, are down and out, no longer of the team, and gather on the first one's tile |
| 0x1068D, 0x106B3 | Escape is order 2, at once. Four down: lost (0x104A0), and out when the tune is over. **One enemy agent killed: won** (0x10530), which goes on until Space |
| 0x25014, 0x25050 | who leaves undecided has won; 10,000 for every agent killed; then as after any mission. Nothing on the map changes (0x396A9) |
| 0x3C920, 0x1C27D | the scanner (type 0xA) runs down in hand, one a tick, and fills by one every fourth; while it has any and is in hand the others' people are on the scanner, each in its player's colour (0x703E8), and a ring tells what is left (0x1C937). Without: only one's own |
| 0x18977 | the date and research go on, the map does not |
| 0x2D83B, 0x2DA77 | the words: GAME ACTIVE; AGENT KILLED once won |
| 0x26ED0, order +0x15 | a group's air raid is paid from the money the order says the player had |

**Set beside the running original** (`re/dosnetwork.py`). DOSBox has no NetBIOS; the program is told
in memory that there is one, goes its own way by MULTIPLAYER GAME, team, list of maps and start, and is told as the
mission begins that nobody is on the line. The other players' orders are written into their
records, where the driver would put them. So every rule of a match is seen, but not the sending.

* Level 1, two players, nobody told anything: of 277 copies at a tick of ours 270 are the same in every
  record; the others stand alone (they were taken in the middle of a tick).
* Level 10, five players: one walks to the first and they shoot it out, scanners in hand, two leave on the way.
  The first loses all four; the original's outcome is 4 (lost) and it goes to the debriefing by itself. 460 of 479 the same.
* The first comparison had 8 people wrong in all 277: the fifth record, above, was taken for the first.

The scanner's picture, the debriefing's money, the raid of another player, eight at once: pass 74. In the first
game's missions there is nothing to compare with.

**What is not the original's** (`syn-net`; the head of its `lib.rs` says how it goes): TCP/IP and one player's machine as the hub;
a turn every 7 counts of the timer, whoever has been heard from (the original waits for all, and has no other
pace: 0x187A5 skips the limiter); a player's orders are carried out when the hub's turn has come, so some tenths of a second
after the hand made them on a slow line; a digest of the mission after every turn, and whoever's differs plays the turns again
from the first; a minute to come back; the cheats' orders refused. (What the hand makes of its orders being late: "The hand, with the others far
away", below.)

## The campaign played together (pass 73)

Nothing of this is the original's, so there is nothing to compare it with. What can be held to is the
mission: it is the campaign's own, begun as ever (0x24C80 and the rest), with its computer players (0x15B10),
objectives (0x105E0) and calendar (0x18810), and the one team of player 0. New is only whose hand each of
the four is in and which one each player has selected (`syn-engine::together`).

* **An order** goes through 0x25A10 with the giver's own selection, and the group is the giver's own agents.
  The computer players select theirs by order 6 through the same routine: it must not end up in the
  players' list (it did at first).
* **The hand** (0x2C880) takes a place whose agent is another's as one that nobody fills: no box lit, no key, no level bar.
  On the map such an agent is somebody to follow.
* **The end.** Order 2, the original's for leaving, is sent as any other. Undecided, player 0's ends the mission for
  all; decided, it is over when all have given it. A lost one runs 0x240 counts, the original's rule
  without music: the tune would end at another pass on every machine.
* **The clock** an end goes by is made of the passes, 7 a pass. The day (0x18810) goes by in the same place as ever, and the money of
  *American Revolt*'s raids is the calendar's: the order's own (+0x15) is some passes old by the time it
  is carried out.
* **What goes to the others** is a saved game and 35 bytes more (`syn-menu::parcel`). Not in a saved game, and
  found by the test: the hour research was last at (0x53EE8).

**Checked.** With one player it is the mission played alone, in the hash of all records, the calendar, the
objectives and the tallies after every pass: all fifty missions of both games, over a midnight, with orders. With two to
four players, chance at the mouse and late lines: every digest the same. `SYNDICATE_LONG=1` goes through all
of them, else every sixth.

## What was left to compare (pass 74)

The things earlier passes had listed as not set beside the original, and then every mission of both games. Four mistakes
of ours came up.

**Above the top of the map.** The lookup of a tile (0x12150 and wherever else it stands) has no look at the layer: it is the
column's pointer, plus z / 128. 0x235D0 had been read (pass 31: a read above the twelfth tile lands in the column stored behind)
but ours answered *air* there. A fire at 3212, the wall of a burning column of rockets' marks, went out at once by
state 7's look below itself; in the original there was a tile, of another place, and it burned its forty
ticks. `Map` keeps the file's own columns now, and `Map::read` answers as far as they go. What lies past the file's end is
memory and still counted as unanswerable. Both games.

**Two routines of the data disk.** AR 0x2A550 and AR 0x2A6F0, in the table of pass 67 now. The survey made then had missed them:
0x296D0 had been paired with another routine, and the comparison with the operands taken out did not show a mask of 0x0F against
0x1F on a word of the stack. It was gone through again two ways: every pair of routines by who calls it (653 pairs, 596 with callers
that vote; nine pairs were wrong and 17 of the game's own missing), and then all numbers of a pair against each other (86 pairs
with one that only one of the two has). All 86 are either in these notes, or the network's screens and records, or read now. Nothing else
in a mission came of it.

**Players without agents.** 0x15693 looks for the computer player's first agent from record 8k on, without an end. Mission 21 of the first game
has six players and agents for four: the search goes on past the 256 people, over cars and statics as if they were people,
to place 289, whose low byte (33) is what is kept. So the passers-by 33 to 35 are agents of both players 4 and 5, and one
static has bit 12 in its health. **Ported** (`Mission::past_people`, `start.rs`); no other mission of either game has it.

**A shot nobody made.** The bullets of an air raid have the maker 0, and 0x13870 asks all the same whose side that is: it reads
the kind and the leader two bytes before the first person's record, which are that one's heading and pitch (+0x1A) and +0x1E, how near it had come when it met
a wall. So the planes' bullets pass by guards and police while bit 2 or 3 is in the first agent's heading, and by
everybody without a leader once that agent has had to go round something. Ours took 0 for both. **Ported** (`hit.rs`,
`maker_fields`), for 0x12880 as well, where fires do the same. *American Revolt*'s missions 14 and 32 parted
from the original at it, 236 and 195 ticks in.

| Compared | how | |
|---|---|---|
| RELOAD and the rest of the team's screen | `re/dosreload.py`: one thing, an empty one, no money, too little, not researched, everything, sold short, eight carried and a ninth, let go with no room, the keys, dead agents | all the same: page, agents, places, money |
| the police | missions 9 and 33: weapon drawn, put away, drawn, walked about with | 111 of 111 and 201 of 201 copies |
| the network's scanner | `re/dosnetwork.py scanner`: every charge from 19 to 0, five players' people about | 20 of 20, all 16,384 pixels |
| what a match leaves | `re/dosnetwork.py end`: won with three killed (30,000), left undecided with none, lost with none | the money and the 720 bytes of agents |
| eight players | level 10, with four air raids of other players, a shield, one leaving | 454 of 470 copies, 16 of the middle of a tick |
| a long match | level 10, five players, 2106 copies | 2015, 91 of the middle of a tick |

**Copies of the middle of a tick.** Until now "they stand alone between good ones" had to do. `dosdiff.py` is given ours
of the tick before as well: such a copy has the tick's last random number, and every record in it is as ours after the tick or as ours
before it, but for one at most, the one being worked on. The recordings of pass 67 that are still there were
gone through again with that: nothing is left over in any (missions 1, 36, 50 of the data disk).

**Every mission** (`re/dossweep.py`). A new game's team, armed, goes into each of the hundred, draws, walks up to the three nearest
one after the other and shoots at them; some 265 ticks, less where the team is dead before.

| | missions | copies at a tick of ours | the same in every record | of the middle of a tick |
|---|---|---|---|---|
| *Syndicate* | 50 | 12,984 | 12,662 | 322 |
| *American Revolt* | 50 | 13,016 | 12,344 | 668 |

Four of *American Revolt*'s have more than one record that is neither: one of the moment five planes had been made and not yet moved
(14), three where a guard has just noticed somebody while another person is worked on (36). The copies after them are the same. All hundred
agree to the last copy. `dosrevolt.py` says that now in a line of its own: two that have parted for good have no random number
in common any more, so counting the copies that agree does not show it — 14 and 32 looked well until it was asked.

Not compared: an order given by the hand in the sweep (they are written into the player's record), more than some 270 ticks
of a mission here, and what is not in the records.

## Gone over again (after pass 74)

None of this is about what the original does in a mission; all of it is the port's own parts.

* **A raid called twice on a slow line was paid once.** An order carries the money its player has where it is made (AR 0x26ED0 takes
  the local player's), and in a match it comes some passes later: a second order still said the sum from before the first. The
  lower of the two sums counts now. On a line without delay that is the original's.
* **Who has no agent and is handed one** (co-op: more players than agents, and a partner leaves) could not take it up: the hand looked
  only at whether the selected agent stands and is in the team, not at whose it is.
* **Keys and buttons held when the lobby comes up** stayed down for the game for good: under the lobby nothing was passed on, their
  coming up neither. Now only what goes down is kept from the game.
* **A dialling thread that ends without a word** counted as still dialling, for ever. It is a lost connection now.
* `syn_net::PROTOCOL` is 3. It should have gone up with pass 74, which changed the engine: two builds of one version number would have
  joined and drifted apart. The refusal says so in words of its own where the version's number is the same.
* **Which game a world is of** is said once, where it is made (`World::new`, `Surface::new`); `load_world` and `resume_world` go by the
  directory. It was up to each caller before, and `syndump view`, `over`, `pick` and the viewer had not done it: *American Revolt*'s
  data was run there by *Syndicate*'s rules.
* In one place now: the name of a mission's map (0x2533C, map 0 is map 1, was in the game's own way in only), the two files of a bank,
  the number of a mission's colours, a new game of either program (`NewGame::first_of`), the players' colours (0x703E8).
* `syndump` and the viewer are in files by concern; `syndump` alone prints what each command wants.

The recordings still there were compared again: *American Revolt* 1, 36, 50 and the five of matches (levels 1 and 10; the
longest 2,106 passes), 5,071 copies at a tick of ours, every one the same or of the middle of a tick, as before.

## Before the first release (0.7.0)

The tests had only been run as a release is built. Run as GitHub runs them (overflows checked, nothing optimised away), with the
game's data, they found this, all of it the port's own:

* **Which of the two lists of cases a place on the map goes by** (`NEAR_ROW`, `NEAR_COLUMN`, 0x4A3A7) was told by where the table lies in
  memory. They are constants, and a compiler may put a constant in several places: built without optimising, the map came out as
  garbage. The release built here was right by luck, and another system's need not have been. It is told by a name now
  (`pick::List`).
* **A key tapped just before the machine stood still** for longer than a pass was let come up before any loop had looked at it.
  It stays down now until the loop that is on has (`syn-game`'s `game/held.rs`), but for a key whose coming up is waited for.
* A letter of the clearer font in a box smaller than any the game has could reckon below nothing.
* Two tests of the campaign together changed both missions by hand at the same tick, but not always at the same place in the
  pass; on a slow machine they parted, and the one was put right, as it should be, without the change.

## The Persuadertron, seen (after 0.7.1)

What passes 36 and 46 had from the listing and by unit tests alone, watched in the running original (first mission, the records written
to as `dosorder.sh` does it, the pictures by `dosshot.py`):

* **The sights** with a pistol in hand, the agent walked up to a passer-by from three sides: 24 pictures between 1,672 and 207 off. White
  outside 1,280, red inside, white again with something in the way; the engine's shape and every pixel of the map the same in all.
* **Being won over** (state 0x2C) in the open and in buildings: the shimmer is there, sixteen passes of it, and the pictures are the same.
  Before it the original shows nothing.
* **Who comes for how many followers** (0x302A0): a guard not for 0, 1 or 2 passers-by, but for 3; police not for three guards (6), but for
  four (8). With the brain's level (bits 9-10 of +0x3C) at 1 a guard for 2, at 2 and 3 for one, police at 2 for three and not for two. All as
  `persuade.rs` has it.

`syn_engine::reach` shows the player what those rules come to. It is the port's own.

## The choice of a game (after 0.7.1)

*Syndicate Plus* is started by SYND.EXE, a program in front of the two games. It is a loop over a state (0x212E2) with a routine for
each: the title, the language, the sound card, and at 13 (0x10ECE) and 14 (0x10F74) the choice between *Syndicate* and *American
Revolt*. With SYND.INF there (0x10168) it goes to 13 at once: the language and the sound card are asked for once only.

* 0x10ECE reads SELECT.DAT, brings the picture up and waits for all keys to be up.
* 0x10F74, a pass: the picture copied, and of the game that is not chosen a rectangle looked up in LIGHT.DAT's row 12 (0x11A15; first and last
  dot count): x 85 to 151 for *Syndicate*, 159 to 225 for the other, y 62 to 153 for both. Left (0x4B) and right (0x4D) choose, Enter (0x1C)
  goes on. It begins with *Syndicate* whatever was played last. The mouse does nothing here.
* 15 (0x11072): the picture goes, then `cd syndicat` or `cd datadisk`, the line of SYND.INF, `cd ..` — and the program ends. Who leaves a game is
  back in DOS, not at the choice.
* Escape at any time is 16 (0x110F6): SYND.INF is removed, and out. So after an Escape everything is asked again.
* The picture comes and goes (0x11461) in 33 steps, one a picture of the monitor's: each part of each colour times 0, 2, 4 ... 64 over 64.

`syn_shell::start` has it so, from the player's own files. Compared with the running original, the picture is the same in every dot,
whichever is chosen. The port's own: the five languages under it, the mouse, the game played last lit at first, and two plain boxes for a
copy that has *American Revolt* but not SYND.EXE's files.

## The way to the others (after 0.7.2)

No finding, a change of the port's. *American Revolt*'s MULTIPLAYER GAME leads to the team's screen, and ACCEPT there to where the others are
looked for (AR 0x2A800); the port had it so too, with a line in the options for *Syndicate* and another for the campaign together. Nobody could
tell from that who hosts and who joins. Now the others come first: from the start's screen, or by that line of the main menu, to *Host* or *Join*
(`syn_shell::lobby`), then the lobby, and from there to the team or to the campaign's screens (`syn-game`'s `game/network.rs`, `game/together.rs`).

What is played is the hub's to say (`syn_net::message::Played`, in the lobby since protocol 4): who joins says only which games there are on the
machine, and has the hub's put on. What one had before is put on again afterwards (`Home`), but for the host of a campaign, who goes on
with it alone.

## The others' agents between two missions (after 0.7.3)

The port's own. Whoever plays along with another's campaign has the original's team screen and research on a copy of it. What those screens
do to a campaign (0x23120, 0x23370, 0x2201C's SELL and RELOAD, the roster's line, the thing carried by the mouse, research begun, 0x359E6, and funded, 0x35908)
is in one module now, `syn_menu::deal`, with a word for each (`Deal`); the screens themselves call it, for one player as well.

* **One campaign, its owner's.** `parcel::pack` of it goes to all, and from then on what has changed in it (`syn_net`'s `patch`), whenever it has.
  Protocol 5.
* **What another does** goes to the owner's machine as `Deal`s and is done there by the same routines, one after the other as it comes: with the money
  that is there *then*, with a thing only if that very thing is still in that hand, and only with agents of that player's
  (`syn_engine::together::hands`: as the mission will deal them out). With the money for one of two purchases one is made.
* **Until it is back** the player's own machine shows the campaign as last heard of with what has been done since laid over it
  (`Client::pending`); what the owner would not do is gone again with the next that comes.
* **A thing held by the mouse** is in nobody's hands in the original's records: nothing is changed or sent while there is one.
* The days, the taxes and research's hours go by at the owner's alone.
* **Since 0.8.0** (protocol 6) the map and the briefing are everybody's too: taxes, INFO and ENHANCE (at the price in the mission's words, which the
  owner's machine reads again), and the mission: the last ACCEPT of anybody's. Where one is looking on the map is one's own. The mission is a number in
  the lobby; what ACCEPT does to the campaign (0x1FF6A, `Campaign::set_out_to`) is done by every machine alike as it begins.
* Since then the owner, too, has only the agents that are dealt to that player in hand. The four places are the players' whoever comes along: a third who stays
  at home makes nobody's agent another's (`together::deal`; before, those who came were dealt out anew). A place nobody fills is open to all. A thing can
  be handed to another's agent, as the mouse carries it.
* **Begin** waits until everybody is back in the lobby (`Someone::busy`), from the debriefing as well.
* **The mission somebody has gone to**, out of the lobby and not accepted yet, is in the others' lobby (protocol 8): `Up::Looks` says
  which mission the briefing or the team's screen is of (0 on the map, and back in the lobby; not with one's own agents alone, and the
  research gone to from the team changes nothing), the hub keeps it with `busy` (`Someone::looks`), and the lobby has "looking at
  <place>" in that player's row and, with no mission chosen, "<place> (not accepted yet)" for the mission, if all who look are at the same
  one. Who is out of the lobby too is told in the line over the screens. ACCEPT is what chooses, as before.
* **Its briefing is in the lobby too** (`Game::read_brief`, `lobby::Told`): the mission chosen, or else the one looked at, from this machine's
  own MISSnn.DAT in its own language (`Menu::told`), with the parts INFO has bought in the campaign all have. Nothing more is sent for it.
* **The languages' MISSnn.DAT are not all alike** (0.9.2). Of missions 23, 25 and 26 the French has one part fewer than the others, and the
  prices of the later ones; in *American Revolt* so has the French of 25, the Italian of 13 has no prices at all, and the Italian of 9 a price
  for a part it has not. So with more parts bought than a file has (by a player with another language, or before the language was changed)
  all it has are shown (`brief::disclose`; before, the briefing stopped with an error), and what a player pays for INFO or ENHANCE is right if
  it is the price in any of the languages (`Menu::deal`; before, in the English).

Who walks out of a match that is not decided still has COMPLETED in the debriefing, and the pictures of a mission won: that is the original's
(AR 0x25010).

## The hand, with the others far away (0.9.0)

Reported from a game of two: the agent chosen shows the other one's weapons, and a weapon clicked is not the one taken.

The original carries a hand's order out in the pass it is made in (0x2C880 gives it to 0x25A10 at once; in its network game every machine
waits for every other's, AR 0x26150), and the hand is written for that: the pass after an agent is chosen (order 6, the weapon boxes emptied,
0x2ED20) the boxes are filled from the selected agent's weapons (0x2F7E0), who by then is the new one. Here an order is carried out when its turn
comes back from the hub, a pass later at the best. So the boxes were filled from the *old* agent, and stayed so: a box that is up is not
given another picture. The panel was one agent behind for good; a box shown chosen was one the new agent had nothing in, so the first click on it put
away (0x0B) what was to be taken (7); a weapon clicked before the turn was back was the old agent's, ordered into the new one's hand. The same
with one's own four in a match, and the longer the line the more of it (a level's bar followed the mouse late, too). With one player alone none of
it: there the order is carried out at once, as ever.

* **The hand sees its orders done** (`syn_engine::ahead`). What it has given and has not seen come back is kept, in order. While there is any, the
  hand's pass is run on a copy of the mission in which those orders are carried out (`World::foreseen`; some 65 µs), and the panel is drawn from
  one. Of the copy nothing is kept but what a pass of the hand leaves besides its order: the count of passes, the purse, the words.
* **The mission itself** is what the turns make of it, on every machine the same: the digest knows nothing of any of this. Only who is selected,
  as the screen asks it (`World::mine`: the scanner's middle, the mark, the pointer), is the agent of the last order for it on its way.
* **An order is back** when a turn has one of this player's that is like it; those given before it that have not come are lost (a line broke),
  and so is one that is 64 passes old. The hand has gone by a lost one, so it chooses its agent again (`World::lost_orders`, `Ui::chosen`),
  which makes the panel anew from what there is.
* **A weapon put down** (order 0x0A) leaves who carried it in the rest of the pass the order is carried out in, not in the order itself. So
  when one is on its way the copy is played that rest too (`World::tick`): else the weapon's box stayed to be clicked for as long as the turn
  took, and the weapon was ordered into the hand (7 takes any pointer) of one who no longer had it.
* **What no hub passes on is not sent** (`ahead::fair`, the hub's own list, now the engine's): else a cheat's order would be foreseen that never
  comes.
* `syn-mission/tests/far.rs` plays the hand by the mouse with the hub 1 to 9 turns away, in a match and in the campaign together: the panel, what is
  in whose hand, a level's bar, and that nothing is ordered but what was clicked. Before, it failed with the hub next door.
* In two windows (before and after): agent 1 with a Persuadertron, agent 2 with a shotgun; the boxes are the chosen agent's each time, and the one
  clicked is the one in hand.
* The controller's buttons (`syn-mission::Buttons`) go by the same view (`Mission::arms`).

### Slips of the original's hand, put right

Found by clicking at random (`far.rs`, `whatever_is_clicked…`: agents, weapons, keys, the group's bar, the map, with both buttons, a pass apart
or less; then the panel is held against the mission). With the orders carried out at once, as the original does, the same clicks left the
panel wrong too, so these are the original's. Both were then made in the original (DOSBox, `re/doshand.py rec`, the clicks and keys written in
the pass wanted) and are there:

* **An agent picked, and not selected** (recording `qa`). A key (0x2D65F writes 0x5E124) picks an agent two passes before its box reports it;
  0x2C8D6 then lets a left click that is waiting in that pass undo the choice ("the agent already picked"). In the original after key 2 and a
  click: 0x5E124 = 2, the second box lit (state 3), 0x5E552 = 0, and so it stays until an agent is chosen anew: the first agent goes on
  taking the orders. A click on the agent itself on the map picks the same way; and a key while all go together picks one whose box, lit
  already, never reports. **Here** a box that is the chosen one and has no more to report, of an agent who is not the selected one, is
  chosen again (in `World::hand`, after the group's bar): order 6 follows a pass or two late instead of never.
* **A click taken for another box's** (recording `qd`). A weapon's box that comes up lit, the weapon being in the hand of the agent just
  selected, is marked for two drawings and reports itself in both passes like one that was clicked (0x2F7E0; seen: state 3, mark 2, then 1,
  0x5E11C set). 0x2D610 then goes by whatever panel button was pressed last (0x5E114, 0x5E116). In the original: agent 2 with its pistol in
  hand selected by its key, the right button on its own box as the pistol's box comes up — the pistol is put down (order 0x0A; its box state
  0 from then on). With the left button on another weapon's box in those passes the weapon in hand is put away (0x0B) and the box clicked
  is left lit with nothing taken. **Here** the weapon box that took a click is kept (`Ui::clicked`) until it reports: among several its
  report is the one that counts, and only its report is a click's.
* `Ui::exact` leaves all of these as the original has them, and `syndump resume` (the replay of a recording) sets it: `doshand.py cmp qa` and `qd`
  then go with the original pass for pass, hand and orders (the 0x0A in the same pass), 166 of 174 and 81 of 85 passes the same in every
  record; the others are single passes with records caught half-way by the copy, as in the older recordings, and one with a click a pass
  older. `far.rs` has both slips with `exact` and without.

| recording | what | passes the same |
|---|---|---|
| qa | key 1, key 2 and a left click on an empty weapon box 2 to 8 samples later, seven times | 166 of 174 |
| qd | agent 2 with its pistol in hand: key 1, key 2, the right button on agent 2's box 7 to 9 samples later | 81 of 85 |

* **A key selects two passes late, and eats a click** (recording `qa` again). 0x2D65F only writes 0x5E124; the box lights in the next pass
  and reports in the one after, and order 6 is made then. Until then a click is for the agent before; and the box, lighting, takes
  whatever click is waiting, wherever it was made (0x2E891: in `qa` the click written a pass after key 2 is gone in the pass the box
  lights). A click on one's own agent on the map picks the same way (0x2D791). And the key of an agent who is dead picks it: its box cannot
  light, so none is lit. **Here** (`World::decide`) the key, or the click on the agent, selects in its pass (order 6 at once); a box that
  lights without a click takes none and reports nothing (`Ui::by_click`); the key of one who is dead or not in the team does nothing.
* **A weapon taken while another is put down, and both gone** (recording `qe`: the four agents bought a shotgun each; the right button on
  the first weapon's box, the left on it again 2, 4, 7 and 11 samples later, where the other weapon has moved to). Order 0x0A takes the
  weapon in hand and sets state 0x0A; when the agent has done, what is in its hand goes. Order 7 in between puts the other weapon there. In
  the original the first three agents end with no weapon at all (both boxes state 0 when they are selected again); the fourth, clicked
  after it had done, with the shotgun in hand. The engine does the same (`doshand.py cmp qe`: 146 of 149 passes the same in every record
  and in the hand, orders 0x0A and 7 in the same passes). **Here** the hand orders nothing about weapons while the selected agent is in
  state 0x0A: the click is lost, and made again when the weapon is down. With others `World::may_name` refuses such an order too, whoever's
  hand let it through.

| recording | what | passes the same |
|---|---|---|
| qe | each agent in turn: its pistol put down, and the box clicked again 2 to 11 samples later | 146 of 149 |

**Left as the original's,** and what a player can still meet:

* Two clicks on one weapon's box a pass or two apart take it and put it away again.
* A click made while an agent is being selected by its box (the pass of order 6) is lost.

### What an order may name, with others (protocol 7)

The copy the hand sees is the mission now with the orders on their way carried out in it; when they are carried out for all, a turn or nine
later, the mission is another: an agent who was busy and would not have put its weapon down no longer is, and does. An order made after it
for that weapon (7, into the hand) then named one lying on the ground: the original's 0x25A10 takes whatever pointer there is, and the agent
"held" what it did not carry. Found by the random clicks with the hub nine turns away.

* With others, orders 7 and 0x0A (and 0x27, 0x2A) are for a weapon the agent carries when the order is carried out, or are no order
  (`World::may_name`, in `orders.rs`). Alone nothing changes: there the hand and the order are of one pass, as in the original.
* This is the engine's, so `syn_net::PROTOCOL` is 7: two builds that differ in it do not play together.
* The other way round, an order foreseen as carried out is not (the agent was free and is busy): the boxes, made from the copy, are then not
  the mission's, and a box that is up gets no new picture. With nothing on its way, a panel whose weapon boxes are not what the selected
  agent carries, or whose lit box is not the weapon in hand (`World::panel_is_stale`), for four passes running, has its agent chosen again
  (`Mission`'s `STALE`): the boxes are made anew.
