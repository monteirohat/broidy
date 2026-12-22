//! Machine files: a stitch plan written in each maker's format, and
//! read back from it.
//!
//! Every format goes through the same [`Stream`] of commands (stitch,
//! jump, cut, change thread, end). A writer turns a stream into bytes; a
//! reader turns bytes into a stream. What differs between formats is
//! only how far one command can move, and how the bytes spell it.
//!
//! A file that ends before it should (a download that stopped part way,
//! a stick pulled out while it was written) is read as far as it goes:
//! every whole record before it stops, never part of one, and said to
//! be cut short ([`Stream::cut_short`]). What tells each format's file
//! cut short is its own: a DST, a JEF, a PEC (and the PEC block of a
//! PES), a PEN and a ZHS end with a record that says so, which it hasn't;
//! a VP3 says how long each thread's block is, and is shorter, or has
//! fewer threads than it says; an EXP has no end, and stops in the
//! middle of a record. One cut before anything could be placed (in its
//! header or its list of threads, or before two needle points) is
//! refused as cut short ([`ReadError::Truncated`]), and what isn't the
//! format's file at all isn't taken for one cut short: see each
//! reader for how it's told.
//!
//! A VP3 and a PES of version 5 or later say what each thread is, its
//! chart, number and name: [`read`] has each block the spool its file
//! names, and [`write`] names each thread's spool in a VP3 (a PES is
//! written as version 1, which names none).

mod dst;
mod exp;
pub mod inf;
mod jef;
mod kept;
pub mod mend;
mod palettes;
mod pec;
mod pen;
mod pes;
mod stream;
mod vp3;
mod zhs;

pub use kept::{read_plan, write_plan};
pub use palettes::{JEF_NUMBERS, JEF_THREADS, PEC_SEWN, PEC_THREADS};
pub use stream::{Command, Op, STAND_INS, Stream, UNITS_PER_MM};
pub use zhs::read as read_zhs;
pub(crate) use zhs::stream as zhs_stream;

use crate::model::{Lock, Spool};
use crate::plan::StitchPlan;

/// A machine file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// Tajima: read by nearly every machine. No thread colors.
    Dst,
    /// Melco / Bernina. No thread colors.
    Exp,
    /// Brother, Baby Lock, Bernette.
    Pes,
    /// Brother's older format: the part of a PES the machine sews from.
    Pec,
    /// Janome, Elna, Kenmore.
    Jef,
    /// Husqvarna Viking, Pfaff.
    Vp3,
    /// What a Brother Skitch (PP1) is sent over Bluetooth. No thread
    /// colors.
    Pen,
}

impl Format {
    pub const ALL: [Format; 7] = [
        Format::Dst,
        Format::Exp,
        Format::Pes,
        Format::Pec,
        Format::Jef,
        Format::Vp3,
        Format::Pen,
    ];

    /// The file extension, lower case, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Dst => "dst",
            Format::Exp => "exp",
            Format::Pes => "pes",
            Format::Pec => "pec",
            Format::Jef => "jef",
            Format::Vp3 => "vp3",
            Format::Pen => "pen",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Format> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        Format::ALL.into_iter().find(|f| f.extension() == ext)
    }

    /// The furthest one command can move the needle along either axis,
    /// in tenths of a millimetre.
    pub fn max_step(self) -> i32 {
        match self {
            // (A PEN says where, not how far: this only keeps its
            // stitches a length the machine sews.)
            Format::Dst | Format::Pen => 121,
            // A little inside what the bytes could hold, where machines
            // are known to balk at the longest moves.
            Format::Pes | Format::Pec => 120,
            Format::Exp | Format::Jef => 127,
            Format::Vp3 => 255,
        }
    }

    /// Whether the file says what its threads' colors are.
    pub fn keeps_colors(self) -> bool {
        !matches!(self, Format::Dst | Format::Exp | Format::Pen)
    }

    /// How many threads a file lists at most, a stop counting as one
    /// more (a machine is stopped by being told to change thread): a
    /// Brother file counts them less one in a byte, a VP3 in a byte.
    /// None, where a file holds as many as a design has.
    pub fn most_threads(self) -> Option<usize> {
        match self {
            Format::Pes | Format::Pec => Some(256),
            Format::Vp3 => Some(255),
            Format::Dst | Format::Exp | Format::Jef | Format::Pen => None,
        }
    }
}

