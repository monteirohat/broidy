//! A video written as a GIF: the app's own writing of one, with nothing
//! but what's here.
//!
//! The picture loops for ever. No more than a frame every 80 ms is
//! kept; a picture wider than 1000 is made half as large; a frame holds
//! only the box of what changed since the one before, with a table of
//! its own colors (256 at most: more are brought to that by cutting the
//! colors there are into as many boxes, each at the middle of what it
//! holds); and a frame in which nothing changed isn't written: the one
//! before it stays up as much longer.

use std::collections::HashMap;
use std::io::{self, Write};

/// The least there is between two frames kept, seconds.
pub const APART: f64 = 0.08;

/// A picture wider than this is made half as large.
pub const WIDE: u32 = 1000;

/// The most colors a frame's table holds.
const COLORS: usize = 256;

/// A color that more than one dot in so many of a frame is made of is
/// kept as it is among more colors than a table holds.
const FLAT: u64 = 100;

/// A frame as it's written, but for how long it stays up: that's known
/// once the next one comes.
struct Written {
    /// Where it lies in the picture: left, top, width, height.
    place: [u16; 4],
    table: Vec<[u8; 3]>,
    /// Each dot's place in the table, packed as a GIF packs them.
    packed: Vec<u8>,
    bits: u8,
    at: f64,
}

/// A GIF being written.
pub struct Gif<W: Write> {
    out: W,
    /// The size frames are given at, and whether they're halved.
    given: (u32, u32),
    halved: bool,
    size: (u32, u32),
    /// The picture as the frames written so far leave it: red, green
    /// and blue of each dot.
    shown: Vec<u8>,
    /// The frame that waits to be told how long it stays up.
    waiting: Option<Written>,
    /// A frame that came too soon after the one before: kept in case
    /// it's the last.
    held: Option<(Vec<u8>, f64)>,
    /// When the last frame was taken.
    last: Option<f64>,
    /// How many frames have been written, for whoever asks.
    frames: usize,
}

