//! Smart objects for an agent: a flower, and an eye or a pair of eyes
//! (since 0.3.17), made, read, set otherwise and made an ordinary group,
//! as the app's Flower and Eye Generators and their Stitch panel do each;
//! and a pair unlinked into two eyes, as its Unlink Pair does.
//!
//! What a smart object is set as is said, and asked for, by the names
//! the engine keeps it under (see [`crate::smart`]): what's read of one
//! can be given back. Each call that changes it is one change.

use super::{Said, Session, bounds, row, said, thread};
use crate::args::{self, Args, mm};
use crate::smart::{self, Setting, Takes};
use broidy_engine::geom::{Point, Rect};
use broidy_engine::model::{
    Design, Eye, EyeMade, EyePair, EyePreset, EyeSide, EyeStyle, Flower, FlowerLeft, FlowerPalette, FlowerPreset,
    FlowerStyle, GroupId, ObjectId, PetalProfile, SmartKind, Strand,
};
use broidy_engine::threads::Chart;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// A notched petal's notch where it's made notched with none, as the
/// app's panel gives it one.
const NOTCH: f64 = 0.16;

/// What a smart object is, by the name an agent is told.
pub(super) fn kind(of: &SmartKind) -> &'static str {
    match of {
        SmartKind::Eye(_) | SmartKind::EyePair(_) => "eye",
        SmartKind::Flower(_) => "flower",
    }
}

/// What `id` names, of what a smart object can be: a smart object (by
/// its group's id or any of its parts'), an ordinary object, or an
/// ordinary group.
enum Named {
    Smart(GroupId),
    Object(ObjectId),
    Group(GroupId),
}

fn named(design: &Design, id: ObjectId) -> Result<Named, String> {
    if design.object(id).is_some() {
        return Ok(design.smart_of(id).map_or(Named::Object(id), Named::Smart));
    }
    let group = GroupId(id.0);
    match design.group_info(group) {
        Some(info) if info.smart.is_some() => Ok(Named::Smart(group)),
        Some(_) => Ok(Named::Group(group)),
        None => Err(format!("There's no object or group {}.", id.0)),
    }
}

/// What a smart object is set as, by the names they're asked for in,
/// under the kind of its settings: a flower's, an eye's (a pair's with
/// them), and a pair's left eye's where its eyes aren't linked.
fn set_said(of: &SmartKind) -> Vec<(&'static str, Value)> {
    match of {
        SmartKind::Flower(flower) => vec![("flower", settings_said(serde_json::to_value(flower), &smart::FLOWER))],
        SmartKind::Eye(eye) => {
            let mut said = eye_said(eye);
            said["pair"] = json!(false);
            vec![("eye", said)]
        }
        SmartKind::EyePair(pair) => {
            let pair = pair.sound();
            let mut said = vec![("eye", pair_said(&pair))];
            if !pair.linked && pair.left.is_some() {
                said.push(("left_eye", eye_in_pair_said(&pair, EyeSide::Left)));
            }
            said
        }
    }
}

/// An eye of a pair, by the names its settings are asked for in: as
/// it's set by itself, but where it is and how it's turned over, which
/// are the pair's.
fn eye_in_pair_said(pair: &EyePair, side: EyeSide) -> Value {
    let mut said = eye_said(&pair.settings(side));
    said["at"] = json!([mm(pair.at.x), mm(pair.at.y)]);
    (said["flip"], said["flop"]) = (json!(pair.flip), json!(pair.flop));
    said
}

/// An eye's settings, by the names they're asked for in: as it keeps
/// them, and its pupil's shape and its iris's pattern as they're sewn
/// (kept, where they're 0.3.16's, as `pupil_round`, `pupil_slit` and
/// `fibers` say), so each is said by one name; a switch that's off, not
/// kept where it's one since 0.3.17 (`inner_ring`, `lid_shading`), said
/// as false, so what's said is every switch.
fn eye_said(eye: &Eye) -> Value {
    let mut said = settings_said(serde_json::to_value(eye), &smart::EYE);
    let named = |kind: serde_json::Result<Value>| kind.unwrap_or_default();
    said["pupil_shape"] = named(serde_json::to_value(eye.pupil_shape_sewn()));
    said["iris_pattern"] = named(serde_json::to_value(eye.iris_pattern_sewn()));
    for setting in &smart::EYE {
        if let (Takes::Switch, None) = (setting.takes, said.get(setting.key)) {
            said[setting.key] = json!(false);
        }
    }
    said
}

