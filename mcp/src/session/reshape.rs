//! Shapes made of shapes, outlines put right, and words made shapes:
//! what an agent asks of the engine's own ways with them.

use super::{Said, Session, name_new, positive, said, stitch};
use crate::Host;
use crate::args::{self, Args, mm};
use broidy_engine::geom::{Corner, Distort, Point, Rect};
use broidy_engine::model::{Case, CleanUp, Color, Design, ObjectId, Pathfinder, RunStitch, Stitch};
use broidy_engine::text;
use serde_json::{Value, json};

/// The ways shapes are combined, by what an agent calls each.
pub const COMBINED: [(&str, Combined); 13] = [
    ("unite", Combined::Finder(Pathfinder::Unite)),
    ("minus_front", Combined::Finder(Pathfinder::MinusFront)),
    ("minus_back", Combined::Finder(Pathfinder::MinusBack)),
    ("intersect", Combined::Finder(Pathfinder::Intersect)),
    ("exclude", Combined::Finder(Pathfinder::Exclude)),
    ("divide", Combined::Finder(Pathfinder::Divide)),
    ("trim", Combined::Finder(Pathfinder::Trim)),
    ("merge", Combined::Finder(Pathfinder::Merge)),
    ("crop", Combined::Finder(Pathfinder::Crop)),
    ("outline", Combined::Finder(Pathfinder::Outline)),
    ("division", Combined::Division),
    ("cut_path", Combined::CutPath),
    ("combine", Combined::Combine),
];

/// A way `combine_shapes` makes objects of others: one of the
/// engine's pathfinders, or one of the three the app's Path panel has
/// besides them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combined {
    Finder(Pathfinder),
    /// The shapes behind, cut in pieces by the one in front.
    Division,
    /// Outlines and lines, cut by the outline of the shape in front.
    CutPath,
    /// The objects as one, drawn with the lines of them all.
    Combine,
}

/// The stitches an outline round an object is sewn in.
const ROUND: [&str; 4] = ["run", "border", "satin", "blanket"];

/// How far a smoothing reaches from the line it's asked along, mm,
/// where that isn't said.
const REACH: f64 = 2.0;

/// One of a few things by name, or which there are.
pub(super) fn one_of<T: Copy>(asked: &str, key: &str, of: &[(&str, T)]) -> Result<T, String> {
    let found = of.iter().find(|(name, _)| *name == asked).map(|(_, it)| *it);
    found.ok_or_else(|| {
        let names: Vec<&str> = of.iter().map(|(name, _)| *name).collect();
        format!("`{key}` is one of: {}. Not `{asked}`.", names.join(", "))
    })
}

/// A setting that's so unless it's said not to be.
fn unless(asked: &Args, key: &str) -> Result<bool, String> {
    match asked.get(key) {
        None | Some(Value::Null) => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| format!("`{key}` is true or false")),
    }
}

/// A list of places: `[[x, y], …]`.
pub(super) fn places(args: &Args, key: &str) -> Result<Option<Vec<Point>>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(list)) if !list.is_empty() => list
            .iter()
            .map(|place| args::point_of(place, key))
            .collect::<Result<Vec<Point>, String>>()
            .map_err(|_| format!("`{key}` is a list of places: [[x, y], [x, y]]"))
            .map(Some),
        Some(_) => Err(format!("`{key}` is a list of places: [[x, y], [x, y]]")),
    }
}

/// A corner asked of `round_corners`: by its number along each outline,
/// or by a place, the corner nearest it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CornerAsked {
    Number(usize),
    Near(Point),
}

/// The corners `round_corners` is asked to take off alone: none, where
/// it isn't said, and every corner is.
fn corners_asked(args: &Args) -> Result<Vec<CornerAsked>, String> {
    let wrong = "`corners` is a list of the corners to take off: each a place, [x, y] (the corner nearest it), or a whole number (each object's corner of that number along its outline, from 0)";
    match args.get("corners") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => (list.iter())
            .map(|one| match one {
                Value::Number(n) => n
                    .as_u64()
                    .map(|n| CornerAsked::Number(n as usize))
                    .ok_or(wrong.to_string()),
                _ => args::point_of(one, "corners")
                    .map(CornerAsked::Near)
                    .map_err(|_| wrong.to_string()),
            })
            .collect(),
        Some(_) => Err(wrong.into()),
    }
}