impl<W: Write> Gif<W> {
    /// Begins a GIF of frames so wide and so tall, each given as red,
    /// green, blue and alpha.
    pub fn new(mut out: W, width: u32, height: u32) -> io::Result<Gif<W>> {
        let halved = width > WIDE;
        let size = match halved {
            true => (width / 2, (height / 2).max(1)),
            false => (width, height),
        };
        if width == 0 || height == 0 || size.0 > 0xffff || size.1 > 0xffff {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("a GIF can't be {width} by {height}"),
            ));
        }
        out.write_all(b"GIF89a")?;
        out.write_all(&(size.0 as u16).to_le_bytes())?;
        out.write_all(&(size.1 as u16).to_le_bytes())?;
        // (No table of the whole picture's: each frame has its own.)
        out.write_all(&[0x70, 0, 0])?;
        // It loops for ever.
        out.write_all(&[0x21, 0xff, 0x0b])?;
        out.write_all(b"NETSCAPE2.0")?;
        out.write_all(&[3, 1, 0, 0, 0])?;
        Ok(Gif {
            out,
            given: (width, height),
            halved,
            size,
            shown: Vec::new(),
            waiting: None,
            held: None,
            last: None,
            frames: 0,
        })
    }

    /// How large the picture written is.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// How many frames it holds so far.
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// A frame, and when it's shown, seconds from the first.
    pub fn frame(&mut self, rgba: &[u8], at: f64) -> io::Result<()> {
        if rgba.len() != self.given.0 as usize * self.given.1 as usize * 4 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a frame of another size than the GIF's",
            ));
        }
        // Too soon after the one before: kept only in case it's the last.
        if self.last.is_some_and(|last| at - last < APART - 1e-9) {
            self.held = Some((rgba.to_vec(), at));
            return Ok(());
        }
        self.held = None;
        self.take(rgba, at)
    }

    /// The last frame stays up until `end`, and the file is whole.
    pub fn finish(mut self, end: f64) -> io::Result<W> {
        if let Some((rgba, at)) = self.held.take() {
            self.take(&rgba, at)?;
        }
        self.write_waiting(end)?;
        self.out.write_all(&[0x3b])?;
        self.out.flush()?;
        Ok(self.out)
    }

    /// The frame as the GIF holds it: red, green and blue of each dot,
    /// at the GIF's own size.
    fn sized(&self, rgba: &[u8]) -> Vec<u8> {
        let (wide, tall) = (self.size.0 as usize, self.size.1 as usize);
        let mut rgb = Vec::with_capacity(wide * tall * 3);
        if !self.halved {
            for dot in rgba.as_chunks::<4>().0 {
                rgb.extend_from_slice(&dot[..3]);
            }
            return rgb;
        }
        // Half as large: each dot the middle of the four it's made of.
        let given = self.given.0 as usize;
        let last_row = self.given.1 as usize - 1;
        for y in 0..tall {
            let (upper, lower) = (2 * y * given * 4, (2 * y + 1).min(last_row) * given * 4);
            for x in 0..wide {
                let (left, right) = (2 * x * 4, (2 * x + 1) * 4);
                for part in 0..3 {
                    let four = u16::from(rgba[upper + left + part])
                        + u16::from(rgba[upper + right + part])
                        + u16::from(rgba[lower + left + part])
                        + u16::from(rgba[lower + right + part]);
                    rgb.push(((four + 2) / 4) as u8);
                }
            }
        }
        rgb
    }

    /// The box of what's another color than is shown: left, top, width
    /// and height. None: nothing is.
    fn changed(&self, rgb: &[u8]) -> Option<[usize; 4]> {
        let (wide, tall) = (self.size.0 as usize, self.size.1 as usize);
        let row = |y: usize| y * wide * 3..(y + 1) * wide * 3;
        let other = |y: &usize| rgb[row(*y)] != self.shown[row(*y)];
        let top = (0..tall).find(other)?;
        let bottom = (0..tall).rev().find(other)?;
        let differs = |x: usize, y: usize| {
            let at = (y * wide + x) * 3;
            rgb[at..at + 3] != self.shown[at..at + 3]
        };
        let column = |x: &usize| (top..=bottom).any(|y| differs(*x, y));
        let left = (0..wide).find(column)?;
        let right = (0..wide).rev().find(column)?;
        Some([left, top, right - left + 1, bottom - top + 1])
    }

    fn take(&mut self, rgba: &[u8], at: f64) -> io::Result<()> {
        let rgb = self.sized(rgba);
        let (wide, tall) = (self.size.0 as usize, self.size.1 as usize);
        let place = match self.shown.is_empty() {
            true => [0, 0, wide, tall],
            false => match self.changed(&rgb) {
                Some(place) => place,
                // (Nothing changed: the one before stays up.)
                None => return Ok(()),
            },
        };
        self.write_waiting(at)?;
        let [left, top, across, down] = place;
        let mut dots = Vec::with_capacity(across * down);
        for y in top..top + down {
            let from = (y * wide + left) * 3;
            for dot in rgb[from..from + across * 3].as_chunks::<3>().0 {
                dots.push(u32::from(dot[0]) << 16 | u32::from(dot[1]) << 8 | u32::from(dot[2]));
            }
        }
        let (table, places) = tabled(&dots);
        let bits = (1..=8u8).find(|bits| 1usize << bits >= table.len()).unwrap_or(8);
        let packed = packed(&places, bits.max(2));
        self.shown = rgb;
        self.last = Some(at);
        self.frames += 1;
        self.waiting = Some(Written {
            place: place.map(|side| side as u16),
            table,
            packed,
            bits,
            at,
        });
        Ok(())
    }

    /// Writes the frame that waited, which stays up until `until`.
    fn write_waiting(&mut self, until: f64) -> io::Result<()> {
        let Some(frame) = self.waiting.take() else {
            return Ok(());
        };
        // (In hundredths of a second, each counted from the whole
        // video's beginning, so that nothing is lost to rounding; and
        // never under two, which what plays a GIF takes for ten.)
        let hundredths = |at: f64| (at * 100.0).round() as i64;
        let stays = (hundredths(until) - hundredths(frame.at)).clamp(2, 0xffff) as u16;
        let out = &mut self.out;
        out.write_all(&[0x21, 0xf9, 4, 0x04])?;
        out.write_all(&stays.to_le_bytes())?;
        out.write_all(&[0, 0])?;
        out.write_all(&[0x2c])?;
        for side in frame.place {
            out.write_all(&side.to_le_bytes())?;
        }
        out.write_all(&[0x80 | (frame.bits - 1)])?;
        for k in 0..1usize << frame.bits {
            out.write_all(&frame.table.get(k).copied().unwrap_or([0, 0, 0]))?;
        }
        out.write_all(&[frame.bits.max(2)])?;
        for part in frame.packed.chunks(255) {
            out.write_all(&[part.len() as u8])?;
            out.write_all(part)?;
        }
        out.write_all(&[0])
    }
}

