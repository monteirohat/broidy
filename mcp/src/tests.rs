//! The server as an agent meets it: messages in, answers out.

use crate::protocol::{LEGACY, MODERN, reply};
use crate::session::Session;
use broidy_engine::model::{Design, ObjectId};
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
const APART: [&str; 9] = [
    "new_design",
    "import_design",
    "list_fonts",
    "find_thread",
    "list_shapes",
    "list_machines",
    "new_swatch",
    "list_art_styles",
    "get_art_style",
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
fn the_preview_says_how_wide_its_thread_is_drawn() {
    // As wide as it lies on the cloth, as the person sees it in the
    // app: what shows between the rows is cloth they see too.
    let mut agent = Agent::new("preview-said");
    let tools = agent.ask("tools/list", json!({}));
    let preview = (tools["result"]["tools"].as_array().expect("the tools").iter())
        .find(|tool| tool["name"] == "preview")
        .expect("preview");
    let wide = format!("{} mm wide", broidy_engine::plan::THREAD_WIDTH);
    assert!(
        preview["description"]
            .as_str()
            .is_some_and(|said| said.contains(&wide) && said.contains("as the person sees it")),
        "{preview}"
    );
}

#[test]
fn where_a_design_is_heavy_with_thread_is_shown_and_said() {
    use resvg::tiny_skia::Pixmap;
    let mut agent = Agent::new("heavy");
    // A fill, and over a corner of it three more: that corner is heavy.
    let patch = agent.patch();
    let mut over = Vec::new();
    for _ in 0..3 {
        let piled = agent.said(
            "add_shape",
            json!({
                "shape": {"kind": "path", "d": "M 8 2 L 18 2 L 18 9 L 8 9 Z"},
                "stitch": {"kind": "fill"},
                "thread": "#c81e1e",
            }),
        );
        over.push(piled["objects"][0]["id"].clone());
    }
    agent.said("set_design", json!({"settings": {"remove_overlaps": false}}));

    let seen = agent.call("density_map", json!({"pixels": 400})).expect("a picture");
    assert_eq!(seen[0]["mimeType"], "image/png");
    let about: Value = serde_json::from_str(seen[1]["text"].as_str().expect("what it says")).expect("JSON");
    // It's measured a square millimetre at a time, at every quarter of
    // one; too dense from 20.
    assert_eq!(
        (about["square_mm"].as_f64(), about["too_dense_from"].as_f64()),
        (Some(0.25), Some(20.0))
    );
    assert_eq!(about["view"], json!([-50.0, -50.0, 50.0, 50.0]));
    // The heaviest place is where the fills are piled: one of those
    // over the patch has the most thread there, and it's too dense.
    let heaviest = &about["heaviest"];
    let (x, y) = (heaviest["at"][0].as_f64().unwrap(), heaviest["at"][1].as_f64().unwrap());
    assert!((7.0..=19.0).contains(&x) && (1.0..=10.0).contains(&y), "{heaviest}");
    assert!(heaviest["thread"].as_f64() > Some(15.0), "{heaviest}");
    assert_eq!(heaviest["too_dense"], json!(heaviest["thread"].as_f64() > Some(20.0)));
    assert!(
        over.contains(&heaviest["object"]) || heaviest["object"] == patch,
        "{heaviest}"
    );
    // Most of what's sewn is the patch alone, light; the pile is a
    // small part of it, heavier. The bands are the ramp's, from pale to
    // dark red, and between them all of what's sewn.
    let bands = about["bands"].as_array().expect("the bands");
    assert_eq!(bands.len(), 5);
    assert_eq!(
        (&bands[0]["from"], &bands[0]["to"], &bands[0]["color"]),
        (&json!(0.0), &json!(5.0), &json!("#fef0d9"))
    );
    assert_eq!(
        (&bands[4]["from"], &bands[4]["to"], &bands[4]["color"]),
        (&json!(20.0), &Value::Null, &json!("#b30000"))
    );
    let shares: Vec<f64> = bands.iter().map(|band| band["share"].as_f64().unwrap()).collect();
    assert!((shares.iter().sum::<f64>() - 1.0).abs() < 0.01, "{shares:?}");
    let light = shares[0] + shares[1];
    assert!(
        light > 0.6 && light < 1.0 && shares[2] + shares[3] + shares[4] > 0.02,
        "{shares:?}"
    );
    let sewn = about["sewn_mm2"].as_f64().unwrap();
    assert!((700.0..1000.0).contains(&sewn), "{sewn}");

    // The picture: bare cloth where nothing's sewn, a pale color over
    // the patch, a darker and redder one over the pile, and the dark
    // ring round the heaviest place.
    // (The picture's bytes, from the base64 they're sent as.)
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut png, mut bits, mut held) = (Vec::new(), 0u32, 0);
    for letter in seen[0]["data"].as_str().expect("the picture").bytes() {
        let Some(six) = letters.iter().position(|known| *known == letter) else {
            continue;
        };
        (bits, held) = (bits << 6 | six as u32, held + 6);
        if held >= 8 {
            held -= 8;
            png.push((bits >> held) as u8);
        }
    }
    let picture = Pixmap::decode_png(&png).expect("a PNG");
    assert_eq!((picture.width(), picture.height()), (400, 400));
    let at = |x: f64, y: f64| {
        let pixel = picture
            .pixel(((x + 50.0) * 4.0) as u32, ((y + 50.0) * 4.0) as u32)
            .unwrap();
        [pixel.red(), pixel.green(), pixel.blue()]
    };
    let (bare, pale, dark) = (at(-40.0, -40.0), at(-10.0, 0.0), at(13.0, 5.5));
    assert_eq!(bare, [244, 241, 234]);
    assert!(pale[0] > 230 && pale[1] > 170 && pale[1] > pale[2], "{pale:?}");
    assert!(dark[1] < pale[1] - 40 && dark[0] > dark[2] + 60, "{pale:?} {dark:?}");
    // (12 pixels across in a picture this size: a millimetre and a half
    // from its middle.)
    let ring = at(x + 1.5, y);
    assert!(ring.iter().all(|channel| *channel < 140), "{ring:?}");

    // A part of the cloth seen closer is another picture; and with
    // nothing sewn there's no heaviest place, and nothing in a band.
    let close = agent
        .call("density_map", json!({"around": [patch], "pixels": 256}))
        .expect("a closer one");
    assert_ne!(close[0]["data"], seen[0]["data"]);
    let mut bare = Agent::new("bare");
    bare.start("bare.svg", json!({}));
    let none = bare.call("density_map", json!({})).expect("a picture all the same");
    let about: Value = serde_json::from_str(none[1]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        (&about["heaviest"], about["sewn_mm2"].as_f64()),
        (&Value::Null, Some(0.0))
    );
    let refused = agent.call("density_map", json!({"pixels": 100000}));
    assert!(refused.is_err_and(|why| why.contains("`pixels`")));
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
        "border", "sashiko", "manual", "couching",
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

/// Yarn couched along lines: the kind with its two settings, said among
/// the kinds an agent is told of, and the machine stopped before each
/// line of yarn after the first and before what's sewn next.
#[test]
fn lines_are_couched_with_a_spacing_and_a_width_and_the_machine_stops_at_each() {
    let mut agent = Agent::new("couching");
    agent.start("couching.svg", json!({}));
    let added = agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "path", "d": "M -20 0 L 20 0 M -20 10 L 20 10"},
            "stitch": {"kind": "couching", "spacing": 4, "width": 2.5},
            "thread": "#1d4ed8",
        }),
    );
    let yarn = added["objects"][0]["id"].as_u64().expect("its id");
    assert_eq!(added["objects"][0]["kind"], "couching");
    assert_eq!(
        agent.said("get_object", json!({"id": yarn}))["stitch"],
        json!({"kind": "couching", "spacing": 4.0, "width": 2.5})
    );
    agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "path", "d": "M -20 20 L 20 20"},
            "stitch": {"kind": "run"},
            "thread": "#1d4ed8",
        }),
    );
    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["stops"], 2, "{checked}");
    assert_eq!(checked["thread_changes"], 0, "{checked}");

    // Only what's named changes, and a setting it hasn't is said with
    // the two it has.
    agent.said("update_object", json!({"id": yarn, "stitch": {"width": 3}}));
    assert_eq!(
        agent.said("get_object", json!({"id": yarn}))["stitch"],
        json!({"kind": "couching", "spacing": 4.0, "width": 3.0})
    );
    let why = agent
        .call("update_object", json!({"id": yarn, "stitch": {"length": 2}}))
        .expect_err("a couching has no length");
    assert!(
        why.contains("Its settings: spacing, width, fill, rows, center, corner, back, angle, guide."),
        "{why}"
    );

    // And an agent is told of it where the kinds are said.
    let tools = agent.ask("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .expect("tools")
        .clone();
    let add = tools
        .iter()
        .find(|tool| tool["name"] == "add_shape")
        .expect("add_shape");
    let said = add["inputSchema"]["properties"]["stitch"]["description"]
        .as_str()
        .expect("how a stitch is asked for");
    assert!(said.contains("\n- couching: "), "{said}");
    assert!(said.contains("1.5 to 6") && said.contains("0.8 to 4"), "{said}");
}

/// Yarn laid over a shape: round and round or back and forth, where
/// it begins and ends, its rows aimed as a fill's are, and what's too
/// small to hold any said.
#[test]
fn a_shape_is_filled_with_yarn_as_its_asked_and_whats_too_small_for_any_is_said() {
    let mut agent = Agent::new("yarn");
    agent.start("yarn.svg", json!({}));
    let square = agent.add(
        json!({"kind": "rect", "center": [0, 0], "width": 30, "height": 30}),
        json!({"kind": "couching"}),
    );
    let stitch = |agent: &mut Agent, id: u64| agent.said("get_object", json!({"id": id}))["stitch"].clone();
    let stitches = |agent: &mut Agent| {
        agent.said("check_design", json!({}))["stitches"]
            .as_u64()
            .expect("stitches")
    };
    let round = stitches(&mut agent);
    // Filled, as it comes: round and round from its outline in.
    agent.said("update_object", json!({"id": square, "stitch": {"fill": true}}));
    assert_eq!(stitch(&mut agent, square), json!({"kind": "couching", "fill": true}));
    let wound = stitches(&mut agent);
    assert!(wound > 3 * round, "{wound} {round}");
    // Back and forth from a corner, ending where it began, its rows at
    // an angle: each kept as it's given.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"rows": "zigzag", "corner": "top_right", "back": true, "angle": 30, "center": true}}),
    );
    assert_eq!(
        stitch(&mut agent, square),
        json!({
            "kind": "couching", "fill": true, "rows": "zigzag", "center": true, "corner": "top_right",
            "back": true, "angle": 30.0,
        })
    );
    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["stops"], 0, "{checked}");
    assert!(
        checked["stitches"].as_u64().is_some_and(|rows| rows > 3 * round),
        "{checked}"
    );
    agent
        .call("update_object", json!({"id": square, "stitch": {"rows": "rings"}}))
        .expect_err("rows are a spiral or a zigzag");
    agent
        .call("update_object", json!({"id": square, "stitch": {"corner": "middle"}}))
        .expect_err("a corner is one of the four");
    // Its rows are aimed as a fill's are: along a wave, straight again,
    // turned; round and round it has none to aim.
    agent.said("aim_fill", json!({"ids": [square], "rows": "wave"}));
    assert!(stitch(&mut agent, square)["guide"].is_string());
    agent.said("aim_fill", json!({"ids": [square], "rows": "straight"}));
    assert!(stitch(&mut agent, square).get("guide").is_none());
    agent.said("aim_fill", json!({"ids": [square], "angle": -20}));
    assert_eq!(stitch(&mut agent, square)["angle"], -20.0);
    agent.said("aim_fill", json!({"ids": [square], "along": "M -15 0 Q 0 -8 15 0"}));
    let aimed = stitch(&mut agent, square);
    assert!(
        aimed["guide"].as_str().is_some_and(|guide| guide.contains('Q')),
        "{aimed}"
    );
    // (Level, the way the line goes: an angle of none isn't written.)
    assert!(aimed.get("angle").is_none(), "{aimed}");
    agent.said("update_object", json!({"id": square, "stitch": {"rows": "spiral"}}));
    agent.refused("aim_fill", json!({"ids": [square], "angle": 10}), "None of them");

    // A speck beside it: nothing of it is sewn, and it's said why.
    let speck = agent.add(
        json!({"kind": "rect", "center": [30, 0], "width": 1, "height": 1}),
        json!({"kind": "couching", "fill": true}),
    );
    let checked = agent.said("check_design", json!({}));
    let told: Vec<&Value> = (checked["issues"].as_array().expect("issues").iter())
        .filter(|issue| issue["problem"] == "no_room_for_yarn")
        .collect();
    assert_eq!(told.len(), 1, "{checked}");
    assert_eq!(told[0]["object"], speck);
    assert_eq!(told[0]["severity"], "warning");
    assert!(
        told[0]["message"]
            .as_str()
            .is_some_and(|said| said.contains("too small"))
    );

    // And an agent is told of it where the kinds are said, and where
    // rows are aimed.
    let tools = agent.ask("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .expect("tools")
        .clone();
    let described = |name: &str| {
        let tool = tools.iter().find(|tool| tool["name"] == name).expect("the tool");
        (tool["inputSchema"]["properties"]["stitch"]["description"].as_str())
            .or(tool["description"].as_str())
            .expect("what it does")
            .to_string()
    };
    let said = described("add_shape");
    for word in [
        "fill (true:",
        "rows: spiral",
        "zigzag",
        "corner:",
        "back (true:",
        "center (true:",
    ] {
        assert!(said.contains(word), "{word}: {said}");
    }
    assert!(described("aim_fill").contains("yarn"));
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
fn what_was_taken_back_is_made_again_until_something_else_changes() {
    let mut agent = Agent::new("again");
    let patch = agent.patch();
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("patch.svg")).expect("the design's file");
    assert!(agent.call("redo", json!({})).is_err());
    agent.said("update_object", json!({"id": patch, "thread": "#00aa55"}));
    let changed = kept(&agent);
    agent.said("undo", json!({}));
    assert_ne!(kept(&agent), changed);
    let again = agent.said("redo", json!({}));
    assert_eq!(again["objects"][0]["thread"], "#00aa55");
    assert_eq!(kept(&agent), changed);
    assert!(agent.call("redo", json!({})).is_err());
    // And taken back again, like any change.
    agent.said("undo", json!({}));
    assert_eq!(agent.said("get_object", json!({"id": patch}))["thread"], "#c8102e");
    // Something else changed: what was taken back is gone.
    agent.said("update_object", json!({"id": patch, "name": "badge"}));
    let said = agent.call("redo", json!({})).expect_err("nothing to make again");
    assert!(said.contains("nothing to make again"), "{said}");
}

#[test]
fn a_design_is_made_for_a_machine_found_by_its_maker() {
    let mut agent = Agent::new("machines");
    let makers = agent.said("list_machines", json!({}));
    let makers = makers["brands"].as_array().expect("the makers");
    assert!(makers.len() > 3 && makers.iter().all(|maker| maker["machines"].as_u64() > Some(0)));
    let maker = makers[0]["brand"].as_str().expect("a maker");
    let theirs = agent.said("list_machines", json!({"brand": maker.to_uppercase()}));
    let theirs = theirs["machines"].as_array().expect("its machines");
    assert_eq!(Some(theirs.len() as u64), makers[0]["machines"].as_u64());
    assert!(
        theirs
            .iter()
            .all(|machine| machine["brand"] == maker && machine["name"].is_string() && machine["hoops"].is_array())
    );
    let id = theirs[0]["id"].as_str().expect("its id");

    agent.start("for.svg", json!({}));
    assert!(agent.said("get_design", json!({})).get("machine").is_none());
    assert_eq!(agent.said("set_design", json!({"machine": id}))["machine"], id);
    assert_eq!(agent.said("get_design", json!({}))["machine"], id);
    assert!(
        agent
            .said("set_design", json!({"machine": null}))
            .get("machine")
            .is_none()
    );
    let said = agent
        .call("set_design", json!({"machine": "no-such-machine"}))
        .expect_err("no such machine");
    assert!(said.contains("list_machines"), "{said}");
    let said = agent
        .call("list_machines", json!({"brand": "Nobody"}))
        .expect_err("no such maker");
    assert!(said.contains(maker), "{said}");

    // The machines the list came to have are said as any other: BAi
    // among the makers with its three, each with its hoops and the file
    // it reads, and Brother's Innov-is BP2100 among Brother's.
    let makers = agent.said("list_machines", json!({}));
    let makers = makers["brands"].as_array().expect("the makers");
    assert!(makers.contains(&json!({"brand": "BAi", "machines": 3})), "{makers:?}");
    assert!(said.contains("BAi"), "{said}");
    let bais = agent.said("list_machines", json!({"brand": "bai"}));
    assert_eq!(
        bais["machines"],
        json!([
            {"id": "bai-the-mirror", "brand": "BAi", "name": "BAi The Mirror (15-needle)", "file": "dst",
             "hoops": [{"width": 500.0, "height": 350.0}, {"width": 290.0, "height": 290.0}]},
            {"id": "bai-the-vision", "brand": "BAi", "name": "BAi The Vision (15-needle)", "file": "dst",
             "hoops": [{"width": 500.0, "height": 400.0}, {"width": 390.0, "height": 390.0},
                       {"width": 290.0, "height": 290.0}]},
            {"id": "bai-the-vision-2-head", "brand": "BAi", "name": "BAi The Vision 2-Head (15-needle)",
             "file": "dst",
             "hoops": [{"width": 500.0, "height": 400.0}, {"width": 390.0, "height": 390.0},
                       {"width": 290.0, "height": 290.0}]},
        ])
    );
    let brothers = agent.said("list_machines", json!({"brand": "Brother"}));
    let brothers = brothers["machines"].as_array().expect("Brother's");
    let bp2100 = (brothers.iter()).find(|machine| machine["id"] == "brother-bp2100");
    assert_eq!(
        bp2100,
        Some(&json!({
            "id": "brother-bp2100", "brand": "Brother", "name": "Brother Innov-is BP2100", "file": "pes",
            "hoops": [{"width": 180.0, "height": 300.0}, {"width": 130.0, "height": 180.0},
                      {"width": 100.0, "height": 100.0}, {"width": 60.0, "height": 20.0}],
        }))
    );
    // A design's made for one, in its usual hoop.
    let made = agent.said("set_design", json!({"machine": "bai-the-mirror"}));
    assert_eq!(made["machine"], "bai-the-mirror");
    assert_eq!(made["hoop"], json!({"width": 500.0, "height": 350.0}));
}

#[test]
fn what_goes_with_a_machines_file_is_written_by_its_ending() {
    let mut agent = Agent::new("beside");
    agent.start("bare.svg", json!({}));
    // Nothing to sew yet: only the design itself can be written.
    let empty = agent
        .call("export", json!({"path": agent.path("empty.pdf")}))
        .expect_err("nothing to sew");
    assert!(empty.contains("nothing in the design to sew"), "{empty}");
    agent.said("export", json!({"path": agent.path("empty.svg")}));
    agent.patch();
    let read = |agent: &Agent, file: &str| std::fs::read(agent.path(file)).expect("the file");
    let starts: [(&str, &[u8]); 4] = [
        ("patch.pdf", b"%PDF"),
        ("patch.png", b"\x89PNG"),
        ("patch.zip", b"PK"),
        ("copy.svg", b"<"),
    ];
    for (file, start) in starts {
        let written = agent.said("export", json!({"path": agent.path(file)}));
        assert_eq!(written["written"], json!([agent.path(file)]));
        assert!(read(&agent, file).starts_with(start), "{file}");
        if file == "patch.zip" {
            let holds = written["holds"].as_array().expect("what's in it");
            let ends = |ending: &str| {
                holds
                    .iter()
                    .any(|name| name.as_str().is_some_and(|name| name.ends_with(ending)))
            };
            assert!(
                ends(".pes") && ends(".dst") && ends(".pdf") && ends(".html"),
                "{written}"
            );
        }
    }
    // The copy is the design: another server reads the same from it.
    let mut other = Agent::new("beside-again");
    let (mut copy, mut design) = (
        other.said("get_design", json!({"design": agent.path("copy.svg")})),
        agent.said("get_design", json!({})),
    );
    (copy["design"], design["design"]) = (Value::Null, Value::Null);
    assert_eq!(copy, design);
    // The worksheet, as a page: with the chart and the paper that's asked for.
    agent.said(
        "export",
        json!({"path": agent.path("patch.html"), "chart": "madeira", "paper": "letter"}),
    );
    let page = String::from_utf8(read(&agent, "patch.html")).expect("a page");
    assert!(page.contains("<html") && page.contains("patch"), "{page}");
    // A picture as big as asked.
    agent.said("export", json!({"path": agent.path("small.png"), "pixels": 256}));
    assert!(read(&agent, "small.png").len() < read(&agent, "patch.png").len());

    let fails = |agent: &mut Agent, arguments: Value, why: &str| {
        let said = agent.call("export", arguments).expect_err("refused");
        assert!(said.contains(why), "{said}");
    };
    let to = agent.path("other.pdf");
    fails(&mut agent, json!({"path": to, "paper": "legal"}), "isn't a paper");
    fails(&mut agent, json!({"path": to, "pixels": 10}), "256 to 4096");
    fails(&mut agent, json!({"path": to, "chart": "nobodys"}), "chart");
    assert!(!std::path::Path::new(&to).exists());
}

#[test]
fn the_placement_template_is_written_as_a_pdf_of_one_page_with_what_its_asked_with() {
    use broidy_engine::geom::{Path, Rect, pt};
    use broidy_engine::io::template::Shape;
    use broidy_engine::io::{Paper, Template};
    use broidy_engine::model::{Color, FillStitch, Object, RunStitch, Stitch};
    let mut agent = Agent::new("template");
    let mut design = Design::new("Patch");
    design.add(Object::new(
        Path::circle(pt(0.0, 0.0), 20.0),
        Stitch::Fill(FillStitch::default()),
        Color::rgb(200, 16, 46),
    ));
    std::fs::write(agent.path("patch.svg"), broidy_engine::io::design_to_svg(&design)).expect("the design");
    agent.design = Some(agent.path("patch.svg"));
    let read = |agent: &Agent, file: &str| std::fs::read(agent.path(file)).expect("the file");
    // (The design as its file has it, which is what the server sews.)
    let (kept, _) = broidy_engine::io::design_from_svg(&read(&agent, "patch.svg"), "patch", &Default::default())
        .expect("the design read back");
    let mut plan = broidy_engine::plan::plan(&kept);
    // As it is at first: the contour 2 mm from the stitches, in color,
    // on A4; headed by the file's name, as the worksheet is.
    let written = agent.said("export", json!({"path": agent.path("place.pdf"), "template": {}}));
    plan.name = "place".into();
    let placed = read(&agent, "place.pdf");
    assert!(placed.starts_with(b"%PDF-1.4") && placed.ends_with(b"%%EOF\n"));
    assert!(String::from_utf8_lossy(&placed).contains("/Count 1"));
    assert!(String::from_utf8_lossy(&placed).contains("/MediaBox [0 0 595.28 841.89]"));
    assert!(
        placed == broidy_engine::io::template_pdf(&plan, &Template::default()).unwrap(),
        "not the engine's sheet of the design"
    );
    assert_eq!(written["written"], json!([agent.path("place.pdf")]));
    assert_eq!(written["template"]["page"], json!([210.0, 297.0]));
    assert_eq!(written["template"]["turned"], json!(false));
    assert_eq!(written["template"]["rulers"], json!(["top", "left"]));
    assert!(
        written["note"]
            .as_str()
            .is_some_and(|note| note.contains("actual size")),
        "{written}"
    );
    // With each of its choices, and the paper the worksheet is asked for with.
    agent.said(
        "export",
        json!({
            "path": agent.path("boxed.pdf"),
            "paper": "letter",
            "template": {"shape": "rectangle", "margin": 5, "color": false},
        }),
    );
    plan.name = "boxed".into();
    let asked = Template {
        shape: Shape::Rectangle,
        margin: 5.0,
        paper: Paper::Letter,
        color: false,
        ..Template::default()
    };
    let boxed = read(&agent, "boxed.pdf");
    assert!(String::from_utf8_lossy(&boxed).contains("/MediaBox [0 0 612 792]"));
    assert!(
        boxed == broidy_engine::io::template_pdf(&plan, &asked).unwrap(),
        "not the engine's sheet with what was asked"
    );
    // Without it, a pdf is the worksheet still.
    agent.said("export", json!({"path": agent.path("sheet.pdf")}));
    assert!(read(&agent, "sheet.pdf") != placed);
    // The tool says so where its files are listed.
    let tools = agent.ask("tools/list", json!({}));
    let export = (tools["result"]["tools"].as_array().expect("the tools").iter())
        .find(|tool| tool["name"] == "export")
        .expect("export");
    assert!(
        export["description"]
            .as_str()
            .is_some_and(|said| said.contains("placement template")),
        "{export}"
    );
    assert!(export["inputSchema"]["properties"]["template"].is_object(), "{export}");

    let fails = |agent: &mut Agent, arguments: Value, why: &str| {
        let said = agent.call("export", arguments).expect_err("refused");
        assert!(said.contains(why), "{said}");
    };
    let to = agent.path("other.pdf");
    fails(
        &mut agent,
        json!({"path": to, "template": {"shape": "star"}}),
        "isn't a shape",
    );
    fails(&mut agent, json!({"path": to, "template": {"margin": 50}}), "0 to 20");
    fails(&mut agent, json!({"path": to, "template": {"color": "yes"}}), "`color`");
    fails(&mut agent, json!({"path": to, "template": "contour"}), "`template`");
    let page = agent.path("other.html");
    fails(&mut agent, json!({"path": page, "template": {}}), "goes with a pdf");
    assert!(!std::path::Path::new(&to).exists() && !std::path::Path::new(&page).exists());
    // A design larger than the paper isn't made smaller: it's said.
    let mut large = Design::new("Large");
    large.add(Object::new(
        Path::rect(Rect::new(pt(0.0, 0.0), pt(250.0, 250.0))),
        Stitch::Run(RunStitch::default()),
        Color::BLACK,
    ));
    std::fs::write(agent.path("large.svg"), broidy_engine::io::design_to_svg(&large)).expect("the design");
    agent.design = Some(agent.path("large.svg"));
    fails(&mut agent, json!({"path": to, "template": {}}), "doesn't fit the page");
    // Nor at any margin on either paper: it's said, with how many pages
    // it takes and how to ask for them (since 0.3.16; nothing to ask for
    // before).
    let said = agent
        .call("export", json!({"path": to, "template": {}}))
        .expect_err("refused");
    assert!(
        said.contains("It's larger than a4 and letter paper at any margin"),
        "{said}"
    );
    assert!(said.contains("ask again with `template`'s `pages`"), "{said}");
    assert!(!std::path::Path::new(&to).exists());
}

#[test]
fn a_placement_template_larger_than_either_paper_is_written_on_several_pages_when_asked() {
    use broidy_engine::geom::{Path, Rect, pt};
    use broidy_engine::io::Template;
    use broidy_engine::io::template::Pages;
    use broidy_engine::model::{Color, Object, RunStitch, Stitch};
    let mut agent = Agent::new("template-pages");
    let boxed = |agent: &mut Agent, name: &str, wide: f64, tall: f64| {
        let mut design = Design::new(name);
        design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(wide, tall))),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        let file = agent.path(&format!("{name}.svg"));
        std::fs::write(&file, broidy_engine::io::design_to_svg(&design)).expect("the design");
        agent.design = Some(file.clone());
        // (The design as its file has it, which is what the server sews.)
        let read = std::fs::read(&file).expect("the file");
        let (kept, _) = broidy_engine::io::design_from_svg(&read, name, &Default::default()).expect("read back");
        broidy_engine::plan::plan(&kept)
    };
    let to = agent.path("placed.pdf");
    let several = Template {
        pages: Pages::Several,
        ..Template::default()
    };
    // Larger than either paper at any margin, on one page: refused, with
    // how many pages of the paper it takes and how to ask for them.
    let mut plan = boxed(&mut agent, "huge", 300.0, 300.0);
    let said = agent
        .call("export", json!({"path": to, "template": {}}))
        .expect_err("refused");
    assert!(
        said.contains(
            "It's larger than a4 and letter paper at any margin: it takes 4 pages of a4, to cut and tape together; ask again with `template`'s `pages` at \"several\"."
        ),
        "{said}"
    );
    assert!(!std::path::Path::new(&to).exists());
    // Asked so, they're written, the engine's pages of it, and said.
    let written = agent.said("export", json!({"path": to, "template": {"pages": "several"}}));
    plan.name = "placed".into();
    let file = std::fs::read(&to).expect("written");
    assert!(
        file == broidy_engine::io::template_pdf(&plan, &several).unwrap(),
        "not the engine's pages"
    );
    assert!(String::from_utf8_lossy(&file).contains("/Count 4"));
    let placed = &written["template"];
    assert_eq!(placed["pages"], json!(4), "{written}");
    assert_eq!((placed["across"].clone(), placed["down"].clone()), (json!(2), json!(2)));
    assert_eq!(placed["page"], json!([210.0, 297.0]));
    assert_eq!(placed["turned"], json!(false));
    assert_eq!(placed["printed"], json!(["A1", "A2", "B1", "B2"]));
    assert_eq!(placed["left_out"], json!([]));
    let note = written["note"].as_str().expect("a note");
    assert!(
        note.contains("4 pages") && note.contains("tape") && note.contains("actual size"),
        "{note}"
    );
    std::fs::remove_file(&to).expect("taken away");
    // Several asked for a design that fits one page: one page, as it was.
    let mut plan = boxed(&mut agent, "small", 100.0, 100.0);
    let written = agent.said("export", json!({"path": to, "template": {"pages": "several"}}));
    plan.name = "placed".into();
    assert!(
        std::fs::read(&to).expect("written") == broidy_engine::io::template_pdf(&plan, &Template::default()).unwrap()
    );
    assert!(written["template"].get("pages").is_none(), "{written}");
    // Larger than a hundred pages: refused either way, with nothing to
    // ask for.
    boxed(&mut agent, "wall", 3000.0, 3000.0);
    for pages in ["one", "several"] {
        let said = agent
            .call(
                "export",
                json!({"path": agent.path("wall.pdf"), "template": {"pages": pages}}),
            )
            .expect_err("refused");
        assert!(said.contains("more than 100 pages"), "{said}");
        assert!(!said.contains("ask again"), "{said}");
    }
    // What isn't a choice is said.
    let said = agent
        .call("export", json!({"path": to, "template": {"pages": "many"}}))
        .expect_err("refused");
    assert!(said.contains("`pages`") && said.contains("one, several"), "{said}");
    // The tool says so.
    let tools = agent.ask("tools/list", json!({}));
    let export = (tools["result"]["tools"].as_array().expect("the tools").iter())
        .find(|tool| tool["name"] == "export")
        .expect("export");
    assert!(
        export["inputSchema"]["properties"]["template"]["properties"]["pages"].is_object(),
        "{export}"
    );
    assert!(
        (export["description"].as_str()).is_some_and(|said| said.contains("several pages")),
        "{export}"
    );
}

#[test]
fn a_placement_template_that_doesnt_fit_says_what_would() {
    use broidy_engine::geom::{Path, Rect, pt};
    use broidy_engine::model::{Color, Object, RunStitch, Stitch};
    let mut agent = Agent::new("template-instead");
    let boxed = |agent: &mut Agent, name: &str, wide: f64, tall: f64| {
        let mut design = Design::new(name);
        design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(wide, tall))),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        let file = agent.path(&format!("{name}.svg"));
        std::fs::write(&file, broidy_engine::io::design_to_svg(&design)).expect("the design");
        agent.design = Some(file);
    };
    let to = agent.path("placed.pdf");
    let refused = |agent: &mut Agent, arguments: Value| agent.call("export", arguments).expect_err("refused");
    // A narrower margin on the paper asked for: the widest that fits, in
    // the window's steps of half a millimetre, and how to ask for it.
    boxed(&mut agent, "tall", 157.4, 200.0);
    let said = refused(&mut agent, json!({"path": to, "template": {"margin": 15}}));
    assert!(said.contains("doesn't fit the page"), "{said}");
    assert!(said.contains("It fits with a margin of 11 mm"), "{said}");
    assert!(said.contains("ask again with `template`'s `margin` at 11."), "{said}");
    assert!(!std::path::Path::new(&to).exists());
    // Asked so, it's written.
    agent.said("export", json!({"path": to, "template": {"margin": 11}}));
    assert!(std::fs::read(&to).expect("written").starts_with(b"%PDF-1.4"));
    std::fs::remove_file(&to).expect("taken away");
    // The other paper, at the margin asked for.
    boxed(&mut agent, "wide", 181.0, 165.0);
    let said = refused(&mut agent, json!({"path": to, "template": {}}));
    assert!(
        said.contains("It fits on letter paper: ask again with `paper` at \"letter\"."),
        "{said}"
    );
    agent.said("export", json!({"path": to, "paper": "letter", "template": {}}));
    std::fs::remove_file(&to).expect("written, and taken away");
    // The other paper with a narrower margin.
    boxed(&mut agent, "broad", 184.0, 165.0);
    let said = refused(&mut agent, json!({"path": to, "paper": "a4", "template": {}}));
    assert!(
        said.contains(
            "It fits on letter paper with a margin of 1 mm: ask again with `paper` at \"letter\" and `template`'s `margin` at 1."
        ),
        "{said}"
    );
    agent.said(
        "export",
        json!({"path": to, "paper": "letter", "template": {"margin": 1}}),
    );
    assert!(std::fs::read(&to).expect("written").starts_with(b"%PDF-1.4"));
}