/// A pair, by the names it's asked for in: its right eye's settings
/// (both's, while they're linked), and its own.
fn pair_said(pair: &EyePair) -> Value {
    let mut said = eye_in_pair_said(pair, EyeSide::Right);
    said["pair"] = json!(true);
    said["separation"] = mm(pair.separation);
    said["pair_turn"] = mm(pair.turn);
    for (key, on) in [
        ("mirror", pair.mirror),
        ("linked", pair.linked),
        ("shared_gaze", pair.shared_gaze),
        ("shared_light", pair.shared_light),
    ] {
        said[key] = json!(on);
    }
    said
}

/// A smart object, said whole: its group, what it is and is set as, its
/// parts in the order they're sewn, each with its part, and how far it
/// reaches. With `stitches`, how many stitches it has, of those.
pub(super) fn smart_said(
    design: &Design,
    group: GroupId,
    stitches: Option<&HashMap<ObjectId, usize>>,
) -> Option<Value> {
    let info = design.group_info(group)?;
    let smart = info.smart.as_ref()?;
    let mut said = json!({"group": group.0, "name": info.name, "smart": kind(&smart.of)});
    for (key, set) in set_said(&smart.of) {
        said[key] = set;
    }
    let (preset, left) = match &smart.of {
        SmartKind::Flower(flower) => {
            if let Some(palette) = FlowerPalette::of(flower) {
                said["palette"] = json!(smart::palette_key(palette));
            }
            (
                FlowerPreset::of(flower).map(smart::preset_key),
                left_said(&flower.made().left_out),
            )
        }
        SmartKind::Eye(eye) => (
            EyePreset::of(eye).map(smart::eye_preset_key),
            eye_left_said(&[eye.made()]),
        ),
        // (A pair's preset is its eyes', the right one's where they're set
        // each by itself.)
        SmartKind::EyePair(pair) => (
            EyePreset::of(&pair.settings(EyeSide::Right)).map(smart::eye_preset_key),
            eye_left_said(&pair.made()),
        ),
    };
    if let Some(preset) = preset {
        said["preset"] = json!(preset);
    }
    if !left.is_empty() {
        said["left_out"] = json!(left);
    }
    let members = design.smart_members(group);
    let mut reach = Rect::EMPTY;
    let rows: Vec<Value> = (members.iter())
        .filter_map(|id| design.object(*id))
        .map(|object| {
            reach = reach.union(object.bounds());
            let mut row = row(object, None);
            if let Some(part) = smart.parts.iter().find(|part| part.id == object.id) {
                row["part"] = json!(part.part);
            }
            row
        })
        .collect();
    said["bounds"] = bounds(reach);
    said["objects"] = json!(rows);
    if let Some(stitches) = stitches {
        let count: usize = members.iter().filter_map(|id| stitches.get(id)).sum();
        said["stitch_count"] = json!(count);
    }
    Some(said)
}

/// What's said of an object that's a part of a smart object, besides
/// what's said of any: what it's a part of, which part, and what that
/// is set as.
pub(super) fn part_said(design: &Design, id: ObjectId, said: &mut Value) {
    let Some(group) = design.smart_of(id) else {
        return;
    };
    let Some(smart) = design.smart(group) else {
        return;
    };
    said["group"] = json!(group.0);
    said["smart"] = json!(kind(&smart.of));
    if let Some(part) = smart.parts.iter().find(|part| part.id == id) {
        said["part"] = json!(part.part);
    }
    for (key, set) in set_said(&smart.of) {
        said[key] = set;
    }
}

/// What's said of a group that's not an object, asked for as one.
pub(super) fn not_an_object(design: &Design, id: ObjectId) -> Option<String> {
    let info = design.group_info(GroupId(id.0))?;
    Some(format!(
        "There's no object {}: it's a group, \"{}\" (get_design lists what's in it).",
        id.0, info.name
    ))
}

/// A smart object's settings, as they're `kept`, by the names they're
/// asked for in (the rows of `table`): lengths and degrees to the
/// hundredth, threads as they're asked for.
fn settings_said(kept: serde_json::Result<Value>, table: &'static [Setting]) -> Value {
    let mut said = kept.unwrap_or_default();
    let Some(settings) = said.as_object_mut() else {
        return Value::Null;
    };
    for (key, value) in settings.iter_mut() {
        if let Some(setting) = smart::setting(table, key) {
            value_said(key, setting.takes, value);
        }
    }
    // (An offset of nothing isn't kept with the flower: it's said, as
    // [0, 0], so what's said is every setting.)
    for setting in table {
        if let (Takes::Offset(..), false) = (setting.takes, settings.contains_key(setting.key)) {
            settings.insert(setting.key.to_string(), json!([0.0, 0.0]));
        }
    }
    said
}

