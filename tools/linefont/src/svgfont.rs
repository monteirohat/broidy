//! Reading an SVG font: letters drawn as strokes, not as shapes.

use broidy_engine::geom::{Path, Point, Segment};

/// A place in the font's own units: whole numbers, y up.
pub type At = (i32, i32);

/// A straight line to `to`, or with `bend` a curve to it (a quadratic
/// curve, the kind a TrueType font holds, `bend` its control point).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub bend: Option<At>,
    pub to: At,
}

/// One stroke of a letter, from `start` along its steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub start: At,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Glyph {
    pub letter: char,
    pub advance: i32,
    pub strokes: Vec<Stroke>,
}

#[derive(Clone, Debug)]
pub struct SvgFont {
    pub units_per_em: i32,
    pub ascent: i32,
    pub descent: i32,
    pub cap_height: i32,
    pub x_height: i32,
    /// How far on a letter moves the pen when it doesn't say.
    pub advance: i32,
    /// The letters, in the order of their code points.
    pub glyphs: Vec<Glyph>,
    /// Strokes left out for being no longer than a point.
    pub dots: usize,
}

/// How far a curve made for the font may stray from the one drawn, in
/// the font's units (a thousandth of the letters' size or so).
const CLOSE: f64 = 0.25;

pub fn read(svg: &str) -> Result<SvgFont, String> {
    let reading = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(svg, reading).map_err(|e| e.to_string())?;
    let font = doc
        .descendants()
        .find(|n| n.has_tag_name("font"))
        .ok_or("no <font> in the file")?;
    let face = font
        .children()
        .find(|n| n.has_tag_name("font-face"))
        .ok_or("no <font-face> in the font")?;
    let number = |node: roxmltree::Node, name: &str| {
        node.attribute(name)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .map(|v| v.round() as i32)
    };
    let units_per_em = number(face, "units-per-em").unwrap_or(1000);
    let advance = number(font, "horiz-adv-x").unwrap_or(units_per_em / 2);
    let mut out = SvgFont {
        units_per_em,
        ascent: number(face, "ascent").unwrap_or(units_per_em * 4 / 5),
        descent: number(face, "descent").unwrap_or(-units_per_em / 5),
        cap_height: number(face, "cap-height").unwrap_or(0),
        x_height: number(face, "x-height").unwrap_or(0),
        advance,
        glyphs: Vec::new(),
        dots: 0,
    };
    for node in font.children().filter(|n| n.has_tag_name("glyph")) {
        // (A glyph for several letters at once, or for none, is one
        // only a font's own rules could reach: there are none here.)
        let mut letters = node.attribute("unicode").unwrap_or_default().chars();
        let (Some(letter), None) = (letters.next(), letters.next()) else {
            continue;
        };
        if letter as u32 >= 0xFFFF || out.glyphs.iter().any(|g| g.letter == letter) {
            continue;
        }
        let drawn = node.attribute("d").unwrap_or_default();
        let path = if drawn.trim().is_empty() {
            Path::new()
        } else {
            Path::from_svg(drawn).map_err(|e| format!("the glyph for {letter:?}: {e}"))?
        };
        let mut strokes = Vec::new();
        for subpath in &path.subpaths {
            let mut segments = subpath.segments.clone();
            if subpath.closed && subpath.end().distance(subpath.start) > 1e-9 {
                segments.push(Segment::Line(subpath.start));
            }
            match stroke(subpath.start, &segments) {
                Some(stroke) => strokes.push(stroke),
                None => out.dots += 1,
            }
        }
        out.glyphs.push(Glyph {
            letter,
            advance: number(node, "horiz-adv-x").unwrap_or(advance),
            strokes,
        });
    }
    out.glyphs.sort_by_key(|g| g.letter);
    if out.glyphs.is_empty() {
        return Err("no letters in the font".into());
    }
    Ok(out)
}

fn whole(p: Point) -> At {
    (p.x.round() as i32, p.y.round() as i32)
}

/// A stroke in whole units, its cubic curves as quadratic ones. None
/// when nothing of it is left: it was a point.
fn stroke(start: Point, segments: &[Segment]) -> Option<Stroke> {
    let mut steps: Vec<Step> = Vec::new();
    let mut from = start;
    for &segment in segments {
        match segment {
            Segment::Line(p) => steps.push(Step {
                bend: None,
                to: whole(p),
            }),
            Segment::Quad(c, p) => steps.push(Step {
                bend: Some(whole(c)),
                to: whole(p),
            }),
            Segment::Cubic(c1, c2, p) => quads(from, c1, c2, p, 0, &mut steps),
        }
        from = segment.end();
    }
    // Steps that go nowhere, once in whole units, are dropped; a bend
    // that isn't one (it's on the line already) is a straight line.
    let start = whole(start);
    let mut kept: Vec<Step> = Vec::new();
    let mut at = start;
    for mut step in steps {
        if step.bend.is_some_and(|b| b == at || b == step.to) {
            step.bend = None;
        }
        if step.to == at && step.bend.is_none() {
            continue;
        }
        at = step.to;
        kept.push(step);
    }
    (!kept.is_empty()).then_some(Stroke { start, steps: kept })
}