#[test]
fn a_machines_file_the_design_doesnt_fit_isnt_written_and_its_said_why() {
    use broidy_engine::geom::{Path, pt};
    use broidy_engine::model::{Color, Object, RunStitch, Stitch};
    // 260 threads, one after another: more than a Brother file or a
    // VP3 lists.
    let mut agent = Agent::new("many");
    let mut design = Design::new("Many");
    for k in 0..260 {
        let (x, y) = ((k % 20) as f64 * 3.0 - 30.0, (k / 20) as f64 * 6.0 - 40.0);
        design.add(Object::new(
            Path::line(pt(x, y), pt(x, y + 4.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb((k % 256) as u8, (k / 256) as u8 * 200, 60),
        ));
    }
    std::fs::write(agent.path("many.svg"), broidy_engine::io::design_to_svg(&design)).expect("the design");
    agent.design = Some(agent.path("many.svg"));
    for (file, most) in [("many.pes", 256), ("many.pec", 256), ("many.vp3", 255)] {
        let why = agent
            .call("export", json!({"path": agent.path(file)}))
            .expect_err("more threads than it lists");
        assert!(
            why.contains("can't hold this design")
                && why.contains("260 threads")
                && why.contains(&format!("{most} at most")),
            "{why}"
        );
        assert!(!std::path::Path::new(&agent.path(file)).exists(), "{file}");
    }
    // A file that holds them all is written; and the archive has it,
    // and none of the three.
    agent.said("export", json!({"path": agent.path("many.dst")}));
    let written = agent.said("export", json!({"path": agent.path("many.zip")}));
    let holds: Vec<&str> = (written["holds"].as_array().expect("what's in it").iter())
        .filter_map(|name| name.as_str())
        .collect();
    let ends = |ending: &str| holds.iter().any(|name| name.ends_with(ending));
    assert!(
        ends(".dst") && ends(".jef") && ends(".exp") && ends(".pdf"),
        "{written}"
    );
    assert!(!ends(".pes") && !ends(".pec") && !ends(".vp3"), "{written}");
}

#[test]
fn a_design_is_written_in_several_sizes_as_one_archive() {
    let mut agent = Agent::new("sizes");
    agent.patch();
    let drawn = agent.said("get_design", json!({}));
    let asked = json!({"path": agent.path("patch-sizes.zip"), "hoops": [[100, 100], [130, 180]]});
    let written = agent.said("export", asked);
    // What each size came to: as large as its hoop takes, the patch
    // (wider than tall) across the taller one, with what's wrong at
    // that size.
    let sizes = written["sizes"].as_array().expect("the sizes");
    assert_eq!(sizes.len(), 2, "{written}");
    assert_eq!(sizes[0]["hoop"], json!([100.0, 100.0]));
    assert_eq!(sizes[0]["folder"], "4x4_100x100mm");
    assert_eq!(
        (&sizes[0]["across"], &sizes[1]["across"]),
        (&json!(false), &json!(true))
    );
    let wide = |size: &Value| size["size"][0].as_f64().unwrap();
    assert!(wide(&sizes[0]) > 95.0 && wide(&sizes[0]) <= 96.01, "{written}");
    assert!(wide(&sizes[1]) > 175.0 && wide(&sizes[1]) <= 176.01, "{written}");
    assert!(sizes[1]["stitches"].as_u64() > sizes[0]["stitches"].as_u64());
    assert!(sizes.iter().all(|size| size["issues"].is_array()));
    // The archive: a note, and each size's files in its folder.
    let archive = std::fs::read(agent.path("patch-sizes.zip")).expect("the archive");
    let files = broidy_engine::io::zip::unzip(&archive).expect("a zip");
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names[0], "README.txt");
    for name in [
        "4x4_100x100mm/patch-sizes-4x4.pes",
        "4x4_100x100mm/patch-sizes-4x4.png",
        "5x7_130x180mm/patch-sizes-5x7.dst",
        "5x7_130x180mm/patch-sizes-5x7-worksheet.pdf",
    ] {
        assert!(names.contains(&name), "{names:?}");
    }
    assert_eq!(written["holds"].as_array().map(Vec::len), Some(names.len()));
    // The design itself is as it was.
    assert_eq!(agent.said("get_design", json!({})), drawn);
    // Hoops go with an archive, and are sizes a design can be sewn in.
    agent.refused(
        "export",
        json!({"path": agent.path("patch.pes"), "hoops": [[100, 100]], "replace": true}),
        "`hoops` goes with a zip",
    );
    agent.refused(
        "export",
        json!({"path": agent.path("small.zip"), "hoops": [[100, 3]]}),
        "`hoops`",
    );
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

/// A lone upright stroke, or a hyphen, in a font of single lines: a
/// letter with no width or no height, words to an agent like any others,
/// sewn along its stroke, moved, turned, resized, shown, checked, and
/// written for the machine and as the design.
#[test]
fn a_lone_upright_stroke_or_hyphen_in_a_font_of_single_lines_is_words_like_any_other() {
    let mut agent = Agent::new("lone-stroke");
    agent.start("lone.svg", json!({}));
    let size = |bounds: &Value| {
        let side = |i: usize| bounds[i].as_f64().expect("a number");
        assert!((0..4).all(|i| side(i).is_finite()), "{bounds}");
        (side(2) - side(0), side(3) - side(1))
    };
    let mut ids = Vec::new();
    for (words, font, at, upright) in [
        ("I", "Hershey Sans", [-30, 0], true),
        ("-", "Hershey Sans", [-15, 0], false),
        ("|", "EMS Tech", [0, 0], true),
        ("_", "Relief SingleLine", [15, 0], false),
        ("I\nI", "Hershey Sans", [30, 0], true),
    ] {
        let added = agent.said(
            "add_text",
            json!({"text": words, "size": 10, "font": font, "at": at, "thread": "#c8102e"}),
        );
        let id = added["objects"][0]["id"].clone();
        let object = agent.said("get_object", json!({"id": id}));
        assert_eq!(object["stitch"], json!({"kind": "run", "joined": true}), "{words}");
        assert_eq!(added["objects"][0]["text"]["text"], words);
        assert!(object["stitch_count"].as_u64() > Some(3), "{words}: {object}");
        let (wide, tall) = size(&object["bounds"]);
        let (long, thin) = if upright { (tall, wide) } else { (wide, tall) };
        assert!(long > 2.0 && thin < 0.5 * long, "{words}: {wide} × {tall}");
        // Shown close, alone.
        let close = agent
            .call("preview", json!({"around": [id], "pixels": 256}))
            .expect("a picture");
        assert_eq!(close[0]["mimeType"], "image/png");
        // Twice as large, from its words' size: as long again.
        let larger = agent.said("update_object", json!({"id": id, "text": {"size": 20}}));
        let (wider, taller) = size(&larger["objects"][0]["bounds"]);
        let longer = if upright { taller } else { wider };
        assert!((longer - 2.0 * long).abs() < 0.5, "{words}: {long} to {longer}");
        // Moved, turned a quarter and made half as large, as anything is.
        let turned = agent.said(
            "transform_objects",
            json!({"ids": [id], "move": [0, 10], "rotate": 90, "scale": 0.5}),
        );
        let (wide, tall) = size(&turned["objects"][0]["bounds"]);
        let (now, across) = if upright { (wide, tall) } else { (tall, wide) };
        assert!(
            (now - long).abs() < 0.5 && across < 0.5 * now,
            "{words}: {wide} × {tall}"
        );
        let object = agent.said("get_object", json!({"id": id}));
        assert!(object["stitch_count"].as_u64() > Some(3), "{words}: {object}");
        ids.push(id);
    }
    // Sewn and checked as any design is; nothing of theirs found wrong.
    let design = agent.said("get_design", json!({}));
    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["stitches"], design["stitches"]);
    let issues = checked["issues"].as_array().expect("its issues");
    assert!(issues.iter().all(|issue| issue["severity"] != "error"), "{checked}");
    let picture = agent.call("preview", json!({"pixels": 300})).expect("a picture");
    assert_eq!(picture[0]["mimeType"], "image/png");
    let written = agent.said("export", json!({"path": agent.path("lone.dst")}));
    assert_eq!(written["stitches"], design["stitches"]);
    // The SVG is the design: to another server, it's all there. (Where
    // they've been turned, their outlines are kept to a ten-thousandth
    // of a millimetre, and a hundredth may round the other way.)
    let mut other = Agent::new("lone-stroke-again");
    let mut again = other.said("get_design", json!({"design": agent.path("lone.svg")}));
    let (mut was, mut now) = (design.clone(), Vec::new());
    for (object, kept) in (was["objects"].as_array_mut().expect("its objects").iter_mut())
        .zip(again["objects"].as_array_mut().expect("its objects"))
    {
        let near = (0..4).all(|i| {
            let (a, b) = (object["bounds"][i].as_f64(), kept["bounds"][i].as_f64());
            a.zip(b).is_some_and(|(a, b)| (a - b).abs() < 0.011)
        });
        now.push(near);
        object["bounds"] = Value::Null;
        kept["bounds"] = Value::Null;
    }
    assert_eq!(again, was);
    assert!(now.len() == ids.len() && now.iter().all(|near| *near), "{now:?}");

    // A drawing with words in a font of single lines, filled as a drawing
    // program fills words, a lone stroke among them: a design of each
    // stroke sewn along it, in the drawing's thread, nothing left out.
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="40mm" viewBox="0 0 60 40">
        <text x="10" y="30" font-family="Hershey Sans" font-size="12" fill="#336699">I</text>
        <text x="30" y="30" font-family="Hershey Sans" font-size="12" fill="#c8102e">-</text>
    </svg>"##;
    let (drawn, sewn) = (agent.path("strokes.svg"), agent.path("strokes-sewn.svg"));
    std::fs::write(&drawn, drawing).expect("the drawing");
    let made = agent.said("import_design", json!({"from": drawn, "design": sewn}));
    assert!(made["left_out"].as_array().is_none_or(Vec::is_empty), "{made}");
    let objects = made["objects"].as_array().expect("its objects");
    let threads: Vec<&Value> = objects.iter().map(|object| &object["thread"]).collect();
    assert_eq!(threads, ["#336699", "#c8102e"], "{made}");
    for object in objects {
        assert_eq!(object["kind"], "run", "{made}");
        assert!(object["stitches"].as_u64() > Some(3), "{made}");
    }
}

#[test]
fn joins_set_on_lettering_stay_with_their_letters_as_its_words_change() {
    let mut agent = Agent::new("words-joins");
    agent.start("words.svg", json!({}));
    let added = agent.said(
        "add_text",
        json!({"text": "Hi", "size": 20, "at": [0, 0], "align": "start", "thread": "#000000",
               "stitch": {"kind": "satin", "column": "auto"}}),
    );
    let id = added["objects"][0]["id"].clone();
    let bounds = added["objects"][0]["bounds"].clone();
    let [left, top, right, foot] = [0, 1, 2, 3].map(|k| bounds[k].as_f64().unwrap());
    // Across the H's first stem, low down: from outside it, to its
    // inside, each end taken to the outline.
    let (y, width) = (top + 0.85 * (foot - top), right - left);
    let across = format!("M {} {y} L {} {y}", left - 0.5, left + 0.12 * width);
    agent.said("update_object", json!({"id": id, "stitch": {"joins": [across]}}));
    let joins = |agent: &mut Agent| {
        let object = agent.said("get_object", json!({"id": id}));
        object["stitch"]["joins"].as_array().map_or(0, Vec::len)
    };
    assert_eq!(joins(&mut agent), 1);
    // Words after it: the H is where it was, and keeps its join.
    agent.said("update_object", json!({"id": id, "text": {"text": "Hip"}}));
    assert_eq!(joins(&mut agent), 1);
    // Another letter in its place: let go.
    agent.said("update_object", json!({"id": id, "text": {"text": "Lip"}}));
    assert_eq!(joins(&mut agent), 0);
}

#[test]
fn a_polygons_sides_and_a_stars_points_are_set_after_theyre_drawn() {
    let mut agent = Agent::new("sides-points");
    agent.start("shapes.svg", json!({}));
    let near = |said: &Value, want: f64| said.as_f64().is_some_and(|v| (v - want).abs() < 0.01);
    let fill = json!({"kind": "fill"});
    let added = agent.said(
        "add_shape",
        json!({"shape": {"kind": "regular_polygon", "center": [-20, 0], "radius": 10, "sides": 6},
               "stitch": fill, "thread": "#000000"}),
    );
    let polygon = added["objects"][0]["id"].clone();
    let added = agent.said(
        "add_shape",
        json!({"shape": {"kind": "star", "center": [20, 0], "outer": 12, "inner": 5, "points": 5},
               "stitch": fill, "thread": "#000000"}),
    );
    let star = added["objects"][0]["id"].clone();
    let regular = |agent: &mut Agent, id: &Value| agent.said("get_object", json!({"id": id}))["regular"].clone();

    // Each says what it is.
    let said = regular(&mut agent, &polygon);
    assert!(said["sides"] == 6 && near(&said["radius"], 10.0), "{said}");
    let said = regular(&mut agent, &star);
    assert!(
        said["points"] == 5 && near(&said["outer"], 12.0) && near(&said["inner"], 5.0),
        "{said}"
    );
    // Set again: the polygon with eight sides, the star with seven
    // points and its notches further out, each as large as it was.
    agent.said("update_object", json!({"id": polygon, "sides": 8}));
    let said = regular(&mut agent, &polygon);
    assert!(said["sides"] == 8 && near(&said["radius"], 10.0), "{said}");
    agent.said("update_object", json!({"id": star, "points": 7, "inner": 6}));
    let said = regular(&mut agent, &star);
    assert!(
        said["points"] == 7 && near(&said["outer"], 12.0) && near(&said["inner"], 6.0),
        "{said}"
    );

    // What isn't asked of the one it's asked of is said, and nothing
    // changes: a star's points of a polygon, sides of a star, too few
    // or too many, notches past the points, either of a rectangle.
    let rect = agent.said(
        "add_shape",
        json!({"shape": {"kind": "rect", "width": 10, "height": 6}, "stitch": fill, "thread": "#000000"}),
    )["objects"][0]["id"]
        .clone();
    for (id, asked) in [
        (&polygon, json!({"sides": 5, "points": 5})),
        (&star, json!({"sides": 5, "inner": 4})),
        (&polygon, json!({"sides": 2})),
        (&star, json!({"points": 31})),
        (&star, json!({"inner": 13})),
        (&rect, json!({"sides": 5})),
    ] {
        let mut arguments = asked.clone();
        arguments["id"] = id.clone();
        assert!(agent.call("update_object", arguments).is_err(), "{asked}");
    }
    assert!(agent.said("get_object", json!({"id": rect})).get("regular").is_none());
    assert_eq!(regular(&mut agent, &polygon)["sides"], 8);
    assert_eq!(regular(&mut agent, &star)["points"], 7);
}

#[test]
fn a_polygon_is_made_a_star_and_a_star_a_polygon_by_an_agent() {
    let mut agent = Agent::new("polygon-star");
    agent.start("shapes.svg", json!({}));
    let near = |said: &Value, want: f64| said.as_f64().is_some_and(|v| (v - want).abs() < 0.01);
    let added = agent.said(
        "add_shape",
        json!({"shape": {"kind": "regular_polygon", "center": [0, 0], "radius": 10, "sides": 6},
               "stitch": {"kind": "fill"}, "thread": "#000000"}),
    );
    let id = added["objects"][0]["id"].clone();
    let regular = |agent: &mut Agent| agent.said("get_object", json!({"id": id}))["regular"].clone();

    // A polygon given points is a star of them, as large: its notches
    // half way out, or as far out as it's asked.
    agent.said("update_object", json!({"id": id, "points": 6}));
    let said = regular(&mut agent);
    assert!(
        said["points"] == 6 && near(&said["outer"], 10.0) && near(&said["inner"], 5.0),
        "{said}"
    );
    // A star given sides, a polygon of them, as large.
    agent.said("update_object", json!({"id": id, "sides": 5}));
    let said = regular(&mut agent);
    assert!(said["sides"] == 5 && near(&said["radius"], 10.0), "{said}");
    assert!(said.get("points").is_none(), "{said}");
    // Its notches alone asked of a polygon: a star of as many points as
    // it has sides.
    agent.said("update_object", json!({"id": id, "inner": 3}));
    let said = regular(&mut agent);
    assert!(
        said["points"] == 5 && near(&said["outer"], 10.0) && near(&said["inner"], 3.0),
        "{said}"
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
    fails(&mut agent, "export", json!({"path": txt}), "which file to write");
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
fn a_zeng_hsing_machines_file_is_made_a_design_of_its_stitches_in_its_threads() {
    // A ZHS as the engine reads one: where its stitches start and where
    // its threads are listed said 15 bytes in; the threads (how many,
    // each one's red, green and blue, then the words naming them); and
    // three bytes a record, what it is and its move (y up) woven through
    // the other two, x's even bits in the first, y's in the second.
    let mut zhs = vec![0u8; 0x20];
    zhs.extend([2, 0xC8, 0x10, 0x2E, 0x2B, 0x6C, 0xC4, 0, 0]);
    let records = [
        (0x01, -50, 0),
        (0x02, 0, 0),
        (0x02, 50, 0),
        (0x02, 50, 0),
        (0x04, 1, 0),
        (0x01, -50, -40),
        (0x02, 0, 0),
        (0x02, 0, 40),
        (0x80, 0, 0),
    ];
    let stitches = zhs.len() as u32;
    for (kind, dx, dy) in records {
        let (x, y) = (dx as i8 as u8, dy as i8 as u8);
        zhs.extend([kind, x & 0x55 | y & 0xAA, y & 0x55 | x & 0xAA]);
    }
    zhs[0x0F..0x13].copy_from_slice(&stitches.to_le_bytes());
    zhs[0x13..0x17].copy_from_slice(&0x20u32.to_le_bytes());
    let mut agent = Agent::new("zhs");
    let from = agent.path("badge.zhs");
    std::fs::write(&from, &zhs).expect("the machine's file");
    let made = agent.said(
        "import_design",
        json!({"from": from, "design": agent.path("badge.svg")}),
    );
    assert_eq!(made["threads"], json!(["#c8102e", "#2b6cc4"]), "{made}");
    assert_eq!(made["objects"].as_array().map(Vec::len), Some(2), "{made}");
    assert_eq!(made["objects"][0]["kind"], "manual");
    assert_eq!(made["name"], "badge");
    assert_eq!(std::fs::read(&from).expect("the machine's file"), zhs);
    // One cut short in its end is made a design of every stitch it has,
    // and that it ends early is said.
    let torn = agent.path("torn.zhs");
    std::fs::write(&torn, &zhs[..zhs.len() - 2]).expect("the machine's file");
    let made = agent.said("import_design", json!({"from": torn, "design": agent.path("torn.svg")}));
    assert_eq!(made["objects"].as_array().map(Vec::len), Some(2), "{made}");
    assert_eq!(
        made["left_out"],
        json!(["The file ends early: stitches may be missing."])
    );
    // One cut short before anything can be placed can't be read: it's
    // said to be, and what a design is made of, every machine's file it's
    // made of, a ZHS among them.
    let torn = agent.path("torn-early.zhs");
    std::fs::write(&torn, &zhs[..0x20]).expect("the machine's file");
    let why = agent
        .call(
            "import_design",
            json!({"from": torn, "design": agent.path("torn-early.svg")}),
        )
        .expect_err("it can't be read");
    assert!(why.contains("cut short"), "{why}");
    assert!(why.ends_with("dst, exp, pes, pec, jef, vp3, pen, cse, zhs."), "{why}");
}

#[test]
fn a_machines_file_cut_short_is_made_a_design_of_what_it_has_and_that_is_said() {
    // A design's stitches, as a DST, its last stitches and its end gone:
    // a download that stopped part way.
    let mut agent = Agent::new("cut-short");
    agent.patch();
    agent.said("export", json!({"path": agent.path("leaf.dst")}));
    let whole = std::fs::read(agent.path("leaf.dst")).expect("the machine's file");
    let from = agent.path("cut.dst");
    std::fs::write(&from, &whole[..whole.len() - 30]).expect("the machine's file");
    let mut other = Agent::new("cut-short-made");
    let all = other.said(
        "import_design",
        json!({"from": agent.path("leaf.dst"), "design": other.path("whole.svg")}),
    );
    assert!(all.get("left_out").is_none(), "{all}");
    let made = other.said("import_design", json!({"from": from, "design": other.path("cut.svg")}));
    assert_eq!(
        made["left_out"],
        json!(["The file ends early: stitches may be missing."]),
        "{made}"
    );
    let (has, had) = (made["stitches"].as_u64(), all["stitches"].as_u64());
    assert!(has > Some(0) && has < had, "{has:?} of {had:?}");
    // The file it's made from is left as it is.
    assert_eq!(
        std::fs::read(&from).expect("the machine's file"),
        whole[..whole.len() - 30]
    );
}

#[test]
fn a_vp3_of_several_designs_is_made_a_design_with_each_a_group_of_its_own() {
    // A patch exported as a VP3, and a file of it twice, the second 60 mm
    // right of the first, as the software of a machine that sews several
    // designs from one file writes it (export writes one): the second
    // design's block after the first's, the file saying it has two.
    let mut agent = Agent::new("vp3-designs");
    agent.patch();
    agent.said("export", json!({"path": agent.path("patch.vp3")}));
    let one = std::fs::read(agent.path("patch.vp3")).expect("the machine's file");
    // A design's block starts 98 bytes in, and runs to the end; its
    // middle, in thousandths of a millimetre, is said 7 bytes into it.
    assert_eq!(one[98..101], [0, 3, 0]);
    let mut second = one[98..].to_vec();
    let x = i32::from_be_bytes(second[7..11].try_into().expect("four bytes")) + 60_000;
    second[7..11].copy_from_slice(&x.to_be_bytes());
    let mut two = one.clone();
    two.extend(second);
    // The file's own block, from 71 bytes in, runs to its end; how many
    // designs it has is said 97 bytes in.
    let length = (two.len() - 71) as u32;
    two[67..71].copy_from_slice(&length.to_be_bytes());
    two[97] = 2;
    std::fs::write(agent.path("pair.vp3"), &two).expect("the machine's file");

    // Made a design by another agent: both designs, each a group of its
    // own by its number in the file, every object in one; nothing's
    // said, and the file is left as it is.
    let mut other = Agent::new("vp3-designs-made");
    let alone = other.said(
        "import_design",
        json!({"from": agent.path("patch.vp3"), "design": other.path("alone.svg")}),
    );
    assert!(alone.get("groups").is_none(), "{alone}");
    let made = other.said(
        "import_design",
        json!({"from": agent.path("pair.vp3"), "design": other.path("pair.svg")}),
    );
    assert!(made.get("left_out").is_none(), "{made}");
    assert_eq!(
        made["stitches"].as_u64(),
        alone["stitches"].as_u64().map(|stitches| 2 * stitches),
        "{made}"
    );
    let groups = made["groups"].as_array().cloned().unwrap_or_default();
    let names: Vec<&str> = groups.iter().filter_map(|group| group["name"].as_str()).collect();
    assert_eq!(names, ["Design 1", "Design 2"], "{made}");
    let each = alone["objects"].as_array().map(Vec::len);
    for group in &groups {
        assert_eq!(group["objects"].as_array().map(Vec::len), each, "{made}");
    }
    let objects = made["objects"].as_array().cloned().unwrap_or_default();
    assert!(objects.iter().all(|object| object["group"].is_u64()), "{made}");
    assert_eq!(std::fs::read(agent.path("pair.vp3")).expect("the machine's file"), two);
}

#[test]
fn an_exp_is_made_a_design_in_the_threads_of_the_list_beside_it() {
    // An EXP names no threads: export writes them in the .inf of its
    // name beside it, a plain color and a chart's spool.
    let mut agent = Agent::new("exp-inf");
    agent.patch();
    let added = agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "rect", "width": 30, "height": 10, "center": [0, 25]},
            "stitch": {"kind": "fill"},
            "thread": {"chart": "madeira", "near": "#2b6cc4"},
        }),
    );
    let (color, spool) = (&added["objects"][0]["thread"], &added["objects"][0]["spool"]);
    assert!(spool.is_string(), "{added}");
    let own = json!(["#c8102e", color]);
    let written = agent.said("export", json!({"path": agent.path("leaf.exp")}));
    assert_eq!(
        written["written"],
        json!([agent.path("leaf.exp"), agent.path("leaf.inf")])
    );
    let (exp, list) = (
        std::fs::read(agent.path("leaf.exp")).expect("the machine's file"),
        std::fs::read(agent.path("leaf.inf")).expect("its thread list"),
    );
    // Each thread of a design made of a machine's file, with the spool
    // it is where it's one, once.
    let threads = |made: &Value| {
        let mut threads: Vec<(Value, Value)> = Vec::new();
        for object in made["objects"].as_array().into_iter().flatten() {
            let thread = (object["thread"].clone(), object["spool"].clone());
            if !threads.contains(&thread) {
                threads.push(thread);
            }
        }
        threads
    };
    let sewn = vec![(json!("#c8102e"), Value::Null), (color.clone(), spool.clone())];

    // Made a design again, by another agent: in those threads, each the
    // spool it was, as the app opens it; nothing's said, and the files
    // are left as they are.
    let mut other = Agent::new("exp-inf-made");
    let made = other.said(
        "import_design",
        json!({"from": agent.path("leaf.exp"), "design": other.path("leaf.svg")}),
    );
    assert_eq!(made["threads"], own, "{made}");
    assert_eq!(threads(&made), sewn, "{made}");
    assert!(made.get("left_out").is_none(), "{made}");
    assert_eq!(std::fs::read(agent.path("leaf.exp")).expect("the machine's file"), exp);
    assert_eq!(std::fs::read(agent.path("leaf.inf")).expect("its thread list"), list);

    // The list in the capitals a machine's stick has, the file too.
    for (name, ending) in [("STICK", "INF"), ("Card", "Inf")] {
        std::fs::write(other.path(&format!("{name}.EXP")), &exp).expect("the machine's file");
        std::fs::write(other.path(&format!("{name}.{ending}")), &list).expect("its thread list");
        let made = other.said(
            "import_design",
            json!({"from": other.path(&format!("{name}.EXP")), "design": other.path(&format!("{name}.svg"))}),
        );
        assert_eq!(made["threads"], own, "{name}.{ending}: {made}");
        assert_eq!(threads(&made), sewn, "{name}.{ending}: {made}");
    }

    // With no list beside it, it's in stand-in colors, and no spools,
    // as before; nothing's said of it, as the app says nothing.
    let alone = other.path("alone.exp");
    std::fs::write(&alone, &exp).expect("the machine's file");
    let made = other.said(
        "import_design",
        json!({"from": alone, "design": other.path("alone.svg")}),
    );
    let stand_ins = made["threads"].clone();
    assert_eq!(stand_ins.as_array().map(Vec::len), Some(2), "{made}");
    assert_ne!(stand_ins, own, "{made}");
    assert!(threads(&made).iter().all(|(_, spool)| spool.is_null()), "{made}");
    assert!(made.get("left_out").is_none(), "{made}");

    // A list that can't be read is as none.
    std::fs::write(other.path("alone.inf"), "not a list").expect("a list that isn't one");
    let made = other.said(
        "import_design",
        json!({"from": alone, "design": other.path("alone-again.svg")}),
    );
    assert_eq!(made["threads"], stand_ins, "{made}");
    assert!(threads(&made).iter().all(|(_, spool)| spool.is_null()), "{made}");
    assert!(made.get("left_out").is_none(), "{made}");
    // Nor is a list beside any other file read: a DST's threads are its
    // own stand-ins whatever's beside it.
    agent.said("export", json!({"path": agent.path("leaf.dst")}));
    let dst = agent.said(
        "import_design",
        json!({"from": agent.path("leaf.dst"), "design": agent.path("from-dst.svg")}),
    );
    std::fs::copy(agent.path("leaf.dst"), agent.path("from.dst")).expect("a DST");
    std::fs::write(agent.path("from.inf"), &list).expect("a list beside it");
    let beside = agent.said(
        "import_design",
        json!({"from": agent.path("from.dst"), "design": agent.path("from-dst-beside.svg")}),
    );
    assert_eq!(beside["threads"], dst["threads"], "{beside}");
    assert_ne!(beside["threads"], own, "{beside}");
}

#[test]
fn a_vp3_an_agent_exports_is_made_a_design_again_in_its_spools() {
    // A VP3 names each thread in its block: export writes each spool
    // there, its chart, number and name, a plain color named by its code
    // as before.
    let mut agent = Agent::new("vp3-spools");
    agent.patch();
    for (center, thread) in [
        ([0, 25], json!({"chart": "madeira", "number": "1990"})),
        ([0, -25], json!({"chart": "isacord", "near": "#2b6cc4"})),
    ] {
        agent.said(
            "add_shape",
            json!({
                "shape": {"kind": "rect", "width": 30, "height": 10, "center": center},
                "stitch": {"kind": "fill"},
                "thread": thread,
            }),
        );
    }
    // Each thread of a design, with the spool it is where it's one, once.
    let threads = |design: &Value| {
        let mut threads: Vec<(Value, Value)> = Vec::new();
        for object in design["objects"].as_array().into_iter().flatten() {
            let thread = (object["thread"].clone(), object["spool"].clone());
            if !threads.contains(&thread) {
                threads.push(thread);
            }
        }
        threads
    };
    let sewn = threads(&agent.said("get_design", json!({})));
    assert_eq!(sewn.len(), 3, "{sewn:?}");
    assert_eq!(sewn[0], (json!("#c8102e"), Value::Null));
    assert!(
        sewn[1]
            .1
            .as_str()
            .is_some_and(|spool| spool.starts_with("Madeira Polyneon 1990"))
            && sewn[2]
                .1
                .as_str()
                .is_some_and(|spool| spool.starts_with("Isacord Polyester")),
        "{sewn:?}"
    );
    let written = agent.said("export", json!({"path": agent.path("patch.vp3")}));
    assert_eq!(written["written"], json!([agent.path("patch.vp3")]));
    let vp3 = std::fs::read(agent.path("patch.vp3")).expect("the machine's file");

    // Made a design again, by another agent: in those threads, each the
    // spool it was; nothing's said, and the file is left as it is.
    let mut other = Agent::new("vp3-spools-made");
    let made = other.said(
        "import_design",
        json!({"from": agent.path("patch.vp3"), "design": other.path("patch.svg")}),
    );
    assert_eq!(threads(&made), sewn, "{made}");
    assert!(made.get("left_out").is_none(), "{made}");
    assert_eq!(std::fs::read(agent.path("patch.vp3")).expect("the machine's file"), vp3);
    // And exported again from there, and made a design once more: the same.
    other.said(
        "export",
        json!({"design": other.path("patch.svg"), "path": other.path("again.vp3")}),
    );
    let again = other.said(
        "import_design",
        json!({"from": other.path("again.vp3"), "design": other.path("again.svg")}),
    );
    assert_eq!(threads(&again), sewn, "{again}");
}

#[test]
fn a_drawing_made_with_ink_stitch_is_made_the_design_the_app_opens_it_as() {
    // The badge the engine's tests open (written by hand), made a design
    // by an agent: each shape sewn as the file says, and what's left out
    // said, as File › Open has it in the app.
    let mut agent = Agent::new("inkstitch");
    let badge = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/inkstitch/badge.svg");
    let bytes = std::fs::read(badge).expect("the badge");
    let (from, kept) = (agent.path("badge.svg"), agent.path("badge-sewn.svg"));
    std::fs::write(&from, &bytes).expect("the drawing");
    let made = agent.said("import_design", json!({"from": from, "design": kept}));
    let left_out: Vec<&str> = (made["left_out"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    assert!(
        left_out.len() == 1 && left_out[0].contains("Dot") && left_out[0].contains("circular fill"),
        "{made}"
    );
    let read = |bytes: &[u8]| {
        let (design, _) =
            broidy_engine::io::design_from_svg(bytes, "badge-sewn", &Default::default()).expect("it's read");
        design
    };
    let (opened, as_kept) = (read(&bytes), read(&std::fs::read(&kept).expect("the design")));
    let sewn_as = |design: &Design| {
        (design.objects.iter())
            .map(|o| {
                (
                    o.name.clone(),
                    o.stitch.clone(),
                    o.thread,
                    o.trim_after,
                    o.stop_after,
                    o.hidden,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(sewn_as(&as_kept), sewn_as(&opened));
    assert_eq!(as_kept.hoop, opened.hoop);
    for (kept, opened) in as_kept.objects.iter().zip(&opened.objects) {
        match (kept.start, opened.start) {
            (Some(kept), Some(opened)) => assert!(kept.distance(opened) < 1e-3, "{}", kept.distance(opened)),
            (None, None) => {}
            other => panic!("{other:?}"),
        }
    }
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

impl Agent {
    /// A shape added to the design that's started: its id.
    fn add(&mut self, shape: Value, stitch: Value) -> u64 {
        let added = self.said(
            "add_shape",
            json!({"shape": shape, "stitch": stitch, "thread": "#1d4ed8"}),
        );
        added["objects"][0]["id"].as_u64().expect("its id")
    }

    /// A square fill, `side` across, with its middle at `center`.
    fn square(&mut self, center: [f64; 2], side: f64) -> u64 {
        self.add(
            json!({"kind": "rect", "center": center, "width": side, "height": side}),
            json!({"kind": "fill"}),
        )
    }

    fn refused(&mut self, tool: &str, arguments: Value, why: &str) {
        let said = self.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    }
}

#[test]
fn a_fill_is_given_a_style_and_its_needle_points_and_ends_set_by_hand() {
    let mut agent = Agent::new("styled");
    agent.start("styled.svg", json!({}));
    let square = agent.square([0.0, 0.0], 40.0);
    let stitch = |agent: &mut Agent| agent.said("get_object", json!({"id": square}))["stitch"].clone();
    // A fill as it comes says none of it.
    let plain = stitch(&mut agent);
    for key in ["randomness", "feather", "edges", "outside", "style"] {
        assert!(plain.get(key).is_none(), "{key}: {plain}");
    }
    // A style by its name: what it sets, and nothing kept of the name.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"angle": 30, "style": "thread_painting"}}),
    );
    let painted = stitch(&mut agent);
    assert_eq!(
        (
            &painted["randomness"],
            &painted["feather"],
            &painted["edges"],
            &painted["angle"]
        ),
        (&json!(50.0), &json!(2.5), &json!("end"), &json!(30.0))
    );
    assert!(painted.get("style").is_none(), "{painted}");
    // Another, and a setting of its own over it; the angle stays.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"style": "Fur", "feather": 3, "outside": true}}),
    );
    let fur = stitch(&mut agent);
    assert_eq!(
        (&fur["randomness"], &fur["feather"], &fur["outside"], &fur["angle"]),
        (&json!(75.0), &json!(3.0), &json!(true), &json!(30.0))
    );
    assert!(fur.get("edges").is_none(), "both ends, as it comes: {fur}");
    // Back to even rows: nothing of it said, but which side of the
    // outline a feather would be.
    agent.said("update_object", json!({"id": square, "stitch": {"style": "tatami"}}));
    let even = stitch(&mut agent);
    for key in ["randomness", "feather", "edges", "stagger"] {
        assert!(even.get(key).is_none(), "{key}: {even}");
    }
    // By hand, each within what it may be.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"randomness": 20, "feather": 1, "edges": "start", "stagger": 6}}),
    );
    let own = stitch(&mut agent);
    assert_eq!(
        (&own["randomness"], &own["feather"], &own["edges"], &own["stagger"]),
        (&json!(20.0), &json!(1.0), &json!("start"), &json!(6))
    );
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"style": "velvet"}}),
        "tatami, natural, fur, thread_painting",
    );
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"feather": 9}}),
        "feather",
    );
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"randomness": 140}}),
        "randomness",
    );
    // Every style the agents are told of is one there is.
    for style in broidy_engine::model::FillStyle::ALL {
        assert!(crate::tools::STITCH.contains(style.name()), "{}", style.name());
    }
}

