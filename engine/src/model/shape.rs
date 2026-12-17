//! Shapes made out of shapes: joined, cut from each other, cut along a
//! line, taken apart, outlined, grown.
//!
//! What counts as a shape here is an object that covers cloth: a fill
//! of any kind, a satin column, an appliqué. Lettering and photos are
//! left as they are, and so is what's hidden or locked. A shape that
//! comes out of one of these keeps its object's thread and settings, and
//! its outline is drawn again in curves.

use super::design::{Design, Object, ObjectId};
use super::erase::slight;
use super::stitch::{FillStitch, RunStitch, SatinColumn, SatinStitch, SatinStyle, Stitch, defaults};
use crate::geom::{
    Area, FLATTEN_TOLERANCE, FillRule, Fit, Path, Point, Polygon, Rect, Subpath, polyline, segment_intersection,
};
use crate::stitch::columns::{columns, columns_joined};

/// How shapes are made into others. The shape in front is the one sewn
/// last, and the one at the back the one sewn first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pathfinder {
    /// All of them as one shape, the one in front's.
    Unite,
    /// The one at the back, less what the others cover.
    MinusFront,
    /// The one in front, less what the others cover.
    MinusBack,
    /// Where they all overlap, as the one in front.
    Intersect,
    /// What an odd number of them cover, as the one in front.
    Exclude,
    /// Every part that their outlines cut the cloth into is a shape of
    /// its own, the topmost's that covers it.
    Divide,
    /// Each loses what's hidden under the ones in front of it.
    Trim,
    /// The same, and then those in the same thread, sewn the same way,
    /// are one shape.
    Merge,
    /// What's inside the one in front is kept of the others, and the
    /// one in front is gone.
    Crop,
    /// Their outlines, cut where they cross, each piece a line of
    /// running stitch.
    Outline,
}

impl Pathfinder {
    pub const ALL: [Pathfinder; 10] = [
        Pathfinder::Unite,
        Pathfinder::MinusFront,
        Pathfinder::MinusBack,
        Pathfinder::Intersect,
        Pathfinder::Exclude,
        Pathfinder::Divide,
        Pathfinder::Trim,
        Pathfinder::Merge,
        Pathfinder::Crop,
        Pathfinder::Outline,
    ];

    /// How many shapes it needs.
    pub fn least(self) -> usize {
        match self {
            Pathfinder::Divide | Pathfinder::Outline => 1,
            _ => 2,
        }
    }
}

/// One of the parts that some shapes' outlines cut the cloth into.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// The topmost of the shapes that cover it.
    pub owner: ObjectId,
    pub area: Area,
}

impl Region {
    /// The line round it, to show.
    pub fn outline(&self) -> Path {
        Fit::OUTLINE.outline(&self.area)
    }
}

/// What the shape builder made (see [`Design::build`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    /// The shape made of the parts gone over. None, when they were taken
    /// away.
    pub shape: Option<ObjectId>,
    /// What's left of the shapes it was made from.
    pub left: Vec<ObjectId>,
}

/// How wide a cut the knife makes, mm, before the two sides are brought
/// back together.
const KERF: f64 = 0.02;
/// How near a line a cut has to pass to cut it, mm.
const ON_LINE: f64 = 0.05;
/// How far apart a line gone over the shapes is looked at, mm.
const LOOK: f64 = 0.25;
/// How wide a line is made a shape, mm, until it's said.
const STROKE: f64 = 2.0;
/// A piece of a line shorter than this, mm, isn't one.
const SHORTEST: f64 = 0.01;
/// A stroke whose middle strays no further than this from the straight
/// line between its ends, mm, is straight: a fill's rows along it need
/// only an angle.
const STRAIGHT: f64 = 0.3;
/// The steepest a stroke's middle runs to the straight line between
/// its ends, for a fill's rows to follow it: so far off it for each mm
/// along it.
const STEEPEST: f64 = 1.5;

/// An area's pieces that are worth keeping.
fn sound(area: &Area) -> Area {
    Area {
        polygons: area.polygons.iter().filter(|part| !slight(part)).cloned().collect(),
    }
}

fn lone(part: &Polygon) -> Area {
    Area {
        polygons: vec![part.clone()],
    }
}

/// The parts that `shapes`' outlines cut the cloth into, each with the
/// number of the last of the shapes to cover it.
fn faces(shapes: &[Area]) -> Vec<(usize, Polygon)> {
    let mut parts: Vec<(usize, Area)> = Vec::new();
    let mut covered = Area::empty();
    for (k, shape) in shapes.iter().enumerate() {
        let mut next: Vec<(usize, Area)> = Vec::with_capacity(parts.len() * 2 + 1);
        for (owner, part) in parts {
            next.push((k, part.intersection(shape)));
            next.push((owner, part.difference(shape)));
        }
        next.push((k, shape.difference(&covered)));
        next.retain(|(_, part)| !part.is_empty());
        covered = covered.union(shape);
        parts = next;
    }
    parts
        .into_iter()
        .flat_map(|(owner, part)| part.polygons.into_iter().map(move |p| (owner, p)))
        .filter(|(_, part)| !slight(part))
        .collect()
}

