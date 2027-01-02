<p align="center">
  <img src="docs/open-syndicate-banner.jpg" width="100%" alt="Open Syndicate: the title in burnished gold beside four agents in long coats and red visors, a grey factory city behind them">
</p>

<p align="center">
  <b>Bullfrog's Syndicate (1993)</b>, rebuilt to play on today's computers: Linux, Windows and macOS.<br>
  A new engine written in Rust that runs the original game's own data,<br>
  with a sharp picture at any size, a free mouse and buildings you can see into.
</p>

<p align="center">
  <a href="../../releases/latest"><b>Download</b></a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#see-through-buildings">See-through buildings</a> ·
  <a href="#what-works">What works</a> ·
  <a href="#building-from-source">Build it yourself</a> ·
  <a href="docs/DEVELOPING.md">How it's made</a>
</p>

<p align="center">
  <img src="docs/screenshots/mission.png" width="800" alt="Four agents in a line firing miniguns and a flamethrower along the front of a building">
</p>

> **No game data is included.** You need your own copy of Syndicate. Open Syndicate replaces the
> game's program, not its world: every map, agent, sound and briefing comes from your copy.

> **0.9.2 is an early test release.** The whole game is in, and its rules have been checked at length
> against the original, but few people have played it through yet, and the Windows and macOS builds
> have been compiled but not played. Save often, and please [report what goes wrong](../../issues).

## Why

Syndicate is still one of a kind: four cyborgs in trench coats, a city full of people, and no
rules about what you do to them. Playing it now means DOSBox, a pointer that crawls, and a team
that vanishes the moment it walks indoors. Open Syndicate runs the game natively and aims to play
**exactly like the original**, while fixing the parts that only 1993 can explain.

- **One-to-one with the original.** The rules are ported routine by routine from the DOS program,
  then checked against it running in DOSBox: the same people doing the same things on the same
  tick, and the same picture, pixel for pixel.
- **The whole single-player game.** The world map and its taxes, briefings, your team and its
  mods, research, all fifty missions, winning and losing.
