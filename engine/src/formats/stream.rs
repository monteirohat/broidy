//! The command stream: a stitch plan as a machine reads one, a command
//! at a time. Every machine format is written from this, and read back
//! into it.

use crate::geom::{Point, pt};
use crate::model::{Color, Lock, LockStyle, ObjectId};
use crate::plan::{ColorBlock, Run, Span, StitchPlan};
use crate::stitch::Layer;

use super::ReadError;

/// What a machine can be told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    /// Move there and put the needle down.
    Stitch,
    /// Move there without sewing.
    Jump,
    /// Cut the thread.
    Trim,
    /// Stop for the next thread (or, the thread being the same, just
    /// stop).
    ColorChange,
    /// The design is done.
    End,
}

/// One command, with where the needle is once it's carried out: tenths
/// of a millimetre from where the machine started, x right and y down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub op: Op,
    pub x: i32,
    pub y: i32,
}

/// A design as commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stream {
    pub name: String,
    pub commands: Vec<Command>,
    /// The thread sewn up to each color change, and after the last: one
    /// more than there are changes (none for an empty design).
    pub colors: Vec<Color>,
}

/// Machine units to the millimetre.
pub const UNITS_PER_MM: f64 = 10.0;
/// No coordinate goes further than this from the start, units (a
/// metre): formats keep them in 16 bits or less.
const LIMIT: i32 = 10_000;

fn units(p: Point) -> (i32, i32) {
    let u = |v: f64| (v * UNITS_PER_MM).round().clamp(-LIMIT as f64, LIMIT as f64) as i32;
    (u(p.x), u(p.y))
}

/// Where the needle is after a move of `by` from `at`, units. No hoop
/// is a metre wide, so a file that takes the needle further than that
/// from where it started is damaged, and adding up its moves can't
/// overflow.
pub(crate) fn moved(at: i32, by: i32) -> Result<i32, ReadError> {
    let to = at.saturating_add(by);
    if to.abs() > LIMIT {
        return Err(ReadError::Malformed("a stitch over a metre from the start"));
    }
    Ok(to)
}

impl Stream {
    /// A plan as commands. `lock`: the ties sewn where the thread starts
    /// and before it's cut. `max_step`: the furthest, along either axis,
    /// the format can say in one command; longer moves are sewn (or
    /// jumped) in equal parts.
    ///
    /// Each run is: a jump to its start, the needle down there, a tie,
    /// its stitches, a tie. Between two runs of a block the thread is
    /// cut (unless the second is carried to); between blocks it's cut and changed; after the last it's cut
    /// and the design ends.
    pub fn from_plan(plan: &StitchPlan, lock: Lock, max_step: i32) -> Stream {
        let mut out = Writer {
            commands: Vec::new(),
            at: (0, 0),
            max_step: max_step.max(1),
            lock,
        };
        let mut colors = Vec::new();
        for block in &plan.blocks {
            let mut first_of_block = true;
            for run in &block.runs {
                let mut points: Vec<(i32, i32)> =
                    run.points.iter().filter(|p| p.is_finite()).map(|&p| units(p)).collect();
                points.dedup();
                if points.len() < 2 {
                    continue;
                }
                // (Carried to within a block, the thread isn't cut.)
                if !out.commands.is_empty() && (first_of_block || !run.carried) {
                    out.push(Op::Trim, out.at);
                }
                if first_of_block {
                    if !colors.is_empty() {
                        out.push(Op::ColorChange, out.at);
                    }
                    colors.push(block.color);
                    first_of_block = false;
                }
                out.run(&points);
            }
        }
        if !out.commands.is_empty() {
            out.push(Op::Trim, out.at);
            out.push(Op::End, out.at);
        }
        Stream {
            name: plan.name.clone(),
            commands: out.commands,
            colors,
        }
    }

