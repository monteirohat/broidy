//! Broidy's MCP server: a design's tools for an agent.
//!
//! It speaks the Model Context Protocol over its standard input and
//! output, a JSON-RPC message to a line, and says what goes wrong on its
//! standard error. An agent opens a design or makes one, draws in it,
//! has it checked, looks at its stitches and has the machine's file
//! written. The design is kept as an SVG: each change is written to
//! that file at once.

mod args;
mod picture;
mod protocol;
mod session;
#[cfg(test)]
mod tests;
mod tools;

const HELP: &str = "\
broidy-mcp: Broidy's embroidery tools for an agent

It speaks the Model Context Protocol on its standard input and output:
an agent's program starts it and talks to it. With Claude Code:

    claude mcp add broidy -- /path/to/broidy-mcp

Options:
    -V, --version    the engine's version
    -h, --help       this
";

fn main() {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("-V" | "--version") => {
            println!("broidy-mcp {}", broidy_engine::VERSION);
            return;
        }
        Some("-h" | "--help") => {
            print!("{HELP}");
            return;
        }
        Some(other) => {
            eprintln!("broidy-mcp: {other}: not an option\n\n{HELP}");
            std::process::exit(2);
        }
    }
    let mut session = session::Session::new();
    if let Err(e) = protocol::serve(std::io::stdin().lock(), std::io::stdout().lock(), &mut session) {
        eprintln!("broidy-mcp: {e}");
        std::process::exit(1);
    }
}
