//! A trial of the teacher: a real agent asked one thing in a real window
//! of the app, as a person would ask it with Teaching Mode on, and
//! everything that came of it written down. For whoever works on
//! Teaching Mode: what the teacher is told (its brief, the window's
//! guide, `teach`'s own words) can only be judged by what a real agent
//! makes of it.
//!
//! It's an example of the crate, built only when asked for and never
//! part of the app, and it's run by hand, never by a test:
//!
//! ```text
//! cargo run -p broidy-desktop --example teacher_trial -- trial.json a-folder
//! ```
//!
//! **It starts a real agent's program (Claude Code), which spends the
//! usage of whoever is signed in to it.** The program is started as the
//! Agent panel starts its teacher, by the panel's own code: none of its
//! own tools, only the teacher's tools of Broidy's server, the teacher's
//! brief, the model and effort the app uses when none is chosen, in the
//! folder the app gives it. The message goes through the panel as one
//! sent with the cap on does, so who answers, the design's note, the
//! rehearsal and the lesson are the app's own.
//!
//! The app it opens is a copy apart: its settings, chats, lessons and
//! the agent's folder are in `a-folder/app`, made anew each time (nobody
//! else's are read or written); its agent server listens at a port the
//! system gives it, with a code of its own; no update is looked for, no
//! dialog of the system's is shown and the clipboard is never touched.
//! The window opens without taking the keys from whatever has them, and
//! closes by itself.
//!
//! The trial is a JSON object:
//! - `ask`: the person's message; or `asks`, several, each sent once the
//!   one before is answered and its lesson has played (the lesson stays
//!   open, as it does for someone who writes again without pressing End).
//! - `lesson`: instead of `ask`, a lesson as `teach` takes it, played
//!   with no agent at all (or `lessons`, several calls of it): to try
//!   the seam itself, or a lesson a teacher gave over again.
//! - `before`: calls made first through the app's own server, as an
//!   agent from outside makes them, to have something in the design:
//!   `[{"tool": "add_shape", "arguments": {...}}]`, with `"$design"` for
//!   the design in front.
//! - `held`: how many seconds a call of `teach` is held before it's let
//!   go with the lesson playing on (the app's own 45, where left out): a
//!   shorter one has a short lesson outlast its call, to see the turn its
//!   teacher is given after it without a long lesson.
//! - `seconds`: the most the whole trial lasts (300); `dark`; `speed`,
//!   the lesson's pace (1, the app's own); `agents`: the folder the
//!   agent's program is in (the first on the PATH that has it); `focus`:
//!   true has the window take the keys as any window does; `on_top`:
//!   true keeps the window over the others, still without the keys (a
//!   window opened without them opens behind what's in front, and one
//!   that's covered whole isn't drawn, so its lesson doesn't play: a
//!   trial of 2026-12-21 waited 167 s for its window to be uncovered,
//!   its teacher told meanwhile that the window wasn't in sight).
//!
//! Started from inside an agent's own session, the shell hands down that
//! session's variables (`CLAUDE…`, `ANTHROPIC…`, `MCP_…`): take them out
//! of the shell first, for the program to start as it does for a person.
//!
//! What it writes in `a-folder`: `told.txt`, everything in the order it
//! happened, with when; `result.json`, the same sorted out (each call
//! the teacher made, when, what it was given and answered; when the
//! lesson opened and each step began; whether each step was shown; what
//! was said in the chat; each turn the teacher was given to see how its
//! lesson came out, with when it began and how long it took, and which
//! calls were made in it; the design left; `check_design`'s answer);
//! `design.png`, the app's own picture of the design (`preview`);
//! `teach-N.png`, each picture an answer of `teach`'s came with; and
//! `look-N.png`, the picture the teacher was shown in each such turn.