/// A setting's value as it's kept, made what's said of it: lengths and
/// degrees to the hundredth, threads as they're asked for, and a part's
/// own settings each so.
fn value_said(key: &str, takes: Takes, value: &mut Value) {
    match takes {
        Takes::Length(..) | Takes::Degrees(..) => {
            if let Some(number) = value.as_f64() {
                *value = mm(number);
            }
        }
        Takes::Place => {
            if let Ok(at) = args::point_of(value, key) {
                *value = json!([mm(at.x), mm(at.y)]);
            }
        }
        Takes::Thread => {
            if let Ok(strand) = serde_json::from_value::<Strand>(value.clone()) {
                *value = strand_said(&strand);
            }
        }
        Takes::Fields(fields) => fields_said(fields, value),
        Takes::Petals => {
            for petal in value.as_array_mut().into_iter().flatten() {
                fields_said(&smart::PETAL, petal);
            }
        }
        Takes::Share(..) | Takes::Whole(..) | Takes::Switch | Takes::Named(_) | Takes::Offset(..) => {}
    }
}

/// A part's own settings (an eyebrow's, a petal's set by itself), as
/// they're kept, each by its row in `fields` made what's said of it.
fn fields_said(fields: &'static [Setting], value: &mut Value) {
    for (key, value) in value.as_object_mut().into_iter().flatten() {
        if let Some(field) = smart::setting(fields, key) {
            value_said(key, field.takes, value);
        }
    }
}

/// A thread, as it's asked for: its color; or, of a maker's spool, the
/// chart and number that name it, with its color and name.
fn strand_said(strand: &Strand) -> Value {
    let color = strand.color.to_hex();
    let Some(spool) = &strand.spool else {
        return json!(color);
    };
    let chart = (Chart::ALL.into_iter())
        .find(|chart| chart.name() == spool.chart)
        .map_or_else(|| spool.chart.clone(), |chart| chart.key().to_string());
    let mut said = json!({"chart": chart, "color": color});
    for (key, text) in [("number", &spool.number), ("name", &spool.name)] {
        if !text.is_empty() {
            said[key] = json!(text);
        }
    }
    said
}

/// What of a flower asked for isn't made at its size, a line each.
fn left_said(left: &[FlowerLeft]) -> Vec<String> {
    left.iter()
        .map(|left| match left {
            FlowerLeft::Part(part) => {
                let part = match part.key() {
                    "leaf" => "leaves",
                    key => key,
                };
                format!("{part}: too small to sew at this size")
            }
            FlowerLeft::Petals(count) => format!("petals: {count} made, more would be too narrow to sew"),
            FlowerLeft::Notches => "notches: too small to cut at this size".into(),
            FlowerLeft::Variation => "variation: it's made regular at this size".into(),
            FlowerLeft::Satin => "satin: petals too wide or too round for it are filled".into(),
            FlowerLeft::Rings(count) => format!("rings: {count} made, an inner ring would be too small to sew"),
            FlowerLeft::PetalSet(ring, petal) => format!(
                "petal_overrides: {} isn't made at this size or with so few petals, and is kept as it's set",
                broidy_engine::model::petal_key(*ring, *petal)
            ),
            FlowerLeft::Edges => "wave and scallop: too small to show at this size".into(),
            FlowerLeft::Texture => "texture: petals too narrow for its strokes are sewn as auto has them".into(),
            FlowerLeft::Branches => "vein_count: leaves too small for veins branching from their middle".into(),
        })
        .collect()
}

/// What of an eye asked for (each of a pair's) isn't sewn at its size,
/// a line each, once.
fn eye_left_said(made: &[EyeMade]) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    for made in made {
        let parts = made
            .left_out
            .iter()
            .map(|part| format!("{}: too small to sew at this size", part.key()));
        let solid =
            (made.solid).then(|| "iris_shading: sewn in one thread, too small for two bands at this size".into());
        for line in parts.chain(solid) {
            if !said.contains(&line) {
                said.push(line);
            }
        }
    }
    said
}

/// A name of those `names` gives, asked for under `key`.
fn one_of(args: &Args, key: &str, names: fn() -> Vec<String>) -> Result<Option<usize>, String> {
    let Some(asked) = args.get(key).filter(|asked| !asked.is_null()) else {
        return Ok(None);
    };
    let all = names();
    (asked.as_str())
        .and_then(|asked| all.iter().position(|name| name == asked))
        .map(Some)
        .ok_or_else(|| format!("{}.", Takes::Named(names).wanted(key)))
}

