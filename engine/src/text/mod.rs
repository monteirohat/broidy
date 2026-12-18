//! Text: the font files an app has handed over, and words set in them
//! as outlines to sew.
//!
//! The engine never looks for fonts on the computer it runs on: the same
//! design comes to the same stitches wherever it's planned. A lettering
//! object keeps its outline in the design, so a design opens and sews
//! without its font; the font is needed only to set the words again.

pub mod names;

use crate::geom::polyline::{self, Measured};
use crate::geom::{Area, FillRule, Fit, Path, Point, Rect, Subpath, Transform};
use crate::model::{
    Align, Baseline, Color, Design, FillStitch, LetterJoin, Lettering, Object, ObjectId, RunStitch, Stitch,
};
use std::sync::Arc;
use usvg::fontdb;
use usvg::tiny_skia_path::PathSegment;

/// Font files (TrueType and OpenType, collections too), by family name.
#[derive(Clone, Debug, Default)]
pub struct Fonts {
    faces: Arc<fontdb::Database>,
}

impl Fonts {
    /// No fonts yet.
    pub fn new() -> Fonts {
        Fonts::default()
    }

    /// Adds a font file's faces, and gives the names of the families that
    /// are new with it. None, for a file that isn't a font.
    pub fn add(&mut self, file: Vec<u8>) -> Vec<String> {
        let before = self.families();
        Arc::make_mut(&mut self.faces).load_font_data(file);
        self.families().into_iter().filter(|f| !before.contains(f)).collect()
    }

    /// Adds the fonts the computer or tablet has, and gives the names of
    /// the families that are new with them. Their files are read as
    /// they're used.
    #[cfg(feature = "system-fonts")]
    pub fn add_system(&mut self) -> Vec<String> {
        let before = self.families();
        Arc::make_mut(&mut self.faces).load_system_fonts();
        self.families().into_iter().filter(|f| !before.contains(f)).collect()
    }

    /// Adds the font files of a folder, and of the folders in it, and
    /// gives the names of the families that are new with them.
    #[cfg(feature = "system-fonts")]
    pub fn add_folder(&mut self, folder: impl AsRef<std::path::Path>) -> Vec<String> {
        let before = self.families();
        Arc::make_mut(&mut self.faces).load_fonts_dir(folder);
        self.families().into_iter().filter(|f| !before.contains(f)).collect()
    }

    /// The family to set words in where none was chosen: the first of
    /// `liked` there is, or else the first there is at all. None, with
    /// no fonts.
    pub fn first_of(&self, liked: &[&str]) -> Option<String> {
        liked
            .iter()
            .find(|family| self.has(family))
            .map(|family| family.to_string())
            .or_else(|| self.families().into_iter().next())
    }

    /// The families there are faces of, by name, in alphabetical order.
    pub fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .faces
            .faces()
            .filter_map(|f| f.families.first().map(|n| n.0.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn has(&self, family: &str) -> bool {
        self.faces.faces().any(|f| f.families.iter().any(|n| n.0 == family))
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub(crate) fn database(&self) -> Arc<fontdb::Database> {
        self.faces.clone()
    }

    /// Whether a face can be varied along `axis` (a variable font's
    /// weight is its `wght`): read from the font file's own table of
    /// what varies.
    fn varies(&self, face: fontdb::ID, axis: &[u8; 4]) -> bool {
        fn short(data: &[u8], at: usize) -> Option<usize> {
            Some(usize::from(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?)))
        }
        fn long(data: &[u8], at: usize) -> Option<usize> {
            usize::try_from(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?)).ok()
        }
        fn find(data: &[u8], index: u32, axis: &[u8; 4]) -> Option<bool> {
            // A collection starts with where each of its fonts is.
            let font = if data.get(..4)? == b"ttcf" {
                long(data, 12 + 4 * usize::try_from(index).ok()?)?
            } else {
                0
            };
            let tables = (0..short(data, font + 4)?).map(|i| font + 12 + 16 * i);
            let mut table = None;
            for record in tables {
                if data.get(record..record + 4)? == b"fvar" {
                    table = Some(long(data, record + 8)?);
                }
            }
            let Some(table) = table else { return Some(false) };
            let (first, count, size) = (
                table + short(data, table + 4)?,
                short(data, table + 8)?,
                short(data, table + 10)?,
            );
            for i in 0..count {
                let at = first + i * size;
                if data.get(at..at + 4)? == axis {
                    return Some(true);
                }
            }
            Some(false)
        }
        self.faces
            .with_face_data(face, |data, index| find(data, index, axis))
            .flatten()
            .unwrap_or(false)
    }

    /// The face lettering in `family` is set in, `own` saying whether
    /// it's bold and italic of the family's own: as the text layout
    /// asks for it.
    fn face(&self, family: &str, own: (bool, bool)) -> Option<fontdb::ID> {
        self.faces.query(&fontdb::Query {
            families: &[fontdb::Family::Name(family), fontdb::Family::Serif],
            weight: if own.0 {
                fontdb::Weight::BOLD
            } else {
                fontdb::Weight::NORMAL
            },
            stretch: fontdb::Stretch::Normal,
            style: if own.1 {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        })
    }

    /// Whether a family has bold of its own, and italic of its own, for
    /// lettering that's to be `bold` and `italic`: in a face drawn so,
    /// or one that can be varied to it. What it hasn't got is made from
    /// what it has.
    fn own(&self, family: &str, bold: bool, italic: bool) -> (bool, bool) {
        let has = |bold: bool, italic: bool| {
            self.faces
                .faces()
                .filter(|f| f.families.iter().any(|n| n.0 == family))
                .any(|f| {
                    let heavy = f.weight.0 >= 600;
                    let slanted = f.style != fontdb::Style::Normal;
                    (heavy == bold || (bold && self.varies(f.id, b"wght")))
                        && (slanted == italic || (italic && self.varies(f.id, b"ital")))
                })
        };
        // (Both if there's a face of both; else an italic made bolder
        // sooner than a bold slanted.)
        [(bold, italic), (false, italic), (bold, false)]
            .into_iter()
            .find(|&(b, i)| has(b, i))
            .unwrap_or((false, false))
    }
}

/// The fonts a design's lettering is set in that aren't among `fonts`,
/// by family, each once, in the order the design sews them. Such
/// lettering sews as it is (it keeps its outline), and can't be set
/// again (its words, its size, its spacing) until it's given a font
/// there is. (Lettering made a shape isn't counted: it's a shape.)
pub fn missing(design: &crate::model::Design, fonts: &Fonts) -> Vec<String> {
    let mut missing: Vec<String> = Vec::new();
    for lettering in design.objects.iter().filter_map(|object| object.lettering.as_ref()) {
        if !fonts.has(&lettering.font) && !missing.contains(&lettering.font) {
            missing.push(lettering.font.clone());
        }
    }
    missing
}

/// Why words couldn't be set.
#[derive(Clone, Debug, PartialEq)]
pub enum TextError {
    /// The font isn't one of those given: its family's name.
    NoFont(String),
    /// Nothing to sew: no words, or none the font has letters for.
    Blank,
    /// A size that's no size.
    Size,
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TextError::NoFont(family) => write!(f, "the font {family} isn't here"),
            TextError::Blank => write!(f, "there are no letters to sew"),
            TextError::Size => write!(f, "lettering is 1 to 500 mm in size"),
        }
    }
}

impl std::error::Error for TextError {}

/// The outline of a shape the SVG reader has resolved, through `scale`
/// on top of its own place in the drawing.
pub(crate) fn outline_of(path: &usvg::Path, scale: f64) -> (Path, Transform) {
    let t = path.abs_transform();
    let placed = Transform::scale(scale, scale).then_first(Transform {
        a: f64::from(t.sx),
        b: f64::from(t.ky),
        c: f64::from(t.kx),
        d: f64::from(t.sy),
        e: f64::from(t.tx),
        f: f64::from(t.ty),
    });
    let at = |p: usvg::tiny_skia_path::Point| placed.apply(Point::new(f64::from(p.x), f64::from(p.y)));
    let mut outline = Path::new();
    for segment in path.data().segments() {
        match segment {
            PathSegment::MoveTo(p) => outline.move_to(at(p)),
            PathSegment::LineTo(p) => outline.line_to(at(p)),
            PathSegment::QuadTo(c, p) => outline.quad_to(at(c), at(p)),
            PathSegment::CubicTo(c1, c2, p) => outline.cubic_to(at(c1), at(c2), at(p)),
            PathSegment::Close => outline.close(),
        };
    }
    (outline, placed)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A font's family, quoted as an SVG's font-family is. The reader takes
/// what's between the quotes as it is, with no way to escape one: a name
/// with an apostrophe is put in double quotes. (One with both, of which
/// there's none known, loses its apostrophes.)
fn family(name: &str) -> String {
    match (name.contains('\''), name.contains('"')) {
        (true, false) => format!("\"{name}\""),
        (true, true) => format!("'{}'", name.replace('\'', "")),
        _ => format!("'{name}'"),
    }
}

/// A family with no italic is slanted this much: sideways, for each
/// unit of height.
const SLANT: f64 = 0.2;
/// A family with no bold is made this much thicker all round, in sizes.
const BOLDER: f64 = 0.02;
/// Curves are followed this closely, mm, where they're measured.
const FINE: f64 = 0.02;
/// Letters are stretched to no less than this many times what they
/// were, and no more than its inverse.
const STRETCH: f64 = 0.1;

/// A line of a lettering as the font sets it, level and at the origin.
#[derive(Clone, Debug, Default)]
struct Line {
    /// The outlines of its letters, kerned and spaced.
    outline: Path,
    /// Where a caret stands before each of its characters, and after
    /// the last: how far along the line.
    stops: Vec<f64>,
    /// How far above the line its head is and how far below its foot,
    /// as the font says of its letters (not as these ones happen to
    /// reach): y, down the page, so the head's is below zero.
    tall: Option<(f64, f64)>,
    /// What of it the font had no letter for.
    lacking: Vec<StandIn>,
}

/// Words a font has no letters for, and the font that stood in for it
/// there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandIn {
    /// The letter, or the letters that are set as one.
    pub text: String,
    /// The family they're set in instead. None: no font there is has
    /// them, and they're not sewn.
    pub font: Option<String>,
}

/// Where a caret stands before each character of `line` and after its
/// last, given its glyphs as they stand from the left (where each
/// starts, and the characters it's of) and where the line starts and
/// ends. A glyph of several characters has them evenly across it. A
/// line that reads from the right has its first stop at its right; one
/// that reads both ways has its stops evenly along it.
fn stops(line: &str, glyphs: &[(f64, String)], from: f64, to: f64) -> Vec<f64> {
    // The glyphs in the order they're read, where that's `order`: each
    // one's place and how many characters it is.
    let read = |order: &mut dyn Iterator<Item = &(f64, String)>| {
        let mut rest = line;
        let mut found: Vec<(f64, usize)> = Vec::new();
        for (x, text) in order {
            // (A glyph of characters already read is an accent on the
            // one before it.)
            if let Some(after) = rest.strip_prefix(text.as_str()).filter(|_| !text.is_empty()) {
                found.push((*x, text.chars().count()));
                rest = after;
            }
        }
        rest.is_empty().then_some(found)
    };
    let mut stops = Vec::new();
    if let Some(found) = read(&mut glyphs.iter()) {
        for (k, &(x, count)) in found.iter().enumerate() {
            let next = found.get(k + 1).map_or(to, |g| g.0);
            stops.extend((0..count).map(|i| x + (next - x) * i as f64 / count as f64));
        }
        stops.push(to);
    } else if let Some(found) = read(&mut glyphs.iter().rev()) {
        for (k, &(x, count)) in found.iter().enumerate() {
            let before = if k == 0 { to } else { found[k - 1].0 };
            stops.extend((0..count).map(|i| before + (x - before) * i as f64 / count as f64));
        }
        stops.push(from);
    } else {
        let count = line.chars().count();
        stops.extend((0..=count).map(|i| from + (to - from) * i as f64 / count.max(1) as f64));
    }
    stops
}

/// Each line of a lettering as the font sets it. Letters that no font
/// has aren't set: the line is as it would be without them, and a
/// caret before one stands where it would before the next.
fn lines(lettering: &Lettering, fonts: &Fonts, own: (bool, bool), spacing: f64, wide: f64) -> Vec<Line> {
    let said: Vec<&str> = lettering.text.split('\n').collect();
    // Room before single characters.
    let mut rooms: Vec<Vec<f64>> = Vec::new();
    let mut first = 0;
    for line in &said {
        let letters = line.chars().count();
        let mut room = vec![0.0; letters];
        for kern in &lettering.kerning {
            if (first..first + letters).contains(&kern.at) && kern.by.is_finite() {
                room[kern.at - first] += kern.by / wide;
            }
        }
        rooms.push(room);
        first += letters + 1;
    }
    let mut lines = lay(lettering, fonts, own, spacing, &said, &rooms, false);
    let gone: Vec<char> = (lines.iter().flat_map(|line| &line.lacking))
        .filter(|lacking| lacking.font.is_none())
        .flat_map(|lacking| lacking.text.chars())
        .collect();
    if gone.is_empty() {
        return lines;
    }
    // Again without them: room before one that's gone is before the
    // next that isn't.
    let mut kept: Vec<String> = Vec::new();
    let mut kept_rooms: Vec<Vec<f64>> = Vec::new();
    for (line, room) in said.iter().zip(&rooms) {
        let (mut text, mut rooms, mut carried) = (String::new(), Vec::new(), 0.0);
        for (c, room) in line.chars().zip(room) {
            carried += room;
            if !gone.contains(&c) {
                text.push(c);
                rooms.push(std::mem::take(&mut carried));
            }
        }
        kept.push(text);
        kept_rooms.push(rooms);
    }
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    let again = lay(lettering, fonts, own, spacing, &kept, &kept_rooms, false);
    for ((line, again), said) in lines.iter_mut().zip(again).zip(&said) {
        let mut at = 0;
        let mut stops: Vec<f64> = Vec::with_capacity(line.stops.len());
        for c in said.chars() {
            stops.push(again.stops.get(at).copied().unwrap_or(0.0));
            at += usize::from(!gone.contains(&c));
        }
        stops.push(again.stops.get(at).copied().unwrap_or(0.0));
        line.stops = stops;
        line.outline = again.outline;
        line.tall = again.tall.or(line.tall);
    }
    lines
}

/// Lays out lines of words, `said`, with `rooms` before their
/// characters. `alone`, in the lettering's font with no other standing
/// in for what it hasn't got: that's left out, as no font's having it
/// would be.
fn lay(
    lettering: &Lettering,
    fonts: &Fonts,
    own: (bool, bool),
    spacing: f64,
    said: &[&str],
    rooms: &[Vec<f64>],
    alone: bool,
) -> Vec<Line> {
    // Laid out by the SVG reader, a unit to the millimetre. (The hairline
    // round the letters is for a single-line font's upright strokes: the
    // reader drops words that have no width, as an "I" alone would be.)
    let anchor = match lettering.align {
        Align::Start => "start",
        Align::Middle => "middle",
        Align::End => "end",
    };
    let mut texts = String::new();
    let count = said.len();
    for (k, (line, room)) in said.iter().zip(rooms).enumerate() {
        // As far as the last character with room before it.
        let mut room = room.clone();
        while room.last() == Some(&0.0) {
            room.pop();
        }
        let room = match room.is_empty() {
            true => String::new(),
            false => format!(
                r#" dx="{}""#,
                room.iter().map(f64::to_string).collect::<Vec<_>>().join(" ")
            ),
        };
        texts += &format!(r#"<text id="l{k}" x="0" y="0"{room}>{}</text>"#, escaped(line));
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000"><g xml:space="preserve" font-family="{}" font-size="{}" font-weight="{}" font-style="{}" letter-spacing="{spacing}" text-anchor="{anchor}" stroke="black" stroke-width="0.01">{texts}</g></svg>"#,
        escaped(&family(&lettering.font)),
        lettering.size,
        if own.0 { "bold" } else { "normal" },
        if own.1 { "italic" } else { "normal" },
    );
    // (Another of the fonts stands in for letters this one hasn't got,
    // where one has them: see `Line::lacking`.)
    let mut reading = usvg::Options {
        fontdb: fonts.database(),
        font_family: lettering.font.clone(),
        ..usvg::Options::default()
    };
    if alone {
        reading.font_resolver.select_fallback = Box::new(|_, _, _| None);
    }
    let mut lines = vec![Line::default(); count];
    for (line, said) in lines.iter_mut().zip(said) {
        // (Until it's laid out: an empty line isn't.)
        line.stops = vec![0.0; said.chars().count() + 1];
    }
    let Ok(tree) = usvg::Tree::from_str(&svg, &reading) else {
        return lines;
    };
    let faces = fonts.database();
    let mut laid = |k: usize, text: &usvg::Text| {
        let (Some(line), Some(said)) = (lines.get_mut(k), said.get(k)) else {
            return;
        };
        let mut glyphs: Vec<(f64, String)> = Vec::new();
        for glyph in text.layouted().iter().flat_map(|span| &span.positioned_glyphs) {
            glyphs.push((f64::from(glyph.transform().tx), glyph.text.clone()));
            let family = faces.face(glyph.font).and_then(|face| face.families.first());
            let lacking = match family {
                _ if glyph.id.0 == 0 => Some(None),
                Some((family, _)) if *family != lettering.font => Some(Some(family.clone())),
                _ => None,
            };
            if let Some(font) = lacking.filter(|_| !glyph.text.trim().is_empty()) {
                let stand_in = StandIn {
                    text: glyph.text.clone(),
                    font,
                };
                if !line.lacking.contains(&stand_in) {
                    line.lacking.push(stand_in);
                }
            }
        }
        let bounds = text.bounding_box();
        let (from, to) = (f64::from(bounds.x()), f64::from(bounds.right()));
        line.stops = stops(said, &glyphs, from, to);
        line.tall = Some((f64::from(bounds.y()), f64::from(bounds.bottom())));
    };
    fn gather(
        group: &usvg::Group,
        line: Option<usize>,
        outlines: &mut Vec<(usize, Path)>,
        laid: &mut dyn FnMut(usize, &usvg::Text),
    ) {
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => gather(inner, line, outlines, laid),
                usvg::Node::Text(text) => {
                    let line = text.id().strip_prefix('l').and_then(|k| k.parse().ok());
                    if let Some(k) = line {
                        laid(k, text);
                    }
                    gather(text.flattened(), line, outlines, laid)
                }
                usvg::Node::Path(path) => {
                    if let Some(k) = line {
                        outlines.push((k, outline_of(path, 1.0).0));
                    }
                }
                usvg::Node::Image(_) => {}
            }
        }
    }
    let mut outlines: Vec<(usize, Path)> = Vec::new();
    gather(tree.root(), None, &mut outlines, &mut laid);
    for (k, outline) in outlines {
        if let Some(line) = lines.get_mut(k) {
            line.outline.subpaths.extend(outline.subpaths);
        }
    }
    for line in &mut lines {
        line.outline.subpaths.retain(|s| s.closed && !s.segments.is_empty());
    }
    lines
}