#[test]
fn a_tartan_is_given_a_ready_made_sett_by_its_name_and_its_stripes_laid_one_way() {
    use broidy_engine::model::Sett;
    let mut agent = Agent::new("checked");
    agent.start("checked.svg", json!({}));
    // A gingham in the shape's own thread: its stripes, both ways.
    let square = agent.add(
        json!({"kind": "rect", "center": [0, 0], "width": 40, "height": 40}),
        json!({"kind": "tartan", "sett": "gingham", "angle": 45}),
    );
    let stitch = |agent: &mut Agent| agent.said("get_object", json!({"id": square}))["stitch"].clone();
    let gingham = stitch(&mut agent);
    assert_eq!(
        (&gingham["sett"], &gingham["angle"]),
        (
            &json!([{"color": "#1d4ed8", "width": 3.0}, {"color": "#fafaf7", "width": 3.0}]),
            &json!(45.0)
        )
    );
    assert!(gingham.get("one_way").is_none(), "{gingham}");
    // A sett of stripes laid one way: one way, and the angle stays.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"sett": "Awning Stripe"}}),
    );
    let awning = stitch(&mut agent);
    assert_eq!(
        (&awning["sett"][0]["width"], &awning["one_way"], &awning["angle"]),
        (&json!(6.0), &json!(true), &json!(45.0))
    );
    // Laid both ways after all, as said with it; or one way, on its own.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"sett": "pinstripe", "one_way": false}}),
    );
    let both = stitch(&mut agent);
    assert_eq!(both["sett"][1]["width"], json!(1.0));
    assert!(both.get("one_way").is_none(), "{both}");
    agent.said("update_object", json!({"id": square, "stitch": {"one_way": true}}));
    assert_eq!(stitch(&mut agent)["one_way"], json!(true));
    // In another thread, the shape's own stripes are in it.
    agent.said(
        "update_object",
        json!({"id": square, "thread": "#c8102e", "stitch": {"sett": "tattersall"}}),
    );
    let tattersall = stitch(&mut agent);
    assert_eq!(tattersall["sett"][0]["color"], json!("#c8102e"));
    assert_eq!(tattersall["sett"][2]["color"], json!("#1d2f5f"));
    // Stripes of its own, as ever; and a name that's no sett's is said.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"sett": [{"color": "#000000", "width": 2}]}}),
    );
    assert_eq!(stitch(&mut agent)["sett"], json!([{"color": "#000000", "width": 2.0}]));
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"sett": "argyle"}}),
        "gingham, buffalo_check, windowpane, tattersall, pinstripe, awning_stripe",
    );
    // Every sett, and laying stripes one way, the agents are told of.
    for sett in Sett::ALL {
        assert!(crate::tools::STITCH.contains(sett.name()), "{}", sett.name());
    }
    assert!(crate::tools::STITCH.contains("one_way"));
}

#[test]
fn a_pattern_is_asked_for_by_its_name_in_a_running_stitch_and_worked_into_a_fill() {
    let mut agent = Agent::new("patterned");
    agent.start("patterned.svg", json!({}));
    let square = agent.square([0.0, 0.0], 40.0);
    let stitch = |agent: &mut Agent| agent.said("get_object", json!({"id": square}))["stitch"].clone();
    let stitches = |agent: &mut Agent| agent.said("get_design", json!({}))["stitches"].as_u64();

    // In a running stitch: the pattern comes with its figure, how far
    // apart its copies are and how they're laid out.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"kind": "motif", "named": "hearts", "angle": 15}}),
    );
    let hearts = stitch(&mut agent);
    assert_eq!(
        (&hearts["kind"], &hearts["named"], &hearts["angle"]),
        (&json!("motif"), &json!("hearts"), &json!(15.0))
    );
    assert!(hearts["figure"].is_string() && hearts["layout"].is_string(), "{hearts}");
    let open = stitches(&mut agent);
    assert!(open > Some(200), "{open:?}");
    // Its size is its longer side, the copies as far apart with it.
    agent.said("update_object", json!({"id": square, "stitch": {"size": 12}}));
    let larger = stitch(&mut agent);
    assert_eq!(larger["named"], "hearts");
    assert_ne!(larger["figure"], hearts["figure"]);
    assert!(stitches(&mut agent) < open, "fewer, larger hearts");
    // Another pattern takes its place, the angle as it was.
    agent.said("update_object", json!({"id": square, "stitch": {"named": "daisies"}}));
    let daisies = stitch(&mut agent);
    assert_eq!(
        (&daisies["named"], &daisies["angle"]),
        (&json!("daisies"), &json!(15.0))
    );
    // In a bean stitch each stitch is sewn three times; another pattern
    // is sewn so too, and sewn once again it says nothing of it.
    let once = stitches(&mut agent).unwrap();
    agent.said("update_object", json!({"id": square, "stitch": {"bean": 3}}));
    assert_eq!(stitch(&mut agent)["bean"], 3);
    let thrice = stitches(&mut agent).unwrap();
    assert!(thrice > once * 5 / 2 && thrice <= once * 3, "{thrice} of {once}");
    agent.said("update_object", json!({"id": square, "stitch": {"named": "hearts"}}));
    assert_eq!(stitch(&mut agent)["bean"], 3);
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"named": "daisies", "bean": 1}}),
    );
    assert!(stitch(&mut agent).get("bean").is_none());
    assert_eq!(stitches(&mut agent), Some(once));
    // One named otherwise with its figure is a pattern of the design's
    // own: it's left as it's given, and as it is when it's said again.
    let figure = daisies["figure"].clone();
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"named": "Mine", "figure": figure}}),
    );
    assert_eq!(stitch(&mut agent)["named"], "Mine");
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"named": "Mine", "length": 2}}),
    );
    let mine = stitch(&mut agent);
    assert_eq!((&mine["named"], &mine["figure"]), (&json!("Mine"), &figure));
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"named": "Theirs"}}),
        "`Theirs` isn't a pattern",
    );
    // A figure of the agent's own is no longer the pattern's.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"motif": "wave", "figure": null}}),
    );
    assert!(stitch(&mut agent).get("named").is_none());

    // Worked into a fill: its texture, by the same name, and none again.
    agent.said(
        "update_object",
        json!({"id": square, "stitch": {"kind": "fill", "texture": "hearts"}}),
    );
    let worked = stitch(&mut agent);
    assert_eq!(worked["texture"]["motif"]["named"], "hearts", "{worked}");
    let with = stitches(&mut agent);
    agent.said("update_object", json!({"id": square, "stitch": {"texture": "kikko"}}));
    assert_eq!(stitch(&mut agent)["texture"], json!({"sashiko": {"pattern": "kikko"}}));
    agent.said("update_object", json!({"id": square, "stitch": {"texture": null}}));
    assert_eq!(stitch(&mut agent), json!({"kind": "fill", "angle": 0.0}));
    assert_ne!(stitches(&mut agent), with);

    // What isn't a pattern is said, with those there are; and a pattern
    // of sashiko is sewn as sashiko.
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"texture": "paisley"}}),
        "`paisley` isn't a pattern. There are: wave, zigzag",
    );
    agent.refused(
        "update_object",
        json!({"id": square, "stitch": {"kind": "motif", "named": "kikko"}}),
        "{\"kind\": \"sashiko\", \"pattern\": \"kikko\"}",
    );
    // And the patterns are said where a stitch is asked for.
    let said = agent.ask("tools/list", json!({})).to_string();
    for name in [
        "hearts",
        "herringbone",
        "asanoha",
        "texture (a pattern worked into the rows",
    ] {
        assert!(said.contains(name), "{name}");
    }
}

#[test]
fn objects_are_repeated_as_the_repeat_tool_lays_them_out_and_their_copies_follow_them() {
    let mut agent = Agent::new("repeated");
    agent.start("repeated.svg", json!({}));
    let near = |said: &Value, to: [f64; 4]| {
        let at: Vec<f64> = (said["bounds"].as_array().expect("bounds").iter())
            .map(|side| side.as_f64().expect("a number"))
            .collect();
        assert!(
            at.iter().zip(&to).all(|(a, b)| (a - b).abs() < 0.02),
            "{at:?} for {to:?}"
        );
    };
    let copies = |said: &Value| said["objects"].as_array().expect("the copies").clone();
    // A dot 4 across, 30 over the middle of the hoop.
    let dot = agent.add(
        json!({"kind": "circle", "center": [0, -30], "radius": 2}),
        json!({"kind": "fill"}),
    );

    // A row, drawn out as far as `to`: a copy for each step of the
    // dot's width and the gap. Each says what it's a copy of.
    let row = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "row", "to": [18, 0], "gap": 2}),
    ));
    assert_eq!(row.len(), 3);
    near(&row[2], [16.0, -32.0, 20.0, -28.0]);
    assert!(row.iter().all(|copy| copy["copy_of"]["of"] == json!(dot)), "{row:?}");
    // They follow it: sewn in another thread, so are they; and one
    // changed by itself is its own from then on.
    agent.said("update_object", json!({"id": dot, "thread": "#00aa55"}));
    let (first, second) = (row[0]["id"].clone(), row[1]["id"].clone());
    assert_eq!(agent.said("get_object", json!({"id": first}))["thread"], "#00aa55");
    agent.said("update_object", json!({"id": first, "thread": "#ff0000"}));
    agent.said("update_object", json!({"id": dot, "thread": "#1d4ed8"}));
    let alone = agent.said("get_object", json!({"id": first}));
    assert!(alone["thread"] == "#ff0000" && alone["copy_of"].is_null(), "{alone}");
    let still = agent.said("get_object", json!({"id": second}));
    assert!(
        still["thread"] == "#1d4ed8" && still["copy_of"]["of"] == json!(dot),
        "{still}"
    );
    // Each turned more than the one before; and copies that don't follow.
    let turned = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "row", "to": [0, -12], "gap": 2, "turn": 90, "follow": false}),
    ));
    assert_eq!(turned.len(), 2);
    assert!(turned.iter().all(|copy| copy["copy_of"].is_null()));

    // Round a circle: so many, the dot counted; or as many as go round.
    let ring = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "ring", "center": [0, 0], "count": 6}),
    ));
    assert_eq!(ring.len(), 5);
    near(&ring[2], [-2.0, 28.0, 2.0, 32.0]);
    agent.said("undo", json!({}));
    let fit = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "ring", "center": [0, 0], "gap": 0}),
    ));
    assert!((30..=47).contains(&fit.len()), "{}", fit.len());
    agent.said("undo", json!({}));
    // As a kaleidoscope: in pairs, every other one turned over.
    let pairs = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "kaleidoscope", "center": [0, 0], "count": 7}),
    ));
    assert_eq!(pairs.len(), 5);
    agent.said("undo", json!({}));

    // Reflected: at its right, that far from it; both ways, three.
    let across = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "mirror", "way": "across", "distance": 4}),
    ));
    assert_eq!(across.len(), 1);
    near(&across[0], [6.0, -32.0, 10.0, -28.0]);
    agent.said("undo", json!({}));
    let both = copies(&agent.said(
        "repeat_objects",
        json!({"ids": [dot], "layout": "mirror", "way": "both"}),
    ));
    assert_eq!(both.len(), 3);
    near(&both[1], [6.0, -24.0, 10.0, -20.0]);

    // What can't be laid out is said.
    for (asked, why) in [
        (json!({"layout": "spiral"}), "row, ring, kaleidoscope, mirror"),
        (json!({"layout": "row"}), "`to`"),
        (json!({"layout": "row", "to": [1, 0]}), "No copy"),
        (json!({"layout": "ring"}), "`center`"),
        (json!({"layout": "ring", "center": [0, 0], "count": 1}), "from 2"),
        (json!({"layout": "mirror"}), "`way`"),
        (
            json!({"layout": "mirror", "way": "across", "distance": -1}),
            "`distance`",
        ),
    ] {
        let mut asked = asked;
        asked["ids"] = json!([dot]);
        agent.refused("repeat_objects", asked, why);
    }
}

#[test]
fn a_flow_of_strokes_is_asked_for_by_name_with_what_its_set() {
    let mut agent = Agent::new("flows");
    agent.start("flows.svg", json!({}));
    let plain = agent.add(json!({"kind": "circle", "radius": 25}), json!({"kind": "flow"}));
    let mane = agent.add(
        json!({"kind": "circle", "radius": 25}),
        json!({
            "kind": "flow", "pattern": "hair", "seed": 4, "stroke": 12, "spacing": 1.2, "angle": 70,
            "curvature": 55, "angle_variation": 6, "jitter": 30, "padding": 0.5, "overlap": true,
            "length": 1.8, "shortest": 0.6, "passes": 2, "connection": "trim", "jump": 4
        }),
    );
    // As it comes: fur, and nothing kept but its kind.
    let object = agent.said("get_object", json!({"id": plain}));
    assert_eq!(object["stitch"], json!({"kind": "flow"}));
    let object = agent.said("get_object", json!({"id": mane}));
    assert_eq!(
        object["stitch"],
        json!({
            "kind": "flow", "pattern": "hair", "seed": 4, "stroke": 12.0, "spacing": 1.2, "angle": 70.0,
            "curvature": 55.0, "angle_variation": 6.0, "jitter": 30.0, "padding": 0.5, "overlap": true,
            "length": 1.8, "shortest": 0.6, "passes": 2, "connection": "trim", "jump": 4.0
        })
    );
    let stitches = |agent: &mut Agent, id: u64| {
        agent.said("get_stitches", json!({"id": id}))["stitches"]
            .as_u64()
            .expect("how many")
    };
    let (fur, hair) = (stitches(&mut agent, plain), stitches(&mut agent, mane));
    assert!(fur > 100 && hair > 100 && fur != hair, "{fur} {hair}");
    // Another seed, other strokes; another pattern, the rest as set.
    agent.said("update_object", json!({"id": plain, "stitch": {"seed": 2}}));
    assert!(stitches(&mut agent, plain) > 100);
    agent.said("update_object", json!({"id": mane, "stitch": {"pattern": "scatter"}}));
    let object = agent.said("get_object", json!({"id": mane}));
    assert_eq!(
        (
            &object["stitch"]["pattern"],
            &object["stitch"]["stroke"],
            &object["stitch"]["seed"]
        ),
        (&json!("scatter"), &json!(12.0), &json!(4))
    );
    // Every pattern and connection the agents are told of is one there is.
    for pattern in broidy_engine::model::FlowPattern::ALL {
        agent.said(
            "update_object",
            json!({"id": plain, "stitch": {"pattern": pattern.name()}}),
        );
        assert!(stitches(&mut agent, plain) > 20, "{}", pattern.name());
        assert!(crate::tools::STITCH.contains(pattern.name()), "{}", pattern.name());
    }
    for connection in ["auto", "jump", "connected", "trim"] {
        agent.said(
            "update_object",
            json!({"id": plain, "stitch": {"connection": connection}}),
        );
        assert!(stitches(&mut agent, plain) > 20, "{connection}");
    }
    // What gives the strokes their way: each one there is, by name.
    let led = agent.add(json!({"kind": "circle", "radius": 25}), json!({"kind": "flow"}));
    let fur = stitches(&mut agent, led);
    for direction in ["guides", "radial", "boundary", "angle"] {
        agent.said("update_object", json!({"id": led, "stitch": {"direction": direction}}));
        assert!(stitches(&mut agent, led) > 100, "{direction}");
        assert!(crate::tools::STITCH.contains(direction), "{direction}");
    }
    // Lines to follow, a point to go to, a turn: kept as they're said.
    agent.said(
        "update_object",
        json!({"id": led, "stitch": {
            "direction": "guides", "guides": ["M -20 0 Q 0 -12 20 0", "M -20 12 L 20 14"]
        }}),
    );
    let object = agent.said("get_object", json!({"id": led}));
    assert_eq!(object["stitch"]["direction"], json!("guides"));
    assert_eq!(object["stitch"]["guides"].as_array().map(Vec::len), Some(2));
    assert!(
        object["stitch"]["guides"][0]
            .as_str()
            .is_some_and(|line| line.contains('Q')),
        "{object}"
    );
    let along = stitches(&mut agent, led);
    assert!(along > 100 && along != fur, "{along} {fur}");
    agent.said(
        "update_object",
        json!({"id": led, "stitch": {"direction": "radial", "centre": [5, -4], "inward": true, "turn": 30}}),
    );
    let object = agent.said("get_object", json!({"id": led}));
    assert_eq!(
        (
            &object["stitch"]["centre"],
            &object["stitch"]["inward"],
            &object["stitch"]["turn"]
        ),
        (&json!([5.0, -4.0]), &json!(true), &json!(30.0))
    );
    assert!(stitches(&mut agent, led) > 100);
    // A feather's and the curls' own.
    agent.said(
        "update_object",
        json!({"id": led, "stitch": {"pattern": "feather", "branch": 60, "staggered": true}}),
    );
    let object = agent.said("get_object", json!({"id": led}));
    assert_eq!(
        (&object["stitch"]["branch"], &object["stitch"]["staggered"]),
        (&json!(60.0), &json!(true))
    );
    let feather = agent.said("get_stitches", json!({"id": led}));
    assert!(feather["stitches"].as_u64().is_some_and(|many| many > 100), "{feather}");
    agent.said(
        "update_object",
        json!({"id": led, "stitch": {"pattern": "curly", "turns": 2}}),
    );
    assert_eq!(
        agent.said("get_object", json!({"id": led}))["stitch"]["turns"],
        json!(2.0)
    );
    assert!(stitches(&mut agent, led) > 100);
    // What isn't a line is refused, and says so.
    agent.refused(
        "update_object",
        json!({"id": led, "stitch": {"guides": ["not a line"]}}),
        "path data",
    );
}

#[test]
fn a_meanders_pattern_is_asked_for_by_name_with_what_its_set() {
    let mut agent = Agent::new("meanders");
    agent.start("meanders.svg", json!({}));
    let plain = agent.add(json!({"kind": "circle", "radius": 25}), json!({"kind": "meander"}));
    let hearts = agent.add(
        json!({"kind": "circle", "radius": 25}),
        json!({
            "kind": "meander", "pattern": "heart", "scale": 5, "spacing": 2.5, "smoothness": 40,
            "randomness": 80, "rotation": 30, "seed": 3, "crossings": true, "padding": 1.5
        }),
    );
    // As it ever was, where no pattern is said: nothing kept but its kind.
    let object = agent.said("get_object", json!({"id": plain}));
    assert_eq!(object["stitch"], json!({"kind": "meander"}));
    let object = agent.said("get_object", json!({"id": hearts}));
    assert_eq!(
        object["stitch"],
        json!({
            "kind": "meander", "pattern": "heart", "scale": 5.0, "spacing": 2.5, "smoothness": 40.0,
            "randomness": 80.0, "rotation": 30.0, "seed": 3, "crossings": true, "padding": 1.5
        })
    );
    let stitches = |agent: &mut Agent, id: u64| {
        agent.said("get_stitches", json!({"id": id}))["stitches"]
            .as_u64()
            .expect("how many")
    };
    let (line, figures) = (stitches(&mut agent, plain), stitches(&mut agent, hearts));
    assert!(line > 100 && figures > 100 && line != figures, "{line} {figures}");
    // Another pattern, the rest as it was set.
    agent.said("update_object", json!({"id": hearts, "stitch": {"pattern": "wave"}}));
    let object = agent.said("get_object", json!({"id": hearts}));
    assert_eq!(
        (
            &object["stitch"]["pattern"],
            &object["stitch"]["scale"],
            &object["stitch"]["seed"]
        ),
        (&json!("wave"), &json!(5.0), &json!(3))
    );
    assert!(stitches(&mut agent, hearts) > 100);
    // Every pattern the agents are told of is one there is.
    for pattern in broidy_engine::model::MeanderPattern::ALL {
        agent.said(
            "update_object",
            json!({"id": plain, "stitch": {"pattern": pattern.name()}}),
        );
        assert!(stitches(&mut agent, plain) > 20, "{}", pattern.name());
        assert!(crate::tools::STITCH.contains(pattern.name()), "{}", pattern.name());
    }
}

#[test]
fn a_satins_figure_is_asked_for_by_name() {
    let mut agent = Agent::new("figures");
    agent.start("figures.svg", json!({}));
    let plain = agent.add(
        json!({"kind": "line", "from": [0, 0], "to": [30, 0]}),
        json!({"kind": "satin", "width": 6}),
    );
    let hearts = agent.add(
        json!({"kind": "line", "from": [0, 10], "to": [30, 10]}),
        json!({"kind": "satin", "width": 6, "pattern": "hearts", "pattern_length": 6}),
    );
    let object = agent.said("get_object", json!({"id": hearts}));
    assert_eq!(
        (&object["stitch"]["pattern"], &object["stitch"]["pattern_length"]),
        (&json!("hearts"), &json!(6.0))
    );
    let stitches = |agent: &mut Agent, id: u64| {
        agent.said("get_stitches", json!({"id": id}))["stitches"]
            .as_u64()
            .expect("how many")
    };
    let (sewn, figured) = (stitches(&mut agent, plain), stitches(&mut agent, hearts));
    assert!(figured > sewn + 50, "{sewn} {figured}");
    // What a satin does at a sharp corner is said the same way.
    agent.said("update_object", json!({"id": plain, "stitch": {"corners": "mitred"}}));
    let object = agent.said("get_object", json!({"id": plain}));
    assert_eq!(object["stitch"]["corners"], json!("mitred"));
    // And divided at them into straight pieces, as lettering is.
    assert!(
        crate::tools::STITCH.contains("divided (straight pieces"),
        "the tools don't say what divided is"
    );
    agent.said("update_object", json!({"id": plain, "stitch": {"corners": "divided"}}));
    let object = agent.said("get_object", json!({"id": plain}));
    assert_eq!(object["stitch"]["corners"], json!("divided"));
    // Where across the column its spacing is measured (fractional
    // spacing), said with the range the engine keeps it in.
    let most = broidy_engine::model::defaults::SPACING_AT_MOST;
    assert!(
        crate::tools::STITCH.contains(&format!("spacing_at (0 to {most}: ")),
        "the tools don't say what spacing_at is, from 0 to {most}"
    );
    agent.said("update_object", json!({"id": plain, "stitch": {"spacing_at": 0.33}}));
    let object = agent.said("get_object", json!({"id": plain}));
    assert_eq!(object["stitch"]["spacing_at"], json!(0.33));
    // Another figure, the rest as it was; and none.
    agent.said(
        "update_object",
        json!({"id": hearts, "stitch": {"pattern": "chevron", "pattern_margin": 1}}),
    );
    let object = agent.said("get_object", json!({"id": hearts}));
    assert_eq!(
        (
            &object["stitch"]["pattern"],
            &object["stitch"]["pattern_length"],
            &object["stitch"]["pattern_margin"]
        ),
        (&json!("chevron"), &json!(6.0), &json!(1.0))
    );
    // Leaves, turned to point back along the column.
    agent.said("update_object", json!({"id": hearts, "stitch": {"pattern": "leaves"}}));
    let ahead = agent.said("get_stitches", json!({"id": hearts}));
    agent.said("update_object", json!({"id": hearts, "stitch": {"pattern_flip": true}}));
    let object = agent.said("get_object", json!({"id": hearts}));
    assert_eq!(
        (&object["stitch"]["pattern"], &object["stitch"]["pattern_flip"]),
        (&json!("leaves"), &json!(true))
    );
    let back = agent.said("get_stitches", json!({"id": hearts}));
    assert_ne!(ahead, back);
    // Stars, and two waves side by side: more holes than one wave has.
    for figure in ["stars", "double_wave", "wave"] {
        agent.said("update_object", json!({"id": hearts, "stitch": {"pattern": figure}}));
        assert_eq!(
            agent.said("get_object", json!({"id": hearts}))["stitch"]["pattern"],
            figure
        );
    }
    let one = stitches(&mut agent, hearts);
    agent.said(
        "update_object",
        json!({"id": hearts, "stitch": {"pattern": "double_wave"}}),
    );
    assert!(stitches(&mut agent, hearts) > one + 50);
    agent.said("update_object", json!({"id": hearts, "stitch": {"pattern": null}}));
    assert_eq!(stitches(&mut agent, hearts), sewn);
    agent.refused(
        "update_object",
        json!({"id": hearts, "stitch": {"pattern": "zebras"}}),
        "`stitch`",
    );
}

#[test]
fn shapes_are_made_of_shapes() {
    let mut agent = Agent::new("combined");
    agent.start("shapes.svg", json!({}));
    let (back, front) = (agent.square([0.0, 0.0], 20.0), agent.square([10.0, 0.0], 20.0));
    // As one shape, the front one's: where both were.
    let one = agent.said("combine_shapes", json!({"ids": [back, front], "how": "unite"}));
    let made = one["objects"].as_array().expect("what's made");
    assert_eq!(made.len(), 1, "{one}");
    assert_eq!(made[0]["bounds"], json!([-10.0, -10.0, 20.0, 10.0]));
    assert_eq!(made[0]["kind"], "fill");
    assert_eq!(
        agent.said("get_design", json!({}))["objects"].as_array().map(Vec::len),
        Some(1)
    );
    // One change: taken back, the two are there again.
    agent.said("undo", json!({}));
    let cut = agent.said("combine_shapes", json!({"ids": [back, front], "how": "minus_front"}));
    assert_eq!(cut["objects"][0]["bounds"], json!([-10.0, -10.0, 0.0, 10.0]));
    agent.said("undo", json!({}));
    let both = agent.said("combine_shapes", json!({"ids": [back, front], "how": "intersect"}));
    assert_eq!(both["objects"][0]["bounds"], json!([0.0, -10.0, 10.0, 10.0]));
    agent.said("undo", json!({}));
    let parts = agent.said("combine_shapes", json!({"ids": [back, front], "how": "divide"}));
    assert_eq!(parts["objects"].as_array().map(Vec::len), Some(3), "{parts}");
    agent.said("undo", json!({}));

    // What the app's Path panel has besides. The front one cuts the
    // back one in two, and goes.
    let halves = agent.said("combine_shapes", json!({"ids": [back, front], "how": "division"}));
    let cut = halves["objects"].as_array().expect("the pieces");
    assert_eq!(cut.len(), 2, "{halves}");
    assert_eq!((&cut[0]["id"], &cut[0]["kind"]), (&json!(back), &json!("fill")));
    assert_eq!(cut[0]["bounds"], json!([0.0, -10.0, 10.0, 10.0]));
    assert_eq!(cut[1]["bounds"], json!([-10.0, -10.0, 0.0, 10.0]));
    assert!(agent.call("get_object", json!({"id": front})).is_err());
    agent.said("undo", json!({}));
    // Its outline cuts the back one's, and a line that crosses it.
    let across = agent.add(
        json!({"kind": "line", "from": [-30, 5], "to": [30, 5]}),
        json!({"kind": "run"}),
    );
    let lines = agent.said(
        "combine_shapes",
        json!({"ids": [back, front, across], "how": "cut_path"}),
    );
    // (The line in three; and the back one's outline in four, cut at
    // its corners too, where the two squares' sides run together.)
    let cut = lines["objects"].as_array().expect("the pieces");
    assert_eq!(cut.len(), 7, "{lines}");
    assert!(cut.iter().all(|piece| piece["kind"] == "run"), "{lines}");
    assert!(agent.call("get_object", json!({"id": front})).is_err());
    agent.said("undo", json!({}));
    agent.refused(
        "combine_shapes",
        json!({"ids": [across], "how": "cut_path"}),
        "a shape, to cut with",
    );
    // All three as one object, drawn with the lines of them all; and
    // taken apart again line by line.
    let one = agent.said("combine_shapes", json!({"ids": [back, across], "how": "combine"}));
    assert_eq!(one["objects"].as_array().map(Vec::len), Some(1), "{one}");
    assert_eq!(
        (&one["objects"][0]["id"], &one["objects"][0]["kind"]),
        (&json!(across), &json!("run"))
    );
    assert!(agent.call("get_object", json!({"id": back})).is_err());
    let apart = agent.said("break_apart", json!({"ids": [across], "into": "lines"}));
    assert_eq!(apart["objects"].as_array().map(Vec::len), Some(2), "{apart}");
    agent.refused(
        "break_apart",
        json!({"ids": [front], "into": "lines"}),
        "more than one line",
    );
    agent.refused(
        "combine_shapes",
        json!({"ids": [front], "how": "combine"}),
        "1 of those named can be",
    );
    agent.said("undo", json!({}));
    agent.said("undo", json!({}));
    agent.said("remove_objects", json!({"ids": [across]}));

    // A knife right across a shape cuts it in two, each piece in its place.
    let halves = agent.said("cut_objects", json!({"along": [[-5, -20], [-5, 20]]}));
    let cut = halves["objects"].as_array().expect("the pieces");
    assert_eq!(cut.len(), 2, "{halves}");
    assert_eq!(cut[0]["id"], back);
    let mut ends: Vec<f64> = cut
        .iter()
        .map(|piece| piece["bounds"][2].as_f64().expect("a number"))
        .collect();
    ends.sort_by(f64::total_cmp);
    assert!((ends[0] + 5.0).abs() < 0.1 && (ends[1] - 10.0).abs() < 0.1, "{halves}");
    agent.refused("cut_objects", json!({"along": [[-5, -20], [-5, -15]]}), "cut nothing");
    agent.refused("cut_objects", json!({"along": [[0, 0]]}), "two places or more");
    agent.refused(
        "cut_objects",
        json!({"along": [[5, -20], [5, 20]], "ids": [999]}),
        "no object 999",
    );
    agent.said("undo", json!({}));
    // The builder: the part where two overlap, and one beside it, made one shape.
    let built = agent.said("build_shape", json!({"ids": [back, front], "along": [[-5, 0], [5, 0]]}));
    assert_eq!(built["objects"].as_array().map(Vec::len), Some(1), "{built}");
    assert_eq!(built["objects"][0]["bounds"], json!([-10.0, -10.0, 10.0, 10.0]));
    assert_eq!(built["left"].as_array().map(Vec::len), Some(1), "{built}");
    assert_eq!(built["left"][0]["bounds"], json!([10.0, -10.0, 20.0, 10.0]));
    agent.said("undo", json!({}));
    // Taken away, the overlap is a hole in both.
    let holed = agent.said(
        "build_shape",
        json!({"ids": [back, front], "along": [[5, 0]], "take_away": true}),
    );
    assert_eq!(holed["objects"], json!([]));
    assert_eq!(holed["left"].as_array().map(Vec::len), Some(2), "{holed}");
    assert_eq!(holed["left"][0]["bounds"], json!([-10.0, -10.0, 0.0, 10.0]));
    agent.refused(
        "build_shape",
        json!({"ids": [back, front], "along": [[50, 50]]}),
        "None of those places",
    );
    agent.said("undo", json!({}));

    // What it needs is said: two shapes, and a line isn't one.
    let line = agent.add(
        json!({"kind": "line", "from": [-30, 0], "to": [30, 0]}),
        json!({"kind": "run"}),
    );
    agent.refused(
        "combine_shapes",
        json!({"ids": [back, line], "how": "unite"}),
        "1 of those named",
    );
    agent.refused(
        "combine_shapes",
        json!({"ids": [back, front], "how": "weld"}),
        "unite, minus_front",
    );
    agent.refused("combine_shapes", json!({"how": "unite"}), "Say which objects");
    agent.refused(
        "combine_shapes",
        json!({"ids": [back, 999], "how": "unite"}),
        "no object 999",
    );

    // A border goes round the outside of what's sewn; an outline, along the shape's own.
    let border = agent.said("add_border", json!({"ids": [back, line]}));
    assert_eq!(border["objects"].as_array().map(Vec::len), Some(1), "{border}");
    assert_eq!(border["objects"][0]["kind"], "border");
    assert_eq!(border["left_as_they_were"], json!([line.clone()]));
    // Each is named as a new object of its stitch, with no app to say
    // what it's called: its kind, numbered among those.
    assert_eq!(border["objects"][0]["name"], "Border 1");
    let again = agent.said("add_border", json!({"ids": [back]}));
    assert_eq!(again["objects"][0]["id"], border["objects"][0]["id"]);
    assert_eq!(again["objects"][0]["name"], "Border 1");
    let round = agent.said(
        "add_outline",
        json!({"ids": [front], "stitch": {"kind": "satin", "width": 2}}),
    );
    assert_eq!(round["objects"][0]["kind"], "satin");
    assert_eq!(round["objects"][0]["bounds"], json!([0.0, -10.0, 20.0, 10.0]));
    assert_eq!(round["objects"][0]["name"], "Satin 1");
    let run = agent.said("add_outline", json!({"ids": [front]}));
    assert_eq!(run["objects"][0]["kind"], "run");
    // (The line's the first run.)
    assert_eq!(run["objects"][0]["name"], "Run 2");
    agent.refused(
        "add_outline",
        json!({"ids": [front], "stitch": {"kind": "fill"}}),
        "Not as fill",
    );
    agent.refused("add_border", json!({"ids": [line]}), "None of them");

    // A copy bigger all round is under the object; a smaller one, over it.
    let bigger = agent.said("offset_objects", json!({"ids": [back], "by": 2}));
    // (Drawn again in curves: as near as that keeps.)
    let near = |row: &Value, to: [f64; 4]| {
        let bounds = row["bounds"].as_array().expect("its bounds");
        assert!(
            (bounds.iter().zip(to)).all(|(is, to)| (is.as_f64().expect("a number") - to).abs() < 0.2),
            "{row}"
        );
    };
    near(&bigger["objects"][0], [-12.0, -12.0, 12.0, 12.0]);
    let smaller = agent.said("offset_objects", json!({"ids": [back], "by": -3}));
    near(&smaller["objects"][0], [-7.0, -7.0, 7.0, 7.0]);
    let order = agent.said("get_design", json!({}));
    let order: Vec<u64> = (order["objects"].as_array().expect("objects").iter())
        .filter_map(|object| object["id"].as_u64())
        .collect();
    let place = |id: &Value| {
        order
            .iter()
            .position(|there| Some(*there) == id.as_u64())
            .expect("its place")
    };
    assert!(place(&bigger["objects"][0]["id"]) < place(&json!(back)));
    assert!(place(&smaller["objects"][0]["id"]) > place(&json!(back)));
    agent.refused("offset_objects", json!({"ids": [back], "by": 0}), "not none");
    agent.refused("offset_objects", json!({"ids": [back], "by": -30}), "None of them");
}

