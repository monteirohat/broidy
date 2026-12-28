//! Broidy's MCP server, inside the app: while it's on (and the app is
//! open), an agent on this computer works on the designs open here.
//!
//! The server itself is the engine's (`broidy-mcp`): this is what's
//! round it. It listens for the agent (HTTP, each message a request,
//! from this computer alone), has the app asked for its designs, and
//! keeps what there is to show of it: where it's reached, who has
//! reached it, and what they've done.
//!
//! An agent's message is answered on a thread of its own. What it asks
//! of a design goes to the app as an [`Ask`], which the app answers
//! between one frame and the next ([`Agents::asked`]), where the
//! designs are: so a change an agent makes is one change of the
//! design's, to go back over like any other.

use crate::document;
use crate::eye_panel;
use crate::flower_panel;
use crate::icons::{self, Icon};
use crate::settings::Settings;
use crate::theme::{self, SEMIBOLD};
use crate::widgets;
use crate::words::words;
use broidy_engine::model::{Design, ObjectId};
use broidy_engine::shapes::catalog::CatalogShape;
use broidy_mcp::connect::{self, Agent, Reached, Step};
use broidy_mcp::{Holds, Host, Listed, Role, Session, protocol};
use eframe::egui::{self, Align, Color32, Key, Layout, Modifiers, Rect, Sense, Ui, WidgetInfo, vec2};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Where it listens.
pub const PORT: u16 = 7265;
/// How many of the latest calls are kept to show.
const CALLS_KEPT: usize = 100;
/// The most there may be of a request before what it carries, and of
/// what it carries.
const MOST_HEAD: usize = 16 * 1024;
const MOST_BODY: usize = 32 * 1024 * 1024;
/// How long the app is waited for to answer for a design: longer, and
/// it's busy (a dialog of the system's is up), and the agent is told so.
const PATIENCE: Duration = Duration::from_secs(15);
/// How long a connection nothing comes over is kept.
const IDLE: Duration = Duration::from_secs(300);
/// How wide the server's window is.
const WIDE: f32 = 480.0;

/// A lock's hold, whatever became of whoever held it last.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// --- HTTP ---------------------------------------------------------------------

/// A request, as HTTP/1.1 writes one.
#[derive(Debug, PartialEq)]
struct Request {
    method: String,
    /// Where it's sent, without what's asked after a `?`; and that.
    path: String,
    query: String,
    /// Its headers, their names in small letters.
    headers: HashMap<String, String>,
    body: Vec<u8>,
    /// The sender wants no more said on this connection.
    closes: bool,
    /// Of HTTP/1.0, which knows no chunks.
    old: bool,
}

#[derive(Debug, PartialEq)]
enum Read {
    /// A whole request, and how many bytes it was.
    Whole(Request, usize),
    /// Not all there yet. (And whether the sender is waiting to be told
    /// to send the rest.)
    More { go_ahead: bool },
    /// Not a request to answer: the status to refuse it with.
    Bad(u16),
}

/// Where `what` first is in `data`, from `from` on.
fn find(data: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let rest = data.get(from..)?;
    rest.windows(what.len())
        .position(|part| part == what)
        .map(|at| at + from)
}

/// The request `data` begins with, if all of it is there.
fn read(data: &[u8]) -> Read {
    let Some(head) = find(data, b"\r\n\r\n", 0) else {
        return if data.len() > MOST_HEAD {
            Read::Bad(431)
        } else {
            Read::More { go_ahead: false }
        };
    };
    if head > MOST_HEAD {
        return Read::Bad(431);
    }
    let text = String::from_utf8_lossy(&data[..head]);
    let mut lines = text.split("\r\n");
    let first: Vec<&str> = lines
        .next()
        .unwrap_or("")
        .split(' ')
        .filter(|part| !part.is_empty())
        .collect();
    let [method, target, version] = first.as_slice() else {
        return Read::Bad(400);
    };
    if !version.starts_with("HTTP/1.") {
        return Read::Bad(400);
    }
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let rest = &data[head + 4..];
    let says = |name: &str| headers.get(name).map(|value| value.to_ascii_lowercase());
    let go_ahead = says("expect").as_deref() == Some("100-continue");
    let old = *version == "HTTP/1.0";
    let closes = says("connection").as_deref() == Some("close") || old;
    let (body, length) = if says("transfer-encoding").is_some_and(|how| how.contains("chunked")) {
        match unchunked(rest) {
            Chunks::Whole(body, used) => (body, used),
            Chunks::More => return Read::More { go_ahead },
            Chunks::Bad => return Read::Bad(400),
        }
    } else {
        let Ok(said) = headers
            .get("content-length")
            .map_or(Ok(0), |said| said.parse::<usize>())
        else {
            return Read::Bad(400);
        };
        if said > MOST_BODY {
            return Read::Bad(413);
        }
        if rest.len() < said {
            return Read::More { go_ahead };
        }
        (rest[..said].to_vec(), said)
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let request = Request {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body,
        closes,
        old,
    };
    Read::Whole(request, head + 4 + length)
}

enum Chunks {
    Whole(Vec<u8>, usize),
    More,
    Bad,
}

/// What's sent in chunks, each with its length (in hex) before it, put
/// together; and how many bytes that took.
fn unchunked(data: &[u8]) -> Chunks {
    let mut body = Vec::new();
    let mut at = 0;
    loop {
        let Some(end) = find(data, b"\r\n", at) else {
            return Chunks::More;
        };
        let size = String::from_utf8_lossy(&data[at..end]);
        let size = size.split(';').next().unwrap_or("").trim();
        let Ok(count) = usize::from_str_radix(size, 16) else {
            return Chunks::Bad;
        };
        if body.len() + count > MOST_BODY {
            return Chunks::Bad;
        }
        at = end + 2;
        if count == 0 {
            // (Whatever is said after the last chunk, to the empty line.)
            let Some(last) = find(data, b"\r\n", at) else {
                return Chunks::More;
            };
            if last == at {
                return Chunks::Whole(body, last + 2);
            }
            let Some(trailers) = find(data, b"\r\n\r\n", at) else {
                return Chunks::More;
            };
            return Chunks::Whole(body, trailers + 4);
        }
        if data.len() - at < count + 2 {
            return Chunks::More;
        }
        body.extend_from_slice(&data[at..at + count]);
        at += count + 2;
    }
}

/// How an answer goes on its connection.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Going {
    /// In chunks, and more may be asked on the connection after it.
    On,
    /// In chunks, and the connection is closed after it.
    Last,
    /// As it is, and the connection is closed after it, where it ends: to
    /// a request of HTTP/1.0, which knows no chunks.
    Plain,
}

impl Going {
    /// How the answer to `request` goes.
    fn to(request: &Request) -> Going {
        match (request.old, request.closes) {
            (true, _) => Going::Plain,
            (false, true) => Going::Last,
            (false, false) => Going::On,
        }
    }
}

/// What's said back to a request, as it's sent: its body in chunks, the
/// empty ones too, never with its length in the head. (On some Windows
/// PCs another program rewrites an answer that says how long it is, and
/// damages it, so that agents couldn't connect; one in chunks it lets
/// through as it is.)
fn answer(status: u16, headers: &[(&str, &str)], body: &[u8], going: Going) -> Vec<u8> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let mut head = format!("HTTP/1.1 {status} {reason}\r\nCache-Control: no-store\r\n");
    if going != Going::On {
        head += "Connection: close\r\n";
    }
    if going != Going::Plain {
        head += "Transfer-Encoding: chunked\r\n";
    }
    for (name, value) in headers {
        head += &format!("{name}: {value}\r\n");
    }
    head += "\r\n";
    let mut all = head.into_bytes();
    if going == Going::Plain {
        all.extend_from_slice(body);
        return all;
    }
    if !body.is_empty() {
        all.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
        all.extend_from_slice(body);
        all.extend_from_slice(b"\r\n");
    }
    all.extend_from_slice(b"0\r\n\r\n");
    all
}

// --- the app's designs ----------------------------------------------------------

