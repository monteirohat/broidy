//! Outlines put right: corners taken off, lines smoothed, joined and
//! pulled out of shape, and a design cleared of what it doesn't need.
//!
//! Lettering and photos are left as they are (their outlines are their
//! font's and their picture's), and so is what's hidden or locked.

use super::design::{Design, Object, ObjectId};
use super::stitch::{SatinColumn, Stitch};
use crate::geom::{
    Corner, CornerAt, Distort, FLATTEN_TOLERANCE, Fit, Nodes, Path, Point, Rect, Regular, Segment, Subpath,
    distance_to_segment, polyline,
};

/// What regular polygons and stars are made again with (see
/// [`Design::reshape_regular`]): whatever isn't given stays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RegularTo {
    /// How many sides a polygon has.
    pub sides: Option<usize>,
    /// How many points a star has.
    pub points: Option<usize>,
    /// How far out a star's notches are, as a share of how far out its
    /// points are.
    pub inner: Option<f64>,
    /// Each made a star (true) or a polygon (false), whichever it was:
    /// a polygon's corners a star's points, with its notches half way
    /// out unless `inner` says, and a star's points a polygon's corners,
    /// as many of either unless `points` or `sides` says. None: each
    /// stays what it is.
    pub star: Option<bool>,
}

/// How far out the notches of a star made of a polygon are, as a share
/// of how far out its points are: as the Star tool draws one.
pub const USUAL_STAR_INNER: f64 = 0.5;

/// What a design is cleared of (see [`Design::clean_up`]). Millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CleanUp {
    /// Points on their own: an object with no line to it, or a line of
    /// an object that's no more than a point.
    pub stray: bool,
    /// Objects smaller than this both ways: too small to sew as more
    /// than a knot.
    pub specks: Option<f64>,
    /// Points an outline doesn't need: it's drawn again in as few
    /// curves as keep this near where it ran.
    pub points: Option<f64>,
}

impl Default for CleanUp {
    fn default() -> CleanUp {
        CleanUp {
            stray: true,
            specks: Some(1.0),
            points: Some(0.05),
        }
    }
}

/// What a design was cleared of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    pub stray: usize,
    pub specks: usize,
    /// How many points fewer its outlines have.
    pub points: usize,
}

impl Cleaned {
    pub fn is_empty(&self) -> bool {
        *self == Cleaned::default()
    }
}

/// A line shorter than this, mm, is a point.
const NO_LENGTH: f64 = 1e-6;
/// An outline's corners are kept where it turns by this much, degrees.
const CORNER: f64 = 40.0;
/// How near a smoothed line keeps to where it ran, mm, until it's said.
const SMOOTH: f64 = 0.3;
/// A line of more straight pieces than this was drawn by hand: its
/// nodes are fitted to it (see [`Object::nodes`]).
const BY_HAND: usize = 16;

fn long(line: &Subpath) -> f64 {
    polyline::length(&line.flatten(FLATTEN_TOLERANCE))
}

fn points(path: &Path) -> usize {
    path.subpaths.iter().map(|s| s.segments.len()).sum()
}

impl Object {
    /// Whether the object's outline is one to redraw: not lettering's,
    /// nor a photo's frame.
    fn redrawn(&self) -> bool {
        self.lettering.is_none() && !matches!(self.stitch, Stitch::Photo(_))
    }

    /// How many of the lines it's drawn with have points to reshape
    /// them by: the outline of a shape or the line of a line (its
    /// first; a shape's holes stay as they are), and both sides of a
    /// satin column sewn between two (a rung across them has none).
    /// None for lettering or a photo's frame: those have no line of
    /// points to move.
    pub fn node_lines(&self) -> usize {
        let columned = matches!(&self.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails);
        match (self.redrawn(), columned) {
            (false, _) => 0,
            (true, true) => self.path.subpaths.len().min(2),
            (true, false) => self.path.subpaths.len().min(1),
        }
    }

    /// The points its outline goes through, to reshape it by (its first
    /// line: see [`Object::nodes_of`]).
    pub fn nodes(&self) -> Option<Nodes> {
        self.nodes_of(0)
    }

    /// The points one of its lines goes through, to reshape it by
    /// (`line`: which, of those [`Object::node_lines`] counts). A line
    /// drawn by hand is as few points as go through it, without the
    /// hand's tremor: what a pen would have placed it by. None, of a
    /// line that has none to move.
    pub fn nodes_of(&self, line: usize) -> Option<Nodes> {
        if line >= self.node_lines() {
            return None;
        }
        let drawn_with = self.path.subpaths.get(line)?;
        // (A manual stitch's points are its needle points: each is kept.)
        let drawn = drawn_with.segments.len() > BY_HAND
            && drawn_with
                .segments
                .iter()
                .all(|segment| matches!(segment, Segment::Line(_)))
            && !matches!(self.stitch, Stitch::Manual);
        if !drawn {
            return Nodes::of(drawn_with);
        }
        let mut points: Vec<Point> = std::iter::once(drawn_with.start)
            .chain(drawn_with.segments.iter().map(Segment::end))
            .collect();
        if drawn_with.closed && points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-6 {
            points.pop();
        }
        Nodes::of(&Fit::DRAWN.line(&points, drawn_with.closed)?)
    }

