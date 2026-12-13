//! Designs sent to a machine over the network: Brother's Wireless LAN,
//! which Baby Lock's machines have too, spoken as Brother's own Design
//! Database Transfer speaks it.
//!
//! Brother doesn't publish it. It's written here from what others found
//! out and wrote down, none of their code taken: Brother Embroidery
//! Connect's PROTOCOL.md (https://github.com/evozago/brother-embroidery-connect,
//! from a capture between Brother's program and an Innov-is BP1530L)
//! and Brother WiFi Transfer's PROTOCOL.md
//! (https://github.com/tminichetti/brother-wifi-transfer, from Design
//! Database Transfer 1.2.0 and a machine of its own).
//!
//! - The machine answers HTTPS on port 443, with a certificate it signed
//!   itself (not checked) and a TLS older than this app's own network
//!   code speaks: the system's `curl` is run for it, which every system
//!   the app runs on has.
//! - `GET /info` is JSON: the machine's name, its sewing field (tenths
//!   of a millimetre), the largest file it takes, and whether it takes
//!   designs at all (`apis.pedxml.version`, 0 where that's off).
//! - `POST /sewing/sewing.cgi` with `req_appstate=2` is answered with
//!   XML: how much its memory holds, how much of it is free, and the
//!   files in it.
//! - The same with `req_appstate=3` and the design as a part named
//!   `myfile` hands a design over: 204, and the machine gives the file
//!   a name of its own (`32770.PES`), in what its screen calls the
//!   Wi-Fi pocket, which it empties when it's turned off.
//!
//! Two ways of writing those requests are about. Design Database
//! Transfer 1.2.0 writes both as multipart, the parameters a part of
//! `text/plain`, and its machine answers anything else with 500; the
//! older capture has the first as a plain form and the parameters' part
//! as `application/x-www-form-urlencoded`. The newer is tried first
//! ([`Form::Parts`]), as it's what Brother's program sends every
//! machine now, then the older ([`Form::Plain`]); a design goes the way
//! the machine answered.
//!
//! A machine doesn't announce itself: it's found by asking the
//! addresses of the network the computer is on, as Brother's program
//! does. There's no password and no pairing, and nothing here takes a
//! file away from a machine: how that's asked isn't known.

use std::io::Write as _;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// What the machine is asked about itself.
pub const INFO: &str = "/info";
/// What it's asked about its memory, and handed designs at.
pub const SEWING: &str = "/sewing/sewing.cgi";
/// Who asks, as Brother's program says it: the machine answers that.
pub const ASKS_AS: &str = "Design Database Transfer";
/// The files these machines read from what they're sent, by ending.
pub const READS: [&str; 5] = ["pes", "phc", "phx", "dst", "pen"];

/// How long a machine is waited for: asked about itself as it's looked
/// for; asked anything else (one asleep takes its time); and handed a
/// design.
const LOOK: Duration = Duration::from_secs(4);
const ASK: Duration = Duration::from_secs(30);
const HAND: Duration = Duration::from_secs(120);

/// What a machine says of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    /// The name set on it (its Wireless LAN settings have it).
    pub name: String,
    /// Its sewing field, across and down, mm. None where it doesn't say.
    pub field: Option<(f64, f64)>,
    /// The largest file it takes, bytes. None where it doesn't say.
    pub most: Option<u64>,
    /// Whether it takes designs over the network.
    pub takes_designs: bool,
}

/// What a machine says of itself, read. None, of what isn't a
/// machine's answer.
pub fn read_info(answer: &[u8]) -> Option<Info> {
    let said: serde_json::Value = serde_json::from_slice(answer).ok()?;
    // (What makes it a machine's: the list of what it can be asked.)
    let apis = said.get("apis")?.as_object()?;
    let features = said.get("features");
    let number = |name: &str| features?.get(name)?.as_u64().filter(|number| *number > 0);
    let name = said.get("name").and_then(|name| name.as_str()).unwrap_or_default();
    Some(Info {
        name: name.trim().chars().filter(|c| !c.is_control()).take(64).collect(),
        field: number("embwidth")
            .zip(number("embheight"))
            .map(|(across, down)| (across as f64 / 10.0, down as f64 / 10.0)),
        most: number("postsize"),
        takes_designs: (apis.get("pedxml"))
            .and_then(|api| api.get("version")?.as_u64())
            .is_some_and(|version| version >= 1),
    })
}

/// A machine's memory for what it's sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// How much it holds, and how much of that is free, bytes.
    pub holds: u64,
    pub free: u64,
    /// The files in it, by the names the machine gave them.
    pub files: Vec<String>,
}

/// What's between a tag's opening and its closing, each time it's
/// there. (The machine's XML isn't read as XML: its tags are picked
/// out, misspelled as its firmware has them.)
fn tagged<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(&close) else {
            break;
        };
        found.push(after[..end].trim());
        rest = &after[end + close.len()..];
    }
    found
}

/// The machine's answer about its memory, read. None, where it isn't
/// that, or the machine says it went wrong.
pub fn read_memory(xml: &str) -> Option<Memory> {
    let number = |tag: &str| tagged(xml, tag).first()?.parse::<u64>().ok();
    if tagged(xml, "error_code").first().is_some_and(|code| *code != "0") {
        return None;
    }
    Some(Memory {
        holds: number("upload_size")?,
        free: number("upload_freesize")?,
        files: (tagged(xml, "file_name").into_iter())
            .map(|name| name.chars().filter(|c| !c.is_control()).take(64).collect())
            .collect(),
    })
}

