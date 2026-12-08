//! Checks: what's likely to go wrong when a design is sewn, found before
//! it is.
//!
//! A check never changes anything. Each problem found is an [`Issue`]:
//! what kind it is (for the app to word in the user's language), how
//! serious, and where.

use crate::geom::{Point, Rect};
use crate::model::{Design, ObjectId, SatinColumn, Stitch};
use crate::plan::{StitchPlan, satin_rails};
use std::collections::HashMap;

/// How much an issue matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// It can't be sewn as it is.
    Error,
    /// It can be sewn, and is likely to come out badly.
    Warning,
    /// Worth knowing.
    Note,
}

/// What an issue is. The numbers are millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// The design is bigger than the hoop: its size, and the hoop's.
    TooBigForHoop {
        width: f64,
        height: f64,
        hoop_width: f64,
        hoop_height: f64,
    },
    /// The design would fit the hoop, but reaches past its edge where it is.
    OutsideHoop,
    /// A stitch longer than machines sew: they'd break it up or refuse it.
    LongStitch { length: f64 },
    /// A length of thread too short to hold: it's likely to pull out.
    ShortRun { stitches: usize, length: f64 },
    /// More thread in one place than the cloth takes: it puckers, and
    /// needles break.
    Dense { thread_per_mm2: f64 },
    /// A satin too narrow to sew cleanly: a running stitch does better.
    NarrowSatin { width: f64 },
    /// A satin too wide for stitches that aren't split: they'd snag.
    WideSatin { width: f64 },
    /// A fill too small to hold a row of stitches.
    TinyFill { size: f64 },
    /// More threads than a machine file can name.
    TooManyThreads { threads: usize },
    /// Something the planner couldn't do as asked, in its words.
    Planner(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub problem: Problem,
    /// The object it's about, when it's about one.
    pub object: Option<ObjectId>,
    /// Where on the cloth, when it's somewhere.
    pub at: Option<Point>,
}

/// The longest stitch machines sew, mm.
pub const LONGEST_STITCH: f64 = 12.1;
/// A run with fewer stitches than this, or shorter than
/// [`SHORT_RUN_LENGTH`], may not hold.
pub const SHORT_RUN_STITCHES: usize = 4;
pub const SHORT_RUN_LENGTH: f64 = 2.0;
/// Thread per square millimetre past which stitching is too dense.
pub const DENSE: f64 = 20.0;
/// A satin narrower than this on average is better as a running stitch.
pub const NARROW_SATIN: f64 = 1.0;
/// A satin wider than this needs its stitches split.
pub const WIDEST_SATIN: f64 = 7.0;
/// A fill smaller than this across can't hold a row.
pub const SMALLEST_FILL: f64 = 1.5;
/// The most threads a Brother file names.
pub const MOST_THREADS: usize = 256;

/// Everything found wrong with a design and its plan, the most serious
/// first.
pub fn check(design: &Design, plan: &StitchPlan) -> Vec<Issue> {
    let mut issues = Vec::new();
    hoop(design, plan, &mut issues);
    stitches(plan, &mut issues);
    density(plan, &mut issues);
    objects(design, &mut issues);
    let threads = plan.blocks.len();
    if threads > MOST_THREADS {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::TooManyThreads { threads },
            object: None,
            at: None,
        });
    }
    for note in &plan.notes {
        issues.push(Issue {
            severity: Severity::Note,
            problem: Problem::Planner(note.message.clone()),
            object: Some(note.object),
            at: None,
        });
    }
    issues.sort_by_key(|i| i.severity);
    issues
}

fn hoop(design: &Design, plan: &StitchPlan, issues: &mut Vec<Issue>) {
    let bounds = plan.bounds();
    if bounds.is_empty() {
        return;
    }
    let hoop = design.hoop;
    // A hair's allowance: a design drawn to the hoop's edge fits it.
    const SLACK: f64 = 0.05;
    if bounds.width() > hoop.width + SLACK || bounds.height() > hoop.height + SLACK {
        issues.push(Issue {
            severity: Severity::Error,
            problem: Problem::TooBigForHoop {
                width: bounds.width(),
                height: bounds.height(),
                hoop_width: hoop.width,
                hoop_height: hoop.height,
            },
            object: None,
            at: None,
        });
    } else if !hoop.rect().inflated(SLACK).contains_rect(&bounds) {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::OutsideHoop,
            object: None,
            at: Some(bounds.center()),
        });
    }
}

