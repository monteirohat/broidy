//! Names that say how a thing is sewn.
//!
//! A drawing program has no word for a stitch, but everything in a
//! drawing has a name. A design kept as an SVG has each object named
//! for how it's sewn (`leaf fill a=45 s=0.35`), and a drawing named so
//! in Illustrator or Inkscape is sewn as it says, a layer's settings
//! holding for all that's in it. This is the words of a name that are
//! settings, what each means for an object, and the name an object is
//! given.
//!
//! A name is for people, and for drawings made elsewhere: it says a
//! kind of stitch and its main settings. A design saved here keeps
//! every object whole beside its name (see [`crate::io::design_to_svg`]).

use crate::geom::polyline::{Measured, nearest};
use crate::geom::{Path, Point, Segment, Subpath};
use crate::model::{
    Carry, Color, FillStitch, FillStyle, Object, SatinColumn, SatinStitch, Stitch, YarnCorner, YarnRows,
};
use serde_json::{Value, json};

/// One setting of a name: its word, and what it's set to (nothing, for
/// a word that says it all, as `satin` or `trim` does).
type Setting = (String, Option<String>);

/// The kinds of stitch a name can say (some by more than one word), as
/// the word a design file has for each.
const KINDS: [(&str, &str); 28] = [
    ("fill", "fill"),
    ("tatami", "fill"),
    ("satin", "satin"),
    ("run", "run"),
    ("running", "run"),
    ("skip", "skip"),
    ("off", "skip"),
    ("nostitch", "skip"),
    ("contour", "contour"),
    ("blanket", "blanket"),
    ("estitch", "blanket"),
    ("applique", "applique"),
    ("appliqué", "applique"),
    ("manual", "manual"),
    ("meander", "meander"),
    ("ripple", "ripple"),
    ("cross", "cross"),
    ("crossstitch", "cross"),
    ("cross-stitch", "cross"),
    ("tartan", "tartan"),
    ("plaid", "tartan"),
    ("motif", "motif"),
    ("photo", "photo"),
    ("sashiko", "sashiko"),
    ("flow", "flow"),
    ("flowrun", "flow"),
    ("couching", "couching"),
    // (`border` alone says a satin goes along a shape's outline.)
    ("edging", "border"),
];
/// Words that are a setting with nothing after them.
const FLAGS: [&str; 16] = [
    "border",
    "trim",
    "trimbefore",
    "keep",
    "spiral",
    "stop",
    "even",
    "square",
    "overlap",
    "cut",
    "mitred",
    "divided",
    "turning",
    "nobg",
    "outside",
    "oneway",
];
/// The most joins a satin's name is read with.
const JOINS_MOST: usize = 200;
/// The most points a guide line is written with.
const LONGEST_LINE: usize = 64;

fn kind_of(word: &str) -> Option<&'static str> {
    KINDS.iter().find(|(w, _)| *w == word).map(|(_, kind)| *kind)
}

/// A name with the escapes Illustrator writes it with read back:
/// `_x3D_` is `=`, `_x2E_` a full stop.
pub(crate) fn unescaped(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    let mut rest = id;
    while let Some(at) = rest.find("_x") {
        let code = rest.get(at + 2..at + 4).filter(|_| rest[at + 4..].starts_with('_'));
        match code.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push_str(&rest[..at]);
                out.push(char::from(byte));
                rest = &rest[at + 5..];
            }
            None => {
                out.push_str(&rest[..at + 2]);
                rest = &rest[at + 2..];
            }
        }
    }
    out + rest
}

/// What a name says: the words that are the thing's own name, and the
/// settings among them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Said {
    pub name: Vec<String>,
    settings: Vec<Setting>,
    /// Those for the line round a shape that's filled as well
    /// (`stroke.satin`): the others are its fill's.
    line: Vec<Setting>,
}

/// Which part of a drawn thing an object is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    /// What's filled.
    Fill,
    /// Its line, so wide, mm; `alone`: of a thing that isn't filled.
    Line { width: f64, alone: bool },
}

impl Said {
    /// What an element's `id` says.
    pub fn of(id: &str) -> Said {
        let id = unescaped(id);
        let mut said = Said::default();
        for word in id
            .split([' ', '_', ',', ';'])
            .filter(|w| !w.is_empty() && !w.starts_with('#'))
        {
            let lower = word.to_lowercase();
            let (lower, line) = match lower.strip_prefix("stroke.") {
                Some(rest) => (rest.to_string(), true),
                None => (lower, false),
            };
            let setting = match lower.split_once('=') {
                Some((key, _)) => {
                    // (What it's set to is kept as written: lines and
                    // colors are told apart from nothing by their case.)
                    let value = word.split_once('=').map_or("", |(_, v)| v);
                    Some((key.to_string(), Some(value.to_string())))
                }
                None if kind_of(&lower).is_some() || FLAGS.contains(&lower.as_str()) => Some((lower, None)),
                None => None,
            };
            match setting {
                Some(setting) if line => said.line.push(setting),
                Some(setting) => said.settings.push(setting),
                None => said.name.push(word.to_string()),
            }
        }
        said
    }

    /// What's said of a thing inside a group that says this: the group's
    /// settings, then its own over them; and its own name, or the
    /// group's if it has none.
    pub fn within(&self, inner: &Said) -> Said {
        Said {
            name: if inner.name.is_empty() {
                self.name.clone()
            } else {
                inner.name.clone()
            },
            settings: self.settings.iter().chain(&inner.settings).cloned().collect(),
            line: self.line.iter().chain(&inner.line).cloned().collect(),
        }
    }