/// A ring cut wherever one of `others` crosses it: the pieces between
/// the cuts, as lines, or the ring whole (and closed) where nothing
/// crosses it.
fn cut_ring(ring: &[Point], others: &[&Vec<Point>]) -> Vec<(Vec<Point>, bool)> {
    let n = ring.len();
    let bounds = Rect::of(ring);
    let mut cuts: Vec<f64> = Vec::new();
    for other in others.iter().filter(|o| Rect::of(o).intersects(&bounds)) {
        let m = other.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let reach = Rect::of(&[a, b]);
            for j in 0..m {
                let (c, d) = (other[j], other[(j + 1) % m]);
                if !reach.intersects(&Rect::of(&[c, d])) {
                    continue;
                }
                if let Some((t, _)) = segment_intersection(a, b, c, d) {
                    cuts.push((i as f64 + t).rem_euclid(n as f64));
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|b, a| (*b - *a).abs() < 1e-6);
    if cuts.len() > 1 && cuts[cuts.len() - 1] - cuts[0] > n as f64 - 1e-6 {
        cuts.pop();
    }
    if cuts.is_empty() {
        return vec![(ring.to_vec(), true)];
    }
    let at = |place: f64| {
        let i = (place.floor() as usize) % n;
        ring[i].lerp(ring[(i + 1) % n], place - place.floor())
    };
    let mut pieces = Vec::with_capacity(cuts.len());
    for (k, &from) in cuts.iter().enumerate() {
        // (Round to the first cut again, from the last.)
        let to = if k + 1 < cuts.len() {
            cuts[k + 1]
        } else {
            cuts[0] + n as f64
        };
        let mut piece = vec![at(from)];
        let mut corner = from.floor() as usize + 1;
        while (corner as f64) < to {
            piece.push(ring[corner % n]);
            corner += 1;
        }
        piece.push(at(to));
        polyline::dedupe(&mut piece, 1e-9);
        if polyline::length(&piece) >= SHORTEST {
            pieces.push((piece, false));
        }
    }
    pieces
}

impl Object {
    /// What the object covers, where it's a shape others can be joined
    /// to or cut from: not lettering, nor a photo, nor what's sewn along
    /// a line with no width to it.
    pub fn shape(&self) -> Option<Area> {
        if self.lettering.is_some() || matches!(self.stitch, Stitch::Photo(_)) {
            return None;
        }
        self.covered()
    }

    /// The object covering `area` instead of what it does: the same
    /// thread and settings, its outline the area's in curves. A satin is
    /// then one whose columns are found in its outline. None, of an
    /// area with nothing to it worth sewing.
    pub fn reshaped(&self, area: &Area) -> Option<Object> {
        let path = Fit::OUTLINE.outline(&sound(area));
        if path.is_empty() {
            return None;
        }
        let mut made = Object {
            path,
            // (Round a piece and round its holes: whichever way they go.)
            fill_rule: FillRule::EvenOdd,
            ..self.clone()
        };
        if let Stitch::Satin(satin) = &mut made.stitch {
            satin.column = SatinColumn::Auto;
        }
        Some(made)
    }

    /// The object as a line of running stitch along `line`.
    fn as_line(&self, line: Subpath) -> Object {
        Object {
            path: Path { subpaths: vec![line] },
            fill_rule: FillRule::default(),
            stitch: Stitch::Run(RunStitch::default()),
            start: None,
            end: None,
            order: Vec::new(),
            ..self.clone()
        }
    }

    /// What a knife drawn along `line` leaves the object as: None, where
    /// it doesn't cut it, and otherwise its pieces. A shape is cut where
    /// the line goes right across it, and a line wherever the knife
    /// crosses it (a closed one, cut once, is opened there).
    pub fn cut(&self, line: &[Point]) -> Option<Vec<Object>> {
        let line: Vec<Point> = line.iter().copied().filter(|p| p.is_finite()).collect();
        if line.len() < 2 || !self.erasable() || !Rect::of(&line).intersects(&self.bounds().inflated(ON_LINE)) {
            return None;
        }
        if self.stitch.covers_area() {
            let whole = sound(&self.area());
            let apart = sound(&whole.difference(&Area::stroke(&[(line, false)], KERF)));
            if apart.polygons.len() <= whole.polygons.len() {
                return None;
            }
            // Each piece out to the middle of the cut again, which
            // closes any cut that only went part of the way in.
            let mended = |part: &Polygon| lone(part).offset(KERF * 0.6).intersection(&whole);
            let pieces: Vec<Object> = (apart.polygons.iter())
                .filter_map(|part| self.reshaped(&mended(part)))
                .collect();
            return (pieces.len() > 1).then_some(pieces);
        }
        let mut cut = false;
        let mut pieces: Vec<Subpath> = Vec::new();
        for subpath in self.path.subpaths.iter().filter(|s| !s.segments.is_empty()) {
            let mut flat = subpath.flatten(FLATTEN_TOLERANCE);
            if subpath.closed {
                flat = polyline::closed(&flat);
            }
            let mut parts = vec![subpath.clone()];
            for edge in flat.windows(2) {
                for blade in line.windows(2) {
                    let Some((t, _)) = segment_intersection(edge[0], edge[1], blade[0], blade[1]) else {
                        continue;
                    };
                    let at = edge[0].lerp(edge[1], t);
                    let near = (parts.iter().enumerate())
                        .filter_map(|(k, part)| part.nearest(at).map(|(place, _, far)| (k, place, far)))
                        .min_by(|a, b| a.2.total_cmp(&b.2));
                    let Some((k, place, far)) = near else { continue };
                    // (A cut at the end of a line cuts nothing: so
                    // with one made already at the same place.)
                    let part = &parts[k];
                    if !part.closed && part.start.distance(at).min(part.end().distance(at)) < SHORTEST {
                        continue;
                    }
                    let halves = part.split_at(place);
                    if far <= ON_LINE && (halves.len() > 1 || part.closed) {
                        parts.splice(k..=k, halves);
                        cut = true;
                    }
                }
            }
            pieces.extend(parts);
        }
        if !cut {
            return None;
        }
        let was = self.path.subpaths.iter().filter(|s| !s.segments.is_empty()).count();
        let lines = |subpaths: Vec<Subpath>| Object {
            path: Path { subpaths },
            ..self.clone()
        };
        Some(if pieces.len() > was {
            pieces.into_iter().map(|piece| lines(vec![piece])).collect()
        } else {
            vec![lines(pieces)]
        })
    }

    /// The object's outline as an object of its own, sewn as `stitch`
    /// (a border, a line of running stitch, a satin as wide as the
    /// stitch says) in a dark tone of this one's thread: round a fill
    /// and round each hole in it, round a satin's column, round each
    /// letter of a text, round a photo's frame. None, of what has no
    /// outline (see [`Object::covered`]) or too little of one to sew
    /// round.
    pub fn outline(&self, stitch: Stitch) -> Option<Object> {
        let mut outline = self.border()?;
        outline.stitch = stitch;
        Some(outline)
    }
}

impl Design {
    /// The shapes among `ids` that can be worked on, from the back to
    /// the front: each one's place in the sewing order, and what it
    /// covers.
    fn shapes(&self, ids: &[ObjectId]) -> Vec<(usize, Area)> {
        (self.objects.iter().enumerate())
            .filter(|(_, object)| ids.contains(&object.id))
            .filter(|(_, object)| self.is_sewn(object) && !self.is_locked(object))
            .filter_map(|(place, object)| Some((place, object.shape()?)))
            .collect()
    }

    /// The objects among `ids` that are shapes [`Design::pathfinder`]
    /// can work on, from the back to the front: not lettering, nor a
    /// photo, nor what's sewn along a line, nor what's hidden or locked.
    pub fn shapes_of(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        (self.shapes(ids).iter())
            .map(|(place, _)| self.objects[*place].id)
            .collect()
    }

    /// Puts what each object has become in its place: in the sewing
    /// order, in its layer and its group. The first of its pieces is
    /// the object still (it keeps its id), the rest are new, and an
    /// object that has become nothing is gone. What was asked for after
    /// an object comes after the last of its pieces. The ids of the
    /// pieces, as given.
    pub(super) fn put(&mut self, changes: Vec<(ObjectId, Vec<Object>)>) -> Vec<Vec<ObjectId>> {
        let mut ids = Vec::with_capacity(changes.len());
        for (id, mut pieces) in changes {
            let Some(place) = self.index_of(id) else {
                ids.push(Vec::new());
                continue;
            };
            let (trim, stop) = (self.objects[place].trim_after, self.objects[place].stop_after);
            let last = pieces.len().saturating_sub(1);
            for (k, piece) in pieces.iter_mut().enumerate() {
                piece.id = if k == 0 { id } else { ObjectId(self.fresh_id()) };
                piece.trim_after = trim && k == last;
                piece.stop_after = stop && k == last;
                // (One piece of what was lettering isn't its words.)
                if last > 0 {
                    piece.outlined = None;
                }
            }
            ids.push(pieces.iter().map(|piece| piece.id).collect());
            self.objects.splice(place..=place, pieces);
        }
        self.prune_groups();
        self.arrange();
        ids
    }

    /// Puts in an object's place the objects it's been taken apart
    /// into, each as it's given (a lettering's letters, each a shape of
    /// its own): where it was in the sewing order and in its layer and,
    /// of more than one, in a group of their own by its name, inside
    /// the group it was in. The first is the object still (it keeps its
    /// id). Their ids; none, with nothing changed, of no such object or
    /// of nothing to put there.
    pub fn put_apart(&mut self, id: ObjectId, pieces: Vec<Object>) -> Vec<ObjectId> {
        let Some(name) = self.object(id).map(|object| object.name.clone()) else {
            return Vec::new();
        };
        if pieces.is_empty() {
            return Vec::new();
        }
        // (Each piece's words are its own here, not the whole's.)
        let words: Vec<_> = pieces.iter().map(|piece| piece.outlined.clone()).collect();
        let ids = self.put(vec![(id, pieces)]).pop().unwrap_or_default();
        for (id, words) in ids.iter().zip(words) {
            if let Some(piece) = self.object_mut(*id) {
                piece.outlined = words;
            }
        }
        if ids.len() > 1 {
            self.group(&ids, name);
        }
        ids
    }

    /// Puts a new object at `place` in the sewing order.
    fn put_in(&mut self, place: usize, mut object: Object) -> ObjectId {
        let id = ObjectId(self.fresh_id());
        object.id = id;
        object.trim_after = false;
        object.stop_after = false;
        self.objects.insert(place.min(self.objects.len()), object);
        self.arrange();
        id
    }

    /// Fills the slivers of cloth between a fill and the fills sewn
    /// before it ([`crate::checks::Problem::Gap`]): wherever the two
    /// run side by side less than [`crate::checks::GAP`] apart, the
    /// fill's shape is drawn out to the other's edge, and no further.
    /// Its outline is the grown shape's in curves; its thread and what's
    /// set of it stay, and the fill it's brought up to isn't touched.
    /// False, with nothing changed, of what isn't a fill, of one that's
    /// locked, and where there's no sliver to fill.
    pub fn close_gaps(&mut self, id: ObjectId) -> bool {
        use crate::checks::GAP;
        /// How far past the other's edge the sliver is filled, mm: so
        /// that the two meet, as near as drawing goes.
        const MEETING: f64 = 0.02;
        /// The least of a sliver worth filling, mm².
        const LEAST: f64 = 0.05;
        let sewn = crate::plan::order::sewn(self);
        let is_fill = |object: &Object| matches!(object.stitch, Stitch::Fill(_)) && object.lettering.is_none();
        let Some(at) = sewn.iter().position(|object| object.id == id) else {
            return false;
        };
        let object = sewn[at];
        if !is_fill(object) || object.locked {
            return false;
        }
        let area = object.area();
        let bounds = area.bounds();
        // Two shapes drawn out by half the widest sliver and in again
        // are one across whatever's narrower between them: what that
        // adds, where both are near, is the sliver.
        let reach = GAP / 2.0 + MEETING;
        let mut grown = area.clone();
        for other in sewn[..at].iter().filter(|other| is_fill(other)) {
            let theirs = other.area();
            if !theirs.bounds().inflated(GAP).intersects(&bounds) {
                continue;
            }
            let both = area.union(&theirs);
            let near = area.offset(GAP).intersection(&theirs.offset(GAP));
            let sliver = both.offset(reach).offset(-reach).difference(&both).intersection(&near);
            if sliver.area() >= LEAST {
                grown = grown.union(&sliver.offset(MEETING));
            }
        }
        if grown.area() - area.area() < LEAST {
            return false;
        }
        let Some(made) = object.reshaped(&grown) else {
            return false;
        };
        match self.object_mut(id) {
            Some(object) => {
                *object = made;
                true
            }
            None => false,
        }
    }

    /// Makes the shapes among `ids` into others (see [`Pathfinder`]).
    /// What's made is where the shapes it came from were, in the sewing
    /// order, their layers and their groups. Returns what's there now
    /// in place of them; or None, with nothing changed, where there
    /// aren't the shapes for it or nothing would be left.
    pub fn pathfinder(&mut self, ids: &[ObjectId], how: Pathfinder) -> Option<Vec<ObjectId>> {
        let picked = self.shapes(ids);
        if picked.len() < how.least() {
            return None;
        }
        let object = |k: usize| &self.objects[picked[k].0];
        let areas: Vec<Area> = picked.iter().map(|(_, area)| area.clone()).collect();
        let front = picked.len() - 1;
        let all = |from: usize| areas[from..].iter().fold(Area::empty(), |all, area| all.union(area));
        // What each of them becomes.
        let mut made: Vec<Vec<Object>> = vec![Vec::new(); picked.len()];
        let one = |k: usize, area: Area| object(k).reshaped(&area).into_iter().collect::<Vec<Object>>();
        match how {
            Pathfinder::Unite => made[front] = one(front, all(0)),
            Pathfinder::MinusFront => made[0] = one(0, areas[0].difference(&all(1))),
            Pathfinder::MinusBack => {
                let back = areas[..front].iter().fold(Area::empty(), |all, area| all.union(area));
                made[front] = one(front, areas[front].difference(&back));
            }
            Pathfinder::Intersect => {
                let shared = areas[1..]
                    .iter()
                    .fold(areas[0].clone(), |all, area| all.intersection(area));
                made[front] = one(front, shared);
            }
            Pathfinder::Exclude => {
                let odd = areas[1..]
                    .iter()
                    .fold(areas[0].clone(), |all, area| all.exclusion(area));
                made[front] = one(front, odd);
            }
            Pathfinder::Divide => {
                for (owner, part) in faces(&areas) {
                    made[owner].extend(object(owner).reshaped(&lone(&part)));
                }
            }
            Pathfinder::Trim | Pathfinder::Merge => {
                let mut shown: Vec<Area> = (0..picked.len()).map(|k| areas[k].difference(&all(k + 1))).collect();
                if how == Pathfinder::Merge {
                    // From the front: each takes in those behind it
                    // that are sewn as it is.
                    for k in (0..picked.len()).rev() {
                        for under in 0..k {
                            let (a, b) = (object(k), object(under));
                            if a.thread == b.thread && a.stitch == b.stitch && !shown[under].is_empty() {
                                shown[k] = shown[k].union(&shown[under]);
                                shown[under] = Area::empty();
                            }
                        }
                    }
                }
                for (k, area) in shown.into_iter().enumerate() {
                    made[k] = one(k, area);
                }
            }
            Pathfinder::Crop => {
                for k in 0..front {
                    made[k] = one(k, areas[k].intersection(&areas[front]));
                }
            }
            Pathfinder::Outline => {
                let rings: Vec<Vec<&Vec<Point>>> = areas.iter().map(|area| area.rings().collect()).collect();
                for k in 0..picked.len() {
                    let others: Vec<&Vec<Point>> = (0..picked.len())
                        .filter(|&other| other != k)
                        .flat_map(|other| rings[other].iter().copied())
                        .collect();
                    for ring in &rings[k] {
                        for (piece, closed) in cut_ring(ring, &others) {
                            made[k].extend(Fit::OUTLINE.line(&piece, closed).map(|line| object(k).as_line(line)));
                        }
                    }
                }
            }
        }
        if made.iter().all(Vec::is_empty) {
            return None;
        }
        let changes = (picked.iter().zip(made))
            .map(|((place, _), pieces)| (self.objects[*place].id, pieces))
            .collect();
        Some(self.put(changes).into_iter().flatten().collect())
    }

    /// The parts that the shapes among `ids` cut the cloth into where
    /// they overlap: what the shape builder joins or takes away, for an
    /// app to show under the pointer.
    pub fn regions(&self, ids: &[ObjectId]) -> Vec<Region> {
        let picked = self.shapes(ids);
        let areas: Vec<Area> = picked.iter().map(|(_, area)| area.clone()).collect();
        faces(&areas)
            .into_iter()
            .map(|(owner, part)| Region {
                owner: self.objects[picked[owner].0].id,
                area: lone(&part),
            })
            .collect()
    }

    /// The shape builder: the parts of the shapes among `ids` (see
    /// [`Design::regions`]) that `line` goes over, which may be one
    /// point, are made one shape, sewn as the shape the line starts on,
    /// and the shapes they were parts of lose them. `take_away`: no
    /// shape is made of them, and they're gone. None, where the line
    /// goes over none of them.
    pub fn build(&mut self, ids: &[ObjectId], line: &[Point], take_away: bool) -> Option<Built> {
        let picked = self.shapes(ids);
        let areas: Vec<Area> = picked.iter().map(|(_, area)| area.clone()).collect();
        let faces = faces(&areas);
        let line: Vec<Point> = line.iter().copied().filter(|p| p.is_finite()).collect();
        let looks = polyline::resample(&line, LOOK);
        // The parts gone over, in the order the line comes to them.
        let mut over: Vec<usize> = Vec::new();
        for look in looks {
            let under = (0..faces.len()).find(|&f| faces[f].1.contains(look));
            over.extend(under.filter(|f| !over.contains(f)));
        }
        let &first = over.first()?;
        let joined = over.iter().fold(Area::empty(), |all, &f| all.union(&lone(&faces[f].1)));
        let object = |k: usize| &self.objects[picked[k].0];
        let mut made: Vec<Vec<Object>> = (0..picked.len())
            .map(|k| object(k).reshaped(&areas[k].difference(&joined)).into_iter().collect())
            .collect();
        // The new shape goes where the topmost of the parts' shapes is.
        let host = over.iter().map(|&f| faces[f].0).max()?;
        let mut at = None;
        if !take_away {
            let shape = object(faces[first].0).reshaped(&joined)?;
            at = Some(made[host].len());
            made[host].push(shape);
        }
        let changes = (picked.iter().zip(made))
            .map(|((place, _), pieces)| (self.objects[*place].id, pieces))
            .collect();
        let mut left = self.put(changes);
        let shape = at.map(|at| left[host].remove(at));
        Some(Built {
            shape,
            left: left.into_iter().flatten().collect(),
        })
    }

    /// Draws a knife along `line` over the design: over the objects in
    /// `only`, or over every one, with none said (see [`Object::cut`]).
    /// The pieces of an object are in its place. Returns the ids of the
    /// pieces of what it cut, or None where it cut nothing.
    pub fn cut(&mut self, line: &[Point], only: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let changes: Vec<(ObjectId, Vec<Object>)> = (self.objects.iter())
            .filter(|object| only.is_empty() || only.contains(&object.id))
            .filter(|object| self.is_sewn(object) && !self.is_locked(object))
            .filter_map(|object| Some((object.id, object.cut(line)?)))
            .collect();
        if changes.is_empty() {
            return None;
        }
        Some(self.put(changes).into_iter().flatten().collect())
    }

    /// The lines an object is drawn with, in the parts it can be taken
    /// apart into: each line alone, or (`whole`) each of a shape's
    /// separate pieces with its holes. None, of what can't be taken
    /// apart at all (lettering, a photo, a satin between its two sides,
    /// what's hidden or locked).
    fn parts(&self, id: ObjectId, whole: bool) -> Option<Vec<Vec<Subpath>>> {
        let object = self.object(id)?;
        if !self.is_sewn(object) || self.is_locked(object) || !object.erasable() {
            return None;
        }
        let lines: Vec<&Subpath> = object.path.subpaths.iter().filter(|s| !s.segments.is_empty()).collect();
        if !whole || !object.stitch.covers_area() {
            return Some(lines.into_iter().map(|line| vec![line.clone()]).collect());
        }
        let pieces = object.area().polygons;
        let mut parts: Vec<Vec<Subpath>> = vec![Vec::new(); pieces.len()];
        for line in lines {
            // Each line goes with the piece it's the edge of.
            let far = |piece: &Polygon| {
                (piece.rings())
                    .filter_map(|ring| polyline::nearest(&polyline::closed(ring), line.start))
                    .map(|near| near.distance)
                    .fold(f64::INFINITY, f64::min)
            };
            let nearest = (0..pieces.len()).min_by(|&a, &b| far(&pieces[a]).total_cmp(&far(&pieces[b])))?;
            parts[nearest].push(line.clone());
        }
        parts.retain(|part| !part.is_empty());
        Some(parts)
    }

    /// How many objects an object would be, taken apart: by
    /// [`Design::release`] (`whole`), or by [`Design::break_lines`].
    /// None at all, of what's all one and stays as it is.
    pub fn comes_apart(&self, id: ObjectId, whole: bool) -> usize {
        let parts = self.parts(id, whole).map_or(0, |parts| parts.len());
        if parts < 2 { 0 } else { parts }
    }

    /// Each of an object's parts an object of its own, in its place.
    fn apart(&mut self, id: ObjectId, whole: bool) -> Option<Vec<ObjectId>> {
        let parts = self.parts(id, whole).filter(|parts| parts.len() > 1)?;
        let object = self.object(id)?;
        let pieces = (parts.into_iter())
            .map(|subpaths| Object {
                path: Path { subpaths },
                ..object.clone()
            })
            .collect();
        self.put(vec![(id, pieces)]).pop()
    }

    /// Takes an object drawn as several separate things apart: each of a
    /// shape's separate pieces is an object, its holes still in it (a
    /// ring stays a ring), and so is each line of an object sewn along
    /// lines. Their curves are as they were. None, of what's all one
    /// piece (or lettering, a photo, a satin between its two sides).
    pub fn release(&mut self, id: ObjectId) -> Option<Vec<ObjectId>> {
        self.apart(id, true)
    }

    /// Takes an object apart line by line: each line it's drawn with
    /// is an object, sewn as the object was, so the line round a hole
    /// is a shape of its own, sewn over where the hole was. Their
    /// curves are as they were. None, of what's drawn with one line
    /// (or lettering, a photo, a satin between its two sides).
    pub fn break_lines(&mut self, id: ObjectId) -> Option<Vec<ObjectId>> {
        self.apart(id, false)
    }

    /// The objects among `ids` that [`Design::combine`] makes one, from
    /// the back to the front: what's drawn with lines of its own. Not
    /// lettering, a photo, a satin between its two sides, nor what's
    /// hidden or locked.
    pub fn combinable(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        (self.objects.iter())
            .filter(|object| ids.contains(&object.id))
            .filter(|object| self.is_sewn(object) && !self.is_locked(object) && object.erasable())
            .filter(|object| object.path.subpaths.iter().any(|line| !line.segments.is_empty()))
            .map(|object| object.id)
            .collect()
    }

    /// Makes the objects among `ids` one object drawn with the lines
    /// of them all: the one in front, sewn as it is, and the others
    /// are gone. Nothing is joined or cut: [`Design::break_lines`]
    /// gives the lines back, each an object. Where it's a shape, what
    /// one of them covered it still covers, but for where two of them
    /// overlap, which is in or out as its rule says (a hole, under
    /// even-odd). None, with fewer than two of them (see
    /// [`Design::combinable`]).
    pub fn combine(&mut self, ids: &[ObjectId]) -> Option<ObjectId> {
        let picked = self.combinable(ids);
        let (&front, behind) = picked.split_last()?;
        if behind.is_empty() {
            return None;
        }
        let into = self.object(front)?;
        let drawn = |object: &Object| -> Vec<Subpath> {
            (object.path.subpaths.iter())
                .filter(|line| !line.segments.is_empty())
                .cloned()
                .collect()
        };
        // A shape drawn with several lines is what its rule makes of
        // them. Where they don't all go by one rule, the one made
        // goes by even-odd, and what went by the other is drawn again
        // round what it covers.
        let ruled = |object: &Object| object.stitch.covers_area() && drawn(object).len() > 1;
        let rules: Vec<FillRule> = (picked.iter())
            .filter_map(|id| self.object(*id))
            .filter(|object| ruled(object))
            .map(|object| object.fill_rule)
            .collect();
        let shape = into.stitch.covers_area();
        let mixed = shape && rules.iter().any(|rule| *rule != rules[0]);
        let rule = match rules.first() {
            _ if mixed => FillRule::EvenOdd,
            Some(rule) if shape => *rule,
            _ => into.fill_rule,
        };
        let mut lines = Vec::new();
        for object in picked.iter().filter_map(|id| self.object(*id)) {
            if mixed && ruled(object) && object.fill_rule != FillRule::EvenOdd {
                lines.extend(Fit::OUTLINE.outline(&object.area()).subpaths);
            } else {
                lines.extend(drawn(object));
            }
        }
        let made = Object {
            path: Path { subpaths: lines },
            fill_rule: rule,
            outlined: None,
            ..into.clone()
        };
        let mut changes: Vec<(ObjectId, Vec<Object>)> = behind.iter().map(|id| (*id, Vec::new())).collect();
        changes.push((front, vec![made]));
        self.put(changes);
        Some(front)
    }

    /// The object among `ids` that [`Design::cut_outlines`] cuts with,
    /// the shape in front, and those it would try to cut: the other
    /// shapes, and what's sewn along lines. None, with no shape among
    /// them or nothing else.
    pub fn cut_with(&self, ids: &[ObjectId]) -> Option<(ObjectId, Vec<ObjectId>)> {
        let blade = self.shapes_of(ids).pop()?;
        let others: Vec<ObjectId> = (self.objects.iter())
            .filter(|object| ids.contains(&object.id) && object.id != blade)
            .filter(|object| self.is_sewn(object) && !self.is_locked(object))
            .filter(|object| object.shape().is_some() || (object.erasable() && !object.stitch.covers_area()))
            .map(|object| object.id)
            .collect();
        (!others.is_empty()).then_some((blade, others))
    }

    /// Cuts the shapes among `ids` with the one in front of them: each
    /// of the others it lies partly over is in pieces, what's under it
    /// and what isn't, every piece a shape sewn as the one it was cut
    /// from, and the one in front is gone. A shape it lies wholly
    /// over, or not at all, is as it was. Returns what's there now in
    /// place of them; or None, with nothing changed, where it cuts
    /// none of them.
    pub fn cut_by_front(&mut self, ids: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let picked = self.shapes(ids);
        let ((blade_at, blade), behind) = picked.split_last()?;
        let mut cut = false;
        let mut changes: Vec<(ObjectId, Vec<Object>)> = Vec::with_capacity(picked.len());
        for (place, area) in behind {
            let object = &self.objects[*place];
            let (under, beside) = (sound(&area.intersection(blade)), sound(&area.difference(blade)));
            let pieces: Vec<Object> = if under.is_empty() || beside.is_empty() {
                vec![object.clone()]
            } else {
                (under.polygons.iter().chain(&beside.polygons))
                    .filter_map(|part| object.reshaped(&lone(part)))
                    .collect()
            };
            cut |= pieces.len() > 1;
            changes.push((object.id, pieces));
        }
        if !cut {
            return None;
        }
        changes.push((self.objects[*blade_at].id, Vec::new()));
        Some(self.put(changes).into_iter().flatten().collect())
    }

    /// Cuts the lines of the objects among `ids` with the outline of
    /// the shape in front of them (see [`Design::cut_with`]): a shape
    /// whose outline it crosses is that outline, in the pieces between
    /// the crossings, each a line of running stitch in its thread; a
    /// line it crosses is cut there, each piece sewn as the line was;
    /// and the one in front is gone. What it doesn't cross is as it
    /// was. Returns what's there now in place of them; or None, with
    /// nothing changed, where it crosses none of them.
    pub fn cut_outlines(&mut self, ids: &[ObjectId]) -> Option<Vec<ObjectId>> {
        let (blade, others) = self.cut_with(ids)?;
        let edge = self.object(blade)?.shape()?;
        let rings: Vec<&Vec<Point>> = edge.rings().collect();
        let knives: Vec<Vec<Point>> = rings.iter().map(|ring| polyline::closed(ring)).collect();
        let mut cut = false;
        let mut changes: Vec<(ObjectId, Vec<Object>)> = Vec::with_capacity(others.len() + 1);
        for object in others.iter().filter_map(|id| self.object(*id)) {
            let mut pieces: Vec<Object> = Vec::new();
            let mut crossed = false;
            if let Some(area) = object.shape() {
                for ring in area.rings() {
                    for (piece, closed) in cut_ring(ring, &rings) {
                        crossed |= !closed;
                        pieces.extend(Fit::OUTLINE.line(&piece, closed).map(|line| object.as_line(line)));
                    }
                }
            } else {
                pieces.push(object.clone());
                for knife in &knives {
                    let mut next = Vec::with_capacity(pieces.len());
                    for piece in pieces {
                        match piece.cut(knife) {
                            Some(halves) => {
                                crossed = true;
                                next.extend(halves);
                            }
                            None => next.push(piece),
                        }
                    }
                    pieces = next;
                }
            }
            cut |= crossed;
            changes.push((object.id, if crossed { pieces } else { vec![object.clone()] }));
        }
        if !cut {
            return None;
        }
        changes.push((blade, Vec::new()));
        Some(self.put(changes).into_iter().flatten().collect())
    }

    /// A copy of an object `by` mm bigger all round (smaller, when
    /// that's less than none): a new object sewn as the first is, right
    /// under it when it's the bigger and right over it when it's the
    /// smaller. A line that covers no cloth is copied `by` to one side
    /// of itself (to its left as it's drawn, when less than none).
    /// None, of lettering or a photo, or where nothing is left of it
    /// that much smaller.
    pub fn offset_path(&mut self, id: ObjectId, by: f64) -> Option<ObjectId> {
        let place = self.index_of(id)?;
        let object = &self.objects[place];
        if object.lettering.is_some() || matches!(object.stitch, Stitch::Photo(_)) || !by.is_finite() {
            return None;
        }
        let (copy, under) = match object.shape() {
            Some(area) => (object.reshaped(&area.offset(by))?, by > 0.0),
            None => {
                let subpaths: Vec<Subpath> = (object.path.flatten(FLATTEN_TOLERANCE).iter())
                    .filter(|flat| flat.points.len() >= 2)
                    .filter_map(|flat| {
                        Fit::OUTLINE.line(&polyline::offset(&flat.points, by, flat.closed, 2.0), flat.closed)
                    })
                    .collect();
                if subpaths.is_empty() {
                    return None;
                }
                let copy = Object {
                    path: Path { subpaths },
                    start: None,
                    end: None,
                    order: Vec::new(),
                    ..object.clone()
                };
                (copy, false)
            }
        };
        Some(self.put_in(if under { place } else { place + 1 }, copy))
    }

    /// Makes an object sewn along a line the shape that line covers: a
    /// satin drawn as its middle line or its two sides becomes its
    /// column's outline (and is sewn as it was), and a line of running
    /// stitch, a border or a blanket stitch becomes the shape of a line
    /// `width` mm wide (None: 2), sewn as satin where that's a width
    /// satin goes across and as a fill where it's wider. False, of what
    /// is a shape already.
    pub fn outline_stroke(&mut self, id: ObjectId, width: Option<f64>) -> bool {
        let Some(object) = self.object(id) else {
            return false;
        };
        if object.lettering.is_some() {
            return false;
        }
        let made = match &object.stitch {
            Stitch::Satin(satin) if satin.column != SatinColumn::Auto => {
                object.covered().and_then(|area| object.reshaped(&area))
            }
            Stitch::Run(_) | Stitch::Border(_) | Stitch::Blanket(_) => {
                let width = width.unwrap_or(STROKE);
                let lines: Vec<(Vec<Point>, bool)> = (object.path.flatten(FLATTEN_TOLERANCE).into_iter())
                    .map(|flat| (flat.points, flat.closed))
                    .collect();
                let stitch = if width <= defaults::AUTO_SATIN_WIDEST {
                    Stitch::Satin(SatinStitch {
                        column: SatinColumn::Auto,
                        ..SatinStitch::of_width(width)
                    })
                } else {
                    Stitch::Fill(FillStitch::default())
                };
                let line = Object {
                    stitch,
                    start: None,
                    end: None,
                    order: Vec::new(),
                    ..object.clone()
                };
                line.reshaped(&Area::stroke(&lines, width))
            }
            _ => None,
        };
        let Some(made) = made else {
            return false;
        };
        *self.object_mut(id).expect("the object was just read") = made;
        true
    }

    /// Sews an outline round object `id` (see [`Object::outline`]): a
    /// new object in the same layer, sewn after everything else in it.
    /// Its id; or, where the object has that outline already, sewn that
    /// kind of way, that one's. None, of an object that isn't sewn or
    /// has no outline.
    pub fn add_outline(&mut self, id: ObjectId, stitch: Stitch) -> Option<ObjectId> {
        let object = self.object(id)?;
        if !self.is_sewn(object) {
            return None;
        }
        let outline = object.outline(stitch)?;
        let there = (self.objects.iter())
            .find(|o| o.stitch.kind() == outline.stitch.kind() && o.path == outline.path && o.id != id);
        Some(match there {
            Some(there) => there.id,
            None => self.add(outline),
        })
    }

    /// Draws a shape in wherever it's too wide to be sewn as satin: the
    /// strokes it's made of are found, and where one is wider than a
    /// satin's stitches go (12 mm) both its edges are brought toward its
    /// middle until it's that wide, its ends rounded. It's then sewn as
    /// satin, if it wasn't. False, of what isn't a shape, has no strokes to find, or
    /// is nowhere too wide.
    pub fn narrow_to_satin(&mut self, id: ObjectId) -> bool {
        let Some(object) = self.object(id) else {
            return false;
        };
        let Some(area) = object.shape() else {
            return false;
        };
        let found = columns(&area);
        if found.rails.is_empty() || found.widest <= defaults::AUTO_SATIN_WIDEST {
            return false;
        }
        // What's within half that width of the middle of a stroke: a
        // little less, where the strokes then found in it are still
        // wider (they're measured on the slant, where they bend or end).
        let middles: Vec<(Vec<Point>, bool)> = (found.rails.iter())
            .map(|rails| (polyline::simplify(&rails.middle(), 0.01), rails.closed))
            .collect();
        let narrowed = |wide: f64| {
            // (A stroke's middle is found bending off into a corner at
            // its end: it's kept short of the end by what the pen's
            // round end then covers.)
            let pen: Vec<(Vec<Point>, bool)> = (middles.iter())
                .map(|(middle, closed)| {
                    let along = polyline::Measured::new(middle);
                    let short = (wide / 2.0).min(along.length() / 4.0);
                    let line = if *closed {
                        middle.clone()
                    } else {
                        along.slice(short, along.length() - short)
                    };
                    (line, *closed)
                })
                .collect();
            object.reshaped(&area.intersection(&Area::stroke(&pen, wide)))
        };
        let mut wide = defaults::AUTO_SATIN_WIDEST - 0.2;
        let mut made = narrowed(wide);
        for _ in 0..4 {
            let over = made
                .as_ref()
                .map_or(0.0, |made| columns(&made.area()).widest - defaults::AUTO_SATIN_WIDEST);
            if over <= 0.0 || wide <= 1.0 {
                break;
            }
            wide = (wide - over - 0.2).max(1.0);
            made = narrowed(wide);
        }
        let Some(mut made) = made else {
            return false;
        };
        if !matches!(made.stitch, Stitch::Satin(_)) {
            made.stitch = Stitch::Satin(SatinStitch {
                column: SatinColumn::Auto,
                ..SatinStitch::of_width(0.0)
            });
        }
        *self.object_mut(id).expect("the object was just read") = made;
        true
    }

    /// Lays a fill's rows along its shape: the longest stroke found in
    /// it gives the line they follow, from one of its ends to the
    /// other (or, of a stroke that's straight, only their angle). The
    /// rows no longer turn with the shape, if they did. False, of what
    /// isn't a fill of a shape, has no stroke to find, or goes round on
    /// itself: a loop, or a stroke that bends back the way it came (or
    /// nearly: half a ring does), which rows side by side can't follow.
    pub fn follow_shape(&mut self, id: ObjectId) -> bool {
        let Some(object) = self.object(id) else {
            return false;
        };
        if !matches!(object.stitch, Stitch::Fill(_)) || !self.is_sewn(object) || self.is_locked(object) {
            return false;
        }
        let Some(area) = object.shape() else {
            return false;
        };
        let found = columns(&area);
        let Some(rails) = (found.rails.iter())
            .filter(|rails| !rails.closed)
            .max_by(|a, b| a.length().total_cmp(&b.length()))
        else {
            return false;
        };
        // (A stroke's middle is found bending off into a corner at its
        // end: it's read short of the end by half the stroke's width.)
        let middle = polyline::simplify(&rails.middle(), 0.02);
        let along = polyline::Measured::new(&middle);
        let short = (rails.mean_width() / 2.0).min(along.length() / 4.0);
        let line = along.slice(short, along.length() - short);
        let (Some(&first), Some(&last)) = (line.first(), line.last()) else {
            return false;
        };
        let chord = last - first;
        if chord.length() < SHORTEST {
            return false;
        }
        let heading = chord.normalized();
        // How far along the way from end to end each point is, and how
        // far off it.
        // (Nor one that turns too far from that way: rows are no steeper
        // to the line between their ends than about 55 degrees.)
        let turns_back = |pair: &[Point]| {
            let step = pair[1] - pair[0];
            step.dot(heading) <= 0.0 || step.cross(heading).abs() > step.dot(heading) * STEEPEST
        };
        if line.windows(2).any(turns_back) {
            return false;
        }
        let off = (line.iter())
            .map(|&p| (p - first).cross(heading).abs())
            .fold(0.0, f64::max);
        let guide = if off < STRAIGHT {
            None
        } else {
            match Fit::DRAWN.line(&line, false) {
                Some(fitted) => Some(Path { subpaths: vec![fitted] }),
                None => return false,
            }
        };
        let Some(Stitch::Fill(fill)) = self.object_mut(id).map(|object| &mut object.stitch) else {
            return false;
        };
        if guide.is_none() {
            fill.angle = chord.angle().to_degrees();
        }
        fill.guide = guide;
        fill.turning = false;
        true
    }

    /// The strokes found in an object that can be broken into satin
    /// columns, each one's two sides: a shape's, or lettering's, sewn
    /// and not locked; of a satin whose joins are set by hand, those of
    /// each part it's cut into at them, as it's sewn (see
    /// [`crate::stitch::columns::columns_joined`]). None, of what's sewn
    /// along a line, of a photo, and of a satin that's one column
    /// already (along its line, or between its two sides).
    fn strokes(&self, id: ObjectId) -> Option<(&Object, Vec<crate::stitch::satin::Rails>)> {
        let object = self.object(id)?;
        if !self.is_sewn(object) || self.is_locked(object) {
            return None;
        }
        let joins = match &object.stitch {
            Stitch::Photo(_) => return None,
            Stitch::Satin(satin) if satin.column != SatinColumn::Auto => return None,
            Stitch::Satin(satin) => satin.joins_at(),
            _ => Vec::new(),
        };
        let found = columns_joined(&object.covered()?, &joins);
        (!found.rails.is_empty()).then_some((object, found.rails))
    }

    /// How many satin columns an object would be broken into (see
    /// [`Design::break_into_columns`]). None, of what has none to find.
    pub fn columns_in(&self, id: ObjectId) -> usize {
        self.strokes(id).map_or(0, |(_, rails)| rails.len())
    }

    /// Breaks a shape, or lettering, into the satin columns it's sewn
    /// as: each stroke found in it becomes an object, a satin between
    /// its two sides, to be put in order, cut after, started and ended
    /// and sewn in a thread of its own. Where its joins are set by hand
    /// (a letter's too), it's cut at them, each column between two of
    /// them one of these, running on over them as it's sewn. They're in
    /// a group by the object's name, each by that name and its number,
    /// the first of them the object there was, and in the order its
    /// parts were asked for (see [`Object::order`]) where they were.
    /// Lettering is no longer its words. None, of what has no strokes
    /// to find (see [`Design::columns_in`]).
    pub fn break_into_columns(&mut self, id: ObjectId) -> Option<Vec<ObjectId>> {
        let (object, rails) = self.strokes(id)?;
        let stitch = match &object.stitch {
            // (Each one column: it has no joins of its own.)
            Stitch::Satin(satin) => SatinStitch {
                column: SatinColumn::Rails,
                joins: Vec::new(),
                ..satin.clone()
            },
            _ => SatinStitch::between_rails(),
        };
        let mut pieces: Vec<Object> = (rails.iter())
            .filter_map(|rails| {
                let side = |points: &Vec<Point>| {
                    let points = if rails.closed {
                        &points[..points.len().saturating_sub(1)]
                    } else {
                        &points[..]
                    };
                    Fit::OUTLINE.line(points, rails.closed)
                };
                Some(Object {
                    path: Path {
                        subpaths: vec![side(&rails.a)?, side(&rails.b)?],
                    },
                    fill_rule: FillRule::default(),
                    stitch: Stitch::Satin(stitch.clone()),
                    start: None,
                    end: None,
                    order: Vec::new(),
                    lettering: None,
                    outlined: None,
                    ..object.clone()
                })
            })
            .collect();
        if pieces.is_empty() {
            return None;
        }
        // Those the object's order names, in the order it names them,
        // in the places they have among the rest.
        let covers: Vec<Option<Area>> = pieces.iter().map(Object::covered).collect();
        let far = |k: usize, at: Point| -> f64 {
            let Some(area) = &covers[k] else { return f64::INFINITY };
            if area.contains(at) {
                return 0.0;
            }
            (area.rings())
                .filter_map(|ring| polyline::nearest(&polyline::closed(ring), at))
                .map(|near| near.distance)
                .fold(f64::INFINITY, f64::min)
        };
        let mut named: Vec<Option<usize>> = vec![None; pieces.len()];
        for (place, at) in object.order.iter().enumerate() {
            let nearest = (0..pieces.len())
                .filter(|k| named[*k].is_none())
                .map(|k| (k, far(k, *at)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = nearest.filter(|(_, far)| *far <= crate::plan::PART_REACH) {
                named[k] = Some(place);
            }
        }
        let places: Vec<usize> = (0..pieces.len()).filter(|k| named[*k].is_some()).collect();
        let mut asked = places.clone();
        asked.sort_by_key(|k| named[*k]);
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        for (place, k) in places.into_iter().zip(asked) {
            order[place] = k;
        }
        let mut taken: Vec<Option<Object>> = pieces.drain(..).map(Some).collect();
        let mut pieces: Vec<Object> = order.into_iter().filter_map(|k| taken[k].take()).collect();
        if pieces.len() > 1 && !object.name.is_empty() {
            for (k, piece) in pieces.iter_mut().enumerate() {
                piece.name = format!("{} {}", object.name, k + 1);
            }
        }
        let ids = self.put_apart(id, pieces);
        (!ids.is_empty()).then_some(ids)
    }

    /// Breaks an appliqué into its three steps, each an object that can
    /// be changed on its own: the line that shows where the cloth goes,
    /// the zigzag that tacks it down, and the satin that covers its
    /// edge, with the machine stopped after the first and the second as
    /// it was. None, of what isn't an appliqué.
    pub fn break_apart(&mut self, id: ObjectId) -> Option<Vec<ObjectId>> {
        let object = self.object(id)?;
        let Stitch::Applique(applique) = &object.stitch else {
            return None;
        };
        let mut edge = Fit::OUTLINE.outline(&object.area());
        if edge.is_empty() {
            return None;
        }
        // (Sewn round, each line from where it starts.)
        for line in &mut edge.subpaths {
            line.closed = true;
        }
        let step = |stitch: Stitch| Object {
            path: edge.clone(),
            fill_rule: FillRule::default(),
            stitch,
            start: None,
            end: None,
            order: Vec::new(),
            ..object.clone()
        };
        let width = applique.cover();
        // (The cover moved in or out of the edge is a satin along the
        // line it's sewn about.)
        let shift = applique.shift();
        let covered = if shift.abs() > 1e-9 {
            let mut moved = Fit::OUTLINE.outline(&object.area().offset_sharp(-shift));
            for line in &mut moved.subpaths {
                line.closed = true;
            }
            moved
        } else {
            edge.clone()
        };
        let tack = SatinStitch {
            spacing: Some(crate::stitch::applique::TACK_SPACING),
            style: SatinStyle::Zigzag,
            underlay: Some(Default::default()),
            short_stitches: Some(false),
            ..SatinStitch::of_width(crate::stitch::applique::TACK_WIDTH)
        };
        let cover = SatinStitch {
            spacing: applique.spacing,
            underlay: Some(crate::model::SatinUnderlay {
                center: applique.underlay.unwrap_or(true),
                edge: false,
                zigzag: false,
            }),
            ..SatinStitch::of_width(width)
        };
        let (trim, stop) = (object.trim_after, object.stop_after);
        let pieces = vec![
            step(Stitch::Run(RunStitch::default())),
            step(Stitch::Satin(tack)),
            Object {
                path: covered,
                ..step(Stitch::Satin(cover))
            },
        ];
        let ids = self.put(vec![(id, pieces)]).pop()?;
        for (k, &piece) in ids.iter().enumerate() {
            let last = k + 1 == ids.len();
            let object = self.object_mut(piece)?;
            object.stop_after = if last { stop } else { true };
            object.trim_after = last && trim;
        }
        Some(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::model::{AppliqueStitch, Color, Lettering, SatinUnderlay};
    use crate::plan::plan;

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);
    const RED: Color = Color::rgb(0xc8, 0x20, 0x2c);

    fn square(x: f64, y: f64, side: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + side, y + side)))
    }

    fn fill(path: Path, thread: Color) -> Object {
        Object::new(path, Stitch::Fill(FillStitch::default()), thread)
    }

    fn run(path: Path) -> Object {
        Object::new(path, Stitch::Run(RunStitch::default()), NAVY)
    }

    #[test]
    fn a_sliver_between_two_fills_is_filled_from_the_one_sewn_after() {
        use crate::checks::{Problem, check};
        let gaps = |d: &Design| -> Vec<ObjectId> {
            (check(d, &plan(d)).iter())
                .filter(|issue| matches!(issue.problem, Problem::Gap { .. }))
                .filter_map(|issue| issue.object)
                .collect()
        };
        // Two squares side by side, 0.6 mm of cloth between them.
        let mut d = Design::new("t");
        let first = d.add(fill(Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 10.0))), NAVY));
        let second = d.add(fill(Path::rect(Rect::new(pt(0.6, -10.0), pt(20.6, 10.0))), RED));
        assert_eq!(gaps(&d), [second]);
        let before = d.clone();
        // Nothing's to fill from the one sewn first, nor of what isn't
        // a fill, isn't there or is locked.
        assert!(!d.close_gaps(first));
        assert!(!d.close_gaps(ObjectId(99)));
        d.object_mut(second).unwrap().locked = true;
        assert!(!d.close_gaps(second));
        d.object_mut(second).unwrap().locked = false;
        assert_eq!(d, before);

        // Filled: the second reaches the first's edge and no further
        // (the sliver was 0.6 by 20 mm), it's the object it was in the
        // thread and stitch it had, the first is as it was, and nothing's
        // said of a gap.
        assert!(d.close_gaps(second));
        let (was, now) = (before.object(second).unwrap(), d.object(second).unwrap());
        let added = now.area().area() - was.area().area();
        assert!((11.0..13.5).contains(&added), "{added}");
        let bounds = now.area().bounds();
        assert!((-0.1..=0.0).contains(&bounds.min.x), "{bounds:?}");
        assert!(
            (bounds.max.x - 20.6).abs() < 0.05 && (bounds.height() - 20.0).abs() < 0.1,
            "{bounds:?}"
        );
        assert_eq!(
            (now.id, now.thread, &now.stitch, &now.name),
            (was.id, was.thread, &was.stitch, &was.name)
        );
        assert_eq!(d.object(first), before.object(first));
        assert_eq!(gaps(&d), []);
        // Again, there's nothing to fill.
        assert!(!d.close_gaps(second));

        // Further apart than a sliver is, they're simply apart.
        let mut apart = Design::new("t");
        apart.add(fill(Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 10.0))), NAVY));
        let far = apart.add(fill(Path::rect(Rect::new(pt(3.0, -10.0), pt(23.0, 10.0))), RED));
        assert!(!apart.close_gaps(far));
        // Beside a curve: a circle 0.5 mm off a square's side has no
        // stretch of sliver long enough to be said, and what's filled
        // is small.
        let mut round = Design::new("t");
        round.add(fill(Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 10.0))), NAVY));
        let circle = round.add(fill(Path::circle(pt(10.5, 0.0), 10.0), RED));
        let had = round.object(circle).unwrap().area().area();
        if round.close_gaps(circle) {
            let has = round.object(circle).unwrap().area().area();
            assert!(has - had < 3.0, "{}", has - had);
        }
    }

    #[test]
    fn an_issue_ignored_is_kept_with_the_design_until_its_restored() {
        let mut d = Design::new("t");
        let square = d.add(fill(Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 10.0))), NAVY));
        let other = d.add(fill(Path::rect(Rect::new(pt(0.6, -10.0), pt(20.6, 10.0))), RED));
        assert!(!d.ignores(Some(other), "gap"));
        assert!(d.ignore_issue(Some(other), "gap"));
        assert!(d.ignores(Some(other), "gap"));
        // Of that kind about that object alone; once.
        assert!(!d.ignores(Some(square), "gap") && !d.ignores(Some(other), "dense") && !d.ignores(None, "gap"));
        assert!(!d.ignore_issue(Some(other), "gap"));
        // One about the design as a whole; none about what isn't there.
        assert!(d.ignore_issue(None, "outside_hoop"));
        assert!(!d.ignore_issue(Some(ObjectId(99)), "gap"));
        assert_eq!(d.ignored.len(), 2);
        // The design's file keeps them, and says nothing with none.
        let read = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(read.ignored, d.ignored);
        let svg = crate::io::design_to_svg(&d);
        let options = crate::io::SvgOptions::default();
        let (opened, _) = crate::io::design_from_svg(svg.as_bytes(), "t", &options).unwrap();
        assert_eq!(opened.ignored, d.ignored);
        assert!(!Design::new("t").to_json().contains("ignored"));
        // Restored, it's told of again.
        assert!(d.restore_issue(Some(other), "gap"));
        assert!(!d.restore_issue(Some(other), "gap"));
        assert!(!d.ignores(Some(other), "gap") && d.ignores(None, "outside_hoop"));
        // What was ignored of an object that's gone is forgotten when
        // the next is.
        assert!(d.ignore_issue(Some(other), "gap"));
        d.objects.retain(|object| object.id != other);
        assert!(d.ignore_issue(Some(square), "dense"));
        assert!(d.ignored.iter().all(|ignored| ignored.object != Some(other)));
    }

    /// Two squares 20 mm a side, the red one over a corner of the navy.
    fn two() -> (Design, ObjectId, ObjectId) {
        let mut d = Design::new("two");
        let back = d.add(fill(square(0.0, 0.0, 20.0), NAVY));
        let front = d.add(fill(square(10.0, 10.0, 20.0), RED));
        (d, back, front)
    }

    fn covers(d: &Design, id: ObjectId) -> f64 {
        d.object(id).unwrap().area().area()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.5
    }

    #[test]
    fn two_shapes_are_made_one_or_cut_from_each_other() {
        let made = |how: Pathfinder| {
            let (mut d, back, front) = two();
            let left = d.pathfinder(&[front, back], how).unwrap();
            assert_eq!(d.objects.len(), left.len(), "{how:?}");
            (d, left, back, front)
        };
        let (d, left, _, front) = made(Pathfinder::Unite);
        assert_eq!(left, vec![front]);
        assert!(near(covers(&d, front), 700.0) && d.objects[0].thread == RED);
        // (An outline in a handful of points, not hundreds.)
        assert!(d.objects[0].path.subpaths[0].segments.len() <= 9);
        let (d, left, back, _) = made(Pathfinder::MinusFront);
        assert!(left == vec![back] && near(covers(&d, back), 300.0) && d.objects[0].thread == NAVY);
        let (d, left, _, front) = made(Pathfinder::MinusBack);
        assert!(left == vec![front] && near(covers(&d, front), 300.0));
        let (d, left, _, front) = made(Pathfinder::Intersect);
        assert!(left == vec![front] && near(covers(&d, front), 100.0));
        let (d, left, _, front) = made(Pathfinder::Exclude);
        assert!(left == vec![front] && near(covers(&d, front), 600.0));
        assert_eq!(d.objects[0].area().polygons.len(), 2);
        let (d, left, back, front) = made(Pathfinder::Trim);
        assert_eq!(left, vec![back, front]);
        assert!(near(covers(&d, back), 300.0) && near(covers(&d, front), 400.0));
        let (d, left, back, _) = made(Pathfinder::Crop);
        assert!(left == vec![back] && near(covers(&d, back), 100.0) && d.objects[0].thread == NAVY);
    }

    #[test]
    fn shapes_are_divided_where_they_overlap_and_merged_by_thread() {
        let (mut d, back, front) = two();
        let parts = d.pathfinder(&[back, front], Pathfinder::Divide).unwrap();
        assert_eq!(parts.len(), 3);
        // What was the navy square's alone, then the red's two parts:
        // the overlap is the topmost's.
        let got: Vec<(Color, f64)> = d.objects.iter().map(|o| (o.thread, o.area().area())).collect();
        assert_eq!(got[0].0, NAVY);
        assert!(near(got[0].1, 300.0));
        assert!(got[1..].iter().all(|(thread, _)| *thread == RED));
        let mut reds = [got[1].1, got[2].1];
        reds.sort_by(f64::total_cmp);
        assert!(near(reds[0], 100.0) && near(reds[1], 300.0), "{reds:?}");
        assert_eq!((d.objects[0].id, d.objects[1].id), (back, front));

        // Merged, two threads stay two shapes and one thread is one.
        let (mut d, back, front) = two();
        assert_eq!(d.pathfinder(&[back, front], Pathfinder::Merge).unwrap().len(), 2);
        let (mut d, back, front) = two();
        d.object_mut(front).unwrap().thread = NAVY;
        assert_eq!(d.pathfinder(&[back, front], Pathfinder::Merge), Some(vec![front]));
        assert!(near(covers(&d, front), 700.0));
    }

    #[test]
    fn outlines_are_cut_where_they_cross() {
        let (mut d, back, front) = two();
        let lines = d.pathfinder(&[back, front], Pathfinder::Outline).unwrap();
        assert_eq!(lines.len(), 4);
        assert!(
            d.objects
                .iter()
                .all(|o| matches!(o.stitch, Stitch::Run(_)) && !o.path.is_closed())
        );
        let long: Vec<f64> = (d.objects.iter())
            .map(|o| polyline::length(&o.path.flatten(0.01)[0].points))
            .collect();
        assert!(long.iter().all(|&l| near(l, 20.0) || near(l, 60.0)), "{long:?}");
        assert_eq!((d.objects[0].thread, d.objects[3].thread), (NAVY, RED));
        // One shape alone is its own outline, whole.
        let mut d = Design::new("one");
        let one = d.add(fill(Path::circle(Point::ZERO, 10.0), NAVY));
        assert_eq!(d.pathfinder(&[one], Pathfinder::Outline), Some(vec![one]));
        assert!(d.objects[0].path.is_closed());
        assert!(d.pathfinder(&[one], Pathfinder::Unite).is_none());
    }

    #[test]
    fn what_isnt_a_shape_or_cant_be_touched_is_left_out() {
        let (mut d, back, front) = two();
        let line = d.add(run(Path::line(pt(0.0, 5.0), pt(40.0, 5.0))));
        let mut words = fill(square(5.0, 5.0, 20.0), RED);
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        let before = d.clone();
        assert!(d.pathfinder(&[back, line, words], Pathfinder::Unite).is_none());
        d.object_mut(front).unwrap().locked = true;
        assert!(d.pathfinder(&[back, front], Pathfinder::Unite).is_none());
        d.object_mut(front).unwrap().locked = false;
        d.object_mut(front).unwrap().hidden = true;
        assert!(d.pathfinder(&[back, front], Pathfinder::Unite).is_none());
        d.object_mut(front).unwrap().hidden = false;
        assert_eq!(d, before);
        // Shapes that don't overlap have nothing in common to be left.
        let far = d.add(fill(square(100.0, 0.0, 5.0), RED));
        assert!(d.pathfinder(&[back, far], Pathfinder::Intersect).is_none());
        assert_eq!(d.objects.len(), 5);
        // All four are still there after the others, in their order.
        assert_eq!(
            d.pathfinder(&[back, front, line, words, far], Pathfinder::Unite),
            Some(vec![far])
        );
        let ids: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(ids, vec![line, words, far]);
    }

    #[test]
    fn the_shapes_there_are_to_work_on_are_said_from_the_back() {
        let (mut d, back, front) = two();
        let line = d.add(run(Path::line(pt(0.0, 5.0), pt(40.0, 5.0))));
        let mut words = fill(square(5.0, 5.0, 20.0), RED);
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        let far = d.add(fill(square(100.0, 0.0, 5.0), RED));
        // Not the line, nor the lettering; in the order they're sewn,
        // however they're given.
        assert_eq!(d.shapes_of(&[far, words, line, front, back]), vec![back, front, far]);
        assert_eq!(d.shapes_of(&[line, words, ObjectId(99)]), vec![]);
        // Nor what's locked, nor what's hidden.
        d.object_mut(front).unwrap().locked = true;
        d.object_mut(far).unwrap().hidden = true;
        assert_eq!(d.shapes_of(&[back, front, far]), vec![back]);
    }

    #[test]
    fn the_shape_builder_joins_the_parts_gone_over_or_takes_them_away() {
        let (mut d, back, front) = two();
        let regions = d.regions(&[back, front]);
        assert_eq!(regions.len(), 3);
        let overlap = regions.iter().find(|r| r.area.contains(pt(15.0, 15.0))).unwrap();
        assert!(overlap.owner == front && near(overlap.area.area(), 100.0));
        assert!(!overlap.outline().is_empty());
        // From the navy square's own part into the overlap: one navy
        // shape, the whole square, and the red left with the rest.
        let built = d.build(&[back, front], &[pt(5.0, 5.0), pt(15.0, 15.0)], false).unwrap();
        let shape = built.shape.unwrap();
        assert_eq!(built.left, vec![front]);
        assert!(d.object(back).is_none());
        assert!(near(covers(&d, shape), 400.0) && d.object(shape).unwrap().thread == NAVY);
        assert!(near(covers(&d, front), 300.0));
        // Over the red, where the overlap was the red's.
        assert_eq!(d.objects.last().unwrap().id, shape);

        // A tap on the overlap takes it out of both.
        let (mut d, back, front) = two();
        let built = d.build(&[back, front], &[pt(15.0, 15.0)], true).unwrap();
        assert_eq!((built.shape, &built.left), (None, &vec![back, front]));
        assert!(near(covers(&d, back), 300.0) && near(covers(&d, front), 300.0));
        // And one on a part alone makes that part a shape of its own.
        let (mut d, back, front) = two();
        let built = d.build(&[back, front], &[pt(15.0, 15.0)], false).unwrap();
        assert_eq!(d.objects.len(), 3);
        assert!(near(covers(&d, built.shape.unwrap()), 100.0));
        assert!(d.build(&[back, front], &[pt(-50.0, 0.0)], false).is_none());
    }

    #[test]
    fn a_fills_rows_are_laid_along_its_shape() {
        let mut d = Design::new("along");
        let rows = |d: &Design, id: ObjectId| match &d.object(id).unwrap().stitch {
            Stitch::Fill(f) => (f.angle, f.guide.clone(), f.turning),
            _ => panic!("a fill"),
        };
        // A straight bar at a slant: only the angle it's at.
        let bar = Path::polyline(&[pt(0.0, 0.0), pt(50.0, 20.0), pt(46.0, 30.0), pt(-4.0, 10.0)], true);
        let bar = d.add(Object::new(
            bar,
            Stitch::Fill(FillStitch {
                turning: true,
                ..FillStitch::default()
            }),
            NAVY,
        ));
        assert!(d.follow_shape(bar));
        let (angle, guide, turning) = rows(&d, bar);
        let slant = 20.0f64.atan2(50.0).to_degrees();
        assert!(
            ((angle - slant).rem_euclid(180.0)).min((slant - angle).rem_euclid(180.0)) < 0.5,
            "{angle}"
        );
        assert!(guide.is_none() && !turning);
        // A band that bows: a line down its middle, from end to end.
        let bow = Path::from_svg("M 0 60 C 26 45 56 45 76 60 L 76 74 C 56 60 26 60 0 74 Z").unwrap();
        let bow = d.add(Object::new(
            bow,
            Stitch::Fill(FillStitch {
                underlay: Some(crate::model::FillUnderlay::NONE),
                ..FillStitch::default()
            }),
            RED,
        ));
        assert!(d.follow_shape(bow));
        let (_, guide, _) = rows(&d, bow);
        let line = guide.unwrap().flatten(0.05).remove(0).points;
        let (first, last, middle) = (line[0], line[line.len() - 1], line[line.len() / 2]);
        assert!(
            first.x.min(last.x) < 12.0 && first.x.max(last.x) > 64.0,
            "{first:?} {last:?}"
        );
        assert!((first.y - 65.0).abs() < 2.5 && (last.y - 65.0).abs() < 2.5 && (middle.y - 56.0).abs() < 1.5);
        // It's sewn along it: its stitches lean with the bow, up at one
        // end and down at the other.
        let sewn = plan(&d);
        let leans = |from: f64, to: f64| -> f64 {
            let steps: Vec<f64> = (sewn.blocks[1].runs.iter())
                .flat_map(|r| r.points.windows(2))
                .filter(|pair| pair[0].x > from && pair[0].x < to && pair[0].distance(pair[1]) > 2.0)
                .map(|pair| ((pair[1].y - pair[0].y) / (pair[1].x - pair[0].x)).atan())
                .collect();
            steps.iter().sum::<f64>() / steps.len() as f64
        };
        assert!(
            leans(8.0, 20.0) < -0.2 && leans(56.0, 68.0) > 0.2 && leans(34.0, 42.0).abs() < 0.1,
            "{} {} {} {first:?} {last:?} {middle:?}",
            leans(8.0, 20.0),
            leans(56.0, 68.0),
            leans(34.0, 42.0)
        );

        // Half a ring turns too far for rows to follow, and a ring goes
        // round; what isn't a fill has no rows.
        let arch = Path::from_svg("M -30 0 A 30 30 0 0 1 30 0 L 14 0 A 14 14 0 0 0 -14 0 Z").unwrap();
        let arch = d.add(fill(arch, NAVY));
        let mut ring = Path::circle(pt(0.0, -80.0), 20.0);
        ring.subpaths.extend(Path::circle(pt(0.0, -80.0), 12.0).subpaths);
        let ring = d.add(Object {
            fill_rule: FillRule::EvenOdd,
            ..fill(ring, NAVY)
        });
        let line = d.add(run(Path::line(pt(0.0, 0.0), pt(10.0, 0.0))));
        let before = d.clone();
        let done = [d.follow_shape(arch), d.follow_shape(ring), d.follow_shape(line)];
        assert_eq!(done, [false; 3]);
        assert_eq!(d, before);
    }

    #[test]
    fn a_knife_cuts_a_shape_right_across_and_a_line_where_it_crosses() {
        let mut d = Design::new("cut");
        let shape = d.add(fill(square(0.0, 0.0, 20.0), NAVY));
        let line = d.add(run(Path::line(pt(-5.0, 25.0), pt(25.0, 25.0))));
        let ring = d.add(run(Path::circle(pt(50.0, 10.0), 10.0)));
        // Part of the way in cuts nothing.
        assert!(d.cut(&[pt(10.0, -5.0), pt(10.0, 12.0)], &[]).is_none());
        let pieces = d.cut(&[pt(10.0, -5.0), pt(10.0, 30.0)], &[]).unwrap();
        assert_eq!(pieces.len(), 4);
        assert_eq!((pieces[0], pieces[2]), (shape, line));
        let halves = [covers(&d, pieces[0]), covers(&d, pieces[1])];
        assert!(near(halves[0], 200.0) && near(halves[1], 200.0), "{halves:?}");
        // The halves meet where the knife went.
        let edges: Vec<Rect> = pieces[..2].iter().map(|&id| d.object(id).unwrap().bounds()).collect();
        let gap = (edges[0].max.x.min(edges[1].max.x) - 10.0).abs();
        assert!(gap < 0.02, "{gap}");
        let ends: Vec<Rect> = pieces[2..].iter().map(|&id| d.object(id).unwrap().bounds()).collect();
        assert!((ends[0].width() - 15.0).abs() < 1e-6 && (ends[1].width() - 15.0).abs() < 1e-6);
        // A ring cut once is opened, and cut twice is two lines.
        let before = d.objects.len();
        assert_eq!(d.cut(&[pt(50.0, 10.0), pt(50.0, -5.0)], &[ring]), Some(vec![ring]));
        assert!(!d.object(ring).unwrap().path.is_closed() && d.objects.len() == before);
        let mut d = Design::new("ring");
        let ring = d.add(run(Path::circle(pt(50.0, 10.0), 10.0)));
        assert_eq!(d.cut(&[pt(50.0, 25.0), pt(50.0, -5.0)], &[]).unwrap().len(), 2);
        assert_eq!(d.objects[0].id, ring);
    }

    #[test]
    fn separate_pieces_are_taken_apart_with_their_holes() {
        let mut d = Design::new("release");
        let mut path = square(0.0, 0.0, 20.0);
        path.subpaths.extend(square(5.0, 5.0, 10.0).subpaths);
        path.subpaths.extend(Path::circle(pt(40.0, 10.0), 8.0).subpaths);
        let mut both = fill(path, NAVY);
        both.fill_rule = FillRule::EvenOdd;
        let both = d.add(both);
        let whole = d.add(fill(square(0.0, 40.0, 10.0), RED));
        let mut lines = Path::line(pt(0.0, 60.0), pt(10.0, 60.0));
        lines
            .subpaths
            .extend(Path::line(pt(0.0, 62.0), pt(10.0, 62.0)).subpaths);
        let lines = d.add(run(lines));
        let apart = d.release(both).unwrap();
        assert_eq!((apart.len(), apart[0]), (2, both));
        let frame = d.object(both).unwrap();
        assert_eq!(frame.path.subpaths.len(), 2);
        assert!(near(frame.area().area(), 300.0));
        // The disc is still the curves it was drawn as.
        assert_eq!(d.object(apart[1]).unwrap().path, Path::circle(pt(40.0, 10.0), 8.0));
        assert!(d.release(whole).is_none());
        assert_eq!(d.release(lines).unwrap().len(), 2);
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order[..3], [both, apart[1], whole]);
    }

    #[test]
    fn a_shape_is_taken_apart_line_by_line_and_a_hole_is_a_shape() {
        let mut d = Design::new("lines");
        let mut ring = square(0.0, 0.0, 20.0);
        ring.subpaths.extend(square(5.0, 5.0, 10.0).subpaths);
        let mut ring = fill(ring, NAVY);
        ring.fill_rule = FillRule::EvenOdd;
        let ring = d.add(ring);
        let whole = d.add(fill(square(0.0, 40.0, 10.0), RED));
        // A ring is one piece, and two lines.
        assert_eq!((d.comes_apart(ring, true), d.comes_apart(ring, false)), (0, 2));
        assert_eq!((d.comes_apart(whole, true), d.comes_apart(whole, false)), (0, 0));
        assert!(d.release(ring).is_none() && d.break_lines(whole).is_none());
        let apart = d.break_lines(ring).unwrap();
        assert_eq!((apart.len(), apart[0]), (2, ring));
        assert!(near(covers(&d, apart[0]), 400.0) && near(covers(&d, apart[1]), 100.0));
        assert!(
            d.objects[..2]
                .iter()
                .all(|o| o.thread == NAVY && o.path.subpaths.len() == 1)
        );
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, vec![ring, apart[1], whole]);
        // Lettering is left as it is.
        let mut words = fill(ring_of_two(), RED);
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        assert!(d.break_lines(words).is_none() && d.comes_apart(words, false) == 0);
    }

    /// Two squares apart, drawn as one path.
    fn ring_of_two() -> Path {
        let mut path = square(60.0, 0.0, 10.0);
        path.subpaths.extend(square(80.0, 0.0, 10.0).subpaths);
        path
    }

    #[test]
    fn objects_are_made_one_with_the_lines_of_them_all() {
        // Two shapes apart: one, in front, covering what both did.
        let mut d = Design::new("combine");
        let back = d.add(fill(square(0.0, 0.0, 20.0), NAVY));
        let front = d.add(fill(square(40.0, 0.0, 20.0), RED));
        let line = d.add(run(Path::line(pt(0.0, 30.0), pt(10.0, 30.0))));
        let other = d.add(run(Path::line(pt(0.0, 32.0), pt(10.0, 32.0))));
        assert_eq!(d.combinable(&[other, front, back]), vec![back, front, other]);
        assert_eq!(d.combine(&[back, front]), Some(front));
        assert!(d.object(back).is_none());
        let one = d.object(front).unwrap();
        assert_eq!((one.path.subpaths.len(), one.thread), (2, RED));
        assert!(near(one.area().area(), 800.0));
        // Lines too: one object sewn along both.
        assert_eq!(d.combine(&[line, other]), Some(other));
        let lines = d.object(other).unwrap();
        assert!(matches!(lines.stitch, Stitch::Run(_)) && lines.path.subpaths.len() == 2);
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, vec![front, other]);
        // And taken apart line by line again, they're as many as before.
        assert_eq!(d.break_lines(front).unwrap().len(), 2);
        // One alone isn't made one of, nor is lettering or what's locked.
        let before = d.clone();
        assert!(d.combine(&[other]).is_none());
        let mut words = fill(square(5.0, 5.0, 20.0), RED);
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        assert!(d.combine(&[other, words]).is_none());
        d.remove(words);
        assert_eq!(d.objects, before.objects);
    }

    #[test]
    fn shapes_made_one_cover_what_each_covered_whatever_their_rules() {
        // A ring under even-odd, and two squares that overlap, one
        // shape under non-zero.
        let mut d = Design::new("rules");
        let mut ring = square(0.0, 0.0, 20.0);
        ring.subpaths.extend(square(5.0, 5.0, 10.0).subpaths);
        let mut ring = fill(ring, NAVY);
        ring.fill_rule = FillRule::EvenOdd;
        let ring = d.add(ring);
        let mut both = square(40.0, 0.0, 20.0);
        both.subpaths.extend(square(50.0, 10.0, 20.0).subpaths);
        let both = d.add(fill(both, RED));
        assert!(near(covers(&d, ring), 300.0) && near(covers(&d, both), 700.0));
        assert_eq!(d.combine(&[ring, both]), Some(both));
        let one = d.object(both).unwrap();
        assert_eq!(one.fill_rule, FillRule::EvenOdd);
        assert!(near(one.area().area(), 1000.0), "{}", one.area().area());
    }

    #[test]
    fn the_shape_in_front_cuts_those_behind_it_in_pieces() {
        let (mut d, back, front) = two();
        let far = d.add(fill(square(100.0, 0.0, 5.0), RED));
        // Not what's in front of it, nor what it doesn't lie over.
        let before = d.clone();
        assert!(d.cut_by_front(&[back, far]).is_none() && d.cut_by_front(&[front]).is_none());
        assert_eq!(d, before);
        let pieces = d.cut_by_front(&[back, front]).unwrap();
        assert_eq!((pieces.len(), pieces[0]), (2, back));
        assert!(d.object(front).is_none());
        assert!(near(covers(&d, pieces[0]), 100.0) && near(covers(&d, pieces[1]), 300.0));
        assert!(pieces.iter().all(|id| d.object(*id).unwrap().thread == NAVY));
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, vec![pieces[0], pieces[1], far]);
        // A shape it lies wholly over is as it was, and one beside it.
        let mut d = Design::new("over");
        let small = d.add(fill(square(4.0, 4.0, 4.0), NAVY));
        let cut = d.add(fill(square(-10.0, 0.0, 20.0), NAVY));
        let beside = d.add(fill(square(100.0, 0.0, 5.0), NAVY));
        let blade = d.add(fill(square(0.0, 0.0, 20.0), RED));
        let was = d.object(small).unwrap().path.clone();
        let left = d.cut_by_front(&[small, cut, beside, blade]).unwrap();
        assert_eq!(left.len(), 4);
        assert_eq!((left[0], left[1], left[3]), (small, cut, beside));
        assert_eq!(d.object(small).unwrap().path, was);
    }

    #[test]
    fn the_outline_of_the_shape_in_front_cuts_the_lines_of_the_others() {
        let (mut d, back, front) = two();
        // A line right across the one in front, and one that misses it.
        let across = d.add(run(Path::line(pt(-5.0, 25.0), pt(40.0, 25.0))));
        let missed = d.add(run(Path::line(pt(-5.0, 50.0), pt(40.0, 50.0))));
        assert_eq!(
            d.cut_with(&[missed, across, front, back]),
            Some((front, vec![back, across, missed]))
        );
        assert!(d.cut_with(&[across, missed]).is_none() && d.cut_with(&[front]).is_none());
        let before = d.clone();
        assert!(d.cut_outlines(&[front, missed]).is_none());
        assert_eq!(d, before);
        let left = d.cut_outlines(&[back, front, across, missed]).unwrap();
        assert!(d.object(front).is_none());
        // The shape's outline in two, the line in three, the other whole.
        assert_eq!(left.len(), 6);
        assert_eq!((left[0], left[2], left[5]), (back, across, missed));
        assert!(
            d.objects
                .iter()
                .all(|o| matches!(o.stitch, Stitch::Run(_)) && o.thread == NAVY)
        );
        let long = |id: ObjectId| polyline::length(&d.object(id).unwrap().path.flatten(0.01)[0].points);
        let outline: Vec<f64> = left[..2].iter().map(|id| long(*id)).collect();
        assert!(outline.iter().all(|&l| near(l, 20.0) || near(l, 60.0)), "{outline:?}");
        let line: Vec<f64> = left[2..5].iter().map(|id| long(*id)).collect();
        assert!(
            near(line[0], 15.0) && near(line[1], 20.0) && near(line[2], 10.0),
            "{line:?}"
        );
        assert!(near(long(missed), 45.0));
    }

    #[test]
    fn a_copy_is_made_bigger_or_smaller_all_round() {
        let mut d = Design::new("offset");
        let shape = d.add(fill(square(0.0, 0.0, 20.0), NAVY));
        let bigger = d.offset_path(shape, 2.0).unwrap();
        // 24 mm across, its corners round.
        let round = 576.0 - (4.0 - std::f64::consts::PI) * 4.0;
        assert!(near(covers(&d, bigger), round), "{}", covers(&d, bigger));
        let smaller = d.offset_path(shape, -2.0).unwrap();
        assert!(near(covers(&d, smaller), 256.0));
        let order: Vec<ObjectId> = d.objects.iter().map(|o| o.id).collect();
        assert_eq!(order, vec![bigger, shape, smaller]);
        assert!(d.offset_path(shape, -15.0).is_none());
        let line = d.add(run(Path::line(pt(0.0, 50.0), pt(10.0, 50.0))));
        let beside = d.offset_path(line, 2.0).unwrap();
        let other = d.offset_path(line, -2.0).unwrap();
        let (a, b) = (d.object(beside).unwrap().bounds(), d.object(other).unwrap().bounds());
        assert!((a.min.y - 50.0).abs() > 1.99 && (a.min.y + b.min.y - 100.0).abs() < 1e-6);
        assert!((a.width() - 10.0).abs() < 1e-6 && a.height() < 1e-6);
    }

    #[test]
    fn a_line_is_made_the_shape_it_covers() {
        let mut d = Design::new("stroke");
        let column = Object::new(
            Path::line(pt(0.0, 0.0), pt(20.0, 0.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            NAVY,
        );
        let column = d.add(column);
        let line = d.add(run(Path::line(pt(0.0, 20.0), pt(20.0, 20.0))));
        let shape = d.add(fill(square(0.0, 40.0, 10.0), NAVY));
        let before = plan(&d).stitch_count();
        assert!(d.outline_stroke(column, None));
        let made = d.object(column).unwrap();
        assert!(matches!(&made.stitch, Stitch::Satin(s) if s.column == SatinColumn::Auto));
        assert!(near(made.area().area(), 60.0));
        assert!(d.outline_stroke(line, None));
        let made = d.object(line).unwrap();
        assert!(matches!(&made.stitch, Stitch::Satin(s) if s.column == SatinColumn::Auto));
        assert!(near(made.area().area(), 40.0 + std::f64::consts::PI));
        assert!(!d.outline_stroke(shape, None) && !d.outline_stroke(column, None));
        // Both still sew: the column as it did, the line a column now.
        let sewn = plan(&d);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
        assert!(sewn.stitch_count() > before + 50);
        // A wide line is a fill.
        let wide = d.add(run(Path::line(pt(0.0, 80.0), pt(40.0, 80.0))));
        assert!(d.outline_stroke(wide, Some(15.0)));
        assert!(matches!(d.object(wide).unwrap().stitch, Stitch::Fill(_)));
    }

    #[test]
    fn an_outline_is_sewn_as_asked_and_only_once() {
        let mut d = Design::new("outline");
        let shape = d.add(fill(Path::circle(Point::ZERO, 10.0), NAVY));
        let satin = d.add_outline(shape, Stitch::Satin(SatinStitch::of_width(2.0))).unwrap();
        assert_eq!(
            d.add_outline(shape, Stitch::Satin(SatinStitch::of_width(3.0))),
            Some(satin)
        );
        let line = d.add_outline(shape, Stitch::Run(RunStitch::default())).unwrap();
        assert_ne!(line, satin);
        let outline = d.object(satin).unwrap();
        assert!(matches!(&outline.stitch, Stitch::Satin(s) if s.width == 2.0));
        assert!(outline.path.is_closed() && outline.thread == NAVY.dark_tone());
        // The border is the same outline, sewn its own way.
        assert_ne!(d.add_border(shape), Some(satin));
        assert!(d.add_outline(line, Stitch::Run(RunStitch::default())).is_none());
        assert!(plan(&d).notes.is_empty());
    }

    #[test]
    fn a_shape_too_wide_for_satin_is_drawn_in_to_what_satin_sews() {
        let mut d = Design::new("narrow");
        let bar = |wide: f64| Path::rect(Rect::new(pt(0.0, 0.0), pt(60.0, wide)));
        let wide = d.add(fill(bar(16.0), NAVY));
        let fine = d.add(fill(bar(6.0), NAVY));
        assert!(d.narrow_to_satin(wide));
        let made = d.object(wide).unwrap();
        assert!(matches!(&made.stitch, Stitch::Satin(s) if s.column == SatinColumn::Auto));
        let bounds = made.bounds();
        assert!(bounds.height() <= 12.0 && bounds.height() > 11.0, "{}", bounds.height());
        // About its middle still, and as long as it was.
        assert!((bounds.center().y - 8.0).abs() < 0.3 && bounds.width() > 58.0);
        assert!(!d.narrow_to_satin(fine) && !d.narrow_to_satin(wide));
        let sewn = plan(&d);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
    }

    #[test]
    fn a_shape_is_broken_into_the_columns_its_sewn_as() {
        let mut d = Design::new("columns");
        // An L: two strokes 4 mm wide.
        let l = Path::polyline(
            &[
                pt(0.0, 0.0),
                pt(4.0, 0.0),
                pt(4.0, 26.0),
                pt(24.0, 26.0),
                pt(24.0, 30.0),
                pt(0.0, 30.0),
            ],
            true,
        );
        let satin = SatinStitch {
            column: SatinColumn::Auto,
            spacing: Some(0.5),
            ..SatinStitch::of_width(0.0)
        };
        let shape = d.add(Object::new(l, Stitch::Satin(satin), NAVY));
        let before = plan(&d).stitch_count();
        let columns = d.break_into_columns(shape).unwrap();
        assert!(!columns.is_empty() && columns[0] == shape);
        for &id in &columns {
            let column = d.object(id).unwrap();
            assert!(
                matches!(&column.stitch, Stitch::Satin(s) if s.column == SatinColumn::Rails && s.spacing == Some(0.5))
            );
            assert_eq!(column.path.subpaths.len(), 2);
        }
        let sewn = plan(&d);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
        let after = sewn.stitch_count() as f64;
        assert!((after / before as f64 - 1.0).abs() < 0.15, "{before} then {after}");
        assert!(d.break_into_columns(ObjectId(99)).is_none());
    }

    #[test]
    fn a_letter_in_satin_is_broken_into_its_columns_in_the_order_theyre_sewn() {
        // A capital I with its two bars, typed and sewn in satin: three
        // columns found in it.
        let fonts = crate::text::testing::fonts();
        let mut letter = crate::text::object(Lettering::new("I", "Graduate", 30.0), &fonts, NAVY).unwrap();
        letter.stitch = Stitch::Satin(SatinStitch {
            spacing: Some(0.5),
            ..SatinStitch::auto()
        });
        let mut d = Design::new("t");
        let id = d.add(letter);
        assert_eq!(d.columns_in(id), 3);
        // The order its parts were asked for in: the other way round.
        let parts: Vec<Point> = crate::plan::planned(&d).1.iter().rev().map(|part| part.at).collect();
        assert_eq!(parts.len(), 3);
        d.object_mut(id).unwrap().order = parts.clone();
        let before = plan(&d).stitch_count();

        // Each column an object, the first of them the object there
        // was, in a group by its name, in the order they were sewn.
        let columns = d.break_into_columns(id).unwrap();
        assert_eq!((columns.len(), columns[0]), (3, id));
        let made: Vec<&Object> = columns.iter().map(|id| d.object(*id).unwrap()).collect();
        let group = made[0].group.expect("a group");
        assert_eq!(d.group_info(group).unwrap().name, "I");
        for (k, (column, part)) in made.iter().zip(&parts).enumerate() {
            assert!(
                matches!(&column.stitch, Stitch::Satin(s) if s.column == SatinColumn::Rails && s.spacing == Some(0.5))
            );
            assert_eq!(column.path.subpaths.len(), 2);
            // (No longer a letter: a column, with nothing asked of how it's sewn.)
            assert!(column.lettering.is_none() && column.outlined.is_none() && column.order.is_empty());
            assert_eq!(
                (column.group, column.name.clone()),
                (Some(group), format!("I {}", k + 1))
            );
            assert!(column.covered().unwrap().contains(*part), "{k}");
            // One column: nothing more to break it into.
            assert_eq!(d.columns_in(column.id), 0);
            // Reshaped by the nodes of both its sides.
            assert_eq!(column.node_lines(), 2);
            assert!((0..2).all(|side| column.nodes_of(side).is_some_and(|nodes| nodes.points.len() >= 2)));
        }
        // Sewn as it was, but each on its own: the thread cut between.
        let sewn = plan(&d);
        assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
        let after = sewn.stitch_count() as f64;
        assert!((after / before as f64 - 1.0).abs() < 0.15, "{before} then {after}");
        assert_eq!(sewn.blocks.iter().map(|block| block.runs.len()).sum::<usize>(), 3);

        // Nothing to break into columns: what's hidden or locked, what
        // isn't there, and a line.
        let mut d = Design::new("t");
        let mut hidden = crate::text::object(Lettering::new("I", "Graduate", 30.0), &fonts, NAVY).unwrap();
        hidden.stitch = Stitch::Satin(SatinStitch::auto());
        hidden.hidden = true;
        let hidden = d.add(hidden);
        let line = d.add(Object::new(
            Path::line(pt(0.0, 0.0), pt(20.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            NAVY,
        ));
        for id in [hidden, line, ObjectId(99)] {
            assert_eq!(d.columns_in(id), 0);
            assert!(d.break_into_columns(id).is_none());
        }
    }

    #[test]
    fn a_satin_is_broken_into_columns_at_its_joins_set_by_hand() {
        // A T, 3 mm strokes: a bar across the top, a stem down its
        // middle.
        let t = Path::polyline(
            &[
                pt(0.0, 0.0),
                pt(24.0, 0.0),
                pt(24.0, 3.0),
                pt(13.5, 3.0),
                pt(13.5, 25.0),
                pt(10.5, 25.0),
                pt(10.5, 3.0),
                pt(0.0, 3.0),
            ],
            true,
        );
        let satin = SatinStitch {
            column: SatinColumn::Auto,
            spacing: Some(0.5),
            ..SatinStitch::of_width(0.0)
        };
        let made = |joins: &[(Point, Point)]| {
            let mut d = Design::new("t");
            let id = d.add(Object::new(t.clone(), Stitch::Satin(satin.clone()), NAVY));
            d.set_satin_joins(id, joins);
            (d, id)
        };
        // How far down each column of the stem goes, from its top to
        // its foot, of the columns no wider than the stem.
        let stem = |d: &Design, ids: &[ObjectId]| -> Vec<(f64, f64)> {
            let mut spans: Vec<(f64, f64)> = (ids.iter())
                .map(|id| d.object(*id).unwrap().covered().unwrap().bounds())
                .filter(|round| round.width() < 4.0)
                .map(|round| (round.min.y, round.max.y))
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            spans
        };
        // (A column runs on a little over where it meets the next, so no
        // cloth shows between them: into a bar that it butts against
        // 0.6 mm, over a join set by hand 0.3 mm.)
        let near = |a: f64, b: f64| (a - b).abs() < 0.7;
        // Each column a satin between its two sides with no joins of
        // its own, the whole sewn as it was before it was split, and
        // nothing more said of it (what's said of where it lies in the
        // hoop, said as it was).
        let said = |d: &Design, sewn: &crate::plan::StitchPlan| -> Vec<_> {
            (crate::checks::check(d, sewn).iter())
                .map(|issue| (issue.severity, std::mem::discriminant(&issue.problem)))
                .collect()
        };
        let sewn_as_before = |d: &mut Design, id: ObjectId| -> Vec<ObjectId> {
            let before = plan(d).stitch_count();
            let issues = said(d, &plan(d));
            let columns = d.break_into_columns(id).unwrap();
            for id in &columns {
                assert!(
                    matches!(&d.object(*id).unwrap().stitch, Stitch::Satin(s) if s.column == SatinColumn::Rails && s.joins.is_empty())
                );
            }
            let sewn = plan(d);
            assert!(sewn.notes.is_empty(), "{:?}", sewn.notes);
            let after = sewn.stitch_count() as f64;
            assert!((after / before as f64 - 1.0).abs() < 0.15, "{before} then {after}");
            assert_eq!(said(d, &sewn), issues);
            columns
        };

        // As it's found: the bar and the stem.
        let (mut d, id) = made(&[]);
        assert_eq!(d.columns_in(id), 2);
        let columns = sewn_as_before(&mut d, id);
        assert_eq!(columns.len(), 2);
        let spans = stem(&d, &columns);
        assert!(
            matches!(&spans[..], [(top, foot)] if near(*top, 3.0) && near(*foot, 25.0)),
            "{spans:?}"
        );

        // Where the stem meets the bar moved down it by hand, to 12 mm:
        // the part over it a T of its own, its bar and a short stem to
        // the join, and the stem under it from the join, as it's sewn.
        let low = (pt(10.5, 12.0), pt(13.5, 12.0));
        let (mut d, id) = made(&[low]);
        assert_eq!(d.columns_in(id), 3);
        let columns = sewn_as_before(&mut d, id);
        assert_eq!(columns.len(), 3);
        let spans = stem(&d, &columns);
        assert!(
            matches!(&spans[..], [(a, b), (c, e)] if near(*a, 3.0) && near(*b, 12.0) && near(*c, 12.0) && near(*e, 25.0)),
            "{spans:?}"
        );

        // One more put in, further down: the stem in three.
        let (d, id) = made(&[low]);
        let put = d.join_across(id, pt(12.0, 19.0)).unwrap();
        let (mut d, id) = made(&[low, put]);
        let columns = sewn_as_before(&mut d, id);
        assert_eq!(columns.len(), 4);
        let spans = stem(&d, &columns);
        assert!(
            matches!(&spans[..], [(_, b), (c, e), (f, _)] if near(*b, 12.0) && near(*c, 12.0) && near(*e, 19.0) && near(*f, 19.0)),
            "{spans:?}"
        );

        // The first of the two taken away: the stem cut at the one left
        // alone, and none of it ends where the other was.
        let (mut d, id) = made(&[put]);
        let columns = sewn_as_before(&mut d, id);
        assert_eq!(columns.len(), 3);
        let spans = stem(&d, &columns);
        assert!(
            matches!(&spans[..], [(a, b), (c, e)] if near(*a, 3.0) && near(*b, 19.0) && near(*c, 19.0) && near(*e, 25.0)),
            "{spans:?}"
        );

        // Lettering in satin: an I, its stem cut across its middle by
        // hand, kept with the letter. Its columns are cut there too.
        let fonts = crate::text::testing::fonts();
        let mut letter = crate::text::object(Lettering::new("I", "Graduate", 30.0), &fonts, NAVY).unwrap();
        letter.stitch = Stitch::Satin(SatinStitch {
            spacing: Some(0.5),
            ..SatinStitch::auto()
        });
        let mut d = Design::new("i");
        let id = d.add(letter);
        assert_eq!(d.columns_in(id), 3);
        let middle = d.object(id).unwrap().bounds().center();
        let across = d.join_across(id, middle).unwrap();
        assert!(d.set_satin_joins(id, &[across]));
        crate::text::keep_joins(d.object_mut(id).unwrap(), &fonts).unwrap();
        assert_eq!(d.object(id).unwrap().lettering.as_ref().unwrap().joins.len(), 1);
        assert_eq!(d.columns_in(id), 4);
        let columns = sewn_as_before(&mut d, id);
        assert_eq!(columns.len(), 4);
        // Two of them end at its middle, one over it and one under it.
        let ends = (columns.iter())
            .map(|id| d.object(*id).unwrap().covered().unwrap().bounds())
            .filter(|round| near(round.max.y, middle.y) || near(round.min.y, middle.y))
            .count();
        assert_eq!(ends, 2);
    }

    #[test]
    fn an_applique_is_broken_into_its_three_steps() {
        let mut d = Design::new("patch");
        let patch = AppliqueStitch {
            width: Some(4.0),
            spacing: Some(0.5),
            underlay: Some(false),
            position: None,
        };
        let mut object = Object::new(Path::circle(Point::ZERO, 15.0), Stitch::Applique(patch), NAVY);
        object.trim_after = true;
        let id = d.add(object);
        let before = plan(&d);
        let steps = d.break_apart(id).unwrap();
        assert_eq!((steps.len(), steps[0]), (3, id));
        let stops: Vec<(bool, bool)> = d.objects.iter().map(|o| (o.stop_after, o.trim_after)).collect();
        assert_eq!(stops, vec![(true, false), (true, false), (false, true)]);
        assert!(matches!(d.objects[0].stitch, Stitch::Run(_)));
        assert!(matches!(&d.objects[1].stitch, Stitch::Satin(s) if s.style == SatinStyle::Zigzag));
        let none = SatinUnderlay {
            center: false,
            edge: false,
            zigzag: false,
        };
        assert!(matches!(&d.objects[2].stitch, Stitch::Satin(s) if s.width == 4.0 && s.underlay == Some(none)));
        // It sews as much as it did.
        let after = plan(&d);
        assert!(after.notes.is_empty(), "{:?}", after.notes);
        let (was, is) = (before.stitch_count() as f64, after.stitch_count() as f64);
        assert!((is / was - 1.0).abs() < 0.1, "{was} then {is}");
        assert!(d.break_apart(steps[0]).is_none());

        // A cover moved in from the edge is a satin along the line it's
        // sewn about: a millimetre inside the edge, of one 4 mm wide
        // with three quarters of it inside.
        let mut d = Design::new("patch");
        let patch = AppliqueStitch {
            width: Some(4.0),
            position: Some(75.0),
            ..AppliqueStitch::default()
        };
        let id = d.add(Object::new(
            Path::circle(Point::ZERO, 15.0),
            Stitch::Applique(patch),
            NAVY,
        ));
        let before = plan(&d).extent_of(&[id]);
        let steps = d.break_apart(id).unwrap();
        let widths: Vec<f64> = d.objects.iter().map(|object| object.path.bounds().width()).collect();
        assert!((widths[0] - 30.0).abs() < 0.5 && widths[1] == widths[0], "{widths:?}");
        assert!((widths[0] - widths[2] - 2.0).abs() < 0.1, "{widths:?}");
        let after = plan(&d).extent_of(&steps);
        assert!(
            (before.width() - after.width()).abs() < 0.3,
            "{before:?} then {after:?}"
        );
    }
}