- **Multiplayer over the internet.** Up to eight syndicates on the original's ten multiplayer maps:
  one of you hosts, the others type an address. See [below](#playing-with-others).
- **The campaign with friends.** Two to four of you play its missions with one team, each with agents of
  their own. The original never had this. See [below](#the-campaign-together).
- **American Revolt too.** Have the data disk (*Syndicate Plus* does) and its fifty missions, air
  raids and clone shields are one switch away, with a campaign of their own.
- **Your saves work both ways.** Saved games are the original's format: yours load here, and ones
  made here load in DOS.
- **See-through buildings.** Walk an agent inside or behind something and the roof opens round
  them. See [below](#see-through-buildings).
- **A free mouse.** The pointer moves as fast as your hand. The original redrew it about ten times
  a second between missions.
- **A controller, if you like.** The whole game plays from the sofa or on a Steam Deck. See
  [below](#with-a-controller).
- **Sharp at any size.** Any window or the whole screen, with a choice of scaling, shape and filter.
- **Smoother and clearer.** Movement as fluid as your monitor allows, letters drawn anew at twice the
  detail, and fires and explosions that light up the street. Each can be turned off.
- **The real music.** Bullfrog's AdLib tunes, played by a port of the game's own music driver on an
  emulated sound chip, with separate volumes for music, effects and clicks.
- **1993 on request.** The pointer and the buildings each have an "As in 1993" setting.

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/screenshots/firefight.png" alt="A gunfight in a street of dark red buildings, a police car alongside"><br><sub>A quiet word in the street</sub></td>
    <td width="50%" align="center"><img src="docs/screenshots/inside.png" alt="A building with its roof opened, agents firing inside it"><br><sub>And one indoors</sub></td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/screenshots/world-map.png" alt="The world map in the colours of the syndicates"><br><sub>Fifty territories to take, tax and lose again</sub></td>
    <td width="50%" align="center"><img src="docs/screenshots/briefing.png" alt="A mission briefing"><br><sub>The briefing, with more to know if you pay</sub></td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/screenshots/team.png" alt="The team screen, with a pistol to buy"><br><sub>Four agents, and room for improvement</sub></td>
    <td width="50%" align="center"><img src="docs/screenshots/research.png" alt="The research screen"><br><sub>Research, for bigger guns and better legs</sub></td>
  </tr>
</table>

## Getting started

1. **Download** the package for your system from [Releases](../../releases/latest) and unpack it.
2. **Point it at your game.** Either works:
   - put your copy's folder, named `syndicate`, next to the program;
   - or just run it. If it can't find the game it asks for the folder, and remembers it.
3. **Play.** Pick a game on the start screen, or **Multiplayer** under it, for
   [co-op and versus](#playing-with-others). **F12** opens the options at any time.

The folder it needs is the one called `DATA` with `HSPR-0.DAT`, `HBLK01.DAT` and `GAME01.DAT` in it.
Pointing at any folder up to four levels above is fine. Developed with the *Syndicate Plus* CD and
GOG's copy; if yours isn't found, please [say so](../../issues).

## American Revolt

The data disk has a `DATA` folder of its own (`DATADISK/DATA` in *Syndicate Plus*). Leave it near the
first game's and it's found by itself; if it lies somewhere else, set `SYNDICATE_REVOLT_DATA` to it.

With both there, the game starts as *Syndicate Plus* did: pick one of the two on a split screen, with
the arrow keys and **Enter** or a click. Multiplayer and the language are on the same screen. To change over, close the
game and start it again; each has saved games of its own.

<p align="center">
  <img src="docs/screenshots/start.png" width="800" alt="The start screen: Syndicate lit on the left, American Revolt dark on the right, Multiplayer and five languages below">
</p>

It's meant for people who have finished the first game, and it's as hard as they say: you begin with
agents fully built and nearly everything researched, and you'll want it. Two things are new, both to
be researched first:

- **Air raid:** take it in hand and right click where you want it. That costs 50,000 a time, and you
  have about fifteen seconds to be somewhere else.
- **Clone shield:** while it's in hand and lasts, the agent looks like a passer-by, and nobody shoots
  at it.

<p align="center">
  <img src="docs/screenshots/revolt.png" width="800" alt="The first mission of American Revolt: four agents between a great hall and a road with burning tanks on it">
</p>


## Playing with others

The original could only be played over an office network of its day, and only against each other. Here one of
you hosts and everybody else connects to them over TCP/IP, across the internet or at home, on Linux, Windows
and macOS together. There's no account and no server in between.

<p align="center">
  <img src="docs/screenshots/multiplayer-host.png" width="800" alt="Hosting a game: Syndicate or American Revolt, a co-op campaign or versus">
</p>

1. Everybody presses **Multiplayer** on the start screen.
2. One of you takes **Host a game**, picks *Syndicate* or *American Revolt*, and either
   [**Co-op campaign**](#co-op-campaign) or [**Versus**](#versus). Both games have both.
3. The host's lobby shows an address: send it to the others.
4. The others take **Join a game** and type or paste it. They get the game and the mode the host has picked.
5. The lobby says whose game it is, what is played, and what to do next.

*American Revolt*'s own main menu has a line for it, too. From there you host with the campaign you're in.

Everybody needs their own copy of the game that is played, and the same version of Open Syndicate. A slow player doesn't hold up the rest. If your connection drops you have a minute to
get back in, and your place is kept.

As the host, your router is asked to let them in (UPnP); if it won't be
asked, forward **TCP port 19930** to your computer on the router's own page. It's your home's address on the
internet, so give it to people you know. The port is only open while you host.

### Co-op campaign

Two to four of you play the campaign's own missions with one team, each with agents of their own: two each
for two players, one each for four.

<p align="center">
  <img src="docs/screenshots/co-op.png" width="800" alt="The first mission of American Revolt played by two: a line over the picture says who has which agents">
</p>

1. The host presses **Choose mission** first, and loads a campaign or begins one on the main menu. **Esc** there
   leads back to the lobby.
2. From then on any of you can **Choose mission**: the map, the briefing, the team, and **ACCEPT** makes it the
   next one for everybody. If two of you choose, the last **ACCEPT** counts. While one of you is at a mission's
   briefing or its team, the others' lobby says which one that is, and shows its briefing to read along, with whatever **INFO**
   has been bought.
3. **Your agents** in the lobby is where each of you equips their own: mods, weapons, reloads, or another agent
   from the roster in the place of one of yours. **RESEARCH** is there too. Nobody can touch another player's agents, the
   host included, but you can drag a weapon onto a partner's to hand it over. An agent left at home
   (right click on the place) is anybody's to put back in.
4. The others press **Ready**, and the host's **Begin** takes everybody along. It doesn't begin before everybody
   is back in the lobby.
5. You see each other's agents and their health, but only order your own about. A click on a partner's agent
   follows it, and a right click on its box looks at it.

Money and research are shared: what one of you spends is gone for all, and shows on everybody's screen at once.
It stays the host's campaign: loading and saving are theirs. The others see the same
debriefing and are then back in the lobby. Their own campaigns stay as they were.

- There's no pausing. When the mission is won it goes on until everybody has pressed **Space**.
- **Esc**, once you've said yes, takes you out alone, and your agents go to those who stay. The host's abandons
  the mission for all. It goes on while you're being asked.

### Versus

<p align="center">
  <img src="docs/screenshots/multiplayer.png" width="800" alt="The multiplayer lobby: two players, the map, and the addresses to give out">
</p>

1. **Your team** in the lobby is where you arm your agents; **ACCEPT** there brings you back.
2. The host picks the map. The others press **Ready**, and the host's **Begin** starts it.

It's played by *American Revolt*'s rules, in both games:

- You **win by killing one enemy agent**, and can stay for more: each is worth 10,000 to your multiplayer
  company. It keeps its money, agents and research from match to match while the game runs (*American
  Revolt*'s is also in your saved games). You lose when all four of yours are dead, and dead agents stay
  dead.
- The others aren't on your scanner unless you have a **scanner in hand**, and it runs down while you do.
- No pausing, not even while **Esc** asks whether you want to leave.

If the host leaves the program, the match is over.

**On Linux**, run `./install-desktop.sh` in the unpacked folder to add Open Syndicate to your app
menu (`--remove` takes it out again). **On macOS**, right-click the app and choose Open the first
time (it isn't notarized).

## Controls

| In a mission | |
|---|---|
| **Left click** | go there, follow someone, pick up, get in or out of a vehicle, choose an agent |
| **Right click** | shoot (hold it for guns that keep firing) |
| **Both buttons** | panic: weapons out and every level to the top |
| **Screen edges, arrow keys** | move the view; a right click on the scanner jumps there |
| **1–4** | choose an agent; the bar between the agents' boxes takes all four |
| **Bars under an agent** | hold the left button to set the adrenaline, perception and intelligence |
| **P** | pause, and again to go on |
| **D** | blow the agent up (needs the chest mod) |
| **F1, F2, F5** | sounds, music, the scanner's ping |
| **F3, F4** | slower, faster |
| **Space** | leave a mission that is won or lost |
| **Esc** | abandon the mission. You're asked first, which the original doesn't do; **Esc** again keeps you in it |

| Anywhere | |
|---|---|
| **F11** | the whole screen |
| **F12** | the options |
| **Any key, or a click** | skip the intro film |

On a Mac or a laptop, the F keys may need **Fn**.

### With a controller

Plug it in, whenever you like, and use it: Xbox, PlayStation, Switch and most others. The buttons below go
by the names on an Xbox one. The mouse and the keyboard work beside it, and whichever you touched last has
the pointer.

| In a mission | |
|---|---|
| **Left stick** | the pointer; pushed against the edge of the screen it moves the view |
| **Right stick** | move the view |
| **A** | left click: go there, follow, pick up, get in or out |
| **Right trigger** | shoot (hold it for guns that keep firing) |
| **Both triggers** | panic |
| **D-pad** | agent 1 up, 2 right, 3 down, 4 left |
| **LB, RB** | the weapon before, the weapon after |
| **X** | put the weapon away, or take it out again |
| **Y** | orders to all four, or to one |
| **B** | show the agent you've chosen |
| **Start** | stop, with the options up (with others it goes on); leave a mission that is won or lost |
| **Back** | abandon the mission. You're asked first |

The bars under an agent are set as with the mouse: hold **A** on one and move the stick.

| In the menus | |
|---|---|
| **D-pad** | from one button to the next |
| **Left stick, A** | the pointer, and a click |
| **Right trigger** | right click: hold it to drag a weapon to another agent |
| **B** | back (on the start screen **Back** closes the game) |
| **Y** | **ACCEPT** |
| **Start** | the options |

**Aim help** slows the pointer down over people and things, and keeps it on whoever you left it on as they
walk. That and the pointer's speed are in the options, under **Controller**. Names and addresses still take
a keyboard, or your system's one on the screen.

#### Steam Deck

1. In Desktop Mode, download the Linux package, unpack it, put your `syndicate` folder in it, and start the
   game once to see that it finds everything.
2. Run `./install-desktop.sh`. Open Syndicate is then in the app menu: right click it there and take
   **Add to Steam**.
3. Back in Gaming Mode, open its page, press the controller icon, and pick the template
   **Gamepad with Mouse Trackpad**. (Without that Steam gives you a keyboard's layout.)

The right trackpad is then a mouse, which is the best way to aim, and everything else is as above.
**Steam + X** brings up the keyboard, for naming a saved game. The Deck's screen is exactly twice the
original's 640 × 400, so every pixel is the same size.

## Options

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/screenshots/options-video.png" alt="The options' Video page: scaling, aspect, filter, mouse pointer, hidden agents, the glow of fires, the Persuadertron's range, fullscreen"><br><sub>Video</sub></td>
    <td width="50%" align="center"><img src="docs/screenshots/options-audio.png" alt="The options' Audio page: master volume, music, sound effects, interface sounds"><br><sub>Audio</sub></td>
  </tr>
</table>

- **Scaling:** fill the window, fit it with the proportions kept, or whole multiples only.
- **Aspect:** square pixels, or 4:3 as a monitor of 1993 showed it.
- **Filter:** nearest, sharp, smooth, Scale2x or Scale3x.
- **Mouse pointer** and **Hidden agents:** the modern way, or as in 1993.
- **Fire and blast glow:** flames, explosions and gunfire light the ground, the walls and the people
  round them, and what is behind a wall stays dark. Off, nothing gives light, as in 1993. With the
  heavier guns there is some flashing.
- **Persuadertron range:** with one in hand, dashes on the ground show how far it reaches. People near
  it are outlined: green if they'll join you, orange if you don't have enough followers for them yet.
  Off, you find out as in 1993, by trying.
- **Language** (also on the start screen): English, French, Italian, German or Spanish: the menus, the briefings, the messages
  in a mission and the intro's captions. It changes at once, wherever you are, except for the intro,
  which speaks the new one the next time you start the game. German is the words only: the fire, the
  blood and the screams that were cut from the German version stay in.
- **Intro film:** off, if you've seen it often enough.
- **Smooth movement:** the original draws a mission about ten times a second, so people, cars and the
  view go in small jumps. On, the steps between are drawn too, as often as your monitor shows them.
  Off, you see it as in 1993. The mission itself runs the same either way.
- **Clearer font:** the game's letters drawn anew at twice the detail, in the same style and exactly as
  wide, so no word moves: an N that is an N, and an H that isn't a W. It's on; off, you have the
  original's. Numbers that are part of a background picture (the F1 to F5 of the main menu, the
  graph in research) stay as they are.
- **F10 quick exit:** off, **F10** does nothing. On, it's the original's way out to DOS: it drops the
  mission you're in, or closes the game from the menus, at once and without asking. Nothing is saved.

- **Controller:** the pointer's speed, and aim help. See [above](#with-a-controller).

They're kept in `~/.config/open-syndicate` (`%APPDATA%\open-syndicate` on Windows).

## See-through buildings

In the original, anyone who steps indoors is simply not drawn. All that's left of them is the number
over their head and a dot on the scanner. Here the map opens round an agent you couldn't otherwise
see, down to the floor and the foot of the walls:

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/screenshots/roof-1993.png" alt="A flat roof with the numbers 1, 2 and 3 over it and no agents to be seen"><br><sub>As in 1993</sub></td>
    <td width="50%" align="center"><img src="docs/screenshots/roof-open.png" alt="The same moment with the roof opened: two agents in the room and one behind the wall"><br><sub>The same moment, opened</sub></td>
  </tr>
</table>

You can click the floor you see to walk there. Nothing in the mission changes: it's only a matter of
what is drawn, using the game's own floors and walls. **F12 → Video → Hidden agents** turns it off.

## Saves

**Load and save game** on the main menu has ten slots, in the original's own format. They're kept in
`~/.local/share/open-syndicate/saves` (`%APPDATA%\open-syndicate\saves` on Windows). To bring over a
game from DOS, copy `00.GAM` to `09.GAM` from its `SYND\SAVE` folder into that one.

*American Revolt*'s are in `american-revolt` inside it (`SYND\SAVE2` in DOS).

As in the original, saving costs a tenth of whatever money you have over 30,000
(in *American Revolt*, a tenth whatever you have).

## What works

The whole single-player game, from the title to the last territory, and multiplayer. It's young, though: so far it has
been compared with the original far more than it has been played, so reports are very welcome.

<details>
<summary><b>The full list</b></summary>

| | |
|---|---|
| Title, main menu, world map, briefing, team, research, debriefing, load and save, configure company, and the animations between them | ✅ |
| The world: days, taxes, unrest, the other syndicates taking territory from each other | ✅ |
| All fifty missions with their objectives: assassinate, persuade, protect, evacuate, take a weapon, destroy or take a vehicle, eliminate agents or police | ✅ |
| Every weapon and item: pistols to the Gauss gun, flamethrower, laser, time bomb, scanner, medikit, energy shield, the Persuadertron and its followers | ✅ |
| Mods in all versions, adrenaline, perception and intelligence, panic, self-destruction | ✅ |
| Enemy agents run by the original's own scripts; police, guards and civilians who notice, warn, chase, shoot and run | ✅ |
| Vehicles and trains: traffic, traffic lights, driving, passengers, burning and blowing up | ✅ |
| Doors, gates, things that break, fire, smoke and wind | ✅ |
| The panel, scanner, pointer and messages, as the original draws them | ✅ |
| Multiplayer for two to eight, over the internet or at home | ✅ |
| The campaign's missions together, for two to four | ✅ |
| *American Revolt*: its fifty missions, campaign, air raids, clone shields and saved games | ✅ |
| The intro film, with its captions, sounds and music | ✅ |
| Sounds and music, by the original's rules of what cuts off what | ✅ |
| English, French, Italian, German and Spanish, in the original's own words | ✅ |
| The original's cheats | ✅ |
| Controllers, in all of it | ✅ |

</details>

<details>
<summary><b>Not there yet</b></summary>

- Computer syndicates in a multiplayer match.

</details>

<details>
<summary><b>Where it deliberately differs from the original</b></summary>

- See-through buildings, smooth movement, the glow of fires, the Persuadertron's range, the clearer font, and the pointer and highlights that follow the mouse at
  once. All of them can be turned off.
- The options (F12), and the picture's scaling.
- **ACCEPT** on the company's screen keeps a logo or a name you haven't pressed **OK** on. The original drops it
  without a word.
- Discord, if it's running, shows which mission you're on and how many of you are playing. No names or addresses are
  sent. **F12 → Game → Show in Discord** turns it off.
- **F10**, the original's instant way out, does nothing unless you turn it on.
- Multiplayer goes over TCP/IP and waits for nobody; the original wanted NetBIOS, and stood still for
  whoever was slowest. Playing the campaign together is all new.
- A key tapped very quickly still counts. The original looks at most keys once a pass and can miss
  one.

Everything else aims to match the original. If something plays differently, that's a bug, so please
[report it](../../issues): the mission and a screenshot are usually enough.

</details>

<details>
<summary><b>Cheats (spoilers)</b></summary>

As in the original, they're names: type one as your company's or your own in **Configure company**.

| Name | |
|---|---|
| `ROB A BANK` | money |
| `NUK THEM` | every territory can be played |
| `WATCH THE CLOCK` | time runs fast on the world map |
| `DO IT AGAIN` | a mission you didn't win can be replayed from the debriefing, and **C** wins: the mission you're in, or on the world map the territory you've picked (in *American Revolt* it's `JOLLY WOLLY`) |
| `TO THE TOP` | money, all research, every territory |
| `COOPER TEAM` | the same, and a roster of fully equipped agents |

And in a mission, by keys:

| Keys | |
|---|---|
| **E** + **R** + **S** held together | the whole team as it began: full health, the weapons it brought, the dead alive again. Whatever it picked up since is gone. No name needed in *Syndicate*; *American Revolt* wants `JOLLY WOLLY` |
| **E** + **T** held, and a left click | *American Revolt* with `JOLLY WOLLY`: puts the agent down there |

</details>

## Building from source

You need [Rust](https://rustup.rs) (stable), and on Linux the ALSA headers for sound
(`sudo dnf install alsa-lib-devel` / `sudo apt install libasound2-dev`).

```sh
git clone <this repo> && cd open-syndicate
cargo run --release -p syn-game                     # finds your game as described above
cargo run --release -p syn-game -- ~/Games/syndicate   # or give it the folder
```

Without sound: `cargo run --release -p syn-game --no-default-features`.

**Packages.** Every push to `main` builds the Linux, Windows and macOS packages on GitHub Actions
(download them from the run's page), and pushing a tag like `v0.9.2` publishes them as a release.
To make them on your own Linux machine:

```sh
./build-dist.sh        # dist/linux and dist/windows (Windows cross-compiled with MinGW)
./build-dist-osx.sh    # dist/macos: a universal Open Syndicate.app (needs zig, cargo-zigbuild, an SDK)
```

**Tests.**

```sh
cargo test --workspace                                         # those that need the game skip without it
SYNDICATE_DATA=/path/to/DATA cargo test --release --workspace  # all of them, against your copy
# (and SYNDICATE_REVOLT_DATA=/path/to/DATADISK/DATA for those of American Revolt)
```

### Project layout

```
crates/syn-formats   the game's file formats
crates/syn-engine    a mission's rules: people, vehicles, weapons, the enemy, the calendar
crates/syn-music     the original's music player
crates/syn-menu      the screens between missions
crates/syn-mission   a mission from start to end: the engine, the screen, the keys
crates/syn-shell     the window's side: sound, scaling, options
crates/syn-game      the game you play
crates/syn-viewer    a browser for maps, animations and tiles
crates/syn-tools     syndump, the command-line tool
re                   scripts that run the original in DOSBox and compare it with ours
```

How it was worked out, address by address: [docs/RE-NOTES.md](docs/RE-NOTES.md). The file formats:
[docs/FORMATS.md](docs/FORMATS.md). Everything else for developers:
[docs/DEVELOPING.md](docs/DEVELOPING.md).

## Credits

- Syndicate was made by **Bullfrog Productions** and published by Electronic Arts in 1993. This is an
  unofficial fan project, not affiliated with or endorsed by Electronic Arts.
- The engine is written in Rust from a disassembly of the original program, and some of its tables
  and on-screen words are taken over from it. None of the game's files are included.
- The AdLib chip is emulated by [nuked-opl3](https://crates.io/crates/nuked-opl3), Nuked OPL3 in
  Rust (LGPL).
- The options are set in **Inter** (SIL Open Font License,
  [Inter-LICENSE.txt](crates/syn-shell/assets/Inter-LICENSE.txt)).

## License

[GPL-3.0-or-later](LICENSE).