    /// Makes an object what its name says. Gives its place in the sewing
    /// order, where the name gives one; and adds to `notes` what was
    /// said that can't be done.
    pub fn set(&self, object: &mut Object, part: Part, notes: &mut Vec<String>) -> Option<u32> {
        let settings: Vec<&Setting> = match part {
            Part::Fill => self.settings.iter().collect(),
            Part::Line { alone: true, .. } => self.settings.iter().chain(&self.line).collect(),
            Part::Line { alone: false, .. } => self.line.iter().collect(),
        };
        object.name = self.name.join(" ");
        // The kind first (the last one said), then what's set of it.
        let kind = settings.iter().rev().find_map(|(word, value)| match value {
            None => kind_of(word),
            Some(_) => None,
        });
        let border = settings
            .iter()
            .any(|(word, value)| word == "border" && flag(value) == Some(true));
        match kind {
            Some("skip") => object.hidden = true,
            Some("photo") => notes.push(format!(
                "{} is left as its frame: a name alone doesn't say what picture a photo is sewn from.",
                if object.name.is_empty() {
                    "A photo"
                } else {
                    &object.name
                }
            )),
            Some("satin") => {
                let satin = match (&object.stitch, part) {
                    (Stitch::Satin(satin), _) => satin.clone(),
                    (_, Part::Fill) if border => SatinStitch::of_width(3.0),
                    (_, Part::Fill) => SatinStitch {
                        column: SatinColumn::Auto,
                        ..SatinStitch::of_width(3.0)
                    },
                    (_, Part::Line { width, .. }) => SatinStitch::of_width(width.max(1.0)),
                };
                object.stitch = Stitch::Satin(satin);
            }
            // (Named the kind it is already, it keeps what's set of it.)
            Some(kind) if object.stitch.kind() == kind => {}
            Some(kind) => {
                if let Ok(stitch) = serde_json::from_value(json!({ "kind": kind })) {
                    object.stitch = stitch;
                }
            }
            None => {}
        }
        // (A line round a filled shape is sewn when the shape is.)
        let mut order = match part {
            Part::Line { alone: false, .. } => self
                .settings
                .iter()
                .filter(|(word, _)| word == "o" || word == "order")
                .filter_map(|(_, value)| value.as_deref()?.parse::<f64>().ok())
                .filter(|v| *v >= 0.0)
                .map(|v| v as u32)
                .next_back(),
            _ => None,
        };
        let mut column_said = false;
        for (word, value) in settings {
            let text = value.as_deref().unwrap_or("");
            let number = text.parse::<f64>().ok().filter(|v| v.is_finite());
            let on = flag(value);
            let stitch = &mut object.stitch;
            match word.as_str() {
                "a" | "angle" => put(stitch, "angle", number.map(Value::from)),
                "s" | "spacing" | "d" | "density" => {
                    put(stitch, "spacing", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "l" | "len" | "length" => put(stitch, "length", number.filter(|v| *v > 0.0).map(Value::from)),
                "pc" | "pull" => put(stitch, "pull", number.filter(|v| *v >= 0.0).map(Value::from)),
                "w" | "width" => put(stitch, "width", number.filter(|v| *v > 0.0).map(Value::from)),
                "pos" | "position" if matches!(stitch, Stitch::Applique(_)) => {
                    put(stitch, "position", number.map(|v| Value::from(v.clamp(0.0, 100.0))))
                }
                "r" | "repeats" => put(stitch, "passes", number.map(|v| Value::from(v.clamp(1.0, 9.0) as u32))),
                "bean" => put(stitch, "bean", number.map(|v| Value::from(v.clamp(1.0, 9.0) as u32))),
                "stagger" => put(
                    stitch,
                    "stagger",
                    number.map(|v| Value::from(v.clamp(1.0, 64.0) as u32)),
                ),
                "split" => put(stitch, "split", number.filter(|v| *v >= 0.0).map(Value::from)),
                "ui" => put(
                    stitch,
                    "underlay_inset",
                    number
                        .filter(|v| *v >= 0.0)
                        .map(|v| Value::from(v.min(crate::model::defaults::UNDERLAY_INSET_MOST))),
                ),
                "ug" => put(
                    stitch,
                    "underlay_spacing",
                    number.filter(|v| *v > 0.0).map(|v| {
                        use crate::model::defaults::{UNDERLAY_SPACING_LEAST, UNDERLAY_SPACING_MOST};
                        Value::from(v.clamp(UNDERLAY_SPACING_LEAST, UNDERLAY_SPACING_MOST))
                    }),
                ),
                "fs" if matches!(stitch, Stitch::Satin(_)) => put(
                    stitch,
                    "spacing_at",
                    number
                        .filter(|v| *v >= 0.0)
                        .map(|v| Value::from(v.min(crate::model::defaults::SPACING_AT_MOST))),
                ),
                "lean" => put(stitch, "lean", number.map(Value::from)),
                "cell" => put(stitch, "cell", number.filter(|v| *v >= 1.0).map(Value::from)),
                "fade" => put(stitch, "fade", number.map(|v| Value::from(v.clamp(-100.0, 100.0)))),
                "size" => put(stitch, "size", number.filter(|v| *v > 0.0).map(Value::from)),
                // A flow's own.
                "stroke" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "stroke", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "strokevar" | "svar" | "curvevar" | "curve" | "curvature" | "jitter"
                    if matches!(stitch, Stitch::Flow(_)) =>
                {
                    let what = match word.as_str() {
                        "strokevar" => "stroke_variation",
                        "svar" => "spacing_variation",
                        "curvevar" => "curvature_variation",
                        "jitter" => "jitter",
                        _ => "curvature",
                    };
                    put(stitch, what, number.map(|v| Value::from(v.clamp(0.0, 100.0))))
                }
                "avar" if matches!(stitch, Stitch::Flow(_)) => put(
                    stitch,
                    "angle_variation",
                    number.map(|v| Value::from(v.clamp(0.0, 180.0))),
                ),
                "seed" if matches!(stitch, Stitch::Flow(_)) => put(
                    stitch,
                    "seed",
                    number
                        .filter(|v| *v >= 0.0)
                        .map(|v| Value::from(v.min(f64::from(u32::MAX)) as u32)),
                ),
                "pad" | "padding" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "padding", number.filter(|v| *v >= 0.0).map(Value::from))
                }
                "over" if matches!(stitch, Stitch::Flow(_)) => put(stitch, "overlap", on.map(Value::from)),
                "min" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "shortest", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "jump" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "jump", number.filter(|v| *v >= 0.0).map(Value::from))
                }
                "link" | "connection" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "connection", Some(Value::from(text)))
                }
                "dir" | "direction" if matches!(stitch, Stitch::Flow(_)) => {
                    let direction = match text.to_lowercase().as_str() {
                        "guide" | "guides" => "guides",
                        "radial" => "radial",
                        "boundary" | "outline" | "edge" => "boundary",
                        _ => "angle",
                    };
                    put(stitch, "direction", Some(Value::from(direction)))
                }
                "at" | "centre" | "center" if matches!(stitch, Stitch::Flow(_)) => {
                    let place: Option<Vec<f64>> = text
                        .split(':')
                        .map(|n| n.parse::<f64>().ok().filter(|v| v.is_finite()))
                        .collect();
                    let place = place.filter(|place| place.len() == 2);
                    put(stitch, "centre", place.map(|at| json!([at[0], at[1]])))
                }
                "in" | "inward" if matches!(stitch, Stitch::Flow(_)) => put(stitch, "inward", on.map(Value::from)),
                "alt" | "staggered" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "staggered", on.map(Value::from))
                }
                "turn" if matches!(stitch, Stitch::Flow(_)) => put(stitch, "turn", number.map(Value::from)),
                "branch" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "branch", number.map(|v| Value::from(v.clamp(10.0, 90.0))))
                }
                "turns" if matches!(stitch, Stitch::Flow(_)) => {
                    put(stitch, "turns", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "joins" if matches!(stitch, Stitch::Satin(_)) => {
                    let lines: Vec<Value> = (text.split('/'))
                        .filter_map(line)
                        .take(JOINS_MOST)
                        .map(|l| Value::from(l.to_svg(3)))
                        .collect();
                    put(stitch, "joins", (!lines.is_empty()).then(|| Value::from(lines)))
                }
                "guides" if matches!(stitch, Stitch::Flow(_)) => {
                    let lines: Vec<Value> = text
                        .split('/')
                        .filter_map(line)
                        .take(crate::model::FlowStitch::MOST_GUIDES)
                        .map(|l| Value::from(l.to_svg(3)))
                        .collect();
                    put(stitch, "guides", (!lines.is_empty()).then(|| Value::from(lines)))
                }
                // A meander's own.
                "scale" if matches!(stitch, Stitch::Meander(_)) => {
                    put(stitch, "scale", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "smooth" | "smoothness" if matches!(stitch, Stitch::Meander(_)) => {
                    put(stitch, "smoothness", number.map(|v| Value::from(v.clamp(0.0, 100.0))))
                }
                "random" | "randomness" if matches!(stitch, Stitch::Meander(_) | Stitch::Fill(_)) => {
                    put(stitch, "randomness", number.map(|v| Value::from(v.clamp(0.0, 100.0))))
                }
                // A fill's style, and what a style sets.
                "style" if matches!(stitch, Stitch::Fill(_)) => {
                    if let (Stitch::Fill(fill), Some(style)) = (stitch, FillStyle::named(text)) {
                        fill.set_style(style);
                    }
                }
                "feather" if matches!(stitch, Stitch::Fill(_)) => put(
                    stitch,
                    "feather",
                    number.map(|v| Value::from(v.clamp(0.0, FillStitch::FEATHER_MOST))),
                ),
                "edges" if matches!(stitch, Stitch::Fill(_)) => {
                    let edges = matches!(text, "start" | "end" | "both").then(|| Value::from(text));
                    put(stitch, "edges", edges)
                }
                "outside" if matches!(stitch, Stitch::Fill(_)) => put(stitch, "outside", on.map(Value::from)),
                "oneway" if matches!(stitch, Stitch::Tartan(_)) => put(stitch, "one_way", on.map(Value::from)),
                "rot" | "rotation" if matches!(stitch, Stitch::Meander(_)) => {
                    put(stitch, "rotation", number.map(|v| Value::from(v.rem_euclid(360.0))))
                }
                "seed" if matches!(stitch, Stitch::Meander(_)) => put(
                    stitch,
                    "seed",
                    number
                        .filter(|v| *v >= 0.0)
                        .map(|v| Value::from(v.min(f64::from(u32::MAX)) as u32)),
                ),
                "crossings" if matches!(stitch, Stitch::Meander(_)) => put(stitch, "crossings", on.map(Value::from)),
                "pad" | "padding" if matches!(stitch, Stitch::Meander(_)) => {
                    put(stitch, "padding", number.filter(|v| *v >= 0.0).map(Value::from))
                }
                "even" => put(stitch, "even", on.map(Value::from)),
                "square" => put(stitch, "square", on.map(Value::from)),
                "ss" => put(stitch, "short_stitches", on.map(Value::from)),
                "spiral" => put(stitch, "spiral", on.map(Value::from)),
                "turning" => put(stitch, "turning", on.map(Value::from)),
                "flip" => put(stitch, "flip", on.map(Value::from)),
                "outline" if matches!(stitch, Stitch::Motif(_)) => put(stitch, "outline", on.map(Value::from)),
                "band" if matches!(stitch, Stitch::Sashiko(_)) => {
                    put(stitch, "band", number.filter(|v| *v > 0.0).map(Value::from))
                }
                "joined" => put(stitch, "joined", on.map(Value::from)),
                "u" | "underlay" => match (on, &*stitch) {
                    (Some(false), Stitch::Satin(_)) => put(stitch, "underlay", passes("none", &SATIN_PASSES)),
                    (Some(false), Stitch::Fill(_)) => put(stitch, "underlay", passes("none", &FILL_PASSES)),
                    (Some(true), Stitch::Satin(_) | Stitch::Fill(_)) => put(stitch, "underlay", Some(Value::Null)),
                    (Some(under), Stitch::Applique(_)) => put(stitch, "underlay", Some(Value::from(under))),
                    _ => {}
                },
                "ul" if matches!(stitch, Stitch::Satin(_)) => put(stitch, "underlay", passes(text, &SATIN_PASSES)),
                "fu" if matches!(stitch, Stitch::Fill(_)) => put(stitch, "underlay", passes(text, &FILL_PASSES)),
                "style" if matches!(stitch, Stitch::Satin(_)) => {
                    let style = match text {
                        "satin" | "plain" => Some("satin"),
                        "s" | "sstitch" | "s-stitch" => Some("s_stitch"),
                        "zigzag" | "zz" => Some("zigzag"),
                        _ => None,
                    };
                    put(stitch, "style", style.map(Value::from))
                }
                "column" if matches!(stitch, Stitch::Satin(_)) => {
                    column_said = true;
                    put(stitch, "column", Some(Value::from(text)))
                }
                "cut" | "mitred" | "overlap" | "divided" if on == Some(true) && matches!(stitch, Stitch::Satin(_)) => {
                    put(stitch, "corners", Some(Value::from(word.as_str())))
                }
                "corners" if matches!(stitch, Stitch::Satin(_)) => {
                    let how = match text {
                        "round" | "turn" => "auto",
                        "mitre" | "miter" | "mitered" => "mitred",
                        other => other,
                    };
                    put(stitch, "corners", Some(Value::from(how)))
                }
                "colors" | "colours" if matches!(stitch, Stitch::Satin(_)) => {
                    let threads: Option<Vec<Value>> = text
                        .split('+')
                        .map(|hex| Some(Value::from(thread(hex)?.to_hex())))
                        .collect();
                    put(stitch, "colors", threads.map(Value::from))
                }
                "border" if on == Some(true) => {
                    column_said = true;
                    put(stitch, "column", Some(Value::from("centerline")))
                }
                "sett" => {
                    let stripes: Option<Vec<Value>> = text
                        .split('+')
                        .map(|stripe| {
                            let (color, width) = stripe.split_once(':')?;
                            let width = width.parse::<f64>().ok().filter(|w| w.is_finite() && *w > 0.0)?;
                            Some(json!({ "color": thread(color)?.to_hex(), "width": width }))
                        })
                        .collect();
                    put(stitch, "sett", stripes.filter(|s| !s.is_empty()).map(Value::from))
                }
                "motif" if matches!(stitch, Stitch::Motif(_)) => {
                    put(stitch, "figure", figure(text).map(|f| Value::from(f.to_svg(3))))
                }
                "figure" => put(stitch, "motif", Some(Value::from(text))),
                "pattern" => put(stitch, "pattern", Some(Value::from(text))),
                "tile" => {
                    let size = text.split_once(':').and_then(|(w, h)| {
                        let side = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
                        Some(json!([side(w)?, side(h)?]))
                    });
                    put(stitch, "tile", size)
                }
                "layout" => {
                    let layout = match text {
                        "brickcol" => "brick_column",
                        "hexcol" => "hex_column",
                        other => other,
                    };
                    put(stitch, "layout", Some(Value::from(layout)))
                }
                "guide" if matches!(stitch, Stitch::Fill(_) | Stitch::Couching(_)) => {
                    put(stitch, "guide", line(text).map(|l| Value::from(l.to_svg(3))))
                }
                // Yarn: over the shape or along its outline, round and
                // round or back and forth, where it begins (a word for
                // each way of laying it) and where it ends.
                "yarn" if matches!(stitch, Stitch::Couching(_)) => match text.to_lowercase().as_str() {
                    "fill" => put(stitch, "fill", Some(Value::from(true))),
                    "outline" => put(stitch, "fill", Some(Value::Null)),
                    _ => {}
                },
                "rows" if matches!(stitch, Stitch::Couching(_)) => match text.to_lowercase().as_str() {
                    "zigzag" => put(stitch, "rows", Some(Value::from("zigzag"))),
                    "spiral" => put(stitch, "rows", Some(Value::Null)),
                    _ => {}
                },
                "begin" if matches!(stitch, Stitch::Couching(_)) => match text.to_lowercase().as_str() {
                    "center" | "centre" => put(stitch, "center", Some(Value::from(true))),
                    "edge" => put(stitch, "center", Some(Value::Null)),
                    "auto" => put(stitch, "corner", Some(Value::Null)),
                    "tl" => put(stitch, "corner", Some(Value::from("top_left"))),
                    "tr" => put(stitch, "corner", Some(Value::from("top_right"))),
                    "bl" => put(stitch, "corner", Some(Value::from("bottom_left"))),
                    "br" => put(stitch, "corner", Some(Value::from("bottom_right"))),
                    _ => {}
                },
                "finish" if matches!(stitch, Stitch::Couching(_)) => match text.to_lowercase().as_str() {
                    "start" => put(stitch, "back", Some(Value::from(true))),
                    "opposite" => put(stitch, "back", Some(Value::Null)),
                    _ => {}
                },
                // One of the engine's patterns worked into a fill, as
                // it first comes.
                "texture" if matches!(stitch, Stitch::Fill(_)) => {
                    let worked = crate::patterns::named(&text.to_lowercase())
                        .and_then(|pattern| serde_json::to_value(pattern.texture()).ok());
                    put(stitch, "texture", worked)
                }
                "t" | "thread" => {
                    if let Some(color) = thread(text) {
                        object.thread = color;
                    }
                }
                "o" | "order" => order = number.filter(|v| *v >= 0.0).map(|v| v as u32).or(order),
                "trim" => object.trim_after = on.unwrap_or(object.trim_after),
                "trimbefore" => object.trim_before = on.unwrap_or(object.trim_before),
                "keep" => object.keep = on.unwrap_or(object.keep),
                "via" => {
                    object.carry_after = match text {
                        "direct" => Some(Carry::Run),
                        _ => line(text)
                            .and_then(|way| way.flatten(crate::geom::FLATTEN_TOLERANCE).into_iter().next())
                            .map(|way| Carry::Along(way.points))
                            .or(object.carry_after.take()),
                    }
                }
                "stop" => object.stop_after = on.unwrap_or(object.stop_after),
                "hide" => object.hidden |= on == Some(true),
                "lock" => object.locked |= on == Some(true),
                "join" => {
                    object.carry_after = match text {
                        "jump" => Some(Carry::Jump),
                        "run" => Some(Carry::Run),
                        _ => object.carry_after.take(),
                    }
                }
                "st" | "start" => object.start = number.and_then(|t| along(&object.path, t)).or(object.start),
                "en" | "end" => object.end = number.and_then(|t| along(&object.path, t)).or(object.end),
                _ => {}
            }
        }
        // A line named a satin that's two lines with others across both
        // is a column drawn by its sides, with its rungs.
        if let (Stitch::Satin(satin), Part::Line { .. }, false) = (&mut object.stitch, part, column_said)
            && railed(&object.path)
        {
            satin.column = SatinColumn::Rails;
        }
        order
    }
}

