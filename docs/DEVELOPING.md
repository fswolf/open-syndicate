# Developing Open Syndicate

A Rust reimplementation of Bullfrog's *Syndicate* (1993), running on the original DOS data
files. Formats are derived from the data and verified against it. The game's rules are read
from a disassembly of MAIN.EXE and written anew in Rust, each routine naming the address it
comes from (`RE-NOTES.md`; tools in `../re/`, which also hold the scripts that run the original
in DOSBox and compare its memory with the engine, and `re/tables.py`, which checks the tables
taken over from MAIN.EXE against it, and `re/words.py`, which does the same for every phrase in all
five languages). So this is not a clean-room project. None of
the original's files are included. Paths below are from the repository's root.

## Layout
* `crates/syn-formats` — decoders: RNC, palettes, sprites, tiles, maps, FLC anims, missions (GAMExx), sprite animation (HSTA/HFRA/HELE).
* `crates/syn-engine` — deterministic fixed-tick simulation. One module per concern; `src/lib.rs` begins with the list of them. Unit tests sit beside what they test (`…_tests.rs`, `people/…_tests.rs`), listed with it in `lib.rs`, and share fixtures in `testing.rs`; `tests/real_data.rs` runs the shipped missions. Whoever loads a world names the edition once (`World::new`; `load_world` and `resume_world` go by the DATA directory).
* `crates/syn-music` — the original's music player: its XMIDI sequencer and AdLib driver (DATA/GAMEFM.DLL) ported; what it puts out is the writes to the sound card's chip.
* `crates/syn-menu` — the screens between missions (MAIN.EXE 0x37600): their page, sprites and words, the player of their animations, the loop with its ways in and out, the game carried between them, the main menu, the world map, the briefing, the team's screen, research, configure company, load and save, and the debriefing: the same byte for byte as the original's pages.
* `crates/syn-mission` — a mission as MAIN.EXE's main loop runs it: begun from the team that was accepted, its passes, its keys, its 640 × 400 screen, its ways out. The game and the viewer both run missions through it.
* `crates/syn-net` — a game for several over TCP/IP: the messages (`wire`, `message`), what the host's machine does without a socket or a clock in it (`hub`), the sockets round that (`serve`), asking the router to open the port (`door`), a player's end (`client`). The rules of a match are the engine's (`network`), and so are those of a campaign's mission played with one team (`together`); the hand is shown its own orders as done while they are on their way to all and back (`ahead`: docs/RE-NOTES.md, "The hand, with the others far away"); its loop `syn-mission`'s (`Others`), the lobby `syn-shell`'s (`lobby`), and how they come together `syn-game`'s (`game/network.rs`, `game/party.rs`; the campaign's `game/together.rs`, which keeps it with the others as `syn-menu`'s `parcel` packs it, and does to it what they have done, by `syn-menu`'s `deal`). **Whatever changes what the engine makes of an order, or what is sent, puts `syn_net::PROTOCOL` up.**
* `crates/syn-shell` — what the programs with a window share and the original has none of: sound out, scaling, settings, the options overlay, the lobby's, a question with a yes and a no (`ask`), the screen the program begins with (`start`), and what Discord is told (`discord`: over its own local socket, on a thread of its own; `syn-game`'s `game/doing.rs` has the words). The application's ID at Discord is `APPLICATION` in `discord.rs`; with none there is no switch for it in the options and nothing is told. `OPEN_SYNDICATE_DISCORD=<id>` uses another.
* `crates/syn-game` — the game itself, `open-syndicate`: `cargo run --release -p syn-game`. Title, main menu, the world map (days go by, territories can be picked, the tax set), the briefing (INFO and ENHANCE bought, the little map), the team (agents picked, mods and equipment bought and sold), **and from the team into the mission**; its end is brought home (the roster, the money, the territory, the pictures for won and lost), then the debriefing (what the team shot, hit and killed; captured weapons handed to research) and the map again. In RESEARCH things are picked, begun and funded, and the work goes on by the hour, in missions too. Games are saved and loaded (LOAD AND SAVE GAME: click a line, type a name, SAVE), in files the original reads and writes too: they are in `~/.local/share/open-syndicate/saves`, and one of the original's (`SYND/SAVE/00.GAM` …) can be put there as it is. Saving costs a tenth of the money above 30,000, as it does there. CONFIGURE COMPANY has the player's colour and sign and the two names (OK settles a change, ACCEPT makes all of it yours, MENU forgets it). F12 for the options, F11 for the whole screen; Escape is the game's own way back.
* `crates/libudev-sys` — stands in for the crate of that name (`[patch.crates-io]`), by which `gilrs` finds the controllers on Linux: libudev is opened when it is first wanted instead of being linked, so that neither building nor starting the game needs it.
* `crates/syn-tools` — `syndump`, whose commands `main.rs` lists (no argument prints the list): the files as pictures (`export`), a mission run beside the original's (`mission`), single routines asked a question (`probe`), what lies about the missions (`campaign`), the screens between them (`menu`), the film (`intro`).
* `crates/syn-viewer` — windowed browser for maps, animations and tiles (winit + softbuffer, Wayland/X11).
* `docs/FORMATS.md` — what is verified, what is a lead, and the DOS-match checklist.

