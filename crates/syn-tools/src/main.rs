//! syndump — inspect and export original Syndicate data, and run the engine
//! beside the running original (`hand`: a mission; `menu`: the screens).

mod campaign;
mod export;
mod hand;
mod intro;
mod menu;
mod mission;
mod probe;

use anyhow::{Context, Result};
use std::{path::Path, str::FromStr};

/// What follows a command's name.
struct Args(Vec<String>);

impl Args {
    fn text(&self, n: usize) -> Result<&str> {
        self.0
            .get(n)
            .map(String::as_str)
            .context("missing argument")
    }

    fn path(&self, n: usize) -> Result<&Path> {
        self.text(n).map(Path::new)
    }

    fn number<T: FromStr>(&self, n: usize) -> Result<T> {
        let text = self.text(n)?;
        text.parse()
            .ok()
            .with_context(|| format!("{text}: not a number that will do"))
    }

    fn rest(&self, n: usize) -> &[String] {
        self.0.get(n..).unwrap_or(&[])
    }
}

struct Command {
    name: &'static str,
    wants: &'static str,
    what: &'static str,
    run: fn(&Args) -> Result<()>,
}

const COMMANDS: &[Command] = &[
    Command {
        name: "rnc-check",
        wants: "<DATA>",
        what: "Unpack every packed file and check its sums.",
        run: |a| export::rnc_check(a.path(0)?),
    },
    Command {
        name: "unpack-all",
        wants: "<DATA> <out>",
        what: "Every file unpacked into a folder.",
        run: |a| export::unpack_all(a.path(0)?, a.path(1)?),
    },
    Command {
        name: "tiles",
        wants: "<DATA> <PAL> <out.png>",
        what: "",
        run: |a| export::tiles(a.path(0)?, a.text(1)?, a.path(2)?),
    },
    Command {
        name: "sprites",
        wants: "<DATA> <BANK e.g. HSPR-0> <PAL> <out.png>",
        what: "",
        run: |a| export::sprites(a.path(0)?, a.text(1)?, a.text(2)?, a.path(3)?),
    },
    Command {
        name: "anim",
        wants: "<DATA> <FILE e.g. MTITLE.DAT> <outdir>",
        what: "A film's pictures.",
        run: |a| export::anim(a.path(0)?, a.text(1)?, a.path(2)?),
    },
    Command {
        name: "map",
        wants: "<DATA> <MAPxx.DAT> <PAL> <out.png>",
        what: "",
        run: |a| export::map(a.path(0)?, a.text(1)?, a.text(2)?, a.path(3)?),
    },
    Command {
        name: "frames",
        wants: "<DATA> <PAL> <first> <count> <out.png>",
        what: "The first frames of that many animations, their sizes and anchors listed.",
        run: |a| {
            export::frames(
                a.path(0)?,
                a.text(1)?,
                a.number(2)?,
                a.number(3)?,
                a.path(4)?,
            )
        },
    },
    Command {
        name: "intro",
        wants: "<DATA> <outdir> [<0 English, 1 French, 2 Italian, 3 German, 4 Spanish>]",
        what: "Every page of the film before the title as <outdir>/<frame>.bin, with its \
               colours, and what is to be heard.",
        run: |a| intro::run(a.path(0)?, a.path(1)?, a.rest(2).first()),
    },
    Command {
        name: "menu",
        wants: "<DATA> <out.bin> <menu|title|back|won|lost|left> [<doing>]...",
        what: "The screens between missions, come into that way; the page and its colours are \
               written at the end. Doing: m X Y (the mouse moved) | d X Y, u (its left button \
               down, up) | rd X Y, ru (its right) | k BYTE (from the keyboard) | t WORDS (typed) \
               | s N (steps) | w (a step in which no time goes by) | p (steps up to a pass's \
               showing) | f FILE N | g (the game's numbers printed) | own T OWNER MOOD | count N \
               | roster FILE | world FILE | mission TICKS FILE | dead | health AGENT N | tally N x 8 \
               | weapon POINTER TYPE | carry AGENT PLACE KIND SHOTS | known THING N | end OUTCOME | research \
               FILE | money N | saves DIR | called COMPANY PLAYER | lang N | record FILE",
        run: |a| menu::run(a.path(0)?, a.path(1)?, a.text(2)?, a.rest(3)),
    },
    Command {
        name: "sim",
        wants: "<DATA> <GAMExx.DAT> <ticks>",
        what: "A new game's mission, traced as CSV.",
        run: |a| mission::sim(a.path(0)?, a.text(1)?, a.number(2)?),
    },
    Command {
        name: "snapshot",
        wants: "<DATA> <GAMExx.DAT> <ticks>",
        what: "Every record after that many ticks of a mission started as in a new game, for \
               re/dosdiff.py.",
        run: |a| mission::snapshot(a.path(0)?, a.text(1)?, a.number(2)?),
    },
    Command {
        name: "resume",
        wants: "<DATA> <buffer.bin> <ticks> [<at tick> <player> <code> <a> <b> <c>]...",
        what: "The same from a copy of the original's mission buffer, giving orders on the way; \
               with <buffer.bin>.world beside it the calendar runs too.",
        run: |a| mission::resume(a.path(0)?, a.path(1)?, a.rest(2)),
    },
    Command {
        name: "follow",
        wants: "<DATA> <GAMExx.DAT> <folder> <ticks> [<after tick> <player> <code> <a> <b> <c>]...",
        what: "A new game's mission beside the copies of the original's mission buffer in a \
               folder: <copy>.ours is what the engine has when its random numbers are the copy's.",
        run: |a| mission::follow(a.path(0)?, a.text(1)?, a.path(2)?, a.number(3)?, a.rest(4)),
    },
    Command {
        name: "view",
        wants: "<DATA> <buffer.bin>",
        what: "The view's routines, a line of stdin each: scroll VX VY MX MY KEYS | set X Y | \
               agent X Y Z | scanner X Y Z.",
        run: |a| probe::view(a.path(0)?, a.path(1)?),
    },
    Command {
        name: "panel",
        wants: "<DATA> <buffer.bin> <hand file> <PAL> <out.png>",
        what: "The panel as the original's screen has it (`hand` tells of the file).",
        run: |a| probe::panel(a.path(0)?, a.path(1)?, a.text(2)?, a.text(3)?, a.path(4)?),
    },
    Command {
        name: "pick",
        wants: "<DATA> <MAPxx.DAT>",
        what: "The point of the map under the mouse, a line of stdin each: VX VY MX MY PIECE.",
        run: |a| probe::pick(a.path(0)?, a.text(1)?),
    },
    Command {
        name: "over",
        wants: "<DATA> <buffer.bin> <VX> <VY> <MX> <MY>",
        what: "Who, which car and which weapon the mouse is on.",
        run: |a| probe::over(a.path(0)?, a.path(1)?, a.rest(2)),
    },
    Command {
        name: "tune",
        wants: "<DATA> [<buffer.bin> <selected agent> <outcome byte>]...",
        what: "The tune 0x10010 chooses for each copy.",
        run: |a| probe::tune(a.path(0)?, a.rest(1)),
    },
    Command {
        name: "music",
        wants: "<DATA> [<steps> <tune>]...",
        what: "The music driver's writes to the card: from a mission's start, each tune called \
               for and served that many 120ths of a second; a line of step, register and value \
               each.",
        run: |a| probe::music(a.path(0)?, a.rest(1)),
    },
    Command {
        name: "saved",
        wants: "<syndicate|revolt> <out>",
        what: "The saved game a new game makes.",
        run: |a| campaign::saved(a.text(0)?, a.path(1)?),
    },
    Command {
        name: "newgame",
        wants: "<DATA> <GAMExx.DAT> <copy.bin>",
        what: "A new game's first mission run from the file alone to the day and count of a copy \
               of the original, taken with <copy.bin>.world beside it, for every count the menus \
               may have left; where the random numbers agree, the world maps are compared.",
        run: |a| campaign::newgame(a.path(0)?, a.text(1)?, a.path(2)?),
    },
    Command {
        name: "debrief",
        wants: "<DATA> <copy.bin> <outcome> <player.bin> <out.bin>",
        what: "The end of a mission: from a copy of the mission buffer with its .world beside it, \
               the outcome byte, and the local player's record (1047 bytes; the data disk's 1069) \
               as it was then: the record as the debriefing leaves it and the 500 bytes of the \
               world map are written to <out.bin>.",
        run: |a| {
            campaign::debrief(
                a.path(0)?,
                a.path(1)?,
                a.text(2)?,
                a.path(3)?,
                a.path(4)?,
            )
        },
    },
];

fn main() -> Result<()> {
    let mut given: Vec<String> = std::env::args().skip(1).collect();
    let name = match given.is_empty() {
        true => String::new(),
        false => given.remove(0),
    };
    match COMMANDS.iter().find(|c| c.name == name) {
        Some(c) => (c.run)(&Args(given)).with_context(|| format!("syndump {name} {}", c.wants)),
        None => {
            eprintln!("usage:");
            for c in COMMANDS {
                eprintln!("\n  syndump {} {}", c.name, c.wants);
                if !c.what.is_empty() {
                    eprintln!("      {}", c.what);
                }
            }
            Ok(())
        }
    }
}