/// What the server asks of the app, for the app to answer where its
/// designs are. Each says which design by what it goes by here.
pub enum What {
    /// The designs there are.
    Designs(Sender<Vec<Listed>>),
    /// A design's revision. None: there's no such design.
    Revision(String, Sender<Option<u64>>),
    /// A design as it is, and its revision.
    Read(String, Sender<Option<(Design, u64)>>),
    /// Has the design be this from now on: one change. False: there's
    /// no such design.
    Write(String, Box<Design>, Sender<bool>),
    /// Starts a design with what's in this one: what it goes by.
    Create(Box<Design>, Sender<String>),
    /// Takes back the last change made to a design. False: there's
    /// none. None: there's no such design.
    Undo(String, Sender<Option<bool>>),
    /// Makes again the change last taken back in a design. False:
    /// there's none. None: there's no such design.
    Redo(String, Sender<Option<bool>>),
    /// What's picked in a design. None: there's no such design.
    Picked(String, Sender<Option<Vec<ObjectId>>>),
    /// Picks these in a design, and nothing else. False: there's no
    /// such design.
    Pick(String, Vec<ObjectId>, Sender<bool>),
    /// Opens a file (with what was read of it: its bytes, or why there
    /// are none) as a design beside the rest: what it goes by, and what
    /// of the file was left out. Or why it couldn't be.
    Open(
        PathBuf,
        std::io::Result<Vec<u8>>,
        Sender<Result<(String, Vec<String>), String>>,
    ),
    /// Saves a design to its file, or to this one, its file from then
    /// on: where it was saved, or why it couldn't be. None: there's no
    /// such design.
    Save(String, Option<PathBuf>, Sender<Option<Result<PathBuf, String>>>),
    /// The shapes downloaded from the catalog, as the catalog has them.
    Shapes(Sender<Vec<CatalogShape>>),
    /// A lesson to show in the window, as `teach` was called: answered
    /// once it's over or the person has taken it over (or at once,
    /// where it's refused or more steps follow).
    /// With it: whether it's the Agent panel's own teacher that calls.
    Teach(Value, bool, crate::teacher::Caller),
    /// The choice put to the person in the Agent panel's chat, as the
    /// panel's agent called `ask_teach_or_do`: to be shown how this is
    /// done, or to have it done. Answered with what the agent is told.
    Offer(String, Sender<Result<String, String>>),
    /// What the window has, as `gui_guide` was called: a topic of it.
    Guide(Option<String>, Sender<Result<String, String>>),
    /// A picture to read into its parts and a plan to draw them, as
    /// `reference_shapes` was called: what was asked, the picture's
    /// file where it's one's (read already, by the server: the window
    /// reads no file for it), and whether it's the Agent panel's own
    /// teacher that calls.
    Drawing(
        Box<crate::drawing::Asked>,
        Option<crate::drawing::Picture>,
        bool,
        Sender<Result<String, String>>,
    ),
}

/// How the open lesson stands, for the server to say while it waits
/// for one and while other tools are called: kept by the app, a frame
/// at a time.
#[derive(Clone, Debug, Default)]
pub struct Glance {
    /// The lesson has the window: said to an agent's other tools.
    pub playing: Option<String>,
    /// A lesson is open: where it is ("step 2 of 5").
    pub open: Option<String>,
    /// A lesson is being rehearsed out of sight: its call is waited
    /// for, though none is open yet.
    pub preparing: bool,
    /// When the window was last drawn.
    pub drawn: Option<Instant>,
}

/// How long a call that waits for a lesson is held. An agent's program
/// gives up on a call that isn't answered, and sooner than the two
/// minutes this was first set by: a `teach` held for a lesson that was
/// still playing came back to a real agent as "The operation timed
/// out.", its own words and not Broidy's, with the lesson going on
/// behind it. Such programs give a request to a server like this one,
/// which answers with the one body once the tool is done, about a
/// minute (not measured against each of them): the call is answered a
/// quarter of a minute short of that.
pub const HELD: Duration = Duration::from_secs(45);

/// How long the window may go undrawn before a lesson is taken to be
/// out of sight.
pub const UNSEEN: Duration = Duration::from_secs(5);

/// What a call that waits for a lesson is answered with before the
/// lesson is over, if anything is yet: that it's held as long as its
/// caller waits, or that the window isn't in sight to play it in.
pub fn released(glance: &Glance, waited: Duration, now: Instant) -> Option<String> {
    let at = glance.open.as_deref()?;
    if glance
        .drawn
        .is_some_and(|drawn| now.saturating_duration_since(drawn) >= UNSEEN)
    {
        return Some(format!(
            "The lesson is open at {at}, but it isn't playing: Broidy's window isn't in sight (covered, minimised or on \
             another desktop). Tell the person it's waiting for them there. Don't call again unless they ask."
        ));
    }
    (waited >= HELD).then(|| {
        format!(
            "The lesson is still playing, at {at}, and nothing has gone wrong: a call is only held so long, and the \
             lesson goes on by itself. Your turn ends here: say in one sentence what the lesson is showing, and call \
             nothing more, neither teach nor any tool to see how it goes. If a step can't be shown the person sees why \
             on the lesson's bar."
        )
    })
}

/// What the Agent panel's teacher is told besides, let go of a lesson
/// that's still playing: it sees how it came out afterwards.
const LOOKED_AT: &str = " Once the lesson is over you're shown how it came out, in a turn of your own, with a picture \
                         (unless the person has taken the lesson over by then): that's when to judge it and put it \
                         right, not now.";

/// What the app's designs hold, for the server to offer its tools by:
/// the whole of a design, files of this computer, what's picked on the
/// screen, and layers and groups: the Layers panel shows them, an
/// engine's layer as a folder there.
pub const HOLDS: Holds = Holds {
    whole: true,
    files: true,
    arranged: true,
    picks: true,
    window: true,
};

impl What {
    /// Whether it would make the design that goes by `id` another.
    fn changes(&self, id: &str) -> bool {
        match self {
            What::Write(design, ..) | What::Undo(design, _) | What::Redo(design, _) => design == id,
            _ => false,
        }
    }
}

/// Something asked of the app, and when.
pub struct Ask {
    at: Instant,
    pub what: What,
    /// The run of an extension it's asked in, where it's one that asks.
    run: Option<u64>,
}

/// The app's designs, as the server has them: asked for, and waited for.
struct Shelf {
    /// How the open lesson stands.
    lesson: Arc<Mutex<Glance>>,
    asking: Sender<Ask>,
    /// What each design is called, by what it goes by: as last listed.
    names: Arc<Mutex<HashMap<String, String>>>,
    ctx: egui::Context,
    /// The run of an extension that asks through it, where one does.
    run: Option<u64>,
    /// Which of the Agent panel's two agents is calling, where it's
    /// one of them: as the address said.
    role: Option<Role>,
    /// The person has teaching mode on, as the app last said.
    teaching: Arc<AtomicBool>,
    /// How long a call that waits for a lesson is held, in thousandths
    /// of a second: [`HELD`], but for a test.
    held: Arc<AtomicU64>,
}

impl Shelf {
    fn asked<T>(&self, what: impl FnOnce(Sender<T>) -> What) -> Result<T, String> {
        let busy = || "Broidy didn't answer: it's busy just now. Try again in a moment.".to_string();
        let (answer, answered) = channel();
        let ask = Ask {
            at: Instant::now(),
            what: what(answer),
            run: self.run,
        };
        self.asking.send(ask).map_err(|_| busy())?;
        self.ctx.request_repaint();
        answered.recv_timeout(PATIENCE).map_err(|_| busy())
    }
}

fn gone(id: &str) -> String {
    format!("The design {id} isn't there any more. list_designs says which there are.")
}

impl Host for Shelf {
    fn designs(&self) -> Vec<Listed> {
        let designs = self.asked(What::Designs).unwrap_or_default();
        let mut names = held(&self.names);
        names.clear();
        names.extend(designs.iter().map(|design| (design.id.clone(), design.name.clone())));
        designs
    }

    fn revision(&self, id: &str) -> Option<u64> {
        self.asked(|answer| What::Revision(id.to_string(), answer))
            .ok()
            .flatten()
    }

    fn read(&self, id: &str) -> Result<(Design, u64), String> {
        self.asked(|answer| What::Read(id.to_string(), answer))?
            .ok_or_else(|| gone(id))
    }

    fn write(&self, id: &str, design: &Design) -> Result<(), String> {
        let written = self.asked(|answer| What::Write(id.to_string(), Box::new(design.clone()), answer))?;
        written.then_some(()).ok_or_else(|| gone(id))
    }