/// Where the corners asked for are, of each of `ids` that has corners
/// to take off: a number, each one's corner of that number, where it
/// has one; a place, the corner of all of theirs nearest it.
fn corners_found(
    design: &Design,
    ids: &[ObjectId],
    kind: Corner,
    asked: &[CornerAsked],
) -> Result<Vec<(ObjectId, Vec<Point>)>, String> {
    let mut theirs: Vec<(ObjectId, Vec<Point>, Vec<Point>)> = (ids.iter())
        .filter(|id| design.corner_reach(&[**id], kind).is_some())
        .filter_map(|id| Some((*id, design.object(*id)?.path.corner_points(), Vec::new())))
        .collect();
    for one in asked {
        match *one {
            CornerAsked::Number(n) => {
                let most = theirs.iter().map(|(_, points, _)| points.len()).max().unwrap_or(0);
                if n >= most {
                    return Err(format!(
                        "None of them has a corner {n}: they're counted from 0 along each outline, from its start, and the most any of them has is {most}."
                    ));
                }
                for (_, points, at) in &mut theirs {
                    at.extend(points.get(n));
                }
            }
            CornerAsked::Near(p) => {
                let nearest = (theirs.iter().enumerate())
                    .flat_map(|(which, (_, points, _))| points.iter().map(move |corner| (which, *corner)))
                    .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)));
                if let Some((which, corner)) = nearest {
                    theirs[which].2.push(corner);
                }
            }
        }
    }
    Ok((theirs.into_iter())
        .filter(|(_, _, at)| !at.is_empty())
        .map(|(id, _, at)| (id, at))
        .collect())
}

/// A way of pulling outlines out of shape, as it's asked for.
fn distortion(asked: &Value) -> Result<Distort, String> {
    let wrong = "`how` is a kind and its settings: {\"kind\": \"twist\", \"angle\": 45}";
    let how = asked.as_object().ok_or(wrong)?;
    let kind = how.get("kind").and_then(Value::as_str).ok_or(wrong)?;
    let settings: &[&str] = match kind {
        "free" => &["corners"],
        "pucker_bloat" => &["amount"],
        "roughen" => &["size", "detail", "smooth", "seed"],
        "tweak" => &["across", "down", "anchors", "handles_in", "handles_out", "seed"],
        "twist" => &["angle"],
        "zigzag" => &["size", "ridges", "smooth"],
        _ => {
            return Err(format!(
                "`{kind}` isn't a way to distort. There are: free, pucker_bloat, roughen, tweak, twist, zigzag."
            ));
        }
    };
    if let Some(unknown) = how
        .keys()
        .find(|key| *key != "kind" && !settings.contains(&key.as_str()))
    {
        return Err(format!(
            "{kind} has no setting `{unknown}`. Its settings: {}.",
            settings.join(", ")
        ));
    }
    let seed = how.get("seed").and_then(Value::as_u64).unwrap_or(1);
    Ok(match kind {
        "free" => {
            let corners = places(how, "corners")?.filter(|corners| corners.len() == 4);
            let corners = corners
                .ok_or("free's `corners` are four places: where the box's top left, top right, bottom right and bottom left go")?;
            Distort::Free {
                corners: [corners[0], corners[1], corners[2], corners[3]],
            }
        }
        "pucker_bloat" => {
            let amount = args::need_number(how, "amount")?;
            if !(-2.0..=2.0).contains(&amount) {
                return Err("pucker_bloat's `amount` is from -2 (drawn in) to 2 (blown out)".into());
            }
            Distort::PuckerBloat { amount }
        }
        "roughen" => Distort::Roughen {
            size: positive(how, "size")?,
            detail: args::number(how, "detail")?.unwrap_or(10.0),
            smooth: args::flag(how, "smooth")?,
            seed,
        },
        "tweak" => Distort::Tweak {
            across: args::number(how, "across")?.unwrap_or(0.0),
            down: args::number(how, "down")?.unwrap_or(0.0),
            anchors: unless(how, "anchors")?,
            handles_in: unless(how, "handles_in")?,
            handles_out: unless(how, "handles_out")?,
            seed,
        },
        "twist" => Distort::Twist {
            angle: args::need_number(how, "angle")?,
        },
        _ => Distort::ZigZag {
            size: positive(how, "size")?,
            ridges: match how.get("ridges") {
                None | Some(Value::Null) => 4,
                Some(ridges) => ridges
                    .as_u64()
                    .filter(|n| (1..=100).contains(n))
                    .ok_or("zigzag's `ridges` is a whole number from 1 to 100")?
                    as usize,
            },
            smooth: args::flag(how, "smooth")?,
        },
    })
}

