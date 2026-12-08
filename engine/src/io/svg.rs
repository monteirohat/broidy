//! An SVG drawing brought in as objects.
//!
//! What's filled becomes a fill, a wide stroke a satin along it, and a
//! thin one a running stitch, each in the nearest thing to its color.
//! Everything a drawing program can do to a shape before it's seen
//! (transforms, styles, `use`, units, basic shapes) is resolved first, so
//! what comes in is what the drawing shows. What stitches have no word
//! for (blur, masks, see-through) is left out.

use crate::geom::{FillRule, Point, Rect, Transform};
use crate::model::{Color, Design, FillStitch, Object, RunStitch, SatinStitch, Stitch};
use crate::text::Fonts;

/// A CSS pixel, mm: what an SVG's lengths are measured in once resolved.
const PIXEL: f64 = 25.4 / 96.0;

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
}

impl std::fmt::Display for SvgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SvgError::Malformed(why) => write!(f, "not an SVG drawing: {why}"),
            SvgError::Empty => write!(f, "there's nothing in the drawing to sew"),
        }
    }
}

impl std::error::Error for SvgError {}

/// Reads an SVG drawing: the file's bytes.
pub fn import_svg(data: &[u8], options: &SvgOptions) -> Result<Imported, SvgError> {
    let bad = |why: String| SvgError::Malformed(why);
    let text = std::str::from_utf8(data).map_err(|e| bad(e.to_string()))?;
    let parsing = usvg::roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = usvg::roxmltree::Document::parse_with_options(text, parsing).map_err(|e| bad(e.to_string()))?;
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
    let mut reader = Reader {
        options,
        objects: Vec::new(),
        pictures: 0,
        set: 0,
    };
    reader.group(tree.root());
    let mut notes = Vec::new();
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
    let mut objects = reader.objects;
    if objects.is_empty() {
        return Err(SvgError::Empty);
    }
    let middle = match options.place {
        Place::DrawingCentered => objects
            .iter()
            .fold(Rect::EMPTY, |r, o| r.union(o.path.tight_bounds()))
            .center(),
        Place::PageCentered => Point::new(page.0 / 2.0, page.1 / 2.0),
    };
    for object in &mut objects {
        object.path = object.path.transformed(Transform::translate(Point::ZERO - middle));
    }
    Ok(Imported { objects, page, notes })
}

/// A drawing as a new design, in the smallest of the usual hoops that
/// holds it. What was left out is in the notes that come with it.
pub fn design_from_svg(data: &[u8], name: &str, options: &SvgOptions) -> Result<(Design, Vec<String>), SvgError> {
    let imported = import_svg(data, options)?;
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
    if let Some(hoop) = crate::model::Hoop::SIZES
        .iter()
        .find(|h| h.width >= width && h.height >= height)
    {
        design.hoop = *hoop;
    }
    Ok((design, imported.notes))
}

fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

struct Reader<'a> {
    options: &'a SvgOptions,
    objects: Vec<Object>,
    /// Pictures passed over, and pieces of text set in a font.
    pictures: usize,
    set: usize,
}

impl Reader<'_> {
    fn group(&mut self, group: &usvg::Group) {
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => self.group(inner),
                usvg::Node::Path(path) => self.path(path),
                usvg::Node::Image(_) => self.pictures += 1,
                usvg::Node::Text(text) => {
                    let before = self.objects.len();
                    self.group(text.flattened());
                    if self.objects.len() > before {
                        self.set += 1;
                    }
                }
            }
        }
    }

    fn path(&mut self, path: &usvg::Path) {
        if !path.is_visible() {
            return;
        }
        let (outline, to_mm) = crate::text::outline_of(path, PIXEL);
        if outline.is_empty() {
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
            object.named(path.id())
        });
        let stroked = path.stroke().map(|stroke| {
            let width = f64::from(stroke.width().get()) * to_mm.mean_scale();
            let stitch = if width >= self.options.satin_from {
                Stitch::Satin(SatinStitch::of_width(width))
            } else {
                Stitch::Run(RunStitch::default())
            };
            Object::new(outline.clone(), stitch, color(stroke.paint())).named(path.id())
        });
        // The one painted last is on top, and sewn last.
        let order = match path.paint_order() {
            usvg::PaintOrder::FillAndStroke => [filled, stroked],
            usvg::PaintOrder::StrokeAndFill => [stroked, filled],
        };
        self.objects.extend(order.into_iter().flatten());
    }
}

/// The thread for a paint: its color, or of a paint that's more than one
/// (a gradient), the one it starts with.
fn color(paint: &usvg::Paint) -> Color {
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
    use crate::model::SatinColumn;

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
        assert_eq!(back.hoop, crate::model::Hoop::new(70.0, 70.0));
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
}
