//! The server as an agent meets it: messages in, answers out.

use crate::protocol::{LEGACY, MODERN, reply};
use crate::session::Session;
use broidy_engine::model::Design;
use serde_json::{Value, json};
use std::path::PathBuf;

/// An agent talking to a server of its own, with a folder to keep
/// files in that's gone when it is.
struct Agent {
    session: Session,
    folder: PathBuf,
    asked: u64,
    /// The design its calls are about, where they don't say.
    design: Option<String>,
}

/// The tools that aren't about a design.
const APART: [&str; 5] = [
    "new_design",
    "import_design",
    "list_fonts",
    "find_thread",
    "list_shapes",
];

impl Agent {
    fn new(name: &str) -> Agent {
        let folder = std::env::temp_dir().join(format!("broidy-mcp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder to work in");
        Agent {
            session: Session::new(),
            folder,
            asked: 0,
            design: None,
        }
    }

    fn path(&self, file: &str) -> String {
        self.folder.join(file).display().to_string()
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let message = json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params});
        let answer = reply(&message.to_string(), &mut self.session).expect("an answer");
        assert_eq!(answer["id"], json!(self.asked));
        answer
    }

    /// A tool's answer: its blocks, or why it failed.
    fn call(&mut self, tool: &str, mut arguments: Value) -> Result<Vec<Value>, String> {
        if let (Some(design), false, None) = (&self.design, APART.contains(&tool), arguments.get("design")) {
            arguments["design"] = json!(design);
        }
        let answer = self.ask("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &answer["result"];
        let blocks = result["content"]
            .as_array()
            .unwrap_or_else(|| panic!("{tool}: {answer}"))
            .clone();
        if result["isError"] == json!(true) {
            return Err(blocks[0]["text"].as_str().expect("why").to_string());
        }
        Ok(blocks)
    }

    /// What a tool that works says, read back.
    fn said(&mut self, tool: &str, arguments: Value) -> Value {
        let blocks = self.call(tool, arguments).unwrap_or_else(|why| panic!("{tool}: {why}"));
        let text = blocks
            .iter()
            .find(|block| block["type"] == "text")
            .expect("something said");
        serde_json::from_str(text["text"].as_str().expect("text")).expect("said as JSON")
    }

    /// Starts a design, for the calls after to be about.
    fn start(&mut self, file: &str, with: Value) -> Value {
        let mut arguments = with;
        arguments["design"] = json!(self.path(file));
        self.design = Some(self.path(file));
        self.said("new_design", arguments)
    }

    /// A design with a filled patch in it: the patch's id.
    fn patch(&mut self) -> u64 {
        self.start("patch.svg", json!({}));
        let added = self.said(
            "add_shape",
            json!({
                "shape": {"kind": "rect", "width": 40, "height": 20},
                "stitch": {"kind": "fill", "angle": 45},
                "thread": "#c8102e",
                "name": "patch",
            }),
        );
        added["objects"][0]["id"].as_u64().expect("its id")
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn it_says_who_it_is_and_speaks_the_agents_version_where_it_can() {
    let mut agent = Agent::new("hello");
    let hello = agent.ask(
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
    );
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(hello["result"]["serverInfo"]["name"], "broidy");
    assert_eq!(hello["result"]["serverInfo"]["version"], broidy_engine::VERSION);
    assert!(hello["result"]["capabilities"]["tools"].is_object());
    // A version it doesn't know: its own newest with a handshake, for the agent to take or leave.
    let hello = agent.ask("initialize", json!({"protocolVersion": "1999-01-01"}));
    assert_eq!(hello["result"]["protocolVersion"], LEGACY[0]);
    // Asked the newer way without saying a version, it isn't known: the agent falls back on the handshake.
    assert_eq!(agent.ask("server/discover", json!({}))["error"]["code"], -32601);
}

#[test]
fn a_request_that_says_its_version_is_answered_with_no_handshake() {
    let mut agent = Agent::new("modern");
    let meta = |version: &str| {
        json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {},
        })
    };
    let found = agent.ask("server/discover", json!({"_meta": meta(MODERN[0])}));
    let found = &found["result"];
    assert_eq!(found["resultType"], "complete");
    assert_eq!(found["supportedVersions"][0], MODERN[0]);
    assert!(found["capabilities"]["tools"].is_object());
    assert_eq!(found["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "broidy");
    assert!(found["ttlMs"].as_u64().is_some() && found["cacheScope"] == "public");

    let tools = agent.ask("tools/list", json!({"_meta": meta(MODERN[0])}));
    assert_eq!(tools["result"]["resultType"], "complete");
    assert!(tools["result"]["ttlMs"].as_u64().is_some() && tools["result"]["cacheScope"] == "public");
    assert!(
        tools["result"]["tools"]
            .as_array()
            .is_some_and(|tools| tools.len() >= 20)
    );

    // With nothing before it: a call says all there is to know.
    let called = agent.ask(
        "tools/call",
        json!({"name": "find_thread", "arguments": {"color": "#ff0000"}, "_meta": meta(MODERN[0])}),
    );
    assert_eq!(called["result"]["resultType"], "complete");
    assert_eq!(called["result"]["isError"], false);

    // A version it doesn't speak: which it does, for the agent to try again with.
    let refused = agent.ask("tools/list", json!({"_meta": meta("2031-01-01")}));
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "2031-01-01");
    assert_eq!(refused["error"]["data"]["supported"][0], MODERN[0]);
    // What every such request has, left out.
    let lacking = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN[0]}});
    assert_eq!(agent.ask("tools/list", lacking)["error"]["code"], -32602);
}

