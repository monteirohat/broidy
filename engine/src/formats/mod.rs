//! Machine files: a stitch plan written in each maker's format, and
//! read back from it.
//!
//! Every format goes through the same [`Stream`] of commands (stitch,
//! jump, cut, change thread, end). A writer turns a stream into bytes; a
//! reader turns bytes into a stream. What differs between formats is
//! only how far one command can move, and how the bytes spell it.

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

pub use kept::{read_plan, write_plan};
pub use palettes::{JEF_NUMBERS, JEF_THREADS, PEC_THREADS};
pub use stream::{Command, Op, STAND_INS, Stream, UNITS_PER_MM};

use crate::model::Lock;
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
}

/// A machine file that couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// It doesn't start the way this format's files do.
    NotThisFormat,
    /// It ends before it should.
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
pub fn write(plan: &StitchPlan, format: Format, lock: Lock) -> Vec<u8> {
    write_stream(&Stream::from_plan(plan, lock, format.max_step()), format)
}

/// A stream of commands as the bytes of a machine file. No move in it
/// may be longer than the format's [`Format::max_step`].
pub fn write_stream(stream: &Stream, format: Format) -> Vec<u8> {
    match format {
        Format::Dst => dst::write(stream),
        Format::Exp => exp::write(stream),
        Format::Pes => pes::write(stream),
        Format::Pec => pec::write_file(stream),
        Format::Jef => jef::write(stream),
        Format::Vp3 => vp3::write(stream),
        Format::Pen => pen::write(stream),
    }
}

/// A machine file's commands.
pub fn read_stream(bytes: &[u8], format: Format) -> Result<Stream, ReadError> {
    match format {
        Format::Dst => dst::read(bytes),
        Format::Exp => exp::read(bytes),
        Format::Pes => pes::read(bytes),
        Format::Pec => pec::read_file(bytes),
        Format::Jef => jef::read(bytes),
        Format::Vp3 => vp3::read(bytes),
        Format::Pen => pen::read(bytes),
    }
}

/// A machine file as a plan: its needle points, in runs and blocks.
pub fn read(bytes: &[u8], format: Format) -> Result<StitchPlan, ReadError> {
    read_stream(bytes, format).map(|s| s.to_plan())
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

    /// Writes the sample in `format`, reads it back, and checks that
    /// every needle point survived, in the same runs and blocks.
    pub fn round_trip(format: Format) -> (Stream, Stream) {
        let plan = sample();
        let written = Stream::from_plan(&plan, Lock::default(), format.max_step());
        let bytes = write_stream(&written, format);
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

    #[test]
    fn an_empty_design_writes_and_reads_in_every_format() {
        for format in Format::ALL {
            let bytes = write(&StitchPlan::default(), format, Lock::default());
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
        let mut pec = write(&sample(), Format::Pec, Lock::default());
        pec.splice(540..540, [0x87, 0xFF, 0x00].repeat(6));
        assert_eq!(read_stream(&pec, Format::Pec).err(), far);
    }

    #[test]
    fn rubbish_is_refused_not_crashed_on() {
        let junk: Vec<u8> = (0..2000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        for format in Format::ALL {
            for len in [0, 1, 7, 100, 600, 2000] {
                let _ = read(&junk[..len], format);
            }
            // A real file cut short anywhere.
            let bytes = write(&sample(), format, Lock::default());
            for cut in (0..bytes.len()).step_by(37) {
                let _ = read(&bytes[..cut], format);
            }
        }
    }
}
