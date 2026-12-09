//! Shapes ready to add to a design, and shapes found in a file someone
//! has: a drawing, or a picture. And the catalog of them all, to
//! download (see [`catalog`]).
//!
//! A shape is one line round: the way round its outside, back to where
//! it starts, in a box one unit a side with its middle at zero, y down,
//! its longer side filling the box. The same outline is what an app
//! shows the shape by and what's sewn.

mod art;
pub mod catalog;
mod trace;

pub use trace::{MOST, in_drawing, in_picture};

use crate::geom::{Path, Point, Transform, pt};
use std::f64::consts::TAU;

/// The kinds of ready shape there are: how a gallery of them is laid
/// out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Basic,
    Symbols,
    Nature,
    Animals,
    Objects,
    Stars,
    Flowers,
    Badges,
    Labels,
    Blobs,
    Abstract,
}

impl Group {
    pub const ALL: [Group; 11] = [
        Group::Basic,
        Group::Symbols,
        Group::Nature,
        Group::Animals,
        Group::Objects,
        Group::Stars,
        Group::Flowers,
        Group::Badges,
        Group::Labels,
        Group::Blobs,
        Group::Abstract,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Basic => "Basic",
            Group::Symbols => "Symbols",
            Group::Nature => "Nature",
            Group::Animals => "Animals",
            Group::Objects => "Objects",
            Group::Stars => "Stars",
            Group::Flowers => "Flowers",
            Group::Badges => "Badges",
            Group::Labels => "Labels",
            Group::Blobs => "Blobs",
            Group::Abstract => "Abstract",
        }
    }
}

/// A shape there is to add to a design.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// What it goes by: `heart`, `label-3`.
    pub id: String,
    pub title: String,
    pub group: Group,
    /// The way round it.
    pub outline: Vec<Point>,
}

impl Shape {
    /// The outline as a path, its longer side `size` long, its middle
    /// at `middle`.
    pub fn path(&self, size: f64, middle: Point) -> Path {
        path(&self.outline, size, middle)
    }
}

/// An outline (as shapes here are: in the unit box about zero) as a
/// path, its longer side `size` long, its middle at `middle`.
pub fn path(outline: &[Point], size: f64, middle: Point) -> Path {
    Path::polyline(outline, true).transformed(Transform::scale(size, size).then(Transform::translate(middle)))
}

/// The shapes that are worked out from their geometry: what each goes
/// by, its title and its group. The first sixteen are the usual ones.
const WORKED_OUT: [(&str, &str, Group); 16] = [
    ("circle", "Circle", Group::Basic),
    ("ellipse", "Ellipse", Group::Basic),
    ("square", "Square", Group::Basic),
    ("rectangle", "Rectangle", Group::Basic),
    ("triangle", "Triangle", Group::Basic),
    ("diamond", "Diamond", Group::Basic),
    ("pentagon", "Pentagon", Group::Basic),
    ("hexagon", "Hexagon", Group::Basic),
    ("star", "Star", Group::Symbols),
    ("heart", "Heart", Group::Symbols),
    ("flower", "Flower", Group::Nature),
    ("cloud", "Cloud", Group::Nature),
    ("drop", "Drop", Group::Nature),
    ("moon", "Moon", Group::Nature),
    ("arrow", "Arrow", Group::Symbols),
    ("plus", "Plus", Group::Symbols),
];

/// The drawn shapes that go by a name, in the order they're shown.
const NAMED: [(&str, &str, Group); 23] = [
    ("fire", "Fire", Group::Nature),
    ("palm", "Palm", Group::Nature),
    ("cactus", "Cactus", Group::Nature),
    ("tree", "Tree", Group::Nature),
    ("cherry", "Cherry", Group::Nature),
    ("snowflake", "Snowflake", Group::Nature),
    ("monstera", "Monstera", Group::Nature),
    ("clouds", "Clouds", Group::Nature),
    ("saturn", "Saturn", Group::Nature),
    ("whale", "Whale", Group::Animals),
    ("whaleTail", "Whale tail", Group::Animals),
    ("whaleLeaping", "Whale leaping", Group::Animals),
    ("beetle", "Beetle", Group::Animals),
    ("butterfly", "Butterfly", Group::Animals),
    ("hummingbird", "Hummingbird", Group::Animals),
    ("bookmark", "Bookmark", Group::Objects),
    ("banner", "Banner", Group::Objects),
    ("bannerArch", "Banner arch", Group::Objects),
    ("ribbon", "Ribbon", Group::Objects),
    ("paperclip", "Paperclip", Group::Objects),
    ("pinwheel", "Pinwheel", Group::Objects),
    ("openBook", "Open book", Group::Objects),
    ("book", "Book", Group::Objects),
];

