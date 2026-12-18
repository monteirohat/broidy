//! PDF files, as far as the engine needs them: pages of words in the
//! faces every reader has (Helvetica: nothing is kept in the file),
//! boxes, lines and stitches. Places are millimetres from the page's
//! top left corner. The same pages always come to the same bytes: the
//! file doesn't say when it was made.

use super::num;
use crate::geom::{Point, Rect};
use crate::model::Color;
use crate::plan::StitchPlan;
use std::fmt::Write as _;

/// Points (a PDF's own measure) to the millimetre.
const POINTS: f64 = 72.0 / 25.4;

/// The faces words are set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    Regular,
    Bold,
    Oblique,
}

/// A PDF being written, a page at a time.
pub(crate) struct Pdf {
    title: String,
    /// The paper, mm.
    paper: (f64, f64),
    /// What each page draws.
    pages: Vec<String>,
}

/// A letter as the faces have it (Windows' Latin): its byte, and how
/// wide Helvetica sets it, in thousandths of its size. None: the faces
/// haven't that letter.
fn letter(c: char) -> Option<(u8, u16)> {
    // (From the space to the tilde, as the face's own table has them.)
    const PLAIN: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556,
        556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667,
        556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556,
        556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722,
        500, 500, 500, 334, 260, 334, 584,
    ];
    // (From the no-break space to the y with two dots.)
    const MORE: [u16; 96] = [
        278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, 400, 584, 333, 333, 333, 556,
        537, 278, 333, 333, 365, 556, 834, 834, 834, 611, 667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667,
        278, 278, 278, 278, 722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611, 556, 556,
        556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278, 556, 556, 556, 556, 556, 556, 556, 584,
        611, 556, 556, 556, 556, 500, 556, 500,
    ];
    let code = u32::from(c);
    match code {
        0x20..=0x7E => Some((code as u8, PLAIN[(code - 0x20) as usize])),
        0xA0..=0xFF => Some((code as u8, MORE[(code - 0xA0) as usize])),
        _ => Some(match c {
            '€' => (0x80, 556),
            '‚' => (0x82, 222),
            'ƒ' => (0x83, 556),
            '„' => (0x84, 333),
            '…' => (0x85, 1000),
            '†' => (0x86, 556),
            '‡' => (0x87, 556),
            '‰' => (0x89, 1000),
            'Š' => (0x8A, 667),
            '‹' => (0x8B, 333),
            'Œ' => (0x8C, 1000),
            'Ž' => (0x8E, 611),
            '‘' => (0x91, 222),
            '’' => (0x92, 222),
            '“' => (0x93, 333),
            '”' => (0x94, 333),
            '•' => (0x95, 350),
            '–' => (0x96, 556),
            '—' => (0x97, 1000),
            '™' => (0x99, 1000),
            'š' => (0x9A, 500),
            '›' => (0x9B, 333),
            'œ' => (0x9C, 944),
            'ž' => (0x9E, 500),
            'Ÿ' => (0x9F, 667),
            _ => return None,
        }),
    }
}

/// A letter the faces haven't is a question mark.
const MISSING: (u8, u16) = (b'?', 556);

/// How wide words are, mm, set regular (or oblique) at a size in
/// points. (Bold is a little wider: it's set where that doesn't
/// matter.)
pub(crate) fn width(words: &str, size: f64) -> f64 {
    let thousandths: u32 = (words.chars()).map(|c| u32::from(letter(c).unwrap_or(MISSING).1)).sum();
    f64::from(thousandths) / 1000.0 * size / POINTS
}

/// Words cut short, with an ellipsis, to be no wider than so many mm at
/// a size.
pub(crate) fn fitted(words: &str, size: f64, wide: f64) -> String {
    if width(words, size) <= wide {
        return words.to_string();
    }
    let mut kept: Vec<char> = words.chars().collect();
    while !kept.is_empty() {
        kept.pop();
        let cut = format!("{}…", kept.iter().collect::<String>().trim_end());
        if width(&cut, size) <= wide {
            return cut;
        }
    }
    String::new()
}

