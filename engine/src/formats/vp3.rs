//! Husqvarna Viking / Pfaff VP3.
//!
//! Blocks within blocks, each starting with how long it is: the file,
//! the design, then one block a thread, holding the thread's own color
//! and its stitches. Numbers are big-endian. Places are in thousandths
//! of a millimetre with y up; the stitches themselves are moves in
//! tenths, y down, a byte each way, with 0x80 opening a longer one.
//!
//! A file can hold several designs, one block after another, each with
//! its own middle and threads, the file saying how many in a byte of
//! its header: all of them are read, one after another, each where its
//! middle puts it (see [`read_designs`]). This engine writes one.
//!
//! A thread's block says what the thread is, in three texts of single
//! bytes after its color: its catalog number, its description and its
//! maker (the layout pyembroidery reads and writes,
//! <https://github.com/EmbroidePy/pyembroidery>, MIT, Copyright (c) 2018
//! Tatarize). They're read as its spool's number, name and chart, and a
//! thread's spool is written there; a thread of no spool is written as
//! it always was, no number, its color's code, no maker.
//!
//! A file that stops before the end of a thread's block, or with fewer
//! threads' blocks than it says it has, or before a design it says it
//! has, is cut short: read up to its last whole stitch, a thread whose
//! block stops before its stitches left out. One cut in its header, or
//! in its first design's, is refused.

use super::stream::{Command, Op, Stream, moved};
use super::{Bytes, ReadError};
use crate::model::{Color, Spool};

const MAGIC: &[u8; 6] = b"%vsm%\0";
/// The program the file says it's from. Readers expect a name here.
const PRODUCER: &str = "Produced by     Software Ltd";

fn i32be(out: &mut Vec<u8>, v: i32) {
    out.extend(v.to_be_bytes());
}

/// Text as the file keeps it: its length in bytes, then UTF-16.
fn text16(out: &mut Vec<u8>, text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    out.extend(((units.len() * 2) as u16).to_be_bytes());
    for u in units {
        out.extend(u.to_be_bytes());
    }
}

/// Text in single bytes: how many, then the bytes (UTF-8, which is how
/// this engine, and pyembroidery, read them). One longer than its two
/// bytes of length can say is cut at the last whole letter that fits.
fn text8(out: &mut Vec<u8>, text: &str) {
    let mut length = text.len().min(usize::from(u16::MAX));
    while !text.is_char_boundary(length) {
        length -= 1;
    }
    out.extend((length as u16).to_be_bytes());
    out.extend(&text.as_bytes()[..length]);
}

/// Text in single bytes ([`text8`]), as words ([`super::words_of`]).
fn read_text8(r: &mut Bytes) -> Result<String, ReadError> {
    let length = usize::from(r.u16_be()?);
    Ok(super::words_of(r.take(length)?))
}

/// Leaves room for a block's length, to be filled in by [`close`].
fn open(out: &mut Vec<u8>) -> usize {
    out.extend([0u8; 4]);
    out.len()
}

/// Writes a block's length now that it's all there: from just after the
/// length to here.
fn close(out: &mut [u8], opened: usize) {
    let len = (out.len() - opened) as u32;
    out[opened - 4..opened].copy_from_slice(&len.to_be_bytes());
}

/// Tenths of a millimetre to thousandths.
const FINE: i32 = 100;

/// A stream as a VP3, each thread's block naming the spool `spools` has
/// for it (one to each of the stream's colors, in order), where it has
/// one.
pub fn write(stream: &Stream, spools: &[Option<Spool>]) -> Vec<u8> {
    let (x0, y0, x1, y1) = stream.bounds();
    let (w, h) = (x1 - x0, y1 - y0);
    // The design's middle, on a whole tenth.
    let (cx, cy) = (x0 + w / 2, y0 + h / 2);
    // Each thread's commands. (The end isn't one of them.)
    let mut threads: Vec<Vec<Command>> = vec![Vec::new()];
    for c in stream.commands.iter().filter(|c| c.op != Op::End) {
        if c.op == Op::ColorChange {
            threads.push(Vec::new());
        } else {
            threads.last_mut().unwrap().push(*c);
        }
    }
    if stream.commands.is_empty() {
        threads.clear();
    }

    let mut out = MAGIC.to_vec();
    text16(&mut out, PRODUCER);
    out.extend([0x00, 0x02, 0x00]);
    let file = open(&mut out);
    text16(&mut out, "");
    // How far the design reaches: right, up, left, down.
    i32be(&mut out, x1 * FINE);
    i32be(&mut out, -y0 * FINE);
    i32be(&mut out, x0 * FINE);
    i32be(&mut out, -y1 * FINE);
    i32be(
        &mut out,
        stream.commands.iter().filter(|c| c.op != Op::End).count() as i32,
    );
    // (No more than 255 threads are given it: see [`super::write_stream`].)
    out.extend([0x00, threads.len().min(255) as u8, 0x0C, 0x00, 0x01]);
    out.extend([0x00, 0x03, 0x00]);
    let design = open(&mut out);
    i32be(&mut out, cx * FINE);
    i32be(&mut out, -cy * FINE);
    out.extend([0, 0, 0]);
    // The same reach, from the middle; then the size.
    i32be(&mut out, -(w / 2) * FINE);
    i32be(&mut out, (w / 2) * FINE);
    i32be(&mut out, -(h / 2) * FINE);
    i32be(&mut out, (h / 2) * FINE);
    i32be(&mut out, w * FINE);
    i32be(&mut out, h * FINE);
    text16(&mut out, "");
    out.extend([0x64, 0x64]);
    // Unscaled and unturned.
    for v in [4096, 0, 0, 4096] {
        i32be(&mut out, v);
    }
    out.extend(b"xxPP\x01\x00");
    text16(&mut out, PRODUCER);
    out.extend((threads.len() as u16).to_be_bytes());

    // Where the needle was left by the thread before.
    let mut from = (0, 0);
    for (k, commands) in threads.iter().enumerate() {
        let color = stream.colors.get(k).copied().unwrap_or(Color::BLACK);
        let last = commands.last().map_or(from, |c| (c.x, c.y));
        out.extend([0x00, 0x05, 0x00]);
        let block = open(&mut out);
        // Where this thread starts, from the design's middle.
        i32be(&mut out, (from.0 - cx) * FINE);
        i32be(&mut out, -(from.1 - cy) * FINE);
        // The thread: one shade, its color, a 40-weight embroidery thread;
        // then its catalog number, its description and its maker, which
        // are its spool's number, name and chart (its color's code, where
        // it has no name).
        out.extend([0x01, 0x00, color.r, color.g, color.b, 0x00, 0x00, 0x00, 0x05, 0x28]);
        let (number, name, chart) = (spools.get(k).and_then(Option::as_ref)).map_or(("", "", ""), |spool| {
            (spool.number.trim(), spool.name.trim(), spool.chart.trim())
        });
        let code = color.to_hex();
        text8(&mut out, number);
        text8(&mut out, if name.is_empty() { &code } else { name });
        text8(&mut out, chart);
        // How far this thread takes the needle in all.
        i32be(&mut out, (last.0 - from.0) * FINE);
        i32be(&mut out, -(last.1 - from.1) * FINE);
        out.extend([0x00, 0x01, 0x00]);
        let stitches = open(&mut out);
        out.extend([0x0A, 0xF6, 0x00]);
        // Moves without sewing aren't written: the stitch after one
        // carries the whole way there, the long way.
        let mut at = from;
        for c in commands {
            match c.op {
                Op::Stitch => {
                    let (dx, dy) = (c.x - at.0, c.y - at.1);
                    if (-127..=127).contains(&dx) && (-127..=127).contains(&dy) {
                        out.extend([dx as i8 as u8, dy as i8 as u8]);
                    } else {
                        out.extend([0x80, 0x01]);
                        out.extend((dx as i16).to_be_bytes());
                        out.extend((dy as i16).to_be_bytes());
                        out.extend([0x80, 0x02]);
                    }
                    at = (c.x, c.y);
                }
                Op::Trim => out.extend([0x80, 0x03]),
                _ => {}
            }
        }
        if k + 1 == threads.len() {
            out.extend([0x80, 0x03]);
        }
        close(&mut out, stitches);
        out.push(0x00);
        close(&mut out, block);
        from = last;
    }
    close(&mut out, design);
    close(&mut out, file);
    out
}