/// A cubic curve as quadratic ones: one where one is close enough, or
/// else each half of it the same way.
fn quads(p0: Point, c1: Point, c2: Point, p3: Point, depth: u32, out: &mut Vec<Step>) {
    // (How far the best single quadratic curve strays from the cubic.)
    let off = Point::new(
        p3.x - 3.0 * c2.x + 3.0 * c1.x - p0.x,
        p3.y - 3.0 * c2.y + 3.0 * c1.y - p0.y,
    );
    let strays = off.length() * 3f64.sqrt() / 36.0;
    if strays <= CLOSE || depth >= 8 {
        let bend = Point::new(
            (3.0 * (c1.x + c2.x) - p0.x - p3.x) / 4.0,
            (3.0 * (c1.y + c2.y) - p0.y - p3.y) / 4.0,
        );
        out.push(Step {
            bend: Some(whole(bend)),
            to: whole(p3),
        });
        return;
    }
    let mid = |a: Point, b: Point| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let (a, b, c) = (mid(p0, c1), mid(c1, c2), mid(c2, p3));
    let (ab, bc) = (mid(a, b), mid(b, c));
    let middle = mid(ab, bc);
    quads(p0, a, ab, middle, depth + 1, out);
    quads(middle, bc, c, p3, depth + 1, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: &str = r#"<?xml version="1.0"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg xmlns="http://www.w3.org/2000/svg"><defs><font id="f" horiz-adv-x="400">
<font-face font-family="Test" units-per-em="1000" ascent="800" descent="-200" cap-height="700" x-height="500"/>
<missing-glyph horiz-adv-x="400"/>
<glyph unicode="T" horiz-adv-x="600" d="M 0 700 L 600 700 M 300 700.4 L 300 0"/>
<glyph unicode=" " glyph-name="space"/>
<glyph unicode="C" d="M500 600c-300 200 -500 -100 -400 -400 M 10 10 L 10.2 10.1"/>
<glyph unicode="fi" d="M0 0 L 5 5"/>
<glyph glyph-name="alt" d="M0 0 L 5 5"/>
<glyph unicode="O" d="M0 0h400v600h-400z"/>
</font></defs></svg>"#;

    #[test]
    fn a_fonts_letters_are_read_as_their_strokes() {
        let font = read(FONT).unwrap();
        assert_eq!(
            (font.units_per_em, font.ascent, font.descent, font.advance),
            (1000, 800, -200, 400)
        );
        assert_eq!((font.cap_height, font.x_height), (700, 500));
        // In the order of their code points; the ones no single letter
        // stands for left out.
        let letters: String = font.glyphs.iter().map(|g| g.letter).collect();
        assert_eq!(letters, " COT");
        let t = &font.glyphs[3];
        assert_eq!(t.advance, 600);
        assert_eq!(t.strokes.len(), 2);
        assert_eq!(
            t.strokes[1],
            Stroke {
                start: (300, 700),
                steps: vec![Step {
                    bend: None,
                    to: (300, 0)
                }]
            }
        );
        assert_eq!((font.glyphs[0].advance, font.glyphs[0].strokes.len()), (400, 0));
        // A curve comes to quadratic ones that end where it ends; the
        // stroke too short to be one is counted and dropped.
        let c = &font.glyphs[1];
        assert_eq!(c.strokes.len(), 1);
        assert_eq!(font.dots, 1);
        assert_eq!(c.strokes[0].start, (500, 600));
        assert!(c.strokes[0].steps.len() >= 2 && c.strokes[0].steps.iter().all(|s| s.bend.is_some()));
        assert_eq!(c.strokes[0].steps.last().unwrap().to, (100, 200));
        // A closed stroke goes back to where it began.
        let o = &font.glyphs[2];
        assert_eq!(o.strokes[0].steps.len(), 4);
        assert_eq!(o.strokes[0].steps[3].to, o.strokes[0].start);
        assert!(read("<svg xmlns='http://www.w3.org/2000/svg'/>").is_err());
    }

    #[test]
    fn quadratic_curves_stay_close_to_the_cubic_they_stand_for() {
        let (p0, c1, c2, p3) = (
            Point::new(0.0, 0.0),
            Point::new(0.0, 550.0),
            Point::new(450.0, 1000.0),
            Point::new(1000.0, 1000.0),
        );
        let mut steps = Vec::new();
        quads(p0, c1, c2, p3, 0, &mut steps);
        assert!(steps.len() > 1);
        // Points along the quadratic curves, each against the cubic
        // flattened fine.
        let mut cubic = vec![p0];
        broidy_engine::geom::flatten_cubic(p0, c1, c2, p3, 0.01, &mut cubic);
        let mut from = (0.0, 0.0);
        for step in &steps {
            let (c, to) = (step.bend.unwrap(), step.to);
            for k in 0..=10 {
                let t = f64::from(k) / 10.0;
                let u = 1.0 - t;
                let p = Point::new(
                    u * u * from.0 + 2.0 * u * t * f64::from(c.0) + t * t * f64::from(to.0),
                    u * u * from.1 + 2.0 * u * t * f64::from(c.1) + t * t * f64::from(to.1),
                );
                let near = broidy_engine::geom::polyline::nearest(&cubic, p).unwrap().distance;
                assert!(near < 1.5, "{near} at {p:?}");
            }
            from = (f64::from(to.0), f64::from(to.1));
        }
    }
}
