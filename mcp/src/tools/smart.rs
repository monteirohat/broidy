//! The tools for smart objects: a flower made as the app's Flower
//! Generator makes one, set otherwise as its panel sets it, and a smart
//! object made an ordinary group, as Convert to Editable Paths does.

use super::{At, THREAD, Tool, pair};
use crate::session::{Session, chart_keys};
use crate::smart::{self, Setting, Takes};
use broidy_engine::model::{FlowerPreset, FlowerStyle};
use serde_json::{Map, Value, json};

pub(super) fn tools() -> Vec<Tool> {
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
    let mut add = settings();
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
    let mut update = settings();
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
        Tool {
            name: "convert_to_paths",
            title: "Convert to editable paths",
            description: "Makes a smart object (a flower, or an eye made in the app) an ordinary group, as the app's Convert to Editable Paths does: its parts stay as they are, each an ordinary object to change by itself, and it's no longer made from anything. Given its group's id or any of its parts'. Its answer: the `group`, its `name` and its `objects`. One undo makes it a smart object again.".into(),
            arguments: json!({
                "id": {"type": "integer", "description": "The smart object: its group's id, or any of its parts'."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            at: At::Smart,
            run: Session::convert_to_paths,
        },
    ]
}

/// A flower's settings, each as it's asked for: every one the flower
/// keeps.
fn settings() -> Map<String, Value> {
    (smart::flower_keys().into_iter())
        .map(|key| {
            let said = match smart::setting(&key) {
                Some(setting) => schema(setting),
                // (One the table doesn't name yet: as the flower keeps it.)
                None => json!({"description": "As get_object says it of a flower."}),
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
    }
}