/// One letter of a line (or one piece of a letter that's in pieces side
/// by side): which of the line's outlines are its own, and from where
/// to where along the line it reaches.
struct Letter {
    outlines: Vec<usize>,
    from: f64,
    to: f64,
}

impl Letter {
    fn middle(&self) -> f64 {
        (self.from + self.to) / 2.0
    }

    fn width(&self) -> f64 {
        self.to - self.from
    }
}

/// The letters of a level line, from its left to its right. Outlines
/// that are mostly over or under one another are one letter's: a ring
/// and its hole, an i and its dot.
fn line_letters(line: &Path) -> Vec<Letter> {
    let spans: Vec<(f64, f64)> = line
        .subpaths
        .iter()
        .map(|s| {
            let b = Rect::of(&s.flatten(FINE));
            (b.min.x, b.max.x)
        })
        .collect();
    // Which letter each outline is of: by the first outline of it.
    let mut of: Vec<usize> = (0..spans.len()).collect();
    for i in 0..spans.len() {
        for j in 0..i {
            let (a, b) = (spans[i], spans[j]);
            let shared = a.1.min(b.1) - a.0.max(b.0);
            if shared >= 0.0 && shared >= 0.5 * (a.1 - a.0).min(b.1 - b.0) && of[i] != of[j] {
                let (gone, kept) = (of[i].max(of[j]), of[i].min(of[j]));
                of.iter_mut().filter(|o| **o == gone).for_each(|o| *o = kept);
            }
        }
    }
    let mut letters: Vec<Letter> = Vec::new();
    let mut place = vec![usize::MAX; spans.len()];
    for (i, &first) in of.iter().enumerate() {
        if place[first] == usize::MAX {
            place[first] = letters.len();
            letters.push(Letter {
                outlines: Vec::new(),
                from: f64::INFINITY,
                to: f64::NEG_INFINITY,
            });
        }
        let letter = &mut letters[place[first]];
        letter.outlines.push(i);
        letter.from = letter.from.min(spans[i].0);
        letter.to = letter.to.max(spans[i].1);
    }
    letters.sort_by(|a, b| a.middle().total_cmp(&b.middle()));
    letters
}

/// A line that lettering is set along: where a letter stands on it, and
/// which way it faces there.
struct Along {
    points: Vec<Point>,
    closed: bool,
    /// Where on it a line of lettering starts and, for one spread out,
    /// where it ends: lengths along the line.
    start: f64,
    end: Option<f64>,
}

impl Along {
    /// The first line of `line`, to be set from `start` (to `end`) of
    /// its length; none for a line of no length.
    fn new(line: &Path, start: f64, end: Option<f64>, flip: bool) -> Option<Along> {
        let part = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let first = line.subpaths.iter().find(|s| !s.segments.is_empty())?;
        let closed = first.closed;
        let mut points = first.flatten(FINE);
        if closed && points.first() != points.last() {
            points.push(points[0]);
        }
        let length = Measured::new(&points).length();
        if length <= 1e-6 {
            return None;
        }
        let (mut from, mut to) = (part(start) * length, end.map(|e| part(e) * length));
        if let Some(to) = &mut to {
            if closed && *to <= from {
                *to += length;
            } else if !closed && *to < from {
                std::mem::swap(&mut from, to);
            }
        }
        // The other way along it, the same places are as far from its
        // other end.
        if flip {
            points.reverse();
            (from, to) = match to {
                Some(to) => (length - to, Some(length - from)),
                None => (length - from, None),
            };
        }
        Some(Along {
            points,
            closed,
            start: from,
            end: to,
        })
    }

    /// How far to the side lines of lettering are set beneath it a
    /// place is from the line (the other side: less than nothing); an
    /// open line going straight on past its ends.
    fn beneath(&self, at: Point) -> f64 {
        let last = self.points.len().saturating_sub(2);
        let mut nearest = (f64::INFINITY, 0.0);
        for (k, two) in self.points.windows(2).enumerate() {
            let (from, way) = (two[0], two[1] - two[0]);
            let long = way.x.hypot(way.y);
            if long <= 1e-9 {
                continue;
            }
            let way = Point::new(way.x / long, way.y / long);
            let (off, mut on) = (at - from, 0.0);
            on += off.x * way.x + off.y * way.y;
            // (Past an end of an open line, on along that stretch.)
            let on = on.clamp(
                if k == 0 && !self.closed { f64::NEG_INFINITY } else { 0.0 },
                if k == last && !self.closed { f64::INFINITY } else { long },
            );
            let foot = from + way * on;
            let far = at.distance(foot);
            if far < nearest.0 {
                nearest = (far, (at.x - foot.x) * -way.y + (at.y - foot.y) * way.x);
            }
        }
        nearest.1
    }

    /// The place `d` along the line: round again on a closed line,
    /// straight on past the ends of an open one.
    fn at(&self, d: f64) -> Point {
        let line = Measured::new(&self.points);
        let length = line.length();
        if self.closed {
            line.at(d.rem_euclid(length))
        } else if d < 0.0 {
            self.points[0] + line.tangent(0.0) * d
        } else if d > length {
            line.at(length) + line.tangent(length) * (d - length)
        } else {
            line.at(d)
        }
    }

    /// Where a letter `width` wide stands when its middle is `d` along
    /// the line, and the way it faces: along the line from under one
    /// side of it to under the other.
    fn stand(&self, d: f64, width: f64) -> (Point, Point) {
        let half = (width / 2.0).max(0.25);
        let facing = (self.at(d + half) - self.at(d - half)).normalized();
        let facing = if facing == Point::ZERO {
            Measured::new(&self.points).tangent(d)
        } else {
            facing
        };
        (self.at(d), facing)
    }
}

/// What words typed along something that was drawn stand on, from a
/// place clicked on it: the line of `path` nearest `at`, from where it's
/// nearest. Round a closed line the letters stand outside it. With how
/// far from `at` the line is. None, of a path with no line of any
/// length.
pub fn baseline_at(path: &Path, at: Point) -> Option<(Baseline, f64)> {
    // (The nearest line: which, how far along it, how far off, and
    // whether it's a ring that goes round against the clock.)
    let mut best: Option<(usize, f64, f64, bool)> = None;
    for (i, line) in path.subpaths.iter().enumerate() {
        if line.segments.is_empty() {
            continue;
        }
        let mut points = line.flatten(FINE);
        if line.closed && points.first() != points.last() {
            points.push(points[0]);
        }
        let length = polyline::length(&points);
        let Some(near) = polyline::nearest(&points, at).filter(|_| length > 1e-6) else {
            continue;
        };
        if best.is_none_or(|(_, _, far, _)| near.distance < far) {
            let against = line.closed && polyline::signed_area(&points) < 0.0;
            best = Some((i, near.along / length, near.distance, against));
        }
    }
    let (i, start, far, flip) = best?;
    let line = Path {
        subpaths: vec![path.subpaths[i].clone()],
    };
    // (All the way round a ring is where it starts.)
    let start = if path.subpaths[i].closed && start >= 1.0 {
        0.0
    } else {
        start
    };
    Some((
        Baseline::Along {
            line,
            start,
            end: None,
            flip,
        },
        far,
    ))
}

/// A place on the line lettering is set along, where the lettering's
/// placement puts it on the cloth: for the marks that show where along
/// the line the lettering has its room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: Point,
    /// The way the words read along the line there: 1 long.
    pub reads: Point,
    /// The way the letters stand up from it: 1 long.
    pub up: Point,
}

/// The line lettering is set along, as its points: closed, where it
/// goes back to its start. None, where it's set along none of any
/// length.
fn line_along(lettering: &Lettering) -> Option<(Vec<Point>, f64)> {
    let Baseline::Along { line, .. } = &lettering.baseline else {
        return None;
    };
    let first = line.subpaths.iter().find(|s| !s.segments.is_empty())?;
    let mut points = first.flatten(FINE);
    if first.closed && points.first() != points.last() {
        points.push(points[0]);
    }
    let length = polyline::length(&points);
    (length > 1e-6).then_some((points, length))
}

/// Where a part of the way along the line a lettering is set on is, on
/// the cloth: `part` from 0 at the line's start to 1 at its end, as it
/// was drawn (whichever side of it the letters are on). None, of
/// lettering that isn't along a line.
pub fn stand_along(lettering: &Lettering, part: f64) -> Option<Stand> {
    let Baseline::Along { line, flip, .. } = &lettering.baseline else {
        return None;
    };
    let along = Along::new(line, part, None, *flip)?;
    let (at, facing) = along.stand(along.start, 0.5);
    let placed = lettering.placement;
    let way = |v: Point| placed.apply_vector(v).normalized();
    Some(Stand {
        at: placed.apply(at),
        reads: way(facing),
        up: way(Point::new(facing.y, -facing.x)),
    })
}

/// How far along the line a lettering is set on the place nearest `at`,
/// a place on the cloth, is: from 0 at the line's start to 1 at its
/// end, as it was drawn. With how far from the line `at` is on the
/// letters' side, mm: less than nothing, on its other side. None, of
/// lettering that isn't along a line.
pub fn part_along(lettering: &Lettering, at: Point) -> Option<(f64, f64)> {
    let (points, length) = line_along(lettering)?;
    let on = lettering.placement.inverse()?.apply(at);
    let near = polyline::nearest(&points, on)?;
    let part = (near.along / length).clamp(0.0, 1.0);
    let stand = stand_along(lettering, part)?;
    Some((part, (at - stand.at).dot(stand.up)))
}

/// A letter of a lettering, where it stands: for a caret between
/// letters, for picking one, and for what the thread does from one to
/// the next (see [`Lettering::link`]).
///
/// A letter here is what stands on the line as one thing: a letter
/// with its dot or its accent, or the whole of a word whose letters
/// run into each other. They're counted along each line as they stand
/// on it (from its left, whichever way its script reads), line after
/// line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetterBox {
    /// Which line it's on, from 0.
    pub line: usize,
    /// The box round it, as tall as its line: its corners at the foot
    /// of the line where the letter starts and where it ends, then at
    /// the head where it ends and where it starts.
    pub corners: [Point; 4],
    /// Which of the words' characters it is: from the first of them to
    /// just past the last, counted as a caret's place is (a line break
    /// is one). More than one, of letters that run into each other.
    pub chars: (usize, usize),
}

impl LetterBox {
    fn placed(self, t: Transform) -> LetterBox {
        LetterBox {
            corners: self.corners.map(|corner| t.apply(corner)),
            ..self
        }
    }

    /// What it says: its characters, of the lettering's `words`.
    pub fn said(&self, words: &str) -> String {
        let (from, to) = self.chars;
        words.chars().skip(from).take(to.saturating_sub(from)).collect()
    }

    /// Whether a point is in the box, or on its edge.
    pub fn holds(&self, p: Point) -> bool {
        let side = |a: Point, b: Point| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let sides = [0, 1, 2, 3].map(|k| side(self.corners[k], self.corners[(k + 1) % 4]));
        sides.iter().all(|side| *side >= -1e-9) || sides.iter().all(|side| *side <= 1e-9)
    }

    pub fn middle(&self) -> Point {
        (self.corners[0] + self.corners[1] + self.corners[2] + self.corners[3]) / 4.0
    }
}

/// Where a caret stands in a lettering: before one of its characters,
/// or after the last of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    /// How many characters of the words come before it (a line break
    /// is one).
    pub at: usize,
    /// Which line it's on, from 0.
    pub line: usize,
    /// From the foot of the line to its head: as tall as the font's
    /// letters go, and leaning as they lean.
    pub foot: Point,
    pub head: Point,
}

impl Caret {
    fn placed(self, t: Transform) -> Caret {
        Caret {
            foot: t.apply(self.foot),
            head: t.apply(self.head),
            ..self
        }
    }
}

/// Everything setting a lettering comes to, not yet put in place.
struct Set {
    outline: Path,
    boxes: Vec<LetterBox>,
    carets: Vec<Caret>,
    lacking: Vec<StandIn>,
}

/// The outlines of a lettering's letters, where its placement puts them.
///
/// The words are laid out as a drawing program lays them out (kerning,
/// joined scripts, right-to-left), a line break starting a new line.
/// Stretched, slanted and set round an arc or along a line, each letter
/// keeps its shape: it's stood on the line where its middle comes.
pub fn outline(lettering: &Lettering, fonts: &Fonts) -> Result<Path, TextError> {
    Ok(set(lettering, fonts)?.0.transformed(lettering.placement))
}

/// Where each letter of a lettering stands, as its placement puts it.
pub fn letters(lettering: &Lettering, fonts: &Fonts) -> Result<Vec<LetterBox>, TextError> {
    let boxes = set(lettering, fonts)?.1;
    Ok(boxes.into_iter().map(|b| b.placed(lettering.placement)).collect())
}

/// Where a caret can stand in a lettering, as its placement puts it:
/// before each character and after the last of each line, in the order
/// of the words. (There are places for a caret in words with nothing in
/// them to sew, too: a space, or no words at all.)
pub fn carets(lettering: &Lettering, fonts: &Fonts) -> Result<Vec<Caret>, TextError> {
    let carets = set_all(lettering, fonts)?.carets;
    Ok(carets.into_iter().map(|c| c.placed(lettering.placement)).collect())
}

/// The caret nearest a place on the cloth: how many characters come
/// before it (see [`Caret::at`]). None, of no carets.
pub fn caret_near(carets: &[Caret], p: Point) -> Option<usize> {
    let away = |c: &Caret| crate::geom::distance_to_segment(p, c.foot, c.head).0;
    carets.iter().min_by(|a, b| away(a).total_cmp(&away(b))).map(|c| c.at)
}

/// What of a lettering its font has no letters for, each once, in the
/// order of the words: set in another of the fonts where one has it
/// (and which), or left out.
pub fn stand_ins(lettering: &Lettering, fonts: &Fonts) -> Result<Vec<StandIn>, TextError> {
    Ok(set_all(lettering, fonts)?.lacking)
}

/// The letters of `words` that `family` has none of its own for, set
/// `bold` and `italic` as lettering is: each letter (or the letters set
/// as one) once, in the order the words have them. They're the ones
/// lettering in that font has another of the fonts stand in for, or
/// leaves out where none has them (see [`stand_ins`]); spaces and the
/// breaks between lines aren't letters. Of a family that isn't among
/// `fonts`, all of them.
///
/// Quick enough to ask of every font there is: the letters are looked
/// up in the map of characters of the face they'd be set in, as the
/// layout looks them up, and the words are set (in that face alone)
/// only where it hasn't one of them, for what setting makes of that: an
/// accent typed after its letter is set with it as one letter, which
/// the font may have.
pub fn lacking(words: &str, family: &str, bold: bool, italic: bool, fonts: &Fonts) -> Vec<String> {
    let mut letters: Vec<char> = Vec::new();
    for letter in words.chars().filter(|c| !c.is_whitespace()) {
        if !letters.contains(&letter) {
            letters.push(letter);
        }
    }
    if letters.is_empty() {
        return Vec::new();
    }
    if !fonts.has(family) {
        return letters.iter().map(char::to_string).collect();
    }
    let own = fonts.own(family, bold, italic);
    // Which of them the face has in its map: none, where it can't be
    // read (and nothing's set in it).
    let mapped: Vec<bool> = (fonts.face(family, own))
        .and_then(|face| {
            (fonts.faces)
                .with_face_data(face, |data, index| {
                    let font = skrifa::FontRef::from_index(data, index).ok()?;
                    let map = skrifa::charmap::Charmap::new(&font);
                    Some(letters.iter().map(|letter| map.map(*letter).is_some()).collect())
                })
                .flatten()
        })
        .unwrap_or_else(|| vec![false; letters.len()]);
    if mapped.iter().all(|has| *has) {
        return Vec::new();
    }
    // Set as lettering is, a line at a time, but with no other font.
    let lettering = Lettering {
        bold,
        italic,
        ..Lettering::new(words, family, 10.0)
    };
    let said: Vec<&str> = words.split('\n').collect();
    let rooms: Vec<Vec<f64>> = said.iter().map(|line| vec![0.0; line.chars().count()]).collect();
    let mut lacking: Vec<String> = Vec::new();
    let mut lacks = |text: String| {
        if !lacking.contains(&text) {
            lacking.push(text);
        }
    };
    for (line, said) in lay(&lettering, fonts, own, 0.0, &said, &rooms, true)
        .into_iter()
        .zip(&said)
    {
        if line.tall.is_some() {
            line.lacking.into_iter().for_each(|stand_in| lacks(stand_in.text));
            continue;
        }
        // A line with nothing of it set at all, none of its letters
        // having anything to draw: the ones the map hasn't.
        let hasnt =
            |letter: &char| !letter.is_whitespace() && letters.iter().zip(&mapped).any(|(l, has)| l == letter && !has);
        said.chars().filter(hasnt).for_each(|letter| lacks(letter.to_string()));
    }
    lacking
}

/// How tall a family's capital letters are, as a share of the font's
/// size: lettering is asked for by the height of its capitals, and set
/// by the size of its font. Measured on its plain capital H; what most
/// fonts' are (0.7), of a family that isn't there or has no H.
pub fn capitals(family: &str, fonts: &Fonts) -> f64 {
    /// What most fonts' are.
    const USUAL: f64 = 0.7;
    outline(&Lettering::new("H", family, 100.0), fonts)
        .ok()
        .map(|outline| outline.tight_bounds())
        .filter(|bounds| !bounds.is_empty() && bounds.height() > 1.0)
        .map_or(USUAL, |bounds| bounds.height() / 100.0)
}

/// A lettering's outlines and its letters, set but not yet put in
/// place.
/// Of a line's room from its baseline, how far up its middle is, in
/// sizes: letters go from about a size over the baseline (a capital
/// with its accent) to a fifth under it (a descender).
const LINE_MIDDLE: f64 = 0.4;

/// The outline of lettering of several lines, a line at a time: the
/// pieces of `outline` (the lettering's own, where it's placed) that
/// are each line's, in the lines' order, a line with nothing to sew
/// left out. It's told from where each piece lies, by how far beneath
/// the first line's baseline its middle is, whatever the lines stand
/// on; so a mark far over or under its letter may be told as the next
/// line's. The outline whole, for lettering of one line or where
/// there's no telling.
pub fn by_line(lettering: &Lettering, outline: &Path) -> Vec<Path> {
    let whole = || vec![outline.clone()];
    let count = lettering.text.lines().count();
    let tall = match lettering.stretch.1 {
        v if v.is_finite() => v.clamp(STRETCH, 1.0 / STRETCH),
        _ => 1.0,
    };
    let step = lettering.size * tall * lettering.line_spacing;
    let Some(back) = lettering
        .placement
        .inverse()
        .filter(|_| count > 1 && step.is_finite() && step > 1e-6)
    else {
        return whole();
    };
    // How far beneath the first line's baseline a place is, as the
    // lettering was set (before its placement).
    let along = match &lettering.baseline {
        Baseline::Along { line, start, end, flip } => Along::new(line, *start, *end, *flip),
        _ => None,
    };
    let beneath = |at: Point| -> f64 {
        if let Some(along) = &along {
            return along.beneath(at);
        }
        match lettering.baseline {
            Baseline::Arc { radius } if radius.is_finite() && radius != 0.0 => {
                let from_middle = at.distance(Point::new(0.0, radius));
                if radius > 0.0 {
                    radius - from_middle
                } else {
                    from_middle + radius
                }
            }
            _ => at.y,
        }
    };
    let mut lines = vec![Path::new(); count];
    for piece in &outline.subpaths {
        let alone = Path {
            subpaths: vec![piece.clone()],
        };
        let middle = alone.transformed(back).tight_bounds().center();
        let line = ((beneath(middle) + LINE_MIDDLE * lettering.size * tall) / step).round();
        lines[(line.max(0.0) as usize).min(count - 1)]
            .subpaths
            .push(piece.clone());
    }
    lines.retain(|line| !line.subpaths.is_empty());
    lines
}