/// The table of a frame's colors, and each dot's place in it. Of more
/// colors than a table holds, those more than a hundredth of the dots
/// are made of (a flat ground: a video's band, the window's own) are
/// kept as they are, so that such a ground is the same color in every
/// frame and no part written again shows a shade apart; the others are
/// cut into as many boxes as are left: the box whose colors lie widest
/// apart is cut in two, at the middle of its dots, until the table is
/// full; each box is the color at the middle of its dots.
fn tabled(dots: &[u32]) -> (Vec<[u8; 3]>, Vec<u8>) {
    let mut counted: HashMap<u32, u64> = HashMap::new();
    for dot in dots {
        *counted.entry(*dot).or_default() += 1;
    }
    let mut colors: Vec<(u32, u64)> = counted.into_iter().collect();
    colors.sort_unstable();
    let parts = |color: u32| [(color >> 16) as u8, (color >> 8) as u8, color as u8];
    let mut placed: HashMap<u32, u8> = HashMap::with_capacity(colors.len());
    let mut table = Vec::new();
    if colors.len() <= COLORS {
        for (k, (color, _)) in colors.iter().enumerate() {
            table.push(parts(*color));
            placed.insert(*color, k as u8);
        }
    } else {
        // How far apart a box's colors lie, and along which of red,
        // green and blue the farthest.
        let spread = |held: &[(u32, u64)]| {
            (0..3)
                .map(|part| {
                    let of = held.iter().map(|(color, _)| parts(*color)[part]);
                    (of.clone().max().unwrap_or(0) - of.min().unwrap_or(0), part)
                })
                .max()
                .unwrap_or((0, 0))
        };
        let flat = dots.len() as u64 / FLAT;
        let (kept, colors): (Vec<_>, Vec<_>) = colors.into_iter().partition(|(_, count)| *count > flat);
        for (color, _) in &kept {
            placed.insert(*color, table.len() as u8);
            table.push(parts(*color));
        }
        let kept = kept.len();
        let mut boxes = vec![colors];
        while kept + boxes.len() < COLORS {
            let widest = (boxes.iter().enumerate())
                .filter(|(_, held)| held.len() > 1)
                .map(|(k, held)| (spread(held), k))
                .max();
            let Some(((_, part), k)) = widest else {
                break;
            };
            let mut held = boxes.swap_remove(k);
            held.sort_unstable_by_key(|(color, _)| (parts(*color)[part], *color));
            let all: u64 = held.iter().map(|(_, count)| count).sum();
            let mut before = 0;
            let mut cut = 1;
            for (k, (_, count)) in held.iter().enumerate() {
                before += count;
                if before * 2 >= all {
                    cut = (k + 1).clamp(1, held.len() - 1);
                    break;
                }
            }
            let rest = held.split_off(cut);
            boxes.push(held);
            boxes.push(rest);
        }
        for (k, held) in boxes.iter().enumerate() {
            let all: u64 = held.iter().map(|(_, count)| count).sum();
            let mut middle = [0u64; 3];
            for (color, count) in held {
                for (part, of) in parts(*color).into_iter().enumerate() {
                    middle[part] += u64::from(of) * count;
                }
                placed.insert(*color, (kept + k) as u8);
            }
            table.push(middle.map(|sum| ((sum + all / 2) / all.max(1)) as u8));
        }
    }
    let places = dots.iter().map(|dot| placed[dot]).collect();
    (table, places)
}

