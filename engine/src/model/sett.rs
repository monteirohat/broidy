//! Ready-made setts for a tartan: the checks and stripes everyone knows,
//! each a few stripes in threads of its own or of the shape it's given
//! to, and whether they're laid both ways or one way only.
//!
//! None of them is anybody's: no clan's tartan, no maker's check. Chosen,
//! a sett is the tartan's stripes and its weave, and nothing is kept of
//! its name: the stripes are the tartan's own to change from then on,
//! and a tartan is the sett its stripes and weave are, or none
//! ([`TartanStitch::ready_sett`]).

use super::{Color, Stripe, TartanStitch};

/// A ready-made sett.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sett {
    /// Two threads in equal bands, both ways: the checks of a picnic
    /// cloth.
    Gingham,
    /// Large equal blocks of red and black, both ways.
    BuffaloCheck,
    /// Thin lines far apart on a ground, both ways: panes.
    Windowpane,
    /// Thin lines of two threads by turns on a light ground, both ways.
    Tattersall,
    /// Thin light lines on a ground, one way.
    Pinstripe,
    /// Wide equal bands of two threads, one way.
    AwningStripe,
}

impl Sett {
    /// Every one, in the order they're offered.
    pub const ALL: [Sett; 6] = [
        Sett::Gingham,
        Sett::BuffaloCheck,
        Sett::Windowpane,
        Sett::Tattersall,
        Sett::Pinstripe,
        Sett::AwningStripe,
    ];

    /// As it's written for agents and read from them.
    pub fn name(self) -> &'static str {
        match self {
            Sett::Gingham => "gingham",
            Sett::BuffaloCheck => "buffalo_check",
            Sett::Windowpane => "windowpane",
            Sett::Tattersall => "tattersall",
            Sett::Pinstripe => "pinstripe",
            Sett::AwningStripe => "awning_stripe",
        }
    }

    /// The sett of that name, however it's spaced and cased.
    pub fn named(name: &str) -> Option<Sett> {
        let name: String = (name.chars())
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        (Sett::ALL.into_iter()).find(|sett| sett.name().replace('_', "") == name)
    }

    /// Its stripes are laid one way only (see [`TartanStitch::one_way`]).
    pub fn one_way(self) -> bool {
        matches!(self, Sett::Pinstripe | Sett::AwningStripe)
    }

    /// Its stripes, for a shape sewn in `main`: the checks and stripes
    /// that are of two colors are of the shape's own thread and white
    /// (gray, beside a thread white is hardly told from), a
    /// tattersall's second line red (navy, beside a red one), and
    /// buffalo check red and black whatever the shape's thread. The
    /// first stripe is the one about the shape's middle.
    pub fn stripes(self, main: Color) -> Vec<Stripe> {
        let light = light_beside(main);
        let stripe = |color: Color, width: f64| Stripe { color, width };
        match self {
            Sett::Gingham => vec![stripe(main, 3.0), stripe(light, 3.0)],
            Sett::BuffaloCheck => vec![stripe(RED, 10.0), stripe(BLACK, 10.0)],
            // (A pane about the middle, its lines round it.)
            Sett::Windowpane => vec![stripe(main, 10.0), stripe(light, 2.5)],
            // (Laid out and back, the two lines come by turns.)
            Sett::Tattersall => vec![stripe(main, 2.0), stripe(light, 6.0), stripe(second_line(main), 2.0)],
            Sett::Pinstripe => vec![stripe(main, 5.0), stripe(light, 1.0)],
            Sett::AwningStripe => vec![stripe(main, 6.0), stripe(light, 6.0)],
        }
    }

    /// The thread it's made in that the shape's own thread is told by:
    /// the stripe of it, by its place. None, where none is (buffalo
    /// check's are its own).
    fn main_stripe(self) -> Option<usize> {
        match self {
            Sett::BuffaloCheck => None,
            _ => Some(0),
        }
    }
}