## Usage
```sh
export SYNDICATE_DATA=syndicate/SYNDICAT/DATA
cargo test --release                       # validates decoders and engine against the real data
SYNDICATE_REVOLT_DATA=.../DATADISK/DATA cargo test --release   # and those of American Revolt
OPEN_SYNDICATE_WALK=100 OPEN_SYNDICATE_SEED=1 cargo test --release -p syn-game random_walk -- --ignored --nocapture   # two programs at random keys, alone and together, so many seconds
SYNDICATE_REQUIRE_DATA=1 cargo test --release   # same, but fails instead of skipping if the data is not found
cargo run --release --bin syndump -- map   "$SYNDICATE_DATA" MAP06.DAT HPAL02.DAT out/map06.png
cargo run --release --bin syndump -- tiles "$SYNDICATE_DATA" HPAL01.DAT out/tiles.png
cargo run --release --bin syndump -- anim  "$SYNDICATE_DATA" MTITLE.DAT out/mtitle
```
## Playing
```sh
cargo run --release -p syn-game                 # the game: open-syndicate
```
In a mission: left click — go, follow, pick up, get in or out, pick an agent; right click — shoot;
both — panic; the panel and the scanner; the mouse at an edge or the arrow keys move the view; 1–4 an
agent; D blows up; P pauses until it is pressed again; F1 samples, F2 music, F5 the scanner's sound;
F3 / F4 slower / faster (when the key comes up); **Space** or **Escape** ends a mission that is
decided, **Escape** leaves one that is not (`syn-game` asks first, `game/leaving.rs`; the original and
`syn-mission` do not), F10 drops it (the original's way out to DOS; in
`syn-game` only if the options allow it, and they do not at first). F12 the
port's options, F11 the whole screen.
## Viewer
```sh
cargo run --release --bin syn-viewer            # finds ./syndicate/SYNDICAT/DATA or $SYNDICATE_DATA
```
Sound goes out through [cpal](https://crates.io/crates/cpal): on Linux the build needs the ALSA
headers (`sudo dnf install alsa-lib-devel` on Fedora, `libasound2-dev` on Debian/Ubuntu; PipeWire
and PulseAudio are reached through ALSA). `--no-default-features` builds a silent viewer without it.
| Mode (Tab) | Keys |
|---|---|
| Map | **N/B mission** · PgUp/PgDn raw map · P/O palette. *In a mission* (the original's screen): the mouse and the arrow keys are the game's · **Space run/pause** · `.` single pass · **R restart the mission** · `[` `]` game speed · **Enter** continue (ends a mission that is decided) · **Backspace** leave the mission · **C** free camera · **F1** sounds on/off · **F5** the scanner's sound on/off. *With no mission, or the free camera:* arrows or drag to scroll (Shift = fast) · +/- or wheel zoom · Home recentre · G sprites · V markers · L patrol paths |
| Anim | ←/→ file · Space pause · `.` step · `[` `]` speed |
| Tiles | arrows/drag scroll · P/O palette · zoom |

**Esc** (or F10) brings up the **options** in any mode; the window's close button or the
options' Quit ends the program (Esc no longer does). **F11** is fullscreen.

### Options
The programs' own overlay — none of it is the original's, which has its three sound
switches (F1, F2, F5) and nothing else. The game stands still while it is up; the music plays
on so that its loudness can be heard. Mouse, or Tab / arrows / Enter.
* **Audio:** master, music, sound effects, interface sounds (the click of a button and the
  scanner's ring), 0 to 100 each. A new loudness is heard at once: by the click, or for the
  effects by a pistol's shot. (There is no "ambient" slider because the game has no ambient
  sound: every sample is an event's, and they share one voice.)
* **Video:** *Scaling* — stretch (the whole window, the default), fit the window (as big as
  goes with the proportions kept), or whole multiples (every pixel the same size). *Aspect* — 16:10 with square pixels, or 4:3 as a monitor of 1993 showed 640 × 400.
  *Filter* — nearest; sharp (whole pixels, only the ones straddling a border blended: even at
  sizes that are not whole multiples; the default); smooth; Scale2x and Scale3x. *Mouse
  pointer* — smooth: the game's pointer is the system's cursor and goes with the mouse at once;
  or as in 1993: drawn in the picture, on the screens ten times a second (`open-syndicate`
  only; the viewer always draws it in the picture). *Hidden agents* — see-through buildings:
  round an agent who is inside a building or behind something the map is opened, down to the
  floor and the feet of the walls, and can be clicked there; or as in 1993: only the number
  over the agent is seen (`open-syndicate` only). *Fire and blast glow* and *Persuadertron range* — see below (`open-syndicate` only). *Fullscreen.*
* **Game** (`open-syndicate` only): *Language*; *Intro film*;
  *Smooth movement* and *Clearer font* — see below; *F10 quick exit* — off, `Game::key` lets no F10 through to the
  mission or the screens.
* **Controller** (`open-syndicate` only): the pointer's speed, and *Aim help* — see below.
* Which of the two games is played is no option, and nor are the others to play with: they are chosen on a screen before
  either begins (`syn_shell::start`, `syn-game`'s `game/front.rs`), as the original's SYND.EXE has it (RE-NOTES, "The
  choice of a game"). `campaign` in the settings' file is the one played last, lit first the next time.
* The picture is scaled on the processor, shared over its cores: at 3840 × 2160 on two cores
  between 1.5 ms (nearest) and 11 ms (Scale3x) a frame, so there is no GPU presenter.
* Kept in `~/.config/open-syndicate/settings.conf` (`$XDG_CONFIG_HOME` respected;
  `OPEN_SYNDICATE_SETTINGS` names another file) — plain `name = value` lines.
* The overlay's letters are [Inter](https://github.com/rsms/inter) (SIL Open Font License,
  `crates/syn-shell/assets/`), drawn by [fontdue](https://crates.io/crates/fontdue).

### Controllers
`syn-shell`'s `pad` hears them (`gilrs`, with SDL's list of them) and makes all there are one; it leaves alone those
Steam says it reads itself (`SDL_GAMECONTROLLER_IGNORE_DEVICES` and its like). `syn-game`'s `hand` says what a button
is by what is on (`Place`), as keys of the keyboard and buttons of the mouse; `pads` does it, by the same ways as if it
had come from those, and draws the pointer itself while a controller is in hand, since Wayland lets nobody put the
cursor anywhere. What the mouse would have to go to the panel for (`syn-mission`'s `Buttons`: weapons, all or one, the
agent shown) is a click on the panel's own button (`Mission::click_panel`), so nothing is ordered that the original has
no order for, and it goes over the network like any other: once, however long it takes to come back
(`syn-mission/tests/buttons.rs`). On the screens the D-pad goes round `Menu::spots`, which each
screen knows for itself (`syn-menu/tests/spots.rs` clicks every one of them).

*Aim help*: the pointer has 45 hundredths of its speed on anybody or anything not of the team (`World::targets`, the boxes
the original's own test goes by), and goes along with whom it was left on by the stick, as far as they have walked
since; not at the edge, and not when the view has moved.

### Persuadertron range
`syn-engine`'s `reach`: for whoever of the player's has one in hand, the square its effect asks people in
(`effects`, state 0x32: by the eyes' level), and a line round those in it or within two tiles of it, by whether
`World::wins_over` would have them now. Whose a dot of the picture is comes from drawing each thing in an ink of
its own, tiles and openings and all, as `glow` does it, so nobody out of sight is given away. The picture and the
mission are what they were (`syn-mission/tests/reach.rs`); `syn-game` puts the colours over it.

### Smooth movement
The original draws a pass, reckons the next one at once, and then waits for its timer. In that wait
the port draws the way there: every thing slides from where the last picture had it to where the
next will, so what is seen is never behind the original (the view is only known as a pass is drawn,
and gets there in the wait after it). `syn-engine`'s `between` makes such a picture — of a copy of
the things' places, with the routines that draw a pass (`screen`, `pick`, `cutaway`); `syn-mission`'s
`picture_between` adds the panel; `syn-game`'s `game/slide.rs` decides when, and `main.rs` asks at
the monitor's own rate (50 to 240 a second). Nothing of it goes back into the world: the same
missions come of it (`syn-mission/tests/between.rs`, all hundred of them with `SYNDICATE_LONG=1`),
and in a game for several each player has his own switch. `Thing::made` counts how often a record was
taken again, so that a new thing does not slide in from the last one's place. `blocks` keeps the
map's tiles blended and ready, 32 x 16 pixels at a time; a pass is drawn from it too, the same pixel
for pixel.

### Fire and blast glow
`syn-engine`'s `glow`. `World::lamps` lists what gives light: effects by how much of the frame shown
is drawn in flame colours, people and vehicles alight, whoever has just fired. For a lamp's place a
`Pool` is worked out once and kept: every other pixel of the map's picture round it is traced back
to a point of the map and the side it faces (the tile is known from `blocks`, and taken for a box),
and gets light by distance, by that side, and by whether something solid is between. People and
things have the light of where they stand. It comes out as one byte a pixel beside the picture
(`Light`), which `syn-game` colours by (`glow::lit`); the picture itself is what it was. Between two
passes the light goes over from the last one's lamps to the next one's. Some 1.5 ms a picture, and
nothing at all where nothing burns. The mission is not touched: `syn-mission/tests/glow.rs` runs the
same ones with and without.

### Clearer font
`syn-engine`'s `letters` draws a letter as strokes in a box of any size: capitals, numbers and the
accents of code page 437, each as wide and as high as the one it stands for. Signs have the
original's shape, made smoother. For the mission's line of words that makes a second HREQ.DAT
(`letters::panel`). The screens' pages are 320 x 200, too coarse for it: a page's dots are a `Plane`
(`syn-menu`), which keeps beside the original's page the same without its letters and, over that, the
port's own at 640 x 400 (`clear`). Whatever draws on a page writes both, and nothing reads the second
but the window, so the original's page is what it was, byte for byte, and either can be shown at any
time. `Game::dots` is how many dots the picture has, `Game::size` what the mouse goes by.

Missions render every person, car, weapon and object with its real sprite and **run as the game
runs them**: started as in a new game — the original's one new game, which is the same every time (its random numbers start from 0): the same agents, the same world map, the days going by on it — (four agents with a pistol each put in, the computer
players' agents equipped), then one pass of the original's main loop at a time — computer
players, the tick, the look at the objectives — at the original's rate (72 / 7 passes a second
at speed 7), until the mission is over. The title shows the pass, the speed, whether the mission
is open, WON, LOST or LEFT, and each objective with a ✓ once the game counts it met; with
the free camera (C) and the markers (V), rings follow the objectives' targets (magenta open,
green met; white: who your orders go to).

**The team takes orders as in the original** (its own order-making routine is what decides):
left click — walk there, go to a person, pick up a weapon, get into a vehicle (or out of the one
you are in), or select the agent you click; right click with a weapon in hand — shoot (held, for
the weapons that keep firing); both buttons — panic; keys 1–4 select an agent; D blows up (with
the chest upgrade). **The original's panel is drawn** down the left (its 128 by 400 pixels)
as the original draws it, and takes the mouse: the agents' boxes (left: select; in group
mode: back to one), the bar between them (one agent / the group), the three level bars under
each agent (hold the left button), the weapon boxes (left: take in hand, again: put away;
right: put down), the line of words under the agents and the scanner (which takes clicks too).
The pointer is the game's own — arrow, sights (red when the weapon in hand can reach), the hand
over a weapon lying about, which is then named on the line of words and shown in the first
free weapon box.
**A mission is shown as the original's 640 × 400 screen**, drawn by the engine pixel for pixel
(docs/FORMATS.md, passes 47 and 48) and as many times its size as fits the window. **The view
moves as in the original:** push the mouse against an edge or a corner of the picture, or hold
the arrow keys; a right click on the scanner looks there. C switches to the viewer's own free
camera and back. **Sound:** the mission's samples are played (weapons, blasts, the
click of a button, the scanner's ring …), one at a time as in the original, by the original's
own rule of which cuts off which. **Music:** the mission's tunes are played by a port of the original's own music driver — the same writes to the AdLib card's chip, checked against the original's write for write — on an emulation of that chip ([nuked-opl3](https://crates.io/crates/nuked-opl3), LGPL-2.1-or-later); F2 turns it off and on, as in the original. Q presses the group bar from the keyboard (the weapon boxes are clicked; F1, F2 and F5 are the original's sound keys now).
`syndump sim <DATA> GAME05.DAT 300` prints a CSV trace of every person, pass by pass, from the
mission's start in a new game (`snapshot` and `resume` are what the DOS comparison uses).
Marker overlay (V): cyan = player squad, red = enemy agents, white = civilians, blue = police,
orange = guards, purple = criminals, yellow = cars, green = weapons, magenta ring = objective target.
Status is shown in the window title. `syn-viewer --snapshot map|tiles|anim out.ppm` renders headless (`SNAP_W`, `SNAP_H` the window; `SNAP_OPTIONS=audio` or `video` with the options up).
