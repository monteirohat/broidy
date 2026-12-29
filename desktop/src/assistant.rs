//! The Agent panel: an AI agent asked from inside the app.
//!
//! The agents are command-line programs made by others (Codex, Claude
//! Code, Antigravity). One is started in the background for each
//! message, told of Broidy's MCP server and of nothing else on the
//! computer, so what it does it does to the designs open here, as the
//! person watches; the panel shows what it says and each step it
//! takes. How each is started and read is the server crate's
//! ([`broidy_mcp::ask`]): this is the programs found and installed,
//! the one at work, the conversation, and the panel that shows them.
//!
//! The panel is one of the work area's (see [`crate::panels`]), closed
//! until its button in the tools' bar is pressed, and floating until
//! it's docked. In its head, in the title's place, the agent it talks
//! to, to choose another or Setup; then the chats there were, and a
//! new one. Setup shows the three agents, each to install with its
//! maker's own installer or to use, and how to install one from a
//! terminal. With an agent chosen and installed, it's the
//! conversation, and under it the field a message is written in.

use crate::agents;
use crate::assistant_words::{AssistantWords, Doing, Request};
use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::theme::{self, MEDIUM, SEMIBOLD, faded};
use crate::tutor;
use crate::widgets;
use crate::words::words;
use broidy_mcp::Role as Whose;
use broidy_mcp::ask::{self, Failure, Os, Reader, Told, Way};
use broidy_mcp::connect::Agent;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The agents, in the order they're offered.
pub const OFFERED: [Agent; 3] = [Agent::Codex, Agent::ClaudeCode, Agent::Antigravity];
/// The guide to setting an agent up.
pub const GUIDE: &str = "https://github.com/monteirohat/broidy/blob/main/docs/ai-assistant.md";
/// The longest an agent is let work on one message.
const LONGEST: Duration = Duration::from_secs(15 * 60);
/// How many chats are kept.
const CHATS_KEPT: usize = 50;
/// How long a program that's asked something short is waited for.
const PATIENCE: Duration = Duration::from_secs(8);
/// The room round what the panel shows.
const ROOM: f32 = 12.0;
/// How tall a row is, of what there is to ask for by a name.
const REQUEST: f32 = 40.0;
/// The bar under the message is this tall; and a picture attached to
/// the message is named over the message in a row this tall.
const BAR: f32 = 30.0;
const CHIP: f32 = 22.0;
/// The comments on the cloth that wait are listed over the message in
/// as many rows as this, in sight: the rest are a scroll away.
const NOTED_ROWS: usize = 3;

/// Where an agent comes among those there are, for what's kept of each.
fn place(agent: Agent) -> usize {
    Agent::ALL.iter().position(|other| *other == agent).unwrap_or(0)
}

/// A text with each `{name}` in it put in.
fn put(text: &str, with: &[(&str, &str)]) -> String {
    let mut text = text.to_string();
    for (name, value) in with {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// A text about an agent, with its names put in.
fn about(text: &str, agent: Agent) -> String {
    let said = &words().assistant;
    let terminal = if Os::HERE == Os::Mac {
        said.terminal.0
    } else {
        said.terminal.1
    };
    put(
        text,
        &[
            ("agent", agent.name()),
            ("maker", agent.maker()),
            ("program", agent.program()),
            ("account", said.accounts[place(agent)]),
            ("terminal", terminal),
        ],
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

// --- the programs --------------------------------------------------------------

/// The agents' programs found on this computer, and the folders a
/// program started from a terminal would find its own in.
#[derive(Clone, Debug, Default)]
struct Found {
    path: Option<OsString>,
    programs: [Option<PathBuf>; 3],
}

/// A program run to its end, and no longer than `limit`: whether it
/// ended without an error, and all it printed. None, where it couldn't
/// be started or didn't end.
fn asked(mut command: Command, limit: Duration) -> Option<(bool, String)> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let read = |stream: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut all = String::new();
            if let Some(mut stream) = stream {
                let mut bytes = Vec::new();
                let _ = stream.read_to_end(&mut bytes);
                all = String::from_utf8_lossy(&bytes).into_owned();
            }
            all
        })
    };
    let out = read(child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|err| Box::new(err) as Box<dyn Read + Send>));
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if began.elapsed() < limit => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let printed = format!("{}{}", out.join().unwrap_or_default(), err.join().unwrap_or_default());
    Some((status.success(), printed))
}

/// The folders a terminal looks for programs in: the app's own are
/// fewer where it's started from the desktop, and the agents are
/// installed where a terminal finds them.
pub(crate) fn terminals_path() -> Option<OsString> {
    if cfg!(windows) {
        return None;
    }
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/zsh".into());
    let mut command = Command::new(shell);
    command.args(["-ilc", "printf '__BROIDY__%s__BROIDY__' \"$PATH\""]);
    let (_, printed) = asked(command, PATIENCE)?;
    let path = printed.split("__BROIDY__").nth(1)?;
    (!path.is_empty()).then(|| path.into())
}

/// Where an agent's program is, among `folders`.
fn program_in(agent: Agent, folders: &[PathBuf]) -> Option<PathBuf> {
    let name = agent.program();
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_string()]
    };
    (folders.iter())
        .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
        .find(|file| file.is_file())
}

/// Looks for the agents' programs: where a terminal would, where the
/// app itself would, and where their installers put them.
fn find() -> Found {
    let path = terminals_path();
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut folders: Vec<PathBuf> = Vec::new();
    for listed in [path.clone(), std::env::var_os("PATH")].into_iter().flatten() {
        folders.extend(std::env::split_paths(&listed));
    }
    if let Some(home) = var("HOME").or(var("USERPROFILE")) {
        for under in [
            ".local/bin",
            ".claude/local",
            ".npm-global/bin",
            ".bun/bin",
            ".cargo/bin",
        ] {
            folders.push(home.join(under));
        }
    }
    if cfg!(windows) {
        folders.extend(var("APPDATA").map(|folder| folder.join("npm")));
        if let Some(local) = var("LOCALAPPDATA") {
            folders.push(local.join("Programs/OpenAI/Codex/bin"));
            folders.push(local.join("agy/bin"));
        }
    } else {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    Found {
        path,
        programs: Agent::ALL.map(|agent| program_in(agent, &folders)),
    }
}

/// A command for one of the agents' programs, which finds what it
/// needs where a terminal would, and opens no window of its own.
pub(crate) fn command(program: &Path, path: Option<&OsString>) -> Command {
    let mut command = Command::new(program);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000);
    }
    command
}

// --- a program at work ------------------------------------------------------------

/// What a program at work has printed.
enum Out {
    Line(String),
    /// What it says of itself, beside its work.
    Aside(String),
    /// It prints no more.
    Over,
}

/// Has every line of `stream` sent on, and the window drawn again for each.
fn read_lines(stream: impl Read + Send + 'static, to: Sender<Out>, aside: bool, ctx: egui::Context) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let out = if aside { Out::Aside(line) } else { Out::Line(line) };
            if to.send(out).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        if !aside {
            let _ = to.send(Out::Over);
            ctx.request_repaint();
        }
    });
}

