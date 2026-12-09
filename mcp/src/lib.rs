//! Broidy's MCP server: a design's tools for an agent.
//!
//! An agent makes a design or takes one there is, draws in it, has it
//! checked and looks at its stitches. The server answers the Model
//! Context Protocol's messages, a JSON-RPC message at a time
//! ([`protocol::reply`]): how they come and go is the program's that
//! has it. `broidy-mcp` reads them from its standard input, and keeps
//! each design as an SVG file. A program with designs of its own (an
//! app, with one open on the screen) gives the server those instead:
//! see [`Host`].

mod args;
mod picture;
pub mod protocol;
mod session;
#[cfg(test)]
mod tests;
mod tools;

pub use session::{Host, Listed, Session};
pub use tools::{Offered, offered};
