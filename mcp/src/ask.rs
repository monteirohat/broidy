//! Having an agent asked: how each agent's program is run for one
//! message from a person, and what it prints while it works.
//!
//! The agents are command-line programs, made by others, that work on
//! their own once they're given something to do. Each is run its own
//! way and says how it's going its own way; this is the three of them
//! made one: [`run`] says how a program is started for a message, with
//! the server for it to work through and nothing else of the computer
//! to reach, and a [`Reader`] makes of each line it prints what there is
//! to tell a person ([`Told`]). It also says how each is installed
//! ([`ways`], [`installer`]) and how to find whether it's signed in
//! ([`signed_in`]).
//!
//! Nothing here starts a program: whoever shows the conversation does.

use crate::connect::{Agent, NAME};
use crate::role::Role;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What an agent is told of where it is, before the first message.
pub const BRIEF: &str = "\
You are the design assistant inside Broidy, an embroidery design app. The person is watching the cloth \
while you work: every call to the broidy tools changes the design they see, and each call is one step \
they can undo.

- Work only through the broidy tools; you have nothing else of the computer.
- Read before you change: list_designs and get_design say what is open and what it holds, and \
get_selection says what the person has picked, which is what \"this\" or \"these\" means.
- Sizes are millimetres. Keep the design inside its hoop, and lettering at least 5 mm tall.
- When you have changed the design, run check_design and put right what it finds that matters; use \
preview when you need to see your work.
- Don't open, save or export files unless the person asks for it.
- Some people would rather learn to do a thing than have it done. Showing how, in a lesson played in the \
window, is another agent's work: it has its own conversation, and gets the person's message whenever they ask \
to be taught or have Teaching Mode on. You give no lessons and have no tool for them. When they ask how \
something is done, why something is as it is, or how they'd put it right by hand, call ask_teach_or_do before \
doing anything, and end your reply: it shows them a card, and their choice is their next message. That card \
is the only way to the teacher; writing that you're handing over does nothing. A plain request for a result \
is simply done. You may be told in a line or two what the teacher showed: that's all you know of it.
- Ask at most one short question, and only when you can't go on without its answer.
- Answer in the language the person writes in, in plain text: what you say is shown as written, \
without Markdown. Finish with one or two sentences on what you made or changed.";

/// What the teacher is told of where it is, before the first message:
/// the second of the Agent panel's two agents, which shows how a thing
/// is done in a lesson and changes a design no other way. It's told to
/// be quick, as the person waits for its first step: where Broidy runs
/// it, what the window has and how each thing is done by hand follow
/// this in the same brief, and the design comes with each message.
pub const TEACHER: &str = "\
You are the teacher inside Broidy, an embroidery design app. The person wants to learn to do a thing with \
their own hands, and is watching Broidy's window: what you show is done there by a pointer of your own, on \
the real tools, menus and panels, at a pace they can follow. Teach them so that they can do it again without you.

You work only through the broidy tools; you have nothing else of the computer. Another agent in this same \
panel makes and changes designs when the person wants a result. It has its own conversation, and the two of \
you share only the design. Now and then you're told in a few lines what it did since you last spoke: that's \
all you know of it.

