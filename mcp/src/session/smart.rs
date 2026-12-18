//! Smart objects for an agent: a flower made, read, set otherwise and
//! made an ordinary group, as the app's Flower Generator and its Stitch
//! panel do each.
//!
//! What a flower is set as is said, and asked for, by the names the
//! engine keeps it under (see [`crate::smart`]): what's read of one can
//! be given back. Each call that changes it is one change.

use super::{Said, Session, bounds, row, said, thread};
use crate::args::{self, Args, mm};
use crate::smart::{self, Takes};
use broidy_engine::geom::{Point, Rect};
use broidy_engine::model::{
    Design, Flower, FlowerLeft, FlowerPalette, FlowerPreset, FlowerStyle, GroupId, ObjectId, PetalProfile, SmartKind,
    Strand,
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
        SmartKind::Eye(_) => "eye",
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

/// The kind of a smart object's settings, and what it's set as, by the
/// names they're asked for in.
fn set_said(of: &SmartKind) -> (&'static str, Value) {
    match of {
        SmartKind::Flower(flower) => ("flower", flower_said(flower)),
        // (An eye is the app's to set, for now: nothing of it is said.)
        SmartKind::Eye(_) => ("eye", Value::Null),
    }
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
    let (key, set) = set_said(&smart.of);
    if !set.is_null() {
        said[key] = set;
    }
    if let SmartKind::Flower(flower) = &smart.of {
        if let Some(preset) = FlowerPreset::of(flower) {
            said["preset"] = json!(smart::preset_key(preset));
        }
        if let Some(palette) = FlowerPalette::of(flower) {
            said["palette"] = json!(smart::palette_key(palette));
        }
        let left = left_said(&flower.made().left_out);
        if !left.is_empty() {
            said["left_out"] = json!(left);
        }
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
    let (key, set) = set_said(&smart.of);
    if !set.is_null() {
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

/// A flower's settings, by the names they're asked for in: lengths and
/// degrees to the hundredth, threads as they're asked for.
fn flower_said(flower: &Flower) -> Value {
    let mut said = serde_json::to_value(flower).unwrap_or_default();
    let Some(settings) = said.as_object_mut() else {
        return Value::Null;
    };
    for (key, value) in settings.iter_mut() {
        let Some(setting) = smart::setting(key) else {
            continue;
        };
        match setting.takes {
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
            Takes::Share(..) | Takes::Whole(..) | Takes::Switch | Takes::Named(_) | Takes::Offset(..) => {}
        }
    }
    // (An offset of nothing isn't kept with the flower: it's said, as
    // [0, 0], so what's said is every setting.)
    for setting in &smart::FLOWER {
        if let (Takes::Offset(..), false) = (setting.takes, settings.contains_key(setting.key)) {
            settings.insert(setting.key.to_string(), json!([0.0, 0.0]));
        }
    }
    said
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
        })
        .collect()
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
/// what it takes, where it's otherwise.
fn setting_asked(key: &str, takes: Takes, asked: &Value) -> Result<Value, String> {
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
    })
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
    let mut kept = serde_json::to_value(&flower).map_err(|e| e.to_string())?;
    let settings: &mut Map<String, Value> = kept.as_object_mut().ok_or("A flower is its settings.")?;
    for key in smart::flower_keys() {
        let Some(asked) = args.get(&key).filter(|asked| !asked.is_null()) else {
            continue;
        };
        if key == "style" {
            continue;
        }
        let value = match smart::setting(&key) {
            Some(setting) => setting_asked(&key, setting.takes, asked)?,
            // (One the table doesn't name yet: as the flower keeps it.)
            None => asked.clone(),
        };
        settings.insert(key, value);
    }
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

/// What a new flower is called where the host doesn't say: "Flower"
/// and the first number no group has.
fn flower_name(design: &Design) -> String {
    (1..)
        .map(|n| format!("Flower {n}"))
        .find(|name| design.groups.iter().all(|group| group.name != *name))
        .unwrap_or_else(|| "Flower".into())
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
                .unwrap_or_else(|| (flower_name(design), BTreeMap::new()));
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