fn stitches(plan: &StitchPlan, issues: &mut Vec<Issue>) {
    // One issue an object, at its worst stitch: not one a stitch.
    let mut longest: HashMap<ObjectId, (f64, Point)> = HashMap::new();
    for run in plan.runs() {
        for (i, w) in run.points.windows(2).enumerate() {
            let length = w[0].distance(w[1]);
            if length > LONGEST_STITCH
                && let Some(span) = run.span_at(i + 1)
            {
                let worst = longest.entry(span.object).or_insert((0.0, w[0]));
                if length > worst.0 {
                    *worst = (length, w[0].midpoint(w[1]));
                }
            }
        }
        let length = run.length();
        let count = run.points.len().saturating_sub(1);
        if count < SHORT_RUN_STITCHES || length < SHORT_RUN_LENGTH {
            issues.push(Issue {
                severity: Severity::Warning,
                problem: Problem::ShortRun {
                    stitches: count,
                    length,
                },
                object: run.spans.first().map(|s| s.object),
                at: run.points.first().copied(),
            });
        }
    }
    let mut longest: Vec<_> = longest.into_iter().collect();
    longest.sort_by_key(|(id, _)| *id);
    for (object, (length, at)) in longest {
        issues.push(Issue {
            severity: Severity::Warning,
            problem: Problem::LongStitch { length },
            object: Some(object),
            at: Some(at),
        });
    }
}

fn density(plan: &StitchPlan, issues: &mut Vec<Issue>) {
    // Thread laid in each square millimetre of cloth.
    let mut cells: HashMap<(i64, i64), f64> = HashMap::new();
    const PIECE: f64 = 0.5;
    for run in plan.runs() {
        for w in run.points.windows(2) {
            let length = w[0].distance(w[1]);
            let pieces = (length / PIECE).ceil().max(1.0) as usize;
            for k in 0..pieces {
                let p = w[0].lerp(w[1], (k as f64 + 0.5) / pieces as f64);
                *cells.entry((p.x.floor() as i64, p.y.floor() as i64)).or_insert(0.0) += length / pieces as f64;
            }
        }
    }
    // The worst place says it all: a dense area is hundreds of cells.
    let worst = cells.iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)));
    if let Some((&(x, y), &thread)) = worst
        && thread > DENSE
    {
        issues.push(Issue {
            severity: Severity::Note,
            problem: Problem::Dense { thread_per_mm2: thread },
            object: None,
            at: Some(Point::new(x as f64 + 0.5, y as f64 + 0.5)),
        });
    }
}

