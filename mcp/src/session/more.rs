//! The rest of what an agent does to a design: stitches set by hand,
//! pictures to draw over and to make shapes of, the whole design made
//! simpler or fitted to its hoop, how a fill's rows run, the eraser and
//! the scissors, what the thread does after an object, and measuring.

use super::reshape::{one_of, places};
use super::{MOST_PICTURE, Said, Session, bounds, fabric, place, positive, said, stem};
use crate::args::{self, Args, mm};
use broidy_engine::geom::{Path, Point, Rect, Transform};
use broidy_engine::model::layout::{self, Mirror};
use broidy_engine::model::{
    After, Carry, Design, Eraser, Fabric, FillStitch, Measure, ObjectId, Reference, ReferenceId, RowShape, Simplify,
    Stitch, StitchRun, Trace, Unite, row_angle,
};
use broidy_engine::plan;
use broidy_engine::stitch::Layer;
use serde_json::{Value, json};

/// How many needle points are said at once: of more, each run is asked
/// for on its own.
const POINTS_SAID: usize = 6000;

/// How much room a picture laid in the hoop, or a design fitted to it,
/// is left at each side, mm, where that isn't said.
const SPARE: f64 = 5.0;

/// How near the scissors have to be to an outline to cut it, mm, where
/// that isn't said.
const SNIP_REACH: f64 = 1.0;

/// The most copies made at once.
const MOST_COPIES: u64 = 1000;

const LAYERS: [(&str, Layer); 3] = [
    ("top", Layer::Top),
    ("underlay", Layer::Underlay),
    ("travel", Layer::Travel),
];

/// How a fill's rows are asked to run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rows {
    Straight,
    Laid(RowShape),
    FollowShape,
}

fn layer_name(layer: Layer) -> &'static str {
    LAYERS
        .iter()
        .find(|(_, is)| *is == layer)
        .map_or("top", |(name, _)| *name)
}

/// A place, to the hundredth of a millimetre.
fn at(p: Point) -> Value {
    json!([mm(p.x), mm(p.y)])
}

/// A run of stitches as it's said: its needle points, and what each
/// stretch of them is for where they aren't all what's seen.
fn run_said(run: &StitchRun) -> Value {
    let mut said = json!({"points": run.points.iter().map(|p| at(*p)).collect::<Vec<_>>()});
    if run.layers.iter().any(|(_, layer)| *layer != Layer::Top) {
        said["layers"] = (run.layers.iter())
            .map(|(start, layer)| json!([start, layer_name(*layer)]))
            .collect();
    }
    said
}

/// A run of stitches as it's asked for: a list of places, or that with
/// its layers.
fn run_asked(asked: &Value) -> Result<StitchRun, String> {
    let wrong = "A run is its needle points, [[x, y], …], or {\"points\": [[x, y], …], \"layers\": [[0, \"underlay\"], [40, \"top\"]]}: two points or more, mm";
    let (points, layers) = match asked {
        Value::Array(_) => (asked, None),
        Value::Object(run) => (run.get("points").ok_or(wrong)?, run.get("layers")),
        _ => return Err(wrong.into()),
    };
    let points = points.as_array().filter(|points| points.len() >= 2).ok_or(wrong)?;
    let points: Vec<Point> = points
        .iter()
        .map(|point| args::point_of(point, "points").map_err(|_| wrong.to_string()))
        .collect::<Result<_, _>>()?;
    let mut run = StitchRun {
        points,
        layers: Vec::new(),
    };
    for stretch in layers.and_then(Value::as_array).into_iter().flatten() {
        let start = stretch.get(0).and_then(Value::as_u64).ok_or(wrong)?;
        let name = stretch.get(1).and_then(Value::as_str).ok_or(wrong)?;
        run.layers.push((start as usize, one_of(name, "layers", &LAYERS)?));
    }
    run.layers.sort_by_key(|(start, _)| *start);
    Ok(run)
}

/// A picture laid on the page, in a line.
fn reference_said(reference: &Reference, name: &str) -> Value {
    let mut said = json!({
        "reference": reference.id.0,
        "name": name,
        "bounds": bounds(reference.bounds()),
    });
    for (key, set) in [("hidden", reference.hidden), ("locked", reference.locked)] {
        if set {
            said[key] = json!(true);
        }
    }
    said
}