impl Session {
    /// The objects a call names, which have to be some.
    pub(super) fn named(&mut self, args: &Args, to: &str) -> Result<Vec<ObjectId>, String> {
        let ids = self.chosen(args, "ids", true)?;
        if ids.is_empty() {
            return Err(format!("Say which objects to {to}: `ids`, `group` or `layer`"));
        }
        Ok(ids)
    }

    /// Does `one` thing to each of the objects named, as one change:
    /// what was made of those it could be done to, each in a line, and
    /// which were left as they were. With none it could be done to,
    /// `why` says so and nothing is changed.
    pub(super) fn each(
        &mut self,
        args: &Args,
        ids: &[ObjectId],
        why: &str,
        mut one: impl FnMut(&mut Design, ObjectId) -> Option<Vec<ObjectId>>,
    ) -> Said {
        self.each_hosted(args, ids, why, |design, _, id| one(design, id))
    }

    /// As [`Session::each`], `one` given the host as well, where there's
    /// one: to ask it what a new object is called.
    fn each_hosted(
        &mut self,
        args: &Args,
        ids: &[ObjectId],
        why: &str,
        mut one: impl FnMut(&mut Design, Option<&dyn Host>, ObjectId) -> Option<Vec<ObjectId>>,
    ) -> Said {
        let (made, left) = self.change_hosted(args, |design, host| {
            let (mut made, mut left) = (Vec::new(), Vec::new());
            for &id in ids {
                match one(design, host, id) {
                    Some(of) => made.extend(of),
                    None => left.push(id.0),
                }
            }
            if made.is_empty() && !left.is_empty() {
                return Err(why.to_string());
            }
            Ok((made, left))
        })?;
        let mut rows = self.rows(args, &made)?;
        if !left.is_empty() {
            rows["left_as_they_were"] = json!(left);
        }
        Ok(said(rows))
    }