use broidy_desktop::agents::Heard;
use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::assistant::Line;
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::panels::Panel;
use broidy_desktop::settings::{Appearance, Settings};
use broidy_desktop::teacher::State;
use broidy_desktop::words::words;
use eframe::egui;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Asks the trial's own app's server something, as an agent from
/// anywhere would: on a thread of its own, since the window answers.
fn post(address: &str, tool: &str, arguments: Value) -> Value {
    use std::io::Read as _;
    let Some((host, path)) = address.strip_prefix("http://").and_then(|rest| rest.split_once('/')) else {
        return json!({"error": "no address"});
    };
    let message =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}});
    let body = message.to_string();
    let Ok(mut stream) = std::net::TcpStream::connect(host) else {
        return json!({"error": "not reached"});
    };
    let sent = write!(
        stream,
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if sent.is_err() {
        return json!({"error": "not sent"});
    }
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    let body = &body_of(&answer);
    serde_json::from_str(body).unwrap_or_else(|_| json!({"error": "not an answer"}))
}

/// Makes `calls` one after another through the app's server, `"$design"`
/// standing for the design in front; what each answered.
fn made(address: &str, calls: Vec<Value>) -> Vec<String> {
    let listed = post(address, "list_designs", json!({}));
    let (listed, _) = parts(&listed["result"]);
    let listed: Value = serde_json::from_str(&listed).unwrap_or_default();
    let design = listed["designs"][0]["design"].clone();
    let mut said = Vec::new();
    for call in calls {
        let tool = call["tool"].as_str().unwrap_or_default().to_string();
        let mut given = call["arguments"].clone();
        if given["design"] == "$design" {
            given["design"] = design.clone();
        }
        let (answer, _) = parts(&post(address, &tool, given)["result"]);
        said.push(format!("BEFORE {tool}: {answer}"));
    }
    said
}

/// What a tool's answer says, in words; and its pictures, as PNG.
fn parts(result: &Value) -> (String, Vec<Vec<u8>>) {
    let mut said = Vec::new();
    let mut pictures = Vec::new();
    for part in result["content"].as_array().into_iter().flatten() {
        match part["type"].as_str() {
            Some("text") => said.push(part["text"].as_str().unwrap_or_default().to_string()),
            Some("image") => pictures.push(unbase64(part["data"].as_str().unwrap_or_default())),
            _ => {}
        }
    }
    (said.join("\n"), pictures)
}

fn unbase64(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0u32, 0);
    for letter in text.bytes() {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
    }
    bytes
}

/// What the trial is in the middle of.
enum Doing {
    /// The window being laid out, for a few frames.
    Settling,
    /// The calls that come first.
    Before(Receiver<Vec<String>>),
    /// The agent at work on the message.
    Turn,
    /// A lesson given with no agent: its answer waited for.
    Scripted(Receiver<Result<String, String>>),
    /// The lesson playing on, the agent done: since when.
    Lesson(Instant),
    /// The lesson over: whether its teacher is given a turn to see how
    /// it came out is waited for, a moment.
    Over(Instant),
    /// The teacher looking at how its lesson came out: since when.
    Look(Instant),
    /// The design looked at through the server, at the end.
    After(Receiver<(Value, Value)>),
}

struct Trial {
    app: App,
    #[cfg(target_os = "macos")]
    menu: Option<broidy_desktop::system_menu::SystemMenu>,
    folder: PathBuf,
    told: std::fs::File,
    began: Instant,
    frames: u64,
    limit: f64,
    pace: f32,
    before: Vec<Value>,
    /// How many turns the teacher was given to see how a lesson came
    /// out, and whether it's in one.
    looks: usize,
    looking: bool,
    lessons: VecDeque<Value>,
    messages: VecDeque<String>,
    doing: Doing,
    heard: Receiver<Heard>,
    /// When the message in hand was sent.
    asked: Option<Instant>,
    /// What's written down of each message, the one in hand last.
    turns: Vec<Value>,
    lines: usize,
    stood: String,
    pictures: usize,
    /// How large the window is was written down.
    sized: bool,
}

impl Trial {
    fn at(&self) -> f64 {
        self.asked.unwrap_or(self.began).elapsed().as_secs_f64()
    }