#[test]
fn only_what_is_asked_is_answered() {
    let mut session = Session::new();
    let mut answer = |line: &str| reply(line, &mut session);
    // Told, not asked.
    assert_eq!(
        answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
        None
    );
    // An answer to something that was never asked.
    assert_eq!(answer(r#"{"jsonrpc":"2.0","id":7,"result":{}}"#), None);
    assert_eq!(
        answer(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#).unwrap()["result"],
        json!({})
    );
    assert_eq!(
        answer(r#"{"jsonrpc":"2.0","id":2,"method":"no/such"}"#).unwrap()["error"]["code"],
        -32601
    );
    assert_eq!(answer("{not json").unwrap()["error"]["code"], -32700);
    assert_eq!(answer(r#"{"jsonrpc":"2.0","id":3}"#).unwrap()["error"]["code"], -32600);
    let unknown = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"no_such_tool"}}"#;
    assert_eq!(answer(unknown).unwrap()["error"]["code"], -32602);
    // Several at once: each that's asked is answered.
    let both =
        answer(r#"[{"jsonrpc":"2.0","id":5,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"}]"#);
    assert_eq!(both.unwrap().as_array().map(Vec::len), Some(1));
}

#[test]
fn every_tool_says_what_its_for_and_what_its_called_with() {
    let mut agent = Agent::new("tools");
    let tools = agent.ask("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .expect("tools")
        .clone();
    assert!(tools.len() >= 20);
    let mut names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name"))
        .collect();
    for tool in &tools {
        assert!(
            tool["description"].as_str().is_some_and(|said| said.len() > 20),
            "{tool}"
        );
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        let known = schema["properties"].as_object().expect("its arguments");
        for needed in schema["required"].as_array().expect("which are needed") {
            assert!(known.contains_key(needed.as_str().expect("a name")), "{tool}");
        }
    }
    names.sort();
    names.dedup();
    assert_eq!(names.len(), tools.len());
}

#[test]
fn a_design_is_drawn_checked_looked_at_and_written_for_the_machine() {
    let mut agent = Agent::new("whole");
    let patch = agent.patch();
    agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "path", "d": "M -22 -12 L 22 -12 L 22 12 L -22 12 Z"},
            "stitch": {"kind": "satin", "width": 2.5},
            "thread": {"chart": "madeira", "near": "#202020"},
        }),
    );
    let words = agent.said(
        "add_text",
        json!({"text": "BROIDY", "size": 8, "font": "graduate", "thread": "#ffffff"}),
    );
    assert_eq!(words["objects"][0]["text"]["font"], "Graduate");

    let design = agent.said("get_design", json!({}));
    let objects = design["objects"].as_array().expect("its objects");
    assert_eq!(objects.len(), 3);
    assert_eq!(objects[0]["id"], patch);
    assert_eq!(objects[0]["bounds"], json!([-20.0, -10.0, 20.0, 10.0]));
    assert!(
        objects[1]["spool"]
            .as_str()
            .is_some_and(|spool| spool.starts_with("Madeira Polyneon"))
    );
    assert!(
        objects.iter().all(|object| object["stitches"].as_u64() > Some(50)),
        "{design}"
    );

    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["stitches"], design["stitches"]);
    assert_eq!(checked["threads"].as_array().map(Vec::len), Some(3));
    assert!(checked["issues"].is_array());

    let picture = agent.call("preview", json!({"pixels": 400})).expect("a picture");
    assert_eq!(picture[0]["mimeType"], "image/png");
    // (A PNG's first bytes, as base64.)
    assert!(
        picture[0]["data"]
            .as_str()
            .is_some_and(|data| data.starts_with("iVBORw0KGgo"))
    );
    let close = agent
        .call("preview", json!({"around": [patch], "pixels": 400}))
        .expect("a closer one");
    assert_ne!(close[0]["data"], picture[0]["data"]);

    let written = agent.said("export", json!({"path": agent.path("patch.pes")}));
    assert_eq!(written["stitches"], design["stitches"]);
    assert!(
        std::fs::read(agent.path("patch.pes"))
            .expect("the file")
            .starts_with(b"#PES")
    );
    // It's there now: not written over unless that's asked for.
    assert!(agent.call("export", json!({"path": agent.path("patch.pes")})).is_err());
    agent.said("export", json!({"path": agent.path("patch.pes"), "replace": true}));
    // An EXP's threads go in a file beside it.
    let written = agent.said("export", json!({"path": agent.path("patch.exp")}));
    assert_eq!(written["written"].as_array().map(Vec::len), Some(2));

    // The SVG is the design: to another server, it's all there.
    let mut other = Agent::new("whole-again");
    let again = other.said("get_design", json!({"design": agent.path("patch.svg")}));
    assert_eq!(again, design);
}

#[test]
fn every_kind_of_stitch_is_had_by_its_kind_alone() {
    let mut agent = Agent::new("kinds");
    agent.start("kinds.svg", json!({}));
    let kinds = [
        "run", "satin", "fill", "contour", "blanket", "cross", "applique", "meander", "ripple", "tartan", "motif",
        "border", "sashiko", "manual",
    ];
    for kind in kinds {
        let added = agent.said(
            "add_shape",
            json!({"shape": {"kind": "circle", "radius": 12}, "stitch": {"kind": kind}, "thread": "#1d4ed8"}),
        );
        assert_eq!(added["objects"][0]["kind"], kind);
    }
    let why = agent.call(
        "add_shape",
        json!({"shape": {"kind": "circle", "radius": 12}, "stitch": {"kind": "photo"}, "thread": "#000000"}),
    );
    assert!(why.is_err());
}

#[test]
fn a_change_is_written_at_once_and_can_be_taken_back() {
    let mut agent = Agent::new("changes");
    let patch = agent.patch();
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("patch.svg")).expect("the design's file");
    let first = kept(&agent);
    assert!(first.contains("patch"));

    // Only what's named changes: the angle stays as the spacing is set.
    agent.said(
        "update_object",
        json!({"id": patch, "stitch": {"spacing": 0.6}, "thread": "#00aa55"}),
    );
    let object = agent.said("get_object", json!({"id": patch}));
    assert_eq!(object["stitch"], json!({"kind": "fill", "angle": 45.0, "spacing": 0.6}));
    assert_eq!(object["thread"], "#00aa55");
    assert_ne!(kept(&agent), first);
    // Named as nothing, a setting goes back to the cloth's.
    agent.said("update_object", json!({"id": patch, "stitch": {"spacing": null}}));
    assert_eq!(
        agent.said("get_object", json!({"id": patch}))["stitch"],
        json!({"kind": "fill", "angle": 45.0})
    );
    // Another kind starts from that kind's own.
    agent.said(
        "update_object",
        json!({"id": patch, "stitch": {"kind": "contour", "spiral": true}}),
    );
    assert_eq!(
        agent.said("get_object", json!({"id": patch}))["stitch"],
        json!({"kind": "contour", "spiral": true})
    );

    let moved = agent.said(
        "transform_objects",
        json!({"ids": [patch], "move": [10, -5], "rotate": 90}),
    );
    assert_eq!(moved["objects"][0]["bounds"], json!([0.0, -25.0, 20.0, 15.0]));
    let copies = agent.said("duplicate_objects", json!({"ids": [patch]}));
    let copy = copies["objects"][0]["id"].as_u64().expect("the copy's id");
    assert_eq!(
        agent.said("reorder_objects", json!({"id": copy, "to": 0}))["order"],
        json!([copy, patch])
    );
    assert_eq!(agent.said("remove_objects", json!({"ids": [patch]}))["objects_left"], 1);

    // Back, a change at a time, to where it began.
    for _ in 0..7 {
        agent.said("undo", json!({}));
    }
    assert_eq!(kept(&agent), first);
    agent.said("undo", json!({}));
    assert!(
        agent.said("get_design", json!({}))["objects"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert!(agent.call("undo", json!({})).is_err());
}

#[test]
fn each_call_says_its_design_and_the_file_is_what_counts() {
    let mut agent = Agent::new("files");
    let (one, other) = (agent.path("one.svg"), agent.path("other.svg"));
    agent.said("new_design", json!({"design": one, "name": "One"}));
    agent.said("new_design", json!({"design": other, "name": "Other"}));
    let shape = |design: &str, radius: u32| json!({"design": design, "shape": {"kind": "circle", "radius": radius}, "stitch": {"kind": "fill"}, "thread": "#333333"});
    // Two designs worked on in turns: each call is about the one it names.
    agent.said("add_shape", shape(&one, 10));
    agent.said("add_shape", shape(&other, 20));
    agent.said("add_shape", shape(&one, 12));
    let count = |agent: &mut Agent, design: &str| {
        agent.said("get_design", json!({"design": design}))["objects"]
            .as_array()
            .map(Vec::len)
    };
    assert_eq!((count(&mut agent, &one), count(&mut agent, &other)), (Some(2), Some(1)));
    assert_eq!(agent.said("undo", json!({"design": one}))["name"], "One");
    assert_eq!((count(&mut agent, &one), count(&mut agent, &other)), (Some(1), Some(1)));

    // Changed by another program, the file is what the design is now:
    // and what was done here before can't be taken back over it.
    let elsewhere = std::fs::read(&other).expect("the other design");
    std::fs::write(&one, elsewhere).expect("written over");
    let now = agent.said("get_design", json!({"design": one}));
    assert_eq!(now["name"], "Other");
    assert_eq!(now["objects"][0]["bounds"], json!([-20.0, -20.0, 20.0, 20.0]));
    assert!(agent.call("undo", json!({"design": one})).is_err());

    // A file that isn't a design, and one that isn't there.
    std::fs::write(agent.path("notes.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").expect("a drawing");
    let why = agent
        .call("get_design", json!({"design": agent.path("notes.svg")}))
        .expect_err("not a design");
    assert!(why.contains("isn't a Broidy design"), "{why}");
    let why = agent
        .call("get_design", json!({"design": agent.path("nowhere.svg")}))
        .expect_err("not there");
    assert!(why.contains("couldn't be read"), "{why}");
}

#[test]
fn lettering_is_set_again_as_its_words_change() {
    let mut agent = Agent::new("words");
    agent.start("words.svg", json!({}));
    let added = agent.said(
        "add_text",
        json!({"text": "Hi", "size": 10, "at": [0, 5], "thread": "#000000", "stitch": {"kind": "satin", "column": "auto"}}),
    );
    let (id, was) = (added["objects"][0]["id"].clone(), added["objects"][0]["bounds"].clone());
    assert_eq!(added["objects"][0]["kind"], "satin");
    let longer = agent.said(
        "update_object",
        json!({"id": id, "text": {"text": "Hello there", "font": "Bebas Neue"}}),
    );
    let now = &longer["objects"][0];
    assert_eq!(
        now["text"],
        json!({"text": "Hello there", "font": "Bebas Neue", "size": 10.0})
    );
    assert_eq!(now["kind"], "satin");
    let width = |bounds: &Value| bounds[2].as_f64().unwrap() - bounds[0].as_f64().unwrap();
    assert!(width(&now["bounds"]) > 2.0 * width(&was));
    // A single-line font's words are sewn along their strokes, as one thread.
    let lines = agent.said(
        "add_text",
        json!({"text": "small", "size": 5, "font": "Hershey Sans", "thread": "#000000"}),
    );
    let object = agent.said("get_object", json!({"id": lines["objects"][0]["id"]}));
    assert_eq!(object["stitch"], json!({"kind": "run", "joined": true}));
    let fonts = agent.said("list_fonts", json!({}));
    assert_eq!(fonts["broidy"].as_array().map(Vec::len), Some(17));
    assert_eq!(fonts["single_line"].as_array().map(Vec::len), Some(6));
    assert!(
        agent
            .call(
                "add_text",
                json!({"text": "x", "size": 5, "font": "No Such Font 123", "thread": "#000"})
            )
            .is_err()
    );
}

#[test]
fn what_cant_be_done_is_said_and_nothing_changes() {
    let mut agent = Agent::new("refused");
    let fails = |agent: &mut Agent, tool: &str, arguments: Value, why: &str| {
        let said = agent.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    };
    fails(&mut agent, "get_design", json!({}), "needs `design`");
    let patch = agent.patch();
    let before = agent.said("get_design", json!({}));
    let shape = json!({"kind": "rect", "width": 10, "height": 10});
    let (svg, pes, txt) = (
        agent.path("patch.svg"),
        agent.path("patch.pes"),
        agent.path("patch.txt"),
    );
    fails(&mut agent, "new_design", json!({"design": svg}), "there already");
    fails(&mut agent, "new_design", json!({"design": pes}), ".svg");
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "fill"}}),
        "needs `thread`",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "fill"}, "thread": "#111", "colour": 1}),
        "no argument `colour`",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "fill", "width": 2}, "thread": "#111111"}),
        "no setting `width`",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "tatami"}, "thread": "#111111"}),
        "isn't a kind of stitch",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "fill", "angle": "steep"}, "thread": "#111111"}),
        "`stitch`",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": {"kind": "blob"}, "stitch": {"kind": "fill"}, "thread": "#111111"}),
        "isn't a kind of shape",
    );
    fails(
        &mut agent,
        "add_shape",
        json!({"shape": shape, "stitch": {"kind": "fill"}, "thread": "red"}),
        "isn't a color",
    );
    fails(
        &mut agent,
        "update_object",
        json!({"id": 99, "name": "x"}),
        "no object 99",
    );
    fails(
        &mut agent,
        "update_object",
        json!({"id": patch, "text": {"text": "x"}}),
        "isn't lettering",
    );
    // What was asked for with it, and could have been done, wasn't either.
    fails(
        &mut agent,
        "transform_objects",
        json!({"ids": [patch, 99], "move": [1, 1]}),
        "no object 99",
    );
    fails(&mut agent, "export", json!({"path": txt}), "which machine");
    assert_eq!(agent.said("get_design", json!({})), before);
}

