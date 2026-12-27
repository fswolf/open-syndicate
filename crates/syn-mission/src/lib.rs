//! A mission as MAIN.EXE runs one: the start (order 1: 0x252B0, 0x25110,
//! 0x24C80, 0x2C640), the main loop (0x10203 to 0x102E3) with its keys,
//! its drawing of the 640 x 400 screen, and the ways out of it.
//!
//! The simulation, the hand, the panel and the drawing are `syn-engine`'s;
//! here they are put in the loop's order. Whoever has a window (the game,
//! the viewer) gives the mouse, the keys and the timer, and takes the
//! picture and the sounds.
//!
//! A pass, in the original's order:
//! 1. out if the mission no longer runs or F10 is held (0x10214);
//! 2. from the second pass the hand (0x2C880) and its order; the computer
//!    players; the tick; a click's life (0x27DB0); from the fourth the
//!    samples (0x388F0); the tune (0x10010);
//! 3. 0x18810: F1 to F5, the wait for the timer, the calendar;
//! 4. 0x105E0: the pause key, Escape, the look at the objectives, and once
//!    the mission is decided Space or Escape;
//! 5. the last pass's picture shown, this one's drawn.
//!
//! Where the original stands in a loop of its own until a key or the timer
//! lets it on, `Mission::step` returns and is called again.
//!
//! In a network game a pass is a turn, with everybody's orders (`Others`).

mod buttons;
mod files;
mod run;

pub use buttons::{Buttons, Wish};
pub use files::Files;
pub use run::{Mission, On, Others, Out, Quiet, Sound, Step, GAME};
