//! An SVG drawing brought in as objects.
//!
//! What's filled becomes a fill, a wide stroke a satin along it, and a
//! thin one a running stitch, each in the nearest thing to its color.
//! Everything a drawing program can do to a shape before it's seen
//! (transforms, styles, `use`, units, basic shapes) is resolved first, so
//! what comes in is what the drawing shows. What stitches have no word
//! for (blur, masks, see-through) is left out.
//!
//! A shape's name can say how it's sewn instead (see `names`), and a
//! drawing that's a design saved by [`crate::io::design_to_svg`] is read
//! back as that design. A drawing made with Ink/Stitch, the embroidery
//! extension for Inkscape, is read as its own settings and commands say
//! it's sewn (see `inkstitch`).

use super::names::{Part, Said};
use crate::geom::{FillRule, Point, Rect, Transform};
use crate::model::{Color, Design, FillStitch, Object, ObjectId, RunStitch, SatinStitch, Stitch};
use crate::text::Fonts;

/// A CSS pixel, mm: what an SVG's lengths are measured in once resolved.
pub(super) const PIXEL: f64 = 25.4 / 96.0;

/// Where a drawing is put in the hoop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// The middle of what's drawn at the middle of the hoop.
    #[default]
    DrawingCentered,
    /// The middle of the page at the middle of the hoop: a drawing made
    /// for the hoop stays where it was drawn.
    PageCentered,
}

/// How a drawing is brought in.
#[derive(Clone, Debug)]
pub struct SvgOptions {
    pub place: Place,
    /// A stroke at least this wide, mm, is sewn as a satin of its width;
    /// a narrower one as a running stitch.
    pub satin_from: f64,
    /// The fonts its text is set in. Text in a font that isn't here is
    /// left out, and said.
    pub fonts: Fonts,
}

impl Default for SvgOptions {
    fn default() -> Self {
        SvgOptions {
            place: Place::default(),
            satin_from: 1.0,
            fonts: Fonts::new(),
        }
    }
}

/// A drawing as objects.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// In the drawing's order: the last is on top, and sewn last.
    pub objects: Vec<Object>,
    /// The page's width and height, mm.
    pub page: (f64, f64),
    /// The hoop the drawing was made for, where it says: its width and
    /// height, mm. A design saved as a drawing says, and what's in it
    /// stays where it was in that hoop however it's asked to be placed.
    pub hoop: Option<(f64, f64)>,
    /// The design the drawing is, when it's one that was saved as a
    /// drawing ([`crate::io::design_to_svg`]): all of it, these objects
    /// in it.
    pub design: Option<Design>,
    /// What of the drawing was left out, and why.
    pub notes: Vec<String>,
}

/// Why a drawing couldn't be brought in.
#[derive(Clone, Debug, PartialEq)]
pub enum SvgError {
    /// Not an SVG, in the reader's words.
    Malformed(String),
    /// Nothing in it that can be sewn.
    Empty,
    /// A design saved by a later engine than this one: its file version.
    TooNew(u32),
}

impl std::fmt::Display for SvgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SvgError::Malformed(why) => write!(f, "not an SVG drawing: {why}"),
            SvgError::Empty => write!(f, "there's nothing in the drawing to sew"),
            SvgError::TooNew(v) => write!(f, "this design was saved by a newer version (file version {v})"),
        }
    }
}

impl std::error::Error for SvgError {}

/// Reads an SVG drawing: the file's bytes.
pub fn import_svg(data: &[u8], options: &SvgOptions) -> Result<Imported, SvgError> {
    let bad = |why: String| SvgError::Malformed(why);
    let text = std::str::from_utf8(data).map_err(|e| bad(e.to_string()))?;
    let parse = |text| {
        let parsing = usvg::roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        usvg::roxmltree::Document::parse_with_options(text, parsing).map_err(|e| bad(e.to_string()))
    };
    let document = parse(text)?;
    // (With what uses a symbol sized in the drawing's own units.)
    let sized = symbols_sized(text, &document);
    let document = match &sized {
        Some(sized) => parse(sized)?,
        None => document,
    };
    // A drawing made with Ink/Stitch is read as it says it's sewn (one
    // saved here, however it was made, is the design it was).
    let saved = hoop_of(document.root_element()).is_some() && document.root_element().has_attribute(super::KEPT);
    let inkstitch = match saved {
        true => None,
        false => super::inkstitch::prepare(sized.as_deref().unwrap_or(text), &document),
    };
    let (prepared, inkstitch) = match inkstitch {
        Some((prepared, file)) => (prepared, Some(file)),
        None => (None, None),
    };
    let document = match &prepared {
        Some(prepared) => parse(prepared)?,
        None => document,
    };
    let reading = usvg::Options {
        fontdb: options.fonts.database(),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_xmltree(&document, &reading).map_err(|e| bad(e.to_string()))?;
    // (To the thousandth of a millimetre: the reader keeps single precision.)
    let mm = |pixels: f32| (f64::from(pixels) * PIXEL * 1000.0).round() / 1000.0;
    let page = (mm(tree.size().width()), mm(tree.size().height()));
    // Text in a font there isn't doesn't reach the tree at all: counted here.
    let written = document
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "text")
        .count();
    let hoop = hoop_of(document.root_element());
    // A design saved as a drawing: what it kept of itself, and of each
    // of its objects, by the name of the object's shape.
    let kept = |node: usvg::roxmltree::Node| match serde_json::from_str(node.attribute(super::KEPT)?) {
        Ok(serde_json::Value::Object(kept)) => Some(kept),
        _ => None,
    };
    let mut design = hoop.and_then(|_| kept(document.root_element()));
    if let Some(version) = design.as_ref().and_then(|d| d.get("broidy")?.as_u64())
        && version > u64::from(crate::model::FILE_VERSION)
    {
        return Err(SvgError::TooNew(version.try_into().unwrap_or(u32::MAX)));
    }
    let objects_kept = match design {
        Some(_) => document
            .descendants()
            .filter_map(|node| Some((node.attribute("id")?.to_string(), kept(node)?)))
            .collect(),
        None => std::collections::HashMap::new(),
    };
    // Where the page's middle is the hoop's, things are put there as
    // they're read; else where they're drawn, to be moved afterwards.
    let page_middle = Point::new(page.0 / 2.0, page.1 / 2.0);
    let placed_by_page = hoop.is_some() || options.place == Place::PageCentered;
    let by_inkstitch = inkstitch.is_some();
    let new_reader = |kept, inkstitch, hairline| Reader {
        options,
        kept,
        placed: placed_by_page.then(|| Transform::translate(Point::ZERO - page_middle)),
        objects: Vec::new(),
        notes: Vec::new(),
        pictures: 0,
        set: 0,
        inkstitch,
        hairline,
        in_text: false,
    };
    let mut reader = new_reader(objects_kept.clone(), inkstitch, false);
    reader.group(tree.root(), &Said::default(), false);
    // Text left out though its font is there: letters with no width or
    // no height, read again with a hairline round them (see `HAIRLINE`).
    let hairlined_text;
    if written > reader.set
        && !by_inkstitch
        && let Some(lined) = hairlined(sized.as_deref().unwrap_or(text), &document)
    {
        hairlined_text = lined;
        let lined = parse(&hairlined_text)?;
        let tree = usvg::Tree::from_xmltree(&lined, &reading).map_err(|e| bad(e.to_string()))?;
        let mut again = new_reader(objects_kept, None, true);
        again.group(tree.root(), &Said::default(), false);
        if again.set > reader.set {
            reader = again;
        }
    }
    if let Some(inkstitch) = reader.inkstitch.take() {
        inkstitch.finish(&mut reader.objects, &mut reader.notes);
    }
    let mut notes = std::mem::take(&mut reader.notes);
    if reader.pictures > 0 {
        notes.push(format!(
            "{} left out: a picture in a drawing isn't sewn. Bring it in as a photo instead.",
            count(reader.pictures, "picture")
        ));
    }
    if written > reader.set {
        let unset = written - reader.set;
        notes.push(format!(
            "{} of text left out: {} font isn't one of those given.",
            count(unset, "piece"),
            if unset == 1 { "its" } else { "their" }
        ));
    }
    // In the order their names give, where they give one; else as drawn.
    reader.objects.sort_by_key(|(order, _)| order.unwrap_or(u32::MAX));
    let mut objects: Vec<Object> = reader.objects.into_iter().map(|(_, object)| object).collect();
    // The design whole again, with what was read as its objects. (One
    // that can't be read is a drawing like any other.)
    let design = design.take().and_then(|mut design| {
        design.insert("objects".into(), serde_json::to_value(&objects).ok()?);
        // Its pictures' files are the pictures drawn in it.
        for picture in design
            .get_mut("images")
            .and_then(|i| i.as_array_mut())
            .into_iter()
            .flatten()
        {
            let Some(id) = picture.get("id").and_then(|id| id.as_u64()) else {
                continue;
            };
            let name = super::picture_name(id);
            let drawn = document
                .descendants()
                .find(|node| node.attribute("id") == Some(name.as_str()))
                .and_then(|node| {
                    node.attribute(("http://www.w3.org/1999/xlink", "href"))
                        .or(node.attribute("href"))
                })
                .and_then(|file| Some(file.split_once("base64,")?.1))
                .map(|file| file.chars().filter(|c| !c.is_whitespace()).collect::<String>())
                .filter(|file| {
                    file.len() % 4 == 0 && file.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c))
                })
                .unwrap_or_default();
            if let Some(picture) = picture.as_object_mut().filter(|p| !p.contains_key("data")) {
                picture.insert("data".into(), drawn.into());
            }
        }
        Design::from_json(&serde_json::Value::Object(design).to_string()).ok()
    });
    if let Some(design) = &design {
        objects = design.objects.clone();
    }
    if objects.is_empty() && design.is_none() {
        return Err(SvgError::Empty);
    }
    if !placed_by_page {
        let middle = objects
            .iter()
            .fold(Rect::EMPTY, |r, o| r.union(o.path.tight_bounds()))
            .center();
        let placed = Transform::translate(Point::ZERO - middle);
        for object in &mut objects {
            object.path = object.path.transformed(placed);
            object.start = object.start.map(|p| placed.apply(p));
            object.end = object.end.map(|p| placed.apply(p));
            for at in &mut object.order {
                *at = placed.apply(*at);
            }
            if let Stitch::Fill(fill) = &mut object.stitch {
                fill.guide = fill.guide.take().map(|guide| guide.transformed(placed));
            }
        }
    }
    Ok(Imported {
        objects,
        page,
        hoop,
        design,
        notes,
    })
}