/// `points` moved and sized to fill a box one unit a side about zero.
pub(crate) fn fitted(points: &[Point]) -> Vec<Point> {
    let bounds = crate::geom::Rect::of(points);
    if bounds.is_empty() {
        return Vec::new();
    }
    let side = bounds.width().max(bounds.height()).max(1e-9);
    let middle = bounds.center();
    points.iter().map(|&p| (p - middle) / side).collect()
}

/// `count` points round the middle, the first straight up, each as far
/// out as `radius` says for how far round it is from there (radians).
fn round(count: usize, mut radius: impl FnMut(f64) -> f64) -> Vec<Point> {
    (0..count)
        .map(|step| {
            let turn = TAU * step as f64 / count as f64;
            let out = radius(turn);
            pt(out * turn.sin(), -out * turn.cos())
        })
        .collect()
}

fn corners(at: &[(f64, f64)]) -> Vec<Point> {
    at.iter().map(|&(x, y)| pt(x, y)).collect()
}

/// Three puffs on a flat base: the edge of them all, as seen from a
/// place low in the middle.
fn puffs() -> Vec<Point> {
    let discs = [(-0.52, 0.18, 0.38), (-0.10, -0.20, 0.50), (0.44, 0.16, 0.40)];
    let inside = |x: f64, y: f64| {
        ((-0.52..=0.44).contains(&x) && (0.1..=0.56).contains(&y))
            || discs.iter().any(|&(cx, cy, r)| (x - cx).hypot(y - cy) <= r)
    };
    let middle = (-0.04, 0.3);
    (0..240)
        .map(|step| {
            let turn = TAU * f64::from(step) / 240.0;
            // In from well outside, to the first of it.
            let mut out = 1.6;
            while out > 0.0 && !inside(middle.0 + out * turn.sin(), middle.1 - out * turn.cos()) {
                out -= 0.004;
            }
            pt(middle.0 + out * turn.sin(), middle.1 - out * turn.cos())
        })
        .collect()
}

/// A disc with a bite out of its right side: round the back of it, and
/// back along the bite.
fn crescent() -> Vec<Point> {
    let (whole, bite): (f64, f64) = (1.0, 0.82);
    let (far, towards): (f64, f64) = (0.52, -0.22);
    // How far along the line to the bite the two edges cross, and how
    // far round each circle that is.
    let along = (whole * whole - bite * bite + far * far) / (2.0 * far);
    let back = (along / whole).acos();
    let front = (whole * whole - along * along).sqrt().atan2(along - far);
    let center = pt(far * towards.cos(), far * towards.sin());
    let steps = 72;
    let outer = (0..=steps).map(|step| {
        let angle = towards + back + (TAU - 2.0 * back) * f64::from(step) / f64::from(steps);
        pt(whole * angle.cos(), whole * angle.sin())
    });
    let inner = (1..steps).map(|step| {
        let angle = towards - front - (TAU - 2.0 * front) * f64::from(step) / f64::from(steps);
        center + pt(bite * angle.cos(), bite * angle.sin())
    });
    outer.chain(inner).collect()
}