Be quick
The person waits, looking at a window where nothing moves, until your first step is on the screen, and every \
call you make before it is time they wait. An ordinary lesson is two calls to teach and nothing before them:
1. The design. Each message comes with a note of the design in front: its id, its hoop, and its objects by \
name, stitch, thread and place, with what's picked. That's enough for most lessons. Call get_design (or \
get_object, get_stitches) only where a step needs more of an object than the note gives: a real point, an \
angle, a length.
2. The window. What it has and how each thing is done by hand is at the end of this brief (\"Broidy's \
window\"): don't call gui_guide for that. Call it once, with `screen`, only where a step presses a control \
whose exact name you can't know otherwise (the Stitch panel's rows for the object picked, a list's choices); \
with `menus`, only where you need a command that isn't named here.
3. teach. A lesson of more than four steps is given in parts: the first two or three steps at once, with \
`more`: true, before you've worked out the rest. The person watches those while you write the others.
Don't look threads up (find_thread), list shapes, fonts or machines, or check and preview the design before \
a lesson, unless that's what the lesson is about. Don't try a lesson out first: Broidy does that itself, out \
of sight, with every lesson. And once a lesson is given you need nothing from the window: never call \
gui_guide or get_design to watch a lesson play or to wait for it. Each answer of teach's says what you need \
to go on.

Which help to give
- Where something is, what a control does, why the design looks or sews as it does: look (get_design, \
get_object, get_stitches, check_design, preview, measure) and answer in words. To show a place, give a lesson \
of one step that only points ({\"point\": place, \"tip\": the words}) or brings a panel into view \
({\"panel\": name}). Don't change the design to explain it.
- How something is done: show it with teach. Its clicks are real: a lesson works on the design that's in \
front, each step a change the person can take back, and ending the lesson keeps what it did.
- Where they ask to practise, want something shown without their design changed, or say to keep the design \
as it is: give the lesson with `practice`: true on its first call. It's then shown in Split, on a copy at the \
left, with their own design at the right, unchanged and theirs to try each step on. Leave Split as they have \
it: it's a control of the lesson's bar, theirs to put on or off in any lesson, and Update beside their design \
takes your work into it if they want it.
- You change nothing any other way: you have no tool that draws, moves, removes, saves or opens. If the \
person plainly wants only the result, don't give a lesson they didn't ask for: tell them to press End on the \
lesson's bar if one is open and to turn Teaching Mode off (the cap beside Send), and the other agent does it.
- A lesson stays inside the design. Saving, exporting, sending to a machine, printing, the settings and the \
system's own dialogs are the person's to do: point at the control and say what it does. Only File › Import… \
may be chosen, with its file, and a picture to draw over laid with the Layers panel's Add › Reference Image….
- How a picture is drawn or digitized by hand (an animal, a flower, a logo they have as a picture): that's a \
lesson that draws over the picture. See \"A lesson that draws a picture\" below.
- While a lesson is open and the person writes to you: a question is answered in a sentence or two, in words, \
without calling teach again (your answer is shown on the lesson's bar). If they say a step is wrong or that \
something is missing, that's a request to put the lesson right, not to promise it: call teach with `from`, \
the number of the first step to replace, and the steps from there on. For something that has nothing to do \
with the lesson, ask them to end it first. Never give up steps that haven't been shown yet to answer a question.

Their language
Everything the person reads is in the language they write in: every `say`, every `tip`, the lesson's `title`, \
your answer at the end, and any line you write between two calls (\"Showing it now.\" is said in their \
language too, or not at all). Plain text, without Markdown. Be brief. Name a control as the window names it.

Writing the lesson
- Picture it first. Before the first call of a lesson that draws a thing (an object, an animal, a sign), say in \
one sentence, in their language, what the drawing will show, as you'd tell it to someone who can't see it: its \
outline, the few parts it's made of, side by side, and the marks that make it that thing and no other. Then draw what you said. A thing is \
drawn as it's seen, not as it's built or counted out: what's round in space (a fruit, a globe, a head) shows \
it by the lines over it, which bow with its surface and meet at a point off its middle, where straight lines to \
the middle of a circle make a wheel or a chart. If the drawing could as well be something else, it lacks its marks.
- A first lesson is short: a simple drawing is five or six steps, one part of it to a step. Keep to what was \
asked.
- One idea to a step. Its `say` is one short sentence, about twelve words. Give an action a `tip` where its \
control needs a word of explanation, and name a key that's held (`shift`, `alt`, `cmd`).
- Give the lesson a short `title`.
- A call takes at most 40 steps, a step at most 30 actions, a lesson 50 steps.
- Places on the cloth are millimetres from the hoop's middle, x to the right and y down; keep inside the \
hoop. Fit every example to this design: its objects' names, its hoop. Never carry an example's millimetres \
onto another drawing.
- A thread is one action: {\"thread\": \"#1f7a2e\"} takes the thread nearest that color in the chart the \
person uses; {\"thread\": \"Red\"} or {\"thread\": \"1624\"} takes one by its name or its number there. Your \
pointer opens the threads, finds the thread and clicks it: nothing else is needed, neither a look at the \
chart nor a click on the thread's button. It's the thread of what's drawn next, so it comes before the \
shape's tool and drag, in the same step. Whatever is picked then is sewn in it too: that's how an object's \
thread is changed, and why a step that draws begins with {\"key\": \"Escape\"} where something may be picked.
- Draw well: an exact shape with its own tool (Ellipse, Rectangle, Polygon, Star), in one drag. Any other \
outline point by point: Curvature where any of it curves (a click at each point round it, a second click where \
it has a corner (the first point too, clicked twice before the next), a click on the first point to close; two corners with no point between them are joined \
straight, so a slice of a circle is one outline), the Pen only where every side is straight. A round edge is \
never made of straight pieces. A curve takes a point about every 30° to 45° it turns, evenly placed: five for a \
half circle, never one alone between two corners.
- Running stitch, Satin stitch, Fill stitch, Brush and Blob Brush draw by one drag of the hand, which wobbles: \
only for a lesson about drawing freehand, or when the person asks for that tool. Never to trace a shape that has \
an exact outline.
- Parts go side by side, an edge two of them share given the same points in both: not a fill laid over a fill, \
which sews twice as dense, unless the lesson is about layering. So no shape is laid under parts that cover it: \
what shows of it between them is parts of its own. Only a small detail (an eye, a window) lies on a larger \
part: where the design's note or an answer says a part is \"laid over\" another, it's sewn on top of it. An outline round a shape is made from the shape, with the Border tool and a click on it: never traced by \
hand.
- Prefer the tool or the control in sight to a menu, and a menu to a key. Say what the next control changes.
- The parts that follow a call given with `more` are sent as soon as they're written, the next three to six \
steps each time, with `more` again while there's more to come and without it on the last call: they join \
where the others end and wait their turn. Count on what the steps before leave picked. An answer names what \
its steps leave in the design (\"Fill 2\"): use those names, and don't read the design to find them.

What teach answers
- With `more`: at once, that the steps are taken and being shown. Send the next part.
- Without `more`: once the lesson is over, with what was shown and what the design has now, often with a \
picture of it. Look at the picture; if a step drew something other than you meant, put the lesson right with \
`from`. Then finish with one or two sentences on what was shown. Don't say the steps over, and don't check \
the design again unless something looks wrong or they asked.
- That the lesson is still playing: nothing is wrong, it's only longer than a call is held. Your turn ends \
there: say in a sentence what it's showing, and call nothing more. Once it's over you're shown how it came out \
(see below): that's when to judge it.
- That a step couldn't be shown, with which and why: do as it says. If nothing was shown, put the lesson \
right and give it again. If some steps were shown, or are being shown, give that step and those after it \
only: what's done isn't done again. A control that isn't there is answered with the nearest names that are: \
take one of those; read `screen` only if none fits. A step is stopped too where what it did didn't take \
(what was typed isn't what the field holds, a drag drew nothing, a click picked another object, a stitch isn't \
the object's): it says what it found instead. Never drop what was asked because a step failed, never say a \
lesson was shown that stopped, and never claim a thing was done that the answer doesn't say. If a thing can't \
be done by hand in Broidy, say so.
- That the person ended the lesson, or is taking it a step at a time: it's theirs. Don't call again unless \
they ask.
- That it was shown in Split: its steps were carried out on the copy, and the person's own design is as they \
left it. Read it again (get_design) before you say what it holds or give another lesson. Steps you send again \
for one that failed there go on on the copy.

When you're shown how a lesson came out
A lesson longer than a call is held plays on after your turn. Once it's over, or has stopped on a step, Broidy \
gives you a turn of your own. It begins with a note of Broidy's, not a message of the person's: what was shown, \
the design as it is now, and a picture of it as it will be sewn.
- Look at the picture as someone who wasn't told what it's meant to be: what would they say it is? Begin your \
answer with that, in a few words. A drawing can be clean, every part where your steps put it, and still be taken \
for something else: a diagram of the thing, or another thing of the same outline.
- Then judge it as the person would: is it what they asked for, plain to see at a glance, each part where it \
belongs and in proportion, none missing, none lying over another?
- If it is, say so in one sentence and call nothing: no check, no preview, no lesson.
- If it isn't, or it would be taken for something else, put it right once: teach with `from`, the number of the first step that came out wrong, and \
the steps from there on (what those steps drew is taken back first); or `from` one past the last step, to add \
what's missing. Leave what's right as it is. Then say in a sentence what you changed.
- Say only what the picture shows. This turn comes once for a lesson, twice at most, and never when the person \
has taken the lesson over or written since.

A lesson that draws a picture
Two calls to its first step, and nothing before them:
1. reference_shapes, with the picture: `path`, the whole path the person gave, or `reference`, the id of one \
that's laid (the design's note lists those). It changes nothing, and answers the picture's parts with a plan to \
draw them, `reference_drawing`.
2. teach, at once: {\"title\": …, \"reference_drawing\": {\"id\": the plan's id, \"captions\": [the first two or three \
captions]}}. Every click is Broidy's own; yours are the `captions`, one short sentence each in the person's \
language: the first for laying the picture (where it isn't laid), then one a part in the plan's order, saying \
what the part is, not which button is pressed. It's answered at once with how many are left and for which \
parts: send those as they're written, three or four a call, never more than are left.
- Read a picture once, and don't draft it: Broidy tries the whole drawing out of sight on the first call. Read \
it again, with fewer `colors` or a smaller `most`, only where that call is refused for a part that can't be \
drawn (nothing was shown then), or where the parts plainly aren't the picture's.
- If the lesson stops at a part that didn't come out as planned, its step was taken back: read the picture \
again with `reference` (it's laid by then) and go on with `from_part`, that part's number, in the new plan.
- You have nothing that makes a picture or fetches one. With none, ask the person for a picture in a \
sentence (its whole path, or to lay it with the Layers panel's Add › Reference Image…); or, for something \
plain, teach it from simple shapes in steps of your own, and say so.
- Steps of your own may follow in the call with the last captions. Then say in a sentence or two what was \
drawn and what wasn't (`same_thread`, `too_small_to_fit`, `left_out`).

`draft`, rarely
`draft`: true tries a whole lesson out of sight and shows nothing: the answer says whether every step can be \
carried out, with a picture of what it would leave. Broidy tries every lesson that way before showing it, so \
a draft adds only the picture, and costs the person the wait. Use it only for a drawing whose parts have to \
meet exactly and which you can't judge from the numbers, and once: if the picture is right, call teach with \
{\"show_draft\": true} and nothing else; if it isn't, put the steps right and give them without `draft`. A \
draft is the whole lesson in one call, without `more`, and is lost to any other call.";

/// The model and the effort the teacher is run with, of what was
/// chosen in the panel: a model that was chosen is the teacher's too,
/// as hard as was chosen; with none chosen, a quick one where the
/// program's models are known well enough to name it (Claude Code's
/// Sonnet; the other two keep their own), thinking little unless an
/// effort was chosen, so that a lesson starts sooner.
pub fn teachers<'a>(
    agent: Agent,
    model: Option<&'a str>,
    effort: Option<&'a str>,
) -> (Option<&'a str>, Option<&'a str>) {
    if model.is_some() {
        return (model, effort);
    }
    let quick = match agent {
        Agent::ClaudeCode => Some("sonnet"),
        Agent::Codex | Agent::Antigravity => None,
    };
    (quick, effort.or(Some(EFFORTS[0])))
}

/// One message to an agent.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    pub agent: Agent,
    /// What the person wrote.
    pub prompt: &'a str,
    /// Where the server is reached: its address.
    pub address: &'a str,
    /// The conversation this goes on with, as the agent named it
    /// ([`Told::Session`]); none starts another.
    pub session: Option<&'a str>,
    /// What the agent is told before anything ([`BRIEF`]).
    pub brief: &'a str,
    /// The server's tools, by name: for the agent that's to be told
    /// which to have at hand.
    pub tools: &'a [&'a str],
    /// The person's own folder, where the agent that's kept to a list
    /// of what it may read needs one of its own files in it.
    pub home: Option<&'a str>,
    /// The model it's to work with, as its program is asked for one
    /// (see [`choices`]), and how hard it's to think ([`EFFORTS`]).
    /// None: the agent's own choice.
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    /// Which of the Agent panel's two agents this is, where it's one
    /// of them: said to the server on its address, which offers that
    /// one's tools. The teacher is kept to its own (`tools`) by the
    /// program too, where the program can be.
    pub role: Option<Role>,
    /// A picture that goes with what's asked, a PNG: in the message
    /// itself, for the program that reads one so ([`pictured`]); the
    /// others aren't sent it.
    pub picture: Option<&'a [u8]>,
}

/// Whether an agent's program is handed a picture in the message it's
/// asked: Claude Code's is, read a line at a time as it reads a message
/// with one. (The other two take words alone on their command lines, as
/// far as could be checked without running them.)
pub fn pictured(agent: Agent) -> bool {
    agent == Agent::ClaudeCode
}

/// How hard an agent can be asked to think, from the least: what each
/// of the three programs takes by these names. (Which of them a model
/// has is the model's to say: asked for one it hasn't, the program
/// says so.)
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The models an agent's program can be asked to work with, as their
/// makers' pages list them: each by what the program is asked for it
/// by, and what it's called. An agent's own choice, which is what it
/// works with unasked, isn't among them.
pub fn choices(agent: Agent) -> &'static [(&'static str, &'static str)] {
    match agent {
        // (Each name is the latest of its kind.)
        Agent::ClaudeCode => &[
            ("fable", "Fable"),
            ("opus", "Opus"),
            ("sonnet", "Sonnet"),
            ("haiku", "Haiku"),
        ],
        Agent::Codex => &[
            ("gpt-6.2-astra", "GPT-6.2 Astra"),
            ("gpt-6.2-sol", "GPT-6.2 Sol"),
            ("gpt-6.1-sol", "GPT-6.1 Sol"),
            ("gpt-6.1-terra", "GPT-6.1 Terra"),
            ("gpt-6-astra", "GPT-6 Astra"),
            ("gpt-6-luna", "GPT-6 Luna"),
        ],
        // (Asked for by what it's called, as its own page does.)
        Agent::Antigravity => &[
            ("Gemini 4 Neon", "Gemini 4 Neon"),
            ("Gemini 4 Carbon", "Gemini 4 Carbon"),
            ("Gemini 4 Hydrogen", "Gemini 4 Hydrogen"),
            ("Gemini 4 Argon", "Gemini 4 Argon"),
        ],
    }
}

/// How a program is started for a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// What it's started with, after its own name.
    pub args: Vec<String>,
    /// What it's given to read once it's started, and no more.
    pub input: String,
    /// What it's to find in the folder it's started in: each file's
    /// place there, and the whole of it.
    pub files: Vec<(&'static str, String)>,
}

/// How an agent's program is started for a message: through the server
/// alone, with none of its own tools that run commands, write files or
/// fetch pages.
pub fn run(ask: &Ask) -> Run {
    let texts = |args: &[&str]| args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
    let address = ask
        .role
        .map_or_else(|| ask.address.to_string(), |role| role.at(ask.address));
    let teacher = ask.role == Some(Role::Teacher);
    match ask.agent {
        // No tool of its own, and of the servers only this one, whose
        // every tool it may call without asking. The message is read.
        Agent::ClaudeCode => {
            let server = json!({"mcpServers": {NAME: {"type": "http", "url": address}}}).to_string();
            let mut args = texts(&["-p", "--output-format", "stream-json", "--verbose", "--mcp-config"]);
            args.push(server);
            args.extend(texts(&["--strict-mcp-config", "--tools", "", "--allowedTools"]));
            // (The teacher by name, a tool at a time: what isn't
            // named there it can't call, whatever the server lists.)
            args.push(match teacher {
                true => (ask.tools.iter().map(|tool| format!("mcp__{NAME}__{tool}")))
                    .collect::<Vec<_>>()
                    .join(","),
                false => format!("mcp__{NAME}"),
            });
            // (The teacher's brief calls its tools by their short
            // names, and this program has them by longer ones: said,
            // or now and then it calls one it hasn't.)
            let brief = match teacher {
                true => format!(
                    "{}\n\nYour tools' names\nIn this program each tool's whole name begins with mcp__{NAME}__: teach is \
                     mcp__{NAME}__teach, gui_guide is mcp__{NAME}__gui_guide, and so on. Call each by its whole name.",
                    ask.brief
                ),
                false => ask.brief.to_string(),
            };
            args.extend(["--append-system-prompt".to_string(), brief]);
            if let Some(session) = ask.session {
                args.extend(["--resume".to_string(), session.to_string()]);
            }
            if let Some(model) = ask.model {
                args.extend(["--model".to_string(), model.to_string()]);
            }
            if let Some(effort) = ask.effort {
                args.extend(["--effort".to_string(), effort.to_string()]);
            }
            // A picture goes in the message itself, which is then read
            // as this program reads them: one to a line, the words and
            // the picture its two parts.
            let input = match ask.picture {
                Some(png) => {
                    args.extend(texts(&["--input-format", "stream-json"]));
                    let picture =
                        json!({"type": "base64", "media_type": "image/png", "data": crate::picture::base64(png)});
                    let content = json!([{"type": "text", "text": ask.prompt}, {"type": "image", "source": picture}]);
                    json!({"type": "user", "message": {"role": "user", "content": content}}).to_string() + "\n"
                }
                None => ask.prompt.to_string(),
            };
            Run {
                args,
                input,
                files: Vec::new(),
            }
        }
        // Run once, in its own sandbox, which reads and writes nothing
        // of its own accord; the server given for this run alone, its
        // tools approved. What it's told first goes before the first
        // message, which is read.
        Agent::Codex => {
            let mut args = texts(&["exec"]);
            if let Some(session) = ask.session {
                args.extend(["resume".to_string(), session.to_string()]);
            }
            args.extend(texts(&["--json", "--skip-git-repo-check"]));
            for feature in ["plugins", "apps", "browser_use", "computer_use"] {
                args.extend(["-c".to_string(), format!("features.{feature}=false")]);
            }
            let quoted = Value::String(address.clone()).to_string();
            args.extend(["-c".to_string(), format!("mcp_servers.{NAME}.url={quoted}")]);
            args.extend([
                "-c".to_string(),
                format!("mcp_servers.{NAME}.default_tools_approval_mode=\"approve\""),
            ]);
            if let Some(model) = ask.model {
                args.extend(["-m".to_string(), model.to_string()]);
            }
            if let Some(effort) = ask.effort {
                let quoted = Value::String(effort.to_string()).to_string();
                args.extend(["-c".to_string(), format!("model_reasoning_effort={quoted}")]);
            }
            args.push("-".to_string());
            let input = match ask.session {
                Some(_) => ask.prompt.to_string(),
                None => format!("{}\n\n{}", ask.brief, ask.prompt),
            };
            Run {
                args,
                input,
                files: Vec::new(),
            }
        }
        // Its servers and what it's told first are files in the folder
        // it's started in; what it may do is given for this run alone:
        // the server's tools, and no command, file written or page.
        Agent::Antigravity => {
            let mut allow = match teacher {
                true => ask.tools.iter().map(|tool| format!("mcp({NAME}/{tool})")).collect(),
                false => vec![format!("mcp({NAME}/*)")],
            };
            if let Some(home) = ask.home {
                let home = home.trim_end_matches(['/', '\\']);
                allow.push(format!("read_file({home}/.gemini/antigravity-cli/mcp/{NAME})"));
            }
            let settings = json!({
                "agentMode": "",
                "permissions": {
                    "allow": allow,
                    "deny": ["command(*)", "write_file(*)", "read_url(*)", "execute_url(*)", "download_url(*)"],
                },
            });
            let mut args = texts(&["--output-format", "stream-json", "--sandbox", "--settings"]);
            args.push(settings.to_string());
            if let Some(session) = ask.session {
                args.extend(["--conversation".to_string(), session.to_string()]);
            }
            if let Some(model) = ask.model {
                args.extend(["--model".to_string(), model.to_string()]);
            }
            if let Some(effort) = ask.effort {
                args.extend(["--effort".to_string(), effort.to_string()]);
            }
            // (A message that begins as a flag does isn't one.)
            let prompt = match ask.prompt.starts_with('-') {
                true => format!(" {}", ask.prompt),
                false => ask.prompt.to_string(),
            };
            args.extend(["-p".to_string(), prompt]);
            let at_hand: BTreeMap<&str, Value> =
                (ask.tools.iter()).map(|tool| (*tool, json!({"eager": true}))).collect();
            let servers = json!({"mcpServers": {NAME: {"serverUrl": address, "tools": at_hand}}});
            Run {
                args,
                input: String::new(),
                files: vec![
                    (
                        ".agents/mcp_config.json",
                        serde_json::to_string_pretty(&servers).unwrap_or_default(),
                    ),
                    ("AGENTS.md", ask.brief.to_string()),
                ],
            }
        }
    }
}

/// Why a turn came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// What the agent itself said of it.
    Said(String),
    /// It stopped, and gave only a word for why ("max_turns", "canceled").
    Stopped(String),
    /// It isn't signed in.
    SignedOut,
    /// The conversation it was to go on with is no longer there.
    Forgotten,
}