/// Whether a setting is on: said alone, it is.
fn flag(value: &Option<String>) -> Option<bool> {
    match value.as_deref() {
        None | Some("1" | "on" | "yes" | "true") => Some(true),
        Some("0" | "off" | "no" | "false") => Some(false),
        Some(_) => None,
    }
}

fn thread(hex: &str) -> Option<Color> {
    let hex = hex.trim_start_matches('#');
    (hex.len() == 6).then(|| Color::from_hex(&format!("#{hex}"))).flatten()
}

/// Sets one thing of a stitch, by the name it's kept under in a design
/// file: left as it was when its kind has no such thing, or what it's
/// set to is no value for it. `Some(Null)` unsets it; `None` leaves it.
fn put(stitch: &mut Stitch, what: &str, to: Option<Value>) {
    let (Some(to), Ok(Value::Object(mut kept))) = (to, serde_json::to_value(&*stitch)) else {
        return;
    };
    if to.is_null() {
        kept.remove(what);
    } else {
        kept.insert(what.to_string(), to);
    }
    if let Ok(set) = serde_json::from_value(Value::Object(kept)) {
        *stitch = set;
    }
}

/// An underlay's passes as a name says them, and as a design file keeps
/// them: each pair is the two words for a pass.
const SATIN_PASSES: [(&str, &str); 3] = [("center", "center"), ("contour", "edge"), ("zigzag", "zigzag")];
const FILL_PASSES: [(&str, &str); 2] = [("walk", "edge"), ("rows", "rows")];

