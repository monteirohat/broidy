//! Stitches set by hand.
//!
//! What the engine makes of an object is a start; a digitizer then
//! moves a needle point that lands badly, takes one out, adds one. An
//! object keeps such stitches beside its outline and its settings, and
//! is sewn as they say for as long as it's the object they were made
//! of: reshaped or set another way since, they're stale, and it's sewn
//! as the engine makes it again (see [`Design::drop_stale_stitches`]).
//! Moved, turned or scaled, they go with it.

use super::design::{Design, Object, ObjectId};
use super::stitch::Stitch;
use crate::geom::{Point, Transform, pt};
use crate::stitch::Layer;
use serde::{Deserialize, Serialize};

/// The most needle points an object's stitches are read with.
const MOST_POINTS: usize = 2_000_000;

/// One length of thread sewn without a break.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StitchRun {
    /// The needle points, mm, in the order they're sewn.
    pub points: Vec<Point>,
    /// What each stretch of them is for: the index of a stretch's first
    /// point, and its layer, in order. Before the first said, they're
    /// what's meant to be seen.
    pub layers: Vec<(usize, Layer)>,
}

impl StitchRun {
    /// All in the one layer.
    pub fn of(points: Vec<Point>, layer: Layer) -> StitchRun {
        StitchRun {
            points,
            layers: vec![(0, layer)],
        }
    }

    /// The layer point `i` is in.
    pub fn layer_at(&self, i: usize) -> Layer {
        let n = self.layers.partition_point(|(start, _)| *start <= i);
        n.checked_sub(1).map_or(Layer::Top, |k| self.layers[k].1)
    }

    /// Each point with its layer.
    pub fn sewn(&self) -> impl Iterator<Item = (Point, Layer)> + '_ {
        (self.points.iter().enumerate()).map(|(i, &p)| (p, self.layer_at(i)))
    }

    /// The layers said once each, in order, from point 0.
    fn tidy(&mut self) {
        let mut layers: Vec<(usize, Layer)> = Vec::new();
        for i in 0..self.points.len() {
            let layer = self.layer_at(i);
            if layers.last().is_none_or(|(_, last)| *last != layer) {
                layers.push((i, layer));
            }
        }
        self.layers = layers;
    }
}

/// An object's stitches as set by hand: sewn as they are, in place of
/// what the engine would make of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stitches {
    /// What the object was when they were made (see
    /// [`Object::stitch_key`]): once it's something else, they're stale.
    pub key: String,
    /// The lengths of thread, in order: it's cut between one and the
    /// next.
    #[serde(with = "written")]
    pub runs: Vec<StitchRun>,
}

impl Stitches {
    /// How many needle points there are.
    pub fn count(&self) -> usize {
        self.runs.iter().map(|run| run.points.len()).sum()
    }

    /// Needle point `i` of run `run`, moved to `to`. False: there's no
    /// such point.
    pub fn move_point(&mut self, run: usize, i: usize, to: Point) -> bool {
        match self.runs.get_mut(run).and_then(|run| run.points.get_mut(i)) {
            Some(p) if to.is_finite() => {
                *p = to;
                true
            }
            _ => false,
        }
    }

    /// A needle point put in before point `i` of run `run` (after the
    /// last, where `i` is how many there are), in the layer of the
    /// stitch it's put into. False: there's no such place.
    pub fn insert_point(&mut self, run: usize, i: usize, at: Point) -> bool {
        let Some(sewn) = self
            .runs
            .get_mut(run)
            .filter(|sewn| i <= sewn.points.len() && at.is_finite())
        else {
            return false;
        };
        sewn.points.insert(i, at);
        for (start, _) in &mut sewn.layers {
            // (The stretch that starts at `i` now starts with the new
            // point: it's the stitch into its old first that's split.)
            if *start > i {
                *start += 1;
            }
        }
        sewn.tidy();
        true
    }

    /// Needle point `i` of run `run` taken out: the stitches either
    /// side of it become one. A run left with fewer than two points is
    /// no run, and goes. False: there's no such point.
    pub fn remove_point(&mut self, run: usize, i: usize) -> bool {
        let Some(sewn) = self.runs.get_mut(run).filter(|sewn| i < sewn.points.len()) else {
            return false;
        };
        let layers: Vec<Layer> = (0..sewn.points.len())
            .filter(|&k| k != i)
            .map(|k| sewn.layer_at(k))
            .collect();
        sewn.points.remove(i);
        sewn.layers = layers.into_iter().enumerate().collect();
        sewn.tidy();
        if sewn.points.len() < 2 {
            self.runs.remove(run);
        }
        true
    }