/// What's asked for a setting, as the flower keeps it: refused, saying
/// what it takes, where it's otherwise. (A part's own settings, over
/// what it `was`.)
fn setting_asked(key: &str, takes: Takes, asked: &Value, was: Option<&Value>) -> Result<Value, String> {
    let wrong = || format!("{}.", takes.wanted(key));
    let within = |least: f64, most: f64| {
        (asked.as_f64())
            .filter(|value| value.is_finite() && (least..=most).contains(value))
            .ok_or_else(wrong)
    };
    Ok(match takes {
        Takes::Length(least, most) | Takes::Share(least, most) | Takes::Degrees(least, most) => {
            json!(within(least, most)?)
        }
        Takes::Whole(least, most) => {
            let whole = within(f64::from(least), f64::from(most))?;
            if whole.fract() != 0.0 {
                return Err(wrong());
            }
            json!(whole as u32)
        }
        Takes::Switch => json!(asked.as_bool().ok_or_else(wrong)?),
        Takes::Named(names) => {
            let name = asked.as_str().filter(|name| names().iter().any(|one| one == name));
            json!(name.ok_or_else(wrong)?)
        }
        Takes::Thread => {
            let said = |why: String| format!("`{key}`: {}", why.replace("`thread` is ", "a thread is "));
            let (color, spool) = thread(asked).map_err(said)?;
            serde_json::to_value(Strand { color, spool }).map_err(|e| e.to_string())?
        }
        Takes::Place => {
            let at = args::point_of(asked, key)?;
            json!([at.x, at.y])
        }
        Takes::Offset(least, most) => {
            let at = args::point_of(asked, key).map_err(|_| wrong())?;
            let within = |share: f64| share.is_finite() && (least..=most).contains(&share);
            if !(within(at.x) && within(at.y)) {
                return Err(wrong());
            }
            json!([at.x, at.y])
        }
        Takes::Fields(fields) => {
            let mut set = was.and_then(Value::as_object).cloned().unwrap_or_default();
            if let Some(on) = asked.as_bool() {
                set.insert("on".into(), json!(on));
                return Ok(Value::Object(set));
            }
            let asked = asked.as_object().ok_or_else(wrong)?;
            let named = |field: &str| format!("{key}.{field}");
            Value::Object(
                fields_asked(fields, asked, set, named).map_err(|refused| match refused {
                    Refused::None(field) => format!("{} (`{key}.{field}` isn't one).", takes.wanted(key)),
                    Refused::Given(why) => why,
                })?,
            )
        }
        Takes::Petals => json!(petals_asked(key, asked)?),
    })
}

/// Petals set by themselves, as the flower keeps them: each `{"petal":
/// 3}` with what's set of it, by its row in [`smart::PETAL`]; refused,
/// saying what it takes, where it's otherwise.
fn petals_asked(key: &str, asked: &Value) -> Result<Vec<Value>, String> {
    let list = asked
        .as_array()
        .ok_or_else(|| format!("{}.", Takes::Petals.wanted(key)))?;
    let names: Vec<&str> = smart::PETAL.iter().map(|setting| setting.key).collect();
    (list.iter())
        .map(|petal| {
            let given = (petal.as_object())
                .filter(|given| given.contains_key("petal"))
                .ok_or_else(|| {
                    format!(
                        "`{key}`: each is a petal's number, `petal`, and what's set of it ({}).",
                        names.join(", ")
                    )
                })?;
            let kept =
                fields_asked(&smart::PETAL, given, Map::new(), str::to_string).map_err(|refused| match refused {
                    Refused::None(name) => format!("`{key}`: a petal has no `{name}`; it takes {}.", names.join(", ")),
                    Refused::Given(why) => format!("`{key}`: a petal's {}", why.trim_start_matches(' ')),
                })?;
            Ok(Value::Object(kept))
        })
        .collect()
}

/// Why a part's own setting is refused: it has none by that name, or
/// it's given otherwise than its row takes (as [`setting_asked`] says).
enum Refused {
    None(String),
    Given(String),
}

/// A part's own settings (an eyebrow's, a petal's set by itself) as
/// they're `kept`, each of those `given` set as asked, by its row in
/// `fields` and under the name `named` gives it; one given as null left
/// as it is.
fn fields_asked(
    fields: &'static [Setting],
    given: &Map<String, Value>,
    mut kept: Map<String, Value>,
    named: impl Fn(&str) -> String,
) -> Result<Map<String, Value>, Refused> {
    for (field, value) in given {
        if value.is_null() {
            continue;
        }
        let setting = smart::setting(fields, field).ok_or_else(|| Refused::None(field.clone()))?;
        let value = setting_asked(&named(field), setting.takes, value, None).map_err(Refused::Given)?;
        kept.insert(field.clone(), value);
    }
    Ok(kept)
}