#[test]
fn the_corners_asked_for_alone_are_taken_off() {
    use broidy_engine::geom::{Path, Point, pt};
    let mut agent = Agent::new("one-corner");
    agent.start("one-corner.svg", json!({}));
    // A square from (-10, -10) to (10, 10), and another from (20, -10)
    // to (40, 10).
    let square = agent.square([0.0, 0.0], 20.0);
    let other = agent.square([30.0, 0.0], 20.0);
    let outline = |agent: &mut Agent, id: u64| {
        let object = agent.said("get_object", json!({"id": id, "outline": true}));
        Path::from_svg(object["path"].as_str().expect("its outline")).expect("an outline")
    };
    // Each corner of it where it is, and how round: sharp ones none.
    let corners = |agent: &mut Agent, id: u64| -> Vec<(Point, f64)> {
        let near = |v: f64| (v * 1e3).round() / 1e3;
        let mut known: Vec<(Point, f64)> = (outline(agent, id).corners_at().iter())
            .map(|corner| (pt(near(corner.at.x), near(corner.at.y)), near(corner.radius)))
            .collect();
        known.sort_by(|a, b| (a.0.x, a.0.y).partial_cmp(&(b.0.x, b.0.y)).unwrap());
        known
    };
    let sharp = |at: [f64; 2]| (pt(at[0], at[1]), 0.0);

    // The corner nearest a point: (10, -10)'s, round by 4 mm; the other
    // three sharp, and the other square, which has none nearer, as it was.
    let rounded = agent.said(
        "round_corners",
        json!({"ids": [square, other], "radius": 4, "corners": [[9, -8]]}),
    );
    assert_eq!(rounded["objects"].as_array().map(Vec::len), Some(1), "{rounded}");
    assert_eq!(
        corners(&mut agent, square),
        vec![
            sharp([-10.0, -10.0]),
            sharp([-10.0, 10.0]),
            (pt(10.0, -10.0), 4.0),
            sharp([10.0, 10.0])
        ]
    );
    assert_eq!(corners(&mut agent, other).iter().filter(|(_, r)| *r > 0.0).count(), 0);
    agent.said("undo", json!({}));

    // By number along the outline, from its start: the first of each,
    // cut straight across, both squares.
    let first = outline(&mut agent, square).corner_points()[0];
    agent.said(
        "round_corners",
        json!({"ids": [square, other], "radius": 3, "kind": "chamfer", "corners": [0]}),
    );
    let cut = outline(&mut agent, square).corner_points();
    assert_eq!(cut.len(), 5, "{cut:?}");
    assert!(!cut.contains(&first));
    assert_eq!(outline(&mut agent, other).corner_points().len(), 5);
    agent.said("undo", json!({}));

    // Two at once, a point and a number; the rest of it as it was.
    agent.said(
        "round_corners",
        json!({"ids": [square], "radius": 2, "kind": "inverted", "corners": [[-10, 10], 1]}),
    );
    assert_eq!(outline(&mut agent, square).corner_points().len(), 2 + 2 * 2);
    agent.said("undo", json!({}));

    // A number that isn't one of its corners, or what isn't a corner at
    // all, is said.
    agent.refused(
        "round_corners",
        json!({"ids": [square], "radius": 2, "corners": [4]}),
        "corner 4",
    );
    agent.refused(
        "round_corners",
        json!({"ids": [square], "radius": 2, "corners": ["top"]}),
        "`corners`",
    );
    agent.refused(
        "round_corners",
        json!({"ids": [square], "radius": 2, "corners": [[1, 2, 3]]}),
        "`corners`",
    );
}

#[test]
fn outlines_are_put_right() {
    let mut agent = Agent::new("put-right");
    agent.start("outlines.svg", json!({}));
    let square = agent.square([0.0, 0.0], 20.0);
    let outline = |agent: &mut Agent, id: u64| {
        let object = agent.said("get_object", json!({"id": id, "outline": true}));
        object["path"].as_str().expect("its outline").to_string()
    };
    let sharp = outline(&mut agent, square);

    // Corners taken off: the same box, another outline.
    let rounded = agent.said("round_corners", json!({"ids": [square], "radius": 4}));
    assert_eq!(rounded["objects"][0]["bounds"], json!([-10.0, -10.0, 10.0, 10.0]));
    let round = outline(&mut agent, square);
    assert!(round != sharp && round.contains('C'), "{round}");
    agent.said("undo", json!({}));
    agent.said(
        "round_corners",
        json!({"ids": [square], "radius": 4, "kind": "chamfer"}),
    );
    let chamfered = outline(&mut agent, square);
    assert!(
        chamfered != sharp && chamfered != round && !chamfered.contains('C'),
        "{chamfered}"
    );
    agent.said("undo", json!({}));
    agent.refused(
        "round_corners",
        json!({"ids": [square], "radius": 0}),
        "more than nothing",
    );
    agent.refused(
        "round_corners",
        json!({"ids": [square], "radius": 2, "kind": "bevel"}),
        "round, inverted, chamfer",
    );
    let disc = agent.add(json!({"kind": "circle", "radius": 8}), json!({"kind": "fill"}));
    agent.refused(
        "round_corners",
        json!({"ids": [disc], "radius": 2}),
        "corner to take off",
    );

    // Pulled out of shape, each way; the same seed, the same way again.
    for how in [
        json!({"kind": "twist", "angle": 40}),
        json!({"kind": "pucker_bloat", "amount": -0.5}),
        json!({"kind": "zigzag", "size": 1, "ridges": 3}),
        json!({"kind": "tweak", "across": 2, "down": 2, "seed": 7}),
        json!({"kind": "free", "corners": [[-12, -10], [12, -10], [10, 10], [-10, 10]]}),
    ] {
        agent.said("distort_objects", json!({"ids": [square], "how": how}));
        assert_ne!(outline(&mut agent, square), sharp, "{how}");
        agent.said("undo", json!({}));
    }
    let rough = json!({"kind": "roughen", "size": 1, "detail": 5, "seed": 3});
    agent.said("distort_objects", json!({"ids": [square], "how": rough}));
    let first = outline(&mut agent, square);
    agent.said("undo", json!({}));
    agent.said(
        "distort_objects",
        json!({"ids": [square], "how": rough, "together": true}),
    );
    assert_eq!(outline(&mut agent, square), first);
    // Smoothed, a rough outline is drawn in fewer curves.
    let smoothed = agent.said("smooth_objects", json!({"ids": [square], "tolerance": 1}));
    assert_eq!(smoothed["objects"][0]["id"], square);
    assert!(outline(&mut agent, square).len() < first.len());
    agent.said("undo", json!({}));
    agent.said("undo", json!({}));
    assert_eq!(outline(&mut agent, square), sharp);
    agent.refused(
        "distort_objects",
        json!({"ids": [square], "how": {"kind": "melt"}}),
        "free, pucker_bloat",
    );
    agent.refused(
        "distort_objects",
        json!({"ids": [square], "how": {"kind": "twist", "angle": 10, "size": 2}}),
        "no setting `size`",
    );
    agent.refused(
        "distort_objects",
        json!({"ids": [square], "how": {"kind": "pucker_bloat", "amount": 5}}),
        "-2",
    );

    // Two lines joined by their nearest ends are one line of the first; one alone is closed.
    let run = json!({"kind": "run"});
    let a = agent.add(
        json!({"kind": "polygon", "points": [[30, 0], [40, 0], [40, 10]], "closed": false}),
        run.clone(),
    );
    let b = agent.add(json!({"kind": "line", "from": [40, 12], "to": [30, 20]}), run.clone());
    let joined = agent.said("join_objects", json!({"a": a, "b": b}));
    assert_eq!(joined["objects"][0]["bounds"], json!([30.0, 0.0, 40.0, 20.0]));
    assert!(agent.call("get_object", json!({"id": b})).is_err());
    assert_eq!(agent.said("get_object", json!({"id": a}))["closed"], false);
    agent.said("join_objects", json!({"a": a}));
    assert_eq!(agent.said("get_object", json!({"id": a}))["closed"], true);
    agent.refused("join_objects", json!({"a": a, "b": square}), "open lines");
    agent.refused("join_objects", json!({"a": a, "b": 999}), "no object 999");

    // What's too small to sew, and points an outline doesn't need, are cleared away.
    let speck = agent.square([-40.0, -40.0], 0.4);
    let cleaned = agent.said("clean_up", json!({}));
    assert_eq!(cleaned["specks"], 1, "{cleaned}");
    assert!(agent.call("get_object", json!({"id": speck})).is_err());
    let speck = agent.square([-40.0, -40.0], 0.4);
    let kept = agent.said("clean_up", json!({"specks": 0, "points": 0}));
    assert_eq!((&kept["specks"], &kept["points_fewer"]), (&json!(0), &json!(0)));
    assert!(agent.call("get_object", json!({"id": speck})).is_ok());
    // (Only those named, where some are.)
    assert_eq!(agent.said("clean_up", json!({"ids": [square]}))["specks"], 0);
}

#[test]
fn objects_are_taken_apart_and_lines_and_words_made_shapes() {
    let mut agent = Agent::new("apart");
    agent.start("apart.svg", json!({}));
    // Two squares drawn as one object are two pieces.
    let two = agent.add(
        json!({"kind": "path", "d": "M 0 0 L 10 0 L 10 10 L 0 10 Z M 20 0 L 30 0 L 30 10 L 20 10 Z"}),
        json!({"kind": "fill"}),
    );
    let pieces = agent.said("break_apart", json!({"ids": [two], "into": "pieces"}));
    assert_eq!(pieces["objects"].as_array().map(Vec::len), Some(2), "{pieces}");
    assert_eq!(pieces["objects"][1]["bounds"], json!([20.0, 0.0, 30.0, 10.0]));
    let whole = pieces["objects"][0]["id"].clone();
    agent.refused(
        "break_apart",
        json!({"ids": [whole], "into": "pieces"}),
        "all one piece",
    );
    agent.refused("break_apart", json!({"ids": [whole], "into": "steps"}), "appliqué");
    agent.refused("break_apart", json!({"ids": [whole], "into": "bits"}), "pieces (each");
    // An appliqué's three steps are three objects.
    let patch = agent.add(
        json!({"kind": "circle", "center": [0, 40], "radius": 12}),
        json!({"kind": "applique"}),
    );
    let steps = agent.said("break_apart", json!({"ids": [patch, whole], "into": "steps"}));
    assert_eq!(steps["objects"].as_array().map(Vec::len), Some(3), "{steps}");
    assert_eq!(steps["left_as_they_were"], json!([whole]));
    // A wide bar's stroke is a satin column of its own.
    let bar = agent.add(
        json!({"kind": "rect", "center": [0, -40], "width": 40, "height": 5}),
        json!({"kind": "fill"}),
    );
    let columns = agent.said("break_apart", json!({"ids": [bar], "into": "columns"}));
    assert!(
        (columns["objects"].as_array().expect("columns").iter()).all(|column| column["kind"] == "satin"),
        "{columns}"
    );

    // A letter in satin is its columns, each an object, in a group by
    // what it says, in the order its parts were asked for; and a column
    // has none to find in it.
    let letter = agent.said(
        "add_text",
        json!({"text": "I", "size": 30, "font": "graduate", "at": [60, 60], "thread": "#111111", "stitch": {"kind": "satin", "column": "auto"}}),
    );
    let letter = letter["objects"][0]["id"].as_u64().expect("its id");
    let parts = agent.said("get_object", json!({"id": letter}))["parts"].clone();
    let parts = parts.as_array().expect("its parts").clone();
    assert_eq!(parts.len(), 3, "{parts:?}");
    let turned: Vec<Value> = parts.iter().rev().cloned().collect();
    agent.said("update_object", json!({"id": letter, "order": turned}));
    let columns = agent.said("break_apart", json!({"ids": [letter], "into": "columns"}));
    let made = columns["objects"].as_array().expect("columns");
    assert_eq!(made.len(), 3, "{columns}");
    assert_eq!(made[0]["id"], json!(letter));
    for (k, (column, part)) in made.iter().zip(&turned).enumerate() {
        assert_eq!(column["kind"], "satin", "{column}");
        assert_eq!(column["name"], json!(format!("I {}", k + 1)));
        assert!(column.get("text").is_none(), "{column}");
        let (bounds, at) = (&column["bounds"], part.as_array().expect("a place"));
        let within = |low: usize, high: usize, of: usize| {
            let at = at[of].as_f64().unwrap();
            bounds[low].as_f64().unwrap() - 0.5 <= at && at <= bounds[high].as_f64().unwrap() + 0.5
        };
        assert!(within(0, 2, 0) && within(1, 3, 1), "{k}: {column} {part}");
    }
    agent.refused(
        "break_apart",
        json!({"ids": [letter], "into": "columns"}),
        "one column already",
    );

    // A line is made the shape it covers, as wide as it's said to be.
    let line = agent.add(
        json!({"kind": "line", "from": [-20, 70], "to": [20, 70]}),
        json!({"kind": "run"}),
    );
    let shaped = agent.said("outline_stroke", json!({"ids": [line], "width": 4}));
    assert_eq!(shaped["objects"][0]["kind"], "satin");
    let tall = shaped["objects"][0]["bounds"].clone();
    assert!(
        (tall[3].as_f64().unwrap() - tall[1].as_f64().unwrap() - 4.0).abs() < 0.2,
        "{tall}"
    );
    agent.refused("outline_stroke", json!({"ids": [line]}), "a shape already");
    // A shape too wide for satin is drawn in until it isn't.
    let wide = agent.add(
        json!({"kind": "rect", "center": [0, 100], "width": 60, "height": 20}),
        json!({"kind": "fill"}),
    );
    let narrowed = agent.said("narrow_to_satin", json!({"ids": [wide]}));
    assert_eq!(narrowed["objects"][0]["kind"], "satin");
    let now = narrowed["objects"][0]["bounds"].clone();
    assert!(now[3].as_f64().unwrap() - now[1].as_f64().unwrap() < 13.0, "{now}");
    agent.refused("narrow_to_satin", json!({"ids": [line]}), "too wide for satin");

    // Words: their case, the room before a letter, and made shapes and words again.
    let words = agent.said(
        "add_text",
        json!({"text": "Broidy", "size": 10, "font": "graduate", "thread": "#111111"}),
    );
    let text = words["objects"][0]["id"].as_u64().expect("its id");
    let wide = |row: &Value| row["bounds"][2].as_f64().unwrap() - row["bounds"][0].as_f64().unwrap();
    let was = wide(&words["objects"][0]);
    let upper = agent.said("adjust_text", json!({"id": text, "case": "upper"}));
    assert_eq!(upper["objects"][0]["text"]["text"], "BROIDY");
    let kerned = agent.said(
        "adjust_text",
        json!({"id": text, "case": "lower", "kerning": [{"at": 3, "by": 4}]}),
    );
    assert_eq!(kerned["objects"][0]["text"]["text"], "broidy");
    assert_eq!(kerned["kerning"], json!([{"at": 3, "by": 4.0}]));
    let spread = wide(&kerned["objects"][0]);
    let back = agent.said("adjust_text", json!({"id": text, "kerning": [{"at": 3, "by": 0}]}));
    assert_eq!(back["kerning"], json!([]));
    assert!(spread > wide(&back["objects"][0]) + 3.0, "{spread} {was}");
    agent.refused("adjust_text", json!({"id": text}), "`case`, `kerning`");
    agent.refused("adjust_text", json!({"id": text, "case": "shouting"}), "upper, lower");
    agent.refused(
        "adjust_text",
        json!({"id": text, "kerning": [{"at": 40, "by": 1}]}),
        "no character 40",
    );
    agent.refused("adjust_text", json!({"id": line, "case": "upper"}), "isn't lettering");

    let shapes = agent.said("text_to_shapes", json!({"ids": [text, line]}));
    assert_eq!(shapes["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(shapes["left_as_they_were"], json!([line]));
    assert!(shapes["objects"][0].get("text").is_none(), "{shapes}");
    agent.refused("adjust_text", json!({"id": text, "case": "upper"}), "isn't lettering");
    agent.refused("text_to_shapes", json!({"ids": [text]}), "None of them is lettering");
    // (A shape now: it's combined as shapes are.)
    agent.said("round_corners", json!({"ids": [text], "radius": 0.3}));
    let again = agent.said("text_to_shapes", json!({"ids": [text], "back": true}));
    assert_eq!(again["objects"][0]["text"]["text"], "broidy");
    agent.refused("text_to_shapes", json!({"ids": [line], "back": true}), "no words kept");

    // With `letters`, a letter an object, named by what it says, the
    // first of them the object there was; and each is lettering again
    // of its own letter.
    let apart = agent.said("text_to_shapes", json!({"ids": [text], "letters": true}));
    let made = apart["objects"].as_array().expect("the letters");
    let names: Vec<&str> = made.iter().filter_map(|letter| letter["name"].as_str()).collect();
    assert_eq!(names, ["b", "r", "o", "i", "d", "y"], "{apart}");
    assert_eq!(made[0]["id"], json!(text));
    assert!(made.iter().all(|letter| letter.get("text").is_none()));
    let one = made[2]["id"].clone();
    let again = agent.said("text_to_shapes", json!({"ids": [one], "back": true}));
    assert_eq!(again["objects"][0]["text"]["text"], "o");
    agent.refused(
        "text_to_shapes",
        json!({"ids": [line], "letters": true}),
        "no letters to tell apart",
    );
    agent.refused(
        "text_to_shapes",
        json!({"ids": [line], "letters": true, "back": true}),
        "one or the other",
    );
}

/// A drawing in flat colors: a red disc and a blue square on white.
fn logo() -> Vec<u8> {
    use resvg::tiny_skia::{Color, ColorU8, Pixmap};
    let (width, height) = (160u32, 80u32);
    let mut picture = Pixmap::new(width, height).expect("a picture");
    picture.fill(Color::WHITE);
    let pixels = picture.pixels_mut();
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (f64::from(x) - 40.0, f64::from(y) - 40.0);
            let shade = if dx.hypot(dy) < 25.0 {
                ColorU8::from_rgba(200, 16, 46, 255)
            } else if (100..140).contains(&x) && (20..60).contains(&y) {
                ColorU8::from_rgba(29, 78, 216, 255)
            } else {
                continue;
            };
            pixels[(y * width + x) as usize] = shade.premultiply();
        }
    }
    picture.encode_png().expect("a PNG")
}

#[test]
fn an_objects_stitches_are_read_and_set_by_hand() {
    let mut agent = Agent::new("by-hand");
    agent.start("hand.svg", json!({}));
    let line = agent.add(
        json!({"kind": "line", "from": [0, 0], "to": [10, 0]}),
        json!({"kind": "run", "length": 2.5}),
    );
    let read = agent.said("get_stitches", json!({"id": line}));
    assert_eq!(
        (&read["by_hand"], &read["stitches"]),
        (&json!(false), &json!(5)),
        "{read}"
    );
    let runs = read["runs"].as_array().expect("its runs").clone();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["points"][1], json!([2.5, 0.0]));
    assert!(runs[0].get("layers").is_none());

    // One needle point moved, and all of them given back: sewn as they say.
    let mut points = runs[0]["points"].clone();
    points[2] = json!([5, 3]);
    let set = agent.said("set_stitches", json!({"id": line, "runs": [points]}));
    assert_eq!(set, json!({"id": line, "by_hand": true, "stitches": 5}));
    let read = agent.said("get_stitches", json!({"id": line, "run": 0}));
    assert_eq!(
        (&read["by_hand"], &read["points"][2]),
        (&json!(true), &json!([5.0, 3.0]))
    );
    assert_eq!(agent.said("get_design", json!({}))["stitches"], 5);
    // Two lengths of thread, one of them underlay.
    let set = agent.said(
        "set_stitches",
        json!({"id": line, "runs": [
            {"points": [[0, 0], [5, 0], [10, 0]], "layers": [[0, "underlay"]]},
            [[10, 0], [5, 1], [0, 0]],
        ]}),
    );
    assert_eq!(set["stitches"], 6);
    let read = agent.said("get_stitches", json!({"id": line}));
    assert_eq!(read["runs"][0]["layers"], json!([[0, "underlay"]]));
    assert_eq!(read["runs"].as_array().map(Vec::len), Some(2));
    // Given back to the engine.
    let back = agent.said("set_stitches", json!({"id": line, "runs": null}));
    assert_eq!(back, json!({"id": line, "by_hand": false, "stitches": 5}));

    // A fill has more points than are said at once: run by run.
    let big = agent.square([0.0, 40.0], 60.0);
    let many = agent.said("get_stitches", json!({"id": big}));
    assert!(
        many["stitches"].as_u64() > Some(6000) && many["note"].is_string(),
        "{many}"
    );
    let first = many["runs"][0].as_u64().expect("how many the first has");
    let one = agent.said("get_stitches", json!({"id": big, "run": 0}));
    assert_eq!(one["points"].as_array().map(Vec::len), Some(first as usize));

    agent.refused("get_stitches", json!({"id": line, "run": 9}), "no run 9");
    agent.refused(
        "set_stitches",
        json!({"id": line, "runs": [[[0, 0]]]}),
        "two points or more",
    );
    agent.refused("set_stitches", json!({"id": 999, "runs": null}), "no object 999");
    let words = agent.said(
        "add_text",
        json!({"text": "A", "size": 10, "font": "graduate", "thread": "#111111"}),
    );
    let text = words["objects"][0]["id"].clone();
    agent.refused(
        "set_stitches",
        json!({"id": text, "runs": [[[0, 0], [1, 1]]]}),
        "make it a shape",
    );
}

#[test]
fn a_picture_is_laid_to_draw_over_and_made_shapes() {
    let mut agent = Agent::new("traced");
    agent.start("traced.svg", json!({}));
    std::fs::write(agent.path("logo.png"), logo()).expect("the picture's file");
    std::fs::write(agent.path("notes.txt"), "not a picture").expect("a file");

    // Laid in the hoop, with room to spare; or as wide as asked, where asked.
    let laid = agent.said("add_reference", json!({"picture": agent.path("logo.png")}));
    assert_eq!((&laid["reference"], &laid["name"]), (&json!(1), &json!("logo")));
    assert_eq!(laid["bounds"], json!([-45.0, -22.5, 45.0, 22.5]));
    let small = agent.said(
        "add_reference",
        json!({"picture": agent.path("logo.png"), "name": "Small", "width": 20, "center": [10, 30]}),
    );
    assert_eq!(small["bounds"], json!([0.0, 25.0, 20.0, 35.0]));
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["references"].as_array().map(Vec::len), Some(2), "{design}");
    assert_eq!(design["references"][1]["name"], "Small");
    assert_eq!(design["stitches"], 0);
    // Seen in the preview only where they're asked for: under the
    // stitches, as they lie.
    let bare = agent.call("preview", json!({"pixels": 256})).expect("a picture");
    let over = (agent.call("preview", json!({"pixels": 256, "references": true}))).expect("one with the pictures");
    assert_ne!(over[0]["data"], bare[0]["data"]);
    let about = |said: &[Value]| serde_json::from_str::<Value>(said[1]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        (&about(&bare)["references"], &about(&over)["references"]),
        (&json!(0), &json!(2))
    );
    assert!(about(&over)["note"].as_str().unwrap().contains("over the pictures"));
    // It's in the design's file: another server has it too.
    let mut other = Agent::new("traced-again");
    let again = other.said("get_design", json!({"design": agent.path("traced.svg")}));
    assert_eq!(again["references"], design["references"]);

    // Made shapes: a fill for each color, where the picture lies, and the picture stays.
    let traced = agent.said("trace_reference", json!({"reference": 1, "threads": 4}));
    let shapes = traced["objects"].as_array().expect("the shapes").clone();
    assert_eq!(shapes.len(), 2, "{traced}");
    assert_eq!(traced["threads"].as_array().map(Vec::len), Some(2));
    assert!(shapes.iter().all(|shape| shape["kind"] == "fill"));
    let across = |row: &Value| (row["bounds"][0].as_f64().unwrap(), row["bounds"][2].as_f64().unwrap());
    let (mut lefts, mut rights): (Vec<f64>, Vec<f64>) = shapes.iter().map(across).unzip();
    lefts.sort_by(f64::total_cmp);
    rights.sort_by(f64::total_cmp);
    // (The disc is 50 of the picture's 160 across, from 15: 90 mm wide, from -45.)
    assert!(
        (lefts[0] + 36.6).abs() < 1.0 && (rights[1] - 33.75).abs() < 1.0,
        "{traced}"
    );
    assert_eq!(
        agent.said("get_design", json!({}))["references"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    // With its ground, there's one more.
    agent.said("undo", json!({}));
    let grounded = agent.said("trace_reference", json!({"reference": 1, "ground": true}));
    assert_eq!(grounded["objects"].as_array().map(Vec::len), Some(3), "{grounded}");

    let left = agent.said("remove_reference", json!({"reference": 2}));
    assert_eq!(left["references"].as_array().map(Vec::len), Some(1));
    agent.refused("remove_reference", json!({"reference": 2}), "no picture 2");
    agent.refused("trace_reference", json!({"reference": 7}), "no picture 7");
    agent.refused(
        "trace_reference",
        json!({"reference": 1, "threads": 40}),
        "from 2 to 16",
    );
    let (notes, gone) = (agent.path("notes.txt"), agent.path("gone.png"));
    agent.refused("add_reference", json!({"picture": notes}), "isn't a picture");
    agent.refused("add_reference", json!({"picture": gone}), "couldn't be read");
}

#[test]
fn the_whole_design_is_made_simpler_fitted_and_repeated() {
    let mut agent = Agent::new("whole-design");
    agent.start("all.svg", json!({"hoop": {"width": 100, "height": 100}}));
    let fill = json!({"kind": "fill"});
    let shape = |center: [f64; 2], side: f64| json!({"kind": "rect", "center": center, "width": side, "height": side});
    let add = |agent: &mut Agent, shape: Value, thread: &str| {
        let added = agent.said("add_shape", json!({"shape": shape, "stitch": fill, "thread": thread}));
        added["objects"][0]["id"].as_u64().expect("its id")
    };
    let a = add(&mut agent, shape([0.0, 0.0], 20.0), "#c8102e");
    add(&mut agent, shape([15.0, 0.0], 20.0), "#c8102e");
    add(&mut agent, shape([0.0, 30.0], 10.0), "#c9112f");
    add(&mut agent, shape([-30.0, -30.0], 1.0), "#1d4ed8");

    // Each part only where it's asked for.
    agent.refused("simplify_design", json!({}), "Say what to make simpler");
    let small = agent.said("simplify_design", json!({"smallest": 2}));
    assert_eq!(
        (&small["too_small"], &small["objects_left"]),
        (&json!(1), &json!(3)),
        "{small}"
    );
    let fewer = agent.said("simplify_design", json!({"threads": 1}));
    assert_eq!(fewer["threads_fewer"], 1, "{fewer}");
    assert_eq!(
        agent.said("get_design", json!({}))["threads"].as_array().map(Vec::len),
        Some(1)
    );
    let united = agent.said("simplify_design", json!({"unite": "alike"}));
    assert_eq!(
        (&united["shapes_united"], &united["objects_left"]),
        (&json!(1), &json!(2)),
        "{united}"
    );
    agent.refused("simplify_design", json!({"unite": "all"}), "off, alike, same_thread");

    // As big as goes in the hoop, in its middle.
    let fitted = agent.said("fit_in_hoop", json!({}));
    let ends = |design: &Value, k: usize| -> Vec<f64> {
        (design["objects"].as_array().expect("objects").iter())
            .map(|object| object["bounds"][k].as_f64().expect("a number"))
            .collect()
    };
    let least = |of: Vec<f64>| of.into_iter().fold(f64::INFINITY, f64::min);
    let most = |of: Vec<f64>| of.into_iter().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (least(ends(&fitted, 1)) + 45.0).abs() < 0.01 && (most(ends(&fitted, 3)) - 45.0).abs() < 0.01,
        "{fitted}"
    );
    agent.said("fit_in_hoop", json!({"spare": 20}));
    let tighter = agent.said("get_design", json!({}));
    assert!((most(ends(&tighter, 3)) - 30.0).abs() < 0.01, "{tighter}");
    agent.refused("fit_in_hoop", json!({"spare": 60}), "no room in the hoop");
    agent.said("undo", json!({}));
    agent.said("undo", json!({}));

    // Copies in a row, each a step from the one before; and round a ring.
    let _ = a;
    let dot = agent.add(
        json!({"kind": "circle", "center": [-40, -40], "radius": 2}),
        json!({"kind": "fill"}),
    );
    let row = agent.said("repeat_objects", json!({"ids": [dot], "copies": 3, "move": [10, 0]}));
    let copies = row["objects"].as_array().expect("the copies");
    assert_eq!(copies.len(), 3);
    assert_eq!(copies[2]["bounds"], json!([-12.0, -42.0, -8.0, -38.0]));
    let ring = agent.said(
        "repeat_objects",
        json!({"ids": [dot], "copies": 3, "rotate": 90, "about": [0, 0]}),
    );
    assert_eq!(ring["objects"][1]["bounds"], json!([38.0, 38.0, 42.0, 42.0]));
    agent.refused(
        "repeat_objects",
        json!({"ids": [dot], "copies": 3}),
        "how each copy differs",
    );
    agent.refused(
        "repeat_objects",
        json!({"ids": [dot], "copies": 0, "move": [1, 0]}),
        "from 1 to 1000",
    );

    // A swatch for a cloth is a design of its own.
    let swatch = agent.said(
        "new_swatch",
        json!({"design": agent.path("swatch.svg"), "fabric": "knit"}),
    );
    assert_eq!((&swatch["name"], &swatch["fabric"]), (&json!("Swatch"), &json!("knit")));
    assert!(
        swatch["objects"].as_array().is_some_and(|objects| objects.len() > 10),
        "{swatch}"
    );
    assert_eq!(swatch["threads"].as_array().map(Vec::len), Some(1));
    let there = agent.path("swatch.svg");
    agent.refused("new_swatch", json!({"design": there}), "there already");
}

#[test]
fn a_satin_column_is_cut_across_by_the_scissors_and_rubbed_across_by_the_eraser() {
    let mut agent = Agent::new("column-cut");
    agent.start("column-cut.svg", json!({}));
    // A column 4 mm wide between two sides, with a rung across it.
    let column = |agent: &mut Agent, y: f64| -> u64 {
        let d = format!(
            "M -20 {} L 20 {} M -20 {} L 20 {} M -10 {} L -10 {}",
            y - 2.0,
            y - 2.0,
            y + 2.0,
            y + 2.0,
            y - 2.6,
            y + 2.6
        );
        agent.add(
            json!({"kind": "path", "d": d}),
            json!({"kind": "satin", "column": "rails"}),
        )
    };
    let sides = |agent: &mut Agent, id: &Value| -> String {
        let object = agent.said("get_object", json!({"id": id, "outline": true}));
        object["path"].as_str().unwrap_or_default().to_string()
    };

    // The scissors cut it across, both sides at once: two columns.
    let cut_one = column(&mut agent, -20.0);
    let cut = agent.said("snip", json!({"at": [5, -19]}));
    assert_eq!(cut["cut_at"], json!([5.0, -20.0]), "{cut}");
    assert_eq!(cut["cut_across"], json!([[5.0, -22.0], [5.0, -18.0]]), "{cut}");
    let pieces = cut["objects"].as_array().expect("the pieces").clone();
    assert_eq!(pieces.len(), 2, "{cut}");
    assert_eq!(pieces[0]["id"], cut_one);
    for piece in &pieces {
        assert_eq!(piece["kind"], "satin", "{piece}");
        let got = agent.said("get_object", json!({"id": piece["id"]}));
        assert_eq!(got["stitch"]["column"], "rails", "{got}");
    }
    assert_eq!(pieces[0]["bounds"][2], 5.0, "{cut}");
    assert_eq!(pieces[1]["bounds"][0], 5.0, "{cut}");
    // Each piece its two sides, cut at the same place, and the rung
    // with the first.
    assert_eq!(
        sides(&mut agent, &pieces[0]["id"]),
        "M -20 -22 L 5 -22 M -20 -18 L 5 -18 M -10 -22.6 L -10 -17.4"
    );
    assert_eq!(sides(&mut agent, &pieces[1]["id"]), "M 5 -22 L 20 -22 M 5 -18 L 20 -18");

    // The eraser across another: the stretch under it gone from both
    // sides, a column either side.
    let rubbed_one = column(&mut agent, 20.0);
    let rubbed = agent.said(
        "erase",
        json!({"along": [[0, 10], [0, 30]], "size": 3, "ids": [rubbed_one]}),
    );
    let left = rubbed["objects"].as_array().expect("what's left").clone();
    assert_eq!(left.len(), 2, "{rubbed}");
    assert_eq!(left[0]["id"], rubbed_one);
    assert_eq!(left[0]["bounds"][2], -1.5, "{rubbed}");
    assert_eq!(left[1]["bounds"][0], 1.5, "{rubbed}");
    assert!(left.iter().all(|piece| piece["kind"] == "satin"), "{rubbed}");
    // Only grazing its side: nothing was rubbed out.
    agent.refused(
        "erase",
        json!({"along": [[-15, 17.5], [15, 17.5]], "size": 2, "ids": [rubbed_one]}),
        "Nothing was rubbed out",
    );
}

