//! A machine file looked over and mended: one made elsewhere, opened
//! to be sewn, with the faults that break thread and needles put right
//! without its stitches being planned again.

use super::stream::{Op, Stream, UNITS_PER_MM, Writer};
use crate::model::Lock;

/// A stitch no longer than this, mm, is no stitch: the needle comes
/// down in all but the hole it made, and the thread frays. (It's the
/// least a machine file can say: a tenth of a millimetre.)
pub const SHORT: f64 = 0.1;
/// A stitch longer than this, mm, is more than machines sew.
pub const LONG: f64 = 12.1;
/// Stitches too long are sewn in parts no longer than this, mm.
pub const SPLIT_TO: f64 = 7.0;
/// Thread carried further than this without sewing, mm, is cut: left
/// across, it's caught by what's sewn next.
pub const CUT_OVER: f64 = 3.0;
/// How many needle points at each end of a run are left as they are,
/// however short: a tie is short stitches.
const ENDS: usize = 4;
/// Needle points this near each other, mm, with others between them at
/// a run's end, are a tie.
const TIED: f64 = 0.6;

/// What's put right (see [`mend`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mend {
    /// Stitches no longer than [`SHORT`] are taken out.
    pub short: bool,
    /// Stitches longer than [`LONG`] are sewn in parts.
    pub long: bool,
    /// The thread is cut where it's carried further than [`CUT_OVER`].
    pub cuts: bool,
    /// The thread is tied where it starts and before it's cut, where it
    /// isn't.
    pub ties: bool,
    /// A stop for the thread that's already on is taken out. (Not where
    /// the file doesn't say what its threads are; and such a stop may
    /// be wanted, to lay down an appliqué's cloth.)
    pub same_thread: bool,
}

impl Mend {
    /// Everything that's a fault wherever it's found.
    pub const ALL: Mend = Mend {
        short: true,
        long: true,
        cuts: true,
        ties: true,
        same_thread: false,
    };
}

impl Default for Mend {
    fn default() -> Mend {
        Mend::ALL
    }
}

/// How much of each fault a file had (or, mended, how much was put
/// right).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    pub short: usize,
    pub long: usize,
    /// Places the thread was carried a long way uncut.
    pub uncut: usize,
    /// Ends of the thread left untied.
    pub untied: usize,
    /// Stops for the thread already on.
    pub same_thread: usize,
}

impl Faults {
    pub fn is_empty(&self) -> bool {
        *self == Faults::default()
    }
}

/// A step so long, units, that every move is one command.
const WHOLE: i32 = 1_000_000;

type At = (i32, i32);

fn apart(a: At, b: At) -> f64 {
    f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1)) / UNITS_PER_MM
}

/// A stretch of stitches with no move between them, and what came
/// before it.
struct Stretch {
    points: Vec<At>,
    /// The thread was cut before it (or it's the first of its thread).
    cut: bool,
    /// The thread was changed before it.
    change: bool,
}

/// Whether the stitches at the start of `points` are a tie: the needle
/// comes back to where it's been.
fn tied(points: &[At]) -> bool {
    let near = &points[..points.len().min(ENDS + 2)];
    (0..near.len()).any(|i| (i + 2..near.len()).any(|j| apart(near[i], near[j]) < TIED))
}

/// What's wrong with a machine file's commands, with nothing changed.
pub fn faults(stream: &Stream) -> Faults {
    mend(
        stream,
        &Mend {
            same_thread: true,
            ..Mend::ALL
        },
        Lock::default(),
        WHOLE,
    )
    .1
}

