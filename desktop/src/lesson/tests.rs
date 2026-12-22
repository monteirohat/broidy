use super::*;
use crate::app::Command;
use crate::panels::Panel;
use crate::tools::Tool;
use broidy_engine::geom::{Path as Outline, Rect, pt};
use broidy_engine::model::{Color, Design, FillStitch, Object, Stitch};
use serde_json::{Value, json};

/// A design with a square in it, called as the app would call it.
fn design() -> Design {
    let mut design = Design::new("Lesson");
    let mut square = Object::new(
        Outline::rect(Rect::new(pt(-10.0, -10.0), pt(10.0, 10.0))),
        Stitch::Fill(FillStitch::default()),
        Color::rgb(0x2B, 0x6C, 0xC4),
    );
    square.name = "Fill 1".into();
    design.add(square);
    design
}

fn read_in(given: Value, design: &Design, joining: bool) -> Result<Call, String> {
    read(
        &given,
        &Window {
            design,
            joining,
            pictures: &[],
            own: false,
        },
    )
}

fn given(lesson: Value) -> Result<Call, String> {
    read_in(lesson, &design(), false)
}

fn steps(lesson: Value) -> Vec<Step> {
    match given(lesson) {
        Ok(Call::Steps(lesson)) => lesson.steps,
        other => panic!("not a lesson: {other:?}"),
    }
}

fn refused(lesson: Value) -> String {
    match given(lesson) {
        Err(why) => why,
        Ok(call) => panic!("taken: {call:?}"),
    }
}

/// A lesson of one step that does one thing.
fn doing(action: Value) -> Value {
    json!({"steps": [{"say": "Watch this.", "do": [action]}]})
}

fn done(action: Value) -> Does {
    steps(doing(action)).remove(0).actions.remove(0).does
}

#[test]
fn a_lesson_needs_steps_and_each_its_sentence() {
    assert!(refused(json!({})).contains("`steps`"));
    assert!(refused(json!({"steps": []})).contains("at least one step"));
    assert!(refused(json!({"steps": "one"})).contains("`steps` is a list"));
    let unsaid = refused(json!({"steps": [{"say": "First."}, {"do": []}]}));
    assert!(unsaid.contains("Step 2") && unsaid.contains("`say`"), "{unsaid}");
    let blank = refused(json!({"steps": [{"say": "  "}]}));
    assert!(blank.contains("Step 1") && blank.contains("`say`"), "{blank}");
}

#[test]
fn a_step_of_words_alone_is_a_step() {
    let taken = steps(json!({"title": "  Rows  ", "steps": [{"say": "A fill is rows of stitches."}]}));
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].say, "A fill is rows of stitches.");
    assert!(taken[0].actions.is_empty());
    let Ok(Call::Steps(lesson)) = given(json!({"title": "  Rows  ", "more": true, "steps": [{"say": "One."}]})) else {
        panic!("a lesson");
    };
    assert_eq!(lesson.title.as_deref(), Some("Rows"));
    assert!(lesson.more);
}

#[test]
fn a_step_holds_thirty_actions_and_a_call_forty_steps() {
    let many = |count: usize| -> Vec<Value> { (0..count).map(|_| json!({"key": "Escape"})).collect() };
    assert_eq!(
        steps(json!({"steps": [{"say": "Many.", "do": many(30)}]}))[0]
            .actions
            .len(),
        30
    );
    let over = refused(json!({"steps": [{"say": "Too many.", "do": many(31)}]}));
    assert!(
        over.contains("Step 1") && over.contains("31") && over.contains("30") && over.contains("two steps"),
        "{over}"
    );
    let said = |count: usize| -> Vec<Value> { (0..count).map(|_| json!({"say": "On."})).collect() };
    assert_eq!(steps(json!({"steps": said(40)})).len(), 40);
    let over = refused(json!({"steps": said(41)}));
    assert!(
        over.contains("41") && over.contains("40") && over.contains("another call"),
        "{over}"
    );
}