/// A drawing's text with the size of each thing that uses a symbol said
/// on it in the drawing's own units, where it's said in hundredths of
/// the page or by the symbol itself: None, where there's nothing to
/// say. The reader takes a size in hundredths twice over (of the page,
/// then of that), and a symbol's own size not at all, so a symbol sized
/// either way was read at another size than it's drawn at.
fn symbols_sized(text: &str, document: &usvg::roxmltree::Document) -> Option<String> {
    use usvg::roxmltree::Node;
    const XLINK: &str = "http://www.w3.org/1999/xlink";
    let symbols: std::collections::HashMap<&str, Node> = (document.descendants())
        .filter(|node| node.is_element() && node.tag_name().name() == "symbol")
        .filter_map(|node| Some((node.attribute("id")?, node)))
        .collect();
    if symbols.is_empty() {
        return None;
    }
    // A length in the units a drawing is drawn in (96 to the inch).
    let pixels = |said: &str| -> Option<f64> {
        let said = said.trim();
        let (number, per) = [
            ("px", 1.0),
            ("mm", 96.0 / 25.4),
            ("cm", 960.0 / 25.4),
            ("in", 96.0),
            ("pt", 96.0 / 72.0),
        ]
        .into_iter()
        .find_map(|(unit, per)| Some((said.strip_suffix(unit)?, per)))
        .unwrap_or((said, 1.0));
        number.trim().parse::<f64>().ok().map(|number| number * per)
    };
    // The room hundredths are of: the nearest drawing's the thing is in.
    let room = |node: Node, tall: bool| -> Option<f64> {
        let within = node
            .ancestors()
            .skip(1)
            .find(|above| above.tag_name().name() == "svg")?;
        let boxed = within.attribute("viewBox").and_then(|said| {
            let numbers: Vec<f64> = said
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|part| !part.is_empty())
                .filter_map(|part| part.parse().ok())
                .collect();
            (numbers.len() == 4).then(|| numbers[if tall { 3 } else { 2 }])
        });
        boxed.or_else(|| pixels(within.attribute(if tall { "height" } else { "width" })?))
    };
    // What to put in the text's place, from where to where.
    let mut put: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for node in document.descendants() {
        if !node.is_element() || node.tag_name().name() != "use" {
            continue;
        }
        let of = (node.attribute((XLINK, "href")).or(node.attribute("href")))
            .and_then(|link| symbols.get(link.strip_prefix('#')?));
        let Some(symbol) = of else {
            continue;
        };
        for (name, tall) in [("width", false), ("height", true)] {
            let own = node.attribute_node(name);
            let Some(said) = own.map(|own| own.value()).or(symbol.attribute(name)) else {
                continue;
            };
            let sized = match said.trim().strip_suffix('%') {
                Some(hundredths) => {
                    let (Ok(hundredths), Some(room)) = (hundredths.trim().parse::<f64>(), room(node, tall)) else {
                        continue;
                    };
                    format!("{}", room * hundredths / 100.0)
                }
                // (As it says itself: the reader has it right.)
                None if own.is_some() => continue,
                None => said.trim().to_string(),
            };
            match own {
                Some(own) => put.push((own.range_value(), sized)),
                None => {
                    // After the tag's name.
                    let from = node.range().start + 1;
                    let named = text[from..].find(|c: char| c.is_whitespace() || c == '/' || c == '>')?;
                    put.push((from + named..from + named, format!(" {name}=\"{sized}\"")));
                }
            }
        }
    }
    if put.is_empty() {
        return None;
    }
    put.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text.to_string();
    for (range, with) in put {
        if !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) || range.end > text.len() {
            return None;
        }
        text.replace_range(range, &with);
    }
    Some(text)
}

/// The hoop a drawing was made for, where it says: a page in
/// millimetres with its origin at the page's middle is a hoop, which is
/// how a design saved as a drawing has it.
fn hoop_of(root: usvg::roxmltree::Node) -> Option<(f64, f64)> {
    let mm = |name: &str| {
        root.attribute(name)?
            .trim()
            .strip_suffix("mm")?
            .trim()
            .parse::<f64>()
            .ok()
    };
    let (width, height) = (mm("width")?, mm("height")?);
    let view: Vec<f64> = root
        .attribute("viewBox")?
        .split([' ', ','])
        .filter(|n| !n.is_empty())
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let own = view.len() == 4
        && near(view[2], width)
        && near(view[3], height)
        && near(view[0], -width / 2.0)
        && near(view[1], -height / 2.0);
    (own && width > 0.0 && height > 0.0).then_some((width, height))
}

/// Whether an SVG is a design saved as one
/// ([`crate::io::design_to_svg`]) and not any other drawing: told by
/// what its first tag keeps, without reading the rest. For picking the
/// designs out of a folder of files.
pub fn is_design_svg(data: &[u8]) -> bool {
    let find = |from: usize, what: &[u8]| {
        let rest = data.get(from..)?;
        rest.windows(what.len()).position(|w| w == what).map(|at| from + at)
    };
    let Some(tag) = find(0, b"<svg") else {
        return false;
    };
    // (What's kept is written with its every `>` escaped.)
    let end = find(tag, b">").unwrap_or(data.len());
    let kept = [b" ", super::KEPT.as_bytes(), b"=\""].concat();
    data[tag..end].windows(kept.len()).any(|w| w == kept)
}

/// Whether what's here is an SVG at all: text whose first tag is
/// `svg`, told without reading the rest. For telling a drawing among
/// what a clipboard holds, where anything may be.
pub fn is_svg(data: &[u8]) -> bool {
    // (As far as its first tag is sure to be; what's cut mid-letter
    // there is past it.)
    let start = &data[..data.len().min(64 * 1024)];
    let text = match std::str::from_utf8(start) {
        Ok(text) => text,
        Err(e) => std::str::from_utf8(&start[..e.valid_up_to()]).unwrap_or_default(),
    };
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    // What may come before it: the XML's own line, notes, a doctype.
    loop {
        let end = if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!--") {
            "-->"
        } else if rest.starts_with("<!") {
            ">"
        } else {
            break;
        };
        let Some(at) = rest.find(end) else {
            return false;
        };
        rest = rest[at + end.len()..].trim_start();
    }
    let Some(tag) = rest.strip_prefix('<') else {
        return false;
    };
    let name = tag.split(|c: char| c.is_whitespace() || c == '>' || c == '/').next();
    name.is_some_and(|name| name == "svg" || name.ends_with(":svg"))
}

/// A drawing's shapes added to a design that's there already, as what's
/// pasted into it is: each an object sewn last, in the drawing's order,
/// where [`import_svg`] puts it (the middle of what's drawn at the
/// middle of the hoop, at the size it was drawn), in no layer and no
/// group: those of a design it was saved in aren't this one's. Gives
/// the new objects' ids, with what of the drawing was left out. A
/// drawing that can't be brought in leaves the design as it was.
pub fn add_svg(
    design: &mut Design,
    data: &[u8],
    options: &SvgOptions,
) -> Result<(Vec<ObjectId>, Vec<String>), SvgError> {
    let imported = import_svg(data, options)?;
    if imported.objects.is_empty() {
        return Err(SvgError::Empty);
    }
    let ids = (imported.objects.into_iter())
        .map(|mut object| {
            (object.layer, object.group) = (None, None);
            design.add(object)
        })
        .collect();
    Ok((ids, imported.notes))
}

/// A design opened from an SVG. One that was saved as an SVG
/// ([`crate::io::design_to_svg`]) is the design it was. Any other
/// drawing is a new design, sewn as its shapes and their names say, in
/// the hoop it says or the smallest of the usual ones that holds it.
/// What was left out is in the notes that come with it.
pub fn design_from_svg(data: &[u8], name: &str, options: &SvgOptions) -> Result<(Design, Vec<String>), SvgError> {
    let imported = import_svg(data, options)?;
    if let Some(mut design) = imported.design {
        if design.name.is_empty() {
            design.name = name.to_string();
        }
        return Ok((design, imported.notes));
    }
    let mut design = Design::new(name);
    for object in imported.objects {
        design.add(object);
    }
    let bounds = design.bounds();
    let reach = |r: &Rect| {
        (
            r.min.x.abs().max(r.max.x.abs()) * 2.0,
            r.min.y.abs().max(r.max.y.abs()) * 2.0,
        )
    };
    let (width, height) = reach(&bounds);
    if let Some((width, height)) = imported.hoop {
        design.hoop = crate::model::Hoop { width, height };
    } else if let Some(hoop) = crate::model::Hoop::SIZES
        .iter()
        .find(|h| h.width >= width && h.height >= height)
    {
        design.hoop = *hoop;
    }
    Ok((design, imported.notes))
}

/// The line round everything that has none of its own that a drawing
/// is read with a second time, where text in a font that's there was
/// left out the first time: the reader of drawings sets no text whose
/// letters have no width or no height (a lone upright stroke, a hyphen,
/// in a font of single lines, filled and not drawn round), and with a
/// line round them they have some. It's no line of the drawing's: what
/// has it is read as having none. (A color no drawing is likely to draw
/// a line in.)
const HAIRLINE: (u8, u8, u8) = (0x01, 0xfe, 0x03);

/// A drawing's text with a line of `HAIRLINE`'s color given to the
/// drawing as a whole, which all that has no line of its own takes:
/// None where the drawing gives itself one.
fn hairlined(text: &str, document: &usvg::roxmltree::Document) -> Option<String> {
    let root = document.root_element();
    if root.has_attribute("stroke") {
        return None;
    }
    // (After the element's name, with whatever prefix it's written with.)
    let start = root.range().start + 1;
    let name = start
        + text
            .get(start..)?
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
    let (r, g, b) = HAIRLINE;
    Some(format!(
        r##"{} stroke="#{r:02x}{g:02x}{b:02x}"{}"##,
        &text[..name],
        &text[name..]
    ))
}

/// Points of a letter's outline this near each other, mm, are the same
/// point: where each of its outlines goes out and back along itself,
/// it's a font of single lines' (see [`crate::geom::Subpath::retraced`]).
const SAME: f64 = 0.005;

fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