#[test]
fn a_design_is_made_of_a_drawing_or_a_machines_file_and_they_stay_as_they_are() {
    let mut agent = Agent::new("elsewhere");
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="40mm" viewBox="0 0 60 40"><rect x="10" y="10" width="40" height="20" fill="#336699"/></svg>"##;
    let (logo, sewn) = (agent.path("logo.svg"), agent.path("logo-sewn.svg"));
    std::fs::write(&logo, drawing).expect("the drawing");
    // Not onto itself, and not over what's there.
    assert!(
        agent
            .call("import_design", json!({"from": logo, "design": logo, "replace": true}))
            .is_err()
    );
    let made = agent.said("import_design", json!({"from": logo, "design": sewn}));
    assert!(
        agent
            .call("import_design", json!({"from": logo, "design": sewn}))
            .is_err()
    );
    assert_eq!(made["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(made["objects"][0]["kind"], "fill");
    assert_eq!(made["objects"][0]["thread"], "#336699");
    agent.design = Some(sewn.clone());
    agent.said(
        "set_design",
        json!({"fabric": "knit", "settings": {"min_stitch": 0.3, "lock": {"style": "triangle"}}}),
    );
    agent.said("arrange_objects", json!({"center_in_hoop": true}));
    assert_eq!(std::fs::read_to_string(&logo).expect("the drawing"), drawing);
    let mut other = Agent::new("elsewhere-again");
    let again = other.said("get_design", json!({"design": sewn}));
    assert_eq!(again["fabric"], "knit");
    assert_eq!(again, agent.said("get_design", json!({})));

    // A machine's file is made a design of its stitches.
    agent.said("export", json!({"path": agent.path("logo.dst")}));
    let machine = std::fs::read(agent.path("logo.dst")).expect("the machine's file");
    let stitches = other.said(
        "import_design",
        json!({"from": agent.path("logo.dst"), "design": agent.path("from-dst.svg")}),
    );
    assert!(stitches["stitches"].as_u64() > Some(100));
    assert_eq!(stitches["objects"][0]["kind"], "manual");
    assert_eq!(
        std::fs::read(agent.path("logo.dst")).expect("the machine's file"),
        machine
    );
    assert!(
        other
            .call(
                "import_design",
                json!({"from": agent.path("patch.txt"), "design": agent.path("x.svg")})
            )
            .is_err()
    );
}

#[test]
fn threads_and_ready_shapes_are_found() {
    let mut agent = Agent::new("found");
    let nearest = agent.said("find_thread", json!({"color": "#ff0000"}));
    assert_eq!(nearest["nearest"].as_array().map(Vec::len), Some(24));
    let lines = agent.said("find_thread", json!({"color": "#000000", "chart": "dmc"}));
    assert_eq!(lines["nearest"][0]["label"], "DMC 0310 Black");
    let one = agent.said("find_thread", json!({"color": "#ff0000", "chart": "isacord"}));
    let number = one["nearest"][0]["number"].as_str().expect("its number").to_string();
    agent.start("found.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let basic = agent.said("list_shapes", json!({"group": "basic"}));
    assert!(
        basic["basic"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|id| id == "hexagon")),
        "{basic}"
    );
    let all = agent.said("list_shapes", json!({}));
    let groups = all.as_object().expect("the groups");
    assert_eq!(groups.len(), 11);
    assert!(
        groups
            .values()
            .any(|ids| ids.as_array().is_some_and(|ids| ids.iter().any(|id| id == "heart")))
    );
    let added = agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "ready", "id": "heart", "size": 30, "center": [0, 10]},
            "stitch": {"kind": "fill"},
            "thread": {"chart": "isacord", "number": number},
        }),
    );
    assert_eq!(added["objects"][0]["thread"], one["nearest"][0]["color"]);
    assert_eq!(added["objects"][0]["spool"], one["nearest"][0]["label"]);
    assert_eq!(
        agent.said("get_design", json!({}))["hoop"],
        json!({"width": 130.0, "height": 180.0})
    );
}