fn skip_text(r: &mut Bytes) -> Result<(), ReadError> {
    let len = r.u16_be()? as usize;
    r.skip(len)
}

/// A thread's block, read up to its stitches.
struct Thread {
    /// Where the block says it ends, and where its stitches do: in the
    /// file, or past its end where it's cut short.
    end: usize,
    stop: usize,
    /// Where the thread starts, thousandths from the design's middle
    /// (y up).
    starts: (i32, i32),
    color: Color,
    /// The spool its block names it as, where it names one.
    spool: Option<Spool>,
}

fn thread(r: &mut Bytes) -> Result<Thread, ReadError> {
    r.skip(3)?;
    let len = r.u32_be()? as usize;
    let end = r.at.saturating_add(len);
    let starts = (r.i32_be()?, r.i32_be()?);
    // The thread: its shades (the first is shown), then three texts, its
    // catalog number, its description and its maker.
    let shades = r.u8()? as usize;
    r.skip(1)?;
    let rgb = r.take(3)?;
    let color = Color::rgb(rgb[0], rgb[1], rgb[2]);
    r.skip(shades.saturating_sub(1) * 6 + 5)?;
    let (number, name, maker) = (read_text8(r)?, read_text8(r)?, read_text8(r)?);
    let spool = super::spool_said(maker, number, name);
    r.skip(8 + 3)?;
    let stitches = r.u32_be()? as usize;
    let stop =
        r.at.checked_add(stitches)
            .filter(|&e| e <= end)
            .ok_or(ReadError::Malformed("a block longer than its file"))?;
    r.skip(3)?;
    Ok(Thread {
        end,
        stop,
        starts,
        color,
        spool,
    })
}

pub fn read(bytes: &[u8]) -> Result<Stream, ReadError> {
    read_designs(bytes).map(|(stream, ..)| stream)
}

/// Every design a file holds, one after another in the file's order,
/// each where its own middle puts it among the others, a change of
/// thread between them, as a machine sews them: and how many of the
/// stream's threads each design has, in order, and the spool each of
/// its threads is (counting changes of thread, from 0), where its block
/// names one.
///
/// The file says how many designs it has (one, nearly always), and how
/// long it is: where it ends where it says it does, it's whole, though
/// it said it had more; where it ends before, the designs it ends
/// before are cut short, as threads are. One that stops in a design
/// has what's whole of it. A design after the first that isn't a
/// design's block isn't read, nor anything after it; one that can't be
/// read (its stitches said to be longer than its block, its needle
/// sent over a metre away) is left out with what's after it, and that
/// is said as a file cut short is: the designs before it are as they
/// were read.
pub(crate) fn read_designs(bytes: &[u8]) -> Result<(Stream, Vec<usize>, super::Spools), ReadError> {
    if !bytes.starts_with(b"%vsm%") {
        return Err(ReadError::NotThisFormat);
    }
    let mut r = Bytes::new(bytes);
    r.skip(6)?;
    skip_text(&mut r)?;
    r.skip(3)?;
    // Where the file says it ends: its own block's end.
    let length = r.u32_be()? as usize;
    let ends = r.at.saturating_add(length);
    skip_text(&mut r)?;
    r.skip(4 * 4 + 4)?;
    // How many designs it has, in the last of five bytes. (One that says
    // none has one: a file was always read for its first.)
    let said = usize::from(r.take(5)?[4]).max(1);

    let mut sewn = Sewn::default();
    let mut designs = Vec::new();
    // Where the next design's block starts.
    let mut next = r.at;
    for k in 0..said {
        if k > 0 {
            if next >= ends {
                break;
            }
            if next >= bytes.len() {
                sewn.cut_short = true;
                break;
            }
            r.seek(next)?;
        }
        let had = (sewn.commands.len(), sewn.colors.len());
        match sewn.design(&mut r, bytes, k > 0) {
            Ok(Some((threads, end))) => {
                designs.push(threads);
                next = end;
            }
            Ok(None) => break,
            Err(why) if k == 0 => return Err(why),
            Err(_) => {
                sewn.commands.truncate(had.0);
                sewn.colors.truncate(had.1);
                sewn.spools.truncate(had.1);
                sewn.cut_short = true;
                break;
            }
        }
        if sewn.cut_short {
            break;
        }
    }
    let Sewn {
        mut commands,
        mut colors,
        mut spools,
        cut_short,
        ..
    } = sewn;
    if commands.is_empty() {
        colors.clear();
        spools.clear();
        designs.clear();
    } else if !cut_short {
        let (x, y) = commands.last().map_or((0, 0), |c| (c.x, c.y));
        commands.push(Command { op: Op::End, x, y });
    }
    let stream = Stream {
        name: String::new(),
        commands,
        colors,
        cut_short,
    };
    Ok((stream, designs, spools))
}