/// A worked-out shape's outline, at whatever size comes easiest.
fn worked_out(id: &str) -> Vec<Point> {
    match id {
        "circle" => round(96, |_| 1.0),
        "ellipse" => round(96, |_| 1.0).into_iter().map(|p| pt(p.x, 0.62 * p.y)).collect(),
        "square" => corners(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        "rectangle" => corners(&[(-1.0, -0.64), (1.0, -0.64), (1.0, 0.64), (-1.0, 0.64)]),
        "triangle" => round(3, |_| 1.0),
        "diamond" => corners(&[(0.0, -1.0), (0.68, 0.0), (0.0, 1.0), (-0.68, 0.0)]),
        "pentagon" => round(5, |_| 1.0),
        "hexagon" => round(6, |_| 1.0),
        "star" => {
            // Five points, and the five corners between them.
            let mut inner = true;
            round(10, |_| {
                inner = !inner;
                if inner { 0.42 } else { 1.0 }
            })
        }
        "heart" => (0..120)
            .map(|step| {
                let t = TAU * f64::from(step) / 120.0;
                pt(
                    16.0 * t.sin().powi(3),
                    -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()),
                )
            })
            .collect(),
        // Five petals, a crease between each and the next.
        "flower" => round(200, |turn| 0.3 + 0.7 * (2.5 * turn).cos().abs().powf(0.6)),
        "cloud" => puffs(),
        // A point at the top, round at the bottom.
        "drop" => (0..120)
            .map(|step| {
                let t = TAU * f64::from(step) / 120.0;
                pt(t.sin() * (t / 2.0).sin().powf(1.5), -t.cos())
            })
            .collect(),
        "moon" => crescent(),
        "arrow" => corners(&[
            (-1.0, -0.3),
            (0.15, -0.3),
            (0.15, -0.72),
            (1.0, 0.0),
            (0.15, 0.72),
            (0.15, 0.3),
            (-1.0, 0.3),
        ]),
        "plus" => {
            let arm = 0.34;
            corners(&[
                (-arm, -1.0),
                (arm, -1.0),
                (arm, -arm),
                (1.0, -arm),
                (1.0, arm),
                (arm, arm),
                (arm, 1.0),
                (-arm, 1.0),
                (-arm, arm),
                (-1.0, arm),
                (-1.0, -arm),
                (-arm, -arm),
            ])
        }
        _ => Vec::new(),
    }
}

/// An outline from the "x,y x,y" it's kept as, in ten-thousandths.
pub fn outline_from(kept: &str) -> Vec<Point> {
    kept.split_whitespace()
        .filter_map(|pair| {
            let (x, y) = pair.split_once(',')?;
            Some(pt(x.parse::<f64>().ok()? / 10000.0, y.parse::<f64>().ok()? / 10000.0))
        })
        .filter(|p| p.is_finite())
        .collect()
}