/// A frame's dots, packed as a GIF packs them (LZW, its codes from
/// `least` + 1 bits up to twelve, the table begun anew when it's full).
fn packed(dots: &[u8], least: u8) -> Vec<u8> {
    let clear = 1u16 << least;
    let mut out = Vec::new();
    let (mut held, mut have) = (0u32, 0u8);
    let mut put = |code: u16, bits: u8, out: &mut Vec<u8>| {
        held |= u32::from(code) << have;
        have += bits;
        while have >= 8 {
            out.push(held as u8);
            held >>= 8;
            have -= 8;
        }
    };
    let (mut bits, mut next) = (least + 1, clear + 2);
    let mut table: HashMap<u32, u16> = HashMap::new();
    put(clear, bits, &mut out);
    let mut run: Option<u16> = None;
    for dot in dots {
        let Some(so_far) = run else {
            run = Some(u16::from(*dot));
            continue;
        };
        let longer = u32::from(so_far) << 8 | u32::from(*dot);
        if let Some(code) = table.get(&longer) {
            run = Some(*code);
            continue;
        }
        put(so_far, bits, &mut out);
        if next < 4096 {
            table.insert(longer, next);
            if next == 1 << bits && bits < 12 {
                bits += 1;
            }
            next += 1;
        } else {
            put(clear, bits, &mut out);
            table.clear();
            (bits, next) = (least + 1, clear + 2);
        }
        run = Some(u16::from(*dot));
    }
    if let Some(so_far) = run {
        put(so_far, bits, &mut out);
    }
    put(clear + 1, bits, &mut out);
    // (What's left of the last byte.)
    put(0, 7, &mut out);
    out
}

/// What a GIF is, as far as can be told without drawing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub size: (u32, u32),
    /// It plays again from its start, for ever.
    pub loops: bool,
    pub frames: usize,
    /// How long it plays, in hundredths of a second.
    pub hundredths: u32,
}

