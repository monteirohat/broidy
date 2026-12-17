//! An eye, made from how it's set: the first of the smart objects (see
//! [`super::smart`]).
//!
//! An [`Eye`] says what the eye is (its style, how large it is and
//! where, its white, its iris, its pupil, the light on it, the line
//! round it and its lashes), and [`Eye::made`] makes of that the
//! objects it's sewn as, each an object like any other: a fill, a satin
//! between two sides, a running stitch. Nothing of what it's set as is
//! changed by the making: an eye too small to have its iris sewn has it
//! again when it's made larger.
//!
//! What's made is worked out in the eye's own frame, its middle at the
//! origin, level and unflipped, in this order:
//!
//! 1. **What's drawn.** The opening between the lids, the iris and the
//!    pupil as ellipses, each kept inside what holds it: the iris in
//!    the opening, the pupil in the iris.
//! 2. **What's sewn at this size.** By how large each thing is on the
//!    cloth, not by a scale: a white of which too little shows isn't
//!    sewn, an iris too thin a ring round its pupil is left to the
//!    pupil, a highlight too small to be more than a needle's hole is
//!    left out, and so are lashes with no room between them.
//! 3. **What's under.** A part that's covered by a large one sewn
//!    after it is cut back to reach only a little way under it; under a
//!    small one it's sewn whole, which is less to go wrong than a hole
//!    cut for it. A highlight is always sewn over what it's on.
//! 4. **How each is sewn.** A part narrow enough is a satin between its
//!    two sides, a ring narrow enough a satin round it, anything else a
//!    fill; a line is a satin where it's wide enough to be one, and a
//!    running stitch, three times over or once, where it isn't.
//!
//! Then the whole is put where the eye is: flipped, turned, moved. The
//! light is the page's and not the eye's: a highlight stays to the side
//! the light comes from however the eye is turned or flipped.

use serde::{Deserialize, Serialize};

use super::color::{Color, Spool};
use super::copies::Placed;
use super::design::Object;
use super::stitch::{FillStitch, RunStitch, SatinStitch, Stitch};
use crate::geom::{Area, FillRule, Fit, Path, Point, Transform, polyline, pt};
use crate::stitch::columns::columns;
use crate::stitch::satin::Rails;

/// The least an eye is across, and the most, mm.
pub const EYE_LEAST: f64 = 1.0;
pub const EYE_MOST: f64 = 400.0;
/// The least across a part is sewn at, mm: less than this of it
/// showing, and it's left out.
pub(super) const FEATURE: f64 = 1.0;
/// The least across a highlight is sewn at, mm: under it, its satin
/// would be narrower than a satin sews cleanly at, and it would be a
/// needle's hole in white and no light.
const HIGHLIGHT_LEAST: f64 = 1.3;
/// The narrowest a satin is made, on the average along it, mm: what
/// the checks say a satin narrower than is better as another stitch
/// (see [`super::Settings::narrow_satin`]).
pub(super) const NARROWEST: f64 = 1.0;
/// How near its outlines are fitted to what's worked out, mm: well
/// under a thread's width, so a part kept inside another is inside it
/// still in curves.
pub(super) const FIT: Fit = Fit {
    tolerance: 0.02,
    corner: Some(40.0),
};
/// An eye under this across, mm, is its dark part alone; one under
/// [`SMALL`] has no white and one highlight at most.
const MICRO: f64 = 4.0;
const SMALL: f64 = 8.0;
/// The widest a part is sewn as satin, mm: a longer stitch lies loose.
pub(super) const SATIN_MOST: f64 = 6.0;
/// The widest a round part is sewn as satin, mm, and how much longer
/// than it's wide a part is to be long and not round: a round part's
/// column ends in a pile of short stitches at each end, so a larger
/// one is a fill.
const ROUND_SATIN_MOST: f64 = 3.5;
const LONG: f64 = 1.5;
/// A line this wide or wider, mm, is a satin; under [`TRIPLE_FROM`]
/// it's a running stitch sewn once, and between them three times over.
pub(super) const SATIN_LINE: f64 = 1.0;
pub(super) const TRIPLE_FROM: f64 = 0.45;
/// How far a part reaches under the one sewn over it, mm.
pub(super) const OVERLAP: f64 = 0.25;
/// What's this far across or more, mm, has what's under it cut back.
pub(super) const CUT_LEAST: f64 = 2.5;
/// The least between two lashes at the lid, mm, and the shortest lash.
const LASH_APART: f64 = 0.8;
const LASH_LEAST: f64 = 0.8;
/// A stitch of a line of the eye's, mm: short, to follow its curves.
pub(super) const LINE_STITCH: f64 = 1.2;
/// How wide a closed lid is at its ends, as a share of its middle.
const TAPER: f64 = 0.45;
/// How many straight pieces the opening's edge is worked out in.
const RIM: usize = 96;

/// The styles of eye there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeStyle {
    /// Round and dark, with its light: a teddy bear's.
    #[default]
    Cute,
    /// An iris from lid to lid round a pupil, in a dark line: a dog's.
    Animal,
    /// Tall, with its white showing round a large iris.
    Cartoon,
    /// Closed: the line of its lid, and its lashes.
    Sleeping,
}

impl EyeStyle {
    pub const ALL: [EyeStyle; 4] = [EyeStyle::Cute, EyeStyle::Animal, EyeStyle::Cartoon, EyeStyle::Sleeping];

    /// Whether it's an open eye: one with something between its lids.
    pub fn open(self) -> bool {
        self != EyeStyle::Sleeping
    }

    /// The size an eye of the style has where none is said, mm: a
    /// closed one as wide as an open one, and lower, its lid a gentle
    /// curve.
    pub fn usual(self) -> (f64, f64) {
        if self.open() { Eye::USUAL } else { (Eye::USUAL.0, 4.5) }
    }
}

/// The parts an eye is sewn as, each an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyePart {
    Sclera,
    Iris,
    Pupil,
    Lashes,
    /// The line round an open eye.
    Outline,
    /// The line of a closed one.
    Lid,
    Highlight,
    Highlight2,
}

impl EyePart {
    pub const ALL: [EyePart; 8] = [
        EyePart::Sclera,
        EyePart::Iris,
        EyePart::Pupil,
        EyePart::Lashes,
        EyePart::Outline,
        EyePart::Lid,
        EyePart::Highlight,
        EyePart::Highlight2,
    ];

    /// What it goes by where the eye is kept.
    pub fn key(self) -> &'static str {
        match self {
            EyePart::Sclera => "sclera",
            EyePart::Iris => "iris",
            EyePart::Pupil => "pupil",
            EyePart::Lashes => "lashes",
            EyePart::Outline => "outline",
            EyePart::Lid => "lid",
            EyePart::Highlight => "highlight",
            EyePart::Highlight2 => "highlight_2",
        }
    }

    pub fn of(key: &str) -> Option<EyePart> {
        EyePart::ALL.into_iter().find(|part| part.key() == key)
    }

    /// What it's called where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            EyePart::Sclera => "Sclera",
            EyePart::Iris => "Iris",
            EyePart::Pupil => "Pupil",
            EyePart::Lashes => "Lashes",
            EyePart::Outline => "Outline",
            EyePart::Lid => "Lid",
            EyePart::Highlight => "Highlight",
            EyePart::Highlight2 => "Highlight 2",
        }
    }
}

/// The thread a part is sewn in: its color, and which spool that is,
/// where it was picked from a maker's chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strand {
    pub color: Color,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<Spool>,
}

impl Strand {
    pub const fn of(color: Color) -> Strand {
        Strand { color, spool: None }
    }
}

/// An eye, as it's set. Lengths are millimetres; shares are 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eye {
    pub style: EyeStyle,
    /// Its middle, on the cloth.
    pub at: Point,
    /// How far it is from corner to corner, and from lid to lid (a
    /// closed one: how far its lid dips).
    pub width: f64,
    pub height: f64,
    /// How far it's turned, degrees, the way a clock's hands go.
    pub turn: f64,
    /// Turned over left to right, and top to bottom.
    pub flip: bool,
    pub flop: bool,
    /// How round the opening is: 1 an ellipse, 0 an almond with a
    /// point at each corner. Of a closed eye, how round its lid dips.
    pub roundness: f64,
    /// The white: whether it has one, and its thread.
    pub sclera: bool,
    pub sclera_thread: Strand,
    pub iris: bool,
    pub iris_thread: Strand,
    /// How large the iris is, as a share of the opening: across the
    /// smaller way where it's round, both ways where it's oval.
    pub iris_size: f64,
    pub iris_round: bool,
    /// Where it looks: -1 to 1 across (to its outer corner) and down.
    pub look: Point,
    pub pupil: bool,
    pub pupil_thread: Strand,
    /// How large the pupil is, as a share of the iris (of the opening,
    /// with no iris).
    pub pupil_size: f64,
    pub pupil_round: bool,
    /// How many highlights: none, one or two.
    pub highlights: u32,
    pub highlight_thread: Strand,
    /// Where the light comes from, on the page: degrees from the right,
    /// the way a clock's hands don't go (135: from the upper left).
    pub light: f64,
    /// How large the first highlight is, and the second, as shares of
    /// what they're on.
    pub highlight_size: f64,
    pub highlight_2_size: f64,
    /// The line round it: whether it has one, its thread (the lashes'
    /// too, and a closed lid's) and how wide it is.
    pub outline: bool,
    pub outline_thread: Strand,
    pub outline_width: f64,
    /// How many lashes, and how long they are.
    pub lashes: u32,
    pub lash_length: f64,
}

