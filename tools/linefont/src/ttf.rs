//! Writing a TrueType font whose letters are single strokes.
//!
//! A font file holds outlines only, so a stroke is written as an
//! outline with nothing in it: out along the stroke and back along
//! itself. A program that knows to look (Broidy's engine does) reads the
//! strokes back; any other shows letters of no thickness.

use crate::svgfont::{At, Stroke, SvgFont};

/// What a font says of itself.
pub struct Names<'a> {
    pub family: &'a str,
    pub copyright: &'a str,
    /// What the font was made from, in a sentence.
    pub description: &'a str,
    pub license: &'a str,
    pub license_url: &'a str,
}

/// A point of an outline: where, and whether the outline goes through
/// it (or only bends towards it).
type Dot = (At, bool);

/// The outline of a stroke: its points out, then back over the same
/// points. (The outline closes itself from the last to the first.)
fn outline(stroke: &Stroke) -> Vec<Dot> {
    let mut dots = vec![(stroke.start, true)];
    for step in &stroke.steps {
        dots.extend(step.bend.map(|b| (b, false)));
        dots.push((step.to, true));
    }
    for k in (0..stroke.steps.len()).rev() {
        dots.extend(stroke.steps[k].bend.map(|b| (b, false)));
        if k > 0 {
            dots.push((stroke.steps[k - 1].to, true));
        }
    }
    dots
}

/// The box round a stroke: its ends, and its curves where they reach
/// furthest.
fn reach(stroke: &Stroke, min: &mut At, max: &mut At) {
    let mut add = |x: f64, y: f64| {
        *min = (min.0.min(x.floor() as i32), min.1.min(y.floor() as i32));
        *max = (max.0.max(x.ceil() as i32), max.1.max(y.ceil() as i32));
    };
    let mut from = stroke.start;
    add(f64::from(from.0), f64::from(from.1));
    for step in &stroke.steps {
        add(f64::from(step.to.0), f64::from(step.to.1));
        if let Some(bend) = step.bend {
            let along = |a: i32, c: i32, b: i32, t: f64| {
                let u = 1.0 - t;
                u * u * f64::from(a) + 2.0 * u * t * f64::from(c) + t * t * f64::from(b)
            };
            // Where the curve turns back, across and up.
            for (a, c, b) in [(from.0, bend.0, step.to.0), (from.1, bend.1, step.to.1)] {
                let turns = f64::from(a - 2 * c + b);
                let t = f64::from(a - c) / turns;
                if turns != 0.0 && t > 0.0 && t < 1.0 {
                    add(along(from.0, bend.0, step.to.0, t), along(from.1, bend.1, step.to.1, t));
                }
            }
        }
        from = step.to;
    }
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_be_bytes());
    }
    fn i16(&mut self, v: i32) {
        self.0
            .extend((v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16).to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_be_bytes());
    }
    fn zeros(&mut self, count: usize) {
        self.0.resize(self.0.len() + count, 0);
    }
    fn pad(&mut self) {
        while !self.0.len().is_multiple_of(4) {
            self.0.push(0);
        }
    }
}

