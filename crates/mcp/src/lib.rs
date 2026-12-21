//! Lets an AI work in the running app, over the Model Context Protocol.
//!
//! The server lives inside the app and only listens to this computer. Programs
//! that can't talk to it directly use the bridge, `terrain-mcp`.

pub mod bridge;
mod calls;
mod connection;
mod http;
mod plants;
mod roads;
mod server;
mod tools;
mod towns;
mod water;

pub use calls::*;
pub use connection::{Connection, support_folder};
pub use plants::*;
pub use roads::*;
pub use server::{App, Reply, Server};
pub use towns::*;
/// How the app sends its replies.
pub use tokio::sync::oneshot;
pub use water::*;