impl Default for Eye {
    fn default() -> Self {
        Eye::of(EyeStyle::Cute)
    }
}

/// What an eye is sewn as, and what of it was left out for its size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EyeMade {
    /// Its parts, in the order they're sewn.
    pub parts: Vec<(EyePart, Object)>,
    /// What's asked for and isn't sewn at this size.
    pub left_out: Vec<EyePart>,
}

impl EyeMade {
    pub fn part(&self, part: EyePart) -> Option<&Object> {
        (self.parts.iter()).find_map(|(made, object)| (*made == part).then_some(object))
    }

    pub fn keys(&self) -> Vec<&'static str> {
        self.parts.iter().map(|(part, _)| part.key()).collect()
    }
}

impl Eye {
    /// The size a new eye has where none is said, mm.
    pub const USUAL: (f64, f64) = (12.0, 10.0);
    /// The most highlights and lashes an eye has.
    pub const MOST_HIGHLIGHTS: u32 = 2;
    pub const MOST_LASHES: u32 = 30;

    /// An eye of a style as it comes: at the middle of the cloth, the
    /// style's usual size.
    pub fn of(style: EyeStyle) -> Eye {
        let (width, height) = style.usual();
        let eye = Eye {
            style,
            at: Point::ZERO,
            width,
            height,
            turn: 0.0,
            flip: false,
            flop: false,
            roundness: 1.0,
            sclera: false,
            sclera_thread: Strand::of(Color::rgb(0xF4, 0xF1, 0xE8)),
            iris: false,
            iris_thread: Strand::of(Color::rgb(0x8A, 0x5A, 0x2B)),
            iris_size: 0.8,
            iris_round: true,
            look: Point::ZERO,
            pupil: true,
            pupil_thread: Strand::of(Color::rgb(0x1F, 0x1F, 0x1F)),
            pupil_size: 0.6,
            pupil_round: true,
            highlights: 2,
            highlight_thread: Strand::of(Color::rgb(0xFF, 0xFF, 0xFF)),
            light: 135.0,
            highlight_size: 0.3,
            highlight_2_size: 0.15,
            outline: false,
            outline_thread: Strand::of(Color::rgb(0x3B, 0x26, 0x18)),
            outline_width: 0.6,
            lashes: 0,
            lash_length: 2.0,
        };
        eye.styled(style)
    }

    /// The eye in another style: where it is and as large, in its own
    /// threads, with everything else as the style comes. (Closed from
    /// open, or open from closed, it's as wide, and as high as an eye
    /// of the style is for that width: a lid isn't as deep as an open
    /// eye is high.)
    pub fn styled(&self, style: EyeStyle) -> Eye {
        let mut eye = Eye { style, ..self.clone() };
        if style.open() != self.style.open() {
            let (wide, high) = style.usual();
            eye.height = (self.width * high / wide).clamp(EYE_LEAST, EYE_MOST);
        }
        (eye.look, eye.light) = (Point::ZERO, 135.0);
        (eye.highlights, eye.highlight_size, eye.highlight_2_size) = (2, 0.3, 0.15);
        (eye.lashes, eye.lash_length) = (0, 2.0);
        match style {
            EyeStyle::Cute => {
                eye.roundness = 1.0;
                (eye.sclera, eye.iris, eye.pupil) = (false, false, true);
                (eye.iris_size, eye.iris_round) = (1.0, false);
                (eye.pupil_size, eye.pupil_round) = (1.0, false);
                (eye.outline, eye.outline_width) = (false, 0.6);
            }
            EyeStyle::Animal => {
                eye.roundness = 0.6;
                (eye.sclera, eye.iris, eye.pupil) = (false, true, true);
                (eye.iris_size, eye.iris_round) = (1.0, false);
                (eye.pupil_size, eye.pupil_round) = (0.55, true);
                (eye.outline, eye.outline_width) = (true, 1.2);
            }
            EyeStyle::Cartoon => {
                eye.roundness = 1.0;
                (eye.sclera, eye.iris, eye.pupil) = (true, true, true);
                (eye.iris_size, eye.iris_round) = (0.75, true);
                (eye.pupil_size, eye.pupil_round) = (0.55, true);
                (eye.outline, eye.outline_width) = (true, 1.0);
            }
            EyeStyle::Sleeping => {
                eye.roundness = 0.6;
                (eye.sclera, eye.iris, eye.pupil) = (false, false, false);
                eye.highlights = 0;
                // (A lid thinner to its ends is a satin from 1 mm on
                // the average: this, at its middle.)
                (eye.outline, eye.outline_width) = (true, 1.4);
                (eye.lashes, eye.lash_length) = (3, 2.0);
            }
        }
        eye
    }

    /// The eye a style comes as, in a box of the cloth: the size it's
    /// drawn out to.
    pub fn in_box(style: EyeStyle, at: Point, width: f64, height: f64) -> Eye {
        Eye {
            at,
            width,
            height,
            ..Eye::of(style)
        }
        .sound()
    }

    /// The eye with everything it's set as within what it can be.
    pub fn sound(&self) -> Eye {
        let within = |value: f64, least: f64, most: f64, usual: f64| {
            if value.is_finite() {
                value.clamp(least, most)
            } else {
                usual
            }
        };
        let mut eye = self.clone();
        if !eye.at.is_finite() {
            eye.at = Point::ZERO;
        }
        eye.width = within(eye.width, EYE_LEAST, EYE_MOST, Eye::USUAL.0);
        eye.height = within(eye.height, EYE_LEAST, EYE_MOST, Eye::USUAL.1);
        eye.turn = within(eye.turn, -360.0, 360.0, 0.0);
        eye.roundness = within(eye.roundness, 0.0, 1.0, 1.0);
        eye.iris_size = within(eye.iris_size, 0.1, 1.0, 0.8);
        eye.pupil_size = within(eye.pupil_size, 0.05, 1.0, 0.6);
        eye.look = pt(within(eye.look.x, -1.0, 1.0, 0.0), within(eye.look.y, -1.0, 1.0, 0.0));
        eye.highlights = eye.highlights.min(Eye::MOST_HIGHLIGHTS);
        eye.light = within(eye.light, -360.0, 720.0, 135.0);
        eye.highlight_size = within(eye.highlight_size, 0.0, 0.6, 0.3);
        eye.highlight_2_size = within(eye.highlight_2_size, 0.0, 0.3, 0.15);
        eye.outline_width = within(eye.outline_width, 0.2, 3.0, 0.6);
        eye.lashes = eye.lashes.min(Eye::MOST_LASHES);
        eye.lash_length = within(eye.lash_length, 0.5, 15.0, 2.0);
        eye
    }

    /// What takes the eye's own frame (its middle at the origin, level,
    /// unflipped) to where it is on the cloth.
    pub fn frame(&self) -> Transform {
        let over = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        Transform::scale(over(self.flip), over(self.flop))
            .then(Transform::rotate(self.turn.to_radians()))
            .then(Transform::translate(self.at))
    }

    /// The eye moved, turned, flipped or resized by `by`: the same eye
    /// there, as large as that makes it across and from lid to lid.
    /// (Leaned over, it's upright still: an eye has no lean.)
    pub fn transformed(&self, by: Transform) -> Eye {
        let Some(there) = Turned::by(self.frame().then(by), self.turn, self.flip) else {
            return self.clone();
        };
        let mut eye = self.clone();
        eye.at = there.at;
        eye.width = self.width * there.wider;
        eye.height = self.height * there.taller;
        (eye.turn, eye.flip, eye.flop) = (there.turn, there.flip, there.flop);
        eye.sound()
    }

    /// The opening between its lids, where it is on the cloth: the
    /// line of a closed one's lid.
    pub fn opening(&self) -> Path {
        let eye = self.sound();
        let (a, b) = (eye.width / 2.0, eye.height / 2.0);
        let path = if eye.style.open() {
            edge(&rim(a, b, eye.roundness), eye.roundness)
        } else {
            Path::polyline(&dip(a, b, eye.roundness), false)
        };
        path.transformed(eye.frame())
    }

    /// The objects the eye is sewn as, where it is on the cloth, in
    /// the order they're sewn, and what was left out for its size.
    pub fn made(&self) -> EyeMade {
        let eye = self.sound();
        let mut made = EyeMade::default();
        if eye.style.open() {
            eye.open(&mut made);
        } else {
            eye.closed(&mut made);
        }
        let frame = eye.frame();
        for (_, object) in &mut made.parts {
            object.transform(frame);
            // (How far the eye is turned is how far each of them is;
            // and none has been moved since it was made.)
            object.angle = eye.turn;
            object.placed = Placed::default();
        }
        made
    }

    /// Where the light comes from, in the eye's own frame.
    fn lit_from(&self) -> Point {
        let page = Point::from_angle(-self.light.to_radians());
        let level = page.rotated(-self.turn.to_radians());
        let over = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        pt(level.x * over(self.flip), level.y * over(self.flop))
    }