fn sum(bytes: &[u8]) -> u32 {
    bytes.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// A glyph as the font holds it, and what the font's tables say of it.
struct Drawn {
    data: Vec<u8>,
    min: At,
    max: At,
    points: usize,
    contours: usize,
}

fn glyph(strokes: &[Stroke]) -> Drawn {
    if strokes.is_empty() {
        return Drawn {
            data: Vec::new(),
            min: (0, 0),
            max: (0, 0),
            points: 0,
            contours: 0,
        };
    }
    let (mut min, mut max) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
    let mut dots: Vec<Dot> = Vec::new();
    let mut ends = Vec::new();
    for stroke in strokes {
        reach(stroke, &mut min, &mut max);
        dots.extend(outline(stroke));
        ends.push(dots.len() - 1);
    }
    let mut out = Bytes::default();
    out.i16(strokes.len() as i32);
    for v in [min.0, min.1, max.0, max.1] {
        out.i16(v);
    }
    for &end in &ends {
        out.u16(end as u16);
    }
    out.u16(0); // (No instructions.)
    // Each point is told as how far it is from the one before: in a
    // byte where that's enough, and not at all where it hasn't moved.
    const ON: u8 = 0x01;
    const X_BYTE: u8 = 0x02;
    const Y_BYTE: u8 = 0x04;
    const X_SAME_OR_FORWARD: u8 = 0x10;
    const Y_SAME_OR_FORWARD: u8 = 0x20;
    let (mut xs, mut ys) = (Bytes::default(), Bytes::default());
    let mut at = (0, 0);
    for &((x, y), on) in &dots {
        let mut flags = if on { ON } else { 0 };
        for (moved, into, byte, same_or_forward) in [
            (x - at.0, &mut xs, X_BYTE, X_SAME_OR_FORWARD),
            (y - at.1, &mut ys, Y_BYTE, Y_SAME_OR_FORWARD),
        ] {
            if moved == 0 {
                flags |= same_or_forward;
            } else if moved.abs() <= 255 {
                flags |= byte | if moved > 0 { same_or_forward } else { 0 };
                into.u8(moved.unsigned_abs() as u8);
            } else {
                into.i16(moved);
            }
        }
        out.u8(flags);
        at = (x, y);
    }
    out.0.extend(xs.0);
    out.0.extend(ys.0);
    out.pad();
    Drawn {
        data: out.0,
        min,
        max,
        points: dots.len(),
        contours: strokes.len(),
    }
}

/// The table that finds a letter's glyph: runs of letters one after
/// another, whose glyphs are one after another too.
fn letters_table(letters: &[char]) -> Vec<u8> {
    // (Glyph 0 is the one for a letter the font hasn't got, so the
    // first letter's is 1.)
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    for (k, &letter) in letters.iter().enumerate() {
        let (code, id) = (letter as u32, k as u32 + 1);
        match runs.last_mut() {
            Some(run) if run.1 + 1 == code => run.1 = code,
            _ => runs.push((code, code, id)),
        }
    }
    runs.push((0xFFFF, 0xFFFF, 0));
    let count = runs.len() as u16;
    let mut sub = Bytes::default();
    sub.u16(4);
    sub.u16(16 + 8 * count);
    sub.u16(0);
    sub.u16(count * 2);
    let power = 15 - count.leading_zeros() as u16;
    sub.u16(2 << power);
    sub.u16(power);
    sub.u16(count * 2 - (2 << power));
    for run in &runs {
        sub.u16(run.1 as u16);
    }
    sub.u16(0);
    for run in &runs {
        sub.u16(run.0 as u16);
    }
    for run in &runs {
        // (Added to a letter's code, it gives its glyph.)
        sub.u16(if run.0 == 0xFFFF {
            1
        } else {
            run.2.wrapping_sub(run.0) as u16
        });
    }
    sub.zeros(2 * runs.len());
    let mut out = Bytes::default();
    out.u16(0);
    out.u16(2);
    // The same table by both of the names programs look for it under.
    for (platform, encoding) in [(0, 3), (3, 1)] {
        out.u16(platform);
        out.u16(encoding);
        out.u32(4 + 2 * 8);
    }
    out.0.extend(sub.0);
    out.0
}

fn names_table(names: &Names) -> Vec<u8> {
    let compact: String = names.family.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let texts = [
        (0, names.copyright.to_string()),
        (1, names.family.to_string()),
        (2, "Regular".to_string()),
        (3, format!("{}: Broidy single-line 1.0", names.family)),
        (4, names.family.to_string()),
        (5, "Version 1.000".to_string()),
        (6, format!("{compact}-Regular")),
        (10, names.description.to_string()),
        (13, names.license.to_string()),
        (14, names.license_url.to_string()),
    ];
    let texts: Vec<(u16, Vec<u8>)> = texts
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .map(|(id, text)| (id, text.encode_utf16().flat_map(u16::to_be_bytes).collect()))
        .collect();
    let mut out = Bytes::default();
    out.u16(0);
    out.u16(texts.len() as u16);
    out.u16(6 + 12 * texts.len() as u16);
    let mut offset = 0;
    for (id, text) in &texts {
        out.u16(3); // Windows,
        out.u16(1); // Unicode,
        out.u16(0x0409); // in English.
        out.u16(*id);
        out.u16(text.len() as u16);
        out.u16(offset);
        offset += text.len() as u16;
    }
    for (_, text) in texts {
        out.0.extend(text);
    }
    out.0
}

/// The font file. The same font always comes to the same bytes.
pub fn write(font: &SvgFont, names: &Names) -> Vec<u8> {
    // Glyph 0, for a letter the font hasn't got, is empty.
    let mut drawn = vec![glyph(&[])];
    let mut advances = vec![font.advance];
    for g in &font.glyphs {
        drawn.push(glyph(&g.strokes));
        advances.push(g.advance);
    }
    let count = drawn.len();
    let inked: Vec<&Drawn> = drawn.iter().filter(|d| d.contours > 0).collect();
    let over = |pick: fn(&Drawn) -> i32, most: bool| {
        let all = inked.iter().map(|d| pick(d));
        if most { all.max() } else { all.min() }.unwrap_or(0)
    };
    let (x_min, y_min) = (over(|d| d.min.0, false), over(|d| d.min.1, false));
    let (x_max, y_max) = (over(|d| d.max.0, true), over(|d| d.max.1, true));
    let widest = advances.iter().copied().max().unwrap_or(0);

    let mut glyf = Bytes::default();
    let mut loca = Bytes::default();
    for d in &drawn {
        loca.u32(glyf.0.len() as u32);
        glyf.0.extend(&d.data);
    }
    loca.u32(glyf.0.len() as u32);

    let mut hmtx = Bytes::default();
    for (d, &advance) in drawn.iter().zip(&advances) {
        hmtx.u16(advance as u16);
        hmtx.i16(if d.contours > 0 { d.min.0 } else { 0 });
    }

    let mut head = Bytes::default();
    head.u32(0x0001_0000);
    head.u32(0x0001_0000); // The font's own version: 1.0.
    head.u32(0); // (The sum of the whole file, set at the end.)
    head.u32(0x5F0F_3CF5);
    head.u16(0x0003);
    head.u16(font.units_per_em as u16);
    head.zeros(16); // (No dates: the same font is the same file.)
    for v in [x_min, y_min, x_max, y_max] {
        head.i16(v);
    }
    head.u16(0);
    head.u16(8);
    head.i16(2);
    head.i16(1); // Glyphs are found by long offsets.
    head.i16(0);

    let mut hhea = Bytes::default();
    hhea.u32(0x0001_0000);
    hhea.i16(font.ascent);
    hhea.i16(font.descent);
    hhea.i16(0);
    hhea.u16(widest as u16);
    hhea.i16(x_min);
    hhea.i16(
        drawn
            .iter()
            .zip(&advances)
            .filter(|(d, _)| d.contours > 0)
            .map(|(d, advance)| advance - d.max.0)
            .min()
            .unwrap_or(0),
    );
    hhea.i16(x_max);
    hhea.i16(1);
    hhea.zeros(2 + 2 + 8 + 2);
    hhea.u16(count as u16);

    let mut maxp = Bytes::default();
    maxp.u32(0x0001_0000);
    maxp.u16(count as u16);
    maxp.u16(drawn.iter().map(|d| d.points).max().unwrap_or(0) as u16);
    maxp.u16(drawn.iter().map(|d| d.contours).max().unwrap_or(0) as u16);
    maxp.zeros(4);
    maxp.u16(2);
    maxp.zeros(16);

    let letters: Vec<char> = font.glyphs.iter().map(|g| g.letter).collect();
    let mut os2 = Bytes::default();
    os2.u16(4);
    os2.i16(advances.iter().sum::<i32>() / count as i32);
    os2.u16(400);
    os2.u16(5);
    os2.u16(0); // May be embedded and changed: the licenses say so.
    os2.zeros(8 * 2); // (No smaller letters set above or below the line.)
    os2.i16(font.units_per_em / 20);
    os2.i16(font.x_height / 2);
    os2.i16(0);
    os2.zeros(10);
    os2.u32(1); // Basic Latin, at least.
    os2.zeros(12);
    os2.0.extend(b"    ");
    os2.u16(0x0040); // Regular.
    os2.u16(letters.first().map_or(0, |&c| c as u32) as u16);
    os2.u16(letters.last().map_or(0, |&c| c as u32) as u16);
    os2.i16(font.ascent);
    os2.i16(font.descent);
    os2.i16(0);
    os2.u16(font.ascent.max(y_max).max(0) as u16);
    os2.u16((-font.descent).max(-y_min).max(0) as u16);
    os2.u32(1);
    os2.u32(0);
    os2.i16(font.x_height);
    os2.i16(font.cap_height);
    os2.u16(0);
    os2.u16(if letters.contains(&' ') { 32 } else { 0 });
    os2.u16(0);

    let mut post = Bytes::default();
    post.u32(0x0003_0000); // (No names for the glyphs.)
    post.u32(0);
    post.i16(-font.units_per_em / 10);
    post.i16(font.units_per_em / 20);
    post.zeros(4 + 16);

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"OS/2", os2.0),
        (b"cmap", letters_table(&letters)),
        (b"glyf", glyf.0),
        (b"head", head.0),
        (b"hhea", hhea.0),
        (b"hmtx", hmtx.0),
        (b"loca", loca.0),
        (b"maxp", maxp.0),
        (b"name", names_table(names)),
        (b"post", post.0),
    ];
    tables.sort_by_key(|t| t.0);
    let n = tables.len() as u16;
    let mut file = Bytes::default();
    file.u32(0x0001_0000);
    file.u16(n);
    let power = 15 - n.leading_zeros() as u16;
    file.u16(16 << power);
    file.u16(power);
    file.u16(n * 16 - (16 << power));
    let mut offset = 12 + 16 * tables.len();
    let mut head_at = 0;
    for (tag, data) in &tables {
        file.0.extend(*tag);
        file.u32(sum(data));
        file.u32(offset as u32);
        file.u32(data.len() as u32);
        if *tag == b"head" {
            head_at = offset;
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        file.0.extend(data);
        file.pad();
    }
    let whole = 0xB1B0_AFBAu32.wrapping_sub(sum(&file.0));
    file.0[head_at + 8..head_at + 12].copy_from_slice(&whole.to_be_bytes());
    file.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svgfont::Step;

    fn line(to: At) -> Step {
        Step { bend: None, to }
    }

    #[test]
    fn a_stroke_is_outlined_out_and_back_over_the_same_points() {
        let straight = Stroke {
            start: (0, 0),
            steps: vec![line((0, 700))],
        };
        assert_eq!(outline(&straight), vec![((0, 0), true), ((0, 700), true)]);
        let bent = Stroke {
            start: (0, 0),
            steps: vec![
                Step {
                    bend: Some((50, 300)),
                    to: (0, 600),
                },
                line((200, 600)),
            ],
        };
        assert_eq!(
            outline(&bent),
            vec![
                ((0, 0), true),
                ((50, 300), false),
                ((0, 600), true),
                ((200, 600), true),
                ((0, 600), true),
                ((50, 300), false),
            ]
        );
        // The box round it: the curve bulges 25 past its ends.
        let (mut min, mut max) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        reach(&bent, &mut min, &mut max);
        assert_eq!((min, max), ((0, 0), (200, 600)));
        let bow = Stroke {
            start: (0, 0),
            steps: vec![Step {
                bend: Some((-100, 300)),
                to: (0, 600),
            }],
        };
        let (mut min, mut max) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        reach(&bow, &mut min, &mut max);
        assert_eq!((min, max), ((-50, 0), (0, 600)));
    }

    #[test]
    fn letters_are_found_in_runs() {
        let table = letters_table(&[' ', 'A', 'B', 'C', 'a']);
        // Four runs (space, A to C, a, and the one that ends the list).
        let sub = &table[20..];
        assert_eq!(u16::from_be_bytes([sub[0], sub[1]]), 4);
        assert_eq!(u16::from_be_bytes([sub[6], sub[7]]), 8);
        assert_eq!(usize::from(u16::from_be_bytes([sub[2], sub[3]])), sub.len());
        let word = |k: usize| u16::from_be_bytes([sub[14 + 2 * k], sub[15 + 2 * k]]);
        assert_eq!([word(0), word(1), word(2), word(3)], [32, 67, 97, 0xFFFF]);
        // (After the ends and a gap: the starts, then what's added.)
        assert_eq!([word(5), word(6), word(7)], [32, 65, 97]);
        assert_eq!(word(10).wrapping_add(65), 2);
        assert_eq!(word(11).wrapping_add(97), 5);
    }
}
