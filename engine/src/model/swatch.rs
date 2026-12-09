//! A piece to sew on a scrap of the cloth before the design itself:
//! what the cloth's numbers come to once they're thread.

use super::color::Color;
use super::design::{Design, Hoop, Object};
use super::fabric::Fabric;
use super::stitch::{FillStitch, RunStitch, SatinStitch, Stitch};
use crate::geom::{Path, Rect, pt};

/// The thread the swatch is drawn in.
const THREAD: Color = Color::rgb(0x1d, 0x22, 0x38);
/// The satin columns' widths, mm: from the narrowest worth sewing to
/// the widest sewn unsplit.
const SATINS: [f64; 6] = [1.5, 2.0, 3.0, 4.0, 5.0, 7.0];
/// The angles the fills are sewn at, degrees.
const ANGLES: [f64; 4] = [0.0, 45.0, 90.0, 135.0];
/// Between one piece and the next, mm.
const APART: f64 = 4.0;

impl Design {
    /// A swatch for `fabric`: a small design, all in one thread, of the
    /// things that come out differently from cloth to cloth, each sewn
    /// by the cloth's own numbers.
    ///
    /// Across the top, satin columns from 1.5 to 7 mm wide, and beside
    /// them four lines: running stitches of 1.5 mm, of the cloth's own
    /// length and of 4 mm, and a bean stitch. In the middle, a fill at
    /// each of four angles. At the bottom, a square and a disc, each
    /// 20 mm across with a line sewn round where it's drawn (the cloth
    /// showing inside the line is the fill drawn in; the fill past it
    /// is more made up for than the cloth draws in), and a ring of
    /// satin. Measured once sewn, the square and the disc say how much
    /// the cloth draws in each way.
    pub fn swatch(fabric: Fabric) -> Design {
        let mut design = Design::new("Swatch");
        design.fabric = fabric;
        let mut add = |name: String, path: Path, stitch: Stitch| {
            design.add(Object::new(path, stitch, THREAD).named(name));
        };
        let run = |length: Option<f64>, bean: u32| {
            Stitch::Run(RunStitch {
                length,
                bean,
                ..RunStitch::default()
            })
        };
        let satin = |width: f64| Stitch::Satin(SatinStitch::of_width(width));

        // The top row: columns standing side by side, then the lines.
        let (top, tall) = (-32.5, 20.0);
        let mut x = -36.0;
        for width in SATINS {
            let middle = x + width / 2.0;
            add(
                format!("Satin {width} mm"),
                Path::line(pt(middle, top), pt(middle, top + tall)),
                satin(width),
            );
            x += width + APART + 1.0;
        }
        let lines = [
            ("Run 1.5 mm", run(Some(1.5), 1)),
            ("Run", run(None, 1)),
            ("Run 4 mm", run(Some(4.0), 1)),
            ("Bean", run(None, 3)),
        ];
        for (k, (name, stitch)) in lines.into_iter().enumerate() {
            let y = top + 1.0 + 6.0 * k as f64;
            add(name.to_string(), Path::line(pt(x, y), pt(36.0, y)), stitch);
        }

        // The middle row: a fill at each angle.
        let side = 15.0;
        for (k, angle) in ANGLES.into_iter().enumerate() {
            let left = -36.0 + (side + APART) * k as f64;
            add(
                format!("Fill {angle}°"),
                Path::rect(Rect::new(pt(left, -side / 2.0), pt(left + side, side / 2.0))),
                Stitch::Fill(FillStitch {
                    angle,
                    ..FillStitch::default()
                }),
            );
        }

        // The bottom row: what's measured, and satin round a curve.
        let (top, across) = (12.5, 20.0);
        let square = Path::rect(Rect::new(pt(-36.0, top), pt(-36.0 + across, top + across)));
        let disc = Path::circle(pt(0.0, top + across / 2.0), across / 2.0);
        add(
            "Square".to_string(),
            square.clone(),
            Stitch::Fill(FillStitch::default()),
        );
        add("Square outline".to_string(), square, run(None, 1));
        add("Disc".to_string(), disc.clone(), Stitch::Fill(FillStitch::default()));
        add("Disc outline".to_string(), disc, run(None, 1));
        add(
            "Satin ring".to_string(),
            Path::circle(pt(26.0, top + across / 2.0), 8.0),
            satin(3.0),
        );

        let bounds = design.bounds();
        design.hoop = Hoop::fitting(bounds.width(), bounds.height());
        design
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::{Severity, check};
    use crate::plan::plan;

    #[test]
    fn a_swatch_sews_soundly_on_every_cloth() {
        for fabric in Fabric::ALL {
            let swatch = Design::swatch(fabric);
            assert_eq!((swatch.fabric, swatch.hoop), (fabric, Hoop::new(100.0, 100.0)));
            assert_eq!(swatch.threads(), vec![THREAD]);
            assert_eq!(swatch.objects.len(), SATINS.len() + 4 + ANGLES.len() + 5);
            let sewn = plan(&swatch);
            assert!(swatch.hoop.rect().contains_rect(&sewn.bounds()), "{fabric:?}");
            let wrong: Vec<_> = check(&swatch, &sewn)
                .into_iter()
                .filter(|issue| issue.severity != Severity::Note)
                .collect();
            assert_eq!(wrong, vec![], "{fabric:?}");
        }
    }

    #[test]
    fn a_swatchs_stitches_are_the_cloths_own() {
        // The same drawing, sewn closer on woven cloth than on leather.
        let stitches = |fabric: Fabric| plan(&Design::swatch(fabric)).stitch_count();
        assert!(stitches(Fabric::Woven) > stitches(Fabric::Leather) * 5 / 4);
    }
}