/// How a machine wants what it's asked written (see the module's
/// words).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// As Design Database Transfer 1.2.0 writes it: in parts, always.
    Parts,
    /// As the older capture has it.
    Plain,
}

/// Something asked of a machine: what kind of thing it says it is, and
/// what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub kind: String,
    pub body: Vec<u8>,
}

/// Between the parts of what's asked: 27 dashes and twelve digits, as
/// Brother's program has it.
fn edge() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64);
    let mixed = now ^ (u64::from(std::process::id()) << 32);
    format!("{}{:012x}", "-".repeat(27), mixed & 0xffff_ffff_ffff)
}

/// What says what's being asked: the memory (2), or a design handed
/// over (3).
fn parameters(form: Form, state: u8) -> String {
    let version = match (form, state) {
        (Form::Parts, _) => "120",
        (Form::Plain, 2) => "1.2.0",
        (Form::Plain, _) => "100",
    };
    format!("req_sessionid=0&req_appid=23&req_appver={version}&req_appstate={state}")
}

/// What's asked, in parts: the parameters, and the design after them
/// where there's one. Written as Brother's program writes it, to the
/// letter: nothing after the colons and semicolons of a part's head.
fn in_parts(form: Form, state: u8, edge: &str, design: Option<(&str, &[u8])>) -> Asked {
    let kind = match form {
        Form::Parts => "text/plain",
        Form::Plain => "application/x-www-form-urlencoded",
    };
    let mut body = Vec::new();
    let _ = write!(
        body,
        "--{edge}\r\nContent-Disposition:form-data;name=\"req_parameter\";filename=\"req_parameter\"\r\n\
         Content-Type:{kind}\r\n\r\n{}\r\n",
        parameters(form, state)
    );
    if let Some((name, file)) = design {
        let _ = write!(
            body,
            "--{edge}\r\nContent-Disposition:form-data;name=\"myfile\";filename=\"{}\"\r\n\
             Content-Type:application/octet-stream\r\n\r\n",
            plain_name(name)
        );
        body.extend_from_slice(file);
        body.extend_from_slice(b"\r\n");
    }
    let _ = write!(body, "--{edge}--\r\n");
    Asked {
        kind: format!("multipart/form-data;boundary={edge}"),
        body,
    }
}

/// The machine asked about its memory.
pub fn asks_memory(form: Form) -> Asked {
    match form {
        Form::Parts => in_parts(form, 2, &edge(), None),
        Form::Plain => Asked {
            kind: "application/x-www-form-urlencoded".to_string(),
            body: parameters(form, 2).into_bytes(),
        },
    }
}

/// A design handed to the machine: a file of that name. (The machine
/// gives it a name of its own.)
pub fn hands_over(form: Form, name: &str, file: &[u8]) -> Asked {
    in_parts(form, 3, &edge(), Some((name, file)))
}

/// A file's name as it can be written in what's asked without ending
/// its line: letters, digits, dots, dashes and underscores, the rest a
/// dash; never none, and no longer than a machine shows.
pub fn plain_name(name: &str) -> String {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((stem, ending)) if !ending.is_empty() && ending.len() <= 4 => (stem, Some(ending)),
        _ => (name, None),
    };
    let plain = |text: &str| -> String {
        text.chars()
            .map(|c| match c {
                c if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
                _ => '-',
            })
            .collect()
    };
    let mut kept: String = plain(stem).trim_matches('-').chars().take(24).collect();
    if kept.is_empty() {
        kept = "design".to_string();
    }
    match ending {
        Some(ending) => format!("{kept}.{}", plain(ending)),
        None => kept,
    }
}

/// What a machine answered: how it went, by HTTP's number, and what it
/// said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// The network machines are on: the system's ([`System`]), or a
/// machine made up for the tests ([`Pretend`]).
pub trait Network: Send + Sync {
    /// Asks a machine for something.
    fn get(&self, host: &str, path: &str, wait: Duration) -> Result<Answer, String>;
    /// Hands a machine something.
    fn post(&self, host: &str, path: &str, asked: &Asked, wait: Duration) -> Result<Answer, String>;
    /// The addresses of the computer's network where something answers
    /// as a machine would (HTTPS), until it's told to stop.
    fn answering(&self, stop: &AtomicBool) -> Vec<String>;
}

/// The computer's own network, with the system's `curl`.
pub struct System;

/// An address as typed, as the host it names: nothing round it, no
/// `https://` before it and no path after it. None, of what isn't an
/// address or a name: letters, digits, dots and dashes alone, starting
/// with none of the last two (it's handed to a program as it is).
pub fn host_of(typed: &str) -> Option<&str> {
    let typed = typed.trim();
    let after = typed.strip_prefix("https://").or_else(|| typed.strip_prefix("http://"));
    let host = after.unwrap_or(typed).split('/').next()?.trim();
    let plain = host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (plain && host.len() <= 253 && host.starts_with(|c: char| c.is_ascii_alphanumeric())).then_some(host)
}