    /// The commands as a plan again: each unbroken stretch of stitches a
    /// run, a new block at each color change. A file that doesn't name
    /// its threads gets a stand-in set (see [`STAND_INS`]).
    ///
    /// Any move without sewing ends a run, cut or not: a plan has no
    /// way to say the thread was carried.
    pub fn to_plan(&self) -> StitchPlan {
        let color = |i: usize| self.colors.get(i).copied().unwrap_or(STAND_INS[i % STAND_INS.len()]);
        let mut blocks: Vec<ColorBlock> = Vec::new();
        // Which thread (counting color changes) the last block is in.
        let mut last_thread: Option<usize> = None;
        let mut thread = 0;
        let mut run: Vec<Point> = Vec::new();
        let mut close = |run: &mut Vec<Point>, thread: usize| {
            run.dedup();
            if run.len() >= 2 {
                if last_thread != Some(thread) {
                    let stop_before = blocks.last().is_some_and(|b| b.color == color(thread));
                    blocks.push(ColorBlock {
                        color: color(thread),
                        spool: None,
                        stop_before,
                        stop_asked: stop_before,
                        runs: Vec::new(),
                    });
                    last_thread = Some(thread);
                }
                let spans = vec![Span {
                    start: 0,
                    object: ObjectId(0),
                    layer: Layer::Top,
                }];
                blocks.last_mut().unwrap().runs.push(Run {
                    points: std::mem::take(run),
                    spans,
                    carried: false,
                });
            }
            run.clear();
        };
        for c in &self.commands {
            match c.op {
                Op::Stitch => run.push(pt(c.x as f64 / UNITS_PER_MM, c.y as f64 / UNITS_PER_MM)),
                Op::Jump | Op::Trim => close(&mut run, thread),
                Op::ColorChange => {
                    close(&mut run, thread);
                    thread += 1;
                }
                Op::End => break,
            }
        }
        close(&mut run, thread);
        StitchPlan {
            name: self.name.clone(),
            blocks,
            notes: Vec::new(),
        }
    }

    fn box_of(&self, counts: impl Fn(Op) -> bool) -> (i32, i32, i32, i32) {
        let mut b: Option<(i32, i32, i32, i32)> = None;
        for c in self.commands.iter().filter(|c| counts(c.op)) {
            b = Some(match b {
                None => (c.x, c.y, c.x, c.y),
                Some((x0, y0, x1, y1)) => (x0.min(c.x), y0.min(c.y), x1.max(c.x), y1.max(c.y)),
            });
        }
        b.unwrap_or((0, 0, 0, 0))
    }

    /// The box round every place the needle goes, sewing or not, units:
    /// (min x, min y, max x, max y). Zeros for an empty stream.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        self.box_of(|op| matches!(op, Op::Stitch | Op::Jump))
    }

    /// The box round the needle points alone.
    pub fn stitch_bounds(&self) -> (i32, i32, i32, i32) {
        self.box_of(|op| op == Op::Stitch)
    }

    pub fn count(&self, op: Op) -> usize {
        self.commands.iter().filter(|c| c.op == op).count()
    }

    /// Each command with how far it moved the needle: (command, dx, dy).
    pub fn moves(&self) -> impl Iterator<Item = (Command, i32, i32)> + '_ {
        let mut at = (0, 0);
        self.commands.iter().map(move |&c| {
            let d = (c.x - at.0, c.y - at.1);
            at = (c.x, c.y);
            (c, d.0, d.1)
        })
    }
}

/// The threads shown for a file that doesn't say what its threads are.
pub const STAND_INS: [Color; 8] = [
    Color::rgb(30, 30, 30),
    Color::rgb(200, 40, 40),
    Color::rgb(30, 90, 170),
    Color::rgb(240, 180, 30),
    Color::rgb(40, 140, 70),
    Color::rgb(130, 60, 150),
    Color::rgb(230, 120, 30),
    Color::rgb(90, 90, 90),
];

pub(super) struct Writer {
    pub commands: Vec<Command>,
    pub at: (i32, i32),
    pub max_step: i32,
    pub lock: Lock,
}