    fn create(&self, design: &Design) -> Result<String, String> {
        self.asked(|answer| What::Create(Box::new(design.clone()), answer))
    }

    fn undo(&self, id: &str) -> Result<(), String> {
        match self.asked(|answer| What::Undo(id.to_string(), answer))? {
            Some(true) => Ok(()),
            Some(false) => Err("There's nothing to take back in it.".to_string()),
            None => Err(gone(id)),
        }
    }

    fn holds(&self) -> Holds {
        HOLDS
    }

    /// Held until the lesson is over or the person has taken it over;
    /// or until its caller would stop waiting, or the window has gone
    /// out of sight.
    fn teach(&self, lesson: &serde_json::Map<String, Value>) -> Result<Vec<Value>, String> {
        let busy = || "Broidy didn't answer: it's busy just now. Try again in a moment.".to_string();
        let (answer, answered, picture) = crate::teacher::Caller::new();
        let waits = answer.waits();
        let ask = Ask {
            at: Instant::now(),
            what: What::Teach(Value::Object(lesson.clone()), self.role == Some(Role::Teacher), answer),
            run: self.run,
        };
        self.asking.send(ask).map_err(|_| busy())?;
        self.ctx.request_repaint();
        let since = Instant::now();
        loop {
            match answered.recv_timeout(Duration::from_millis(200)) {
                Ok(said) => {
                    // What's said, and with it a picture of the design
                    // where the lesson made something new to see.
                    let mut answer = vec![json!({"type": "text", "text": said?})];
                    if let Some(png) = held(&picture).take() {
                        let data = broidy_mcp::picture::base64(&png);
                        answer.push(json!({"type": "image", "data": data, "mimeType": "image/png"}));
                    }
                    return Ok(answer);
                }
                Err(RecvTimeoutError::Disconnected) => return Err(busy()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let glance = held(&self.lesson).clone();
            // (A lesson being rehearsed out of sight is waited for: it
            // has its own time, and is given up by the app.)
            if glance.open.is_none() && !glance.preparing && since.elapsed() >= PATIENCE {
                return Err(busy());
            }
            // (Held as long as the app says, where a test has it shorter.)
            let held = Duration::from_millis(self.held.load(Ordering::Relaxed));
            let waited = since.elapsed() + HELD.saturating_sub(held);
            if let Some(mut said) = released(&glance, waited, Instant::now()) {
                // (Answered this very moment: that answer is read at
                // the next turn.)
                if !waits.let_go() {
                    continue;
                }
                // The panel's own teacher is shown how it came out once
                // it's over, in a turn of its own.
                if waited >= HELD && self.role == Some(Role::Teacher) {
                    said.push_str(LOOKED_AT);
                }
                if waited < HELD {
                    // (Out of sight: the app's icon asks to be looked at.)
                    let ask = egui::UserAttentionType::Informational;
                    self.ctx
                        .send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(ask));
                }
                return Ok(vec![json!({"type": "text", "text": said})]);
            }
        }
    }

    fn guide(&self, asked: &serde_json::Map<String, Value>) -> Result<Vec<Value>, String> {
        let topic = asked.get("topic").and_then(Value::as_str).map(str::to_string);
        let said = self.asked(|answer| What::Guide(topic, answer))??;
        Ok(vec![json!({"type": "text", "text": said})])
    }

    /// The picture's file is read here, on the server's own thread, and
    /// only as [`crate::drawing::door`] reads one; the window is handed
    /// what was read.
    fn drawing(&self, asked: &serde_json::Map<String, Value>) -> Result<Vec<Value>, String> {
        let asked = crate::drawing::asked(&Value::Object(asked.clone()))?;
        let picture = match &asked.path {
            Some(path) => Some(crate::drawing::door(path)?),
            None => None,
        };
        let teachers = self.role == Some(Role::Teacher);
        let said = self.asked(|answer| What::Drawing(Box::new(asked), picture, teachers, answer))??;
        Ok(vec![json!({"type": "text", "text": said})])
    }

    fn lesson(&self) -> Option<String> {
        held(&self.lesson).playing.clone()
    }

    fn teaching(&self) -> bool {
        self.teaching.load(Ordering::SeqCst)
    }

    fn offer(&self, task: &str) -> Result<Vec<Value>, String> {
        let said = self.asked(|answer| What::Offer(task.to_string(), answer))??;
        Ok(vec![json!({"type": "text", "text": said})])
    }

    fn redo(&self, id: &str) -> Result<(), String> {
        match self.asked(|answer| What::Redo(id.to_string(), answer))? {
            Some(true) => Ok(()),
            Some(false) => Err("There's nothing to make again in it.".to_string()),
            None => Err(gone(id)),
        }
    }

    fn picked(&self, id: &str) -> Result<Vec<ObjectId>, String> {
        self.asked(|answer| What::Picked(id.to_string(), answer))?
            .ok_or_else(|| gone(id))
    }

    fn pick(&self, id: &str, ids: &[ObjectId]) -> Result<(), String> {
        let picked = self.asked(|answer| What::Pick(id.to_string(), ids.to_vec(), answer))?;
        picked.then_some(()).ok_or_else(|| gone(id))
    }

    fn open(&self, file: &Path) -> Result<(String, Vec<String>), String> {
        // (Read here, on the server's own thread: a file that's slow
        // to come would hold the window up, read where the designs are.)
        let bytes = std::fs::read(file);
        self.asked(|answer| What::Open(file.to_path_buf(), bytes, answer))?
    }

    fn save(&self, id: &str, to: Option<&Path>) -> Result<PathBuf, String> {
        self.asked(|answer| What::Save(id.to_string(), to.map(Path::to_path_buf), answer))?
            .ok_or_else(|| gone(id))?
    }

    fn shapes(&self) -> Vec<CatalogShape> {
        self.asked(What::Shapes).unwrap_or_default()
    }

    /// As the app names a new object of its stitch: "Border 2", in the
    /// language it speaks.
    fn name_for(&self, design: &Design, id: ObjectId) -> Option<String> {
        let object = design.object(id)?;
        Some(document::name_among(design, &object.stitch, Some(id)))
    }

    /// As the Flower Generator names a new flower and its parts: "Flower
    /// 2", "Petal 3", in the language the app speaks; and, since 0.4.0,
    /// as the Eye Generator names an eye and its parts, a pair's by the
    /// side: "Eye 2", "Left Iris".
    fn smart_names(&self, design: &Design, kind: &str) -> Option<(String, BTreeMap<String, String>)> {
        match kind {
            "flower" => Some((flower_panel::flower_name(design), flower_panel::part_names())),
            "eye" => Some((eye_panel::eye_name(design), eye_panel::part_names())),
            _ => None,
        }
    }
}

// --- an extension's part of them ---------------------------------------------------

/// The app's designs, as an extension that's running has them: the one
/// design it was run on, and no other; to change, where it asked to,
/// and to read alone where it didn't. It opens, starts and saves none,
/// and takes nothing back: what it does is one change, the person's to
/// take back.
struct Visitor {
    shelf: Shelf,
    /// The design it was run on, by what it goes by.
    design: String,
    writes: bool,
}

impl Visitor {
    fn own(&self, id: &str) -> Result<(), String> {
        if id == self.design {
            return Ok(());
        }
        Err(format!(
            "An extension works on the design it was run on alone: {}.",
            self.design
        ))
    }

    fn changing(&self, id: &str) -> Result<(), String> {
        self.own(id)?;
        if self.writes {
            return Ok(());
        }
        Err(
            "This extension reads the design alone: to change it, its extension.json has to say \"changes\": true."
                .to_string(),
        )
    }
}

impl Host for Visitor {
    fn designs(&self) -> Vec<Listed> {
        let mut designs = self.shelf.designs();
        designs.retain(|design| design.id == self.design);
        designs
    }

    fn revision(&self, id: &str) -> Option<u64> {
        self.own(id).ok().and_then(|()| self.shelf.revision(id))
    }

    fn read(&self, id: &str) -> Result<(Design, u64), String> {
        self.own(id)?;
        self.shelf.read(id)
    }

    fn write(&self, id: &str, design: &Design) -> Result<(), String> {
        self.changing(id)?;
        self.shelf.write(id, design)
    }

    fn create(&self, _design: &Design) -> Result<String, String> {
        Err("An extension works on the design it was run on: it starts no other.".to_string())
    }