fn objects(design: &Design, issues: &mut Vec<Issue>) {
    for object in design.sewn() {
        let mut warn = |problem: Problem| {
            issues.push(Issue {
                severity: Severity::Warning,
                problem,
                object: Some(object.id),
                at: Some(object.bounds().center()),
            });
        };
        match &object.stitch {
            Stitch::Satin(s) => {
                // Each column's width: the narrowest and the widest are
                // the ones that may be in trouble.
                let widths: Vec<f64> = match s.column {
                    SatinColumn::Centerline => vec![s.width],
                    SatinColumn::Rails | SatinColumn::Auto => satin_rails(object, s)
                        .map(|rails| rails.iter().map(|r| r.mean_width()).collect())
                        .unwrap_or_default(),
                };
                let narrowest = widths.iter().copied().fold(f64::MAX, f64::min);
                let widest = widths.iter().copied().fold(0.0, f64::max);
                if !widths.is_empty() && narrowest > 0.0 && narrowest < NARROW_SATIN {
                    warn(Problem::NarrowSatin { width: narrowest });
                } else if widest > WIDEST_SATIN && s.split == Some(0.0) {
                    warn(Problem::WideSatin { width: widest });
                }
            }
            Stitch::Fill(_) => {
                let bounds: Rect = object.bounds();
                let size = bounds.width().min(bounds.height());
                if !bounds.is_empty() && size < SMALLEST_FILL {
                    warn(Problem::TinyFill { size });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::model::{Color, FillStitch, Hoop, Object, RunStitch, SatinStitch};
    use crate::plan::plan;

    fn problems(d: &Design) -> Vec<Problem> {
        check(d, &plan(d)).into_iter().map(|i| i.problem).collect()
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
        Path::rect(Rect::new(pt(x, y), pt(x + w, y + h)))
    }

    #[test]
    fn a_sound_design_has_nothing_to_say() {
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-20.0, -10.0, 40.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        d.add(Object::new(
            Path::line(pt(-20.0, 15.0), pt(20.0, 15.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn the_hoop_is_checked_for_size_and_for_place() {
        let mut d = Design::new("t");
        d.hoop = Hoop::new(100.0, 100.0);
        let id = d.add(Object::new(
            Path::line(pt(-60.0, 0.0), pt(60.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        let issues = check(&d, &plan(&d));
        assert_eq!(issues[0].severity, Severity::Error);
        assert!(
            matches!(issues[0].problem, Problem::TooBigForHoop { width, hoop_width, .. } if width == 120.0 && hoop_width == 100.0)
        );
        // Small enough, but off to one side.
        d.object_mut(id).unwrap().path = Path::line(pt(10.0, 0.0), pt(60.0, 0.0));
        assert_eq!(problems(&d), vec![Problem::OutsideHoop]);
        // To the very edge is inside.
        d.object_mut(id).unwrap().path = Path::line(pt(-50.0, 0.0), pt(50.0, 0.0));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn stitches_too_long_and_runs_too_short() {
        let mut d = Design::new("t");
        let long = d.add(Object::new(
            Path::line(pt(0.0, 0.0), pt(20.0, 0.0)),
            Stitch::Manual,
            Color::BLACK,
        ));
        let issues = check(&d, &plan(&d));
        assert!(
            issues.iter().any(
                |i| i.object == Some(long) && matches!(i.problem, Problem::LongStitch { length } if length == 20.0)
            )
        );
        assert!(
            issues
                .iter()
                .any(|i| matches!(i.problem, Problem::ShortRun { stitches: 1, .. }))
        );
    }

    #[test]
    fn satins_too_narrow_or_too_wide_and_fills_too_small() {
        let mut d = Design::new("t");
        let line = Path::line(pt(-20.0, 0.0), pt(20.0, 0.0));
        d.add(Object::new(
            line.clone(),
            Stitch::Satin(SatinStitch::of_width(0.6)),
            Color::BLACK,
        ));
        assert!(problems(&d).contains(&Problem::NarrowSatin { width: 0.6 }));
        let mut d = Design::new("t");
        d.add(Object::new(
            line.clone(),
            Stitch::Satin(SatinStitch {
                split: Some(0.0),
                ..SatinStitch::of_width(9.0)
            }),
            Color::BLACK,
        ));
        assert!(problems(&d).contains(&Problem::WideSatin { width: 9.0 }));
        // Split as it is unless told not to: nothing to say.
        let mut d = Design::new("t");
        d.add(Object::new(
            line,
            Stitch::Satin(SatinStitch::of_width(9.0)),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(0.0, 0.0, 10.0, 1.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        assert!(
            problems(&d)
                .iter()
                .any(|p| matches!(p, Problem::TinyFill { size } if *size == 1.0))
        );
    }

    #[test]
    fn fills_piled_on_each_other_are_dense() {
        let mut d = Design::new("t");
        d.settings.remove_overlaps = false;
        for _ in 0..4 {
            d.add(Object::new(
                rect(-10.0, -10.0, 20.0, 20.0),
                Stitch::Fill(FillStitch::default()),
                Color::BLACK,
            ));
        }
        assert!(
            problems(&d)
                .iter()
                .any(|p| matches!(p, Problem::Dense { thread_per_mm2 } if *thread_per_mm2 > 20.0))
        );
        // One fill alone is as dense as fills are meant to be.
        let mut d = Design::new("t");
        d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        assert_eq!(problems(&d), vec![]);
    }

    #[test]
    fn the_planners_notes_are_passed_on() {
        let mut d = Design::new("t");
        let covered = d.add(Object::new(
            rect(-5.0, -5.0, 10.0, 10.0),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        d.add(Object::new(
            rect(-10.0, -10.0, 20.0, 20.0),
            Stitch::Fill(FillStitch::default()),
            Color::WHITE,
        ));
        let issues = check(&d, &plan(&d));
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].object, Some(covered));
        assert!(matches!(issues[0].problem, Problem::Planner(_)));
    }
}