/// A picture to sew a photo from: dark at the left, light at the right,
/// a dark disc in the middle. Its file's bytes.
fn picture() -> Vec<u8> {
    use resvg::tiny_skia::{Color, Pixmap};
    let (width, height) = (120u32, 80u32);
    let mut picture = Pixmap::new(width, height).expect("a picture");
    picture.fill(Color::WHITE);
    let pixels = picture.pixels_mut();
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (f64::from(x) - 60.0, f64::from(y) - 40.0);
            let light = if dx.hypot(dy) < 22.0 {
                20
            } else {
                (x * 255 / width) as u8
            };
            let shade = resvg::tiny_skia::ColorU8::from_rgba(light, light, light, 255);
            pixels[(y * width + x) as usize] = shade.premultiply();
        }
    }
    picture.encode_png().expect("a PNG")
}

#[test]
fn a_photo_is_sewn_from_a_picture_kept_in_the_design() {
    let mut agent = Agent::new("photo");
    agent.start("photo.svg", json!({}));
    let file = agent.path("face.png");
    std::fs::write(&file, picture()).expect("the picture");

    let added = agent.said("add_photo", json!({"picture": file, "width": 60, "center": [5, -10]}));
    let photo = added["objects"][0].clone();
    assert_eq!(photo["kind"], "photo");
    assert_eq!(photo["name"], "face");
    // As wide as asked, as tall as the picture makes it, where it was put.
    assert_eq!(photo["bounds"], json!([-25.0, -30.0, 35.0, 10.0]));
    let id = photo["id"].clone();
    let stitches = |agent: &mut Agent| {
        agent.said("get_design", json!({}))["objects"][0]["stitches"]
            .as_u64()
            .unwrap_or(0)
    };
    let rows = stitches(&mut agent);
    assert!(rows > 500, "{rows}");
    assert_eq!(agent.said("get_object", json!({"id": id}))["stitch"]["style"], "flash");

    // Sewn another way, it starts from that way's own settings: the rows' spacing isn't the line's.
    agent.said("update_object", json!({"id": id, "stitch": {"spacing": 2.4}}));
    agent.said(
        "update_object",
        json!({"id": id, "stitch": {"style": "reef", "contrast": 20}}),
    );
    let object = agent.said("get_object", json!({"id": id}));
    assert_eq!(object["stitch"]["style"], "reef");
    assert_eq!(object["stitch"]["spacing"], 0.8);
    assert_eq!(object["stitch"]["contrast"], 20.0);
    assert_ne!(stitches(&mut agent), rows);
    let why = agent
        .call("update_object", json!({"id": id, "stitch": {"density": 0.5}}))
        .expect_err("a row's setting");
    assert!(why.contains("no setting `density`"), "{why}");

    // The picture is in the design's file: to another server, the photo is all there.
    let design = agent.said("get_design", json!({}));
    std::fs::remove_file(&file).expect("the picture, gone");
    let mut other = Agent::new("photo-again");
    assert_eq!(
        other.said("get_design", json!({"design": agent.path("photo.svg")})),
        design
    );
    let with_picture = std::fs::metadata(agent.path("photo.svg")).expect("the design").len();

    // On dark cloth it's sewn in a light thread, where none is asked for.
    std::fs::write(&file, picture()).expect("the picture");
    let light = agent.said(
        "add_photo",
        json!({"picture": file, "width": 30, "stitch": {"dark_cloth": true}}),
    );
    assert_eq!(light["objects"][0]["thread"], "#f0f0f0");
    // Taken out, a photo takes its picture with it.
    agent.said("remove_objects", json!({"ids": [id, light["objects"][0]["id"]]}));
    assert!(std::fs::metadata(agent.path("photo.svg")).expect("the design").len() < with_picture / 2);

    std::fs::write(agent.path("notes.png"), "not a picture").expect("a file");
    let why = agent
        .call("add_photo", json!({"picture": agent.path("notes.png"), "width": 30}))
        .expect_err("refused");
    assert!(why.contains("can't be sewn as a photo"), "{why}");
    let circle = json!({"shape": {"kind": "circle", "radius": 12}, "stitch": {"kind": "photo"}, "thread": "#000000"});
    assert!(
        agent
            .call("add_shape", circle)
            .expect_err("no picture")
            .contains("add_photo")
    );
}

