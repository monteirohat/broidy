//! Lessons that draw a picture: a picture read into the parts someone
//! would draw over it, and the plan of steps that draws them.
//!
//! `reference_shapes` reads a picture (the engine's
//! [`broidy_engine::model::read`], which finds its regions as Trace
//! does) and answers its parts with a plan; `teach` with
//! `reference_drawing` then shows that plan a few captions at a time,
//! the steps being the app's own: every click of them is made here.
//!
//! A picture's file is read in one place, [`door`], and only as a
//! picture: from then on it's held in memory ([`Picture`]), which is
//! what a lesson lays on the design, what a rehearsing copy is handed
//! and what a kept lesson keeps. Nothing is ever written to a picture's
//! file, and nothing is fetched from anywhere.

use crate::threads::Thread;
use crate::tools::Tool;
use crate::words::words;
use broidy_engine::geom::{Rect, Transform, pt};
use broidy_engine::model::{Color, Draw, Flip, MOST_PARTS, Part, Read, Reading, USUAL_PARTS};
use broidy_engine::raster::{FILE_EXTENSIONS, Raster};
use serde_json::{Value, json};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// The largest file read as a picture, bytes.
pub const MOST_FILE: u64 = 32 * 1024 * 1024;
/// How strongly a picture shows where it's shown early, before a lesson
/// has laid it: of 1.
pub const EARLY: f32 = 0.35;
/// The most steps a picture's plan has, the one that lays the picture
/// among them: a lesson holds fifty, and the rest are the agent's.
pub const MOST_PLAN_STEPS: usize = 45;
/// The most pictures held in memory: the ones read last.
pub const MOST_HELD: usize = 6;
/// The room left round a picture laid in the hoop, mm: as Reference
/// Image… leaves.
const SPARE: f64 = crate::document::REFERENCE_SPARE;
/// A rectangle or an ellipse is drawn zoomed in where it's under this
/// share of the picture's longer side; a line through points always is.
const SMALL: f64 = 0.35;
/// How much of the cloth is looked at for a part: so many times its
/// longer side, and never less than this many mm.
const AROUND: f64 = 1.9;
const CLOSEST: f64 = 5.0;
/// How many of the parts still to draw an answer names.
const NAMED: usize = 6;

/// A picture that's been read: its file's whole path (as the system has
/// it, links followed), what it's called, and the file's bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub path: PathBuf,
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
}

/// What `reference_shapes` is asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub path: Option<String>,
    pub reference: Option<u64>,
    pub reading: Reading,
}

/// Reads what `reference_shapes` was called with, or says what's wrong
/// with it.
pub fn asked(args: &Value) -> Result<Asked, String> {
    let given = |name: &str| args.get(name).filter(|value| !value.is_null());
    let which = "Say which picture: `path`, the whole path of a picture's file on this computer, or `reference`, the id of \
                 a reference picture laid on the design (as get_design lists them).";
    let path = match given("path") {
        None => None,
        Some(path) => Some(
            path.as_str()
                .ok_or("`path` is the whole path of a picture's file, as text.")?
                .to_string(),
        ),
    };
    let reference = match given("reference") {
        None => None,
        Some(reference) => Some(
            reference
                .as_u64()
                .ok_or("`reference` is a reference picture's id: a whole number.")?,
        ),
    };
    match (&path, reference) {
        (None, None) => return Err(which.into()),
        (Some(_), Some(_)) => return Err(format!("Give one of `path` and `reference`, not both. {which}")),
        _ => {}
    }
    let colors = match given("colors") {
        None => None,
        Some(colors) => Some(
            (colors.as_u64())
                .filter(|colors| (2..=10).contains(colors))
                .ok_or("`colors` is from 2 to 10: how many colors to look for, the ground's not counted.")?
                as usize,
        ),
    };
    let most = match given("most") {
        None => USUAL_PARTS,
        Some(most) => (most.as_u64())
            .ok_or("`most` is a whole number: the most parts to keep, the largest.")?
            .clamp(1, MOST_PARTS as u64) as usize,
    };
    Ok(Asked {
        path,
        reference,
        reading: Reading { colors, most },
    })
}