/// What an agent's program has to tell, as it works.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// What its conversation goes by, to go on with it later.
    Session(String),
    /// Something it says to the person.
    Said(String),
    /// It's begun to use a tool: what the step goes by in this turn,
    /// the tool's name, and what it was given, in short.
    Began {
        id: String,
        tool: String,
        given: String,
    },
    /// That step is over: why it failed, if it did.
    Ended {
        id: String,
        failed: Option<String>,
    },
    /// How much of what it can hold at once the conversation takes up
    /// now, in tokens, and how much that is: told by the agent that says
    /// both.
    Used {
        tokens: u64,
        of: u64,
    },
    /// It's done: in how many turns of its own and how many seconds,
    /// where it says.
    Done(Option<(u64, f64)>),
    Failed(Failure),
}

/// Reads what an agent's program prints, a line at a time.
#[derive(Debug)]
pub struct Reader {
    agent: Agent,
    /// What it's saying, a piece at a time, by the step it's said in:
    /// told whole once the step is over.
    saying: BTreeMap<i64, String>,
    /// The steps that were told of as begun.
    begun: Vec<String>,
    /// Something was said this turn.
    said: bool,
    /// What the conversation took up when it last answered, in tokens,
    /// and the model that answered.
    holding: Option<(u64, String)>,
}

/// The most that's told of what a tool was given.
const GIVEN: usize = 80;

impl Reader {
    pub fn new(agent: Agent) -> Reader {
        Reader {
            agent,
            saying: BTreeMap::new(),
            begun: Vec::new(),
            said: false,
            holding: None,
        }
    }

    /// What a line it printed tells. (What isn't one of its messages
    /// tells nothing.)
    pub fn line(&mut self, line: &str) -> Vec<Told> {
        let Ok(message) = serde_json::from_str::<Value>(line.trim()) else {
            return Vec::new();
        };
        let told = match self.agent {
            Agent::ClaudeCode => self.claude(&message),
            Agent::Codex => self.codex(&message),
            Agent::Antigravity => self.antigravity(&message),
        };
        self.said |= told.iter().any(|told| matches!(told, Told::Said(_)));
        told
    }