#[test]
fn layers_say_what_is_sewn_before_what_and_groups_what_goes_together() {
    let mut agent = Agent::new("layers");
    agent.start("layers.svg", json!({}));
    let add = |agent: &mut Agent, x: i32| {
        let shape = json!({"kind": "circle", "radius": 5, "center": [x, 0]});
        let added = agent.said(
            "add_shape",
            json!({"shape": shape, "stitch": {"kind": "fill"}, "thread": "#444444"}),
        );
        added["objects"][0]["id"].as_u64().expect("its id")
    };
    let (a, b, c, d) = (
        add(&mut agent, -30),
        add(&mut agent, -10),
        add(&mut agent, 10),
        add(&mut agent, 30),
    );

    // A layer's objects are sewn after those in no layer, and layers bottom up.
    let ground = agent.said("add_layer", json!({"name": "Ground", "objects": [a]}));
    let ground_id = ground["layer"].as_u64().expect("the layer's id");
    assert_eq!(ground["order"], json!([b, c, d, a]));
    let top = agent.said("add_layer", json!({"name": "Top", "objects": [b, c]}));
    let top_id = top["layer"].as_u64().expect("the layer's id");
    assert_eq!(top["order"], json!([d, a, b, c]));
    assert_eq!(
        top["layers"][1],
        json!({"id": top_id, "name": "Top", "objects": [b, c]})
    );
    let moved = agent.said("update_layer", json!({"id": top_id, "to": 0, "name": "Under"}));
    assert_eq!(moved["order"], json!([d, b, c, a]));
    assert_eq!(moved["layers"][0]["name"], "Under");

    // A hidden layer isn't sewn.
    let all = agent.said("check_design", json!({}))["stitches"]
        .as_u64()
        .expect("stitches");
    agent.said("update_layer", json!({"id": top_id, "hidden": true}));
    let fewer = agent.said("check_design", json!({}))["stitches"]
        .as_u64()
        .expect("stitches");
    assert!(fewer < all * 3 / 4 && fewer > all / 4, "{fewer} of {all}");
    agent.said("update_layer", json!({"id": top_id, "hidden": false}));

    let out = agent.said("move_to_layer", json!({"ids": [c]}));
    assert_eq!(out["order"], json!([d, c, b, a]));
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["layers"].as_array().map(Vec::len), Some(2));
    assert_eq!(design["objects"][2]["layer"], top_id);

    // A layer goes, and its objects stay; or they go with it.
    let merged = agent.said("remove_layer", json!({"id": top_id, "into": ground_id}));
    assert_eq!(
        merged["layers"],
        json!([{"id": ground_id, "name": "Ground", "objects": [a, b]}])
    );
    let gone = agent.said("remove_layer", json!({"id": ground_id, "with_objects": true}));
    assert_eq!(gone["removed_objects"], json!([a, b]));
    assert_eq!(
        (gone["layers"].clone(), gone["order"].clone()),
        (json!([]), json!([d, c]))
    );
    agent.said("undo", json!({}));

    // Groups, one inside another.
    let pair = agent.said("group_objects", json!({"ids": [c, d], "name": "pair"}));
    let pair_id = pair["group"].as_u64().expect("the group's id");
    let all = agent.said("group_objects", json!({"ids": [a, c]}));
    let all_id = all["group"].as_u64().expect("the group's id");
    let groups = all["groups"].as_array().expect("the groups").clone();
    assert!(
        groups.contains(&json!({"id": pair_id, "name": "pair", "objects": [d, c], "in_group": all_id})),
        "{all}"
    );
    assert!(
        groups
            .iter()
            .any(|group| group["id"] == all_id && group["objects"] == json!([d, c, a])),
        "{all}"
    );
    let renamed = agent.said("update_group", json!({"id": all_id, "name": "all"}));
    assert!(
        renamed["groups"]
            .as_array()
            .is_some_and(|groups| groups.iter().any(|group| group["name"] == "all"))
    );
    let undone = agent.said("ungroup_objects", json!({"group": all_id}));
    assert_eq!(
        undone["groups"],
        json!([{"id": pair_id, "name": "pair", "objects": [d, c]}])
    );
    assert_eq!(agent.said("get_design", json!({}))["objects"][0]["group"], pair_id);

    let fails = |agent: &mut Agent, tool: &str, arguments: Value, why: &str| {
        let said = agent.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    };
    fails(
        &mut agent,
        "update_layer",
        json!({"id": 999, "name": "x"}),
        "no layer 999",
    );
    fails(
        &mut agent,
        "move_to_layer",
        json!({"ids": [a], "layer": 999}),
        "no layer 999",
    );
    fails(
        &mut agent,
        "add_layer",
        json!({"name": "x", "objects": [999]}),
        "no object 999",
    );
    fails(&mut agent, "group_objects", json!({"ids": [a]}), "two or more");
    fails(&mut agent, "group_objects", json!({"ids": [a, 999]}), "no object 999");
    fails(&mut agent, "ungroup_objects", json!({"group": 999}), "no group 999");
}