/// Stops a program, and whatever it started.
pub(crate) fn stop(child: &mut Child) {
    // (One that's ended has no number of its own any more.)
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    #[cfg(unix)]
    {
        // (It was started in a group of its own, which goes by its number
        // with a minus before it: after `--`, or procps `kill` parses the
        // negative PGID as options. procps 4.0.2/4.0.4 reads -1234 as -1
        // — every process the user can signal — and -2345 as -2; procps
        // 3.3.17 reads any multi-digit PGID as 0, signaling Broidy's own
        // process group.)
        let _ = Command::new("/bin/kill")
            .args(["-TERM", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(windows)]
    {
        let _ = command(Path::new("taskkill"), None)
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// An agent at work on a message.
struct Turn {
    agent: Agent,
    child: Child,
    out: Receiver<Out>,
    reader: Reader,
    began: Instant,
    /// The last it said of itself, beside its work.
    asides: VecDeque<String>,
    /// It prints no more: since when.
    over: Option<Instant>,
    /// Which of the panel's two agents it is.
    role: Whose,
}

impl Turn {
    /// Starts an agent's program for a message, in a folder of its own.
    fn start(
        program: &Path,
        path: Option<&OsString>,
        folder: &Path,
        run: ask::Run,
        agent: Agent,
        ctx: &egui::Context,
    ) -> std::io::Result<Turn> {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an agent's program") {
            return Err(std::io::Error::other("a lesson being rehearsed starts no agent"));
        }
        std::fs::create_dir_all(folder)?;
        for (file, text) in &run.files {
            let file = folder.join(file);
            if let Some(within) = file.parent() {
                std::fs::create_dir_all(within)?;
            }
            std::fs::write(file, text)?;
        }
        let mut command = command(program, path);
        command
            .args(&run.args)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        let mut child = command.spawn()?;
        // What it's given to read, and no more.
        if let Some(mut input) = child.stdin.take() {
            let text = run.input;
            std::thread::spawn(move || {
                let _ = input.write_all(text.as_bytes());
            });
        }
        let (to, out) = channel();
        if let Some(stream) = child.stdout.take() {
            read_lines(stream, to.clone(), false, ctx.clone());
        }
        if let Some(stream) = child.stderr.take() {
            read_lines(stream, to, true, ctx.clone());
        }
        Ok(Turn {
            agent,
            child,
            out,
            reader: Reader::new(agent),
            began: Instant::now(),
            asides: VecDeque::new(),
            over: None,
            role: Whose::Work,
        })
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

/// An agent's program being installed, by its maker's installer.
struct Installing {
    agent: Agent,
    child: Child,
    out: Receiver<Out>,
    /// The last lines it printed.
    printed: VecDeque<String>,
    over: bool,
}

impl Drop for Installing {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

/// A line as it's read, without what a terminal is told beside it
/// (colors, the cursor's place), nor the arrows and dots it begins with.
pub(crate) fn plain(line: &str) -> String {
    let mut plain = String::new();
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '\u{1b}' {
            if letters.peek() == Some(&'[') {
                letters.next();
                for told in letters.by_ref() {
                    if told.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if !letter.is_control() {
            plain.push(letter);
        }
    }
    let begins = |c: char| c.is_whitespace() || "=>-•*·✓✔→▸".contains(c);
    plain.trim_start_matches(begins).trim().to_string()
}

// --- the conversation ---------------------------------------------------------------

/// A line of a chat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    /// What the person wrote.
    You(String),
    /// What the agent said.
    Said(String),
    /// A tool the agent used: what it was given, in short, and why it
    /// failed, if it did.
    Step {
        tool: String,
        given: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed: Option<String>,
        /// What it goes by while its turn lasts, and that it isn't over.
        #[serde(skip)]
        id: String,
        #[serde(skip)]
        running: bool,
    },
    Error(String),
    /// The agent's done: in how many turns and how long, where it said.
    Done(String),
    Info(String),
    /// A card the agent that works put, to ask whether the person would
    /// rather be shown how this is done or have it done: what for, and
    /// how it stands.
    Offer {
        task: String,
        #[serde(default)]
        state: Offer,
    },
    /// The card of a lesson the teacher gave: what the lesson goes by
    /// where it's kept, its title (none: just "Tutorial") and what the
    /// person had asked.
    Lesson {
        id: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        prompt: String,
    },
}

/// How a lesson's card stands: the app says, at each drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// Its lesson is the one that's open.
    Showing,
    /// It's kept, with so many steps, to open again.
    Kept(usize),
    /// It's no longer kept.
    Gone,
}

/// How a card that asks "teach me, or do it" stands. (One that was
/// never answered is read back as passed over.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Offer {
    /// Its two buttons wait.
    Open,
    /// One was pressed: the answer is the person's message under it.
    Answered,
    /// Something else was asked instead.
    #[default]
    Passed,
}

/// A chat with an agent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Chat {
    id: String,
    title: String,
    /// The agent it's with, by its key, and what that agent's
    /// conversation goes by, to go on with it.
    agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    updated: u64,
    lines: Vec<Line>,
    /// How much of what the agent holds at once the conversation took
    /// up when it last answered, in tokens, and how much that is: where
    /// the agent says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    used: Option<(u64, u64)>,
}

/// A chat that's kept, as the list of them has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Kept {
    id: String,
    title: String,
    agent: String,
    updated: u64,
    lines: usize,
}

/// The chats that are kept in a folder, the latest first.
fn kept_in(folder: &Path) -> Vec<Kept> {
    std::fs::read_to_string(folder.join("index.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keeps a chat in a folder, the latest of them; the oldest past what's
/// kept go.
fn keep(folder: &Path, chat: &Chat) {
    let _ = std::fs::create_dir_all(folder);
    let file = |id: &str| folder.join(format!("{id}.json"));
    if let Ok(text) = serde_json::to_string(chat) {
        let _ = crate::files::write_whole(&file(&chat.id), text.as_bytes());
    }
    let mut all = kept_in(folder);
    all.retain(|kept| kept.id != chat.id);
    all.insert(
        0,
        Kept {
            id: chat.id.clone(),
            title: chat.title.clone(),
            agent: chat.agent.clone(),
            updated: chat.updated,
            lines: chat.lines.len(),
        },
    );
    for gone in all.drain(CHATS_KEPT.min(all.len())..) {
        let _ = std::fs::remove_file(file(&gone.id));
    }
    if let Ok(text) = serde_json::to_string_pretty(&all) {
        let _ = crate::files::write_whole(&folder.join("index.json"), text.as_bytes());
    }
}

// --- the panel ------------------------------------------------------------------------

/// Something the panel asks of the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The MCP server running, for an agent to work through.
    Server,
    /// Everything for AI agents put away.
    TurnOff,
    /// These pictures laid on the design that's showing, for the agent
    /// to look at and draw over: answered with [`AssistantPanel::laid`].
    Lay(Vec<PathBuf>),
    /// So many of the comments on the cloth that waited went with the
    /// message just sent: the first so many, numbered as they were.
    CommentsSent(usize),
    /// A comment on the cloth that waits taken away, by its number.
    Uncomment(usize),
    /// A kept lesson opened again, by what it goes by.
    Reopen(String),
    /// A kept lesson opened without playing, for a video of it to be
    /// made: its card's Video….
    Film(String),
}

/// A picture attached to a message, laid on a design: the design, by
/// what an agent calls it and what it's called, and the picture there.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub design: String,
    pub title: String,
    pub reference: u64,
    pub name: String,
}

/// The most pictures a message has attached.
const MOST_ATTACHED: usize = 4;

/// The Agent panel, and what it keeps from one drawing to the next.
#[derive(Default)]
pub struct AssistantPanel {
    /// Where the server is reached, while it runs; and why it doesn't,
    /// where it was to and couldn't. The app says, at each drawing.
    pub address: Option<String>,
    pub server_failed: Option<String>,
    wanted: Vec<Wanted>,
    /// The server was asked for, for the message that waits.
    asked_server: bool,
    found: Option<Found>,
    finding: Option<Receiver<Found>>,
    /// Setup is shown, whatever agent is chosen.
    setup: bool,
    chat: Chat,
    draft: String,
    turn: Option<Turn>,
    /// A message that waits for the server to run.
    waiting: Option<String>,
    /// The pictures attached to the message being written; and those of
    /// the message that waits, until they're laid on the design.
    attached: Vec<PathBuf>,
    to_lay: Vec<PathBuf>,
    asked_to_lay: bool,
    installing: Option<Installing>,
    /// What's said under the agents, in Setup: why an installer
    /// stopped, or that its program isn't found yet.
    install_said: Option<String>,
    /// Whether each agent is signed in, where that's known.
    signed: [Option<bool>; 3],
    checking: Vec<(Agent, Receiver<Option<bool>>)>,
    /// Which runs of steps are shown whole: each by the line it begins at.
    unfolded: BTreeSet<usize>,
    /// How to install from a terminal is shown.
    terminal_shown: bool,
    /// What was copied just now, and when.
    copied: Option<(String, f64)>,
    /// The field is to have the keys.
    focus: bool,
    /// How tall what's written in the field is.
    field_tall: f32,
    /// What there is to ask for by a name is listed over the field.
    requests_shown: bool,
    /// What's written was put there: the field's caret goes after it.
    caret_to_end: bool,
    /// The agent's answered since the panel was last in sight.
    unread: bool,
    /// The panel was drawn, this time round; and the time before.
    seen: bool,
    in_sight: bool,
    /// Annotate is on: a click on the cloth puts a comment there for
    /// the agent. It's on while the chat is in sight, and was drawn the
    /// time before (`chatting`).
    annotating: bool,
    chatting: bool,
    /// The comments on the cloth that wait for the next message, each
    /// by its number and what it says; and what the agent is to be told
    /// of them with it. The app says, at each drawing.
    comments: Vec<(usize, String)>,
    comments_told: String,
    /// Teaching mode is on (the cap beside Send): every message is the
    /// teacher's. Never kept: it's off whenever the app starts.
    teaching: bool,
    /// The teacher's own conversation with the agent's program, and the
    /// agent it's with. It isn't kept with the chat: the teacher begins
    /// anew in a chat that's opened again.
    teachers: Option<(String, String)>,
    /// Which of the two the message that waits is for; and which had
    /// the last one, in this chat.
    waits_for: Option<Whose>,
    answers: Option<Whose>,
    /// The turns there have been in this chat, for each of the two to
    /// be told of the other's.
    pasts: Vec<tutor::Past>,
    /// The lesson that's open on the design in front, and the objects
    /// picked there, by their names. The app says, at each drawing.
    lesson: Option<tutor::Open>,
    picked: Vec<String>,
    /// The design in front, as the teacher is told of it with a
    /// message: the note, and what it was written of (the design's tab,
    /// how many changes it had had, its name).
    design: Option<((u64, u64, String), String)>,
    /// Whether the menus are the window's own, drawn along its top, as
    /// the teacher's brief says where they are. The app says.
    pub menus_in_window: bool,
    /// A card's button was pressed: the card, by its line, and whether
    /// it was Teach me.
    chosen: Option<(usize, bool)>,
    /// How many messages the person has sent, since the app started.
    asks: u64,
    /// How each lesson's card stands, by what the lesson goes by. The
    /// app says, at each drawing.
    cards: HashMap<String, Card>,
    /// A step of the lesson couldn't be shown, and the chat says so
    /// quietly: `teach` isn't marked as having failed for it.
    step_failed: bool,
    /// A question was sent from the lesson's bar: the chat's line it
    /// is, for its answer to be what's said after. And the answer, once
    /// the turn is over, for the bar to take (none: the teacher changed
    /// the lesson, or said nothing).
    from_bar: Option<usize>,
    bars_answer: Option<Option<String>>,
    /// The teacher's lesson is over, with nobody told how it came out:
    /// what the teacher is to be shown of it, in a turn of its own,
    /// once nothing else is at work ([`AssistantPanel::look_back`]).
    look: Option<Look>,
    /// The turn at work, or about to be, is that one; and one has begun
    /// that the app hasn't been told of yet.
    looking: bool,
    look_began: bool,
    /// How many such turns there have been since the person's message
    /// that was their so-manieth.
    looked: (u64, u8),
    /// The person stopped the agent since they last wrote.
    stopped: bool,
    /// The picture that goes with the message that waits.
    pictured: Option<Vec<u8>>,
}

/// What a teacher is shown of a lesson of its own that was over after
/// its call had been answered: Broidy's note of it, and a picture of
/// the design as it's sewn.
struct Look {
    shown: tutor::Looked,
    picture: Option<Vec<u8>>,
}

/// How many times a teacher is shown how its lessons came out, for one
/// message of the person's: once, and once more where what it put right
/// outlasted its call too.
pub const LOOKS: u8 = 2;

/// The most turns that are remembered, for one agent to be told of the
/// other's.
const PASTS: usize = 12;

impl AssistantPanel {
    /// The agent the panel talks to, where one was chosen.
    pub fn agent(&self, settings: &Settings) -> Option<Agent> {
        settings.assistant.as_deref().and_then(Agent::of)
    }

    /// Whether an agent is at work, and whether it's answered since the
    /// panel was last in sight.
    pub fn glance(&self) -> (bool, bool) {
        (self.turn.is_some() || self.waiting.is_some(), self.unread)
    }

    /// The agent there is to ask: the one the panel talks to, where
    /// its program is on the computer and isn't being installed. (The
    /// programs are looked for the first time it's asked, away from
    /// the window: none, until they're found.)
    pub fn ready(&mut self, ctx: &egui::Context, settings: &Settings) -> Option<Agent> {
        // (A rehearsing copy of the app has no agent: none is looked
        // for, and none is found.)
        if crate::rehearsal::on() {
            return None;
        }
        if self.found.is_none() && self.finding.is_none() {
            self.find(ctx);
        }
        let installing = self.installing.as_ref().map(|installing| installing.agent);
        (self.agent(settings)).filter(|agent| self.program(*agent).is_some() && installing != Some(*agent))
    }

    /// Asks the agent something that wasn't written in the field (the
    /// field keeps what's written there): `shown` in the chat, as the
    /// person's, and `asked` of the agent. False, with nothing asked,
    /// while the agent is at work.
    pub fn ask(&mut self, shown: String, asked: String, ctx: &egui::Context, settings: &mut Settings) -> bool {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an agent's program") {
            return false;
        }
        if self.turn.is_some() || self.waiting.is_some() {
            return false;
        }
        self.setup = false;
        let role = self.whose(&shown);
        self.pass_over();
        self.say(shown, asked, role);
        self.to_lay.clear();
        self.asked_to_lay = false;
        self.begin(ctx, settings);
        true
    }

    /// What the panel asks of the app, since it was last asked.
    pub fn wanted(&mut self) -> Vec<Wanted> {
        std::mem::take(&mut self.wanted)
    }

    /// The field is to have the keys, the next time it's drawn.
    pub fn focus(&mut self) {
        self.focus = true;
    }

    /// Whether Annotate is on.
    pub fn annotating(&self) -> bool {
        self.annotating
    }

    /// Turns Annotate on or off.
    pub fn annotates(&mut self, on: bool) {
        self.annotating = on;
    }

    /// The comments on the cloth that wait for the next message, each
    /// by its number and what it says, to list over the field; and what
    /// the agent's to be told of them when it's sent.
    pub fn comments_are(&mut self, listed: Vec<(usize, String)>, told: String) {
        (self.comments, self.comments_told) = (listed, told);
    }

    /// The agents' programs are looked for in these folders alone, and
    /// are started as they're found there. (For a test.)
    pub fn look_in(&mut self, folders: &[PathBuf]) {
        self.finding = None;
        self.found = Some(Found {
            path: None,
            programs: Agent::ALL.map(|agent| program_in(agent, folders)),
        });
    }

    /// What's written in the field, not yet sent.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// The lines of the chat that's showing.
    pub fn lines(&self) -> &[Line] {
        &self.chat.lines
    }

    /// Stops whatever's at work: an agent, an installer.
    pub fn stop_all(&mut self) {
        // (Stopped by the person, as far as the panel knows: nobody
        // looks back at a lesson after that, until they write again.)
        self.stopped |= self.turn.is_some() || self.waiting.is_some();
        (self.look, self.looking, self.pictured) = (None, false, None);
        self.stop_turn();
        self.from_bar = None;
        self.installing = None;
        self.waiting = None;
        self.to_lay.clear();
    }

    fn program(&self, agent: Agent) -> Option<&PathBuf> {
        self.found.as_ref()?.programs[place(agent)].as_ref()
    }

    fn path(&self) -> Option<&OsString> {
        self.found.as_ref()?.path.as_ref()
    }

    /// Looks for the agents' programs, away from the window.
    fn find(&mut self, ctx: &egui::Context) {
        if crate::rehearsal::on() {
            return;
        }
        let (to, finding) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = to.send(find());
            ctx.request_repaint();
        });
        self.finding = Some(finding);
    }

    /// Asks an agent's program whether it's signed in, away from the window.
    fn check(&mut self, agent: Agent, ctx: &egui::Context) {
        if crate::rehearsal::on() {
            return;
        }
        let Some(program) = self.program(agent).cloned() else {
            return;
        };
        if self.checking.iter().any(|(of, _)| *of == agent) {
            return;
        }
        let path = self.path().cloned();
        let (to, checking) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut command = command(&program, path.as_ref());
            command.args(ask::sign_in_check(agent));
            let signed = asked(command, PATIENCE).and_then(|(worked, printed)| ask::signed_in(agent, worked, &printed));
            let _ = to.send(signed);
            ctx.request_repaint();
        });
        self.checking.push((agent, checking));
    }

    /// The folder the app keeps its own files in, or the system's for
    /// what isn't kept.
    fn folder(settings: &Settings) -> PathBuf {
        (settings.folder()).unwrap_or_else(|| std::env::temp_dir().join("broidy"))
    }

    /// Does what there is to do between one drawing and the next: takes
    /// what the programs at work have printed, and starts what waits.
    /// Called at each drawing, whether or not the panel is in sight.
    pub fn tend(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        // (Nothing of an agent's is at work in a rehearsing copy of
        // the app, and nothing's to be seen to.)
        if crate::rehearsal::on() {
            return;
        }
        self.in_sight = std::mem::take(&mut self.seen);
        // (The chat out of sight, Annotate is off: the panel closed,
        // folded or put away, on Setup, the clean view.)
        if !std::mem::take(&mut self.chatting) {
            self.annotating = false;
        }
        if let Some(found) = self.finding.as_ref().and_then(|finding| finding.try_recv().ok()) {
            (self.found, self.finding) = (Some(found), None);
            if let Some(agent) = self.agent(settings) {
                self.check(agent, ctx);
            }
            // (An installer that's just ended has its program found, or not.)
            if let Some(said) = &self.install_said
                && said.is_empty()
            {
                let agent = self.agent(settings);
                let missing = agent.filter(|agent| self.program(*agent).is_none());
                self.install_said = missing.map(|agent| about(words().assistant.not_found_yet, agent));
            }
        }
        let mut signed = self.signed;
        self.checking.retain(|(agent, checking)| match checking.try_recv() {
            Ok(known) => {
                signed[place(*agent)] = known;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        self.signed = signed;
        self.tend_installer(ctx);
        self.tend_turn(ctx, settings);
        self.tend_look();
        if self.waiting.is_some() {
            self.begin(ctx, settings);
        }
    }

    /// The teacher's lesson is over, or has stopped on a step, and
    /// nobody was told how it came out: the call that gave it had been
    /// answered before (let go, the lesson outlasting what a call is
    /// held; or its steps taken with more to come that never came). The
    /// teacher is given a turn of its own to see it, with `note` and
    /// `picture`, once nothing else is at work. False, with nothing to
    /// come of it, where the turn isn't the teacher's to take: another
    /// of the two had the last word, the person stopped the agent since
    /// they wrote, the last turn came to nothing, they have something
    /// half written, or it has looked [`LOOKS`] times since their
    /// message already.
    pub fn look_back(&mut self, shown: tutor::Looked, picture: Option<Vec<u8>>) -> bool {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::on() {
            return false;
        }
        let failed = (self.chat.lines.iter().rev())
            .take_while(|line| !matches!(line, Line::You(_)))
            .any(|line| matches!(line, Line::Error(_)));
        let looked = if self.looked.0 == self.asks { self.looked.1 } else { 0 };
        if self.answers != Some(Whose::Teacher)
            || self.stopped
            || failed
            || !self.draft.trim().is_empty()
            || !self.attached.is_empty()
            || looked >= LOOKS
        {
            return false;
        }
        self.look = Some(Look { shown, picture });
        true
    }

    /// How many times the teacher has been shown how its lessons came
    /// out since the person last wrote.
    pub fn looked(&self) -> u8 {
        if self.looked.0 == self.asks { self.looked.1 } else { 0 }
    }

    /// The lesson a look was to be taken at is closed, or is the
    /// person's now: one that waits is let go.
    pub fn look_dropped(&mut self) {
        self.look = None;
    }

    /// Whether the teacher is looking at how its lesson came out, or
    /// about to.
    pub fn looking(&self) -> bool {
        self.looking && self.teachers_turn()
    }

    /// Whether such a turn has begun since this was last asked: for the
    /// lesson's bar to say so.
    pub fn look_began(&mut self) -> bool {
        std::mem::take(&mut self.look_began)
    }

    /// A look that waits begins once nothing else is at work: unless the
    /// person has begun to write meanwhile, which lets it go.
    fn tend_look(&mut self) {
        if self.look.is_none() || self.turn.is_some() || self.waiting.is_some() {
            return;
        }
        let Some(look) = self.look.take() else {
            return;
        };
        if !self.draft.trim().is_empty() || !self.attached.is_empty() || self.stopped {
            return;
        }
        self.looked = (self.asks, self.looked() + 1);
        let asked = (self.chat.lines.iter().rev()).find_map(|line| match line {
            Line::You(asked) => Some(asked.as_str()),
            _ => None,
        });
        let last = self.looked.1 >= LOOKS;
        let note = tutor::look_note(&look.shown, asked.unwrap_or_default(), look.picture.is_some(), last);
        // No message of the person's: a quiet line, and what's said
        // after it is the lesson's bar's to show, as an answer is.
        self.chat.lines.push(Line::Info(words().teach.looking_back.to_string()));
        (self.from_bar, self.bars_answer) = (Some(self.chat.lines.len()), None);
        (self.looking, self.look_began, self.pictured) = (true, true, look.picture);
        (self.waiting, self.asked_server, self.waits_for) = (Some(note), false, Some(Whose::Teacher));
        self.to_lay.clear();
        self.asked_to_lay = false;
    }

    fn tend_installer(&mut self, ctx: &egui::Context) {
        let said = &words().assistant;
        let Some(installing) = &mut self.installing else {
            return;
        };
        while let Ok(out) = installing.out.try_recv() {
            match out {
                Out::Line(line) | Out::Aside(line) => {
                    let line = plain(&line);
                    if !line.is_empty() {
                        installing.printed.push_back(line);
                        if installing.printed.len() > 40 {
                            installing.printed.pop_front();
                        }
                    }
                }
                Out::Over => installing.over = true,
            }
        }
        if !installing.over {
            return;
        }
        let Ok(Some(status)) = installing.child.try_wait() else {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        };
        let agent = installing.agent;
        if status.success() {
            // (Its program is looked for again: found, the agent is
            // there to use; not found, that's said.)
            self.install_said = Some(String::new());
            self.find(ctx);
        } else {
            let last: Vec<&str> = installing
                .printed
                .iter()
                .rev()
                .take(3)
                .rev()
                .map(String::as_str)
                .collect();
            self.install_said = Some(if last.is_empty() {
                about(said.installer_stopped, agent)
            } else {
                put(&about(said.installer_stopped_at, agent), &[("why", &last.join(" "))])
            });
        }
        self.installing = None;
    }

    fn tend_turn(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        let said = &words().assistant;
        let Some(turn) = &mut self.turn else {
            return;
        };
        let mut told = Vec::new();
        while let Ok(out) = turn.out.try_recv() {
            match out {
                Out::Line(line) => told.extend(turn.reader.line(&line)),
                Out::Aside(line) => {
                    let line = plain(&line);
                    if !line.is_empty() {
                        turn.asides.push_back(line);
                        if turn.asides.len() > 20 {
                            turn.asides.pop_front();
                        }
                    }
                }
                Out::Over => {
                    told.extend(turn.reader.close());
                    turn.over = Some(Instant::now());
                }
            }
        }
        let (agent, role) = (turn.agent, turn.role);
        for told in told {
            self.take(told, agent, role);
        }
        let Some(turn) = &mut self.turn else {
            return;
        };
        // Too long at it, it's stopped.
        if turn.began.elapsed() > LONGEST {
            let minutes = (LONGEST.as_secs() / 60).to_string();
            self.stop_turn();
            self.settle(false);
            self.answer_the_bar();
            (self.chat.lines).push(Line::Error(put(said.out_of_time, &[("n", &minutes)])));
            self.kept(settings);
            return;
        }
        let Some(over) = turn.over else {
            // (The time it's been at it is shown, a second at a time.)
            ctx.request_repaint_after(Duration::from_millis(500));
            return;
        };
        // It prints no more: it's over once it's gone, which it's given
        // a moment for.
        let status = match turn.child.try_wait() {
            Ok(Some(status)) => Some(status),
            Ok(None) if over.elapsed() < Duration::from_secs(2) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            _ => None,
        };
        let worked = status.is_none_or(|status| status.success());
        let last_aside = turn.asides.back().cloned();
        let code = status.and_then(|status| status.code());
        self.turn = None;
        self.looking = false;
        self.settle(worked);
        self.turned(role);
        self.answer_the_bar();
        let ended = (self.chat.lines.iter().rev())
            .take_while(|line| !matches!(line, Line::You(_)))
            .any(|line| matches!(line, Line::Done(_) | Line::Error(_)));
        if !ended {
            self.chat.lines.push(if worked {
                Line::Done(String::new())
            } else {
                Line::Error(last_aside.unwrap_or_else(|| {
                    let code = code.map_or("?".to_string(), |code| code.to_string());
                    put(&about(said.exited, agent), &[("n", &code)])
                }))
            });
        }
        // (After a turn that came to nothing, whether it's signed in
        // is asked again.)
        if matches!(self.chat.lines.last(), Some(Line::Error(_))) {
            self.check(agent, ctx);
        }
        if !self.in_sight {
            self.unread = true;
        }
        self.kept(settings);
    }

    /// Something an agent's program told is put in the chat.
    fn take(&mut self, told: Told, agent: Agent, role: Whose) {
        let said = &words().assistant;
        match told {
            // (Each of the two has a conversation of its own.)
            Told::Session(session) => match role {
                Whose::Work => {
                    self.chat.agent = agent.key().to_string();
                    self.chat.session = Some(session);
                }
                Whose::Teacher => self.teachers = Some((agent.key().to_string(), session)),
            },
            Told::Said(text) => self.chat.lines.push(Line::Said(text)),
            Told::Began { id, tool, given } => self.chat.lines.push(Line::Step {
                tool,
                given,
                failed: None,
                id,
                running: true,
            }),
            Told::Ended { id: ended, failed: why } => {
                let step = (self.chat.lines.iter_mut().rev())
                    .find(|line| matches!(line, Line::Step { id, running: true, .. } if *id == ended));
                let quietly = why.is_some() && self.step_failed;
                if let Some(Line::Step {
                    tool, failed, running, ..
                }) = step
                {
                    // (A step that couldn't be shown is said in a line of
                    // its own, quietly.)
                    let quietly = quietly && tool.as_str() == "teach";
                    (*failed, *running) = (why.filter(|_| !quietly), false);
                    self.step_failed &= !quietly;
                }
            }
            Told::Used { tokens, of } => self.chat.used = Some((tokens, of)),
            Told::Done(took) => {
                self.settle(true);
                let took = took.map(|(turns, seconds)| format!("{} · {} s", said.turns(turns), seconds.round()));
                self.chat.lines.push(Line::Done(took.unwrap_or_default()));
            }
            Told::Failed(failure) => {
                self.settle(false);
                let why = match failure {
                    Failure::Said(why) => why,
                    Failure::Stopped(at) => put(said.stopped_at, &[("why", &at)]),
                    Failure::SignedOut => {
                        self.signed[place(agent)] = Some(false);
                        about(said.not_signed_in, agent)
                    }
                    Failure::Forgotten => {
                        match role {
                            Whose::Work => self.chat.session = None,
                            Whose::Teacher => self.teachers = None,
                        }
                        about(said.forgotten, agent)
                    }
                };
                // (Said twice of one message, it's shown once.)
                let again = (self.chat.lines.iter().rev())
                    .take_while(|line| !matches!(line, Line::You(_)))
                    .any(|line| *line == Line::Error(why.clone()));
                if !again {
                    self.chat.lines.push(Line::Error(why));
                }
            }
        }
    }

    /// The steps that never ended are over: as they went, or failed.
    fn settle(&mut self, worked: bool) {
        for line in &mut self.chat.lines {
            if let Line::Step { running, failed, .. } = line
                && *running
            {
                *running = false;
                if !worked && failed.is_none() {
                    *failed = Some(String::new());
                }
            }
        }
    }

    /// The agent at work is stopped.
    fn stop_turn(&mut self) {
        if let Some(turn) = self.turn.take() {
            self.turned(turn.role);
        }
    }

    /// A turn is over: it's remembered, for the other agent to be told.
    fn turned(&mut self, role: Whose) {
        if let Some(past) = tutor::Past::of(role, &self.chat.lines) {
            self.pasts.push(past);
            let over = self.pasts.len().saturating_sub(PASTS);
            self.pasts.drain(..over);
        }
    }

    /// Whether teaching mode is on.
    pub fn teaching(&self) -> bool {
        self.teaching
    }

    /// Turns teaching mode on or off, as a press on the cap beside Send
    /// does. (For a trial of the teacher, in a window nobody presses.)
    pub fn teaches(&mut self, on: bool) {
        self.teaching = on;
    }

    /// How many messages the person has sent.
    pub fn asks(&self) -> u64 {
        self.asks
    }

    /// Whether the teacher is at work, or about to be.
    pub fn teachers_turn(&self) -> bool {
        (self.turn.as_ref()).map_or(
            self.waiting.is_some() && self.waits_for == Some(Whose::Teacher),
            |turn| turn.role == Whose::Teacher,
        )
    }

    /// The teacher's lesson has begun: its card is put in the chat,
    /// with what the person had asked. What the lesson goes by from
    /// here on.
    pub fn lesson_began(&mut self, title: Option<&str>, settings: &Settings) -> String {
        let id = crate::lessons::new_id();
        let asked = (self.chat.lines.iter().rev()).find_map(|line| match line {
            Line::You(asked) => Some(asked.trim().chars().take(300).collect::<String>()),
            _ => None,
        });
        self.chat.lines.push(Line::Lesson {
            id: id.clone(),
            title: title.unwrap_or_default().to_string(),
            prompt: asked.unwrap_or_default(),
        });
        self.kept(settings);
        id
    }

    /// The lessons that have a card in the chat, by what each goes by.
    pub fn carded(&self) -> Vec<String> {
        (self.chat.lines.iter())
            .filter_map(|line| match line {
                Line::Lesson { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The app says how each card stands.
    pub fn cards_are(&mut self, cards: HashMap<String, Card>) {
        self.cards = cards;
    }

    /// A step of the teacher's lesson couldn't be shown: said quietly
    /// in the chat, which step and why.
    pub fn step_failed(&mut self, step: usize, why: &str) {
        let said = words().teach.couldnt_step;
        let told = said.replacen("{}", &step.to_string(), 1).replacen("{}", why, 1);
        self.chat.lines.push(Line::Info(told.trim().to_string()));
        self.step_failed = self.turn.is_some();
    }

    /// The person ended the lesson while the teacher was still giving
    /// it: the teacher is stopped, and the chat says the lesson ended.
    pub fn lesson_ended(&mut self, settings: &Settings) {
        if !self.teachers_turn() {
            return;
        }
        self.stop_all();
        self.settle(true);
        self.from_bar = None;
        self.chat.lines.push(Line::Info(words().teach.lesson_ended.to_string()));
        self.kept(settings);
    }

    /// A question from the lesson's bar: a message of the chat, the
    /// teacher's, sent at once. Whatever the agent was at is stopped
    /// for it, and the chat says so; what's being written in the
    /// panel's own field stays there.
    pub fn ask_teacher(&mut self, question: &str, ctx: &egui::Context, settings: &mut Settings) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an agent's program") {
            return;
        }
        let question = question.trim().to_string();
        if question.is_empty() {
            return;
        }
        if self.turn.is_some() || self.waiting.is_some() {
            self.stop_all();
            self.settle(true);
            (self.chat.lines).push(Line::Info(words().teach.stopped_to_ask.to_string()));
        }
        self.setup = false;
        self.pass_over();
        self.say(question.clone(), question, Whose::Teacher);
        self.to_lay.clear();
        self.asked_to_lay = false;
        (self.from_bar, self.bars_answer) = (Some(self.chat.lines.len()), None);
        self.begin(ctx, settings);
    }

    /// The turn a question from the bar began is over: what the
    /// teacher said last is its answer; none, where it changed the
    /// lesson or gave another, or said nothing.
    fn answer_the_bar(&mut self) {
        let Some(from) = self.from_bar.take() else {
            return;
        };
        let after = self.chat.lines.get(from..).unwrap_or_default();
        let taught =
            (after.iter()).any(|line| matches!(line, Line::Step { tool, failed: None, .. } if tool == "teach"));
        let said = (after.iter().rev()).find_map(|line| match line {
            Line::Said(said) if !said.trim().is_empty() => Some(said.trim().to_string()),
            _ => None,
        });
        self.bars_answer = Some(said.filter(|_| !taught));
    }

    /// The answer to the question sent from the bar, once: whether
    /// there is one to take, and what it is.
    pub fn bars_answer(&mut self) -> Option<Option<String>> {
        self.bars_answer.take()
    }

    /// Whether a question from the bar is still with the teacher.
    pub fn bar_waits(&self) -> bool {
        self.from_bar.is_some()
    }

    /// The app says what a message is sent about: the lesson that's
    /// open on the design in front, and the objects picked there.
    pub fn sees(&mut self, lesson: Option<tutor::Open>, picked: Vec<String>) {
        (self.lesson, self.picked) = (lesson, picked);
    }

    /// And the design in front itself, for the teacher's note of it:
    /// which it is and how many changes it has had (`key`, none where
    /// no design is in front), and the note, written only where that's
    /// another than it was at the drawing before.
    pub fn sees_design(&mut self, key: Option<(u64, u64, String)>, note: impl FnOnce() -> String) {
        match key {
            None => self.design = None,
            Some(key) if self.design.as_ref().is_some_and(|(had, _)| *had == key) => {}
            Some(key) => self.design = Some((key, note())),
        }
    }

    /// Which of the two a message is for: the teacher while teaching
    /// mode is on, while a lesson is open on the design in front, and
    /// where the message asks to be taught; the one that works
    /// otherwise.
    fn whose(&self, text: &str) -> Whose {
        if self.teaching || self.lesson.is_some() || tutor::asks_to_be_taught(text) {
            Whose::Teacher
        } else {
            Whose::Work
        }
    }

    /// A card that still waited is passed over: something else was asked.
    fn pass_over(&mut self) {
        for line in &mut self.chat.lines {
            if let Line::Offer { state, .. } = line
                && *state == Offer::Open
            {
                *state = Offer::Passed;
            }
        }
    }

    /// The agent that works asks, with `ask_teach_or_do`, whether the
    /// person would rather be shown how `task` is done or have it done:
    /// a card is put in the chat, and the agent told to end its reply;
    /// or none is, and it's told why.
    pub fn offer(&mut self, task: &str) -> Result<String, String> {
        let told = |asked: bool, note: &str| Ok(serde_json::json!({"asked": asked, "note": note}).to_string());
        if self.turn.as_ref().map(|turn| turn.role) != Some(Whose::Work) {
            return Err(
                "Nobody's waiting on a card here: ask_teach_or_do is for a reply to a message in Broidy's Agent panel."
                    .into(),
            );
        }
        let lines = &self.chat.lines;
        let last = lines.iter().rposition(|line| matches!(line, Line::You(_)));
        let asks = last.is_some_and(|at| matches!(&lines[at], Line::You(text) if tutor::asks_to_be_taught(text)));
        // (A card they answered in the reply before their message.)
        let chose = last.is_some_and(|at| {
            (lines[..at].iter().rev())
                .take_while(|line| !matches!(line, Line::You(_)))
                .any(|line| {
                    matches!(
                        line,
                        Line::Offer {
                            state: Offer::Answered,
                            ..
                        }
                    )
                })
        });
        let open = (lines[last.map_or(0, |at| at + 1)..].iter())
            .any(|line| matches!(line, Line::Offer { state: Offer::Open, .. }));
        if self.teaching {
            return told(
                false,
                "Teaching Mode is on, so the person's messages are the teacher's already. No card was shown: end your reply.",
            );
        }
        if asks {
            return told(
                false,
                "Their message asks to be taught, and the teacher has it. No card was shown: end your reply.",
            );
        }
        if chose {
            return told(
                false,
                "They've just chosen on a card, so no other was shown. Do as they chose, without asking again.",
            );
        }
        if open {
            return told(
                false,
                "A card is already open for this request, so no other was shown. End your reply now.",
            );
        }
        self.chat.lines.push(Line::Offer {
            task: task.to_string(),
            state: Offer::Open,
        });
        told(
            true,
            "The card is shown. End your reply now, in a line at most: the person's choice is their next message.",
        )
    }

    /// A card's button was pressed: Teach me is the teacher's, Do it
    /// the agent's that works, whatever else would say whose. The
    /// button's word is the person's message; what's being written in
    /// the field stays there.
    fn choose_on_card(&mut self, at: usize, teach: bool, ctx: &egui::Context, settings: &mut Settings) {
        if self.turn.is_some() || self.waiting.is_some() {
            return;
        }
        let said = &words().teach;
        let Some(Line::Offer { task, state }) = self.chat.lines.get_mut(at) else {
            return;
        };
        if *state != Offer::Open {
            return;
        }
        *state = Offer::Answered;
        let (word, role, chose) = match teach {
            true => (said.teach_me, Whose::Teacher, "to be shown: show it in a lesson"),
            false => (
                said.do_it,
                Whose::Work,
                "to have it done: make the change now, without asking again",
            ),
        };
        let asked = format!(
            "[The person was asked whether they'd rather be shown how or have it done, for \"{task}\", and chose {chose}.]\n\n{word}"
        );
        self.say(word.to_string(), asked, role);
        self.to_lay.clear();
        self.asked_to_lay = false;
        self.begin(ctx, settings);
    }

    /// What an agent is told before a message: what the other of the
    /// two did since it last answered, and, the teacher, what's picked
    /// on the cloth, the design in front (so that it needn't read it
    /// before its first step) and the lesson that's open.
    fn told_first(&self, role: Whose) -> String {
        let mut told = String::new();
        if let Some(news) = tutor::handoff(&self.pasts, role) {
            told += &news;
            told += "\n\n";
        }
        // (The teacher alone: what the agent that works is asked is as
        // it was.)
        if role == Whose::Teacher && !self.picked.is_empty() {
            told += &format!("[Picked on the cloth now: {}.]\n\n", self.picked.join(", "));
        }
        if role == Whose::Teacher
            && let Some((_, note)) = &self.design
        {
            told += note;
            told += "\n\n";
        }
        // (Shown how its lesson came out, it's told of the lesson by
        // that note, in fewer words: its steps are its own.)
        if role == Whose::Teacher
            && !self.looking
            && let Some(open) = &self.lesson
        {
            told += &tutor::lesson_note(open);
            told += "\n\n";
        }
        told
    }

    /// The chat is kept, where chats are.
    fn kept(&mut self, settings: &Settings) {
        self.chat.updated = now();
        if let Some(folder) = settings.folder() {
            keep(&folder.join("chats"), &self.chat);
        }
    }

    /// Sends what's written to the agent.
    fn send(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        let text = self.draft.trim().to_string();
        if text.is_empty() || self.turn.is_some() || self.waiting.is_some() {
            return;
        }
        self.draft.clear();
        // (A request by its name is shown as it was written, and asked
        // of the agent in full.)
        let mut asked = words().assistant.asked(&text);
        // The comments on the cloth that wait go with it: the agent is
        // told each, and the chat says how many went. They're faded on
        // the cloth until the agent's done, and Annotate is off.
        let comments = std::mem::take(&mut self.comments).len();
        asked.push_str(&std::mem::take(&mut self.comments_told));
        // (Whose it is; and a card that waited is passed over.)
        let role = self.whose(&text);
        self.pass_over();
        self.say(text, asked, role);
        if comments > 0 {
            let went = words().assistant.comments_went(comments);
            self.chat.lines.push(Line::Info(went));
            self.wanted.push(Wanted::CommentsSent(comments));
            self.annotating = false;
        }
        (self.to_lay, self.asked_to_lay) = (std::mem::take(&mut self.attached), false);
        self.begin(ctx, settings);
    }

    /// A message of the person's in the chat (the chat's first names
    /// it), which waits to be asked of the agent as `asked`.
    fn say(&mut self, shown: String, asked: String, role: Whose) {
        if self.chat.id.is_empty() {
            let since = SystemTime::now().duration_since(UNIX_EPOCH);
            self.chat.id = format!("{:x}", since.map_or(0, |since| since.as_nanos()));
        }
        if self.chat.title.is_empty() {
            let first = shown.lines().next().unwrap_or_default();
            self.chat.title = first.chars().take(80).collect();
        }
        self.chat.lines.push(Line::You(shown));
        self.asks += 1;
        self.step_failed = false;
        // (Theirs is the last word: nobody looks back at a lesson given
        // before it, and what was stopped before it is no matter now.)
        (self.look, self.looking, self.stopped, self.pictured) = (None, false, false, None);
        // Where it isn't the one that had the last that answers, it's
        // said who does from here: in a new chat, only of the teacher.
        let before = self.answers.replace(role);
        if before != Some(role) && (before.is_some() || role == Whose::Teacher) {
            let said = &words().teach;
            let who = match role {
                Whose::Teacher => said.teacher_answers,
                Whose::Work => said.work_answers,
            };
            self.chat.lines.push(Line::Info(who.to_string()));
        }
        (self.waiting, self.asked_server, self.waits_for) = (Some(asked), false, Some(role));
    }

    /// Attaches a picture to the message being written: no more than a
    /// few, and each once.
    pub fn attach(&mut self, file: PathBuf) {
        if self.attached.len() < MOST_ATTACHED && !self.attached.contains(&file) {
            self.attached.push(file);
        }
    }

    /// The pictures attached to the message being written.
    pub fn attached(&self) -> &[PathBuf] {
        &self.attached
    }

    /// The pictures of the message that waits are on the design, or
    /// couldn't be put there (why, with the file's name): it's said in
    /// the chat, the agent is told where they are and how to look at
    /// them, and the message goes.
    pub fn laid(&mut self, laid: Vec<Result<Laid, (String, String)>>) {
        let said = &words().assistant;
        self.to_lay.clear();
        let mut on = Vec::new();
        for picture in laid {
            match picture {
                Ok(laid) => on.push(laid),
                Err((name, why)) => {
                    let why = put(said.not_attached, &[("name", &name), ("why", &why)]);
                    self.chat.lines.push(Line::Error(why));
                }
            }
        }
        if on.is_empty() {
            return;
        }
        let names: Vec<&str> = on.iter().map(|laid| laid.name.as_str()).collect();
        (self.chat.lines).push(Line::Info(format!("{}: {}", said.attached, names.join(", "))));
        if let Some(message) = &mut self.waiting {
            message.push_str("\n\n[Attached by the person, for you to look at:");
            for laid in &on {
                message.push_str(&format!(
                    " the picture \"{}\" is laid on the design {} (\"{}\") as reference {}, to draw over.",
                    laid.name, laid.design, laid.title, laid.reference
                ));
            }
            message.push_str(
                " Look with the preview tool, `references: true`; trace_reference makes shapes of one, \
                 and remove_reference takes one away when it's no longer wanted.]",
            );
        }
    }

    /// Starts the agent on the message that waits, once the server it
    /// works through is running.
    fn begin(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        let said = &words().assistant;
        let (Some(text), Some(agent)) = (self.waiting.clone(), self.agent(settings)) else {
            self.waiting = None;
            return;
        };
        // (What's attached is on the design before the agent is asked.)
        if !self.to_lay.is_empty() {
            if !std::mem::replace(&mut self.asked_to_lay, true) {
                self.wanted.push(Wanted::Lay(self.to_lay.clone()));
                ctx.request_repaint();
            }
            return;
        }
        let Some(address) = self.address.clone() else {
            if !self.asked_server {
                self.asked_server = true;
                self.wanted.push(Wanted::Server);
                ctx.request_repaint();
            } else {
                let why = self.server_failed.clone().unwrap_or_default();
                (self.chat.lines).push(Line::Error(put(said.server_down, &[("why", &why)])));
                self.waiting = None;
            }
            return;
        };
        self.waiting = None;
        let role = self.waits_for.take().unwrap_or(Whose::Work);
        let Some(program) = self.program(agent).cloned() else {
            (self.chat.lines).push(Line::Error(about(said.not_installed, agent)));
            return;
        };
        // (A conversation is gone on with by the agent it was with:
        // each of the two its own.)
        if self.chat.agent != agent.key() {
            self.chat.session = None;
        }
        self.chat.agent = agent.key().to_string();
        let session = match role {
            Whose::Work => self.chat.session.clone(),
            Whose::Teacher => (self.teachers.clone())
                .filter(|(with, _)| with == agent.key())
                .map(|(_, session)| session),
        };
        // Each has its own tools, of the server's, and is told first
        // what it is: the teacher has none that changes a design by
        // itself. It's quick and thinks little unless a model was
        // chosen, for a lesson to start sooner.
        let tools = broidy_mcp::offered_to(agents::HOLDS, role);
        let home = std::env::var("HOME").or(std::env::var("USERPROFILE")).ok();
        let model = settings.assistant_models.get(agent.key()).map(String::as_str);
        let effort = settings.assistant_efforts.get(agent.key()).map(String::as_str);
        // (The teacher's brief ends with what the window has and how
        // each thing is done by hand, whole: what it would otherwise
        // call for, a topic at a time, before its first step.)
        let teachers = crate::guide::teachers_brief(self.menus_in_window);
        let (brief, (model, effort)) = match role {
            Whose::Work => (ask::BRIEF, (model, effort)),
            Whose::Teacher => (teachers.as_str(), ask::teachers(agent, model, effort)),
        };
        let mut prompt = self.told_first(role) + &text;
        // (The picture goes in the message, for the program that reads
        // one there; another is told how to see the same.)
        let picture = self.pictured.take().filter(|_| role == Whose::Teacher);
        let picture = picture.filter(|_| ask::pictured(agent));
        if self.looking {
            let seen = match picture {
                Some(_) => tutor::Seen::With,
                None => tutor::Seen::ByPreview,
            };
            prompt = tutor::pictured(&prompt, seen);
        }
        let run = ask::run(&ask::Ask {
            agent,
            prompt: &prompt,
            address: &address,
            session: session.as_deref(),
            brief,
            tools: &tools,
            home: home.as_deref(),
            model,
            effort,
            role: Some(role),
            picture: picture.as_deref(),
        });
        // (Each in a folder of its own: what one is told first is a
        // file there, where its program reads it from one.)
        let mut folder = Self::folder(settings).join(match role {
            Whose::Work => "assistant",
            Whose::Teacher => "teacher",
        });
        if agent == Agent::Antigravity {
            folder = folder.join("antigravity");
        }
        match Turn::start(&program, self.path(), &folder, run, agent, ctx) {
            Ok(mut turn) => {
                turn.role = role;
                self.turn = Some(turn);
            }
            Err(why) => {
                let why = put(&about(said.not_started, agent), &[("why", &why.to_string())]);
                self.chat.lines.push(Line::Error(why));
            }
        }
    }

    /// A new chat: whatever's at work stops, and the agent begins a
    /// conversation of its own with the next message.
    fn new_chat(&mut self) {
        self.stop_all();
        self.chat = Chat::default();
        self.unfolded.clear();
        self.begin_anew();
    }

    /// Both agents begin anew: the teacher's conversation is let go,
    /// and nothing is remembered of who did what.
    fn begin_anew(&mut self) {
        (self.teachers, self.waits_for, self.answers, self.chosen) = (None, None, None, None);
        (self.from_bar, self.bars_answer, self.step_failed) = (None, None, false);
        (self.look, self.looking, self.look_began, self.stopped) = (None, false, false, false);
        self.pasts.clear();
    }

    /// Has the panel talk to this agent from now on: a new chat, where
    /// it's another.
    fn choose(&mut self, agent: Agent, ctx: &egui::Context, settings: &mut Settings) {
        if self.agent(settings) != Some(agent) && !self.chat.lines.is_empty() {
            self.new_chat();
        }
        settings.assists_with(agent.key());
        (self.setup, self.install_said) = (false, None);
        self.check(agent, ctx);
    }

    /// Starts an agent's maker's installer, away from the window.
    fn install(&mut self, agent: Agent, ctx: &egui::Context, settings: &mut Settings) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("an agent's program") {
            return;
        }
        let said = &words().assistant;
        settings.assists_with(agent.key());
        self.install_said = None;
        let (program, args) = ask::installer(agent, Os::HERE);
        let mut path = OsString::from("/usr/bin:/bin:/usr/sbin:/sbin");
        if let Some(own) = self.path().cloned().or(std::env::var_os("PATH")) {
            path.push(":");
            path.push(own);
        }
        let mut command = command(Path::new(program), (!cfg!(windows)).then_some(&path));
        command
            .args(args)
            .env("CODEX_NON_INTERACTIVE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        match command.spawn() {
            Ok(mut child) => {
                let (to, out) = channel();
                if let Some(stream) = child.stdout.take() {
                    read_lines(stream, to.clone(), false, ctx.clone());
                }
                if let Some(stream) = child.stderr.take() {
                    read_lines(stream, to, true, ctx.clone());
                }
                self.installing = Some(Installing {
                    agent,
                    child,
                    out,
                    printed: VecDeque::new(),
                    over: false,
                });
            }
            Err(why) => {
                self.install_said = Some(put(said.installer_not_started, &[("why", &why.to_string())]));
            }
        }
    }

    /// Opens a chat that was kept, to read it or go on with it.
    fn open(&mut self, id: &str, settings: &Settings) {
        let Some(folder) = settings.folder() else {
            return;
        };
        let read = std::fs::read_to_string(folder.join("chats").join(format!("{id}.json")));
        let Some(chat) = read.ok().and_then(|text| serde_json::from_str::<Chat>(&text).ok()) else {
            return;
        };
        self.stop_all();
        self.chat = chat;
        self.unfolded.clear();
        self.setup = false;
        // (It's gone on with by the agent that works: the teacher
        // begins anew in it. A card nobody answered was passed over.)
        self.begin_anew();
        self.pass_over();
        // With another agent now, it's said that this one starts anew.
        let said = &words().assistant;
        let with = Agent::of(&self.chat.agent);
        if let (Some(with), Some(now)) = (with, self.agent(settings))
            && with != now
        {
            let told = put(said.other_agent, &[("agent", with.name()), ("now", now.name())]);
            if self.chat.lines.last() != Some(&Line::Info(told.clone())) {
                self.chat.lines.push(Line::Info(told));
            }
        }
    }
}

// --- as it's drawn -----------------------------------------------------------------------

/// What the panel shows under its head.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Setup,
    /// The programs are still being looked for.
    Looking,
    Chat(Agent),
}

impl AssistantPanel {
    fn page(&self, settings: &Settings) -> Page {
        let agent = self.agent(settings);
        let installing = self.installing.as_ref().map(|installing| installing.agent);
        match agent {
            _ if self.setup => Page::Setup,
            None => Page::Setup,
            Some(_) if self.found.is_none() => Page::Looking,
            Some(agent) if self.program(agent).is_none() || installing == Some(agent) => Page::Setup,
            Some(_) if self.install_said.as_ref().is_some_and(|said| !said.is_empty()) => Page::Setup,
            Some(agent) => Page::Chat(agent),
        }
    }

    /// In the head, in the title's place: the agent the panel talks to,
    /// as a button that offers Setup and the agents.
    pub fn title(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let name = match self.page(settings) {
            Page::Setup => said.setup,
            Page::Looking | Page::Chat(_) => self.agent(settings).map_or(said.setup, Agent::name),
        };
        // (It leaves the head's buttons their room: four of them, 28
        // across and 2 apart, 8 from the edge. Where the name wouldn't
        // be whole after "Agent:", it stands alone.)
        let room = (ui.available_width() - (4.0 * 28.0 + 3.0 * 2.0 + 8.0) - 2.0).max(60.0);
        let font = theme::font(14.0, SEMIBOLD);
        let whole = (ui.painter()).layout_no_wrap(name.to_string(), font.clone(), colors.text);
        let before = (ui.painter()).layout_no_wrap(said.agent.to_string(), theme::regular(14.0), colors.text_secondary);
        let ends = 5.0 + 3.0 + 12.0 + 5.0;
        let before = (before.size().x + 5.0 + whole.size().x + ends <= room).then_some(before);
        let led = before.as_ref().map_or(0.0, |before| before.size().x + 5.0);
        let named = widgets::fitted(ui, name, font, colors.text, (room - led - ends).max(20.0));
        let wide = led + named.size().x + ends;
        let (rect, response) = ui.allocate_exact_size(vec2(wide, 26.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}: {name}", said.choose)));
        if ui.is_rect_visible(rect) {
            let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
            if open || response.hovered() {
                (ui.painter()).rect_filled(rect, CornerRadius::same(6), colors.quiet_fill());
            }
            let middle = rect.center().y;
            let mut x = rect.left() + 5.0;
            if let Some(before) = before {
                let at = pos2(x, middle - before.size().y / 2.0);
                x += before.size().x + 5.0;
                (ui.painter()).galley(at, before, colors.text_secondary);
            }
            (ui.painter()).galley(pos2(x, middle - named.size().y / 2.0), named.clone(), colors.text);
            x += named.size().x + 3.0;
            let arrow = Rect::from_center_size(pos2(x + 6.0, middle + 1.0), Vec2::splat(12.0));
            icons::paint(ui.painter(), Icon::Opened, arrow, colors.text_secondary);
        }
        let ctx = ui.ctx().clone();
        let page = self.page(settings);
        let chosen = self.agent(settings);
        egui::Popup::menu(&response).gap(4.0).show(|ui| {
            ui.set_min_width(170.0);
            if ui
                .add(egui::Button::new(said.setup).selected(page == Page::Setup))
                .clicked()
            {
                self.setup = true;
            }
            ui.separator();
            for agent in OFFERED {
                let on = page != Page::Setup && chosen == Some(agent);
                if ui.add(egui::Button::new(agent.name()).selected(on)).clicked() {
                    self.choose(agent, &ctx, settings);
                }
            }
        });
    }

    /// The panel's own buttons in its head, from the right: a new
    /// chat, and before it the chats there were.
    pub fn head(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let said = &words().assistant;
        let colors = theme::palette(ui.ctx());
        let any = !self.chat.lines.is_empty() || self.turn.is_some();
        let new = widgets::icon_button_when(ui, Icon::Add, said.new_chat, 28.0, any);
        if new.on_hover_text(said.new_chat_tip).clicked() {
            self.new_chat();
            self.focus = true;
        }
        let history = widgets::icon_button(ui, Icon::History, said.history, 28.0);
        let mut opened = None;
        egui::Popup::menu(&history)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .show(|ui| {
                ui.set_min_width(260.0);
                ui.set_max_width(300.0);
                let chats = (settings.folder()).map_or(Vec::new(), |folder| kept_in(&folder.join("chats")));
                if chats.is_empty() {
                    ui.label(egui::RichText::new(said.no_chats).color(colors.text_secondary));
                }
                let now = now();
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for chat in &chats {
                        let title = if chat.title.is_empty() {
                            said.untitled_chat
                        } else {
                            &chat.title
                        };
                        let short: String = title.chars().take(34).collect();
                        let cut = if short.len() < title.len() { "…" } else { "" };
                        let row = format!("{short}{cut}  ·  {}", said.ago(now.saturating_sub(chat.updated)));
                        let here = chat.id == self.chat.id;
                        let with = Agent::of(&chat.agent).map_or("", Agent::name);
                        let about = format!("{with} · {}", chat.lines);
                        if (ui.add(egui::Button::new(row).selected(here)).on_hover_text(about)).clicked() {
                            opened = Some(chat.id.clone());
                        }
                    }
                });
            });
        if let Some(id) = opened {
            self.open(&id, settings);
        }
    }

    /// What its menu has over where the panel goes: everything for AI
    /// agents turned off.
    pub fn menu(&mut self, ui: &mut Ui) {
        let said = &words().assistant;
        if ui.button(said.turn_off).on_hover_text(said.turn_off_tip).clicked() {
            self.wanted.push(Wanted::TurnOff);
        }
        ui.separator();
    }

    /// Under the head: Setup, or the chat with the agent that's chosen.
    pub fn show(&mut self, ui: &mut Ui, settings: &mut Settings) {
        (self.seen, self.unread) = (true, false);
        if self.found.is_none() && self.finding.is_none() {
            self.find(ui.ctx());
        }
        match self.page(settings) {
            Page::Setup => self.setup_page(ui, settings),
            Page::Looking => {
                let colors = theme::palette(ui.ctx());
                let room = ui.max_rect();
                let middle = Rect::from_center_size(room.center(), vec2(room.width() - 2.0 * ROOM, 60.0));
                let within = egui::UiBuilder::new()
                    .max_rect(middle)
                    .layout(Layout::top_down(Align::Center));
                let mut inside = ui.new_child(within);
                inside.add(egui::Spinner::new().size(18.0).color(colors.text_secondary));
                inside.add_space(10.0);
                widgets::quiet(&mut inside, words().assistant.looking, 12.0);
            }
            Page::Chat(agent) => self.chat_page(ui, agent, settings),
        }
    }

    // --- Setup ---

    fn setup_page(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical()
            .id_salt("assistant-setup")
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(ROOM as i8))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        ui.label(
                            egui::RichText::new(said.setup_title)
                                .font(theme::font(15.0, SEMIBOLD))
                                .color(colors.text),
                        );
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(
                            egui::RichText::new(said.setup_about)
                                .font(theme::regular(13.0))
                                .color(colors.text_secondary),
                        ));
                        ui.add_space(10.0);
                        self.guide(ui);
                        ui.add_space(10.0);
                        self.agents(ui, &ctx, settings);
                        if let Some(told) = self.install_said.clone().filter(|said| !said.is_empty()) {
                            ui.add_space(8.0);
                            callout(ui, &told, colors.warning);
                        }
                        ui.add_space(12.0);
                        self.by_terminal(ui, &ctx);
                        ui.add_space(14.0);
                        // At its foot, everything for AI agents turned off.
                        let off = ui.add(
                            egui::Label::new(
                                egui::RichText::new(said.turn_off)
                                    .font(theme::regular(12.0))
                                    .color(colors.text_secondary)
                                    .underline(),
                            )
                            .selectable(false)
                            .sense(Sense::click()),
                        );
                        off.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.turn_off));
                        if off
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(said.turn_off_tip)
                            .clicked()
                        {
                            self.wanted.push(Wanted::TurnOff);
                        }
                    });
            });
    }

    /// The way to the guide: a card with the accent round it.
    fn guide(&self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Link, true, said.guide_name));
        if ui.is_rect_visible(rect) {
            let corners = CornerRadius::same(10);
            if response.hovered() {
                ui.painter().rect_filled(rect, corners, colors.accent_wash_soft());
            }
            (ui.painter()).rect_stroke(rect, corners, Stroke::new(1.5, colors.accent), StrokeKind::Inside);
            let sign = Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(20.0));
            icons::paint(ui.painter(), Icon::Guide, sign, colors.accent);
            let from = pos2(rect.left() + 48.0, rect.center().y);
            let ink = colors.text;
            let title = theme::font(13.0, MEDIUM);
            widgets::words_at(
                ui,
                from - vec2(0.0, 9.0),
                Align2::LEFT_CENTER,
                said.guide_title,
                title,
                ink,
            );
            let about = theme::regular(13.0);
            widgets::words_at(
                ui,
                from + vec2(0.0, 9.0),
                Align2::LEFT_CENTER,
                said.guide_about,
                about,
                ink,
            );
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(GUIDE)
            .clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(GUIDE));
        }
    }

    /// The agents, a row each: whose it is or that it's installed, and
    /// the button that installs it or has the panel use it.
    fn agents(&mut self, ui: &mut Ui, ctx: &egui::Context, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        const ROW: f32 = 54.0;
        let (list, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0 * ROW), Sense::hover());
        let corners = CornerRadius::same(10);
        ui.painter().rect_filled(list, corners, colors.quiet_fill());
        let line = Stroke::new(1.0, colors.divider);
        (ui.painter()).rect_stroke(list, corners, line, StrokeKind::Inside);
        let busy = self.installing.is_some();
        // (The buttons are all as wide as the longer of their two words
        // needs, in whichever language, and no narrower than they were.)
        let wide = [said.use_it, said.install]
            .into_iter()
            .map(|word| {
                let font = theme::font(13.0, MEDIUM);
                (ui.painter())
                    .layout_no_wrap(word.to_string(), font, colors.text)
                    .size()
                    .x
                    + 20.0
            })
            .fold(70.0, f32::max);
        for (row, agent) in OFFERED.into_iter().enumerate() {
            let rect = Rect::from_min_size(list.min + vec2(0.0, row as f32 * ROW), vec2(list.width(), ROW));
            if row > 0 {
                ui.painter().hline(rect.x_range(), rect.top(), line);
            }
            let middle = rect.center().y;
            mark(ui, agent, pos2(rect.left() + 26.0, middle), 26.0);
            let installing = self.installing.as_ref().filter(|installing| installing.agent == agent);
            let found = self.program(agent).is_some();
            let under = match installing {
                Some(installing) => (installing.printed.iter().rev())
                    .find(|line| !line.starts_with("http"))
                    .cloned()
                    .unwrap_or_else(|| said.downloading.to_string()),
                None if found => said.installed.to_string(),
                None => format!("{} · {}", agent.maker(), said.accounts[place(agent)]),
            };
            let button = Rect::from_center_size(pos2(rect.right() - 12.0 - wide / 2.0, middle), vec2(wide, 28.0));
            let words_from = rect.left() + 48.0;
            let room = button.left() - 8.0 - words_from;
            // (Whose it is, where there's room for that before the
            // account it's signed in with.)
            let fits = |text: &str| {
                let font = theme::regular(12.0);
                (ui.painter())
                    .layout_no_wrap(text.to_string(), font, colors.text)
                    .size()
                    .x
                    <= room
            };
            let under = match installing.is_none() && !found && !fits(&under) {
                true => said.accounts[place(agent)].to_string(),
                false => under,
            };
            let name = theme::font(14.0, SEMIBOLD);
            widgets::words_at(
                ui,
                pos2(words_from, middle - 9.0),
                Align2::LEFT_CENTER,
                agent.name(),
                name,
                colors.text,
            );
            let under = widgets::fitted(ui, &under, theme::regular(12.0), colors.text_secondary, room);
            let at = pos2(words_from, middle + 9.0 - under.size().y / 2.0);
            ui.painter().galley(at, under, colors.text_secondary);

            if installing.is_some() {
                let spinner = Rect::from_center_size(button.center(), Vec2::splat(18.0));
                egui::Spinner::new().color(colors.text_secondary).paint_at(ui, spinner);
                let waits = ui.interact(
                    button,
                    egui::Id::unique(("assistant-installing", agent.key())),
                    Sense::hover(),
                );
                waits.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, said.installing));
                continue;
            }
            let (word, tip, solid) = match found {
                true => (said.use_it, said.use_tip, false),
                false => (said.install, said.install_tip, true),
            };
            // (None is installed while another is.)
            let enabled = found || (!busy && self.found.is_some());
            let sense = if enabled { Sense::click() } else { Sense::hover() };
            let response = ui.interact(button, egui::Id::unique(("assistant-agent", agent.key())), sense);
            let named = format!("{word} {}", agent.name());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &named));
            let share = if enabled { 1.0 } else { 0.35 };
            let round = CornerRadius::same(8);
            let (fill, ink) = match (solid, response.hovered()) {
                (true, true) => (faded(colors.accent, 0.9), colors.on_accent),
                (true, false) => (colors.accent, colors.on_accent),
                (false, true) => (colors.pressed_fill(), colors.text),
                (false, false) => (Color32::TRANSPARENT, colors.text),
            };
            ui.painter().rect_filled(button, round, faded(fill, share));
            if !solid {
                (ui.painter()).rect_stroke(
                    button,
                    round,
                    Stroke::new(1.0, faded(colors.text, 0.25)),
                    StrokeKind::Inside,
                );
            }
            let font = theme::font(13.0, MEDIUM);
            widgets::words_at(
                ui,
                button.center(),
                Align2::CENTER_CENTER,
                word,
                font,
                faded(ink, share),
            );
            if response.on_hover_text(about(tip, agent)).clicked() {
                match found {
                    true => self.choose(agent, ctx, settings),
                    false => self.install(agent, ctx, settings),
                }
            }
        }
    }

    /// How each agent is installed from a terminal, folded until it's
    /// asked for: every way with its command to copy, how it's signed
    /// in, and a button that looks for the programs again.
    fn by_terminal(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let (rect, fold) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        fold.widget_info(|| WidgetInfo::selected(Role::Button, true, self.terminal_shown, said.from_terminal));
        let arrow = if self.terminal_shown { Icon::Opened } else { Icon::Shut };
        let sign = Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), Vec2::splat(12.0));
        icons::paint(ui.painter(), arrow, sign, colors.text_secondary);
        let at = pos2(rect.left() + 26.0, rect.center().y);
        let ink = colors.text_secondary;
        widgets::words_at(
            ui,
            at,
            Align2::LEFT_CENTER,
            said.from_terminal,
            theme::regular(13.0),
            ink,
        );
        if fold.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.terminal_shown = !self.terminal_shown;
        }
        if !self.terminal_shown {
            return;
        }
        let time = ui.input(|input| input.time);
        for agent in OFFERED {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(agent.name())
                    .font(theme::font(13.0, SEMIBOLD))
                    .color(colors.text),
            );
            for (way, typed) in ask::ways(agent, Os::HERE) {
                ui.add_space(6.0);
                let how = match way {
                    Way::Makers => said.ways[0],
                    Way::Homebrew => said.ways[1],
                    Way::Npm => said.ways[2],
                    Way::WinGet => said.ways[3],
                };
                widgets::quiet(ui, how, 11.0);
                ui.add_space(3.0);
                egui::Frame::new()
                    .fill(colors.quiet_fill())
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(
                            egui::RichText::new(typed).font(theme::code(11.0)).color(colors.text),
                        ));
                    });
                ui.add_space(4.0);
                let just = (self.copied.as_ref()).is_some_and(|(what, when)| what == typed && time - when < 1.5);
                let word = if just { said.copied } else { said.copy };
                let copy = ui.add(
                    egui::Label::new(
                        egui::RichText::new(word)
                            .font(theme::font(12.0, MEDIUM))
                            .color(colors.accent),
                    )
                    .selectable(false)
                    .sense(Sense::click()),
                );
                copy.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}: {typed}", said.copy)));
                if copy.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    ui.ctx().copy_text(typed.to_string());
                    self.copied = Some((typed.to_string(), time));
                }
            }
            ui.add_space(6.0);
            ui.add(egui::Label::new(
                egui::RichText::new(about(said.then_sign_in, agent))
                    .font(theme::regular(12.0))
                    .color(colors.text_secondary),
            ));
        }
        ui.add_space(12.0);
        let again = widgets::capsule(ui, said.check_again, false, self.finding.is_none());
        if again.on_hover_text(said.check_again_tip).clicked() {
            self.install_said = None;
            self.find(ctx);
        }
    }

    // --- the chat ---

    fn chat_page(&mut self, ui: &mut Ui, agent: Agent, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let ctx = ui.ctx().clone();
        let room = ui.max_rect();
        self.chatting = true;
        let line = 18.0;
        let field_tall = self.field_tall.clamp(line, 5.0 * line);
        // (Two to a row, for each to keep its name and its button: the
        // comments on the cloth that wait, as many rows of them as there
        // are room for in sight, then the pictures.)
        let noted_tall = self.comments.len().div_ceil(2).min(NOTED_ROWS) as f32 * (CHIP + 6.0);
        let chips_tall = noted_tall + self.attached.len().div_ceil(2) as f32 * (CHIP + 6.0);
        // (Over them all, while teaching mode is on, a line that says so.)
        let mode_said = self.teaching.then(|| {
            let wide = room.width() - 2.0 * ROOM - 8.0;
            let said = words().teach.mode_on.to_string();
            (ui.painter()).layout(said, theme::regular(12.0), colors.text_secondary, wide)
        });
        let mode_tall = mode_said.map_or(0.0, |said| said.size().y + 6.0);
        let foot_tall = ROOM + mode_tall + chips_tall + field_tall + 8.0 + BAR + 10.0;
        let (over, foot) = room.split_top_bottom_at_y(room.bottom() - foot_tall);
        // Between them, what there is to ask for by a name: listed by
        // its button, and while a name is being written after a slash,
        // those that begin as it does.
        let naming = (self.draft.strip_prefix('/'))
            .filter(|name| !name.contains(char::is_whitespace))
            .map(str::to_lowercase);
        let listed: Vec<Request> = match &naming {
            Some(name) => said.asks_from(name),
            None if self.requests_shown => said.asks.to_vec(),
            None => Vec::new(),
        };
        let tray_tall = match listed.len() {
            0 => 0.0,
            some => (some as f32 * REQUEST).min(4.5 * REQUEST) + 9.0,
        };
        let (over, tray) = over.split_top_bottom_at_y((over.bottom() - tray_tall).max(over.top()));

        // Over the field, the chat: the latest of it in sight.
        let within = egui::UiBuilder::new()
            .max_rect(over)
            .layout(Layout::top_down(Align::Min));
        let mut chat = ui.new_child(within);
        chat.set_clip_rect(over.intersect(ui.clip_rect()));
        let signed_out = self.signed[place(agent)] == Some(false) && self.turn.is_none();
        if self.chat.lines.is_empty() && !signed_out {
            let middle = Rect::from_center_size(over.center(), vec2(over.width() - 4.0 * ROOM, 110.0));
            let within = egui::UiBuilder::new()
                .max_rect(middle)
                .layout(Layout::top_down(Align::Center));
            let mut inside = chat.new_child(within);
            let (sign, _) = inside.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            icons::paint(
                inside.painter(),
                Icon::Assistant,
                sign,
                faded(colors.text_secondary, 0.8),
            );
            inside.add_space(12.0);
            inside.add(egui::Label::new(
                egui::RichText::new(about(said.empty, agent))
                    .font(theme::regular(13.0))
                    .color(colors.text_secondary),
            ));
        } else {
            egui::ScrollArea::vertical()
                .id_salt("assistant-chat")
                .auto_shrink(false)
                .stick_to_bottom(true)
                .show(&mut chat, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(ROOM as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
                            self.transcript(ui);
                            if let Some(turn) = &self.turn {
                                let doing = (self.chat.lines.iter().rev())
                                    .find_map(|line| match line {
                                        Line::Step {
                                            tool, running: true, ..
                                        } => Some(said.doing(Doing::with(tool))),
                                        _ => None,
                                    })
                                    .unwrap_or(match turn.over {
                                        Some(_) => said.wrapping_up,
                                        None => said.doing(Doing::Working),
                                    });
                                let at = turn.began.elapsed().as_secs();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                                    widgets::quiet(ui, format!("{doing} · {}:{:02}", at / 60, at % 60), 12.0);
                                });
                            }
                            if signed_out {
                                self.sign_in(ui, agent, &ctx);
                            }
                        });
                });
        }
        if let Some((at, teach)) = self.chosen.take() {
            self.choose_on_card(at, teach, &ctx, settings);
        }

        // Under it, the field a message is written in, the pictures
        // attached to it named over it; and under the field a bar: at
        // its left what's added to a message (a picture, a request by
        // its name) and how much the conversation takes up, at its
        // right the model and effort asked for and the button that
        // sends the message: while the agent works, the one that stops
        // it.
        ui.painter().hline(
            (foot.left() + ROOM)..=(foot.right() - ROOM),
            foot.top() + 0.5,
            Stroke::new(1.0, colors.divider),
        );
        let bar = Rect::from_min_max(
            pos2(foot.left() + ROOM - 2.0, foot.bottom() - 10.0 - BAR),
            pos2(foot.right() - ROOM, foot.bottom() - 10.0),
        );
        let button = Rect::from_center_size(pos2(bar.right() - 15.0, bar.center().y), Vec2::splat(30.0));
        let adds = Rect::from_center_size(pos2(bar.left() + 14.0, bar.center().y), Vec2::splat(28.0));
        let lists = adds.translate(vec2(30.0, 0.0));
        let ring = Rect::from_center_size(pos2(lists.right() + 6.0 + 10.0, bar.center().y), Vec2::splat(20.0));
        // (Annotate, just before Send; and Teaching Mode before it.)
        let annotate = Rect::from_center_size(pos2(button.left() - 4.0 - 14.0, bar.center().y), Vec2::splat(28.0));
        let cap = annotate.translate(vec2(-32.0, 0.0));
        let top = foot.top() + ROOM + mode_tall;
        if self.teaching {
            let line = Rect::from_min_size(
                pos2(foot.left() + ROOM + 4.0, foot.top() + ROOM),
                vec2(foot.width() - 2.0 * ROOM - 8.0, mode_tall - 6.0),
            );
            let words = egui::RichText::new(words().teach.mode_on)
                .font(theme::regular(12.0))
                .color(colors.text_secondary);
            let within = egui::UiBuilder::new()
                .max_rect(line)
                .layout(Layout::top_down(Align::Min));
            let mut said = ui.new_child(within);
            said.add(egui::Label::new(words).wrap().selectable(false));
        }
        if !self.comments.is_empty() {
            let noted = Rect::from_min_size(
                pos2(foot.left() + ROOM + 2.0, top),
                vec2(foot.width() - 2.0 * ROOM - 4.0, noted_tall - 6.0),
            );
            self.noted(ui, noted);
        }
        if !self.attached.is_empty() {
            let chips = Rect::from_min_size(
                pos2(foot.left() + ROOM + 2.0, top + noted_tall),
                vec2(foot.width() - 2.0 * ROOM - 4.0, chips_tall - noted_tall - 6.0),
            );
            self.chips(ui, chips);
        }
        let field = Rect::from_min_max(
            pos2(foot.left() + ROOM + 4.0, top + chips_tall),
            pos2(foot.right() - ROOM - 4.0, bar.top() - 8.0),
        );
        let id = egui::Id::unique("assistant-prompt");
        let within = egui::UiBuilder::new()
            .max_rect(field)
            .layout(Layout::top_down(Align::Min));
        let mut inside = ui.new_child(within);
        inside.set_clip_rect(field.expand(2.0).intersect(ui.clip_rect()));
        let font = theme::regular(13.0);
        let output = egui::ScrollArea::vertical()
            .id_salt("assistant-prompt-rows")
            .max_height(5.0 * line)
            .show(&mut inside, |ui| {
                egui::TextEdit::multiline(&mut self.draft)
                    .id(id)
                    .font(font)
                    .text_color(colors.text)
                    .hint_text(egui::RichText::new(said.prompt_hint).color(colors.text_secondary))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(ui.available_width())
                    .desired_rows(1)
                    .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter))
                    .show(ui)
            })
            .inner;
        let typed = output.response.response.clone();
        typed.widget_info(|| {
            let mut told = WidgetInfo::text_edit(true, &self.draft, &self.draft, said.prompt_hint);
            told.label = Some(said.prompt.to_string());
            told
        });
        let tall = output.galley.rect.height().max(line);
        if (tall - self.field_tall).abs() > 0.5 {
            self.field_tall = tall;
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.focus) {
            typed.request_focus();
        }
        if std::mem::take(&mut self.caret_to_end) {
            let end = egui::text::CCursor::new(self.draft.chars().count());
            let mut state = output.state.clone();
            (state.cursor).set_char_range(Some(egui::text_selection::CCursorRange::one(end)));
            state.store(&ctx, id);
        }
        // (Something written is the list's to follow, or to leave.)
        if typed.changed() {
            self.requests_shown = false;
        }
        let mut entered =
            typed.has_focus() && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift);
        let _ = typed.on_hover_text(said.prompt_tip);

        // The list, and its button. A name chosen is written in the
        // field, a slash before it, for what's wanted to be written
        // after; Enter on part of a name writes the first that begins
        // so, where it would have sent.
        let mut chosen = None;
        if let (Some(name), Some(first)) = (&naming, listed.first())
            && entered
            && first.name != name
        {
            (chosen, entered) = (Some(first.name), false);
        }
        if !listed.is_empty() {
            chosen = chosen.or(self.requests(ui, tray, &listed));
        }
        // The bar: a picture attached (asked for, of the computer's files).
        let adding = egui::UiBuilder::new()
            .max_rect(adds)
            .layout(Layout::left_to_right(Align::Center));
        let mut at = ui.new_child(adding);
        let can_add = self.attached.len() < MOST_ATTACHED;
        let add = widgets::icon_button_when(&mut at, Icon::Add, said.attach, 28.0, can_add);
        if add.on_hover_text(said.attach_tip).clicked() {
            let pictures = broidy_engine::raster::FILE_EXTENSIONS;
            let asked = rfd::FileDialog::new().add_filter(words().pictures, &pictures);
            let barred = crate::rehearsal::bars("a dialog");
            for file in (!barred).then(|| asked.pick_files()).flatten().unwrap_or_default() {
                self.attach(file);
            }
            self.focus = true;
        }
        let used = self.chat.used.filter(|(_, of)| *of > 0);
        if let Some((tokens, of)) = used {
            self.ring(ui, ring, tokens, of);
        }
        let from = if used.is_some() { ring.right() } else { lists.right() };
        self.model_and_effort(ui, agent, from + 8.0, cap.left() - 8.0, bar.center().y, settings);
        // Teaching Mode: a cap, plain while it's off, white on the
        // teacher's blue while it's on. On, every message is the
        // teacher's, which shows how rather than does.
        let mode = &words().teach;
        let on = self.teaching;
        let pressed = ui.interact(cap, egui::Id::unique("assistant-cap"), Sense::click());
        pressed.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, mode.mode));
        let blue = crate::teacher::BLUE;
        let (disc, ink) = match (on, pressed.hovered()) {
            (true, false) => (Some(blue), Color32::WHITE),
            (true, true) => (Some(faded(blue, 0.85)), Color32::WHITE),
            (false, true) => (Some(colors.pressed_fill()), colors.text),
            (false, false) => (None, colors.text),
        };
        if let Some(disc) = disc {
            ui.painter().circle_filled(cap.center(), 14.0, disc);
        }
        icons::paint(
            ui.painter(),
            Icon::Cap,
            Rect::from_center_size(cap.center(), Vec2::splat(16.0)),
            ink,
        );
        if pressed.on_hover_text(mode.mode_hint).clicked() {
            self.teaching = !self.teaching;
        }
        // Annotate: on, a click on the cloth puts a comment there for
        // the agent, and a drag marks a box.
        let noting = egui::UiBuilder::new()
            .max_rect(annotate)
            .layout(Layout::left_to_right(Align::Center));
        let mut at = ui.new_child(noting);
        let pressed = widgets::icon_button_chosen(&mut at, Icon::Annotate, said.annotate, 28.0, self.annotating);
        let on = self.annotating;
        pressed.widget_info(|| WidgetInfo::selected(Role::Button, true, on, said.annotate));
        if pressed.on_hover_text(said.annotate_tip).clicked() {
            self.annotating = !self.annotating;
        }

        let listing = egui::UiBuilder::new()
            .max_rect(lists)
            .layout(Layout::left_to_right(Align::Center));
        let mut at = ui.new_child(listing);
        let shown = self.requests_shown || (naming.is_some() && !listed.is_empty());
        if widgets::icon_button_chosen(&mut at, Icon::Requests, said.requests, 28.0, shown).clicked() {
            self.requests_shown = !shown;
            if shown && naming.is_some() {
                self.draft.clear();
            }
            self.focus = true;
        }
        if self.requests_shown && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.requests_shown = false;
        }
        if let Some(name) = chosen {
            self.draft = format!("/{name} ");
            (self.requests_shown, self.focus, self.caret_to_end) = (false, true, true);
            ctx.request_repaint();
        }

        let working = self.turn.is_some() || self.waiting.is_some();
        let can_send = !self.draft.trim().is_empty();
        let (icon, name, enabled) = match working {
            true => (Icon::Stop, said.stop, true),
            false => (Icon::Up, said.send, can_send),
        };
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let pressed = ui.interact(button, egui::Id::unique("assistant-send"), sense);
        pressed.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        let (fill, ink) = match (working, can_send) {
            (true, _) => (colors.pressed_fill(), colors.text),
            (false, true) => (colors.accent, colors.on_accent),
            (false, false) => (colors.pressed_fill(), colors.text_secondary),
        };
        let fill = if pressed.hovered() && enabled {
            faded(fill, 0.85)
        } else {
            fill
        };
        ui.painter().circle_filled(button.center(), 15.0, fill);
        let across = if working { 11.0 } else { 16.0 };
        icons::paint(
            ui.painter(),
            icon,
            Rect::from_center_size(button.center(), Vec2::splat(across)),
            ink,
        );
        let pressed = pressed.on_hover_text(name).clicked();
        if working && pressed {
            self.stop_all();
            self.settle(false);
            self.chat.lines.push(Line::Info(said.stopped.to_string()));
            self.kept(settings);
        } else if !working && (pressed || entered) {
            self.send(&ctx, settings);
            self.focus = true;
        }
    }

    /// The pictures attached to the message being written, each named
    /// in a capsule with a button that takes it off again, two to a
    /// row.
    fn chips(&mut self, ui: &mut Ui, room: Rect) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let most = (room.width() - 6.0) / 2.0;
        let mut off = None;
        for (place, file) in self.attached.iter().enumerate() {
            let name = (file.file_name()).map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let shown = widgets::fitted(
                ui,
                &name,
                theme::regular(12.0),
                colors.text,
                most - 8.0 - 4.0 - 18.0 - 3.0,
            );
            let corner = room.min + vec2((place % 2) as f32 * (most + 6.0), (place / 2) as f32 * (CHIP + 6.0));
            let chip = Rect::from_min_size(corner, vec2(8.0 + shown.size().x + 4.0 + 18.0 + 3.0, CHIP));
            (ui.painter()).rect_filled(chip, CornerRadius::same((CHIP / 2.0) as u8), colors.quiet_fill());
            let at = pos2(chip.left() + 8.0, chip.center().y - shown.size().y / 2.0);
            ui.painter().galley(at, shown, colors.text);
            let cross = Rect::from_center_size(pos2(chip.right() - 3.0 - 9.0, chip.center().y), Vec2::splat(18.0));
            let within = egui::UiBuilder::new()
                .max_rect(cross)
                .layout(Layout::left_to_right(Align::Center));
            let mut inside = ui.new_child(within);
            let take_off = put(said.unattach, &[("name", &name)]);
            if widgets::icon_button(&mut inside, Icon::Close, &take_off, 18.0).clicked() {
                off = Some(place);
            }
        }
        if let Some(place) = off {
            self.attached.remove(place);
            self.focus = true;
        }
    }

    /// The comments on the cloth that wait for the message being
    /// written, each in a capsule: its number as on the cloth, what it
    /// says (whole, when it's hovered), and a button that takes it
    /// away. Two to a row, as many rows in sight as there's room for,
    /// the rest a scroll away.
    fn noted(&mut self, ui: &mut Ui, room: Rect) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let most = (room.width() - 6.0) / 2.0;
        let within = egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::top_down(Align::Min));
        let mut inside = ui.new_child(within);
        inside.set_clip_rect(room.expand(1.0).intersect(ui.clip_rect()));
        let mut off = None;
        egui::ScrollArea::vertical()
            .id_salt("assistant-comments")
            .max_height(room.height())
            .auto_shrink([false, true])
            .show(&mut inside, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
                for two in self.comments.chunks(2) {
                    let (row, _) = ui.allocate_exact_size(vec2(room.width(), CHIP), Sense::hover());
                    for (place, (number, text)) in two.iter().enumerate() {
                        let figures = number.to_string();
                        let shown = widgets::fitted(
                            ui,
                            text,
                            theme::regular(12.0),
                            colors.text,
                            most - 3.0 - 16.0 - 6.0 - 4.0 - 18.0 - 3.0,
                        );
                        let corner = row.min + vec2(place as f32 * (most + 6.0), 0.0);
                        let wide = 3.0 + 16.0 + 6.0 + shown.size().x + 4.0 + 18.0 + 3.0;
                        let chip = Rect::from_min_size(corner, vec2(wide, CHIP));
                        let corners = CornerRadius::same((CHIP / 2.0) as u8);
                        ui.painter().rect_filled(chip, corners, colors.quiet_fill());
                        let disc = pos2(chip.left() + 3.0 + 8.0, chip.center().y);
                        ui.painter().circle_filled(disc, 8.0, crate::canvas::AGENT);
                        let font = theme::font(10.0, theme::BOLD);
                        widgets::words_at(ui, disc, Align2::CENTER_CENTER, &figures, font, Color32::WHITE);
                        let at = pos2(disc.x + 8.0 + 6.0, chip.center().y - shown.size().y / 2.0);
                        ui.painter().galley(at, shown, colors.text);
                        let id = egui::Id::unique(("assistant-comment", *number));
                        let _ = ui.interact(chip, id, Sense::hover()).on_hover_text(text);
                        let cross =
                            Rect::from_center_size(pos2(chip.right() - 3.0 - 9.0, chip.center().y), Vec2::splat(18.0));
                        let within = egui::UiBuilder::new()
                            .max_rect(cross)
                            .layout(Layout::left_to_right(Align::Center));
                        let mut button = ui.new_child(within);
                        let take_off = said.uncomment(*number);
                        if widgets::icon_button(&mut button, Icon::Close, &take_off, 18.0).clicked() {
                            off = Some(*number);
                        }
                    }
                }
            });
        if let Some(number) = off {
            self.wanted.push(Wanted::Uncomment(number));
            self.comments.retain(|(each, _)| *each != number);
            self.comments_told.clear();
            self.focus = true;
        }
    }

    /// How much of what the agent holds at once the conversation takes
    /// up: a ring, filled round from the top as far as that, which says
    /// it in words when it's hovered.
    fn ring(&self, ui: &mut Ui, room: Rect, tokens: u64, of: u64) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let share = (tokens as f64 / of as f64).clamp(0.0, 1.0);
        let percent = ((share * 100.0).round() as usize).max(usize::from(tokens > 0));
        let says = put(
            said.used,
            &[
                ("percent", &percent.to_string()),
                ("tokens", &words().number(tokens as usize)),
                ("of", &words().number(of as usize)),
            ],
        );
        let response = ui.interact(room, egui::Id::unique("assistant-usage"), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, format!("{}: {says}", said.usage)));
        let (middle, round) = (room.center(), 6.5);
        (ui.painter()).circle_stroke(middle, round, Stroke::new(2.0, colors.divider));
        // (Nearly full, it's in the color that warns.)
        let ink = if share >= 0.9 { colors.warning } else { colors.accent };
        let steps = ((share * 48.0).ceil() as usize).max(1);
        let around: Vec<egui::Pos2> = (0..=steps)
            .map(|step| {
                let turn = (share * step as f64 / steps as f64 * std::f64::consts::TAU) as f32;
                middle + round * vec2(turn.sin(), -turn.cos())
            })
            .collect();
        (ui.painter()).add(egui::Shape::line(around, Stroke::new(2.0, ink)));
        response.on_hover_text(says);
    }

    /// The model and the effort the agent is asked for, as a button at
    /// the bar's right, before the one that sends: it says both (the
    /// model alone where no effort is asked for) and lists what there
    /// is to choose of each, the agent's own choice first. What's
    /// chosen is the agent's from the next message on, and is kept.
    fn model_and_effort(
        &mut self,
        ui: &mut Ui,
        agent: Agent,
        from: f32,
        to: f32,
        middle: f32,
        settings: &mut Settings,
    ) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let key = agent.key();
        let model = settings.assistant_models.get(key).cloned();
        let effort = settings.assistant_efforts.get(key).cloned();
        let models = ask::choices(agent);
        let model_said = (model.as_deref())
            .map(|model| (models.iter().find(|(id, _)| *id == model)).map_or(model, |(_, name)| name))
            .unwrap_or(said.agents_own);
        let effort_said = (effort.as_deref())
            .and_then(|effort| ask::EFFORTS.iter().position(|level| *level == effort))
            .map(|level| said.efforts[level]);
        let shown = match effort_said {
            Some(effort) => format!("{model_said} · {effort}"),
            None => model_said.to_string(),
        };
        let room = (to - from - 8.0 - 3.0 - 12.0 - 6.0).max(24.0);
        let words = widgets::fitted(ui, &shown, theme::font(12.0, MEDIUM), colors.text_secondary, room);
        let wide = 8.0 + words.size().x + 3.0 + 12.0 + 6.0;
        let chip = Rect::from_min_max(pos2(to - wide, middle - 13.0), pos2(to, middle + 13.0));
        let response = ui.interact(chip, egui::Id::unique("assistant-model"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}: {shown}", said.model_and_effort)));
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        if open || response.hovered() {
            (ui.painter()).rect_filled(chip, CornerRadius::same(6), colors.quiet_fill());
        }
        let at = pos2(chip.left() + 8.0, middle - words.size().y / 2.0);
        let after = at.x + words.size().x + 3.0;
        ui.painter().galley(at, words, colors.text_secondary);
        let arrow = Rect::from_center_size(pos2(after + 6.0, middle + 1.0), Vec2::splat(12.0));
        icons::paint(ui.painter(), Icon::Opened, arrow, colors.text_secondary);
        let response = response.on_hover_text(said.model_and_effort);
        egui::Popup::menu(&response)
            .align(egui::RectAlign::TOP_END)
            .gap(4.0)
            .show(|ui| {
                ui.set_min_width(180.0);
                widgets::quiet(ui, said.model, 11.0);
                if ui
                    .add(egui::Button::new(said.agents_own).selected(model.is_none()))
                    .clicked()
                {
                    settings.assists_on(key, None);
                }
                for (id, name) in models {
                    let on = model.as_deref() == Some(*id);
                    if ui.add(egui::Button::new(*name).selected(on)).clicked() {
                        settings.assists_on(key, Some(id));
                    }
                }
                ui.separator();
                widgets::quiet(ui, said.effort, 11.0);
                if ui
                    .add(egui::Button::new(said.agents_own).selected(effort.is_none()))
                    .clicked()
                {
                    settings.assists_at(key, None);
                }
                for (level, name) in ask::EFFORTS.iter().zip(said.efforts) {
                    let on = effort.as_deref() == Some(*level);
                    if ui.add(egui::Button::new(name).selected(on)).clicked() {
                        settings.assists_at(key, Some(level));
                    }
                }
            });
    }

    /// What there is to ask for by a name, listed over the field: each
    /// a row to press, its name after a slash and under it what it's
    /// for. Gives the one that's pressed.
    fn requests(&mut self, ui: &mut Ui, tray: Rect, listed: &[Request]) -> Option<&'static str> {
        let colors = theme::palette(ui.ctx());
        ui.painter().hline(
            (tray.left() + ROOM)..=(tray.right() - ROOM),
            tray.top() + 0.5,
            Stroke::new(1.0, colors.divider),
        );
        let room = Rect::from_min_max(tray.min + vec2(6.0, 5.0), tray.max - vec2(6.0, 4.0));
        let within = egui::UiBuilder::new()
            .max_rect(room)
            .layout(Layout::top_down(Align::Min));
        let mut list = ui.new_child(within);
        list.set_clip_rect(room.intersect(ui.clip_rect()));
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("assistant-requests")
            .auto_shrink(false)
            .show(&mut list, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for request in listed {
                    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), REQUEST), Sense::click());
                    let named = format!("/{}", request.name);
                    response
                        .widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{named}, {}", request.about)));
                    if response.clicked() {
                        chosen = Some(request.name);
                    }
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    if response.hovered() {
                        (ui.painter()).rect_filled(row, CornerRadius::same(6), colors.quiet_fill());
                    }
                    let from = row.left() + 8.0;
                    let name = theme::code(12.0);
                    widgets::words_at(
                        ui,
                        pos2(from, row.top() + 12.0),
                        Align2::LEFT_CENTER,
                        &named,
                        name,
                        colors.text,
                    );
                    let wide = row.width() - 16.0;
                    let about = widgets::fitted(ui, request.about, theme::regular(12.0), colors.text_secondary, wide);
                    let at = pos2(from, row.top() + 28.0 - about.size().y / 2.0);
                    ui.painter().galley(at, about, colors.text_secondary);
                    response.on_hover_text(request.ask);
                }
            });
        chosen
    }

    /// The chat's lines, one under the other; the steps that follow one
    /// another as one line, to be unfolded.
    fn transcript(&mut self, ui: &mut Ui) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let lines = self.chat.lines.clone();
        let mut at = 0;
        while at < lines.len() {
            match &lines[at] {
                Line::You(text) => {
                    egui::Frame::new()
                        .fill(colors.accent_wash_soft())
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(
                                egui::RichText::new(text).font(theme::regular(13.0)).color(colors.text),
                            ));
                        });
                }
                Line::Said(text) => {
                    ui.add(egui::Label::new(
                        egui::RichText::new(text).font(theme::regular(13.0)).color(colors.text),
                    ));
                }
                Line::Error(text) => callout(ui, text, colors.warning),
                Line::Done(took) => {
                    let told = if took.is_empty() {
                        said.done.to_string()
                    } else {
                        format!("{} · {took}", said.done)
                    };
                    widgets::quiet(ui, told, 12.0);
                }
                Line::Info(text) => {
                    ui.add(egui::Label::new(
                        egui::RichText::new(text)
                            .font(theme::regular(12.0))
                            .color(colors.text_secondary),
                    ));
                }
                Line::Step { .. } => {
                    let run = lines[at..]
                        .iter()
                        .take_while(|line| matches!(line, Line::Step { .. }))
                        .count();
                    self.steps(ui, at, &lines[at..at + run]);
                    at += run - 1;
                }
                Line::Offer {
                    state: Offer::Passed, ..
                } => {
                    widgets::quiet(ui, words().teach.offered_earlier, 12.0);
                }
                Line::Offer { task, state } => self.offered(ui, at, task, *state == Offer::Open),
                Line::Lesson { id, title, prompt } => self.lesson_card(ui, id, title, prompt),
            }
            at += 1;
        }
    }

    /// The card that asks whether to be shown how or to have it done:
    /// the question, what it's about, and, until one is pressed, its
    /// two buttons, which wait for the agent to be done.
    fn offered(&mut self, ui: &mut Ui, at: usize, task: &str, open: bool) {
        let colors = theme::palette(ui.ctx());
        let said = &words().teach;
        let working = self.turn.is_some() || self.waiting.is_some();
        egui::Frame::new()
            .stroke(Stroke::new(1.0, colors.divider))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                two_lines(ui, said.card_question, theme::font(13.0, MEDIUM), colors.text);
                two_lines(ui, task, theme::regular(12.0), colors.text_secondary);
                if !open {
                    return;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for (word, teach) in [(said.teach_me, true), (said.do_it, false)] {
                        let pressed = card_button(ui, word, teach, !working);
                        let pressed = match working {
                            true => pressed.on_hover_text(said.once_done),
                            false => pressed,
                        };
                        if pressed.clicked() && !working {
                            self.chosen = Some((at, teach));
                        }
                    }
                });
            });
    }

    /// A lesson's card: "Tutorial" and its title, what was asked, in
    /// quotes, how it stands, and, where it's kept and not the one
    /// that's open, the button that opens it again.
    fn lesson_card(&mut self, ui: &mut Ui, id: &str, title: &str, prompt: &str) {
        let colors = theme::palette(ui.ctx());
        let said = &words().teach;
        let stands = self.cards.get(id).copied().unwrap_or(Card::Gone);
        egui::Frame::new()
            .stroke(Stroke::new(1.0, colors.divider))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                let heading = match title.is_empty() {
                    true => said.lesson_word.to_string(),
                    false => format!("{}: {title}", said.lesson_word),
                };
                ui.horizontal_top(|ui| {
                    let (sign, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icons::paint(ui.painter(), Icon::Cap, sign.translate(vec2(0.0, 1.0)), colors.icon());
                    two_lines(ui, &heading, theme::font(13.0, MEDIUM), colors.text);
                });
                if !prompt.is_empty() {
                    let quoted = format!("“{prompt}”");
                    two_lines(ui, &quoted, theme::regular(12.0), colors.text_secondary);
                }
                let (stands_as, ink) = match stands {
                    Card::Showing => (said.showing_now.to_string(), colors.accent),
                    Card::Kept(steps) => (words().assistant.steps(steps), colors.text_secondary),
                    Card::Gone => (said.not_kept.to_string(), colors.text_secondary),
                };
                ui.add(egui::Label::new(
                    egui::RichText::new(stands_as).font(theme::regular(12.0)).color(ink),
                ));
                if matches!(stands, Card::Kept(_)) {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if card_button(ui, said.open, true, true)
                            .on_hover_text(said.open_hint)
                            .clicked()
                        {
                            self.wanted.push(Wanted::Reopen(id.to_string()));
                        }
                        if card_button(ui, said.video.video, false, true)
                            .on_hover_text(said.video.card_hint)
                            .clicked()
                        {
                            self.wanted.push(Wanted::Film(id.to_string()));
                        }
                    });
                }
            });
    }

    /// A run of steps, as one line: what the agent is doing while one
    /// of them isn't over, and then how many there were and what they
    /// did. Clicked, each is shown under it.
    fn steps(&mut self, ui: &mut Ui, from: usize, steps: &[Line]) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let each: Vec<(&str, &str, bool, Option<&str>)> = (steps.iter())
            .filter_map(|step| match step {
                Line::Step {
                    tool,
                    given,
                    failed,
                    running,
                    ..
                } => Some((tool.as_str(), given.as_str(), *running, failed.as_deref())),
                _ => None,
            })
            .collect();
        let running = each.iter().find(|step| step.2).map(|step| step.0);
        let failed = each.iter().filter(|step| step.3.is_some()).count();
        // What they did, each kind once, with how many times past one.
        let mut did: Vec<(Doing, usize)> = Vec::new();
        for step in &each {
            let doing = Doing::with(step.0);
            match did.iter_mut().find(|(done, _)| *done == doing) {
                Some((_, times)) => *times += 1,
                None => did.push((doing, 1)),
            }
        }
        let did: Vec<String> = (did.iter())
            .map(|(doing, times)| match times {
                1 => said.doing(*doing).to_string(),
                _ => format!("{} ×{times}", said.doing(*doing)),
            })
            .collect();
        let mut told = match running {
            Some(tool) => format!("{}… · {}", said.doing(Doing::with(tool)), said.steps(each.len())),
            None => format!("{} · {}", said.steps(each.len()), did.join(" · ")),
        };
        if failed > 0 {
            told = format!("{told} · {failed} {}", said.failed);
        }
        let open = self.unfolded.contains(&from);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
        let does = if open { said.hide_steps } else { said.show_steps };
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, format!("{does}: {told}")));
        let sign = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), Vec2::splat(13.0));
        match (running, failed) {
            (Some(_), _) => egui::Spinner::new().color(colors.text_secondary).paint_at(ui, sign),
            (None, 0) => {
                (ui.painter()).circle_filled(sign.center(), 2.5, colors.text_secondary);
            }
            (None, _) => icons::paint(ui.painter(), Icon::Issue, sign, colors.warning),
        }
        let room = rect.width() - 22.0;
        let line = widgets::fitted(ui, &told, theme::regular(12.0), colors.text_secondary, room);
        let at = pos2(rect.left() + 22.0, rect.center().y - line.size().y / 2.0);
        ui.painter().galley(at, line, colors.text_secondary);
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if open {
                self.unfolded.remove(&from);
            } else {
                self.unfolded.insert(from);
            }
        }
        if !open {
            return;
        }
        for (tool, given, running, failed) in each {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
            let ink = match (running, failed) {
                (_, Some(_)) => colors.warning,
                (true, None) => colors.text,
                (false, None) => colors.text_secondary,
            };
            let doing = said.doing(Doing::with(tool));
            let mut x = row.left() + 22.0;
            let at = |x: f32| pos2(x, row.center().y);
            x = widgets::words_at(ui, at(x), Align2::LEFT_CENTER, doing, theme::regular(12.0), ink).right() + 6.0;
            let name = widgets::fitted(
                ui,
                tool,
                theme::code(11.0),
                colors.text_secondary,
                (row.right() - x).max(10.0),
            );
            let wide = name.size().x;
            (ui.painter()).galley(
                pos2(x, row.center().y - name.size().y / 2.0),
                name,
                colors.text_secondary,
            );
            x += wide + 6.0;
            let after = failed.filter(|why| !why.is_empty()).unwrap_or(given);
            if row.right() - x > 24.0 && !after.is_empty() {
                let rest = widgets::fitted(ui, after, theme::regular(11.0), faded(ink, 0.8), row.right() - x);
                (ui.painter()).galley(pos2(x, row.center().y - rest.size().y / 2.0), rest, faded(ink, 0.8));
            }
        }
    }

    /// What's said while the agent chosen isn't signed in: how to sign
    /// it in, and a button that asks it again whether it is.
    fn sign_in(&mut self, ui: &mut Ui, agent: Agent, ctx: &egui::Context) {
        let colors = theme::palette(ui.ctx());
        let said = &words().assistant;
        let mut again = false;
        egui::Frame::new()
            .fill(colors.quiet_fill())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
                ui.label(
                    egui::RichText::new(about(said.sign_in_title, agent))
                        .font(theme::font(13.0, SEMIBOLD))
                        .color(colors.text),
                );
                ui.add(egui::Label::new(
                    egui::RichText::new(about(said.sign_in_about, agent))
                        .font(theme::regular(12.0))
                        .color(colors.text_secondary),
                ));
                ui.add_space(4.0);
                let checking = self.checking.iter().any(|(of, _)| *of == agent);
                again = widgets::capsule(ui, said.check_again, true, !checking).clicked();
            });
        if again {
            self.signed[place(agent)] = None;
            self.check(agent, ctx);
        }
    }
}