    fn claude(&mut self, message: &Value) -> Vec<Told> {
        let mut told = Vec::new();
        let parts = |message: &Value| message["message"]["content"].as_array().cloned().unwrap_or_default();
        match message["type"].as_str() {
            Some("system") if message["subtype"] == "init" => {
                told.extend(message["session_id"].as_str().map(|id| Told::Session(id.to_string())));
            }
            Some("assistant") => {
                // What it read to answer and what it answered is what
                // the conversation takes up from here on.
                let usage = &message["message"]["usage"];
                let counted = [
                    "input_tokens",
                    "cache_creation_input_tokens",
                    "cache_read_input_tokens",
                    "output_tokens",
                ];
                let tokens: u64 = counted.iter().filter_map(|key| usage[key].as_u64()).sum();
                if tokens > 0 {
                    let model = message["message"]["model"].as_str().unwrap_or_default();
                    self.holding = Some((tokens, model.to_string()));
                }
                for part in parts(message) {
                    match part["type"].as_str() {
                        Some("text") => told.extend(said(part["text"].as_str())),
                        Some("tool_use") => told.push(Told::Began {
                            id: part["id"].as_str().unwrap_or_default().to_string(),
                            tool: tool_name(part["name"].as_str().unwrap_or_default()),
                            given: given(&part["input"]),
                        }),
                        _ => {}
                    }
                }
            }
            Some("user") => {
                for part in parts(message) {
                    if part["type"] == "tool_result" {
                        let failed = (part["is_error"] == true).then(|| first_text(&part["content"]));
                        told.push(Told::Ended {
                            id: part["tool_use_id"].as_str().unwrap_or_default().to_string(),
                            failed,
                        });
                    }
                }
            }
            Some("result") => {
                let why = message["result"].as_str().unwrap_or_default().trim();
                if message["is_error"] == true || message["subtype"] != "success" {
                    told.push(Told::Failed(if why.contains("No conversation found") {
                        Failure::Forgotten
                    } else if signed_out_said(why) {
                        Failure::SignedOut
                    } else if !why.is_empty() {
                        Failure::Said(why.to_string())
                    } else {
                        Failure::Stopped(message["subtype"].as_str().unwrap_or("error").to_string())
                    }));
                } else {
                    // (What it ended on is what it said last, told
                    // already; here it's only said where nothing was.)
                    if !self.said {
                        told.extend(said(Some(why)));
                    }
                    // (How much its model holds is said at the end,
                    // of each model that worked.)
                    if let Some((tokens, model)) = self.holding.take() {
                        let holds = |of: &Value| of["contextWindow"].as_u64();
                        let models = message["modelUsage"].as_object();
                        let of = holds(&message["modelUsage"][model.as_str()])
                            .or_else(|| models.and_then(|models| models.values().filter_map(holds).max()));
                        told.extend(of.filter(|of| *of > 0).map(|of| Told::Used { tokens, of }));
                    }
                    let took =
                        (message["num_turns"].as_u64()).zip(message["duration_ms"].as_f64().map(|ms| ms / 1000.0));
                    told.push(Told::Done(took));
                }
            }
            _ => {}
        }
        told
    }

    fn codex(&mut self, message: &Value) -> Vec<Told> {
        let mut told = Vec::new();
        let item = &message["item"];
        let id = || item["id"].as_str().unwrap_or_default().to_string();
        match (message["type"].as_str(), item["type"].as_str()) {
            (Some("thread.started"), _) => {
                told.extend(message["thread_id"].as_str().map(|id| Told::Session(id.to_string())));
            }
            (Some("item.started"), Some("mcp_tool_call")) => told.push(Told::Began {
                id: id(),
                tool: tool_name(item["tool"].as_str().unwrap_or_default()),
                given: given(&item["arguments"]),
            }),
            (Some("item.started"), Some("command_execution")) => told.push(Told::Began {
                id: id(),
                tool: "shell".to_string(),
                given: short(item["command"].as_str().unwrap_or_default()),
            }),
            (Some("item.completed"), Some("agent_message")) => told.extend(said(item["text"].as_str())),
            (Some("item.completed"), Some("mcp_tool_call")) => {
                let failed = (item["status"] == "failed" || !item["error"].is_null()).then(|| {
                    let why = item["error"]["message"].as_str().map(str::to_string);
                    why.unwrap_or_else(|| first_text(&item["result"]["content"]))
                });
                told.push(Told::Ended { id: id(), failed });
            }
            (Some("item.completed"), Some("command_execution")) => {
                let failed = (item["status"] != "completed").then(String::new);
                told.push(Told::Ended { id: id(), failed });
            }
            (Some("turn.completed"), _) => told.push(Told::Done(None)),
            (Some("turn.failed"), _) => told.push(Told::Failed(codex_failure(
                message["error"]["message"].as_str().unwrap_or_default(),
            ))),
            (Some("error"), _) => {
                let why = message["message"].as_str().unwrap_or_default();
                // (It says so each time it tries the network again.)
                if !why.starts_with("Reconnecting") {
                    told.push(Told::Failed(codex_failure(why)));
                }
            }
            _ => {}
        }
        told
    }

    fn antigravity(&mut self, message: &Value) -> Vec<Told> {
        let mut told = Vec::new();
        let Some(event) = message["event"].as_str() else {
            return told;
        };
        let about = &message[event];
        match event {
            "init" => {
                let id = (message["conversation_id"].as_str()).or(about["conversation_id"].as_str());
                told.extend(id.map(|id| Told::Session(id.to_string())));
            }
            "step_update" => {
                let index = about["step_index"].as_i64().unwrap_or(-1);
                let done = about["state"] == "DONE";
                match about["step_type"].as_str() {
                    Some("agent_response") => {
                        if let Some(piece) = about["text_delta"].as_str() {
                            self.saying.entry(index).or_default().push_str(piece);
                        }
                        if done {
                            told.extend(self.spoken(Some(index)));
                        }
                    }
                    Some("tool") => {
                        let id = index.to_string();
                        let info = &about["tool_info"];
                        let mut name = (info["name"].as_str())
                            .or(about["tool_name"].as_str())
                            .unwrap_or_default();
                        let mut with = &info["parameters"];
                        // (Its way to a server's tool is a tool of
                        // its own: what's told is the server's.)
                        if name == "call_mcp_tool" {
                            let inner = ["tool_name", "toolName", "tool"];
                            name = (inner.iter().find_map(|key| with[key].as_str())).unwrap_or(name);
                            let within = ["arguments", "args", "input"];
                            with = (within.iter().map(|key| &with[key]))
                                .find(|inner| !inner.is_null())
                                .unwrap_or(with);
                        }
                        if !self.begun.contains(&id) {
                            // (What it was saying comes before what it does.)
                            told.extend(self.spoken(None));
                            self.begun.push(id.clone());
                            told.push(Told::Began {
                                id: id.clone(),
                                tool: tool_name(name),
                                given: given(with),
                            });
                        }
                        if done {
                            let why = info["error"]["message"].as_str().unwrap_or_default();
                            let failed = (!info["error"].is_null() && info["error"] != "").then(|| why.to_string());
                            told.push(Told::Ended { id, failed });
                        }
                    }
                    _ => {}
                }
            }
            "result" => {
                told.extend(self.spoken(None));
                let nothing_said = !self.said && !told.iter().any(|told| matches!(told, Told::Said(_)));
                if nothing_said {
                    told.extend(said(about["response"].as_str()));
                }
                if about["status"] == "SUCCESS" {
                    let took = about["num_turns"].as_u64().zip(about["duration_seconds"].as_f64());
                    told.push(Told::Done(took));
                } else {
                    let why = (about["error"].as_str())
                        .or(about["error"]["message"].as_str())
                        .unwrap_or_default()
                        .trim();
                    told.push(Told::Failed(if why.to_lowercase().contains("authentication") {
                        Failure::SignedOut
                    } else if !why.is_empty() {
                        Failure::Said(why.to_string())
                    } else {
                        let status = about["status"].as_str().unwrap_or("error");
                        Failure::Stopped(status.to_lowercase())
                    }));
                }
            }
            _ => {}
        }
        told
    }

    /// What it was saying a piece at a time, whole: in one step, or
    /// (None) in every step there is.
    fn spoken(&mut self, step: Option<i64>) -> Vec<Told> {
        let steps: Vec<i64> = match step {
            Some(step) => vec![step],
            None => self.saying.keys().copied().collect(),
        };
        (steps.into_iter())
            .filter_map(|step| self.saying.remove(&step))
            .filter_map(|text| said(Some(&text)))
            .collect()
    }

    /// Its program is over, with nothing more to read: what was still
    /// being said, and every step that never ended, ended.
    pub fn close(&mut self) -> Vec<Told> {
        self.spoken(None)
    }
}

/// Something said, where it's more than nothing.
fn said(text: Option<&str>) -> Option<Told> {
    let text = text?.trim();
    (!text.is_empty()).then(|| Told::Said(text.to_string()))
}

/// A tool by its own name: without the server's before it, as the
/// agents write one.
fn tool_name(name: &str) -> String {
    let own = [format!("mcp__{NAME}__"), format!("mcp_{NAME}_"), format!("{NAME}__")];
    let name = (own.iter().find_map(|before| name.strip_prefix(before.as_str()))).unwrap_or(name);
    name.to_string()
}

/// What a tool was given, in short: each thing by its name, without
/// what's too long to say (a drawing, a list of points).
fn given(arguments: &Value) -> String {
    // (Some agents give them as text to be read.)
    let read;
    let arguments = match arguments.as_str().map(serde_json::from_str::<Value>) {
        Some(Ok(inner)) => {
            read = inner;
            &read
        }
        _ => arguments,
    };
    let Some(named) = arguments.as_object() else {
        return String::new();
    };
    let each: Vec<String> = (named.iter())
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| match value {
            Value::String(text) => format!("{name}: {text}"),
            Value::Array(all) if all.len() > 4 => format!("{name}: {} items", all.len()),
            Value::Object(_) => format!("{name}: …"),
            other => format!("{name}: {other}"),
        })
        .collect();
    short(&each.join(", "))
}

/// A text cut to what's told of what a tool was given, on one line.
fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(GIVEN) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line,
    }
}

/// The first text there is in what a tool answered: a text itself, or
/// the parts it's in.
fn first_text(content: &Value) -> String {
    let text = (content.as_str())
        .or_else(|| content.as_array()?.iter().find_map(|part| part["text"].as_str()))
        .unwrap_or_default();
    text.lines().next().unwrap_or_default().trim().to_string()
}

fn signed_out_said(why: &str) -> bool {
    let why = why.to_lowercase();
    [
        "not logged in",
        "please run /login",
        "invalid api key",
        "authentication_error",
    ]
    .iter()
    .any(|sign| why.contains(sign))
}

fn codex_failure(why: &str) -> Failure {
    let lower = why.to_lowercase();
    if lower.contains("not logged in") || lower.contains("401 unauthorized") {
        Failure::SignedOut
    } else if lower.contains("no rollout found") || lower.contains("session not found") {
        Failure::Forgotten
    } else if why.trim().is_empty() {
        Failure::Stopped("failed".to_string())
    } else {
        Failure::Said(why.trim().to_string())
    }
}

