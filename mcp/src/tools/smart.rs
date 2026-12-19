//! The tools for smart objects: a flower made as the app's Flower
//! Generator makes one, and an eye or a pair of eyes as its Eye
//! Generator does (since 0.3.17), each set otherwise as its panel sets
//! it; a pair unlinked into two eyes; and a smart object made an
//! ordinary group, as Convert to Editable Paths does.

use super::{At, THREAD, Tool, pair};
use crate::session::{Session, chart_keys};
use crate::smart::{self, Setting, Takes};
use broidy_engine::model::{EyePreset, EyeStyle, FlowerPreset, FlowerStyle};
use serde_json::{Map, Value, json};

pub(super) fn tools() -> Vec<Tool> {
    let mut tools = flower_tools();
    tools.extend(eye_tools());
    tools.push(Tool {
        name: "convert_to_paths",
        title: "Convert to editable paths",
        description: "Makes a smart object (a flower, an eye or a pair of eyes) an ordinary group, as the app's Convert to Editable Paths does: its parts stay as they are, each an ordinary object to change by itself, and it's no longer made from anything. Given its group's id or any of its parts'. Its answer: the `group`, its `name` and its `objects`. One undo makes it a smart object again.".into(),
        arguments: json!({
            "id": {"type": "integer", "description": "The smart object: its group's id, or any of its parts'."},
        }),
        needed: &["id"],
        design: true,
        looks: false,
        removes: false,
        at: At::Smart,
        run: Session::convert_to_paths,
    });
    tools
}

fn flower_tools() -> Vec<Tool> {
    let styles: Vec<String> = (FlowerStyle::ALL.into_iter())
        .zip(smart::styles())
        .map(|(style, name)| format!("{name} ({} mm: {})", style.usual(), smart::style_about(style)))
        .collect();
    let presets: Vec<String> = (FlowerPreset::ALL.into_iter())
        .map(|preset| {
            let style = (FlowerStyle::ALL.iter().position(|style| *style == preset.style()))
                .and_then(|at| smart::styles().get(at).cloned())
                .unwrap_or_default();
            format!("{} ({style}, {} mm)", smart::preset_key(preset), preset.size().0)
        })
        .collect();
    let palettes = smart::palettes();
    let made = format!(
        "Styles, each at the size its head is made where none is said: {}. Presets, each a style at a size, set and colored as suits what flower it is: {}. Palettes, the threads of all of it at once: {}.",
        styles.join("; "),
        presets.join(", "),
        palettes.join(", "),
    );
    let answer = "Its answer: the flower's `group` (its id: for update_flower, convert_to_paths, and transform_objects to move, turn or resize it whole, which has it made again there at its new size), its `name`, `smart`: \"flower\", every setting it has as `flower` (in the names these tools take: what get_object says of it), the `preset` and `palette` it's set as where it's one, `left_out` (what's asked for and isn't made at its size) and its parts, `objects`, each with its `part` (\"petal-3\", \"center\", \"border\", \"stem\", \"leaf-2\") in the order they're sewn.";
    let mut add = settings(&smart::FLOWER, smart::flower_keys(), "a flower");
    add.insert(
        "preset".into(),
        json!({"type": "string", "enum": smart::presets(), "description": "A preset to make it from: its style, at its size, set and colored as the preset has it. Or `style`: one or the other."}),
    );
    add.insert(
        "palette".into(),
        json!({"type": "string", "enum": palettes, "description": "The threads of all of it at once: its petals', center's, border's, stem's and leaves'. Set before the threads given with it."}),
    );
    add.insert(
        "name".into(),
        json!({"type": "string", "description": "What its group is called. \"Flower\" and the first number no group has, where it isn't said."}),
    );
    if let Some(at) = add.get_mut("at") {
        *at = pair("The middle of its head, mm: [x, y]. The middle of the hoop, [0, 0], where it isn't said.");
    }
    let mut update = settings(&smart::FLOWER, smart::flower_keys(), "a flower");
    update.insert(
        "id".into(),
        json!({"type": "integer", "description": "The flower: its group's id, or any of its parts'."}),
    );
    update.insert(
        "preset".into(),
        json!({"type": "string", "enum": smart::presets(), "description": "A preset to set it as: where it is, as large and as turned, its stem and leaves kept, in the style, threads and all else the preset has. Or `style`: one or the other."}),
    );
    update.insert(
        "palette".into(),
        json!({"type": "string", "enum": smart::palettes(), "description": "The threads of all of it at once. Set before the threads given with it."}),
    );
    vec![
        Tool {
            name: "add_flower",
            title: "Add a flower",
            description: format!(
                "Adds a flower, as the app's Flower Generator makes one: a smart object, a group of its parts (a petal each, its center, the border round it, its stem, a leaf each), each an ordinary object sewn in its thread as the flower is set, sewn after what's there. It's made again whenever it's set otherwise (update_flower) or moved, turned or resized whole; a part changed by itself (update_object, a reshaping tool) makes it an ordinary group, as convert_to_paths does. Made from a `preset` or a `style` (a daisy where neither is said), at `at`, and set as any setting given says: given alone, `width` or `height` keeps the head's proportions. A setting given otherwise than it takes is refused, saying what it takes, and nothing is added. {made} {answer} One undo takes it back."
            ),
            arguments: Value::Object(add),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::add_flower,
        },
        Tool {
            name: "update_flower",
            title: "Set a flower",
            description: format!(
                "Sets a flower (add_flower's, or one made in the app) otherwise, as the app's Stitch panel sets one: only what's given changes, and it's made again, one change, each part that was there keeping its id, its name and what's set on it alone (hidden, locked, a trim). A `preset` sets it as the preset is, where it is and as large; a `style`, that style's petals and center, its threads, stem and leaves kept; a `palette`, its threads; then the settings given. What get_object says of it (`flower`) can be given back, whole or in part. A setting given otherwise than it takes is refused, saying what it takes, and nothing changes. {made} Its answer is add_flower's."
            ),
            arguments: Value::Object(update),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::update_flower,
        },
    ]
}

