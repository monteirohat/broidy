//! Text: the font files an app has handed over, and words set in them
//! as outlines to sew.
//!
//! The engine never looks for fonts on the computer it runs on: the same
//! design comes to the same stitches wherever it's planned. A lettering
//! object keeps its outline in the design, so a design opens and sews
//! without its font; the font is needed only to set the words again.

use crate::geom::{FillRule, Path, Point, Transform};
use crate::model::{Align, Color, FillStitch, Lettering, Object, RunStitch, Stitch};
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

/// The outlines of a lettering's letters, where its placement puts them.
///
/// The words are laid out as a drawing program lays them out (kerning,
/// joined scripts, right-to-left), a line break starting a new line.
pub fn outline(lettering: &Lettering, fonts: &Fonts) -> Result<Path, TextError> {
    if !(lettering.size.is_finite() && (1.0..=500.0).contains(&lettering.size)) {
        return Err(TextError::Size);
    }
    if !fonts.has(&lettering.font) {
        return Err(TextError::NoFont(lettering.font.clone()));
    }
    // Laid out by the SVG reader, a unit to the millimetre. (The hairline
    // round the letters is for a single-line font's upright strokes: the
    // reader drops words that have no width, as an "I" alone would be.)
    let anchor = match lettering.align {
        Align::Start => "start",
        Align::Middle => "middle",
        Align::End => "end",
    };
    let step = lettering.size * lettering.line_spacing;
    let lines: String = lettering
        .text
        .split('\n')
        .enumerate()
        .map(|(k, line)| format!(r#"<tspan x="0" y="{}">{}</tspan>"#, k as f64 * step, escaped(line)))
        .collect();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000"><text xml:space="preserve" font-family="{}" font-size="{}" letter-spacing="{}" text-anchor="{anchor}" stroke="black" stroke-width="0.01">{lines}</text></svg>"#,
        escaped(&format!("'{}'", lettering.font.replace('\'', ""))),
        lettering.size,
        lettering.letter_spacing,
    );
    // (No other font stands in for letters this one hasn't got.)
    let reading = usvg::Options {
        fontdb: fonts.database(),
        font_family: lettering.font.clone(),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(&svg, &reading).map_err(|_| TextError::Blank)?;
    let mut all = Path::new();
    fn gather(group: &usvg::Group, all: &mut Path) {
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => gather(inner, all),
                usvg::Node::Text(text) => gather(text.flattened(), all),
                usvg::Node::Path(path) => all.subpaths.extend(outline_of(path, 1.0).0.subpaths),
                usvg::Node::Image(_) => {}
            }
        }
    }
    gather(tree.root(), &mut all);
    all.subpaths.retain(|s| s.closed && !s.segments.is_empty());
    if all.is_empty() {
        return Err(TextError::Blank);
    }
    Ok(all.transformed(lettering.placement))
}

/// Points of an outline this near each other, mm, are the same point.
const SAME: f64 = 0.005;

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
pub fn object(lettering: Lettering, fonts: &Fonts, thread: Color) -> Result<Object, TextError> {
    let path = outline(&lettering, fonts)?;
    let mut object = Object::new(Path::new(), Stitch::Fill(FillStitch::default()), thread);
    shape(&mut object, path);
    // (Where a script's letters run into each other they're one shape.)
    object.fill_rule = FillRule::NonZero;
    object.name = lettering.text.lines().next().unwrap_or_default().to_string();
    object.lettering = Some(lettering);
    Ok(object)
}

/// Sets an object's lettering again, after its words, font or size have
/// changed: its outline is made anew, where it had been put. An object
/// that isn't lettering is left as it is.
pub fn reset(object: &mut Object, fonts: &Fonts) -> Result<(), TextError> {
    if let Some(lettering) = &object.lettering {
        let path = outline(lettering, fonts)?;
        shape(object, path);
    }
    Ok(())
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
}