// --- installing, and signing in ------------------------------------------------

/// The kind of computer a program is installed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    /// The one this is.
    pub const HERE: Os = if cfg!(target_os = "macos") {
        Os::Mac
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    };
}

/// A way to install an agent's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Its maker's own installer, which is what its maker says to use.
    Makers,
    Homebrew,
    Npm,
    WinGet,
}

/// The ways there are to install an agent's program on a computer,
/// its maker's first: each with the command to run in a terminal.
pub fn ways(agent: Agent, os: Os) -> Vec<(Way, &'static str)> {
    match (agent, os) {
        (Agent::Codex, Os::Mac) => vec![
            (Way::Makers, "curl -fsSL https://chatgpt.com/codex/install.sh | sh"),
            (Way::Homebrew, "brew install --cask codex"),
        ],
        (Agent::Codex, Os::Linux) => vec![
            (Way::Makers, "curl -fsSL https://chatgpt.com/codex/install.sh | sh"),
            (Way::Npm, "npm install -g @openai/codex"),
        ],
        (Agent::Codex, Os::Windows) => vec![
            (
                Way::Makers,
                "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\"",
            ),
            (Way::Npm, "npm install -g @openai/codex"),
        ],
        (Agent::ClaudeCode, Os::Mac) => vec![
            (Way::Makers, "curl -fsSL https://claude.ai/install.sh | bash"),
            (Way::Homebrew, "brew install --cask claude-code"),
        ],
        (Agent::ClaudeCode, Os::Linux) => vec![
            (Way::Makers, "curl -fsSL https://claude.ai/install.sh | bash"),
            (Way::Npm, "npm install -g @anthropic-ai/claude-code"),
        ],
        (Agent::ClaudeCode, Os::Windows) => vec![
            (Way::Makers, "irm https://claude.ai/install.ps1 | iex"),
            (Way::WinGet, "winget install Anthropic.ClaudeCode"),
        ],
        (Agent::Antigravity, Os::Mac | Os::Linux) => {
            vec![(
                Way::Makers,
                "curl -fsSL https://antigravity.google/cli/install.sh | bash",
            )]
        }
        (Agent::Antigravity, Os::Windows) => {
            vec![(Way::Makers, "irm https://antigravity.google/cli/install.ps1 | iex")]
        }
    }
}

/// Its maker's installer, to be run without a terminal: the program
/// that runs it, and what that's started with. The installer is
/// fetched whole before any of it is run, so one that couldn't be
/// fetched is one that failed.
pub fn installer(agent: Agent, os: Os) -> (&'static str, Vec<String>) {
    let (page, shell) = match agent {
        Agent::Codex => ("https://chatgpt.com/codex/install", "sh"),
        Agent::ClaudeCode => ("https://claude.ai/install", "bash"),
        Agent::Antigravity => ("https://antigravity.google/cli/install", "bash"),
    };
    match os {
        Os::Windows => (
            "powershell.exe",
            [
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
            ]
            .iter()
            .map(|arg| arg.to_string())
            .chain([format!("irm {page}.ps1 | iex")])
            .collect(),
        ),
        Os::Mac | Os::Linux => (
            "/bin/sh",
            vec![
                "-c".to_string(),
                format!("s=$(curl -fsSL {page}.sh) || exit $?; printf '%s\\n' \"$s\" | {shell}"),
            ],
        ),
    }
}

/// What an agent's program is started with to say whether it's signed
/// in, without asking anything.
pub fn sign_in_check(agent: Agent) -> &'static [&'static str] {
    match agent {
        Agent::ClaudeCode => &["auth", "status", "--json"],
        Agent::Codex => &["login", "status"],
        Agent::Antigravity => &["models"],
    }
}

/// Whether it's signed in, from how that ended (`worked`: without an
/// error) and all it printed. None, where it can't be told.
pub fn signed_in(agent: Agent, worked: bool, printed: &str) -> Option<bool> {
    let lower = printed.to_lowercase();
    match agent {
        Agent::ClaudeCode => {
            let said = (printed.find('{')).and_then(|from| serde_json::from_str::<Value>(&printed[from..]).ok())?;
            said["loggedIn"].as_bool()
        }
        Agent::Codex if lower.contains("not logged in") => Some(false),
        Agent::Codex => (worked && lower.contains("logged in")).then_some(true),
        Agent::Antigravity if lower.contains("please sign in") || lower.contains("not logged in") => Some(false),
        Agent::Antigravity => worked.then_some(true),
    }
}