/// The folders pictures are read from: the person's own, and the
/// temporary ones. Each as the system has it, links followed.
fn roots() -> Vec<(PathBuf, bool)> {
    // (The temporary ones first: on Windows they're inside the home
    // folder, under what's otherwise an app's own.)
    let mut roots = Vec::new();
    let mut temporary = vec![std::env::temp_dir()];
    if cfg!(unix) {
        temporary.push(PathBuf::from("/tmp"));
    }
    for folder in temporary {
        if let Ok(folder) = folder.canonicalize() {
            roots.push((folder, false));
        }
    }
    if let Some(home) = std::env::home_dir().and_then(|home| home.canonicalize().ok()) {
        roots.push((home, true));
    }
    roots
}

/// Why a file isn't where pictures are read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outside {
    /// Under none of the folders they're read from.
    Elsewhere,
    /// In a hidden folder, or hidden itself.
    Hidden,
    /// In the folders apps keep their own things in.
    Apps,
}

/// Whether a file (its whole path as the system has it, links followed)
/// is where pictures are read from: under one of `roots` (each with
/// whether it's the home folder), with nothing hidden on the way, and
/// not in what the home folder has for apps' own things (Library on a
/// Mac, AppData on Windows). The first of `roots` it's under is the one
/// that counts.
fn within(file: &Path, roots: &[(PathBuf, bool)]) -> Result<(), Outside> {
    let (names, home) = (roots.iter())
        .find_map(|(root, home)| {
            let rest = file.strip_prefix(root).ok()?;
            let names: Vec<String> = (rest.components())
                .filter_map(|part| match part {
                    Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            Some((names, *home))
        })
        .ok_or(Outside::Elsewhere)?;
    if names.iter().any(|name| name.starts_with('.')) {
        return Err(Outside::Hidden);
    }
    if home
        && names
            .first()
            .is_some_and(|first| first == "Library" || first == "AppData")
    {
        return Err(Outside::Apps);
    }
    Ok(())
}

/// The one place a picture's file is read: `path` is a file's whole
/// path. Read only where it's a picture by its name (png, jpg, jpeg,
/// bmp, gif), no larger than [`MOST_FILE`], and in one of the person's
/// own folders or a temporary one, links followed first: not in a
/// hidden folder, nor in the folders apps keep their own things in
/// (Library on a Mac, AppData on Windows), nor anywhere of the
/// system's. Never written, never run. Refused on a rehearsing copy,
/// which is handed its pictures.
pub fn door(path: &str) -> Result<Picture, String> {
    if crate::rehearsal::bars("A picture read from its file") {
        return Err("A picture's file isn't read out of sight.".into());
    }
    let asked = Path::new(path);
    if !asked.is_absolute() {
        return Err(format!(
            "\"{path}\" isn't a whole path: `path` is the whole path of a picture's file on this computer, from its root."
        ));
    }
    let none = || format!("There's no file at {path}: `path` is the whole path of a picture's file that's there.");
    let file = asked.canonicalize().map_err(|_| none())?;
    let about = std::fs::metadata(&file).map_err(|_| none())?;
    if !about.is_file() {
        return Err(none());
    }
    let kinds = FILE_EXTENSIONS.join(", ");
    let named = (file.extension())
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| FILE_EXTENSIONS.contains(&ending.to_lowercase().as_str()));
    if !named {
        return Err(format!(
            "{path} isn't named as a picture: a picture's file ends in one of {kinds}. No other file is read."
        ));
    }
    // Where it is, links followed: under one of the folders pictures
    // are read from, and nowhere hidden or an app's own on the way.
    let outside = "A picture is read from the person's own folders (Pictures, Documents, Downloads, the Desktop and the \
                   like) or a temporary folder, and from nowhere else";
    match within(&file, &roots()) {
        Ok(()) => {}
        Err(Outside::Elsewhere) => {
            return Err(format!(
                "{path} is outside where pictures are read from. {outside}: not from the system's folders."
            ));
        }
        Err(Outside::Hidden) => {
            return Err(format!(
                "{path} is in a hidden folder (or is a hidden file, or a link to one). {outside}: nothing hidden is read."
            ));
        }
        Err(Outside::Apps) => {
            return Err(format!(
                "{path} is where apps keep their own things. {outside}: not from an app's own folders."
            ));
        }
    }
    let large = || format!("{path} is over 32 MB: too large to read as a picture. Give a smaller one.");
    if about.len() > MOST_FILE {
        return Err(large());
    }
    // (No more of it is read than a picture may be, whatever it has
    // become since it was measured.)
    let mut bytes = Vec::new();
    std::fs::File::open(&file)
        .and_then(|opened| opened.take(MOST_FILE + 1).read_to_end(&mut bytes))
        .map_err(|why| format!("{path} couldn't be read: {why}."))?;
    if bytes.len() as u64 > MOST_FILE {
        return Err(large());
    }
    let name = (file.file_stem()).map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    Ok(Picture {
        path: file,
        name,
        bytes: Arc::new(bytes),
    })
}

/// Where a picture of these bytes is laid by Reference Image…: as large
/// as goes whole in the hoop with room to spare, its middle at the
/// hoop's. (What takes it as a square of one by one to the page.)
pub fn place_in(hoop: (f64, f64), picture: &Raster) -> Transform {
    let aspect = f64::from(picture.height().max(1)) / f64::from(picture.width().max(1));
    let room = |side: f64| (side - 2.0 * SPARE).max(1.0);
    let wide = room(hoop.0).min(room(hoop.1) / aspect);
    let tall = wide * aspect;
    Transform::translate(pt(-wide / 2.0, -tall / 2.0)).then_first(Transform::scale(wide, tall))
}

/// The picture a file's bytes hold, or why they aren't one.
pub fn decoded(bytes: &[u8], called: &str) -> Result<Raster, String> {
    Raster::decode(bytes).map_err(|why| {
        format!(
            "{called} isn't a picture Broidy can read ({why}): it reads PNG, JPEG, BMP and GIF pictures, told by what the \
             file holds."
        )
    })
}

/// A picture read into its parts, where it lies: or that there's
/// nothing in it to draw.
pub fn look(picture: &Raster, place: Transform, reading: &Reading) -> Result<Read, String> {
    let read = broidy_engine::model::read(picture, place, reading);
    if read.parts.is_empty() {
        return Err(
            "There's nothing to draw in that picture: no shapes of a flat color were found in it (it's blank, or all \
             ground, or its lines are finer than can be told). Ask the person for a picture with clear shapes; or \
             draw with steps of your own."
                .into(),
        );
    }
    Ok(read)
}

/// One step of a plan, as `teach` takes a step: what it says (nothing,
/// where the agent's caption goes there) and what's done; and the part
/// of the picture it draws (none: it lays the picture).
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub part: Option<usize>,
    /// The last step of its part: the one that takes a caption.
    pub last: bool,
    pub step: Value,
}