#[test]
fn a_fills_rows_are_aimed_and_lines_are_rubbed_out_cut_and_measured() {
    let mut agent = Agent::new("aimed");
    agent.start("aimed.svg", json!({}));
    let square = agent.square([0.0, 0.0], 30.0);
    let line = agent.add(
        json!({"kind": "line", "from": [-30, 40], "to": [30, 40]}),
        json!({"kind": "run"}),
    );
    let stitch = |agent: &mut Agent, id: u64| agent.said("get_object", json!({"id": id}))["stitch"].clone();

    // Rows turned, laid along a line of a shape, and straight again.
    agent.said("aim_fill", json!({"ids": [square], "angle": 30}));
    assert_eq!(stitch(&mut agent, square)["angle"], 30.0);
    let waved = agent.said("aim_fill", json!({"ids": [square, line], "rows": "wave"}));
    assert_eq!(waved["left_as_they_were"], json!([line]));
    assert!(
        stitch(&mut agent, square)["guide"].is_string(),
        "{}",
        stitch(&mut agent, square)
    );
    agent.said("aim_fill", json!({"ids": [square], "rows": "straight"}));
    assert!(stitch(&mut agent, square).get("guide").is_none());
    // A line of one's own: the rows follow it, and their angle goes with it.
    agent.said("aim_fill", json!({"ids": [square], "along": "M -15 0 Q 0 -8 15 0"}));
    let aimed = stitch(&mut agent, square);
    assert!(
        aimed["guide"].as_str().is_some_and(|guide| guide.contains('Q')),
        "{aimed}"
    );
    assert_eq!(aimed["angle"], 0.0);
    agent.refused("aim_fill", json!({"ids": [square]}), "one way for the rows");
    agent.refused(
        "aim_fill",
        json!({"ids": [square], "angle": 10, "rows": "arc"}),
        "one way for the rows",
    );
    agent.refused("aim_fill", json!({"ids": [square], "rows": "zig"}), "straight, arc");
    agent.refused(
        "aim_fill",
        json!({"ids": [line], "angle": 10}),
        "None of them is a fill",
    );
    agent.refused("aim_fill", json!({"ids": [square], "along": "M 0 0"}), "no line in it");

    // A drawing becomes the motif of the shape named with it, and goes.
    let zig = agent.add(
        json!({"kind": "polygon", "points": [[50, 0], [52, 3], [54, 0]], "closed": false}),
        json!({"kind": "run"}),
    );
    let motif = agent.said("use_as_motif", json!({"ids": [square, zig]}));
    assert_eq!(
        (&motif["objects"][0]["id"], &motif["objects"][0]["kind"]),
        (&json!(square), &json!("motif"))
    );
    assert!(agent.call("get_object", json!({"id": zig})).is_err());
    agent.refused("use_as_motif", json!({"ids": [square]}), "Name the drawing");

    // The eraser cuts a line in two where it passes, and a hole in a shape.
    let rubbed = agent.said("erase", json!({"along": [[0, 35], [0, 45]], "size": 4}));
    let pieces = rubbed["objects"].as_array().expect("what's left");
    assert_eq!(pieces.len(), 2, "{rubbed}");
    assert_eq!(pieces[0]["id"], line);
    assert_eq!(pieces[0]["bounds"][2], -2.0);
    assert_eq!(pieces[1]["bounds"][0], 2.0);
    agent.refused(
        "erase",
        json!({"along": [[80, 80]], "size": 2}),
        "Nothing was rubbed out",
    );
    agent.refused("erase", json!({"along": [[0, 0]], "size": 0}), "more than nothing");
    // (Only those named, where some are.)
    agent.refused(
        "erase",
        json!({"along": [[0, 0]], "size": 4, "ids": [line]}),
        "Nothing was rubbed out",
    );

    // Scissors cut the outline nearest: an open line in two, the piece cut off a new object.
    let cut = agent.said("snip", json!({"at": [-16, 40.4]}));
    assert_eq!(cut["cut_at"], json!([-16.0, 40.0]));
    assert_eq!(cut["objects"].as_array().map(Vec::len), Some(2), "{cut}");
    assert_eq!(cut["objects"][0]["bounds"][2], -16.0);
    agent.refused("snip", json!({"at": [80, 80]}), "no outline to cut");

    // What the thread does after an object.
    let after = agent.said("set_after", json!({"id": line, "after": "jump"}));
    assert_eq!(after["after"], "jump");
    assert_eq!(agent.said("get_object", json!({"id": line}))["carry_after"], "jump");
    agent.said(
        "set_after",
        json!({"id": line, "after": "run", "along": [[-20, 45], [-10, 45]]}),
    );
    let carried = agent.said("get_object", json!({"id": line}));
    assert!(
        carried["carry_after"]["along"].is_array() || carried["carry_after"]["along"].is_string(),
        "{carried}"
    );
    agent.said("set_after", json!({"id": line, "after": "stop"}));
    assert_eq!(agent.said("get_object", json!({"id": line}))["stop_after"], true);
    // Or left to the plan again, with nothing said of it.
    let planned = agent.said("set_after", json!({"id": line, "after": "planned"}));
    assert_eq!(planned["after"], "planned");
    let left = agent.said("get_object", json!({"id": line}));
    assert!(
        ["trim_after", "stop_after", "carry_after"]
            .iter()
            .all(|said| left.get(said).is_none()),
        "{left}"
    );

    // Where sewing starts and ends: each taken to the nearest place on
    // the outline; null leaves it to the plan again.
    let near = |said: &Value, x: f64, y: f64| {
        let at = |k: usize| said[k].as_f64().unwrap_or(f64::NAN);
        (at(0) - x).abs() < 1e-6 && (at(1) - y).abs() < 1e-6
    };
    agent.said(
        "update_object",
        json!({"id": square, "start": [20, 3], "end": [-4, -18]}),
    );
    let ends = agent.said("get_object", json!({"id": square}));
    assert!(
        near(&ends["start"], 15.0, 3.0) && near(&ends["end"], -4.0, -15.0),
        "{ends}"
    );
    agent.said("update_object", json!({"id": square, "start": null}));
    let ends = agent.said("get_object", json!({"id": square}));
    assert!(ends.get("start").is_none() && near(&ends["end"], -4.0, -15.0), "{ends}");
    agent.refused("update_object", json!({"id": square, "end": [1]}), "a pair of numbers");

    // An object sewn in more than one part says where each is, in the
    // order they're sewn, and is sewn in the order it's told.
    let added = agent.said(
        "add_shape",
        json!({
            "shape": {"kind": "path", "d": "M 40 0 L 60 0 M 40 10 L 60 10 M 40 20 L 60 20"},
            "stitch": {"kind": "run"},
            "thread": "#1D2F5F",
        }),
    );
    let lines = added["objects"][0]["id"].clone();
    assert!(lines.is_u64(), "{added}");
    let rows = |agent: &mut Agent| -> Vec<f64> {
        let object = agent.said("get_object", json!({"id": lines}));
        let parts = object["parts"].as_array().cloned().unwrap_or_default();
        parts.iter().map(|part| part[1].as_f64().unwrap_or(f64::NAN)).collect()
    };
    // (Left to the plan, they're sewn from where the needle is.)
    let planned = rows(&mut agent);
    assert_eq!(planned.len(), 3, "{planned:?}");
    for order in [[20, 0, 10], [10, 20, 0], [0, 10, 20]] {
        let places: Vec<Value> = order.iter().map(|y| json!([50, y])).collect();
        agent.said("update_object", json!({"id": lines, "order": places}));
        assert_eq!(rows(&mut agent), order.map(f64::from));
    }
    let kept = agent.said("get_object", json!({"id": lines}));
    assert_eq!(kept["order"].as_array().map(Vec::len), Some(3), "{kept}");
    agent.said("update_object", json!({"id": lines, "order": null}));
    assert_eq!(rows(&mut agent), planned);
    assert!(agent.said("get_object", json!({"id": lines})).get("order").is_none());
    agent.refused(
        "update_object",
        json!({"id": lines, "order": [[1]]}),
        "a list of places",
    );
    agent.refused(
        "set_after",
        json!({"id": line, "after": "tie"}),
        "trim, jump, run, stop",
    );
    agent.refused(
        "set_after",
        json!({"id": line, "after": "trim", "along": [[0, 0], [1, 1]]}),
        "only with",
    );

    // A tape from one place to another; its ends taken to the design's points.
    let measured = agent.said("measure", json!({"from": [0, 0], "to": [30, 40]}));
    assert_eq!(
        (&measured["distance"], &measured["width"], &measured["height"]),
        (&json!(50.0), &json!(30.0), &json!(40.0))
    );
    assert_eq!(measured["angle"], 53.13);
    let snapped = agent.said(
        "measure",
        json!({"from": [-14.6, -15.3], "to": [15.2, -14.8], "snap": 1}),
    );
    assert_eq!(
        (&snapped["from"], &snapped["to"]),
        (&json!([-15.0, -15.0]), &json!([15.0, -15.0]))
    );
    assert_eq!((&snapped["distance"], &snapped["angle"]), (&json!(30.0), &json!(0.0)));
    agent.refused("measure", json!({"from": [0, 0]}), "needs `to`");
}

/// A host with its designs in a list, as an app has them: each with a
/// number that goes up when it changes, and what it was before.
#[derive(Default)]
struct Shelf {
    designs: Vec<(String, Design, u64, Vec<Design>)>,
    front: Option<String>,
    /// What it holds: the least, unless a test says more.
    holds: crate::Holds,
    /// What was taken back, to make again.
    again: Vec<(String, Design)>,
    picked: Vec<(String, Vec<ObjectId>)>,
    /// Each design's file, once it has one.
    files: Vec<(String, PathBuf)>,
    /// The shapes downloaded in it from the catalog.
    shapes: Vec<broidy_engine::shapes::catalog::CatalogShape>,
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
        let whole = shelf.holds.whole;
        let kept = shelf.designs.iter_mut().find(|kept| kept.0 == id).ok_or("gone")?;
        let before = std::mem::replace(&mut kept.1, design.clone());
        // (As an app that has no place for everything: it keeps no notes.)
        if !whole {
            kept.1.notes.clear();
        }
        kept.3.push(before);
        kept.2 += 1;
        shelf.again.retain(|(of, _)| of != id);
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
        let before = kept.3.pop().ok_or("There's nothing to take back.")?;
        let was = std::mem::replace(&mut kept.1, before);
        kept.2 += 1;
        shelf.again.push((id.to_string(), was));
        Ok(())
    }

    fn holds(&self) -> crate::Holds {
        self.0.lock().expect("the shelf").holds
    }

    fn shapes(&self) -> Vec<broidy_engine::shapes::catalog::CatalogShape> {
        self.0.lock().expect("the shelf").shapes.clone()
    }

    fn name_for(&self, design: &Design, id: ObjectId) -> Option<String> {
        // (In its own words: what it is, and how many objects there are.)
        let object = design.object(id)?;
        Some(format!("{} nº {}", object.stitch.kind(), design.objects.len()))
    }

    fn smart_names(&self, design: &Design, kind: &str) -> Option<(String, std::collections::BTreeMap<String, String>)> {
        // (In its own words, as it names its own flowers: "Flor 2", "Pétala 3";
        // and its eyes, a pair's by the side: "Íris do olho esquerdo".)
        let (called, parts): (&str, &[(&str, &str)]) = match kind {
            "flower" => (
                "Flor",
                &[
                    ("leaf", "Folha"),
                    ("stem", "Caule"),
                    ("petal", "Pétala"),
                    ("center", "Miolo"),
                    ("border", "Borda"),
                ],
            ),
            "eye" => (
                "Olho",
                &[
                    ("sclera", "Esclera"),
                    ("iris", "Íris"),
                    ("pupil", "Pupila"),
                    ("outline", "Contorno"),
                    ("highlight", "Brilho"),
                    ("highlight_2", "Brilho 2"),
                    ("left", "{} do olho esquerdo"),
                    ("right", "{} do olho direito"),
                ],
            ),
            _ => return None,
        };
        let name = format!("{called} {}", design.groups.len() + 1);
        let parts = parts.iter().map(|(part, name)| (part.to_string(), name.to_string()));
        Some((name, parts.collect()))
    }

    fn redo(&self, id: &str) -> Result<(), String> {
        let mut shelf = self.0.lock().expect("the shelf");
        let last = (shelf.again.iter())
            .rposition(|(of, _)| of == id)
            .ok_or("There's nothing to make again.")?;
        let (_, again) = shelf.again.remove(last);
        let kept = shelf.designs.iter_mut().find(|kept| kept.0 == id).ok_or("gone")?;
        let before = std::mem::replace(&mut kept.1, again);
        kept.3.push(before);
        kept.2 += 1;
        Ok(())
    }

    fn picked(&self, id: &str) -> Result<Vec<ObjectId>, String> {
        let shelf = self.0.lock().expect("the shelf");
        let picked = shelf.picked.iter().find(|(of, _)| of == id);
        Ok(picked.map(|(_, ids)| ids.clone()).unwrap_or_default())
    }

    fn pick(&self, id: &str, ids: &[ObjectId]) -> Result<(), String> {
        let mut shelf = self.0.lock().expect("the shelf");
        shelf.picked.retain(|(of, _)| of != id);
        shelf.picked.push((id.to_string(), ids.to_vec()));
        Ok(())
    }

    fn open(&self, file: &std::path::Path) -> Result<(String, Vec<String>), String> {
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        let name = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
        let (design, notes) =
            broidy_engine::io::design_from_svg(&bytes, name, &Default::default()).map_err(|e| e.to_string())?;
        let id = self.create(&design)?;
        let mut shelf = self.0.lock().expect("the shelf");
        shelf.files.push((id.clone(), file.to_path_buf()));
        Ok((id, notes))
    }

    fn save(&self, id: &str, to: Option<&std::path::Path>) -> Result<PathBuf, String> {
        let mut shelf = self.0.lock().expect("the shelf");
        let kept = shelf.designs.iter().find(|kept| kept.0 == id).ok_or("gone")?;
        let svg = broidy_engine::io::design_to_svg(&kept.1);
        let its = shelf
            .files
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, file)| file.clone());
        let file = to
            .map(std::path::Path::to_path_buf)
            .or(its)
            .ok_or("It has no file yet: say where to keep it, with `path`.")?;
        std::fs::write(&file, svg).map_err(|e| e.to_string())?;
        shelf.files.retain(|(of, _)| of != id);
        shelf.files.push((id.to_string(), file.clone()));
        Ok(file)
    }
}