/// The pictures laid on a design's page to draw over, each in a line.
pub(super) fn references(design: &Design) -> Vec<Value> {
    (design.references.iter())
        .map(|reference| reference_said(reference, design.reference_name(reference.id)))
        .collect()
}

/// A number that's more than nothing where it's given at all.
fn some(args: &Args, key: &str) -> Result<Option<f64>, String> {
    match args::number(args, key)? {
        Some(asked) if asked <= 0.0 => Err(format!("`{key}` is more than nothing")),
        asked => Ok(asked),
    }
}

/// A whole number within what's allowed, where it's given at all.
fn whole(args: &Args, key: &str, from: u64, to: u64) -> Result<Option<usize>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(asked) => asked
            .as_u64()
            .filter(|n| (from..=to).contains(n))
            .map(|n| Some(n as usize))
            .ok_or_else(|| format!("`{key}` is a whole number from {from} to {to}")),
    }
}

impl Session {
    pub fn get_stitches(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let only = whole(args, "run", 0, u64::MAX)?;
        let design = &self.at(args)?.design;
        let object = design
            .object(id)
            .ok_or_else(|| format!("There's no object {}.", id.0))?;
        let by_hand = object.own_stitches().is_some();
        let runs = plan::stitches_of(design, id).map_err(|e| e.to_string())?;
        let points: usize = runs.iter().map(|run| run.points.len()).sum();
        let mut told = json!({"id": id.0, "by_hand": by_hand, "stitches": points, "runs": runs.len()});
        match only {
            Some(which) => {
                let run = runs
                    .get(which)
                    .ok_or_else(|| format!("There's no run {which}: it's sewn in {}, counted from 0.", runs.len()))?;
                told["run"] = json!(which);
                told["points"] = run_said(run)["points"].take();
                if let Some(layers) = run_said(run).get("layers") {
                    told["layers"] = layers.clone();
                }
            }
            None if points > POINTS_SAID => {
                told["runs"] = json!(runs.iter().map(|run| run.points.len()).collect::<Vec<_>>());
                told["note"] = json!(format!(
                    "More needle points than are said at once ({POINTS_SAID}): `runs` is how many each run has. Ask again with `run` for one run's."
                ));
            }
            None => told["runs"] = runs.iter().map(run_said).collect(),
        }
        Ok(said(told))
    }