/// A part of the picture as the plan draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Its number among the picture's parts, from 1.
    pub n: usize,
    pub tool: String,
    pub thread: String,
}

/// The plan that draws a picture: the last one made stands, for the
/// design it was made on.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: String,
    /// The design it's for, by its tab.
    pub tab: u64,
    /// The picture its first step lays: none, where it's laid already.
    pub picture: Option<PathBuf>,
    pub steps: Vec<Planned>,
    /// The parts it draws, in order.
    pub parts: Vec<Drawn>,
}

impl Plan {
    /// The steps that take a caption of the agent's, from step `from`
    /// on: where each is in the plan.
    pub fn captioned(&self, from: usize) -> Vec<usize> {
        (from..self.steps.len()).filter(|&k| self.steps[k].last).collect()
    }

    /// Where a part's first step is in the plan.
    pub fn begins(&self, n: usize) -> Option<usize> {
        self.steps.iter().position(|step| step.part == Some(n))
    }

    /// The parts whose steps come from step `from` on, as an answer
    /// names what's left: by number, tool and thread, the first few.
    pub fn left(&self, from: usize) -> String {
        let mut numbers: Vec<usize> = (self.steps.iter().skip(from)).filter_map(|step| step.part).collect();
        numbers.dedup();
        let named: Vec<String> = (numbers.iter().take(NAMED))
            .filter_map(|n| self.parts.iter().find(|part| part.n == *n))
            .map(|part| format!("part {} ({}, {})", part.n, part.tool, part.thread))
            .collect();
        match numbers.len().saturating_sub(NAMED) {
            0 => named.join(", "),
            more => format!("{}, and {more} more", named.join(", ")),
        }
    }
}

