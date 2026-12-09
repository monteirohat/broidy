//! A satin column placed point by point: a point on one of its sides,
//! then the one across from it on the other, pair after pair along it.

use super::color::Color;
use super::design::Object;
use super::stitch::{SatinColumn, SatinStitch, Stitch};
use crate::geom::{Anchor, Path, Subpath};

/// How far past the column's sides a rung reaches, as a share of how
/// long it is.
const RUNG_OVER: f64 = 0.15;
/// A side shorter than this is no side, and points this near each other
/// aren't across a column, mm.
const LEAST: f64 = 0.1;

/// The pair that goes on from `before`, the right way round: turned
/// about where its two points were placed on the other sides from the
/// pair before, so that the column never crosses itself.
pub fn onward(before: &[Anchor; 2], pair: [Anchor; 2]) -> [Anchor; 2] {
    let far = |a: &Anchor, b: &Anchor| a.at.distance(b.at);
    let straight = far(&before[0], &pair[0]) + far(&before[1], &pair[1]);
    let crossed = far(&before[0], &pair[1]) + far(&before[1], &pair[0]);
    if crossed < straight { [pair[1], pair[0]] } else { pair }
}

/// The column the pairs are placed along, as a satin between two sides
/// is drawn: a line through the first of each pair, a line through the
/// second (smoothly, but for the points that are corners), and a rung
/// across at each pair between the first and the last, which are the
/// column's ends. None, of fewer than two pairs or of no column.
pub fn rails(pairs: &[[Anchor; 2]]) -> Option<Path> {
    if pairs.len() < 2 || !pairs.iter().any(|pair| pair[0].at.distance(pair[1].at) > LEAST) {
        return None;
    }
    let side = |k: usize| -> Option<Subpath> {
        let side: Vec<Anchor> = pairs.iter().map(|pair| pair[k]).collect();
        let long: f64 = side.windows(2).map(|w| w[0].at.distance(w[1].at)).sum();
        if long < LEAST {
            None
        } else {
            Subpath::through(&side, false)
        }
    };
    let mut path = Path {
        subpaths: vec![side(0)?, side(1)?],
    };
    for pair in &pairs[1..pairs.len() - 1] {
        let (a, b) = (pair[0].at, pair[1].at);
        if a.distance(b) > 1e-7 {
            let over = (b - a) * RUNG_OVER;
            path.subpaths.extend(Path::line(a - over, b + over).subpaths);
        }
    }
    Some(path)
}

impl Object {
    /// A satin column placed pair by pair (see [`rails`]), sewn between
    /// its two sides with `satin`'s other settings. None, of no column.
    pub fn column(pairs: &[[Anchor; 2]], satin: SatinStitch, thread: Color) -> Option<Object> {
        let satin = SatinStitch {
            column: SatinColumn::Rails,
            ..satin
        };
        Some(Object::new(rails(pairs)?, Stitch::Satin(satin), thread))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Point, pt};
    use crate::model::Design;
    use crate::plan::plan;

    fn at(x: f64, y: f64) -> Anchor {
        Anchor {
            at: pt(x, y),
            corner: false,
        }
    }

    /// A column 4 mm wide along x, a pair every 10 mm.
    fn straight(pairs: usize) -> Vec<[Anchor; 2]> {
        (0..pairs)
            .map(|i| [at(i as f64 * 10.0, -2.0), at(i as f64 * 10.0, 2.0)])
            .collect()
    }

    #[test]
    fn a_column_is_its_two_sides_and_a_rung_at_each_pair_between_its_ends() {
        let path = rails(&straight(4)).unwrap();
        assert_eq!(path.subpaths.len(), 4);
        assert_eq!(
            (path.subpaths[0].start, path.subpaths[0].end()),
            (pt(0.0, -2.0), pt(30.0, -2.0))
        );
        assert_eq!(
            (path.subpaths[1].start, path.subpaths[1].end()),
            (pt(0.0, 2.0), pt(30.0, 2.0))
        );
        // A rung reaches past either side by a share of its length.
        assert_eq!(
            (path.subpaths[2].start, path.subpaths[2].end()),
            (pt(10.0, -2.6), pt(10.0, 2.6))
        );
        assert!(rails(&straight(1)).is_none());
        // Pairs with nothing between their two points are no column.
        let flat: Vec<[Anchor; 2]> = (0..3).map(|i| [at(i as f64, 0.0), at(i as f64, 0.0)]).collect();
        assert!(rails(&flat).is_none());
        // Nor is one with a side of no length.
        assert!(rails(&[[at(0.0, 0.0), at(0.0, 4.0)], [at(0.0, 0.0), at(9.0, 4.0)]]).is_none());
    }

    #[test]
    fn a_pair_placed_the_other_way_round_is_turned_about() {
        let before = [at(0.0, -2.0), at(0.0, 2.0)];
        let right = [at(10.0, -2.0), at(10.0, 2.0)];
        assert_eq!(onward(&before, right), right);
        assert_eq!(onward(&before, [right[1], right[0]]), right);
    }

    #[test]
    fn a_placed_column_is_sewn_from_side_to_side_along_it() {
        let object = Object::column(&straight(4), SatinStitch::of_width(4.0), Color::BLACK).unwrap();
        assert!(matches!(&object.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails));
        let mut design = Design::new("");
        design.add(object);
        let sewn = plan(&design);
        let points: Vec<Point> = sewn.runs().flat_map(|run| run.points.clone()).collect();
        assert!(points.len() > 100, "{}", points.len());
        let round = sewn.bounds();
        assert!(round.min.x > -1.0 && round.max.x < 31.0, "{round:?}");
        assert!(
            round.min.y < -1.5 && round.max.y > 1.5 && round.height() < 5.5,
            "{round:?}"
        );
    }
}