/// What's been read of a file's designs so far.
#[derive(Default)]
struct Sewn {
    commands: Vec<Command>,
    colors: Vec<Color>,
    /// The spool each thread is, one to each of the colors.
    spools: Vec<Option<Spool>>,
    /// Where the first thread starts, in thousandths: the others, of
    /// every design, are placed from there, so that threads are as far
    /// apart as the file has them. (Each start taken to the tenth by
    /// itself, in a file whose middle is between two tenths the threads
    /// to the left of the middle went a tenth from those to its right.)
    first: Option<(i64, i64)>,
    /// The file stops before it should: in a thread's block, which is
    /// read as far as it goes (one it stops in before the thread's
    /// stitches isn't there, nor a change to it), or before a design.
    cut_short: bool,
}

impl Sewn {
    /// A design's block, from where it starts: its threads read, each a
    /// change of thread from the one before, of this design or the one
    /// before. How many threads it has, and where it says it ends; None,
    /// of a `later` design's place where there's no design's block.
    fn design(&mut self, r: &mut Bytes, bytes: &[u8], later: bool) -> Result<Option<(usize, usize)>, ReadError> {
        if r.take(3)? != [0x00, 0x03, 0x00] && later {
            return Ok(None);
        }
        let length = r.u32_be()? as usize;
        let ends = r.at.saturating_add(length);
        // Its middle, y said upward. (One as low as four bytes go is as
        // far down, its needle then over a metre away: a damaged file,
        // and not a sum that can't be made.)
        let cx = r.i32_be()?;
        let cy = r.i32_be()?.wrapping_neg();
        r.skip(3 + 6 * 4)?;
        skip_text(r)?;
        r.skip(2 + 4 * 4 + 6)?;
        skip_text(r)?;
        let count = r.u16_be()? as usize;

        // Thousandths to the tenth, the half way one always the same way.
        let units = |fine: i64| (fine + i64::from(FINE) / 2).div_euclid(i64::from(FINE)) as i32;
        let mut threads = 0;
        for _ in 0..count {
            let thread = match thread(r) {
                Ok(thread) => thread,
                Err(ReadError::Truncated) => {
                    self.cut_short = true;
                    break;
                }
                Err(why) => return Err(why),
            };
            let starts = (
                i64::from(cx) + i64::from(thread.starts.0),
                i64::from(cy) - i64::from(thread.starts.1),
            );
            let from = *self.first.get_or_insert(starts);
            let x = units(from.0).wrapping_add(units(starts.0 - from.0));
            let y = units(from.1).wrapping_add(units(starts.1 - from.1));
            if !self.colors.is_empty() {
                self.commands.push(Command {
                    op: Op::ColorChange,
                    x,
                    y,
                });
            }
            self.colors.push(thread.color);
            self.spools.push(thread.spool);
            threads += 1;
            // (Whole stitches: one the file stops in the middle of is
            // left out.)
            let stop = thread.stop.min(bytes.len());
            let (mut x, mut y) = (x, y);
            // The needle is up: after a cut, or at a thread's start.
            let mut lifted = true;
            while r.at + 1 < stop {
                let (a, b) = (r.u8()?, r.u8()?);
                if a != 0x80 {
                    x = moved(x, a as i8 as i32)?;
                    y = moved(y, b as i8 as i32)?;
                    self.commands.push(Command { op: Op::Stitch, x, y });
                    lifted = false;
                    continue;
                }
                match b {
                    0x01 => {
                        if r.at + 4 > stop {
                            break;
                        }
                        x = moved(x, r.i16_be()? as i32)?;
                        y = moved(y, r.i16_be()? as i32)?;
                        // The first stitch after the needle was lifted
                        // carries the move to where it comes down.
                        if lifted {
                            self.commands.push(Command { op: Op::Jump, x, y });
                        }
                        self.commands.push(Command { op: Op::Stitch, x, y });
                        lifted = false;
                    }
                    0x03 => {
                        self.commands.push(Command { op: Op::Trim, x, y });
                        lifted = true;
                    }
                    // 0x02 closes a long stitch; anything else is passed
                    // over.
                    _ => {}
                }
            }
            if thread.end > bytes.len() {
                self.cut_short = true;
                break;
            }
            r.seek(thread.end)?;
        }
        Ok(Some((threads, ends)))
    }
}

/// VP3 files of several designs, made as the reader reads them (the
/// engine writes one design to a file).
#[cfg(test)]
pub(crate) mod testing {
    use crate::model::{Color, Spool};

    /// A thread of a design: its color, what its block says of it (its
    /// catalog number, its description and its maker, the bytes of each
    /// as the file has them), where it starts (thousandths of a
    /// millimetre from its design's middle, y up), and its stitches'
    /// records.
    pub struct Thread {
        pub color: Color,
        pub said: [Vec<u8>; 3],
        pub starts: (i32, i32),
        pub records: Vec<u8>,
    }

    /// What a thread's block says of it, in so many words: its catalog
    /// number, its description and its maker.
    pub fn said(number: &str, description: &str, maker: &str) -> [Vec<u8>; 3] {
        [number, description, maker].map(|text| text.as_bytes().to_vec())
    }

    /// A design of a file: its middle (thousandths, y up) and its
    /// threads.
    pub struct Part {
        pub middle: (i32, i32),
        pub threads: Vec<Thread>,
    }

    /// A stitch's record: tenths each way, y down.
    pub fn stitch(dx: i8, dy: i8) -> Vec<u8> {
        vec![dx as u8, dy as u8]
    }

    /// A long stitch's: two bytes each way, closed by two more.
    pub fn long(dx: i16, dy: i16) -> Vec<u8> {
        let mut out = vec![0x80, 0x01];
        out.extend(dx.to_be_bytes());
        out.extend(dy.to_be_bytes());
        out.extend([0x80, 0x02]);
        out
    }

    /// A cut's.
    pub fn cut() -> Vec<u8> {
        vec![0x80, 0x03]
    }