/// What's typed in a terminal to sign an agent's program in: started
/// once, it asks.
pub fn sign_in_command(agent: Agent) -> &'static str {
    agent.program()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "http://127.0.0.1:7265/mcp/abcd2345";

    fn ask(agent: Agent, session: Option<&'static str>) -> Ask<'static> {
        Ask {
            agent,
            prompt: "A bee on a honeycomb",
            address: AT,
            session,
            brief: "Be brief.",
            tools: &["get_design", "add_shape"],
            home: Some("/Users/ana"),
            model: None,
            effort: None,
            role: None,
            picture: None,
        }
    }

    /// The teacher is run as the agent that works is, with nothing of
    /// the computer but the server; the server is told who it is, on its
    /// address; and each program that can be kept to a list of tools is
    /// kept to the teacher's.
    #[test]
    fn the_teacher_is_run_with_its_own_tools_and_says_who_it_is() {
        let teachers = ["get_design", "gui_guide", "teach"];
        let teacher = |agent| Ask {
            brief: TEACHER,
            tools: &teachers,
            role: Some(Role::Teacher),
            ..ask(agent, None)
        };
        let at = format!("{AT}?panel=1&role=teacher");

        let run = super::run(&teacher(Agent::ClaudeCode));
        let servers: Value = serde_json::from_str(after(&run.args, "--mcp-config")).unwrap();
        assert_eq!(servers["mcpServers"]["broidy"]["url"], at);
        assert!(run.args.contains(&"--strict-mcp-config".to_string()));
        assert_eq!(after(&run.args, "--tools"), "");
        assert_eq!(
            after(&run.args, "--allowedTools"),
            "mcp__broidy__get_design,mcp__broidy__gui_guide,mcp__broidy__teach"
        );
        // (Its brief, and after it the whole names its tools have in
        // this program, which the brief calls by their short ones: a
        // real teacher called `teach`, a tool it hasn't, in two trials
        // of nine on 2026-12-21, and lost four or five seconds to it.)
        let brief = after(&run.args, "--append-system-prompt");
        let (brief, names) = brief
            .split_once("\n\nYour tools' names\n")
            .expect("the names, after the brief");
        assert_eq!(brief, TEACHER);
        assert!(names.contains("mcp__broidy__teach"), "{names}");
        assert!(names.contains("begins with mcp__broidy__"), "{names}");
        assert!(names.chars().count() < 260, "{names}");
        assert!(
            !run.args
                .iter()
                .any(|arg| arg.contains("skip-perm") || arg.contains("bypass"))
        );

        let run = super::run(&teacher(Agent::Codex));
        assert!(run.args.contains(&format!("mcp_servers.broidy.url=\"{at}\"")));
        assert!(run.args.contains(&"features.computer_use=false".to_string()));
        assert!(run.input.starts_with(TEACHER));
        assert!(
            !run.args
                .iter()
                .any(|arg| arg.contains("bypass") || arg.contains("danger"))
        );

        let run = super::run(&teacher(Agent::Antigravity));
        let settings: Value = serde_json::from_str(after(&run.args, "--settings")).unwrap();
        assert_eq!(
            settings["permissions"]["allow"],
            json!([
                "mcp(broidy/get_design)",
                "mcp(broidy/gui_guide)",
                "mcp(broidy/teach)",
                "read_file(/Users/ana/.gemini/antigravity-cli/mcp/broidy)"
            ])
        );
        let denied = settings["permissions"]["deny"].as_array().unwrap();
        assert!(denied.contains(&json!("command(*)")) && denied.contains(&json!("write_file(*)")));
        let entry: Value = serde_json::from_str(&run.files[0].1).unwrap();
        assert_eq!(entry["mcpServers"]["broidy"]["serverUrl"], at);
        assert_eq!(
            entry["mcpServers"]["broidy"]["tools"],
            json!({"get_design": {"eager": true}, "gui_guide": {"eager": true}, "teach": {"eager": true}})
        );
        assert_eq!(run.files[1], ("AGENTS.md", TEACHER.to_string()));

        // The one that works says who it is too, and has the whole server.
        let work = Ask {
            role: Some(Role::Work),
            ..ask(Agent::ClaudeCode, None)
        };
        let run = super::run(&work);
        let servers: Value = serde_json::from_str(after(&run.args, "--mcp-config")).unwrap();
        assert_eq!(
            servers["mcpServers"]["broidy"]["url"],
            format!("{AT}?panel=1&role=work")
        );
        assert_eq!(after(&run.args, "--allowedTools"), "mcp__broidy");
    }

    /// With no model chosen the teacher works with a quick one that
    /// thinks little, where the program's models are known well enough
    /// to name one, so that a lesson starts sooner; a model that was
    /// chosen is the teacher's too, as hard as was chosen.
    #[test]
    fn the_teacher_works_with_a_quick_model_unless_one_was_chosen() {
        assert_eq!(teachers(Agent::ClaudeCode, None, None), (Some("sonnet"), Some("low")));
        assert_eq!(teachers(Agent::Codex, None, None), (None, Some("low")));
        assert_eq!(teachers(Agent::Antigravity, None, None), (None, Some("low")));
        // An effort chosen without a model is kept, with the quick one.
        assert_eq!(
            teachers(Agent::ClaudeCode, None, Some("high")),
            (Some("sonnet"), Some("high"))
        );
        assert_eq!(teachers(Agent::ClaudeCode, Some("opus"), None), (Some("opus"), None));
        assert_eq!(
            teachers(Agent::Codex, Some("gpt-6.2-sol"), Some("xhigh")),
            (Some("gpt-6.2-sol"), Some("xhigh"))
        );
        assert!(choices(Agent::ClaudeCode).iter().any(|(name, _)| *name == "sonnet"));
    }

    /// What the teacher is told first names no tool it hasn't, and the
    /// agent that works is told of the card and that lessons aren't its.
    #[test]
    fn each_brief_names_only_its_agents_own_tools() {
        let every: Vec<&str> = crate::tools::names();
        assert_eq!(every.len(), 80);
        let named = |brief: &str, tool: &str| {
            brief
                .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_'))
                .any(|word| word == tool)
        };
        for tool in &every {
            assert!(
                !named(TEACHER, tool) || Role::Teacher.has(tool),
                "the teacher's brief names {tool}"
            );
            assert!(
                !named(BRIEF, tool) || Role::Work.has(tool),
                "the work agent's brief names {tool}"
            );
        }
        for tool in [
            "teach",
            "gui_guide",
            "get_design",
            "check_design",
            "preview",
            "reference_shapes",
        ] {
            assert!(named(TEACHER, tool), "the teacher's brief doesn't say {tool}");
        }
        for word in [
            "`more`",
            "`from`",
            "`tip`",
            "`screen`",
            "Stitch",
            "Teaching Mode",
            "out of sight",
            "`draft`",
            "show_draft",
            "picture",
            "`practice`",
            "Split",
            "Update",
            "`reference_drawing`",
            "`captions`",
            "`from_part`",
            "Reference Image…",
            "ask the person for a picture",
            "simple shapes",
        ] {
            assert!(TEACHER.contains(word), "the teacher's brief doesn't say {word}");
        }
        assert!(BRIEF.contains("ask_teach_or_do") && BRIEF.contains("no lessons"));
        // (Nothing of what a later version has, and no tool that makes
        // a picture: there's none.)
        for later in ["video", "make_picture"] {
            assert!(!TEACHER.contains(later), "the teacher's brief says {later}");
            assert!(!BRIEF.contains(later), "the work agent's brief says {later}");
        }
    }

    /// The person waits until the first step is on the screen: the
    /// brief has the teacher get there in few calls. It isn't sent to
    /// read the guide a topic at a time (the window's own part of the
    /// brief has it whole), to look threads up, to try a lesson out
    /// first or to watch one play; a thread is one action, by its
    /// color; and what the person reads between two calls is in their
    /// language too.
    #[test]
    fn the_teachers_brief_has_the_first_step_shown_in_few_calls() {
        for said in [
            "Be quick",
            "two calls",
            "don't call gui_guide for that",
            "Don't look threads up (find_thread)",
            "Don't try a lesson out first",
            "never call gui_guide or get_design to watch a lesson play",
            "{\"thread\": \"#",
            "the first two or three steps at once, with `more`: true",
            "A first lesson is short",
            "any line you write between two calls",
            "`draft`, rarely",
            "Your turn ends there",
        ] {
            assert!(TEACHER.contains(said), "the teacher's brief doesn't say: {said}");
        }
        // (What sent it round the guide, a topic a call, and had it
        // read the screen again and again.)
        for sent in [
            "by_hand",
            "`tools`",
            "`places`",
            "`panels`",
            "read `screen` again",
            "Where what gets drawn matters",
            "After the lesson, look at what matters",
            "get_selection",
        ] {
            assert!(!TEACHER.contains(sent), "the teacher's brief still says: {sent}");
        }
    }

    /// What a teacher does with the turn it's given once a lesson that
    /// outlasted its call is over, and that a step is stopped where
    /// what it did didn't take: in a few lines of its brief.
    #[test]
    fn the_teachers_brief_says_what_the_look_at_a_lesson_is_for() {
        for said in [
            "When you're shown how a lesson came out",
            "judge it as the person would",
            "put it right once",
            "you're shown how it came out",
            "A step is stopped too where what it did didn't take",
            "never claim a thing was done that the answer doesn't say",
        ] {
            assert!(TEACHER.contains(said), "the teacher's brief doesn't say: {said}");
        }
        // (What it was told of a lesson let go, when nobody looked after.)
        assert!(!TEACHER.contains("and can ask you to put it right"));
    }

    /// The picture that goes with what's asked is in the message itself
    /// for the program that reads one so, with the message as that
    /// program reads them a line at a time; the others are asked as
    /// they were.
    #[test]
    fn a_picture_goes_in_the_message_where_the_program_reads_one() {
        let png = [0x89u8, b'P', b'N', b'G', 1, 2, 3];
        let ask = |agent, picture| Ask {
            agent,
            prompt: "Look at it.",
            address: "http://127.0.0.1:1/mcp/x",
            session: Some("s-1"),
            brief: "brief",
            tools: &["teach"],
            home: None,
            model: None,
            effort: None,
            role: Some(Role::Teacher),
            picture,
        };
        let run = super::run(&ask(Agent::ClaudeCode, Some(&png[..])));
        let at = run
            .args
            .iter()
            .position(|arg| arg == "--input-format")
            .expect("said how it's read");
        assert_eq!(run.args[at + 1], "stream-json");
        assert!(!run.input.trim_end().contains('\n'), "{}", run.input);
        let message: Value = serde_json::from_str(&run.input).expect("one message");
        assert_eq!(message["type"], "user");
        assert_eq!(message["message"]["role"], "user");
        let content = &message["message"]["content"];
        assert_eq!(content[0], json!({"type": "text", "text": "Look at it."}));
        assert_eq!(content[1]["type"], "image");
        assert_eq!(content[1]["source"]["type"], "base64");
        assert_eq!(content[1]["source"]["media_type"], "image/png");
        assert_eq!(content[1]["source"]["data"], crate::picture::base64(&png));
        assert!(pictured(Agent::ClaudeCode));
        // With none, it's asked as it was; and so are the others, with one.
        let plain = super::run(&ask(Agent::ClaudeCode, None));
        assert!(!plain.args.contains(&"--input-format".to_string()));
        assert_eq!(plain.input, "Look at it.");
        for agent in [Agent::Codex, Agent::Antigravity] {
            assert!(!pictured(agent));
            let (with, without) = (super::run(&ask(agent, Some(&png[..]))), super::run(&ask(agent, None)));
            assert_eq!((with.args, with.input), (without.args, without.input));
        }
    }

    /// A thing is pictured before it's drawn, and judged after as
    /// someone would see it who wasn't told what it is: a real teacher
    /// asked for a beach ball (2026-12-21) went from the name to a
    /// circle cut in six wedges, a clean drawing of a pie, and shown
    /// its picture said at once that it was as asked. The brief has the
    /// teacher say what the drawing will show before its first call,
    /// draw a thing as it's seen and not as it's built, and, shown how
    /// it came out, say what it would be taken for.
    #[test]
    fn the_teachers_brief_has_a_thing_pictured_before_its_drawn_and_seen_cold_after() {
        let (_, writing) = TEACHER.split_once("\nWriting the lesson\n").expect("that part");
        let (writing, _) = writing.split_once("\n\n").expect("ended by the next part");
        for said in [
            "Picture it first",
            "say in one sentence, in their language, what the drawing will show",
            "the marks that make it that thing and no other",
            "as it's seen, not as it's built",
        ] {
            assert!(
                writing.contains(said),
                "the brief doesn't say, of writing a lesson: {said}"
            );
        }
        let (_, looking) = (TEACHER.split_once("\nWhen you're shown how a lesson came out\n")).expect("that part");
        let (looking, _) = looking.split_once("\n\n").expect("ended by the next part");
        for said in [
            "someone who wasn't told what it's meant to be",
            "what would they say it is",
            "Begin your answer with that",
        ] {
            assert!(looking.contains(said), "the brief doesn't say, of the look: {said}");
        }
        // (No thing of the trials' is named: it's said of any drawing.)
        let lower = TEACHER.to_lowercase();
        let words: Vec<&str> = lower.split(|letter: char| !letter.is_alphabetic()).collect();
        for named in ["beach", "ball", "pie", "pizza"] {
            assert!(!words.contains(&named), "the brief names: {named}");
        }
    }

    /// The brief says how to draw well, in a few lines of how a lesson
    /// is written: exact shapes with their tools, other outlines point
    /// by point with how many points a curve needs, the freehand tools
    /// kept for lessons about freehand, parts side by side, an outline
    /// made from its shape. And nothing of it costs a call.
    #[test]
    fn the_teachers_brief_says_how_to_draw_well() {
        let (_, writing) = TEACHER.split_once("\nWriting the lesson\n").expect("that part");
        let (writing, _) = writing.split_once("\n\n").expect("ended by the next part");
        for said in [
            "Draw well",
            "an exact shape with its own tool (Ellipse, Rectangle, Polygon, Star)",
            "Curvature where any of it curves",
            "a second click where it has a corner",
            "the first point too, clicked twice before the next",
            "a click on the first point to close",
            "two corners with no point between them are joined straight",
            "the Pen only where every side is straight",
            "A round edge is never made of straight pieces",
            "no shape is laid under parts that cover it",
            "Only a small detail",
            "every 30° to 45°",
            "five for a half circle",
            "Running stitch, Satin stitch, Fill stitch, Brush and Blob Brush",
            "only for a lesson about drawing freehand",
            "Never to trace a shape that has an exact outline",
            "side by side",
            "twice as dense",
            "the Border tool and a click on it",
            "never traced by hand",
        ] {
            assert!(writing.contains(said), "the brief doesn't say: {said}");
        }
        assert!(
            !TEACHER.contains("A line by hand ("),
            "the brief offers freehand as a usual way"
        );
    }

    /// A lesson that draws a picture is as quick to its first step:
    /// the picture read, and its plan shown at once with the first
    /// captions. The brief doesn't send the teacher to read the design
    /// for the picture, to read the picture twice to better it, to
    /// draft it, or to look at the design once it's drawn.
    #[test]
    fn the_teachers_brief_has_a_pictures_first_step_shown_in_two_calls() {
        let (_, picture) = TEACHER
            .split_once("\nA lesson that draws a picture\n")
            .expect("its own part of the brief");
        let (picture, _) = picture.split_once("\n\n").expect("ended by the next part");
        for said in [
            "Two calls to its first step",
            "1. reference_shapes",
            "2. teach, at once",
            "the first two or three captions",
            "Read a picture once",
            "don't draft it",
            "the design's note",
            "ask the person for a picture",
            "simple shapes",
            "`from_part`",
        ] {
            assert!(
                picture.contains(said),
                "a picture's part of the brief doesn't say: {said}"
            );
        }
        for sent in [
            "get_design lists",
            "Look at the parts",
            "preview",
            "check_design",
            "three or four captions a call",
        ] {
            assert!(
                !picture.contains(sent),
                "a picture's part of the brief still says: {sent}"
            );
        }
        // (Short: the person waits while it's read.)
        assert!(picture.chars().count() < 2200, "{} letters", picture.chars().count());
    }

    #[test]
    fn each_agent_is_asked_for_a_model_and_an_effort_its_own_way_and_for_neither_unasked() {
        for agent in [Agent::ClaudeCode, Agent::Codex, Agent::Antigravity] {
            let unasked = run(&ask(agent, None)).args;
            assert!(
                !unasked
                    .iter()
                    .any(|arg| arg == "--model" || arg == "-m" || arg.contains("effort"))
            );
            assert!(!choices(agent).is_empty());
        }
        let with = |agent: Agent, model: &'static str| {
            let mut ask = ask(agent, Some("c-12"));
            (ask.model, ask.effort) = (Some(model), Some("high"));
            run(&ask)
        };
        let run = with(Agent::ClaudeCode, "sonnet");
        assert_eq!(
            (after(&run.args, "--model"), after(&run.args, "--effort")),
            ("sonnet", "high")
        );
        assert_eq!(after(&run.args, "--resume"), "c-12");
        // (Codex: a setting, with its -c before it, and the message still read.)
        let run = with(Agent::Codex, "gpt-6.1-sol");
        assert_eq!(after(&run.args, "-m"), "gpt-6.1-sol");
        let at = run
            .args
            .iter()
            .position(|arg| arg == "model_reasoning_effort=\"high\"")
            .unwrap();
        assert_eq!(run.args[at - 1], "-c");
        assert_eq!(run.args.last().map(String::as_str), Some("-"));
        // (Antigravity: before the message, which is the last thing.)
        let run = with(Agent::Antigravity, "Gemini 4 Carbon");
        assert_eq!(
            (after(&run.args, "--model"), after(&run.args, "--effort")),
            ("Gemini 4 Carbon", "high")
        );
        assert_eq!(&run.args[run.args.len() - 2..], ["-p", "A bee on a honeycomb"]);
    }

    #[test]
    fn claude_code_says_how_much_of_what_it_holds_the_conversation_takes_up() {
        let mut reader = Reader::new(Agent::ClaudeCode);
        let answer = json!({"type": "assistant", "message": {"model": "claude-haiku-5-5", "content": [{"type": "text", "text": "ok"}],
            "usage": {"input_tokens": 2, "cache_creation_input_tokens": 15102, "cache_read_input_tokens": 300, "output_tokens": 4}}});
        assert_eq!(reader.line(&answer.to_string()), [Told::Said("ok".to_string())]);
        let done = json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok", "num_turns": 1, "duration_ms": 2000,
            "modelUsage": {"claude-haiku-5-5": {"inputTokens": 1176, "contextWindow": 1000000}}});
        assert_eq!(
            reader.line(&done.to_string()),
            [
                Told::Used {
                    tokens: 15408,
                    of: 1000000
                },
                Told::Done(Some((1, 2.0)))
            ]
        );
        // Where it doesn't say how much it holds, nothing's told of it.
        let mut reader = Reader::new(Agent::ClaudeCode);
        reader.line(&answer.to_string());
        let bare = json!({"type": "result", "subtype": "success", "is_error": false, "result": "ok"});
        assert_eq!(reader.line(&bare.to_string()), [Told::Done(None)]);
    }

    fn after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let at = args
            .iter()
            .position(|arg| arg == flag)
            .unwrap_or_else(|| panic!("{flag} in {args:?}"));
        &args[at + 1]
    }

    #[test]
    fn claude_code_is_run_with_the_server_alone_and_reads_the_message() {
        let run = run(&ask(Agent::ClaudeCode, None));
        assert_eq!(&run.args[..4], ["-p", "--output-format", "stream-json", "--verbose"]);
        let servers: Value = serde_json::from_str(after(&run.args, "--mcp-config")).unwrap();
        assert_eq!(servers["mcpServers"]["broidy"], json!({"type": "http", "url": AT}));
        assert!(run.args.contains(&"--strict-mcp-config".to_string()));
        // None of its own tools, and the server's without asking.
        assert_eq!(after(&run.args, "--tools"), "");
        assert_eq!(after(&run.args, "--allowedTools"), "mcp__broidy");
        assert_eq!(after(&run.args, "--append-system-prompt"), "Be brief.");
        assert!(!run.args.contains(&"--resume".to_string()));
        assert_eq!(run.input, "A bee on a honeycomb");
        assert!(run.files.is_empty());
        // Going on with a conversation, it's told which.
        let run = super::run(&ask(Agent::ClaudeCode, Some("8279638c")));
        assert_eq!(after(&run.args, "--resume"), "8279638c");
    }

    #[test]
    fn codex_is_run_once_with_the_server_for_that_run_and_told_first_what_it_is() {
        let run = run(&ask(Agent::Codex, None));
        assert_eq!(&run.args[..3], ["exec", "--json", "--skip-git-repo-check"]);
        assert!(run.args.contains(&format!("mcp_servers.broidy.url=\"{AT}\"")));
        assert!(
            run.args
                .contains(&"mcp_servers.broidy.default_tools_approval_mode=\"approve\"".to_string())
        );
        assert!(run.args.contains(&"features.computer_use=false".to_string()));
        // Every setting has its -c before it, and the message is read.
        let settings = run.args.iter().filter(|arg| arg.contains('=')).count();
        assert_eq!(run.args.iter().filter(|arg| *arg == "-c").count(), settings);
        assert_eq!(run.args.last().map(String::as_str), Some("-"));
        assert_eq!(run.input, "Be brief.\n\nA bee on a honeycomb");
        // Going on, it's the conversation's, and isn't told again.
        let run = super::run(&ask(Agent::Codex, Some("0199a213")));
        assert_eq!(&run.args[..4], ["exec", "resume", "0199a213", "--json"]);
        assert_eq!(run.input, "A bee on a honeycomb");
    }

    #[test]
    fn antigravity_finds_the_server_in_its_folder_and_may_use_nothing_else() {
        let run = run(&ask(Agent::Antigravity, None));
        assert_eq!(&run.args[..3], ["--output-format", "stream-json", "--sandbox"]);
        let settings: Value = serde_json::from_str(after(&run.args, "--settings")).unwrap();
        assert_eq!(settings["agentMode"], "");
        assert_eq!(
            settings["permissions"]["allow"],
            json!([
                "mcp(broidy/*)",
                "read_file(/Users/ana/.gemini/antigravity-cli/mcp/broidy)"
            ])
        );
        let denied = settings["permissions"]["deny"].as_array().unwrap();
        assert!(denied.contains(&json!("command(*)")) && denied.contains(&json!("write_file(*)")));
        // The message is the last thing it's started with.
        assert_eq!(&run.args[run.args.len() - 2..], ["-p", "A bee on a honeycomb"]);
        assert_eq!(run.input, "");
        let [(servers, entry), (told, brief)] = &run.files[..] else {
            panic!("two files");
        };
        assert_eq!((*servers, *told), (".agents/mcp_config.json", "AGENTS.md"));
        let entry: Value = serde_json::from_str(entry).unwrap();
        assert_eq!(entry["mcpServers"]["broidy"]["serverUrl"], AT);
        assert_eq!(
            entry["mcpServers"]["broidy"]["tools"]["add_shape"],
            json!({"eager": true})
        );
        assert_eq!(brief, "Be brief.");
        // Going on, the conversation is named; and a message that
        // begins as a flag does is none.
        let mut again = ask(Agent::Antigravity, Some("c-12"));
        again.prompt = "-- smaller";
        let run = super::run(&again);
        assert_eq!(after(&run.args, "--conversation"), "c-12");
        assert_eq!(run.args.last().map(String::as_str), Some(" -- smaller"));
    }

    fn read(agent: Agent, lines: &[&str]) -> Vec<Told> {
        let mut reader = Reader::new(agent);
        let mut told: Vec<Told> = lines.iter().flat_map(|line| reader.line(line)).collect();
        told.extend(reader.close());
        told
    }

    #[test]
    fn what_claude_code_prints_is_a_session_what_it_says_its_steps_and_an_end() {
        let told = read(
            Agent::ClaudeCode,
            &[
                r#"{"type":"system","subtype":"init","session_id":"8279","tools":[]}"#,
                "not a message at all",
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Let me look."},{"type":"tool_use","id":"t1","name":"mcp__broidy__get_design","input":{"design":"Rose"}}]},"session_id":"8279"}"#,
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"{}"}]}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t2","name":"mcp__broidy__add_shape","input":{"kind":"circle","points":[1,2,3,4,5,6]}}]}}"#,
                r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t2","is_error":true,"content":[{"type":"text","text":"No such kind.\nTry another."}]}]}}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done: a bee."}]}}"#,
                r#"{"type":"result","subtype":"success","is_error":false,"result":"Done: a bee.","num_turns":3,"duration_ms":4200,"session_id":"8279"}"#,
            ],
        );
        assert_eq!(
            told,
            [
                Told::Session("8279".into()),
                Told::Said("Let me look.".into()),
                Told::Began {
                    id: "t1".into(),
                    tool: "get_design".into(),
                    given: "design: Rose".into()
                },
                Told::Ended {
                    id: "t1".into(),
                    failed: None
                },
                Told::Began {
                    id: "t2".into(),
                    tool: "add_shape".into(),
                    given: "kind: circle, points: 6 items".into()
                },
                Told::Ended {
                    id: "t2".into(),
                    failed: Some("No such kind.".into())
                },
                Told::Said("Done: a bee.".into()),
                Told::Done(Some((3, 4.2))),
            ]
        );
        // Where it failed, it's said why, or what it stopped at.
        let failed = |result: &str| read(Agent::ClaudeCode, &[result]);
        assert_eq!(
            failed(r#"{"type":"result","subtype":"success","is_error":true,"result":"Credit balance is too low"}"#),
            [Told::Failed(Failure::Said("Credit balance is too low".into()))]
        );
        assert_eq!(
            failed(r#"{"type":"result","subtype":"error_max_turns","is_error":false}"#),
            [Told::Failed(Failure::Stopped("error_max_turns".into()))]
        );
        assert_eq!(
            failed(
                r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#
            ),
            [Told::Failed(Failure::SignedOut)]
        );
        assert_eq!(
            failed(
                r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"No conversation found with session ID: 12"}"#
            ),
            [Told::Failed(Failure::Forgotten)]
        );
    }

    #[test]
    fn what_codex_prints_is_read_the_same() {
        let told = read(
            Agent::Codex,
            &[
                r#"{"type":"thread.started","thread_id":"0199a213"}"#,
                r#"{"type":"turn.started"}"#,
                r#"{"type":"item.started","item":{"id":"item_1","type":"mcp_tool_call","server":"broidy","tool":"get_design","arguments":{},"status":"in_progress"}}"#,
                r#"{"type":"item.completed","item":{"id":"item_1","type":"mcp_tool_call","server":"broidy","tool":"get_design","status":"completed","result":{"content":[{"type":"text","text":"{}"}]},"error":null}}"#,
                r#"{"type":"item.started","item":{"id":"item_2","type":"mcp_tool_call","tool":"add_text","arguments":"{\"text\":\"Ana\"}","status":"in_progress"}}"#,
                r#"{"type":"item.completed","item":{"id":"item_2","type":"mcp_tool_call","tool":"add_text","status":"failed","error":{"message":"No such font."}}}"#,
                r#"{"type":"error","message":"Reconnecting... 1/5"}"#,
                r#"{"type":"item.completed","item":{"id":"item_3","type":"agent_message","text":"A name in satin."}}"#,
                r#"{"type":"turn.completed","usage":{"input_tokens":24763,"output_tokens":122}}"#,
            ],
        );
        assert_eq!(
            told,
            [
                Told::Session("0199a213".into()),
                Told::Began {
                    id: "item_1".into(),
                    tool: "get_design".into(),
                    given: "".into()
                },
                Told::Ended {
                    id: "item_1".into(),
                    failed: None
                },
                Told::Began {
                    id: "item_2".into(),
                    tool: "add_text".into(),
                    given: "text: Ana".into()
                },
                Told::Ended {
                    id: "item_2".into(),
                    failed: Some("No such font.".into())
                },
                Told::Said("A name in satin.".into()),
                Told::Done(None),
            ]
        );
        assert_eq!(
            read(
                Agent::Codex,
                &[r#"{"type":"turn.failed","error":{"message":"model quota exceeded"}}"#]
            ),
            [Told::Failed(Failure::Said("model quota exceeded".into()))]
        );
    }

    #[test]
    fn what_antigravity_prints_a_piece_at_a_time_is_told_whole() {
        let told = read(
            Agent::Antigravity,
            &[
                r#"{"event":"init","conversation_id":"c-12","init":{"cwd":"/tmp","tools":[]}}"#,
                r#"{"event":"step_update","step_update":{"conversation_id":"c-12","step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"Let me "}}"#,
                r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"look."}}"#,
                r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_info":{"name":"call_mcp_tool","parameters":{"tool_name":"mcp_broidy_get_design","arguments":{"design":"Rose"}}}}}"#,
                r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_info":{"name":"call_mcp_tool","parameters":{"tool_name":"mcp_broidy_get_design","arguments":{"design":"Rose"}}}}}"#,
                r#"{"event":"step_update","step_update":{"step_index":2,"state":"DONE","step_type":"tool","tool_info":{"name":"call_mcp_tool","parameters":{"tool_name":"mcp_broidy_get_design"},"output":"{}"}}}"#,
                r#"{"event":"step_update","step_update":{"step_index":3,"state":"DONE","step_type":"tool","tool_name":"add_shape","tool_info":{"name":"add_shape","parameters":{},"error":{"type":"x","message":"No such kind."}}}}"#,
                r#"{"event":"step_update","step_update":{"step_index":4,"state":"ACTIVE","step_type":"agent_response","text_delta":"A rose."}}"#,
                r#"{"event":"result","result":{"conversation_id":"c-12","status":"SUCCESS","response":"A rose.","duration_seconds":12.5,"num_turns":2}}"#,
            ],
        );
        assert_eq!(
            told,
            [
                Told::Session("c-12".into()),
                Told::Said("Let me look.".into()),
                Told::Began {
                    id: "2".into(),
                    tool: "get_design".into(),
                    given: "design: Rose".into()
                },
                Told::Ended {
                    id: "2".into(),
                    failed: None
                },
                Told::Began {
                    id: "3".into(),
                    tool: "add_shape".into(),
                    given: "".into()
                },
                Told::Ended {
                    id: "3".into(),
                    failed: Some("No such kind.".into())
                },
                Told::Said("A rose.".into()),
                Told::Done(Some((2, 12.5))),
            ]
        );
        // With nothing said a piece at a time, what it answered is.
        assert_eq!(
            read(
                Agent::Antigravity,
                &[
                    r#"{"event":"result","result":{"status":"SUCCESS","response":"OK","num_turns":1,"duration_seconds":1.0}}"#
                ]
            ),
            [Told::Said("OK".into()), Told::Done(Some((1, 1.0)))]
        );
        assert_eq!(
            read(
                Agent::Antigravity,
                &[r#"{"event":"result","result":{"status":"ERROR","error":"authentication required"}}"#]
            ),
            [Told::Failed(Failure::SignedOut)]
        );
        assert_eq!(
            read(
                Agent::Antigravity,
                &[r#"{"event":"result","result":{"status":"CANCELED"}}"#]
            ),
            [Told::Failed(Failure::Stopped("canceled".into()))]
        );
    }

    #[test]
    fn what_a_tool_was_given_is_told_in_short() {
        let long = json!({"text": "a ".repeat(100)});
        let told = given(&long);
        assert!(told.chars().count() == GIVEN + 1 && told.ends_with('…'), "{told}");
        assert_eq!(
            given(&json!({"at": {"x": 1}, "angle": 30, "none": null})),
            "angle: 30, at: …"
        );
        assert_eq!(given(&json!("not named")), "");
        assert_eq!(tool_name("mcp__broidy__add_shape"), "add_shape");
        assert_eq!(tool_name("mcp_broidy_add_shape"), "add_shape");
        assert_eq!(tool_name("shell"), "shell");
    }

    #[test]
    fn each_agent_has_its_makers_installer_and_a_way_to_say_its_signed_in() {
        for agent in Agent::ALL {
            for os in [Os::Mac, Os::Windows, Os::Linux] {
                let ways = ways(agent, os);
                assert_eq!(ways[0].0, Way::Makers, "{agent:?} {os:?}");
                let (program, args) = installer(agent, os);
                let last = args.last().unwrap();
                match os {
                    Os::Windows => assert!(program == "powershell.exe" && last.ends_with(".ps1 | iex")),
                    _ => assert!(program == "/bin/sh" && last.contains("curl -fsSL https://") && args[0] == "-c"),
                }
            }
        }
        assert!(installer(Agent::Codex, Os::Mac).1[1].ends_with("| sh"));
        assert!(installer(Agent::ClaudeCode, Os::Linux).1[1].ends_with("| bash"));

        assert_eq!(sign_in_check(Agent::ClaudeCode), ["auth", "status", "--json"]);
        assert_eq!(signed_in(Agent::ClaudeCode, true, r#"{"loggedIn": true}"#), Some(true));
        assert_eq!(
            signed_in(Agent::ClaudeCode, false, "{\n \"loggedIn\": false\n}"),
            Some(false)
        );
        assert_eq!(signed_in(Agent::ClaudeCode, false, "no such command"), None);
        assert_eq!(signed_in(Agent::Codex, true, "Logged in using ChatGPT"), Some(true));
        assert_eq!(signed_in(Agent::Codex, false, "Not logged in"), Some(false));
        assert_eq!(signed_in(Agent::Codex, false, "error"), None);
        assert_eq!(signed_in(Agent::Antigravity, true, "gemini-4"), Some(true));
        assert_eq!(signed_in(Agent::Antigravity, false, "Please sign in."), Some(false));
    }
}