/// What a plan is made on: the design in front, where the picture lies
/// (or will), and the threads there are to choose from.
pub struct Ground<'a> {
    pub tab: u64,
    pub place: Transform,
    /// The picture is laid on the design already: its id there.
    pub laid: Option<u64>,
    /// The chart in use, and whether it's the app's own colors (which
    /// are all in sight; a maker's chart is searched).
    pub threads: &'a [Thread],
    pub basic: bool,
}

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn boxed(b: Rect) -> Value {
    json!([rounded(b.min.x), rounded(b.min.y), rounded(b.max.x), rounded(b.max.y)])
}

fn spot(x: f64, y: f64) -> Value {
    json!({"mm": [rounded(x), rounded(y)]})
}

fn kind(draw: Draw) -> &'static str {
    match draw {
        Draw::Rectangle => "rectangle",
        Draw::Ellipse => "ellipse",
        Draw::Path => "path",
        Draw::Line => "line",
    }
}

fn tool(draw: Draw) -> Tool {
    match draw {
        Draw::Rectangle => Tool::Rectangle,
        Draw::Ellipse => Tool::Ellipse,
        Draw::Path | Draw::Line => Tool::Curvature,
    }
}

/// The thread of a chart nearest a color, as the eye measures it.
fn nearest(threads: &[Thread], color: Color) -> Thread {
    (threads.iter())
        .min_by(|a, b| {
            let (a, b) = (
                broidy_engine::threads::difference(a.color, color),
                broidy_engine::threads::difference(b.color, color),
            );
            a.total_cmp(&b)
        })
        .cloned()
        .unwrap_or_else(|| Thread::of(color))
}

/// What a hand does to draw one part, in the groups that aren't parted
/// between two steps: what comes before its first point, each point
/// (with the second click that makes it a corner), and what ends it.
fn hand(part: &Part, thread: &Thread, basic: bool, longer: f64) -> Vec<Vec<Value>> {
    let said = words();
    let b = part.bounds;
    let own = b.width().max(b.height());
    let zoomed = !part.points.is_empty() || own < SMALL * longer;
    // Nothing picked; the cloth drawn in on the part; its thread, then
    // its tool.
    let mut before = vec![json!({"key": "Escape"})];
    if zoomed {
        let across = rounded((AROUND * own).max(CLOSEST));
        let middle = b.center();
        before.push(json!({"zoom": {"mm": [rounded(middle.x), rounded(middle.y)], "across_mm": across}}));
    }
    before.push(json!({"click": said.thread_color}));
    if !basic {
        let sought = if thread.code.is_empty() {
            &thread.name
        } else {
            &thread.code
        };
        before.push(json!({"click": {"label": said.search_code_or_name, "kind": "field"}}));
        before.push(json!({"type": sought, "enter": false}));
    }
    before.push(json!({"click": thread.title()}));
    before.push(json!({"tool": tool(part.draw).name_in(said)}));
    let mut groups = vec![before];
    if part.points.is_empty() {
        groups.push(vec![
            json!({"drag": {"from": spot(b.min.x, b.min.y), "to": spot(b.max.x, b.max.y)}}),
        ]);
    } else {
        let closed = part.draw == Draw::Path;
        let last = part.points.len() - 1;
        for (k, point) in part.points.iter().enumerate() {
            let click = json!({"click": spot(point.at.x, point.at.y)});
            // (A line's ends turn as they will: only what's between
            // them is a corner or not.)
            let corner = point.corner && (closed || (k > 0 && k < last));
            groups.push(match corner {
                true => vec![click.clone(), click],
                false => vec![click],
            });
        }
        groups.push(match closed {
            true => vec![json!({"click": spot(part.points[0].at.x, part.points[0].at.y)})],
            false => vec![json!({"key": "Enter"})],
        });
    }
    if zoomed {
        groups.push(vec![json!({"menu": "View › Zoom to Fit"})]);
    }
    groups
}

/// The steps one part takes: its groups, as many to a step as a step
/// holds.
fn steps_of(groups: Vec<Vec<Value>>) -> Vec<Vec<Value>> {
    let mut steps: Vec<Vec<Value>> = vec![Vec::new()];
    for group in groups {
        let room = crate::lesson::MOST_ACTIONS - steps.last().map_or(0, Vec::len);
        if group.len() > room {
            steps.push(Vec::new());
        }
        if let Some(step) = steps.last_mut() {
            step.extend(group);
        }
    }
    steps
}