    /// The outline reshaped to go through `nodes` (its first line, as
    /// [`Object::nodes`] gives it). False, where those are the nodes it
    /// goes through already, or there's no outline to reshape.
    pub fn set_nodes(&mut self, nodes: &Nodes) -> bool {
        self.set_nodes_of(0, nodes)
    }

    /// One of its lines reshaped to go through `nodes` (as
    /// [`Object::nodes_of`] gives them). False, where those are the
    /// nodes it goes through already, or it has no such line to reshape.
    pub fn set_nodes_of(&mut self, line: usize, nodes: &Nodes) -> bool {
        if line >= self.node_lines() {
            return false;
        }
        let through = nodes.subpath();
        match self.path.subpaths.get_mut(line) {
            // (Whether a node's said to be a corner is nothing to the outline.)
            Some(drawn_with) if Nodes::of(drawn_with).map(|there| there.subpath()).as_ref() != Some(&through) => {
                *drawn_with = through;
                true
            }
            _ => false,
        }
    }
}

impl Design {
    /// The objects among `only` (or all, with none said) whose outlines
    /// can be redrawn.
    fn redrawable(&self, only: &[ObjectId]) -> Vec<ObjectId> {
        (self.objects.iter())
            .filter(|o| only.is_empty() || only.contains(&o.id))
            .filter(|o| self.is_sewn(o) && !self.is_locked(o) && o.redrawn())
            .map(|o| o.id)
            .collect()
    }

    /// Redraws each of `ids`' outlines by `draw`, and says which changed.
    fn redraw(&mut self, ids: &[ObjectId], draw: impl Fn(&Object) -> Option<Path>) -> Vec<ObjectId> {
        let mut changed = Vec::new();
        for id in self.redrawable(ids) {
            let Some(object) = self.object_mut(id) else { continue };
            if let Some(path) = draw(object).filter(|path| *path != object.path && !path.is_empty()) {
                object.path = path;
                changed.push(id);
            }
        }
        changed
    }

    /// Takes the corners off the outlines of `ids` (see
    /// [`Subpath::cornered`]): every corner of every one. Which of them
    /// changed.
    pub fn round_corners(&mut self, ids: &[ObjectId], radius: f64, kind: Corner) -> Vec<ObjectId> {
        self.round_corners_at(ids, radius, kind, &[])
    }

    /// Takes the corners at `at` off the outlines of `ids` (see
    /// [`Path::cornered_at`]), and none of their others: of each, those
    /// it has at any of them. None said: every corner of every one, as
    /// [`Design::round_corners`]. Which of them changed.
    pub fn round_corners_at(&mut self, ids: &[ObjectId], radius: f64, kind: Corner, at: &[Point]) -> Vec<ObjectId> {
        if ids.is_empty() {
            return Vec::new();
        }
        self.redraw(ids, |object| Some(object.path.cornered_at(radius, kind, at)))
    }

    /// Rounds every corner of the outlines of `ids` to `radius`, mm, as
    /// it's done by hand (see [`Path::rounded_to`]): the ones rounded
    /// already too, more or less than they were, and with none, sharp
    /// again. Which of them changed.
    pub fn round_by_hand(&mut self, ids: &[ObjectId], radius: f64) -> Vec<ObjectId> {
        if ids.is_empty() {
            return Vec::new();
        }
        self.redraw(ids, |object| Some(object.path.rounded_to(radius)))
    }

    /// Rounds the one corner of the outline of `id` at `at` to
    /// `radius`, mm, as it's done by hand (see [`Path::rounded_one`]):
    /// its other corners as they are, each as round as it was. Whether
    /// it changed: not where it has no corner there, nor of lettering,
    /// a photo, what's hidden or locked.
    pub fn round_one_by_hand(&mut self, id: ObjectId, at: Point, radius: f64) -> bool {
        !(self.redraw(&[id], |object| Some(object.path.rounded_one(at, radius)))).is_empty()
    }

    /// The regular polygons and stars among `ids`, each as its outline
    /// is found to be (see [`Path::regular`]): none of lettering,
    /// photos, what's hidden or locked.
    pub fn regulars(&self, ids: &[ObjectId]) -> Vec<(ObjectId, Regular)> {
        if ids.is_empty() {
            return Vec::new();
        }
        (self.redrawable(ids).into_iter())
            .filter_map(|id| Some((id, self.object(id)?.path.regular()?)))
            .collect()
    }

