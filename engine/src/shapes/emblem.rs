//! A shape that's more than the way round something: a line that's
//! sewn as a line, with circles and words within it, as a round badge
//! has its ring and its words on an arc.
//!
//! Its numbers are shares of the shape's size (its longer side), about
//! the shape's middle, as an outline's are.

use super::{outline_from, path};
use crate::geom::{Path, Point, Transform, pt};
use crate::model::{Align, Baseline, Color, Lettering, Object, SatinStitch, Stitch};
use crate::text::{self, Fonts};
use serde::{Deserialize, Serialize};

/// How wide the satin along an emblem's line is, as a share of its
/// size, and no narrower or wider than these, mm.
const LINE: (f64, f64, f64) = (0.04, 1.5, 4.0);
/// The same, for a circle within it.
const CIRCLE: (f64, f64, f64) = (0.02, 1.0, 2.0);
/// How wide a letter is, about, as a share of how tall its capitals
/// are: what's made up for where letters' heads lean together.
const CLOSING: f64 = 0.8;

/// Something an emblem has within its line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Part {
    /// A circle about the middle, sewn as a line.
    Circle { radius: f64 },
    /// Words standing on a circle about the middle, the middle of them
    /// at its top or at its bottom, their capitals `height` tall. With
    /// a `radius` above zero they go over the circle's top, outside it,
    /// their heads away from the middle; with one below zero they go
    /// round its bottom, inside it, their heads towards the middle. Both
    /// read from left to right.
    Words { radius: f64, height: f64 },
}

/// What a shape is where it isn't an outline to fill: its line and what's
/// within it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Emblem {
    /// The line round it, as an outline is kept (see
    /// [`super::outline_kept`]): sewn as a line, not filled.
    #[serde(default)]
    pub line: String,
    /// What's within the line, in the order it's sewn; the line is sewn
    /// after it all.
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// So wide a satin for a shape `size` across.
fn wide((share, least, most): (f64, f64, f64), size: f64) -> f64 {
    ((share * size).clamp(least, most) * 10.0).round() / 10.0
}

impl Emblem {
    /// The line round it. (None, where what's kept isn't one.)
    pub fn line(&self) -> Vec<Point> {
        outline_from(&self.line)
    }

    /// What's wrong with its parts, said in a line: a circle or words
    /// outside the shape, words of no height. None, where they're sound.
    pub fn problem(&self) -> Option<String> {
        self.parts.iter().find_map(|part| match *part {
            Part::Circle { radius } if !(radius > 0.0 && radius <= 0.5) => {
                Some(format!("a circle of radius {radius} isn't within it"))
            }
            Part::Words { radius, height }
                if !(radius.abs() > 0.0 && radius.abs() <= 0.5 && height > 0.0 && height <= 0.5) =>
            {
                Some(format!(
                    "words {height} tall on a circle of radius {radius} aren't within it"
                ))
            }
            _ => None,
        })
    }

    /// The lettering of words standing on a circle of `radius` (as
    /// [`Part::Words`] has it) about `middle`, their capitals `height`
    /// tall, mm: `set` with these words, at that size, centred, on that
    /// arc and there, with more room between its letters round the
    /// bottom.
    fn lettering(words: &str, set: &Lettering, radius: f64, height: f64, middle: Point, fonts: &Fonts) -> Lettering {
        let mut lettering = set.clone();
        lettering.text = words.to_string();
        lettering.size = height / text::capitals(&set.font, fonts);
        lettering.align = Align::Middle;
        lettering.baseline = Baseline::Arc { radius };
        // (Round the bottom the letters' heads lean together, by as
        // much as the circle their heads are on is smaller than the one
        // they stand on: they're given that much more room.)
        if radius < 0.0 {
            lettering.letter_spacing += CLOSING * height * height / -radius;
        }
        lettering.kerning.clear();
        lettering.links.clear();
        // (An arc touches the level line it's set on at its top, or at
        // its bottom: there it's put.)
        lettering.placement = Transform::translate(pt(middle.x, middle.y - radius));
        lettering
    }