/// A design a format's file can't hold: it's written in none, where it
/// would be written wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// It has more threads, each stop counting as one more, than the
    /// format lists (see [`Format::most_threads`]).
    Threads { has: usize, most: usize },
    /// It's in more parts (a stretch of stitches, or a move between
    /// two) than the first half of a PES lists. A PEC holds it: the
    /// half a machine sews from, which has no such list.
    Parts { has: usize, most: usize },
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Threads { has, most } => write!(
                f,
                "the design has {has} threads (a stop counts as one more), and a file of this format holds {most} at most"
            ),
            WriteError::Parts { has, most } => write!(
                f,
                "the design is in {has} parts (stretches of stitches and the moves between them), and a PES file \
                 lists {most} at most: a PEC file holds it"
            ),
        }
    }
}

impl std::error::Error for WriteError {}

/// A machine file that couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// It doesn't start the way this format's files do.
    NotThisFormat,
    /// It ends before anything in it can be placed: in its header, its
    /// list of threads, or before it has two needle points. (One that
    /// ends later is read as far as it goes: see [`Stream::cut_short`].)
    Truncated,
    /// It says something this format doesn't allow.
    Malformed(&'static str),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NotThisFormat => write!(f, "not a file of this format"),
            ReadError::Truncated => write!(f, "the file is cut short"),
            ReadError::Malformed(what) => write!(f, "the file is damaged: {what}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// A plan as the bytes of a machine file. `lock`: the ties sewn where
/// the thread starts and before it's cut (see [`Stream::from_plan`]).
/// Refused, where the format can't hold the design. A VP3 names each
/// thread's spool, where the plan says it's one, in the thread's block;
/// the other formats are written as ever (a PES as version 1, which
/// names none).
pub fn write(plan: &StitchPlan, format: Format, lock: Lock) -> Result<Vec<u8>, WriteError> {
    let (stream, spools) = Stream::from_plan_spooled(plan, lock, format.max_step());
    write_spooled(&stream, &spools, format)
}

/// A stream of commands as the bytes of a machine file. No move in it
/// may be longer than the format's [`Format::max_step`]. Refused, where
/// the format can't hold it: nothing's written that says less than the
/// design has.
pub fn write_stream(stream: &Stream, format: Format) -> Result<Vec<u8>, WriteError> {
    write_spooled(stream, &[], format)
}

/// A stream of commands as the bytes of a machine file
/// ([`write_stream`]), with the spool each of its threads is (one to
/// each of its colors, in order), where a format names them.
fn write_spooled(stream: &Stream, spools: &[Option<Spool>], format: Format) -> Result<Vec<u8>, WriteError> {
    // (As many threads as it's told to change to, or as it names.)
    let has = (stream.count(Op::ColorChange) + 1).max(stream.colors.len());
    if let Some(most) = format.most_threads().filter(|&most| has > most) {
        return Err(WriteError::Threads { has, most });
    }
    Ok(match format {
        Format::Dst => dst::write(stream),
        Format::Exp => exp::write(stream),
        Format::Pes => pes::write(stream)?,
        Format::Pec => pec::write_file(stream),
        Format::Jef => jef::write(stream),
        Format::Vp3 => vp3::write(stream, spools),
        Format::Pen => pen::write(stream),
    })
}

/// A machine file's commands: as far as it goes, where it's cut short
/// ([`Stream::cut_short`]).
pub fn read_stream(bytes: &[u8], format: Format) -> Result<Stream, ReadError> {
    let stream = match format {
        Format::Dst => dst::read(bytes),
        Format::Exp => exp::read(bytes),
        Format::Pes => pes::read(bytes),
        Format::Pec => pec::read_file(bytes),
        Format::Jef => jef::read(bytes),
        Format::Vp3 => vp3::read(bytes),
        Format::Pen => pen::read(bytes),
    }?;
    something_to_sew(stream)
}

/// The spool each of a stream's threads is (counting changes of thread,
/// from 0), where its file names one.
pub(crate) type Spools = Vec<Option<Spool>>;

/// A VP3's commands ([`read_stream`]), with how many of its threads
/// each design in it has, in the file's order: a VP3 can hold several
/// designs, each with its own middle and threads, all of them read one
/// after another; and the spool each thread is, where its block names
/// one.
pub(crate) fn read_vp3(bytes: &[u8]) -> Result<(Stream, Vec<usize>, Spools), ReadError> {
    let (stream, designs, spools) = vp3::read_designs(bytes)?;
    Ok((something_to_sew(stream)?, designs, spools))
}

/// A machine file's commands ([`read_stream`]), with the spool each of
/// its threads is (counting changes of thread, from 0), where the file
/// names one: a VP3 in each thread's block, a PES of version 5 or later
/// in its list of threads. The other formats name none.
pub(crate) fn read_spooled(bytes: &[u8], format: Format) -> Result<(Stream, Vec<Option<Spool>>), ReadError> {
    match format {
        Format::Vp3 => read_vp3(bytes).map(|(stream, _, spools)| (stream, spools)),
        Format::Pes => {
            let (stream, spools) = pes::read_spooled(bytes)?;
            Ok((something_to_sew(stream)?, spools))
        }
        _ => Ok((read_stream(bytes, format)?, Vec::new())),
    }
}

/// A stream read from a file, where it's whole or has something to sew
/// before it was cut short; one cut before it had is refused as cut
/// short, nothing in it placed.
pub(crate) fn something_to_sew(stream: Stream) -> Result<Stream, ReadError> {
    if stream.cut_short && stream.to_plan().is_empty() {
        return Err(ReadError::Truncated);
    }
    Ok(stream)
}

/// A machine file as a plan: its needle points, in runs and blocks,
/// each block the spool the file names its thread as, where it names
/// one (a VP3, a PES of version 5 or later). (Whether it was cut short
/// is [`read_stream`]'s to say.)
pub fn read(bytes: &[u8], format: Format) -> Result<StitchPlan, ReadError> {
    read_spooled(bytes, format).map(|(stream, spools)| stream.to_plan_spooled(&spools))
}

/// Bytes read in order, with the file ending early an error.
pub(crate) struct Bytes<'a> {
    data: &'a [u8],
    pub at: usize,
}

impl<'a> Bytes<'a> {
    pub fn new(data: &'a [u8]) -> Bytes<'a> {
        Bytes { data, at: 0 }
    }

    pub fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], ReadError> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.data.len())
            .ok_or(ReadError::Truncated)?;
        let out = &self.data[self.at..end];
        self.at = end;
        Ok(out)
    }

    pub fn skip(&mut self, n: usize) -> Result<(), ReadError> {
        self.take(n).map(|_| ())
    }

    pub fn seek(&mut self, to: usize) -> Result<(), ReadError> {
        if to > self.data.len() {
            return Err(ReadError::Truncated);
        }
        self.at = to;
        Ok(())
    }

    pub fn u8(&mut self) -> Result<u8, ReadError> {
        Ok(self.take(1)?[0])
    }

    pub fn i8(&mut self) -> Result<i8, ReadError> {
        Ok(self.u8()? as i8)
    }

    pub fn u16_le(&mut self) -> Result<u16, ReadError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn u16_be(&mut self) -> Result<u16, ReadError> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn i16_be(&mut self) -> Result<i16, ReadError> {
        Ok(self.u16_be()? as i16)
    }

    pub fn i32_le(&mut self) -> Result<i32, ReadError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn u32_le(&mut self) -> Result<u32, ReadError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn i32_be(&mut self) -> Result<i32, ReadError> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn u32_be(&mut self) -> Result<u32, ReadError> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// What a file says in words, as they read: its bytes as UTF-8 where