fn passes(said: &str, known: &[(&str, &str)]) -> Option<Value> {
    let mut set = serde_json::Map::new();
    for (_, kept) in known {
        set.insert(kept.to_string(), Value::from(false));
    }
    if said != "none" && said != "0" {
        for pass in said.split(['+', '|', '/']) {
            let pass = match pass {
                "c" => "center",
                "edge" | "e" => "contour",
                "z" => "zigzag",
                "w" => "walk",
                "r" => "rows",
                other => other,
            };
            let (_, kept) = known.iter().find(|(word, _)| *word == pass)?;
            set.insert(kept.to_string(), Value::from(true));
        }
    }
    Some(Value::Object(set))
}

/// A motif's figure from `X:Y+X:Y/X:Y+…`, mm: lines of two points or
/// more.
fn figure(said: &str) -> Option<Path> {
    let mut figure = Path::new();
    for stroke in said.split('/') {
        let points: Option<Vec<Point>> = stroke
            .split('+')
            .map(|point| {
                let (x, y) = point.split_once(':')?;
                let place = Point::new(x.parse().ok()?, y.parse().ok()?);
                place.is_finite().then_some(place)
            })
            .collect();
        figure.subpaths.extend(Subpath::polyline(&points?, false));
    }
    (!figure.is_empty()).then_some(figure)
}