fn set(lettering: &Lettering, fonts: &Fonts) -> Result<(Path, Vec<LetterBox>), TextError> {
    let set = set_all(lettering, fonts)?;
    if set.outline.is_empty() {
        return Err(TextError::Blank);
    }
    Ok((set.outline, set.boxes))
}

/// [`set`], and where carets stand; of words with nothing to sew too.
fn set_all(lettering: &Lettering, fonts: &Fonts) -> Result<Set, TextError> {
    if !(lettering.size.is_finite() && (1.0..=500.0).contains(&lettering.size)) {
        return Err(TextError::Size);
    }
    if !fonts.has(&lettering.font) {
        return Err(TextError::NoFont(lettering.font.clone()));
    }
    let times = |v: f64| {
        if v.is_finite() {
            v.clamp(STRETCH, 1.0 / STRETCH)
        } else {
            1.0
        }
    };
    let (wide, tall) = (times(lettering.stretch.0), times(lettering.stretch.1));
    let own = fonts.own(&lettering.font, lettering.bold, lettering.italic);
    let thicker = if lettering.bold && !own.0 {
        lettering.size * BOLDER
    } else {
        0.0
    };
    let slant = if lettering.italic && !own.1 { SLANT } else { 0.0 };
    // (Letters made thicker are that much further apart, to stay as
    // clear of each other; and what's laid out is yet to be widened.)
    let spacing = (lettering.letter_spacing + 2.0 * thicker) / wide;
    let step = lettering.size * tall * lettering.line_spacing;

    let along = match &lettering.baseline {
        Baseline::Along { line, start, end, flip } => Along::new(line, *start, *end, *flip),
        _ => None,
    };
    let radius = match lettering.baseline {
        Baseline::Arc { radius } if radius.is_finite() && radius != 0.0 => Some(radius),
        _ => None,
    };
    let slanted = Transform {
        c: -slant,
        ..Transform::IDENTITY
    };
    let mut all = Path::new();
    let mut boxes: Vec<LetterBox> = Vec::new();
    let mut carets: Vec<Caret> = Vec::new();
    let mut lacking: Vec<StandIn> = Vec::new();
    let mut before = 0;
    for (k, set) in lines(lettering, fonts, own, spacing, wide).iter().enumerate() {
        let line = set.outline.transformed(Transform::scale(wide, tall));
        let down = k as f64 * step;
        let letters = line_letters(&line);
        for stand_in in &set.lacking {
            if !lacking.contains(stand_in) {
                lacking.push(stand_in.clone());
            }
        }
        // A caret, as tall as the font's letters go (as most fonts'
        // do, of a line with nothing on it to say).
        let (head, foot) = set.tall.unwrap_or((-0.8 * lettering.size, 0.2 * lettering.size));
        // A letter's box, as tall as the line, put where `stood` puts
        // the letter. A line with next to no height of its own (strokes
        // along it alone, a hyphen in a font of single lines) is as
        // tall as a caret on it.
        let mut tall_as = line.tight_bounds();
        if tall_as.height() < THIN * lettering.size * tall {
            (tall_as.min.y, tall_as.max.y) = (head * tall, foot * tall);
        }
        // Which of the words' characters a letter is: those whose room
        // along the line has its middle in the letter's; or, of a
        // letter with none (a piece of one that's in pieces, an upright
        // stroke with no width), the one whose room is nearest that
        // isn't a space (letters set close may reach into its room).
        let (first, rooms) = (before, &set.stops);
        let said: Vec<char> = lettering.text.split('\n').nth(k).unwrap_or_default().chars().collect();
        let middle = |i: usize| (rooms[i] + rooms[i + 1]) / 2.0 * wide;
        let chars = |letter: &Letter| {
            let count = rooms.len().saturating_sub(1);
            let mut within = (0..count).filter(|&i| (letter.from - SAME..=letter.to + SAME).contains(&middle(i)));
            let nearest = || {
                let far = |i: usize| (middle(i) - letter.middle()).abs();
                let inked = (0..count).filter(|&i| !said.get(i).is_some_and(|c| c.is_whitespace()));
                (inked.min_by(|&a, &b| far(a).total_cmp(&far(b))))
                    .or_else(|| (0..count).min_by(|&a, &b| far(a).total_cmp(&far(b))))
            };
            let from = within.next().or_else(nearest).unwrap_or(0);
            let to = within.next_back().unwrap_or(from);
            (first + from, first + to + 1)
        };
        // As wide as the letter; one with next to no width (an upright
        // stroke) as wide as its characters' room along the line, from
        // the caret before them to the caret after.
        let across = |letter: &Letter| {
            if letter.width() >= THIN * lettering.size * wide {
                return (letter.from, letter.to);
            }
            let (from, to) = chars(letter);
            let room = |i: usize| rooms.get(i - first).map(|stop| stop * wide);
            match (room(from), room(to)) {
                (Some(a), Some(b)) => (a.min(b).min(letter.from), a.max(b).max(letter.to)),
                _ => (letter.from, letter.to),
            }
        };
        let boxed = |letter: &Letter, stood: Transform| {
            let (from, to) = across(letter);
            LetterBox {
                line: k,
                chars: chars(letter),
                corners: [
                    Point::new(from, tall_as.max.y),
                    Point::new(to, tall_as.max.y),
                    Point::new(to, tall_as.min.y),
                    Point::new(from, tall_as.min.y),
                ]
                .map(|corner| stood.apply(corner)),
            }
        };
        let mut caret = |i: usize, stop: f64, stood: Transform| {
            carets.push(Caret {
                at: before + i,
                line: k,
                foot: stood.apply(Point::new(stop * wide, foot * tall)),
                head: stood.apply(Point::new(stop * wide, head * tall)),
            })
        };
        if along.is_none() && radius.is_none() {
            let level = Transform::translate(Point::new(0.0, down)).then_first(slanted);
            all.subpaths.extend(line.transformed(level).subpaths);
            boxes.extend(letters.iter().map(|letter| boxed(letter, level)));
            for (i, &stop) in set.stops.iter().enumerate() {
                caret(i, stop, level);
            }
            before += set.stops.len();
            continue;
        }
        // A line spread out has its first letter start where the
        // lettering starts and its last end where it ends, and those
        // between as much further apart as that takes.
        let spread = (letters.first().zip(letters.last()))
            .zip(along.as_ref().and_then(|a| Some((a.start, a.end?))))
            .map(|((first, last), (from, to))| {
                let between = last.middle() - first.middle();
                let room = (to - from - first.width() / 2.0 - last.width() / 2.0).max(0.0);
                let (from, alone) = (from + first.width() / 2.0, (from + to) / 2.0);
                let first = first.middle();
                move |middle: f64| {
                    if between > 1e-9 {
                        from + (middle - first) * room / between
                    } else {
                        alone
                    }
                }
            });
        // What stands something `width` wide on the line with its
        // middle `middle` along.
        let stood = |middle: f64, width: f64| {
            // Where it stands, and which way is along the line there;
            // down from it is a quarter turn on.
            let (stand, facing) = if let Some(along) = &along {
                let d = match &spread {
                    Some(spread) => spread(middle),
                    None => along.start + middle,
                };
                let (on, facing) = along.stand(d, width);
                (on + Point::new(-facing.y, facing.x) * down, facing)
            } else {
                // Round a circle, each line on a circle of its own
                // inside (or outside) the first.
                let radius = radius.unwrap_or(f64::INFINITY);
                let over = radius > 0.0;
                let r = (radius.abs() - if over { down } else { -down }).max(lettering.size * 0.25);
                let turn = middle / r;
                match over {
                    true => (
                        Point::new(r * turn.sin(), radius - r * turn.cos()),
                        Point::new(turn.cos(), turn.sin()),
                    ),
                    false => (
                        Point::new(r * turn.sin(), radius + r * turn.cos()),
                        Point::new(turn.cos(), -turn.sin()),
                    ),
                }
            };
            Transform {
                a: facing.x,
                b: facing.y,
                c: -facing.y,
                d: facing.x,
                e: stand.x - facing.x * middle,
                f: stand.y - facing.y * middle,
            }
            .then_first(slanted)
        };
        for letter in &letters {
            let stood = stood(letter.middle(), letter.width());
            let own = Path {
                subpaths: letter.outlines.iter().map(|&i| line.subpaths[i].clone()).collect(),
            };
            all.subpaths.extend(own.transformed(stood).subpaths);
            boxes.push(boxed(letter, stood));
        }
        for (i, &stop) in set.stops.iter().enumerate() {
            caret(i, stop, stood(stop * wide, 0.0));
        }
        before += set.stops.len();
    }
    // Made bolder: grown all round. (Not a single-line font's letters,
    // which are lines with nothing in them to grow.)
    if thicker > 0.0 && all.single_lines(SAME).1 < all.subpaths.len() {
        let grown = Area::from_path(&all, FillRule::NonZero, FINE).offset(thicker);
        all = Fit::OUTLINE.outline(&grown);
    }
    Ok(Set {
        outline: all,
        boxes,
        carets,
        lacking,
    })
}

/// A line between letter `after` and the next, which thread going from
/// the one to the other crosses: between the two where they stand side
/// by side, and between their two lines where the next starts a new
/// one. A little longer than the letters are tall (or the lines long).
fn gate(boxes: &[LetterBox], after: usize) -> (Point, Point) {
    let (here, next) = (boxes[after], boxes[after + 1]);
    let (foot, head) = if here.line == next.line {
        (
            here.corners[1].midpoint(next.corners[0]),
            here.corners[2].midpoint(next.corners[3]),
        )
    } else {
        // From under the start of the one line to under its end (or the
        // next's, whichever reaches further), half way down to the next.
        let first_of = |line: usize| boxes.iter().find(|b| b.line == line).unwrap_or(&here);
        let last_of = |line: usize| boxes.iter().rfind(|b| b.line == line).unwrap_or(&here);
        (
            first_of(here.line).corners[0].midpoint(first_of(next.line).corners[3]),
            last_of(here.line).corners[1].midpoint(last_of(next.line).corners[2]),
        )
    };
    let more = (head - foot) * GATE_MORE;
    (foot - more, head + more)
}

/// How much longer at each end the line between two letters is than
/// the letters are tall, as a share of that.
const GATE_MORE: f64 = 0.25;

/// Gives a lettering's links between letters their places, now that
/// it's set: those after a letter that's no longer there, or is the
/// last, are dropped.
fn link_up(lettering: &mut Lettering, boxes: &[LetterBox]) {
    lettering.links.retain(|link| link.after + 1 < boxes.len());
    for link in &mut lettering.links {
        link.gate = Some(gate(boxes, link.after));
    }
}

/// Points of an outline this near each other, mm, are the same point.
const SAME: f64 = 0.005;

/// A line of lettering whose letters are less tall than this, in sizes
/// of its font, or a letter less wide, is as thin as a line (a hyphen,
/// an upright stroke, in a font of single lines): its letters' boxes
/// are given the room it has, as tall as a caret, or as wide as the
/// letter's room along the line.
const THIN: f64 = 0.05;

/// Gives an object the outline its lettering came to.
///
/// A single-line font's letters are lines, not shapes: every stroke is
/// an outline that goes out and back along itself, with nothing in it
/// to fill. Lettering in one is kept as those lines and sewn along
/// them, a letter's strokes joined into one length of thread; changed
/// back to a font of shapes, it's a fill again.
fn shape(object: &mut Object, outline: Path) {
    let (lines, found) = outline.single_lines(SAME);
    if found > 0 && found == outline.subpaths.len() {
        object.path = lines;
        if object.stitch.covers_area() {
            object.stitch = Stitch::Run(RunStitch {
                joined: true,
                ..RunStitch::default()
            });
        }
    } else {
        object.path = outline;
        if matches!(&object.stitch, Stitch::Run(run) if run.joined) {
            object.stitch = Stitch::Fill(FillStitch::default());
        }
    }
}

/// A new object of lettering in `thread`: a fill, or in a single-line
/// font a running stitch along its strokes.
pub fn object(mut lettering: Lettering, fonts: &Fonts, thread: Color) -> Result<Object, TextError> {
    let (path, boxes) = set(&lettering, fonts)?;
    let path = path.transformed(lettering.placement);
    link_up(&mut lettering, &boxes);
    let mut object = Object::new(Path::new(), Stitch::Fill(FillStitch::default()), thread);
    shape(&mut object, path);
    // (Where a script's letters run into each other they're one shape.)
    object.fill_rule = FillRule::NonZero;
    object.name = lettering.text.lines().next().unwrap_or_default().to_string();
    object.lettering = Some(lettering);
    Ok(object)
}

/// Sets an object's lettering again, after its words, font or size have
/// changed: its outline is made anew, where it had been put, and what
/// its thread does between letters is put between them as they now
/// stand. An object that isn't lettering is left as it is.
pub fn reset(object: &mut Object, fonts: &Fonts) -> Result<(), TextError> {
    if let Some(lettering) = &mut object.lettering {
        let (path, boxes) = set(lettering, fonts)?;
        let path = path.transformed(lettering.placement);
        link_up(lettering, &boxes);
        shape(object, path);
        rejoin(object, &boxes);
    }
    Ok(())
}

/// Keeps where the satin columns of an object's lettering meet, as
/// they're set by hand (see [`Design::set_satin_joins`]), with the
/// letters they're in: set again, it has each where it was in its
/// letter, for as long as that's the same letter in the same place
/// (see [`reset`]). One in no letter isn't kept. An object that isn't
/// lettering is left as it is.
pub fn keep_joins(object: &mut Object, fonts: &Fonts) -> Result<(), TextError> {
    let Some(lettering) = &object.lettering else {
        return Ok(());
    };
    let joins = match &object.stitch {
        Stitch::Satin(satin) => satin.joins_at(),
        _ => Vec::new(),
    };
    let mut kept = Vec::new();
    if !joins.is_empty() {
        let boxes = letters(lettering, fonts)?;
        let theirs = shared_out(&object.path, &boxes);
        for (a, b) in joins {
            let Some(k) = letter_at(&boxes, a.lerp(b, 0.5)) else {
                continue;
            };
            if let Some(own) = Own::of(&boxes[k], &theirs[k]) {
                kept.push(LetterJoin {
                    letter: k,
                    says: boxes[k].said(&lettering.text),
                    ends: [own.share(a), own.share(b)],
                });
            }
        }
    }
    if let Some(lettering) = &mut object.lettering {
        lettering.joins = kept;
    }
    Ok(())
}

/// Puts the joins kept with a lettering's letters (see [`keep_joins`])
/// where those letters now are, set as they're in `boxes` (before its
/// placement): its satin's joins are those; those of a letter that's
/// gone, or another in its place, are let go.
fn rejoin(object: &mut Object, boxes: &[LetterBox]) {
    let Some(lettering) = &mut object.lettering else {
        return;
    };
    let boxes: Vec<LetterBox> = boxes.iter().map(|b| b.placed(lettering.placement)).collect();
    let theirs = shared_out(&object.path, &boxes);
    let text = lettering.text.clone();
    let mut lines = Vec::new();
    lettering.joins.retain(|join| {
        let Some(b) = boxes.get(join.letter).filter(|b| b.said(&text) == join.says) else {
            return false;
        };
        let Some(own) = Own::of(b, &theirs[join.letter]) else {
            return false;
        };
        lines.push(Path::line(own.at(join.ends[0]), own.at(join.ends[1])));
        true
    });
    if let Stitch::Satin(satin) = &mut object.stitch {
        satin.joins = lines;
    }
}

/// Whose each outline of `path` is, of the letters in `boxes`: the
/// letter whose box its middle is in (see [`letter_at`]). Each letter's,
/// by its place among them.
fn shared_out<'a>(path: &'a Path, boxes: &[LetterBox]) -> Vec<Vec<&'a Subpath>> {
    let mut theirs: Vec<Vec<&Subpath>> = vec![Vec::new(); boxes.len()];
    for outline in &path.subpaths {
        let around = Rect::of(&outline.flatten(FINE));
        if let Some(k) = letter_at(boxes, around.center()) {
            theirs[k].push(outline);
        }
    }
    theirs
}

/// The letter a place is in, of those in `boxes`: the one whose box
/// it's in (the nearest of them, where boxes lie over each other), or
/// else the nearest there is.
fn letter_at(boxes: &[LetterBox], p: Point) -> Option<usize> {
    let far = |k: &usize| boxes[*k].middle().distance(p);
    let nearest = |among: Vec<usize>| among.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let within = (0..boxes.len()).filter(|k| boxes[*k].holds(p)).collect();
    nearest(within).or_else(|| nearest((0..boxes.len()).collect()))
}

/// Where a letter is, along its line and up it: as wide as its box and
/// as far from its foot to its head as its own outlines go. A place in
/// it is said as shares of those, and found again where the letter's
/// set anew, of whatever size, turned however.
struct Own {
    from: Point,
    along: Point,
    up: Point,
}

impl Own {
    /// Of the letter in box `b` with outlines `outlines`. None, of one
    /// with none, or as thin as a line.
    fn of(b: &LetterBox, outlines: &[&Subpath]) -> Option<Own> {
        let (from, along, up) = (b.corners[0], b.corners[1] - b.corners[0], b.corners[3] - b.corners[0]);
        let boxed = Own { from, along, up };
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for outline in outlines {
            for p in outline.flatten(FINE) {
                let (_, up) = boxed.share(p);
                (low, high) = (low.min(up), high.max(up));
            }
        }
        // (No ink at all leaves it from infinity to less than it.)
        let tall = high - low;
        if tall.is_nan() || tall <= 1e-6 || along.cross(up).abs() < 1e-9 {
            return None;
        }
        Some(Own {
            from: from + up * low,
            along,
            up: up * (high - low),
        })
    }

    /// A place, as shares of how wide and how tall the letter is.
    fn share(&self, p: Point) -> (f64, f64) {
        let (to, square) = (p - self.from, self.along.cross(self.up));
        (to.cross(self.up) / square, self.along.cross(to) / square)
    }

    /// The place `share` says.
    fn at(&self, (along, up): (f64, f64)) -> Point {
        self.from + self.along * along + self.up * up
    }
}

/// Makes lettering again of an object whose lettering was made a shape
/// (see [`Object::create_outlines`]): its outline is set anew from its
/// words, where the object now is, and what was done to the shape since
/// is gone. False, with nothing changed, of an object with no words
/// kept.
pub fn restore(object: &mut Object, fonts: &Fonts) -> Result<bool, TextError> {
    let Some(lettering) = object.outlined.clone() else {
        return Ok(false);
    };
    let mut again = object.clone();
    again.outlined = None;
    again.lettering = Some(lettering);
    reset(&mut again, fonts)?;
    *object = again;
    Ok(true)
}