struct Reader<'a> {
    options: &'a SvgOptions,
    /// What a saved design kept of each object, by its shape's name.
    kept: std::collections::HashMap<String, serde_json::Map<String, serde_json::Value>>,
    /// Where things are put as they're read, when that's known.
    placed: Option<Transform>,
    /// Each with its place in the sewing order, if its name gave one.
    objects: Vec<(Option<u32>, Object)>,
    notes: Vec<String>,
    /// Pictures passed over, and pieces of text set in a font.
    pictures: usize,
    set: usize,
    /// What's learned of a drawing made with Ink/Stitch, read as it says
    /// it's sewn.
    inkstitch: Option<super::inkstitch::File>,
    /// The drawing is read with a line of `HAIRLINE`'s round what has
    /// none, which is no line.
    hairline: bool,
    /// What's read is a piece of text's letters.
    in_text: bool,
}

impl Reader<'_> {
    /// `said`: what the names of the groups this one is in say.
    /// `shown`: it's a saved design's own picture, shown over its photo.
    fn group(&mut self, group: &usvg::Group, said: &Said, shown: bool) {
        let shown = shown || self.kept.contains_key(group.id());
        // (In a drawing made with Ink/Stitch, names are only names.)
        let (said, cloned) = match &mut self.inkstitch {
            Some(inkstitch) => match inkstitch.enter(group) {
                super::inkstitch::Enter::Skip => return,
                super::inkstitch::Enter::Clone => (said.clone(), true),
                super::inkstitch::Enter::Read => (said.clone(), false),
            },
            None => (said.within(&Said::of(group.id())), false),
        };
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => self.group(inner, &said, shown),
                usvg::Node::Path(path) => self.path(path, &said),
                usvg::Node::Image(_) if shown => {}
                // (One that's hidden isn't missed.)
                usvg::Node::Image(image) if !image.is_visible() => {}
                usvg::Node::Image(_) => self.pictures += 1,
                usvg::Node::Text(text) => {
                    let before = self.objects.len();
                    let said = match self.inkstitch {
                        Some(_) => said.clone(),
                        None => said.within(&Said::of(text.id())),
                    };
                    let within = std::mem::replace(&mut self.in_text, true);
                    self.group(text.flattened(), &said, shown);
                    self.in_text = within;
                    if self.objects.len() > before {
                        self.set += 1;
                    }
                }
            }
        }
        if let (true, Some(inkstitch)) = (cloned, &mut self.inkstitch) {
            inkstitch.leave();
        }
    }

    fn path(&mut self, path: &usvg::Path, said: &Said) {
        if let Some(inkstitch) = &mut self.inkstitch {
            let at = self.objects.len();
            let made = inkstitch.path(path, self.placed, at);
            self.objects.extend(made.into_iter().map(|object| (None, object)));
            return;
        }
        // (What a saved design hides is in it still.)
        let kept = self.kept.get(path.id());
        if !path.is_visible() && kept.is_none() {
            return;
        }
        let (outline, to_mm) = crate::text::outline_of(path, PIXEL);
        if outline.is_empty() {
            return;
        }
        let outline = match self.placed {
            Some(placed) => outline.transformed(placed),
            None => outline,
        };
        let hairline = |stroke: &&usvg::Stroke| {
            let (r, g, b) = HAIRLINE;
            self.hairline && matches!(stroke.paint(), usvg::Paint::Color(c) if (c.red, c.green, c.blue) == (r, g, b))
        };
        let stroke = path.stroke().filter(|stroke| !hairline(stroke));
        // A saved design's object: as it was kept, with the outline
        // it's drawn with now; and if its shape has been renamed since,
        // what the new name says.
        if let Some(kept) = kept {
            let mut whole = kept.clone();
            let named = whole.remove("named");
            whole.insert("path".into(), outline.to_svg(4).into());
            if let Ok(mut object) = serde_json::from_value::<Object>(serde_json::Value::Object(whole)) {
                let name = super::names::unescaped(path.id());
                if named.as_ref().and_then(|n| n.as_str()) != Some(name.as_str()) {
                    let part = match (path.fill(), stroke) {
                        (None, Some(stroke)) => Part::Line {
                            width: f64::from(stroke.width().get()) * to_mm.mean_scale(),
                            alone: true,
                        },
                        _ => Part::Fill,
                    };
                    Said::of(path.id()).set(&mut object, part, &mut self.notes);
                }
                self.objects.push((None, object));
                return;
            }
        }
        // Sewn as a shape of its kind usually is, unless its name (or
        // the name of a group it's in) says otherwise.
        let said = said.within(&Said::of(path.id()));
        let width = |stroke: &usvg::Stroke| f64::from(stroke.width().get()) * to_mm.mean_scale();
        // Letters in a font of single lines, each of whose strokes is
        // an outline with nothing in it: sewn along their strokes, once
        // each, as lettering in such a font is, in the thread they're
        // drawn round with, or else filled with.
        let (lines, found) = outline.single_lines(SAME);
        if self.in_text && found > 0 && found == outline.subpaths.len() {
            let (thread, width) = match (stroke, path.fill()) {
                (Some(stroke), _) => (color(stroke.paint()), width(stroke)),
                (None, Some(fill)) => (color(fill.paint()), 0.0),
                (None, None) => return,
            };
            let stitch = if width >= self.options.satin_from {
                Stitch::Satin(SatinStitch::of_width(width))
            } else {
                Stitch::Run(RunStitch {
                    joined: true,
                    ..RunStitch::default()
                })
            };
            let mut object = Object::new(lines, stitch, thread);
            let place = said.set(&mut object, Part::Line { width, alone: true }, &mut self.notes);
            self.objects.push((place, object));
            return;
        }
        let filled = path.fill().map(|fill| {
            let rule = match fill.rule() {
                usvg::FillRule::NonZero => FillRule::NonZero,
                usvg::FillRule::EvenOdd => FillRule::EvenOdd,
            };
            let mut object = Object::new(
                outline.clone(),
                Stitch::Fill(FillStitch::default()),
                color(fill.paint()),
            );
            object.fill_rule = rule;
            (object, Part::Fill)
        });
        let alone = filled.is_none();
        let stroked = stroke.map(|stroke| {
            let width = width(stroke);
            let stitch = if width >= self.options.satin_from {
                Stitch::Satin(SatinStitch::of_width(width))
            } else {
                Stitch::Run(RunStitch::default())
            };
            let object = Object::new(outline.clone(), stitch, color(stroke.paint()));
            (object, Part::Line { width, alone })
        });
        // The one painted last is on top, and sewn last.
        let order = match path.paint_order() {
            usvg::PaintOrder::FillAndStroke => [filled, stroked],
            usvg::PaintOrder::StrokeAndFill => [stroked, filled],
        };
        for (mut object, part) in order.into_iter().flatten() {
            let place = said.set(&mut object, part, &mut self.notes);
            self.objects.push((place, object));
        }
    }
}