/// Something that went wrong, said on a wash of its color.
/// Words that go on to a second line where they must, and no further.
fn two_lines(ui: &mut Ui, text: &str, font: egui::FontId, ink: Color32) -> Response {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, ink, ui.available_width());
    job.wrap.max_rows = 2;
    ui.add(egui::Label::new(job).selectable(false))
}

/// A button of a card in the chat: the one that goes ahead filled with
/// the accent, the other plain; 30 tall.
fn card_button(ui: &mut Ui, word: &str, goes_ahead: bool, enabled: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let ink = match (goes_ahead, enabled) {
        (true, _) => colors.on_accent,
        (false, true) => colors.text,
        (false, false) => colors.text_secondary,
    };
    let words = ui
        .painter()
        .layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), ink);
    let size = vec2((words.size().x + 28.0).max(76.0), 30.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, word));
    if ui.is_rect_visible(rect) {
        let fill = match (goes_ahead, enabled, response.hovered()) {
            (true, false, _) => faded(colors.accent, 0.45),
            (true, true, true) => faded(colors.accent, 0.9),
            (true, true, false) => colors.accent,
            (false, true, true) => faded(colors.pressed_fill(), 0.8),
            (false, ..) => colors.pressed_fill(),
        };
        ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
        ui.painter().galley(rect.center() - words.size() / 2.0, words, ink);
    }
    response
}