    /// Makes the regular polygons and stars among `ids` again as `to`
    /// has them: the polygons with so many sides, the stars with so
    /// many points and their notches so far out, each about its own
    /// middle, as large, turned the same way and its corners as round;
    /// and, where it says, each made a star or a polygon, whichever it
    /// was (see [`RegularTo::star`]). What isn't one stays as it is.
    /// Which of them changed.
    pub fn reshape_regular(&mut self, ids: &[ObjectId], to: RegularTo) -> Vec<ObjectId> {
        if ids.is_empty() {
            return Vec::new();
        }
        self.redraw(ids, |object| {
            let known = object.path.regular()?;
            let made = match to.star.unwrap_or(known.inner.is_some()) {
                false => {
                    let cornered = known.polygon();
                    to.sides.map_or(cornered, |sides| cornered.with_count(sides))
                }
                true => {
                    let starred = known.starred(USUAL_STAR_INNER);
                    let pointed = to.points.map_or(starred, |points| starred.with_count(points));
                    to.inner.map_or(pointed, |share| pointed.with_inner_share(share))
                }
            };
            // (As it is already, to within what a figure is kept to: no
            // change, the outline not made again for nothing.)
            let share = |regular: Regular| regular.inner_share().unwrap_or(0.0);
            let same = made.count == known.count
                && made.inner.is_some() == known.inner.is_some()
                && (share(made) - share(known)).abs() <= 1e-6;
            (!same).then(|| made.path())
        })
    }

    /// The corners of the outlines of `ids` that are rounded by hand,
    /// sharp and rounded (see [`CornerAt`]), each with whose it is:
    /// none of lettering, photos, what's hidden or locked, nor of an
    /// outline of more than `most` points, which is no shape to round.
    pub fn corners_at(&self, ids: &[ObjectId], most: usize) -> Vec<(ObjectId, CornerAt)> {
        if ids.is_empty() {
            return Vec::new();
        }
        (self.redrawable(ids).into_iter())
            .filter_map(|id| self.object(id))
            .filter(|object| {
                object
                    .path
                    .subpaths
                    .iter()
                    .map(|line| line.segments.len())
                    .sum::<usize>()
                    <= most
            })
            .flat_map(|object| {
                object
                    .path
                    .corners_at()
                    .into_iter()
                    .map(move |corner| (object.id, corner))
            })
            .collect()
    }

    /// The largest radius, mm, worth asking of [`Design::round_corners`]
    /// for `ids`: as far as any corner of theirs can be taken off, and
    /// no further than half the longer side of the box round its
    /// object (a slight bend between long lines could be rounded far
    /// past the object itself). None, where none of them has a corner
    /// to take off: lettering, photos, what's hidden or locked, and
    /// outlines that run smoothly all the way.
    pub fn corner_reach(&self, ids: &[ObjectId], kind: Corner) -> Option<f64> {
        self.corner_reach_at(ids, kind, &[])
    }

    /// The largest radius, mm, worth asking of
    /// [`Design::round_corners_at`] for the corners at `at` of `ids`'
    /// outlines (see [`Path::corner_reach_at`]): no further than the
    /// longer side of the box round its object (a corner taken off
    /// alone may have the whole of its two sides). None said: of every
    /// corner, as [`Design::corner_reach`]. None, where none of them
    /// has a corner at any of them to take off.
    pub fn corner_reach_at(&self, ids: &[ObjectId], kind: Corner, at: &[Point]) -> Option<f64> {
        if ids.is_empty() {
            return None;
        }
        let share = if at.is_empty() { 2.0 } else { 1.0 };
        (self.redrawable(ids).iter())
            .filter_map(|&id| self.object(id))
            .filter_map(|object| {
                let within = object.bounds();
                let most = within.width().max(within.height()) / share;
                object.path.corner_reach_at(kind, at).map(|reach| reach.min(most))
            })
            .filter(|reach| *reach > 0.0)
            .max_by(f64::total_cmp)
    }

    /// Pulls the outlines of `ids` out of shape (see [`Distort`]).
    /// `together`: as one drawing, in the box round them all, and not
    /// each in its own. Which of them changed.
    pub fn distort(&mut self, ids: &[ObjectId], how: &Distort, together: bool) -> Vec<ObjectId> {
        if ids.is_empty() {
            return Vec::new();
        }
        let frame = together.then(|| {
            (self.redrawable(ids).iter())
                .filter_map(|&id| self.object(id))
                .fold(Rect::EMPTY, |all, object| all.union(object.bounds()))
        });
        self.redraw(ids, |object| Some(object.path.distorted(how, frame)))
    }