/// A lettering's letters, each a shape of its own, in the order they're
/// read: the object's own outlines shared out among them, a letter with
/// its hole, its dot or its accent being one, and letters that run into
/// each other too. Each is as the object is (its stitch, its thread)
/// and named by what it says, its largest outline first; and each keeps
/// its own letter as the words it was made of, so [`restore`] makes it
/// lettering again of that letter, where it stands. None, of an object
/// that isn't lettering.
pub fn letter_shapes(object: &Object, fonts: &Fonts) -> Result<Vec<Object>, TextError> {
    let Some(lettering) = &object.lettering else {
        return Ok(Vec::new());
    };
    let (_, set) = set(lettering, fonts)?;
    let boxes: Vec<LetterBox> = set.iter().map(|b| b.placed(lettering.placement)).collect();
    // Whose each outline is, and each join set by hand.
    let theirs = shared_out(&object.path, &boxes);
    let joins = match &object.stitch {
        Stitch::Satin(satin) => satin.joins_at(),
        _ => Vec::new(),
    };
    let mut letters: Vec<Object> = Vec::new();
    for (k, outlines) in theirs.into_iter().enumerate() {
        if outlines.is_empty() {
            continue;
        }
        let mut outlines: Vec<(f64, Subpath)> = (outlines.into_iter())
            .map(|outline| {
                let around = Rect::of(&outline.flatten(FINE));
                (
                    around.width() * around.height() + around.width() + around.height(),
                    outline.clone(),
                )
            })
            .collect();
        outlines.sort_by(|a, b| b.0.total_cmp(&a.0));
        let said = set[k].said(&lettering.text);
        let mut letter = Object {
            path: Path {
                subpaths: outlines.into_iter().map(|(_, outline)| outline).collect(),
            },
            lettering: None,
            outlined: None,
            // (What was the whole's alone isn't each letter's.)
            stitches: None,
            copy_of: None,
            start: None,
            end: None,
            order: Vec::new(),
            ..object.clone()
        };
        if !said.trim().is_empty() {
            letter.name = said.trim().to_string();
        }
        // (Its own joins, of those set by hand.)
        if let Stitch::Satin(satin) = &mut letter.stitch {
            satin.joins = (joins.iter())
                .filter(|(a, b)| letter_at(&boxes, a.lerp(*b, 0.5)) == Some(k))
                .map(|&(a, b)| Path::line(a, b))
                .collect();
        }
        letter.outlined = alone(&letter, lettering, k, &set[k], fonts);
        letters.push(letter);
    }
    // One letter is all there was: the object, by its own name.
    if let [only] = letters.as_mut_slice() {
        only.name.clone_from(&object.name);
    }
    let last = letters.len().saturating_sub(1);
    for (k, letter) in letters.iter_mut().enumerate() {
        letter.trim_before &= k == 0;
        if k < last {
            letter.carry_after = None;
        }
    }
    Ok(letters)
}

/// One letter of a lettering as words of its own: what it says, in the
/// lettering's font and size, put where the letter stands (`stood` is
/// its box before the lettering's placement), with the joins kept with
/// it (it's letter `k`). None, where that letter set alone isn't the
/// shape it is among the others (a script whose letters take their
/// shape from their neighbours).
fn alone(letter: &Object, lettering: &Lettering, k: usize, stood: &LetterBox, fonts: &Fonts) -> Option<Lettering> {
    let mut words = Lettering {
        text: stood.said(&lettering.text),
        baseline: Baseline::Level,
        kerning: Vec::new(),
        links: Vec::new(),
        joins: (lettering.joins.iter())
            .filter(|join| join.letter == k)
            .map(|join| LetterJoin {
                letter: 0,
                ..join.clone()
            })
            .collect(),
        placement: Transform::IDENTITY,
        ..lettering.clone()
    };
    let (level, _) = set(&words, fonts).ok()?;
    // Turned as the letter is on its line, then moved to where it is.
    let along = stood.corners[1] - stood.corners[0];
    let turn = Transform::rotate(along.y.atan2(along.x));
    let unplaced = lettering.placement.inverse()?;
    let (is, to_be) = (
        level.transformed(turn).tight_bounds(),
        letter.path.transformed(unplaced).tight_bounds(),
    );
    words.placement = turn
        .then(Transform::translate(to_be.center() - is.center()))
        .then(lettering.placement);
    let mut again = letter.clone();
    again.lettering = Some(words.clone());
    reset(&mut again, fonts).ok()?;
    let (a, b) = (again.path.tight_bounds(), letter.path.tight_bounds());
    let near = 0.02 * lettering.placement.mean_scale().max(1.0) + 0.002 * lettering.size;
    // (Its joins as near as set again makes them.)
    let unjoined = |stitch: &Stitch| {
        let mut stitch = stitch.clone();
        if let Stitch::Satin(satin) = &mut stitch {
            satin.joins.clear();
        }
        stitch
    };
    let same = again.path.subpaths.len() == letter.path.subpaths.len()
        && unjoined(&again.stitch) == unjoined(&letter.stitch)
        && a.min.distance(b.min) <= near
        && a.max.distance(b.max) <= near;
    same.then_some(words)
}

/// Takes lettering apart into its letters, each a shape like any other
/// (see [`letter_shapes`]): they're where the lettering was in the
/// sewing order and in its layer, in a group by its name, the first of
/// them the object there was. Their ids; none, of what isn't lettering.
/// In a font that isn't here it's left as it is, and that's said.
pub fn letters_apart(design: &mut Design, id: ObjectId, fonts: &Fonts) -> Result<Vec<ObjectId>, TextError> {
    let Some(object) = design.object(id) else {
        return Ok(Vec::new());
    };
    let letters = letter_shapes(object, fonts)?;
    Ok(design.put_apart(id, letters))
}

#[cfg(test)]
pub(crate) mod testing {
    use super::Fonts;

    /// Graduate, a font of plain block capitals (SIL Open Font License:
    /// see `testdata/graduate-OFL.txt`).
    pub fn fonts() -> Fonts {
        let mut fonts = Fonts::new();
        assert_eq!(
            fonts.add(include_bytes!("testdata/graduate.ttf").to_vec()),
            vec!["Graduate"]
        );
        fonts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, pt};
    use crate::model::{Kern, Link};
    use crate::plan::plan;

    fn set(text: &str, size: f64) -> Lettering {
        Lettering::new(text, "Graduate", size)
    }

    #[test]
    fn fonts_are_known_by_their_family() {
        let mut fonts = testing::fonts();
        assert!(fonts.has("Graduate") && !fonts.has("Nowhere") && !fonts.is_empty());
        assert_eq!(fonts.families(), vec!["Graduate"]);
        // The same file again, or a file that's no font, adds no family.
        assert!(fonts.add(include_bytes!("testdata/graduate.ttf").to_vec()).is_empty());
        assert!(fonts.add(b"not a font".to_vec()).is_empty());
        assert!(Fonts::new().is_empty());
    }

    #[test]
    fn a_caret_stands_before_each_character_and_after_the_last() {
        let fonts = testing::fonts();
        let mut words = set("HI\nYOU", 10.0);
        words.align = Align::Start;
        let stand = carets(&words, &fonts).unwrap();
        // Three places on the first line, four on the second; the line
        // break is a character between them.
        assert_eq!(
            stand.iter().map(|c| (c.at, c.line)).collect::<Vec<_>>(),
            vec![(0, 0), (1, 0), (2, 0), (3, 1), (4, 1), (5, 1), (6, 1)]
        );
        // From the line's start, each further along, upright, and as
        // tall as the font's letters go: taller than these capitals.
        assert!(stand[0].foot.x.abs() < 1e-6 && stand[3].foot.x.abs() < 1e-6);
        assert!(
            stand
                .windows(2)
                .all(|w| w[0].line != w[1].line || w[0].foot.x < w[1].foot.x)
        );
        let boxes = letters(&words, &fonts).unwrap();
        for caret in &stand {
            assert!((caret.foot.x - caret.head.x).abs() < 1e-9 && caret.foot.y > caret.head.y);
            let [foot, _, head, _] = boxes[if caret.line == 0 { 0 } else { 2 }].corners;
            assert!(caret.head.y <= head.y + 1e-6 && caret.foot.y >= foot.y - 1e-6);
            assert!((10.0..13.0).contains(&(caret.foot.y - caret.head.y)));
        }
        // The one between two letters is between them, the last is
        // after the last letter.
        assert!(stand[1].foot.x > boxes[0].corners[1].x - 0.3 && stand[1].foot.x < boxes[1].corners[0].x + 0.3);
        assert!(stand[6].foot.x >= boxes[4].corners[1].x);
        assert_eq!(caret_near(&stand, boxes[1].middle() + pt(1.5, 0.0)), Some(2));
        assert_eq!(caret_near(&stand, pt(-5.0, 12.0)), Some(3));
        assert_eq!(caret_near(&[], pt(0.0, 0.0)), None);

        // A space has places either side of it, room given before a
        // character moves the carets from there on, and they go where
        // the lettering is put.
        let mut spaced = set("A B", 10.0);
        spaced.align = Align::Start;
        let plain = carets(&spaced, &fonts).unwrap();
        assert_eq!(plain.len(), 4);
        assert!(plain[2].foot.x - plain[1].foot.x > 1.0);
        spaced.kerning = vec![Kern { at: 2, by: 3.0 }];
        spaced.placement = Transform::translate(pt(0.0, 50.0));
        let kerned = carets(&spaced, &fonts).unwrap();
        assert!((kerned[1].foot.x - plain[1].foot.x).abs() < 1e-6);
        assert!((kerned[3].foot.x - plain[3].foot.x - 3.0).abs() < 1e-3);
        assert!((kerned[0].foot.y - plain[0].foot.y - 50.0).abs() < 1e-9);

        // Round an arc they lean as the letters do; and words with
        // nothing in them to sew still have somewhere to type.
        words.baseline = Baseline::Arc { radius: 30.0 };
        let round = carets(&words, &fonts).unwrap();
        assert_eq!(round.len(), 7);
        assert!(round[2].head.x > round[2].foot.x + 0.5, "{:?}", round[2]);
        let blank = carets(&set("", 10.0), &fonts).unwrap();
        assert_eq!(blank.len(), 1);
        assert!(blank[0].foot.y > blank[0].head.y);
        assert_eq!(outline(&set("", 10.0), &fonts), Err(TextError::Blank));
    }

    #[test]
    fn carets_follow_the_way_a_line_is_read() {
        let glyphs = |at: &[(f64, &str)]| at.iter().map(|&(x, t)| (x, t.to_string())).collect::<Vec<_>>();
        // From the left, a glyph of two characters has a stop half way.
        let left = stops("afib", &glyphs(&[(0.0, "a"), (5.0, "fi"), (11.0, "b")]), 0.0, 16.0);
        assert_eq!(left, vec![0.0, 5.0, 8.0, 11.0, 16.0]);
        // From the right, the glyphs stand in the order they're seen
        // and the first stop is at the line's right.
        let right = stops("אבג", &glyphs(&[(0.0, "ג"), (4.0, "ב"), (9.0, "א")]), 0.0, 15.0);
        assert_eq!(right, vec![15.0, 9.0, 4.0, 0.0]);
        // Both ways in one line: evenly along it.
        let both = stops("aאb", &glyphs(&[(0.0, "a"), (5.0, "b"), (9.0, "א")]), 0.0, 15.0);
        assert_eq!(both, vec![0.0, 5.0, 10.0, 15.0]);
    }

    #[test]
    fn a_family_named_with_a_quote_or_a_comma_is_set() {
        // Graduate, renamed: the same length, so the font is otherwise
        // as it was.
        let renamed = |to: &str| {
            let mut font = include_bytes!("testdata/graduate.ttf").to_vec();
            let wide = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
            for (from, to) in [
                (b"Graduate".to_vec(), to.as_bytes().to_vec()),
                (wide("Graduate"), wide(to)),
            ] {
                let mut at = 0;
                while let Some(i) = font[at..].windows(from.len()).position(|w| w == from) {
                    font[at + i..at + i + to.len()].copy_from_slice(&to);
                    at += i + to.len();
                }
            }
            font
        };
        let plain = outline(&set("HELLO", 10.0), &testing::fonts()).unwrap();
        for name in ["Gradu'te", "Gradu\"te", "Gradu,te"] {
            let mut fonts = Fonts::new();
            assert_eq!(fonts.add(renamed(name)), vec![name.to_string()]);
            let lettering = Lettering::new("HELLO", name, 10.0);
            assert_eq!(outline(&lettering, &fonts).as_ref(), Ok(&plain), "{name}");
            assert_eq!(stand_ins(&lettering, &fonts), Ok(vec![]), "{name}");
        }
    }

    #[test]
    fn letters_the_font_lacks_are_said() {
        let fonts = testing::fonts();
        assert_eq!(stand_ins(&set("HI YOU", 10.0), &fonts), Ok(vec![]));
        // Graduate has no Hebrew, and here there's no font that has.
        let lacking = stand_ins(&set("HIש\nשא", 10.0), &fonts).unwrap();
        let none = |text: &str| StandIn {
            text: text.to_string(),
            font: None,
        };
        assert_eq!(lacking, vec![none("ש"), none("א")]);
        // They're not sewn: the words are as they'd be without them,
        // and a caret before one is where it would be before the next.
        let with = set("HשI", 10.0);
        assert_eq!(outline(&with, &fonts), outline(&set("HI", 10.0), &fonts));
        let (stand, plain) = (
            carets(&with, &fonts).unwrap(),
            carets(&set("HI", 10.0), &fonts).unwrap(),
        );
        assert_eq!(stand.len(), 4);
        assert_eq!(
            (stand[1].foot, stand[2].foot, stand[3].foot),
            (plain[1].foot, plain[1].foot, plain[2].foot)
        );
        assert_eq!(outline(&set("ש", 10.0), &fonts), Err(TextError::Blank));
    }

    /// A font file's character map cut to the capitals A to Z alone and
    /// the space, as many fonts made for embroidery have it: the file is
    /// otherwise as it was. (Its map is one of segments, each a run of
    /// characters to glyphs: it's written again over where it was, the
    /// space, a run of A to Z and the end every such map has, its glyphs
    /// where they were.)
    fn capitals_alone(file: &[u8]) -> Vec<u8> {
        let short = |at: usize| u16::from_be_bytes([file[at], file[at + 1]]);
        let long = |at: usize| u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize;
        let table = (0..usize::from(short(4)))
            .map(|i| 12 + 16 * i)
            .find(|record| &file[*record..*record + 4] == b"cmap")
            .map(|record| long(record + 8))
            .expect("a character map");
        let count = usize::from(short(table + 2));
        let maps: Vec<usize> = (0..count).map(|i| table + long(table + 4 + 8 * i + 4)).collect();
        let map = maps[0];
        assert!(maps.iter().all(|other| *other == map), "one map for every encoding");
        assert_eq!(short(map), 4, "a map of segments");
        let segments = usize::from(short(map + 6)) / 2;
        let field = |k: usize, i: usize| short(map + 14 + k * 2 * segments + if k > 0 { 2 } else { 0 } + 2 * i);
        // How far on from a character its glyph is, in the run it's in.
        let delta = |from: u8, to: u8| {
            let holding = (0..segments)
                .find(|i| field(1, *i) <= u16::from(from) && u16::from(to) <= field(0, *i))
                .expect("a run with them in it");
            assert_eq!(field(3, holding), 0, "its glyphs counted on from its first's");
            field(2, holding)
        };
        let mut cut = file.to_vec();
        let words: [u16; 20] = [
            4,
            40,
            0,
            6,
            4,
            1,
            2,
            0x20,
            0x5A,
            0xFFFF,
            0,
            0x20,
            0x41,
            0xFFFF,
            delta(b' ', b' '),
            delta(b'A', b'Z'),
            1,
            0,
            0,
            0,
        ];
        for (i, word) in words.iter().enumerate() {
            cut[map + 2 * i..map + 2 * i + 2].copy_from_slice(&word.to_be_bytes());
        }
        cut
    }