    fn undo(&self, _id: &str) -> Result<(), String> {
        Err("An extension takes nothing back: all it does is one change, which the person takes back.".to_string())
    }

    fn holds(&self) -> Holds {
        // (The window isn't an extension's to show a lesson in.)
        Holds { window: false, ..HOLDS }
    }

    fn redo(&self, id: &str) -> Result<(), String> {
        self.undo(id)
    }

    fn picked(&self, id: &str) -> Result<Vec<ObjectId>, String> {
        self.own(id)?;
        self.shelf.picked(id)
    }

    fn pick(&self, id: &str, ids: &[ObjectId]) -> Result<(), String> {
        self.changing(id)?;
        self.shelf.pick(id, ids)
    }

    fn open(&self, _file: &Path) -> Result<(String, Vec<String>), String> {
        Err("An extension works on the design it was run on: it opens no other.".to_string())
    }

    fn save(&self, _id: &str, _to: Option<&Path>) -> Result<PathBuf, String> {
        Err("An extension doesn't save the design: the person does.".to_string())
    }

    fn shapes(&self) -> Vec<CatalogShape> {
        self.shelf.shapes()
    }

    fn name_for(&self, design: &Design, id: ObjectId) -> Option<String> {
        self.shelf.name_for(design, id)
    }

    fn smart_names(&self, design: &Design, kind: &str) -> Option<(String, BTreeMap<String, String>)> {
        self.shelf.smart_names(design, kind)
    }
}

/// An extension while it runs, as the listener has it.
struct Guest {
    /// The end of the address it alone is told, for as long as it runs.
    path: String,
    /// What it's called, to say who called.
    name: String,
    /// A server of its own, over its part of the designs.
    session: Arc<Mutex<Session>>,
}

// --- what's kept to show ----------------------------------------------------------

/// A tool an agent called.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tool: String,
    /// The design it was about, by its name.
    pub design: Option<String>,
    pub failed: bool,
}

/// What agents have done since the app opened.
#[derive(Default)]
struct Told {
    /// The agents that have called, the latest first.
    clients: Vec<String>,
    /// The latest calls, the latest first.
    calls: VecDeque<Call>,
    call_count: usize,
    request_count: usize,
    /// Who each sender said it is, by what its requests say of it.
    named: HashMap<String, String>,
}

/// What the listener and the window both have.
struct Shared {
    /// The end of the address: only there is an agent answered.
    path: Mutex<String>,
    /// The server, once a message has come for it.
    session: Mutex<Option<Session>>,
    /// The extension that's running, while one is.
    guest: Mutex<Option<Guest>>,
    asking: Sender<Ask>,
    names: Arc<Mutex<HashMap<String, String>>>,
    told: Mutex<Told>,
    ctx: egui::Context,
    /// How the open lesson stands, as the app last said.
    lesson: Arc<Mutex<Glance>>,
    /// Whether teaching mode is on, as the app last said.
    teaching: Arc<AtomicBool>,
    /// How long a call that waits for a lesson is held (see [`Shelf`]).
    held: Arc<AtomicU64>,
    /// Who's told of every message and its answer, where anyone is
    /// ([`Agents::overhear`]): nobody, in the app as it's shipped.
    heard: Mutex<Option<Sender<Heard>>>,
}

/// A message an agent sent and what it was answered, as whoever
/// [overhears](Agents::overhear) is told: when it came and when it was
/// answered, the end of the address it came to (which of the Agent
/// panel's two agents it says it is), and both as they went over the
/// wire.
#[derive(Clone, Debug)]
pub struct Heard {
    pub came: Instant,
    pub answered: Instant,
    pub query: String,
    pub message: String,
    pub answer: Option<String>,
}

/// Whether a message is one call of a tool that's about the window:
/// a lesson, the guide, or a picture read for a lesson.
fn windows(message: &str) -> bool {
    let Ok(asked) = serde_json::from_str::<Value>(message) else {
        return false;
    };
    asked["method"] == "tools/call"
        && matches!(
            asked["params"]["name"].as_str(),
            Some("teach" | "gui_guide" | "reference_shapes")
        )
}

/// Who an agent says it is, where a message says.
fn client(message: &Value) -> Option<String> {
    let params = message.get("params")?;
    let info = (params.get("clientInfo")).or_else(|| params.get("_meta")?.get("io.modelcontextprotocol/clientInfo"))?;
    let name = info.get("name")?.as_str()?.trim();
    let version = info.get("version").and_then(Value::as_str).unwrap_or("").trim();
    (!name.is_empty()).then(|| format!("{name} {version}").trim().to_string())
}

impl Shared {
    /// The app's designs, for a server to work on: an extension's run
    /// says which it is.
    fn shelf(&self, run: Option<u64>, role: Option<Role>) -> Shelf {
        Shelf {
            lesson: self.lesson.clone(),
            asking: self.asking.clone(),
            names: self.names.clone(),
            ctx: self.ctx.clone(),
            run,
            role,
            teaching: self.teaching.clone(),
            held: self.held.clone(),
        }
    }

    /// Answers a message (or several at once, in a list) with a server:
    /// what's said back, who the agent says it is, and the tools it
    /// called.
    fn reply(&self, message: &str, session: &mut Session) -> (Option<String>, Option<String>, Vec<Call>) {
        // (Whatever goes wrong in there, the app goes on.)
        let answered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| protocol::reply(message, session)));
        let answer = answered.unwrap_or_else(|_| {
            let id = serde_json::from_str::<Value>(message)
                .ok()
                .and_then(|asked| asked.get("id").cloned());
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32603, "message": "Internal error: that couldn't be done."},
            }))
        });
        let asked = serde_json::from_str::<Value>(message).unwrap_or(Value::Null);
        let asked: Vec<&Value> = asked
            .as_array()
            .map_or_else(|| vec![&asked], |several| several.iter().collect());
        let answers: Vec<&Value> = match &answer {
            Some(Value::Array(several)) => several.iter().collect(),
            Some(one) => vec![one],
            None => Vec::new(),
        };
        let names = held(&self.names);
        let mut calls = Vec::new();
        for message in asked.iter().filter(|message| message["method"] == "tools/call") {
            let Some(tool) = message["params"]["name"].as_str() else {
                continue;
            };
            let answer =
                (answers.iter()).find(|answer| message.get("id").is_some() && answer.get("id") == message.get("id"));
            let failed =
                answer.is_none_or(|answer| answer.get("error").is_some() || answer["result"]["isError"] == true);
            let design = message["params"]["arguments"]["design"].as_str();
            let design = design.map(|said| names.get(said).cloned().unwrap_or_else(|| said.to_string()));
            calls.push(Call {
                tool: tool.to_string(),
                design,
                failed,
            });
        }
        let client = asked.iter().find_map(|message| client(message));
        (answer.map(|answer| answer.to_string()), client, calls)
    }

    /// What's said back to a request.
    fn answer(&self, request: &Request) -> Vec<u8> {
        let going = Going::to(request);
        // Only at its address, which is what only its own agent is told;
        // or at the one an extension that's running was told.
        let at = |path: &str| request.path == path || request.path == format!("{path}/");
        let guest = (held(&self.guest).as_ref())
            .filter(|guest| at(&guest.path))
            .map(|guest| (guest.name.clone(), guest.session.clone()));
        if guest.is_none() && !at(&held(&self.path)) {
            return answer(404, &[], b"", going);
        }
        // A page in a browser says where it's from: it isn't an agent.
        if request.headers.contains_key("origin") {
            return answer(403, &[], b"", going);
        }
        if request.method != "POST" {
            return answer(405, &[("Allow", "POST")], b"", going);
        }
        let message = String::from_utf8_lossy(&request.body);
        let came = Instant::now();
        // Which of the Agent panel's two agents is calling, where the
        // address says it's one of them: its tools are that one's.
        let role = Role::asked(&request.query);
        let (body, said, calls, extension) = match guest {
            Some((name, session)) => {
                let (body, _, calls) = self.reply(&message, &mut held(&session));
                (body, None, calls, Some(name))
            }
            // The window's own tools wait on the window, a lesson's for
            // as long as the lesson: answered by a server of their own,
            // so that the others are answered meanwhile.
            None if windows(&message) => {
                let shelf = Box::new(self.shelf(None, role));
                let mut session = Session::hosted(shelf, broidy_engine::text::Fonts::new(), &[]);
                session.acts_as(role);
                let (body, said, calls) = self.reply(&message, &mut session);
                (body, said, calls, None)
            }
            None => {
                let mut session = held(&self.session);
                let session = session.get_or_insert_with(|| {
                    Session::hosted(
                        Box::new(self.shelf(None, None)),
                        document::fonts().clone(),
                        document::line_fonts(),
                    )
                });
                session.acts_as(role);
                let (body, said, calls) = self.reply(&message, session);
                (body, said, calls, None)
            }
        };
        if let Some(heard) = held(&self.heard).as_ref() {
            let _ = heard.send(Heard {
                came,
                answered: Instant::now(),
                query: request.query.clone(),
                message: message.to_string(),
                answer: body.clone(),
            });
        }
        {
            // Who it is: an extension by its name; an agent as it said
            // when it began, or as its requests say.
            let mut told = held(&self.told);
            let sender = request.headers.get("user-agent").cloned().unwrap_or_default();
            if let Some(said) = said {
                told.named.insert(sender.clone(), said);
            }
            let client =
                extension.or_else(|| (told.named.get(&sender).cloned()).or((!sender.is_empty()).then_some(sender)));
            told.request_count += 1;
            if let Some(client) = client {
                told.clients.retain(|known| *known != client);
                told.clients.insert(0, client);
            }
            for call in calls {
                told.call_count += 1;
                told.calls.push_front(call);
            }
            told.calls.truncate(CALLS_KEPT);
        }
        self.ctx.request_repaint();
        match body {
            None => answer(202, &[], b"", going),
            Some(body) => answer(200, &[("Content-Type", "application/json")], body.as_bytes(), going),
        }
    }
}