impl Writer {
    pub fn push(&mut self, op: Op, to: (i32, i32)) {
        self.commands.push(Command { op, x: to.0, y: to.1 });
        self.at = to;
    }

    /// A move to `to`, in as many equal parts as keep each within the
    /// format's reach.
    pub fn travel(&mut self, op: Op, to: (i32, i32)) {
        let from = self.at;
        let far = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        let parts = (far + self.max_step - 1) / self.max_step;
        for k in 1..parts {
            // Rounded part by part from the ends, so no step can come
            // out longer than the whole divided evenly, rounded up.
            let along = |a: i32, b: i32| a + ((b - a) as f64 * k as f64 / parts as f64).round() as i32;
            self.push(op, (along(from.0, to.0), along(from.1, to.1)));
        }
        self.push(op, to);
    }

    /// The tie's needle points, from `at`, laid along `dir`.
    fn tie(&mut self, dir: Point) {
        let len = (self.lock.length * UNITS_PER_MM).round().max(1.0);
        let at = self.at;
        let off = |v: Point| (at.0 + (v.x * len).round() as i32, at.1 + (v.y * len).round() as i32);
        let lap: Vec<(i32, i32)> = match self.lock.style {
            LockStyle::None => return,
            LockStyle::Back => vec![off(dir), at],
            LockStyle::Triangle => vec![off(dir), off(dir.rotated(std::f64::consts::FRAC_PI_3)), at],
        };
        if lap[0] == at {
            return;
        }
        let stitches = self.lock.stitches as usize;
        // Whole laps, so the tie ends where it began.
        let laps = stitches.div_ceil(lap.len());
        for _ in 0..laps {
            for &p in &lap {
                self.push(Op::Stitch, p);
            }
        }
    }

    /// One run: `points` are its needle points, no two alike in a row.
    fn run(&mut self, pts: &[(i32, i32)]) {
        self.run_tied(pts, true, true);
    }