    fn i32be(out: &mut Vec<u8>, v: i32) {
        out.extend(v.to_be_bytes());
    }

    fn text16(out: &mut Vec<u8>, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        out.extend(((units.len() * 2) as u16).to_be_bytes());
        for u in units {
            out.extend(u.to_be_bytes());
        }
    }

    fn text8(out: &mut Vec<u8>, text: &[u8]) {
        out.extend((text.len() as u16).to_be_bytes());
        out.extend(text);
    }

    /// A block: its three bytes, then how long the rest is.
    fn block(out: &mut Vec<u8>, kind: [u8; 3], rest: &[u8]) {
        out.extend(kind);
        out.extend((rest.len() as u32).to_be_bytes());
        out.extend(rest);
    }

    /// A design's block.
    pub fn design(part: &Part) -> Vec<u8> {
        let mut rest = Vec::new();
        i32be(&mut rest, part.middle.0);
        i32be(&mut rest, part.middle.1);
        rest.extend([0, 0, 0]);
        // Its reach from its middle, and its size: read by no one here.
        for v in [-5000, 5000, -5000, 5000, 10_000, 10_000] {
            i32be(&mut rest, v);
        }
        text16(&mut rest, "");
        rest.extend([0x64, 0x64]);
        for v in [4096, 0, 0, 4096] {
            i32be(&mut rest, v);
        }
        rest.extend(b"xxPP\x01\x00");
        text16(&mut rest, "Produced by     Software Ltd");
        rest.extend((part.threads.len() as u16).to_be_bytes());
        for thread in &part.threads {
            let mut inside = Vec::new();
            i32be(&mut inside, thread.starts.0);
            i32be(&mut inside, thread.starts.1);
            let Color { r, g, b, .. } = thread.color;
            inside.extend([0x01, 0x00, r, g, b, 0x00, 0x00, 0x00, 0x05, 0x28]);
            for text in &thread.said {
                text8(&mut inside, text);
            }
            i32be(&mut inside, 0);
            i32be(&mut inside, 0);
            inside.extend([0x00, 0x01, 0x00]);
            let mut stitches = vec![0x0A, 0xF6, 0x00];
            stitches.extend(&thread.records);
            inside.extend((stitches.len() as u32).to_be_bytes());
            inside.extend(stitches);
            inside.push(0x00);
            block(&mut rest, [0x00, 0x05, 0x00], &inside);
        }
        let mut out = Vec::new();
        block(&mut out, [0x00, 0x03, 0x00], &rest);
        out
    }

    /// Where the first design's block starts in a [`file`].
    pub const FIRST: usize = 98;

    /// A file of these designs' blocks (made by [`design`], or taken
    /// from one), saying it has `said` of them, and that it's `longer`
    /// bytes longer than it is.
    pub fn of_blocks(blocks: &[Vec<u8>], said: u8, longer: u32) -> Vec<u8> {
        let mut rest = Vec::new();
        text16(&mut rest, "");
        for v in [50_000, 50_000, -50_000, -50_000, 0] {
            i32be(&mut rest, v);
        }
        rest.extend([0x00, 0x00, 0x0C, 0x00, said]);
        for block in blocks {
            rest.extend(block);
        }
        let mut out = b"%vsm%\0".to_vec();
        text16(&mut out, "Produced by     Software Ltd");
        out.extend([0x00, 0x02, 0x00]);
        out.extend((rest.len() as u32 + longer).to_be_bytes());
        out.extend(rest);
        assert_eq!(out[FIRST..FIRST + 3], [0x00, 0x03, 0x00]);
        out
    }

    /// A file of these designs, saying it has as many.
    pub fn file(parts: &[Part]) -> Vec<u8> {
        let blocks: Vec<Vec<u8>> = parts.iter().map(design).collect();
        of_blocks(&blocks, parts.len() as u8, 0)
    }

    /// The threads of [`three`], in the order they're sewn.
    pub const THREADS: [Color; 5] = [
        Color::rgb(200, 30, 40),
        Color::rgb(20, 60, 180),
        Color::rgb(30, 150, 60),
        Color::rgb(240, 180, 30),
        Color::rgb(120, 40, 130),
    ];

    /// The spools of [`three`]'s threads, in the order they're sewn, as
    /// their blocks name them: a chart's thread by its maker, number and
    /// name; none, of the blue, named by its color as this engine names
    /// a thread with no spool, and of the gold, which says nothing; and
    /// the plum by a name alone.
    pub fn spools() -> [Option<Spool>; 5] {
        let spool = |chart: &str, number: &str, name: &str| {
            Some(Spool {
                chart: chart.into(),
                number: number.into(),
                name: name.into(),
            })
        };
        [
            spool("Madeira Polyneon", "1990", "Pink Rose"),
            None,
            spool("Sulky Rayon", "1051", "Christmas Green"),
            None,
            spool("", "", "Plum"),
        ]
    }