/// A line from `X:Y+X:Y+…`, mm; a point the line curves through as
/// `X:Y:IX:IY:OX:OY`, with where the curve's handles reach from it,
/// coming in and going out.
fn line(said: &str) -> Option<Path> {
    let points: Option<Vec<[f64; 6]>> = said
        .split('+')
        .map(|point| {
            let numbers: Option<Vec<f64>> = point
                .split(':')
                .map(|n| n.parse::<f64>().ok().filter(|v| v.is_finite()))
                .collect();
            match numbers?.as_slice() {
                [x, y] => Some([*x, *y, 0.0, 0.0, 0.0, 0.0]),
                all => all.try_into().ok(),
            }
        })
        .collect();
    let points = points.filter(|p| p.len() >= 2)?;
    let at = |p: &[f64; 6]| Point::new(p[0], p[1]);
    let segments = points
        .windows(2)
        .map(|pair| {
            let (leaving, arriving) = (Point::new(pair[0][4], pair[0][5]), Point::new(pair[1][2], pair[1][3]));
            if leaving == Point::ZERO && arriving == Point::ZERO {
                Segment::Line(at(&pair[1]))
            } else {
                Segment::Cubic(at(&pair[0]) + leaving, at(&pair[1]) + arriving, at(&pair[1]))
            }
        })
        .collect();
    Some(Path {
        subpaths: vec![Subpath {
            start: at(&points[0]),
            segments,
            closed: false,
        }],
    })
}