#[test]
fn a_tool_is_taken_by_its_name_and_a_shape_by_what_its_called() {
    assert_eq!(done(json!({"tool": "Pen"})), Does::Tool(Tool::Pen));
    assert_eq!(done(json!({"tool": "running stitch tool"})), Does::Tool(Tool::Run));
    assert_eq!(done(json!({"tool": "Satin Column:"})), Does::Tool(Tool::SatinColumn));
    for (said, tool) in [
        ("rect", Tool::Rectangle),
        ("Square", Tool::Rectangle),
        ("circle", Tool::Ellipse),
        ("oval", Tool::Ellipse),
        ("Star", Tool::Star),
        ("Line", Tool::Line),
        ("Fill", Tool::Fill),
        ("satin", Tool::Satin),
        ("Running", Tool::Run),
    ] {
        assert_eq!(done(json!({"tool": said})), Does::Tool(tool), "{said}");
    }
    let unknown = refused(doing(json!({"tool": "Lasso"})));
    assert!(
        unknown.contains("Step 1, action 1") && unknown.contains("Lasso") && unknown.contains("Satin Column"),
        "{unknown}"
    );
}

#[test]
fn an_action_has_one_verb() {
    let none = refused(doing(json!({"tip": "Look."})));
    assert!(
        none.contains("Step 1, action 1") && none.contains("tool, menu, panel"),
        "{none}"
    );
    let two = refused(doing(json!({"tool": "Pen", "click": "Fill"})));
    assert!(
        two.contains("`click`") && two.contains("`tool`") && two.contains("one"),
        "{two}"
    );
}

#[test]
fn a_menu_path_is_read_whatever_its_case_its_arrow_or_its_dots() {
    let zoom = Does::Menu {
        path: vec!["View".into(), "Zoom to Fit".into()],
        command: Some(Command::ZoomToFit),
        file: None,
    };
    assert_eq!(done(json!({"menu": "View › Zoom to Fit"})), zoom);
    assert_eq!(done(json!({"menu": "view > zoom to fit…"})), zoom);
    assert_eq!(done(json!({"menu": "VIEW>Zoom To Fit..."})), zoom);
    // A path may stop at a menu, which is left open.
    let open = Does::Menu {
        path: vec!["Edit".into()],
        command: None,
        file: None,
    };
    assert_eq!(done(json!({"menu": "Edit"})), open);
    // The whole path is needed, from the top.
    let short = refused(doing(json!({"menu": "Zoom to Fit"})));
    assert!(short.contains("gui_guide") && short.contains("menus"), "{short}");
    assert!(refused(doing(json!({"menu": "View › Twirl"}))).contains("Twirl"));
    // A panel's item in the View menu shows it, or closes it.
    assert_eq!(
        done(json!({"menu": "View › Layers"})),
        Does::Menu {
            path: vec!["View".into(), "Layers".into()],
            command: Some(Command::Panel(Panel::Layers)),
            file: None,
        }
    );
}

#[test]
fn a_panel_and_a_kind_are_ones_there_are() {
    assert_eq!(done(json!({"panel": "Stitch"})), Does::Panel(Panel::Stitch));
    assert_eq!(done(json!({"panel": "layers panel"})), Does::Panel(Panel::Layers));
    let unknown = refused(doing(json!({"panel": "Swatches"})));
    assert!(
        unknown.contains("Swatches") && unknown.contains("Transform"),
        "{unknown}"
    );
    let kind = refused(doing(json!({"click": {"label": "Spacing", "kind": "knob"}})));
    assert!(
        kind.contains("knob") && kind.contains("slider") && kind.contains("field"),
        "{kind}"
    );
    let click = done(json!({"click": {"label": "Spacing", "panel": "Stitch", "kind": "number"}}));
    assert_eq!(
        click,
        Does::Click {
            at: Place::Control {
                label: "Spacing".into(),
                panel: Some(Panel::Stitch),
                kind: Some(Kind::Field),
                at: None,
            },
            double: false,
            right: false,
            file: None,
        }
    );
    // The agent's own panel isn't a lesson's.
    let agents = refused(doing(json!({"panel": "Agent"})));
    assert!(agents.contains("Agent") && agents.contains("lesson"), "{agents}");
    assert!(refused(doing(json!({"click": {"label": "Send", "panel": "Agent"}}))).contains("lesson"));
}