/// What `curl` wrote, with `--dump-header -`: the answer's head, then
/// what it said. (A head that only says to go on comes first, where
/// there's one, and is passed over.)
fn read_answer(mut written: &[u8]) -> Option<Answer> {
    loop {
        let end = written.windows(4).position(|four| four == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&written[..end]);
        let status: u16 = head.lines().next()?.split_whitespace().nth(1)?.parse().ok()?;
        written = &written[end + 4..];
        if !(100..200).contains(&status) {
            return Some(Answer {
                status,
                body: written.to_vec(),
            });
        }
    }
}

impl System {
    fn run(host: &str, path: &str, asked: Option<&Asked>, wait: Duration) -> Result<Answer, String> {
        let host = host_of(host).ok_or_else(|| format!("“{host}” isn't an address."))?;
        System::run_at(&format!("https://{host}"), path, asked, wait)
    }

    /// Asks what's at `https://` and an address for something of it.
    fn run_at(at: &str, path: &str, asked: Option<&Asked>, wait: Duration) -> Result<Answer, String> {
        let mut curl = Command::new("curl");
        // (Its certificate is its own, signed by no one, and what it
        // speaks may be older than is asked of the web: both are taken
        // as they are, of a machine in the same room.)
        curl.args(["--silent", "--show-error", "--insecure", "--tlsv1", "--noproxy", "*"])
            .args([
                "--connect-timeout",
                "8",
                "--max-time",
                &wait.as_secs().max(1).to_string(),
            ])
            .args(["--user-agent", ASKS_AS, "--header", "Cache-Control: no-cache"])
            // (Its answer whole, head first: nothing is waited for
            // before the design is sent.)
            .args(["--header", "Expect:", "--dump-header", "-", "--output", "-"]);
        if let Some(asked) = asked {
            curl.args(["--header", &format!("Content-Type: {}", asked.kind)]);
            curl.args(["--data-binary", "@-"]);
        }
        curl.arg(format!("{at}{path}"));
        curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        crate::install::unseen(&mut curl);
        let mut running = curl.spawn().map_err(|why| format!("curl: {why}"))?;
        // (Written from the side, so that what it answers is never
        // waited on by what it's still being told.)
        let told = running.stdin.take();
        let body = asked.map(|asked| asked.body.clone()).unwrap_or_default();
        let telling = std::thread::spawn(move || {
            if let Some(mut told) = told {
                let _ = told.write_all(&body);
            }
        });
        let done = running.wait_with_output().map_err(|why| format!("curl: {why}"))?;
        let _ = telling.join();
        match read_answer(&done.stdout) {
            Some(answer) => Ok(answer),
            None => {
                let why = String::from_utf8_lossy(&done.stderr);
                let why = why.trim().trim_start_matches("curl: ");
                Err(match why.is_empty() {
                    true => "The machine didn't answer.".to_string(),
                    false => why.to_string(),
                })
            }
        }
    }

    /// The network the computer is on, where it's a home's or an
    /// office's: the first three numbers of its own address there.
    /// (Nothing is sent to find it: the system is only asked which of
    /// its addresses it would reach the internet from.)
    fn network() -> Option<[u8; 3]> {
        let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        match socket.local_addr().ok()?.ip() {
            IpAddr::V4(own) if own.is_private() => {
                let [a, b, c, _] = own.octets();
                Some([a, b, c])
            }
            _ => None,
        }
    }
}

impl Network for System {
    fn get(&self, host: &str, path: &str, wait: Duration) -> Result<Answer, String> {
        System::run(host, path, None, wait)
    }

    fn post(&self, host: &str, path: &str, asked: &Asked, wait: Duration) -> Result<Answer, String> {
        System::run(host, path, Some(asked), wait)
    }

    fn answering(&self, stop: &AtomicBool) -> Vec<String> {
        let Some([a, b, c]) = System::network() else {
            return Vec::new();
        };
        // Each address of it tried at once, a few at a time: most
        // aren't anything's, and say so at once or never.
        let found = Mutex::new(Vec::new());
        let next = std::sync::atomic::AtomicU16::new(1);
        std::thread::scope(|scope| {
            for _ in 0..32 {
                scope.spawn(|| {
                    loop {
                        // (1 to 254: the last is everyone's.)
                        let last = next.fetch_add(1, Ordering::Relaxed);
                        if last > 254 || stop.load(Ordering::Relaxed) {
                            return;
                        }
                        let at = Ipv4Addr::new(a, b, c, last as u8);
                        let there = SocketAddr::new(IpAddr::V4(at), 443);
                        if TcpStream::connect_timeout(&there, Duration::from_millis(700)).is_ok() {
                            found.lock().unwrap_or_else(|held| held.into_inner()).push(at);
                        }
                    }
                });
            }
        });
        let mut found = found.into_inner().unwrap_or_else(|held| held.into_inner());
        found.sort();
        found.into_iter().map(|at| at.to_string()).collect()
    }
}

/// A machine there is to send to: where it is, and what it says of
/// itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub host: String,
    pub info: Info,
}

/// The machine at an address, if one answers there within `wait`.
fn machine_at(net: &dyn Network, host: &str, wait: Duration) -> Option<Found> {
    let answer = net.get(host, INFO, wait).ok()?;
    let info = (answer.status == 200).then(|| read_info(&answer.body))??;
    Some(Found {
        host: host.to_string(),
        info,
    })
}