/// Reads through a GIF from its first byte to its last: none where it
/// isn't one, or isn't whole.
pub fn told(bytes: &[u8]) -> Option<Told> {
    if bytes.get(..6)? != b"GIF89a" {
        return None;
    }
    let word = |at: usize| Some(u32::from(*bytes.get(at)?) | u32::from(*bytes.get(at + 1)?) << 8);
    // (A table of colors, where the flags say there's one: how long.)
    let table = |flags: u8| match flags & 0x80 {
        0 => 0,
        _ => 3 * (2usize << (flags & 7)),
    };
    // (Past blocks of up to 255 bytes, to the empty one that ends them.)
    let past = |mut at: usize| loop {
        let long = usize::from(*bytes.get(at)?);
        at += 1 + long;
        if long == 0 {
            return Some(at);
        }
    };
    let mut told = Told {
        size: (word(6)?, word(8)?),
        loops: false,
        frames: 0,
        hundredths: 0,
    };
    let mut at = 13 + table(*bytes.get(10)?);
    loop {
        match *bytes.get(at)? {
            0x3b => return (at + 1 == bytes.len()).then_some(told),
            0x21 => {
                match *bytes.get(at + 1)? {
                    0xf9 => told.hundredths += word(at + 4)?,
                    0xff if bytes.get(at + 3..at + 14)? == b"NETSCAPE2.0" => {
                        told.loops = bytes.get(at + 14..at + 19)? == [3, 1, 0, 0, 0];
                    }
                    _ => {}
                }
                at = past(at + 2)?;
            }
            0x2c => {
                at += 10 + table(*bytes.get(at + 9)?);
                at = past(at + 1)?;
                told.frames += 1;
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gif_is_told_from_its_bytes_and_one_cut_short_isnt() {
        let mut gif = Gif::new(Vec::new(), 40, 30).unwrap();
        for k in 0..5u8 {
            let rgba: Vec<u8> = (0..40 * 30).flat_map(|_| [k * 40, 10, 200, 255]).collect();
            gif.frame(&rgba, f64::from(k) * 0.5).unwrap();
        }
        let bytes = gif.finish(3.0).unwrap();
        let whole = Told {
            size: (40, 30),
            loops: true,
            frames: 5,
            hundredths: 300,
        };
        assert_eq!(told(&bytes), Some(whole));
        assert_eq!(told(&bytes[..bytes.len() - 1]), None);
        assert_eq!(told(&bytes[..bytes.len() / 2]), None);
        assert_eq!(told(b"GIF89a"), None);
        assert_eq!(told(b"not one at all, however long it may be"), None);
    }

    /// A GIF read back: its size, whether it loops for ever, and each
    /// frame's place, how long it stays up (hundredths of a second),
    /// and the whole picture once it's drawn.
    struct Read {
        size: (usize, usize),
        loops: bool,
        frames: Vec<([usize; 4], u16, Vec<[u8; 3]>)>,
    }

    fn unpacked(packed: &[u8], least: u8) -> Vec<u8> {
        let clear = 1u16 << least;
        let (mut bits, mut next) = (least + 1, clear + 2);
        let mut table: Vec<Vec<u8>> = (0..clear).map(|code| vec![code as u8]).collect();
        table.extend([Vec::new(), Vec::new()]);
        let (mut held, mut have) = (0u32, 0u8);
        let mut out = Vec::new();
        let mut before: Option<Vec<u8>> = None;
        for byte in packed {
            held |= u32::from(*byte) << have;
            have += 8;
            while have >= bits {
                let code = (held & ((1 << bits) - 1)) as u16;
                held >>= bits;
                have -= bits;
                if code == clear {
                    table.truncate(usize::from(clear) + 2);
                    (bits, next, before) = (least + 1, clear + 2, None);
                    continue;
                }
                if code == clear + 1 {
                    return out;
                }
                let entry = match (table.get(usize::from(code)), &before) {
                    (Some(entry), _) if code < next => entry.clone(),
                    (_, Some(before)) => {
                        let mut entry = before.clone();
                        entry.push(before[0]);
                        entry
                    }
                    _ => panic!("a code with nothing before it"),
                };
                out.extend(&entry);
                if let Some(mut before) = before.take()
                    && next < 4096
                {
                    before.push(entry[0]);
                    table.push(before);
                    next += 1;
                    if next == (1 << bits) && bits < 12 {
                        bits += 1;
                    }
                }
                before = Some(entry);
            }
        }
        out
    }

    fn read(bytes: &[u8]) -> Read {
        assert!(bytes.len() > 13, "a GIF was written: {} bytes", bytes.len());
        assert_eq!(&bytes[..6], b"GIF89a");
        let word = |at: usize| usize::from(bytes[at]) | usize::from(bytes[at + 1]) << 8;
        let size = (word(6), word(8));
        assert_eq!(bytes[10] & 0x80, 0, "no table of the whole picture's");
        let mut at = 13;
        let mut read = Read {
            size,
            loops: false,
            frames: Vec::new(),
        };
        let mut picture = vec![[0u8; 3]; size.0 * size.1];
        let mut stays = 0u16;
        loop {
            match bytes[at] {
                0x3b => break,
                0x21 if bytes[at + 1] == 0xff => {
                    assert_eq!(&bytes[at + 3..at + 14], b"NETSCAPE2.0");
                    read.loops = bytes[at + 14..at + 19] == [3, 1, 0, 0, 0];
                    at += 19;
                }
                0x21 if bytes[at + 1] == 0xf9 => {
                    // (Left in place; no dot of it see-through.)
                    assert_eq!(bytes[at + 3], 0x04);
                    stays = word(at + 4) as u16;
                    at += 8;
                }
                0x2c => {
                    let place = [word(at + 1), word(at + 3), word(at + 5), word(at + 7)];
                    let flags = bytes[at + 9];
                    assert_eq!(flags & 0x80, 0x80, "a table of its own");
                    let colors = 2usize << (flags & 7);
                    let table = &bytes[at + 10..at + 10 + 3 * colors];
                    at += 10 + 3 * colors;
                    let least = bytes[at];
                    at += 1;
                    let mut packed = Vec::new();
                    while bytes[at] != 0 {
                        let long = usize::from(bytes[at]);
                        packed.extend(&bytes[at + 1..at + 1 + long]);
                        at += 1 + long;
                    }
                    at += 1;
                    let dots = unpacked(&packed, least);
                    assert_eq!(dots.len(), place[2] * place[3]);
                    for (k, dot) in dots.iter().enumerate() {
                        let (x, y) = (place[0] + k % place[2], place[1] + k / place[2]);
                        let color = usize::from(*dot) * 3;
                        picture[y * size.0 + x] = [table[color], table[color + 1], table[color + 2]];
                    }
                    read.frames.push((place, stays, picture.clone()));
                }
                other => panic!("what's this in a GIF: {other:#x} at {at}"),
            }
        }
        assert_eq!(at + 1, bytes.len());
        read
    }

    /// A picture of one color, with a box of another in it.
    fn boxed(size: (u32, u32), ground: [u8; 3], spot: Option<([u32; 4], [u8; 3])>) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..size.1 {
            for x in 0..size.0 {
                let inside = spot.filter(|([left, top, wide, tall], _)| {
                    (*left..left + wide).contains(&x) && (*top..top + tall).contains(&y)
                });
                let color = inside.map_or(ground, |(_, color)| color);
                rgba.extend([color[0], color[1], color[2], 255]);
            }
        }
        rgba
    }

    fn rgb(rgba: &[u8]) -> Vec<[u8; 3]> {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .map(|dot| [dot[0], dot[1], dot[2]])
            .collect()
    }

    #[test]
    fn a_gif_holds_each_frame_as_it_was_drawn_and_loops_for_ever() {
        let size = (40, 30);
        let frames = [
            boxed(size, [250, 250, 250], None),
            boxed(size, [250, 250, 250], Some(([4, 6, 10, 8], [40, 140, 255]))),
            boxed(size, [12, 12, 14], Some(([20, 3, 15, 20], [200, 16, 46]))),
        ];
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        for (k, frame) in frames.iter().enumerate() {
            gif.frame(frame, k as f64 * 0.5).unwrap();
        }
        let bytes = gif.finish(2.0).unwrap();
        let read = read(&bytes);
        assert_eq!(read.size, (40, 30));
        assert!(read.loops, "it loops for ever");
        assert_eq!(read.frames.len(), 3);
        for (k, frame) in frames.iter().enumerate() {
            assert!(read.frames[k].2 == rgb(frame), "frame {k} is as it was drawn");
        }
        // Each stays up until the next; the last, until the end.
        let stays: Vec<u16> = read.frames.iter().map(|frame| frame.1).collect();
        assert_eq!(stays, [50, 50, 100]);
    }

    #[test]
    fn a_frame_holds_only_what_changed_and_one_where_nothing_did_isnt_written() {
        let size = (60, 40);
        let ground = [240, 240, 240];
        let first = boxed(size, ground, None);
        let second = boxed(size, ground, Some(([10, 12, 7, 5], [0, 0, 0])));
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        gif.frame(&first, 0.0).unwrap();
        gif.frame(&second, 0.2).unwrap();
        // (The same again, twice: nothing to write.)
        gif.frame(&second, 0.4).unwrap();
        gif.frame(&second, 0.6).unwrap();
        gif.frame(&first, 0.8).unwrap();
        let read = read(&gif.finish(1.0).unwrap());
        let places: Vec<[usize; 4]> = read.frames.iter().map(|frame| frame.0).collect();
        assert_eq!(places, [[0, 0, 60, 40], [10, 12, 7, 5], [10, 12, 7, 5]]);
        // The one nothing changed after stays up as much longer.
        let stays: Vec<u16> = read.frames.iter().map(|frame| frame.1).collect();
        assert_eq!(stays, [20, 60, 20]);
        assert!(read.frames[2].2 == rgb(&first));
    }

    #[test]
    fn no_more_than_a_frame_every_80_ms_is_kept_and_the_last_one_always() {
        let size = (20, 20);
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        // Thirty a second for a second, each another picture.
        let frame = |k: u32| boxed(size, [255, 255, 255], Some(([k % 20, 0, 1, 20], [0, 0, 0])));
        for k in 0..30 {
            gif.frame(&frame(k), f64::from(k) / 30.0).unwrap();
        }
        let read = read(&gif.finish(1.0).unwrap());
        assert!((10..=13).contains(&read.frames.len()), "{} frames", read.frames.len());
        // (But the one the last comes after, and the last itself.)
        let but_last = &read.frames[..read.frames.len() - 2];
        assert!(but_last.iter().all(|frame| frame.1 >= 8), "none stays up under 80 ms");
        // The last given is the last shown, though it came too soon
        // after the one kept before it.
        assert!(read.frames.last().unwrap().2 == rgb(&frame(29)));
        let whole: u32 = read.frames.iter().map(|frame| u32::from(frame.1)).sum();
        assert_eq!(whole, 100);
    }

    #[test]
    fn a_picture_wider_than_1000_is_made_half_as_large() {
        let size = (1200, 40);
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        assert_eq!(gif.size(), (600, 20));
        // (A box on even dots is the same box, halved.)
        gif.frame(
            &boxed(size, [255, 255, 255], Some(([100, 10, 200, 20], [200, 16, 46]))),
            0.0,
        )
        .unwrap();
        let read = read(&gif.finish(0.5).unwrap());
        assert_eq!(read.size, (600, 20));
        let small = boxed((600, 20), [255, 255, 255], Some(([50, 5, 100, 10], [200, 16, 46])));
        assert!(read.frames[0].2 == rgb(&small));
        // One no wider is as it is.
        let narrow = Gif::new(Vec::new(), 1000, 40).expect("a GIF is begun");
        assert_eq!(narrow.size(), (1000, 40));
    }

    #[test]
    fn more_colors_than_a_table_holds_are_brought_to_256_near_what_they_were() {
        let size = (128, 64);
        let mut rgba = Vec::new();
        for y in 0..size.1 {
            for x in 0..size.0 {
                rgba.extend([(x * 2) as u8, (y * 4) as u8, ((x + y) % 256) as u8, 255]);
            }
        }
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        gif.frame(&rgba, 0.0).unwrap();
        // (And few colors after many are kept exactly.)
        let few = boxed(size, [1, 2, 3], Some(([5, 5, 9, 9], [250, 251, 252])));
        gif.frame(&few, 0.5).unwrap();
        let read = read(&gif.finish(1.0).unwrap());
        let (was, now) = (rgb(&rgba), &read.frames[0].2);
        let mut colors: Vec<&[u8; 3]> = now.iter().collect();
        colors.sort();
        colors.dedup();
        assert!(colors.len() <= 256 && colors.len() > 200, "{} colors", colors.len());
        let off = |a: &[u8; 3], b: &[u8; 3]| (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap();
        let worst = was.iter().zip(now).map(|(was, now)| off(was, now)).max().unwrap();
        assert!(worst <= 24, "a dot is {worst} from what it was");
        assert!(read.frames[1].2 == rgb(&few));
    }

    /// A video's band, and the flat grounds of the window under it, are
    /// the same color in every frame, however many other colors the
    /// frame has: a part written again a shade apart would show as a
    /// rectangle round whatever changed.
    #[test]
    fn a_flat_color_that_much_of_a_frame_is_made_of_is_kept_exactly_among_many_others() {
        let size = (128u32, 96u32);
        let (band, dark, panel) = ([12, 12, 14], [17, 17, 19], [22, 22, 25]);
        // The band across the top, with its words (a box, white the
        // first time, moved the second); under it two dark grounds at
        // the left and a picture of thousands of colors.
        let frame = |words: u32, spot: u32| {
            let mut rgba = Vec::new();
            for y in 0..size.1 {
                for x in 0..size.0 {
                    let color = match (x, y) {
                        (x, y) if (words..words + 20).contains(&x) && (8..14).contains(&y) => [255, 255, 255],
                        (_, y) if y < 24 => band,
                        (x, y) if x == spot && y == 90 => [255, 0, 0],
                        (x, _) if x < 24 => dark,
                        (x, _) if x < 40 => panel,
                        (x, y) => [(x * 2) as u8, ((y - 24) * 3) as u8, ((x * 7 + y * 5) % 256) as u8],
                    };
                    rgba.extend([color[0], color[1], color[2], 255]);
                }
            }
            rgba
        };
        let frames = [frame(30, 100), frame(60, 110)];
        let mut gif = Gif::new(Vec::new(), size.0, size.1).expect("a GIF is begun");
        gif.frame(&frames[0], 0.0).unwrap();
        gif.frame(&frames[1], 0.5).unwrap();
        let read = read(&gif.finish(1.0).unwrap());
        assert_eq!(read.frames.len(), 2);
        // (The second holds what changed: from the words down to the
        // spot, the band's ground and the picture's colors with it.)
        assert_eq!(read.frames[1].0, [30, 8, 81, 83]);
        for (k, given) in frames.iter().enumerate() {
            let (was, now) = (rgb(given), &read.frames[k].2);
            for flat in [band, dark, panel, [255, 255, 255]] {
                let other: Vec<&[u8; 3]> = (was.iter().zip(now))
                    .filter(|(was, now)| **was == flat && now != was)
                    .map(|(_, now)| now)
                    .collect();
                assert!(
                    other.is_empty(),
                    "frame {k}: {} dots of {flat:?} are {:?}",
                    other.len(),
                    other[0]
                );
            }
        }
    }
}