/// A smart object's settings as they're `kept`, each of `keys` given
/// (but those to `skip`) set as asked: by its row in `table`, refused
/// where it's otherwise than the row takes; as it's kept, where the
/// table doesn't name it yet.
fn asked_over(
    mut kept: Value,
    table: &'static [Setting],
    keys: Vec<String>,
    skip: &[&str],
    args: &Args,
) -> Result<Value, String> {
    let settings: &mut Map<String, Value> = kept.as_object_mut().ok_or("A smart object is its settings.")?;
    for key in keys {
        let Some(asked) = args.get(&key).filter(|asked| !asked.is_null()) else {
            continue;
        };
        if skip.contains(&key.as_str()) {
            continue;
        }
        let value = match smart::setting(table, &key) {
            Some(setting) => setting_asked(&key, setting.takes, asked, settings.get(&key))?,
            // (One the table doesn't name yet: as it's kept.)
            None => asked.clone(),
        };
        settings.insert(key, value);
    }
    Ok(kept)
}

/// The flower asked for: one made anew (`was` none), from a preset or a
/// style; or `was` set otherwise. A preset or a style first, then a
/// palette, then each setting given, as the app's panel sets each.
fn flower_asked(was: Option<&Flower>, args: &Args) -> Result<Flower, String> {
    let preset = one_of(args, "preset", smart::presets)?.map(|at| FlowerPreset::ALL[at]);
    let style = one_of(args, "style", smart::styles)?.map(|at| FlowerStyle::ALL[at]);
    let palette = one_of(args, "palette", smart::palettes)?.map(|at| FlowerPalette::ALL[at]);
    if preset.is_some() && style.is_some() {
        return Err(
            "`preset` and `style` are one or the other: a preset is a style, set and colored as suits it.".into(),
        );
    }
    let at = args::point(args, "at")?.unwrap_or(Point::ZERO);
    let mut flower = match (was, preset, style) {
        (None, Some(preset), _) => preset.flower(at),
        (None, None, style) => Flower {
            at,
            ..Flower::of(style.unwrap_or_default())
        },
        (Some(was), Some(preset), _) => preset.on(was),
        (Some(was), None, Some(style)) => was.styled(style),
        (Some(was), None, None) => was.clone(),
    };
    if let Some(palette) = palette {
        flower = palette.on(&flower);
    }
    let base = flower.clone();
    let given = |key: &str| args.get(key).is_some_and(|asked| !asked.is_null());
    let kept = serde_json::to_value(&flower).map_err(|e| e.to_string())?;
    let kept = asked_over(kept, &smart::FLOWER, smart::flower_keys(), &["style"], args)?;
    let mut flower: Flower = serde_json::from_value(kept).map_err(|e| format!("The flower's settings: {e}"))?;
    // A head's width or height given alone keeps its proportions.
    match (given("width"), given("height")) {
        (true, false) if base.width > 0.0 => flower.height = base.height * flower.width / base.width,
        (false, true) if base.height > 0.0 => flower.width = base.width * flower.height / base.height,
        _ => {}
    }
    // Made notched, a petal has a notch, as the panel gives it one.
    if given("profile") && !given("notch") && flower.profile == PetalProfile::Notched && flower.notch <= 0.0 {
        flower.notch = NOTCH;
    }
    // What needs another isn't asked for without it (where it wasn't so
    // already, as the panel leaves it: leaves kept with the stem off).
    let already = |needs: fn(&Flower) -> bool| was.is_some_and(needs);
    if args.get("leaves") == Some(&json!(true)) && !flower.stem && !already(|was| was.leaves && !was.stem) {
        return Err("`leaves` needs `stem`: they're on the stem. Give `stem: true` with them.".into());
    }
    if args.get("border") == Some(&json!(true)) && !flower.center && !already(|was| was.border && !was.center) {
        return Err("`border` needs `center`: it's a line round the center. Give `center: true` with it.".into());
    }
    Ok(flower.sound())
}

/// Whether a setting is given: there, and not null.
fn given(args: &Args, key: &str) -> bool {
    args.get(key).is_some_and(|asked| !asked.is_null())
}

/// One of a pair's own settings (or of an eye's that's the pair's, of a
/// pair: `flip`, `flop`), as it's asked for: none, where it isn't given.
fn pair_asked(args: &Args, key: &str) -> Result<Option<Value>, String> {
    let setting = smart::setting(&smart::PAIR, key).or_else(|| smart::setting(&smart::EYE, key));
    match (setting, args.get(key).filter(|asked| !asked.is_null())) {
        (Some(setting), Some(asked)) => setting_asked(key, setting.takes, asked, None).map(Some),
        _ => Ok(None),
    }
}