    /// Smooths the outlines a smoothing tool is drawn along: wherever
    /// one of them (among `only`, or any, with none said) passes within
    /// `reach` of `line`, that stretch of it is drawn again in as few
    /// curves as keep within `tolerance` of it (None: 0.3 mm), its
    /// corners smoothed away (see [`Subpath::smoothed`]). Stitches put
    /// in by hand are left where they are. Which objects changed.
    pub fn smooth(&mut self, line: &[Point], reach: f64, only: &[ObjectId], tolerance: Option<f64>) -> Vec<ObjectId> {
        let line: Vec<Point> = line.iter().copied().filter(|p| p.is_finite()).collect();
        let Some(&first) = line.first() else {
            return Vec::new();
        };
        let fit = Fit {
            tolerance: tolerance.unwrap_or(SMOOTH).max(0.01),
            corner: None,
        };
        let within = Rect::of(&line).inflated(reach);
        let touched = |p: Point| {
            within.contains(p)
                && (first.distance(p) <= reach
                    || line.windows(2).any(|w| distance_to_segment(p, w[0], w[1]).0 <= reach))
        };
        let ids = self.redrawable(only);
        self.redraw(&ids, |object| {
            if object.stitch == Stitch::Manual || !within.intersects(&object.bounds()) {
                return None;
            }
            let mut any = false;
            let subpaths = (object.path.subpaths.iter())
                .map(|subpath| match subpath.smoothed(touched, &fit) {
                    Some(smooth) => {
                        any = true;
                        smooth
                    }
                    None => subpath.clone(),
                })
                .collect();
            any.then_some(Path { subpaths })
        })
    }

    /// Joins two lines by their nearest ends (see [`Subpath::joined`]):
    /// the open line of `a` and the open line of `b` that come nearest
    /// each other become one line of `a`, which takes the rest of `b`'s
    /// lines too, and `b` is gone. With `a` given twice, its own lines
    /// are joined: the two that come nearest, or, of one line alone, its
    /// two ends, which closes it. None, where there aren't the open
    /// lines for it.
    pub fn join(&mut self, a: ObjectId, b: ObjectId) -> Option<ObjectId> {
        let ok = |d: &Design, id: ObjectId| {
            let object = d.object(id)?;
            (d.is_sewn(object) && !d.is_locked(object) && object.redrawn()).then_some(())
        };
        ok(self, a)?;
        ok(self, b)?;
        let mut lines: Vec<Subpath> = self.object(a)?.path.subpaths.clone();
        let own = lines.len();
        if a != b {
            lines.extend(self.object(b)?.path.subpaths.iter().cloned());
        }
        let open: Vec<usize> = (0..lines.len())
            .filter(|&i| !lines[i].closed && !lines[i].segments.is_empty())
            .collect();
        // How near two lines' ends come.
        let gap = |i: usize, j: usize| {
            let ends = |k: usize| [lines[k].start, lines[k].end()];
            (ends(i).iter())
                .flat_map(|p| ends(j).map(|q| p.distance(q)))
                .fold(f64::INFINITY, f64::min)
        };
        let pairs = open.iter().flat_map(|&i| open.iter().map(move |&j| (i, j)));
        let nearest = pairs
            .filter(|&(i, j)| i < j && (a == b || (i < own && j >= own)))
            .min_by(|x, y| gap(x.0, x.1).total_cmp(&gap(y.0, y.1)));
        match nearest {
            Some((i, j)) => {
                lines[i] = lines[i].joined(&lines[j])?;
                lines.remove(j);
            }
            // One line alone: its end to its start.
            None if a == b && open.len() == 1 => lines[open[0]].closed = true,
            None => return None,
        }
        self.object_mut(a)?.path = Path { subpaths: lines };
        if a != b {
            self.remove(b);
        }
        Some(a)
    }

    /// Clears the design (the objects in `only`, or all of it, with
    /// none said) of what it doesn't need (see [`CleanUp`]), and says
    /// how much of each there was.
    pub fn clean_up(&mut self, what: &CleanUp, only: &[ObjectId]) -> Cleaned {
        let mut cleaned = Cleaned::default();
        let mut gone: Vec<ObjectId> = Vec::new();
        for id in self.redrawable(only) {
            let Some(object) = self.object_mut(id) else { continue };
            if what.stray {
                let before = object.path.subpaths.len();
                object.path.subpaths.retain(|line| long(line) >= NO_LENGTH);
                cleaned.stray += before - object.path.subpaths.len();
                if object.path.subpaths.is_empty() {
                    // (An object that was nothing at all is one stray.)
                    cleaned.stray += usize::from(before == 0);
                    gone.push(id);
                    continue;
                }
            }
            let bounds = object.bounds();
            if what
                .specks
                .is_some_and(|speck| bounds.width().max(bounds.height()) < speck)
                && !object.path.is_empty()
            {
                cleaned.specks += 1;
                gone.push(id);
                continue;
            }
            // (A stitch put in by hand is a point that's needed.)
            if let Some(tolerance) = what.points.filter(|_| object.stitch != Stitch::Manual) {
                let fit = Fit {
                    tolerance: tolerance.max(0.005),
                    corner: Some(CORNER),
                };
                let fewer = object.path.fitted(&fit);
                let (was, is) = (points(&object.path), points(&fewer));
                if is < was && fewer.subpaths.len() == object.path.subpaths.len() {
                    cleaned.points += was - is;
                    object.path = fewer;
                }
            }
        }
        if !gone.is_empty() {
            self.objects.retain(|o| !gone.contains(&o.id));
            self.prune_groups();
        }
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Segment, pt};
    use crate::model::{Color, FillStitch, Lettering, RunStitch, SatinStitch};

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    fn fill(path: Path) -> Object {
        Object::new(path, Stitch::Fill(FillStitch::default()), NAVY)
    }