    /// The emblem as objects in `thread`, its longer side `size` mm
    /// long and its middle at `middle`, in the order they're sewn: what's
    /// within the line, then the line. The line and the circles are
    /// satins along them, as wide as suits the size; the words are
    /// `words`, set as `set` is (its font, its weight, the room between
    /// its letters) and sewn as lettering first is (see
    /// [`text::object`]). Words that can't be set (no font) are left
    /// out.
    pub fn objects(
        &self,
        size: f64,
        middle: Point,
        thread: Color,
        words: &str,
        set: &Lettering,
        fonts: &Fonts,
    ) -> Vec<Object> {
        let satin = |along: Path, width: f64| Object::new(along, Stitch::Satin(SatinStitch::of_width(width)), thread);
        let mut objects: Vec<Object> = (self.parts.iter())
            .filter_map(|part| match *part {
                Part::Circle { radius } => Some(satin(Path::circle(middle, radius * size), wide(CIRCLE, size))),
                Part::Words { radius, height } => {
                    let lettering = Emblem::lettering(words, set, radius * size, height * size, middle, fonts);
                    (text::object(lettering, fonts, thread).ok())
                        .filter(|object| !object.path.tight_bounds().is_empty())
                }
            })
            .collect();
        let line = self.line();
        if line.len() >= 3 {
            objects.push(satin(path(&line, size, middle), wide(LINE, size)));
        }
        objects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::outline_kept;
    use crate::text::testing::fonts;
    use std::f64::consts::TAU;

    /// A round badge: a ring, a circle within it, and words over the top
    /// and round the bottom of the band between them.
    fn badge() -> Emblem {
        let ring: Vec<Point> = (0..96)
            .map(|i| Point::from_angle(TAU * i as f64 / 96.0) * 0.5)
            .collect();
        Emblem {
            line: outline_kept(&ring),
            parts: vec![
                Part::Circle { radius: 0.3 },
                Part::Words {
                    radius: 0.35,
                    height: 0.09,
                },
                Part::Words {
                    radius: -0.44,
                    height: 0.09,
                },
            ],
        }
    }

    #[test]
    fn an_emblem_is_its_circles_its_words_on_their_arcs_and_its_line_last() {
        let fonts = fonts();
        let family = fonts.families().into_iter().next().expect("a font to test with");
        let set = Lettering::new("x", family, 10.0);
        let thread = Color::rgb(10, 20, 30);
        let middle = pt(5.0, -3.0);
        let objects = badge().objects(80.0, middle, thread, "YOUR TEXT", &set, &fonts);
        assert_eq!(objects.len(), 4);
        assert!(objects.iter().all(|object| object.thread == thread));

        // The circle within, a satin along it: 24 mm from the middle.
        let width = |object: &Object| match &object.stitch {
            Stitch::Satin(satin) => satin.width,
            other => panic!("{other:?}"),
        };
        let circle = objects[0].path.tight_bounds();
        assert!((circle.width() - 48.0).abs() < 0.01 && (circle.center() - middle).length() < 0.01);
        assert_eq!(width(&objects[0]), 1.6);

        // The words, the same on both arcs, their capitals 7.2 mm tall
        // in the band between the circle and the line: over the top
        // they stand on a circle of 28 mm, round the bottom on one of
        // 35.2, heads towards the middle.
        let far = |object: &Object| {
            let flat = object.path.flatten(0.05);
            let from: Vec<f64> = (flat.iter())
                .flat_map(|flat| flat.points.iter().map(|p| (*p - middle).length()))
                .collect();
            (
                from.iter().copied().fold(f64::INFINITY, f64::min),
                from.iter().copied().fold(0.0, f64::max),
            )
        };
        for (words, upper) in [(&objects[1], true), (&objects[2], false)] {
            let lettering = words.lettering.as_ref().expect("lettering");
            assert_eq!(lettering.text, "YOUR TEXT");
            assert_eq!(lettering.align, Align::Middle);
            // (More room between the letters whose heads lean together.)
            assert_eq!(lettering.letter_spacing > 0.0, !upper);
            let (near, furthest) = far(words);
            assert!(
                (near - 28.0).abs() < 0.6 && (furthest - 35.2).abs() < 0.6,
                "{near} {furthest}"
            );
            let bounds = words.path.tight_bounds();
            // Centred on the middle from side to side, above it or below.
            assert!((bounds.center().x - middle.x).abs() < 1.0, "{bounds:?}");
            assert_eq!(bounds.center().y < middle.y, upper, "{bounds:?}");
        }
        // Both read from left to right: the Y is left of the last T.
        for words in &objects[1..3] {
            let boxes = text::letters(words.lettering.as_ref().unwrap(), &fonts).unwrap();
            let at = |letter: &text::LetterBox| letter.corners.iter().map(|corner| corner.x).sum::<f64>() / 4.0;
            let (first, last) = (at(boxes.first().unwrap()), at(boxes.last().unwrap()));
            assert!(first < middle.x && last > middle.x, "{first} {last}");
        }

        // The line last, a wider satin, 80 mm across.
        let line = objects[3].path.tight_bounds();
        assert!((line.width() - 80.0).abs() < 0.1 && (line.center() - middle).length() < 0.1);
        assert_eq!(width(&objects[3]), 3.2);
        assert!(objects[3].lettering.is_none());
    }

    #[test]
    fn its_satins_are_no_narrower_than_sews_and_no_wider_than_a_border() {
        assert_eq!((wide(LINE, 20.0), wide(LINE, 70.0), wide(LINE, 300.0)), (1.5, 2.8, 4.0));
        assert_eq!(
            (wide(CIRCLE, 20.0), wide(CIRCLE, 70.0), wide(CIRCLE, 300.0)),
            (1.0, 1.4, 2.0)
        );
    }

    #[test]
    fn with_no_font_it_has_its_line_and_circles_alone_and_unsound_parts_are_said() {
        let set = Lettering::new("x", "Nowhere", 10.0);
        let objects = badge().objects(60.0, Point::ZERO, Color::rgb(0, 0, 0), "TEXT", &set, &Fonts::new());
        assert_eq!(objects.len(), 2);
        assert!(objects.iter().all(|object| object.lettering.is_none()));
        assert_eq!(badge().problem(), None);
        let wrong = Emblem {
            parts: vec![Part::Circle { radius: 0.7 }],
            ..badge()
        };
        assert_eq!(
            wrong.problem().as_deref(),
            Some("a circle of radius 0.7 isn't within it")
        );
        let flat = Emblem {
            parts: vec![Part::Words {
                radius: 0.3,
                height: 0.0,
            }],
            ..badge()
        };
        assert!(flat.problem().is_some());
        // As it's kept.
        let kept = serde_json::to_string(&badge().parts).unwrap();
        assert!(kept.starts_with(r#"[{"kind":"circle","radius":0.3},{"kind":"words","radius":0.35,"height":0.09}"#));
        assert_eq!(serde_json::from_str::<Vec<Part>>(&kept).unwrap(), badge().parts);
    }
}