/// A switch of a pair's, asked for.
fn switch_asked(args: &Args, key: &str) -> Result<Option<bool>, String> {
    Ok(pair_asked(args, key)?.and_then(|on| on.as_bool()))
}

/// The eye asked for: one made anew (`was` none), from a preset or a
/// style, or a pair of it; or `was` set otherwise, made a pair or one
/// eye again where `pair` says. Of a pair, its own settings first (that
/// it's linked or not first of them); then, of the eye the settings are
/// of (a pair's right one, or the one `side` says), a preset or a style,
/// then each setting given, as the app's panel sets each.
fn eye_asked(was: Option<&SmartKind>, args: &Args) -> Result<SmartKind, String> {
    let preset = one_of(args, "preset", smart::eye_presets)?.map(|at| EyePreset::ALL[at]);
    let style = one_of(args, "style", smart::eye_styles)?.map(|at| EyeStyle::ALL[at]);
    if preset.is_some() && style.is_some() {
        return Err(
            "`preset` and `style` are one or the other: a preset is a style at a size, set and colored as suits it."
                .into(),
        );
    }
    let side = one_of(args, smart::SIDE.key, smart::sides)?.map(|at| EyeSide::BOTH[at]);
    let paired = switch_asked(args, "pair")?;
    let at = args::point(args, "at")?;
    let (made, preset, style) = match was {
        Some(was) => (was.clone(), preset, style),
        // (Made anew, it's of its preset or style already.)
        None => {
            let at = at.unwrap_or(Point::ZERO);
            let eye = match preset {
                Some(preset) => preset.eye(at),
                None => Eye {
                    at,
                    ..Eye::of(style.unwrap_or_default())
                },
            };
            (SmartKind::Eye(eye), None, None)
        }
    };
    let restyled = |eye: Eye| match (preset, style) {
        (Some(preset), _) => preset.on(&eye),
        (None, Some(style)) => eye.styled(style),
        (None, None) => eye,
    };
    let made = match (made, paired) {
        (SmartKind::Eye(eye), Some(true)) => SmartKind::EyePair(EyePair::of(&eye)),
        (SmartKind::EyePair(pair), Some(false)) => SmartKind::Eye(pair.single()),
        (made, _) => made,
    };
    match made {
        SmartKind::Eye(eye) => {
            let of_pairs = (smart::pair_keys().into_iter()).chain([smart::SIDE.key.to_string()]);
            if let Some(key) = of_pairs.filter(|key| key != "pair").find(|key| given(args, key)) {
                return Err(format!(
                    "`{key}` is of a pair of eyes: this is one eye. Give `pair: true` with it to make it a pair."
                ));
            }
            Ok(SmartKind::Eye(eye_settings_asked(restyled(eye), args, &["style"])?))
        }
        SmartKind::EyePair(pair) => {
            let mut pair = pair.sound();
            if let Some(linked) = switch_asked(args, "linked")? {
                pair = pair.with_linked(linked);
            }
            for (key, on) in [
                ("mirror", &mut pair.mirror),
                ("shared_gaze", &mut pair.shared_gaze),
                ("shared_light", &mut pair.shared_light),
                ("flip", &mut pair.flip),
                ("flop", &mut pair.flop),
            ] {
                if let Some(asked) = switch_asked(args, key)? {
                    *on = asked;
                }
            }
            for (key, value) in [("separation", &mut pair.separation), ("pair_turn", &mut pair.turn)] {
                if let Some(asked) = pair_asked(args, key)?.and_then(|asked| asked.as_f64()) {
                    *value = asked;
                }
            }
            if let Some(at) = at {
                pair.at = at;
            }
            let side = side.unwrap_or_default();
            let shown = restyled(pair.settings(side));
            let eye = eye_settings_asked(shown, args, &["style", "at", "flip", "flop"])?;
            Ok(SmartKind::EyePair(pair.with_settings(side, &eye)))
        }
        SmartKind::Flower(_) => Err("It isn't an eye: it's a flower.".into()),
    }
}