/// The eye's tools (since 0.3.17): an eye or a pair made, set otherwise
/// and a pair unlinked, as the Eye Generator and its Stitch panel do.
fn eye_tools() -> Vec<Tool> {
    let styles: Vec<String> = (EyeStyle::ALL.into_iter())
        .zip(smart::eye_styles())
        .map(|(style, name)| {
            let (wide, high) = style.usual();
            format!("{name} ({wide} x {high} mm: {})", smart::eye_style_about(style))
        })
        .collect();
    let presets: Vec<String> = (EyePreset::ALL.into_iter())
        .map(|preset| {
            let style = (EyeStyle::ALL.iter().position(|style| *style == preset.style()))
                .and_then(|at| smart::eye_styles().get(at).cloned())
                .unwrap_or_default();
            let (wide, high) = preset.size();
            format!("{} ({style}, {wide} x {high} mm)", smart::eye_preset_key(preset))
        })
        .collect();
    let made = format!(
        "Styles, each at the size it's made where none is said: {}. Presets, each a style at a size, set and colored as suits what it's an eye of: {}. How much of it is sewn goes by how large it is across the smaller way: under 4 mm its dark part alone; under 8, no white, one highlight at most, a solid iris; from 8, an expression, an eyebrow and the lid's shading; from 12, the line round the iris's rim and the inner ring; from 18, the iris's fibers and its pattern.",
        styles.join("; "),
        presets.join(", "),
    );
    let paired = "A pair (`pair`) is one smart object of two eyes, set by the same settings: its right eye's, both while they're `linked` (the left the right turned over where it's `mirror`ed, looking the same way on the cloth and lit from the same place where they're shared); `at` is its middle, half way between its eyes' inner corners, `flip` and `flop` turn it over whole, `turn` is how far each eye leans, `pair_turn` how far it's turned whole and `separation` the room between its eyes. unlink_eye_pair makes it two eyes.";
    let answer = "Its answer: the eye's `group` (its id: for update_eye, unlink_eye_pair, convert_to_paths, and transform_objects to move, turn or resize it whole, which has it made again there at its new size), its `name`, `smart`: \"eye\", every setting it has as `eye` (in the names these tools take: what get_object says of it; with `pair` and, of a pair, the pair's settings), of a pair whose eyes aren't linked its left eye's as `left_eye`, the `preset` it's set as where it's one, `left_out` (what's asked for and isn't sewn at its size) and its parts, `objects`, each with its `part` (\"sclera\", \"iris\", a shaded iris's bands \"iris-2\" on, \"pupil\", \"highlight\", \"outline\", \"lashes\", \"inner_ring\", \"eyebrow\", \"lid_shading\"…; of a pair, each eye's by its side, \"left/iris\", \"right/iris\") in the order they're sewn.";
    let both = |mut kept: Map<String, Value>| {
        kept.extend(settings(&smart::PAIR, smart::pair_keys(), "a pair"));
        kept
    };
    let mut add = both(settings(&smart::EYE, smart::eye_keys(), "an eye"));
    add.insert(
        "preset".into(),
        json!({"type": "string", "enum": smart::eye_presets(), "description": "A preset to make it from: its style, at its size, set and colored as the preset has it. Or `style`: one or the other."}),
    );
    add.insert(
        "name".into(),
        json!({"type": "string", "description": "What its group is called. \"Eye\" and the first number no group has, where it isn't said."}),
    );
    if let Some(at) = add.get_mut("at") {
        *at = pair(
            "Its middle (a pair's: half way between its eyes' inner corners), mm: [x, y]. The middle of the hoop, [0, 0], where it isn't said.",
        );
    }
    let mut update = both(settings(&smart::EYE, smart::eye_keys(), "an eye"));
    update.insert(
        "id".into(),
        json!({"type": "integer", "description": "The eye or pair: its group's id, or any of its parts'."}),
    );
    update.insert(
        "preset".into(),
        json!({"type": "string", "enum": smart::eye_presets(), "description": "A preset to set it as: where it is, as large and as turned, in the style, threads and all else the preset has. Of a pair, its eyes (the one `side` says, where they aren't linked). Or `style`: one or the other."}),
    );
    update.insert(smart::SIDE.key.into(), schema(&smart::SIDE));
    vec![
        Tool {
            name: "add_eye",
            title: "Add an eye",
            description: format!(
                "Adds an eye, or a pair of eyes, as the app's Eye Generator makes them: a smart object, a group of its parts (its white, iris, pupil, highlights, line, lashes…), each an ordinary object sewn in its thread as the eye is set, sewn after what's there. It's made again whenever it's set otherwise (update_eye) or moved, turned or resized whole; a part changed by itself (update_object, a reshaping tool) makes it an ordinary group, as convert_to_paths does. Made from a `preset` or a `style` (a cute one where neither is said), at `at`, and set as any setting given says: given alone, `width` or `height` keeps its proportions. {paired} A setting given otherwise than it takes is refused, saying what it takes, and nothing is added. {made} {answer} One undo takes it back."
            ),
            arguments: Value::Object(add),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::add_eye,
        },
        Tool {
            name: "update_eye",
            title: "Set an eye",
            description: format!(
                "Sets an eye or a pair of eyes (add_eye's, or one made in the app) otherwise, as the app's Stitch panel sets one: only what's given changes, and it's made again, one change, each part that was there keeping its id, its name and what's set on it alone (hidden, locked, a trim). A `preset` sets it as the preset is, where it is and as large; a `style`, that style's, where it is, as wide and in its own threads; then the settings given. `pair` makes an eye a pair, or a pair one eye again; a pair's own settings are set before its eyes'. What get_object says of it (`eye`, and a pair's `left_eye` with `side` \"left\") can be given back, whole or in part. {paired} A setting given otherwise than it takes is refused, saying what it takes, and nothing changes. {made} Its answer is add_eye's."
            ),
            arguments: Value::Object(update),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::update_eye,
        },
        Tool {
            name: "unlink_eye_pair",
            title: "Unlink a pair of eyes",
            description: "Unlinks a pair of eyes, as the app's Unlink Pair does: its two eyes, each an eye of its own (a smart object, set and moved by itself), set as it was in the pair and where it was, its parts the same objects (each keeping its id). The pair's group is its left eye's, its name kept; the right eye's is a new group, named as a new eye is. Given the pair's group's id or any of its parts'. Its answer: `eyes`, the left and the right, each as add_eye answers. One undo makes them a pair again.".into(),
            arguments: json!({
                "id": {"type": "integer", "description": "The pair: its group's id, or any of its parts'."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::unlink_eye_pair,
        },
    ]
}

/// A smart object's settings, each as it's asked for: every one it
/// keeps (`keys`), each by its row in `table` (of `what`).
fn settings(table: &'static [Setting], keys: Vec<String>, what: &str) -> Map<String, Value> {
    (keys.into_iter())
        .map(|key| {
            let said = match smart::setting(table, &key) {
                Some(setting) => schema(setting),
                // (One the table doesn't name yet: as it's kept.)
                None => json!({"description": format!("As get_object says it of {what}.")}),
            };
            (key, said)
        })
        .collect()
}

/// What a setting's schema says.
fn schema(setting: &Setting) -> Value {
    let about = setting.about;
    match setting.takes {
        Takes::Length(least, most) | Takes::Share(least, most) | Takes::Degrees(least, most) => {
            json!({"type": "number", "minimum": least, "maximum": most, "description": about})
        }
        Takes::Whole(least, most) => {
            json!({"type": "integer", "minimum": least, "maximum": most, "description": about})
        }
        Takes::Switch => json!({"type": "boolean", "description": about}),
        Takes::Named(names) => json!({"type": "string", "enum": names(), "description": about}),
        Takes::Thread => json!({"description": format!("{about} {THREAD} Charts: {}.", chart_keys().join(", "))}),
        Takes::Place => pair(about),
        Takes::Offset(least, most) => json!({
            "type": "array",
            "items": {"type": "number", "minimum": least, "maximum": most},
            "minItems": 2,
            "maxItems": 2,
            "description": about,
        }),
        // (A part's own settings, by their rows: petals set by themselves
        // in a list, an eyebrow as an object, or true or false alone.)
        Takes::Petals => json!({
            "type": "array",
            "items": {"type": "object", "properties": fields(&smart::PETAL), "required": ["petal"]},
            "description": about,
        }),
        Takes::Fields(table) => json!({
            "anyOf": [
                {"type": "boolean"},
                {"type": "object", "properties": fields(table), "additionalProperties": false},
            ],
            "description": about,
        }),
    }
}

/// The schema of a part's own settings, each by its row in `table`.
fn fields(table: &'static [Setting]) -> Map<String, Value> {
    (table.iter())
        .map(|setting| (setting.key.to_string(), schema(setting)))
        .collect()
}