    fn tell(&mut self, what: &str) {
        let (whole, at) = (self.began.elapsed().as_secs_f64(), self.at());
        let _ = writeln!(self.told, "[{whole:7.2} s | {at:7.2} s since asked] {what}");
        let _ = self.told.flush();
    }

    fn turn(&mut self) -> &mut Value {
        if self.turns.is_empty() {
            self.turns
                .push(json!({"calls": [], "lesson": [], "chat": [], "looks": []}));
        }
        self.turns.last_mut().expect("a turn")
    }

    /// What the server heard since the last frame: the teacher's calls
    /// are written down whole.
    fn hear(&mut self) {
        while let Ok(heard) = self.heard.try_recv() {
            let message: Value = serde_json::from_str(&heard.message).unwrap_or_default();
            let answer: Value = (heard.answer.as_deref())
                .and_then(|answer| serde_json::from_str(answer).ok())
                .unwrap_or_default();
            let whose = if heard.query.contains("role=teacher") {
                "teacher"
            } else {
                "trial"
            };
            let zero = self.asked.unwrap_or(self.began);
            let came = heard.came.saturating_duration_since(zero).as_secs_f64();
            let took = (heard.answered - heard.came).as_secs_f64();
            let method = message["method"].as_str().unwrap_or_default().to_string();
            if method != "tools/call" {
                if whose == "teacher" {
                    self.tell(&format!("the teacher's program: {method} (at {came:.2} s)"));
                    if self.turn().get("program_began").is_none() {
                        self.turn()["program_began"] = json!(came);
                    }
                }
                continue;
            }
            let tool = message["params"]["name"].as_str().unwrap_or_default().to_string();
            let given = message["params"]["arguments"].clone();
            let failed = answer.get("error").is_some() || answer["result"]["isError"] == true;
            let (mut said, pictures) = parts(&answer["result"]);
            if let Some(error) = answer.get("error") {
                said = error.to_string();
            }
            if whose == "trial" {
                continue;
            }
            let mut kept = Vec::new();
            for picture in pictures {
                self.pictures += 1;
                let name = format!("{tool}-{}.png", self.pictures);
                let _ = std::fs::write(self.folder.join(&name), picture);
                kept.push(name);
            }
            self.tell(&format!(
                "CALL {tool} at {came:.2} s, answered after {took:.2} s{}\n    given: {given}\n    answered: {said}{}",
                if failed { " (an error)" } else { "" },
                if kept.is_empty() {
                    String::new()
                } else {
                    format!("\n    with {}", kept.join(", "))
                }
            ));
            let call = json!({
                "tool": tool, "at": came, "took": took, "failed": failed,
                "given": given, "answered": said, "pictures": kept,
                "look": if self.looking { json!(self.looks) } else { Value::Null },
            });
            if let Some(calls) = self.turn()["calls"].as_array_mut() {
                calls.push(call);
            }
        }
    }

    /// The lesson, as it stands now; and the chat's new lines.
    fn watch(&mut self) {
        let standing = self.app.lesson();
        let now = (standing.as_ref()).map_or(String::new(), |standing| {
            format!(
                "step {}/{} {:?}{}{}",
                standing.step,
                standing.steps,
                standing.state,
                if standing.more { ", more to come" } else { "" },
                (standing.stopped.as_ref()).map_or(String::new(), |why| format!(": {why}"))
            )
        });
        if now != self.stood {
            let at = self.at();
            if self.stood.is_empty() && self.turn().get("lesson_opened").is_none() {
                self.turn()["lesson_opened"] = json!(at);
            }
            self.tell(&format!(
                "LESSON {}",
                if now.is_empty() { "closed" } else { now.as_str() }
            ));
            if let Some(standing) = &standing {
                let stands = json!({
                    "at": at, "step": standing.step, "steps": standing.steps,
                    "state": format!("{:?}", standing.state), "stopped": standing.stopped,
                });
                if let Some(lesson) = self.turn()["lesson"].as_array_mut() {
                    lesson.push(stands);
                }
            }
            self.stood = now;
        }
        let lines = self.app.panels.assistant.lines().to_vec();
        for line in lines.iter().skip(self.lines) {
            let (kind, text) = match line {
                Line::You(text) => ("you", text.clone()),
                Line::Said(text) => ("said", text.clone()),
                Line::Step { tool, given, .. } => ("step", format!("{tool} ({given})")),
                Line::Error(text) => ("error", text.clone()),
                Line::Done(text) => ("done", text.clone()),
                Line::Info(text) => ("info", text.clone()),
                Line::Offer { task, .. } => ("card", task.clone()),
                Line::Lesson { title, .. } => ("lesson's card", title.clone()),
            };
            self.tell(&format!("CHAT {kind}: {text}"));
            let at = self.at();
            if let Some(chat) = self.turn()["chat"].as_array_mut() {
                chat.push(json!({"at": at, "kind": kind, "text": text}));
            }
        }
        self.lines = lines.len();
    }