/// The colors of thread a sett is made in besides the shape's own: of
/// the app's own colors, so each is one of the threads it offers, by
/// its name.
const WHITE: Color = Color::rgb(0xFA, 0xFA, 0xF7);
const GRAY: Color = Color::rgb(0x8A, 0x8D, 0x91);
const RED: Color = Color::rgb(0xC8, 0x10, 0x2E);
const BLACK: Color = Color::rgb(0x1F, 0x1F, 0x1F);
const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);
/// Two colors less different than this (see
/// [`crate::threads::difference`]) are hardly told apart in stripes side
/// by side.
const HARDLY: f64 = 15.0;

/// The light thread beside `main`: white, or gray where white is hardly
/// told from it.
fn light_beside(main: Color) -> Color {
    if crate::threads::difference(main, WHITE) < HARDLY {
        GRAY
    } else {
        WHITE
    }
}

/// A tattersall's other line beside `main`: red, or navy where red is
/// hardly told from it.
fn second_line(main: Color) -> Color {
    if crate::threads::difference(main, RED) < HARDLY {
        NAVY
    } else {
        RED
    }
}

impl TartanStitch {
    /// The ready-made sett it is: its stripes and its weave, whatever
    /// thread its main one is in. None, where it's none of them.
    pub fn ready_sett(&self) -> Option<Sett> {
        let near = |a: &Stripe, b: &Stripe| a.color == b.color && (a.width - b.width).abs() < 1e-6;
        (Sett::ALL.into_iter()).find(|sett| {
            let main = match sett.main_stripe() {
                Some(at) => match self.sett.get(at) {
                    Some(stripe) => stripe.color,
                    None => return false,
                },
                None => Color::BLACK,
            };
            let made = sett.stripes(main);
            sett.one_way() == self.one_way
                && made.len() == self.sett.len()
                && made.iter().zip(&self.sett).all(|(a, b)| near(a, b))
        })
    }

    /// Sews it as a ready-made sett, for a shape sewn in `main`: the
    /// sett's stripes and weave. How far it's turned, its spacing and
    /// its stitch stay.
    pub fn set_sett(&mut self, sett: Sett, main: Color) {
        self.sett = sett.stripes(main);
        self.one_way = sett.one_way();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Path, Rect, pt};
    use crate::model::{Design, Object, Stitch};
    use crate::{checks, plan};

