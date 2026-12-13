//! A shape that's a drawing of lines, not the way round something to
//! fill: a tree drawn branch by branch, a sprig, a star of rays. Its
//! lines are sewn where they're drawn, the needle going down at every
//! point of them and nowhere else (see [`Stitch::Manual`]): its drawing
//! is of its stitches, and so it's added at the size it was drawn,
//! where the hoop has room for that.

use super::{outline_from, outline_kept};
use crate::geom::{FLATTEN_TOLERANCE, Path, Point, Rect, Transform};
use crate::io::{SvgOptions, import_svg};
use crate::model::{Color, Object, Stitch};
use serde::{Deserialize, Serialize};

/// The most of a hoop, across and down, that a drawing of lines is
/// added at, where it was drawn larger.
const MOST_OF_HOOP: f64 = 0.9;

/// A shape's lines, and the size they were drawn at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lines {
    /// Its longer side as it was drawn, mm.
    #[serde(default)]
    pub size: f64,
    /// Each line, as an outline is kept (see [`outline_kept`]): all of
    /// them together in a box one unit a side about zero, y down.
    #[serde(default)]
    pub paths: Vec<String>,
}

impl Lines {
    /// Its lines, as they're kept: each of two points or more.
    pub fn lines(&self) -> Vec<Vec<Point>> {
        (self.paths.iter())
            .map(|kept| outline_from(kept))
            .filter(|line| line.len() >= 2)
            .collect()
    }

    /// What's wrong with it, said in a line: no lines, or one that
    /// isn't, no size drawn at, lines that don't fill their box. None,
    /// where it's sound.
    pub fn problem(&self) -> Option<String> {
        let lines = self.lines();
        if lines.is_empty() || lines.len() != self.paths.len() {
            return Some("its lines aren't lines".to_string());
        }
        if !(self.size.is_finite() && self.size > 0.0) {
            return Some(format!("its size as drawn, {}, isn't one", self.size));
        }
        // (Kept to ten-thousandths: as near as that.)
        let bounds = Rect::of(&lines.concat());
        let side = bounds.width().max(bounds.height());
        if (side - 1.0).abs() >= 2e-3 || bounds.center().length() >= 2e-3 {
            return Some("its lines don't fill their box".to_string());
        }
        None
    }

    /// The size it's added at in a hoop `width` by `height` mm: as it
    /// was drawn, or smaller, for it to be no more than nine tenths of
    /// the hoop across and down.
    pub fn size_within(&self, width: f64, height: f64) -> f64 {
        let bounds = Rect::of(&self.lines().concat());
        let room = |hoop: f64, share: f64| {
            if share > 1e-9 {
                MOST_OF_HOOP * hoop / share
            } else {
                f64::INFINITY
            }
        };
        (self.size)
            .min(room(width, bounds.width()))
            .min(room(height, bounds.height()))
    }

    /// Its lines as one object in `thread`, the needle going down at
    /// every point of them: its longer side `size` mm, its middle at
    /// `middle`.
    pub fn object(&self, size: f64, middle: Point, thread: Color) -> Object {
        let place = Transform::scale(size, size).then(Transform::translate(middle));
        let mut path = Path::new();
        for line in self.lines() {
            path.subpaths
                .extend(Path::polyline(&line, false).transformed(place).subpaths);
        }
        Object::new(path, Stitch::Manual, thread)
    }
}