    /// A run, tied where it starts and where it ends as asked.
    pub fn run_tied(&mut self, pts: &[(i32, i32)], tie_in: bool, tie_off: bool) {
        let dir = |a: (i32, i32), b: (i32, i32)| pt((b.0 - a.0) as f64, (b.1 - a.1) as f64).normalized();
        // To the start without sewing, then the needle down there.
        self.travel(Op::Jump, pts[0]);
        self.push(Op::Stitch, pts[0]);
        // Tied in along the first stitch, where the stitches that follow cover it.
        if tie_in {
            self.tie(dir(pts[0], pts[1]));
        }
        for &p in &pts[1..] {
            self.travel(Op::Stitch, p);
        }
        // Tied off back along the last stitch.
        let n = pts.len();
        if tie_off {
            self.tie(dir(pts[n - 1], pts[n - 2]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{ColorBlock, Run};

    const RED: Color = Color::rgb(200, 0, 0);
    const BLUE: Color = Color::rgb(0, 0, 200);

    fn run(points: &[(f64, f64)]) -> Run {
        Run {
            points: points.iter().map(|&(x, y)| pt(x, y)).collect(),
            spans: vec![Span {
                start: 0,
                object: ObjectId(1),
                layer: Layer::Top,
            }],
            carried: false,
        }
    }

    fn two_blocks() -> StitchPlan {
        StitchPlan {
            name: "t".into(),
            blocks: vec![
                ColorBlock {
                    color: RED,
                    spool: None,
                    stop_before: false,
                    stop_asked: false,
                    runs: vec![
                        run(&[(1.0, 1.0), (4.0, 1.0), (7.0, 1.0)]),
                        run(&[(20.0, 5.0), (23.0, 5.0)]),
                    ],
                },
                ColorBlock {
                    color: BLUE,
                    spool: None,
                    stop_before: false,
                    stop_asked: false,
                    runs: vec![run(&[(0.0, 10.0), (3.0, 10.0)])],
                },
            ],
            notes: Vec::new(),
        }
    }

    fn ops(s: &Stream) -> String {
        s.commands
            .iter()
            .map(|c| match c.op {
                Op::Stitch => 's',
                Op::Jump => 'j',
                Op::Trim => 't',
                Op::ColorChange => 'c',
                Op::End => 'e',
            })
            .collect()
    }

    #[test]
    fn a_plan_becomes_jumps_stitches_cuts_and_changes() {
        let s = Stream::from_plan(&two_blocks(), Lock::NONE, 121);
        // Jump in and land, two stitches; cut, jump (two parts: it's 13 mm), land, a stitch;
        // cut and change thread, jump (two parts), land, a stitch; cut and end.
        assert_eq!(ops(&s), "jsss".to_string() + "tjjss" + "tcjjss" + "te");
        assert_eq!(s.colors, vec![RED, BLUE]);
        assert_eq!((s.commands[0].x, s.commands[0].y), (10, 10));
        assert_eq!(s.bounds(), (0, 10, 230, 100));
    }

    #[test]
    fn no_move_is_longer_than_the_format_can_say() {
        let plan = StitchPlan {
            name: String::new(),
            blocks: vec![ColorBlock {
                color: RED,
                spool: None,
                stop_before: false,
                stop_asked: false,
                runs: vec![run(&[(0.0, 0.0), (30.05, 12.0), (-41.0, 12.3)])],
            }],
            notes: Vec::new(),
        };
        for max in [121, 127, 30, 7] {
            let s = Stream::from_plan(&plan, Lock::default(), max);
            let mut at = (0, 0);
            for c in &s.commands {
                assert!(
                    (c.x - at.0).abs() <= max && (c.y - at.1).abs() <= max,
                    "max {max}: {at:?} to {c:?}"
                );
                at = (c.x, c.y);
            }
            assert_eq!(at, (-410, 123));
        }
    }

    #[test]
    fn ties_are_sewn_at_both_ends_of_every_run() {
        let plain = Stream::from_plan(&two_blocks(), Lock::NONE, 121);
        let tied = Stream::from_plan(&two_blocks(), Lock::default(), 121);
        // Four tie stitches at each end of each of the three runs.
        assert_eq!(tied.count(Op::Stitch), plain.count(Op::Stitch) + 3 * 8);
        // The first: forward along the first stitch by 0.4 mm and back, twice.
        let at: Vec<(i32, i32)> = tied.commands[1..6].iter().map(|c| (c.x, c.y)).collect();
        assert_eq!(at, vec![(10, 10), (14, 10), (10, 10), (14, 10), (10, 10)]);
        let triangle = Stream::from_plan(
            &two_blocks(),
            Lock {
                style: LockStyle::Triangle,
                length: 0.6,
                stitches: 3,
            },
            121,
        );
        let at: Vec<(i32, i32)> = triangle.commands[1..5].iter().map(|c| (c.x, c.y)).collect();
        assert_eq!(at, vec![(10, 10), (16, 10), (13, 15), (10, 10)]);
    }

    #[test]
    fn commands_read_back_as_the_plan() {
        let plan = two_blocks();
        let back = Stream::from_plan(&plan, Lock::NONE, 121).to_plan();
        assert_eq!(back.blocks.len(), 2);
        for (a, b) in plan.blocks.iter().zip(&back.blocks) {
            assert_eq!(a.color, b.color);
            assert_eq!(a.runs.len(), b.runs.len());
            for (r, s) in a.runs.iter().zip(&b.runs) {
                assert_eq!(r.points, s.points);
            }
        }
    }

    #[test]
    fn an_empty_plan_is_no_commands() {
        let s = Stream::from_plan(&StitchPlan::default(), Lock::default(), 121);
        assert!(s.commands.is_empty() && s.colors.is_empty());
        assert_eq!(s.bounds(), (0, 0, 0, 0));
    }
}