/// An eye as `base` is, set as each setting given says (but those to
/// `skip`): given alone, its width or its height keeps its proportions;
/// its eyebrow's settings given, over its eyebrow as it is (in the line's
/// thread where it has none set); a pupil's shape and an iris's pattern
/// set as the panel sets them, and 0.3.16's switches for them given alone
/// setting them as they say.
fn eye_settings_asked(base: Eye, args: &Args, skip: &[&str]) -> Result<Eye, String> {
    let mut kept = serde_json::to_value(&base).map_err(|e| e.to_string())?;
    if given(args, "eyebrow") && kept.get("eyebrow").is_none() {
        kept["eyebrow"] = serde_json::to_value(base.eyebrow_sewn()).map_err(|e| e.to_string())?;
    }
    let kept = asked_over(kept, &smart::EYE, smart::eye_keys(), skip, args)?;
    let mut eye: Eye = serde_json::from_value(kept).map_err(|e| format!("The eye's settings: {e}"))?;
    match (given(args, "width"), given(args, "height")) {
        (true, false) if base.width > 0.0 => eye.height = base.height * eye.width / base.width,
        (false, true) if base.height > 0.0 => eye.width = base.width * eye.height / base.height,
        _ => {}
    }
    match eye.pupil_shape {
        Some(shape) if given(args, "pupil_shape") => eye = eye.with_pupil_shape(shape),
        _ if given(args, "pupil_round") || given(args, "pupil_slit") => eye.pupil_shape = None,
        _ => {}
    }
    match eye.iris_pattern {
        Some(pattern) if given(args, "iris_pattern") => eye = eye.with_iris_pattern(pattern),
        _ if given(args, "fibers") => eye.iris_pattern = None,
        _ => {}
    }
    Ok(eye.sound())
}

/// What a new smart object is called where the host doesn't say: what
/// it is (`called`: "Flower") and the first number no group has.
fn fresh_name(design: &Design, called: &str) -> String {
    (1..)
        .map(|n| format!("{called} {n}"))
        .find(|name| design.groups.iter().all(|group| group.name != *name))
        .unwrap_or_else(|| called.into())
}

impl Session {
    /// A smart object, said whole, as it is in the design now.
    fn smart_now(&mut self, args: &Args, group: GroupId) -> Said {
        let design = &self.at(args)?.design;
        let said_of = smart_said(design, group, None).ok_or("There's nothing of it left to sew.")?;
        Ok(said(said_of))
    }

    /// Adds a flower, as the Flower Generator makes one: one change, a
    /// group of its parts sewn last, named as the host names a new
    /// flower and its parts.
    pub fn add_flower(&mut self, args: &Args) -> Said {
        let flower = flower_asked(None, args)?;
        let name = (args::string(args, "name")?.map(str::trim)).filter(|name| !name.is_empty());
        let group = self.change_hosted(args, |design, host| {
            let (called, parts) = (host.and_then(|host| host.smart_names(design, "flower")))
                .unwrap_or_else(|| (fresh_name(design, "Flower"), BTreeMap::new()));
            let called = name.map_or(called, str::to_string);
            (design.add_smart(SmartKind::Flower(flower), &called, parts))
                .ok_or_else(|| "Nothing of the flower can be sewn: it's too small.".to_string())
        })?;
        self.smart_now(args, group)
    }

    /// Sets a flower otherwise: one change, its parts made again.
    pub fn update_flower(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let design = &self.at(args)?.design;
        let group = match named(design, id)? {
            Named::Smart(group) => group,
            Named::Object(id) => {
                return Err(format!(
                    "Object {} isn't a flower, or a part of one. add_flower makes a flower.",
                    id.0
                ));
            }
            Named::Group(group) => {
                return Err(format!(
                    "Group {} isn't a flower: it's an ordinary group. add_flower makes a flower.",
                    group.0
                ));
            }
        };
        let smart = design.smart(group).ok_or("It isn't a smart object.")?;
        let was = match &smart.of {
            SmartKind::Flower(flower) => flower.clone(),
            other => return Err(format!("{} isn't a flower: it's an {}.", group.0, kind(other))),
        };
        let flower = flower_asked(Some(&was), args)?;
        self.change(args, |design| {
            design.set_smart(group, SmartKind::Flower(flower));
            Ok(())
        })?;
        self.smart_now(args, group)
    }

    /// Adds an eye, or a pair of eyes, as the Eye Generator makes one:
    /// one change, a group of its parts sewn last, named as the host
    /// names a new eye and its parts (a pair's by the side).
    pub fn add_eye(&mut self, args: &Args) -> Said {
        let of = eye_asked(None, args)?;
        let name = (args::string(args, "name")?.map(str::trim)).filter(|name| !name.is_empty());
        let group = self.change_hosted(args, |design, host| {
            let (called, parts) = (host.and_then(|host| host.smart_names(design, "eye")))
                .unwrap_or_else(|| (fresh_name(design, "Eye"), BTreeMap::new()));
            let called = name.map_or(called, str::to_string);
            (design.add_smart(of, &called, parts))
                .ok_or_else(|| "Nothing of the eye can be sewn: it's too small.".to_string())
        })?;
        self.smart_now(args, group)
    }