    /// The thread cut after needle point `i` of run `run`: the run
    /// becomes two, the second starting at the point after. False:
    /// there's no stitch there to cut.
    pub fn cut_after(&mut self, run: usize, i: usize) -> bool {
        let Some(sewn) = self.runs.get_mut(run).filter(|sewn| i + 1 < sewn.points.len()) else {
            return false;
        };
        let rest: Vec<(Point, Layer)> = sewn.sewn().skip(i + 1).collect();
        sewn.points.truncate(i + 1);
        sewn.tidy();
        let mut second = StitchRun {
            points: rest.iter().map(|(p, _)| *p).collect(),
            layers: rest.iter().map(|(_, layer)| *layer).enumerate().collect(),
        };
        second.tidy();
        self.runs.insert(run + 1, second);
        true
    }

    /// Run `run` sewn straight on into the one after it, with no cut
    /// between. False: there's no run after it.
    pub fn join_after(&mut self, run: usize) -> bool {
        if run + 1 >= self.runs.len() {
            return false;
        }
        let next = self.runs.remove(run + 1);
        let sewn = &mut self.runs[run];
        let from = sewn.points.len();
        sewn.layers
            .extend(next.sewn().enumerate().map(|(k, (_, layer))| (from + k, layer)));
        sewn.points.extend(next.points);
        sewn.tidy();
        true
    }

    fn transform(&mut self, t: Transform) {
        for run in &mut self.runs {
            for p in &mut run.points {
                *p = t.apply(*p);
            }
        }
    }
}

/// Why an object's stitches can't be set by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoStitchEdit {
    /// There's no such object.
    NoObject,
    /// It's lettering: its stitches are made again whenever its words
    /// are set. (Its outlines can be made a shape first.)
    Lettering,
    /// It's hidden, or in a hidden layer: it has no stitches.
    NotSewn,
    /// It's sewn in more than one thread, or with the machine stopped
    /// part way (a tartan, a satin in several threads, an appliqué):
    /// stitches set by hand are all in the object's one thread.
    ManyThreads,
    /// The engine makes nothing of it to start from.
    NothingSewn,
}

impl std::fmt::Display for NoStitchEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NoStitchEdit::NoObject => "There's no such object.",
            NoStitchEdit::Lettering => "Lettering's stitches are made from its words: make it a shape to edit them.",
            NoStitchEdit::NotSewn => "It's hidden: it has no stitches.",
            NoStitchEdit::ManyThreads => {
                "It's sewn in more than one thread, or in steps: its stitches can't be edited."
            }
            NoStitchEdit::NothingSewn => "It has no stitches to edit.",
        })
    }
}

impl std::error::Error for NoStitchEdit {}