    /// An open eye's parts, in its own frame.
    fn open(&self, made: &mut EyeMade) {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let rim = rim(a, b, self.roundness);
        let opening = Area::from_rings(std::slice::from_ref(&rim), FillRule::NonZero);
        let across = self.width.min(self.height);
        let (micro, small) = (across < MICRO, across < SMALL);
        // The line round it, where it's sewn (not round an eye too small
        // for more than its dark): what's inside it stops a little way
        // under it, where it's a satin, and doesn't go on under all of it.
        let asked_inside = self.sclera || self.iris || self.pupil;
        let lined = self.outline && !(micro && asked_inside);
        let opening = match lined && self.outline_width >= SATIN_LINE {
            true => opening.offset(-(self.outline_width / 2.0 - OVERLAP).max(0.0)),
            false => opening,
        };
        // How far its middle goes when it looks aside: as far as there's
        // room, and a little way even where there's none.
        let looking = |r: (f64, f64)| {
            pt(
                self.look.x * (a - r.0).max(0.25 * a),
                self.look.y * (b - r.1).max(0.25 * b),
            )
        };
        let sized = |share: f64, round: bool, within: (f64, f64)| {
            if round {
                let r = share * within.0.min(within.1);
                (r, r)
            } else {
                (share * within.0, share * within.1)
            }
        };
        // 1. What's drawn: the iris in the opening, the pupil in the iris.
        let iris_radii = sized(self.iris_size, self.iris_round, (a, b));
        let iris_at = looking(iris_radii);
        let mut iris = (self.iris).then(|| round(iris_at, iris_radii).intersection(&opening));
        let (pupil_at, pupil_radii) = if self.iris {
            (iris_at, sized(self.pupil_size, self.pupil_round, iris_radii))
        } else {
            let radii = sized(self.pupil_size, self.pupil_round, (a, b));
            (looking(radii), radii)
        };
        let mut pupil = (self.pupil).then(|| {
            let within = iris.as_ref().unwrap_or(&opening);
            round(pupil_at, pupil_radii).intersection(within)
        });
        // What the highlights are on: the iris, or with none the pupil.
        let mut lit = if self.iris {
            Some((iris_at, iris_radii))
        } else if self.pupil {
            Some((pupil_at, pupil_radii))
        } else {
            None
        };

        // 2. What's sewn at this size. The white, where enough shows.
        let mut sclera = (self.sclera).then(|| opening.clone());
        if sclera.is_some() {
            let shows = match iris.as_ref().or(pupil.as_ref()) {
                Some(dark) => thick(&opening.difference(dark), FEATURE),
                None => true,
            };
            if small || !shows {
                sclera = None;
                made.left_out.push(EyePart::Sclera);
                // (With no white, what's inmost of the rest is the whole
                // eye, and its light is on the whole eye.)
                if iris.is_some() {
                    iris = Some(opening.clone());
                } else if pupil.is_some() {
                    pupil = Some(opening.clone());
                }
                lit = lit.map(|_| (Point::ZERO, (a, b)));
            }
        }
        // The iris, where it's a ring wide enough round its pupil: or
        // the pupil has all of it, and the eye is dark.
        if let (Some(ring), Some(dark)) = (&iris, &pupil)
            && (micro || !thick(&ring.difference(dark), FEATURE))
        {
            pupil = iris.take();
            made.left_out.push(EyePart::Iris);
        }
        if pupil.as_ref().is_some_and(|dark| !thick(dark, FEATURE)) {
            pupil = None;
            made.left_out.push(EyePart::Pupil);
        }
        let dark = iris.as_ref().or(pupil.as_ref()).cloned();

        // The highlights, on what they're on: the first toward the
        // light, the second across from it.
        let from = self.lit_from();
        let asked = [
            (EyePart::Highlight, self.highlight_size, 0.42),
            (EyePart::Highlight2, self.highlight_2_size, -0.48),
        ];
        let mut lights: Vec<(EyePart, Area)> = Vec::new();
        for (nth, (part, size, out)) in asked.into_iter().enumerate() {
            if nth as u32 >= self.highlights {
                break;
            }
            let on = lit.zip(dark.as_ref());
            let sewn = on
                .filter(|_| !micro && !(small && nth > 0))
                .and_then(|((at, radii), dark)| {
                    let r = size * radii.0.min(radii.1);
                    if 2.0 * r < HIGHLIGHT_LEAST {
                        return None;
                    }
                    let middle = pt(at.x + from.x * out * radii.0, at.y + from.y * out * radii.1);
                    let light = round(middle, (r, r)).intersection(dark);
                    thick(&light, FEATURE).then_some(light)
                });
            match sewn {
                Some(light) => lights.push((part, light)),
                None => made.left_out.push(part),
            }
        }

        // 3. What's under a large part is cut back, to reach a little
        // way under it (a large highlight's too: a small one is sewn
        // over what it's on, and nothing's cut for it); 4. and each is
        // sewn as suits how wide it is.
        let under = |whole: &Area, over: &[Option<&Area>]| {
            let mut left = whole.clone();
            for over in over.iter().flatten().filter(|over| thick(over, CUT_LEAST)) {
                left = left.difference(&over.offset(-OVERLAP));
            }
            left
        };
        let lit_over: Vec<Option<&Area>> = lights.iter().map(|(_, light)| Some(light)).collect();
        if let Some(white) = &sclera
            && let Some(object) = cover(&under(white, &[dark.as_ref()]), &self.sclera_thread, 0.0)
        {
            made.parts.push((EyePart::Sclera, object));
        }
        if let Some(ring) = &iris {
            let over: Vec<Option<&Area>> = std::iter::once(pupil.as_ref())
                .chain(lit_over.iter().copied())
                .collect();
            if let Some(object) = cover(&under(ring, &over), &self.iris_thread, 45.0) {
                made.parts.push((EyePart::Iris, object));
            }
        }
        if let Some(pupil) = &pupil
            && let Some(object) = cover(&under(pupil, &lit_over), &self.pupil_thread, 90.0)
        {
            made.parts.push((EyePart::Pupil, object));
        }
        // The lashes, from the upper lid toward the outer corner: sewn
        // before the line round the eye, which covers the thread that
        // goes from one to the next.
        if self.lashes > 0 {
            let lid = &rim[..=RIM / 2];
            match lashes(lid, (0.5, 0.92), self.lashes, self.lash_length, -1.0).filter(|_| !micro) {
                Some(line) => {
                    let run = RunStitch {
                        length: Some(LINE_STITCH),
                        ..RunStitch::default()
                    };
                    let object = Object::new(
                        Path::polyline(&line, false),
                        Stitch::Run(run),
                        self.outline_thread.color,
                    );
                    made.parts
                        .push((EyePart::Lashes, spooled(object, &self.outline_thread)));
                }
                None => made.left_out.push(EyePart::Lashes),
            }
        }
        if self.outline {
            if !lined {
                made.left_out.push(EyePart::Outline);
            } else {
                let object = line(edge(&rim, self.roundness), self.outline_width, &self.outline_thread);
                made.parts.push((EyePart::Outline, object));
            }
        }
        // The highlights last, over everything.
        for (part, light) in &lights {
            match cover(light, &self.highlight_thread, 0.0) {
                Some(object) => made.parts.push((*part, object)),
                None => made.left_out.push(*part),
            }
        }
        // An eye too thin for anything inside it is the line round it,
        // sewn three times over: in its pupil's dark, where it has no
        // line of its own.
        if made.parts.is_empty() {
            let thread = if self.outline || !self.pupil {
                &self.outline_thread
            } else {
                &self.pupil_thread
            };
            made.left_out.retain(|part| *part != EyePart::Outline);
            made.parts
                .push((EyePart::Outline, line(edge(&rim, self.roundness), TRIPLE_FROM, thread)));
        }
    }

    /// A closed eye's parts, in its own frame: its lashes, hanging from
    /// the lid, and the lid over where they begin.
    fn closed(&self, made: &mut EyeMade) {
        let (a, b) = (self.width / 2.0, self.height / 2.0);
        let lid = dip(a, b, self.roundness);
        if self.lashes > 0 {
            match lashes(&lid, (0.14, 0.86), self.lashes, self.lash_length, 1.0) {
                Some(line) => {
                    let run = RunStitch {
                        length: Some(LINE_STITCH),
                        ..RunStitch::default()
                    };
                    let object = Object::new(
                        Path::polyline(&line, false),
                        Stitch::Run(run),
                        self.outline_thread.color,
                    );
                    made.parts
                        .push((EyePart::Lashes, spooled(object, &self.outline_thread)));
                }
                None => made.left_out.push(EyePart::Lashes),
            }
        }
        let wide = self.outline_width;
        // (Tapered, where it's as wide on the average as a satin is
        // made: or a line as wide all along.)
        let object = match tapered(&lid, wide).filter(|sides| wide >= SATIN_LINE && wide_enough(sides)) {
            Some(sides) => {
                let satin = Stitch::Satin(SatinStitch::between_rails());
                spooled(
                    Object::new(sides, satin, self.outline_thread.color),
                    &self.outline_thread,
                )
            }
            None => {
                let path = Path {
                    subpaths: FIT.line(&lid, false).into_iter().collect(),
                };
                line(path, wide, &self.outline_thread)
            }
        };
        made.parts.push((EyePart::Lid, object));
    }
}