    /// The design as it is, each object by name, stitch, thread, box
    /// and outline.
    fn design(&self) -> Vec<Value> {
        (self.app.persons_design().objects.iter())
            .map(|object| {
                let b = object.path.tight_bounds();
                let bounds = [b.min.x, b.min.y, b.max.x, b.max.y].map(|mm| (mm * 10.0).round() / 10.0);
                json!({
                    "name": object.name,
                    "stitch": object.stitch.kind(),
                    "thread": object.thread.to_hex(),
                    "box": bounds,
                    "d": object.path.to_svg(2),
                })
            })
            .collect()
    }

    /// Sends the next message, as the person would with the cap on.
    fn ask(&mut self, ctx: &egui::Context) -> bool {
        let Some(message) = self.messages.pop_front() else {
            return false;
        };
        self.asked = Some(Instant::now());
        self.turns
            .push(json!({"message": message, "calls": [], "lesson": [], "chat": [], "looks": []}));
        self.tell(&format!("ASKED: {message}"));
        let asked = words().assistant.asked(&message);
        let settings = &mut self.app.settings;
        if !self.app.panels.assistant.ask(message, asked, ctx, settings) {
            self.tell("the panel didn't take the message");
            return false;
        }
        self.doing = Doing::Turn;
        true
    }