/// An outline as the "x,y x,y" it's kept as (see [`outline_from`]): for
/// a shape someone added, kept from one day to the next.
pub fn outline_kept(outline: &[Point]) -> String {
    outline
        .iter()
        .map(|p| format!("{},{}", (p.x * 10000.0).round() as i64, (p.y * 10000.0).round() as i64))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Which group a family of shapes is in, and what one of it is called.
fn family(name: &str, number: u32) -> Option<(Group, String)> {
    Some(match name {
        "lightning" => (Group::Symbols, "Lightning".to_string()),
        "star" => (Group::Stars, format!("Star {number}")),
        "flower" => (Group::Flowers, format!("Flower {number}")),
        "badge" => (Group::Badges, format!("Badge {number}")),
        "label" => (Group::Labels, format!("Label {number}")),
        "blob" => (Group::Blobs, format!("Blob {number}")),
        "abstract" => (Group::Abstract, format!("Abstract {number}")),
        _ => return None,
    })
}

/// The shapes offered straight from the tools: the plain ones. (The
/// gallery has them all: see [`ready`].)
pub fn usual() -> Vec<Shape> {
    WORKED_OUT
        .iter()
        .map(|&(id, title, group)| Shape {
            id: id.to_string(),
            title: title.to_string(),
            group,
            outline: fitted(&worked_out(id)),
        })
        .collect()
}

/// Every ready shape there is: the plain ones, the drawn ones that go
/// by a name, and the families.
pub fn ready() -> Vec<Shape> {
    let mut shapes = usual();
    for (id, title, group) in NAMED {
        let Some((_, kept)) = art::DRAWN.iter().find(|(name, _)| *name == id) else {
            continue;
        };
        shapes.push(Shape {
            id: id.to_string(),
            title: title.to_string(),
            group,
            outline: outline_from(kept),
        });
    }
    for (name, number, kept) in art::FAMILIES {
        let Some((group, title)) = family(name, number) else {
            continue;
        };
        shapes.push(Shape {
            id: format!("{name}-{number}"),
            title,
            group,
            outline: outline_from(kept),
        });
    }
    shapes
}

/// The ready shape that goes by `id`.
pub fn find(id: &str) -> Option<Shape> {
    ready().into_iter().find(|shape| shape.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, polyline};
    use crate::model::{Color, Design, FillStitch, Object, Stitch};

    #[test]
    fn every_ready_shape_is_one_line_round_filling_its_box() {
        let shapes = ready();
        assert_eq!((shapes.len(), usual().len()), (119, 16));
        let mut ids: Vec<&str> = shapes.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 119);
        for shape in &shapes {
            assert!(shape.outline.len() >= 3 && !shape.title.is_empty(), "{}", shape.id);
            let b = Rect::of(&shape.outline);
            let side = b.width().max(b.height());
            assert!((side - 1.0).abs() < 2e-3, "{}: {side}", shape.id);
            assert!(b.center().length() < 2e-3, "{}", shape.id);
            // (It encloses something.)
            assert!(polyline::signed_area(&shape.outline).abs() > 0.02, "{}", shape.id);
        }
        // Every group has shapes in it.
        for group in Group::ALL {
            assert!(shapes.iter().any(|s| s.group == group), "{}", group.title());
        }
        assert_eq!(shapes.iter().filter(|s| s.group == Group::Abstract).count(), 32);
    }

    #[test]
    fn the_plain_shapes_are_what_theyre_called() {
        let of = |id: &str| find(id).unwrap().outline;
        assert_eq!(
            (of("square").len(), of("triangle").len(), of("hexagon").len()),
            (4, 3, 6)
        );
        // A circle's points are all as far from its middle; a star's are
        // near and far by turns; a rectangle is wider than tall.
        assert!(of("circle").iter().all(|p| (p.length() - 0.5).abs() < 1e-9));
        let star = of("star");
        assert_eq!(star.len(), 10);
        assert!(star[0].length() > 2.0 * star[1].length());
        let b = Rect::of(&of("rectangle"));
        assert!((b.width() - 1.0).abs() < 1e-9 && (b.height() - 0.64).abs() < 1e-9);
        // A moon has a bite out of it: less than the disc it's of.
        let moon = polyline::signed_area(&of("moon")).abs();
        assert!((0.2..0.5).contains(&moon), "{moon}");
        assert_eq!(find("label-3").unwrap().title, "Label 3");
        assert_eq!(find("whaleTail").unwrap().group, Group::Animals);
        assert!(find("nothing").is_none());
    }

    #[test]
    fn a_shape_is_put_in_a_design_at_a_size_and_sewn() {
        let heart = find("heart").unwrap();
        let path = heart.path(40.0, pt(10.0, -5.0));
        let b = path.tight_bounds();
        assert!((b.width().max(b.height()) - 40.0).abs() < 1e-6);
        assert!((b.center() - pt(10.0, -5.0)).length() < 1e-6);
        let mut d = Design::new("t");
        d.add(Object::new(
            path,
            Stitch::Fill(FillStitch::default()),
            Color::rgb(200, 30, 60),
        ));
        let sewn = crate::plan::plan(&d);
        assert!(sewn.stitch_count() > 500 && sewn.notes.is_empty());
        // An outline kept as text is the outline it was.
        let kept = outline_kept(&heart.outline);
        let back = outline_from(&kept);
        assert_eq!(back.len(), heart.outline.len());
        assert!(back.iter().zip(&heart.outline).all(|(a, b)| (*a - *b).length() < 1e-4));
        assert!(outline_from("12,x 5 ,").is_empty());
    }
}
