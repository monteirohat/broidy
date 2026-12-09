//! Having an agent connect: what each agent's program is told, for it to
//! find the server.
//!
//! The agents are programs on a computer, each with its own way of being
//! told of a server: a command typed once, or an entry in a file of its
//! settings. This says which, for the three there are, and for a server
//! reached either way: at an address (the one inside an app on the
//! network) or as a program the agent starts (`broidy-mcp` itself).

use serde_json::json;

/// What the server goes by in an agent's settings.
pub const NAME: &str = "broidy";

/// An agent that can be connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    ClaudeCode,
    Codex,
    Antigravity,
}

impl Agent {
    /// The agents there are, in the order they're offered.
    pub const ALL: [Agent; 3] = [Agent::ClaudeCode, Agent::Codex, Agent::Antigravity];

    /// What it goes by where it's kept: in a setting, or in a test.
    pub fn key(self) -> &'static str {
        match self {
            Agent::ClaudeCode => "claude",
            Agent::Codex => "codex",
            Agent::Antigravity => "antigravity",
        }
    }

    /// Its name, as its maker writes it.
    pub fn name(self) -> &'static str {
        match self {
            Agent::ClaudeCode => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Antigravity => "Antigravity",
        }
    }

    pub fn maker(self) -> &'static str {
        match self {
            Agent::ClaudeCode => "Anthropic",
            Agent::Codex => "OpenAI",
            Agent::Antigravity => "Google",
        }
    }

    /// The command it's started with in a terminal.
    pub fn program(self) -> &'static str {
        match self {
            Agent::ClaudeCode => "claude",
            Agent::Codex => "codex",
            Agent::Antigravity => "agy",
        }
    }

    /// The agent that goes by `key`.
    pub fn of(key: &str) -> Option<Agent> {
        Agent::ALL.into_iter().find(|agent| agent.key() == key)
    }
}

/// Where an agent finds the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached<'a> {
    /// At an address: it's running already, and answers HTTP there.
    At(&'a str),
    /// As a program the agent starts and talks to: where that is.
    Started(&'a str),
}

/// What's done, once, for an agent to know of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// A command to run in a terminal, on the computer the agent is on.
    Run(String),
    /// An entry to have in a file of the agent's settings: the file, and
    /// the whole of it when there's nothing else in it. (With servers
    /// there already, this one's entry goes in beside theirs.)
    Write { file: &'static str, text: String },
}

/// What connects `agent` to the server reached as `reached` says.
pub fn steps(agent: Agent, reached: Reached) -> Vec<Step> {
    match (agent, reached) {
        (Agent::ClaudeCode, Reached::At(address)) => {
            vec![Step::Run(format!(
                "claude mcp add --transport http {NAME} {}",
                word(address)
            ))]
        }
        (Agent::ClaudeCode, Reached::Started(program)) => {
            vec![Step::Run(format!("claude mcp add {NAME} -- {}", word(program)))]
        }
        (Agent::Codex, Reached::At(address)) => {
            vec![Step::Run(format!("codex mcp add {NAME} --url {}", word(address)))]
        }
        (Agent::Codex, Reached::Started(program)) => {
            vec![Step::Run(format!("codex mcp add {NAME} -- {}", word(program)))]
        }
        // It has no command for it: its servers are in a file.
        (Agent::Antigravity, reached) => {
            let server = match reached {
                Reached::At(address) => json!({"serverUrl": address}),
                Reached::Started(program) => json!({"command": program}),
            };
            let entry = json!({"mcpServers": {NAME: server}});
            vec![Step::Write {
                file: "~/.gemini/config/mcp_config.json",
                text: serde_json::to_string_pretty(&entry).unwrap_or_default(),
            }]
        }
    }
}

/// The entry for a program that keeps its servers as JSON, which most
/// that aren't one of the three do.
pub fn entry(reached: Reached) -> String {
    let server = match reached {
        Reached::At(address) => json!({"type": "http", "url": address}),
        Reached::Started(program) => json!({"command": program}),
    };
    json!({"mcpServers": {NAME: server}}).to_string()
}

/// `text` as one word of a command: as it is, unless a shell would read
/// something else into it.
fn word(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./:@%+=,~".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_agent_is_told_of_a_server_at_an_address_its_own_way() {
        let at = Reached::At("http://192.168.0.7:7265/mcp/abcd2345");
        assert_eq!(
            steps(Agent::ClaudeCode, at),
            [Step::Run(
                "claude mcp add --transport http broidy http://192.168.0.7:7265/mcp/abcd2345".into()
            )]
        );
        assert_eq!(
            steps(Agent::Codex, at),
            [Step::Run(
                "codex mcp add broidy --url http://192.168.0.7:7265/mcp/abcd2345".into()
            )]
        );
        let [Step::Write { file, text }] = &steps(Agent::Antigravity, at)[..] else {
            panic!("Antigravity's servers are in a file");
        };
        assert_eq!(*file, "~/.gemini/config/mcp_config.json");
        let entry: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            entry["mcpServers"]["broidy"]["serverUrl"],
            "http://192.168.0.7:7265/mcp/abcd2345"
        );
    }

    #[test]
    fn each_agent_is_told_of_a_server_it_starts() {
        let started = Reached::Started("/Applications/Broidy.app/Contents/MacOS/broidy-mcp");
        assert_eq!(
            steps(Agent::ClaudeCode, started),
            [Step::Run(
                "claude mcp add broidy -- /Applications/Broidy.app/Contents/MacOS/broidy-mcp".into()
            )]
        );
        assert_eq!(
            steps(Agent::Codex, started),
            [Step::Run(
                "codex mcp add broidy -- /Applications/Broidy.app/Contents/MacOS/broidy-mcp".into()
            )]
        );
        // A path with a space in it is one word still.
        let spaced = Reached::Started("/Users/ana/My Apps/broidy-mcp");
        assert_eq!(
            steps(Agent::Codex, spaced),
            [Step::Run(
                "codex mcp add broidy -- '/Users/ana/My Apps/broidy-mcp'".into()
            )]
        );
        let [Step::Write { text, .. }] = &steps(Agent::Antigravity, spaced)[..] else {
            panic!("Antigravity's servers are in a file");
        };
        let entry: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            entry["mcpServers"]["broidy"]["command"],
            "/Users/ana/My Apps/broidy-mcp"
        );
    }

    #[test]
    fn the_agents_are_three_each_found_by_its_key() {
        assert_eq!(Agent::ALL.map(Agent::name), ["Claude Code", "Codex", "Antigravity"]);
        assert_eq!(Agent::ALL.map(Agent::program), ["claude", "codex", "agy"]);
        for agent in Agent::ALL {
            assert_eq!(Agent::of(agent.key()), Some(agent));
        }
        assert_eq!(Agent::of("other"), None);
        let entry: serde_json::Value = serde_json::from_str(&entry(Reached::At("http://a/mcp"))).unwrap();
        assert_eq!(
            entry["mcpServers"]["broidy"],
            json!({"type": "http", "url": "http://a/mcp"})
        );
    }
}