/// they're that (as this engine writes them), and otherwise as the
/// letters of Windows' western code page (1252), as makers' software
/// wrote them, so that no byte is lost or refused; with bytes of nothing
/// and other controls left out, and the spaces round it.
pub(crate) fn words_of(bytes: &[u8]) -> String {
    /// The letters of the code page from 0x80 to 0x9F; those it has none
    /// for are controls, and are left out with the others.
    const FROM_80: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    let read: String = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => (bytes.iter())
            .map(|&byte| match byte {
                0x80..=0x9F => FROM_80[usize::from(byte - 0x80)],
                _ => char::from(byte),
            })
            .collect(),
    };
    let words: String = read.chars().filter(|c| !c.is_control()).collect();
    words.trim().to_string()
}

/// The spool a file names a thread as: its chart, its number there and
/// its name, as the file says them ([`words_of`]). A name that's a
/// color's code ("#c81e28", which is what a thread of no spool is
/// called in a VP3 this engine writes) is no name. None, where nothing
/// is said.
pub(crate) fn spool_said(chart: String, number: String, name: String) -> Option<Spool> {
    let code = name.len() == 7 && name.starts_with('#') && name.bytes().skip(1).all(|b| b.is_ascii_hexdigit());
    let spool = Spool {
        chart,
        number,
        name: if code { String::new() } else { name },
    };
    (spool != Spool::default()).then_some(spool)
}

