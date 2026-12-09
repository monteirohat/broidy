//! The shapes in a drawing or a picture: each thing drawn apart from
//! the rest is a shape, the way round its outside. What's inside an
//! outline (holes, or more drawn there) isn't kept.
//!
//! It doesn't matter how a thing was made (filled, or a line with some
//! width to it, in one piece or several that touch): it's the edge of
//! what's painted that's followed.

use super::fitted;
use crate::geom::{Area, Point, Rect, polyline};
use crate::io::{SvgOptions, import_svg};
use crate::model::Stitch;
use crate::raster::{Raster, edges};
use crate::text::Fonts;

/// How many shapes one file is read for, at most.
pub const MOST: usize = 60;
/// A thing this much the size of the largest, or more, is a shape;
/// smaller, it's a speck.
const LEAST: f64 = 0.012;
/// A picture is looked at no finer than this many places a side.
const FINEST: u32 = 1600;
/// An outline stays within this much of its size of where it ran.
const SLACK: f64 = 1.0 / 700.0;
/// A color as pale as this isn't paint: it's the page.
const PALE: f64 = 0.96;

/// The shapes in an SVG drawing, in reading order: none if it can't be
/// read as one, or nothing's drawn in it. Text is set in `fonts`, and
/// left out where its font isn't there.
pub fn in_drawing(svg: &[u8], fonts: &Fonts) -> Vec<Vec<Point>> {
    // (Every line as wide as it's drawn, however thin.)
    let reading = SvgOptions {
        satin_from: 0.0,
        fonts: fonts.clone(),
        ..SvgOptions::default()
    };
    let Ok(drawn) = import_svg(svg, &reading) else {
        return Vec::new();
    };
    // What each thing covers, and whether it's paint: white is what a
    // drawing's page is, unless there's nothing else.
    let mut painted = Area::empty();
    let mut pale = Area::empty();
    for object in &drawn.objects {
        let area = match &object.stitch {
            // (A hairline has no width to cover anything with: the
            // least that can be seen.)
            Stitch::Run(_) => {
                let lines: Vec<(Vec<Point>, bool)> = (object.path.flatten(0.05).into_iter())
                    .map(|line| (line.points, line.closed))
                    .collect();
                Some(Area::stroke(&lines, 0.3))
            }
            _ => object.covered(),
        };
        let Some(area) = area else { continue };
        let thread = object.thread;
        let palest = f64::from(thread.r.min(thread.g).min(thread.b)) / 255.0;
        if palest >= PALE {
            pale = pale.union(&area);
        } else {
            painted = painted.union(&area);
        }
    }
    let seen = if painted.is_empty() { pale } else { painted };
    let loops: Vec<Vec<Point>> = seen.polygons.iter().filter_map(|p| p.rings().next().cloned()).collect();
    shapes(loops, 0.0)
}

/// The shapes in a file someone chose, whichever it is: a drawing (SVG,
/// read as [`in_drawing`] reads it), or a picture (PNG, JPEG, BMP, GIF:
/// see [`in_picture`]). None, of what's neither or has nothing drawn in
/// it.
pub fn in_file(file: &[u8], fonts: &Fonts) -> Vec<Vec<Point>> {
    // A drawing says so near its start.
    let start = String::from_utf8_lossy(&file[..file.len().min(2048)]);
    if start.contains("<svg") || start.contains("<?xml") {
        in_drawing(file, fonts)
    } else {
        (Raster::decode(file))
            .map(|picture| in_picture(&picture))
            .unwrap_or_default()
    }
}

/// The shapes in a picture, in reading order: what's dark, or colored,
/// on white or on nothing.
pub fn in_picture(picture: &Raster) -> Vec<Vec<Point>> {
    let (wide, tall) = (picture.width(), picture.height());
    if wide == 0 || tall == 0 {
        return Vec::new();
    }
    // Looked at in squares of `by` of its places a side.
    let by = wide.max(tall).div_ceil(FINEST).max(1);
    let (width, height) = (wide.div_ceil(by) as usize, tall.div_ceil(by) as usize);
    // How much of each place is painted: all of it, 1.
    let ink = |white_counts: bool| -> Vec<f32> {
        let mut ink = vec![0.0f32; width * height];
        for (index, here) in ink.iter_mut().enumerate() {
            let (x0, y0) = ((index % width) as u32 * by, (index / width) as u32 * by);
            let (mut sum, mut count) = (0.0, 0.0);
            for y in y0..(y0 + by).min(tall) {
                for x in x0..(x0 + by).min(wide) {
                    let [r, g, b, a] = picture.pixel(x, y);
                    let alpha = f64::from(a) / 255.0;
                    // Half painted as pale as paint can be, and wholly a
                    // little darker: a shape's edge, blurred into the
                    // page, is where it's half and half.
                    let palest = f64::from(r.min(g).min(b)) / 255.0;
                    let color = (0.5 + (PALE - palest) / 0.08).clamp(0.0, 1.0);
                    sum += if white_counts { alpha } else { alpha * color };
                    count += 1.0;
                }
            }
            *here = (sum / f64::max(count, 1.0)) as f32;
        }
        ink
    };
    let mut painted = ink(false);
    if !painted.iter().any(|&v| v > 0.5) {
        painted = ink(true);
    }
    shapes(edges(&painted, width, height), 16.0)
}