/// What `reference_shapes` answers, and the plan it speaks of.
pub fn planned(id: String, ground: &Ground<'_>, picture: Option<&Picture>, read: &Read) -> (Plan, Value) {
    let said = words();
    let corners = [pt(0.0, 0.0), pt(1.0, 1.0)].map(|corner| ground.place.apply(corner));
    let lies = Rect::new(corners[0], corners[1]);
    let longer = lies.width().max(lies.height());
    let threads: Vec<Thread> = (read.parts.iter())
        .map(|part| nearest(ground.threads, part.color))
        .collect();
    // A part that lies on one of its own thread would be thread on the
    // same thread: it isn't drawn.
    let same: Vec<usize> = (0..read.parts.len())
        .filter(|&k| read.parts[k].on.is_some_and(|under| threads[under] == threads[k]))
        .collect();
    let mut drawn: Vec<usize> = (0..read.parts.len()).filter(|k| !same.contains(k)).collect();
    let lays = picture.filter(|_| ground.laid.is_none());
    let each = |k: usize| steps_of(hand(&read.parts[k], &threads[k], ground.basic, longer));
    // The smallest are left out while there are more steps than a plan
    // has.
    let mut too_small: Vec<usize> = Vec::new();
    loop {
        let steps: usize = drawn.iter().map(|&k| each(k).len()).sum();
        if steps + usize::from(lays.is_some()) <= MOST_PLAN_STEPS || drawn.len() <= 1 {
            break;
        }
        let smallest = (drawn.iter().copied())
            .min_by(|&a, &b| read.parts[a].area.total_cmp(&read.parts[b].area))
            .unwrap_or(drawn[0]);
        drawn.retain(|&k| k != smallest);
        too_small.push(smallest);
    }
    too_small.sort_unstable();
    let mut steps: Vec<Planned> = Vec::new();
    let mark = |k: usize, n: usize, first: bool, last: bool, part: Option<&Part>| {
        json!({
            "plan": id, "k": k, "n": n, "first": first, "last": last,
            "draw": part.map_or("", |part| kind(part.draw)),
            "box_mm": part.map(|part| json!([part.bounds.min.x, part.bounds.min.y, part.bounds.max.x, part.bounds.max.y])),
            "points": part.map_or(0, |part| part.points.len()),
        })
    };
    if let Some(picture) = lays {
        steps.push(Planned {
            part: None,
            last: true,
            step: json!({
                "say": "",
                "do": [
                    {"panel": said.layers},
                    {"click": {"label": said.add, "panel": said.layers}},
                    {"click": said.reference_image, "file": picture.path},
                ],
                "part": mark(0, 0, true, true, None),
            }),
        });
    }
    for &k in &drawn {
        let part = &read.parts[k];
        let mine = each(k);
        let count = mine.len();
        for (at, actions) in mine.into_iter().enumerate() {
            let (first, last) = (at == 0, at + 1 == count);
            // (A step before its part's last says what it is by itself.)
            let say = match (last, first && actions.iter().any(|action| action.get("zoom").is_some())) {
                (true, _) => "",
                (false, true) => said.teach.zoom_in_for_points,
                (false, false) => said.teach.click_round_outline,
            };
            steps.push(Planned {
                part: Some(k + 1),
                last,
                step: json!({"say": say, "do": actions, "part": mark(steps.len(), k + 1, first, last, Some(part))}),
            });
        }
    }
    let parts: Vec<Drawn> = (drawn.iter())
        .map(|&k| Drawn {
            n: k + 1,
            tool: tool(read.parts[k].draw).name_in(said).to_string(),
            thread: threads[k].title(),
        })
        .collect();
    let captions = steps.iter().filter(|step| step.last).count();
    let shapes: Vec<Value> = (read.parts.iter().enumerate())
        .map(|(k, part)| {
            let mut shape = json!({
                "n": k + 1,
                "draw": kind(part.draw),
                "color": part.color.to_hex(),
                "thread": threads[k].title(),
                "thread_color": threads[k].color.to_hex(),
                "box_mm": boxed(part.bounds),
                "area_mm2": rounded(part.area),
            });
            if !part.points.is_empty() {
                shape["points_mm"] = (part.points.iter())
                    .map(|point| json!([rounded(point.at.x), rounded(point.at.y)]))
                    .collect();
                shape["corner_points"] = (part.points.iter().enumerate())
                    .filter(|(_, point)| point.corner)
                    .map(|(at, _)| json!(at + 1))
                    .collect();
            }
            if let Some(original) = part.copy_of {
                shape["copy_of"] = json!(original + 1);
            }
            match part.flip {
                Some(Flip::Across) => shape["flip"] = json!("across"),
                Some(Flip::Down) => shape["flip"] = json!("down"),
                None => {}
            }
            if let Some(under) = part.on {
                shape["on"] = json!(under + 1);
            }
            shape
        })
        .collect();
    let numbers = |of: &[usize]| -> Vec<usize> { of.iter().map(|k| k + 1).collect() };
    let laying = match lays {
        Some(_) => {
            "The first caption is for the step that lays the picture on the design; then one for each part, in order"
        }
        None => "The picture is laid already: one caption for each part, in order",
    };
    let by_hand = match picture {
        Some(picture) => format!(
            " A lesson of your own steps lays this picture with the Layers panel's own list: {{\"panel\": \"{layers}\"}}, \
             {{\"click\": {{\"label\": \"{add}\", \"panel\": \"{layers}\"}}}}, then {{\"click\": \"{row}\", \"file\": \
             \"{file}\"}}; it lands where `where` says.",
            layers = said.layers,
            add = said.add,
            row = said.reference_image,
            file = picture.path.display(),
        ),
        None => String::new(),
    };
    let answer = json!({
        "picture": picture.map(|picture| picture.path.clone()),
        "reference": ground.laid,
        "picture_mm": [rounded(lies.width()), rounded(lies.height())],
        "where": {
            "box_mm": boxed(lies),
            "laid": ground.laid.is_some(),
        },
        "shapes": shapes,
        "left_out": read.left_out,
        "how": format!(
            "The picture's parts, from the back to the front, as someone would draw them over it: found by Broidy's own \
             tracing (the regions Trace finds), each by its outer edge. Places are mm from the hoop's middle, x to the \
             right and y down, with the picture {lying}. `draw` says how: a rectangle or an ellipse is one drag across \
             `box_mm` with its tool; a path is a closed line with the {curvature} tool, a click on each of `points_mm` \
             in order, a second click on each of `corner_points` straight after it's placed (which makes it a corner), \
             and a click on the first point to close it; a line is the same left open, ended with Enter. `thread` is the \
             nearest thread of the chart in use, by the name its cell has in the list the tools' bar's {thread} opens. \
             `copy_of` is an earlier part of the same shape (`flip`: mirrored `across` or `down`), given the same \
             points, moved; `on` the part it lies on. `left_out` counts the parts smaller than those kept (ask again \
             with a larger `most`, up to {MOST_PARTS}). To have it drawn, give `teach` the plan: `reference_drawing`.{by_hand}",
            lying = match ground.laid {
                Some(_) => "where it lies",
                None => "where it will be laid",
            },
            curvature = Tool::Curvature.name_in(said),
            thread = said.thread_color,
        ),
        "reference_drawing": {
            "id": id,
            "parts": parts.iter().map(|part| json!({"n": part.n, "tool": part.tool, "thread": part.thread})).collect::<Vec<_>>(),
            "same_thread": numbers(&same),
            "too_small_to_fit": numbers(&too_small),
            "captions_needed": captions,
            "steps": steps.len(),
            "how": format!(
                "Call teach with {{\"title\": …, \"reference_drawing\": {{\"id\": \"{id}\", \"captions\": [one short sentence a \
                 step]}}}}: Broidy makes every click of the drawing itself, and your captions are what the person reads. \
                 {laying}. Give a few captions a call (three or four): the call is answered at once with what's left, and \
                 the next call's captions go on from there in the same lesson. The steps are counted in `steps`: a part \
                 of many points takes more than one, and only its last takes your caption. `same_thread` are parts that \
                 lie on a part of their own thread, and `too_small_to_fit` the smallest parts where the picture has more \
                 than a lesson holds: neither is drawn. Steps of your own (`steps`) may follow the last captions. Where \
                 a part doesn't come out, the answer says which: read the picture again and go on with `from_part`."
            ),
        },
    });
    let plan = Plan {
        id,
        tab: ground.tab,
        picture: lays.map(|picture| picture.path.clone()),
        steps,
        parts,
    };
    (plan, answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a picture's file may be: under the person's home folder or
    /// a temporary one, with nothing hidden on the way and not in the
    /// folders apps keep their own things in; and nowhere else.
    #[test]
    fn a_picture_is_read_from_the_persons_own_folders_and_nowhere_else() {
        let roots = vec![
            (PathBuf::from("/tmp/t"), false),
            (PathBuf::from("/Users/ana/AppData/Local/Temp"), false),
            (PathBuf::from("/Users/ana"), true),
        ];
        let may = |file: &str| within(Path::new(file), &roots);
        for file in [
            "/Users/ana/Pictures/house.png",
            "/Users/ana/Desktop/a folder/house.JPG",
            "/Users/ana/house.gif",
            "/Users/ana/Documents/Library/house.png",
            "/tmp/t/house.png",
            "/tmp/t/made/house.png",
            // (A temporary folder inside what's otherwise an app's own.)
            "/Users/ana/AppData/Local/Temp/house.png",
        ] {
            assert_eq!(may(file), Ok(()), "{file}");
        }
        for (file, why) in [
            ("/etc/house.png", Outside::Elsewhere),
            ("/usr/share/pictures/house.png", Outside::Elsewhere),
            ("/Users/other/Pictures/house.png", Outside::Elsewhere),
            ("/Users/anabel/house.png", Outside::Elsewhere),
            ("/tmp/house.png", Outside::Elsewhere),
            ("/house.png", Outside::Elsewhere),
            ("/Users/ana/.ssh/house.png", Outside::Hidden),
            ("/Users/ana/Pictures/.kept/house.png", Outside::Hidden),
            ("/Users/ana/Pictures/.house.png", Outside::Hidden),
            ("/tmp/t/.cache/house.png", Outside::Hidden),
            ("/Users/ana/Library/Application Support/Broidy/house.png", Outside::Apps),
            ("/Users/ana/Library/house.png", Outside::Apps),
            ("/Users/ana/AppData/Roaming/house.png", Outside::Apps),
        ] {
            assert_eq!(may(file), Err(why), "{file}");
        }
        // And with no folder known to read from, nothing is.
        assert_eq!(
            within(Path::new("/Users/ana/Pictures/house.png"), &[]),
            Err(Outside::Elsewhere)
        );
    }

    /// What's asked of `reference_shapes` is one picture, by its file's
    /// path or by its place on the design, and nothing that isn't said
    /// as it's meant.
    #[test]
    fn one_picture_is_asked_for_by_its_path_or_its_id() {
        let read = asked(&json!({"path": "/Users/ana/house.png"})).expect("a path");
        assert_eq!(
            (read.path.as_deref(), read.reference),
            (Some("/Users/ana/house.png"), None)
        );
        assert_eq!((read.reading.colors, read.reading.most), (None, 24));
        let read = asked(&json!({"reference": 2, "colors": 4, "most": 900})).expect("an id");
        assert_eq!((read.path, read.reference), (None, Some(2)));
        assert_eq!((read.reading.colors, read.reading.most), (Some(4), 40));
        assert_eq!(
            asked(&json!({"reference": 1, "most": 0}))
                .expect("kept within")
                .reading
                .most,
            1
        );
        for wrong in [
            json!({}),
            json!({"path": null}),
            json!({"path": "/Users/ana/house.png", "reference": 1}),
            json!({"path": 7}),
            json!({"path": ["/Users/ana/house.png"]}),
            json!({"reference": "1"}),
            json!({"reference": -1}),
            json!({"path": "/Users/ana/house.png", "colors": 1}),
            json!({"path": "/Users/ana/house.png", "colors": 11}),
            json!({"path": "/Users/ana/house.png", "colors": "six"}),
            json!({"path": "/Users/ana/house.png", "most": "all"}),
        ] {
            assert!(asked(&wrong).is_err(), "{wrong}");
        }
    }
}