/// Where something set by its middle, its size, how far it's turned and
/// whether it's turned over (an eye, a flower) comes to, where its own
/// frame (its middle at the origin, level, unflipped) is taken to the
/// cloth by `frame`: there, as many times wider and taller, turned and
/// flipped. (Leaned over, it's upright still: it has no lean.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Turned {
    pub at: Point,
    pub wider: f64,
    pub taller: f64,
    pub turn: f64,
    pub flip: bool,
    pub flop: bool,
}

impl Turned {
    /// From how it was turned and flipped before: of the two ways there
    /// are to say how it is, the one that turns it the less from that.
    /// None, where `frame` makes it nothing.
    pub fn by(frame: Transform, was_turned: f64, was_flipped: bool) -> Option<Turned> {
        let (across, down) = (frame.apply_vector(pt(1.0, 0.0)), frame.apply_vector(pt(0.0, 1.0)));
        let (wider, taller) = (across.length(), down.length());
        if !(wider.is_finite() && taller.is_finite()) || wider < 1e-9 || taller < 1e-9 {
            return None;
        }
        let turned = |flip: bool| {
            let level = if flip { -across } else { across };
            let turn = level.angle().to_degrees();
            let mut off = (turn - was_turned) % 360.0;
            if off > 180.0 {
                off -= 360.0;
            }
            if off < -180.0 {
                off += 360.0;
            }
            (off.abs(), turn)
        };
        let (kept, other) = (turned(was_flipped), turned(!was_flipped));
        let (flip, turn) = if other.0 + 1e-6 < kept.0 {
            (!was_flipped, other.1)
        } else {
            (was_flipped, kept.1)
        };
        let over = across.cross(down) < 0.0;
        // (A hair either side of a whole degree is the whole degree.)
        let whole = turn.round();
        let mut turn = if (turn - whole).abs() < 1e-7 { whole } else { turn };
        if turn <= -180.0 {
            turn += 360.0;
        }
        Some(Turned {
            at: frame.apply(Point::ZERO),
            wider,
            taller,
            turn,
            flip,
            flop: over != flip,
        })
    }
}

/// Eyes ready to pick: a style at a size, set as suits what it's an
/// eye of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EyePreset {
    TinyTeddyBear,
    ClassicTeddyBear,
    CuteBunny,
    BabyAnimal,
    GoldenRetriever,
    RealisticDog,
    FriendlyCartoon,
    PrincessEye,
    SleepingBaby,
    SleepingBunny,
}

impl EyePreset {
    pub const ALL: [EyePreset; 10] = [
        EyePreset::TinyTeddyBear,
        EyePreset::ClassicTeddyBear,
        EyePreset::CuteBunny,
        EyePreset::BabyAnimal,
        EyePreset::GoldenRetriever,
        EyePreset::RealisticDog,
        EyePreset::FriendlyCartoon,
        EyePreset::PrincessEye,
        EyePreset::SleepingBaby,
        EyePreset::SleepingBunny,
    ];

    /// What it goes by, where it's said in no other language.
    pub fn name(self) -> &'static str {
        match self {
            EyePreset::TinyTeddyBear => "Tiny Teddy Bear",
            EyePreset::ClassicTeddyBear => "Classic Teddy Bear",
            EyePreset::CuteBunny => "Cute Bunny",
            EyePreset::BabyAnimal => "Baby Animal",
            EyePreset::GoldenRetriever => "Golden Retriever",
            EyePreset::RealisticDog => "Realistic Dog",
            EyePreset::FriendlyCartoon => "Friendly Cartoon",
            EyePreset::PrincessEye => "Princess Eye",
            EyePreset::SleepingBaby => "Sleeping Baby",
            EyePreset::SleepingBunny => "Sleeping Bunny",
        }
    }

    pub fn style(self) -> EyeStyle {
        match self {
            EyePreset::TinyTeddyBear | EyePreset::ClassicTeddyBear | EyePreset::CuteBunny | EyePreset::BabyAnimal => {
                EyeStyle::Cute
            }
            EyePreset::GoldenRetriever | EyePreset::RealisticDog => EyeStyle::Animal,
            EyePreset::FriendlyCartoon | EyePreset::PrincessEye => EyeStyle::Cartoon,
            EyePreset::SleepingBaby | EyePreset::SleepingBunny => EyeStyle::Sleeping,
        }
    }

    /// How large it is, mm: across, and from lid to lid (a closed one:
    /// how far its lid dips).
    pub fn size(self) -> (f64, f64) {
        match self {
            EyePreset::TinyTeddyBear => (4.0, 5.0),
            EyePreset::ClassicTeddyBear => (6.0, 8.0),
            EyePreset::CuteBunny => (5.0, 7.0),
            EyePreset::BabyAnimal => (7.0, 9.0),
            EyePreset::GoldenRetriever => (12.0, 9.0),
            EyePreset::RealisticDog => (18.0, 13.0),
            EyePreset::FriendlyCartoon => (15.0, 20.0),
            EyePreset::PrincessEye => (12.0, 17.0),
            EyePreset::SleepingBaby => (16.0, 6.0),
            EyePreset::SleepingBunny => (8.0, 3.0),
        }
    }

    /// The eye it is, its middle `at`, at its own size.
    pub fn eye(self, at: Point) -> Eye {
        let (width, height) = self.size();
        let from = Eye {
            at,
            width,
            height,
            ..Eye::of(self.style())
        };
        self.on(&from)
    }

    /// An eye set as it: where `eye` is, as large and as turned, in the
    /// style and threads and with all else it has.
    pub fn on(self, eye: &Eye) -> Eye {
        let mut set = eye.styled(self.style());
        let lights = |set: &mut Eye, count: u32, first: f64, second: f64| {
            (set.highlights, set.highlight_size, set.highlight_2_size) = (count, first, second);
            set.highlight_thread = thread(0xFFFFFF);
        };
        match self {
            // A bear's and a bunny's: dark, in a warm black, with one
            // light, as large as there's room for at their size.
            EyePreset::TinyTeddyBear => {
                set.pupil_thread = thread(0x2B1D16);
                lights(&mut set, 1, 0.38, 0.15);
            }
            EyePreset::ClassicTeddyBear => {
                set.pupil_thread = thread(0x2B1D16);
                lights(&mut set, 1, 0.3, 0.15);
            }
            EyePreset::CuteBunny => {
                set.pupil_thread = thread(0x4A2C2A);
                lights(&mut set, 1, 0.32, 0.15);
            }
            EyePreset::BabyAnimal => {
                set.pupil_thread = thread(0x23180F);
                lights(&mut set, 1, 0.33, 0.15);
            }
            // A dog's: a brown iris from lid to lid, in a dark line.
            EyePreset::GoldenRetriever => {
                set.roundness = 0.7;
                (set.iris_thread, set.pupil_thread) = (thread(0x9B6A2F), thread(0x1F1F1F));
                (set.outline_thread, set.outline_width) = (thread(0x2E1E12), 1.2);
                lights(&mut set, 1, 0.28, 0.15);
            }
            EyePreset::RealisticDog => {
                set.roundness = 0.55;
                (set.iris_thread, set.pupil_thread) = (thread(0x5E3B1D), thread(0x141414));
                set.pupil_size = 0.5;
                (set.outline_thread, set.outline_width) = (thread(0x24170E), 1.4);
                lights(&mut set, 1, 0.3, 0.15);
            }
            // A cartoon's: a large iris in its white; a princess's with
            // lashes.
            EyePreset::FriendlyCartoon => {
                (set.iris_thread, set.pupil_thread) = (thread(0x3C7DD9), thread(0x1A1A1A));
                set.pupil_size = 0.5;
                (set.outline_thread, set.outline_width) = (thread(0x1F1F1F), 1.0);
                lights(&mut set, 2, 0.32, 0.15);
            }
            EyePreset::PrincessEye => {
                (set.iris_thread, set.pupil_thread) = (thread(0x7B4FB8), thread(0x1A1A1A));
                (set.iris_size, set.pupil_size) = (0.8, 0.5);
                (set.outline_thread, set.outline_width) = (thread(0x2B1B2E), 1.0);
                (set.lashes, set.lash_length) = (3, 2.5);
                lights(&mut set, 2, 0.34, 0.16);
            }
            // Shut, in a soft dark line, with lashes.
            EyePreset::SleepingBaby => {
                set.roundness = 0.6;
                (set.outline_thread, set.outline_width) = (thread(0x4A3426), 1.4);
                (set.lashes, set.lash_length) = (5, 2.5);
            }
            EyePreset::SleepingBunny => {
                set.roundness = 0.7;
                (set.outline_thread, set.outline_width) = (thread(0x3B2A2A), 1.0);
                (set.lashes, set.lash_length) = (3, 1.6);
            }
        }
        set.sound()
    }

    /// The preset an eye is set as, where it's set as one: as large as
    /// it is, wherever it is.
    pub fn of(eye: &Eye) -> Option<EyePreset> {
        EyePreset::ALL.into_iter().find(|preset| preset.on(eye) == *eye)
    }
}

/// A thread of a color, as `0xRRGGBB`.
fn thread(rgb: u32) -> Strand {
    Strand::of(Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

/// The edge of the opening an eye `2a` across and `2b` from lid to lid
/// has, about the origin: from its inner corner over the top to its
/// outer corner, and back under. Round, it's an ellipse; not at all
/// round, two bows that meet in a point at each corner.
fn rim(a: f64, b: f64, roundness: f64) -> Vec<Point> {
    let power = 2.0 - roundness;
    (0..RIM)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / RIM as f64;
            let rise = t.sin();
            pt(-a * t.cos(), -b * rise.signum() * rise.abs().powf(power))
        })
        .collect()
}