#[test]
fn a_place_is_a_control_an_object_a_spot_or_a_layers_row() {
    assert_eq!(
        done(json!({"point": "Undo"})),
        Does::Point(Place::Control {
            label: "Undo".into(),
            panel: None,
            kind: None,
            at: None,
        })
    );
    // A point of a control, as of an object: how far along a slider.
    assert_eq!(
        done(json!({"point": {"label": "Angle", "kind": "slider", "at": [0.75, 0.5]}})),
        Does::Point(Place::Control {
            label: "Angle".into(),
            panel: None,
            kind: Some(Kind::Slider),
            at: Some((0.75, 0.5)),
        })
    );
    let off = refused(doing(json!({"point": {"label": "Angle", "at": [1.5, 0.5]}})));
    assert!(off.contains("`at`") && off.contains("0 to 1"), "{off}");
    assert_eq!(
        done(json!({"click": {"object": "Fill 1", "at": [0.25, 0.5]}, "double": true})),
        Does::Click {
            at: Place::Object {
                which: Which::Name("Fill 1".into()),
                at: Some((0.25, 0.5)),
            },
            double: true,
            right: false,
            file: None,
        }
    );
    assert_eq!(
        done(json!({"point": {"object": 0}})),
        Does::Point(Place::Object {
            which: Which::Index(0),
            at: None,
        })
    );
    assert_eq!(
        done(json!({"point": {"mm": [3, -4.5]}})),
        Does::Point(Place::Mm(3.0, -4.5))
    );
    assert_eq!(
        done(json!({"point": {"layer": "Fill 1"}})),
        Does::Point(Place::Layer("Fill 1".into()))
    );
    let forms = refused(doing(json!({"click": {"near": "the top"}})));
    assert!(forms.contains("label") && forms.contains("object") && forms.contains("mm") && forms.contains("layer"));
    assert!(refused(doing(json!({"click": {"mm": [1]}}))).contains("pair of numbers"));
    assert!(refused(doing(json!({"click": {"object": "Fill 1", "at": "middle"}}))).contains("pair of numbers"));
    assert!(refused(doing(json!({"click": {"object": true}}))).contains("a name or"));
    // Broidy has no thread connections to take hold of.
    assert!(refused(doing(json!({"click": {"connection": "Fill 1"}}))).contains("connection"));
}