/// The place a share `t` (0 to 1) of the way round an outline.
fn along(path: &Path, t: f64) -> Option<Point> {
    let outline = path.flatten(0.05).into_iter().next()?;
    let mut points = outline.points;
    if outline.closed && points.first() != points.last() {
        points.push(points[0]);
    }
    let measured = Measured::new(&points);
    (points.len() > 1).then(|| measured.at(t.rem_euclid(1.0) * measured.length()))
}

/// How far round an outline the place nearest `p` is, 0 to 1.
fn share(path: &Path, p: Point) -> Option<f64> {
    let outline = path.flatten(0.05).into_iter().next()?;
    let mut points = outline.points;
    if outline.closed && points.first() != points.last() {
        points.push(points[0]);
    }
    let length = Measured::new(&points).length();
    (length > 1e-9)
        .then(|| nearest(&points, p).map(|n| n.along / length))
        .flatten()
}

/// Whether a path is a column drawn by its sides: two lines, and one or
/// more others that each cross both.
fn railed(path: &Path) -> bool {
    let lines: Vec<Vec<Point>> = path.flatten(0.05).into_iter().map(|f| f.points).collect();
    let crosses = |a: &[Point], b: &[Point]| {
        a.windows(2).any(|p| {
            b.windows(2).any(|q| {
                let side = |a: Point, b: Point, c: Point| (b - a).cross(c - a);
                side(p[0], p[1], q[0]) * side(p[0], p[1], q[1]) <= 0.0
                    && side(q[0], q[1], p[0]) * side(q[0], q[1], p[1]) <= 0.0
                    && (p[1] - p[0]).cross(q[1] - q[0]).abs() > 1e-12
            })
        })
    };
    lines.len() >= 3
        && lines[2..]
            .iter()
            .all(|rung| crosses(rung, &lines[0]) && crosses(rung, &lines[1]))
}

/// A number as a name has it: to the thousandth, nothing spare.
fn number(v: f64) -> String {
    let text = format!("{v:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".into()
    } else {
        text.into()
    }
}