fn callout(ui: &mut Ui, text: &str, ink: Color32) {
    let colors = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(faded(ink, 0.12))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(
                egui::RichText::new(text).font(theme::regular(12.0)).color(colors.text),
            ));
        });
}

/// An agent's mark: its maker's initial on a round ground. (The makers'
/// own marks are theirs, and aren't the app's to show.)
fn mark(ui: &Ui, agent: Agent, at: egui::Pos2, across: f32) {
    let colors = theme::palette(ui.ctx());
    ui.painter().circle_filled(at, across / 2.0, colors.pressed_fill());
    let initial = &agent.maker()[..1];
    widgets::words_at(
        ui,
        at,
        Align2::CENTER_CENTER,
        initial,
        theme::font(13.0, SEMIBOLD),
        colors.text,
    );
}

/// The panel's button in the tools' bar: its sign, lit while the panel
/// is showing; a dot at its corner while an agent is at work or has
/// answered out of sight.
pub fn button(ui: &mut Ui, side: f32, shown: bool, working: bool, unread: bool) -> Response {
    let colors = theme::palette(ui.ctx());
    let said: &AssistantWords = &words().assistant;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let name = if working {
        format!("{} · {}", said.panel, said.working)
    } else {
        said.panel.to_string()
    };
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, shown, &name));
    if ui.is_rect_visible(rect) {
        let ground = if shown {
            colors.accent_wash()
        } else if response.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else if response.hovered() || response.has_focus() {
            colors.quiet_fill()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), ground);
        let ink = if shown || working { colors.accent } else { colors.icon() };
        icons::paint(
            ui.painter(),
            Icon::Assistant,
            Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
            ink,
        );
        if !shown && (working || unread) {
            let at = rect.right_top() + vec2(-7.0, 7.0);
            ui.painter().circle_filled(at, 4.0, colors.bar);
            ui.painter().circle_filled(at, 3.0, colors.accent);
        }
        if working {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
    response.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_has_its_names_put_in_and_a_printed_line_is_read_plain() {
        assert_eq!(
            put("{a} and {b}, {a}", &[("a", "one"), ("b", "two")]),
            "one and two, one"
        );
        assert_eq!(
            about("Run `{program}` for {agent} by {maker}", Agent::Antigravity),
            "Run `agy` for Antigravity by Google"
        );
        assert_eq!(plain("\u{1b}[32m==> \u{1b}[0mDownloading Codex\r"), "Downloading Codex");
        assert_eq!(plain("  ✓ Installed"), "Installed");
    }

    #[test]
    fn a_request_by_its_name_is_asked_in_full_with_whats_written_after_it() {
        let english = &crate::assistant_words::ENGLISH;
        assert_eq!(
            english.asked("/check"),
            "Check this design and put right what would sew badly."
        );
        assert_eq!(
            english.asked("/Shape  a red heart, 30 mm"),
            "Add this shape to the design: a red heart, 30 mm"
        );
        // What isn't one is as it's written.
        assert_eq!(english.asked("/nothing of the kind"), "/nothing of the kind");
        assert_eq!(english.asked("A bee, 2/3 of the hoop"), "A bee, 2/3 of the hoop");
        // Those that begin as what's written, whatever its case.
        let names = |typed: &str| -> Vec<&str> { english.asks_from(typed).iter().map(|ask| ask.name).collect() };
        assert_eq!(names("EX"), ["explain", "export"]);
        assert_eq!(names("").len(), english.asks.len());
        assert!(names("zz").is_empty());
        // In each language: a name once, in small letters with no
        // room in it, and what's asked on one line.
        let portuguese = &crate::assistant_words::PORTUGUESE;
        assert_eq!(
            portuguese.asked("/verificar"),
            "Verifique este desenho e corrija o que bordaria mal."
        );
        for said in [english, portuguese] {
            for (place, ask) in said.asks.iter().enumerate() {
                assert!(
                    said.asks[..place].iter().all(|other| other.name != ask.name),
                    "{}",
                    ask.name
                );
                assert!(ask.name.chars().all(|c| c.is_lowercase()), "{}", ask.name);
                assert!(!ask.about.is_empty() && !ask.ask.contains(['\n', '"']), "{}", ask.name);
            }
        }
    }

    #[test]
    fn chats_are_kept_the_latest_first_and_no_more_than_so_many() {
        let folder = std::env::temp_dir().join(format!("broidy-chats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for n in 0..CHATS_KEPT + 2 {
            let chat = Chat {
                id: format!("c{n}"),
                title: format!("Chat {n}"),
                agent: "claude".into(),
                session: Some("s".into()),
                updated: n as u64,
                lines: vec![Line::You("A bee".into()), Line::Said("Done.".into())],
                used: None,
            };
            keep(&folder, &chat);
        }
        let kept = kept_in(&folder);
        assert_eq!(kept.len(), CHATS_KEPT);
        assert_eq!((kept[0].id.as_str(), kept[0].lines), ("c51", 2));
        // The oldest are gone, their files with them.
        assert!(!folder.join("c0.json").exists() && !folder.join("c1.json").exists());
        assert!(folder.join("c2.json").exists());
        // Kept again, one comes first, once.
        let again: Chat = serde_json::from_str(&std::fs::read_to_string(folder.join("c7.json")).unwrap()).unwrap();
        assert_eq!(again.lines, [Line::You("A bee".into()), Line::Said("Done.".into())]);
        keep(&folder, &again);
        let kept = kept_in(&folder);
        assert_eq!(kept[0].id, "c7");
        assert_eq!(kept.iter().filter(|kept| kept.id == "c7").count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_card_nobody_answered_is_read_back_as_passed_over() {
        let folder = std::env::temp_dir().join(format!("broidy-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), "{}").unwrap();
        let settings = Settings::kept_in(folder.join("settings.json"));
        let card = |state| Line::Offer {
            task: "a circle".into(),
            state,
        };
        let chat = Chat {
            id: "c1".into(),
            title: "A circle".into(),
            agent: "claude".into(),
            session: Some("s".into()),
            updated: 1,
            lines: vec![
                Line::You("How do I draw a circle?".into()),
                card(Offer::Answered),
                Line::You("Do it".into()),
                card(Offer::Open),
            ],
            used: None,
        };
        keep(&folder.join("chats"), &chat);
        // As it's written: what it's for and how it stood.
        let written = std::fs::read_to_string(folder.join("chats/c1.json")).unwrap();
        assert!(
            written.contains(r#"{"offer":{"task":"a circle","state":"open"}}"#),
            "{written}"
        );
        let mut panel = AssistantPanel::default();
        panel.open("c1", &settings);
        assert_eq!(
            panel.lines()[1..],
            [card(Offer::Answered), Line::You("Do it".into()), card(Offer::Passed)]
        );
        // One written with no word of how it stood is passed over too.
        let read: Line = serde_json::from_str(r#"{"offer":{"task":"a circle"}}"#).unwrap();
        assert_eq!(read, card(Offer::Passed));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_tool_of_the_server_says_what_an_agent_is_doing_with_it() {
        let working: Vec<&str> = (broidy_mcp::offered_with(Some(agents::HOLDS)).iter())
            .map(|tool| tool.name)
            .filter(|tool| Doing::with(tool) == Doing::Working)
            .collect();
        assert!(working.is_empty(), "{working:?}");
        assert_eq!(Doing::with("shell"), Doing::Working);
        for said in [&crate::assistant_words::ENGLISH, &crate::assistant_words::PORTUGUESE] {
            assert_eq!(said.doing(Doing::Redoing), *said.doing.last().unwrap());
            assert!(said.doing.iter().all(|doing| !doing.is_empty()));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_thats_stopped_is_stopped_with_what_it_started_and_nothing_else() {
        use std::os::unix::process::CommandExt as _;
        let started = |script: &str| {
            let mut child = Command::new("/bin/sh")
                .args(["-c", script])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .process_group(0)
                .spawn()
                .unwrap();
            let mut said = String::new();
            let mut out = BufReader::new(child.stdout.take().unwrap());
            out.read_line(&mut said).unwrap();
            (child, said.trim().to_string())
        };
        let runs = |number: &str| {
            let mut asked = Command::new("/bin/kill");
            asked.args(["-0", number]).stderr(Stdio::null());
            asked.status().unwrap().success()
        };
        // One that waits for another it started, and says its number;
        // and one that has nothing to do with either.
        let (mut child, within) = started("sleep 60 & echo $!; wait");
        let (mut other, _) = started("echo; exec sleep 60");
        assert!(runs(&within));
        stop(&mut child);
        // (It's gone once the system has seen to it, a moment after.)
        let until = Instant::now() + Duration::from_secs(5);
        while runs(&within) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!runs(&within), "what it started is running still");
        assert!(other.try_wait().unwrap().is_none(), "another program was stopped");
        stop(&mut other);
    }
}