/// Words as lines no wider than so many mm at a size: broken where
/// they break themselves, and between words. (A word longer than a
/// line has one to itself.)
pub(crate) fn wrapped(words: &str, size: f64, wide: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for said in words.lines() {
        let mut line = String::new();
        for word in said.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && width(&longer, size) > wide {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    lines
}

/// A color as a PDF says it: each part from 0 to 1.
fn parts(color: Color) -> String {
    let part = |of: u8| format!("{:.3}", f64::from(of) / 255.0);
    format!("{} {} {}", part(color.r), part(color.g), part(color.b))
}

/// A line's points as a page says them: moved to the first, drawn to
/// the rest.
fn traced(points: &[Point]) -> String {
    let mut said = String::new();
    for (i, point) in points.iter().enumerate() {
        let _ = write!(
            said,
            "{} {} {} ",
            num(point.x),
            num(point.y),
            if i == 0 { 'm' } else { 'l' }
        );
    }
    said
}

impl Pdf {
    /// A PDF of this title, on paper so wide and tall (mm), with its
    /// first page begun.
    pub(crate) fn new(title: &str, paper: (f64, f64)) -> Pdf {
        Pdf {
            title: title.to_string(),
            paper,
            pages: vec![String::new()],
        }
    }

    /// Begins another page: what's drawn from here on is on it.
    pub(crate) fn page(&mut self) {
        self.pages.push(String::new());
    }

    fn drawn(&mut self) -> &mut String {
        self.pages.last_mut().expect("a PDF has a page from the first")
    }

    /// Words from a point (their left end, on the line they stand on),
    /// at a size in points.
    pub(crate) fn words(&mut self, at: (f64, f64), face: Face, size: f64, ink: Color, words: &str) {
        if words.is_empty() {
            return;
        }
        let face = match face {
            Face::Regular => "F1",
            Face::Bold => "F2",
            Face::Oblique => "F3",
        };
        let mut said = String::new();
        for c in words.chars() {
            match letter(c).unwrap_or(MISSING).0 {
                byte @ (b'(' | b')' | b'\\') => {
                    said.push('\\');
                    said.push(char::from(byte));
                }
                byte @ 0x20..=0x7E => said.push(char::from(byte)),
                byte => {
                    let _ = write!(said, "\\{byte:03o}");
                }
            }
        }
        // (The page is measured downwards, and letters stand upwards.)
        let _ = writeln!(
            self.drawn(),
            "BT /{face} {} Tf {} rg 1 0 0 -1 {} {} Tm ({said}) Tj ET",
            num(size / POINTS),
            parts(ink),
            num(at.0),
            num(at.1),
        );
    }

    /// Words up to a point: their right end.
    pub(crate) fn words_to(&mut self, at: (f64, f64), face: Face, size: f64, ink: Color, words: &str) {
        self.words((at.0 - width(words, size), at.1), face, size, ink, words);
    }

    /// A box from its top left corner, so wide and tall: filled, and
    /// with a line round it of a color and a width.
    pub(crate) fn boxed(&mut self, at: (f64, f64), size: (f64, f64), fill: Option<Color>, edge: Option<(Color, f64)>) {
        let shape = format!("{} {} {} {} re", num(at.0), num(at.1), num(size.0), num(size.1));
        let mut said = String::new();
        if let Some(fill) = fill {
            let _ = write!(said, "{} rg ", parts(fill));
        }
        if let Some((ink, wide)) = edge {
            let _ = write!(said, "{} RG {} w ", parts(ink), num(wide));
        }
        let paint = match (fill.is_some(), edge.is_some()) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            (false, false) => return,
        };
        let _ = writeln!(self.drawn(), "{said}{shape} {paint}");
    }

    /// A line from one point to another, of a color and a width.
    pub(crate) fn line(&mut self, from: (f64, f64), to: (f64, f64), ink: Color, wide: f64) {
        let _ = writeln!(
            self.drawn(),
            "{} RG {} w {} {} m {} {} l S",
            parts(ink),
            num(wide),
            num(from.0),
            num(from.1),
            num(to.0),
            num(to.1),
        );
    }

    /// A line through many points, of a color and a width: closed, when
    /// it comes back to where it began, and in dashes of so long with so
    /// much between them (mm) when it's a dashed one.
    pub(crate) fn outline(
        &mut self,
        points: &[Point],
        closed: bool,
        ink: Color,
        wide: f64,
        dashes: Option<(f64, f64)>,
    ) {
        if points.len() < 2 {
            return;
        }
        let mut said = format!("q {} RG {} w 1 J 1 j ", parts(ink), num(wide));
        if let Some((dash, gap)) = dashes {
            let _ = write!(said, "[{} {}] 0 d ", num(dash), num(gap));
        }
        said.push_str(&traced(points));
        said.push_str(if closed { "s Q\n" } else { "S Q\n" });
        self.drawn().push_str(&said);
    }

    /// An area filled with a color: its rings, each closed, the ones
    /// inside another being holes in it.
    pub(crate) fn filled(&mut self, rings: &[Vec<Point>], fill: Color) {
        let mut said = format!("{} rg ", parts(fill));
        for ring in rings.iter().filter(|ring| ring.len() >= 3) {
            said.push_str(&traced(ring));
            said.push_str("h ");
        }
        said.push_str("f*\n");
        self.drawn().push_str(&said);
    }

    /// What's drawn from here on is moved by `by` and cut to `window`, a
    /// box on the page, till [`Pdf::unclipped`].
    pub(crate) fn clipped(&mut self, window: Rect, by: Point) {
        let _ = writeln!(
            self.drawn(),
            "q {} {} {} {} re W n 1 0 0 1 {} {} cm",
            num(window.min.x),
            num(window.min.y),
            num(window.width()),
            num(window.height()),
            num(by.x),
            num(by.y),
        );
    }

    /// What's drawn from here on is where it's said again, and uncut.
    pub(crate) fn unclipped(&mut self) {
        self.drawn().push_str("Q\n");
    }

    /// A plan's stitches, each thread in its color and as wide as it
    /// lies on the cloth ([`crate::plan::THREAD_WIDTH`]): the place
    /// `from` of the cloth is at `at` on the page, and a millimetre of
    /// cloth is `scale` of the page's.
    pub(crate) fn stitches(&mut self, plan: &StitchPlan, from: Point, at: (f64, f64), scale: f64) {
        self.stitches_within(plan, from, at, scale, None);
    }

    /// A plan's stitches ([`Pdf::stitches`]), those of each run alone
    /// that has some of it within a part of the cloth, where one is
    /// given.
    pub(crate) fn stitches_within(
        &mut self,
        plan: &StitchPlan,
        from: Point,
        at: (f64, f64),
        scale: f64,
        within: Option<Rect>,
    ) {
        let mut said = format!(
            "q {s} 0 0 {s} {} {} cm {} w 1 J 1 j\n",
            num(at.0 - from.x * scale),
            num(at.1 - from.y * scale),
            num(crate::plan::THREAD_WIDTH),
            s = format!("{scale:.4}"),
        );
        let shown = |points: &[Point]| within.is_none_or(|part| Rect::of(points).intersects(&part));
        for block in &plan.blocks {
            let runs: Vec<_> = (block.runs.iter())
                .filter(|run| run.points.len() >= 2 && shown(&run.points))
                .collect();
            if runs.is_empty() && within.is_some() {
                continue;
            }
            let _ = writeln!(said, "{} RG", parts(block.color));
            for run in runs {
                for (i, point) in run.points.iter().enumerate() {
                    let _ = write!(
                        said,
                        "{} {} {} ",
                        num(point.x),
                        num(point.y),
                        if i == 0 { 'm' } else { 'l' }
                    );
                }
                said.push_str("S\n");
            }
        }
        said.push_str("Q\n");
        self.drawn().push_str(&said);
    }

    /// The file.
    pub(crate) fn finish(self) -> Vec<u8> {
        let (wide, tall) = (self.paper.0 * POINTS, self.paper.1 * POINTS);
        // The things it's made of, in the order they're numbered from
        // one: what it is, its pages, the three faces, what it says of
        // itself, and then each page with what it draws after it.
        let page_at = |page: usize| 7 + 2 * page;
        let mut things: Vec<Vec<u8>> = Vec::new();
        things.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        let kids: Vec<String> = (0..self.pages.len())
            .map(|page| format!("{} 0 R", page_at(page)))
            .collect();
        things.push(
            format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                self.pages.len()
            )
            .into_bytes(),
        );
        for face in ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique"] {
            things.push(
                format!("<< /Type /Font /Subtype /Type1 /BaseFont /{face} /Encoding /WinAnsiEncoding >>").into_bytes(),
            );
        }
        // (Its title in letters of any kind: two bytes each.)
        let mut title = String::from("FEFF");
        for unit in self.title.encode_utf16() {
            let _ = write!(title, "{unit:04X}");
        }
        things.push(format!("<< /Title <{title}> /Producer (Broidy) >>").into_bytes());
        for (page, drawn) in self.pages.iter().enumerate() {
            things.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
                     /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {} 0 R >>",
                    num(wide),
                    num(tall),
                    page_at(page) + 1,
                )
                .into_bytes(),
            );
            // Millimetres, from the top left, downwards; and packed.
            let drawn = format!("{p:.5} 0 0 -{p:.5} 0 {} cm\n{drawn}", num(tall), p = POINTS);
            let packed = miniz_oxide::deflate::compress_to_vec_zlib(drawn.as_bytes(), 6);
            let mut stream = format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", packed.len()).into_bytes();
            stream.extend(&packed);
            stream.extend(b"\nendstream");
            things.push(stream);
        }

        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut places: Vec<usize> = Vec::with_capacity(things.len());
        for (i, thing) in things.iter().enumerate() {
            places.push(out.len());
            out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
            out.extend(thing);
            out.extend(b"\nendobj\n");
        }
        let listed = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", things.len() + 1).into_bytes());
        for place in places {
            out.extend(format!("{place:010} 00000 n \n").into_bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{listed}\n%%EOF\n",
                things.len() + 1
            )
            .into_bytes(),
        );
        out
    }
}