// --- listening ----------------------------------------------------------------------

/// Reads what comes over a connection, and answers each whole request.
fn serve(mut stream: TcpStream, shared: &Shared, stop: &AtomicBool) {
    let _ = stream.set_read_timeout(Some(IDLE));
    let mut kept = Vec::new();
    let mut continued = false;
    let mut part = vec![0u8; 1 << 16];
    'connection: loop {
        loop {
            match read(&kept) {
                Read::Whole(request, length) => {
                    kept.drain(..length);
                    continued = false;
                    if stop.load(Ordering::SeqCst) {
                        break 'connection;
                    }
                    let sent = stream.write_all(&shared.answer(&request));
                    if sent.is_err() || request.closes {
                        break 'connection;
                    }
                }
                Read::More { go_ahead } => {
                    // (curl waits to be told to go on, with a long message.)
                    if go_ahead && !continued {
                        continued = true;
                        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                    }
                    break;
                }
                Read::Bad(status) => {
                    let _ = stream.write_all(&answer(status, &[], b"", Going::Last));
                    break 'connection;
                }
            }
        }
        match stream.read(&mut part) {
            Ok(0) | Err(_) => break,
            Ok(count) => kept.extend_from_slice(&part[..count]),
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}

/// The server while it listens: dropped, it stops.
struct Listening {
    at: SocketAddr,
    stop: Arc<AtomicBool>,
    /// The connections there are, to close them as it stops.
    connections: Arc<Mutex<HashMap<u64, TcpStream>>>,
    thread: Option<JoinHandle<()>>,
}

impl Listening {
    /// Listens at `port` of this computer, for this computer alone.
    fn start(port: u16, shared: Arc<Shared>) -> std::io::Result<Listening> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let at = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let connections: Arc<Mutex<HashMap<u64, TcpStream>>> = Arc::default();
        let (stopped, open) = (stop.clone(), connections.clone());
        let thread = std::thread::Builder::new().name("mcp".into()).spawn(move || {
            let mut taken = 0;
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                taken += 1;
                let id = taken;
                if let Ok(kept) = stream.try_clone() {
                    held(&open).insert(id, kept);
                }
                let (shared, stop, connections) = (shared.clone(), stopped.clone(), open.clone());
                let served = std::thread::Builder::new().name("mcp-agent".into()).spawn(move || {
                    serve(stream, &shared, &stop);
                    held(&connections).remove(&id);
                });
                // (No thread for it: it's let go.)
                if served.is_err() {
                    held(&open).remove(&id);
                }
            }
        })?;
        Ok(Listening {
            at,
            stop,
            connections,
            thread: Some(thread),
        })
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // (It's waiting for someone to connect: someone does.)
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_secs(1));
        for (_, connection) in held(&self.connections).drain() {
            let _ = connection.shutdown(Shutdown::Both);
        }
        // Its address is free again once it's through: waited for a
        // moment, so that it can be listened at again straight away.
        if let Some(thread) = self.thread.take() {
            let until = Instant::now() + Duration::from_secs(1);
            while !thread.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

// --- the server, as the app has it ---------------------------------------------------

/// How the server is.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Off,
    Running,
    /// On, and not running: why.
    Failed(String),
}

/// What was copied just now, to say so on its button for a moment.
#[derive(Clone, Copy, PartialEq)]
enum Copied {
    Address,
    Step,
}

/// The server's window, while it's up.
#[derive(Default)]
struct Window {
    /// Which agent it's shown how to connect: one of those there are,
    /// or (past them) any other.
    agent: usize,
    /// It's being asked whether the address is to end in another code.
    confirming: bool,
    copied: Option<(Copied, f64)>,
    tools_shown: bool,
}

/// A code for the address to end in: what only someone told the address
/// knows.
fn new_code() -> String {
    use std::hash::{BuildHasher, Hasher};
    const LETTERS: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut code = String::new();
    while code.len() < 16 {
        // (Each of these is keyed with what the system gives at random.)
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos()),
        );
        let mut drawn = hasher.finish();
        for _ in 0..8 {
            code.push(LETTERS[(drawn & 31) as usize] as char);
            drawn >>= 5;
        }
    }
    code
}

/// The MCP server: whether it runs, where, and what it has to show.
pub struct Agents {
    shared: Arc<Shared>,
    asks: Receiver<Ask>,
    listening: Option<Listening>,
    /// Why it isn't running, where it's on and isn't.
    failed: Option<String>,
    /// Where it's to listen. (0: wherever there's room, for a test.)
    port: u16,
    /// Each design as an agent last had it, by its tab, and the number
    /// it went by then: another once the design is different.
    known: HashMap<u64, (Design, u64)>,
    /// The extension that's running, while one is: its run, and the
    /// design it works on, by what it goes by.
    guest: Option<(u64, String)>,
    /// The server was started for that extension, and is to stop with it.
    for_guest: bool,
    window: Option<Window>,
}