/// The name an object is written with: its own, then how it's sewn.
/// (Words of its own name that would be read as settings are left out.)
pub(crate) fn written(object: &Object) -> String {
    let mut words: Vec<String> = object
        .name
        .split(|c: char| c.is_whitespace() || "_,;".contains(c))
        .filter(|w| !w.is_empty() && !w.starts_with('#') && !w.contains('='))
        .filter(|w| kind_of(&w.to_lowercase()).is_none() && !FLAGS.contains(&w.to_lowercase().as_str()))
        .map(str::to_string)
        .collect();
    let kept = match serde_json::to_value(&object.stitch) {
        Ok(Value::Object(kept)) => kept,
        _ => serde_json::Map::new(),
    };
    let kind = kept.get("kind").and_then(Value::as_str).unwrap_or("fill");
    words.push(
        KINDS
            .iter()
            .find(|(_, k)| *k == kind)
            .map_or(kind, |(word, _)| word)
            .to_string(),
    );
    let on = |v: &Value| u8::from(v.as_bool() == Some(true));
    for (what, value) in &kept {
        let set = |word: &str| value.as_f64().map(|v| format!("{word}={}", number(v)));
        let named = |word: &str| value.as_str().map(|v| format!("{word}={v}"));
        let pass = |word: &str, known: &[(&str, &str)]| {
            let on: Vec<&str> = known
                .iter()
                .filter(|(_, kept)| value.get(kept).and_then(Value::as_bool) == Some(true))
                .map(|(said, _)| *said)
                .collect();
            Some(format!(
                "{word}={}",
                if on.is_empty() {
                    "none".to_string()
                } else {
                    on.join("+")
                }
            ))
        };
        let token = match (what.as_str(), &object.stitch) {
            ("angle", _) => set("a"),
            ("spacing", Stitch::Photo(_)) => None,
            ("spacing", _) => set("s"),
            ("length", _) => set("l"),
            ("pull", _) => set("pc"),
            ("width", _) => set("w"),
            ("position", Stitch::Applique(_)) => set("pos"),
            ("passes", _) => set("r"),
            ("bean" | "stagger" | "split" | "lean" | "cell" | "fade" | "size", _) => set(what),
            ("even" | "square" | "flip" | "joined" | "outline", _) => Some(format!("{what}={}", on(value))),
            ("band", Stitch::Sashiko(_)) => set("band"),
            ("stroke" | "jitter" | "seed" | "jump", Stitch::Flow(_)) => set(what),
            ("stroke_variation", Stitch::Flow(_)) => set("strokevar"),
            ("spacing_variation", Stitch::Flow(_)) => set("svar"),
            ("angle_variation", Stitch::Flow(_)) => set("avar"),
            ("curvature", Stitch::Flow(_)) => set("curve"),
            ("curvature_variation", Stitch::Flow(_)) => set("curvevar"),
            ("padding", Stitch::Flow(_)) => set("pad"),
            ("shortest", Stitch::Flow(_)) => set("min"),
            ("overlap", Stitch::Flow(_)) => Some(format!("over={}", on(value))),
            ("connection", Stitch::Flow(_)) => named("link"),
            ("direction", Stitch::Flow(_)) => named("dir"),
            ("turn" | "branch" | "turns", Stitch::Flow(_)) => set(what),
            ("inward", Stitch::Flow(_)) => Some(format!("in={}", on(value))),
            ("staggered", Stitch::Flow(_)) => Some(format!("alt={}", on(value))),
            ("scale" | "seed", Stitch::Meander(_)) => set(what),
            ("smoothness", Stitch::Meander(_)) => set("smooth"),
            ("randomness", Stitch::Meander(_) | Stitch::Fill(_)) => set("random"),
            ("feather", Stitch::Fill(_)) => set("feather"),
            ("edges", Stitch::Fill(_)) => named("edges"),
            ("outside", Stitch::Fill(_)) => (value.as_bool() == Some(true)).then(|| "outside".to_string()),
            ("one_way", Stitch::Tartan(_)) => (value.as_bool() == Some(true)).then(|| "oneway".to_string()),
            ("rotation", Stitch::Meander(_)) => set("rot"),
            ("padding", Stitch::Meander(_)) => set("pad"),
            ("crossings", Stitch::Meander(_)) => Some(format!("crossings={}", on(value))),
            ("short_stitches", _) => Some(format!("ss={}", on(value))),
            ("spiral", _) => (value.as_bool() == Some(true)).then(|| "spiral".to_string()),
            ("turning", _) => (value.as_bool() == Some(true)).then(|| "turning".to_string()),
            ("underlay", Stitch::Satin(_)) => pass("ul", &SATIN_PASSES),
            ("underlay", Stitch::Fill(_)) => pass("fu", &FILL_PASSES),
            ("underlay", Stitch::Applique(_)) => Some(format!("u={}", on(value))),
            ("underlay_inset", _) => set("ui"),
            ("underlay_spacing", _) => set("ug"),
            ("spacing_at", Stitch::Satin(_)) => set("fs"),
            ("style", Stitch::Satin(_)) => match value.as_str() {
                Some("s_stitch") => Some("style=s".to_string()),
                Some("zigzag") => Some("style=zigzag".to_string()),
                _ => None,
            },
            ("column", Stitch::Satin(_)) => named("column"),
            ("corners", Stitch::Satin(_)) => value.as_str().map(str::to_string),
            ("colors", Stitch::Satin(_)) => value.as_array().map(|threads| {
                let threads: Vec<&str> = threads
                    .iter()
                    .filter_map(|t| Some(t.as_str()?.trim_start_matches('#')))
                    .collect();
                format!("colors={}", threads.join("+"))
            }),
            ("sett", _) => value.as_array().map(|stripes| {
                let stripes: Vec<String> = stripes
                    .iter()
                    .filter_map(|s| {
                        let color = s.get("color")?.as_str()?.trim_start_matches('#');
                        Some(format!("{color}:{}", number(s.get("width")?.as_f64()?)))
                    })
                    .collect();
                format!("sett={}", stripes.join("+"))
            }),
            ("motif", Stitch::Motif(_)) => named("figure"),
            ("pattern", _) => named("pattern"),
            ("tile", _) => match value.as_array().map(Vec::as_slice) {
                Some([w, h]) => w
                    .as_f64()
                    .zip(h.as_f64())
                    .map(|(w, h)| format!("tile={}:{}", number(w), number(h))),
                _ => None,
            },
            ("layout", _) => match value.as_str() {
                Some("brick_column") => Some("layout=brickcol".to_string()),
                Some("hex_column") => Some("layout=hexcol".to_string()),
                Some(other) => Some(format!("layout={other}")),
                None => None,
            },
            _ => None,
        };
        words.extend(token);
    }
    // Lines, from the lines themselves: a motif's figure in straight
    // strokes, a fill's guide with its curves.
    match &object.stitch {
        Stitch::Motif(motif) => {
            if let Some(figure) = &motif.figure {
                let strokes: Vec<String> = figure
                    .flatten(0.05)
                    .iter()
                    .map(|stroke| {
                        let points: Vec<String> = stroke
                            .points
                            .iter()
                            .map(|p| format!("{}:{}", number(p.x), number(p.y)))
                            .collect();
                        points.join("+")
                    })
                    .collect();
                words.push(format!("motif={}", strokes.join("/")));
            }
        }
        Stitch::Fill(fill) => {
            words.extend(fill.guide.as_ref().and_then(line_written).map(|l| format!("guide={l}")));
            let worked = fill.texture.as_ref().and_then(|texture| texture.pattern());
            words.extend(worked.map(|pattern| format!("texture={}", pattern.name)));
        }
        Stitch::Satin(satin) => {
            // Where its columns meet, set by hand.
            let lines: Vec<String> = satin.joins.iter().filter_map(line_written).collect();
            if !lines.is_empty() {
                words.push(format!("joins={}", lines.join("/")));
            }
        }
        Stitch::Couching(yarn) => {
            words.extend(yarn.fill.then(|| "yarn=fill".to_string()));
            words.extend((yarn.rows == YarnRows::Zigzag).then(|| "rows=zigzag".to_string()));
            words.extend(yarn.center.then(|| "begin=center".to_string()));
            words.extend(yarn.corner.map(|corner| {
                let word = match corner {
                    YarnCorner::TopLeft => "tl",
                    YarnCorner::TopRight => "tr",
                    YarnCorner::BottomLeft => "bl",
                    YarnCorner::BottomRight => "br",
                };
                format!("begin={word}")
            }));
            words.extend(yarn.back.then(|| "finish=start".to_string()));
            words.extend(yarn.guide.as_ref().and_then(line_written).map(|l| format!("guide={l}")));
        }
        Stitch::Flow(flow) => {
            // What was drawn to say which way its strokes go.
            let lines: Vec<String> = flow.guides.iter().filter_map(line_written).collect();
            if !lines.is_empty() {
                words.push(format!("guides={}", lines.join("/")));
            }
            if let Some(at) = flow.centre {
                words.push(format!("at={}:{}", number(at.x), number(at.y)));
            }
        }
        _ => {}
    }
    if object.trim_before {
        words.push("trimbefore".into());
    }
    if object.trim_after {
        words.push("trim".into());
    }
    if object.keep {
        words.push("keep".into());
    }
    match &object.carry_after {
        Some(Carry::Jump) => words.push("join=jump".into()),
        Some(Carry::Run) => words.push("join=run".into()),
        Some(Carry::Along(way)) => {
            let points: Vec<String> = way.iter().map(|p| format!("{}:{}", number(p.x), number(p.y))).collect();
            words.push(format!("via={}", points.join("+")));
        }
        None => {}
    }
    if object.stop_after {
        words.push("stop".into());
    }
    if object.hidden {
        words.push("hide=1".into());
    }
    if object.locked {
        words.push("lock=1".into());
    }
    for (word, place) in [("st", object.start), ("en", object.end)] {
        words.extend(
            place
                .and_then(|p| share(&object.path, p))
                .map(|t| format!("{word}={}", number(t))),
        );
    }
    words.join("_")
}

