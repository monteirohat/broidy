//! Areas of cloth: what a closed outline encloses, holes and all, and
//! the operations between them (join, cut away, grow, shrink).

use super::path::Path;
use super::point::{Point, pt};
use super::polyline;
use super::transform::Rect;
use i_overlay::core::fill_rule::FillRule as OverlayFill;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, OutlineStyle, StrokeStyle};
use serde::{Deserialize, Serialize};

/// Which parts of a path that crosses itself (or has paths inside
/// paths) count as inside. As in SVG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FillRule {
    /// Inside wherever the outline winds round a point a number of times
    /// that isn't zero.
    #[default]
    NonZero,
    /// Inside wherever a line out from the point crosses the outline an
    /// odd number of times: a ring within a ring is a hole.
    EvenOdd,
}

impl FillRule {
    fn overlay(self) -> OverlayFill {
        match self {
            FillRule::NonZero => OverlayFill::NonZero,
            FillRule::EvenOdd => OverlayFill::EvenOdd,
        }
    }
}

type Ring = Vec<[f64; 2]>;

/// One piece of an area: an outer ring and the holes in it. Neither
/// crosses itself or the other, and no ring repeats its first point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polygon {
    pub outer: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
}

impl Polygon {
    /// Every ring: the outer one first.
    pub fn rings(&self) -> impl Iterator<Item = &Vec<Point>> {
        std::iter::once(&self.outer).chain(&self.holes)
    }

    pub fn area(&self) -> f64 {
        polyline::signed_area(&self.outer).abs()
            - self.holes.iter().map(|h| polyline::signed_area(h).abs()).sum::<f64>()
    }

    pub fn bounds(&self) -> Rect {
        Rect::of(&self.outer)
    }

    pub fn contains(&self, p: Point) -> bool {
        ring_contains(&self.outer, p) && !self.holes.iter().any(|h| ring_contains(h, p))
    }

    /// Whether `p` is within its outer ring, in one of its holes or not.
    pub fn encloses(&self, p: Point) -> bool {
        ring_contains(&self.outer, p)
    }

    fn raw(&self) -> Vec<Ring> {
        self.rings().map(|r| r.iter().map(|p| [p.x, p.y]).collect()).collect()
    }
}

/// Whether `p` is inside a single ring (even-odd, which for a ring that
/// doesn't cross itself is the only answer).
fn ring_contains(ring: &[Point], p: Point) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// A region of the cloth: any number of separate pieces, each with its
/// holes. However it was drawn, it's kept clean: rings that crossed
/// themselves or each other are resolved into ones that don't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub polygons: Vec<Polygon>,
}

impl Area {
    pub fn empty() -> Area {
        Area::default()
    }

    /// What `rings` enclose under `rule`.
    pub fn from_rings(rings: &[Vec<Point>], rule: FillRule) -> Area {
        use i_overlay::float::simplify::SimplifyShape;
        let raw: Vec<Ring> = rings
            .iter()
            .filter(|r| r.len() >= 3)
            .map(|r| r.iter().map(|p| [p.x, p.y]).collect())
            .collect();
        if raw.is_empty() {
            return Area::empty();
        }
        Area::from_raw(raw.simplify_shape(rule.overlay()))
    }

    /// What a drawn path encloses. Open subpaths are closed straight
    /// across, as a drawing program fills them.
    pub fn from_path(path: &Path, rule: FillRule, tolerance: f64) -> Area {
        let rings: Vec<Vec<Point>> = path.flatten(tolerance).into_iter().map(|f| f.points).collect();
        Area::from_rings(&rings, rule)
    }

    pub fn rect(r: Rect) -> Area {
        if r.is_empty() {
            return Area::empty();
        }
        Area::from_rings(
            &[vec![r.min, pt(r.max.x, r.min.y), r.max, pt(r.min.x, r.max.y)]],
            FillRule::NonZero,
        )
    }

    fn from_raw(shapes: Vec<Vec<Ring>>) -> Area {
        let ring = |r: &Ring| -> Vec<Point> { r.iter().map(|p| pt(p[0], p[1])).collect() };
        let polygons = shapes
            .iter()
            .filter(|s| s.first().is_some_and(|o| o.len() >= 3))
            .map(|s| Polygon {
                outer: ring(&s[0]),
                holes: s[1..].iter().filter(|h| h.len() >= 3).map(ring).collect(),
            })
            .collect();
        Area { polygons }
    }

    fn raw(&self) -> Vec<Vec<Ring>> {
        self.polygons.iter().map(Polygon::raw).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.polygons.is_empty()
    }