    pub fn combine_shapes(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "combine")?;
        let asked = args::need_string(args, "how")?;
        let how = one_of(asked, "how", &COMBINED)?;
        let made = self.change(args, |design| {
            // So many shapes among those named, or it's said why not.
            let shapes = |least: usize| {
                let shapes = design.shapes_of(&ids).len();
                if shapes >= least {
                    return Ok(());
                }
                Err(format!(
                    "{asked} is made of {least} or more shapes, and {shapes} of those named are: a shape is a fill of any kind, a satin column or an appliqué that's neither hidden nor locked. Not lettering (text_to_shapes makes it shapes), a photo, or what's sewn along a line."
                ))
            };
            match how {
                Combined::Finder(how) => {
                    shapes(how.least())?;
                    design
                        .pathfinder(&ids, how)
                        .ok_or_else(|| "Nothing would be left of them: nothing was changed.".to_string())
                }
                Combined::Division => {
                    shapes(2)?;
                    design.cut_by_front(&ids).ok_or_else(|| {
                        "The shape in front lies partly over none of the others: nothing was cut.".to_string()
                    })
                }
                Combined::CutPath => {
                    if design.cut_with(&ids).is_none() {
                        return Err("cut_path is made of a shape, to cut with, and something else for its outline to cut: other shapes, or what's sewn along lines. Not lettering, a photo, nor what's hidden or locked.".to_string());
                    }
                    design.cut_outlines(&ids).ok_or_else(|| {
                        "The outline of the shape in front crosses none of the others: nothing was cut.".to_string()
                    })
                }
                Combined::Combine => {
                    let objects = design.combinable(&ids).len();
                    design.combine(&ids).map(|one| vec![one]).ok_or_else(|| {
                        format!(
                            "combine is made of 2 or more objects, and {objects} of those named can be: not lettering, a photo, a satin between its two sides, nor what's hidden or locked."
                        )
                    })
                }
            }
        })?;
        Ok(said(self.rows(args, &made)?))
    }

    pub fn cut_objects(&mut self, args: &Args) -> Said {
        let only = self.chosen(args, "ids", true)?;
        let line = places(args, "along")?
            .filter(|line| line.len() >= 2)
            .ok_or("`along` is needed: where the knife goes, [[x, y], [x, y], …], two places or more")?;
        let pieces = self.change(args, |design| {
            design.cut(&line, &only).ok_or_else(|| {
                "The knife cut nothing there: it has to go right across a shape, or cross a line (not lettering, a photo, nor what's hidden or locked).".to_string()
            })
        })?;
        Ok(said(self.rows(args, &pieces)?))
    }

    pub fn build_shape(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "build a shape of")?;
        let line = places(args, "along")?.ok_or(
            "`along` is needed: the places gone over, [[x, y], …]: every part with one of them in it is taken (one place takes one part)",
        )?;
        let take_away = args::flag(args, "take_away")?;
        let built = self.change(args, |design| {
            design.build(&ids, &line, take_away).ok_or_else(|| {
                "None of those places is in a part of the shapes named: a shape is a fill of any kind, a satin column or an appliqué that's neither hidden nor locked.".to_string()
            })
        })?;
        let mut rows = self.rows(args, &built.left)?;
        rows["left"] = rows["objects"].take();
        let made: Vec<_> = built.shape.into_iter().collect();
        rows["objects"] = self.rows(args, &made)?["objects"].take();
        Ok(said(rows))
    }

    pub fn add_border(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "sew a border round")?;
        let why =
            "None of them has an outline to sew a border round: an object that's hidden, or that covers no cloth.";
        // (A new one is named as a new object of its stitch is; one it
        // had already keeps its name.)
        self.each_hosted(args, &ids, why, |design, host, id| {
            let had = design.objects.len();
            let border = design.add_border(id)?;
            if design.objects.len() > had {
                name_new(host, design, border);
            }
            Some(vec![border])
        })
    }

    pub fn add_outline(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "sew an outline round")?;
        let sewn = match args.get("stitch") {
            None | Some(Value::Null) => Stitch::Run(RunStitch::default()),
            // (A line's stitch: no tartan's sett to be in its thread.)
            Some(asked) => stitch(None, asked, Color::BLACK)?,
        };
        if !ROUND.contains(&sewn.kind()) {
            return Err(format!(
                "An outline is sewn along a line: as {}. Not as {}.",
                ROUND.join(", "),
                sewn.kind()
            ));
        }
        let why = "None of them has an outline to sew round: an object that's hidden, or that covers no cloth.";
        // (Named as a border is.)
        self.each_hosted(args, &ids, why, |design, host, id| {
            let had = design.objects.len();
            let outline = design.add_outline(id, sewn.clone())?;
            if design.objects.len() > had {
                name_new(host, design, outline);
            }
            Some(vec![outline])
        })
    }

    pub fn offset_objects(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "make a bigger or smaller copy of")?;
        let by = args::need_number(args, "by")?;
        if by == 0.0 || !by.is_finite() {
            return Err("`by` is how much bigger all round, mm (smaller, when it's less than none): not none.".into());
        }
        let why = "None of them can be copied bigger or smaller: lettering and photos can't, and nothing is left of a shape made smaller than it is.";
        self.each(args, &ids, why, |design, id| {
            design.offset_path(id, by).map(|copy| vec![copy])
        })
    }

    pub fn round_corners(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "take the corners off")?;
        let radius = positive(args, "radius")?;
        let kinds = [
            ("round", Corner::Round),
            ("inverted", Corner::Inverted),
            ("chamfer", Corner::Chamfer),
        ];
        let kind = match args::string(args, "kind")? {
            Some(asked) => one_of(asked, "kind", &kinds)?,
            None => Corner::Round,
        };
        let asked = corners_asked(args)?;
        let changed = self.change(args, |design| {
            let changed = match asked.is_empty() {
                true => design.round_corners(&ids, radius, kind),
                false => {
                    let mut changed = Vec::new();
                    for (id, at) in corners_found(design, &ids, kind, &asked)? {
                        changed.extend(design.round_corners_at(&[id], radius, kind, &at));
                    }
                    changed
                }
            };
            if changed.is_empty() {
                return Err("None of them has a corner to take off. (Lettering and photos keep their outlines, and so does what's hidden or locked.)".to_string());
            }
            Ok(changed)
        })?;
        Ok(said(self.rows(args, &changed)?))
    }

    pub fn clean_up(&mut self, args: &Args) -> Said {
        let only = self.chosen(args, "ids", true)?;
        // (None asked for: the usual. Nothing: that part isn't done.)
        let part = |key: &str, usual: f64| -> Result<Option<f64>, String> {
            match args::number(args, key)? {
                None => Ok(Some(usual)),
                Some(none) if none <= 0.0 => Ok(None),
                Some(asked) => Ok(Some(asked)),
            }
        };
        let usual = CleanUp::default();
        let what = CleanUp {
            stray: unless(args, "stray")?,
            specks: part("specks", usual.specks.unwrap_or(1.0))?,
            points: part("points", usual.points.unwrap_or(0.05))?,
        };
        let (cleaned, left) = self.change(args, |design| {
            let cleaned = design.clean_up(&what, &only);
            Ok((cleaned, design.objects.len()))
        })?;
        Ok(said(json!({
            "stray_points": cleaned.stray,
            "specks": cleaned.specks,
            "points_fewer": cleaned.points,
            "objects_left": left,
        })))
    }

    pub fn smooth_objects(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "smooth")?;
        let tolerance = match args::number(args, "tolerance")? {
            Some(asked) if asked <= 0.0 => return Err("`tolerance` is more than nothing".into()),
            asked => asked,
        };
        let along = places(args, "along")?;
        let reach = match args::number(args, "reach")? {
            Some(asked) if asked <= 0.0 => return Err("`reach` is more than nothing".into()),
            asked => asked.unwrap_or(REACH),
        };
        let changed = self.change(args, |design| {
            // With no line to go along, all of each: from the middle of
            // them, as far as their furthest corner.
            let (line, reach) = match &along {
                Some(line) => (line.clone(), reach),
                None => {
                    let round = (ids.iter().filter_map(|id| design.object(*id)))
                        .fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
                    (vec![round.center()], round.min.distance(round.max))
                }
            };
            let changed = design.smooth(&line, reach, &ids, tolerance);
            if changed.is_empty() {
                return Err("Nothing of them was smoothed: there's nothing to smooth away there, or they're lettering, photos, stitches put in by hand, hidden or locked.".to_string());
            }
            Ok(changed)
        })?;
        Ok(said(self.rows(args, &changed)?))
    }

    pub fn join_objects(&mut self, args: &Args) -> Said {
        let a = args::id(args, "a")?;
        let b = match args.get("b") {
            None | Some(Value::Null) => a,
            Some(_) => args::id(args, "b")?,
        };
        let joined = self.change(args, |design| {
            for id in [a, b] {
                if design.object(id).is_none() {
                    return Err(format!("There's no object {}.", id.0));
                }
            }
            design.join(a, b).ok_or_else(|| {
                "There aren't the open lines to join: each has to have a line that isn't closed (and be neither lettering, a photo, hidden nor locked).".to_string()
            })
        })?;
        Ok(said(self.rows(args, &[joined])?))
    }

    pub fn break_apart(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "break apart")?;
        match args::need_string(args, "into")? {
            "pieces" => {
                let why = "None of them is drawn as several separate things: each is all one piece (or lettering, a photo, a satin between its two sides).";
                self.each(args, &ids, why, |design, id| design.release(id))
            }
            "lines" => {
                let why = "None of them is drawn with more than one line: each is all one line (or lettering, a photo, a satin between its two sides).";
                self.each(args, &ids, why, |design, id| design.break_lines(id))
            }
            "columns" => {
                let why = "None of them has strokes to find: a fill, a satin shape or lettering, neither hidden nor locked (a satin along its line or between its two sides is one column already).";
                self.each(args, &ids, why, |design, id| design.break_into_columns(id))
            }
            "steps" => {
                let why = "None of them is an appliqué: only an appliqué is sewn in steps.";
                self.each(args, &ids, why, |design, id| design.break_apart(id))
            }
            other => Err(format!(
                "`into` is one of: pieces (each separate piece an object), lines (each line it's drawn with an object), columns (each stroke a satin column), steps (an appliqué's three steps). Not `{other}`."
            )),
        }
    }

    pub fn distort_objects(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "distort")?;
        let how = distortion(args.get("how").unwrap_or(&Value::Null))?;
        let together = args::flag(args, "together")?;
        let changed = self.change(args, |design| {
            let changed = design.distort(&ids, &how, together);
            if changed.is_empty() {
                return Err("None of them was changed: lettering and photos keep their outlines, and so does what's hidden or locked.".to_string());
            }
            Ok(changed)
        })?;
        Ok(said(self.rows(args, &changed)?))
    }

    pub fn narrow_to_satin(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "narrow")?;
        let why =
            "None of them is a shape that's anywhere too wide for satin (wider than 12 mm), with strokes to find.";
        self.each(args, &ids, why, |design, id| {
            design.narrow_to_satin(id).then(|| vec![id])
        })
    }

    pub fn outline_stroke(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "make shapes of")?;
        let width = match args::number(args, "width")? {
            Some(asked) if asked <= 0.0 => return Err("`width` is more than nothing".into()),
            asked => asked,
        };
        let why = "None of them is sewn along a line: each is a shape already.";
        self.each(args, &ids, why, |design, id| {
            design.outline_stroke(id, width).then(|| vec![id])
        })
    }

    pub fn text_to_shapes(&mut self, args: &Args) -> Said {
        let ids = self.named(args, "make shapes of")?;
        let (back, letters) = (args::flag(args, "back")?, args::flag(args, "letters")?);
        if back && letters {
            return Err("`back` makes lettering again and `letters` takes it apart: it's one or the other".into());
        }
        if !back && !letters {
            let why = "None of them is lettering: there are no words to make shapes of.";
            return self.each(args, &ids, why, |design, id| {
                design.object_mut(id)?.create_outlines().then(|| vec![id])
            });
        }
        let fonts = self.library().fonts.clone();
        if letters {
            // A letter an object, told apart by the font: in the fonts
            // there are.
            let why = "None of them is lettering in a font there is here: there are no letters to tell apart.";
            return self.each(args, &ids, why, |design, id| {
                (text::letters_apart(design, id, &fonts).ok()).filter(|made| !made.is_empty())
            });
        }
        // Words again: set anew in the fonts there are.
        let why = "None of them is lettering that was made shapes, in a font there is here: there are no words kept to set again.";
        self.each(args, &ids, why, |design, id| {
            let object = design.object_mut(id)?;
            matches!(text::restore(object, &fonts), Ok(true)).then(|| vec![id])
        })
    }

    pub fn adjust_text(&mut self, args: &Args) -> Said {
        let id = args::id(args, "id")?;
        let cases = [
            ("upper", Case::Upper),
            ("lower", Case::Lower),
            ("title", Case::Title),
            ("sentence", Case::Sentence),
        ];
        let case = match args::string(args, "case")? {
            Some(asked) => Some(one_of(asked, "case", &cases)?),
            None => None,
        };
        let wrong = "`kerning` is the room before single characters: [{\"at\": 3, \"by\": -0.4}], `at` counted from 0 and `by` in mm (0 takes it away)";
        let mut kerning = Vec::new();
        match args.get("kerning") {
            None | Some(Value::Null) => {}
            Some(Value::Array(list)) => {
                for kern in list {
                    let at = kern.get("at").and_then(Value::as_u64).ok_or(wrong)?;
                    let by = kern.get("by").and_then(Value::as_f64).ok_or(wrong)?;
                    kerning.push((at as usize, by));
                }
            }
            Some(_) => return Err(wrong.into()),
        }
        if case.is_none() && kerning.is_empty() {
            return Err("Say what of the words to change: `case`, `kerning` or both.".into());
        }
        let fonts = self.library().fonts.clone();
        let kept = self.change(args, |design| {
            let object = design
                .object_mut(id)
                .ok_or_else(|| format!("There's no object {}.", id.0))?;
            let Some(lettering) = &mut object.lettering else {
                return Err("It isn't lettering: it has no words to change.".into());
            };
            if let Some(case) = case {
                lettering.set_case(case);
            }
            let letters = lettering.text.chars().count();
            for &(at, by) in &kerning {
                if at >= letters {
                    return Err(format!(
                        "There's no character {at}: the words have {letters}, counted from 0."
                    ));
                }
                lettering.set_kern(at, by);
            }
            let kept: Vec<Value> = (lettering.kerning.iter())
                .map(|kern| json!({"at": kern.at, "by": mm(kern.by)}))
                .collect();
            text::reset(object, &fonts).map_err(|e| e.to_string())?;
            Ok(kept)
        })?;
        let mut rows = self.rows(args, &[id])?;
        rows["kerning"] = json!(kept);
        Ok(said(rows))
    }
}
