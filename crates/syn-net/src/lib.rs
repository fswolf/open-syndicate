//! A game for several players over TCP/IP.
//!
//! Every machine runs the whole mission (`syn_engine::network`); what goes
//! between them is what their players order. The original has a NetBIOS session
//! between every two machines and stands still until each has heard from all
//! the others (AR 0x2AC40). Here one player's machine is the *hub*, which every
//! other connects to, by its address:
//!
//! * the hub ends a *turn* every 7 counts of the original's timer, whoever has
//!   been heard from: what orders have come go into it, with their players,
//!   and it is sent to all. Nobody waits for anybody but the hub;
//! * a turn is played when it has come. A machine that is behind plays faster
//!   until it is not. Its own orders a hand sees as done meanwhile
//!   (`syn_engine::ahead`);
//! * with every turn played a machine tells the hub a number made of all its
//!   mission is made of. Whoever's differs from the others' is told to play the
//!   mission again from its start, which takes seconds: the turns are kept;
//! * who loses the connection has a minute to come back and is sent the turns
//!   missed. After that, or by leaving, the player's agents are gone from the
//!   mission (or another's, if they are playing together).
//!
//! A match is between companies; or all play a mission of the hub's own player's campaign
//! together (`syn_engine::together`, `message::Played::together`). That campaign, as it stands,
//! is with everybody all the time, as so many bytes: only the game knows what is in them. Its
//! owner's machine sends what changes in it. What another player does with it between two
//! missions goes to that machine, is done there, and is in what comes from it next: until then
//! it is that player's machine that adds it to what it shows (`client::Client::pending`).
//!
//! Which of the two games, and whether it is a match or a campaign, is the choice of the hub's
//! own player. Who joins says what copies there are on the machine and is told what is played.
//!
//! The hub's own player is a client like all others, over the machine's own
//! address, so there is one way through all of this.
//!
//! * `wire`, `message`: how things are put into bytes; `patch`: what of many has changed;
//! * `hub`: what the hub does, without a socket or a clock in it;
//! * `serve`: the sockets around the hub; `door`: the router before it;
//! * `client`: a player's end.

pub mod address;
pub mod client;
pub mod door;
pub mod hub;
pub mod message;
mod patch;
pub mod serve;
mod wire;

/// Goes up with anything that makes two builds not play together: what is
/// sent, or what the engine makes of an order.
pub const PROTOCOL: u16 = 7;

/// The port when none is named.
pub const PORT: u16 = 19930;

/// How long a turn is: 7 counts of a timer of 1193182 / 16384 a second.
pub const TURN: std::time::Duration = std::time::Duration::from_nanos(96_119_452);