/// A place is inside a closed line.
fn inside(line: &[Point], place: Point) -> bool {
    let mut inside = false;
    let mut before = line[line.len() - 1];
    for &point in line {
        if (before.y > place.y) != (point.y > place.y)
            && place.x < before.x + (place.y - before.y) / (point.y - before.y) * (point.x - before.x)
        {
            inside = !inside;
        }
        before = point;
    }
    inside
}

/// A closed line with the points it can do without left out.
fn thinned(line: &[Point]) -> Vec<Point> {
    if line.len() <= 8 {
        return line.to_vec();
    }
    let bounds = Rect::of(line);
    let slack = bounds.width().max(bounds.height()) * SLACK;
    // From the point furthest from the first, both ways round.
    let first = line[0];
    let far = (0..line.len())
        .max_by(|&a, &b| line[a].distance(first).total_cmp(&line[b].distance(first)))
        .unwrap_or(0);
    if far == 0 {
        return line.to_vec();
    }
    let mut there = polyline::simplify(&line[..=far], slack);
    let mut back: Vec<Point> = line[far..].to_vec();
    back.push(first);
    let mut back = polyline::simplify(&back, slack);
    there.pop();
    back.pop();
    there.extend(back);
    there
}

/// Of closed lines, the shapes: the outsides only, none a speck beside
/// the largest (which must enclose more than `tiny`), in reading order,
/// each thinned and fitted to the unit box.
fn shapes(loops: Vec<Vec<Point>>, tiny: f64) -> Vec<Vec<Point>> {
    let mut loops: Vec<(Vec<Point>, f64)> = loops
        .into_iter()
        .filter(|line| line.len() >= 3)
        .map(|line| {
            let area = polyline::signed_area(&line).abs();
            (line, area)
        })
        .collect();
    loops.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(largest) = loops.first().map(|l| l.1).filter(|&area| area > tiny) else {
        return Vec::new();
    };
    // The outsides only: not a line round a hole, nor round anything
    // inside another.
    let mut outsides: Vec<(Vec<Point>, Rect)> = Vec::new();
    for (line, area) in loops {
        if area >= LEAST * largest && !outsides.iter().any(|(outer, _)| inside(outer, line[0])) {
            let bounds = Rect::of(&line);
            outsides.push((line, bounds));
        }
    }
    // In reading order: row by row, then across.
    let mut heights: Vec<f64> = outsides.iter().map(|(_, b)| b.height()).collect();
    heights.sort_by(f64::total_cmp);
    let tall = heights[heights.len() / 2];
    outsides.sort_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y));
    let mut ordered: Vec<Vec<Point>> = Vec::new();
    let mut row: Vec<(Vec<Point>, Rect)> = Vec::new();
    let across = |row: &mut Vec<(Vec<Point>, Rect)>, ordered: &mut Vec<Vec<Point>>| {
        row.sort_by(|a, b| a.1.center().x.total_cmp(&b.1.center().x));
        ordered.extend(row.drain(..).map(|(line, _)| line));
    };
    for shape in outsides {
        if row
            .last()
            .is_some_and(|last| shape.1.center().y - last.1.center().y > 0.5 * tall)
        {
            across(&mut row, &mut ordered);
        }
        row.push(shape);
    }
    across(&mut row, &mut ordered);
    ordered
        .into_iter()
        .take(MOST)
        .map(|line| fitted(&thinned(&line)))
        .filter(|line| line.len() >= 3)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 4] = [20, 30, 90, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    /// A picture: a disc top left, a square with a hole in it top
    /// right, a small disc under the first, and a speck.
    fn picture(page: [u8; 4], ink: [u8; 4]) -> Raster {
        Raster::from_fn(400, 300, |x, y| {
            let (x, y) = (f64::from(x), f64::from(y));
            let disc = |cx: f64, cy: f64, r: f64| (x - cx).hypot(y - cy) <= r;
            let square = (220.0..340.0).contains(&x) && (30.0..150.0).contains(&y);
            let hole = (260.0..300.0).contains(&x) && (70.0..110.0).contains(&y);
            let speck = (350.0..354.0).contains(&x) && (250.0..254.0).contains(&y);
            if disc(90.0, 90.0, 60.0) || (square && !hole) || disc(90.0, 230.0, 30.0) || speck {
                ink
            } else {
                page
            }
        })
    }

    #[test]
    fn a_file_is_read_as_the_drawing_or_the_picture_it_is() {
        let fonts = Fonts::new();
        let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50">
            <rect x="5" y="5" width="30" height="30"/><circle cx="75" cy="25" r="20"/></svg>"#;
        assert_eq!(in_file(drawing.as_bytes(), &fonts).len(), 2);
        // A picture, as a BMP: a dark square on white.
        let (wide, tall) = (40u32, 40u32);
        let mut bmp = Vec::new();
        bmp.extend(b"BM");
        bmp.extend((54 + wide * tall * 3).to_le_bytes());
        bmp.extend([0; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(wide.to_le_bytes());
        bmp.extend(tall.to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(24u16.to_le_bytes());
        bmp.extend([0; 24]);
        for y in 0..tall {
            for x in 0..wide {
                let dark = (10..30).contains(&x) && (10..30).contains(&y);
                bmp.extend(if dark { [90, 30, 20] } else { [255; 3] });
            }
        }
        assert_eq!(in_file(&bmp, &fonts).len(), 1);
        assert!(in_file(b"neither of them", &fonts).is_empty());
        assert!(in_file(b"", &fonts).is_empty());
    }

    #[test]
    fn the_shapes_in_a_picture_are_its_outsides_in_reading_order() {
        let found = in_picture(&picture(WHITE, INK));
        // The disc, the square (its hole isn't a shape), the small disc;
        // not the speck.
        assert_eq!(found.len(), 3);
        for shape in &found {
            let b = Rect::of(shape);
            assert!((b.width().max(b.height()) - 1.0).abs() < 1e-9 && b.center().length() < 1e-9);
        }
        let round = |shape: &[Point]| shape.iter().all(|p| (p.length() - 0.5).abs() < 0.02);
        assert!(round(&found[0]) && !round(&found[1]) && round(&found[2]));
        // A square's outline is its four corners, near enough.
        let area = polyline::signed_area(&found[1]).abs();
        assert!(area > 0.97 && found[1].len() <= 12, "{area} {}", found[1].len());
        assert!(found[0].len() < 200, "{}", found[0].len());
        // On nothing, as on white.
        assert_eq!(in_picture(&picture([0, 0, 0, 0], INK)).len(), 3);
        // White counts as paint only when there's nothing else.
        assert_eq!(in_picture(&picture([0, 0, 0, 0], WHITE)).len(), 3);
        assert!(in_picture(&Raster::from_fn(50, 50, |_, _| WHITE)).len() <= 1);
        assert!(in_picture(&Raster::from_fn(50, 50, |_, _| [0, 0, 0, 0])).is_empty());
    }

    #[test]
    fn a_light_gray_is_paint_and_white_the_page() {
        for gray in [230, 240, 244] {
            assert_eq!(in_picture(&picture(WHITE, [gray, gray, gray, 255])).len(), 3, "{gray}");
        }
        // White is each part 245 or more: the page, with nothing on it.
        for gray in [245, 250] {
            assert!(
                in_picture(&picture(WHITE, [gray, gray, gray, 255])).len() <= 1,
                "{gray}"
            );
        }
    }

    #[test]
    fn a_large_picture_is_looked_at_coarser_and_found_the_same() {
        let large = Raster::from_fn(3600, 2400, |x, y| {
            if (f64::from(x) - 1800.0).hypot(f64::from(y) - 1200.0) <= 900.0 {
                INK
            } else {
                WHITE
            }
        });
        let found = in_picture(&large);
        assert_eq!(found.len(), 1);
        assert!(found[0].iter().all(|p| (p.length() - 0.5).abs() < 0.01));
    }

    #[test]
    fn the_shapes_in_a_drawing_are_what_its_paint_covers() {
        // A page of white, two discs that touch (one shape), a ring
        // drawn as a line with width, and a line.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="60mm" viewBox="0 0 100 60">
            <rect width="100" height="60" fill="#ffffff"/>
            <circle cx="15" cy="15" r="8" fill="#203060"/>
            <circle cx="27" cy="15" r="8" fill="#c02020"/>
            <circle cx="70" cy="15" r="10" fill="none" stroke="#203060" stroke-width="4"/>
            <path d="M 10 50 L 60 50" fill="none" stroke="#000" stroke-width="1"/>
        </svg>"##;
        let found = in_drawing(svg.as_bytes(), &Fonts::new());
        assert_eq!(found.len(), 3);
        // The two discs as one, wider than tall; the ring's outside,
        // round; the line, long and thin.
        let size = |shape: &[Point]| {
            let b = Rect::of(shape);
            (b.width(), b.height())
        };
        let (wide, tall) = size(&found[0]);
        assert!(
            (wide - 1.0).abs() < 1e-9 && (tall - 16.0 / 28.0).abs() < 0.02,
            "{wide} {tall}"
        );
        assert!(found[1].iter().all(|p| (p.length() - 0.5).abs() < 0.02));
        assert!(size(&found[2]).1 < 0.03);
        // Only white drawn: then white is the paint.
        let pale = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10">
            <rect x="2" y="2" width="6" height="3" fill="#fff"/></svg>"##;
        assert_eq!(in_drawing(pale.as_bytes(), &Fonts::new()).len(), 1);
        assert!(in_drawing(b"not a drawing", &Fonts::new()).is_empty());
    }
}