/// The line of a closed lid `2a` across that dips `2b`: from its inner
/// end down and up to its outer one.
fn dip(a: f64, b: f64, roundness: f64) -> Vec<Point> {
    let power = 2.0 - roundness;
    let steps = RIM / 2;
    (0..=steps)
        .map(|i| {
            let t = std::f64::consts::PI * i as f64 / steps as f64;
            pt(-a * t.cos(), -b + 2.0 * b * t.sin().powf(power))
        })
        .collect()
}

/// The opening's edge as a drawn line: in curves, its corners kept.
fn edge(rim: &[Point], roundness: f64) -> Path {
    if roundness >= 1.0 - 1e-9 {
        let bounds = polyline::bounds(rim);
        return Path::ellipse(bounds.center(), bounds.width() / 2.0, bounds.height() / 2.0);
    }
    Path {
        subpaths: FIT.line(rim, true).into_iter().collect(),
    }
}

/// What an ellipse about `at` covers.
fn round(at: Point, radii: (f64, f64)) -> Area {
    let ring: Vec<Point> = (0..RIM)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / RIM as f64;
            pt(at.x + radii.0 * t.cos(), at.y + radii.1 * t.sin())
        })
        .collect();
    Area::from_rings(&[ring], FillRule::NonZero)
}

/// Whether an area is `across` mm wide anywhere: whether there's room
/// in it for a part that wide.
pub(super) fn thick(area: &Area, across: f64) -> bool {
    !area.is_empty() && area.offset(-across / 2.0).area() > 1e-4
}

pub(super) fn spooled(mut object: Object, thread: &Strand) -> Object {
    object.spool.clone_from(&thread.spool);
    object
}

/// An area as an object that covers it, sewn as suits how wide it is:
/// a satin between its two sides where it's one piece no wider than a
/// satin's stitch is long, a satin round it where it's a ring no wider
/// than that, and otherwise a fill with its rows at `angle`; and a
/// round piece larger than a round satin is made, a fill. None, of no
/// area.
pub(super) fn cover(area: &Area, thread: &Strand, angle: f64) -> Option<Object> {
    if area.is_empty() {
        return None;
    }
    let solid = round_and_large(area) && area.polygons.iter().all(|piece| piece.holes.is_empty());
    let sides = (!solid).then(|| between(area).or_else(|| around(area))).flatten();
    let sides = sides.filter(wide_enough);
    if let Some(sides) = sides {
        let object = Object::new(sides, Stitch::Satin(SatinStitch::between_rails()), thread.color);
        return Some(spooled(object, thread));
    }
    let fill = FillStitch {
        angle,
        ..FillStitch::default()
    };
    let mut object = Object::new(FIT.outline(area), Stitch::Fill(fill), thread.color);
    object.fill_rule = FillRule::EvenOdd;
    // Narrow all over, in pieces no pair of sides goes along (a white
    // cut by its iris into two crescents, say): satin along the
    // strokes the engine finds in it, where they're all wide enough.
    let found = columns(&object.area());
    let strokes = !solid && !found.rails.is_empty() && found.widest <= SATIN_MOST;
    if strokes && found.rails.iter().all(|rails| rails.mean_width() >= NARROWEST) {
        object.stitch = Stitch::Satin(SatinStitch::auto());
    }
    Some(spooled(object, thread))
}

/// Whether a satin between two sides is as wide as a satin is made,
/// on the average along it.
pub(super) fn wide_enough(sides: &Path) -> bool {
    let flat = sides.flatten(crate::geom::FLATTEN_TOLERANCE);
    let [a, b] = &flat[..] else {
        return false;
    };
    Rails::from_pair(&a.points, &b.points, a.closed && b.closed).is_some_and(|rails| rails.mean_width() >= NARROWEST)
}

/// Whether an area is a round one too large for satin: about as long
/// as it's wide, and wider than [`ROUND_SATIN_MOST`].
fn round_and_large(area: &Area) -> bool {
    let bounds = area.bounds();
    let (long, across) = (bounds.width().max(bounds.height()), bounds.width().min(bounds.height()));
    across > ROUND_SATIN_MOST && long < LONG * across
}

/// The two sides of an area that's one piece with no hole, where it's
/// narrow enough for satin: from one end of its longer way to the
/// other, either side of it. None, where it isn't such a piece, or a
/// side turns back on itself.
fn between(area: &Area) -> Option<Path> {
    let [piece] = &area.polygons[..] else {
        return None;
    };
    if !piece.holes.is_empty() || piece.outer.len() < 4 {
        return None;
    }
    let ring = &piece.outer;
    let bounds = polyline::bounds(ring);
    let level = bounds.width() >= bounds.height();
    let across = if level { bounds.height() } else { bounds.width() };
    if across > SATIN_MOST {
        return None;
    }
    let along = |p: &Point| if level { p.x } else { p.y };
    let n = ring.len();
    let first = (0..n).min_by(|&i, &j| along(&ring[i]).total_cmp(&along(&ring[j])))?;
    let last = (0..n).max_by(|&i, &j| along(&ring[i]).total_cmp(&along(&ring[j])))?;
    let side = |step: usize| {
        let mut side = vec![ring[first]];
        let mut at = first;
        while at != last {
            at = (at + step) % n;
            side.push(ring[at]);
        }
        side
    };
    let (one, other) = (side(1), side(n - 1));
    let onward = |side: &[Point]| side.windows(2).all(|pair| along(&pair[1]) >= along(&pair[0]) - 1e-9);
    if one.len() < 3 || other.len() < 3 || !onward(&one) || !onward(&other) {
        return None;
    }
    Some(Path {
        subpaths: vec![FIT.line(&one, false)?, FIT.line(&other, false)?],
    })
}

/// The two sides of an area that's a ring, where it's narrow enough
/// all the way round for satin (and nowhere too narrow to be sewn):
/// its outer edge and its inner. None, of anything else.
fn around(area: &Area) -> Option<Path> {
    let [piece] = &area.polygons[..] else {
        return None;
    };
    let [hole] = &piece.holes[..] else {
        return None;
    };
    let closed = |ring: &[Point]| polyline::closed(ring);
    let (outer, inner) = (closed(&piece.outer), closed(hole));
    let apart = |from: &[Point], to: &[Point]| {
        let far = from
            .iter()
            .filter_map(|p| polyline::nearest(to, *p).map(|near| near.distance));
        far.fold((f64::INFINITY, 0.0_f64), |(least, most), d| (least.min(d), most.max(d)))
    };
    let (in_least, in_most) = apart(&inner, &outer);
    let (_, out_most) = apart(&outer, &inner);
    if in_least < FEATURE || in_most.max(out_most) > SATIN_MOST {
        return None;
    }
    Some(Path {
        subpaths: vec![FIT.line(&piece.outer, true)?, FIT.line(hole, true)?],
    })
}

/// A line of the eye's as an object: a satin of its width where it's
/// wide enough for one; a running stitch three times over where it's
/// narrower; and sewn once where it's a hair.
pub(super) fn line(path: Path, wide: f64, thread: &Strand) -> Object {
    let stitch = if wide >= SATIN_LINE {
        Stitch::Satin(SatinStitch::of_width(wide))
    } else {
        Stitch::Run(RunStitch {
            length: Some(LINE_STITCH),
            bean: if wide >= TRIPLE_FROM { 3 } else { 1 },
            ..RunStitch::default()
        })
    };
    spooled(Object::new(path, stitch, thread.color), thread)
}

/// The two sides of a closed lid `wide` mm at its middle, thinner to
/// its ends. None, of no line.
fn tapered(lid: &[Point], wide: f64) -> Option<Path> {
    let line = polyline::Measured::new(lid);
    let long = line.length();
    if lid.len() < 3 || long < 1e-6 {
        return None;
    }
    let side = |way: f64| -> Vec<Point> {
        (0..lid.len())
            .map(|i| {
                let along = line.along(i);
                let swell = (std::f64::consts::PI * along / long).sin().max(0.0).powf(0.7);
                let half = wide * (TAPER + (1.0 - TAPER) * swell) / 2.0;
                lid[i] + line.tangent(along).perp() * (way * half)
            })
            .collect()
    };
    Some(Path {
        subpaths: vec![FIT.line(&side(1.0), false)?, FIT.line(&side(-1.0), false)?],
    })
}

