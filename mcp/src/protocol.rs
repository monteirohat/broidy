//! The Model Context Protocol, as much of it as a server of tools needs:
//! JSON-RPC 2.0 messages, one to a line.

use crate::role::Role;
use crate::session::Session;
use crate::tools;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

/// The protocol's revisions that say their version with every request,
/// and have no handshake: newest first.
pub const MODERN: [&str; 1] = ["2026-07-28"];

/// The revisions that open with an `initialize` handshake, newest first.
pub const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

/// Where a request says its version, and what the agent can do.
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

/// How long an agent may go on taking the tools to be what it was last
/// told, ms: they're the same for as long as the server runs.
const FRESH_FOR: u64 = 3_600_000;

/// What an agent is told of the server when it connects.
const INSTRUCTIONS: &str = "\
Broidy makes machine embroidery. A design is an SVG file: make one first (new_design, or import_design \
of a drawing or a machine's file), then call every other tool with that file's path as `design`. \
Every change is written to the file at once (undo takes the last one back). \
Lengths are millimetres. Places are measured from the middle of the hoop: x to the right, y down. \
Objects are sewn in the order they're listed, the last on top. \
Shapes are made of shapes with combine_shapes, and their outlines put right with the tools after it; \
a picture is sewn as a photo (add_photo) or laid on the page and made shapes (add_reference, trace_reference). \
Art in a style (flat design, monoline, kawaii…) is drawn as one SVG and put in with add_drawing: \
read the style's guide first (list_art_styles, get_art_style). \
After drawing, check_design says what would sew badly, preview shows the stitches, \
and export writes the file a machine reads.";

/// And of one with a host's designs.
const HOSTS_INSTRUCTIONS: &str = "\
Broidy makes machine embroidery. The designs here are the app's own: list_designs says which there are, \
and new_design starts one. Call every other tool with a design's id (or its name) as `design`. \
Every change shows in the app at once, as one change there (undo takes the last one back). \
The app keeps what it has a place for: each tool's answer says how the design is afterwards. \
Lengths are millimetres. Places are measured from the middle of the hoop: x to the right, y down. \
Objects are sewn in the order they're listed, the last on top. \
Art in a style (flat design, monoline, kawaii…) is drawn as one SVG and put in with add_drawing: \
read the style's guide first (list_art_styles, get_art_style). \
After drawing, check_design says what would sew badly, and preview shows the stitches.";

/// What the teacher, of an app's own two agents, is told in their place.
const TEACHERS_INSTRUCTIONS: &str = "\
Broidy makes machine embroidery. The designs here are the app's own, and you are its teacher: you show the person \
how a thing is done, in the app's window, with teach. You look with the other tools and change nothing with them: \
list_designs says which designs there are, get_design what one holds (call each tool with a design's id, or its name, \
as `design`), get_selection which objects the person has picked, and gui_guide what the window has, by the names \
a lesson's steps use, in one answer. The person waits for a lesson's first step, so make few calls before it. A lesson's steps are real clicks on the design that's in front: each is a change the person \
can take back. Lengths are millimetres. Places are measured from the middle of the hoop: x to the right, y down. \
Objects are sewn in the order they're listed, the last on top.";

/// And what the one that works is told besides.
const WORKS_INSTRUCTIONS: &str = " \
Showing the person how a thing is done, in a lesson, is another agent's work: where they may want to learn it \
rather than have it done, ask_teach_or_do asks them which.";

/// What a host on a computer, with its files, is told besides.
const HOSTS_FILES: &str = " \
open_design opens a file there as a design, save_design saves one to its file, \
and export writes the file a machine reads.";

/// One that holds the whole of a design.
const HOSTS_WHOLE: &str = " \
Shapes are made of shapes with combine_shapes, and their outlines put right with the tools after it; \
a picture laid on the page is made shapes with trace_reference.";

/// And one with objects picked on its screen.
const HOSTS_PICKS: &str = " \
get_selection says which objects the person has picked on the screen: what \"this\" or \"these\" mean when they ask.";

fn instructions(session: &Session) -> String {
    let Some(holds) = session.holds() else {
        return INSTRUCTIONS.to_string();
    };
    if session.role() == Some(Role::Teacher) {
        return TEACHERS_INSTRUCTIONS.to_string();
    }
    let mut told = HOSTS_INSTRUCTIONS.to_string();
    if holds.files {
        told += HOSTS_FILES;
    }
    if holds.whole {
        told += HOSTS_WHOLE;
    }
    if holds.picks {
        told += HOSTS_PICKS;
    }
    if session.role() == Some(Role::Work) {
        told += WORKS_INSTRUCTIONS;
    }
    told
}