    /// How much cloth it covers, mm².
    pub fn area(&self) -> f64 {
        self.polygons.iter().map(Polygon::area).sum()
    }

    pub fn bounds(&self) -> Rect {
        self.polygons.iter().fold(Rect::EMPTY, |r, p| r.union(p.bounds()))
    }

    pub fn contains(&self, p: Point) -> bool {
        self.polygons.iter().any(|poly| poly.contains(p))
    }

    /// Every ring of every piece.
    pub fn rings(&self) -> impl Iterator<Item = &Vec<Point>> {
        self.polygons.iter().flat_map(Polygon::rings)
    }

    /// Whether the straight line from `a` to `b` stays inside, tested
    /// every `step` along it.
    pub fn contains_segment(&self, a: Point, b: Point, step: f64) -> bool {
        let n = (a.distance(b) / step.max(1e-6)).ceil().max(1.0) as usize;
        (0..=n).all(|i| self.contains(a.lerp(b, i as f64 / n as f64)))
    }

    fn combine(&self, other: &Area, rule: OverlayRule) -> Area {
        // Both sides are clean already, so either fill rule reads them the same.
        Area::from_raw(self.raw().overlay(&other.raw(), rule, OverlayFill::EvenOdd))
    }

    /// Both areas as one.
    pub fn union(&self, other: &Area) -> Area {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => other.clone(),
            (_, true) => self.clone(),
            _ => self.combine(other, OverlayRule::Union),
        }
    }

    /// This area with `other` cut out of it.
    pub fn difference(&self, other: &Area) -> Area {
        if self.is_empty() || other.is_empty() {
            return self.clone();
        }
        self.combine(other, OverlayRule::Difference)
    }

    /// Where the two overlap.
    pub fn intersection(&self, other: &Area) -> Area {
        if self.is_empty() || other.is_empty() {
            return Area::empty();
        }
        self.combine(other, OverlayRule::Intersect)
    }

    /// What's in one or the other but not both.
    pub fn exclusion(&self, other: &Area) -> Area {
        self.combine(other, OverlayRule::Xor)
    }

    /// Grown by `d` all round (shrunk when negative), corners rounded.
    /// Shrinking can split a piece in two, or leave nothing.
    pub fn offset(&self, d: f64) -> Area {
        // A round join is drawn in steps of this angle: fine enough that a
        // corner grown by a few millimetres still looks round.
        self.offset_joined(d, LineJoin::Round(0.15))
    }

    /// Grown by `d` all round (shrunk when negative), its corners kept
    /// as sharp as they are: what a line round it at that distance
    /// encloses. (A corner sharper than 30 degrees is cut short: its
    /// point would be many times `d` away.)
    pub fn offset_sharp(&self, d: f64) -> Area {
        let mut grown = self.offset_joined(d, LineJoin::Miter(30.0_f64.to_radians()));
        // (A side comes back with a point where it ends and another at
        // the corner it's carried on to: the corner is the one to keep.)
        for polygon in &mut grown.polygons {
            for ring in std::iter::once(&mut polygon.outer).chain(&mut polygon.holes) {
                straighten(ring);
            }
        }
        grown
    }

    fn offset_joined(&self, d: f64, join: LineJoin<f64>) -> Area {
        if self.is_empty() || d.abs() < 1e-9 {
            return self.clone();
        }
        // i_overlay wants each outer ring anticlockwise and each hole
        // clockwise, by its own reckoning (y up).
        let oriented: Vec<Vec<Ring>> = self
            .polygons
            .iter()
            .map(|poly| {
                poly.rings()
                    .enumerate()
                    .map(|(i, r)| {
                        let clockwise_on_screen = polyline::signed_area(r) > 0.0;
                        // On screen (y down) clockwise is their anticlockwise.
                        let want = i == 0;
                        let mut ring: Ring = r.iter().map(|p| [p.x, p.y]).collect();
                        if clockwise_on_screen != want {
                            ring.reverse();
                        }
                        ring
                    })
                    .collect()
            })
            .collect();
        let style = OutlineStyle::new(d).line_join(join);
        Area::from_raw(oriented.outline(&style))
    }

    /// The cloth a pen of `width` covers drawing along `lines`: round
    /// joins, and round ends on the ones that aren't closed.
    pub fn stroke(lines: &[(Vec<Point>, bool)], width: f64) -> Area {
        let mut out = Area::empty();
        if width <= 0.0 {
            return out;
        }
        for (line, closed) in lines {
            if line.len() < 2 {
                continue;
            }
            let raw: Ring = line.iter().map(|p| [p.x, p.y]).collect();
            let style = StrokeStyle::new(width)
                .line_join(LineJoin::Round(0.15))
                .start_cap(LineCap::Round(0.15))
                .end_cap(LineCap::Round(0.15));
            out = out.union(&Area::from_raw(raw.stroke(style, *closed)));
        }
        out
    }

    /// Where the horizontal line at height `y` is inside the area: the
    /// stretches of x, left to right. (Fill rows are cut this way, with
    /// the area turned so the rows are level.)
    pub fn spans_at(&self, y: f64) -> Vec<(f64, f64)> {
        let mut xs: Vec<f64> = Vec::new();
        for ring in self.rings() {
            let n = ring.len();
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                // Half-open, so a corner exactly on the line counts once.
                if (a.y > y) != (b.y > y) {
                    xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        xs.as_chunks::<2>()
            .0
            .iter()
            .map(|c| (c[0], c[1]))
            .filter(|(a, b)| b > a)
            .collect()
    }

    /// The area as triangles, to draw it filled: their corners, and for
    /// each triangle which three of them it's between, by where they
    /// are among the corners.
    pub fn triangles(&self) -> (Vec<Point>, Vec<u32>) {
        use i_triangle::float::triangulatable::Triangulatable;
        let pieces: Vec<Vec<Ring>> = (self.polygons.iter())
            .map(|piece| {
                piece
                    .rings()
                    .map(|ring| ring.iter().map(|p| [p.x, p.y]).collect())
                    .collect()
            })
            .collect();
        if pieces.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let made = pieces.triangulate().to_triangulation::<u32>();
        (made.points.iter().map(|p| pt(p[0], p[1])).collect(), made.indices)
    }

    pub fn transformed(&self, t: super::transform::Transform) -> Area {
        let map = |r: &Vec<Point>| -> Vec<Point> { r.iter().map(|&p| t.apply(p)).collect() };
        Area {
            polygons: self
                .polygons
                .iter()
                .map(|p| Polygon {
                    outer: map(&p.outer),
                    holes: p.holes.iter().map(map).collect(),
                })
                .collect(),
        }
    }
}

/// Takes out of a ring the points that are on the straight line between
/// the ones either side of them.
fn straighten(ring: &mut Vec<Point>) {
    const ON_THE_LINE: f64 = 1e-6;
    let mut at = 0;
    while ring.len() > 3 && at < ring.len() {
        let count = ring.len();
        let (before, here, after) = (ring[(at + count - 1) % count], ring[at], ring[(at + 1) % count]);
        let along = after - before;
        let reach = along.length();
        // How far it is from the line, and whether it's between the two.
        let off = if reach > 1e-12 {
            (along.cross(here - before) / reach).abs()
        } else {
            here.distance(before)
        };
        let between = (here - before).dot(after - here) >= 0.0;
        if off <= ON_THE_LINE && between {
            ring.remove(at);
        } else {
            at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
        vec![pt(x, y), pt(x + side, y), pt(x + side, y + side), pt(x, y + side)]
    }

    #[test]
    fn a_ring_in_a_ring_is_a_hole_when_even_odd() {
        let rings = [square(0.0, 0.0, 10.0), square(3.0, 3.0, 4.0)];
        let a = Area::from_rings(&rings, FillRule::EvenOdd);
        assert_eq!(a.polygons.len(), 1);
        assert_eq!(a.polygons[0].holes.len(), 1);
        assert!((a.area() - 84.0).abs() < 1e-6);
        assert!(a.contains(pt(1.0, 1.0)) && !a.contains(pt(5.0, 5.0)) && !a.contains(pt(11.0, 5.0)));
        // Wound the same way, nonzero fills it in.
        let solid = Area::from_rings(&rings, FillRule::NonZero);
        assert!((solid.area() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn grown_sharp_a_shape_keeps_its_corners() {
        // A square with a square hole: grown, a larger square with a
        // smaller hole, each still four corners.
        let rings = [square(0.0, 0.0, 10.0), square(3.0, 3.0, 4.0)];
        let grown = Area::from_rings(&rings, FillRule::EvenOdd).offset_sharp(0.5);
        assert_eq!(grown.polygons.len(), 1);
        assert_eq!(
            (grown.polygons[0].outer.len(), grown.polygons[0].holes[0].len()),
            (4, 4)
        );
        assert!((grown.area() - (121.0 - 9.0)).abs() < 1e-6, "{}", grown.area());
        assert!((grown.bounds().width() - 11.0).abs() < 1e-6);
        // A spike sharper than 30 degrees is cut short of its point.
        let spike = Area::from_rings(&[vec![pt(0.0, 0.0), pt(20.0, 1.0), pt(0.0, 2.0)]], FillRule::NonZero);
        let grown = spike.offset_sharp(0.5);
        assert!(grown.bounds().max.x < 22.0, "{:?}", grown.bounds());
        assert!(grown.contains(pt(20.3, 1.0)));
    }

    #[test]
    fn as_triangles_an_area_is_covered_and_its_holes_left_open() {
        // A square with a square hole, and another square apart from it.
        let rings = [square(0.0, 0.0, 10.0), square(3.0, 3.0, 4.0), square(20.0, 0.0, 5.0)];
        let area = Area::from_rings(&rings, FillRule::EvenOdd);
        let (corners, triangles) = area.triangles();
        assert_eq!(corners.len(), 12);
        assert_eq!(triangles.len() % 3, 0);
        let mut covered = 0.0;
        for triangle in triangles.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| corners[triangle[i] as usize]);
            covered += ((b - a).cross(c - a) / 2.0).abs();
            // None of them over the hole.
            let middle = (a + b + c) / 3.0;
            assert!(area.contains(middle), "{middle:?}");
        }
        assert!((covered - area.area()).abs() < 1e-6, "{covered}");
        assert_eq!(Area::empty().triangles(), (Vec::new(), Vec::new()));
    }

    #[test]
    fn joins_and_cuts() {
        let a = Area::from_rings(&[square(0.0, 0.0, 10.0)], FillRule::NonZero);
        let b = Area::from_rings(&[square(5.0, 0.0, 10.0)], FillRule::NonZero);
        assert!((a.union(&b).area() - 150.0).abs() < 1e-6);
        assert!((a.difference(&b).area() - 50.0).abs() < 1e-6);
        assert!((a.intersection(&b).area() - 50.0).abs() < 1e-6);
        assert!((a.exclusion(&b).area() - 100.0).abs() < 1e-6);
        assert!(a.difference(&a).is_empty());
    }

    #[test]
    fn grows_and_shrinks() {
        let a = Area::from_rings(&[square(0.0, 0.0, 10.0)], FillRule::NonZero);
        assert!((a.offset(-1.0).area() - 64.0).abs() < 0.01);
        // Grown with round corners: the square, four strips, and a circle's worth of corners.
        let grown = a.offset(1.0).area();
        assert!((grown - (100.0 + 40.0 + std::f64::consts::PI)).abs() < 0.1, "{grown}");
        assert!(a.offset(-6.0).is_empty());
        // A hole grows as its piece shrinks.
        let holed = Area::from_rings(&[square(0.0, 0.0, 20.0), square(5.0, 5.0, 10.0)], FillRule::EvenOdd);
        let inset = holed.offset(-1.0);
        assert_eq!(inset.polygons.len(), 1);
        assert!(inset.contains(pt(2.0, 2.0)) && !inset.contains(pt(4.5, 10.0)) && !inset.contains(pt(0.5, 10.0)));
    }

    #[test]
    fn a_figure_of_eight_is_untangled() {
        // Crosses itself at (5, 5): two triangles, wound opposite ways.
        let eight = vec![pt(0.0, 0.0), pt(10.0, 10.0), pt(10.0, 0.0), pt(0.0, 10.0)];
        let a = Area::from_rings(&[eight], FillRule::NonZero);
        assert_eq!(a.polygons.len(), 2);
        assert!((a.area() - 50.0).abs() < 1e-6);
    }

    #[test]
    fn spans_skip_the_hole() {
        let a = Area::from_rings(&[square(0.0, 0.0, 10.0), square(3.0, 3.0, 4.0)], FillRule::EvenOdd);
        assert_eq!(a.spans_at(1.0), vec![(0.0, 10.0)]);
        assert_eq!(a.spans_at(5.0), vec![(0.0, 3.0), (7.0, 10.0)]);
        assert!(a.spans_at(11.0).is_empty());
    }

    #[test]
    fn a_stroke_covers_its_width() {
        let line = vec![pt(0.0, 0.0), pt(10.0, 0.0)];
        let a = Area::stroke(&[(line, false)], 2.0);
        // A 10 × 2 strip with a half circle at each end.
        assert!((a.area() - (20.0 + std::f64::consts::PI)).abs() < 0.1, "{}", a.area());
        assert!(a.contains(pt(5.0, 0.9)) && !a.contains(pt(5.0, 1.1)));
    }
}