    /// The eye or pair `id` names (its group's id, or any of its parts'),
    /// and what it's made from; refused, saying what it is, where it's
    /// neither.
    fn eye_named(&mut self, args: &Args, id: ObjectId) -> Result<(GroupId, SmartKind), String> {
        let design = &self.at(args)?.design;
        let group = match named(design, id)? {
            Named::Smart(group) => group,
            Named::Object(id) => {
                return Err(format!(
                    "Object {} isn't an eye, or a part of one. add_eye makes an eye.",
                    id.0
                ));
            }
            Named::Group(group) => {
                return Err(format!(
                    "Group {} isn't an eye: it's an ordinary group. add_eye makes an eye.",
                    group.0
                ));
            }
        };
        let smart = design.smart(group).ok_or("It isn't a smart object.")?;
        match &smart.of {
            SmartKind::Eye(_) | SmartKind::EyePair(_) => Ok((group, smart.of.clone())),
            other => Err(format!("{} isn't an eye: it's a {}.", group.0, kind(other))),
        }
    }

    /// Sets an eye or a pair otherwise: one change, its parts made again.
    /// (One made a pair has the host's words for its sides' parts, where
    /// it was named before they were.)
    pub fn update_eye(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let (group, was) = self.eye_named(args, id)?;
        let of = eye_asked(Some(&was), args)?;
        let paired = matches!(was, SmartKind::Eye(_)) && matches!(of, SmartKind::EyePair(_));
        self.change_hosted(args, |design, host| {
            let names = (host.filter(|_| paired)).and_then(|host| host.smart_names(design, "eye"));
            if let Some((_, names)) = names
                && let Some(smart) = design.group_info_mut(group).and_then(|info| info.smart.as_mut())
            {
                for (part, name) in names {
                    smart.names.entry(part).or_insert(name);
                }
            }
            design.set_smart(group, of);
            Ok(())
        })?;
        self.smart_now(args, group)
    }

    /// Unlinks a pair of eyes: one change, two eyes, the left in the
    /// pair's group and named as it was, the right in a new one named as
    /// the host names a new eye.
    pub fn unlink_eye_pair(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let design = &self.at(args)?.design;
        let not = |what: String, is: &str| format!("{what} isn't a pair of eyes{is}. add_eye makes one, `pair` true.");
        let group = match named(design, id)? {
            Named::Smart(group) => group,
            Named::Object(id) => return Err(not(format!("Object {}", id.0), ", or a part of one")),
            Named::Group(group) => return Err(not(format!("Group {}", group.0), ": it's an ordinary group")),
        };
        match design.smart(group).map(|smart| &smart.of) {
            Some(SmartKind::EyePair(_)) => {}
            Some(SmartKind::Eye(_)) => return Err(not(group.0.to_string(), ": it's one eye")),
            Some(other) => return Err(not(group.0.to_string(), &format!(": it's a {}", kind(other)))),
            None => return Err(not(group.0.to_string(), "")),
        }
        let other = self.change_hosted(args, |design, host| {
            let left = design
                .group_info(group)
                .map(|info| info.name.clone())
                .unwrap_or_default();
            let right = (host.and_then(|host| host.smart_names(design, "eye")))
                .map_or_else(|| fresh_name(design, "Eye"), |(called, _)| called);
            (design.unlink_pair(group, [&left, &right])).ok_or_else(|| "It isn't a pair of eyes.".to_string())
        })?;
        let design = &self.at(args)?.design;
        let eyes: Vec<Value> = [group, other]
            .into_iter()
            .filter_map(|group| smart_said(design, group, None))
            .collect();
        Ok(said(json!({"eyes": eyes})))
    }

    /// Makes a smart object an ordinary group, its parts as they are:
    /// one change.
    pub fn convert_to_paths(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let design = &self.at(args)?.design;
        let group = match named(design, id)? {
            Named::Smart(group) => group,
            Named::Object(id) => {
                return Err(format!(
                    "Object {} isn't a smart object, or a part of one: it's an ordinary object already.",
                    id.0
                ));
            }
            Named::Group(group) => {
                return Err(format!(
                    "Group {} isn't a smart object: it's an ordinary group already.",
                    group.0
                ));
            }
        };
        self.change(args, |design| {
            design.release_smart(group);
            Ok(())
        })?;
        let design = &self.at(args)?.design;
        let info = design.group_info(group).ok_or("The group is gone.")?;
        let rows: Vec<Value> = (design.objects.iter())
            .filter(|object| object.group == Some(group))
            .map(|object| row(object, None))
            .collect();
        Ok(said(json!({"group": group.0, "name": info.name, "objects": rows})))
    }
}