#[test]
fn a_group_or_a_layer_stands_for_its_objects() {
    let mut agent = Agent::new("chosen");
    agent.start("chosen.svg", json!({}));
    let add = |agent: &mut Agent, x: i32| {
        let shape = json!({"kind": "circle", "radius": 5, "center": [x, 0]});
        let added = agent.said(
            "add_shape",
            json!({"shape": shape, "stitch": {"kind": "fill"}, "thread": "#444444"}),
        );
        added["objects"][0]["id"].as_u64().expect("its id")
    };
    let (a, b, c, d) = (
        add(&mut agent, -30),
        add(&mut agent, -10),
        add(&mut agent, 10),
        add(&mut agent, 30),
    );
    let ids = |said: &Value| -> Vec<u64> {
        let objects = said["objects"].as_array().expect("the objects");
        objects
            .iter()
            .map(|object| object["id"].as_u64().expect("an id"))
            .collect()
    };
    let left = |said: &Value, id: u64| -> f64 {
        let objects = said["objects"].as_array().expect("the objects");
        let object = objects.iter().find(|object| object["id"] == id).expect("the object");
        object["bounds"][0].as_f64().expect("its left edge")
    };

    let pair = agent.said("group_objects", json!({"ids": [a, b], "name": "pair"}));
    let pair = pair["group"].as_u64().expect("the group's id");
    let top = agent.said("add_layer", json!({"name": "Top", "objects": [c, d]}));
    let top = top["layer"].as_u64().expect("the layer's id");

    // Moved by the group, by the layer, and by both with an object said
    // twice over: each object once.
    let moved = agent.said("transform_objects", json!({"group": pair, "move": [0, 20]}));
    assert_eq!(ids(&moved), [a, b]);
    assert_eq!(moved["objects"][0]["bounds"][1], 15.0);
    let moved = agent.said("transform_objects", json!({"layer": top, "move": [0, -20]}));
    assert_eq!(ids(&moved), [c, d]);
    assert_eq!(moved["objects"][1]["bounds"][1], -25.0);
    let moved = agent.said(
        "transform_objects",
        json!({"ids": [d, a], "group": pair, "layer": top, "move": [1, 0]}),
    );
    assert_eq!(ids(&moved), [d, a, b, c]);
    assert_eq!((left(&moved, a), left(&moved, d)), (-34.0, 26.0));

    // Lined up, a group is one thing: its objects keep their places in it.
    let lined = agent.said(
        "arrange_objects",
        json!({"group": pair, "layer": top, "align": "left", "to": "hoop"}),
    );
    assert_eq!(lined["moved"], true);
    assert_eq!(left(&lined, c), left(&lined, d));
    assert_eq!(left(&lined, b) - left(&lined, a), 20.0);
    assert_eq!(left(&lined, a), left(&lined, c));

    // Seen close up.
    let seen = agent.said("preview", json!({"layer": top, "pixels": 256}));
    assert_eq!(seen["view"][1], -27.0);
    assert_eq!(seen["view"][3], -13.0);
    let seen = agent.said("preview", json!({"group": pair, "pixels": 256}));
    assert_eq!(
        (seen["view"][1].clone(), seen["view"][3].clone()),
        (json!(13.0), json!(27.0))
    );

    // A group goes to a layer whole; a layer's objects make a group.
    let under = agent.said("add_layer", json!({"name": "Under", "group": pair}));
    let under_id = under["layer"].as_u64().expect("the layer's id");
    assert_eq!(
        under["layers"][1],
        json!({"id": under_id, "name": "Under", "objects": [a, b]})
    );
    let out = agent.said("move_to_layer", json!({"group": pair}));
    assert_eq!(out["layers"][1]["objects"], json!([]));
    let back = agent.said("move_to_layer", json!({"group": pair, "layer": top}));
    assert_eq!(back["layers"][0]["objects"], json!([c, d, a, b]));
    let all = agent.said("group_objects", json!({"layer": top, "name": "all"}));
    let all_id = all["group"].as_u64().expect("the group's id");
    let groups = all["groups"].as_array().expect("the groups");
    assert!(
        groups.contains(&json!({"id": pair, "name": "pair", "objects": [a, b], "in_group": all_id})),
        "{all}"
    );

    // Copied, and the copies taken out again; then the group itself.
    let copies = agent.said("duplicate_objects", json!({"group": pair}));
    let copies = ids(&copies);
    assert_eq!(copies.len(), 2);
    let gone = agent.said("remove_objects", json!({"ids": copies}));
    assert_eq!(gone["objects_left"], 4);
    let gone = agent.said("remove_objects", json!({"group": pair}));
    assert_eq!(
        (gone["removed"].clone(), gone["objects_left"].clone()),
        (json!([a, b]), json!(2))
    );
    let design = agent.said("get_design", json!({}));
    assert_eq!(
        design["groups"],
        json!([{"id": all_id, "name": "all", "objects": [c, d]}])
    );
    let gone = agent.said("remove_objects", json!({"layer": top}));
    assert_eq!(gone["objects_left"], 0);
    assert_eq!(
        agent.said("get_design", json!({}))["layers"].as_array().map(Vec::len),
        Some(2)
    );

    // What isn't there, or holds nothing, is said; never taken for the
    // whole design.
    agent.said("undo", json!({}));
    let fails = |agent: &mut Agent, tool: &str, arguments: Value, why: &str| {
        let said = agent.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    };
    fails(
        &mut agent,
        "transform_objects",
        json!({"move": [1, 1]}),
        "`ids`, `group` or `layer`",
    );
    fails(
        &mut agent,
        "transform_objects",
        json!({"group": 999, "move": [1, 1]}),
        "no group 999",
    );
    fails(&mut agent, "remove_objects", json!({"layer": 999}), "no layer 999");
    fails(
        &mut agent,
        "duplicate_objects",
        json!({"ids": [999], "layer": top}),
        "no object 999",
    );
    fails(&mut agent, "preview", json!({"group": "pair"}), "a group's id");
    fails(
        &mut agent,
        "arrange_objects",
        json!({"layer": under_id, "center_in_hoop": true}),
        &format!("nothing in layer {under_id}"),
    );
    fails(&mut agent, "move_to_layer", json!({"layer": top}), "`ids` or `group`");
    fails(&mut agent, "group_objects", json!({"group": 999}), "no group 999");
}