    /// Three designs, each with a middle of its own: the first 10 mm
    /// right of the hoop's and 5 down, in two threads, a cut and a long
    /// stitch in the first; the second 30 mm left and 20 up, in two,
    /// the first cut at its end and the second starting with a long
    /// stitch; the third 40 mm down, in one. Their threads named as
    /// [`spools`] has them.
    pub fn three() -> Vec<Part> {
        let [red, blue, green, gold, plum] = THREADS;
        let thread = |color, said, starts, records: &[Vec<u8>]| Thread {
            color,
            said,
            starts,
            records: records.concat(),
        };
        vec![
            Part {
                middle: (10_000, -5_000),
                threads: vec![
                    thread(
                        red,
                        self::said("1990", "Pink Rose", "Madeira Polyneon"),
                        (-2_000, 1_000),
                        &[
                            stitch(10, 0),
                            stitch(10, 0),
                            stitch(0, 10),
                            cut(),
                            long(200, -30),
                            stitch(5, 5),
                        ],
                    ),
                    thread(
                        blue,
                        self::said("", "#143cb4", ""),
                        (3_000, 0),
                        &[stitch(0, 20), stitch(-20, 0)],
                    ),
                ],
            },
            Part {
                middle: (-30_000, 20_000),
                threads: vec![
                    thread(
                        green,
                        self::said("1051", "Christmas Green", "Sulky Rayon"),
                        (0, 0),
                        &[stitch(30, 0), stitch(0, 30), stitch(-30, 0), cut()],
                    ),
                    thread(
                        gold,
                        self::said("", "", ""),
                        (1_000, -1_000),
                        &[long(-300, 0), stitch(10, 10)],
                    ),
                ],
            },
            Part {
                middle: (0, -40_000),
                threads: vec![thread(
                    plum,
                    self::said("", "Plum", ""),
                    (500, 500),
                    &[stitch(15, -15), stitch(15, 15)],
                )],
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Format;
    use crate::formats::testing::round_trip;
    use crate::model::Spool;

    #[test]
    fn blocks_say_how_long_they_are() {
        let (written, read) = round_trip(Format::Vp3);
        let bytes = write(&written, &[]);
        assert_eq!(&bytes[..6], b"%vsm%\0");
        // The producer's name: 28 letters, two bytes each.
        assert_eq!(&bytes[6..8], &[0, 56]);
        assert_eq!(&bytes[64..67], &[0, 2, 0]);
        // The file block runs to the end of the file, and so does the design's.
        let u32at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(67 + 4 + u32at(67), bytes.len());
        assert_eq!(&bytes[98..101], &[0, 3, 0]);
        assert_eq!(101 + 4 + u32at(101), bytes.len());
        // Four threads, counted in a byte up top and in two further down.
        assert_eq!(bytes[94], 4);
        assert_eq!(&bytes[224..226], &[0, 4]);
        // The first thread's block follows, and the next starts where it says it ends.
        assert_eq!(&bytes[226..229], &[0, 5, 0]);
        let second = 229 + 4 + u32at(229);
        assert_eq!(&bytes[second..second + 3], &[0, 5, 0]);
        assert_eq!(&bytes[bytes.len() - 3..], &[0x80, 0x03, 0x00]);
        // Threads keep their own colors.
        assert_eq!(read.colors, written.colors);
    }

    /// A file from another program may have its middle between two
    /// tenths of a millimetre, and so every thread's start: threads
    /// either side of the middle are then as far apart as they were
    /// sewn, not a tenth further (each start was taken to the tenth
    /// further from the middle, the one to the left leftward and the
    /// one to the right rightward).
    #[test]
    fn threads_stay_as_far_apart_where_the_middle_is_between_two_tenths() {
        let at = |op, x, y| Command { op, x, y };
        let stream = Stream {
            name: String::new(),
            commands: vec![
                at(Op::Stitch, -100, -100),
                at(Op::Stitch, -90, -100),
                at(Op::ColorChange, -90, -100),
                at(Op::Stitch, 100, 100),
                at(Op::Stitch, 110, 100),
                at(Op::End, 110, 100),
            ],
            colors: vec![Color::rgb(200, 0, 0), Color::BLACK],
            cut_short: false,
        };
        let bytes = write(&stream, &[]);
        // Where each stitch is from the first.
        let apart = |stream: &Stream| -> Vec<(i32, i32)> {
            let sewn: Vec<&Command> = stream.commands.iter().filter(|c| c.op == Op::Stitch).collect();
            sewn.iter().map(|c| (c.x - sewn[0].x, c.y - sewn[0].y)).collect()
        };
        let plain = read(&bytes).unwrap();
        assert_eq!(apart(&plain), [(0, 0), (10, 0), (200, 200), (210, 200)]);
        // The same file, its middle half a tenth to the right and down.
        assert_eq!(&bytes[98..101], &[0, 3, 0]);
        let mut moved = bytes.clone();
        for (place, by) in [(105, 50), (109, -50)] {
            let was = i32::from_be_bytes(moved[place..place + 4].try_into().unwrap());
            moved[place..place + 4].copy_from_slice(&(was + by).to_be_bytes());
        }
        let read_moved = read(&moved).unwrap();
        assert_eq!(apart(&read_moved), apart(&plain));
        // And half a tenth the other way.
        let mut moved = bytes.clone();
        for (place, by) in [(105, -50), (109, 50)] {
            let was = i32::from_be_bytes(moved[place..place + 4].try_into().unwrap());
            moved[place..place + 4].copy_from_slice(&(was + by).to_be_bytes());
        }
        assert_eq!(apart(&read(&moved).unwrap()), apart(&plain));
    }

    /// Where each thread's block starts in a file this engine wrote, and
    /// where its stitches do.
    fn blocks(bytes: &[u8]) -> Vec<(usize, usize)> {
        let u32at = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (mut blocks, mut at) = (Vec::new(), 226);
        while at < bytes.len() {
            assert_eq!(bytes[at..at + 3], [0, 5, 0]);
            let stitches = at + bytes[at..].windows(3).position(|w| w == [0x0A, 0xF6, 0x00]).unwrap() + 3;
            blocks.push((at, stitches));
            at += 7 + u32at(at + 3);
        }
        blocks
    }

    /// How many stitches a thread's records from `from` to `to` say,
    /// whole: two bytes a short one, six a long one (with two more that
    /// close it), two a cut.
    fn stitches_in(bytes: &[u8], from: usize, to: usize) -> usize {
        let (mut stitches, mut at) = (0, from);
        while at + 1 < to {
            let long = match bytes[at..at + 2] {
                [0x80, 0x01] => 6,
                [0x80, _] => 2,
                _ => {
                    stitches += 1;
                    2
                }
            };
            if long == 6 && at + 6 <= to {
                stitches += 1;
            }
            at += long;
        }
        stitches
    }

    #[test]
    fn one_cut_short_opens_with_every_whole_stitch_before_the_cut_and_says_so() {
        use crate::formats::testing::points;
        let bytes = write(&round_trip(Format::Vp3).0, &[]);
        let whole = read(&bytes).unwrap();
        assert!(!whole.cut_short);
        let all = points(&whole);
        let blocks = blocks(&bytes);
        assert_eq!(blocks.len(), 4);
        // Cut in the second thread's stitches, between two and in one
        // (a long one among them): the first thread's, and the second's
        // up to the cut.
        let (second, from) = blocks[1];
        let (_, first) = blocks[0];
        let long = from + bytes[from..].windows(2).position(|w| w == [0x80, 0x01]).unwrap();
        for cut in (from..from + 40).chain(long..long + 8) {
            let read = read(&bytes[..cut]).unwrap();
            assert!(read.cut_short, "cut at {cut}");
            let has = stitches_in(&bytes, first, second) + stitches_in(&bytes, from, cut);
            assert_eq!(points(&read), all[..has], "cut at {cut}");
            assert_eq!(read.count(Op::ColorChange), 1, "cut at {cut}");
            assert_eq!(read.colors, whole.colors[..2], "cut at {cut}");
        }
        // Cut in a thread's block before its stitches, or between two
        // threads' blocks: that thread isn't there, nor a change to it.
        let (third, _) = blocks[2];
        for cut in [third, third + 3, third + 20, blocks[2].1 - 1] {
            let read = read(&bytes[..cut]).unwrap();
            assert!(read.cut_short, "cut at {cut}");
            let has = stitches_in(&bytes, first, second) + stitches_in(&bytes, from, third);
            assert_eq!(points(&read), all[..has], "cut at {cut}");
            assert_eq!((read.count(Op::ColorChange), read.colors.len()), (1, 2), "cut at {cut}");
        }
        // Cut at its last byte: every stitch, and it's said.
        let last = read(&bytes[..bytes.len() - 1]).unwrap();
        assert!(last.cut_short && points(&last) == all);
        // Cut in its header, or before anything's sewn: refused.
        for cut in [5, 40, 100, 200, 225, 226, blocks[0].1, blocks[0].1 + 2] {
            let read = crate::formats::read_stream(&bytes[..cut], Format::Vp3);
            assert_eq!(read.err(), Some(ReadError::Truncated), "cut at {cut}");
        }
        // A thread's stitches said to be longer than its block is a
        // damaged file, whole or cut short.
        let mut longer = bytes.clone();
        let said = from - 7;
        longer[said..said + 4].copy_from_slice(&100_000u32.to_be_bytes());
        for cut in [longer.len(), from + 10] {
            let got = read(&longer[..cut]).err();
            assert_eq!(
                got,
                Some(ReadError::Malformed("a block longer than its file")),
                "cut at {cut}"
            );
        }
    }

    fn at(op: Op, x: i32, y: i32) -> Command {
        Command { op, x, y }
    }

    /// What each design of [`testing::three`] is read as, a change of
    /// thread before each thread but the first's: where the file puts
    /// it, tenths from the hoop's middle, y down.
    fn read_as() -> [Vec<Command>; 3] {
        use Op::{ColorChange as C, Jump as J, Stitch as S, Trim as T};
        [
            vec![
                at(S, 90, 40),
                at(S, 100, 40),
                at(S, 100, 50),
                at(T, 100, 50),
                at(J, 300, 20),
                at(S, 300, 20),
                at(S, 305, 25),
                at(C, 130, 50),
                at(S, 130, 70),
                at(S, 110, 70),
            ],
            vec![
                at(C, -300, -200),
                at(S, -270, -200),
                at(S, -270, -170),
                at(S, -300, -170),
                at(T, -300, -170),
                at(C, -290, -190),
                at(J, -590, -190),
                at(S, -590, -190),
                at(S, -580, -180),
            ],
            vec![at(C, 5, 395), at(S, 20, 380), at(S, 35, 395)],
        ]
    }

    /// The commands, and the design's end where the last leaves it.
    fn ended(commands: &[Command]) -> Vec<Command> {
        let last = commands.last().unwrap();
        [commands, &[at(Op::End, last.x, last.y)]].concat()
    }

    /// A VP3 can hold several designs, each with its own middle and its
    /// own threads: every one is read, one after another in the file's
    /// order, each where its middle puts it, with a change of thread
    /// between them, as a machine sews them.
    #[test]
    fn every_design_of_a_file_is_read_where_its_middle_puts_it() {
        use testing::{THREADS, file, three};
        let designs = read_as();
        for (count, threads) in [(2, 4), (3, 5)] {
            let read = read(&file(&three()[..count])).unwrap();
            assert_eq!(read.commands, ended(&designs[..count].concat()), "{count} designs");
            assert_eq!(read.colors, THREADS[..threads], "{count} designs");
            assert!(!read.cut_short, "{count} designs");
        }
    }

    /// One design, the most a file usually has, reads as it always has;
    /// and only as many designs are read as the file says it has, none
    /// read as one.
    #[test]
    fn a_file_of_one_design_reads_as_it_did() {
        use testing::{THREADS, design, file, of_blocks, three};
        let alone = read(&file(&three()[..1])).unwrap();
        assert_eq!(alone.commands, ended(&read_as()[0]));
        assert_eq!(alone.colors, THREADS[..2]);
        assert!(!alone.cut_short);
        let blocks: Vec<Vec<u8>> = three().iter().map(design).collect();
        for said in [1, 0] {
            assert_eq!(read(&of_blocks(&blocks, said, 0)).unwrap(), alone, "said {said}");
        }
    }

    #[test]
    fn one_cut_short_in_its_second_design_has_the_first_whole_and_what_is_whole_of_the_second() {
        use testing::{FIRST, THREADS, design, file, three};
        let bytes = file(&three()[..2]);
        let [first, second, _] = read_as();
        let starts = FIRST + design(&three()[0]).len();
        assert_eq!(bytes[starts..starts + 3], [0, 3, 0]);
        let stitches_at =
            |from: usize| from + bytes[from..].windows(3).position(|w| w == [0x0A, 0xF6, 0x00]).unwrap() + 3;
        let records = stitches_at(starts);
        // Cut in its header, or its first thread's before its stitches:
        // the first design whole, and it's said to be cut short.
        for cut in starts..records {
            let read = read(&bytes[..cut]).unwrap();
            assert!(read.cut_short, "cut at {cut}");
            assert_eq!(read.commands, first, "cut at {cut}");
            assert_eq!(read.colors, THREADS[..2], "cut at {cut}");
        }
        // Cut in its first thread's stitches (three, then a cut): the
        // first design, and every whole stitch of the second.
        for cut in records..records + 9 {
            let read = read(&bytes[..cut]).unwrap();
            assert!(read.cut_short, "cut at {cut}");
            let whole = ((cut - records) / 2).min(4);
            assert_eq!(
                read.commands,
                [&first[..], &second[..1 + whole]].concat(),
                "cut at {cut}"
            );
            assert_eq!(read.colors, THREADS[..3], "cut at {cut}");
        }
        // In its last thread, after its long stitch: that one too.
        let last = stitches_at(records);
        let read_cut = read(&bytes[..last + 6]).unwrap();
        assert!(read_cut.cut_short);
        assert_eq!(read_cut.commands, [&first[..], &second[..8]].concat());
        // At its last byte: every stitch, and it's said.
        let read_cut = read(&bytes[..bytes.len() - 1]).unwrap();
        assert!(read_cut.cut_short);
        assert_eq!(read_cut.commands, [first, second].concat());
    }

    /// The file says how many designs it has, and how long it is: a
    /// file that ends where it says it does is whole, whatever the
    /// count says; one that ends before is cut short.
    #[test]
    fn a_file_saying_it_has_more_designs_than_it_has_reads_those_it_has() {
        use testing::{FIRST, design, file, of_blocks, three};
        let blocks: Vec<Vec<u8>> = three().iter().take(2).map(design).collect();
        let [first, second, _] = read_as();
        let both = [first.clone(), second].concat();
        let whole = read(&of_blocks(&blocks, 3, 0)).unwrap();
        assert!(!whole.cut_short);
        assert_eq!(whole.commands, ended(&both));
        let short = read(&of_blocks(&blocks, 3, 400)).unwrap();
        assert!(short.cut_short);
        assert_eq!(short.commands, both);
        // Cut where its second design starts: the first, cut short.
        let bytes = file(&three()[..2]);
        let cut = read(&bytes[..FIRST + blocks[0].len()]).unwrap();
        assert!(cut.cut_short);
        assert_eq!(cut.commands, first);
        // Not one design whole: refused, as any file cut in its first.
        assert_eq!(
            crate::formats::read_stream(&bytes[..FIRST + 20], Format::Vp3).err(),
            Some(ReadError::Truncated)
        );
    }

    #[test]
    fn what_follows_a_design_that_is_no_design_leaves_it_as_it_is_and_nothing_crashes() {
        use crate::formats::testing::junk;
        use testing::{design, file, of_blocks, three};
        let parts = three();
        let alone = read(&file(&parts[..1])).unwrap();
        // Said to have two, and what follows the first isn't a design's
        // block: the first, as it is.
        let blocks = vec![design(&parts[0]), junk(300)];
        assert_eq!(read(&of_blocks(&blocks, 2, 0)).unwrap(), alone);
        // A byte of a file of three changed anywhere: read, or refused.
        let bytes = file(&parts);
        for at in 0..bytes.len() {
            for v in [0x00, 0x01, 0x03, 0x7F, 0x80, 0xFF] {
                let mut changed = bytes.clone();
                changed[at] = v;
                let _ = crate::formats::read_stream(&changed, Format::Vp3);
            }
        }
        // As many as a file can say it has, 255: every one.
        let most = read(&of_blocks(&vec![design(&parts[1]); 255], 255, 0)).unwrap();
        assert!(!most.cut_short);
        assert_eq!((most.colors.len(), most.count(Op::ColorChange)), (510, 509));
        // A design's middle as low as its four bytes go, the first's or a
        // later one's (its y is said upward, and read the other way): its
        // needle sent over a metre away, the first refused and a later
        // one left out, as any other.
        for (k, said) in [(0, 1), (1, 2)] {
            let mut middles = file(&parts[..said]);
            let at = testing::FIRST + parts[..k].iter().map(|part| design(part).len()).sum::<usize>();
            middles[at + 11..at + 15].copy_from_slice(&i32::MIN.to_be_bytes());
            let read = crate::formats::read_stream(&middles, Format::Vp3);
            match k {
                0 => assert_eq!(read, Err(ReadError::Malformed("a stitch over a metre from the start"))),
                _ => assert_eq!(
                    (read.unwrap().commands, k),
                    (alone.commands[..alone.commands.len() - 1].to_vec(), 1)
                ),
            }
        }
    }

    #[test]
    fn a_thread_block_names_its_color() {
        let (written, _) = round_trip(Format::Vp3);
        let bytes = write(&written, &[]);
        let hex = written.colors[0].to_hex();
        assert_eq!(hex, "#ed171f");
        let at = bytes.windows(7).position(|w| w == hex.as_bytes()).unwrap();
        // Before the name: the name's length, and an empty text; before those, the thread.
        assert_eq!(&bytes[at - 4..at], &[0, 0, 0, 7]);
        assert_eq!(&bytes[at - 14..at - 4], &[1, 0, 0xED, 0x17, 0x1F, 0, 0, 0, 5, 0x28]);
    }

    /// A file's bytes as one number (FNV-1a, 64 bits), and how many
    /// there are: to tell whether any of them has changed.
    fn fingerprint(bytes: &[u8]) -> (usize, u64) {
        let hash = (bytes.iter()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        (bytes.len(), hash)
    }

    /// A design whose threads name no spool is written byte for byte as
    /// it was before a thread's spool was written: these fingerprints
    /// were taken of the files the writer wrote then.
    #[test]
    fn a_design_naming_no_spool_is_written_byte_for_byte_as_before() {
        use crate::formats::testing::{of_threads, sample};
        use crate::formats::{write as written, write_stream};
        use crate::model::Lock;
        use crate::plan::StitchPlan;
        let files = [
            written(&sample(), Format::Vp3, Lock::default()).unwrap(),
            written(&sample(), Format::Vp3, Lock::NONE).unwrap(),
            write_stream(&of_threads(255), Format::Vp3).unwrap(),
            written(&StitchPlan::default(), Format::Vp3, Lock::default()).unwrap(),
        ];
        assert_eq!(
            files.map(|file| fingerprint(&file)),
            [
                (2412, 15_097_656_292_083_850_002),
                (2332, 9_172_086_408_931_607_622),
                (16_329, 309_393_310_816_798_298),
                (226, 5_231_737_171_576_699_440),
            ]
        );
    }

    /// The three texts of each thread's block of a file this engine
    /// wrote: its catalog number, its description and its maker.
    fn texts(bytes: &[u8]) -> Vec<[String; 3]> {
        (blocks(bytes).into_iter())
            .map(|(at, _)| {
                // After the block's kind and length, where its thread
                // starts, and the thread's color, kind and weight.
                let mut from = at + 3 + 4 + 8 + 10;
                [(); 3].map(|_| {
                    let length = usize::from(u16::from_be_bytes([bytes[from], bytes[from + 1]]));
                    let text = String::from_utf8(bytes[from + 2..from + 2 + length].to_vec()).unwrap();
                    from += 2 + length;
                    text
                })
            })
            .collect()
    }

    fn spool(chart: &str, number: &str, name: &str) -> Spool {
        Spool {
            chart: chart.into(),
            number: number.into(),
            name: name.into(),
        }
    }

    /// The spool each block of a plan read from a file is, in order.
    fn spools_read(bytes: &[u8]) -> Vec<Option<Spool>> {
        let read = crate::formats::read(bytes, Format::Vp3).unwrap();
        read.blocks.iter().map(|block| block.spool.clone()).collect()
    }

    /// A thread's spool is written in its block: its number, its name
    /// and its chart, in the three texts a reader takes for the thread's
    /// catalog number, description and maker. One that names none is
    /// written as before: no number, its color's code, no maker; and so
    /// is the description of a spool with no name. Read again, each is
    /// the spool it was, and its stitches are as they were.
    #[test]
    fn a_thread_block_names_its_spool() {
        use crate::formats::testing::sample;
        use crate::model::Lock;
        let rose = spool("Madeira Polyneon", "1990", "Pink Rose");
        let black = spool("Isacord Polyester", "0020", "");
        // (Red, blue, blue again after a stop, and black.)
        let mut plan = sample();
        assert_eq!(plan.blocks.len(), 4);
        plan.blocks[0].spool = Some(rose.clone());
        plan.blocks[3].spool = Some(black.clone());
        let bytes = crate::formats::write(&plan, Format::Vp3, Lock::default()).unwrap();
        let said = |texts: [&str; 3]| texts.map(String::from);
        assert_eq!(
            texts(&bytes),
            [
                said(["1990", "Pink Rose", "Madeira Polyneon"]),
                said(["", "#0a55a3", ""]),
                said(["", "#0a55a3", ""]),
                said(["0020", "#000000", "Isacord Polyester"]),
            ]
        );
        assert_eq!(spools_read(&bytes), [Some(rose), None, None, Some(black)]);
        let plain = crate::formats::write(&sample(), Format::Vp3, Lock::default()).unwrap();
        assert_eq!(
            crate::formats::read_stream(&bytes, Format::Vp3),
            crate::formats::read_stream(&plain, Format::Vp3)
        );

        // In whatever letters it's called: their bytes (UTF-8), and how
        // many; and read again as they were.
        let own = spool("Gütermann Creativ Dekor", "№ 7", "Rosé — Pâle");
        plan.blocks[0].spool = Some(own.clone());
        let bytes = crate::formats::write(&plan, Format::Vp3, Lock::default()).unwrap();
        assert_eq!(
            texts(&bytes)[0],
            said(["№ 7", "Rosé — Pâle", "Gütermann Creativ Dekor"])
        );
        assert_eq!(spools_read(&bytes)[0], Some(own));
        // A name longer than a text can say (65,535 bytes) is cut at the
        // last whole letter that fits.
        plan.blocks[0].spool = Some(spool("", "", &"é".repeat(40_000)));
        let bytes = crate::formats::write(&plan, Format::Vp3, Lock::default()).unwrap();
        assert_eq!(texts(&bytes)[0][1], "é".repeat(32_767));
        assert_eq!(spools_read(&bytes)[0], Some(spool("", "", &"é".repeat(32_767))));
    }

    /// Each thread of every design of a file is the spool its block
    /// names, where it names one: by its maker, number and name, or any
    /// of them; none, where it says nothing, or names it by its color's
    /// code alone.
    #[test]
    fn each_thread_of_every_design_is_the_spool_its_block_names() {
        use testing::{THREADS, file, spools, three};
        let read = crate::formats::read(&file(&three()), Format::Vp3).unwrap();
        let threads: Vec<(Color, Option<Spool>)> = (read.blocks.iter())
            .map(|block| (block.color, block.spool.clone()))
            .collect();
        assert_eq!(threads, THREADS.into_iter().zip(spools()).collect::<Vec<_>>());
    }

    /// Cut short anywhere, a file has each thread it has as the spool
    /// the whole file names it as.
    #[test]
    fn a_file_cut_short_names_each_thread_it_has_as_the_whole_file_does() {
        use testing::{FIRST, THREADS, file, spools, three};
        let bytes = file(&three());
        let named = |color: Color| spools()[THREADS.iter().position(|&thread| thread == color).unwrap()].clone();
        let mut opened = 0;
        for cut in FIRST..bytes.len() {
            let Ok(read) = crate::formats::read(&bytes[..cut], Format::Vp3) else {
                continue;
            };
            opened += 1;
            for block in &read.blocks {
                assert_eq!(block.spool, named(block.color), "cut at {cut}");
            }
        }
        assert!(opened > 200, "{opened}");
    }

    /// A thread's words may be in any letters: those this engine writes
    /// (UTF-8) are read so, and others as the letters of Windows' western
    /// code page, which the makers' software wrote; bytes of nothing and
    /// spaces round a word aren't kept, and a description that's a
    /// color's code names no thread.
    #[test]
    fn a_threads_words_are_read_in_whatever_letters_they_are_written() {
        use testing::{Part, Thread, file, stitch};
        let cases: [([&[u8]; 3], Option<Spool>); 7] = [
            (
                [b"1990", "Rosé Pâle".as_bytes(), b"Madeira Polyneon"],
                Some(spool("Madeira Polyneon", "1990", "Rosé Pâle")),
            ),
            (
                [b"1990", b"Ros\xe9 P\xe2le \x93Light\x94", b"G\xfctermann"],
                Some(spool("Gütermann", "1990", "Rosé Pâle “Light”")),
            ),
            (
                [b"  0020\0\0", b"\0", b" Isacord Polyester "],
                Some(spool("Isacord Polyester", "0020", "")),
            ),
            ([b"", b"#C81E28", b""], None),
            ([b"", b"#123456", b"Sulky Rayon"], Some(spool("Sulky Rayon", "", ""))),
            ([b"\0\0", b"   ", b""], None),
            ([b"", b"#12", b""], Some(spool("", "", "#12"))),
        ];
        for (said, spool) in cases {
            let thread = Thread {
                color: Color::rgb(200, 30, 40),
                said: said.map(<[u8]>::to_vec),
                starts: (0, 0),
                records: [stitch(10, 0), stitch(10, 0)].concat(),
            };
            let one = file(&[Part {
                middle: (0, 0),
                threads: vec![thread],
            }]);
            assert_eq!(spools_read(&one), [spool], "{said:?}");
        }
    }
}
