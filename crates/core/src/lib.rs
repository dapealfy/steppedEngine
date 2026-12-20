//! The scene and the commands that change it. No window, no interface.
//!
//! Axes: X east, Y up, Z south, right-handed. Lengths are metres.

mod command;
mod scene;

pub use command::{Command, CommandError, Document};
pub use scene::{Scene, Sun};