#[test]
fn the_shapes_downloaded_in_an_app_are_listed_and_added_as_the_app_adds_them() {
    use broidy_engine::model::{SatinColumn, Stitch};
    use broidy_engine::shapes::catalog::Catalog;
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog =
        Catalog::read(&std::fs::read(here.join("../shapes/index.json")).expect("the catalog")).expect("a catalog");
    let app = App::default();
    app.0.lock().expect("the shelf").shapes = (["fish", "round-badge-2", "christmas-tree-1"].iter())
        .map(|id| catalog.shape(id).expect("in the catalog").clone())
        .collect();
    let mut fonts = broidy_engine::text::Fonts::new();
    fonts.add(std::fs::read(here.join("../fonts/oswald.ttf")).expect("a font"));
    let mut agent = Agent::new("downloaded");
    agent.session = Session::hosted(Box::new(app.clone()), fonts, &[]);
    agent.said(
        "new_design",
        json!({"name": "Shapes", "hoop": {"width": 100, "height": 100}}),
    );
    agent.design = Some("d1".into());

    // Listed with the ready ones: what each is called, its group in
    // the catalog, and what it is: an outline, an emblem, or a drawing
    // of lines, with the size it was drawn at.
    let listed = agent.said("list_shapes", json!({}));
    assert!(
        listed["basic"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|id| id == "circle"))
    );
    let downloaded = listed["downloaded"].as_array().expect("the ones downloaded").clone();
    assert_eq!(downloaded.len(), 3, "{listed}");
    assert_eq!(
        downloaded[0],
        json!({"id": "fish", "name": "Fish", "group": "animals", "kind": "outline"})
    );
    assert_eq!(downloaded[1]["kind"], "emblem");
    assert_eq!(
        downloaded[2],
        json!({"id": "christmas-tree-1", "name": "Christmas tree 1", "group": "christmas", "kind": "lines", "drawn_size": 187.8})
    );
    let alone = agent.said("list_shapes", json!({"group": "downloaded"}));
    assert_eq!(
        (
            alone.as_object().map(|groups| groups.len()),
            alone["downloaded"].as_array().map(Vec::len)
        ),
        (Some(1), Some(3))
    );

    // An outline is added as a ready one is: the size and stitch said.
    let fish = agent.said(
        "add_shape",
        json!({"shape": {"kind": "ready", "id": "fish", "size": 30}, "stitch": {"kind": "fill"}, "thread": "#204080"}),
    );
    assert_eq!(fish["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(fish["objects"][0]["kind"], "fill");

    // A drawing of lines is its lines, sewn where they're drawn: at the
    // size drawn, or nine tenths of the hoop where it hasn't room for
    // that (as here), or the size said.
    let tree = agent.said(
        "add_shape",
        json!({"shape": {"kind": "ready", "id": "christmas-tree-1"}, "thread": "#004d32"}),
    );
    let design = || app.0.lock().expect("the shelf").designs[0].1.clone();
    let id = |said: &Value, at: usize| ObjectId(said["objects"][at]["id"].as_u64().expect("its id"));
    let added = design().object(id(&tree, 0)).expect("the tree").clone();
    assert_eq!(added.stitch, Stitch::Manual);
    let bounds = added.path.tight_bounds();
    assert!(
        (bounds.height() - 90.0).abs() < 0.1 && bounds.center().length() < 0.1,
        "{bounds:?}"
    );
    let smaller = agent.said(
        "add_shape",
        json!({"shape": {"kind": "ready", "id": "christmas-tree-1", "size": 40, "center": [10, 0]}, "stitch": {"kind": "run"}, "thread": "#004d32"}),
    );
    let added = design().object(id(&smaller, 0)).expect("the tree").clone();
    assert!(matches!(added.stitch, Stitch::Run(_)));
    let bounds = added.path.tight_bounds();
    assert!(
        (bounds.height() - 40.0).abs() < 0.1 && (bounds.center().x - 10.0).abs() < 0.1,
        "{bounds:?}"
    );

    // An emblem is its circle, its words on their arcs (what's said, or
    // YOUR TEXT) and its ring: seven tenths of the hoop across where no
    // size is said, a group by its name.
    let badge = agent.said(
        "add_shape",
        json!({"shape": {"kind": "ready", "id": "round-badge-2", "text": "BROIDY"}, "thread": "#c8102e"}),
    );
    let ids: Vec<ObjectId> = (0..4).map(|at| id(&badge, at)).collect();
    assert_eq!(badge["objects"].as_array().map(Vec::len), Some(4), "{badge}");
    let design = design();
    let parts: Vec<&broidy_engine::model::Object> = ids.iter().map(|id| design.object(*id).expect("a part")).collect();
    assert!(matches!(&parts[0].stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Centerline));
    for words in &parts[1..3] {
        assert_eq!(words.lettering.as_ref().map(|set| set.text.as_str()), Some("BROIDY"));
    }
    assert!((parts[3].path.tight_bounds().width() - 70.0).abs() < 0.1);
    assert_eq!(design.groups.len(), 1);
    assert_eq!(design.groups[0].name, "Round badge 2");
    assert!(parts.iter().all(|part| part.group == Some(design.groups[0].id)));

    // One the app hasn't is none.
    let missing = agent.call(
        "add_shape",
        json!({"shape": {"kind": "ready", "id": "rocket", "size": 20}, "stitch": {"kind": "fill"}, "thread": "#000000"}),
    );
    assert!(missing.unwrap_err().contains("list_shapes"));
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
    // Where the least is held: what needs no more of a design than its
    // objects, their outlines, stitches and threads. Shapes made of
    // shapes are among it; what needs its cloth, its pictures, a
    // machine, a file or needle points kept as they were set isn't.
    assert_eq!(tools.len(), 49);
    for there in ["combine_shapes", "cut_objects", "get_stitches", "erase", "measure"] {
        assert!(names.contains(&there), "{there} isn't offered");
    }
    for gone in [
        "redo",
        "list_machines",
        "new_swatch",
        "trace_reference",
        "set_stitches",
        "save_design",
        "get_selection",
        "add_flower",
        "update_flower",
        "add_eye",
        "update_eye",
        "unlink_eye_pair",
        "convert_to_paths",
    ] {
        assert!(!names.contains(&gone), "{gone} is offered");
    }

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

    // A border, or an outline, sewn round it is called what the app
    // calls a new object of its stitch.
    let border = agent.said("add_border", json!({"design": "d1", "ids": [id]}));
    assert_eq!(border["objects"][0]["name"], "border nº 2");
    let outline = agent.said("add_outline", json!({"design": "d1", "ids": [id]}));
    assert_eq!(outline["objects"][0]["name"], "run nº 3");
    agent.said("undo", json!({"design": "d1"}));
    agent.said("undo", json!({"design": "d1"}));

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

#[test]
fn a_host_that_holds_more_is_offered_more() {
    let app = App::default();
    let holds = crate::Holds {
        whole: true,
        files: true,
        arranged: false,
        picks: true,
        window: false,
    };
    app.0.lock().expect("the shelf").holds = holds;
    let mut agent = Agent::new("hosted-whole");
    agent.session = Session::hosted(Box::new(app.clone()), broidy_engine::text::Fonts::new(), &[]);

    // What it's told of: the app's designs still, and the files and the picking it has.
    let hello = agent.ask("initialize", json!({"protocolVersion": LEGACY[0], "capabilities": {}}));
    let told = hello["result"]["instructions"].as_str().expect("instructions");
    assert!(
        told.contains("list_designs") && told.contains("open_design") && told.contains("get_selection"),
        "{told}"
    );
    let listed = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools").clone();
    let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert_eq!(names[0], "list_designs");
    let more = [
        "export",
        "add_photo",
        "redo",
        "list_machines",
        "open_design",
        "save_design",
        "get_selection",
        "select_objects",
    ];
    for there in more {
        assert!(names.contains(&there), "{there} isn't offered");
    }
    // (A file is opened, not made a design in a file of its own; and
    // there are no layers or groups to see there.)
    for gone in ["import_design", "add_layer", "move_to_layer", "group_objects"] {
        assert!(!names.contains(&gone), "{gone} is offered");
    }
    for tool in &tools {
        let has = tool["inputSchema"]["properties"].as_object().expect("properties");
        let text = tool.to_string();
        assert!(
            !text.contains("path of its SVG") && !text.contains("`group` or `layer`"),
            "{text}"
        );
        // (The shapes' groups are another thing, there to list them by.)
        let shapes = tool["name"] == "list_shapes";
        assert!(
            !has.contains_key("layer") && has.contains_key("group") == shapes,
            "{text}"
        );
    }
    assert_eq!(crate::offered_with(Some(holds)).len(), tools.len());
    assert!(tools.len() > crate::offered(true).len());
    assert!(crate::offered(false).len() > tools.len());
    // The whole of a design is held: shapes are made of shapes there, and the rest.
    for there in [
        "combine_shapes",
        "round_corners",
        "text_to_shapes",
        "get_stitches",
        "add_reference",
        "trace_reference",
        "simplify_design",
        "new_swatch",
        "aim_fill",
        "erase",
        "snip",
        "measure",
    ] {
        assert!(names.contains(&there), "{there} isn't offered");
    }
    assert_eq!((tools.len(), crate::offered(false).len()), (62, 71));
    // One that shows layers and groups too has their tools besides, and
    // `group` and `layer` wherever objects are named; and, holding the
    // whole of a design with its groups, the flower's and the eye's.
    let arranged = crate::Holds {
        arranged: true,
        ..holds
    };
    let with = crate::offered_with(Some(arranged));
    assert_eq!(with.len(), 75);
    for there in [
        "add_layer",
        "update_layer",
        "remove_layer",
        "move_to_layer",
        "group_objects",
        "update_group",
        "ungroup_objects",
        "add_flower",
        "update_flower",
        "add_eye",
        "update_eye",
        "unlink_eye_pair",
        "convert_to_paths",
    ] {
        assert!(with.iter().any(|tool| tool.name == there), "{there} isn't offered");
    }

    // All that a design says is kept there.
    let started = agent.said(
        "new_design",
        json!({"name": "Rose", "hoop": {"width": 130, "height": 180}, "fabric": "knit"}),
    );
    assert_eq!((&started["design"], &started["fabric"]), (&json!("d1"), &json!("knit")));
    let machines = agent.said("list_machines", json!({}));
    let maker = machines["brands"][0]["brand"].as_str().expect("a maker").to_string();
    let machine = agent.said("list_machines", json!({"brand": maker}))["machines"][0]["id"].clone();
    let set = agent.said(
        "set_design",
        json!({"design": "d1", "name": "Rosa", "notes": "for the jacket", "machine": machine}),
    );
    assert_eq!(
        (&set["name"], &set["notes"], &set["machine"]),
        (&json!("Rosa"), &json!("for the jacket"), &machine)
    );

    // What's picked on its screen is read, and set.
    let shape = json!({"kind": "circle", "radius": 10});
    let fill = json!({"design": "d1", "shape": shape, "stitch": {"kind": "fill"}, "thread": "#c8102e"});
    let one = agent.said("add_shape", fill.clone())["objects"][0]["id"].clone();
    let two = agent.said("add_shape", fill)["objects"][0]["id"].clone();
    assert_eq!(
        agent.said("get_selection", json!({"design": "d1"}))["selected"],
        json!([])
    );
    let picked = agent.said("select_objects", json!({"design": "d1", "ids": [two]}));
    assert_eq!(picked["selected"], json!([two]));
    assert_eq!(picked["objects"][0]["id"], two);
    assert_eq!(app.0.lock().expect("the shelf").picked[0].1.len(), 1);
    app.0.lock().expect("the shelf").picked.clear();
    assert_eq!(
        agent.said("get_selection", json!({"design": "d1"}))["selected"],
        json!([])
    );
    assert!(
        agent
            .call("select_objects", json!({"design": "d1", "ids": [999]}))
            .is_err()
    );

    // Taken back and made again there.
    agent.said("remove_objects", json!({"design": "d1", "ids": [one]}));
    let back = agent.said("undo", json!({"design": "d1"}));
    assert_eq!(back["objects"].as_array().map(Vec::len), Some(2));
    let again = agent.said("redo", json!({"design": "d1"}));
    assert_eq!(again["objects"].as_array().map(Vec::len), Some(1));
    assert!(agent.call("redo", json!({"design": "d1"})).is_err());

    // Kept in a file, which is its file from then on; and written for the machine.
    let fails = |agent: &mut Agent, tool: &str, arguments: Value, why: &str| {
        let said = agent.call(tool, arguments).expect_err("refused");
        assert!(said.contains(why), "{tool}: {said}");
    };
    fails(&mut agent, "save_design", json!({"design": "d1"}), "no file yet");
    let (file, pes, txt) = (agent.path("rosa.svg"), agent.path("rosa.pes"), agent.path("rosa.txt"));
    fails(&mut agent, "save_design", json!({"design": "d1", "path": pes}), ".svg");
    let saved = agent.said("save_design", json!({"design": "d1", "path": file}));
    assert_eq!(saved, json!({"design": "d1", "saved": file}));
    fails(
        &mut agent,
        "save_design",
        json!({"design": "d1", "path": file}),
        "there already",
    );
    agent.said("save_design", json!({"design": "d1"}));
    agent.said("save_design", json!({"design": "d1", "path": file, "replace": true}));
    let written = agent.said("export", json!({"design": "d1", "path": pes}));
    assert_eq!(written["written"], json!([pes]));

    // A swatch is a design of the app's too; and shapes are made of shapes in one.
    let swatch = agent.said("new_swatch", json!({"fabric": "pile"}));
    assert_eq!((&swatch["design"], &swatch["fabric"]), (&json!("d2"), &json!("pile")));
    fails(
        &mut agent,
        "new_swatch",
        json!({"design": "x.svg"}),
        "no argument `design`",
    );
    let fill = json!({"design": "d1", "shape": {"kind": "circle", "center": [8, 0], "radius": 10}, "stitch": {"kind": "fill"}, "thread": "#c8102e"});
    let other = agent.said("add_shape", fill)["objects"][0]["id"].clone();
    let one = agent.said(
        "combine_shapes",
        json!({"design": "d1", "ids": [two, other], "how": "unite"}),
    );
    // (Drawn again in curves: as near as that keeps.)
    let round = one["objects"][0]["bounds"].as_array().expect("its bounds").clone();
    assert!(
        (round.iter().zip([-10.0, -10.0, 18.0, 10.0]))
            .all(|(is, to)| (is.as_f64().expect("a number") - to).abs() < 0.2),
        "{one}"
    );
    assert_eq!(app.0.lock().expect("the shelf").designs[0].1.objects.len(), 1);
    let measured = agent.said("measure", json!({"design": "d1", "from": [0, 0], "to": [3, 4]}));
    assert_eq!(measured["distance"], 5.0);
    agent.said("save_design", json!({"design": "d1"}));

    // A file is opened as a design of the app's.
    let opened = agent.said("open_design", json!({"path": file}));
    assert_eq!(
        (&opened["design"], &opened["notes"]),
        (&json!("d3"), &json!("for the jacket"))
    );
    assert_eq!(opened["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        agent.said("list_designs", json!({}))["designs"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    std::fs::write(&txt, "x").expect("a file that's no design");
    fails(&mut agent, "open_design", json!({"path": txt}), "isn't a design");
    let lily = agent.path("lily.svg");
    fails(&mut agent, "open_design", json!({"path": lily}), "There's no file");
}

/// A dog's face as an agent draws it: a head, an ear drawn once and
/// used twice (the second mirrored), a nose, a brow in satin and a
/// smile in running stitch, on a page of 80 mm.
const FACE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="80mm" viewBox="0 0 80 80">
  <defs>
    <ellipse id="ear" cx="22" cy="24" rx="7" ry="11" fill="#8a5a3c"/>
  </defs>
  <use id="left-ear fill a=45" href="#ear"/>
  <use id="right-ear fill a=135" href="#ear" transform="translate(80 0) scale(-1 1)"/>
  <circle id="head fill a=0" cx="40" cy="40" r="20" fill="#d9a066"/>
  <ellipse id="nose" cx="40" cy="44" rx="3" ry="2.2" fill="#3a2a20"/>
  <path id="brow satin" d="M30 32 Q34 29 38 32" fill="none" stroke="#3a2a20" stroke-width="1.4"/>
  <path id="smile run r=2 l=1.3" d="M34 50 Q40 55 46 50" fill="none" stroke="#3a2a20" stroke-width="0.5"/>
</svg>"##;

#[test]
fn the_art_styles_are_listed_and_each_has_its_guide() {
    let mut agent = Agent::new("styles");
    let listed = agent.said("list_art_styles", json!({}));
    let styles = listed["styles"].as_array().expect("styles").clone();
    let ids: Vec<&str> = styles.iter().filter_map(|style| style["id"].as_str()).collect();
    assert_eq!(
        ids,
        [
            "flat-design",
            "monoline",
            "silhouette",
            "minimalist",
            "cute-cartoon",
            "kawaii",
            "geometric",
            "paper-cut",
            "vintage-botanical",
        ]
    );
    for style in &styles {
        assert!(style["name"].as_str().is_some_and(|name| !name.is_empty()), "{style}");
        assert!(style["look"].as_str().is_some_and(|look| look.len() > 40), "{style}");
    }
    assert!(listed["note"].as_str().expect("a note").contains("get_art_style"));

    // A style's guide: how drawings are made for embroidery, whatever
    // the style, and then the style's own, as written.
    let guide = |agent: &mut Agent, style: &str| {
        let blocks = agent.call("get_art_style", json!({"style": style})).expect("a guide");
        assert_eq!(blocks.len(), 1);
        blocks[0]["text"].as_str().expect("its words").to_string()
    };
    let kawaii = guide(&mut agent, "kawaii");
    assert!(kawaii.starts_with("# Drawing art for embroidery"), "{kawaii}");
    assert!(kawaii.contains("\n# Kawaii\n") && kawaii.contains("blush"), "{kawaii}");
    assert!(!kawaii.contains("# Flat design"));
    // Each has one, and each its own.
    let mut guides: Vec<String> = ids.iter().map(|id| guide(&mut agent, id)).collect();
    assert!(guides.iter().all(|guide| guide.len() > kawaii.len() / 4));
    guides.sort();
    guides.dedup();
    assert_eq!(guides.len(), ids.len());
    // Asked for as it's called, or loosely: the same guide.
    for loosely in ["Kawaii", " KAWAII "] {
        assert_eq!(guide(&mut agent, loosely), kawaii);
    }
    let flat = guide(&mut agent, "flat-design");
    for loosely in ["Flat Design", "flat_design", "flat design", "flatdesign"] {
        assert_eq!(guide(&mut agent, loosely), flat);
    }
    // A picture given to draw from is what's drawn: every guide says
    // so before its style, with how the picture is looked at and how
    // it's made shapes as it is. And a style that has a character of
    // its own keeps it for when there are only words to go by.
    assert!(crate::offered(false).iter().any(|tool| tool.name == "trace_reference"));
    for guide in &guides {
        let picture = guide
            .find("\n## When a picture is given\n")
            .expect("what a picture given is for");
        assert!(picture < guide.find("\n---\n").expect("where the style's own begins"));
        for told in ["`references: true`", "`trace_reference`", "isn't added"] {
            assert!(guide.contains(told), "{told} isn't told of");
        }
    }
    for own in ["flat-design", "cute-cartoon", "kawaii"] {
        let guide = guide(&mut agent, own);
        let at = |heading: &str| {
            guide
                .find(&format!("\n## {heading}\n"))
                .unwrap_or_else(|| panic!("{own}: {heading}"))
        };
        assert!(
            at("With a picture to go by") < at("A character from words alone"),
            "{own}"
        );
        // (What the style's own character has isn't what every drawing in the style has.)
        let avoid = &guide[at("Avoid")..];
        assert!(
            !avoid.contains("a face without its mask") && !avoid.contains("lines inside the shapes"),
            "{own}"
        );
    }

    // One there isn't: said, with where they're listed.
    let none = agent
        .call("get_art_style", json!({"style": "cubist"}))
        .expect_err("no such style");
    assert!(none.contains("cubist") && none.contains("list_art_styles"), "{none}");

    // The tools the guide tells an agent to use are tools there are,
    // with designs kept as files and with an app's; and an agent is
    // told of the guides when it connects, either way.
    for hosted in [false, true] {
        if hosted {
            agent.session = Session::hosted(Box::new(App::default()), broidy_engine::text::Fonts::new(), &[]);
        }
        let hello = agent.ask("initialize", json!({"protocolVersion": LEGACY[0], "capabilities": {}}));
        let told = hello["result"]["instructions"].as_str().expect("instructions");
        assert!(told.contains("get_art_style") && told.contains("add_drawing"), "{told}");
        let offered = crate::offered(hosted);
        for tool in [
            "add_drawing",
            "check_design",
            "preview",
            "undo",
            "update_object",
            "find_thread",
            "add_text",
        ] {
            assert!(kawaii.contains(&format!("`{tool}`")), "{tool} isn't told of");
            assert!(offered.iter().any(|there| there.name == tool), "{tool} isn't offered");
        }
        for tool in ["list_art_styles", "get_art_style"] {
            assert!(offered.iter().any(|there| there.name == tool), "{tool} isn't offered");
        }
    }
}

#[test]
fn a_drawing_is_put_in_a_design_in_one_step() {
    let mut agent = Agent::new("drawing");
    let patch = agent.patch();

    // Every shape an object, as the drawing says each is sewn, in its
    // order, after what was there; and all of them one group by the
    // drawing's name.
    let added = agent.said("add_drawing", json!({"svg": FACE, "name": "Dog"}));
    let objects = added["objects"].as_array().expect("objects").clone();
    let of = |key: &str| -> Vec<Value> { objects.iter().map(|object| object[key].clone()).collect() };
    assert_eq!(of("name"), ["left-ear", "right-ear", "head", "nose", "brow", "smile"]);
    assert_eq!(of("kind"), ["fill", "fill", "fill", "fill", "satin", "run"]);
    assert_eq!(objects[2]["thread"], "#d9a066");
    assert!(added.get("left_out").is_none(), "{added}");
    let group = objects[0]["group"].as_u64().expect("a group");
    assert!(objects.iter().all(|object| object["group"] == json!(group)));
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["objects"].as_array().map(Vec::len), Some(7));
    assert_eq!(design["objects"][0]["id"], json!(patch));
    assert_eq!(design["groups"][0]["name"], "Dog");
    // A part drawn once and used twice is two objects, each sewn as
    // its own use says: the mirrored one where the mirror puts it.
    let ear = |agent: &mut Agent, at: usize| agent.said("get_object", json!({"id": objects[at]["id"]}));
    let (left, right) = (ear(&mut agent, 0), ear(&mut agent, 1));
    let angle = |ear: &Value| ear["stitch"]["angle"].as_f64().expect("an angle").round();
    assert_eq!((angle(&left), angle(&right)), (45.0, 135.0));
    assert_eq!(left["bounds"], json!([-25.0, -23.5, -11.0, -1.5]));
    assert_eq!(right["bounds"], json!([11.0, -23.5, 25.0, -1.5]));
    // The smile's stitches are as short as it asks.
    let smile = agent.said("get_object", json!({"id": objects[5]["id"]}));
    assert_eq!(
        (smile["stitch"]["length"].clone(), smile["stitch"]["passes"].clone()),
        (json!(1.3), json!(2))
    );

    // One step: taken back whole, what was there before staying.
    let back = agent.said("undo", json!({}));
    assert_eq!(back["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(back["objects"][0]["id"], json!(patch));
    assert!(back.get("groups").is_none(), "{back}");

    // Its middle where it's asked for; and with no name, no group.
    let placed = agent.said("add_drawing", json!({"svg": FACE, "center": [10, -5]}));
    let placed = placed["objects"].as_array().expect("objects").clone();
    assert_eq!(placed[0]["bounds"], json!([-15.0, -28.5, -1.0, -6.5]));
    assert!(placed.iter().all(|object| object.get("group").is_none()));
    agent.said("undo", json!({}));

    // A drawing of one shape: an object by the drawing's name, where
    // it has none of its own, and no group of one.
    let dot = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><circle cx="10" cy="10" r="5" fill="#123456"/></svg>"##;
    let one = agent.said("add_drawing", json!({"svg": dot, "name": "Dot"}));
    assert_eq!(one["objects"].as_array().map(Vec::len), Some(1));
    assert_eq!(one["objects"][0]["name"], "Dot");
    assert!(one["objects"][0].get("group").is_none());
    assert!(agent.said("get_design", json!({})).get("groups").is_none());
    agent.said("undo", json!({}));

    // What stitches have no word for is left out, and said.
    let picture = FACE.replace("<defs>", r#"<image x="0" y="0" width="8" height="8" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="/><defs>"#);
    let with = agent.said("add_drawing", json!({"svg": picture}));
    assert_eq!(with["objects"].as_array().map(Vec::len), Some(6));
    assert!(
        with["left_out"][0]
            .as_str()
            .is_some_and(|note| note.contains("picture")),
        "{with}"
    );
    agent.said("undo", json!({}));

    // What isn't a drawing, or has nothing to sew, leaves the design as it was.
    let fails = |agent: &mut Agent, svg: &str, why: &str| {
        let said = agent.call("add_drawing", json!({"svg": svg})).expect_err("refused");
        assert!(said.contains(why), "{said}");
    };
    fails(&mut agent, "a dog, flat design", "not an SVG drawing");
    fails(
        &mut agent,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm"/>"#,
        "nothing in the drawing to sew",
    );
    assert!(
        agent
            .call("add_drawing", json!({}))
            .expect_err("refused")
            .contains("needs `svg`")
    );
    assert_eq!(
        agent.said("get_design", json!({}))["objects"].as_array().map(Vec::len),
        Some(1)
    );
    assert!(agent.call("undo", json!({})).is_ok());
    assert_eq!(
        agent.said("get_design", json!({}))["objects"].as_array().map(Vec::len),
        Some(0)
    );
}

#[test]
fn a_drawing_is_put_in_an_apps_design_as_one_change_of_its_own() {
    let app = App::default();
    let mut agent = Agent::new("hosted-drawing");
    agent.session = Session::hosted(Box::new(app.clone()), broidy_engine::text::Fonts::new(), &[]);
    agent.said(
        "new_design",
        json!({"name": "Dog", "hoop": {"width": 100, "height": 100}}),
    );
    let before = app.0.lock().expect("the shelf").designs[0].2;
    let added = agent.said("add_drawing", json!({"design": "Dog", "svg": FACE, "name": "Dog"}));
    assert_eq!(added["objects"].as_array().map(Vec::len), Some(6));
    {
        let shelf = app.0.lock().expect("the shelf");
        assert_eq!(shelf.designs[0].1.objects.len(), 6);
        assert_eq!(shelf.designs[0].1.groups.len(), 1);
        assert_eq!(shelf.designs[0].2, before + 1);
    }
    // And one of the app's own undos takes it back.
    let back = agent.said("undo", json!({"design": "Dog"}));
    assert_eq!(back["objects"], json!([]));
    assert!(app.0.lock().expect("the shelf").designs[0].1.objects.is_empty());
}

/// What a flower's group is set as in the design's file, as the engine
/// reads it: what the app would open.
fn flower_kept(agent: &Agent, file: &str, group: u64) -> broidy_engine::model::Flower {
    let bytes = std::fs::read(agent.path(file)).expect("the design's file");
    let (kept, _) = broidy_engine::io::design_from_svg(&bytes, "flowers", &Default::default()).expect("read back");
    let smart = kept
        .smart(broidy_engine::model::GroupId(group))
        .expect("a smart object");
    smart.of.flower().expect("a flower").clone()
}

#[test]
fn a_flower_is_made_by_its_preset_or_its_style_read_changed_and_made_ordinary() {
    use broidy_engine::geom::pt;
    use broidy_engine::model::{Flower, FlowerPreset, FlowerStyle, PetalProfile};
    let mut agent = Agent::new("flowers");
    agent.start("flowers.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("flowers.svg")).expect("the design's file");
    let parts = |said: &Value| -> Vec<String> {
        (said["objects"].as_array().expect("its parts").iter())
            .map(|row| row["part"].as_str().expect("a part").to_string())
            .collect()
    };

    // By a preset: the flower the Flower Generator makes at a click
    // there, a group of its parts, each petal one, sewn last.
    let daisy = agent.said("add_flower", json!({"preset": "classic_daisy", "at": [10, -5]}));
    let group = daisy["group"].as_u64().expect("its group");
    assert_eq!(
        (&daisy["name"], &daisy["smart"], &daisy["preset"]),
        (&json!("Flower 1"), &json!("flower"), &json!("classic_daisy")),
        "{daisy}"
    );
    let set = &daisy["flower"];
    assert_eq!(
        (
            &set["style"],
            &set["width"],
            &set["height"],
            &set["at"],
            &set["mode"],
            &set["petals"]
        ),
        (
            &json!("daisy"),
            &json!(20.0),
            &json!(20.0),
            &json!([10.0, -5.0]),
            &json!("satin"),
            &json!(12)
        ),
        "{set}"
    );
    assert_eq!(set["petal_thread"], "#f6f1e3");
    let mut petals: Vec<String> = (1..=12).map(|n| format!("petal-{n}")).collect();
    petals.push("center".into());
    assert_eq!(parts(&daisy), petals);
    let rows = daisy["objects"].as_array().expect("its parts").clone();
    assert_eq!(
        (&rows[0]["name"], &rows[12]["name"]),
        (&json!("Petal 1"), &json!("Center"))
    );
    assert!(rows.iter().all(|row| row["group"] == json!(group)), "{daisy}");
    assert_eq!(rows[0]["kind"], "satin");
    assert_eq!(
        flower_kept(&agent, "flowers.svg", group),
        FlowerPreset::ClassicDaisy.flower(pt(10.0, -5.0))
    );
    // The design lists it as a flower among its groups.
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["groups"][0]["smart"], "flower", "{design}");
    assert_eq!(design["objects"].as_array().map(Vec::len), Some(13));

    // By a style, and set besides: the head's size given once is both
    // ways; a thread from a maker's chart; a stem with leaves on it.
    let sunflower = agent.said(
        "add_flower",
        json!({
            "style": "sunflower", "at": [-20, 30], "width": 40, "turn": 15, "petals": 24, "seed": 7,
            "mode": "fill", "direction": "along", "stem": true, "leaves": true, "leaf_count": 4,
            "petal_thread": {"chart": "madeira", "near": "#f5b400"}, "name": "Big sunflower",
        }),
    );
    let tall = sunflower["group"].as_u64().expect("its group");
    assert_eq!(sunflower["name"], "Big sunflower");
    let set = &sunflower["flower"];
    assert_eq!(
        (
            &set["style"],
            &set["width"],
            &set["height"],
            &set["turn"],
            &set["petals"],
            &set["seed"]
        ),
        (
            &json!("sunflower"),
            &json!(40.0),
            &json!(40.0),
            &json!(15.0),
            &json!(24),
            &json!(7)
        ),
        "{set}"
    );
    assert_eq!(set["petal_thread"]["chart"], "madeira", "{set}");
    assert!(set["petal_thread"]["number"].is_string(), "{set}");
    assert!(sunflower.get("preset").is_none(), "{sunflower}");
    let made = parts(&sunflower);
    assert_eq!(made[..5], ["leaf-1", "leaf-2", "leaf-3", "leaf-4", "stem"], "{made:?}");
    assert!(made.contains(&"border".to_string()), "{made:?}");
    let kept_flower = flower_kept(&agent, "flowers.svg", tall);
    let mut asked = Flower {
        at: pt(-20.0, 30.0),
        width: 40.0,
        height: 40.0,
        turn: 15.0,
        petals: 24,
        seed: 7,
        mode: broidy_engine::model::FlowerMode::Fill,
        direction: broidy_engine::model::PetalDirection::Along,
        stem: true,
        leaves: true,
        leaf_count: 4,
        ..Flower::of(FlowerStyle::Sunflower)
    };
    asked.petal_thread = kept_flower.petal_thread.clone();
    assert!(asked.petal_thread.spool.is_some());
    assert_eq!(kept_flower, asked.sound());

    // Read back, whole or by a part: that it's a flower, and what it's
    // set as in the names the tools take.
    let read = agent.said("get_object", json!({"id": group}));
    for key in ["group", "name", "smart", "preset", "flower", "objects"] {
        assert_eq!(read[key], daisy[key], "{key}");
    }
    assert!(read["stitch_count"].as_u64() > Some(500), "{read}");
    let petal = rows[2]["id"].as_u64().expect("a petal");
    let one = agent.said("get_object", json!({"id": petal}));
    assert_eq!(
        (&one["smart"], &one["part"], &one["group"], &one["flower"]),
        (&json!("flower"), &json!("petal-3"), &json!(group), &daisy["flower"])
    );
    assert_eq!(one["stitch"]["kind"], "satin");

    // Changed: only what's given, made again as one change, the parts
    // there were keeping their ids.
    let before = kept(&agent);
    let eight = agent.said(
        "update_flower",
        json!({"id": group, "petals": 8, "center_thread": "#aa3300", "border": true}),
    );
    let set = &eight["flower"];
    assert_eq!(
        (
            &set["petals"],
            &set["center_thread"],
            &set["border"],
            &set["width"],
            &set["mode"]
        ),
        (
            &json!(8),
            &json!("#aa3300"),
            &json!(true),
            &json!(20.0),
            &json!("satin")
        ),
        "{set}"
    );
    let mut petals: Vec<String> = (1..=8).map(|n| format!("petal-{n}")).collect();
    petals.extend(["center".into(), "border".into()]);
    assert_eq!(parts(&eight), petals);
    let ids = |said: &Value| -> Vec<Value> {
        (said["objects"].as_array().expect("its parts").iter())
            .map(|row| row["id"].clone())
            .collect()
    };
    assert_eq!(ids(&eight)[..8], ids(&daisy)[..8]);
    assert_eq!(ids(&eight)[8], ids(&daisy)[12]);
    assert!(eight.get("preset").is_none(), "{eight}");
    // By a part of it, the same.
    let even = agent.said("update_flower", json!({"id": petal, "variation": 0}));
    assert_eq!(even["flower"]["variation"], json!(0.0));
    // What it reads as, given back with one thing otherwise: that alone
    // is otherwise.
    let mut whole = agent.said("get_object", json!({"id": group}))["flower"].clone();
    whole["seed"] = json!(9);
    whole["id"] = json!(group);
    let again = agent.said("update_flower", whole.clone());
    for (key, value) in again["flower"].as_object().expect("its settings") {
        assert_eq!(value, &whole[key], "{key}");
    }
    // A preset: where it is and as large, as the preset has it.
    let blossom = agent.said("update_flower", json!({"id": group, "preset": "cherry_blossom"}));
    assert_eq!(
        (
            &blossom["preset"],
            &blossom["flower"]["style"],
            &blossom["flower"]["width"],
            &blossom["flower"]["profile"]
        ),
        (
            &json!("cherry_blossom"),
            &json!("cherry_blossom"),
            &json!(20.0),
            &json!("notched")
        )
    );
    // Another style: that style's petals and center, its threads kept.
    let wild = agent.said("update_flower", json!({"id": group, "style": "wildflower"}));
    assert_eq!(
        (
            &wild["flower"]["style"],
            &wild["flower"]["petals"],
            &wild["flower"]["mode"]
        ),
        (&json!("wildflower"), &json!(6), &json!("outline"))
    );
    assert_eq!(wild["flower"]["petal_thread"], blossom["flower"]["petal_thread"]);
    // Made notched, a petal has a notch, as the panel gives it one.
    let notched = agent.said("update_flower", json!({"id": group, "profile": "notched", "notch": 0}));
    assert_eq!(notched["flower"]["notch"], json!(0.0));
    let notched = agent.said("update_flower", json!({"id": group, "profile": "oval"}));
    assert_eq!(notched["flower"]["profile"], "oval");
    let notched = agent.said("update_flower", json!({"id": group, "profile": "notched"}));
    assert_eq!(notched["flower"]["notch"], json!(0.16));
    assert_eq!(flower_kept(&agent, "flowers.svg", group).profile, PetalProfile::Notched);
    assert_ne!(kept(&agent), before);

    // A bad value is refused, saying the setting and what it takes, and
    // nothing changes.
    let before = kept(&agent);
    for (asked, why) in [
        (
            json!({"id": group, "petals": 2}),
            "`petals` is a whole number from 3 to 48",
        ),
        (
            json!({"id": group, "petals": 5.5}),
            "`petals` is a whole number from 3 to 48",
        ),
        (
            json!({"id": group, "width": 0}),
            "`width` is a length in mm from 3 to 150",
        ),
        (
            json!({"id": group, "petal_width": 3}),
            "`petal_width` is a share from 0.2 to 2",
        ),
        (json!({"id": group, "turn": 400}), "`turn` is degrees from -360 to 360"),
        (
            json!({"id": group, "seed": 1000}),
            "`seed` is a whole number from 0 to 999",
        ),
        (json!({"id": group, "stem": "yes"}), "`stem` is true or false"),
        (
            json!({"id": group, "style": "lily"}),
            "`style` is one of: daisy, wildflower, forget_me_not",
        ),
        (
            json!({"id": group, "preset": "rose"}),
            "`preset` is one of: tiny_baby_flower, classic_daisy",
        ),
        (
            json!({"id": group, "palette": "rose"}),
            "`palette` is one of: soft_nursery",
        ),
        (
            json!({"id": group, "mode": "zigzag"}),
            "`mode` is one of: auto, outline, satin, fill",
        ),
        (json!({"id": group, "petal_thread": "pink"}), "`petal_thread`"),
        (json!({"id": group, "at": [1]}), "`at` is a pair of numbers"),
        (
            json!({"id": group, "stem": false, "leaves": true}),
            "`leaves` needs `stem`",
        ),
        (
            json!({"id": group, "center": false, "border": true}),
            "`border` needs `center`",
        ),
        (
            json!({"id": group, "style": "daisy", "preset": "sunflower"}),
            "one or the other",
        ),
        (
            json!({"id": group, "colour": "#ff0000"}),
            "update_flower has no argument `colour`",
        ),
        (json!({"id": 9999}), "no object or group 9999"),
    ] {
        agent.refused("update_flower", asked, why);
    }
    agent.refused(
        "add_flower",
        json!({"petals": 49}),
        "`petals` is a whole number from 3 to 48",
    );
    agent.refused("add_flower", json!({"leaves": true}), "`leaves` needs `stem`");
    assert_eq!(kept(&agent), before);
    // What isn't a flower is said not to be.
    let patch = agent.said(
        "add_shape",
        json!({"shape": {"kind": "rect", "width": 10, "height": 10}, "stitch": {"kind": "fill"}, "thread": "#c8102e"}),
    )["objects"][0]["id"]
        .clone();
    agent.refused("update_flower", json!({"id": patch}), "isn't a flower");
    agent.refused("convert_to_paths", json!({"id": patch}), "isn't a smart object");
    agent.said("undo", json!({}));

    // Moved whole, it's made again there, a flower still.
    agent.said("transform_objects", json!({"group": tall, "move": [5, 0]}));
    let moved = agent.said("get_object", json!({"id": tall}));
    assert_eq!(moved["flower"]["at"], json!([-15.0, 30.0]));

    // Made an ordinary group: its parts as they were, and no longer a
    // flower to set.
    let objects = agent.said("get_design", json!({}))["objects"].clone();
    let ordinary = agent.said("convert_to_paths", json!({"id": group}));
    assert_eq!(ordinary["group"], json!(group));
    assert!(ordinary.get("smart").is_none(), "{ordinary}");
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["objects"], objects);
    let listed = (design["groups"].as_array().expect("groups").iter())
        .find(|listed| listed["id"] == json!(group))
        .expect("the group")
        .clone();
    assert!(listed.get("smart").is_none(), "{listed}");
    assert!(agent.said("get_object", json!({"id": petal})).get("smart").is_none());
    agent.refused("update_flower", json!({"id": group}), "isn't a flower");
    agent.refused("convert_to_paths", json!({"id": group}), "isn't a smart object");
    agent.refused("get_object", json!({"id": group}), "a group");

    // Each a change of its own, taken back one at a time: a flower
    // again, then as it was before.
    agent.said("undo", json!({}));
    assert_eq!(agent.said("get_object", json!({"id": group}))["smart"], "flower");
    agent.said("undo", json!({}));
    assert_eq!(
        agent.said("get_object", json!({"id": tall}))["flower"]["at"],
        json!([-20.0, 30.0])
    );

    // The SVG is the design: to another server it's the same flower.
    let mut other = Agent::new("flowers-again");
    let there = other.said("get_object", json!({"design": agent.path("flowers.svg"), "id": tall}));
    assert_eq!(there, agent.said("get_object", json!({"id": tall})));
    // And taken back to before it was made, it's gone, group and all.
    for _ in 0..9 {
        agent.said("undo", json!({}));
    }
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["objects"].as_array().map(Vec::len), Some(13), "{design}");
    assert_eq!(design["groups"].as_array().map(Vec::len), Some(1), "{design}");
    agent.said("undo", json!({}));
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["objects"], json!([]));
    assert!(design.get("groups").is_none(), "{design}");
}

#[test]
fn a_flower_made_by_an_agent_is_checked_with_nothing_to_tell_of() {
    use broidy_engine::model::FlowerPreset;
    for preset in FlowerPreset::ALL {
        let mut agent = Agent::new("checked-flower");
        agent.start("checked.svg", json!({"hoop": {"width": 100, "height": 100}}));
        let name = preset.name().to_lowercase().replace([' ', '-'], "_");
        let made = agent.said("add_flower", json!({"preset": name}));
        assert_eq!(made["preset"], json!(name));
        let checked = agent.said("check_design", json!({}));
        assert_eq!(checked["issues"], json!([]), "{name}: {checked}");
    }
}

#[test]
fn an_agent_sets_a_flowers_rings_edges_center_leaves_and_one_petal_by_itself() {
    // The Flower Generator's second phase and a petal set by itself
    // (since 0.4.0), each by the name the flower keeps it under, checked
    // against what the engine takes.
    let mut agent = Agent::new("flower-more");
    agent.start("more.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let rose = agent.said("add_flower", json!({"style": "rose", "width": 30}));
    let set = &rose["flower"];
    assert_eq!(
        (&set["style"], &set["arrangement"], &set["center_style"]),
        (&json!("rose"), &json!("spiral"), &json!("spiral")),
        "{set}"
    );
    assert_eq!(rose["objects"].as_array().unwrap().last().unwrap()["part"], "detail");
    let daisy = agent.said("add_flower", json!({"style": "daisy", "at": [0, 50], "width": 30}));
    let group = daisy["group"].as_u64().expect("its group");
    let set = agent.said(
        "update_flower",
        json!({
            "id": group, "rings": 2, "ring_reach": 0.6, "inner_thread": "#c02030", "wave": 0.5,
            "curvature": -0.3, "scallop": 0.2, "center_style": "seeds", "center_count": 40,
            "detail_thread": "#202020", "fibres": true, "fibre_length": 0.6, "stem": true,
            "leaves": true, "stem_angle": 20, "leaf_arrangement": "opposite", "leaf_angle": 50,
            "leaf_from": 0.2, "leaf_spread": 0.5, "veins": true, "vein_count": 2,
        }),
    );
    let flower = &set["flower"];
    for (key, value) in [
        ("rings", json!(2)),
        ("ring_reach", json!(0.6)),
        ("inner_thread", json!("#c02030")),
        ("wave", json!(0.5)),
        ("curvature", json!(-0.3)),
        ("center_style", json!("seeds")),
        ("center_count", json!(40)),
        ("fibres", json!(true)),
        ("stem_angle", json!(20.0)),
        ("leaf_arrangement", json!("opposite")),
        ("veins", json!(true)),
        ("vein_count", json!(2)),
    ] {
        assert_eq!(flower[key], value, "{key}: {flower}");
    }
    let parts: Vec<String> = (set["objects"].as_array().expect("its parts").iter())
        .map(|row| row["part"].as_str().expect("a part").to_string())
        .collect();
    for part in ["inner-petal-1", "fibres", "detail", "vein-1"] {
        assert!(parts.contains(&part.to_string()), "{part}: {parts:?}");
    }
    let inner = (set["objects"].as_array().unwrap().iter())
        .find(|row| row["part"] == "inner-petal-1")
        .unwrap()
        .clone();
    assert_eq!(inner["name"], "Inner Petal 1", "{inner}");
    // One petal by itself: longer, turned, in a thread of its own.
    let one = agent.said(
        "update_flower",
        json!({"id": group, "petal_overrides": [{"petal": 3, "length": 1.3, "turn": 10, "thread": "#2040c0"}]}),
    );
    assert_eq!(
        one["flower"]["petal_overrides"],
        json!([{"petal": 3, "length": 1.3, "turn": 10.0, "thread": "#2040c0"}]),
        "{one}"
    );
    let third = (one["objects"].as_array().unwrap().iter())
        .find(|row| row["part"] == "petal-3")
        .unwrap()
        .clone();
    assert_eq!(third["thread"], "#2040c0", "{third}");
    // What's said of it given back whole is the same flower.
    let again = agent.said(
        "update_flower",
        json!({"id": group, "petal_overrides": one["flower"]["petal_overrides"]}),
    );
    assert_eq!(again["flower"], one["flower"]);
    // Every petal alike again.
    let reset = agent.said("update_flower", json!({"id": group, "petal_overrides": []}));
    assert!(reset["flower"].get("petal_overrides").is_none(), "{reset}");
    for (asked, why) in [
        (
            json!({"id": group, "rings": 4}),
            "`rings` is a whole number from 1 to 3",
        ),
        (
            json!({"id": group, "curvature": 2}),
            "`curvature` is a share from -1 to 1",
        ),
        (
            json!({"id": group, "center_style": "fuzzy"}),
            "`center_style` is one of: solid, seeds, stamens",
        ),
        (
            json!({"id": group, "arrangement": "heap"}),
            "`arrangement` is one of: radial, spiral, cup",
        ),
        (
            json!({"id": group, "stem_angle": 100}),
            "`stem_angle` is degrees from -90 to 90",
        ),
        (
            json!({"id": group, "petal_overrides": [{"petal": 3, "length": 5}]}),
            "`petal_overrides`: a petal's `length` is a share from 0.3 to 1.6",
        ),
        (
            json!({"id": group, "petal_overrides": [{"length": 1.2}]}),
            "`petal_overrides`: each is a petal's number, `petal`",
        ),
        (
            json!({"id": group, "petal_overrides": {"petal": 2}}),
            "`petal_overrides` is a list",
        ),
    ] {
        agent.refused("update_flower", asked, why);
    }
}

#[test]
fn an_agent_learns_the_flowers_there_are_from_the_tools_themselves() {
    use broidy_engine::model::{FlowerPreset, FlowerStyle};
    let mut agent = Agent::new("flower-tools");
    let tools = agent.ask("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .expect("tools")
        .clone();
    let tool = |name: &str| {
        (tools.iter())
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("{name} isn't offered"))
            .clone()
    };
    let add = tool("add_flower");
    let properties = &add["inputSchema"]["properties"];
    assert_eq!(
        properties["style"]["enum"],
        json!([
            "daisy",
            "wildflower",
            "forget_me_not",
            "cherry_blossom",
            "sunflower",
            "rose",
            "peony",
            "tulip"
        ])
    );
    assert_eq!(
        properties["preset"]["enum"],
        json!([
            "tiny_baby_flower",
            "classic_daisy",
            "delicate_wildflower",
            "chamomile",
            "forget_me_not",
            "cherry_blossom",
            "sunflower",
            "botanical_cosmos",
            "soft_poppy",
            "garden_rose",
            "minimalist_tulip"
        ])
    );
    assert_eq!(properties["petals"]["minimum"], json!(3));
    assert_eq!(properties["petals"]["maximum"], json!(48));
    // Each style and preset at its size, in the words of the tool.
    let said = add["description"].as_str().expect("what it's for");
    for style in FlowerStyle::ALL {
        let name = serde_json::to_value(style).expect("its name");
        let size = format!("{} ({}", name.as_str().expect("a name"), style.usual());
        assert!(said.contains(&size), "{size}: {said}");
    }
    for preset in FlowerPreset::ALL {
        let name = preset.name().to_lowercase().replace([' ', '-'], "_");
        assert!(said.contains(&format!("{name} (")), "{name}: {said}");
        assert!(said.contains(&format!("{} mm", preset.size().0)), "{name}: {said}");
    }
    // Every setting a flower keeps is one of its arguments, and update_flower's.
    let kept = serde_json::to_value(broidy_engine::model::Flower::default()).expect("a flower's settings");
    let update = tool("update_flower");
    for key in kept.as_object().expect("settings").keys() {
        assert!(properties.get(key).is_some(), "add_flower: {key}");
        assert!(
            update["inputSchema"]["properties"].get(key).is_some(),
            "update_flower: {key}"
        );
    }
    assert_eq!(update["inputSchema"]["required"], json!(["design", "id"]));
    let convert = tool("convert_to_paths");
    assert_eq!(convert["inputSchema"]["required"], json!(["design", "id"]));
}

#[test]
fn a_flower_is_made_in_an_apps_design_as_one_change_in_its_own_words_where_it_holds_groups() {
    let app = App::default();
    let holds = crate::Holds {
        whole: true,
        files: true,
        arranged: true,
        picks: true,
        window: false,
    };
    app.0.lock().expect("the shelf").holds = holds;
    let mut agent = Agent::new("hosted-flower");
    agent.session = Session::hosted(Box::new(app.clone()), broidy_engine::text::Fonts::new(), &[]);
    agent.said("new_design", json!({"name": "Garden"}));
    let revision = || app.0.lock().expect("the shelf").designs[0].2;
    let before = revision();

    // One change of the app's, the flower and its parts named as the
    // app names its own.
    let made = agent.said(
        "add_flower",
        json!({"design": "Garden", "style": "forget_me_not", "stem": true, "leaves": true}),
    );
    assert_eq!(revision(), before + 1);
    assert_eq!(made["name"], "Flor 1", "{made}");
    let names: Vec<&str> = (made["objects"].as_array().expect("its parts").iter())
        .filter_map(|row| row["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Folha 1",
            "Folha 2",
            "Caule",
            "Pétala 1",
            "Pétala 2",
            "Pétala 3",
            "Pétala 4",
            "Pétala 5",
            "Miolo"
        ]
    );
    let group = made["group"].clone();
    {
        let shelf = app.0.lock().expect("the shelf");
        let design = &shelf.designs[0].1;
        assert!(
            design
                .smart(broidy_engine::model::GroupId(group.as_u64().unwrap()))
                .is_some()
        );
    }
    let changed = agent.said("update_flower", json!({"design": "Garden", "id": group, "petals": 6}));
    assert_eq!(changed["objects"].as_array().map(Vec::len), Some(10));
    assert_eq!(changed["objects"][8]["name"], "Pétala 6");
    assert_eq!(revision(), before + 2);
    agent.said("convert_to_paths", json!({"design": "Garden", "id": group}));
    assert_eq!(revision(), before + 3);
    // Taken back there, one change at a time.
    agent.said("undo", json!({"design": "Garden"}));
    assert_eq!(
        agent.said("get_object", json!({"design": "Garden", "id": group}))["smart"],
        "flower"
    );
    agent.said("undo", json!({"design": "Garden"}));
    agent.said("undo", json!({"design": "Garden"}));
    assert!(app.0.lock().expect("the shelf").designs[0].1.objects.is_empty());

    // Offered where a design is held whole with its groups (a flower is
    // a group, and what it's set as is kept on it); not where it isn't.
    let offered = |holds: Option<crate::Holds>| {
        let names: Vec<&str> = crate::offered_with(holds).iter().map(|tool| tool.name).collect();
        ["add_flower", "update_flower", "convert_to_paths"].map(|name| names.contains(&name))
    };
    assert_eq!(offered(None), [true; 3]);
    assert_eq!(offered(Some(holds)), [true; 3]);
    assert_eq!(offered(Some(crate::Holds::default())), [false; 3]);
    assert_eq!(
        offered(Some(crate::Holds {
            arranged: false,
            ..holds
        })),
        [false; 3]
    );
    assert_eq!(offered(Some(crate::Holds { whole: false, ..holds })), [false; 3]);
}

#[test]
fn a_flower_whose_center_was_dragged_off_the_middle_is_read_and_given_back_whole() {
    use broidy_engine::geom::{Point, pt};
    use broidy_engine::model::{Design, FlowerHandle, FlowerPreset, SmartKind};
    let mut agent = Agent::new("off-the-middle");
    // A flower whose center was dragged off the middle by its handle on
    // the cloth, as the app leaves it, kept in the design's file.
    let daisy = FlowerPreset::ClassicDaisy.flower(Point::ZERO);
    let off = daisy.handled(FlowerHandle::CenterAt, pt(2.0, -1.5));
    assert_eq!(off.center_offset, pt(0.2, -0.15));
    let mut design = Design::new("Off the middle");
    let group = (design.add_smart(SmartKind::Flower(off.clone()), "Flower 1", Default::default()))
        .expect("a flower")
        .0;
    std::fs::write(agent.path("off.svg"), broidy_engine::io::design_to_svg(&design)).expect("written");
    agent.design = Some(agent.path("off.svg"));
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("off.svg")).expect("the design's file");

    // Read, it says where the center is; given back whole, it's the
    // same flower, nothing changed.
    let read = agent.said("get_object", json!({"id": group}));
    assert_eq!(read["flower"]["center_offset"], json!([0.2, -0.15]), "{read}");
    let before = kept(&agent);
    let mut whole = read["flower"].clone();
    whole["id"] = json!(group);
    let again = agent.said("update_flower", whole);
    assert_eq!(again["flower"], read["flower"]);
    assert_eq!(kept(&agent), before);
    assert_eq!(flower_kept(&agent, "off.svg", group), off);

    // Set by an agent, as the panel's Offset X and Y set it.
    let moved = agent.said("update_flower", json!({"id": group, "center_offset": [-0.3, 0.25]}));
    assert_eq!(moved["flower"]["center_offset"], json!([-0.3, 0.25]));
    assert_eq!(flower_kept(&agent, "off.svg", group).center_offset, pt(-0.3, 0.25));
    // Back in the middle, it's said there too.
    let middle = agent.said("update_flower", json!({"id": group, "center_offset": [0, 0]}));
    assert_eq!(middle["flower"]["center_offset"], json!([0.0, 0.0]));
    assert_eq!(flower_kept(&agent, "off.svg", group).center_offset, Point::ZERO);
    let made = agent.said(
        "add_flower",
        json!({"style": "sunflower", "center_offset": [0.1, -0.05]}),
    );
    assert_eq!(made["flower"]["center_offset"], json!([0.1, -0.05]));

    // Further than half the way to the head's edge is refused, nothing
    // changed.
    let before = kept(&agent);
    for asked in [json!([0.6, 0]), json!([0, -0.51]), json!([0.2]), json!("left")] {
        agent.refused(
            "update_flower",
            json!({"id": group, "center_offset": asked}),
            "`center_offset` is a pair of shares from -0.5 to 0.5",
        );
    }
    agent.refused(
        "add_flower",
        json!({"center_offset": [-0.7, 0]}),
        "`center_offset` is a pair of shares from -0.5 to 0.5",
    );
    assert_eq!(kept(&agent), before);
}

/// What an eye's group (or a pair's) is made from in the design's file,
/// as the engine reads it: what the app would open.
fn eye_kept(agent: &Agent, file: &str, group: u64) -> broidy_engine::model::SmartKind {
    let bytes = std::fs::read(agent.path(file)).expect("the design's file");
    let (kept, _) = broidy_engine::io::design_from_svg(&bytes, "eyes", &Default::default()).expect("read back");
    let smart = kept
        .smart(broidy_engine::model::GroupId(group))
        .expect("a smart object");
    smart.of.clone()
}

/// What each part of a smart object said whole is, in the order they're
/// sewn.
fn parts_of(said: &Value) -> Vec<String> {
    (said["objects"].as_array().expect("its parts").iter())
        .map(|row| row["part"].as_str().expect("a part").to_string())
        .collect()
}

/// A part of a smart object said whole, by what it is.
fn part_row(said: &Value, part: &str) -> Value {
    (said["objects"].as_array().expect("its parts").iter())
        .find(|row| row["part"] == part)
        .unwrap_or_else(|| panic!("no {part}: {said}"))
        .clone()
}

/// The middle of what's said to reach as far as `bounds`, mm.
fn middle_of(bounds: &Value) -> (f64, f64) {
    let at = |n: usize| bounds[n].as_f64().expect("a bound");
    ((at(0) + at(2)) / 2.0, (at(1) + at(3)) / 2.0)
}

#[test]
fn an_eye_is_made_by_its_preset_or_its_style_read_changed_and_made_ordinary() {
    use broidy_engine::geom::pt;
    use broidy_engine::model::{Eye, EyePreset, EyeStyle, SmartKind};
    let mut agent = Agent::new("eyes");
    agent.start("eyes.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("eyes.svg")).expect("the design's file");

    // By a preset: the eye the Eye Generator makes at a click there, a
    // group of its parts, sewn last.
    let bear = agent.said("add_eye", json!({"preset": "classic_teddy_bear", "at": [10, -5]}));
    let group = bear["group"].as_u64().expect("its group");
    assert_eq!(
        (&bear["name"], &bear["smart"], &bear["preset"]),
        (&json!("Eye 1"), &json!("eye"), &json!("classic_teddy_bear")),
        "{bear}"
    );
    let set = &bear["eye"];
    assert_eq!(
        (
            &set["style"],
            &set["width"],
            &set["height"],
            &set["at"],
            &set["highlights"],
            &set["pair"]
        ),
        (
            &json!("cute"),
            &json!(6.0),
            &json!(8.0),
            &json!([10.0, -5.0]),
            &json!(1),
            &json!(false)
        ),
        "{set}"
    );
    assert_eq!(set["pupil_thread"], "#2b1d16");
    assert!(set.get("separation").is_none(), "{set}");
    assert_eq!(parts_of(&bear), ["pupil", "highlight"]);
    let rows = bear["objects"].as_array().expect("its parts").clone();
    assert_eq!(
        (&rows[0]["name"], &rows[1]["name"]),
        (&json!("Pupil"), &json!("Highlight"))
    );
    assert!(rows.iter().all(|row| row["group"] == json!(group)), "{bear}");
    assert_eq!(
        eye_kept(&agent, "eyes.svg", group),
        SmartKind::Eye(EyePreset::ClassicTeddyBear.eye(pt(10.0, -5.0)))
    );
    // The design lists it as an eye among its groups.
    let design = agent.said("get_design", json!({}));
    assert_eq!(design["groups"][0]["smart"], "eye", "{design}");

    // By a style, and set besides: its width given alone keeps its
    // proportions; a thread from a maker's chart; where it looks.
    let person = agent.said(
        "add_eye",
        json!({
            "style": "realistic", "at": [-20, 30], "width": 42, "turn": 10, "lashes": 5, "lash_length": 3,
            "lower_lashes": true, "look": [0.4, -0.2], "iris_thread": {"chart": "madeira", "near": "#3f7fbf"},
            "name": "Her eye",
        }),
    );
    let tall = person["group"].as_u64().expect("its group");
    assert_eq!(person["name"], "Her eye");
    let set = &person["eye"];
    assert_eq!(
        (
            &set["style"],
            &set["width"],
            &set["height"],
            &set["turn"],
            &set["lashes"],
            &set["look"]
        ),
        (
            &json!("realistic"),
            &json!(42.0),
            &json!(21.0),
            &json!(10.0),
            &json!(5),
            &json!([0.4, -0.2])
        ),
        "{set}"
    );
    assert_eq!(set["iris_thread"]["chart"], "madeira", "{set}");
    assert!(person.get("preset").is_none(), "{person}");
    let made = parts_of(&person);
    for part in [
        "sclera",
        "iris",
        "iris-2",
        "limbus",
        "lower_lashes",
        "crease",
        "lashes",
        "outline",
    ] {
        assert!(made.contains(&part.to_string()), "{part}: {made:?}");
    }
    let SmartKind::Eye(kept_eye) = eye_kept(&agent, "eyes.svg", tall) else {
        panic!("an eye");
    };
    let mut asked = Eye {
        at: pt(-20.0, 30.0),
        width: 42.0,
        height: 21.0,
        turn: 10.0,
        lashes: 5,
        lash_length: 3.0,
        lower_lashes: true,
        look: pt(0.4, -0.2),
        ..Eye::of(EyeStyle::Realistic)
    };
    asked.iris_thread = kept_eye.iris_thread.clone();
    assert!(asked.iris_thread.spool.is_some());
    assert_eq!(kept_eye, asked.sound());

    // Read back, whole or by a part: that it's an eye, and what it's set
    // as in the names the tools take.
    let read = agent.said("get_object", json!({"id": group}));
    for key in ["group", "name", "smart", "preset", "eye", "objects"] {
        assert_eq!(read[key], bear[key], "{key}");
    }
    assert!(read["stitch_count"].as_u64() > Some(20), "{read}");
    let pupil = rows[0]["id"].as_u64().expect("its pupil");
    let one = agent.said("get_object", json!({"id": pupil}));
    assert_eq!(
        (&one["smart"], &one["part"], &one["group"], &one["eye"]),
        (&json!("eye"), &json!("pupil"), &json!(group), &bear["eye"])
    );

    // Changed: only what's given, made again as one change, the parts
    // there were keeping their ids.
    let before = kept(&agent);
    let changed = agent.said(
        "update_eye",
        json!({"id": tall, "iris_size": 0.9, "outline_thread": "#112233", "highlights": 2}),
    );
    let set = &changed["eye"];
    assert_eq!(
        (
            &set["iris_size"],
            &set["outline_thread"],
            &set["highlights"],
            &set["width"],
            &set["lashes"]
        ),
        (&json!(0.9), &json!("#112233"), &json!(2), &json!(42.0), &json!(5)),
        "{set}"
    );
    for part in ["sclera", "iris", "pupil", "outline"] {
        assert_eq!(part_row(&changed, part)["id"], part_row(&person, part)["id"], "{part}");
    }
    assert_eq!(part_row(&changed, "outline")["thread"], "#112233");
    assert!(parts_of(&changed).contains(&"highlight_2".to_string()));
    // By a part of it, the same.
    let iris = part_row(&changed, "iris")["id"].clone();
    let level = agent.said("update_eye", json!({"id": iris, "turn": 0}));
    assert_eq!(level["eye"]["turn"], json!(0.0));
    // What it reads as, given back with one thing otherwise: that alone
    // is otherwise.
    let mut whole = agent.said("get_object", json!({"id": tall}))["eye"].clone();
    whole["lashes"] = json!(7);
    whole["id"] = json!(tall);
    let again = agent.said("update_eye", whole.clone());
    for (key, value) in again["eye"].as_object().expect("its settings") {
        assert_eq!(value, &whole[key], "{key}");
    }
    // A preset: where it is and as large, as the preset has it.
    let dog = agent.said("update_eye", json!({"id": group, "preset": "golden_retriever"}));
    assert_eq!(
        (
            &dog["preset"],
            &dog["eye"]["style"],
            &dog["eye"]["width"],
            &dog["eye"]["at"]
        ),
        (
            &json!("golden_retriever"),
            &json!("animal"),
            &json!(6.0),
            &json!([10.0, -5.0])
        )
    );
    // Another style: that style's, its threads kept.
    let cat = agent.said("update_eye", json!({"id": group, "style": "cat"}));
    assert_eq!(
        (&cat["eye"]["style"], &cat["eye"]["pupil_slit"]),
        (&json!("cat"), &json!(true))
    );
    assert_eq!(cat["eye"]["iris_thread"], dog["eye"]["iris_thread"]);
    assert_ne!(kept(&agent), before);

    // A bad value is refused, saying the setting and what it takes, and
    // nothing changes.
    let before = kept(&agent);
    for (asked, why) in [
        (
            json!({"id": group, "lashes": 31}),
            "`lashes` is a whole number from 0 to 30",
        ),
        (
            json!({"id": group, "lashes": 2.5}),
            "`lashes` is a whole number from 0 to 30",
        ),
        (
            json!({"id": group, "width": 0}),
            "`width` is a length in mm from 1 to 400",
        ),
        (
            json!({"id": group, "iris_size": 1.5}),
            "`iris_size` is a share from 0.1 to 1",
        ),
        (
            json!({"id": group, "pupil_size": 0}),
            "`pupil_size` is a share from 0.05 to 1",
        ),
        (
            json!({"id": group, "light": 800}),
            "`light` is degrees from -360 to 720",
        ),
        (
            json!({"id": group, "look": [1.5, 0]}),
            "`look` is a pair of shares from -1 to 1",
        ),
        (
            json!({"id": group, "highlights": 3}),
            "`highlights` is a whole number from 0 to 2",
        ),
        (
            json!({"id": group, "highlight_2_size": 0.5}),
            "`highlight_2_size` is a share from 0 to 0.3",
        ),
        (
            json!({"id": group, "outline_width": 5}),
            "`outline_width` is a length in mm from 0.2 to 3",
        ),
        (
            json!({"id": group, "lower_lash_length": 20}),
            "`lower_lash_length` is a length in mm from 0.5 to 15",
        ),
        (
            json!({"id": group, "iris_shading": "striped"}),
            "`iris_shading` is one of: solid, outward, inward",
        ),
        (json!({"id": group, "sclera": "yes"}), "`sclera` is true or false"),
        (
            json!({"id": group, "style": "dragon"}),
            "`style` is one of: cute, animal, cartoon, realistic, anime, cat, sleeping",
        ),
        (
            json!({"id": group, "preset": "dragon"}),
            "`preset` is one of: tiny_teddy_bear, classic_teddy_bear",
        ),
        (
            json!({"id": group, "style": "cute", "preset": "snake"}),
            "one or the other",
        ),
        (json!({"id": group, "pupil_thread": "dark"}), "`pupil_thread`"),
        (json!({"id": group, "at": [1]}), "`at` is a pair of numbers"),
        (
            json!({"id": group, "separation": 20}),
            "`separation` is of a pair of eyes",
        ),
        (json!({"id": group, "side": "left"}), "`side` is of a pair of eyes"),
        (
            json!({"id": group, "colour": "#ff0000"}),
            "update_eye has no argument `colour`",
        ),
        (json!({"id": 9999}), "no object or group 9999"),
    ] {
        agent.refused("update_eye", asked, why);
    }
    agent.refused(
        "add_eye",
        json!({"lashes": 40}),
        "`lashes` is a whole number from 0 to 30",
    );
    agent.refused(
        "add_eye",
        json!({"pair": true, "separation": 200}),
        "`separation` is a length in mm from 1 to 150",
    );
    assert_eq!(kept(&agent), before);
    // What isn't an eye is said not to be.
    let patch = agent.said(
        "add_shape",
        json!({"shape": {"kind": "rect", "width": 10, "height": 10}, "stitch": {"kind": "fill"}, "thread": "#c8102e"}),
    )["objects"][0]["id"]
        .clone();
    agent.refused("update_eye", json!({"id": patch}), "isn't an eye");
    agent.said("undo", json!({}));
    let daisy = agent.said("add_flower", json!({"preset": "classic_daisy"}))["group"].clone();
    agent.refused("update_eye", json!({"id": daisy}), "isn't an eye: it's a flower");
    agent.refused("update_flower", json!({"id": group}), "isn't a flower: it's an eye");
    agent.said("undo", json!({}));

    // Moved whole, it's made again there, an eye still.
    agent.said("transform_objects", json!({"group": tall, "move": [5, 0]}));
    let moved = agent.said("get_object", json!({"id": tall}));
    assert_eq!(moved["eye"]["at"], json!([-15.0, 30.0]));

    // Made an ordinary group: its parts as they were, and no longer an
    // eye to set.
    let objects = agent.said("get_design", json!({}))["objects"].clone();
    let ordinary = agent.said("convert_to_paths", json!({"id": group}));
    assert!(ordinary.get("smart").is_none(), "{ordinary}");
    assert_eq!(agent.said("get_design", json!({}))["objects"], objects);
    agent.refused("update_eye", json!({"id": group}), "isn't an eye");
    // Taken back, an eye again.
    agent.said("undo", json!({}));
    assert_eq!(agent.said("get_object", json!({"id": group}))["smart"], "eye");

    // The SVG is the design: to another server it's the same eye. (Its
    // parts' outlines are kept to a 10,000th of a millimetre: where one
    // reaches within that of a half hundredth, as the person's lid's
    // shading does, it's said a hundredth otherwise.)
    let mut other = Agent::new("eyes-again");
    let there = other.said("get_object", json!({"design": agent.path("eyes.svg"), "id": tall}));
    let here = agent.said("get_object", json!({"id": tall}));
    assert!(alike_to_a_hundredth(&there, &here), "{there}\n{here}");
}

/// Whether two answers are the same, but numbers a hundredth apart.
fn alike_to_a_hundredth(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap_or(f64::NAN) - b.as_f64().unwrap_or(f64::NAN)).abs() <= 0.010_001
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike_to_a_hundredth(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| alike_to_a_hundredth(a, b)))
        }
        _ => one == other,
    }
}