/// A line as [`line`] reads it: its first subpath, point by point. None
/// for one of more points than a name holds.
fn line_written(path: &Path) -> Option<String> {
    let first = path.subpaths.first()?;
    // Each point, and where the curve's handles reach from it.
    let mut points = vec![(first.start, Point::ZERO, Point::ZERO)];
    for segment in &first.segments {
        let from = points[points.len() - 1].0;
        let (leaving, arriving, to) = match *segment {
            Segment::Line(to) => (Point::ZERO, Point::ZERO, to),
            Segment::Quad(c, to) => ((c - from) * (2.0 / 3.0), (c - to) * (2.0 / 3.0), to),
            Segment::Cubic(c1, c2, to) => (c1 - from, c2 - to, to),
        };
        let last = points.len() - 1;
        points[last].2 = leaving;
        points.push((to, arriving, Point::ZERO));
    }
    if points.len() < 2 || points.len() > LONGEST_LINE {
        return None;
    }
    let points: Vec<String> = points
        .iter()
        .map(|(at, arriving, leaving)| {
            let mut point = format!("{}:{}", number(at.x), number(at.y));
            if *arriving != Point::ZERO || *leaving != Point::ZERO {
                for v in [arriving.x, arriving.y, leaving.x, leaving.y] {
                    point += &format!(":{}", number(v));
                }
            }
            point
        })
        .collect();
    Some(points.join("+"))
}