/// What each page of a file draws, unpacked: for the tests to read.
#[cfg(test)]
pub(crate) fn drawn(file: &[u8]) -> Vec<String> {
    let mut pages = Vec::new();
    let mut from = 0;
    while let Some(found) = file[from..].windows(8).position(|bytes| bytes == b"/Length ") {
        let said = from + found + 8;
        let digits = file[said..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let length: usize = std::str::from_utf8(&file[said..said + digits])
            .unwrap()
            .parse()
            .unwrap();
        let at = said + file[said..].windows(7).position(|bytes| bytes == b"stream\n").unwrap() + 7;
        let unpacked = miniz_oxide::inflate::decompress_to_vec_zlib(&file[at..at + length]).unwrap();
        pages.push(String::from_utf8(unpacked).unwrap());
        from = at + length;
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;

    #[test]
    fn words_are_measured_cut_and_broken() {
        // Ten figures at 10 points: 5.56 points each.
        assert!((width("0123456789", 10.0) - 55.6 / POINTS).abs() < 1e-9);
        assert!(width("Maçã", 11.0) > width("Mac", 11.0));
        // (A letter the faces haven't is as wide as a question mark.)
        assert_eq!(width("日", 10.0), width("?", 10.0));
        assert_eq!(fitted("Rose", 11.0, 50.0), "Rose");
        let cut = fitted("Madeira Polyneon 1839 Christmas Red", 11.0, 40.0);
        assert!(cut.ends_with('…') && width(&cut, 11.0) <= 40.0, "{cut}");
        assert_eq!(
            wrapped("On the left chest,\nfour of them in a row", 11.0, 32.0),
            ["On the left chest,", "four of them in a", "row"]
        );
    }

    #[test]
    fn a_file_is_its_pages_and_says_where_everything_is() {
        let mut pdf = Pdf::new("Maçã (1)", (210.0, 297.0));
        pdf.words((14.0, 20.0), Face::Bold, 18.0, Color::rgb(17, 17, 17), "Maçã (1)");
        pdf.boxed((14.0, 30.0), (9.0, 5.0), Some(Color::rgb(200, 16, 46)), None);
        pdf.page();
        pdf.line((14.0, 20.0), (196.0, 20.0), Color::rgb(204, 204, 204), 0.2);
        let file = pdf.finish();
        assert!(file.starts_with(b"%PDF-1.4\n") && file.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&file);
        assert!(text.contains("/Type /Pages /Kids [7 0 R 9 0 R] /Count 2"));
        assert!(text.contains("/MediaBox [0 0 595.28 841.89]"));
        assert!(text.contains("/Title <FEFF004D006100E700E30020002800310029>"));
        // Each thing is where the list at the end says it is.
        let listed: usize = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(file[listed..].starts_with(b"xref\n0 11\n"));
        let places: Vec<usize> = String::from_utf8_lossy(&file[listed..])
            .lines()
            .skip(3)
            .take(10)
            .map(|line| line[..10].parse().unwrap())
            .collect();
        for (i, place) in places.iter().enumerate() {
            assert!(
                file[*place..].starts_with(format!("{} 0 obj\n", i + 1).as_bytes()),
                "{i}"
            );
        }
        // What a page draws is packed, and reads back.
        let pages = drawn(&file);
        assert_eq!(pages.len(), 2);
        let drawn = &pages[0];
        assert!(drawn.starts_with("2.83465 0 0 -2.83465 0 841.89 cm\n"), "{drawn}");
        assert!(
            drawn.contains("BT /F2 6.35 Tf 0.067 0.067 0.067 rg 1 0 0 -1 14 20 Tm (Ma\\347\\343 \\(1\\)) Tj ET"),
            "{drawn}"
        );
        assert!(drawn.contains("0.784 0.063 0.180 rg 14 30 9 5 re f"), "{drawn}");
        // A line of many points, dashed and closed, and an area with a
        // hole in it.
        let mut pdf = Pdf::new("t", (210.0, 297.0));
        let square = |from: f64, to: f64| vec![pt(from, from), pt(to, from), pt(to, to), pt(from, to)];
        pdf.outline(&square(10.0, 20.0), true, Color::rgb(0, 0, 0), 0.25, Some((2.0, 1.5)));
        pdf.outline(&square(10.0, 20.0)[..2], false, Color::rgb(0, 0, 0), 0.25, None);
        pdf.filled(&[square(30.0, 50.0), square(35.0, 45.0)], Color::rgb(204, 204, 204));
        let drawn = &super::drawn(&pdf.finish())[0];
        assert!(
            drawn.contains("q 0.000 0.000 0.000 RG 0.25 w 1 J 1 j [2 1.5] 0 d 10 10 m 20 10 l 20 20 l 10 20 l s Q"),
            "{drawn}"
        );
        assert!(
            drawn.contains("q 0.000 0.000 0.000 RG 0.25 w 1 J 1 j 10 10 m 20 10 l S Q"),
            "{drawn}"
        );
        assert!(
            drawn.contains(
                "0.800 0.800 0.800 rg 30 30 m 50 30 l 50 50 l 30 50 l h 35 35 m 45 35 l 45 45 l 35 45 l h f*"
            ),
            "{drawn}"
        );
        // The same pages, the same bytes.
        let again = || {
            let mut pdf = Pdf::new("t", (210.0, 297.0));
            pdf.words((14.0, 20.0), Face::Regular, 11.0, Color::rgb(0, 0, 0), "t");
            pdf.finish()
        };
        assert_eq!(again(), again());
    }
}