impl Object {
    /// What the object's stitches are made of, as a few letters: its
    /// outline (to the thousandth of a millimetre), how it's sewn, and
    /// where it's begun and ended. Two objects with the same are sewn
    /// the same on the same cloth; stitches set by hand keep the one
    /// they were made with.
    pub fn stitch_key(&self) -> String {
        let place = |p: Option<Point>| p.map(|p| format!("{:.3} {:.3}", p.x, p.y));
        let made_of = (
            self.path.to_svg(3),
            self.fill_rule,
            serde_json::to_string(&self.stitch).unwrap_or_default(),
            place(self.start),
            place(self.end),
        );
        // (FNV-1a: the same on every machine and in every version.)
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in format!("{made_of:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    /// The stitches set by hand that it's sewn with: none, where it has
    /// none or they're stale.
    pub fn own_stitches(&self) -> Option<&Stitches> {
        self.stitches
            .as_ref()
            .filter(|stitches| stitches.key == self.stitch_key())
    }

    /// Stitches set by hand moved with the object: still its own after
    /// `t`, if they were before. (`was`: its key before it was moved.)
    pub(super) fn carry_stitches(&mut self, t: Transform, was: &str) {
        let key = self.stitch_key();
        if let Some(stitches) = &mut self.stitches {
            stitches.transform(t);
            if stitches.key == was {
                stitches.key = key;
            }
        }
    }
}

impl Design {
    /// Whether an object's stitches can be set by hand.
    pub fn stitches_editable(&self, id: ObjectId) -> Result<(), NoStitchEdit> {
        let object = self.object(id).ok_or(NoStitchEdit::NoObject)?;
        if object.lettering.is_some() {
            return Err(NoStitchEdit::Lettering);
        }
        if !self.is_sewn(object) {
            return Err(NoStitchEdit::NotSewn);
        }
        let many = match &object.stitch {
            Stitch::Tartan(_) | Stitch::Applique(_) => true,
            Stitch::Satin(satin) => !satin.colors.is_empty(),
            _ => false,
        };
        if many {
            return Err(NoStitchEdit::ManyThreads);
        }
        Ok(())
    }

    /// Sets an object's stitches by hand: it's sewn as they say from
    /// now on, until it's reshaped or set another way (see
    /// [`Design::drop_stale_stitches`]). Runs of fewer than two points
    /// are left out; with none left, it's as [`Design::clear_stitches`].
    pub fn set_stitches(&mut self, id: ObjectId, mut runs: Vec<StitchRun>) -> Result<(), NoStitchEdit> {
        self.stitches_editable(id)?;
        runs.retain(|run| run.points.len() >= 2 && run.points.iter().all(|p| p.is_finite()));
        for run in &mut runs {
            run.tidy();
        }
        let object = self.object_mut(id).ok_or(NoStitchEdit::NoObject)?;
        object.stitches = (!runs.is_empty()).then(|| Stitches {
            key: object.stitch_key(),
            runs,
        });
        Ok(())
    }

    /// Gives an object back to the engine: its stitches set by hand are
    /// forgotten. False: it had none.
    pub fn clear_stitches(&mut self, id: ObjectId) -> bool {
        self.object_mut(id)
            .is_some_and(|object| object.stitches.take().is_some())
    }

    /// Forgets the stitches set by hand of every object that's been
    /// changed since they were set, and says whose they were.
    pub fn drop_stale_stitches(&mut self) -> Vec<ObjectId> {
        let mut dropped = Vec::new();
        for object in &mut self.objects {
            if object.stitches.is_some() && object.own_stitches().is_none() {
                object.stitches = None;
                dropped.push(object.id);
            }
        }
        dropped
    }
}

/// Runs as a design file keeps them, in a line: `T 0,0 250,0 / U …`.
/// Each run is its needle points, `x,y` in hundredths of a millimetre,
/// with a letter before the first of each stretch for its layer (`T`
/// top, `U` underlay, `C` thread carried out of sight); runs are parted
/// by `/`.
mod written {
    use super::{Layer, MOST_POINTS, Point, StitchRun, pt};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn text(runs: &[StitchRun]) -> String {
        let mut out = String::new();
        for (k, run) in runs.iter().enumerate() {
            if k > 0 {
                out.push_str(" /");
            }
            let mut last: Option<Layer> = None;
            for (p, layer) in run.sewn() {
                if !out.is_empty() {
                    out.push(' ');
                }
                if last != Some(layer) {
                    out.push_str(match layer {
                        Layer::Top => "T ",
                        Layer::Underlay => "U ",
                        Layer::Travel => "C ",
                    });
                    last = Some(layer);
                }
                let hundredths = |v: f64| (v * 100.0).round() as i64;
                out.push_str(&format!("{},{}", hundredths(p.x), hundredths(p.y)));
            }
        }
        out
    }

    pub fn read(text: &str) -> Result<Vec<StitchRun>, String> {
        let mut runs: Vec<StitchRun> = Vec::new();
        let mut points = 0;
        for part in text.split('/') {
            let mut run = StitchRun::default();
            let mut layer = Layer::Top;
            for word in part.split_whitespace() {
                match word {
                    "T" => layer = Layer::Top,
                    "U" => layer = Layer::Underlay,
                    "C" => layer = Layer::Travel,
                    _ => {
                        let place: Option<Point> = word.split_once(',').and_then(|(x, y)| {
                            let (x, y) = (x.parse::<i64>().ok()?, y.parse::<i64>().ok()?);
                            Some(pt(x as f64 / 100.0, y as f64 / 100.0))
                        });
                        let place = place.ok_or_else(|| format!("`{word}` is no needle point"))?;
                        points += 1;
                        if points > MOST_POINTS {
                            return Err(format!("more than {MOST_POINTS} needle points"));
                        }
                        if run.layers.last().is_none_or(|(_, last)| *last != layer) {
                            run.layers.push((run.points.len(), layer));
                        }
                        run.points.push(place);
                    }
                }
            }
            if !run.points.is_empty() {
                runs.push(run);
            }
        }
        Ok(runs)
    }

    pub fn serialize<S: Serializer>(runs: &[StitchRun], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&text(runs))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<StitchRun>, D::Error> {
        read(&String::deserialize(from)?).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect};
    use crate::model::{Color, FillStitch, Lettering, RunStitch, SatinStitch};

    const NAVY: Color = Color::rgb(0x1d, 0x2f, 0x5f);

    fn square() -> Object {
        Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 20.0))),
            Stitch::Fill(FillStitch::default()),
            NAVY,
        )
    }

    fn two_runs() -> Vec<StitchRun> {
        vec![
            StitchRun {
                points: vec![pt(0.0, 0.0), pt(2.5, 0.0), pt(5.0, 0.125), pt(5.0, 3.0), pt(0.0, 3.0)],
                layers: vec![(0, Layer::Underlay), (2, Layer::Top)],
            },
            StitchRun::of(vec![pt(10.0, -4.0), pt(12.0, -4.5)], Layer::Top),
        ]
    }

    #[test]
    fn stitches_set_by_hand_are_the_objects_until_its_changed() {
        let mut d = Design::new("by hand");
        let id = d.add(square());
        assert_eq!(d.object(id).unwrap().own_stitches(), None);
        d.set_stitches(id, two_runs()).unwrap();
        let object = d.object(id).unwrap();
        assert_eq!(object.own_stitches().unwrap().runs, two_runs());
        assert_eq!(object.own_stitches().unwrap().count(), 7);
        // Its name, its thread and what comes after it aren't what its
        // stitches are made of; how it's sewn is, and its outline.
        let key = object.stitch_key();
        let object = d.object_mut(id).unwrap();
        object.name = "patch".into();
        object.thread = Color::rgb(200, 0, 0);
        object.trim_after = true;
        assert_eq!(object.stitch_key(), key);
        assert!(object.own_stitches().is_some() && d.drop_stale_stitches().is_empty());
        let object = d.object_mut(id).unwrap();
        object.stitch = Stitch::Fill(FillStitch {
            angle: 45.0,
            ..FillStitch::default()
        });
        assert_ne!(object.stitch_key(), key);
        assert!(object.own_stitches().is_none() && object.stitches.is_some());
        // Set back as it was, they're its own again; dropped once
        // stale, they're gone.
        object.stitch = Stitch::Fill(FillStitch::default());
        assert!(object.own_stitches().is_some());
        object.path = Path::rect(Rect::new(pt(0.0, 0.0), pt(20.0, 21.0)));
        assert_eq!(d.drop_stale_stitches(), vec![id]);
        assert_eq!(d.object(id).unwrap().stitches, None);
        assert!(!d.clear_stitches(id));

        // Moved or turned, they go with it and stay its own.
        d.set_stitches(id, two_runs()).unwrap();
        d.object_mut(id)
            .unwrap()
            .transform(Transform::translate(pt(10.0, -5.0)));
        let moved = d.object(id).unwrap().own_stitches().unwrap();
        assert_eq!(moved.runs[0].points[1], pt(12.5, -5.0));
        assert_eq!(moved.runs[0].layers, two_runs()[0].layers);
        // Runs of one point are no runs; with none, there's nothing set.
        d.set_stitches(id, vec![StitchRun::of(vec![pt(1.0, 1.0)], Layer::Top)])
            .unwrap();
        assert_eq!(d.object(id).unwrap().stitches, None);
    }

    #[test]
    fn not_every_objects_stitches_can_be_set_by_hand() {
        let mut d = Design::new("by hand");
        let plain = d.add(square());
        let mut words = square();
        words.lettering = Some(Lettering::new("words", "a font", 10.0));
        let words = d.add(words);
        let mut hidden = square();
        hidden.hidden = true;
        let hidden = d.add(hidden);
        let mut stripes = square();
        stripes.stitch = Stitch::Satin(SatinStitch {
            colors: vec![Color::rgb(250, 200, 0)],
            ..SatinStitch::of_width(3.0)
        });
        let stripes = d.add(stripes);
        let mut line = square();
        line.stitch = Stitch::Run(RunStitch::default());
        let line = d.add(line);
        assert_eq!(d.stitches_editable(plain), Ok(()));
        assert_eq!(d.stitches_editable(line), Ok(()));
        assert_eq!(d.stitches_editable(words), Err(NoStitchEdit::Lettering));
        assert_eq!(d.stitches_editable(hidden), Err(NoStitchEdit::NotSewn));
        assert_eq!(d.stitches_editable(stripes), Err(NoStitchEdit::ManyThreads));
        assert_eq!(d.stitches_editable(ObjectId(99)), Err(NoStitchEdit::NoObject));
        assert_eq!(d.set_stitches(words, two_runs()), Err(NoStitchEdit::Lettering));
        assert_eq!(d.object(words).unwrap().stitches, None);
    }

    #[test]
    fn needle_points_are_moved_put_in_and_taken_out() {
        let mut s = Stitches {
            key: String::new(),
            runs: two_runs(),
        };
        assert!(
            s.move_point(0, 1, pt(2.0, 0.5)) && !s.move_point(0, 9, pt(0.0, 0.0)) && !s.move_point(4, 0, pt(0.0, 0.0))
        );
        assert_eq!(s.runs[0].points[1], pt(2.0, 0.5));
        // Put into the underlay it's underlay; into the top, top.
        assert!(s.insert_point(0, 1, pt(1.0, 0.0)));
        assert_eq!(s.runs[0].points.len(), 6);
        assert_eq!(s.runs[0].layers, vec![(0, Layer::Underlay), (3, Layer::Top)]);
        assert!(s.insert_point(0, 6, pt(-1.0, 3.0)) && !s.insert_point(0, 9, pt(0.0, 0.0)));
        assert_eq!(s.runs[0].layer_at(6), Layer::Top);
        // Taken out, the layers after it start one sooner.
        assert!(s.remove_point(0, 0) && !s.remove_point(0, 99));
        assert_eq!(s.runs[0].layers, vec![(0, Layer::Underlay), (2, Layer::Top)]);
        assert_eq!(s.count(), 8);
        // Cut, a run is two; joined, one again.
        let whole = s.runs.clone();
        assert!(s.cut_after(0, 1) && !s.cut_after(0, 1) && !s.cut_after(9, 0));
        assert_eq!(s.runs.len(), 3);
        assert_eq!(s.runs[0].layers, vec![(0, Layer::Underlay)]);
        assert_eq!(s.runs[1].layers, vec![(0, Layer::Top)]);
        assert!(s.join_after(0) && !s.join_after(1));
        assert_eq!(s.runs, whole);
        // A run left with one point goes.
        assert!(s.remove_point(1, 0));
        assert_eq!(s.runs.len(), 1);
    }

    #[test]
    fn stitches_are_kept_in_a_line_to_the_hundredth() {
        let s = Stitches {
            key: "0123456789abcdef".into(),
            runs: two_runs(),
        };
        let kept = serde_json::to_string(&s).unwrap();
        assert_eq!(
            kept,
            r#"{"key":"0123456789abcdef","runs":"U 0,0 250,0 T 500,13 500,300 0,300 / T 1000,-400 1200,-450"}"#
        );
        let back: Stitches = serde_json::from_str(&kept).unwrap();
        assert_eq!(back.runs[0].layers, s.runs[0].layers);
        assert_eq!(back.runs[0].points[2], pt(5.0, 0.13));
        assert_eq!(back.runs[1], s.runs[1]);
        assert_eq!(serde_json::to_string(&back).unwrap(), kept);
        // What isn't a needle point is refused.
        assert!(serde_json::from_str::<Stitches>(r#"{"key":"","runs":"T 0,0 nine,2"}"#).is_err());
        assert_eq!(written::read(" / T / ").unwrap(), Vec::new());
    }
}