/// Lashes along a lid, as one line of thread: out along each lash and
/// back, and along the lid from one to the next. They stand between
/// two places of the lid (shares of its length), as many as are asked
/// or as there's room for, leaning the way the lid goes and bowed;
/// `side`: which side of the lid they grow from, 1 its right as it
/// goes. None, where there's room for none.
fn lashes(lid: &[Point], between: (f64, f64), count: u32, long: f64, side: f64) -> Option<Vec<Point>> {
    let line = polyline::Measured::new(lid);
    let (from, to) = (line.length() * between.0, line.length() * between.1);
    if long < LASH_LEAST || to - from < 1e-6 {
        return None;
    }
    let room = ((to - from) / LASH_APART).floor() as u32 + 1;
    let count = count.min(room);
    if count == 0 {
        return None;
    }
    let root = |nth: u32| match count {
        1 => (from + to) / 2.0,
        _ => from + (to - from) * f64::from(nth) / f64::from(count - 1),
    };
    let mut out: Vec<Point> = Vec::new();
    for nth in 0..count {
        let at = root(nth);
        if nth > 0 {
            // (Along the lid from the lash before.)
            out.extend(line.slice(root(nth - 1), at).into_iter().skip(1));
        } else {
            out.push(line.at(at));
        }
        let (base, way) = (line.at(at), line.tangent(at));
        let outward = way.perp() * side;
        // The middle ones longest; each leans on the way the lid goes.
        let swell = (std::f64::consts::PI * (f64::from(nth) + 0.5) / f64::from(count)).sin();
        let reach = long * (0.75 + 0.25 * swell);
        let tip = base + (outward * 0.87 + way * 0.5).normalized() * reach;
        let bow = base + outward * (reach * 0.55);
        let on = |t: f64| base.lerp(bow, t).lerp(bow.lerp(tip, t), t);
        let lash = [on(1.0 / 3.0), on(2.0 / 3.0), tip];
        out.extend(lash);
        out.extend([lash[1], lash[0], base]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Design, SatinColumn};
    use crate::{checks, plan};

    fn eye(style: EyeStyle, width: f64, height: f64) -> Eye {
        Eye::in_box(style, pt(3.0, -2.0), width, height)
    }

    fn fill(object: &Object) -> bool {
        matches!(object.stitch, Stitch::Fill(_))
    }

    fn satin(object: &Object, column: SatinColumn) -> bool {
        matches!(&object.stitch, Stitch::Satin(satin) if satin.column == column)
    }

    fn beans(object: &Object) -> Option<u32> {
        match &object.stitch {
            Stitch::Run(run) => Some(run.bean),
            _ => None,
        }
    }

    /// What an eye's part covers.
    fn covered(made: &EyeMade, part: EyePart) -> Area {
        made.part(part)
            .and_then(Object::covered)
            .expect("a part that covers cloth")
    }

    fn opening(eye: &Eye) -> Area {
        Area::from_path(&eye.opening(), FillRule::NonZero, 0.01)
    }

    #[test]
    fn each_style_makes_its_own_parts_in_the_order_theyre_sewn() {
        // Cute: dark, with its two lights.
        let cute = eye(EyeStyle::Cute, 12.0, 10.0);
        let made = cute.made();
        assert_eq!(made.keys(), ["pupil", "highlight", "highlight_2"]);
        assert!(made.left_out.is_empty());
        assert_eq!(made.part(EyePart::Pupil).unwrap().thread, cute.pupil_thread.color);
        assert_eq!(
            made.part(EyePart::Highlight).unwrap().thread,
            cute.highlight_thread.color
        );
        // (The dark is the whole opening, with the first light, 3
        // across, cut out of it and sewn there.)
        let whole = opening(&cute);
        let dark = covered(&made, EyePart::Pupil);
        let lit = dark.union(&covered(&made, EyePart::Highlight));
        assert!(
            (lit.area() - whole.area()).abs() < 0.5,
            "{} {}",
            lit.area(),
            whole.area()
        );
        assert!(dark.area() < whole.area() - 3.0);

        // Animal: an iris from lid to lid round its pupil, in a line.
        let animal = eye(EyeStyle::Animal, 12.0, 9.0);
        let made = animal.made();
        assert_eq!(made.keys(), ["iris", "pupil", "outline", "highlight", "highlight_2"]);
        assert_eq!(made.part(EyePart::Iris).unwrap().thread, animal.iris_thread.color);
        assert_eq!(made.part(EyePart::Outline).unwrap().thread, animal.outline_thread.color);

        // Cartoon: its white under all of it.
        let cartoon = eye(EyeStyle::Cartoon, 12.0, 16.0);
        let made = cartoon.made();
        assert_eq!(
            made.keys(),
            ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"]
        );
        assert_eq!(made.part(EyePart::Sclera).unwrap().thread, cartoon.sclera_thread.color);

        // Sleeping: its lashes and its lid, and nothing of an open eye,
        // whatever is asked of it.
        let mut asleep = eye(EyeStyle::Sleeping, 12.0, 4.0);
        assert_eq!(asleep.made().keys(), ["lashes", "lid"]);
        (asleep.sclera, asleep.iris, asleep.pupil, asleep.highlights) = (true, true, true, 2);
        let made = asleep.made();
        assert_eq!(made.keys(), ["lashes", "lid"]);
        assert!(made.left_out.is_empty());
        assert!(
            made.parts
                .iter()
                .all(|(_, object)| object.thread == asleep.outline_thread.color)
        );
        // The four are each unlike the others.
        let styles: Vec<Vec<&str>> = EyeStyle::ALL
            .iter()
            .map(|style| Eye::of(*style).made().keys())
            .collect();
        for (i, one) in styles.iter().enumerate() {
            assert!(!one.is_empty() && !styles[..i].contains(one), "{styles:?}");
        }
    }

    #[test]
    fn the_iris_the_pupil_and_the_highlights_stay_inside_what_shows() {
        // Looking as far to its outer corner and down as it can, with
        // an iris nearly as large as the eye.
        let mut looking = eye(EyeStyle::Cartoon, 20.0, 16.0);
        looking.roundness = 0.3;
        looking.look = pt(1.0, 1.0);
        looking.iris_size = 0.9;
        let made = looking.made();
        let whole = opening(&looking);
        let outside = |inner: &Area, outer: &Area| inner.difference(&outer.offset(0.06)).area();
        let (iris, pupil) = (covered(&made, EyePart::Iris), covered(&made, EyePart::Pupil));
        // (The iris was cut by the lids: it isn't the ellipse it's set as.)
        assert!(
            iris.area() > 10.0 && outside(&iris, &whole) < 1e-3,
            "{}",
            outside(&iris, &whole)
        );
        let r = 0.9 * 8.0;
        assert!(iris.union(&pupil).area() < std::f64::consts::PI * r * r * 0.9);
        assert!(outside(&pupil, &whole) < 1e-3);
        // The lights are on the iris and pupil: those of the same eye
        // with none, where nothing's cut for them.
        let unlit = Eye {
            highlights: 0,
            ..looking.clone()
        }
        .made();
        let dark = covered(&unlit, EyePart::Iris).union(&covered(&unlit, EyePart::Pupil));
        assert!(outside(&pupil, &dark) < 1e-3);
        for part in [EyePart::Highlight, EyePart::Highlight2] {
            let light = covered(&made, part);
            assert!(light.area() > 0.5 && outside(&light, &dark) < 1e-3, "{part:?}");
            assert!(outside(&light, &whole) < 1e-3, "{part:?}");
        }
        // A pupil set larger than its iris is the iris's size.
        looking.look = Point::ZERO;
        looking.pupil_size = 5.0;
        let dark = looking.made();
        assert_eq!(dark.part(EyePart::Iris), None);
        assert!(dark.left_out.contains(&EyePart::Iris));
        assert!(outside(&covered(&dark, EyePart::Pupil), &whole) < 1e-3);
    }

    #[test]
    fn a_small_eye_is_sewn_simpler_and_a_large_one_has_it_all_again() {
        let large = eye(EyeStyle::Cartoon, 20.0, 26.0);
        let all = ["sclera", "iris", "pupil", "outline", "highlight", "highlight_2"];
        assert_eq!(large.made().keys(), all);
        let about = |times: f64| Transform::scale(times, times).about(large.at);

        // A quarter the size, 5 by 6.5: no white, one light.
        let small = large.transformed(about(0.25));
        assert_eq!((small.width, small.height), (5.0, 6.5));
        let made = small.made();
        assert_eq!(made.keys(), ["iris", "pupil", "outline", "highlight"]);
        assert_eq!(made.left_out, [EyePart::Sclera, EyePart::Highlight2]);
        // (With no white, the iris is the whole eye: inside the satin
        // line round it, and a quarter of a millimetre under it.)
        let whole = opening(&small).offset(-(small.outline_width / 2.0 - 0.25));
        let colored = covered(&made, EyePart::Iris).union(&covered(&made, EyePart::Pupil));
        assert!(
            (colored.area() - whole.area()).abs() < 0.3,
            "{} {}",
            colored.area(),
            whole.area()
        );

        // 3 by 3.9: its dark alone.
        let tiny = large.transformed(about(0.15));
        let made = tiny.made();
        assert_eq!(made.keys(), ["pupil"]);
        assert_eq!(made.part(EyePart::Pupil).unwrap().thread, large.pupil_thread.color);
        assert!((covered(&made, EyePart::Pupil).area() - opening(&tiny).area()).abs() < 0.2);
        // Nothing of what it's set as was changed: only its size.
        assert_eq!(
            Eye {
                width: 20.0,
                height: 26.0,
                ..tiny.clone()
            },
            large
        );
        // Made large again, it has everything again.
        let again = tiny.transformed(about(1.0 / 0.15));
        assert!((again.width - 20.0).abs() < 1e-9 && (again.height - 26.0).abs() < 1e-9);
        assert_eq!(again.made().keys(), all);
        assert!(again.made().left_out.is_empty());

        // By each part's own size, not the eye's alone: a large eye
        // whose second light is set small has none, and one whose
        // pupil leaves a hair of iris is dark.
        let mut dim = large.clone();
        dim.highlight_2_size = 0.02;
        assert_eq!(dim.made().left_out, [EyePart::Highlight2]);
        let mut wide = large.clone();
        wide.pupil_size = 0.97;
        assert_eq!(wide.made().left_out, [EyePart::Iris]);
        // Lashes with no room between them are fewer; too short, none.
        let mut lashed = eye(EyeStyle::Cute, 5.0, 6.0);
        (lashed.lashes, lashed.lash_length) = (30, 2.0);
        let few = lashed.made().part(EyePart::Lashes).unwrap().path.clone();
        lashed.lashes = 2;
        let two = lashed.made().part(EyePart::Lashes).unwrap().path.clone();
        let long = |path: &Path| polyline::length(&path.flatten(0.01)[0].points);
        assert!(long(&few) > long(&two) && long(&few) < long(&two) * 4.0);
    }

    #[test]
    fn whats_under_a_large_part_is_cut_back_and_whats_under_a_small_one_isnt() {
        let large = eye(EyeStyle::Cartoon, 20.0, 26.0);
        let made = large.made();
        let (white, iris, pupil) = (
            covered(&made, EyePart::Sclera),
            covered(&made, EyePart::Iris),
            covered(&made, EyePart::Pupil),
        );
        // The white stops a little way under the iris, 7.5 across: it
        // reaches a quarter of a millimetre in, and not to the middle.
        let r = 0.75 * 10.0;
        assert!(!white.contains(large.at));
        assert!(white.contains(large.at + pt(r - 0.15, 0.0)));
        assert!(!white.contains(large.at + pt(r - 0.4, 0.0)));
        assert!(white.intersection(&iris).area() > 5.0);
        // So the iris under its pupil.
        let dark = 0.55 * r;
        assert!(!iris.contains(large.at));
        assert!(iris.contains(large.at + pt(dark - 0.15, 0.0)));
        assert!(!iris.contains(large.at + pt(dark - 0.4, 0.0)));
        // The first highlight, 4.5 across, has what's under it cut back
        // as well, and reaches a little way over it; the second, 2.25
        // across, is sewn over what it's on, with nothing cut for it.
        let (first, second) = (covered(&made, EyePart::Highlight), covered(&made, EyePart::Highlight2));
        let dark = iris.union(&pupil);
        assert!(!dark.contains(first.bounds().center()));
        assert!(dark.intersection(&first).area() > 0.5);
        assert!(dark.contains(second.bounds().center()));
        assert!(second.difference(&dark).area() < 1e-3);

        // A small pupil, 2.1 across, is sewn over an iris that's whole
        // under it.
        let mut small = eye(EyeStyle::Animal, 9.0, 7.0);
        small.pupil_size = 0.3;
        let made = small.made();
        assert_eq!(made.keys()[..2], ["iris", "pupil"]);
        assert!(covered(&made, EyePart::Iris).contains(small.at));
    }

    #[test]
    fn each_part_is_sewn_as_suits_how_wide_it_is() {
        // A dark 3 across is satin between its two sides; one 3.5 across
        // and longer than it's round, too; a round one 6 across, a fill.
        let teddy = eye(EyeStyle::Cute, 3.0, 4.0).made();
        assert!(satin(teddy.part(EyePart::Pupil).unwrap(), SatinColumn::Rails));
        let long = eye(EyeStyle::Cute, 3.5, 6.0).made();
        assert!(satin(long.part(EyePart::Pupil).unwrap(), SatinColumn::Rails));
        let round = eye(EyeStyle::Cute, 6.0, 8.0).made();
        assert!(fill(round.part(EyePart::Pupil).unwrap()));
        let large = eye(EyeStyle::Cute, 12.0, 10.0).made();
        assert!(fill(large.part(EyePart::Pupil).unwrap()));
        assert!(satin(large.part(EyePart::Highlight).unwrap(), SatinColumn::Rails));
        // An iris that's a narrow ring round its pupil is satin round
        // it: its two sides are the ring's two edges.
        let animal = eye(EyeStyle::Animal, 12.0, 9.0).made();
        let ring = animal.part(EyePart::Iris).unwrap();
        assert!(satin(ring, SatinColumn::Rails));
        assert!(ring.path.subpaths.len() == 2 && ring.path.subpaths.iter().all(|side| side.closed));
        // (Its middle is the pupil's, not the ring's.)
        let at = ring.path.tight_bounds().center();
        assert!(ring.covered().is_some_and(|ring| !ring.contains(at)));
        // So is a wider iris round a wider pupil, 4.3 across; and one
        // too wide for satin, and a white with its iris cut out of it,
        // are fills.
        let ring = eye(EyeStyle::Cartoon, 24.0, 32.0).made();
        assert!(satin(ring.part(EyePart::Iris).unwrap(), SatinColumn::Rails));
        let cartoon = eye(EyeStyle::Cartoon, 40.0, 52.0).made();
        assert!(fill(cartoon.part(EyePart::Sclera).unwrap()));
        assert!(fill(cartoon.part(EyePart::Iris).unwrap()));
        assert!(fill(cartoon.part(EyePart::Pupil).unwrap()));

        // The line round it: a satin from 1 mm, a running stitch three
        // times over under it, and once where it's a hair.
        let mut lined = eye(EyeStyle::Animal, 12.0, 9.0);
        let outline = |eye: &Eye| eye.made().part(EyePart::Outline).unwrap().clone();
        lined.outline_width = 1.2;
        assert!(matches!(&outline(&lined).stitch, Stitch::Satin(satin)
            if satin.column == SatinColumn::Centerline && satin.width == 1.2));
        lined.outline_width = 0.6;
        assert_eq!(beans(&outline(&lined)), Some(3));
        lined.outline_width = 0.3;
        assert_eq!(beans(&outline(&lined)), Some(1));
        // A closed lid: a satin thinner to its ends, or a running stitch.
        let mut asleep = eye(EyeStyle::Sleeping, 14.0, 4.0);
        let lid = |eye: &Eye| eye.made().part(EyePart::Lid).unwrap().clone();
        assert!(satin(&lid(&asleep), SatinColumn::Rails));
        let sides = lid(&asleep).path.flatten(0.01);
        let apart = |at: usize| sides[0].points[at].distance(sides[1].points[at]);
        assert!(apart(0) < 0.7 && apart(0) > 0.3, "{}", apart(0));
        asleep.outline_width = 0.6;
        assert_eq!(beans(&lid(&asleep)), Some(3));
        assert_eq!(beans(asleep.made().part(EyePart::Lashes).unwrap()), Some(1));
    }

    #[test]
    fn lashes_grow_from_the_lid_out_and_back_as_one_line() {
        let mut lashed = eye(EyeStyle::Cute, 12.0, 10.0);
        (lashed.lashes, lashed.lash_length) = (4, 2.0);
        let made = lashed.made();
        assert_eq!(made.keys(), ["pupil", "lashes", "highlight", "highlight_2"]);
        let lashes = made.part(EyePart::Lashes).unwrap();
        assert_eq!(lashes.thread, lashed.outline_thread.color);
        let [line] = &lashes.path.flatten(0.01)[..] else {
            panic!("one line of thread")
        };
        // It begins and ends on the lid, and goes out from it four
        // times, about as far as a lash is long.
        let lid = polyline::closed(&lashed.opening().flatten(0.01)[0].points);
        let off = |p: &Point| polyline::nearest(&lid, *p).unwrap().distance;
        assert!(off(&line.points[0]) < 0.05 && off(line.points.last().unwrap()) < 0.05);
        let whole = opening(&lashed);
        let mut tips = 0;
        for trio in line.points.windows(3) {
            // (A tip: as far from the lid as the line goes there, and
            // well off it.)
            if off(&trio[1]) > 0.3 && off(&trio[1]) > off(&trio[0]) + 1e-6 && off(&trio[1]) > off(&trio[2]) + 1e-6 {
                tips += 1;
                assert!(off(&trio[1]) > 1.2 && off(&trio[1]) <= 2.0 + 1e-6, "{}", off(&trio[1]));
                // (Out from the eye, above its middle, toward its outer corner.)
                assert!(!whole.contains(trio[1]) && trio[1].y < lashed.at.y && trio[1].x > lashed.at.x);
            }
        }
        assert_eq!(tips, 4);
        // A closed eye's hang down from its lid.
        let asleep = eye(EyeStyle::Sleeping, 12.0, 4.0);
        let made = asleep.made();
        let low = made.part(EyePart::Lashes).unwrap().path.bounds().max.y;
        assert!(low > asleep.at.y + 2.0 + 1.0, "{low}");
    }

    #[test]
    fn an_eye_moved_turned_flipped_and_resized_is_the_same_eye_there() {
        let cute = eye(EyeStyle::Cute, 12.0, 10.0);
        let box_of = |eye: &Eye| eye.made().part(EyePart::Pupil).unwrap().path.tight_bounds();
        // Moved.
        let moved = cute.transformed(Transform::translate(pt(10.0, 5.0)));
        assert_eq!(moved.at, pt(13.0, 3.0));
        assert!(box_of(&moved).center().distance(pt(13.0, 3.0)) < 1e-6);
        assert!((box_of(&moved).width() - box_of(&cute).width()).abs() < 1e-6);
        // Turned a quarter: as wide as it was tall.
        let turned = cute.transformed(Transform::rotate(std::f64::consts::FRAC_PI_2).about(cute.at));
        assert_eq!(
            (turned.turn, turned.width, turned.height, turned.at),
            (90.0, 12.0, 10.0, cute.at)
        );
        assert!((box_of(&turned).width() - 10.0).abs() < 0.05 && (box_of(&turned).height() - 12.0).abs() < 0.05);
        assert_eq!(turned.made().part(EyePart::Pupil).unwrap().angle, 90.0);
        // Resized, each way by itself.
        let sized = cute.transformed(Transform::scale(2.0, 1.5).about(cute.at));
        assert_eq!((sized.width, sized.height, sized.turn), (24.0, 15.0, 0.0));
        assert!(!sized.flip && !sized.flop);
        // Turned over: flipped, and not turned.
        let over = cute.transformed(Transform::scale(-1.0, 1.0).about(pt(20.0, 0.0)));
        assert_eq!(
            (over.flip, over.flop, over.turn, over.at),
            (true, false, 0.0, pt(37.0, -2.0))
        );
        let under = cute.transformed(Transform::scale(1.0, -1.0).about(cute.at));
        assert_eq!((under.flip, under.flop, under.turn), (false, true, 0.0));
        // The light is the page's: however the eye is turned or
        // flipped, its first highlight is up and to the left of its
        // middle, and its second down and to the right.
        for eye in [&cute, &moved, &turned, &over, &under] {
            let made = eye.made();
            let first = made.part(EyePart::Highlight).unwrap().path.tight_bounds().center();
            let second = made.part(EyePart::Highlight2).unwrap().path.tight_bounds().center();
            assert!(first.x < eye.at.x - 0.5 && first.y < eye.at.y - 0.5, "{eye:?}");
            assert!(second.x > eye.at.x + 0.5 && second.y > eye.at.y + 0.5, "{eye:?}");
        }
        // Looking aside, the eye turned over looks the other way.
        let mut aside = eye(EyeStyle::Cartoon, 16.0, 20.0);
        aside.look = pt(1.0, 0.0);
        let iris = |eye: &Eye| eye.made().part(EyePart::Iris).unwrap().path.tight_bounds().center();
        assert!(iris(&aside).x > aside.at.x + 0.5);
        let mirrored = aside.transformed(Transform::scale(-1.0, 1.0).about(aside.at));
        assert!(iris(&mirrored).x < aside.at.x - 0.5);
    }

    #[test]
    fn an_eye_is_sewn_in_real_stitches_with_nothing_to_tell_of() {
        for style in EyeStyle::ALL {
            for times in [0.5, 1.0, 2.2] {
                let usual = Eye::of(style);
                let eye = usual.transformed(Transform::scale(times, times));
                let mut design = Design::new("eye");
                let made = eye.made();
                assert!(!made.parts.is_empty(), "{style:?} {times}");
                for (_, object) in made.parts {
                    design.add(object);
                }
                let sewn = plan::plan(&design);
                let stats = sewn.stats();
                assert!(stats.stitches > 20, "{style:?} {times}: {}", stats.stitches);
                assert!(sewn.notes.is_empty(), "{style:?} {times}: {:?}", sewn.notes);
                let issues = checks::check(&design, &sewn);
                assert!(issues.is_empty(), "{style:?} {times}: {issues:?}");
                // Twice made, it's the same to the last stitch.
                let mut again = Design::new("eye");
                for (_, object) in eye.made().parts {
                    again.add(object);
                }
                assert_eq!(plan::plan(&again), sewn);
            }
        }
    }

    #[test]
    fn an_eye_is_kept_as_its_set_and_read_with_whats_missing_as_it_comes() {
        let mut eye = eye(EyeStyle::Cartoon, 15.0, 20.0);
        eye.look = pt(0.3, -0.2);
        eye.iris_thread.spool = Some(Spool {
            chart: "Madeira Polyneon".into(),
            number: "1842".into(),
            name: "Blue".into(),
        });
        let kept = serde_json::to_string(&eye).unwrap();
        assert!(kept.contains(r#""style":"cartoon""#) && kept.contains("1842"), "{kept}");
        assert_eq!(serde_json::from_str::<Eye>(&kept).unwrap(), eye);
        // (A part's spool goes with its thread onto its object.)
        assert_eq!(eye.made().part(EyePart::Iris).unwrap().spool, eye.iris_thread.spool);
        let bare: Eye = serde_json::from_str(r#"{"style":"sleeping","width":8.0}"#).unwrap();
        assert_eq!((bare.style, bare.width, bare.height), (EyeStyle::Sleeping, 8.0, 10.0));
        // Whatever it's set as, it's made of what it can be: nothing
        // here is a size, and it's still an eye.
        let wild = Eye {
            width: f64::NAN,
            height: -4.0,
            iris_size: 40.0,
            outline_width: 0.0,
            lashes: 9000,
            ..Eye::of(EyeStyle::Cartoon)
        };
        assert!(!wild.made().parts.is_empty());
        assert_eq!((wild.sound().width, wild.sound().height), (12.0, 1.0));
    }
    #[test]
    fn each_preset_is_an_eye_of_its_own_and_sews_cleanly() {
        let mut seen: Vec<Eye> = Vec::new();
        for preset in EyePreset::ALL {
            let eye = preset.eye(pt(4.0, 6.0));
            assert_eq!((eye.width, eye.height), preset.size(), "{preset:?}");
            assert_eq!((eye.style, eye.at), (preset.style(), pt(4.0, 6.0)), "{preset:?}");
            assert_eq!(EyePreset::of(&eye), Some(preset));
            // (No two alike, at any size.)
            for other in &seen {
                assert_ne!(preset.on(other), *other, "{preset:?}");
            }
            seen.push(eye.clone());
            // Sewn, with nothing to tell of.
            let mut design = Design::new("preset");
            let made = eye.made();
            assert!(!made.parts.is_empty(), "{preset:?}");
            for (_, object) in made.parts {
                design.add(object);
            }
            let sewn = plan::plan(&design);
            assert!(sewn.notes.is_empty(), "{preset:?}: {:?}", sewn.notes);
            let issues = checks::check(&design, &sewn);
            assert!(issues.is_empty(), "{preset:?}: {issues:?}");
            // Put on an eye that's somewhere else, larger and turned,
            // it's that eye, set as the preset.
            let there = Eye {
                at: pt(-20.0, 3.0),
                width: 30.0,
                height: 25.0,
                turn: 30.0,
                flip: true,
                ..Eye::of(EyeStyle::Cartoon)
            };
            let set = preset.on(&there);
            // (A closed eye lower than the open one was.)
            let high = if preset.style().open() { 25.0 } else { 30.0 * 4.5 / 12.0 };
            assert_eq!(
                (set.at, set.width, set.height, set.turn, set.flip),
                (pt(-20.0, 3.0), 30.0, high, 30.0, true)
            );
            assert_eq!(set.style, preset.style());
            assert_eq!(EyePreset::of(&set), Some(preset));
        }
        // The styles that are open have their own kinds of eye: a bear's
        // dark, a dog's in an iris, a cartoon's in its white; and the
        // sleeping ones are shut.
        let styles: Vec<EyeStyle> = EyePreset::ALL.iter().map(|preset| preset.style()).collect();
        for style in EyeStyle::ALL {
            assert!(styles.contains(&style), "{style:?}");
        }
        assert_eq!(EyePreset::TinyTeddyBear.size(), (4.0, 5.0));
        assert_eq!(EyePreset::FriendlyCartoon.style(), EyeStyle::Cartoon);
        assert_eq!(EyePreset::of(&Eye::of(EyeStyle::Cute)), None);
    }

    #[test]
    fn a_closed_eye_is_lower_than_an_open_one_and_as_wide_from_one_to_the_other() {
        // As it comes: a closed eye as wide as an open one, and lower.
        assert_eq!(EyeStyle::Cartoon.usual(), (12.0, 10.0));
        let asleep = Eye::of(EyeStyle::Sleeping);
        assert_eq!((asleep.width, asleep.height), (12.0, 4.5));
        // Closed, an open eye is as wide, and as low as a closed eye is
        // for that width: not a lid as deep as the eye was high.
        let open = Eye {
            width: 24.0,
            height: 20.0,
            ..Eye::of(EyeStyle::Cartoon)
        };
        let closed = open.styled(EyeStyle::Sleeping);
        assert_eq!((closed.width, closed.height), (24.0, 9.0));
        // Open again, it's as high as it was.
        let again = closed.styled(EyeStyle::Cartoon);
        assert_eq!((again.width, again.height), (24.0, 20.0));
        // One open style for another, or a closed one for another: as
        // large as it was.
        assert_eq!(open.styled(EyeStyle::Animal).height, 20.0);
        assert_eq!(closed.styled(EyeStyle::Sleeping).height, 9.0);
        // A closed eye's preset on an open eye likewise.
        let baby = EyePreset::SleepingBaby.on(&open);
        assert_eq!((baby.width, baby.height), (24.0, 9.0));
        // (No lower than an eye can be.)
        let narrow = Eye {
            width: 2.0,
            ..open.clone()
        };
        assert_eq!(narrow.styled(EyeStyle::Sleeping).height, EYE_LEAST);
    }
}