    /// The end: the design looked at through the app's own server.
    fn after(&mut self) {
        self.app.panels.assistant.stop_all();
        let Some(address) = self.app.agents.address() else {
            self.finish(Value::Null, Value::Null);
        };
        let (answer, answered) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let listed = post(&address, "list_designs", json!({}));
            let (listed, _) = parts(&listed["result"]);
            let listed: Value = serde_json::from_str(&listed).unwrap_or_default();
            let designs = listed["designs"].as_array().cloned().unwrap_or_default();
            let design = (designs.iter().find(|design| design["in_front"] == true))
                .or(designs.first())
                .map_or(Value::Null, |design| design["design"].clone());
            let checked = post(&address, "check_design", json!({"design": design}));
            let pictured = post(&address, "preview", json!({"design": design, "pixels": 900}));
            let _ = answer.send((checked, pictured));
        });
        self.doing = Doing::After(answered);
    }

    fn finish(&mut self, checked: Value, pictured: Value) -> ! {
        let (checked, _) = parts(&checked["result"]);
        let (_, pictures) = parts(&pictured["result"]);
        if let Some(picture) = pictures.first() {
            let _ = std::fs::write(self.folder.join("design.png"), picture);
        }
        let design = self.design();
        self.tell(&format!(
            "THE DESIGN has {} objects:{}",
            design.len(),
            (design.iter())
                .map(|object| format!(
                    "\n    {} {} {} {} d=\"{}\"",
                    object["name"].as_str().unwrap_or_default(),
                    object["stitch"].as_str().unwrap_or_default(),
                    object["thread"].as_str().unwrap_or_default(),
                    object["box"],
                    object["d"].as_str().unwrap_or_default()
                ))
                .collect::<String>()
        ));
        self.tell(&format!("CHECK_DESIGN: {checked}"));
        let result = json!({
            "turns": self.turns,
            "design": design,
            "check_design": serde_json::from_str::<Value>(&checked).unwrap_or(json!(checked)),
            "seconds": self.began.elapsed().as_secs_f64(),
        });
        let written = serde_json::to_string_pretty(&result).unwrap_or_default();
        let _ = std::fs::write(self.folder.join("result.json"), written);
        self.tell("done");
        self.app.panels.assistant.stop_all();
        std::process::exit(0);
    }

    fn go_on(&mut self, ctx: &egui::Context) {
        self.hear();
        self.watch();
        // (Too long at it: whatever's at work is stopped, and what
        // there is is written down.)
        if self.began.elapsed().as_secs_f64() > self.limit && !matches!(self.doing, Doing::After(_)) {
            self.tell("OUT OF TIME: the trial's own limit");
            self.turn()["out_of_time"] = json!(true);
            self.after();
        }
        match std::mem::replace(&mut self.doing, Doing::Settling) {
            Doing::Settling => {
                if self.frames < 20 {
                    return;
                }
                if !std::mem::replace(&mut self.sized, true) {
                    let (size, focused) = ctx.input(|input| (input.content_rect().size(), input.focused));
                    self.tell(&format!(
                        "the window is {} by {}, {} the keys",
                        size.x,
                        size.y,
                        if focused { "with" } else { "without" }
                    ));
                }
                if !self.before.is_empty() {
                    let Some(address) = self.app.agents.address() else {
                        self.tell("no server to make the first calls through");
                        self.finish(Value::Null, Value::Null);
                    };
                    let calls = std::mem::take(&mut self.before);
                    let (answer, answered) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = answer.send(made(&address, calls));
                    });
                    self.doing = Doing::Before(answered);
                } else if let Some(lesson) = self.lessons.pop_front() {
                    self.asked = Some(Instant::now());
                    self.tell(&format!("A LESSON GIVEN, with no agent: {lesson}"));
                    self.doing = Doing::Scripted(self.app.teach(lesson));
                } else if !self.ask(ctx) {
                    self.after();
                }
            }
            Doing::Before(answered) => match answered.try_recv() {
                Ok(said) => {
                    for said in said {
                        self.tell(&said);
                    }
                    self.frames = 10;
                }
                Err(_) => self.doing = Doing::Before(answered),
            },
            Doing::Scripted(answered) => match answered.try_recv() {
                Ok(said) => {
                    self.tell(&format!("teach answered: {said:?}"));
                    if self.lessons.is_empty() {
                        self.after();
                    }
                }
                Err(_) => self.doing = Doing::Scripted(answered),
            },
            Doing::Turn => {
                if self.app.panels.assistant.glance().0 {
                    self.doing = Doing::Turn;
                    return;
                }
                let at = self.at();
                self.tell(&format!("THE TURN IS OVER, {at:.2} s after the message"));
                self.turn()["turn_seconds"] = json!(at);
                // (What's left of the lesson is shown faster: nobody's
                // waiting on its pace any more.)
                self.app.settings.lesson_speed = 8.0;
                self.doing = Doing::Lesson(Instant::now());
            }
            Doing::Lesson(since) => {
                let playing = (self.app.lesson())
                    .is_some_and(|lesson| !matches!(lesson.state, State::Done | State::Stopped) || lesson.more);
                if playing && since.elapsed() < Duration::from_secs(150) {
                    self.doing = Doing::Lesson(since);
                    return;
                }
                self.app.settings.lesson_speed = self.pace;
                self.doing = Doing::Over(Instant::now());
            }
            Doing::Over(since) => {
                // (The teacher's turn to see how it came out begins a
                // drawing or two after the lesson is over, if it's given
                // one.)
                if self.app.panels.assistant.looking() {
                    self.looks += 1;
                    self.looking = true;
                    let (at, looks) = (self.at(), self.looks);
                    self.tell(&format!(
                        "THE TEACHER IS SHOWN HOW IT CAME OUT (the {looks}. time), {at:.2} s after the message"
                    ));
                    let document = self.app.document();
                    let shown = match document.design.objects.is_empty() {
                        true => None,
                        false => broidy_desktop::rehearsal::picture(&document.design, &document.plan),
                    };
                    let mut pictured = Value::Null;
                    if let Some(shown) = shown {
                        let name = format!("look-{looks}.png");
                        let _ = std::fs::write(self.folder.join(&name), shown);
                        pictured = json!(name);
                    }
                    let design = self.design();
                    if let Some(looks) = self.turn()["looks"].as_array_mut() {
                        looks.push(json!({"began": at, "picture": pictured, "design": design}));
                    }
                    self.doing = Doing::Look(Instant::now());
                    return;
                }
                if since.elapsed() < Duration::from_millis(1500) {
                    self.doing = Doing::Over(since);
                    return;
                }
                let design = self.design();
                self.turn()["design_after"] = json!(design);
                if !self.ask(ctx) {
                    self.after();
                }
            }
            Doing::Look(since) => {
                if self.app.panels.assistant.glance().0 {
                    self.doing = Doing::Look(since);
                    return;
                }
                let (at, took) = (self.at(), since.elapsed().as_secs_f64());
                self.tell(&format!(
                    "THE TEACHER HAS LOOKED, {took:.2} s after it was shown ({at:.2} s after the message)"
                ));
                self.looking = false;
                if let Some(look) = self.turn()["looks"].as_array_mut().and_then(|looks| looks.last_mut()) {
                    look["seconds"] = json!(took);
                }
                // (What it gave to put the lesson right, if anything,
                // plays on as the lesson did.)
                self.app.settings.lesson_speed = 8.0;
                self.doing = Doing::Lesson(Instant::now());
            }
            Doing::After(answered) => match answered.try_recv() {
                Ok((checked, pictured)) => self.finish(checked, pictured),
                Err(_) => self.doing = Doing::After(answered),
            },
        }
    }
}