/// The next number a design's state goes by: never one there was.
fn next_revision() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl Agents {
    /// The server as the app starts: running, where it was left on.
    pub fn new(ctx: &egui::Context, settings: &mut Settings) -> Agents {
        let (asking, asks) = channel();
        let code = settings.mcp_code.clone().unwrap_or_default();
        let shared = Arc::new(Shared {
            path: Mutex::new(format!("/mcp/{code}")),
            session: Mutex::new(None),
            guest: Mutex::new(None),
            asking,
            names: Arc::default(),
            told: Mutex::default(),
            ctx: ctx.clone(),
            lesson: Arc::default(),
            teaching: Arc::default(),
            held: Arc::new(AtomicU64::new(HELD.as_millis() as u64)),
            heard: Mutex::default(),
        });
        let mut agents = Agents {
            shared,
            asks,
            listening: None,
            failed: None,
            port: PORT,
            known: HashMap::new(),
            guest: None,
            for_guest: false,
            window: None,
        };
        if settings.mcp_server {
            agents.start(settings);
        }
        agents
    }

    /// Listens somewhere else from now on: wherever there's room, at 0.
    pub fn listen_at(&mut self, port: u16) {
        self.port = port;
    }

    /// A call that waits for a lesson is held this long from now on, in
    /// place of [`HELD`]. (For a test, which can't wait three quarters
    /// of a minute for a lesson to outlast its call, and for a trial of
    /// the teacher; the app never asks.)
    pub fn hold_for(&self, held: Duration) {
        (self.shared.held).store(held.as_millis() as u64, Ordering::Relaxed);
    }

    /// Every message that comes from now on, and what it's answered,
    /// told to whoever asks here as well: for a trial of an agent, which
    /// writes down what it called and what it was told. (The app itself
    /// never asks.)
    pub fn overhear(&self) -> Receiver<Heard> {
        let (heard, hears) = channel();
        *held(&self.shared.heard) = Some(heard);
        hears
    }

    pub fn state(&self) -> State {
        match (&self.listening, &self.failed) {
            (Some(_), _) => State::Running,
            (None, Some(why)) => State::Failed(why.clone()),
            (None, None) => State::Off,
        }
    }

    /// Where an agent reaches it, while it runs.
    pub fn address(&self) -> Option<String> {
        let at = self.listening.as_ref()?.at;
        Some(format!("http://{at}{}", held(&self.shared.path)))
    }

    /// Turns it on or off, from now on.
    pub fn turn(&mut self, on: bool, settings: &mut Settings) {
        settings.runs_mcp(on);
        if on {
            // (Whatever it was started for, it's the person's now.)
            self.for_guest = false;
            self.start(settings);
        } else {
            self.listening = None;
            self.failed = None;
        }
    }

    /// Runs it for as long as the app does, for the agent asked from
    /// the Agent panel to work through: whether it runs when the app
    /// is opened stays as it was set.
    pub fn lend(&mut self, settings: &mut Settings) {
        self.for_guest = false;
        self.start(settings);
    }

    /// Lets an extension in for as long as it runs: to one design (by
    /// what it goes by) and no other, to change it or, without
    /// `writes`, to read it alone. Gives the address it's reached at,
    /// which is told to it alone and is no address once it's
    /// [dismissed](Agents::dismiss); or why the server isn't running.
    /// (Where the server was off, it runs for as long as the extension
    /// does, and is off again after.)
    pub fn admit(&mut self, design: &str, name: &str, writes: bool, settings: &mut Settings) -> Result<String, String> {
        let was_off = self.listening.is_none();
        self.start(settings);
        let Some(at) = self.listening.as_ref().map(|listening| listening.at) else {
            // (Why it isn't is the extension's to be told, not the
            // server's to show from now on.)
            return Err(self.failed.take().unwrap_or_default());
        };
        self.for_guest = was_off;
        let run = next_revision();
        let visitor = Visitor {
            shelf: self.shared.shelf(Some(run), None),
            design: design.to_string(),
            writes,
        };
        let session = Session::hosted(Box::new(visitor), document::fonts().clone(), document::line_fonts());
        let path = format!("/mcp/{}", new_code());
        *held(&self.shared.guest) = Some(Guest {
            path: path.clone(),
            name: name.to_string(),
            session: Arc::new(Mutex::new(session)),
        });
        self.guest = Some((run, design.to_string()));
        Ok(format!("http://{at}{path}"))
    }

    /// The extension that was let in has run: its address is none, and
    /// what it asked and wasn't answered yet isn't.
    pub fn dismiss(&mut self) {
        *held(&self.shared.guest) = None;
        self.guest = None;
        if std::mem::take(&mut self.for_guest) {
            self.listening = None;
        }
    }

    fn start(&mut self, settings: &mut Settings) {
        // (A rehearsing copy of the app opens no server, and no port.)
        if self.listening.is_some() || crate::rehearsal::bars("the agent server") {
            return;
        }
        // (Its address ends in a code from the first time it runs.)
        if settings.mcp_code.is_none() {
            self.code(&new_code(), settings);
        }
        match Listening::start(self.port, self.shared.clone()) {
            Ok(listening) => (self.listening, self.failed) = (Some(listening), None),
            Err(why) if why.kind() == std::io::ErrorKind::AddrInUse => {
                self.failed = Some(words().mcp_port_taken(self.port));
            }
            Err(why) => self.failed = Some(why.to_string()),
        }
    }

    fn code(&mut self, code: &str, settings: &mut Settings) {
        settings.mcp_coded(code);
        *held(&self.shared.path) = format!("/mcp/{code}");
    }

    /// Another code, for an address that got to someone it shouldn't
    /// have: it's answered at the new one alone from now on.
    pub fn renew_code(&mut self, settings: &mut Settings) {
        self.code(&new_code(), settings);
    }

    /// The agents that have called, the latest first.
    pub fn clients(&self) -> Vec<String> {
        held(&self.shared.told).clients.clone()
    }

    /// The latest calls, the latest first.
    pub fn calls(&self) -> Vec<Call> {
        held(&self.shared.told).calls.iter().cloned().collect()
    }

    /// How many tools were called, and how many requests there were.
    pub fn counts(&self) -> (usize, usize) {
        let told = held(&self.shared.told);
        (told.call_count, told.request_count)
    }

    /// Says whether teaching mode is on, for the server to tell an
    /// agent from outside by, in the design it reads.
    pub fn teaching(&self, on: bool) {
        self.shared.teaching.store(on, Ordering::SeqCst);
    }

    /// Says how the open lesson stands, for the server to tell agents
    /// by: each frame, and (`drawn` false) while the window isn't drawn,
    /// when it was last drawn staying what it was.
    pub fn glance(&self, playing: Option<String>, open: Option<String>, preparing: bool, drawn: bool) {
        let mut glance = held(&self.shared.lesson);
        let last = glance.drawn;
        *glance = Glance {
            playing,
            open,
            preparing,
            drawn: if drawn { Some(Instant::now()) } else { last },
        };
    }

    /// What's next asked of the app, if anything is. (What was asked
    /// too long ago for its answer to be waited for still is let go;
    /// and so is what an extension asked whose run is over, and what
    /// anyone else would change of the design an extension is at work
    /// on: whoever asked is told to try again in a moment.)
    pub fn asked(&mut self) -> Option<What> {
        loop {
            let ask = self.asks.try_recv().ok()?;
            if ask.at.elapsed() >= PATIENCE {
                continue;
            }
            let let_go = match (ask.run, &self.guest) {
                (Some(run), Some((running, _))) => run != *running,
                (Some(_), None) => true,
                (None, Some((_, design))) => ask.what.changes(design),
                (None, None) => false,
            };
            if !let_go {
                return Some(ask.what);
            }
        }
    }

    /// The number a design's state goes by, for an agent to tell
    /// whether it's the one it had: `tab` is the design's, wherever it
    /// stands among the rest.
    pub fn revision(&mut self, tab: u64, design: &Design) -> u64 {
        match self.known.get(&tab) {
            Some((had, revision)) if had == design => *revision,
            _ => {
                let revision = next_revision();
                self.known.insert(tab, (design.clone(), revision));
                revision
            }
        }
    }

    /// Only these tabs are there still: what's known of any other goes.
    pub fn keep_only(&mut self, tabs: &[u64]) {
        if self.known.len() > tabs.len() {
            self.known.retain(|tab, _| tabs.contains(tab));
        }
    }

    /// Brings its window up.
    pub fn open(&mut self) {
        self.window = Some(Window::default());
    }

    pub fn is_open(&self) -> bool {
        self.window.is_some()
    }
}

// --- its window -------------------------------------------------------------------------

/// The plug that stands for the server, tinted by how it is: green
/// while it runs, red where it couldn't start, plain while it's off;
/// and, on or failed, a dot of the same at its corner.
pub fn plug(ui: &Ui, rect: Rect, state: &State) {
    let colors = theme::palette(ui.ctx());
    let ink = match state {
        State::Off => colors.icon(),
        State::Running => colors.success,
        State::Failed(_) => colors.error,
    };
    let picture = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
    icons::paint(ui.painter(), Icon::Plug, picture, ink);
    if *state != State::Off {
        let at = rect.right_top() + vec2(-7.0, 7.0);
        ui.painter().circle_filled(at, 4.5, colors.bar);
        ui.painter().circle_filled(at, 3.0, ink);
    }
}

/// How the server is, in words, and the color they're said in.
pub fn said_of(state: &State, ui: &Ui) -> (String, Color32) {
    let colors = theme::palette(ui.ctx());
    let words = words();
    match state {
        State::Off => (words.mcp_stopped.to_string(), colors.text_secondary),
        State::Running => (words.mcp_running.to_string(), colors.success),
        State::Failed(why) => (words.mcp_couldnt_start(why), colors.error),
    }
}

fn section(ui: &mut Ui, name: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(14.0);
    ui.label(
        egui::RichText::new(crate::words::capitals(name))
            .font(theme::font(11.0, SEMIBOLD))
            .color(colors.text_secondary),
    );
    ui.add_space(4.0);
}