#[test]
fn a_drag_has_both_ends_and_no_more_than_sixty_places_between() {
    let drag = done(json!({"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [10, 5]}, "via": [{"mm": [5, 0]}]}}));
    assert_eq!(
        drag,
        Does::Drag {
            from: Place::Mm(0.0, 0.0),
            via: vec![Place::Mm(5.0, 0.0)],
            to: Place::Mm(10.0, 5.0),
        }
    );
    let held = steps(doing(
        json!({"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [1, 1]}}, "shift": true, "alt": true}),
    ));
    assert_eq!(
        held[0].actions[0].held,
        Held {
            shift: true,
            alt: true,
            cmd: false,
        }
    );
    assert!(refused(doing(json!({"drag": {"from": {"mm": [0, 0]}}}))).contains("`from` and `to`"));
    assert!(
        refused(doing(
            json!({"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [1, 1]}, "via": 3}})
        ))
        .contains("`via`")
    );
    let via: Vec<Value> = (0..61).map(|i| json!({"mm": [i, 0]})).collect();
    let long = refused(doing(
        json!({"drag": {"from": {"mm": [0, 0]}, "to": {"mm": [1, 1]}, "via": via}}),
    ));
    assert!(long.contains("61") && long.contains("60"), "{long}");
}

#[test]
fn text_is_typed_and_entered_unless_its_said_not_to_be() {
    assert_eq!(
        done(json!({"type": "4.5"})),
        Does::Type {
            text: "4.5".into(),
            enter: true,
        }
    );
    assert_eq!(
        done(json!({"type": "Hello", "enter": false})),
        Does::Type {
            text: "Hello".into(),
            enter: false,
        }
    );
    assert!(refused(doing(json!({"type": 4.5}))).contains("text"));
}

#[test]
fn a_key_is_named_in_words_in_signs_or_with_flags() {
    use eframe::egui::Key;
    let plain = |key: Key| Does::Key { key };
    assert_eq!(done(json!({"key": "Escape"})), plain(Key::Escape));
    assert_eq!(done(json!({"key": "esc"})), plain(Key::Escape));
    assert_eq!(done(json!({"key": "Return"})), plain(Key::Enter));
    assert_eq!(done(json!({"key": "Del"})), plain(Key::Delete));
    assert_eq!(done(json!({"key": "Up"})), plain(Key::ArrowUp));
    assert_eq!(done(json!({"key": "v"})), plain(Key::V));
    // A modifier in the name is held as one given beside it is.
    let shifted = steps(doing(json!({"key": "Shift+Tab"})));
    assert_eq!(shifted[0].actions[0].does, plain(Key::Tab));
    assert!(shifted[0].actions[0].held.shift);
    let opted = steps(doing(json!({"key": "⌥Left"})));
    assert_eq!(opted[0].actions[0].does, plain(Key::ArrowLeft));
    assert!(opted[0].actions[0].held.alt);
    // With the command modifier it's a command's keys, and runs it.
    for keys in ["Cmd+Z", "ctrl-z", "⌘Z", "Mod+Z", "Command+z"] {
        let Does::Shortcut { command, .. } = done(json!({"key": keys})) else {
            panic!("{keys}");
        };
        assert_eq!(command, Command::Undo, "{keys}");
    }
    let Does::Shortcut { command, .. } = done(json!({"key": "Z", "cmd": true, "shift": true})) else {
        panic!("with flags");
    };
    assert_eq!(command, Command::Redo);
    let Does::Shortcut { command, .. } = done(json!({"key": "Cmd+Shift+G"})) else {
        panic!("ungroup");
    };
    assert_eq!(command, Command::Ungroup);
    let unknown = refused(doing(json!({"key": "Hyper+Z"})));
    assert!(unknown.contains("Hyper") && unknown.contains("Escape"), "{unknown}");
    assert!(refused(doing(json!({"key": "F13"}))).contains("F13"));
    // A command-key combination that's no command's isn't sent.
    let none = refused(doing(json!({"key": "Cmd+J"})));
    assert!(
        none.contains("no command") && none.contains("gui_guide") && none.contains("dialog"),
        "{none}"
    );
}

#[test]
fn a_zoom_is_on_an_object_or_on_a_spot_so_wide() {
    assert_eq!(
        done(json!({"zoom": {"object": "Fill 1"}})),
        Does::Zoom(ZoomTo::Object(Which::Name("Fill 1".into())))
    );
    assert_eq!(
        done(json!({"zoom": {"mm": [2, 3]}})),
        Does::Zoom(ZoomTo::Spot {
            mm: (2.0, 3.0),
            across: 10.0,
        })
    );
    assert_eq!(
        done(json!({"zoom": {"mm": [2, 3], "across_mm": 40}})),
        Does::Zoom(ZoomTo::Spot {
            mm: (2.0, 3.0),
            across: 40.0,
        })
    );
    assert!(refused(doing(json!({"zoom": "in"}))).contains("object"));
    assert!(refused(doing(json!({"zoom": {"mm": [2, 3], "across_mm": 0}}))).contains("above 0"));
}

#[test]
fn a_note_goes_with_its_action_and_a_blank_one_is_none() {
    let taken = steps(json!({"steps": [{"say": "Look.", "do": [
        {"point": "Undo", "tip": " Takes the last change back. "},
        {"point": "Redo", "tip": "   "},
    ]}]}));
    assert_eq!(taken[0].actions[0].tip.as_deref(), Some("Takes the last change back."));
    assert_eq!(taken[0].actions[1].tip, None);
}

#[test]
fn what_the_design_hasnt_is_refused_before_anything_is_shown() {
    let missing = refused(doing(json!({"click": {"object": "Satin 4"}})));
    assert!(
        missing.contains("Step 1, action 1")
            && missing.contains("Satin 4")
            && missing.contains("Fill 1")
            && missing.contains("None of the lesson has been shown"),
        "{missing}"
    );
    assert!(refused(doing(json!({"point": {"layer": "Run 9"}}))).contains("Run 9"));
    assert!(refused(doing(json!({"zoom": {"object": 3}}))).contains("has 1 object"));
    assert!(
        refused(doing(
            json!({"drag": {"from": {"object": "Fill 1"}, "to": {"object": "Fill 2"}}})
        ))
        .contains("Fill 2")
    );
    // Past the first action that may make or rename objects, names are
    // looked up when their step comes.
    let later = json!({"steps": [
        {"say": "Draw a line.", "do": [{"tool": "Line"}, {"drag": {"from": {"mm": [0, 20]}, "to": {"mm": [10, 20]}}}]},
        {"say": "Pick it.", "do": [{"click": {"object": "Run 1"}}]},
    ]});
    assert_eq!(steps(later).len(), 2);
    // The arrow, a panel, Escape and a look round make none.
    let still = refused(json!({"steps": [
        {"say": "Look.", "do": [{"tool": "Select"}, {"panel": "Stitch"}, {"key": "Escape"}, {"menu": "View › Zoom to Fit"}]},
        {"say": "Pick it.", "do": [{"click": {"object": "Run 1"}}]},
    ]}));
    assert!(still.contains("Step 2, action 1") && still.contains("Run 1"), "{still}");
    // Steps joining a lesson that's playing aren't checked for names.
    let joining = read_in(doing(json!({"click": {"object": "Satin 4"}})), &design(), true);
    assert!(joining.is_ok(), "{joining:?}");
}

#[test]
fn a_file_goes_with_import_alone_and_is_one_there_is() {
    let folder = std::env::temp_dir().join(format!("broidy-lesson-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("leaf.svg");
    std::fs::write(&file, "<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
    let import = done(json!({"menu": "File › Import…", "file": file}));
    assert_eq!(
        import,
        Does::Menu {
            path: vec!["File".into(), "Import…".into()],
            command: Some(Command::Import),
            file: Some(file.clone()),
        }
    );
    let Does::Shortcut {
        command, file: named, ..
    } = done(json!({"key": "Cmd+Shift+I", "file": file}))
    else {
        panic!("Import's keys");
    };
    assert_eq!((command, named), (Command::Import, Some(file.clone())));
    let gone = refused(doing(
        json!({"menu": "File › Import…", "file": folder.join("none.svg")}),
    ));
    assert!(gone.contains("none.svg") && gone.contains("no file"), "{gone}");
    let other = refused(doing(json!({"menu": "View › Grid", "file": file})));
    assert!(other.contains("`file`") && other.contains("Import"), "{other}");
    assert!(refused(doing(json!({"click": "Undo", "file": file}))).contains("`file`"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_lesson_never_reaches_outside_the_design() {
    // Each by its menu, and by its keys where it has them: a file's
    // dialog, a file written, printing, a machine, the update, the
    // agent's own, the app's settings, another design, the clipboard.
    for (menu, keys) in [
        ("File › New", Some("Cmd+N")),
        ("File › Open…", Some("Cmd+O")),
        ("File › Open Recent", None),
        ("File › Import…", Some("Cmd+Shift+I")),
        ("File › Gallery", None),
        ("File › Save", Some("Cmd+S")),
        ("File › Save As…", Some("Cmd+Shift+S")),
        ("File › Export…", Some("Cmd+E")),
        ("File › Send to Machine…", None),
        ("File › Print", None),
        ("File › Print › Worksheet…", Some("Cmd+P")),
        ("File › Print › Template…", None),
        ("Edit › Cut", Some("Cmd+X")),
        ("Edit › Copy", Some("Cmd+C")),
        ("Edit › Paste", Some("Cmd+V")),
        ("Edit › Settings…", Some("Cmd+,")),
        ("View › Agent", None),
        ("View › Ask Agent…", Some("Cmd+K")),
        ("Extensions", None),
        ("Extensions › Get Extensions…", None),
        ("Extensions › Add Extension…", None),
        ("Extensions › Manage Extensions…", None),
        ("Extensions › Open Extensions Folder", None),
        ("Window › Enter Full Screen", None),
        ("Help › About Broidy", None),
        ("Help › Check for Updates…", None),
        ("Help › What's New in Broidy", None),
        ("Help › Contact Support…", None),
    ] {
        let by_menu = refused(doing(json!({"menu": menu})));
        assert!(
            by_menu.contains("Step 1, action 1") && by_menu.contains("outside the design"),
            "{menu}: {by_menu}"
        );
        if let Some(keys) = keys {
            let by_keys = refused(doing(json!({"key": keys})));
            assert!(by_keys.contains("outside the design"), "{keys}: {by_keys}");
        }
    }
    // Open isn't a lesson's even with its file named.
    let named = refused(doing(json!({"menu": "File › Open…", "file": "/tmp/a.svg"})));
    assert!(named.contains("outside the design"), "{named}");
}

/// A draft is a whole lesson of its own, tried out of sight; and the
/// one drafted last is shown with `show_draft`, given by itself.
#[test]
fn a_draft_is_a_whole_lesson_and_show_draft_is_given_by_itself() {
    let steps = json!([{"say": "One."}]);
    match given(json!({"steps": steps, "draft": true})) {
        Ok(Call::Steps(given)) => assert!(given.draft && !given.more),
        other => panic!("{other:?}"),
    }
    match given(json!({"steps": steps})) {
        Ok(Call::Steps(given)) => assert!(!given.draft),
        other => panic!("{other:?}"),
    }
    assert_eq!(given(json!({"show_draft": true})), Ok(Call::ShowDraft));
    // (Said no to, it's as if it weren't there.)
    assert!(matches!(
        given(json!({"steps": steps, "show_draft": false, "draft": false})),
        Ok(Call::Steps(_))
    ));
    let with_steps = refused(json!({"show_draft": true, "steps": steps}));
    assert!(with_steps.contains("by itself"), "{with_steps}");
    let in_parts = refused(json!({"draft": true, "more": true, "steps": steps}));
    assert!(
        in_parts.contains("every step") && in_parts.contains("`more`"),
        "{in_parts}"
    );
    let changing = refused(json!({"draft": true, "from": 1, "steps": steps}));
    assert!(changing.contains("`from`"), "{changing}");
    for flag in ["draft", "show_draft"] {
        let mut lesson = json!({"steps": steps});
        lesson[flag] = json!("yes");
        let why = refused(lesson);
        assert!(why.contains(flag) && why.contains("true or false"), "{why}");
    }
}

/// `practice` is true or false, goes with a lesson of its own (in parts
/// too, or drafted), and not with `from`, which changes the open one.
#[test]
fn practice_is_read_with_a_lesson_of_its_own() {
    let read = |lesson: Value| match given(lesson) {
        Ok(Call::Steps(given)) => Ok(given),
        Ok(_) => Err("no steps".to_string()),
        Err(why) => Err(why),
    };
    let step = json!({"say": "One."});
    assert!(!read(json!({"steps": [step]})).unwrap().practice);
    assert!(read(json!({"practice": true, "steps": [step]})).unwrap().practice);
    assert!(!read(json!({"practice": false, "steps": [step]})).unwrap().practice);
    let drafted = read(json!({"practice": true, "draft": true, "steps": [step]})).unwrap();
    assert!(drafted.practice && drafted.draft);
    let parts = read(json!({"practice": true, "more": true, "steps": [step]})).unwrap();
    assert!(parts.practice && parts.more);
    let why = read(json!({"practice": "yes", "steps": [step]})).unwrap_err();
    assert!(why.contains("`practice` is true or false"), "{why}");
    let why = read(json!({"practice": true, "from": 2, "steps": [step]})).unwrap_err();
    assert!(why.contains("`practice`") && why.contains("`from`"), "{why}");
}

#[test]
fn a_video_title_is_taken_with_a_lesson_where_its_given_in_words() {
    let titled = |lesson: Value| match given(lesson) {
        Ok(Call::Steps(lesson)) => (lesson.title, lesson.video_title),
        other => panic!("not a lesson: {other:?}"),
    };
    let both = titled(json!({"steps": [{"say": "One."}], "title": "Rows", "video_title": " How rows are sewn "}));
    assert_eq!(both, (Some("Rows".to_string()), Some("How rows are sewn".to_string())));
    // (Left out, or with nothing in it, there's none: the video opens
    // on the title.)
    for none in [json!(null), json!(""), json!("  ")] {
        let lesson = json!({"steps": [{"say": "One."}], "title": "Rows", "video_title": none});
        assert_eq!(titled(lesson), (Some("Rows".to_string()), None));
    }
    assert_eq!(titled(json!({"steps": [{"say": "One."}]})), (None, None));
    let why = refused(json!({"steps": [{"say": "One."}], "video_title": 3}));
    assert!(why.contains("`video_title`") && why.contains("a string"), "{why}");
}

/// A step may say which earlier step it puts right, and how that step
/// is done right, for a video of the lesson: it's taken, kept with the
/// step as given, and the step itself is shown as any other.
#[test]
fn a_steps_fixes_is_taken_and_kept_with_it_for_a_video() {
    let fix = json!({"step": 1, "do": [{"key": "Escape"}], "say": "Press Escape."});
    let lesson = json!({"steps": [
        {"say": "One.", "do": [{"key": "Enter"}]},
        {"say": "Two.", "do": [{"key": "Escape"}], "fixes": fix},
    ]});
    let Ok(Call::Steps(taken)) = given(lesson) else {
        panic!("a lesson with `fixes` isn't taken");
    };
    assert_eq!(taken.steps.len(), 2);
    assert_eq!(taken.steps[1].given["fixes"], fix);
    assert_eq!(taken.steps[1].actions.len(), 1);
    // What it must be: an object, with an earlier step's number and
    // what's done there, one action to thirty, each as a step's own.
    let with = |fixes: Value| {
        refused(json!({"steps": [
            {"say": "One."},
            {"say": "Two.", "fixes": fixes},
        ]}))
    };
    for (fixes, said) in [
        (json!("step 1"), "an object"),
        (json!({"do": [{"key": "Escape"}]}), "`step`"),
        (json!({"step": 0, "do": [{"key": "Escape"}]}), "`step`"),
        (json!({"step": 2, "do": [{"key": "Escape"}]}), "an earlier step"),
        (json!({"step": 1}), "`do`"),
        (json!({"step": 1, "do": []}), "`do`"),
        (json!({"step": 1, "do": [{"nothing": 1}]}), "action 1"),
        (json!({"step": 1, "do": [{"key": "Escape"}], "say": 3}), "`say`"),
    ] {
        let why = with(fixes.clone());
        assert!(
            why.contains("Step 2") && why.contains("`fixes`") && why.contains(said),
            "{fixes}: {why}"
        );
    }
    let many: Vec<Value> = (0..31).map(|_| json!({"key": "Escape"})).collect();
    let why = with(json!({"step": 1, "do": many}));
    assert!(why.contains("30 at most"), "{why}");
}

#[test]
fn stop_is_a_call_of_its_own() {
    assert!(matches!(given(json!({"stop": true})), Ok(Call::Stop)));
    assert!(refused(json!({"stop": true, "steps": [{"say": "One."}]})).contains("`stop`"));
}

#[test]
fn a_tool_and_a_panel_are_named_in_the_windows_language_too() {
    // (English is taken whatever the window speaks: the names of each
    // language are asked of its own words.)
    let portuguese = crate::words::Language::Portuguese.words();
    assert_eq!(tool_named(portuguese.run, portuguese), Some(Tool::Run));
    assert_eq!(tool_named("running stitch", portuguese), Some(Tool::Run));
    assert_eq!(panel_named(portuguese.layers, portuguese), Some(Panel::Layers));
    assert_eq!(panel_named("Layers", portuguese), Some(Panel::Layers));
    assert_ne!(portuguese.layers, "Layers");
}

#[test]
fn a_picture_is_laid_by_a_click_on_its_row_alone_and_only_one_thats_been_read() {
    let design = Design::new("pictures");
    let known = [std::path::PathBuf::from("/pictures/house.png")];
    let reading = |given: Value, own: bool| {
        super::read(
            &given,
            &Window {
                design: &design,
                joining: false,
                pictures: &known,
                own,
            },
        )
    };
    let lay = |file: &str, on: &str| json!({"steps": [{"say": "Lay it.", "do": [{"click": on, "file": file}]}]});
    let Ok(Call::Steps(given)) = reading(lay("/pictures/house.png", "Reference Image…"), false) else {
        panic!("a picture that's been read is laid");
    };
    let Does::Click { file, .. } = &given.steps[0].actions[0].does else {
        panic!("a click");
    };
    assert_eq!(file.as_deref(), Some(std::path::Path::new("/pictures/house.png")));
    // One that hasn't been read; and a file on any other control.
    let why = reading(lay("/pictures/other.png", "Reference Image…"), false).unwrap_err();
    assert!(why.contains("reference_shapes") && why.contains("other.png"), "{why}");
    let why = reading(lay("/pictures/house.png", "Undo"), false).unwrap_err();
    assert!(why.contains("Reference Image…"), "{why}");
    let why = reading(
        json!({"steps": [{"say": "No.", "do": [{"click": {"mm": [0, 0]}, "file": "/pictures/house.png"}]}]}),
        false,
    )
    .unwrap_err();
    assert!(why.contains("Reference Image…"), "{why}");
}

#[test]
fn the_mark_of_a_pictures_part_is_the_apps_own_to_put_and_its_own_steps_may_be_as_many_as_a_lesson_holds() {
    let design = Design::new("marks");
    let reading = |given: Value, own: bool| {
        super::read(
            &given,
            &Window {
                design: &design,
                joining: false,
                pictures: &[],
                own,
            },
        )
    };
    let mark = json!({"plan": "p1", "k": 3, "n": 2, "first": true, "last": true, "draw": "path",
        "box_mm": [1.0, 2.0, 3.0, 4.5], "points": 7});
    let marked = json!({"steps": [{"say": "Draw it.", "part": mark}]});
    let Ok(Call::Steps(own)) = reading(marked.clone(), true) else {
        panic!("read");
    };
    let part = own.steps[0].part.clone().expect("its mark");
    assert_eq!((part.plan.as_str(), part.k, part.n, part.points), ("p1", 3, 2, 7));
    assert_eq!((part.first, part.last, part.draw.as_str()), (true, true, "path"));
    assert_eq!(part.bounds, Some([1.0, 2.0, 3.0, 4.5]));
    assert!(own.steps[0].given.get("part").is_some());
    // An agent's own step with such a mark: read without it, and kept
    // without it.
    let Ok(Call::Steps(theirs)) = reading(marked, false) else {
        panic!("read");
    };
    assert!(theirs.steps[0].part.is_none() && theirs.steps[0].given.get("part").is_none());
    // Forty steps a call for an agent; as many as a lesson holds for
    // the app's own.
    let many: Vec<Value> = (0..45).map(|k| json!({"say": format!("Step {k}.")})).collect();
    assert!(reading(json!({"steps": many}), false).is_err());
    assert!(reading(json!({"steps": many}), true).is_ok());
    let more: Vec<Value> = (0..51).map(|k| json!({"say": format!("Step {k}.")})).collect();
    assert!(reading(json!({"steps": more}), true).is_err());
}