/// The thread for a paint: its color, or of a paint that's more than one
/// (a gradient), the one it starts with.
pub(super) fn color(paint: &usvg::Paint) -> Color {
    let of = |c: usvg::Color| Color::rgb(c.red, c.green, c.blue);
    match paint {
        usvg::Paint::Color(c) => of(*c),
        usvg::Paint::LinearGradient(g) => g.stops().first().map_or(Color::BLACK, |s| of(s.color())),
        usvg::Paint::RadialGradient(g) => g.stops().first().map_or(Color::BLACK, |s| of(s.color())),
        usvg::Paint::Pattern(_) => Color::BLACK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, pt};
    use crate::io::design_to_svg;
    use crate::model::{Lettering, SatinColumn};

    fn read(svg: &str) -> Imported {
        import_svg(svg.as_bytes(), &SvgOptions::default()).unwrap()
    }

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn fills_and_strokes_become_fills_satins_and_runs() {
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="60mm" viewBox="0 0 100 60">
                <rect id="box" x="10" y="10" width="40" height="20" fill="#c80000"/>
                <path id="band" d="M 60 10 L 90 10" fill="none" stroke="#0000ff" stroke-width="3"/>
                <path id="line" d="M 60 30 L 90 30" fill="none" stroke="#008000" stroke-width="0.3"/>
                <circle id="both" cx="75" cy="45" r="5" fill="#ffff00" stroke="#000" stroke-width="0.5"/>
                <rect x="0" y="0" width="5" height="5" fill="#fff" visibility="hidden"/>
            </svg>"##,
        );
        assert_eq!(drawn.page, (100.0, 60.0));
        assert!(drawn.notes.is_empty());
        let kinds: Vec<(&str, &str, String)> = drawn
            .objects
            .iter()
            .map(|o| (o.name.as_str(), o.stitch.kind(), o.thread.to_hex()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("box", "fill", "#c80000".to_string()),
                ("band", "satin", "#0000ff".to_string()),
                ("line", "run", "#008000".to_string()),
                ("both", "fill", "#ffff00".to_string()),
                ("both", "run", "#000000".to_string()),
            ]
        );
        assert!(
            matches!(&drawn.objects[1].stitch, Stitch::Satin(s) if (s.width - 3.0).abs() < 1e-6 && s.column == SatinColumn::Centerline)
        );
        // In millimetres, the middle of what's drawn at the middle of the hoop.
        let all = drawn
            .objects
            .iter()
            .fold(Rect::EMPTY, |r, o| r.union(o.path.tight_bounds()));
        assert!(close(all.center(), Point::ZERO), "{all:?}");
        let bounds = drawn.objects[0].path.tight_bounds();
        assert!(
            (bounds.width() - 40.0).abs() < 1e-4 && (bounds.height() - 20.0).abs() < 1e-4,
            "{bounds:?}"
        );
    }

    #[test]
    fn units_transforms_and_styles_are_resolved_before_anything_is_measured() {
        // An inch-wide page of 96 units, a group moved and doubled, a style sheet, a reused shape.
        let drawn = import_svg(
            br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="2in" height="2in" viewBox="0 0 192 192">
                <style>.thread { fill: rgb(10, 20, 30); }</style>
                <defs><rect id="tile" width="10" height="10"/></defs>
                <g transform="translate(96 96) scale(2)">
                    <use xlink:href="#tile" class="thread"/>
                    <path d="M 0 20 h 10" style="fill:none;stroke:#f00;stroke-width:2"/>
                </g>
            </svg>"##,
            &SvgOptions { place: Place::PageCentered, ..SvgOptions::default() },
        )
        .unwrap();
        assert_eq!(drawn.page, (50.8, 50.8));
        let tile = &drawn.objects[0];
        assert_eq!(tile.thread, Color::rgb(10, 20, 30));
        // 20 units of 1/96 in from the page's middle.
        let b = tile.path.tight_bounds();
        assert!(
            close(b.min, Point::ZERO) && close(b.max, pt(20.0 * PIXEL, 20.0 * PIXEL)),
            "{b:?}"
        );
        // A stroke 2 wide, doubled: 4 units is 1.06 mm, a satin.
        assert!(matches!(&drawn.objects[1].stitch, Stitch::Satin(s) if (s.width - 4.0 * PIXEL).abs() < 1e-6));
    }

    /// Clones and symbols, as drawing programs write them: each is the
    /// shape it's of, where and as large as the drawing has it.
    #[test]
    fn clones_and_symbols_are_the_shapes_they_are_of_where_they_are_put() {
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100mm" height="60mm" viewBox="0 0 100 60">
                <defs>
                    <symbol id="dot" viewBox="0 0 10 10"><rect width="10" height="10" fill="#c00"/></symbol>
                    <symbol id="bare"><rect width="4" height="2" fill="#00c"/></symbol>
                    <symbol id="wide" viewBox="0 0 10 6"><rect width="10" height="6" fill="#0a0"/></symbol>
                    <symbol id="half" width="20%" height="50%" viewBox="0 0 2 3"><rect width="2" height="3" fill="#a0a"/></symbol>
                </defs>
                <rect id="box" width="10" height="10" fill="#333"/>
                <use xlink:href="#box" transform="translate(30 0)"/>
                <use id="twice" xlink:href="#box" x="0" y="20"/>
                <use href="#twice" transform="translate(30 0)"/>
                <use href="#dot" x="50" y="0" width="20" height="20"/>
                <use xlink:href="#bare" width="4" height="2" transform="matrix(2 0 0 2 50 30)" overflow="visible"/>
                <use href="#wide" x="0" y="40" width="25%" height="25%"/>
                <use href="#half" x="80" y="0"/>
            </svg>"##,
        );
        // Each one's box, from the first's corner: a clone moved, one
        // put by x and y, a clone of that clone, a symbol at a size, a
        // symbol with no box of its own (as older programs write it),
        // one sized in hundredths of the page by what uses it, and one
        // sized so by itself.
        let boxes: Vec<Rect> = drawn.objects.iter().map(|object| object.path.tight_bounds()).collect();
        let from = boxes[0].min;
        let want = [
            (0.0, 0.0, 10.0, 10.0),
            (30.0, 0.0, 40.0, 10.0),
            (0.0, 20.0, 10.0, 30.0),
            (30.0, 20.0, 40.0, 30.0),
            (50.0, 0.0, 70.0, 20.0),
            (50.0, 30.0, 58.0, 34.0),
            (0.0, 40.0, 25.0, 55.0),
            (80.0, 0.0, 100.0, 30.0),
        ];
        assert_eq!(boxes.len(), want.len(), "{boxes:?}");
        for (k, (round, (x0, y0, x1, y1))) in boxes.iter().zip(want).enumerate() {
            assert!(
                close(round.min - from, pt(x0, y0)) && close(round.max - from, pt(x1, y1)),
                "{k}: {round:?} from {from:?}"
            );
        }
        let threads: Vec<Color> = drawn.objects.iter().map(|object| object.thread).collect();
        assert_eq!(threads[3], Color::rgb(0x33, 0x33, 0x33));
        assert_eq!(threads[4], Color::rgb(0xCC, 0, 0));
        assert_eq!(threads[7], Color::rgb(0xAA, 0, 0xAA));
    }

    #[test]
    fn curves_stay_curves_and_holes_stay_holes() {
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="40mm" viewBox="0 0 40 40">
                <path d="M 5 5 H 35 V 35 H 5 Z M 15 15 H 25 V 25 H 15 Z" fill="#123456" fill-rule="evenodd"/>
                <path d="M 5 38 C 15 30 25 46 35 38" fill="none" stroke="#000" stroke-width="0.2"/>
            </svg>"##,
        );
        let ring = &drawn.objects[0];
        assert_eq!((ring.fill_rule, ring.path.subpaths.len()), (FillRule::EvenOdd, 2));
        assert!((ring.area().area() - (900.0 - 100.0)).abs() < 1e-3);
        assert!(matches!(
            drawn.objects[1].path.subpaths[0].segments[0],
            crate::geom::Segment::Cubic(..)
        ));
    }

    #[test]
    fn how_a_design_is_ordered_and_joined_is_kept_in_its_file_where_its_asked() {
        let mut d = Design::new("as asked");
        for (k, thread) in [Color::rgb(200, 0, 0), Color::rgb(0, 0, 200), Color::rgb(200, 0, 0)]
            .into_iter()
            .enumerate()
        {
            d.add(Object::new(
                Path::rect(Rect::new(
                    pt(k as f64 * 15.0 - 20.0, -5.0),
                    pt(k as f64 * 15.0 - 10.0, 5.0),
                )),
                Stitch::Fill(FillStitch::default()),
                thread,
            ));
        }
        let kept = |d: &Design| design_to_svg(d);
        let read = |svg: &str| design_from_svg(svg.as_bytes(), "", &SvgOptions::default()).unwrap().0;
        // Nothing's said of what isn't asked for, and a file that says
        // nothing of them asks for none.
        let plain = kept(&d);
        for key in ["group_threads", "cap_order", "sew_over_fill", "machine"] {
            assert!(!plain.contains(key), "{key}");
        }
        assert_eq!(read(&plain).settings, crate::model::Settings::default());
        // Each on its own is kept, alone, and comes back; the design
        // read is sewn as the one written.
        for which in 0..3 {
            let mut asked = d.clone();
            asked.settings.group_threads = which == 0;
            asked.settings.cap_order = which == 1;
            asked.settings.sew_over_fill = which == 2;
            let svg = kept(&asked);
            for (k, key) in ["group_threads", "cap_order", "sew_over_fill"].into_iter().enumerate() {
                assert_eq!(svg.contains(key), k == which, "{key}");
            }
            let back = read(&svg);
            assert_eq!(back.settings, asked.settings);
            let ids = |d: &Design| d.objects.iter().map(|o| o.id).collect::<Vec<_>>();
            assert_eq!(ids(&back), ids(&asked));
            let (sewn, again) = (crate::plan::plan(&asked), crate::plan::plan(&back));
            assert_eq!(sewn.blocks.len(), again.blocks.len());
            assert_eq!(sewn.stitch_count(), again.stitch_count());
            assert_eq!(sewn.blocks.len(), if which == 2 { 3 } else { 2 });
        }
        // The machine it's made for, the same.
        let mut made = d.clone();
        made.set_machine(crate::machines::find("janome-550e"));
        let back = read(&kept(&made));
        assert_eq!((back.machine.as_deref(), back.hoop), (Some("janome-550e"), made.hoop));
    }

    #[test]
    fn a_design_drawn_as_svg_comes_back_as_it_was() {
        let mut d = Design::new("round trip");
        d.add(
            Object::new(
                Path::rect(Rect::new(pt(-20.0, -10.0), pt(0.0, 5.0))),
                Stitch::Fill(FillStitch::default()),
                Color::rgb(200, 0, 0),
            )
            .named("box"),
        );
        d.add(Object::new(
            Path::line(pt(5.0, -10.0), pt(25.0, -10.0)),
            Stitch::Satin(SatinStitch::of_width(3.0)),
            Color::rgb(0, 0, 200),
        ));
        d.add(Object::new(
            Path::circle(pt(10.0, 10.0), 6.0),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        let options = SvgOptions {
            place: Place::PageCentered,
            ..SvgOptions::default()
        };
        let (back, notes) = design_from_svg(design_to_svg(&d).as_bytes(), "round trip", &options).unwrap();
        assert!(notes.is_empty());
        assert_eq!(back.objects.len(), 3);
        for (a, b) in d.objects.iter().zip(&back.objects) {
            assert_eq!(
                (a.stitch.kind(), a.thread, &a.name),
                (b.stitch.kind(), b.thread, &b.name)
            );
            let (ba, bb) = (a.path.tight_bounds(), b.path.tight_bounds());
            assert!(close(ba.min, bb.min) && close(ba.max, bb.max), "{ba:?} {bb:?}");
        }
        // In the hoop it was in.
        assert_eq!(back.hoop, d.hoop);
    }

    #[test]
    fn a_name_says_where_a_satins_spacing_is_measured_and_that_its_corners_are_divided() {
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
                <path id="swoosh satin fs=0.33" d="M 5 40 L 30 40" fill="none" stroke="#c9452e" stroke-width="3"/>
                <path id="bend satin fs=3 divided" d="M 5 10 L 30 10 L 30 30" fill="none" stroke="#c9452e" stroke-width="3"/>
            </svg>"##,
        );
        let satin = |name: &str| match &drawn.objects.iter().find(|o| o.name == name).expect("named").stitch {
            Stitch::Satin(satin) => satin.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(satin("swoosh").spacing_at, Some(0.33));
        // (No further in than may be asked.)
        let bend = satin("bend");
        assert_eq!(bend.spacing_at, Some(crate::model::defaults::SPACING_AT_MOST));
        assert_eq!(bend.corners, crate::model::SatinCorners::Divided);
        // And an object's name says them again.
        let written: Vec<String> = drawn.objects.iter().map(crate::io::names::written).collect();
        assert!(written[0].contains("fs=0.33"), "{written:?}");
        assert!(
            written[1].contains("divided") && written[1].contains("fs=0.75"),
            "{written:?}"
        );
    }

    #[test]
    fn names_say_how_a_drawing_is_sewn() {
        // As Illustrator writes names, a layer's settings holding for
        // what's in it, and a thing's own over them.
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
                <g id="disc_fill_a_x3D_45_s_x3D_0_x2E_3">
                    <circle cx="20" cy="20" r="10" fill="#2f4858"/>
                    <circle id="sun_a_x3D_-30_fu_x3D_none_t_x3D_e8a33c" cx="40" cy="20" r="5" fill="#000"/>
                </g>
                <path id="swoosh satin pc=0.2 style=s lean=10 trim" d="M 5 40 L 30 40" fill="none" stroke="#c9452e" stroke-width="3"/>
                <circle id="ring_run_r=3_l=2_o=1" cx="30" cy="30" r="25" fill="none" stroke="#000" stroke-width="0.3"/>
                <rect id="skip_guides" width="60" height="60" fill="#f0f"/>
                <rect id="patch_contour_spiral_stroke.satin_stroke.w=2_o=0_join=run" x="40" y="40" width="10" height="10" fill="#080" stroke="#040" stroke-width="0.5"/>
                <rect id="moon_satin" x="5" y="50" width="20" height="4" fill="#00f"/>
                <rect id="edge_satin_border_w=2.5" x="30" y="50" width="6" height="6" fill="#00f"/>
            </svg>"##,
        );
        let named = |name: &str| drawn.objects.iter().filter(|o| o.name == name).collect::<Vec<_>>();
        // What gives its place in the order comes first, in that order.
        let names: Vec<&str> = drawn.objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "patch", "patch", "ring", "disc", "sun", "swoosh", "guides", "moon", "edge"
            ]
        );
        assert!(drawn.notes.is_empty());

        let disc = named("disc")[0];
        assert!(
            matches!(&disc.stitch, Stitch::Fill(f) if f.angle == 45.0 && f.spacing == Some(0.3) && f.underlay.is_none())
        );
        let sun = named("sun")[0];
        assert!(
            matches!(&sun.stitch, Stitch::Fill(f) if f.angle == -30.0 && f.spacing == Some(0.3)
                && f.underlay == Some(crate::model::FillUnderlay::NONE))
        );
        assert_eq!(sun.thread, Color::rgb(0xe8, 0xa3, 0x3c));
        let swoosh = named("swoosh")[0];
        assert!(matches!(&swoosh.stitch, Stitch::Satin(s)
            if s.pull == Some(0.2) && s.style == crate::model::SatinStyle::SStitch && s.lean == 10.0
                && (s.width - 3.0).abs() < 1e-6 && s.column == SatinColumn::Centerline));
        assert!(swoosh.trim_after);
        assert!(matches!(&named("ring")[0].stitch, Stitch::Run(r) if r.passes == 3 && r.length == Some(2.0)));
        // Not sewn, but there.
        assert!(named("guides")[0].hidden && !disc.hidden);
        // A shape that's filled and has a line: its name's settings are
        // its fill's, and those said of its line are its line's.
        let patch = named("patch");
        assert!(matches!(&patch[0].stitch, Stitch::Contour(c) if c.spiral));
        assert!(matches!(&patch[1].stitch, Stitch::Satin(s) if (s.width - 2.0).abs() < 1e-9));
        assert_eq!(patch[0].carry_after, Some(crate::model::Carry::Run));
        assert_eq!(patch[1].carry_after, None);
        // A filled shape named a satin is sewn across; `border`, along
        // its outline.
        assert!(matches!(&named("moon")[0].stitch, Stitch::Satin(s) if s.column == SatinColumn::Auto));
        assert!(
            matches!(&named("edge")[0].stitch, Stitch::Satin(s) if s.column == SatinColumn::Centerline && s.width == 2.5)
        );
    }

    #[test]
    fn a_tartan_kept_before_its_stripes_went_one_way_is_read_as_both_ways() {
        use crate::model::{Hoop, Stripe, TartanStitch};
        let mut d = Design::new("stripes");
        d.hoop = Hoop::new(100.0, 100.0);
        let sett = vec![
            Stripe {
                color: Color::rgb(29, 47, 95),
                width: 5.0,
            },
            Stripe {
                color: Color::rgb(250, 250, 247),
                width: 1.0,
            },
        ];
        let id = d.add(
            Object::new(
                Path::rect(Rect::new(pt(-20.0, -15.0), pt(20.0, 15.0))),
                Stitch::Tartan(TartanStitch {
                    sett,
                    angle: 90.0,
                    one_way: true,
                    ..TartanStitch::default()
                }),
                Color::rgb(29, 47, 95),
            )
            .named("suit"),
        );
        let one_way = |design: &Design| match &design.object(id).unwrap().stitch {
            Stitch::Tartan(tartan) => tartan.one_way,
            other => panic!("a tartan, not {}", other.kind()),
        };
        // Kept with the rest of it, and in its name; read back so.
        let kept = design_to_svg(&d);
        assert!(kept.contains(",&quot;one_way&quot;:true"), "{kept}");
        assert!(kept.contains(r#"id="suit_tartan_a=90_oneway_sett="#), "{kept}");
        let (back, _) = design_from_svg(kept.as_bytes(), "suit", &SvgOptions::default()).unwrap();
        assert!(one_way(&back));
        // A file from before has neither, and its tartan is woven both
        // ways, as it was.
        let before = kept.replace(",&quot;one_way&quot;:true", "").replace("_oneway", "");
        let (back, _) = design_from_svg(before.as_bytes(), "suit", &SvgOptions::default()).unwrap();
        assert!(!one_way(&back));
        // And both ways is written as it was before: nothing more.
        let mut both = d.clone();
        if let Stitch::Tartan(tartan) = &mut both.object_mut(id).unwrap().stitch {
            tartan.one_way = false;
        }
        assert_eq!(design_to_svg(&both), before);
        // A drawing named so elsewhere is sewn one way.
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm" viewBox="0 0 50 50">
                <rect id="cloth_tartan_oneway_sett=1d2f5f:5+fafaf7:1" x="5" y="5" width="40" height="30" fill="#1d2f5f"/>
            </svg>"##,
        );
        assert!(matches!(&drawn.objects[0].stitch, Stitch::Tartan(tartan) if tartan.one_way && tartan.sett.len() == 2));
    }

    #[test]
    fn a_design_kept_as_a_drawing_is_sewn_as_it_was() {
        use crate::model::{
            BlanketStitch, Carry, ContourStitch, CrossStitch, FillUnderlay, Hoop, MotifLayout, MotifStitch,
            SashikoPattern, SashikoStitch, SatinStyle, SatinUnderlay, Stripe, TartanStitch,
        };
        let square = |x: f64, y: f64| Path::rect(Rect::new(pt(x, y), pt(x + 10.0, y + 10.0)));
        let mut d = Design::new("kept");
        d.hoop = Hoop::new(130.0, 180.0);
        let mut add = |name: &str, path: Path, stitch: Stitch| {
            d.add(Object::new(path, stitch, Color::rgb(10, 120, 200)).named(name))
        };
        let guide = Path::from_svg("M -40 -55 C -37 -58 -33 -52 -30 -55 L -28 -50").unwrap();
        add(
            "leaf",
            square(-40.0, -60.0),
            Stitch::Fill(FillStitch {
                angle: 30.0,
                spacing: Some(0.45),
                length: Some(3.5),
                underlay: Some(FillUnderlay {
                    edge: true,
                    rows: false,
                }),
                underlay_inset: Some(0.7),
                underlay_spacing: Some(2.2),
                pull: Some(0.1),
                stagger: Some(3),
                fade: 40.0,
                guide: Some(guide),
                pattern: crate::model::FillPattern::Diamond,
                turning: false,
                randomness: 40.0,
                feather: 1.5,
                edges: crate::model::FeatherEdges::End,
                outside: true,
                // (Which pattern is worked into it comes back by way of
                // a name: not how it's set.)
                texture: Some(crate::model::FillTexture::Sashiko(SashikoStitch {
                    pattern: crate::model::SashikoPattern::Kikko,
                    ..SashikoStitch::default()
                })),
            }),
        );
        add(
            "band",
            Path::line(pt(-20.0, -55.0), pt(10.0, -55.0)),
            Stitch::Satin(SatinStitch {
                spacing: Some(0.5),
                style: SatinStyle::Zigzag,
                underlay: Some(SatinUnderlay {
                    center: true,
                    edge: false,
                    zigzag: true,
                }),
                pull: Some(0.25),
                split: Some(0.0),
                short_stitches: Some(false),
                lean: -15.0,
                even: true,
                square: true,
                corners: crate::model::SatinCorners::Mitred,
                colors: vec![Color::rgb(250, 200, 0), Color::rgb(20, 20, 20)],
                ..SatinStitch::of_width(4.0)
            }),
        );
        // A column drawn by its sides, with a rung; and a shape sewn across.
        let mut rails = Path::line(pt(20.0, -60.0), pt(40.0, -60.0));
        rails
            .subpaths
            .extend(Path::line(pt(20.0, -52.0), pt(40.0, -54.0)).subpaths);
        rails
            .subpaths
            .extend(Path::line(pt(30.0, -62.0), pt(31.0, -50.0)).subpaths);
        add(
            "column",
            rails,
            Stitch::Satin(SatinStitch {
                column: SatinColumn::Rails,
                ..SatinStitch::of_width(3.0)
            }),
        );
        add(
            "bar",
            square(-40.0, -40.0),
            Stitch::Satin(SatinStitch {
                column: SatinColumn::Auto,
                joins: vec![Path::line(pt(-40.0, -36.0), pt(-30.0, -34.0))],
                ..SatinStitch::of_width(3.0)
            }),
        );
        add(
            "bean",
            Path::circle(pt(-10.0, -35.0), 5.0),
            Stitch::Run(RunStitch {
                length: Some(1.5),
                passes: 2,
                bean: 3,
                joined: false,
            }),
        );
        add(
            "rings",
            square(0.0, -40.0),
            Stitch::Contour(ContourStitch {
                spacing: Some(1.2),
                length: None,
                spiral: true,
            }),
        );
        add(
            "edge",
            square(20.0, -40.0),
            Stitch::Blanket(BlanketStitch {
                spacing: Some(2.0),
                width: Some(3.0),
                flip: true,
            }),
        );
        add(
            "crosses",
            square(-40.0, -20.0),
            Stitch::Cross(CrossStitch { cell: Some(2.0) }),
        );
        add(
            "checks",
            square(-20.0, -20.0),
            Stitch::Tartan(TartanStitch {
                sett: vec![
                    Stripe {
                        color: Color::rgb(200, 0, 0),
                        width: 4.0,
                    },
                    Stripe {
                        color: Color::rgb(0, 60, 0),
                        width: 1.5,
                    },
                ],
                angle: 45.0,
                spacing: Some(0.6),
                length: None,
                one_way: true,
            }),
        );
        let mut tick = Path::polyline(&[pt(0.0, 0.0), pt(1.5, 2.0), pt(3.0, 0.0)], false);
        tick.subpaths.extend(Path::line(pt(0.0, 3.0), pt(3.0, 3.0)).subpaths);
        add(
            "ticks",
            square(0.0, -20.0),
            Stitch::Motif(MotifStitch {
                tile: Some((4.0, 5.0)),
                layout: Some(MotifLayout::HexColumn),
                angle: 15.0,
                bean: 3,
                ..MotifStitch::drawn(tick)
            }),
        );
        add(
            "waves",
            square(20.0, -20.0),
            Stitch::Motif(MotifStitch {
                motif: crate::model::Motif::Scallop,
                size: Some(4.0),
                ..MotifStitch::default()
            }),
        );
        add(
            "stars",
            square(-40.0, 0.0),
            Stitch::Sashiko(SashikoStitch {
                pattern: SashikoPattern::Shippo,
                size: Some(6.0),
                bean: 3,
                ..SashikoStitch::default()
            }),
        );
        add(
            "frame",
            square(-20.0, 0.0),
            Stitch::Border(crate::model::BorderStitch::default()),
        );
        add(
            "by hand",
            Path::polyline(&[pt(0.0, 0.0), pt(2.0, 1.0), pt(4.0, 0.0)], false),
            Stitch::Manual,
        );
        add(
            "maze",
            square(20.0, 0.0),
            Stitch::Meander(crate::model::MeanderStitch::default()),
        );
        // (A meander in a pattern, with all there is to set of it.)
        add(
            "hearts",
            square(40.0, 0.0),
            Stitch::Meander(crate::model::MeanderStitch {
                pattern: crate::model::MeanderPattern::Heart,
                scale: Some(5.0),
                spacing: Some(2.5),
                length: Some(1.5),
                smoothness: Some(40.0),
                randomness: Some(80.0),
                rotation: 30.0,
                seed: 7,
                crossings: Some(true),
                padding: Some(1.5),
            }),
        );
        // A flow as it comes, and one with all there is to set of it.
        add(
            "coat",
            square(60.0, 0.0),
            Stitch::Flow(crate::model::FlowStitch::default()),
        );
        add(
            "mane",
            square(60.0, 20.0),
            Stitch::Flow(crate::model::FlowStitch {
                pattern: crate::model::FlowPattern::Hair,
                seed: 9,
                stroke: Some(12.0),
                stroke_variation: Some(40.0),
                spacing: Some(1.1),
                spacing_variation: Some(10.0),
                angle: 70.0,
                angle_variation: Some(8.0),
                curvature: Some(55.0),
                curvature_variation: Some(35.0),
                jitter: Some(25.0),
                padding: Some(0.6),
                overlap: true,
                length: Some(1.8),
                shortest: Some(0.7),
                passes: 2,
                connection: crate::model::FlowJoin::Connected,
                jump: Some(4.5),
                ..crate::model::FlowStitch::default()
            }),
        );
        // One that goes from a point, one along its outline, a feather
        // and curls, each with what's its own to set.
        add(
            "sun",
            square(60.0, 40.0),
            Stitch::Flow(crate::model::FlowStitch {
                direction: crate::model::FlowDirection::Radial,
                centre: Some(pt(62.5, 47.25)),
                inward: true,
                turn: 20.0,
                ..crate::model::FlowStitch::default()
            }),
        );
        add(
            "rim",
            square(60.0, 60.0),
            Stitch::Flow(crate::model::FlowStitch {
                direction: crate::model::FlowDirection::Boundary,
                turn: 90.0,
                ..crate::model::FlowStitch::default()
            }),
        );
        add(
            "plume",
            square(60.0, 80.0),
            Stitch::Flow(crate::model::FlowStitch {
                pattern: crate::model::FlowPattern::Feather,
                branch: Some(60.0),
                staggered: true,
                guides: vec![Path::from_svg("M 61 82 C 64 84 66 86 69 89").unwrap()],
                ..crate::model::FlowStitch::default()
            }),
        );
        // One that follows lines drawn over it: two, each kept as drawn.
        add(
            "stream",
            square(80.0, 40.0),
            Stitch::Flow(crate::model::FlowStitch {
                direction: crate::model::FlowDirection::Guides,
                guides: vec![
                    Path::from_svg("M 80 42 C 83 40 86 46 90 44").unwrap(),
                    Path::from_svg("M 90 49 L 85 48.5 L 80 49.25").unwrap(),
                ],
                ..crate::model::FlowStitch::default()
            }),
        );
        add(
            "fleece",
            square(60.0, 100.0),
            Stitch::Flow(crate::model::FlowStitch {
                pattern: crate::model::FlowPattern::Curly,
                turns: Some(2.0),
                ..crate::model::FlowStitch::default()
            }),
        );
        // Two of one name, and what the thread does after each.
        add(
            "sweep",
            square(20.0, 40.0),
            Stitch::Fill(FillStitch {
                turning: true,
                pattern: crate::model::FillPattern::Brick,
                ..FillStitch::default()
            }),
        );
        let first = add("twin", square(-40.0, 20.0), Stitch::Fill(FillStitch::default()));
        let second = add("twin", square(-20.0, 20.0), Stitch::Fill(FillStitch::default()));
        let third = add(
            "stop trim here",
            square(0.0, 20.0),
            Stitch::Ripple(crate::model::RippleStitch::default()),
        );
        // One cut to, kept whole under what's over it, and left by a
        // way drawn.
        let under = add("under", square(20.0, 20.0), Stitch::Fill(FillStitch::default()));
        d.object_mut(under).unwrap().trim_before = true;
        d.object_mut(under).unwrap().keep = true;
        d.object_mut(under).unwrap().carry_after =
            Some(Carry::Along(vec![pt(30.0, 30.0), pt(35.0, 32.5), pt(40.0, 30.0)]));
        // (And its stitches set by hand.)
        let by_hand = vec![crate::model::StitchRun {
            points: vec![pt(20.0, 20.0), pt(22.5, 20.0), pt(25.0, 20.5), pt(25.0, 23.25)],
            layers: vec![(0, crate::stitch::Layer::Underlay), (2, crate::stitch::Layer::Top)],
        }];
        d.set_stitches(under, by_hand.clone()).unwrap();
        d.object_mut(first).unwrap().carry_after = Some(Carry::Jump);
        d.object_mut(second).unwrap().trim_after = true;
        d.object_mut(second).unwrap().start = Some(pt(-15.0, 20.0));
        d.object_mut(second).unwrap().end = Some(pt(-10.0, 25.0));
        d.object_mut(third).unwrap().stop_after = true;
        d.object_mut(third).unwrap().locked = true;

        // Words still words, a photo still its picture, a thing hidden,
        // a layer, a group, and the cloth it's for.
        let fonts = crate::text::testing::fonts();
        let mut words = Lettering::new("HI\nYOU", "Graduate", 8.0);
        words.italic = true;
        words.baseline = crate::model::Baseline::Arc { radius: 30.0 };
        words.placement = Transform::translate(pt(20.0, 50.0));
        words.link(0, Some(crate::model::Link::Jump));
        words.link(1, Some(crate::model::Link::Trim));
        let words = d.add(crate::text::object(words, &fonts, Color::rgb(90, 0, 90)).unwrap());
        // (And words made a shape, which keeps what they were.)
        let shaped = crate::text::object(Lettering::new("OK", "Graduate", 6.0), &fonts, Color::BLACK).unwrap();
        let shaped = d.add(shaped);
        d.object_mut(shaped).unwrap().create_outlines();
        d.object_mut(shaped)
            .unwrap()
            .transform(Transform::translate(pt(-30.0, -40.0)));
        let picture = crate::raster::Raster::from_fn(8, 6, |x, y| [(x * 30) as u8, (y * 40) as u8, 128, 255]);
        let photo = d.add_photo("cat", crate::raster::testing::png(&picture), 24.0).unwrap();
        d.object_mut(photo)
            .unwrap()
            .transform(Transform::translate(pt(-30.0, 60.0)));
        // A sketch it's drawn over, turned a little, and another that's
        // hidden.
        let sketch = crate::raster::Raster::from_fn(4, 2, |x, _| [0, 0, (x * 60) as u8, 255]);
        let sketch = d
            .add_reference("sketch", crate::raster::testing::png(&sketch), 80.0)
            .unwrap();
        let turned = d.reference_mut(sketch).unwrap();
        turned.transform(Transform::rotate(0.25));
        turned.locked = true;
        turned.set_strength(0.35);
        let hidden = d
            .add_reference("cat", crate::raster::testing::png(&picture), 40.0)
            .unwrap();
        d.reference_mut(hidden).unwrap().hidden = true;
        d.object_mut(first).unwrap().hidden = true;
        // (And one said to have been turned: how far is kept with it.)
        d.object_mut(second).unwrap().angle = -30.0;
        let above = d.add_layer("above");
        assert!(d.set_layer(third, Some(above)));
        d.group(&[first, second], "twins").unwrap();
        d.fabric = crate::model::Fabric::Knit;
        d.settings.connect = 3.5;
        d.settings.blend = 2.0;
        d.settings.narrow_satin = 1.2;
        // Who made it and how it's shown, and the spool a thread is.
        d.author = "Ana".into();
        d.notes = "For the \"red\" towels <second batch>.\nTwo of them.".into();
        d.view = crate::model::View {
            unit: crate::model::Unit::Inch,
            grid: Some(3.175),
            cloth: Some(Color::rgb(30, 30, 40)),
            weave: Some(crate::weave::Weave::Denim),
            // (Two guides, a level one turned and an upright one.)
            ruled: vec![
                crate::model::Ruled {
                    upright: false,
                    at: -12.5,
                    about: 4.0,
                    turn: 30.0,
                },
                crate::model::Ruled::straight(true, 30.0),
            ],
        };
        d.object_mut(second).unwrap().spool = Some(crate::model::Spool {
            chart: "Madeira Polyneon".into(),
            number: "1990".into(),
            name: String::new(),
        });

        let kept = design_to_svg(&d);
        // The picture is in it once, and shown over its photo's frame.
        assert_eq!(kept.matches("data:image/png;base64,").count(), 2);
        // What it's drawn over is under everything, as strong as it's
        // shown.
        let laid = kept.find(r##"<use id="reference-1" xlink:href="#picture-2" transform="matrix(77.513 19.7923 "##);
        assert!(laid.is_some_and(|at| at < kept.find("<path").unwrap()), "{kept}");
        assert!(kept.contains(r#"opacity="0.35" data-broidy="{}"/>"#), "{kept}");
        assert!(
            kept.contains(
                r##"<use id="reference-2" xlink:href="#picture-1" transform="matrix(40 0 0 30 -20 -15)" opacity="0.5" visibility="hidden""##
            ),
            "{kept}"
        );
        assert!(
            kept.contains(r##"<use id="picture-1-1" xlink:href="#picture-1" transform="matrix(24 0 0 18 -42 51)""##),
            "{kept}"
        );
        assert!(kept.contains(r#"id="maze_meander""#), "{kept}");
        assert!(
            kept.contains(
                r#"id="hearts_meander_crossings=1_l=1.5_pad=1.5_pattern=heart_random=80_rot=30_scale=5_seed=7_smooth=40_s=2.5""#
            ),
            "{kept}"
        );
        assert!(kept.contains(r#"id="coat_flow""#), "{kept}");
        // (A tartan's stripes one way only, in its name too.)
        assert!(
            kept.contains(r#"id="checks_tartan_a=45_oneway_sett=c80000:4+003c00:1.5_s=0.6""#),
            "{kept}"
        );
        assert!(kept.contains(r#"id="mane_flow_a=70_avar=8_link=connected_curve=55_curvevar=35_jitter=25_jump=4.5_l=1.8_over=1_pad=0.6_r=2_pattern=hair_seed=9_min=0.7_s=1.1_svar=10_stroke=12_strokevar=40""#), "{kept}");
        assert!(kept.contains(r#"id="twin_fill_a=0_join=jump_hide=1""#), "{kept}");
        assert!(kept.contains(r#"id="twin_fill_a=0_trim_st=0.125_en=0.375""#), "{kept}");
        assert!(kept.contains(r#"id="here_ripple_stop_lock=1""#), "{kept}");
        assert!(
            kept.contains(r#"id="under_fill_a=0_trimbefore_keep_via=30:30+35:32.5+40:30""#),
            "{kept}"
        );
        assert!(
            kept.contains("_colors=fac800+141414_") && kept.contains("_mitred_"),
            "{kept}"
        );
        // Opened again it's the design it was (its outlines to the ten
        // thousandth of a millimetre), however it's asked to be placed;
        // and saved again, the same file.
        let (back, notes) = design_from_svg(kept.as_bytes(), "another name", &SvgOptions::default()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        let mut rounded = d.clone();
        for object in &mut rounded.objects {
            object.path = Path::from_svg(&object.path.to_svg(4)).unwrap();
        }
        assert_eq!(back, rounded);
        assert_eq!(design_to_svg(&back), kept);
        assert_eq!(back.object(under).unwrap().own_stitches().unwrap().runs, by_hand);
        assert!(kept.contains("U 2000,2000 2250,2000 T 2500,2050 2500,2325"), "{kept}");
        assert!(kept.contains(r#"id="sweep_fill_a=0_pattern=brick_turning""#), "{kept}");
        let was = back.object(shaped).unwrap();
        assert!(was.lettering.is_none() && was.outlined.as_ref().is_some_and(|words| words.text == "OK"));
        let links = &back.object(words).unwrap().lettering.as_ref().unwrap().links;
        assert!(links.len() == 2 && links.iter().all(|link| link.gate.is_some()));
        // Its words can be set again, and it sews the same.
        let mut again = back.clone();
        crate::text::reset(again.object_mut(words).unwrap(), &fonts).unwrap();
        let close_to = |a: &Path, b: &Path| {
            close(a.tight_bounds().min, b.tight_bounds().min) && close(a.tight_bounds().max, b.tight_bounds().max)
        };
        assert!(close_to(
            &again.object(words).unwrap().path,
            &back.object(words).unwrap().path
        ));
        let (was, is) = (crate::plan::plan(&d), crate::plan::plan(&back));
        assert!(
            was.stitch_count().abs_diff(is.stitch_count()) <= was.stitch_count() / 200,
            "{} {}",
            was.stitch_count(),
            is.stitch_count()
        );

        // A shape renamed in another program is sewn as its new name
        // says, and is otherwise the object it was.
        let renamed = kept.replace(r#"id="leaf_fill_a=30_"#, r#"id="frond_fill_a=75_"#);
        assert_ne!(renamed, kept);
        let (other, _) = design_from_svg(renamed.as_bytes(), "kept", &SvgOptions::default()).unwrap();
        let (leaf, frond) = (&back.objects[0], &other.objects[0]);
        assert_eq!(frond.name, "frond");
        let turned = |o: &Object| match &o.stitch {
            Stitch::Fill(f) => FillStitch {
                angle: 0.0,
                ..f.clone()
            },
            _ => panic!("a fill"),
        };
        assert!(matches!(&frond.stitch, Stitch::Fill(f) if f.angle == 75.0));
        assert_eq!(
            (turned(frond), frond.id, &frond.path),
            (turned(leaf), leaf.id, &leaf.path)
        );
        assert_eq!(other.objects[1..], back.objects[1..]);
        // One redrawn there has its new outline.
        let redrawn = kept.replace(
            r#"d="M -40 -40 L -30 -40 L -30 -30 L -40 -30 Z""#,
            r#"d="M -40 -40 L -25 -40 L -25 -30 L -40 -30 Z""#,
        );
        assert_ne!(redrawn, kept);
        let (other, _) = design_from_svg(redrawn.as_bytes(), "kept", &SvgOptions::default()).unwrap();
        let bar = other.objects.iter().find(|o| o.name == "bar").unwrap();
        assert!((bar.path.tight_bounds().width() - 15.0).abs() < 1e-9);
        assert!(matches!(&bar.stitch, Stitch::Satin(s) if s.column == SatinColumn::Auto));

        // From a program that keeps only the drawing and its names, each
        // object is what its name says: sewn the same way, its lettering
        // outlines and its photo a frame, and what was hidden left out.
        let mut bare = String::new();
        let mut rest = kept.as_str();
        while let Some(at) = rest.find(" data-broidy=\"") {
            bare.push_str(&rest[..at]);
            let after = &rest[at + 14..];
            rest = &after[after.find('"').unwrap() + 1..];
        }
        bare.push_str(rest);
        assert!(!bare.contains("data-broidy") && bare.contains("<path id=\"leaf_fill"));
        let (plain, notes) = design_from_svg(bare.as_bytes(), "kept", &SvgOptions::default()).unwrap();
        assert_eq!(notes.len(), 2, "{notes:?}");
        // (Its photo's picture, and the one it's drawn over that shows.)
        assert!(notes[0].contains("cat is left as its frame") && notes[1].contains("2 pictures left out"));
        assert_eq!((plain.hoop, plain.name.as_str()), (d.hoop, "kept"));
        assert_eq!(plain.objects.len(), d.objects.len() - 1);
        for a in d.objects.iter().filter(|o| !o.hidden) {
            let name = if a.name == "stop trim here" { "here" } else { &a.name };
            let b = plain
                .objects
                .iter()
                .find(|o| o.name == name)
                .unwrap_or_else(|| panic!("{name}"));
            // (A guide comes back by way of a name: to the thousandth.
            // Words and pictures don't come back at all.)
            let stitches = |o: &Object| match &o.stitch {
                Stitch::Fill(f) => (
                    Stitch::Fill(FillStitch {
                        guide: None,
                        ..f.clone()
                    }),
                    f.guide.as_ref().map(|g| g.to_svg(2)),
                ),
                other => (other.clone(), None),
            };
            if !matches!(a.stitch, Stitch::Photo(_)) {
                assert_eq!(stitches(a), stitches(b), "{name}");
                assert_eq!(a.fill_rule, b.fill_rule, "{name}");
            }
            assert_eq!(
                (a.thread, a.trim_after, a.stop_after, a.carry_after.clone(), a.locked),
                (b.thread, b.trim_after, b.stop_after, b.carry_after.clone(), b.locked),
                "{name}"
            );
            assert_eq!(
                (a.trim_before, a.keep, &a.name),
                (b.trim_before, b.keep, &b.name.replace("here", "stop trim here")),
                "{name}"
            );
            assert!(b.lettering.is_none());
            assert_eq!(a.path.subpaths.len(), b.path.subpaths.len(), "{name}");
            assert!(close_to(&a.path, &b.path), "{name}");
            for (was, is) in [(a.start, b.start), (a.end, b.end)] {
                assert_eq!(was.is_some(), is.is_some());
                assert!(
                    was.zip(is).is_none_or(|(was, is)| was.distance(is) < 0.05),
                    "{name}: {was:?} {is:?}"
                );
            }
        }

        // A design with nothing in it yet opens as one; one from a later
        // engine is refused.
        let empty = Design::new("blank");
        assert_eq!(
            design_from_svg(design_to_svg(&empty).as_bytes(), "", &SvgOptions::default())
                .unwrap()
                .0,
            empty
        );
        let later = design_to_svg(&empty).replace("&quot;broidy&quot;:1", "&quot;broidy&quot;:99");
        assert_eq!(
            design_from_svg(later.as_bytes(), "", &SvgOptions::default()).unwrap_err(),
            SvgError::TooNew(99)
        );
    }

    #[test]
    fn whats_left_out_is_said_and_whats_not_a_drawing_is_refused() {
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="40mm" viewBox="0 0 40 40">
                <rect width="10" height="10"/>
                <text x="5" y="30" font-family="Nowhere" font-size="8">Hello</text>
                <image width="2" height="1" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII="/>
            </svg>"##,
        );
        assert_eq!(drawn.objects.len(), 1);
        assert_eq!(drawn.objects[0].thread, Color::BLACK);
        assert_eq!(drawn.notes.len(), 2, "{:?}", drawn.notes);
        assert!(
            drawn.notes[0].starts_with("1 picture left out") && drawn.notes[1].starts_with("1 piece of text left out")
        );
        let empty = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#;
        assert_eq!(
            import_svg(empty.as_bytes(), &SvgOptions::default()).err(),
            Some(SvgError::Empty)
        );
        assert!(matches!(
            import_svg(b"not a drawing", &SvgOptions::default()),
            Err(SvgError::Malformed(_))
        ));
    }

    /// Graduate, a font of outlines, and two drawn in single lines:
    /// Hershey Sans (`../text/testdata`) and EMS Tech (the repository's
    /// `fonts/`, its license in `fonts/licenses`).
    fn with_line_fonts() -> SvgOptions {
        let mut fonts = crate::text::testing::fonts();
        fonts.add(include_bytes!("../text/testdata/hershey-sans.ttf").to_vec());
        fonts.add(include_bytes!("../../../fonts/ems-tech.ttf").to_vec());
        SvgOptions {
            fonts,
            ..SvgOptions::default()
        }
    }

    #[test]
    fn text_in_a_font_of_single_lines_is_sewn_along_its_strokes_however_straight_and_few() {
        let options = with_line_fonts();
        let (red, blue) = (Color::rgb(0xc8, 0, 0), Color::rgb(0, 0, 0xff));
        // Filled; drawn round, thin and wide; both.
        let paints = [
            (r##"fill="#c80000""##, red, false),
            (r##"fill="none" stroke="#0000ff" stroke-width="0.3""##, blue, false),
            (r##"fill="none" stroke="#0000ff" stroke-width="1.5""##, blue, true),
            (r##"fill="#c80000" stroke="#0000ff" stroke-width="0.3""##, blue, false),
        ];
        let mut wrong: Vec<String> = Vec::new();
        for (paint, thread, wide) in paints {
            for font in ["Hershey Sans", "EMS Tech", "Graduate"] {
                for words in ["I", "-", "_", "|", "l-l", "I I", "HI"] {
                    let said = format!("{words:?} in {font}, {paint}");
                    let drawing = format!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="40mm" viewBox="0 0 60 40">
                            <text x="10" y="30" font-family="{font}" font-size="12" {paint}>{words}</text>
                        </svg>"##
                    );
                    let drawn = match import_svg(drawing.as_bytes(), &options) {
                        Ok(drawn) => drawn,
                        Err(e) => {
                            wrong.push(format!("{said}: {e}"));
                            continue;
                        }
                    };
                    if !drawn.notes.is_empty() {
                        wrong.push(format!("{said}: {:?}", drawn.notes));
                    }
                    let mut design = Design::new("t");
                    for object in &drawn.objects {
                        design.add(object.clone());
                    }
                    let sewn = crate::plan::plan(&design);
                    if sewn.stitch_count() == 0 {
                        wrong.push(format!("{said}: nothing sewn"));
                    }
                    // In a font of single lines: its strokes, once each,
                    // in a running stitch that goes from one to the next
                    // where they touch, as lettering in it is sewn (a
                    // satin along them where the line round them is as
                    // wide as one), in the thread it's drawn in.
                    let kinds: Vec<String> = (drawn.objects.iter())
                        .map(|o| format!("{} {:?} {}", o.stitch.kind(), o.thread, o.path.is_closed()))
                        .collect();
                    if font != "Graduate" {
                        let along = match drawn.objects.as_slice() {
                            [only] => {
                                let stitch = match &only.stitch {
                                    Stitch::Run(run) => run.joined && !wide,
                                    Stitch::Satin(satin) => wide && (satin.width - 1.5).abs() < 1e-3,
                                    _ => false,
                                };
                                stitch && only.path.subpaths.iter().all(|s| !s.closed) && only.thread == thread
                            }
                            _ => false,
                        };
                        if !along {
                            wrong.push(format!("{said}: {kinds:?}"));
                        }
                        // (EMS Tech's underline leans a little.)
                        let round = drawn
                            .objects
                            .iter()
                            .fold(Rect::EMPTY, |r, o| r.union(o.path.tight_bounds()));
                        let upright = matches!(words, "I" | "|");
                        let level = matches!(words, "-" | "_");
                        if (upright && !(round.height() > 6.0 && round.width() < 0.2))
                            || (level && !(round.width() > 2.0 && round.height() < 0.15 * round.width()))
                        {
                            wrong.push(format!("{said}: drawn over {round:?}"));
                        }
                    } else if drawn.objects.iter().any(|o| o.path.subpaths.iter().any(|s| !s.closed)) {
                        wrong.push(format!("{said}: {kinds:?}"));
                    }
                }
            }
        }
        // Among other things, a lone stroke is one of them, and nothing
        // is said to be left out.
        let drawn = import_svg(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="40mm" viewBox="0 0 60 40">
                <rect x="2" y="2" width="10" height="10" fill="#008000"/>
                <g fill="#c80000"><text x="30" y="30" font-family="Hershey Sans" font-size="12">I</text></g>
                <text x="40" y="30" font-family="Hershey Sans" font-size="12" fill="#0000ff">-</text>
            </svg>"##,
            &options,
        )
        .unwrap();
        let threads: Vec<Color> = drawn.objects.iter().map(|o| o.thread).collect();
        if drawn.notes.len() + threads.len() != 3 || threads[1..] != [red, blue] {
            wrong.push(format!("among others: {threads:?} {:?}", drawn.notes));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What Inkscape puts on the clipboard for a 30 × 20 mm box, a
    /// ring 24 mm across with a 2 mm line and a thin wave, copied out
    /// of a page in millimetres: lengths in pixels, the shapes in a
    /// group that scales them.
    const COPIED: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!-- Created with Inkscape (http://www.inkscape.org/) -->

<svg
   version="1.1"
   id="svg1"
   xml:space="preserve"
   width="227.6467"
   height="159.55939"
   xmlns="http://www.w3.org/2000/svg"
   xmlns:svg="http://www.w3.org/2000/svg"><defs
     id="defs1" /><g
     id="g1"
     transform="matrix(3.7795276,0,0,3.7795276,-37.27115,-37.795276)"><rect
       id="box"
       x="10"
       y="10"
       width="30"
       height="20"
       fill="#c0392b" /><circle
       id="dot"
       cx="55"
       cy="35"
       r="12"
       fill="#2a6fb0"
       stroke="#1b2a41"
       stroke-width="2" /><path
       id="wave"
       d="M 10,50 C 25,40 40,60 70,48"
       fill="none"
       stroke="#2e8b57"
       stroke-width="0.5" /></g></svg>
"##;

    #[test]
    fn an_svg_is_told_by_its_first_tag() {
        assert!(is_svg(COPIED.as_bytes()));
        assert!(is_svg(b"\xef\xbb\xbf  <svg/>"));
        assert!(is_svg(
            br#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "x.dtd"><svg:svg xmlns:svg="s">"#
        ));
        // What isn't one: other text, other XML, a web page with one
        // in it, a picture, nothing.
        assert!(!is_svg(b"a note that says <svg> somewhere"));
        assert!(!is_svg(br#"<?xml version="1.0"?><html><svg/></html>"#));
        assert!(!is_svg(b"<svgs/>"));
        assert!(!is_svg(b"<!-- never closed <svg/>"));
        assert!(!is_svg(b"\x89PNG\r\n\x1a\n"));
        assert!(!is_svg(b""));
    }

    #[test]
    fn a_drawing_copied_elsewhere_is_added_to_a_design_at_its_size_about_the_hoops_middle() {
        let mut design = Design::new("patch");
        let there = design.add(Object::new(
            Path::rect(Rect::new(pt(-40.0, -40.0), pt(-30.0, -30.0))),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let (ids, notes) = add_svg(&mut design, COPIED.as_bytes(), &SvgOptions::default()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        // Sewn after what was there, in the drawing's order: the box,
        // the ring's fill and its line, the wave.
        assert_eq!(design.objects.len(), 5);
        assert_eq!(design.objects[0].id, there);
        assert_eq!(ids, design.objects[1..].iter().map(|o| o.id).collect::<Vec<_>>());
        let of = |id: ObjectId| design.object(id).unwrap();
        let bounds = |id: ObjectId| of(id).path.tight_bounds();
        // At the size it was drawn: the box 30 × 20 mm, the ring 24 across.
        let (wide, high) = (bounds(ids[0]).width(), bounds(ids[0]).height());
        assert!(
            (wide - 30.0).abs() < 1e-3 && (high - 20.0).abs() < 1e-3,
            "{wide} × {high}"
        );
        assert!((bounds(ids[1]).width() - 24.0).abs() < 1e-3);
        assert!(matches!(of(ids[0]).stitch, Stitch::Fill(_)));
        assert_eq!(of(ids[0]).thread, Color::rgb(0xc0, 0x39, 0x2b));
        // The ring's 2 mm line a satin as wide, the thin wave a running stitch.
        assert!(matches!(&of(ids[2]).stitch, Stitch::Satin(s) if (s.width - 2.0).abs() < 1e-3));
        assert!(matches!(of(ids[3]).stitch, Stitch::Run(_)));
        // The middle of what's drawn at the middle of the hoop.
        let all = ids.iter().fold(Rect::EMPTY, |r, id| r.union(bounds(*id)));
        assert!(close(all.center(), Point::ZERO), "{all:?}");

        // A design saved as a drawing, pasted: its objects come without
        // the layer and the group they were in there.
        let mut saved = Design::new("saved");
        let a = saved.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0))),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        let b = saved.add(Object::new(
            Path::rect(Rect::new(pt(20.0, 0.0), pt(30.0, 10.0))),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        saved.group(&[a, b], "twins").unwrap();
        let (pasted, _) = add_svg(&mut design, design_to_svg(&saved).as_bytes(), &SvgOptions::default()).unwrap();
        assert_eq!(pasted.len(), 2);
        assert!(
            pasted
                .iter()
                .all(|id| of_in(&design, *id).group.is_none() && of_in(&design, *id).layer.is_none())
        );
        assert!(design.groups.is_empty());

        // What can't be brought in leaves the design as it was.
        let before = design.clone();
        assert!(matches!(
            add_svg(&mut design, b"not a drawing", &SvgOptions::default()),
            Err(SvgError::Malformed(_))
        ));
        let empty = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#;
        assert_eq!(
            add_svg(&mut design, empty.as_bytes(), &SvgOptions::default()).err(),
            Some(SvgError::Empty)
        );
        assert_eq!(design, before);
    }

    #[test]
    fn a_name_with_what_xml_cant_hold_in_it_is_still_saved_to_a_file_that_opens() {
        // A control character in the design's name and in an object's
        // (as a drawing's `_x01_` gives one, or an agent, or a paste).
        let mut design = Design::new("A\u{1}B");
        let leaf = design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(10.0, 10.0))),
            Stitch::Fill(FillStitch::default()),
            Color::BLACK,
        ));
        design.object_mut(leaf).unwrap().name = "Leaf\u{1}\u{7} one\u{ffff}".into();
        let saved = design_to_svg(&design);
        let (opened, notes) = design_from_svg(saved.as_bytes(), "x", &SvgOptions::default()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        // The design it was; an object's name, which is its shape's in
        // the drawing, without what no text file can say.
        assert_eq!(opened.name, "A\u{1}B");
        assert_eq!(opened.objects.len(), 1);
        assert_eq!(opened.objects[0].name, "Leaf one");
        assert_eq!(opened.objects[0].path, design.objects[0].path);
        // And read as any drawing by what knows nothing of the design:
        // its title and the shape's name are plain.
        assert!(saved.contains("<title>AB</title>"), "{saved}");

        // The same from a drawing whose shape is named so.
        let drawn = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="40mm" viewBox="0 0 40 40">
                <path id="Leaf_x01_" d="M10 10 L30 10 L30 30 Z" fill="red"/>
            </svg>"##,
        );
        let mut design = Design::new("drawn");
        for object in drawn.objects {
            design.add(object);
        }
        assert!(design.objects[0].name.contains('\u{1}'));
        let saved = design_to_svg(&design);
        let (opened, _) = design_from_svg(saved.as_bytes(), "x", &SvgOptions::default()).unwrap();
        assert_eq!(opened.objects[0].name, design.objects[0].name.replace('\u{1}', ""));
    }

    fn of_in(design: &Design, id: ObjectId) -> &Object {
        design.object(id).unwrap()
    }
}