#[test]
fn a_pair_of_eyes_is_made_and_set_as_one_its_eyes_alike_or_apart_and_unlinked_into_two() {
    use broidy_engine::geom::pt;
    use broidy_engine::model::{Eye, EyePair, EyePreset, EyeSide, SmartKind};
    let mut agent = Agent::new("eye-pairs");
    agent.start("pairs.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("pairs.svg")).expect("the design's file");
    let pair_kept = |agent: &Agent, group: u64| match eye_kept(agent, "pairs.svg", group) {
        SmartKind::EyePair(pair) => pair,
        other => panic!("not a pair: {other:?}"),
    };

    // Made a pair: one smart object, its eyes either side of its middle,
    // as far apart as asked, the left the right one turned over.
    let made = agent.said(
        "add_eye",
        json!({"preset": "friendly_cartoon", "pair": true, "separation": 10, "at": [0, 5]}),
    );
    let group = made["group"].as_u64().expect("its group");
    assert_eq!(
        (&made["name"], &made["smart"], &made["preset"]),
        (&json!("Eye 1"), &json!("eye"), &json!("friendly_cartoon")),
        "{made}"
    );
    let set = &made["eye"];
    assert_eq!(
        (
            &set["pair"],
            &set["separation"],
            &set["pair_turn"],
            &set["mirror"],
            &set["linked"],
            &set["shared_gaze"],
            &set["shared_light"]
        ),
        (
            &json!(true),
            &json!(10.0),
            &json!(0.0),
            &json!(true),
            &json!(true),
            &json!(true),
            &json!(true)
        ),
        "{set}"
    );
    assert_eq!(
        (&set["at"], &set["width"], &set["turn"]),
        (&json!([0.0, 5.0]), &json!(15.0), &json!(0.0))
    );
    assert!(made.get("left_eye").is_none(), "{made}");
    let parts = parts_of(&made);
    assert_eq!(
        parts[..4],
        ["left/sclera", "right/sclera", "left/iris", "right/iris"],
        "{parts:?}"
    );
    assert_eq!(
        (&made["objects"][0]["name"], &made["objects"][1]["name"]),
        (&json!("Left Sclera"), &json!("Right Sclera"))
    );
    let (left, right) = (
        middle_of(&part_row(&made, "left/sclera")["bounds"]),
        middle_of(&part_row(&made, "right/sclera")["bounds"]),
    );
    assert!(
        (left.0 + 12.5).abs() < 0.2 && (right.0 - 12.5).abs() < 0.2,
        "{left:?} {right:?}"
    );
    let asked = EyePair {
        separation: 10.0,
        ..EyePair::of(&EyePreset::FriendlyCartoon.eye(pt(0.0, 5.0)))
    };
    assert_eq!(pair_kept(&agent, group), asked.sound());
    // Sewn cleanly, nothing to tell of.
    assert_eq!(agent.said("check_design", json!({}))["issues"], json!([]));

    // Set as one: both eyes alike, from the pair or any part of it.
    let left_iris = part_row(&made, "left/iris")["id"].clone();
    let green = agent.said("update_eye", json!({"id": left_iris, "iris_thread": "#2e8b57"}));
    for side in ["left", "right"] {
        assert_eq!(part_row(&green, &format!("{side}/iris"))["thread"], "#2e8b57", "{side}");
    }
    assert_eq!(part_row(&green, "left/iris")["id"], part_row(&made, "left/iris")["id"]);
    // Both look the same way on the cloth, their light shared.
    agent.said("update_eye", json!({"id": group, "look": [0.6, 0]}));
    let away = |eye: &Eye| eye.gaze().expect("open") - eye.at;
    let looking = pair_kept(&agent, group).placed();
    let (one, other) = (away(&looking[0]), away(&looking[1]));
    assert!(one.x > 0.5 && (one - other).length() < 1e-6, "{one:?} {other:?}");
    assert_eq!(looking[0].light, looking[1].light);
    // Not shared: each the other's mirror image.
    agent.said("update_eye", json!({"id": group, "shared_gaze": false}));
    let looking = pair_kept(&agent, group).placed();
    let (one, other) = (away(&looking[0]), away(&looking[1]));
    assert!(one.x < -0.5 && (one.x + other.x).abs() < 1e-6, "{one:?} {other:?}");
    // Further apart, turned whole, each eye leaning.
    let turned = agent.said(
        "update_eye",
        json!({"id": group, "separation": 20, "pair_turn": 15, "turn": 5, "shared_gaze": true}),
    );
    let set = &turned["eye"];
    assert_eq!(
        (&set["separation"], &set["pair_turn"], &set["turn"]),
        (&json!(20.0), &json!(15.0), &json!(5.0))
    );
    let pair = pair_kept(&agent, group);
    assert_eq!((pair.separation, pair.turn, pair.eye.turn), (20.0, 15.0, 5.0));

    // Set apart: each eye by itself, the one asked for.
    let apart = agent.said(
        "update_eye",
        json!({"id": group, "linked": false, "side": "left", "iris_thread": "#aa3300"}),
    );
    assert_eq!(part_row(&apart, "left/iris")["thread"], "#aa3300");
    assert_eq!(part_row(&apart, "right/iris")["thread"], "#2e8b57");
    assert_eq!(
        (
            &apart["eye"]["linked"],
            &apart["eye"]["iris_thread"],
            &apart["left_eye"]["iris_thread"]
        ),
        (&json!(false), &json!("#2e8b57"), &json!("#aa3300")),
        "{apart}"
    );
    let left_thread = pair_kept(&agent, group).settings(EyeSide::Left).iris_thread;
    assert_eq!(left_thread.color.to_hex(), "#aa3300");
    // What it reads as, given back whole, either eye: nothing changes.
    let before = kept(&agent);
    let read = agent.said("get_object", json!({"id": group}));
    let mut whole = read["eye"].clone();
    whole["id"] = json!(group);
    assert_eq!(agent.said("update_eye", whole)["eye"], read["eye"]);
    let mut left = read["left_eye"].clone();
    (left["id"], left["side"]) = (json!(group), json!("left"));
    assert_eq!(agent.said("update_eye", left)["left_eye"], read["left_eye"]);
    assert_eq!(kept(&agent), before);
    // Linked again, the left is the right's again.
    let linked = agent.said("update_eye", json!({"id": group, "linked": true}));
    assert!(linked.get("left_eye").is_none(), "{linked}");
    assert_eq!(part_row(&linked, "left/iris")["thread"], "#2e8b57");

    // One eye again, where the pair's middle is; and a pair of it again.
    let was = pair_kept(&agent, group);
    let single = agent.said("update_eye", json!({"id": group, "pair": false}));
    assert_eq!(single["eye"]["pair"], json!(false));
    assert!(!parts_of(&single).iter().any(|part| part.contains('/')), "{single}");
    assert_eq!(eye_kept(&agent, "pairs.svg", group), SmartKind::Eye(was.single()));
    let again = agent.said("update_eye", json!({"id": group, "pair": true, "separation": 12}));
    assert_eq!(
        (&again["eye"]["pair"], &again["eye"]["separation"]),
        (&json!(true), &json!(12.0))
    );

    // Unlinked: two eyes, each a smart object of its own, where it was,
    // its parts the same objects.
    let pair = pair_kept(&agent, group);
    let unlinked = agent.said("unlink_eye_pair", json!({"id": group}));
    let eyes = unlinked["eyes"].as_array().expect("its two eyes").clone();
    assert_eq!(eyes.len(), 2, "{unlinked}");
    assert_eq!(
        (&eyes[0]["group"], &eyes[0]["name"], &eyes[1]["name"]),
        (&json!(group), &json!("Eye 1"), &json!("Eye 2"))
    );
    for (eye, side) in eyes.iter().zip(["left", "right"]) {
        assert_eq!((&eye["smart"], &eye["eye"]["pair"]), (&json!("eye"), &json!(false)));
        assert_eq!(
            part_row(eye, "iris")["id"],
            part_row(&again, &format!("{side}/iris"))["id"],
            "{side}"
        );
    }
    let [left, right] = pair.placed();
    assert_eq!(eye_kept(&agent, "pairs.svg", group), SmartKind::Eye(left));
    let other = eyes[1]["group"].as_u64().expect("its group");
    assert_eq!(eye_kept(&agent, "pairs.svg", other), SmartKind::Eye(right));
    // What's no pair isn't unlinked.
    agent.refused("unlink_eye_pair", json!({"id": group}), "isn't a pair of eyes");
    let daisy = agent.said("add_flower", json!({}))["group"].clone();
    agent.refused("unlink_eye_pair", json!({"id": daisy}), "isn't a pair of eyes");
    agent.said("undo", json!({}));
    // Taken back, a pair again, one change.
    agent.said("undo", json!({}));
    assert_eq!(pair_kept(&agent, group), pair);
}

#[test]
fn an_eyes_pupil_pattern_expression_eyebrow_and_lids_shading_are_set_read_back_and_refused() {
    use broidy_engine::geom::pt;
    use broidy_engine::model::{
        BrowShape, BrowStitch, Color, Expression, Eye, EyeStyle, Eyebrow, IrisPattern, PupilShape, SmartKind, Strand,
    };
    let mut agent = Agent::new("eyes-dressed");
    agent.start("dressed.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let kept = |agent: &Agent| std::fs::read_to_string(agent.path("dressed.svg")).expect("the design's file");
    let the_eye = |agent: &Agent, group: u64| match eye_kept(agent, "dressed.svg", group) {
        SmartKind::Eye(eye) => eye,
        other => panic!("not an eye: {other:?}"),
    };

    // An eye as it comes says its pupil's shape and its iris's pattern by
    // their names, and its switches since 0.4.0 off; what isn't set of
    // the rest isn't said.
    let plain = agent.said("add_eye", json!({"style": "cartoon", "at": [-35, -40]}));
    let first = plain["group"].as_u64().expect("its group");
    let set = &plain["eye"];
    assert_eq!(
        (
            &set["pupil_shape"],
            &set["iris_pattern"],
            &set["inner_ring"],
            &set["lid_shading"]
        ),
        (&json!("round"), &json!("solid"), &json!(false), &json!(false)),
        "{set}"
    );
    for key in [
        "expression",
        "eyebrow",
        "spiral_turn",
        "limbus_width",
        "lid_shade_thread",
    ] {
        assert!(set.get(key).is_none(), "{key}: {set}");
    }

    // Made with all of them: each as asked, kept in the file as the engine
    // keeps it, and its parts made.
    let dressed = agent.said(
        "add_eye",
        json!({
            "style": "cartoon", "at": [20, 0], "width": 24,
            "pupil_shape": "rounded_rectangle", "iris_pattern": "spiral", "spiral_turn": -20,
            "texture_amount": 0.7, "texture_variation": 0.4, "fibre_spacing": 0.8, "fibre_length": 0.6,
            "inner_ring": true, "limbus": true, "limbus_width": 0.5,
            "expression": "happy", "expression_intensity": 0.8,
            "eyebrow": {"on": true, "shape": "angled", "thickness": 2, "rise": 0.4, "stitch": "satin", "thread": "#3b2618"},
            "lid_shading": true, "lid_shade_thread": "#552211",
        }),
    );
    let group = dressed["group"].as_u64().expect("its group");
    let set = &dressed["eye"];
    for (key, value) in [
        ("pupil_shape", json!("rounded_rectangle")),
        ("pupil_slit", json!(false)),
        ("iris_pattern", json!("spiral")),
        ("fibers", json!(false)),
        ("spiral_turn", json!(-20.0)),
        ("texture_amount", json!(0.7)),
        ("texture_variation", json!(0.4)),
        ("fibre_spacing", json!(0.8)),
        ("fibre_length", json!(0.6)),
        ("inner_ring", json!(true)),
        ("limbus_width", json!(0.5)),
        ("expression", json!("happy")),
        ("expression_intensity", json!(0.8)),
        (
            "eyebrow",
            json!({"on": true, "shape": "angled", "thickness": 2.0, "rise": 0.4, "stitch": "satin", "thread": "#3b2618"}),
        ),
        ("lid_shading", json!(true)),
        ("lid_shade_thread", json!("#552211")),
    ] {
        assert_eq!(set[key], value, "{key}: {set}");
    }
    let made = parts_of(&dressed);
    for part in [
        "fibers",
        "inner_ring",
        "limbus",
        "pupil",
        "lid_shading",
        "outline",
        "eyebrow",
    ] {
        assert!(made.contains(&part.to_string()), "{part}: {made:?}");
    }
    let base = Eye {
        at: pt(20.0, 0.0),
        ..Eye::of(EyeStyle::Cartoon)
    };
    let mut wanted = Eye {
        width: 24.0,
        height: base.height * 24.0 / base.width,
        limbus: true,
        ..base
    }
    .with_pupil_shape(PupilShape::RoundedRectangle)
    .with_iris_pattern(IrisPattern::Spiral);
    (wanted.spiral_turn, wanted.texture_amount, wanted.texture_variation) = (Some(-20.0), Some(0.7), Some(0.4));
    (wanted.fibre_spacing, wanted.fibre_length, wanted.limbus_width) = (Some(0.8), Some(0.6), Some(0.5));
    (wanted.inner_ring, wanted.lid_shading) = (true, true);
    (wanted.expression, wanted.expression_intensity) = (Some(Expression::Happy), Some(0.8));
    wanted.eyebrow = Some(Eyebrow {
        on: true,
        shape: BrowShape::Angled,
        thickness: 2.0,
        rise: 0.4,
        stitch: BrowStitch::Satin,
        thread: Strand::of(Color::rgb(0x3b, 0x26, 0x18)),
    });
    wanted.lid_shade_thread = Some(Strand::of(Color::rgb(0x55, 0x22, 0x11)));
    let kept_eye = the_eye(&agent, group);
    assert_eq!(kept_eye, wanted.sound());
    // Sewn with nothing to tell of (but where the two are in the hoop).
    let checked = agent.said("check_design", json!({}));
    let told: Vec<&Value> = (checked["issues"].as_array().expect("its issues").iter())
        .filter(|issue| issue["problem"] != "off_center")
        .collect();
    assert!(told.is_empty(), "{checked}");

    // Read back, they're said as they were made; given back whole, the eye
    // is as it was, to the last figure; with one thing otherwise, that
    // alone is otherwise.
    let read = agent.said("get_object", json!({"id": group}));
    assert_eq!(read["eye"], dressed["eye"]);
    let mut whole = read["eye"].clone();
    whole["id"] = json!(group);
    agent.said("update_eye", whole.clone());
    assert_eq!(the_eye(&agent, group), kept_eye);
    whole["expression"] = json!("sad");
    let sad = agent.said("update_eye", whole.clone());
    for (key, value) in sad["eye"].as_object().expect("its settings") {
        assert_eq!(value, &whole[key], "{key}");
    }
    assert_eq!(the_eye(&agent, group).expression, Some(Expression::Sad));

    // An eyebrow's settings given in part: those alone changed.
    let thicker = agent.said(
        "update_eye",
        json!({"id": group, "eyebrow": {"thickness": 3, "stitch": "run"}}),
    );
    assert_eq!(
        thicker["eye"]["eyebrow"],
        json!({"on": true, "shape": "angled", "thickness": 3.0, "rise": 0.4, "stitch": "run", "thread": "#3b2618"})
    );
    // Off, kept as it's set, and not sewn.
    let off = agent.said("update_eye", json!({"id": group, "eyebrow": false}));
    assert_eq!(off["eye"]["eyebrow"]["on"], json!(false));
    assert_eq!(off["eye"]["eyebrow"]["shape"], json!("angled"));
    assert!(!parts_of(&off).contains(&"eyebrow".to_string()));
    // On an eye that has none, one as it comes, in its line's thread.
    let browed = agent.said("update_eye", json!({"id": first, "eyebrow": true}));
    assert_eq!(browed["eye"]["eyebrow"]["on"], json!(true));
    assert_eq!(browed["eye"]["eyebrow"]["thread"], browed["eye"]["outline_thread"]);
    assert_eq!(browed["eye"]["eyebrow"]["thickness"], json!(1.6));
    assert!(parts_of(&browed).contains(&"eyebrow".to_string()));

    // 0.3.16's switches given alone set the pupil and the pattern as they
    // say; the shape and the pattern given set those switches.
    let slit = agent.said("update_eye", json!({"id": group, "pupil_slit": true}));
    assert_eq!(slit["eye"]["pupil_shape"], json!("slit"));
    let level = agent.said("update_eye", json!({"id": group, "pupil_shape": "horizontal_slit"}));
    assert_eq!(
        (&level["eye"]["pupil_shape"], &level["eye"]["pupil_slit"]),
        (&json!("horizontal_slit"), &json!(false))
    );
    let oval = agent.said("update_eye", json!({"id": group, "pupil_shape": "oval"}));
    assert_eq!(
        (&oval["eye"]["pupil_shape"], &oval["eye"]["pupil_round"]),
        (&json!("oval"), &json!(false))
    );
    assert_eq!(the_eye(&agent, group).pupil_shape, None);
    let radial = agent.said("update_eye", json!({"id": group, "fibers": true}));
    assert_eq!(radial["eye"]["iris_pattern"], json!("radial"));
    let collar = agent.said("update_eye", json!({"id": group, "iris_pattern": "two_tone"}));
    assert_eq!(
        (&collar["eye"]["iris_pattern"], &collar["eye"]["fibers"]),
        (&json!("two_tone"), &json!(false))
    );

    // A bad value is refused, saying the setting and what it takes, and
    // nothing changes.
    let before = kept(&agent);
    for (asked, why) in [
        (
            json!({"pupil_shape": "star"}),
            "`pupil_shape` is one of: round, oval, slit, horizontal_slit, rounded_rectangle",
        ),
        (
            json!({"iris_pattern": "plaid"}),
            "`iris_pattern` is one of: solid, radial, natural_fibres, spiral, two_tone, irregular_fibres",
        ),
        (
            json!({"texture_amount": 0}),
            "`texture_amount` is a share from 0.1 to 1",
        ),
        (
            json!({"texture_variation": 2}),
            "`texture_variation` is a share from 0 to 1",
        ),
        (
            json!({"fibre_spacing": 5}),
            "`fibre_spacing` is a length in mm from 0.4 to 4",
        ),
        (json!({"fibre_length": 0.05}), "`fibre_length` is a share from 0.1 to 1"),
        (json!({"spiral_turn": 90}), "`spiral_turn` is degrees from -80 to 80"),
        (json!({"inner_ring": "yes"}), "`inner_ring` is true or false"),
        (
            json!({"limbus_width": 4}),
            "`limbus_width` is a length in mm from 0.1 to 3",
        ),
        (
            json!({"expression": "smug"}),
            "`expression` is one of: neutral, happy, sad, angry, surprised, sleepy, curious, friendly",
        ),
        (
            json!({"expression_intensity": 1.5}),
            "`expression_intensity` is a share from 0 to 1",
        ),
        (
            json!({"eyebrow": "bushy"}),
            "`eyebrow` is true or false, or an object of any of `on`, `shape`, `thickness`, `rise`, `stitch`, `thread`",
        ),
        (
            json!({"eyebrow": {"colour": "#000000"}}),
            "(`eyebrow.colour` isn't one)",
        ),
        (
            json!({"eyebrow": {"thickness": 5}}),
            "`eyebrow.thickness` is a length in mm from 0.4 to 4",
        ),
        (
            json!({"eyebrow": {"shape": "bushy"}}),
            "`eyebrow.shape` is one of: arched, soft, straight, angled",
        ),
        (
            json!({"eyebrow": {"rise": 0}}),
            "`eyebrow.rise` is a share from 0.1 to 1",
        ),
        (
            json!({"eyebrow": {"stitch": "fill"}}),
            "`eyebrow.stitch` is one of: satin, run",
        ),
        (json!({"eyebrow": {"on": 1}}), "`eyebrow.on` is true or false"),
        (json!({"eyebrow": {"thread": "dark"}}), "`eyebrow.thread`"),
        (json!({"lid_shading": 1}), "`lid_shading` is true or false"),
        (json!({"lid_shade_thread": "dark"}), "`lid_shade_thread`"),
    ] {
        let mut on = asked.clone();
        on["id"] = json!(group);
        agent.refused("update_eye", on, why);
        agent.refused("add_eye", asked, why);
    }
    assert_eq!(kept(&agent), before);
}

#[test]
fn a_pair_of_eyes_has_an_expression_an_eyebrow_and_a_pattern_on_both_eyes_and_keeps_them_unlinked() {
    use broidy_engine::model::{Expression, EyeSide, IrisPattern, SmartKind};
    let mut agent = Agent::new("eye-pair-dressed");
    agent.start("pair.svg", json!({"hoop": {"width": 130, "height": 180}}));
    let made = agent.said(
        "add_eye",
        json!({
            "style": "cartoon", "pair": true, "width": 26, "iris_pattern": "natural_fibres", "inner_ring": true,
            "expression": "angry", "expression_intensity": 1, "eyebrow": {"on": true, "shape": "soft"},
            "lid_shading": true, "pupil_shape": "horizontal_slit",
        }),
    );
    let group = made["group"].as_u64().expect("its group");
    // Each eye has each, by its side.
    let parts = parts_of(&made);
    for part in ["fibers", "inner_ring", "eyebrow", "lid_shading", "pupil"] {
        for side in ["left", "right"] {
            let part = format!("{side}/{part}");
            assert!(parts.contains(&part), "{part}: {parts:?}");
        }
    }
    let set = &made["eye"];
    assert_eq!(
        (
            &set["pair"],
            &set["expression"],
            &set["iris_pattern"],
            &set["pupil_shape"],
            &set["eyebrow"]["shape"]
        ),
        (
            &json!(true),
            &json!("angry"),
            &json!("natural_fibres"),
            &json!("horizontal_slit"),
            &json!("soft")
        ),
        "{set}"
    );
    let SmartKind::EyePair(pair) = eye_kept(&agent, "pair.svg", group) else {
        panic!("a pair");
    };
    for side in EyeSide::BOTH {
        let eye = pair.settings(side);
        assert_eq!(eye.expression, Some(Expression::Angry), "{side:?}");
        assert_eq!(eye.iris_pattern_sewn(), IrisPattern::NaturalFibres, "{side:?}");
        assert!(eye.eyebrow_sewn().on && eye.lid_shading && eye.inner_ring, "{side:?}");
    }
    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["issues"], json!([]), "{checked}");
    // Read back, the same; set apart, the left eye's own as `left_eye`,
    // given back by its side.
    assert_eq!(agent.said("get_object", json!({"id": group}))["eye"], made["eye"]);
    agent.said("update_eye", json!({"id": group, "linked": false}));
    let one = agent.said(
        "update_eye",
        json!({"id": group, "side": "left", "expression": "sad", "eyebrow": {"shape": "straight"}}),
    );
    assert_eq!(
        (&one["left_eye"]["expression"], &one["left_eye"]["eyebrow"]["shape"]),
        (&json!("sad"), &json!("straight"))
    );
    assert_eq!(
        (&one["eye"]["expression"], &one["eye"]["eyebrow"]["shape"]),
        (&json!("angry"), &json!("soft"))
    );
    // Unlinked into two eyes, each keeps what it had.
    let two = agent.said("unlink_eye_pair", json!({"id": group}));
    let eyes = two["eyes"].as_array().expect("two eyes");
    assert_eq!(
        (&eyes[0]["eye"]["expression"], &eyes[1]["eye"]["expression"]),
        (&json!("sad"), &json!("angry"))
    );
    for eye in eyes {
        let set = &eye["eye"];
        assert_eq!(
            (
                &set["iris_pattern"],
                &set["pupil_shape"],
                &set["inner_ring"],
                &set["lid_shading"],
                &set["eyebrow"]["on"]
            ),
            (
                &json!("natural_fibres"),
                &json!("horizontal_slit"),
                &json!(true),
                &json!(true),
                &json!(true)
            ),
            "{set}"
        );
        let parts = parts_of(eye);
        assert!(parts.contains(&"eyebrow".to_string()), "{parts:?}");
    }
    let checked = agent.said("check_design", json!({}));
    assert_eq!(checked["issues"], json!([]), "{checked}");
}

#[test]
fn an_eye_made_by_an_agent_alone_or_a_pair_is_checked_with_nothing_to_tell_of() {
    use broidy_engine::model::EyePreset;
    for preset in EyePreset::ALL {
        for pair in [false, true] {
            let mut agent = Agent::new("checked-eye");
            agent.start("checked.svg", json!({"hoop": {"width": 130, "height": 130}}));
            let name = preset.name().to_lowercase().replace([' ', '-'], "_");
            let made = agent.said("add_eye", json!({"preset": name, "pair": pair}));
            assert_eq!(made["preset"], json!(name));
            let checked = agent.said("check_design", json!({}));
            assert_eq!(checked["issues"], json!([]), "{name}, a pair {pair}: {checked}");
        }
    }
}

#[test]
fn an_agent_learns_the_eyes_there_are_from_the_tools_themselves() {
    use broidy_engine::model::{EyePreset, EyeStyle};
    let mut agent = Agent::new("eye-tools");
    let tools = agent.ask("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .expect("tools")
        .clone();
    let tool = |name: &str| {
        (tools.iter())
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("{name} isn't offered"))
            .clone()
    };
    let add = tool("add_eye");
    let properties = &add["inputSchema"]["properties"];
    assert_eq!(
        properties["style"]["enum"],
        json!(["cute", "animal", "cartoon", "realistic", "anime", "cat", "sleeping"])
    );
    assert_eq!(properties["preset"]["enum"].as_array().map(Vec::len), Some(16));
    assert_eq!(properties["preset"]["enum"][0], "tiny_teddy_bear");
    for (key, least, most) in [
        ("lashes", json!(0), json!(30)),
        ("highlights", json!(0), json!(2)),
        ("width", json!(1.0), json!(400.0)),
        ("iris_size", json!(0.1), json!(1.0)),
        ("separation", json!(1.0), json!(150.0)),
        ("pair_turn", json!(-360.0), json!(360.0)),
    ] {
        assert_eq!(
            (&properties[key]["minimum"], &properties[key]["maximum"]),
            (&least, &most),
            "{key}"
        );
    }
    assert_eq!(properties["look"]["items"]["minimum"], json!(-1.0));
    // The settings 0.4.0 brought, each with the engine's own range.
    for (key, least, most) in [
        ("texture_amount", 0.1, 1.0),
        ("texture_variation", 0.0, 1.0),
        ("fibre_spacing", 0.4, 4.0),
        ("fibre_length", 0.1, 1.0),
        ("spiral_turn", -80.0, 80.0),
        ("limbus_width", 0.1, 3.0),
        ("expression_intensity", 0.0, 1.0),
    ] {
        assert_eq!(
            (&properties[key]["minimum"], &properties[key]["maximum"]),
            (&json!(least), &json!(most)),
            "{key}"
        );
    }
    for (key, many) in [("pupil_shape", 5), ("iris_pattern", 6), ("expression", 8)] {
        assert_eq!(properties[key]["enum"].as_array().map(Vec::len), Some(many), "{key}");
    }
    assert_eq!(properties["expression"]["enum"][0], "neutral");
    for key in ["inner_ring", "lid_shading"] {
        assert_eq!(properties[key]["type"], "boolean", "{key}");
    }
    assert!(properties["lid_shade_thread"]["description"].is_string());
    let brow = &properties["eyebrow"]["anyOf"];
    assert_eq!(brow[0]["type"], "boolean");
    let fields = &brow[1]["properties"];
    assert_eq!(
        (&fields["thickness"]["minimum"], &fields["thickness"]["maximum"]),
        (&json!(0.4), &json!(4.0))
    );
    assert_eq!(
        (&fields["rise"]["minimum"], &fields["rise"]["maximum"]),
        (&json!(0.1), &json!(1.0))
    );
    assert_eq!(fields["shape"]["enum"], json!(["arched", "soft", "straight", "angled"]));
    assert_eq!(fields["stitch"]["enum"], json!(["satin", "run"]));
    assert_eq!(fields["on"]["type"], "boolean");
    assert!(fields["thread"]["description"].is_string());
    // Each style and preset at its size, in the words of the tool.
    let said = add["description"].as_str().expect("what it's for");
    for style in EyeStyle::ALL {
        let name = serde_json::to_value(style).expect("its name");
        let (wide, high) = style.usual();
        let size = format!("{} ({wide} x {high} mm", name.as_str().expect("a name"));
        assert!(said.contains(&size), "{size}: {said}");
    }
    for preset in EyePreset::ALL {
        let name = preset.name().to_lowercase().replace([' ', '-'], "_");
        let (wide, high) = preset.size();
        assert!(said.contains(&format!("{name} (")), "{name}: {said}");
        assert!(said.contains(&format!("{wide} x {high} mm")), "{name}: {said}");
    }
    // Every setting an eye keeps is one of its arguments, and
    // update_eye's; and every one a pair has.
    let kept = serde_json::to_value(broidy_engine::model::Eye::default()).expect("an eye's settings");
    let update = tool("update_eye");
    let keys = (kept.as_object().expect("settings").keys().cloned()).chain(
        [
            "pair",
            "separation",
            "pair_turn",
            "mirror",
            "linked",
            "shared_gaze",
            "shared_light",
            "pupil_shape",
            "iris_pattern",
            "texture_amount",
            "texture_variation",
            "fibre_spacing",
            "fibre_length",
            "spiral_turn",
            "inner_ring",
            "limbus_width",
            "expression",
            "expression_intensity",
            "eyebrow",
            "lid_shading",
            "lid_shade_thread",
        ]
        .map(String::from),
    );
    for key in keys {
        assert!(properties.get(&key).is_some(), "add_eye: {key}");
        assert!(
            update["inputSchema"]["properties"].get(&key).is_some(),
            "update_eye: {key}"
        );
    }
    assert_eq!(
        update["inputSchema"]["properties"]["side"]["enum"],
        json!(["left", "right"])
    );
    assert_eq!(update["inputSchema"]["required"], json!(["design", "id"]));
    let unlink = tool("unlink_eye_pair");
    assert_eq!(unlink["inputSchema"]["required"], json!(["design", "id"]));
}

#[test]
fn an_eye_is_made_in_an_apps_design_as_one_change_in_its_own_words_where_it_holds_groups() {
    let app = App::default();
    let holds = crate::Holds {
        whole: true,
        files: true,
        arranged: true,
        picks: true,
        window: false,
    };
    app.0.lock().expect("the shelf").holds = holds;
    let mut agent = Agent::new("hosted-eye");
    agent.session = Session::hosted(Box::new(app.clone()), broidy_engine::text::Fonts::new(), &[]);
    agent.said("new_design", json!({"name": "Bear"}));
    let revision = || app.0.lock().expect("the shelf").designs[0].2;
    let before = revision();

    // One change of the app's, the pair and its eyes' parts named as the
    // app names its own.
    let made = agent.said(
        "add_eye",
        json!({"design": "Bear", "preset": "friendly_cartoon", "pair": true}),
    );
    assert_eq!(revision(), before + 1);
    assert_eq!(made["name"], "Olho 1", "{made}");
    let names: Vec<&str> = (made["objects"].as_array().expect("its parts").iter())
        .filter_map(|row| row["name"].as_str())
        .collect();
    assert_eq!(
        names[..6],
        [
            "Esclera do olho esquerdo",
            "Esclera do olho direito",
            "Íris do olho esquerdo",
            "Íris do olho direito",
            "Pupila do olho esquerdo",
            "Pupila do olho direito",
        ]
    );
    let group = made["group"].clone();
    agent.said("update_eye", json!({"design": "Bear", "id": group, "lashes": 3}));
    assert_eq!(revision(), before + 2);
    // Unlinked: the left keeps the pair's name, the right is a new eye of
    // the app's.
    let unlinked = agent.said("unlink_eye_pair", json!({"design": "Bear", "id": group}));
    assert_eq!(revision(), before + 3);
    assert_eq!(
        (&unlinked["eyes"][0]["name"], &unlinked["eyes"][1]["name"]),
        (&json!("Olho 1"), &json!("Olho 2"))
    );
    // Taken back there, one change at a time.
    agent.said("undo", json!({"design": "Bear"}));
    assert_eq!(
        agent.said("get_object", json!({"design": "Bear", "id": group}))["eye"]["pair"],
        true
    );
    agent.said("undo", json!({"design": "Bear"}));
    agent.said("undo", json!({"design": "Bear"}));
    assert!(app.0.lock().expect("the shelf").designs[0].1.objects.is_empty());

    // Offered where a design is held whole with its groups; not where it
    // isn't.
    let offered = |holds: Option<crate::Holds>| {
        let names: Vec<&str> = crate::offered_with(holds).iter().map(|tool| tool.name).collect();
        ["add_eye", "update_eye", "unlink_eye_pair"].map(|name| names.contains(&name))
    };
    assert_eq!(offered(None), [true; 3]);
    assert_eq!(offered(Some(holds)), [true; 3]);
    assert_eq!(offered(Some(crate::Holds::default())), [false; 3]);
    assert_eq!(
        offered(Some(crate::Holds {
            arranged: false,
            ..holds
        })),
        [false; 3]
    );
}

/// A host with a window, as the desktop app is: what it was asked to
/// teach and to say of its window, and whether a lesson has the window.
#[derive(Clone, Default)]
struct Windowed {
    app: App,
    taught: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
    lesson: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    /// What it holds besides its window, where it's more than the least.
    more: Option<crate::Holds>,
    /// The person has asked to be shown (teaching mode).
    teaching: std::sync::Arc<std::sync::Mutex<bool>>,
    /// What it was asked to put to the person: teach it, or do it.
    offered: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    /// The pictures it was asked to read, each as it was asked.
    pictures: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
}

impl crate::Host for Windowed {
    fn designs(&self) -> Vec<crate::Listed> {
        self.app.designs()
    }
    fn revision(&self, id: &str) -> Option<u64> {
        self.app.revision(id)
    }
    fn read(&self, id: &str) -> Result<(Design, u64), String> {
        self.app.read(id)
    }
    fn write(&self, id: &str, design: &Design) -> Result<(), String> {
        self.app.write(id, design)
    }
    fn create(&self, design: &Design) -> Result<String, String> {
        self.app.create(design)
    }
    fn undo(&self, id: &str) -> Result<(), String> {
        self.app.undo(id)
    }
    fn holds(&self) -> crate::Holds {
        crate::Holds {
            window: true,
            ..self.more.unwrap_or_default()
        }
    }
    fn teaching(&self) -> bool {
        *self.teaching.lock().expect("teaching")
    }
    fn offer(&self, task: &str) -> crate::session::Said {
        self.offered.lock().expect("offered").push(task.to_string());
        Ok(vec![
            json!({"type": "text", "text": json!({"asked": true}).to_string()}),
        ])
    }
    fn teach(&self, lesson: &serde_json::Map<String, Value>) -> crate::session::Said {
        self.taught.lock().expect("taught").push(Value::Object(lesson.clone()));
        Ok(vec![json!({"type": "text", "text": "Shown: 1 step."})])
    }
    fn guide(&self, asked: &serde_json::Map<String, Value>) -> crate::session::Said {
        let topic = asked.get("topic").and_then(Value::as_str).unwrap_or("overview");
        Ok(vec![json!({"type": "text", "text": format!("The guide's {topic}.")})])
    }
    fn drawing(&self, asked: &serde_json::Map<String, Value>) -> crate::session::Said {
        self.pictures
            .lock()
            .expect("pictures")
            .push(Value::Object(asked.clone()));
        Ok(vec![json!({"type": "text", "text": "Read: 4 parts."})])
    }
    fn lesson(&self) -> Option<String> {
        self.lesson.lock().expect("lesson").clone()
    }
}

/// A lesson is shown in a window: `teach`, `gui_guide` and
/// `reference_shapes` (a picture read for a lesson that draws it) are
/// offered by a host that has one, and handed to it as they were
/// called; with designs kept as files there's no window, which a call
/// by name is told. While a lesson has the window, a tool that only
/// looks is answered with a note that it's playing, and one that
/// changes the design isn't run.
#[test]
fn a_lesson_is_taught_where_theres_a_window() {
    // With files: none is offered, and a call says why.
    let mut alone = Agent::new("teach-alone");
    let names: Vec<&str> = crate::offered(false).iter().map(|tool| tool.name).collect();
    assert!(!names.contains(&"teach") && !names.contains(&"gui_guide"), "{names:?}");
    assert!(!names.contains(&"reference_shapes"), "{names:?}");
    assert_eq!(names.len(), 71);
    for tool in ["teach", "gui_guide", "reference_shapes"] {
        let why = alone
            .call(tool, json!({"steps": [{"say": "Take the Fill tool."}]}))
            .expect_err("no window");
        assert!(why.contains("window") && why.contains("in words"), "{why}");
    }

    // With a window: both, and the least a host has.
    let host = Windowed::default();
    let mut agent = Agent::new("teach-window");
    agent.session = Session::hosted(Box::new(host.clone()), broidy_engine::text::Fonts::new(), &[]);
    let listed = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools").clone();
    let tool = |name: &str| (tools.iter().find(|tool| tool["name"] == name)).unwrap_or_else(|| panic!("no {name}"));
    let teach = tool("teach");
    let has: Vec<&str> = (teach["inputSchema"]["properties"]
        .as_object()
        .expect("arguments")
        .keys())
    .map(String::as_str)
    .collect();
    assert_eq!(
        has,
        [
            "draft",
            "from",
            "more",
            "practice",
            "reference_drawing",
            "show_draft",
            "steps",
            "stop",
            "title",
            "video_title"
        ]
    );
    // A step may say which earlier step it puts right, for a video.
    let step = &teach["inputSchema"]["properties"]["steps"]["items"]["properties"];
    let has: Vec<&str> = step
        .as_object()
        .expect("a step's own")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(has, ["do", "fixes", "say"]);
    let fixes = step["fixes"]["properties"].as_object().expect("what a fix has");
    assert_eq!(
        fixes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["do", "say", "step"]
    );
    let said = teach["description"].as_str().unwrap();
    assert!(
        said.contains("`fixes`") && said.contains("left out of the video"),
        "{said}"
    );
    let drawing = &teach["inputSchema"]["properties"]["reference_drawing"];
    let has: Vec<&str> = (drawing["properties"].as_object().expect("a drawing's own").keys())
        .map(String::as_str)
        .collect();
    assert_eq!(has, ["captions", "from_part", "id"]);
    assert_eq!(drawing["required"], json!(["id", "captions"]));
    assert_eq!(teach["annotations"]["readOnlyHint"], false);
    let told = teach["description"].as_str().expect("told");
    for word in [
        "gui_guide",
        "screen",
        "point",
        "`more`",
        "`from`",
        "outside the design",
        "Layers",
        "out of sight",
        "`draft`",
        "show_draft",
        "picture",
        "`practice`",
        "Split",
        "reference_shapes",
        "`reference_drawing`",
        "`captions`",
        "`from_part`",
        "Reference Image…",
        "Two calls to its first step: reference_shapes reads the picture, once",
        "Draw well: an exact shape with its own tool",
        "Curvature where any of it curves",
        "the first point too, clicked twice before the next",
        "the Pen only where every side is straight",
        "no shape laid under parts that cover it",
        "only for a lesson about drawing freehand",
        "the Border tool",
        "so it isn't drafted or read a second time first",
    ] {
        assert!(told.contains(word), "the description doesn't say {word}");
    }
    let guide = tool("gui_guide");
    assert_eq!(guide["annotations"]["readOnlyHint"], true);
    assert_eq!(
        crate::offered_with(Some(crate::Holds::default())).len() + 3,
        tools.len()
    );
    // A picture read for a lesson that draws it: it looks, and changes
    // nothing.
    let shapes = tool("reference_shapes");
    assert_eq!(shapes["annotations"]["readOnlyHint"], true);
    let has: Vec<&str> = (shapes["inputSchema"]["properties"]
        .as_object()
        .expect("arguments")
        .keys())
    .map(String::as_str)
    .collect();
    assert_eq!(has, ["colors", "most", "path", "reference"]);
    let properties = &shapes["inputSchema"]["properties"];
    assert_eq!(
        (&properties["colors"]["minimum"], &properties["colors"]["maximum"]),
        (&json!(2), &json!(10))
    );
    assert_eq!(
        (&properties["most"]["minimum"], &properties["most"]["maximum"]),
        (&json!(1), &json!(40))
    );
    let told = shapes["description"].as_str().expect("told");
    for word in [
        "`reference_drawing`",
        "captions",
        "Reference Image…",
        "PNG",
        "JPEG",
        "32 MB",
        "home folder",
        "never written",
        "24",
    ] {
        assert!(told.contains(word), "reference_shapes' description doesn't say {word}");
    }
    // (No tool makes a picture, and none is spoken of.)
    for told in tools.iter().map(|tool| tool["description"].as_str().expect("told")) {
        assert!(!told.contains("make_picture"), "{told}");
    }
    assert!(!tools.iter().any(|tool| tool["name"] == "make_picture"));

    // Handed over as it was called, and the host's answer given back.
    let lesson = json!({"title": "A fill", "steps": [{"say": "Take the Fill tool.", "do": [{"tool": "Fill"}]}]});
    let said = agent.call("teach", lesson.clone()).expect("taught");
    assert_eq!(said[0]["text"], "Shown: 1 step.");
    assert_eq!(*host.taught.lock().expect("taught"), vec![lesson]);
    let said = agent.call("gui_guide", json!({"topic": "tools"})).expect("guided");
    assert_eq!(said[0]["text"], "The guide's tools.");
    let picture = json!({"path": "/Users/someone/Pictures/house.png", "most": 12});
    let said = agent.call("reference_shapes", picture.clone()).expect("read");
    assert_eq!(said[0]["text"], "Read: 4 parts.");
    assert_eq!(*host.pictures.lock().expect("pictures"), vec![picture]);
    let why = agent
        .call("reference_shapes", json!({"url": "https://example.com/house.png"}))
        .expect_err("a file on this computer alone");
    assert!(why.contains("no argument `url`"), "{why}");
    assert_eq!(host.pictures.lock().expect("pictures").len(), 1);
    // (What a video of the lesson opens on goes to the window with the
    // lesson; what's no argument of the tool is said not to be one.)
    let titled = json!({"steps": [], "video_title": "A fill"});
    agent.call("teach", titled.clone()).expect("taken");
    assert_eq!(host.taught.lock().expect("taught").last(), Some(&titled));
    host.taught.lock().expect("taught").pop();
    let why = agent
        .call("teach", json!({"steps": [], "ending": "A fill"}))
        .expect_err("no such argument");
    assert!(why.contains("no argument `ending`"), "{why}");

    // While a lesson has the window.
    agent.said("new_design", json!({"name": "Rose"}));
    *host.lesson.lock().expect("lesson") = Some("A lesson is playing (step 2 of 5).".to_string());
    let looked = agent
        .call("get_design", json!({"design": "d1"}))
        .expect("a look isn't an error");
    assert!(
        (looked.iter()).any(|block| block["text"].as_str().is_some_and(|text| text.contains("step 2 of 5"))),
        "{looked:?}"
    );
    let why = agent
        .call(
            "add_shape",
            json!({"design": "d1", "shape": {"kind": "circle", "radius": 5}, "stitch": {"kind": "fill"}, "thread": "#c8102e"}),
        )
        .expect_err("the design is the lesson's");
    assert!(why.contains("step 2 of 5") && why.contains("wasn't done"), "{why}");
    assert_eq!(crate::Host::read(&host.app, "d1").expect("there").0.objects.len(), 0);
    // (The lesson's own are always taken.)
    agent.call("teach", json!({"stop": true})).expect("taken");
    agent.call("gui_guide", json!({})).expect("taken");
    let said = agent.call("reference_shapes", json!({"reference": 1})).expect("taken");
    assert_eq!(said.len(), 1, "{said:?}");
    // Once it's over, as ever.
    *host.lesson.lock().expect("lesson") = None;
    let looked = agent.call("get_design", json!({"design": "d1"})).expect("a look");
    assert_eq!(looked.len(), 1);
}

/// What the two tools say of themselves has an agent reach the first
/// step in few calls: the guide is one answer, with topics only for
/// what's rarely needed; a lesson isn't drafted by default nor watched
/// as it plays; and a thread is one action.
#[test]
fn the_lessons_tools_ask_for_few_calls_before_the_first_step() {
    let host = Windowed::default();
    let mut agent = Agent::new("teach-quick");
    agent.session = Session::hosted(Box::new(host.clone()), broidy_engine::text::Fonts::new(), &[]);
    let listed = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools").clone();
    let tool = |name: &str| (tools.iter().find(|tool| tool["name"] == name)).unwrap_or_else(|| panic!("no {name}"));
    let guide = tool("gui_guide");
    // (The topics that are offered: the two that aren't in the one
    // answer. The others are still answered, for whoever asks.)
    assert_eq!(
        guide["inputSchema"]["properties"]["topic"]["enum"],
        json!(["menus", "screen"])
    );
    let told = guide["description"].as_str().expect("told");
    for word in ["one answer", "once", "`menus`", "`screen`"] {
        assert!(told.contains(word), "the guide's description doesn't say {word}");
    }
    for word in ["`by_hand`", "`places`", "`tools`", "`panels`"] {
        assert!(!told.contains(word), "the guide's description still says {word}");
    }
    let teach = tool("teach");
    let told = teach["description"].as_str().expect("told");
    for word in [
        "{\"thread\": \"#",
        "nearest",
        "with no topic, once",
        "Don't read `screen` to watch a lesson",
        "rarely",
        "the first two or three steps",
    ] {
        assert!(told.contains(word), "the description doesn't say {word}");
    }
    for word in [
        "Use it where what gets drawn matters",
        "gui_guide for the tools, menus, panels",
    ] {
        assert!(!told.contains(word), "the description still says {word}");
    }
    let does = teach["inputSchema"]["properties"]["steps"]["items"]["properties"]["do"]["description"]
        .as_str()
        .expect("told");
    assert!(does.contains("point, zoom, thread"), "{does}");
}

/// The Agent panel has two agents behind its one conversation, and the
/// server is told which is calling: the teacher has the tools that look
/// and `teach`, and none that changes a design by itself; the one that
/// works has every tool but `teach`, and the card to ask with; an agent
/// from outside has every tool but the card. A tool that isn't its
/// caller's is refused when it's called, too, and each is told what the
/// server is in its own words.
#[test]
fn the_panels_two_agents_each_have_their_own_tools() {
    use crate::Role;
    let host = Windowed {
        more: Some(crate::Holds {
            whole: true,
            files: true,
            arranged: true,
            picks: true,
            window: true,
        }),
        ..Windowed::default()
    };
    let mut agent = Agent::new("roles");
    agent.session = Session::hosted(Box::new(host.clone()), broidy_engine::text::Fonts::new(), &[]);
    let names = |agent: &mut Agent| -> Vec<(String, bool)> {
        let listed = agent.ask("tools/list", json!({}));
        (listed["result"]["tools"].as_array().expect("tools").iter())
            .map(|tool| {
                (
                    tool["name"].as_str().expect("a name").to_string(),
                    tool["annotations"]["readOnlyHint"] == true,
                )
            })
            .collect()
    };
    let has = |tools: &[(String, bool)], name: &str| tools.iter().any(|(tool, _)| tool == name);

    // From outside: every tool, `teach` with them, and no card.
    let outside = names(&mut agent);
    assert_eq!(outside.len(), 78);
    assert!(has(&outside, "teach") && has(&outside, "gui_guide") && has(&outside, "add_shape"));
    assert!(has(&outside, "reference_shapes"));
    assert!(!has(&outside, "ask_teach_or_do"));
    let why = agent
        .call("ask_teach_or_do", json!({"task": "a satin border"}))
        .expect_err("the panel's own");
    assert!(why.contains("Agent panel"), "{why}");
    assert!(host.offered.lock().expect("offered").is_empty());

    // The teacher: what looks, and the lesson. Nothing else.
    agent.session.acts_as(Some(Role::Teacher));
    let teachers = names(&mut agent);
    let mut listed: Vec<&str> = teachers.iter().map(|(name, _)| name.as_str()).collect();
    let mut wanted = crate::TEACHERS.to_vec();
    listed.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(listed, wanted);
    assert_eq!(teachers.len(), 16);
    assert!(has(&teachers, "reference_shapes"));
    for (name, looks) in &teachers {
        assert_eq!(*looks, name != "teach", "{name}");
    }
    agent.session.acts_as(None);
    agent.said("new_design", json!({"name": "Rose"}));
    agent.session.acts_as(Some(Role::Teacher));
    for (tool, given) in [
        (
            "add_shape",
            json!({"design": "d1", "shape": {"kind": "circle", "radius": 5}, "stitch": {"kind": "fill"}, "thread": "#c8102e"}),
        ),
        ("undo", json!({"design": "d1"})),
        ("select_objects", json!({"design": "d1", "objects": []})),
        ("save_design", json!({"design": "d1"})),
        ("export", json!({"design": "d1", "path": "/tmp/rose.pes"})),
        ("new_design", json!({"name": "Another"})),
        ("ask_teach_or_do", json!({"task": "a satin border"})),
    ] {
        let why = agent.call(tool, given).expect_err("not the teacher's");
        assert!(why.contains("teacher") && why.contains("lesson"), "{tool}: {why}");
    }
    assert_eq!(crate::Host::read(&host.app, "d1").expect("there").0.objects.len(), 0);
    assert_eq!(crate::Host::designs(&host.app).len(), 1);
    // (Its own it has.)
    agent.call("get_design", json!({"design": "d1"})).expect("a look");
    agent
        .call("teach", json!({"steps": [{"say": "Take the Fill tool."}]}))
        .expect("a lesson");
    agent
        .call("reference_shapes", json!({"path": "/Users/someone/Pictures/house.png"}))
        .expect("a picture read");

    // The one that works: all but the lesson, and the card.
    agent.session.acts_as(Some(Role::Work));
    let works = names(&mut agent);
    assert_eq!(works.len(), 78);
    assert!(has(&works, "reference_shapes"));
    assert!(!has(&works, "teach") && has(&works, "ask_teach_or_do") && has(&works, "gui_guide"));
    let taught = host.taught.lock().expect("taught").len();
    let why = agent
        .call("teach", json!({"steps": [{"say": "Take the Fill tool."}]}))
        .expect_err("not the work agent's");
    assert!(why.contains("ask_teach_or_do") && why.contains("in words"), "{why}");
    assert_eq!(host.taught.lock().expect("taught").len(), taught);

    // What each is told of the server.
    let mut told = |role: Option<Role>| {
        agent.session.acts_as(role);
        let answer = agent.ask(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
        );
        answer["result"]["instructions"].as_str().expect("told").to_string()
    };
    let (outside, teacher, work) = (told(None), told(Some(Role::Teacher)), told(Some(Role::Work)));
    assert!(teacher.contains("teach") && teacher.contains("gui_guide") && !teacher.contains("add_drawing"));
    assert!(work.contains("ask_teach_or_do") && work.starts_with(&outside));
    assert!(!outside.contains("ask_teach_or_do"));

    // A role is the panel's to give, on the address: with its mark.
    assert_eq!(Role::Teacher.query(), "panel=1&role=teacher");
    assert_eq!(Role::asked(&Role::Work.query()), Some(Role::Work));
    assert_eq!(Role::asked("role=teacher&panel=1"), Some(Role::Teacher));
    for query in [
        "",
        "role=teacher",
        "panel=1",
        "panel=1&role=boss",
        "panel=0&role=teacher",
    ] {
        assert_eq!(Role::asked(query), None, "{query}");
    }
}

/// The agent that works puts the choice to the person, to be shown how
/// or to have it done, with `ask_teach_or_do`: what was asked, in a few
/// words, handed to the app, whose answer is the tool's.
#[test]
fn the_work_agent_asks_whether_to_teach_or_do() {
    let host = Windowed::default();
    let mut agent = Agent::new("card");
    agent.session = Session::hosted(Box::new(host.clone()), broidy_engine::text::Fonts::new(), &[]);
    agent.session.acts_as(Some(crate::Role::Work));
    for given in [json!({}), json!({"task": "  "}), json!({"task": 3})] {
        let why = agent.call("ask_teach_or_do", given).expect_err("needs what was asked");
        assert!(why.contains("task"), "{why}");
    }
    assert!(host.offered.lock().expect("offered").is_empty());
    let said = agent
        .call("ask_teach_or_do", json!({"task": " a satin border round the leaf "}))
        .expect("asked");
    assert_eq!(said[0]["text"], json!({"asked": true}).to_string());
    assert_eq!(
        *host.offered.lock().expect("offered"),
        ["a satin border round the leaf"]
    );
    // (With designs kept as files there's nobody to ask.)
    let mut alone = Agent::new("card-alone");
    alone.session.acts_as(Some(crate::Role::Work));
    assert!(alone.call("ask_teach_or_do", json!({"task": "a border"})).is_err());
}

/// An agent from outside isn't told with each message whether the
/// person wants to be shown: while teaching mode is on, the design it
/// reads says so. The panel's own agents are told another way.
#[test]
fn an_outside_agent_reads_teaching_mode_in_the_design() {
    let host = Windowed::default();
    let mut agent = Agent::new("mode");
    agent.session = Session::hosted(Box::new(host.clone()), broidy_engine::text::Fonts::new(), &[]);
    agent.said("new_design", json!({"name": "Rose"}));
    let read = |agent: &mut Agent| agent.said("get_design", json!({"design": "d1"}));
    assert!(read(&mut agent).get("teaching_mode").is_none());
    *host.teaching.lock().expect("teaching") = true;
    let said = read(&mut agent);
    let told = said["teaching_mode"].as_str().expect("said");
    assert!(told.contains("teach") && told.contains("shown"), "{told}");
    for role in [crate::Role::Teacher, crate::Role::Work] {
        agent.session.acts_as(Some(role));
        assert!(read(&mut agent).get("teaching_mode").is_none(), "{role:?}");
    }
}