/// The lines of a drawing (SVG), as they're kept in a catalog: each
/// line drawn in it one, every point of it kept, all of them fitted
/// together to their box and written to ten-thousandths, with the size
/// the drawing has them at (to the hundredth of a millimetre). An
/// error, of a drawing that can't be read or has no lines in it.
pub fn lines_of_drawing(svg: &[u8]) -> Result<Lines, String> {
    let drawn = import_svg(svg, &SvgOptions::default()).map_err(|e| format!("it can't be read: {e}"))?;
    let lines: Vec<Vec<Point>> = (drawn.objects.iter())
        .flat_map(|object| object.path.flatten(FLATTEN_TOLERANCE))
        .map(|flat| {
            let mut points = flat.points;
            if flat.closed {
                points.push(points[0]);
            }
            points
        })
        .collect();
    let all = lines.concat();
    let bounds = Rect::of(&all);
    let size = bounds.width().max(bounds.height());
    // (A size that isn't a number, as well as none.)
    if lines.is_empty() || size.is_nan() || size <= 0.0 {
        return Err("no lines are drawn in it".to_string());
    }
    let middle = bounds.center();
    let paths = (lines.iter())
        .map(|line| {
            let fitted: Vec<Point> = line.iter().map(|&p| (p - middle) / size).collect();
            outline_kept(&fitted)
        })
        .collect();
    Ok(Lines {
        size: (size * 100.0).round() / 100.0,
        paths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::pt;
    use crate::model::Design;

    /// A drawing 40 by 20 mm of two lines: a V, and a dash beside it.
    const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm" viewBox="0 0 40 20">
        <path d="M 0 0 L 10 20 L 20 0" fill="none" stroke="#2a5" stroke-width="0.4"/>
        <path d="M 25 10 L 40 10" fill="none" stroke="#2a5" stroke-width="0.4"/>
    </svg>"##;

    #[test]
    fn a_drawing_of_lines_is_every_point_of_them_fitted_together_and_the_size_drawn() {
        let lines = lines_of_drawing(DRAWING.as_bytes()).unwrap();
        assert_eq!(lines.size, 40.0);
        assert_eq!(lines.paths, ["-5000,-2500 -2500,2500 0,-2500", "1250,0 5000,0"]);
        assert_eq!(lines.problem(), None);
        assert!(lines_of_drawing(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#).is_err());
        assert!(lines_of_drawing(b"not a drawing").is_err());
        // As it's kept.
        let kept = serde_json::to_string(&lines).unwrap();
        assert!(kept.starts_with(r#"{"size":40.0,"paths":["-5000,-2500 "#), "{kept}");
        assert_eq!(serde_json::from_str::<Lines>(&kept).unwrap(), lines);
    }

    #[test]
    fn its_lines_are_one_object_sewn_where_theyre_drawn() {
        let lines = lines_of_drawing(DRAWING.as_bytes()).unwrap();
        let thread = Color::rgb(0, 80, 50);
        let object = lines.object(80.0, pt(5.0, 5.0), thread);
        assert_eq!((object.stitch.clone(), object.thread), (Stitch::Manual, thread));
        let bounds = object.path.tight_bounds();
        assert!((bounds.width() - 80.0).abs() < 1e-6 && (bounds.height() - 40.0).abs() < 1e-6);
        assert!((bounds.center() - pt(5.0, 5.0)).length() < 1e-6);
        // The needle goes down at every point drawn, and nowhere else.
        let mut design = Design::new("t");
        design.add(object);
        let sewn = crate::plan::plan(&design);
        let points: Vec<Point> = sewn.runs().flat_map(|run| run.points.clone()).collect();
        for at in [
            pt(-35.0, -15.0),
            pt(-15.0, 25.0),
            pt(5.0, -15.0),
            pt(15.0, 5.0),
            pt(45.0, 5.0),
        ] {
            assert!(points.iter().any(|p| (*p - at).length() < 1e-3), "{at:?}: {points:?}");
        }
    }

    #[test]
    fn its_added_at_the_size_drawn_where_the_hoop_has_room() {
        let lines = lines_of_drawing(DRAWING.as_bytes()).unwrap();
        assert_eq!(lines.size_within(100.0, 100.0), 40.0);
        // Nine tenths of a hoop 30 mm across; and of one 15 mm down,
        // twice that across, as the drawing's twice as wide as tall.
        assert!((lines.size_within(30.0, 100.0) - 27.0).abs() < 1e-9);
        assert!((lines.size_within(100.0, 15.0) - 27.0).abs() < 1e-9);
        // What's wrong with what's kept.
        let wrong = |paths: &[&str], size: f64| {
            Lines {
                size,
                paths: paths.iter().map(|path| path.to_string()).collect(),
            }
            .problem()
        };
        assert_eq!(wrong(&[], 40.0).as_deref(), Some("its lines aren't lines"));
        assert_eq!(
            wrong(&["-5000,0 5000,0", "12"], 40.0).as_deref(),
            Some("its lines aren't lines")
        );
        assert!(wrong(&["-5000,0 5000,0"], 0.0).unwrap().contains("isn't one"));
        assert_eq!(
            wrong(&["-2000,0 2000,0"], 40.0).as_deref(),
            Some("its lines don't fill their box")
        );
        assert_eq!(wrong(&["-5000,0 5000,0"], 40.0), None);
    }
}