impl eframe::App for Trial {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.app, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.frames += 1;
        let ctx = ui.ctx().clone();
        // (The system's menus, as the app's own window has them.)
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            for command in menu.commands(&[]) {
                self.app.run(command, &ctx);
            }
        }
        self.go_on(&ctx);
        eframe::App::ui(&mut self.app, ui, frame);
        ctx.request_repaint();
    }
}

/// The first folder of the PATH that has the agent's program.
fn agents_folder() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).find(|folder| folder.join("claude").is_file())
}

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    let (Some(trial), Some(folder)) = (args.next(), args.next()) else {
        eprintln!("teacher_trial trial.json a-folder");
        std::process::exit(2);
    };
    let trial: Value =
        serde_json::from_str(&std::fs::read_to_string(trial).expect("the trial is read")).expect("the trial is JSON");
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let folder = folder.canonicalize().expect("the folder is there");
    let told = std::fs::File::create(folder.join("told.txt")).expect("what's told is written");
    let limit = trial["seconds"].as_f64().unwrap_or(300.0);
    // (Whatever happens, it doesn't stay.)
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(limit + 60.0));
        std::process::exit(3);
    });
    // The app's own files, in a folder of the trial's alone, made anew.
    let own = folder.join("app");
    let _ = std::fs::remove_dir_all(&own);
    std::fs::create_dir_all(&own).expect("the app's folder is made");
    let mut settings = Settings::kept_in(own.join("settings.json"));
    settings.updates_unasked = true;
    settings.updates_undownloaded = true;
    settings.assists_with("claude");
    let pace = trial["speed"].as_f64().unwrap_or(1.0) as f32;
    settings.lesson_speed = pace;
    if trial["dark"] == true {
        settings.appearance = Appearance::Dark;
    }
    let agents = (trial["agents"].as_str().map(PathBuf::from)).or_else(agents_folder);
    let mut scripted: VecDeque<Value> = trial["lessons"].as_array().cloned().unwrap_or_default().into();
    scripted.extend(trial.get("lesson").cloned());
    let Some(agents) = agents.or_else(|| (!scripted.is_empty()).then(|| own.join("no-agents"))) else {
        eprintln!("the agent's program (claude) isn't in any folder of the PATH");
        std::process::exit(2);
    };
    let mut messages: VecDeque<String> = (trial["asks"].as_array().into_iter().flatten())
        .filter_map(|message| message.as_str().map(str::to_string))
        .collect();
    messages.extend(trial["ask"].as_str().map(str::to_string));
    let before = trial["before"].as_array().cloned().unwrap_or_default();
    let held = trial["held"].as_f64();
    let focus = trial["focus"] == true;
    let level = match trial["on_top"] == true {
        true => egui::WindowLevel::AlwaysOnTop,
        false => egui::WindowLevel::Normal,
    };
    let options = eframe::NativeOptions {
        // (Shown, and never given the keys: whoever is at work elsewhere
        // goes on typing there.)
        viewport: egui::ViewportBuilder::default()
            .with_title("Broidy (a teacher's trial)")
            .with_inner_size([1280.0, 820.0])
            .with_window_level(level)
            .with_active(focus),
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(move |builder| {
            use egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS as _;
            builder.with_activate_ignoring_other_apps(focus);
        })),
        ..Default::default()
    };
    eframe::run_native(
        "Broidy (a teacher's trial)",
        options,
        Box::new(move |created| {
            let ctx = &created.egui_ctx;
            #[cfg(target_os = "macos")]
            let menu = broidy_desktop::system_menu::SystemMenu::new(ctx);
            #[cfg(target_os = "macos")]
            let bar = if menu.is_some() {
                MenuBar::Systems
            } else {
                MenuBar::InWindow
            };
            #[cfg(not(target_os = "macos"))]
            let bar = MenuBar::InWindow;
            let mut app = App::new(ctx, settings, bar);
            // The agent's program from the one folder, started as it's
            // found there; no dialog of the system's for a file; never
            // the clipboard; the server wherever the system has room.
            app.panels.assistant.look_in(std::slice::from_ref(&agents));
            app.import_file = |_| None;
            app.clipboard = Clipboard::Handed(None);
            app.agents.listen_at(0);
            if let Some(held) = held {
                app.agents.hold_for(Duration::from_secs_f64(held.clamp(0.0, 45.0)));
            }
            let heard = app.agents.overhear();
            app.agents.lend(&mut app.settings);
            app.run(Command::New, ctx);
            if !app.panel_shown(Panel::Assistant) {
                app.run(Command::Panel(Panel::Assistant), ctx);
            }
            app.panels.assistant.teaches(true);
            let mut trial = Trial {
                app,
                #[cfg(target_os = "macos")]
                menu,
                folder,
                told,
                began: Instant::now(),
                frames: 0,
                limit,
                pace,
                before,
                looks: 0,
                looking: false,
                lessons: scripted,
                messages,
                doing: Doing::Settling,
                heard,
                asked: None,
                turns: Vec::new(),
                lines: 0,
                stood: String::new(),
                pictures: 0,
                sized: false,
            };
            let port = (trial.app.agents.address())
                .and_then(|address| Some(address.strip_prefix("http://")?.split('/').next()?.to_string()));
            trial.tell(&format!(
                "the menu bar is {bar:?}; the server listens at {}; the agent's program is looked for in {}",
                port.unwrap_or_else(|| "nothing".to_string()),
                agents.display()
            ));
            Ok(Box::new(trial))
        }),
    )
}

/// The body of an answer as the app's server sends it, put together from
/// its chunks (each with its length, in hex, before it), where it came
/// in them.
fn body_of(answer: &str) -> String {
    let Some((head, mut rest)) = answer.split_once("\r\n\r\n") else {
        return String::new();
    };
    if !head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return rest.to_string();
    }
    let mut body = String::new();
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        body.push_str(after.get(..size).unwrap_or(after));
        rest = after.get(size + 2..).unwrap_or("");
    }
    body
}