    fn run(path: Path) -> Object {
        Object::new(path, Stitch::Run(RunStitch::default()), NAVY)
    }

    #[test]
    fn polygons_and_stars_in_a_design_are_made_again_with_other_sides_and_points() {
        let mut design = Design::new("shapes");
        let hexagon = design.add(fill(Path::regular_polygon(pt(0.0, 0.0), 10.0, 6)));
        let star = design.add(fill(Path::star(pt(40.0, 0.0), 12.0, 6.0, 5)));
        let blob = design.add(fill(Path::circle(pt(80.0, 0.0), 8.0)));
        let all = [hexagon, star, blob];
        // What's among them: the polygon and the star, not the circle.
        let known = design.regulars(&all);
        assert_eq!(known.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![hexagon, star]);
        assert_eq!((known[0].1.count, known[0].1.inner), (6, None));
        assert_eq!(known[1].1.count, 5);
        // Sides are the polygons', points and the notches the stars'.
        let to = RegularTo {
            sides: Some(3),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&all, to), vec![hexagon]);
        assert_eq!(design.object(hexagon).unwrap().path.subpaths[0].segments.len(), 2);
        let to = RegularTo {
            points: Some(8),
            inner: Some(0.25),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&all, to), vec![star]);
        let now = design.object(star).unwrap().path.regular().unwrap();
        assert_eq!(now.count, 8);
        assert!(now.center.distance(pt(40.0, 0.0)) < 1e-6 && (now.inner.unwrap() - 3.0).abs() < 1e-6);
        // As it is already: no change. Nor of what's locked or none.
        assert_eq!(design.reshape_regular(&all, to), vec![]);
        assert_eq!(design.reshape_regular(&[], to), vec![]);
        design.object_mut(star).unwrap().locked = true;
        let to = RegularTo {
            points: Some(4),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&all, to), vec![]);
        assert_eq!(design.regulars(&all).len(), 1);
    }

    #[test]
    fn a_polygon_is_made_a_star_and_a_star_a_polygon() {
        let mut design = Design::new("shapes");
        let pentagon = Path::regular_polygon(pt(5.0, -3.0), 10.0, 5);
        let id = design.add(fill(pentagon.clone()));
        let blob = design.add(fill(Path::circle(pt(-25.0, 20.0), 6.0)));
        let was = design.object(id).unwrap().path.regular().unwrap();
        let now = |design: &Design| design.object(id).unwrap().path.regular().unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        // As large, about the same middle, turned the same way and going
        // round the same way, its first corner (a star's first point)
        // where the first was.
        let kept = |design: &Design| {
            let is = now(design);
            assert!(
                is.center.distance(was.center) < 1e-6 && near(is.radius, was.radius),
                "{is:?}"
            );
            assert!(near(is.turn, was.turn) && is.forward == was.forward, "{is:?}");
            let first = design.object(id).unwrap().path.subpaths[0].start;
            assert!(first.distance(pentagon.subpaths[0].start) < 1e-6, "{first:?}");
        };

        // Made a star: its corners its points, five of them, its notches
        // half way out, as the Star tool draws one. One change, of the
        // polygon alone: the circle stays as it is.
        let to = RegularTo {
            star: Some(true),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[id, blob], to), vec![id]);
        let star = now(&design);
        assert_eq!(star.count, 5);
        assert!(near(star.inner_share().unwrap(), 0.5), "{star:?}");
        kept(&design);
        // A star already: nothing to change.
        assert_eq!(design.reshape_regular(&[id], to), vec![]);
        // Sewn, nothing's said of it but where it lies in the hoop.
        let sewn = crate::plan::plan(&design);
        let issues = crate::checks::check(&design, &sewn);
        assert!(
            (issues.iter()).all(|issue| matches!(issue.problem, crate::checks::Problem::OffCenter { .. })),
            "{issues:?}"
        );

        // And back: a polygon of five sides, the outline it was.
        let to = RegularTo {
            star: Some(false),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[id], to), vec![id]);
        let polygon = now(&design);
        assert_eq!((polygon.count, polygon.inner), (5, None));
        kept(&design);
        let outline = &design.object(id).unwrap().path.subpaths[0];
        assert_eq!(outline.segments.len(), pentagon.subpaths[0].segments.len());
        assert!(
            (outline.segments.iter().zip(&pentagon.subpaths[0].segments))
                .all(|(a, b)| a.end().distance(b.end()) < 1e-6)
        );

        // Made a star with its points and notches asked for: eight, a
        // quarter of the way out; and a polygon with its sides asked
        // for, as many as it had points, or other.
        let to = RegularTo {
            star: Some(true),
            points: Some(8),
            inner: Some(0.25),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[id], to), vec![id]);
        let star = now(&design);
        assert_eq!(star.count, 8);
        assert!(near(star.inner.unwrap(), 2.5), "{star:?}");
        kept(&design);
        let to = RegularTo {
            star: Some(false),
            sides: Some(3),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[id], to), vec![id]);
        assert_eq!((now(&design).count, now(&design).inner), (3, None));
        kept(&design);
        let to = RegularTo {
            star: Some(false),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[id], to), vec![]);

        // Its corners rounded, they're as round made a star.
        let round = design.add(fill(Path::regular_polygon(pt(40.0, 0.0), 12.0, 6).rounded_to(1.5)));
        let to = RegularTo {
            star: Some(true),
            ..RegularTo::default()
        };
        assert_eq!(design.reshape_regular(&[round], to), vec![round]);
        let star = design
            .object(round)
            .unwrap()
            .path
            .regular()
            .expect("a star, its corners round");
        assert_eq!(star.count, 6);
        assert!((star.rounded - 1.5).abs() < 1e-3, "{star:?}");
    }

    #[test]
    fn an_object_is_reshaped_by_its_nodes_a_line_drawn_by_hand_by_few() {
        // A shape: its corners, and back to the same outline.
        let mut square = fill(Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0))));
        let nodes = square.nodes().unwrap();
        assert_eq!((nodes.points.len(), nodes.closed), (4, true));
        assert!(!square.set_nodes(&nodes), "nothing's changed");
        assert!(square.set_nodes(&nodes.moved(2, pt(14.0, 12.0))));
        assert!(square.bounds().max.distance(pt(14.0, 12.0)) < 1e-9);
        // A wavy line drawn by hand, a point every half millimetre: a
        // few nodes, near where it ran.
        let wave: Vec<_> = (0..=120)
            .map(|i| pt(f64::from(i) * 0.5, (f64::from(i) * 0.05).sin() * 8.0))
            .collect();
        let drawn = run(Path::polyline(&wave, false));
        let nodes = drawn.nodes().unwrap();
        assert!(!nodes.closed && nodes.points.len() < 12, "{}", nodes.points.len());
        let line = nodes.subpath().flatten(0.05);
        assert!(
            wave.iter()
                .all(|p| polyline::nearest(&line, *p).unwrap().distance < 0.35)
        );
        // A manual stitch's points are its needle points: each a node.
        let mut manual = drawn.clone();
        manual.stitch = Stitch::Manual;
        assert_eq!(manual.nodes().unwrap().points.len(), wave.len());
        // Lettering has none to move, nor has a photo's frame.
        let mut words = drawn.clone();
        words.lettering = Some(Lettering::new("HI", "a font", 10.0));
        assert!(words.nodes().is_none());
        // A shape sewn in satin (a letter made a shape, say) has its
        // outline's, and no other line's: a hole stays as it is.
        let mut letter = square.clone();
        letter.stitch = Stitch::Satin(SatinStitch::auto());
        assert_eq!(letter.nodes().map(|nodes| nodes.points.len()), Some(4));
        assert_eq!((letter.node_lines(), words.node_lines()), (1, 0));
        assert!(letter.nodes_of(1).is_none());
        // A column between two sides has each side's, to reshape the
        // one or the other by; a rung across them has none.
        let side = |y: f64| Path::line(pt(0.0, y), pt(20.0, y)).subpaths;
        let mut sides = side(0.0);
        sides.extend(side(3.0));
        sides.extend(Path::line(pt(10.0, -1.0), pt(10.0, 4.0)).subpaths);
        let mut column = Object::new(
            Path { subpaths: sides },
            Stitch::Satin(SatinStitch::between_rails()),
            NAVY,
        );
        assert_eq!(column.node_lines(), 2);
        let (near, far) = (column.nodes_of(0).unwrap(), column.nodes_of(1).unwrap());
        assert_eq!((near.points.len(), far.points.len()), (2, 2));
        assert_eq!(column.nodes(), Some(near.clone()));
        assert!(column.nodes_of(2).is_none());
        assert!(!column.set_nodes_of(1, &far), "nothing's changed");
        assert!(column.set_nodes_of(1, &far.moved(1, pt(20.0, 5.0))));
        assert_eq!(column.nodes_of(0), Some(near));
        assert!(column.bounds().max.distance(pt(20.0, 5.0)) < 1e-9);
        assert!(!column.set_nodes_of(2, &far));
    }

    fn square(x: f64, side: f64) -> Path {
        Path::rect(Rect::new(pt(x, 0.0), pt(x + side, side)))
    }

    #[test]
    fn corners_come_off_the_shapes_asked_and_no_others() {
        let mut d = Design::new("corners");
        let a = d.add(fill(square(0.0, 20.0)));
        let b = d.add(fill(square(30.0, 20.0)));
        let mut words = fill(square(60.0, 20.0));
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        let mut locked = fill(square(90.0, 20.0));
        locked.locked = true;
        let locked = d.add(locked);
        // How far they can come off: half a side, for a square; and for
        // none, of lettering, of what's locked or of nothing.
        assert!((d.corner_reach(&[a, words, locked], Corner::Round).unwrap() - 10.0).abs() < 1e-6);
        assert_eq!(d.corner_reach(&[words, locked], Corner::Round), None);
        assert_eq!(d.corner_reach(&[], Corner::Round), None);
        // (A slight bend between long lines: no further than half the
        // box round it.)
        let bend = d.add(fill(Path {
            subpaths: vec![Subpath {
                start: pt(0.0, 100.0),
                segments: vec![Segment::Line(pt(50.0, 100.0)), Segment::Line(pt(100.0, 104.0))],
                closed: false,
            }],
        }));
        assert!((d.corner_reach(&[bend], Corner::Round).unwrap() - 50.0).abs() < 1e-6);
        d.remove(bend);
        assert_eq!(d.round_corners(&[a, words, locked], 4.0, Corner::Round), vec![a]);
        assert!(d.object(a).unwrap().area().area() < 390.0);
        assert_eq!(d.object(b).unwrap().path, square(30.0, 20.0));
        assert_eq!(d.object(words).unwrap().path, square(60.0, 20.0));
        // Round already, there's nothing more to take off.
        let disc = d.add(fill(Path::circle(pt(0.0, 50.0), 5.0)));
        assert!(d.round_corners(&[disc], 4.0, Corner::Round).is_empty());
        assert!(d.round_corners(&[], 4.0, Corner::Round).is_empty());
    }

    #[test]
    fn the_corners_asked_for_come_off_and_one_is_rounded_by_hand_alone() {
        let mut d = Design::new("one corner");
        let a = d.add(fill(square(0.0, 20.0)));
        let b = d.add(fill(square(30.0, 20.0)));
        let mut locked = fill(square(60.0, 20.0));
        locked.locked = true;
        let locked = d.add(locked);
        let corners = |d: &Design, id: ObjectId| {
            (d.corners_at(&[id], 64).into_iter())
                .map(|(_, corner)| (corner.at, corner.radius))
                .collect::<Vec<_>>()
        };
        // How far the corner at (0, 0) alone can come off: the square's
        // side, whole, no further than the box round it; with every
        // corner, half a side, as before. One that's none of theirs, or
        // what's locked: none.
        let corner = pt(0.0, 0.0);
        assert!((d.corner_reach_at(&[a, b], Corner::Round, &[corner]).unwrap() - 20.0).abs() < 1e-6);
        assert!((d.corner_reach_at(&[a, b], Corner::Round, &[]).unwrap() - 10.0).abs() < 1e-6);
        assert_eq!(d.corner_reach_at(&[a, b], Corner::Round, &[pt(5.0, 5.0)]), None);
        assert_eq!(d.corner_reach_at(&[locked], Corner::Round, &[pt(60.0, 0.0)]), None);
        // Taken off: that corner of the first, and nothing of the second,
        // which has no corner there.
        assert_eq!(d.round_corners_at(&[a, b], 4.0, Corner::Chamfer, &[corner]), vec![a]);
        assert!((d.object(a).unwrap().area().area() - 392.0).abs() < 1e-6);
        assert_eq!(d.object(b).unwrap().path, square(30.0, 20.0));
        // A corner of each, at once.
        let both = [pt(20.0, 20.0), pt(50.0, 20.0), pt(80.0, 20.0)];
        assert_eq!(
            d.round_corners_at(&[a, b, locked], 4.0, Corner::Chamfer, &both),
            vec![a, b]
        );
        assert!((d.object(b).unwrap().area().area() - 392.0).abs() < 1e-6);
        assert_eq!(d.object(locked).unwrap().path, square(60.0, 20.0));

        // By hand, one corner of the second alone: round, the rest sharp.
        assert!(d.round_one_by_hand(b, pt(30.0, 0.0), 5.0));
        // (Three corners sharp still, and the two of the cut across.)
        let known = corners(&d, b);
        assert_eq!(known.len(), 5, "{known:?}");
        for (at, radius) in known {
            let wanted = if at.distance(pt(30.0, 0.0)) < 1e-6 { 5.0 } else { 0.0 };
            assert!((radius - wanted).abs() < 1e-6, "{at:?} {radius}");
        }
        // Not where there's no corner, nor of what's locked.
        assert!(!d.round_one_by_hand(b, pt(40.0, 10.0), 5.0));
        assert!(!d.round_one_by_hand(locked, pt(60.0, 0.0), 5.0));
        assert_eq!(d.object(locked).unwrap().path, square(60.0, 20.0));
    }

    #[test]
    fn shapes_are_pulled_out_of_shape_each_or_as_one() {
        let twist = Distort::Twist { angle: 90.0 };
        let both = |together: bool| {
            let mut d = Design::new("twist");
            let a = d.add(fill(square(0.0, 10.0)));
            let b = d.add(fill(square(30.0, 10.0)));
            assert_eq!(d.distort(&[a, b], &twist, together), vec![a, b]);
            (d.object(a).unwrap().bounds(), d.object(b).unwrap().bounds())
        };
        // Each in its own box, the two come out the same shape; as one,
        // they're turned about the middle between them.
        let (a, b) = both(false);
        assert!((a.width() - b.width()).abs() < 1e-6 && (b.min.x - a.min.x - 30.0).abs() < 1e-6);
        let (a, b) = both(true);
        assert!((b.center().y - a.center().y).abs() > 2.0, "{a:?} {b:?}");
    }

    #[test]
    fn a_stretch_of_a_line_is_smoothed_where_the_tool_went() {
        // A zigzag 60 mm long, a tooth every 2 mm.
        let teeth: Vec<Point> = (0..=30)
            .map(|k| pt(k as f64 * 2.0, if k % 2 == 0 { 0.0 } else { 1.0 }))
            .collect();
        let mut d = Design::new("smooth");
        let line = d.add(run(Path::polyline(&teeth, false)));
        let other = d.add(run(
            Path::polyline(&teeth, false).transformed(crate::geom::Transform::translate(pt(0.0, 40.0)))
        ));
        // Over the first third of it.
        let changed = d.smooth(&[pt(0.0, 0.5), pt(20.0, 0.5)], 1.5, &[], Some(1.2));
        assert_eq!(changed, vec![line]);
        let smooth = &d.object(line).unwrap().path.subpaths[0];
        assert!(smooth.segments.len() <= 22, "{}", smooth.segments.len());
        assert_eq!((smooth.start, smooth.end()), (pt(0.0, 0.0), pt(60.0, 0.0)));
        // The teeth past where the tool went are as they were.
        let lines = smooth.segments.iter().filter(|s| matches!(s, Segment::Line(_))).count();
        assert!((18..=20).contains(&lines), "{lines}");
        assert_eq!(d.object(other).unwrap().path.subpaths[0].segments.len(), 30);
        assert!(d.smooth(&[pt(0.0, 100.0)], 1.5, &[], None).is_empty());
    }

    #[test]
    fn lines_are_joined_by_their_nearest_ends_and_a_line_is_closed() {
        let mut d = Design::new("join");
        let a = d.add(run(Path::line(pt(0.0, 0.0), pt(10.0, 0.0))));
        let b = d.add(run(Path::line(pt(30.0, 5.0), pt(12.0, 0.0))));
        let shape = d.add(run(Path::circle(pt(0.0, 50.0), 5.0)));
        assert_eq!(d.join(a, b), Some(a));
        assert!(d.object(b).is_none());
        let joined = &d.object(a).unwrap().path;
        assert_eq!(joined.subpaths.len(), 1);
        let ends: Vec<Point> = joined.subpaths[0].segments.iter().map(Segment::end).collect();
        assert_eq!(ends, vec![pt(10.0, 0.0), pt(12.0, 0.0), pt(30.0, 5.0)]);
        // With itself, its ends are joined.
        assert_eq!(d.join(a, a), Some(a));
        assert!(d.object(a).unwrap().path.is_closed());
        assert!(d.join(a, a).is_none() && d.join(a, shape).is_none());
        // An object's own two lines are made one.
        let mut two = Path::line(pt(0.0, 80.0), pt(10.0, 80.0));
        two.subpaths.extend(Path::line(pt(10.0, 80.0), pt(10.0, 90.0)).subpaths);
        let two = d.add(run(two));
        assert_eq!(d.join(two, two), Some(two));
        let one = &d.object(two).unwrap().path.subpaths;
        assert!(one.len() == 1 && one[0].segments.len() == 2 && !one[0].closed);
    }

    #[test]
    fn a_design_is_cleared_of_strays_specks_and_points_it_doesnt_need() {
        let mut d = Design::new("clean");
        let stray = d.add(run(Path::polyline(&[pt(5.0, 5.0)], false)));
        let speck = d.add(fill(square(50.0, 0.4)));
        // A circle drawn in 200 straight pieces, with a stray point.
        let ring: Vec<Point> = (0..200)
            .map(|k| Point::from_angle(k as f64 * 0.0314159) * 10.0)
            .collect();
        let mut dotted = Path::polyline(&ring, true);
        dotted
            .subpaths
            .extend(Path::polyline(&[pt(1.0, 1.0), pt(1.0, 1.0)], false).subpaths);
        let dotted = d.add(fill(dotted));
        let hand = d.add(Object::new(Path::polyline(&ring, true), Stitch::Manual, NAVY));
        let cleaned = d.clean_up(&CleanUp::default(), &[]);
        assert_eq!((cleaned.stray, cleaned.specks), (2, 1));
        assert!(cleaned.points > 180, "{}", cleaned.points);
        assert!(d.object(stray).is_none() && d.object(speck).is_none());
        let round = d.object(dotted).unwrap();
        assert!(round.path.subpaths.len() == 1 && round.path.subpaths[0].segments.len() < 20);
        assert!((round.area().area() - std::f64::consts::PI * 100.0).abs() < 1.5);
        assert_eq!(d.object(hand).unwrap().path.subpaths[0].segments.len(), 199);
        assert!(d.clean_up(&CleanUp::default(), &[]).is_empty());
    }
}
