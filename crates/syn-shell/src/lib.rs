//! What the port's programs with a window share, none of it the
//! original's: the sound device and its mixing (`audio`, `music`), the
//! game's picture brought to a window of any size (`scale`) and its pointer
//! made the system's (`cursor`), the settings
//! and the overlay they are set in (`settings`, `options`, `text`), and the one
//! where others are found to play with (`lobby`), a question with a yes and a no (`ask`),
//! and the screen on which one of the two games is chosen (`start`).

pub mod ask;
pub mod audio;
pub mod cursor;
pub mod lobby;
pub mod music;
pub mod options;
pub mod scale;
pub mod settings;
pub mod start;
pub mod text;

/// The colour of a window where the game's picture is not.
pub const BG: u32 = 0x10_10_18;