/// A machine file's commands mended (see [`Mend`]), and how much of
/// each fault was put right. `lock`: the ties sewn where there are
/// none. `max_step`: the furthest the format the commands are for can
/// move in one (see [`super::Format::max_step`]).
///
/// The needle points are the file's own but for those taken out and
/// put in: nothing is planned again, and a file with nothing wrong
/// comes back sewing as it did.
pub fn mend(stream: &Stream, what: &Mend, lock: Lock, max_step: i32) -> (Stream, Faults) {
    // The file as stretches of stitches.
    let mut stretches: Vec<Stretch> = Vec::new();
    let (mut cut, mut change) = (true, false);
    let mut open = false;
    for command in &stream.commands {
        match command.op {
            Op::Stitch => {
                if !open {
                    stretches.push(Stretch {
                        points: Vec::new(),
                        cut: std::mem::take(&mut cut),
                        change: std::mem::take(&mut change),
                    });
                    open = true;
                }
                if let Some(stretch) = stretches.last_mut() {
                    stretch.points.push((command.x, command.y));
                }
            }
            Op::Jump => open = false,
            Op::Trim => (open, cut) = (false, true),
            Op::ColorChange => (open, cut, change) = (false, true, true),
            Op::End => break,
        }
    }
    stretches.retain(|stretch| !stretch.points.is_empty());

    let mut found = Faults::default();
    let mut colors = stream.colors.clone();
    let mut thread = 0;
    let known = colors.len() > 1;
    // What comes before each stretch, put right.
    for k in 0..stretches.len() {
        if stretches[k].change {
            thread += 1;
            let same = known && thread < colors.len() && colors[thread] == colors[thread - 1];
            if same {
                found.same_thread += 1;
                if what.same_thread {
                    colors.remove(thread);
                    thread -= 1;
                    stretches[k].change = false;
                }
            }
        }
        if k > 0 && !stretches[k].cut {
            let from = stretches[k - 1].points.last().copied().unwrap_or_default();
            if apart(from, stretches[k].points[0]) > CUT_OVER {
                found.uncut += 1;
                stretches[k].cut = what.cuts;
            }
        }
    }
    // Each stretch's own stitches.
    for stretch in &mut stretches {
        let points = &mut stretch.points;
        // Too short: but for those at its ends, which may be a tie.
        let last = points.len().saturating_sub(ENDS);
        let mut kept: Vec<At> = Vec::with_capacity(points.len());
        for (i, &p) in points.iter().enumerate() {
            let short = kept.last().is_some_and(|&before| apart(before, p) <= SHORT + 1e-9);
            if short && (ENDS..last).contains(&i) {
                found.short += 1;
                if what.short {
                    continue;
                }
            }
            kept.push(p);
        }
        // Too long: in equal parts.
        let mut sewn: Vec<At> = Vec::with_capacity(kept.len());
        for &p in &kept {
            if let Some(&before) = sewn.last() {
                let length = apart(before, p);
                if length > LONG {
                    found.long += 1;
                    if what.long {
                        let parts = (length / SPLIT_TO).ceil() as i32;
                        let part = |a: i32, b: i32, k: i32| {
                            a + (f64::from(b - a) * f64::from(k) / f64::from(parts)).round() as i32
                        };
                        sewn.extend((1..parts).map(|k| (part(before.0, p.0, k), part(before.1, p.1, k))));
                    }
                }
            }
            sewn.push(p);
        }
        *points = sewn;
    }

    // Written again.
    let mut out = Writer {
        commands: Vec::new(),
        at: (0, 0),
        max_step: max_step.clamp(1, WHOLE),
        lock,
    };
    for k in 0..stretches.len() {
        let stretch = &stretches[k];
        let cut_after = stretches.get(k + 1).is_none_or(|next| next.cut || next.change);
        if k > 0 && (stretch.cut || stretch.change) {
            out.push(Op::Trim, out.at);
        }
        if stretch.change {
            out.push(Op::ColorChange, out.at);
        }
        let mut points = stretch.points.clone();
        points.dedup();
        let (mut tie_in, mut tie_off) = (false, false);
        if points.len() >= 2 {
            let back: Vec<At> = points.iter().rev().copied().collect();
            if (stretch.cut || stretch.change || k == 0) && !tied(&points) {
                found.untied += 1;
                tie_in = what.ties;
            }
            if cut_after && !tied(&back) {
                found.untied += 1;
                tie_off = what.ties;
            }
            out.run_tied(&points, tie_in, tie_off);
        } else {
            // (A lone needle point: as it was.)
            out.travel(Op::Jump, points[0]);
            out.push(Op::Stitch, points[0]);
        }
    }
    if !out.commands.is_empty() {
        out.push(Op::Trim, out.at);
        out.push(Op::End, out.at);
    }
    let mended = Stream {
        name: stream.name.clone(),
        commands: out.commands,
        colors,
        // (Mended, it's as much as was read.)
        cut_short: stream.cut_short,
    };
    (mended, found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::{Command, Format, read_stream, testing::sample, write};
    use crate::model::Color;

    fn stream(commands: &[(Op, i32, i32)], colors: &[Color]) -> Stream {
        Stream {
            name: "t".into(),
            commands: commands.iter().map(|&(op, x, y)| Command { op, x, y }).collect(),
            colors: colors.to_vec(),
            cut_short: false,
        }
    }

    fn stitches(s: &Stream) -> Vec<At> {
        (s.commands.iter())
            .filter(|c| c.op == Op::Stitch)
            .map(|c| (c.x, c.y))
            .collect()
    }

    /// A line of stitches 2 mm long from (x, y), tied at both ends.
    fn tied_line(x: i32, y: i32, count: i32) -> Vec<(Op, i32, i32)> {
        let mut line = vec![(Op::Stitch, x, y), (Op::Stitch, x + 4, y), (Op::Stitch, x, y)];
        line.extend((1..=count).map(|k| (Op::Stitch, x + 20 * k, y)));
        let end = x + 20 * count;
        line.extend([(Op::Stitch, end - 4, y), (Op::Stitch, end, y)]);
        line
    }

    #[test]
    fn a_file_as_the_engine_writes_it_has_nothing_to_mend() {
        for format in [Format::Pes, Format::Dst, Format::Jef] {
            let file = write(&sample(), format, Lock::default()).unwrap();
            let read = read_stream(&file, format).unwrap();
            // (But for its pause in the one thread, which is meant.)
            let pause = Faults {
                same_thread: usize::from(format.keeps_colors()),
                ..Faults::default()
            };
            assert_eq!(faults(&read), pause, "{format:?}");
            let (mended, found) = mend(&read, &Mend::ALL, Lock::default(), format.max_step());
            assert_eq!(found, pause);
            assert_eq!(stitches(&mended), stitches(&read), "{format:?}");
            assert_eq!(mended.colors, read.colors);
        }
    }

    #[test]
    fn stitches_too_short_and_too_long_are_put_right() {
        let mut line = tied_line(0, 0, 10);
        // Two needle points in all but the same hole, half way along;
        // and then one stitch of 30 mm.
        line.splice(8..8, [(Op::Stitch, 101, 0), (Op::Stitch, 100, 1)]);
        let at = line.len() - 2;
        for command in &mut line[at - 3..] {
            command.1 += 300;
        }
        let file = stream(&line, &[]);
        let found = faults(&file);
        assert_eq!((found.short, found.long, found.uncut, found.untied), (2, 1, 0, 0));
        let (mended, put_right) = mend(&file, &Mend::ALL, Lock::default(), 121);
        assert_eq!(put_right, found);
        assert_eq!(faults(&mended), Faults::default());
        let sewn = stitches(&mended);
        assert!(!sewn.contains(&(101, 0)) && !sewn.contains(&(100, 1)));
        let longest = sewn.windows(2).map(|w| apart(w[0], w[1])).fold(0.0, f64::max);
        assert!(longest <= SPLIT_TO + 0.1, "{longest}");
        // Asked for nothing, nothing's changed.
        let none = Mend {
            short: false,
            long: false,
            cuts: false,
            ties: false,
            same_thread: false,
        };
        let (same, found) = mend(&file, &none, Lock::default(), 1000);
        assert_eq!((found.short, found.long), (1, 1));
        assert_eq!(stitches(&same), stitches(&file));
    }

    #[test]
    fn thread_carried_a_long_way_is_cut_and_loose_ends_are_tied() {
        // Two lines with no ties, 20 mm apart, a jump between them and
        // no cut; then a hop of 1 mm to a third.
        let mut commands: Vec<(Op, i32, i32)> = (0..=5).map(|k| (Op::Stitch, 20 * k, 0)).collect();
        commands.push((Op::Jump, 300, 0));
        commands.extend((0..=5).map(|k| (Op::Stitch, 300 + 20 * k, 0)));
        commands.push((Op::Jump, 400, 10));
        commands.extend((0..=5).map(|k| (Op::Stitch, 400 + 20 * k, 10)));
        commands.extend([(Op::Trim, 500, 10), (Op::End, 500, 10)]);
        let file = stream(&commands, &[]);
        // Untied: the start, either side of the long jump, and the end.
        let found = faults(&file);
        assert_eq!((found.uncut, found.untied, found.short, found.long), (1, 4, 0, 0));
        let (mended, _) = mend(&file, &Mend::ALL, Lock::default(), 121);
        assert_eq!(faults(&mended), Faults::default());
        assert_eq!(mended.count(Op::Trim), 2);
        // Its own needle points are all still there, in their order.
        let sewn = stitches(&mended);
        let mut own = stitches(&file).into_iter().peekable();
        for p in &sewn {
            if own.peek() == Some(p) {
                own.next();
            }
        }
        assert_eq!(own.next(), None);
        assert!(sewn.len() > stitches(&file).len());
        // Without ties asked for, the cut alone.
        let only = Mend {
            ties: false,
            ..Mend::ALL
        };
        let (cut, _) = mend(&file, &only, Lock::default(), 121);
        assert_eq!((cut.count(Op::Trim), stitches(&cut).len()), (2, stitches(&file).len()));
    }

    #[test]
    fn a_stop_for_the_thread_already_on_is_taken_out_when_asked() {
        let (red, blue) = (Color::rgb(200, 0, 0), Color::rgb(0, 0, 200));
        let mut commands = tied_line(0, 0, 5);
        commands.extend([(Op::Trim, 100, 0), (Op::ColorChange, 100, 0)]);
        commands.extend(tied_line(0, 50, 5));
        commands.extend([(Op::Trim, 100, 50), (Op::ColorChange, 100, 50)]);
        commands.extend(tied_line(0, 100, 5));
        let file = stream(&commands, &[red, red, blue]);
        assert_eq!(faults(&file).same_thread, 1);
        // Left, unless it's asked for: it may be a pause that's wanted.
        let (kept, found) = mend(&file, &Mend::ALL, Lock::default(), 121);
        assert_eq!((found.same_thread, kept.count(Op::ColorChange)), (1, 2));
        assert_eq!(kept.colors, vec![red, red, blue]);
        let all = Mend {
            same_thread: true,
            ..Mend::ALL
        };
        let (joined, _) = mend(&file, &all, Lock::default(), 121);
        assert_eq!((joined.count(Op::ColorChange), &joined.colors), (1, &vec![red, blue]));
        assert_eq!(stitches(&joined), stitches(&file));
        // A file that doesn't say its threads keeps its stops.
        let unsaid = stream(&commands, &[]);
        assert_eq!(faults(&unsaid).same_thread, 0);
    }
}