/// A design's name in the plain letters a machine's screen can show.
pub(crate) fn plain_name(name: &str, most: usize) -> String {
    name.chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .take(most)
        .collect()
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Color, Design, FillStitch, Object, RunStitch, SatinStitch, Stitch};

    /// A ZHS's records and the file of them, made as the reader reads
    /// them (the engine writes none).
    pub(crate) use super::zhs::testing as zhs;

    /// VP3s of several designs, made as the reader reads them (the
    /// engine writes one to a file).
    pub(crate) use super::vp3::testing as vp3;

    /// PES files of version 6, which list their threads, made as the
    /// reader reads them (the engine writes version 1).
    pub(crate) use super::pes::testing as pes;

    /// A small design with everything a format has to carry: three
    /// threads, a cut within one, a stop, moves longer than any format
    /// says in one command.
    pub fn sample() -> StitchPlan {
        let mut d = Design::new("Sample");
        let red = Color::rgb(237, 23, 31);
        let blue = Color::rgb(10, 85, 163);
        d.add(Object::new(
            Path::rect(Rect::new(pt(-20.0, -15.0), pt(5.0, 0.0))),
            Stitch::Fill(FillStitch::default()),
            red,
        ));
        d.add(Object::new(
            Path::line(pt(15.0, -15.0), pt(35.0, -15.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            red,
        ));
        let mut stop = Object::new(
            Path::circle(pt(-10.0, 15.0), 8.0),
            Stitch::Run(RunStitch::default()),
            blue,
        );
        stop.stop_after = true;
        d.add(stop);
        d.add(Object::new(
            Path::line(pt(10.0, 10.0), pt(30.0, 20.0)),
            Stitch::Run(RunStitch {
                bean: 3,
                ..RunStitch::default()
            }),
            blue,
        ));
        d.add(Object::new(
            Path::line(pt(-30.0, 25.0), pt(30.0, 25.0)),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        crate::plan::plan(&d)
    }

    /// The needle points a stream puts down, in order.
    pub fn points(stream: &Stream) -> Vec<(i32, i32)> {
        (stream.commands.iter())
            .filter(|c| c.op == Op::Stitch)
            .map(|c| (c.x, c.y))
            .collect()
    }

    /// Bytes of no format, the same every time.
    pub fn junk(len: usize) -> Vec<u8> {
        (0..len as u32)
            .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8)
            .collect()
    }

    /// Writes the sample in `format`, reads it back, and checks that
    /// every needle point survived, in the same runs and blocks.
    pub fn round_trip(format: Format) -> (Stream, Stream) {
        let plan = sample();
        let written = Stream::from_plan(&plan, Lock::default(), format.max_step());
        let bytes = write_stream(&written, format).expect("the sample fits every format");
        let read = read_stream(&bytes, format).expect("what was written reads back");
        let (a, b) = (written.to_plan(), read.to_plan());
        assert_eq!(a.blocks.len(), b.blocks.len(), "blocks");
        for (x, y) in a.blocks.iter().zip(&b.blocks) {
            assert_eq!(x.runs.len(), y.runs.len(), "runs");
            for (r, s) in x.runs.iter().zip(&y.runs) {
                assert_eq!(r.points, s.points);
            }
            if format.keeps_colors() {
                assert_eq!(x.stop_before, y.stop_before);
            }
        }
        (written, read)
    }

    #[test]
    fn formats_are_told_by_their_extension() {
        assert_eq!(Format::from_extension("DST"), Some(Format::Dst));
        assert_eq!(Format::from_extension(".vp3"), Some(Format::Vp3));
        assert_eq!(Format::from_extension("svg"), None);
        for f in Format::ALL {
            assert_eq!(Format::from_extension(f.extension()), Some(f));
        }
    }

    #[test]
    fn the_sample_has_what_it_says() {
        let plan = sample();
        let stats = plan.stats();
        assert_eq!(stats.colors.len(), 3);
        assert_eq!(stats.stops, 1);
        assert!(stats.trims >= 1);
        assert!(stats.stitches > 500);
    }

    /// A design of so many threads, three stitches to each.
    pub fn of_threads(threads: usize) -> Stream {
        let mut stream = Stream {
            name: "Many".to_string(),
            ..Stream::default()
        };
        let mut at = (0, 0);
        for k in 0..threads {
            if k > 0 {
                stream.commands.push(Command {
                    op: Op::ColorChange,
                    x: at.0,
                    y: at.1,
                });
            }
            let row = (k / 40) as i32 * 20;
            for i in 0..3 {
                at = ((k % 40) as i32 * 20 + i * 10, row);
                stream.commands.push(Command {
                    op: Op::Stitch,
                    x: at.0,
                    y: at.1,
                });
            }
            stream.colors.push(Color::rgb((k % 256) as u8, (k / 256) as u8, 90));
        }
        stream.commands.push(Command {
            op: Op::End,
            x: at.0,
            y: at.1,
        });
        stream
    }

    #[test]
    fn a_design_of_more_threads_than_a_file_lists_is_refused() {
        for (format, most) in [(Format::Pes, 256), (Format::Pec, 256), (Format::Vp3, 255)] {
            assert_eq!(format.most_threads(), Some(most));
            // As many as it lists are written, and read back.
            let bytes = write_stream(&of_threads(most), format).unwrap();
            let read = read_stream(&bytes, format).unwrap();
            assert_eq!(
                (read.colors.len(), read.count(Op::ColorChange)),
                (most, most - 1),
                "{format:?}"
            );
            // One more, and it's written as none: not with a thread left
            // off its list.
            let refused = Err(WriteError::Threads { has: most + 1, most });
            assert_eq!(write_stream(&of_threads(most + 1), format), refused, "{format:?}");
            // A stop is a change to the thread there was.
            let mut stops = of_threads(most + 1);
            stops.colors = vec![Color::BLACK; most + 1];
            assert_eq!(write_stream(&stops, format), refused, "{format:?}");
        }
        // A VP3 counts its threads in a byte up top.
        assert_eq!(write_stream(&of_threads(255), Format::Vp3).unwrap()[94], 255);
        // The others hold as many as a design has.
        for format in [Format::Dst, Format::Exp, Format::Jef, Format::Pen] {
            assert_eq!(format.most_threads(), None);
            let bytes = write_stream(&of_threads(300), format).unwrap();
            assert_eq!(
                read_stream(&bytes, format).unwrap().count(Op::ColorChange),
                299,
                "{format:?}"
            );
        }
        // And it's said why, with the numbers.
        let why = WriteError::Threads { has: 300, most: 256 }.to_string();
        assert!(why.contains("300 threads") && why.contains("256 at most"), "{why}");
    }

    #[test]
    fn an_empty_design_writes_and_reads_in_every_format() {
        for format in Format::ALL {
            let bytes = write(&StitchPlan::default(), format, Lock::default()).unwrap();
            let back = read(&bytes, format).unwrap_or_else(|e| panic!("{format:?}: {e}"));
            assert!(back.is_empty(), "{format:?}");
        }
    }

    #[test]
    fn a_file_sending_the_needle_over_a_metre_away_is_refused() {
        let far = Some(ReadError::Malformed("a stitch over a metre from the start"));
        // Melco: a byte each way a stitch, 127 at most.
        let exp = [0x7F, 0x00].repeat(100);
        assert_eq!(read_stream(&exp, Format::Exp).err(), far);
        // Tajima: 121 at most a record.
        let mut dst = vec![b' '; 512];
        dst[..3].copy_from_slice(b"LA:");
        dst.extend([0x05, 0x05, 0x07].repeat(100));
        assert_eq!(read_stream(&dst, Format::Dst).err(), far);
        // Brother: 2047 at most, in two bytes, with a byte of nothing up
        // or down; the stitches start 532 bytes into the block, after the
        // file's 8.
        let mut pec = write(&sample(), Format::Pec, Lock::default()).unwrap();
        pec.splice(540..540, [0x87, 0xFF, 0x00].repeat(6));
        assert_eq!(read_stream(&pec, Format::Pec).err(), far);
    }

    #[test]
    fn a_file_cut_short_anywhere_opens_with_the_needle_points_before_the_cut_and_says_so() {
        for format in Format::ALL {
            let bytes = write(&sample(), format, Lock::default()).unwrap();
            let whole = read_stream(&bytes, format).unwrap();
            assert!(!whole.cut_short, "{format:?}");
            let all = points(&whole);
            // The most needle points a cut before this one was read with.
            let mut most = 0;
            for cut in 0..bytes.len() {
                match read_stream(&bytes[..cut], format) {
                    Ok(read) => {
                        let has = points(&read);
                        // The whole file's, as far as they go: none
                        // made up, and none fewer for a later cut.
                        assert!(all.starts_with(&has), "{format:?} cut at {cut}");
                        assert!(has.len() >= most, "{format:?} cut at {cut}: {} of {most}", has.len());
                        most = has.len();
                        // And said to be cut short: but of an EXP cut
                        // between two records, which has no end to
                        // miss, of a Brother file cut after its
                        // stitches' end, in the pictures after them,
                        // and of nothing at all, which is a PEN's
                        // empty design.
                        let unseen = format == Format::Exp || has.len() == all.len() || cut == 0;
                        assert!(read.cut_short || unseen, "{format:?} cut at {cut}");
                    }
                    // Refused, before anything could be placed.
                    Err(why) => {
                        assert!(
                            matches!(why, ReadError::Truncated | ReadError::NotThisFormat),
                            "{format:?} cut at {cut}: {why}"
                        );
                        assert!(most < 2, "{format:?} cut at {cut}: {why}, after {most} needle points");
                    }
                }
            }
            assert!(most + 1 >= all.len(), "{format:?}: {most} of {}", all.len());
        }
    }

    #[test]
    fn what_isnt_a_formats_file_isnt_read_as_one_whole_or_cut_short() {
        for format in Format::ALL {
            // (An EXP has no header and no end: any bytes are some EXP's.)
            if format == Format::Exp {
                continue;
            }
            for other in Format::ALL.into_iter().filter(|&other| other != format) {
                let bytes = write(&sample(), other, Lock::default()).unwrap();
                for cut in [bytes.len(), bytes.len() * 2 / 3, bytes.len() / 3] {
                    let read = read_stream(&bytes[..cut], format);
                    assert!(read.is_err(), "{other:?} cut at {cut} read as {format:?}");
                }
            }
            for len in [7, 100, 600, 2000] {
                assert!(read_stream(&junk(len), format).is_err(), "{format:?}: {len}");
            }
        }
    }

    #[test]
    fn rubbish_is_refused_not_crashed_on() {
        let junk: Vec<u8> = (0..2000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        for format in Format::ALL {
            for len in [0, 1, 7, 100, 600, 2000] {
                let _ = read(&junk[..len], format);
            }
            // A real file cut short anywhere.
            let bytes = write(&sample(), format, Lock::default()).unwrap();
            for cut in (0..bytes.len()).step_by(37) {
                let _ = read(&bytes[..cut], format);
            }
        }
    }
}