    pub fn set_stitches(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let runs = match args.get("runs") {
            // Given back to the engine.
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(runs)) => runs.iter().map(run_asked).collect::<Result<Vec<StitchRun>, String>>()?,
            Some(_) => return Err("`runs` is a list of runs, each a list of needle points: [[[0, 0], [2.5, 0]], …]. Null gives the object back to the engine.".into()),
        };
        self.change(args, |design| {
            if design.object(id).is_none() {
                return Err(format!("There's no object {}.", id.0));
            }
            if runs.is_empty() {
                design.clear_stitches(id);
                return Ok(());
            }
            design.set_stitches(id, runs).map_err(|e| e.to_string())
        })?;
        let open = self.at(args)?;
        let stitches = open.plan().object_stitches().get(&id).copied().unwrap_or(0);
        let by_hand = (open.design.object(id)).is_some_and(|object| object.own_stitches().is_some());
        Ok(said(json!({"id": id.0, "by_hand": by_hand, "stitches": stitches})))
    }

    pub fn add_reference(&mut self, args: &Args) -> Said {
        let picture = place(args::need_string(args, "picture")?)?;
        let width = some(args, "width")?;
        let center = args::point(args, "center")?;
        let unread = |e: std::io::Error| format!("{} couldn't be read: {e}", picture.display());
        if std::fs::metadata(&picture).map_err(unread)?.len() > MOST_PICTURE {
            return Err(format!(
                "{} is bigger than {} MB: too big a file to lay on the page.",
                picture.display(),
                MOST_PICTURE / (1024 * 1024)
            ));
        }
        let file = std::fs::read(&picture).map_err(unread)?;
        let called = args::string(args, "name")?;
        let name = called.map_or_else(|| stem(&picture), str::to_string);
        let laid = self.change(args, |design| {
            let laid = match width {
                Some(width) => design.add_reference(name, file, width),
                None => design.add_reference_in_hoop(name, file, SPARE),
            };
            let id = laid.map_err(|e| {
                format!(
                    "{} isn't a picture that can be laid on the page: {e}.",
                    picture.display()
                )
            })?;
            // (Its own name, where its file is one that's laid already
            // under another.)
            if let Some(called) = called {
                design.rename_reference(id, called);
            }
            let reference = design.reference_mut(id).ok_or("The picture wasn't laid.")?;
            if let Some(center) = center {
                reference.transform(Transform::translate(center));
            }
            let reference = reference.clone();
            Ok(reference_said(&reference, design.reference_name(id)))
        })?;
        Ok(said(laid))
    }

    /// The picture a call names.
    fn reference(args: &Args) -> Result<ReferenceId, String> {
        let asked = args.get("reference").and_then(Value::as_u64);
        asked
            .map(ReferenceId)
            .ok_or_else(|| "`reference` is needed: a picture's id, as get_design lists them".to_string())
    }

    pub fn remove_reference(&mut self, args: &Args) -> Said {
        let id = Session::reference(args)?;
        let left = self.change(args, |design| {
            design
                .remove_reference(id)
                .ok_or_else(|| format!("There's no picture {} laid on the page.", id.0))?;
            Ok(references(design))
        })?;
        Ok(said(json!({"references": left})))
    }

    pub fn trace_reference(&mut self, args: &Args) -> Said {
        let id = Session::reference(args)?;
        let usual = Trace::default();
        let how = Trace {
            threads: whole(args, "threads", 2, 16)?.unwrap_or(usual.threads),
            smallest: some(args, "smallest")?.unwrap_or(usual.smallest),
            overlap: match args::number(args, "overlap")? {
                Some(asked) if asked < 0.0 => return Err("`overlap` is none or more".into()),
                asked => asked.unwrap_or(usual.overlap),
            },
            ground: args::flag(args, "ground")?,
            lines: match args::number(args, "lines")? {
                Some(asked) if asked < 0.0 => return Err("`lines` is none or more".into()),
                asked => asked.unwrap_or(usual.lines),
            },
            smoothing: usual.smoothing,
        };
        let made = self.change(args, |design| {
            if design.reference(id).is_none() {
                return Err(format!("There's no picture {} laid on the page.", id.0));
            }
            let made = design
                .trace_reference(id, &how)
                .map_err(|e| format!("The picture couldn't be read: {e}."))?;
            if made.is_empty() {
                return Err(
                    "There's nothing in the picture to sew: it's all its ground. (`ground: true` sews that too.)"
                        .to_string(),
                );
            }
            Ok(made)
        })?;
        let mut rows = self.rows(args, &made)?;
        let threads: Vec<Value> = (rows["objects"].as_array().into_iter().flatten())
            .map(|row| row["thread"].clone())
            .fold(Vec::new(), |mut once, thread| {
                if !once.contains(&thread) {
                    once.push(thread);
                }
                once
            });
        rows["threads"] = json!(threads);
        Ok(said(rows))
    }

    pub fn simplify_design(&mut self, args: &Args) -> Said {
        let unite = match args::string(args, "unite")? {
            None => Unite::Off,
            Some(asked) => one_of(
                asked,
                "unite",
                &[
                    ("off", Unite::Off),
                    ("alike", Unite::Alike),
                    ("same_thread", Unite::SameThread),
                ],
            )?,
        };
        let how = Simplify {
            threads: whole(args, "threads", 1, 99)?,
            smallest: some(args, "smallest")?,
            join: some(args, "join")?,
            unite,
            group: args::flag(args, "group")?,
        };
        if how == Simplify::default() {
            return Err("Say what to make simpler: `threads`, `smallest`, `join`, `unite`, or several.".into());
        }
        let (done, left) = self.change(args, |design| {
            let done = design.simplify(&how);
            Ok((done, design.objects.len()))
        })?;
        let mut told = json!({
            "threads_fewer": done.threads,
            "too_small": done.small,
            "lines_joined": done.joined,
            "shapes_united": done.united,
            "objects_left": left,
        });
        if how.group {
            told["groups_made"] = json!(done.groups);
        }
        Ok(said(told))
    }

    pub fn fit_in_hoop(&mut self, args: &Args) -> Said {
        let spare = match args::number(args, "spare")? {
            Some(asked) if asked < 0.0 => return Err("`spare` is none or more".into()),
            asked => asked.unwrap_or(SPARE),
        };
        self.change(args, |design| {
            let fitted = design.fit_in_hoop(spare);
            fitted.then_some(()).ok_or_else(|| {
                "It can't be fitted: there's nothing in the design, or no room in the hoop with that much to spare."
                    .to_string()
            })
        })?;
        Ok(said(self.design(args)?))
    }

    pub fn repeat_objects(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "repeat")?;
        // (Copies follow what they're of, unless they're asked not to.)
        let follow = match args.get("follow") {
            None | Some(Value::Null) => true,
            Some(asked) => asked.as_bool().ok_or("`follow` is true or false")?,
        };
        if let Some(way) = args::string(args, "layout")? {
            let steps = Session::laid_out(args, way)?;
            let made = self.change(args, |design| {
                let round = (ids.iter().filter_map(|id| design.object(*id)))
                    .fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
                let made = design.repeated(&ids, &steps(round));
                if made.is_empty() {
                    return Err(
                        "No copy fits that way: a row drawn out less than half a step, or a circle too \
                                small for a second one."
                            .into(),
                    );
                }
                if !follow {
                    design.release_copies(&made);
                }
                Ok(made)
            })?;
            return Ok(said(self.rows(args, &made)?));
        }
        let copies = whole(args, "copies", 1, MOST_COPIES)?
            .ok_or_else(|| format!("`copies` is needed: a whole number from 1 to {MOST_COPIES}"))?;
        let by = args::point(args, "move")?.unwrap_or(Point::ZERO);
        let turn = args::number(args, "rotate")?.unwrap_or(0.0);
        let times = some(args, "scale")?.unwrap_or(1.0);
        if by == Point::ZERO && turn == 0.0 && times == 1.0 {
            return Err("Say how each copy differs from the one before: `move`, `rotate`, `scale`, or several.".into());
        }
        let about = args::point(args, "about")?;
        let made = self.change(args, |design| {
            let round = (ids.iter().filter_map(|id| design.object(*id)))
                .fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
            let about = about.unwrap_or_else(|| round.center());
            let step = Transform::scale(times, times)
                .about(about)
                .then(Transform::rotate(turn.to_radians()).about(about))
                .then(Transform::translate(by));
            let made = design.repeat(&ids, step, copies);
            if !follow {
                design.release_copies(&made);
            }
            Ok(made)
        })?;
        Ok(said(self.rows(args, &made)?))
    }

    /// The copies a `layout` asks for, as the Repeat tool lays them
    /// out: what takes the objects in a box to each.
    fn laid_out(args: &Args, way: &str) -> Result<impl Fn(Rect) -> Vec<Transform> + use<>, String> {
        let none_or_more = |key: &str, unsaid: f64| match args::number(args, key)? {
            Some(asked) if asked < 0.0 => Err(format!("`{key}` is none or more")),
            asked => Ok(asked.unwrap_or(unsaid)),
        };
        let gap = none_or_more("gap", 2.0)?;
        let count = whole(args, "count", 2, MOST_COPIES + 1)?;
        let middle = || -> Result<Point, String> {
            args::point(args, "center")?
                .ok_or_else(|| "`center` is needed: the circle's middle, [across, down].".to_string())
        };
        enum Laid {
            Row(Point, f64),
            Ring(Point, bool),
            Kaleidoscope(Point),
            Mirror(Mirror, f64),
        }
        let laid = match way {
            "row" => {
                let to = args::point(args, "to")?
                    .ok_or("`to` is needed: how far the row is drawn out, and which way, [across, down].")?;
                Laid::Row(to, args::number(args, "turn")?.unwrap_or(0.0).to_radians())
            }
            "ring" => Laid::Ring(middle()?, !args::flag(args, "upright")?),
            "kaleidoscope" => Laid::Kaleidoscope(middle()?),
            "mirror" => {
                let way = match args::string(args, "way")? {
                    Some("across") => Mirror::Across,
                    Some("down") => Mirror::Down,
                    Some("both") => Mirror::Both,
                    _ => return Err("`way` is needed: one of across, down, both.".into()),
                };
                Laid::Mirror(way, none_or_more("distance", 4.0)?)
            }
            other => {
                return Err(format!(
                    "`layout` is one of: row, ring, kaleidoscope, mirror. Not `{other}`."
                ));
            }
        };
        Ok(move |round: Rect| match laid {
            Laid::Row(to, turn) => layout::row(round, to, gap, turn),
            Laid::Ring(center, turned) => layout::ring(round, center, count, gap, turned),
            Laid::Kaleidoscope(center) => layout::kaleidoscope(round, center, count, gap),
            Laid::Mirror(way, apart) => layout::mirrored(round, way, apart),
        })
    }

    pub fn new_swatch(&mut self, args: &Args) -> Said {
        let cloth = match args::string(args, "fabric")? {
            Some(asked) => fabric(asked)?,
            None => Fabric::default(),
        };
        let swatch = Design::swatch(cloth);
        // A host's: a design of its own, beside the rest.
        if let Some(host) = self.host.as_deref() {
            let id = host.create(&swatch)?;
            let mut about = Args::new();
            about.insert("design".into(), json!(id));
            return Ok(said(self.design(&about)?));
        }
        let file = Session::new_file(args)?;
        self.keep(file, swatch)?;
        Ok(said(self.design(args)?))
    }

    pub fn aim_fill(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "aim the rows of")?;
        let angle = args::number(args, "angle")?;
        let rows = match args::string(args, "rows")? {
            None => None,
            Some("straight") => Some(Rows::Straight),
            Some("follow_shape") => Some(Rows::FollowShape),
            Some("arc") => Some(Rows::Laid(RowShape::Arc)),
            Some("peak") => Some(Rows::Laid(RowShape::Peak)),
            Some("wave") => Some(Rows::Laid(RowShape::Wave)),
            Some(other) => {
                return Err(format!(
                    "`rows` is one of: straight, arc, peak, wave, follow_shape. Not `{other}`."
                ));
            }
        };
        let follow = rows == Some(Rows::FollowShape);
        let along = match args::string(args, "along")? {
            None => None,
            Some(d) => {
                let path = Path::from_svg(d).map_err(|e| format!("`along`: {e}"))?;
                let line = (path.subpaths.into_iter().next()).filter(|line| !line.segments.is_empty());
                Some(line.ok_or("`along` has no line in it: an SVG path, as \"M -20 0 Q 0 -10 20 0\"")?)
            }
        };
        let asked = usize::from(angle.is_some()) + usize::from(rows.is_some()) + usize::from(along.is_some());
        if asked != 1 {
            return Err("Say one way for the rows to run: `angle`, `rows` or `along`.".into());
        }
        let why = if follow {
            "None of them is a fill with a stroke for its rows to follow: a loop, or a stroke that bends back the way it came, can't be followed by rows side by side."
        } else {
            "None of them is a fill, or a shape filled with yarn back and forth: only their rows are aimed."
        };
        self.each(args, &ids, why, |design, id| {
            if follow {
                return design.follow_shape(id).then(|| vec![id]);
            }
            let object = design.object_mut(id)?;
            if !object.has_rows() {
                return None;
            }
            // (A line of one's own, or straight again at the angle
            // they had.)
            let led = |fill: &mut FillStitch| match &along {
                Some(line) => {
                    let way = line.end() - line.start;
                    if way.length() > 1e-6 {
                        fill.angle = row_angle(way, 0.1);
                    }
                    fill.guide = Some(Path {
                        subpaths: vec![line.clone()],
                    });
                    fill.turning = false;
                }
                None => fill.guide = None,
            };
            if let Some(Rows::Laid(shape)) = rows {
                object.lay_rows(shape);
            } else if let Some(angle) = angle {
                object.turn_rows(angle);
            } else {
                match &mut object.stitch {
                    Stitch::Fill(fill) => led(fill),
                    Stitch::Couching(yarn) => yarn.aim(led),
                    _ => {}
                }
            }
            Some(vec![id])
        })
    }

    pub fn use_as_motif(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "use as a motif and its shapes")?;
        let made = self.change(args, |design| {
            let made = design.use_as_motif(&ids).ok_or(
                "Name the drawing and the shapes it's used on: one line (or, with no line, the smallest shape is the motif) and one or more shapes that cover cloth. Not lettering, a photo, or what's locked.",
            )?;
            Ok(made.into_iter().map(|(id, _)| id).collect::<Vec<ObjectId>>())
        })?;
        Ok(said(self.rows(args, &made)?))
    }

    pub fn erase(&mut self, args: &Args) -> Said {
        let only = self.chosen(args, "ids", true)?;
        let line = places(args, "along")?
            .ok_or("`along` is needed: where the eraser goes, [[x, y], …] (one place rubs out a dot)")?;
        let size = positive(args, "size")?;
        let eraser = if args::flag(args, "square")? {
            Eraser::square(size)
        } else {
            Eraser::round(size)
        };
        let (left, objects) = self.change(args, |design| {
            let left = design.erase(&line, &eraser, &only).ok_or(
                "Nothing was rubbed out there: the eraser went over no object that can be (not lettering, a photo, nor what's hidden or locked; and a satin column between two sides only where it goes right across it, from one side to the other).",
            )?;
            Ok((left, design.objects.len()))
        })?;
        let mut rows = self.rows(args, &left)?;
        rows["objects_left"] = json!(objects);
        Ok(said(rows))
    }

    pub fn snip(&mut self, args: &Args) -> Said {
        let first = self.chosen(args, "ids", true)?;
        let near = args::point(args, "at")?.ok_or("`at` is needed: where the scissors cut, [x, y]")?;
        let reach = some(args, "reach")?.unwrap_or(SNIP_REACH);
        let (pieces, cut, across) = self.change(args, |design| {
            let snip = design.snip_at(near, reach, &first).ok_or_else(|| {
                format!("There's no outline to cut within {reach} mm of there: an object's own line, or a satin column between two sides, not at its very end (and not lettering's, a photo's, nor what's hidden or locked).")
            })?;
            let (cut, across) = (snip.at, snip.across.map(|across| across.ends));
            let pieces = design.snip(&snip).ok_or("It couldn't be cut there.")?;
            Ok((pieces, cut, across))
        })?;
        let mut rows = self.rows(args, &pieces)?;
        rows["cut_at"] = at(cut);
        if let Some([one, other]) = across {
            rows["cut_across"] = json!([at(one), at(other)]);
        }
        Ok(said(rows))
    }

    pub fn set_after(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        // (None: nothing said of it, left to the plan.)
        let afters = [
            ("trim", Some(After::Trim)),
            ("jump", Some(After::Jump)),
            ("run", Some(After::Run)),
            ("stop", Some(After::Stop)),
            ("planned", None),
        ];
        let after = one_of(args::need_string(args, "after")?, "after", &afters)?;
        let along = places(args, "along")?;
        if along.is_some() && after != Some(After::Run) {
            return Err("`along` is the way the thread is sewn to the next object: only with `after: \"run\"`.".into());
        }
        self.change(args, |design| {
            let object = design
                .object_mut(id)
                .ok_or_else(|| format!("There's no object {}.", id.0))?;
            match after {
                Some(after) => object.set_after(after),
                None => object.plan_after(),
            }
            if let Some(along) = along {
                object.carry_after = Some(Carry::Along(along));
            }
            Ok(())
        })?;
        let name = afters
            .iter()
            .find(|(_, is)| *is == after)
            .map_or("planned", |(name, _)| *name);
        let mut rows = self.rows(args, &[id])?;
        rows["after"] = json!(name);
        Ok(said(rows))
    }

    pub fn measure(&mut self, args: &Args) -> Said {
        let end = |key: &str| args::point(args, key)?.ok_or_else(|| format!("`{key}` is needed: [x, y]"));
        let (mut from, mut to) = (end("from")?, end("to")?);
        let snap = some(args, "snap")?;
        let design = &self.at(args)?.design;
        if let Some(reach) = snap {
            from = design.measure_at(from, reach).unwrap_or(from);
            to = design.measure_at(to, reach).unwrap_or(to);
        }
        let measure = Measure::new(from, to);
        Ok(said(json!({
            "from": at(from),
            "to": at(to),
            "distance": mm(measure.distance()),
            "angle": mm(measure.angle()),
            "width": mm(measure.width()),
            "height": mm(measure.height()),
        })))
    }
}