    const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);
    const WHITE: Color = Color::rgb(0xFA, 0xFA, 0xF7);
    const GRAY: Color = Color::rgb(0x8A, 0x8D, 0x91);
    const RED: Color = Color::rgb(0xC8, 0x10, 0x2E);
    const BLACK: Color = Color::rgb(0x1F, 0x1F, 0x1F);

    fn stripes(of: &[(Color, f64)]) -> Vec<Stripe> {
        of.iter().map(|&(color, width)| Stripe { color, width }).collect()
    }

    #[test]
    fn each_sett_is_its_stripes_in_the_shapes_thread_and_white() {
        // For a shape sewn in navy: its own thread, and white beside it.
        let made = |sett: Sett| sett.stripes(NAVY);
        assert_eq!(made(Sett::Gingham), stripes(&[(NAVY, 3.0), (WHITE, 3.0)]));
        // (Buffalo check is red and black, whatever the shape's thread.)
        assert_eq!(made(Sett::BuffaloCheck), stripes(&[(RED, 10.0), (BLACK, 10.0)]));
        assert_eq!(made(Sett::Windowpane), stripes(&[(NAVY, 10.0), (WHITE, 2.5)]));
        assert_eq!(
            made(Sett::Tattersall),
            stripes(&[(NAVY, 2.0), (WHITE, 6.0), (RED, 2.0)])
        );
        assert_eq!(made(Sett::Pinstripe), stripes(&[(NAVY, 5.0), (WHITE, 1.0)]));
        assert_eq!(made(Sett::AwningStripe), stripes(&[(NAVY, 6.0), (WHITE, 6.0)]));
        // The checks are laid both ways, the stripes one way.
        let one_way: Vec<bool> = Sett::ALL.iter().map(|sett| sett.one_way()).collect();
        assert_eq!(one_way, [false, false, false, false, true, true]);
        // A thread white hardly differs from has gray beside it; a red
        // tattersall's other line is navy.
        assert_eq!(
            Sett::Gingham.stripes(Color::WHITE),
            stripes(&[(Color::WHITE, 3.0), (GRAY, 3.0)])
        );
        assert_eq!(Sett::Gingham.stripes(WHITE), stripes(&[(WHITE, 3.0), (GRAY, 3.0)]));
        assert_eq!(
            Sett::Tattersall.stripes(RED),
            stripes(&[(RED, 2.0), (WHITE, 6.0), (NAVY, 2.0)])
        );
        // As agents name them, however they're written.
        for sett in Sett::ALL {
            assert_eq!(Sett::named(sett.name()), Some(sett));
        }
        assert_eq!(Sett::named("Buffalo Check"), Some(Sett::BuffaloCheck));
        assert_eq!(Sett::named("awning-stripe"), Some(Sett::AwningStripe));
        assert_eq!(Sett::named("argyle"), None);
    }

    #[test]
    fn a_tartan_is_the_sett_its_stripes_and_weave_are() {
        let mut tartan = TartanStitch {
            angle: 30.0,
            spacing: Some(0.5),
            length: Some(2.5),
            ..TartanStitch::default()
        };
        assert_eq!(tartan.ready_sett(), None);
        // Chosen, it's the sett's stripes and weave; what else is set of
        // it stays.
        tartan.set_sett(Sett::Pinstripe, NAVY);
        assert_eq!(tartan.sett, Sett::Pinstripe.stripes(NAVY));
        assert!(tartan.one_way);
        assert_eq!(
            (tartan.angle, tartan.spacing, tartan.length),
            (30.0, Some(0.5), Some(2.5))
        );
        assert_eq!(tartan.ready_sett(), Some(Sett::Pinstripe));
        tartan.set_sett(Sett::Gingham, NAVY);
        assert!(!tartan.one_way);
        assert_eq!(tartan.ready_sett(), Some(Sett::Gingham));
        // A gingham in another thread is a gingham.
        tartan.sett[0].color = RED;
        assert_eq!(tartan.ready_sett(), Some(Sett::Gingham));
        // Changed otherwise, it's the tartan's own stripes: no sett's.
        tartan.sett[1].width = 2.0;
        assert_eq!(tartan.ready_sett(), None);
        tartan.set_sett(Sett::Gingham, NAVY);
        tartan.one_way = true;
        assert_eq!(tartan.ready_sett(), None);
        tartan.set_sett(Sett::BuffaloCheck, NAVY);
        assert_eq!(tartan.ready_sett(), Some(Sett::BuffaloCheck));
        tartan.sett[0].color = NAVY;
        assert_eq!(tartan.ready_sett(), None);
        // A tartan as it first comes is none of them.
        let Some(Stitch::Tartan(first)) = Stitch::usual("tartan", NAVY) else {
            panic!("a tartan");
        };
        assert_eq!(first.ready_sett(), None);
    }

    #[test]
    fn every_sett_sews_with_nothing_wrong_either_way_at_any_angle() {
        let shapes = [
            Path::rect(Rect::new(pt(-30.0, -20.0), pt(30.0, 20.0))),
            Path::ellipse(pt(0.0, 0.0), 26.0, 18.0),
        ];
        let mut wrong = Vec::new();
        for sett in Sett::ALL {
            for one_way in [false, true] {
                for angle in [0.0, 30.0, 45.0, 90.0] {
                    for (which, shape) in shapes.iter().enumerate() {
                        let mut tartan = TartanStitch {
                            angle,
                            ..TartanStitch::default()
                        };
                        tartan.set_sett(sett, NAVY);
                        tartan.one_way = one_way;
                        let mut design = Design::new("sett");
                        design.add(Object::new(shape.clone(), Stitch::Tartan(tartan), NAVY));
                        let sewn = plan::plan(&design);
                        assert!(sewn.stitch_count() > 1000, "{sett:?} {one_way} {angle}°");
                        for issue in checks::check(&design, &sewn) {
                            wrong.push(format!(
                                "{sett:?}, one way {one_way}, {angle}°, shape {which}: {issue:?}"
                            ));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