fn quiet(ui: &mut Ui, text: &str) {
    let colors = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(theme::regular(12.0))
            .color(colors.text_secondary),
    );
}

/// Something to give an agent, as it's typed; and a button that copies
/// it, and says so for a moment.
fn copyable(ui: &mut Ui, text: &str, which: Copied, copied: &mut Option<(Copied, f64)>) {
    let colors = theme::palette(ui.ctx());
    let words = words();
    let now = ui.input(|input| input.time);
    let just = copied.is_some_and(|(what, when)| what == which && now - when < 1.5);
    ui.horizontal(|ui| {
        let wide = ui.available_width() - 80.0 - 8.0;
        egui::Frame::new()
            .fill(colors.field)
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(wide - 16.0);
                let typed = egui::RichText::new(text).font(theme::code(11.5)).color(colors.text);
                ui.add(egui::Label::new(typed).wrap().selectable(true));
            });
        if widgets::capsule(ui, if just { words.copied } else { words.copy }, false, true).clicked() {
            ui.ctx().copy_text(text.to_string());
            *copied = Some((which, now));
        }
    });
    if just {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    }
}

impl Agents {
    /// The server's window: whether it's on, where an agent reaches it
    /// and how to have one connect, who has, what they've done, and the
    /// tools they're offered.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        if self.window.is_none() {
            return;
        }
        let colors = theme::palette(ctx);
        let words = words();
        let state = self.state();
        let address = self.address();
        let (clients, calls, counts) = (self.clients(), self.calls(), self.counts());
        let on = settings.mcp_server;
        let (mut turn, mut renew, mut done) = (None, false, false);
        let window = self.window.get_or_insert_with(Window::default);
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(20))
            .corner_radius(theme::TILE);
        let shown = egui::Modal::new(egui::Id::unique("mcp-server"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.horizontal(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    plug(ui, mark, &State::Off);
                    ui.label(
                        egui::RichText::new(words.mcp_server)
                            .font(theme::font(14.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::switch(ui, words.mcp_server, on).clicked() {
                            turn = Some(!on);
                        }
                    });
                });
                ui.add_space(2.0);
                let (said, ink) = said_of(&state, ui);
                let told = ui.label(egui::RichText::new(&said).font(theme::font(12.0, SEMIBOLD)).color(ink));
                told.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, &said));
                ui.add_space(4.0);
                quiet(ui, words.mcp_about);
                if let Some(address) = &address {
                    ui.add_space(10.0);
                    let (line, _) = ui.allocate_exact_size(vec2(WIDE, 1.0), Sense::hover());
                    ui.painter()
                        .hline(line.x_range(), line.center().y, egui::Stroke::new(1.0, colors.divider));
                    // (As tall as there's room for in the window.)
                    let tall = (ctx.content_rect().height() - 280.0).clamp(160.0, 420.0);
                    egui::ScrollArea::vertical()
                        .id_salt("mcp-server")
                        .max_height(tall)
                        .min_scrolled_height(tall)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(WIDE - 12.0);
                            section(ui, words.mcp_address);
                            copyable(ui, address, Copied::Address, &mut window.copied);
                            ui.add_space(4.0);
                            quiet(ui, words.mcp_address_about);
                            ui.add_space(6.0);
                            if window.confirming {
                                ui.label(
                                    egui::RichText::new(words.mcp_new_code_ask)
                                        .font(theme::font(13.0, SEMIBOLD))
                                        .color(colors.text),
                                );
                                quiet(ui, words.mcp_new_code_about);
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if widgets::capsule(ui, words.cancel, false, true).clicked() {
                                        window.confirming = false;
                                    }
                                    if widgets::capsule(ui, words.mcp_change_code, true, true).clicked() {
                                        window.confirming = false;
                                        renew = true;
                                    }
                                });
                            } else if widgets::capsule(ui, words.mcp_new_code, false, true).clicked() {
                                window.confirming = true;
                            }

                            section(ui, words.mcp_connect);
                            let mut choices: Vec<&str> = Agent::ALL.iter().map(|agent| agent.name()).collect();
                            choices.push(words.mcp_other);
                            widgets::segmented(ui, "mcp-agent", &choices, &mut window.agent, WIDE - 12.0);
                            ui.add_space(8.0);
                            let reached = Reached::At(address);
                            match Agent::ALL.get(window.agent) {
                                Some(agent) => {
                                    for step in connect::steps(*agent, reached) {
                                        match step {
                                            Step::Run(command) => {
                                                quiet(ui, words.mcp_run_this);
                                                ui.add_space(2.0);
                                                copyable(ui, &command, Copied::Step, &mut window.copied);
                                            }
                                            Step::Write { file, text } => {
                                                quiet(ui, &words.mcp_add_to(file));
                                                ui.add_space(2.0);
                                                copyable(ui, &text, Copied::Step, &mut window.copied);
                                                ui.add_space(2.0);
                                                quiet(ui, words.mcp_beside);
                                            }
                                        }
                                    }
                                }
                                None => {
                                    quiet(ui, words.mcp_other_entry);
                                    ui.add_space(2.0);
                                    copyable(ui, &connect::entry(reached), Copied::Step, &mut window.copied);
                                }
                            }

                            section(ui, words.mcp_clients);
                            if clients.is_empty() {
                                quiet(ui, words.mcp_no_clients);
                            }
                            for client in &clients {
                                ui.label(
                                    egui::RichText::new(client)
                                        .font(theme::regular(13.0))
                                        .color(colors.text),
                                );
                            }

                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(crate::words::capitals(words.mcp_activity))
                                        .font(theme::font(11.0, SEMIBOLD))
                                        .color(colors.text_secondary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    quiet(ui, &words.mcp_counts(counts.0, counts.1));
                                });
                            });
                            ui.add_space(4.0);
                            if calls.is_empty() {
                                quiet(ui, words.mcp_no_calls);
                            }
                            for call in &calls {
                                ui.horizontal(|ui| {
                                    let (mark, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                                    let (icon, ink) = if call.failed {
                                        (Icon::Issue, colors.error)
                                    } else {
                                        (Icon::CheckCircle, colors.success)
                                    };
                                    icons::paint(ui.painter(), icon, mark.shrink(1.0), ink);
                                    ui.label(
                                        egui::RichText::new(&call.tool)
                                            .font(theme::code(12.0))
                                            .color(colors.text),
                                    );
                                    if let Some(design) = &call.design {
                                        quiet(ui, design);
                                    }
                                    if call.failed {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(words.mcp_failed)
                                                    .font(theme::regular(12.0))
                                                    .color(colors.error),
                                            );
                                        });
                                    }
                                });
                            }

                            ui.add_space(14.0);
                            let tools = broidy_mcp::offered_with(Some(HOLDS));
                            let folded = widgets::quiet(ui, words.mcp_tools(tools.len()), 12.0);
                            if folded.clicked() {
                                window.tools_shown = !window.tools_shown;
                            }
                            if window.tools_shown {
                                ui.add_space(4.0);
                                for tool in &tools {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(tool.name)
                                                .font(theme::code(12.0))
                                                .color(colors.text),
                                        );
                                        quiet(ui, tool.title);
                                    });
                                }
                            }
                        });
                }
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    done = widgets::capsule(ui, words.done, true, true).clicked();
                });
            });
        let escaped = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(on) = turn {
            self.turn(on, settings);
        }
        if renew {
            self.renew_code(settings);
        }
        if done || escaped || shown.should_close() {
            self.window = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(data: &[u8]) -> (Request, usize) {
        match read(data) {
            Read::Whole(request, length) => (request, length),
            other => panic!("not a whole request: {other:?}"),
        }
    }

    #[test]
    fn a_request_is_read_once_all_of_it_is_there() {
        let sent = b"POST /mcp/abc?x=1 HTTP/1.1\r\nHost: here\r\nContent-Length: 7\r\nUser-Agent: curl/8\r\n\r\n{\"a\"";
        assert_eq!(read(sent), Read::More { go_ahead: false });
        // (No more than it says it's long: what's next is another's.)
        let mut longer = sent.to_vec();
        longer.extend_from_slice(b":1}POST");
        let (request, length) = whole(&longer);
        assert_eq!((request.method.as_str(), request.path.as_str()), ("POST", "/mcp/abc"));
        assert_eq!(request.body, b"{\"a\":1}");
        assert_eq!(request.headers["user-agent"], "curl/8");
        assert!(!request.closes);
        assert_eq!(length, longer.len() - 4);
        // It waits to be told to go on, where it says it does.
        let waiting = b"POST /mcp/abc HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 9\r\n\r\n";
        assert_eq!(read(waiting), Read::More { go_ahead: true });
        // And it's the last on its connection, where it says so.
        let (last, _) = whole(b"GET / HTTP/1.1\r\nConnection: close\r\n\r\n");
        assert!(last.closes && last.body.is_empty());
        assert!(whole(b"GET / HTTP/1.0\r\n\r\n").0.closes);
    }

    #[test]
    fn a_smart_object_an_agent_makes_is_named_as_the_apps_own_are() {
        // (In the language the app speaks: an eye as the Eye Generator
        // names one, and a pair's parts by the side, as Generate Pair
        // names them; a flower as the Flower Generator does.)
        let (asking, _) = channel();
        let shelf = Shelf {
            asking,
            names: Default::default(),
            ctx: egui::Context::default(),
            run: None,
            lesson: Arc::default(),
            role: None,
            teaching: Arc::default(),
            held: Arc::default(),
        };
        let design = Design::new("Eyes");
        let eye = shelf.smart_names(&design, "eye");
        assert_eq!(eye, Some((eye_panel::eye_name(&design), eye_panel::part_names())));
        let (called, parts) = eye.unwrap_or_default();
        assert_eq!(called, "Eye 1");
        assert_eq!(
            (parts["iris"].as_str(), parts["left"].as_str(), parts["right"].as_str()),
            ("Iris", "Left {}", "Right {}")
        );
        let flower = shelf.smart_names(&design, "flower");
        assert_eq!(
            flower,
            Some((flower_panel::flower_name(&design), flower_panel::part_names()))
        );
        assert_eq!(shelf.smart_names(&design, "tree"), None);
    }

    #[test]
    fn a_call_that_waits_for_a_lesson_is_let_go_before_its_caller_gives_up() {
        let now = Instant::now();
        let seen = |ago: u64| Glance {
            playing: Some("A lesson is playing in Broidy's window (step 2 of 5).".into()),
            open: Some("step 2 of 5".into()),
            preparing: false,
            drawn: now.checked_sub(Duration::from_secs(ago)),
        };
        // While it plays and its caller still waits, nothing is said.
        assert_eq!(released(&seen(0), Duration::from_secs(30), now), None);
        assert_eq!(released(&seen(4), HELD - Duration::from_secs(1), now), None);
        // A quarter of a minute short of the one an agent's program
        // gives a call to be answered in, it's told the lesson is
        // still playing: that its turn ends there, and nothing of
        // looking at the screen to see how it goes.
        assert!(HELD <= Duration::from_secs(45), "{HELD:?}");
        let still = released(&seen(0), HELD, now).expect("let go");
        assert!(
            still.contains("still playing") && still.contains("step 2 of 5"),
            "{still}"
        );
        assert!(still.contains("Your turn ends here"), "{still}");
        assert!(!still.contains("`screen`") && !still.contains("gui_guide's"), "{still}");
        // A window that hasn't been drawn for a while isn't in sight.
        let unseen = released(&seen(UNSEEN.as_secs()), Duration::from_secs(1), now).expect("let go");
        assert!(
            unseen.contains("isn't in sight") && unseen.contains("step 2 of 5"),
            "{unseen}"
        );
        // With no lesson open there's nothing to say: its own answer is
        // on its way.
        assert_eq!(released(&Glance::default(), HELD, now), None);
    }

    #[test]
    fn what_isnt_a_request_is_refused() {
        assert_eq!(read(b"hello\r\n\r\n"), Read::Bad(400));
        assert_eq!(read(b"GET / SPDY/3\r\n\r\n"), Read::Bad(400));
        assert_eq!(read(b"POST / HTTP/1.1\r\nContent-Length: lots\r\n\r\n"), Read::Bad(400));
        let long = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", MOST_BODY + 1);
        assert_eq!(read(long.as_bytes()), Read::Bad(413));
        assert_eq!(read(&vec![b'a'; MOST_HEAD + 1]), Read::Bad(431));
    }

    #[test]
    fn what_comes_in_chunks_is_put_together() {
        let head = b"POST /mcp/abc HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        let mut sent = head.clone();
        sent.extend_from_slice(b"4\r\n{\"a\"\r\n3;last\r\n:1}\r\n");
        assert_eq!(read(&sent), Read::More { go_ahead: false });
        sent.extend_from_slice(b"0\r\n\r\n");
        let (request, length) = whole(&sent);
        assert_eq!(request.body, b"{\"a\":1}");
        assert_eq!(length, sent.len());
        let mut bad = head;
        bad.extend_from_slice(b"four\r\n");
        assert_eq!(read(&bad), Read::Bad(400));
    }

    #[test]
    fn an_answer_says_whether_its_the_last() {
        let said = String::from_utf8(answer(200, &[("Content-Type", "application/json")], b"{}", Going::On)).unwrap();
        assert!(said.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(said.contains("Content-Type: application/json\r\n"));
        assert!(said.ends_with("\r\n\r\n2\r\n{}\r\n0\r\n\r\n") && !said.contains("Connection"));
        let refused = String::from_utf8(answer(404, &[], b"", Going::Last)).unwrap();
        assert!(refused.starts_with("HTTP/1.1 404 Not Found\r\n") && refused.contains("Connection: close\r\n"));
        // How it goes is the request's: the last where it says so.
        let (asked, _) = whole(b"POST / HTTP/1.1\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(Going::to(&asked), Going::On);
        let (last, _) = whole(b"POST / HTTP/1.1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(Going::to(&last), Going::Last);
    }

    #[test]
    fn to_a_request_of_http_1_0_an_answer_goes_as_it_is_and_the_connection_closes() {
        // (HTTP/1.0 knows no chunks: the answer ends where the
        // connection does, and its length isn't said there either.)
        let (old, _) = whole(b"POST / HTTP/1.0\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(Going::to(&old), Going::Plain);
        let (head, body) = parted(answer(
            200,
            &[("Content-Type", "application/json")],
            b"{}",
            Going::Plain,
        ));
        assert!(head.contains("Connection: close\r\n"), "{head}");
        assert!(!head.contains("Transfer-Encoding"), "{head}");
        assert!(!head.to_ascii_lowercase().contains("content-length"), "{head}");
        assert_eq!(body, b"{}");
    }

    /// An answer as it's sent, its head and its body apart.
    fn parted(sent: Vec<u8>) -> (String, Vec<u8>) {
        let at = find(&sent, b"\r\n\r\n", 0).expect("a head");
        (
            String::from_utf8(sent[..at + 4].to_vec()).unwrap(),
            sent[at + 4..].to_vec(),
        )
    }

    #[test]
    fn an_answer_comes_in_chunks_and_never_says_how_long_it_is() {
        // (On some Windows PCs another program rewrites an answer that
        // says how long it is, and damages it, so that agents can't
        // connect: one that comes in chunks it lets through.)
        let (head, body) = parted(answer(
            200,
            &[("Content-Type", "application/json")],
            b"{\"a\":1}",
            Going::On,
        ));
        assert!(head.contains("Transfer-Encoding: chunked\r\n"), "{head}");
        assert!(!head.to_ascii_lowercase().contains("content-length"), "{head}");
        assert_eq!(body, b"7\r\n{\"a\":1}\r\n0\r\n\r\n");
        assert!(matches!(unchunked(&body), Chunks::Whole(whole, used) if whole == b"{\"a\":1}" && used == body.len()));
        // The empty ones too: a notice's, and a refusal's.
        for (status, going) in [(202, Going::On), (404, Going::Last)] {
            let (head, body) = parted(answer(status, &[], b"", going));
            assert!(head.contains("Transfer-Encoding: chunked\r\n"), "{head}");
            assert!(!head.to_ascii_lowercase().contains("content-length"), "{head}");
            assert_eq!(body, b"0\r\n\r\n");
        }
    }

    #[test]
    fn a_code_is_sixteen_letters_and_another_each_time() {
        let (one, other) = (new_code(), new_code());
        assert_eq!(one.len(), 16);
        assert!(
            one.chars()
                .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
        );
        assert_ne!(one, other);
    }
}