/// A host with its designs in a list, as an app has them: each with a
/// number that goes up when it changes, and what it was before.
#[derive(Default)]
struct Shelf {
    designs: Vec<(String, Design, u64, Vec<Design>)>,
    front: Option<String>,
}

#[derive(Clone, Default)]
struct App(std::sync::Arc<std::sync::Mutex<Shelf>>);

impl crate::Host for App {
    fn designs(&self) -> Vec<crate::Listed> {
        let shelf = self.0.lock().expect("the shelf");
        let listed = |(id, design, _, _): &(String, Design, u64, Vec<Design>)| crate::Listed {
            id: id.clone(),
            name: design.name.clone(),
            in_front: shelf.front.as_ref() == Some(id),
            objects: design.objects.len(),
            hoop: (design.hoop.width, design.hoop.height),
        };
        shelf.designs.iter().map(listed).collect()
    }

    fn revision(&self, id: &str) -> Option<u64> {
        let shelf = self.0.lock().expect("the shelf");
        shelf.designs.iter().find(|kept| kept.0 == id).map(|kept| kept.2)
    }

    fn read(&self, id: &str) -> Result<(Design, u64), String> {
        let shelf = self.0.lock().expect("the shelf");
        let kept = shelf.designs.iter().find(|kept| kept.0 == id).ok_or("gone")?;
        Ok((kept.1.clone(), kept.2))
    }

    fn write(&self, id: &str, design: &Design) -> Result<(), String> {
        let mut shelf = self.0.lock().expect("the shelf");
        let kept = shelf.designs.iter_mut().find(|kept| kept.0 == id).ok_or("gone")?;
        let before = std::mem::replace(&mut kept.1, design.clone());
        // (As an app has no place for everything: it keeps no notes.)
        kept.1.notes.clear();
        kept.3.push(before);
        kept.2 += 1;
        Ok(())
    }