    #[test]
    fn the_letters_of_words_a_font_lacks_are_found_in_its_map_as_lettering_finds_them() {
        let (mut fonts, _) = with_line_fonts();
        for file in [
            include_bytes!("../../../fonts/satisfy.ttf").as_slice(),
            include_bytes!("../../../fonts/relief-singleline.ttf").as_slice(),
        ] {
            fonts.add(file.to_vec());
        }
        let lacks = |words: &str, family: &str, fonts: &Fonts| lacking(words, family, false, false, fonts);
        let said = |letters: &[&str]| letters.iter().map(|l| l.to_string()).collect::<Vec<_>>();

        // A font of single lines made for embroidery with the capitals A to
        // Z alone: Portuguese, Polish and Turkish letters lacking, each
        // once, in the order the words have them.
        let mut capitals = testing::fonts();
        let cut = capitals_alone(include_bytes!("testdata/hershey-sans.ttf"));
        assert_eq!(capitals.add(cut), vec!["Hershey Sans"]);
        assert_eq!(lacks("AÇÃO", "Hershey Sans", &capitals), said(&["Ç", "Ã"]));
        assert_eq!(
            lacks("ç ã ł ğ ç", "Hershey Sans", &capitals),
            said(&["ç", "ã", "ł", "ğ"])
        );
        assert_eq!(
            lacks("ŁÓDŹ DOĞA", "Hershey Sans", &capitals),
            said(&["Ł", "Ó", "Ź", "Ğ"])
        );
        // Spaces and the breaks between lines aren't letters: a space
        // that can't be broken, which it hasn't, is set as its space.
        assert_eq!(lacks("A B\nC\u{a0}D", "Hershey Sans", &capitals), said(&[]));
        assert_eq!(lacks(" \n \n", "Hershey Sans", &capitals), said(&[]));
        assert_eq!(lacks("", "Hershey Sans", &capitals), said(&[]));
        assert_eq!(lacks("Ação", "Graduate", &capitals), said(&[]));

        // Hershey Sans as it is has Portuguese's and Turkish's letters and
        // lacks Polish's; Satisfy lacks Turkish's ğ; Relief SingleLine and
        // Graduate have them all.
        assert_eq!(lacks("Ação", "Hershey Sans", &fonts), said(&[]));
        assert_eq!(lacks("Ação em Łódź", "Hershey Sans", &fonts), said(&["Ł", "ź"]));
        assert_eq!(lacks("ç ã ł ğ", "Hershey Sans", &fonts), said(&["ł"]));
        assert_eq!(lacks("Doğa", "Satisfy", &fonts), said(&["ğ"]));
        for family in ["Relief SingleLine", "Graduate"] {
            assert_eq!(lacks("ç ã ł ğ Ç Ã Ł Ğ", family, &fonts), said(&[]), "{family}");
        }
        // One that isn't there has none of them.
        assert_eq!(lacks("Ab", "Nowhere Sans", &fonts), said(&["A", "b"]));

        // An accent typed after its letter is set with it where the font
        // has the two as one (Graduate and Hershey Sans have Ã, and only
        // Graduate has the tilde alone), as lettering sets it.
        for family in ["Graduate", "Hershey Sans"] {
            assert_eq!(lacks("A\u{303}O", family, &fonts), said(&[]), "{family}");
        }
        assert!(!lacks("A\u{303}O", "Hershey Sans", &capitals).is_empty());

        // And it's what lettering set in the font says: a font lacks
        // letters of the words where another stands in for them, or none
        // does; each it lacks is one stood in for. (Words with no letter
        // in them that any font has, in a font whose empty box has
        // nothing to draw, aren't set at all: none is said to stand in,
        // and none is sewn.) Bold and italic, it's the face they're set
        // in that's asked.
        let words = [
            "Text",
            "Ação",
            "Łódź",
            "Doğa",
            "A B\nC",
            "C\u{a0}D",
            "ç ã ł ğ",
            "A\u{303}O",
            "日本",
            "AÇÃO\nŁÓDŹ",
        ];
        for (fonts, families) in [
            (
                &fonts,
                vec![
                    "Graduate",
                    "Hershey Sans",
                    "Hershey Script",
                    "EMS Allure",
                    "EMS Tech",
                    "Satisfy",
                    "Relief SingleLine",
                ],
            ),
            (&capitals, vec!["Hershey Sans", "Graduate"]),
        ] {
            for family in families {
                for text in words {
                    for (bold, italic) in [(false, false), (true, true)] {
                        let lettering = Lettering {
                            bold,
                            italic,
                            ..Lettering::new(text, family, 10.0)
                        };
                        let stood = stand_ins(&lettering, fonts).unwrap();
                        let unsewn = outline(&lettering, fonts) == Err(TextError::Blank);
                        let lacked = lacking(text, family, bold, italic, fonts);
                        assert_eq!(
                            lacked.is_empty(),
                            stood.is_empty() && !unsewn,
                            "{family} {text:?}: {lacked:?} {stood:?}"
                        );
                        for letter in &lacked {
                            assert!(
                                unsewn || stood.iter().any(|stand_in| &stand_in.text == letter),
                                "{family} {text:?}: {letter} isn't among {stood:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn lettering_made_a_shape_can_be_lettering_again() {
        let fonts = testing::fonts();
        let mut words = object(set("HI", 10.0), &fonts, Color::BLACK).unwrap();
        words.lettering.as_mut().unwrap().link(0, Some(Link::Trim));
        reset(&mut words, &fonts).unwrap();
        let mut d = crate::model::Design::new("t");
        let id = d.add(words);
        let sewn = plan(&d);

        // A shape now, with its words kept, and sewn as it was.
        let made = d.object_mut(id).unwrap();
        assert!(made.create_outlines() && !made.create_outlines());
        assert!(made.lettering.is_none() && made.outlined.as_ref().is_some_and(|l| l.text == "HI"));
        assert!(made.shape().is_some());
        assert_eq!(plan(&d), sewn);

        // Moved and pulled about as a shape, then lettering again: set
        // anew from its words, where it now is.
        let made = d.object_mut(id).unwrap();
        made.transform(Transform::translate(pt(20.0, 0.0)));
        let moved = made.path.clone();
        made.path = made.path.transformed(Transform::scale(1.0, 3.0));
        assert_eq!(restore(made, &fonts), Ok(true));
        assert!(made.outlined.is_none() && made.lettering.as_ref().is_some_and(|l| l.links.len() == 1));
        assert_eq!(made.path, moved);
        assert_eq!(restore(made, &fonts), Ok(false));

        // Without its font it stays the shape it is.
        made.create_outlines();
        assert!(matches!(restore(made, &Fonts::new()), Err(TextError::NoFont(_))));
        assert!(made.outlined.is_some() && made.lettering.is_none());
    }

    #[test]
    fn a_letterings_joins_stay_with_their_letters_as_its_set_again() {
        use crate::model::{SatinColumn, SatinStitch};
        let fonts = testing::fonts();
        let words = Lettering {
            align: Align::Start,
            ..set("TL", 20.0)
        };
        let mut words = object(words, &fonts, Color::BLACK).unwrap();
        words.stitch = Stitch::Satin(SatinStitch {
            column: SatinColumn::Auto,
            ..SatinStitch::of_width(3.0)
        });
        let mut d = Design::new("t");
        let id = d.add(words);
        let boxes = |d: &Design| letters(d.object(id).unwrap().lettering.as_ref().unwrap(), &fonts).unwrap();
        let kept = |d: &Design| match &d.object(id).unwrap().stitch {
            Stitch::Satin(satin) => satin.joins_at(),
            _ => Vec::new(),
        };
        let close = |x: (Point, Point), y: (Point, Point)| x.0.distance(y.0) < 0.02 && x.1.distance(y.1) < 0.02;
        let middle = |(a, b): (Point, Point)| a.lerp(b, 0.5);
        let set_again = |d: &mut Design, change: &dyn Fn(&mut Lettering)| {
            let object = d.object_mut(id).unwrap();
            change(object.lettering.as_mut().unwrap());
            reset(object, &fonts).unwrap();
        };

        // Where the T's stem meets its bar, found; one put in further
        // down its stem, by hand, and kept with the T.
        let t = boxes(&d)[0];
        let shown = d.satin_joins(id).unwrap();
        let top = (shown.iter().map(|(join, _)| *join))
            .find(|join| t.holds(middle(*join)))
            .expect("the T's");
        let down = (t.corners[0] - t.corners[3]).normalized();
        let low = d.join_across(id, middle(top) + down * 5.0).unwrap();
        assert!(d.set_satin_joins(id, &[low]));
        keep_joins(d.object_mut(id).unwrap(), &fonts).unwrap();
        let joins = &d.object(id).unwrap().lettering.as_ref().unwrap().joins;
        assert!(
            matches!(&joins[..], [join] if join.letter == 0 && join.says == "T"),
            "{joins:?}"
        );

        // A letter more after them: the T's where it was, and so's its
        // join.
        set_again(&mut d, &|words| words.text = "TLA".into());
        assert!(matches!(&kept(&d)[..], [join] if close(*join, low)), "{:?}", kept(&d));
        // Moved and turned, and set again there: it goes with it.
        let by = Transform::translate(pt(15.0, -5.0)).then(Transform::rotate(0.3));
        d.object_mut(id).unwrap().transform(by);
        set_again(&mut d, &|_| {});
        let moved = (by.apply(low.0), by.apply(low.1));
        assert!(matches!(&kept(&d)[..], [join] if close(*join, moved)), "{:?}", kept(&d));
        // Larger: as far down the larger stem, and as much longer.
        set_again(&mut d, &|words| words.size = 30.0);
        let [larger] = kept(&d)[..] else {
            panic!("{:?}", kept(&d));
        };
        assert!(boxes(&d)[0].holds(middle(larger)));
        let long = |(a, b): (Point, Point)| a.distance(b);
        assert!((long(larger) - 1.5 * long(low)).abs() < 0.1, "{larger:?} {low:?}");

        // Taken apart into letters, the T has it and the L none; and
        // the T made lettering again has it too.
        let mut apart = d.clone();
        let ids = letters_apart(&mut apart, id, &fonts).unwrap();
        let joins_of = |object: &Object| match &object.stitch {
            Stitch::Satin(satin) => satin.joins_at(),
            _ => Vec::new(),
        };
        let (t, l) = (apart.object(ids[0]).unwrap(), apart.object(ids[1]).unwrap());
        assert!(
            matches!(&joins_of(t)[..], [join] if close(*join, larger)),
            "{:?}",
            joins_of(t)
        );
        assert!(joins_of(l).is_empty());
        let mut t = t.clone();
        assert!(restore(&mut t, &fonts).unwrap());
        assert!(
            matches!(&joins_of(&t)[..], [join] if close(*join, larger)),
            "{:?}",
            joins_of(&t)
        );

        // Another letter in the T's place: it's let go.
        set_again(&mut d, &|words| words.text = "LLA".into());
        assert!(kept(&d).is_empty(), "{:?}", kept(&d));
        assert!(d.object(id).unwrap().lettering.as_ref().unwrap().joins.is_empty());
    }

    #[test]
    fn lettering_is_taken_apart_into_its_letters_each_a_shape() {
        let fonts = testing::fonts();
        let near = |a: Rect, b: Rect| a.min.distance(b.min) < 0.05 && a.max.distance(b.max) < 0.05;
        for arc in [false, true] {
            let mut words = set("HI YOU\nOK", 10.0);
            if arc {
                words.baseline = Baseline::Arc { radius: 30.0 };
                words.placement = Transform::rotate(0.7).then(Transform::translate(pt(40.0, 25.0)));
            }
            let mut words = object(words, &fonts, Color::BLACK).unwrap();
            words.trim_after = true;
            let (whole, outlines) = (words.path.tight_bounds(), words.path.subpaths.len());
            let mut d = crate::model::Design::new("t");
            let id = d.add(words);

            // A letter an object, in the order they're read, the first
            // the object there was; all in a group by the words' name.
            let ids = letters_apart(&mut d, id, &fonts).unwrap();
            let made: Vec<&Object> = ids.iter().map(|id| d.object(*id).unwrap()).collect();
            let names: Vec<&str> = made.iter().map(|letter| letter.name.as_str()).collect();
            assert_eq!(names, ["H", "I", "Y", "O", "U", "O", "K"]);
            assert_eq!((ids[0], d.objects.len()), (id, 7));
            let group = made[0].group.expect("a group");
            assert!(made.iter().all(|letter| letter.group == Some(group)));
            assert_eq!(d.group_info(group).unwrap().name, "HI YOU");
            // Shapes like any other, the same outlines between them
            // where they were; the thread cut after the last, as it
            // was after the words.
            assert!(
                made.iter()
                    .all(|letter| letter.lettering.is_none() && letter.shape().is_some())
            );
            assert_eq!(
                made.iter().map(|letter| letter.path.subpaths.len()).sum::<usize>(),
                outlines
            );
            let all = made
                .iter()
                .fold(Rect::EMPTY, |all, letter| all.union(letter.path.tight_bounds()));
            assert!(near(all, whole), "{all:?} {whole:?}");
            let cut: Vec<bool> = made.iter().map(|letter| letter.trim_after).collect();
            assert_eq!(cut, [false, false, false, false, false, false, true]);
            // A ring and its hole are one letter's, the ring first: it's
            // the line there are nodes of.
            let ring = made[3];
            assert_eq!(ring.path.subpaths.len(), 2);
            let wide = |k: usize| Rect::of(&ring.path.subpaths[k].flatten(FINE)).width();
            assert!(wide(0) > wide(1));
            assert!(ring.nodes().is_some());
            // Each keeps its own letter, and is lettering again of it,
            // where it stands.
            for id in &ids {
                let letter = d.object_mut(*id).unwrap();
                let (name, stood) = (letter.name.clone(), letter.path.tight_bounds());
                assert_eq!(
                    letter.outlined.as_ref().map(|kept| kept.text.as_str()),
                    Some(name.as_str())
                );
                assert_eq!(restore(letter, &fonts), Ok(true));
                assert!(
                    letter
                        .lettering
                        .as_ref()
                        .is_some_and(|l| l.text == name && l.links.is_empty())
                );
                assert!(near(letter.path.tight_bounds(), stood), "{name} {arc}");
            }
        }

        // A letter and its dot are one object; one letter alone stays
        // the object it was, in no group.
        let mut d = crate::model::Design::new("t");
        let dotted = d.add(object(set("ij", 10.0), &fonts, Color::BLACK).unwrap());
        let one = d.add(object(set("K", 10.0), &fonts, Color::BLACK).unwrap());
        assert_eq!(letters_apart(&mut d, dotted, &fonts).unwrap().len(), 2);
        assert_eq!(letters_apart(&mut d, one, &fonts).unwrap(), [one]);
        let alone = d.object(one).unwrap();
        assert!(alone.lettering.is_none() && alone.group.is_none() && alone.name == "K");
        // Made bolder and slanted (the font has neither face), they're
        // its letters still.
        let mut heavy = set("HI", 10.0);
        (heavy.bold, heavy.italic) = (true, true);
        let heavy = d.add(object(heavy, &fonts, Color::BLACK).unwrap());
        let made = letters_apart(&mut d, heavy, &fonts).unwrap();
        let names: Vec<&str> = made.iter().map(|id| d.object(*id).unwrap().name.as_str()).collect();
        assert_eq!(names, ["H", "I"]);
        // What isn't lettering has none, and lettering in a font that
        // isn't here stays as it is.
        assert_eq!(letters_apart(&mut d, one, &fonts), Ok(Vec::new()));
        let away = d.add(object(set("NO", 10.0), &fonts, Color::BLACK).unwrap());
        let was = d.clone();
        assert!(matches!(
            letters_apart(&mut d, away, &Fonts::new()),
            Err(TextError::NoFont(_))
        ));
        assert_eq!(d, was);
    }

    #[test]
    fn each_letter_says_which_of_the_words_characters_it_is() {
        let fonts = testing::fonts();
        // A space between two words, and a second line.
        let mut words = set("HI YOU\nOK", 10.0);
        let said = |words: &Lettering| -> Vec<String> {
            let boxes = letters(words, &fonts).unwrap();
            boxes.iter().map(|b| b.said(&words.text)).collect()
        };
        assert_eq!(said(&words), ["H", "I", "Y", "O", "U", "O", "K"]);
        let boxes = letters(&words, &fonts).unwrap();
        let chars: Vec<(usize, usize)> = boxes.iter().map(|b| b.chars).collect();
        assert_eq!(chars, [(0, 1), (1, 2), (3, 4), (4, 5), (5, 6), (7, 8), (8, 9)]);
        // Each holds its own middle, and not its neighbour's.
        assert!(boxes[0].holds(boxes[0].middle()) && !boxes[0].holds(boxes[1].middle()));
        // Round an arc and turned, they're the same letters still.
        words.baseline = Baseline::Arc { radius: 30.0 };
        words.placement = Transform::rotate(40.0);
        assert_eq!(said(&words), ["H", "I", "Y", "O", "U", "O", "K"]);
        let boxes = letters(&words, &fonts).unwrap();
        assert!(boxes.iter().all(|b| b.holds(b.middle())));
        assert!(!boxes[2].holds(boxes[3].middle()));
        // A letter with its dot is one, and says so.
        assert_eq!(said(&set("ij", 10.0)), ["i", "j"]);
    }

    #[test]
    fn each_letter_has_a_box_where_it_stands() {
        let fonts = testing::fonts();
        let mut words = set("HI\nYOU", 10.0);
        words.placement = Transform::translate(pt(30.0, -20.0));
        let boxes = letters(&words, &fonts).unwrap();
        // Two on the first line and three on the second, from the left.
        assert_eq!(boxes.iter().map(|b| b.line).collect::<Vec<_>>(), vec![0, 0, 1, 1, 1]);
        assert!(boxes[0].middle().x < boxes[1].middle().x && boxes[2].middle().x < boxes[3].middle().x);
        assert!(boxes[2].middle().y > boxes[0].middle().y + 10.0);
        // Each is round its letter, as tall as its line, and they don't
        // run into each other.
        let outlines = outline(&words, &fonts).unwrap();
        for (k, letter) in boxes.iter().enumerate() {
            let [foot, end, head, _] = letter.corners;
            let within = Rect::new(pt(foot.x, head.y), pt(end.x, foot.y)).inflated(0.02);
            let own = &outlines.subpaths[if k < 2 { k } else { k.min(4) }..];
            assert!(
                within.width() > 1.0 && (6.0..9.0).contains(&within.height()),
                "{k}: {within:?}"
            );
            let b = Rect::of(&own[0].flatten(FINE));
            // (The O's hole comes after its outside: the U is one on.)
            if k < 4 {
                assert!(
                    within.contains(b.min) && within.contains(b.max),
                    "{k}: {within:?} {b:?}"
                );
            }
            assert!(k == 0 || boxes[k - 1].line != letter.line || boxes[k - 1].corners[1].x <= foot.x + 1e-9);
        }
        // Round an arc they stand as their letters do: turned.
        words.baseline = Baseline::Arc { radius: 30.0 };
        let round = letters(&words, &fonts).unwrap();
        assert_eq!(round.len(), 5);
        let lean = |b: &LetterBox| (b.corners[1] - b.corners[0]).angle();
        assert!(
            lean(&round[0]) < -0.02 && lean(&round[1]) > 0.02,
            "{} {}",
            lean(&round[0]),
            lean(&round[1])
        );

        // What the thread does between two letters is put between them
        // when the lettering is set: across from one line's foot to its
        // head between two side by side, and along between two lines.
        let mut words = set("HI\nYOU", 10.0);
        words.link(0, Some(Link::Trim));
        words.link(1, Some(Link::Run));
        words.link(4, Some(Link::Jump));
        words.link(1, Some(Link::Jump));
        assert_eq!(
            words.links.iter().map(|l| (l.after, l.how)).collect::<Vec<_>>(),
            vec![(0, Link::Trim), (1, Link::Jump), (4, Link::Jump)]
        );
        assert!(words.links.iter().all(|l| l.gate.is_none()));
        let mut made = object(words, &fonts, Color::rgb(0, 0, 0)).unwrap();
        let links = &made.lettering.as_ref().unwrap().links;
        // (There's no letter after the last for the thread to go to.)
        assert_eq!(links.len(), 2);
        let boxes = letters(made.lettering.as_ref().unwrap(), &fonts).unwrap();
        let (foot, head) = links[0].gate.unwrap();
        assert!((foot.x - head.x).abs() < 1e-9 && foot.y > boxes[0].corners[0].y && head.y < boxes[0].corners[3].y);
        assert!(foot.x >= boxes[0].corners[1].x - 1e-9 && foot.x <= boxes[1].corners[0].x + 1e-9);
        let (from, to) = links[1].gate.unwrap();
        assert!((from.y - to.y).abs() < 1e-9 && from.y > boxes[1].corners[0].y && from.y < boxes[2].corners[3].y);
        assert!(from.x < boxes[2].corners[0].x && to.x > boxes[4].corners[1].x);
        // Set again with fewer letters, a link with none after it goes;
        // taken away, it's gone.
        made.lettering.as_mut().unwrap().text = "HI".into();
        reset(&mut made, &fonts).unwrap();
        assert_eq!(made.lettering.as_ref().unwrap().links.len(), 1);
        made.lettering.as_mut().unwrap().link(0, None);
        assert!(made.lettering.as_ref().unwrap().links.is_empty());
    }

    #[test]
    fn words_are_set_as_the_outlines_of_their_letters() {
        let fonts = testing::fonts();
        let word = outline(&set("HI", 10.0), &fonts).unwrap();
        // An H and an I: two outlines, no holes, sitting on the baseline.
        assert_eq!(word.subpaths.len(), 2);
        assert!(word.is_closed());
        let b = word.tight_bounds();
        assert!(b.max.y.abs() < 0.1, "on the baseline: {b:?}");
        assert!((6.0..8.5).contains(&b.height()), "capitals of a 10 mm font: {b:?}");
        // Centred on where it's set.
        assert!(b.center().x.abs() < 0.3, "{b:?}");
        // Twice the size is twice as big; an O has a hole.
        let big = outline(&set("HI", 20.0), &fonts).unwrap().tight_bounds();
        assert!((big.height() / b.height() - 2.0).abs() < 0.01 && (big.width() / b.width() - 2.0).abs() < 0.01);
        assert_eq!(outline(&set("O", 10.0), &fonts).unwrap().subpaths.len(), 2);
    }

    /// Each line's pieces are told from where they lie, whatever the
    /// lines stand on and however the lettering is placed.
    #[test]
    fn an_outline_is_told_apart_a_line_at_a_time() {
        let fonts = testing::fonts();
        let pieces = |words: &Lettering| object(words.clone(), &fonts, Color::BLACK).unwrap().path;
        let (him, ox) = (pieces(&set("HIM", 12.0)), pieces(&set("OB", 12.0)));
        let (him, ox) = (him.subpaths.len(), ox.subpaths.len());
        assert!(him >= 3 && ox >= 3 && him != ox);
        // A wavy line to set words along.
        let mut wavy = Path::new();
        wavy.move_to(pt(-40.0, 0.0));
        wavy.cubic_to(pt(-20.0, -20.0), pt(20.0, 20.0), pt(40.0, 0.0));
        let stands = [
            Baseline::Level,
            Baseline::Arc { radius: 70.0 },
            Baseline::Arc { radius: -70.0 },
            Baseline::Along {
                line: wavy.clone(),
                start: 0.1,
                end: None,
                flip: false,
            },
            Baseline::Along {
                line: wavy,
                start: 0.1,
                end: None,
                flip: true,
            },
        ];
        for baseline in stands {
            for turn in [0.0_f64, 90.0, 215.0] {
                let mut words = set("HIM\nOB\n\nHIM", 12.0);
                words.baseline = baseline.clone();
                words.placement = Transform::rotate(turn.to_radians()).then(Transform::translate(pt(30.0, -12.0)));
                let outline = pieces(&words);
                let lines = by_line(&words, &outline);
                // (The line with nothing on it is left out.)
                let counts: Vec<usize> = lines.iter().map(|line| line.subpaths.len()).collect();
                assert_eq!(counts, [him, ox, him], "{baseline:?}, turned {turn}");
                // In the order the outline has them.
                let again: Vec<_> = lines.iter().flat_map(|line| line.subpaths.clone()).collect();
                assert_eq!(again, outline.subpaths, "{baseline:?}, turned {turn}");
            }
        }
        // Of one line, it's whole.
        let one = set("HIM", 12.0);
        assert_eq!(by_line(&one, &pieces(&one)).len(), 1);
    }

    #[test]
    fn spacing_alignment_and_lines() {
        let fonts = testing::fonts();
        let plain = outline(&set("HI", 10.0), &fonts).unwrap().tight_bounds();
        let spaced = outline(
            &Lettering {
                letter_spacing: 3.0,
                ..set("HI", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        assert!(
            (spaced.width() - plain.width() - 3.0).abs() < 0.05,
            "{} from {}",
            spaced.width(),
            plain.width()
        );
        let from_start = outline(
            &Lettering {
                align: Align::Start,
                ..set("HI", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        let to_end = outline(
            &Lettering {
                align: Align::End,
                ..set("HI", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        assert!(from_start.min.x >= 0.0 && from_start.min.x < 1.5 && to_end.max.x <= 0.0 && to_end.max.x > -1.5);
        // A second line is a line's height below the first.
        let two = outline(
            &Lettering {
                line_spacing: 1.5,
                ..set("HI\nHI", 10.0)
            },
            &fonts,
        )
        .unwrap();
        assert_eq!(two.subpaths.len(), 4);
        let b = two.tight_bounds();
        assert!((b.height() - plain.height() - 15.0).abs() < 0.05, "{b:?}");
        // Spaces take room, and marks that mean something to XML are letters like any other.
        assert!(outline(&set("H I", 10.0), &fonts).unwrap().tight_bounds().width() > plain.width() + 2.0);
        assert!(outline(&set("<&>\"'", 10.0), &fonts).is_ok());
    }

    #[test]
    fn the_fonts_a_designs_lettering_names_that_arent_there_are_listed_once_each() {
        let fonts = testing::fonts();
        let mut design = crate::model::Design::new("t");
        let here = object(set("HI", 12.0), &fonts, Color::BLACK).unwrap();
        let family = here.lettering.as_ref().unwrap().font.clone();
        design.add(here.clone());
        assert!(missing(&design, &fonts).is_empty());
        // Set elsewhere, in fonts that aren't among these: twice in
        // one, once in another, and one made a shape since.
        for (gone, shape) in [
            ("Nowhere", false),
            ("Elsewhere", false),
            ("Nowhere", false),
            ("Lost", true),
        ] {
            let mut words = here.clone();
            words.lettering.as_mut().unwrap().font = gone.to_string();
            if shape {
                words.create_outlines();
            }
            design.add(words);
        }
        assert_eq!(missing(&design, &fonts), ["Nowhere", "Elsewhere"]);
        // With none at all, the one that was there is missing too.
        assert_eq!(
            missing(&design, &Fonts::new()),
            [family.as_str(), "Nowhere", "Elsewhere"]
        );
        // They sew all the same, as they were set.
        assert!(crate::plan::plan(&design).stitch_count() > 4 * 100);
    }

    #[test]
    fn whats_asked_for_that_cant_be_set_says_why() {
        let fonts = testing::fonts();
        assert_eq!(
            outline(&Lettering::new("HI", "Nowhere", 10.0), &fonts),
            Err(TextError::NoFont("Nowhere".into()))
        );
        assert_eq!(outline(&set("", 10.0), &fonts), Err(TextError::Blank));
        assert_eq!(outline(&set("   ", 10.0), &fonts), Err(TextError::Blank));
        assert_eq!(outline(&set("HI", 0.0), &fonts), Err(TextError::Size));
        assert_eq!(outline(&set("HI", f64::NAN), &fonts), Err(TextError::Size));
    }

    #[test]
    fn lettering_is_an_object_that_sews_and_can_be_set_again_where_its_been_put() {
        let fonts = testing::fonts();
        let mut design = crate::model::Design::new("t");
        let id = design.add(object(set("HI", 12.0), &fonts, Color::rgb(0, 0, 120)).unwrap());
        assert_eq!(design.object(id).unwrap().name, "HI");
        let sewn = plan(&design);
        assert!(
            sewn.stitch_count() > 150 && sewn.notes.is_empty(),
            "{}",
            sewn.stitch_count()
        );
        // Moved and turned, then its words changed: the new words are where the old ones were.
        let o = design.object_mut(id).unwrap();
        o.transform(Transform::rotate(std::f64::consts::FRAC_PI_2));
        o.transform(Transform::translate(pt(20.0, 5.0)));
        let before = o.bounds();
        assert!(before.height() > before.width(), "turned on its side: {before:?}");
        assert!(
            before.center().distance(pt(20.0 + before.width() / 2.0, 5.0)) < 0.5,
            "{before:?}"
        );
        o.lettering.as_mut().unwrap().text = "HIH".into();
        reset(o, &fonts).unwrap();
        let after: Rect = o.bounds();
        assert!((after.width() - before.width()).abs() < 1e-6 && after.height() > before.height() * 1.3);
        assert!(
            (after.center().y - before.center().y).abs() < 0.5,
            "still centred on the same place"
        );
        // Kept in the design's file, outline and all: it opens and sews with no font.
        // (A file keeps an outline to the thousandth of a millimetre.)
        let back = crate::model::Design::from_json(&design.to_json()).unwrap();
        assert_eq!(back.to_json(), design.to_json());
        assert_eq!(back.objects[0].lettering, design.objects[0].lettering);
        assert_eq!(plan(&back).stitch_count(), plan(&design).stitch_count());
        // An object that isn't lettering is left alone.
        let mut plain = Object::new(Path::line(pt(0.0, 0.0), pt(5.0, 0.0)), Stitch::Manual, Color::BLACK);
        reset(&mut plain, &Fonts::new()).unwrap();
        assert_eq!(plain.path, Path::line(pt(0.0, 0.0), pt(5.0, 0.0)));
    }
    #[test]
    fn letters_drawn_in_single_strokes_are_lines_sewn_as_one() {
        use crate::geom::{Segment, Subpath};
        use crate::model::Design;
        // A T as a single-line font holds it: each stroke an outline
        // that goes along it and back.
        let stroke = |a: Point, b: Point| Subpath {
            start: a,
            segments: vec![Segment::Line(b), Segment::Line(a)],
            closed: true,
        };
        let t = Path {
            subpaths: vec![stroke(pt(-5.0, 0.0), pt(5.0, 0.0)), stroke(pt(0.0, 0.0), pt(0.0, 12.0))],
        };
        let mut letter = Object::new(Path::new(), Stitch::Fill(FillStitch::default()), Color::BLACK);
        shape(&mut letter, t.clone());
        assert!(matches!(&letter.stitch, Stitch::Run(run) if run.joined));
        assert!(letter.path.subpaths.len() == 2 && letter.path.subpaths.iter().all(|s| !s.closed));
        // Bar and stem in one length of thread: no cut, and only half
        // the bar gone over twice.
        let mut design = Design::new("t");
        let id = design.add(letter.clone());
        let sewn = plan(&design);
        assert_eq!(sewn.stats().trims, 0);
        assert!(sewn.notes.is_empty());
        let thread: f64 = sewn.blocks[0].runs[0]
            .points
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .sum();
        assert!((thread - 27.0).abs() < 0.5, "{thread}");
        // Each on its own, there's a cut between them.
        if let Stitch::Run(run) = &mut design.object_mut(id).unwrap().stitch {
            run.joined = false;
        }
        assert_eq!(plan(&design).stats().trims, 1);
        // A stitch chosen for the lines is kept when they're set again...
        let mut bean = letter.clone();
        bean.stitch = Stitch::Run(RunStitch {
            bean: 3,
            ..RunStitch::default()
        });
        shape(&mut bean, t.clone());
        assert!(matches!(&bean.stitch, Stitch::Run(run) if run.bean == 3 && !run.joined));
        // ...and in a font of shapes again, the letters are a fill again.
        let block = Path::rect(Rect::new(pt(0.0, 0.0), pt(4.0, 12.0)));
        shape(&mut letter, block.clone());
        assert!(matches!(letter.stitch, Stitch::Fill(_)) && letter.path == block);
        // Shapes and strokes together are shapes.
        let mut mixed = t;
        mixed.subpaths.extend(block.subpaths.clone());
        let mut both = Object::new(Path::new(), Stitch::Fill(FillStitch::default()), Color::BLACK);
        shape(&mut both, mixed.clone());
        assert!(matches!(both.stitch, Stitch::Fill(_)) && both.path == mixed);
    }
    #[test]
    fn a_single_line_font_is_sewn_along_its_strokes() {
        use crate::model::Design;
        // Hershey Sans, each letter drawn in strokes (its license:
        // `testdata/hershey-sans-LICENSE.txt`).
        let mut fonts = testing::fonts();
        assert_eq!(
            fonts.add(include_bytes!("testdata/hershey-sans.ttf").to_vec()),
            vec!["Hershey Sans"]
        );
        // An upright stroke alone has no width, and is a letter still.
        let i = object(Lettering::new("I", "Hershey Sans", 15.0), &fonts, Color::BLACK).unwrap();
        assert!(matches!(&i.stitch, Stitch::Run(run) if run.joined));
        assert!(i.path.subpaths.len() == 1 && !i.path.subpaths[0].closed);
        assert!(
            i.bounds().height() > 9.0 && i.bounds().width() < 0.01,
            "{:?}",
            i.bounds()
        );

        let mut design = Design::new("t");
        let id = design.add(object(Lettering::new("HI", "Hershey Sans", 15.0), &fonts, Color::BLACK).unwrap());
        let longest = |design: &Design| {
            let sewn = plan(design);
            let runs = &sewn.blocks[0].runs;
            let longest = runs
                .iter()
                .flat_map(|r| r.points.windows(2).map(|w| w[0].distance(w[1])))
                .fold(0.0, f64::max);
            (runs.len(), longest)
        };
        // The H's three strokes are one length of thread, the I another;
        // and the stitches are a tenth of the letters' size, not the
        // cloth's 2.5 mm.
        let (runs, long) = longest(&design);
        assert_eq!(runs, 2);
        assert!(long < 1.5 + 1e-6 && long > 1.2, "{long}");
        // A length asked for is the length sewn; big letters are sewn
        // at the cloth's.
        if let Stitch::Run(run) = &mut design.object_mut(id).unwrap().stitch {
            run.length = Some(2.0);
        }
        let long = longest(&design).1;
        assert!(long < 2.0 + 1e-6 && long > 1.7, "{long}");
        let o = design.object_mut(id).unwrap();
        if let Stitch::Run(run) = &mut o.stitch {
            run.length = None;
        }
        o.lettering.as_mut().unwrap().size = 40.0;
        reset(o, &fonts).unwrap();
        let long = longest(&design).1;
        assert!(long < 2.5 + 1e-6 && long > 2.2, "{long}");
        // Set in a font of shapes instead, the letters are a fill again.
        let o = design.object_mut(id).unwrap();
        o.lettering.as_mut().unwrap().font = "Graduate".into();
        reset(o, &fonts).unwrap();
        assert!(matches!(o.stitch, Stitch::Fill(_)) && o.path.subpaths.iter().all(|s| s.closed));
    }

    #[test]
    fn letters_are_stretched_and_single_ones_given_more_room() {
        let fonts = testing::fonts();
        let from_start = |lettering: Lettering| {
            outline(
                &Lettering {
                    align: Align::Start,
                    ..lettering
                },
                &fonts,
            )
            .unwrap()
            .tight_bounds()
        };
        let plain = from_start(set("HI", 10.0));
        // Twice as wide and as tall as ever; half as tall and as wide.
        let wide = from_start(Lettering {
            stretch: (2.0, 1.0),
            ..set("HI", 10.0)
        });
        assert!((wide.width() / plain.width() - 2.0).abs() < 0.01 && (wide.height() - plain.height()).abs() < 0.01);
        let short = from_start(Lettering {
            stretch: (1.0, 0.5),
            ..set("HI", 10.0)
        });
        assert!((short.height() / plain.height() - 0.5).abs() < 0.01 && (short.width() - plain.width()).abs() < 0.01);
        assert!(short.max.y.abs() < 0.1, "still on its line: {short:?}");
        // The room added between letters is added as it's given, and
        // lines are as much further apart as the letters are taller.
        let spaced = |stretch| {
            from_start(Lettering {
                stretch,
                letter_spacing: 3.0,
                ..set("HI", 10.0)
            })
            .width()
        };
        assert!((spaced((2.0, 1.0)) - wide.width() - 3.0).abs() < 0.05);
        let two = from_start(Lettering {
            stretch: (1.0, 2.0),
            line_spacing: 1.5,
            ..set("HI\nHI", 10.0)
        });
        assert!((two.max.y - 30.0).abs() < 0.2, "{two:?}");

        // Room before one character: the I of the first line, then the
        // I of the second (a line break is a character too).
        let kerned = |at| {
            outline(
                &Lettering {
                    align: Align::Start,
                    kerning: vec![Kern { at, by: 2.0 }],
                    ..set("HI\nHI", 10.0)
                },
                &fonts,
            )
            .unwrap()
        };
        let both = from_start(set("HI\nHI", 10.0));
        let widths = |path: &Path| {
            let line = |top: bool| {
                let own: Vec<_> = path
                    .subpaths
                    .iter()
                    .filter(|s| (Rect::of(&s.flatten(0.01)).max.y < 1.0) == top)
                    .cloned()
                    .collect();
                Path { subpaths: own }.tight_bounds().width()
            };
            (line(true), line(false))
        };
        let (first, second) = widths(&kerned(1));
        assert!((first - both.width() - 2.0).abs() < 0.05 && (second - both.width()).abs() < 0.05);
        let (first, second) = widths(&kerned(4));
        assert!((first - both.width()).abs() < 0.05 && (second - both.width() - 2.0).abs() < 0.05);
        // Less room, too; and none for a character that isn't there.
        let closer = outline(
            &Lettering {
                align: Align::Start,
                kerning: vec![Kern { at: 1, by: -0.5 }, Kern { at: 99, by: 5.0 }],
                ..set("HI", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        assert!((closer.width() - plain.width() + 0.5).abs() < 0.05);
    }

    #[test]
    fn a_family_with_no_bold_or_italic_is_made_bolder_and_slanted() {
        let fonts = testing::fonts();
        assert_eq!(fonts.own("Graduate", true, true), (false, false));
        let plain = outline(&set("I", 10.0), &fonts).unwrap();
        let b = plain.tight_bounds();
        // Slanted: the foot stays where it was and the head goes right,
        // a fifth of the letter's height.
        let slanted = outline(
            &Lettering {
                italic: true,
                ..set("I", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        assert!((slanted.min.x - b.min.x).abs() < 0.05 && (slanted.max.y - b.max.y).abs() < 0.01);
        assert!(
            (slanted.max.x - b.max.x - 0.2 * b.height()).abs() < 0.05,
            "{slanted:?} from {b:?}"
        );
        // On a second line as on the first: each from its own foot.
        let two = outline(
            &Lettering {
                italic: true,
                ..set("I\nI", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        assert!((two.width() - slanted.width()).abs() < 0.01);

        // Bolder: a fiftieth of the size thicker all round, a ring's
        // hole kept and narrower.
        let bold = |text: &str| {
            outline(
                &Lettering {
                    bold: true,
                    ..set(text, 10.0)
                },
                &fonts,
            )
            .unwrap()
        };
        let thick = bold("I").tight_bounds();
        assert!(
            (thick.width() - b.width() - 0.4).abs() < 0.05 && (thick.height() - b.height() - 0.4).abs() < 0.05,
            "{thick:?} {b:?}"
        );
        let covers = |path: &Path, rule| Area::from_path(path, rule, 0.01).area();
        let (o, ring) = (outline(&set("O", 10.0), &fonts).unwrap(), bold("O"));
        assert_eq!(ring.subpaths.len(), 2);
        assert!(covers(&ring, FillRule::NonZero) > covers(&o, FillRule::NonZero) * 1.15);
        assert!((covers(&ring, FillRule::NonZero) - covers(&ring, FillRule::EvenOdd)).abs() < 0.01);
        // And its letters that much further apart, to stay as clear.
        let (hi, thick) = (outline(&set("HI", 10.0), &fonts).unwrap(), bold("HI"));
        assert_eq!(thick.subpaths.len(), 2);
        assert!((thick.tight_bounds().width() - hi.tight_bounds().width() - 0.8).abs() < 0.08);

        // A font of single lines has nothing to make thicker.
        let mut fonts = fonts;
        fonts.add(include_bytes!("testdata/hershey-sans.ttf").to_vec());
        let lines = |bold| {
            let lettering = Lettering {
                bold,
                ..Lettering::new("HI", "Hershey Sans", 15.0)
            };
            object(lettering, &fonts, Color::BLACK).unwrap()
        };
        assert!(matches!(&lines(true).stitch, Stitch::Run(run) if run.joined));
        assert_eq!(lines(true).path.subpaths.len(), lines(false).path.subpaths.len());
    }

    #[test]
    fn lettering_bends_round_a_circle() {
        let fonts = testing::fonts();
        let round = |text: &str, radius: f64, align| {
            outline(
                &Lettering {
                    baseline: Baseline::Arc { radius },
                    align,
                    ..set(text, 10.0)
                },
                &fonts,
            )
            .unwrap()
        };
        let cap = outline(&set("H", 10.0), &fonts).unwrap().tight_bounds().height();
        // Over the top of a circle 30 mm round a middle 30 mm below:
        // feet on the circle, heads away from it.
        let over = round("HHHHHHH", 30.0, Align::Middle);
        assert_eq!(over.subpaths.len(), 7);
        let from = |path: &Path, middle: Point| {
            let far: Vec<f64> = path
                .flatten(0.01)
                .iter()
                .flat_map(|f| &f.points)
                .map(|p| p.distance(middle))
                .collect();
            (
                far.iter().copied().fold(f64::INFINITY, f64::min),
                far.iter().copied().fold(0.0, f64::max),
            )
        };
        let (near, far) = from(&over, pt(0.0, 30.0));
        assert!(
            (near - 30.0).abs() < 0.05 && far > 30.0 + cap && far < 30.0 + cap + 0.4,
            "{near} to {far}"
        );
        // The same to both sides of where it's set, and its top there.
        let b = over.tight_bounds();
        assert!(b.center().x.abs() < 0.05 && (b.min.y + cap).abs() < 0.3, "{b:?}");
        // Each letter keeps its shape: as long round as an H is.
        let long = |s: &crate::geom::Subpath| crate::geom::polyline::length(&s.flatten(0.001));
        let h = long(&outline(&set("H", 10.0), &fonts).unwrap().subpaths[0]);
        assert!(over.subpaths.iter().all(|s| (long(s) - h).abs() < 0.01));
        // From its start, it's all to the right of there; to its end, left.
        assert!(round("HHHH", 30.0, Align::Start).tight_bounds().min.x > -0.5);
        assert!(round("HHHH", 30.0, Align::End).tight_bounds().max.x < 0.5);

        // Round the bottom of a circle above: feet on it still, heads in.
        let under = round("HHHHHHH", -30.0, Align::Middle);
        let (near, far) = from(&under, pt(0.0, -30.0));
        assert!(
            near < 30.0 - cap + 0.1 && near > 30.0 - cap - 0.2 && far > 30.0 && far < 30.4,
            "{near} to {far}"
        );
        let b = under.tight_bounds();
        assert!(b.center().x.abs() < 0.05 && b.max.y > 0.0 && b.max.y < 0.4, "{b:?}");

        // A second line is on a circle inside the first, a line's
        // height in; and takes up more of its circle.
        let two = round("HHH\nHHH", 60.0, Align::Middle);
        let lines: Vec<Path> = [0..3, 3..6]
            .into_iter()
            .map(|of| Path {
                subpaths: two.subpaths[of].to_vec(),
            })
            .collect();
        let (near, _) = from(&lines[1], pt(0.0, 60.0));
        assert!((near - 48.0).abs() < 0.05, "{near}");
        let turned = |line: &Path| {
            let last = Rect::of(&line.subpaths[2].flatten(0.01)).center();
            last.x.atan2(60.0 - last.y)
        };
        assert!(
            turned(&lines[1]) > turned(&lines[0]) * 1.2,
            "{} {}",
            turned(&lines[1]),
            turned(&lines[0])
        );
    }

    #[test]
    fn lettering_goes_along_a_line() {
        let fonts = testing::fonts();
        let on = |text: &str, line: Path, start: f64, end: Option<f64>, flip: bool, align| {
            outline(
                &Lettering {
                    baseline: Baseline::Along { line, start, end, flip },
                    align,
                    ..set(text, 10.0)
                },
                &fonts,
            )
            .unwrap()
        };
        let level = Path::line(pt(0.0, 0.0), pt(100.0, 0.0));
        let plain = outline(
            &Lettering {
                align: Align::Start,
                ..set("HIH", 10.0)
            },
            &fonts,
        )
        .unwrap()
        .tight_bounds();
        // Along a level line it's as it would be with none, from where
        // along the line it's told to start (or be centred on).
        let b = on("HIH", level.clone(), 0.25, None, false, Align::Start).tight_bounds();
        assert!(
            (b.min.x - 25.0 - plain.min.x).abs() < 0.01 && (b.width() - plain.width()).abs() < 0.01,
            "{b:?}"
        );
        assert!((b.max.y - plain.max.y).abs() < 0.01 && (b.height() - plain.height()).abs() < 0.01);
        let b = on("HIH", level.clone(), 0.5, None, false, Align::Middle).tight_bounds();
        assert!((b.center().x - 50.0).abs() < 0.3, "{b:?}");
        // On its other side it hangs under the line, read the other way.
        let b = on("HIH", level.clone(), 0.25, None, true, Align::Start).tight_bounds();
        assert!(
            (b.max.x - 25.0 + plain.min.x).abs() < 0.01 && b.min.y > -0.1 && b.max.y > 6.0,
            "{b:?}"
        );
        // Spread from one place to another, it starts and ends at them.
        let b = on("HIH", level.clone(), 0.2, Some(0.8), false, Align::Middle).tight_bounds();
        assert!((b.min.x - 20.0).abs() < 0.01 && (b.max.x - 80.0).abs() < 0.01, "{b:?}");
        let b = on("HIH", level.clone(), 0.2, Some(0.8), true, Align::Middle).tight_bounds();
        assert!(
            (b.min.x - 20.0).abs() < 0.01 && (b.max.x - 80.0).abs() < 0.01 && b.min.y > -0.1,
            "{b:?}"
        );
        // Past the end of the line it goes straight on.
        let b = on("HIHIHIH", level.clone(), 0.9, None, false, Align::Start).tight_bounds();
        assert!(b.max.x > 120.0 && (b.max.y - plain.max.y).abs() < 0.01, "{b:?}");
        // A second line of text is beneath the first.
        let b = on("HIH\nHIH", level, 0.25, None, false, Align::Start).tight_bounds();
        assert!(
            (b.max.y - 12.0).abs() < 0.1 && (b.min.x - 25.0 - plain.min.x).abs() < 0.01,
            "{b:?}"
        );

        // Down a line that goes down, it's read downwards, its heads to
        // the right.
        let down = on(
            "HIH",
            Path::line(pt(0.0, 0.0), pt(0.0, 100.0)),
            0.0,
            None,
            false,
            Align::Start,
        )
        .tight_bounds();
        assert!((down.height() - plain.width()).abs() < 0.01 && (down.width() - plain.height()).abs() < 0.01);
        assert!(down.min.x > -0.1 && down.min.y > 0.0, "{down:?}");

        // Round a ring it goes on past where the ring starts and ends,
        // every letter standing on the ring.
        let ring = Path::circle(pt(0.0, 0.0), 20.0);
        let round = on("HIHIHIHIH", ring.clone(), 0.95, None, false, Align::Start);
        assert_eq!(round.subpaths.len(), 9);
        let far: Vec<f64> = round
            .flatten(0.01)
            .iter()
            .flat_map(|f| &f.points)
            .map(|p| p.distance(pt(0.0, 0.0)))
            .collect();
        let (near, far) = (
            far.iter().copied().fold(f64::INFINITY, f64::min),
            far.iter().copied().fold(0.0, f64::max),
        );
        let inside = far < 20.5;
        assert!(
            if inside {
                near > 11.0 && far > 19.9
            } else {
                near > 19.9 && near < 20.1 && far < 29.0
            },
            "{near} to {far}"
        );
        // Spread from three quarters round to a quarter round, it
        // crosses the ring's start.
        let across = on("HIHIH", ring, 0.75, Some(0.25), false, Align::Start);
        let quarter = |p: Point| p.x.atan2(p.y);
        let at: Vec<f64> = across
            .subpaths
            .iter()
            .map(|s| quarter(Rect::of(&s.flatten(0.01)).center()))
            .collect();
        assert_eq!(at.len(), 5);
        assert!(at.windows(2).all(|w| (w[1] - w[0]).abs() > 0.3), "{at:?}");

        // A line of no length is no line: the lettering is level.
        let none = on(
            "HIH",
            Path::line(pt(5.0, 5.0), pt(5.0, 5.0)),
            0.0,
            None,
            false,
            Align::Start,
        )
        .tight_bounds();
        assert!((none.min.x - plain.min.x).abs() < 0.01 && (none.width() - plain.width()).abs() < 0.01);
    }

    #[cfg(feature = "system-fonts")]
    #[test]
    fn fonts_are_found_in_a_folder_and_on_the_computer() {
        // The fonts Broidy offers, in the repository's `fonts/`.
        let mut fonts = Fonts::new();
        assert_eq!(fonts.first_of(&["Graduate"]), None);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fonts");
        let found = fonts.add_folder(&folder);
        assert!(found.len() >= 17, "{found:?}");
        assert!(fonts.has("Graduate") && fonts.has("Bebas Neue") && fonts.has("Hershey Sans"));
        // (Twice over they aren't new.)
        assert!(fonts.add_folder(&folder).is_empty());
        assert_eq!(fonts.first_of(&["Nowhere", "Graduate"]).as_deref(), Some("Graduate"));
        assert_eq!(fonts.first_of(&["Nowhere"]), fonts.families().into_iter().next());
        // Words are set from a font read that way as from one handed over.
        let words = Lettering::new("HI", "Graduate", 10.0);
        let read = outline(&words, &fonts).unwrap();
        let given = outline(&words, &testing::fonts()).unwrap();
        assert_eq!(read.to_svg(3), given.to_svg(3));
        // The computer's own, where it's known to have some.
        let system = fonts.add_system();
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            assert!(!system.is_empty());
            let family = system[0].clone();
            assert!(fonts.has(&family) && !found.contains(&family));
        }
    }

    #[test]
    fn lettering_keeps_only_what_isnt_plain() {
        let plain = serde_json::to_string(&set("HI", 10.0)).unwrap();
        for key in ["bold", "italic", "stretch", "kerning", "baseline"] {
            assert!(!plain.contains(key), "{plain}");
        }
        assert_eq!(serde_json::from_str::<Lettering>(&plain).unwrap(), set("HI", 10.0));
        let fancy = Lettering {
            bold: true,
            italic: true,
            stretch: (1.5, 0.8),
            kerning: vec![Kern { at: 1, by: -0.3 }],
            baseline: Baseline::Along {
                line: Path::line(pt(0.0, 0.0), pt(40.0, 10.0)),
                start: 0.1,
                end: Some(0.9),
                flip: true,
            },
            ..set("HI", 10.0)
        };
        let kept = serde_json::to_string(&fancy).unwrap();
        assert_eq!(serde_json::from_str::<Lettering>(&kept).unwrap(), fancy);
        let round = Lettering {
            baseline: Baseline::Arc { radius: -25.0 },
            ..set("HI", 10.0)
        };
        let kept = serde_json::to_string(&round).unwrap();
        assert!(kept.contains(r#""baseline":{"kind":"arc","radius":-25.0}"#), "{kept}");
        assert_eq!(serde_json::from_str::<Lettering>(&kept).unwrap(), round);
    }

    #[test]
    fn a_part_of_the_line_words_are_along_is_found_on_the_cloth_and_back() {
        let along = |flip: bool| Lettering {
            baseline: Baseline::Along {
                line: Path::line(pt(0.0, 0.0), pt(60.0, 0.0)),
                start: 0.0,
                end: None,
                flip,
            },
            placement: Transform::translate(pt(5.0, 20.0)),
            ..set("HI", 10.0)
        };
        let near = |a: Point, b: Point| a.distance(b) < 1e-9;
        // A quarter of the way along, where its placement puts the line:
        // the words read on along it, the letters standing above it.
        let stand = stand_along(&along(false), 0.25).unwrap();
        assert!(near(stand.at, pt(20.0, 20.0)), "{stand:?}");
        assert!(
            near(stand.reads, pt(1.0, 0.0)) && near(stand.up, pt(0.0, -1.0)),
            "{stand:?}"
        );
        // On its other side it's the same place, read the other way.
        let stand = stand_along(&along(true), 0.25).unwrap();
        assert!(near(stand.at, pt(20.0, 20.0)), "{stand:?}");
        assert!(
            near(stand.reads, pt(-1.0, 0.0)) && near(stand.up, pt(0.0, 1.0)),
            "{stand:?}"
        );
        // And back: the part nearest a place, and how far off the line
        // it is on the letters' side.
        let (part, off) = part_along(&along(false), pt(35.0, 16.0)).unwrap();
        assert!((part - 0.5).abs() < 1e-9 && (off - 4.0).abs() < 1e-9, "{part} {off}");
        let (part, off) = part_along(&along(true), pt(35.0, 16.0)).unwrap();
        assert!((part - 0.5).abs() < 1e-9 && (off + 4.0).abs() < 1e-9, "{part} {off}");
        // Past an end of it, it's the end.
        assert_eq!(part_along(&along(false), pt(90.0, 20.0)).unwrap().0, 1.0);
        // Words that aren't along a line have neither.
        assert!(stand_along(&set("HI", 10.0), 0.5).is_none());
        assert!(part_along(&set("HI", 10.0), pt(0.0, 0.0)).is_none());
    }

    #[test]
    fn words_typed_along_a_ring_start_where_its_clicked_and_stand_outside_it() {
        let fonts = testing::fonts();
        // A ring 40 mm across about the middle, clicked at its top; and
        // the same ring drawn the other way round.
        let ring = Path::circle(pt(0.0, 0.0), 20.0);
        let back = Path {
            subpaths: vec![ring.subpaths[0].reversed()],
        };
        for path in [ring, back] {
            let (baseline, far) = baseline_at(&path, pt(0.0, -20.5)).unwrap();
            assert!((far - 0.5).abs() < 0.01, "{far}");
            let words = Lettering {
                align: Align::Start,
                baseline,
                ..set("HI", 8.0)
            };
            let stand = carets(&words, &fonts).unwrap();
            // The first caret is where it was clicked, across the ring
            // (its foot as far under the line as letters hang) with its
            // head further out; the words go on to the right of there,
            // round the way a clock's hands go.
            let first = stand[0];
            assert!(first.foot.x.abs() < 0.05 && first.head.x.abs() < 0.05, "{first:?}");
            assert!(
                (-20.0..-17.0).contains(&first.foot.y) && first.head.y < -24.0,
                "{first:?}"
            );
            assert!(stand[2].foot.x > 5.0 && stand[2].foot.y < 0.0, "{stand:?}");
            let round = outline(&words, &fonts).unwrap().tight_bounds();
            assert!(round.min.y < -24.0 && round.min.x > -2.0, "{round:?}");
        }
        // Of two lines, the one nearer; and none of a path with no line.
        let mut two = Path::line(pt(0.0, 0.0), pt(10.0, 0.0));
        two.subpaths.extend(Path::line(pt(0.0, 5.0), pt(20.0, 5.0)).subpaths);
        let (baseline, _) = baseline_at(&two, pt(15.0, 4.0)).unwrap();
        assert_eq!(
            baseline,
            Baseline::Along {
                line: Path::line(pt(0.0, 5.0), pt(20.0, 5.0)),
                start: 0.75,
                end: None,
                flip: false,
            }
        );
        assert_eq!(baseline_at(&Path::new(), pt(0.0, 0.0)), None);
    }

    #[test]
    fn capitals_are_measured_as_a_share_of_the_fonts_size() {
        let fonts = testing::fonts();
        let tall = capitals("Graduate", &fonts);
        assert!((0.6..0.8).contains(&tall), "{tall}");
        // Set at a size that makes them so tall, they're that tall.
        let round = outline(&set("H", 8.0 / tall), &fonts).unwrap().tight_bounds();
        assert!((round.height() - 8.0).abs() < 1e-6, "{round:?}");
        // What most fonts' are, of a family that isn't there.
        assert_eq!(capitals("Nowhere", &fonts), 0.7);
    }

    #[test]
    fn room_before_a_character_is_asked_and_given() {
        let mut words = set("HIM", 10.0);
        assert_eq!(words.kern(1), 0.0);
        words.set_kern(2, 0.754);
        words.set_kern(1, -1.5);
        assert_eq!(words.kerning, vec![Kern { at: 1, by: -1.5 }, Kern { at: 2, by: 0.75 }]);
        assert_eq!((words.kern(1), words.kern(2)), (-1.5, 0.75));
        // Given again, it's in place of what there was; next to none
        // takes it away, and the first character has none to take.
        words.set_kern(2, 0.3);
        words.set_kern(1, 0.004);
        words.set_kern(0, 2.0);
        assert_eq!(words.kerning, vec![Kern { at: 2, by: 0.3 }]);
    }

    #[test]
    fn what_its_placement_made_of_its_size_is_taken_into_the_lettering() {
        let fonts = testing::fonts();
        let near = |a: &Path, b: &Path| {
            let (a, b) = (a.tight_bounds(), b.tight_bounds());
            a.min.distance(b.min) < 1e-4 && a.max.distance(b.max) < 1e-4
        };
        // Where it's only been moved and turned, there's nothing to take.
        let mut words = set("HI\nYOU", 10.0);
        words.letter_spacing = 0.4;
        words.kerning = vec![Kern { at: 1, by: 1.0 }];
        words.placement = Transform::rotate(0.5).then(Transform::translate(pt(12.0, -7.0)));
        assert!(!words.take_size());

        // Made twice as large, it's a font twice the size with twice
        // the room between its letters, where and as it was.
        words.placement = words.placement.then(Transform::scale(2.0, 2.0).about(pt(3.0, 4.0)));
        let before = outline(&words, &fonts).unwrap();
        assert!(words.take_size());
        assert_eq!(
            (words.size, words.letter_spacing, words.stretch),
            (20.0, 0.8, (1.0, 1.0))
        );
        assert_eq!(words.kerning, vec![Kern { at: 1, by: 2.0 }]);
        assert!((words.placement.mean_scale() - 1.0).abs() < 1e-9);
        assert!(near(&outline(&words, &fonts).unwrap(), &before));
        assert!(!words.take_size());

        // Round an arc, the arc is as much larger; along a line, the
        // line is.
        for baseline in [
            Baseline::Arc { radius: 30.0 },
            Baseline::Along {
                line: Path::line(pt(0.0, 0.0), pt(40.0, 10.0)),
                start: 0.2,
                end: None,
                flip: false,
            },
        ] {
            let mut round = Lettering {
                baseline,
                placement: Transform::scale(1.5, 1.5).then(Transform::translate(pt(5.0, 5.0))),
                ..set("HIM", 10.0)
            };
            let before = outline(&round, &fonts).unwrap();
            assert!(round.take_size());
            assert_eq!(round.size, 15.0);
            match &round.baseline {
                Baseline::Arc { radius } => assert_eq!(*radius, 45.0),
                Baseline::Along { line, .. } => assert_eq!(*line, Path::line(pt(0.0, 0.0), pt(60.0, 15.0))),
                Baseline::Level => unreachable!(),
            }
            assert!(near(&outline(&round, &fonts).unwrap(), &before));
        }

        // Stretched one way, its letters are that much wider: the font
        // stays the size it was. Turned over too, it still reads as in
        // a mirror.
        let mut wide = set("HIM", 10.0);
        wide.letter_spacing = 0.5;
        wide.placement = Transform::scale(-1.5, 1.0).then(Transform::rotate(0.3));
        let before = outline(&wide, &fonts).unwrap();
        assert!(wide.take_size());
        assert_eq!((wide.size, wide.stretch, wide.letter_spacing), (10.0, (1.5, 1.0), 0.75));
        assert!(wide.placement.determinant() < 0.0);
        assert!(near(&outline(&wide, &fonts).unwrap(), &before));

        // Past the sizes there are, it's left as it is.
        let mut huge = set("HI", 400.0);
        huge.placement = Transform::scale(2.0, 2.0);
        assert!(!huge.take_size());
        assert_eq!((huge.size, huge.placement), (400.0, Transform::scale(2.0, 2.0)));
    }

    /// Broidy's own fonts drawn in single lines, as the app and agents
    /// are given them (their licenses are in the repository's
    /// `fonts/licenses`), with Graduate, a font of outlines: and the
    /// families of the single-line ones.
    fn with_line_fonts() -> (Fonts, Vec<String>) {
        let mut fonts = testing::fonts();
        let mut lines = Vec::new();
        for file in [
            include_bytes!("../../../fonts/hershey-sans.ttf").as_slice(),
            include_bytes!("../../../fonts/hershey-script.ttf").as_slice(),
            include_bytes!("../../../fonts/ems-allure.ttf").as_slice(),
            include_bytes!("../../../fonts/ems-readability.ttf").as_slice(),
            include_bytes!("../../../fonts/ems-tech.ttf").as_slice(),
            include_bytes!("../../../fonts/relief-singleline.ttf").as_slice(),
        ] {
            lines.extend(fonts.add(file.to_vec()));
        }
        assert_eq!(lines.len(), 6, "{lines:?}");
        (fonts, lines)
    }

    /// Words of nothing but straight strokes, each of which, alone, has
    /// no width (an upright stroke) or no height (a level one).
    const STRAIGHT: [&str; 15] = [
        "I", "l", "1", "|", "-", "_", ".", "I I", "- -", "l-l", "III", "|||", "---", "I\nI", "-\n-",
    ];

    /// What's wrong with an object as it's sewn alone in a design: its
    /// box no box, nothing sewn, a stitch that's no number, what's sewn
    /// somewhere else than its outline (of what's sewn along its lines),
    /// or what the checks find that it can't be sewn for.
    fn faults(object: &Object) -> Vec<String> {
        use crate::checks::{Problem, Severity, check};
        let mut faults = Vec::new();
        let round = object.bounds();
        let finite = [round.min.x, round.min.y, round.max.x, round.max.y]
            .iter()
            .all(|v| v.is_finite());
        if round.is_empty() || !finite || round.width().max(round.height()) < 0.05 {
            faults.push(format!("its outline is {round:?}"));
        }
        // (In a hoop that holds the largest of them.)
        let mut design = Design::new("t");
        design.hoop = crate::model::Hoop {
            width: 1000.0,
            height: 1000.0,
        };
        let id = design.add(object.clone());
        let sewn = plan(&design);
        if sewn.stitch_count() == 0 {
            faults.push("nothing is sewn".into());
        }
        let points = (sewn.blocks.iter().flat_map(|b| &b.runs)).flat_map(|r| &r.points);
        if points.clone().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
            faults.push("a stitch is no number".into());
        }
        // (A curve is sewn in straight stitches across it.)
        if matches!(object.stitch, Stitch::Run(_)) && sewn.stitch_count() > 0 {
            let extent = sewn.extent_of(&[id]);
            if extent.min.distance(round.min) > 0.75 || extent.max.distance(round.max) > 0.75 {
                faults.push(format!("sewn over {extent:?}, drawn over {round:?}"));
            }
        }
        for note in &sewn.notes {
            faults.push(format!("the plan says {note:?}"));
        }
        for issue in check(&design, &sewn) {
            if issue.severity == Severity::Error || matches!(issue.problem, Problem::Planner(_)) {
                faults.push(format!("{:?}", issue.problem));
            }
        }
        faults
    }

    #[test]
    fn a_lone_straight_stroke_in_a_single_line_font_is_lettering_like_any_other() {
        let (fonts, lines) = with_line_fonts();
        let mut wrong: Vec<String> = Vec::new();
        for family in lines.iter().map(String::as_str).chain(["Graduate"]) {
            let single = family != "Graduate";
            for words in STRAIGHT {
                let said = format!("{words:?} in {family}");
                let words = Lettering::new(words, family, 10.0);
                // Set in the font itself, or where it hasn't the letter,
                // in another of the fonts: never left out.
                match stand_ins(&words, &fonts) {
                    Ok(stand) if stand.iter().all(|s| s.font.is_some()) => {}
                    other => wrong.push(format!("{said}: what stands in, {other:?}")),
                }
                let object = match object(words.clone(), &fonts, Color::BLACK) {
                    Ok(object) => object,
                    Err(e) => {
                        wrong.push(format!("{said}: not set, {e}"));
                        continue;
                    }
                };
                // In a single-line font, lines sewn along as one; in
                // another, a shape to fill.
                let along = matches!(&object.stitch, Stitch::Run(run) if run.joined)
                    && object.path.subpaths.iter().all(|s| !s.closed);
                if single && stand_ins(&words, &fonts).is_ok_and(|s| s.is_empty()) && !along {
                    wrong.push(format!("{said}: sewn as {:?}", object.stitch.kind()));
                }
                if !single && !matches!(object.stitch, Stitch::Fill(_)) {
                    wrong.push(format!("{said}: sewn as {:?}", object.stitch.kind()));
                }
                // (A dot shorter than the shortest stitch isn't sewn, as
                // no mark that short is: twice the size, it is.)
                let long = object
                    .path
                    .flatten(FINE)
                    .iter()
                    .map(|f| polyline::length(&f.points))
                    .sum::<f64>();
                let dot = long < Design::new("t").settings.min_stitch;
                let mut found = faults(&object);
                if dot {
                    found.retain(|f| f != "nothing is sewn");
                    let twice = Lettering {
                        size: 20.0,
                        ..words.clone()
                    };
                    match super::object(twice, &fonts, Color::BLACK) {
                        Ok(twice) => found.extend(faults(&twice).into_iter().map(|f| format!("at 20 mm, {f}"))),
                        Err(e) => found.push(format!("at 20 mm not set, {e}")),
                    }
                }
                wrong.extend(found.into_iter().map(|f| format!("{said}: {f}")));
                // A box for each letter, as tall as its line and as wide
                // as the letter, with room both ways (a twentieth of the
                // size at least); a caret before each character and after
                // each line.
                let boxes = letters(&words, &fonts).unwrap_or_default();
                let marks = words.text.chars().filter(|c| !c.is_whitespace()).count();
                let roomy = |b: &LetterBox| {
                    let (across, up) = (b.corners[0].distance(b.corners[1]), b.corners[0].distance(b.corners[3]));
                    across >= 0.5 - 1e-9
                        && up >= 0.5 - 1e-9
                        && b.corners.iter().all(|c| c.x.is_finite() && c.y.is_finite())
                };
                if boxes.len() != marks || !boxes.iter().all(roomy) {
                    wrong.push(format!("{said}: its letters are {boxes:?}"));
                }
                let stand = carets(&words, &fonts).unwrap_or_default();
                if stand.len() != words.text.chars().count() + 1 || !stand.iter().all(|c| c.foot.distance(c.head) > 1.0)
                {
                    wrong.push(format!("{said}: its carets are {stand:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn what_the_thread_does_between_straight_strokes_is_done_where_it_crosses_between_them() {
        let (fonts, lines) = with_line_fonts();
        let mut wrong: Vec<String> = Vec::new();
        for family in lines.iter().map(String::as_str).chain(["Graduate"]) {
            for text in ["- -", "--", "I I", "II", "l-l", "I\nI", "-\n-", "|\n-"] {
                let said = format!("{text:?} in {family}");
                // (Sewn straight on from one letter to the next, unless
                // something else is asked.)
                let cuts = |link: Option<Link>| {
                    let mut words = Lettering::new(text, family, 10.0);
                    words.link(0, link);
                    let object = object(words, &fonts, Color::BLACK).ok()?;
                    let mut design = Design::new("t");
                    design.settings.connect = 30.0;
                    design.add(object);
                    let sewn = plan(&design);
                    Some((sewn.blocks[0].runs.len(), sewn.blocks[0].cuts()))
                };
                // Cut after the first letter: in two lengths of thread.
                match (cuts(None), cuts(Some(Link::Trim))) {
                    (Some((1, 0)), Some((2, 1))) => {}
                    other => wrong.push(format!("{said}: without a cut and with one asked for, {other:?}")),
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_lone_straight_stroke_is_set_every_way_lettering_is_and_kept_and_taken_apart() {
        use crate::formats::{self, Format};
        use crate::io::{SvgOptions, design_from_svg, design_to_svg};
        use crate::model::SatinStitch;
        let (fonts, lines) = with_line_fonts();
        let mut wrong: Vec<String> = Vec::new();
        // Set, and sewn alone: what's wrong with it said in `wrong`.
        fn set_up(wrong: &mut Vec<String>, fonts: &Fonts, said: &str, words: Lettering) -> Option<Object> {
            match object(words, fonts, Color::BLACK) {
                Ok(object) => {
                    wrong.extend(faults(&object).into_iter().map(|f| format!("{said}: {f}")));
                    Some(object)
                }
                Err(e) => {
                    wrong.push(format!("{said}: not set, {e}"));
                    None
                }
            }
        }
        let along = |line: Path, end: Option<f64>| Baseline::Along {
            line,
            start: 0.2,
            end,
            flip: false,
        };
        for family in lines.iter().map(String::as_str).chain(["Graduate"]) {
            for text in ["I", "-", "l-l", "I I", "I\n-"] {
                let plain = Lettering::new(text, family, 10.0);
                let tall = |object: &Object| object.bounds().height();
                // Of any size: as much larger as it's set.
                let sizes: Vec<Option<Object>> = [4.0, 10.0, 40.0, 200.0]
                    .iter()
                    .map(|&size| {
                        let words = Lettering { size, ..plain.clone() };
                        set_up(&mut wrong, &fonts, &format!("{text:?} in {family} at {size} mm"), words)
                    })
                    .collect();
                if let (Some(small), Some(large)) = (&sizes[1], &sizes[2])
                    && (tall(large) / tall(small) - 4.0).abs() > 0.05
                {
                    wrong.push(format!(
                        "{text:?} in {family}: 40 mm is {} as tall as 10",
                        tall(large) / tall(small)
                    ));
                }
                // Spaced, slanted, made bolder, stretched, kerned.
                let mut kerned = plain.clone();
                kerned.set_kern(1, 1.5);
                let mut ways = vec![
                    (
                        "spaced",
                        Lettering {
                            letter_spacing: 2.0,
                            line_spacing: 2.0,
                            ..plain.clone()
                        },
                    ),
                    (
                        "close",
                        Lettering {
                            letter_spacing: -1.0,
                            line_spacing: 0.6,
                            ..plain.clone()
                        },
                    ),
                    (
                        "slanted and bold",
                        Lettering {
                            italic: true,
                            bold: true,
                            ..plain.clone()
                        },
                    ),
                    (
                        "stretched",
                        Lettering {
                            stretch: (2.0, 0.5),
                            ..plain.clone()
                        },
                    ),
                    ("kerned", kerned),
                ];
                // Aligned each way; round an arc over and under; along a
                // line, spread along it, round a ring.
                for (name, align) in [("from its start", Align::Start), ("from its end", Align::End)] {
                    ways.push((name, Lettering { align, ..plain.clone() }));
                }
                ways.extend([
                    (
                        "over an arc",
                        Lettering {
                            baseline: Baseline::Arc { radius: 30.0 },
                            ..plain.clone()
                        },
                    ),
                    (
                        "under an arc",
                        Lettering {
                            baseline: Baseline::Arc { radius: -30.0 },
                            ..plain.clone()
                        },
                    ),
                    (
                        "along a line",
                        Lettering {
                            baseline: along(Path::line(pt(0.0, 0.0), pt(60.0, 10.0)), None),
                            ..plain.clone()
                        },
                    ),
                    (
                        "spread along a line",
                        Lettering {
                            baseline: along(Path::line(pt(0.0, 0.0), pt(60.0, 10.0)), Some(0.8)),
                            ..plain.clone()
                        },
                    ),
                    (
                        "round a ring",
                        Lettering {
                            baseline: along(Path::circle(pt(0.0, 0.0), 20.0), None),
                            ..plain.clone()
                        },
                    ),
                ]);
                for (way, words) in ways {
                    let said = format!("{text:?} in {family}, {way}");
                    let Some(set) = set_up(&mut wrong, &fonts, &said, words) else {
                        continue;
                    };
                    // Taken apart, each of its letters is lettering of
                    // its own letter, stood as it stood.
                    if !matches!(text, "I" | "-" | "I I") {
                        continue;
                    }
                    match letter_shapes(&set, &fonts) {
                        Ok(pieces) if pieces.iter().all(|piece| piece.outlined.is_some()) => {}
                        Ok(pieces) => {
                            let alone: Vec<bool> = pieces.iter().map(|piece| piece.outlined.is_some()).collect();
                            wrong.push(format!("{said}: taken apart, its letters lettering {alone:?}"));
                        }
                        Err(e) => wrong.push(format!("{said}: not taken apart, {e}")),
                    }
                }
                // Centred, its middle where it's put (an upright stroke
                // in the middle of its room).
                let Some(mut set) = sizes[1].clone() else {
                    continue;
                };
                let said = format!("{text:?} in {family}");
                if text == "I" && set.bounds().center().x.abs() > 1.0 {
                    wrong.push(format!("{said}: centred at {:?}", set.bounds().center()));
                }

                // Turned and made twice as large on the cloth: the font
                // twice the size, set again where it was.
                let before = set.bounds().height();
                set.transform(Transform::rotate(0.7).then(Transform::scale(2.0, 2.0)));
                let taken = set.lettering.as_mut().is_some_and(Lettering::take_size);
                let again = reset(&mut set, &fonts);
                let size = set.lettering.as_ref().map_or(0.0, |words| words.size);
                if !taken || again.is_err() || (size - 20.0).abs() > 1e-6 {
                    wrong.push(format!("{said}: resized and turned, {taken} {again:?} {size}"));
                }
                set.transform(Transform::rotate(-0.7));
                if text == "I" && (set.bounds().height() / before - 2.0).abs() > 0.05 {
                    wrong.push(format!("{said}: resized from {before} to {}", set.bounds().height()));
                }
                wrong.extend(faults(&set).into_iter().map(|f| format!("{said}, resized: {f}")));

                // Kept in the design's file, and opened again as it was.
                let mut design = Design::new("t");
                let id = design.add(set.clone());
                let kept = design_to_svg(&design);
                match design_from_svg(kept.as_bytes(), "t", &SvgOptions::default()) {
                    Ok((back, notes)) => {
                        let back = back.object(id).cloned();
                        let same = back.as_ref().is_some_and(|back| {
                            back.lettering == set.lettering
                                && back.stitch == set.stitch
                                && back.path.to_svg(3) == set.path.to_svg(3)
                        });
                        if !same || !notes.is_empty() {
                            wrong.push(format!("{said}: kept and opened, {back:?} {notes:?}"));
                        }
                    }
                    Err(e) => wrong.push(format!("{said}: kept and not opened, {e}")),
                }
                // Sewn by a machine from its file.
                for format in [Format::Dst, Format::Pes] {
                    let sewn = plan(&design);
                    let read = (formats::write(&sewn, format, design.settings.lock).ok())
                        .and_then(|file| formats::read(&file, format).ok());
                    if read.is_none_or(|read| read.stitch_count() == 0) {
                        wrong.push(format!("{said}: no stitches in its {format:?}"));
                    }
                }

                // A shape: sewn as it was, and lettering again. (Of
                // several lines, lettering is sewn a line at a time, and
                // a shape all at once: a stitch or two more or less.)
                let mut shaped = set.clone();
                shaped.create_outlines();
                let count = |object: &Object| {
                    let mut design = Design::new("t");
                    design.add(object.clone());
                    plan(&design).stitch_count()
                };
                let near = match text.contains('\n') {
                    true => count(&set) / 20,
                    false => 0,
                };
                if shaped.lettering.is_some() || count(&shaped).abs_diff(count(&set)) > near {
                    wrong.push(format!(
                        "{said}: made a shape, sewn {} not {}",
                        count(&shaped),
                        count(&set)
                    ));
                }
                let restored = restore(&mut shaped, &fonts);
                if restored != Ok(true)
                    || shaped.lettering != set.lettering
                    || shaped.path.to_svg(3) != set.path.to_svg(3)
                {
                    wrong.push(format!("{said}: made lettering again, {restored:?}"));
                }

                // Taken apart into its letters: each sews, and each is
                // lettering of its own letter again.
                match letter_shapes(&set, &fonts) {
                    Ok(pieces) => {
                        let marks = text.chars().filter(|c| !c.is_whitespace()).count();
                        if pieces.len() != marks {
                            wrong.push(format!("{said}: {} letters, not {marks}", pieces.len()));
                        }
                        for piece in &pieces {
                            wrong.extend(
                                faults(piece)
                                    .into_iter()
                                    .map(|f| format!("{said}, its {:?}: {f}", piece.name)),
                            );
                            let mut alone = piece.clone();
                            if piece.outlined.is_none() || restore(&mut alone, &fonts) != Ok(true) {
                                wrong.push(format!("{said}: its {:?} isn't lettering again", piece.name));
                            }
                        }
                    }
                    Err(e) => wrong.push(format!("{said}: not taken apart, {e}")),
                }

                // In a satin as thin as one is along lines, or asked to
                // be a fill (which along lines is the running stitch).
                let mut satin = set.clone();
                satin.stitch = Stitch::Satin(SatinStitch::of_width(1.0));
                if lines.iter().any(|line| line == family) {
                    wrong.extend(faults(&satin).into_iter().map(|f| format!("{said} in satin: {f}")));
                    let mut filled = set.clone();
                    filled.stitch = Stitch::Fill(FillStitch::default());
                    let again = reset(&mut filled, &fonts);
                    if again.is_err() || !matches!(&filled.stitch, Stitch::Run(run) if run.joined) {
                        wrong.push(format!("{said}: asked to fill, {again:?} {:?}", filled.stitch.kind()));
                    }
                }

                // Split into its satin columns, in a font of outlines (a
                // stroke at least a letter: Graduate's I has its serifs);
                // nothing to split, of one sewn along lines.
                let mut design = Design::new("t");
                let id = design.add(set.clone());
                let columns = design.columns_in(id);
                let split = design.break_into_columns(id);
                if family == "Graduate" {
                    let strokes = text.chars().filter(|c| !c.is_whitespace()).count();
                    match &split {
                        Some(pieces) if pieces.len() >= strokes && columns == pieces.len() => {
                            for piece in pieces.iter().filter_map(|piece| design.object(*piece)) {
                                wrong.extend(faults(piece).into_iter().map(|f| format!("{said}, a column: {f}")));
                            }
                        }
                        _ => wrong.push(format!("{said}: split into {columns} columns, {split:?}")),
                    }
                } else if columns != 0 || split.is_some() {
                    wrong.push(format!("{said}: split into {columns} columns, {split:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