/// The machine at an address someone typed, if one answers there.
pub fn at(net: &dyn Network, typed: &str) -> Option<Found> {
    machine_at(net, host_of(typed)?, ASK)
}

/// The machine at an address someone typed; or, where none answers
/// there as a machine does, what the network said of it, if anything.
pub fn asked_at(net: &dyn Network, typed: &str) -> Result<Found, String> {
    let host = host_of(typed).ok_or_else(String::new)?;
    let answer = net.get(host, INFO, ASK)?;
    match (answer.status == 200).then(|| read_info(&answer.body)).flatten() {
        Some(info) => Ok(Found {
            host: host.to_string(),
            info,
        }),
        // (Something's there, and it isn't a machine.)
        None => Err(String::new()),
    }
}

/// The machines on the computer's network, by address: every address
/// where something answers is asked what it is, all at once, and those
/// that are machines are these. None once it's told to stop.
pub fn find(net: &dyn Network, stop: &AtomicBool) -> Vec<Found> {
    let hosts = net.answering(stop);
    let found = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for host in &hosts {
            let found = &found;
            scope.spawn(move || {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(machine) = machine_at(net, host, LOOK) {
                    found.lock().unwrap_or_else(|held| held.into_inner()).push(machine);
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap_or_else(|held| held.into_inner());
    found.sort_by(|one, other| (&one.info.name, &one.host).cmp(&(&other.info.name, &other.host)));
    match stop.load(Ordering::Relaxed) {
        true => Vec::new(),
        false => found,
    }
}

/// Why a design wasn't sent to a machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotSent {
    /// The machine has taking designs over the network turned off.
    Off,
    /// The file is larger than the largest it takes.
    TooLarge { size: u64, most: u64 },
    /// The file is larger than what's free of its memory.
    NoRoom { size: u64, free: u64 },
    /// It isn't a file these machines read, by its ending.
    NotRead(String),
    /// The machine couldn't be reached, or didn't answer as one does:
    /// what was said of it, where anything was.
    Unreached(String),
    /// The machine answered that it wouldn't have it, by HTTP's number.
    Refused(u16),
}

/// A machine's memory, and the way it's asked that it answered.
pub fn memory(net: &dyn Network, host: &str) -> Result<(Memory, Form), NotSent> {
    let mut last = NotSent::Unreached(String::new());
    for form in [Form::Parts, Form::Plain] {
        match net.post(host, SEWING, &asks_memory(form), ASK) {
            Ok(answer) if answer.status == 200 => match read_memory(&String::from_utf8_lossy(&answer.body)) {
                Some(memory) => return Ok((memory, form)),
                None => last = NotSent::Unreached(String::new()),
            },
            Ok(answer) => last = NotSent::Refused(answer.status),
            // (Not there at all: the other way of asking wouldn't be
            // either.)
            Err(why) => return Err(NotSent::Unreached(why)),
        }
    }
    Err(last)
}

/// Whether a file of this size and name can be sent to a machine, by
/// what the machine says of itself and of its memory.
pub fn fits(info: &Info, memory: &Memory, name: &str, size: u64) -> Result<(), NotSent> {
    let ending = name
        .rsplit_once('.')
        .map_or("", |(_, ending)| ending)
        .to_ascii_lowercase();
    if !READS.contains(&ending.as_str()) {
        return Err(NotSent::NotRead(ending));
    }
    if !info.takes_designs {
        return Err(NotSent::Off);
    }
    match info.most {
        Some(most) if size > most => Err(NotSent::TooLarge { size, most }),
        _ if size > memory.free => Err(NotSent::NoRoom {
            size,
            free: memory.free,
        }),
        _ => Ok(()),
    }
}

/// Sends a design's file to a machine: asked about itself and its
/// memory first, so that what can't go isn't tried. What the machine
/// named it, where that can be told (the file its memory has after
/// that it hadn't before), and its memory after.
pub fn send(net: &dyn Network, host: &str, name: &str, file: &[u8]) -> Result<(Option<String>, Memory), NotSent> {
    let unreached = || NotSent::Unreached(String::new());
    let machine = machine_at(net, host, ASK).ok_or_else(unreached)?;
    if !machine.info.takes_designs {
        return Err(NotSent::Off);
    }
    let (before, form) = memory(net, host)?;
    fits(&machine.info, &before, name, file.len() as u64)?;
    let answer = (net.post(host, SEWING, &hands_over(form, name, file), HAND)).map_err(NotSent::Unreached)?;
    if !(200..300).contains(&answer.status) {
        return Err(NotSent::Refused(answer.status));
    }
    // (Sent: what its memory says after is only to tell its name.)
    let after = memory(net, host)
        .map(|(after, _)| after)
        .unwrap_or_else(|_| before.clone());
    let named = (after.files.iter()).find(|file| !before.files.contains(file)).cloned();
    Ok((named, after))
}

/// A machine made up, answering as the real ones do, to send to
/// without one: the tests', and what the app is tried with. Its copies
/// are the one machine.
#[derive(Clone)]
pub struct Pretend(std::sync::Arc<Mutex<Pretended>>);

struct Pretended {
    host: String,
    info: Info,
    memory: Memory,
    /// It takes what it's asked only as Design Database Transfer 1.2.0
    /// writes it, as that program's machine does.
    strict: bool,
    /// It's on the network, to be found; off, nothing answers.
    on: bool,
    /// The files it was sent, in the order they came.
    sent: Vec<Vec<u8>>,
}

impl Pretend {
    /// A machine of this name at an address: a field of 160 × 260 mm,
    /// 4 MB of memory with nothing in it, and files of 3 MB at most.
    pub fn new(host: &str, name: &str) -> Pretend {
        Pretend(std::sync::Arc::new(Mutex::new(Pretended {
            host: host.to_string(),
            info: Info {
                name: name.to_string(),
                field: Some((160.0, 260.0)),
                most: Some(3_000_000),
                takes_designs: true,
            },
            memory: Memory {
                holds: 4_194_304,
                free: 4_194_304,
                files: Vec::new(),
            },
            strict: true,
            on: true,
            sent: Vec::new(),
        })))
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Pretended> {
        self.0.lock().unwrap_or_else(|held| held.into_inner())
    }

    /// Changes what it is: what it says of itself, and its memory.
    pub fn set(&self, change: impl FnOnce(&mut Info, &mut Memory)) {
        let mut held = self.held();
        let Pretended { info, memory, .. } = &mut *held;
        change(info, memory);
    }

    /// It answers as the older capture's machine does, or (strict) only
    /// as Design Database Transfer 1.2.0's.
    pub fn strict(&self, strict: bool) {
        self.held().strict = strict;
    }

    /// Turns it on or off.
    pub fn turn(&self, on: bool) {
        self.held().on = on;
    }

    /// The files it was sent.
    pub fn sent(&self) -> Vec<Vec<u8>> {
        self.held().sent.clone()
    }

    /// Its memory now.
    pub fn memory(&self) -> Memory {
        self.held().memory.clone()
    }

    fn info_said(info: &Info) -> Vec<u8> {
        let (across, down) = info.field.unwrap_or_default();
        serde_json::json!({
            "model": 56, "type": 2, "oem": 1, "version": "1.73", "name": info.name,
            "apis": { "pedxml": { "version": u8::from(info.takes_designs) }, "monitoring": { "version": 0 } },
            "features": {
                "embwidth": (across * 10.0) as u64, "embheight": (down * 10.0) as u64,
                "needles": 1, "postsize": info.most.unwrap_or(0),
            },
        })
        .to_string()
        .into_bytes()
    }

    fn memory_said(memory: &Memory) -> Vec<u8> {
        let files: String = (memory.files.iter())
            .map(|file| format!("<file_name>{file}</file_name>"))
            .collect();
        format!(
            "<respose_info><respose_status><error_code>0</error_code></respose_status>\
             <term_info><session_id>0</session_id></term_info><data_path>\
             <upload_path>/sewing/dataupl.cgi</upload_path><upload_size>{}</upload_size>\
             <upload_freesize>{}</upload_freesize></data_path><files>{files}</files></respose_info>",
            memory.holds, memory.free
        )
        .into_bytes()
    }
}

/// The parts of something asked in parts: each one's head, and what's
/// in it.
fn parts<'a>(body: &'a [u8], edge: &str) -> Vec<(String, &'a [u8])> {
    let edge = format!("--{edge}").into_bytes();
    let mut found = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut at = 0;
    while let Some(next) = (body[at..].windows(edge.len())).position(|window| window == edge.as_slice()) {
        starts.push(at + next);
        at += next + edge.len();
    }
    for two in starts.windows(2) {
        // (After the edge and its line's end, up to the line's end
        // before the next.)
        let part = &body[(two[0] + edge.len() + 2).min(two[1])..two[1].saturating_sub(2)];
        if let Some(end) = part.windows(4).position(|four| four == b"\r\n\r\n") {
            found.push((String::from_utf8_lossy(&part[..end]).into_owned(), &part[end + 4..]));
        }
    }
    found
}

impl Network for Pretend {
    fn get(&self, host: &str, path: &str, _: Duration) -> Result<Answer, String> {
        let held = self.held();
        if !held.on || host != held.host {
            return Err("Couldn't connect to the machine.".to_string());
        }
        Ok(match path {
            INFO => Answer {
                status: 200,
                body: Pretend::info_said(&held.info),
            },
            _ => Answer {
                status: 404,
                body: Vec::new(),
            },
        })
    }

    fn post(&self, host: &str, path: &str, asked: &Asked, _: Duration) -> Result<Answer, String> {
        let mut held = self.held();
        if !held.on || host != held.host {
            return Err("Couldn't connect to the machine.".to_string());
        }
        let status = |status: u16| Answer {
            status,
            body: Vec::new(),
        };
        if path != SEWING {
            return Ok(status(404));
        }
        // What's asked, by its parameters; and the design, where
        // there's one.
        let (said, design) = match asked.kind.strip_prefix("multipart/form-data;boundary=") {
            Some(edge) => {
                let parts = parts(&asked.body, edge);
                let Some((head, said)) = parts.first() else {
                    return Ok(status(500));
                };
                let written_right = head.contains("name=\"req_parameter\";filename=\"req_parameter\"")
                    && (head.contains("Content-Type:text/plain") || !held.strict)
                    && asked.body.ends_with(format!("--{edge}--\r\n").as_bytes());
                if !written_right {
                    return Ok(status(500));
                }
                let design = (parts.get(1))
                    .filter(|(head, _)| head.contains("name=\"myfile\";filename=\""))
                    .map(|(_, design)| design.to_vec());
                (String::from_utf8_lossy(said).into_owned(), design)
            }
            None if held.strict => return Ok(status(500)),
            None => (String::from_utf8_lossy(&asked.body).into_owned(), None),
        };
        let state = (said.split('&')).find_map(|pair| pair.strip_prefix("req_appstate="));
        if !said.contains("req_appid=23") || !held.info.takes_designs {
            return Ok(status(500));
        }
        match (state, design) {
            (Some("2"), _) => Ok(Answer {
                status: 200,
                body: Pretend::memory_said(&held.memory),
            }),
            (Some("3"), Some(design)) => {
                if design.len() as u64 > held.memory.free {
                    return Ok(status(500));
                }
                held.memory.free -= design.len() as u64;
                let named = format!("{}.PES", 32769 + held.memory.files.len());
                held.memory.files.push(named);
                held.sent.push(design);
                Ok(status(204))
            }
            _ => Ok(status(500)),
        }
    }

    fn answering(&self, _: &AtomicBool) -> Vec<String> {
        let held = self.held();
        match held.on {
            // (With something else of the network that answers and
            // isn't a machine.)
            true => vec!["192.168.1.1".to_string(), held.host.clone()],
            false => vec!["192.168.1.1".to_string()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "192.168.1.50";

    #[test]
    fn what_a_machine_says_of_itself_is_read() {
        // (As the write-ups have a BP1530L's, shortened.)
        let said = br#"{ "model": 56, "type": 2, "oem": 1, "version": "1.73", "name": "BROTHERBP1530L",
            "apis": { "pedxml": {"version": 1}, "monitoring": {"version": 0} },
            "features": { "embwidth": 1600, "embheight": 2600, "needles": 1, "postsize": 3000000 } }"#;
        let info = read_info(said).unwrap();
        assert_eq!(info.name, "BROTHERBP1530L");
        assert_eq!(info.field, Some((160.0, 260.0)));
        assert_eq!((info.most, info.takes_designs), (Some(3_000_000), true));
        // One with taking designs off; and what isn't a machine's.
        let off = br#"{ "name": "X", "apis": { "pedxml": {"version": 0} }, "features": {} }"#;
        let off = read_info(off).unwrap();
        assert_eq!((off.takes_designs, off.field, off.most), (false, None, None));
        assert_eq!(read_info(b"<html>a router</html>"), None);
        assert_eq!(read_info(br#"{"name": "a printer"}"#), None);
    }

    #[test]
    fn a_machines_memory_is_read_as_its_firmware_writes_it() {
        let said = "<respose_info>\n  <respose_status><error_code>0</error_code></respose_status>\n  \
            <term_info><session_id>0</session_id></term_info>\n  <data_path>\n    \
            <upload_path>/sewing/dataupl.cgi</upload_path>\n    <upload_size>4194304</upload_size>\n    \
            <upload_freesize>4183567</upload_freesize>\n  </data_path>\n  <files>\n    \
            <file_name>32769.PES</file_name>\n    <file_name>32770.PES</file_name>\n  </files>\n</respose_info>";
        let memory = read_memory(said).unwrap();
        assert_eq!((memory.holds, memory.free), (4_194_304, 4_183_567));
        assert_eq!(memory.files, ["32769.PES", "32770.PES"]);
        // With nothing in it; and where the machine says it went wrong.
        let empty = said.replace("<file_name>32769.PES</file_name>", "");
        assert_eq!(read_memory(&empty).unwrap().files, ["32770.PES"]);
        assert_eq!(read_memory(&said.replace("<error_code>0<", "<error_code>3<")), None);
        assert_eq!(read_memory("<html></html>"), None);
    }

    #[test]
    fn whats_asked_is_written_as_brothers_program_writes_it() {
        // The memory, the newer way: in parts, the parameters as text.
        let asked = asks_memory(Form::Parts);
        let edge = asked.kind.strip_prefix("multipart/form-data;boundary=").unwrap();
        assert_eq!(edge.len(), 39);
        assert!(edge.starts_with(&"-".repeat(27)) && edge[27..].chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(
            String::from_utf8(asked.body).unwrap(),
            format!(
                "--{edge}\r\nContent-Disposition:form-data;name=\"req_parameter\";filename=\"req_parameter\"\r\n\
                 Content-Type:text/plain\r\n\r\n\
                 req_sessionid=0&req_appid=23&req_appver=120&req_appstate=2\r\n--{edge}--\r\n"
            )
        );
        // And the older: a form.
        let asked = asks_memory(Form::Plain);
        assert_eq!(asked.kind, "application/x-www-form-urlencoded");
        assert_eq!(
            asked.body,
            b"req_sessionid=0&req_appid=23&req_appver=1.2.0&req_appstate=2"
        );
        // A design: its part after the parameters', its bytes as they
        // are, whatever they are.
        let design = [b'#', b'P', b'E', b'S', 0, 255, b'\r', b'\n', b'-', b'-'];
        let asked = hands_over(Form::Parts, "Rosa de Maio.pes", &design);
        let edge = asked.kind.strip_prefix("multipart/form-data;boundary=").unwrap();
        let mut whole = format!(
            "--{edge}\r\nContent-Disposition:form-data;name=\"req_parameter\";filename=\"req_parameter\"\r\n\
             Content-Type:text/plain\r\n\r\n\
             req_sessionid=0&req_appid=23&req_appver=120&req_appstate=3\r\n\
             --{edge}\r\nContent-Disposition:form-data;name=\"myfile\";filename=\"Rosa-de-Maio.pes\"\r\n\
             Content-Type:application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        whole.extend_from_slice(&design);
        whole.extend_from_slice(format!("\r\n--{edge}--\r\n").as_bytes());
        assert_eq!(asked.body, whole);
        let older = hands_over(Form::Plain, "a.pes", &design);
        let older = String::from_utf8_lossy(&older.body).into_owned();
        assert!(older.contains("Content-Type:application/x-www-form-urlencoded\r\n\r\nreq_sessionid=0&req_appid=23&req_appver=100&req_appstate=3\r\n"));
    }

    #[test]
    fn a_files_name_cant_end_the_line_its_written_in() {
        assert_eq!(plain_name("Rosa de Maio.pes"), "Rosa-de-Maio.pes");
        assert_eq!(plain_name("a\"\r\nContent-Type: x.pes"), "a---Content-Type--x.pes");
        assert_eq!(plain_name("çã.pes"), "design.pes");
        assert_eq!(plain_name(""), "design");
        assert_eq!(
            plain_name("a-name-much-longer-than-a-machine-shows.dst"),
            "a-name-much-longer-than-.dst"
        );
    }

    #[test]
    fn an_address_typed_is_the_host_it_names_or_none() {
        assert_eq!(host_of("  192.168.1.50 "), Some("192.168.1.50"));
        assert_eq!(host_of("https://192.168.1.50/info"), Some("192.168.1.50"));
        assert_eq!(host_of("sewing.local"), Some("sewing.local"));
        for not_one in ["", "-o/etc/x", "a b", "192.168.1.50;ls", "--help", ".x", "a@b"] {
            assert_eq!(host_of(not_one), None, "{not_one}");
        }
    }

    #[test]
    fn what_curl_writes_is_read_as_the_machines_answer() {
        let answer = read_answer(b"HTTP/1.1 200 OK\r\nServer: debut/1.20\r\n\r\n{\"a\": 1}").unwrap();
        assert_eq!((answer.status, answer.body.as_slice()), (200, &b"{\"a\": 1}"[..]));
        let none = read_answer(b"HTTP/1.1 204 No Content\r\nServer: debut/1.20\r\n\r\n").unwrap();
        assert_eq!((none.status, none.body.len()), (204, 0));
        // (Told to go on first.)
        let after = read_answer(b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 500 Internal Server Error\r\n\r\nno").unwrap();
        assert_eq!((after.status, after.body.as_slice()), (500, &b"no"[..]));
        assert_eq!(read_answer(b""), None);
        assert_eq!(read_answer(b"curl: (7) Failed to connect"), None);
    }

    #[test]
    fn the_machines_of_the_network_are_found_and_whats_no_machine_isnt() {
        let machine = Pretend::new(HOST, "SewingRoom");
        let stop = AtomicBool::new(false);
        let found = find(&machine, &stop);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].host.as_str(), found[0].info.name.as_str()),
            (HOST, "SewingRoom")
        );
        // One at an address typed; none where there isn't one.
        assert_eq!(at(&machine, &format!("https://{HOST}/")), Some(found[0].clone()));
        assert_eq!(at(&machine, "192.168.1.1"), None);
        assert_eq!(at(&machine, "not an address"), None);
        // Off, it isn't found; and nothing is, once it's told to stop.
        machine.turn(false);
        assert_eq!(find(&machine, &stop), []);
        machine.turn(true);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(find(&machine, &stop), []);
    }

    #[test]
    fn a_design_is_sent_and_the_machines_name_for_it_is_told() {
        // To a machine that takes only the newer way of asking, and to
        // one that takes the older too.
        for strict in [true, false] {
            let machine = Pretend::new(HOST, "SewingRoom");
            machine.strict(strict);
            let (memory, form) = memory(&machine, HOST).unwrap();
            assert_eq!((memory.free, form), (4_194_304, Form::Parts));
            let design = b"#PES0001 the stitches".to_vec();
            let (named, after) = send(&machine, HOST, "Rose.pes", &design).unwrap();
            assert_eq!(named.as_deref(), Some("32769.PES"));
            assert_eq!(after.free, 4_194_304 - design.len() as u64);
            let (named, _) = send(&machine, HOST, "Violet.pes", b"#PES0001 others").unwrap();
            assert_eq!(named.as_deref(), Some("32770.PES"));
            assert_eq!(machine.sent(), [design, b"#PES0001 others".to_vec()]);
        }
    }

    /// A machine that takes what it's asked only the older way.
    struct Older(Pretend);

    impl Network for Older {
        fn get(&self, host: &str, path: &str, wait: Duration) -> Result<Answer, String> {
            self.0.get(host, path, wait)
        }
        fn post(&self, host: &str, path: &str, asked: &Asked, wait: Duration) -> Result<Answer, String> {
            let newer = String::from_utf8_lossy(&asked.body).contains("Content-Type:text/plain");
            match newer {
                true => Ok(Answer {
                    status: 500,
                    body: Vec::new(),
                }),
                false => self.0.post(host, path, asked, wait),
            }
        }
        fn answering(&self, stop: &AtomicBool) -> Vec<String> {
            self.0.answering(stop)
        }
    }

    #[test]
    fn a_machine_that_wants_the_older_way_is_asked_that_way() {
        let machine = Pretend::new(HOST, "Older");
        machine.strict(false);
        let older = Older(machine.clone());
        assert_eq!(memory(&older, HOST).unwrap().1, Form::Plain);
        let (named, _) = send(&older, HOST, "Rose.pes", b"#PES0001").unwrap();
        assert_eq!(named.as_deref(), Some("32769.PES"));
        assert_eq!(machine.sent(), [b"#PES0001".to_vec()]);
    }

    #[test]
    fn what_cant_be_sent_isnt_tried_and_why_is_said() {
        let machine = Pretend::new(HOST, "SewingRoom");
        let sent = |name: &str, size: usize| send(&machine, HOST, name, &vec![0; size]).map(|_| ());
        // Not a file these machines read.
        assert_eq!(sent("Rose.jef", 10), Err(NotSent::NotRead("jef".to_string())));
        // Larger than the largest it takes; and than what's free.
        assert_eq!(
            sent("Rose.pes", 3_000_001),
            Err(NotSent::TooLarge {
                size: 3_000_001,
                most: 3_000_000
            })
        );
        machine.set(|_, memory| memory.free = 1000);
        assert_eq!(sent("Rose.pes", 1001), Err(NotSent::NoRoom { size: 1001, free: 1000 }));
        // Taking designs turned off on the machine.
        machine.set(|info, _| info.takes_designs = false);
        assert_eq!(sent("Rose.pes", 10), Err(NotSent::Off));
        assert!(machine.sent().is_empty(), "nothing was sent");
        // Not there.
        machine.turn(false);
        assert!(matches!(sent("Rose.pes", 10), Err(NotSent::Unreached(_))));
        assert!(matches!(memory(&machine, HOST), Err(NotSent::Unreached(_))));
    }

    #[test]
    fn a_machine_asked_at_an_address_typed_says_why_where_none_answers() {
        let machine = Pretend::new(HOST, "SewingRoom");
        assert_eq!(
            asked_at(&machine, " https://192.168.1.50/ ").map(|found| found.host),
            Ok(HOST.to_string())
        );
        // What answers and isn't a machine; what isn't an address; and
        // nothing there, with what the network said of it.
        assert_eq!(
            asked_at(&machine, "192.168.1.1"),
            Err("Couldn't connect to the machine.".to_string())
        );
        assert_eq!(asked_at(&machine, "not an address"), Err(String::new()));
        machine.turn(false);
        assert!(asked_at(&machine, HOST).is_err_and(|why| !why.is_empty()));
    }

    /// The system's `curl` asking a machine, real or made up, that
    /// answers over HTTPS with a certificate of its own: what it is,
    /// its memory, and a small design handed to it. Run by hand, with
    /// where the machine is: `BROIDY_MACHINE_AT=https://192.168.0.23`.
    #[test]
    #[ignore = "needs a machine to ask: BROIDY_MACHINE_AT=https://its-address"]
    fn the_systems_curl_asks_a_machine_and_hands_it_a_design() {
        use broidy_engine::formats::{self, Format};
        use broidy_engine::geom::{Path as Outline, pt};
        use broidy_engine::model::{Color, Design, Object, RunStitch, Stitch};
        let at = std::env::var("BROIDY_MACHINE_AT").expect("where the machine is");
        let said = System::run_at(&at, INFO, None, ASK).expect("it answers");
        assert_eq!(said.status, 200);
        let info = read_info(&said.body).expect("it's a machine");
        assert!(info.takes_designs, "{info:?}");
        let mut before = None;
        for form in [Form::Parts, Form::Plain] {
            let said = System::run_at(&at, SEWING, Some(&asks_memory(form)), ASK).expect("it answers");
            if let Some(memory) = (said.status == 200).then(|| read_memory(&String::from_utf8_lossy(&said.body))) {
                before = memory.map(|memory| (memory, form));
                break;
            }
        }
        let (before, form) = before.expect("it says what its memory holds");
        // A line of running stitch 40 mm long, as a .pes.
        let mut design = Design::new("Try");
        design.add(Object::new(
            Outline::line(pt(-20.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        let file = formats::write(&broidy_engine::plan::plan(&design), Format::Pes, design.settings.lock).unwrap();
        let handed = System::run_at(&at, SEWING, Some(&hands_over(form, "Try.pes", &file)), HAND).expect("it answers");
        assert!((200..300).contains(&handed.status), "{}", handed.status);
        let said = System::run_at(&at, SEWING, Some(&asks_memory(form)), ASK).expect("it answers");
        let after = read_memory(&String::from_utf8_lossy(&said.body)).expect("its memory");
        assert_eq!(after.files.len(), before.files.len() + 1, "{before:?} {after:?}");
        println!("{info:?}\nasked as {form:?}\nbefore {before:?}\nafter {after:?}");
    }
}