    fn create(&self, design: &Design) -> Result<String, String> {
        let mut shelf = self.0.lock().expect("the shelf");
        let id = format!("d{}", shelf.designs.len() + 1);
        shelf.designs.push((id.clone(), design.clone(), 1, Vec::new()));
        Ok(id)
    }

    fn undo(&self, id: &str) -> Result<(), String> {
        let mut shelf = self.0.lock().expect("the shelf");
        let kept = shelf.designs.iter_mut().find(|kept| kept.0 == id).ok_or("gone")?;
        kept.1 = kept.3.pop().ok_or("There's nothing to take back.")?;
        kept.2 += 1;
        Ok(())
    }
}

#[test]
fn a_hosts_designs_are_worked_on_where_they_are() {
    let app = App::default();
    let mut agent = Agent::new("hosted");
    agent.session = Session::hosted(Box::new(app.clone()), broidy_engine::text::Fonts::new(), &[]);

    // What it's told of: designs that are the app's, and no files.
    let hello = agent.ask("initialize", json!({"protocolVersion": LEGACY[0], "capabilities": {}}));
    let told = hello["result"]["instructions"].as_str().expect("instructions");
    assert!(told.contains("list_designs") && !told.contains("SVG file"), "{told}");
    let listed = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools").clone();
    let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert_eq!(names[0], "list_designs");
    for gone in ["export", "import_design", "add_photo", "add_layer", "group_objects"] {
        assert!(!names.contains(&gone), "{gone} is offered");
    }
    for tool in &tools {
        let has = tool["inputSchema"]["properties"].as_object().expect("properties");
        let text = tool.to_string();
        assert!(
            !text.contains("path of its SVG") && !text.contains("`group` or `layer`"),
            "{text}"
        );
        assert!(!has.contains_key("layer") && !has.contains_key("replace"), "{text}");
    }
    assert_eq!(crate::offered(true).len(), tools.len());
    assert!(crate::offered(false).len() > tools.len());

    // A design is started, and goes by what the app says.
    assert_eq!(agent.said("list_designs", json!({}))["designs"], json!([]));
    let started = agent.said(
        "new_design",
        json!({"name": "Rose", "hoop": {"width": 130, "height": 180}}),
    );
    assert_eq!(
        (started["design"].clone(), started["name"].clone()),
        (json!("d1"), json!("Rose"))
    );
    assert_eq!(started["hoop"], json!({"width": 130.0, "height": 180.0}));
    app.0.lock().expect("the shelf").front = Some("d1".into());
    let designs = agent.said("list_designs", json!({}));
    assert_eq!(
        designs["designs"],
        json!([{"design": "d1", "name": "Rose", "objects": 0, "hoop": {"width": 130.0, "height": 180.0}, "in_front": true}])
    );

    // Drawn in by its name or by what it goes by: the app has each change.
    let shape = json!({"kind": "circle", "radius": 10});
    let fill = json!({"shape": shape, "stitch": {"kind": "fill"}, "thread": "#c8102e"});
    let mut by_name = fill.clone();
    by_name["design"] = json!("Rose");
    let added = agent.said("add_shape", by_name);
    let id = added["objects"][0]["id"].as_u64().expect("its id");
    let mut by_id = fill.clone();
    by_id["design"] = json!("d1");
    agent.said("add_shape", by_id);
    assert_eq!(app.0.lock().expect("the shelf").designs[0].1.objects.len(), 2);
    assert_eq!(app.0.lock().expect("the shelf").designs[0].2, 3);

    // What the app changes itself is what the agent is told next.
    {
        let mut shelf = app.0.lock().expect("the shelf");
        shelf.designs[0].1.objects.remove(1);
        shelf.designs[0].2 += 1;
    }
    let seen = agent.said("get_design", json!({"design": "d1"}));
    assert_eq!(seen["objects"].as_array().map(Vec::len), Some(1));
    assert!(seen["stitches"].as_u64().expect("stitches") > 100);
    assert!(agent.call("preview", json!({"design": "d1", "pixels": 256})).is_ok());

    // And what the app has no place for isn't said to be there.
    let set = agent.said(
        "set_design",
        json!({"design": "d1", "hoop": {"width": 100, "height": 100}}),
    );
    assert_eq!(set["hoop"], json!({"width": 100.0, "height": 100.0}));
    let moved = agent.said(
        "transform_objects",
        json!({"design": "Rose", "ids": [id], "move": [5, 0]}),
    );
    assert_eq!(moved["objects"][0]["bounds"][0], -5.0);

    // The last change is taken back there, whoever made it.
    let back = agent.said("undo", json!({"design": "d1"}));
    assert_eq!(back["objects"][0]["bounds"][0], -10.0);

    let fails = |agent: &mut Agent, tool: &str, arguments: Value, why: &str| {
        let said = agent.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    };
    fails(
        &mut agent,
        "get_design",
        json!({"design": "Lily"}),
        "no design \"Lily\"",
    );
    fails(&mut agent, "new_design", json!({"name": " "}), "it's empty");
    fails(
        &mut agent,
        "set_design",
        json!({"design": "d1", "notes": "x"}),
        "no argument `notes`",
    );
    fails(
        &mut agent,
        "set_design",
        json!({"design": "d1", "name": "Rosa"}),
        "no argument `name`",
    );
    agent.said("new_design", json!({"name": "Rose"}));
    fails(&mut agent, "get_design", json!({"design": "Rose"}), "2 designs called");
    assert_eq!(agent.said("get_design", json!({"design": "d2"}))["name"], "Rose");
    assert!(agent.ask("tools/call", json!({"name": "export", "arguments": {}}))["error"].is_object());
}
