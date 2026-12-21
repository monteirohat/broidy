//! Which of an app's own two agents is calling: the one that makes and
//! changes designs, or the one that shows how it's done.
//!
//! An app with a conversation of its own (Broidy's Agent panel) runs
//! two agents behind it, each with its own tools: the server is told
//! which is calling on the address it's reached at ([`Role::query`]),
//! and offers and takes only that one's ([`Role::has`]). An agent from
//! anywhere else says nothing of the kind, and has every tool.

/// One of the two agents of an app's own conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Makes and changes designs: every tool but the lesson.
    Work,
    /// Shows how a thing is done, in a lesson: the tools that look, and
    /// the lesson. It changes a design only by a lesson's steps.
    Teacher,
}

/// The teacher's tools: what looks at a design, at the window or at a
/// picture to draw, and the lesson. None of them changes a design by
/// itself, writes a file, opens one or picks an object.
pub const TEACHERS: [&str; 16] = [
    "list_designs",
    "get_design",
    "get_object",
    "get_stitches",
    "get_selection",
    "preview",
    "density_map",
    "check_design",
    "measure",
    "list_fonts",
    "list_shapes",
    "list_machines",
    "find_thread",
    "gui_guide",
    "reference_shapes",
    "teach",
];

/// The tool an agent that works asks with: to be shown how, or to have
/// it done.
pub const CARD: &str = "ask_teach_or_do";

impl Role {
    /// As the address says it.
    pub fn name(self) -> &'static str {
        match self {
            Role::Work => "work",
            Role::Teacher => "teacher",
        }
    }

    /// What goes on the end of the server's address for this agent,
    /// after a `?`: that it's the app's own, and which.
    pub fn query(self) -> String {
        format!("panel=1&role={}", self.name())
    }

    /// The server's address as this agent is given it.
    pub fn at(self, address: &str) -> String {
        let joined = if address.contains('?') { '&' } else { '?' };
        format!("{address}{joined}{}", self.query())
    }

    /// Which agent an address's query says is calling. A role counts
    /// only with the mark that it's the app's own agent: anything else
    /// is an agent from outside, which has every tool.
    pub fn asked(query: &str) -> Option<Role> {
        let said = |key: &str| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find(|(name, _)| *name == key)
                .map(|(_, value)| value)
        };
        if said("panel") != Some("1") {
            return None;
        }
        match said("role") {
            Some("work") => Some(Role::Work),
            Some("teacher") => Some(Role::Teacher),
            _ => None,
        }
    }

    /// Whether a tool is this agent's.
    pub fn has(self, tool: &str) -> bool {
        match self {
            Role::Work => tool != "teach",
            Role::Teacher => TEACHERS.contains(&tool),
        }
    }

    /// What an agent is told when it calls a tool that's the other's.
    pub(crate) fn refusal(self, tool: &str) -> String {
        match self {
            Role::Teacher => format!(
                "{tool} isn't yours: you're the teacher here, and you change a design only by showing how it's done, \
                 in a lesson's steps (teach), which are real clicks in the window. Making the change outright is the \
                 other agent's work. If that's what the person wants, tell them to end the lesson and turn Teaching \
                 Mode off."
            ),
            Role::Work => format!(
                "{tool} isn't yours: a lesson is another agent's to give. If the person may want to be shown how, \
                 call {CARD} and end your reply; otherwise make the change, or tell them how in words."
            ),
        }
    }
}

/// Whether a tool is offered to who's calling: one of the app's two
/// agents, or (None) an agent from outside, which has every tool but
/// the one that asks in the app's conversation.
pub(crate) fn offered(role: Option<Role>, tool: &str) -> bool {
    match role {
        Some(role) => role.has(tool),
        None => tool != CARD,
    }
}