/// Answers messages until there are no more.
pub fn serve(input: impl BufRead, mut output: impl Write, session: &mut Session) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = reply(&line, session) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The answer to a line, where it's owed one.
pub fn reply(line: &str, session: &mut Session) -> Option<Value> {
    match serde_json::from_str::<Value>(line) {
        Err(e) => Some(failure(Value::Null, PARSE_ERROR, &format!("Parse error: {e}"))),
        // (Several messages at once: the protocol's 2025-03-26 had them.)
        Ok(Value::Array(batch)) if !batch.is_empty() => {
            let replies: Vec<Value> = batch.iter().filter_map(|message| answer(message, session)).collect();
            (!replies.is_empty()).then_some(Value::Array(replies))
        }
        Ok(message) => answer(&message, session),
    }
}

type Failure = (i64, String, Option<Value>);

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn server() -> Value {
    json!({"name": "broidy", "title": "Broidy", "version": broidy_engine::VERSION})
}

fn answer(message: &Value, session: &mut Session) -> Option<Value> {
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // An answer to something asked of the agent (nothing is) is let
        // go by. Anything else isn't a message.
        let answered = message.get("result").is_some() || message.get("error").is_some();
        return (!answered).then(|| {
            let id = message.get("id").cloned().unwrap_or(Value::Null);
            failure(id, INVALID_REQUEST, "Invalid request")
        });
    };
    // With no id it's something told, not asked: nothing is said back.
    let id = message.get("id")?.clone();
    let params = message.get("params").unwrap_or(&Value::Null);
    // A request that says its version is of a revision without a
    // handshake; one that doesn't is of those with one.
    let result = match params.get("_meta").and_then(|meta| meta.get(VERSION_KEY)) {
        Some(version) => modern(method, params, version, session),
        None => legacy(method, params, session),
    };
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message, data)) => {
            let mut failed = failure(id, code, &message);
            if let Some(data) = data {
                failed["error"]["data"] = data;
            }
            failed
        }
    })
}

/// A request of a revision with a handshake.
fn legacy(method: &str, params: &Value, session: &mut Session) -> Result<Value, Failure> {
    match method {
        "initialize" => {
            // The agent's version where it's one spoken here; or else
            // the newest, for the agent to take or leave.
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = asked.filter(|v| LEGACY.contains(v)).unwrap_or(LEGACY[0]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": server(),
                "instructions": instructions(session),
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list(session.holds(), session.role())})),
        "tools/call" => call(params, session),
        // (Asked without its version, this isn't the newer revisions'
        // request either: an agent trying them falls back on this.)
        _ => Err((METHOD_NOT_FOUND, format!("Method not found: {method}"), None)),
    }
}

/// A request that says its version: each is answered on its own, with
/// nothing taken from the ones before it.
fn modern(method: &str, params: &Value, version: &Value, session: &mut Session) -> Result<Value, Failure> {
    let supported: Vec<&str> = MODERN.iter().chain(&LEGACY).copied().collect();
    if !version.as_str().is_some_and(|version| MODERN.contains(&version)) {
        let data = json!({"supported": supported, "requested": version});
        return Err((UNSUPPORTED_VERSION, "Unsupported protocol version".into(), Some(data)));
    }
    if !params["_meta"].get(CAPABILITIES_KEY).is_some_and(Value::is_object) {
        return Err((
            INVALID_PARAMS,
            format!("A request's _meta has `{CAPABILITIES_KEY}`"),
            None,
        ));
    }
    let mut result = match method {
        "server/discover" => json!({
            "supportedVersions": supported,
            "capabilities": {"tools": {}},
            "instructions": instructions(session),
            "ttlMs": FRESH_FOR,
            "cacheScope": "public",
        }),
        "ping" => json!({}),
        "tools/list" => {
            json!({"tools": tools::list(session.holds(), session.role()), "ttlMs": FRESH_FOR, "cacheScope": "public"})
        }
        "tools/call" => call(params, session)?,
        // These revisions have no handshake: said in a way an agent
        // that only knows the older ones can show.
        "initialize" => {
            let why = format!(
                "This request says its version in _meta: there's no handshake in {}.",
                MODERN.join(", ")
            );
            return Err((INVALID_REQUEST, why, None));
        }
        _ => return Err((METHOD_NOT_FOUND, format!("Method not found: {method}"), None)),
    };
    result["resultType"] = json!("complete");
    result["_meta"] = json!({SERVER_KEY: server()});
    Ok(result)
}

fn call(params: &Value, session: &mut Session) -> Result<Value, Failure> {
    let bad = |why: &str| (INVALID_PARAMS, why.to_string(), None);
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("A tool call names its tool"))?;
    let none = serde_json::Map::new();
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => &none,
        Some(Value::Object(arguments)) => arguments,
        Some(_) => return Err(bad("A tool's arguments are an object")),
    };
    // A tool that fails has still answered: the agent reads why, and
    // tries again.
    match tools::call(session, name, arguments) {
        None => Err(bad(&format!("Unknown tool: {name}"))),
        Some(Ok(content)) => Ok(json!({"content": content, "isError": false})),
        Some(Err(why)) => Ok(json!({"content": [{"type": "text", "text": why}], "isError": true})),
    }
}
