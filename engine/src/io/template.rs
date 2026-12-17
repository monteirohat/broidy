//! A design's placement template: one page to print at actual size and
//! lay on the cloth, to put the hoop where the design is to be sewn.
//!
//! The page has the design as large as it sews, an outline round it to
//! cut along (the design's own contour a margin away from its stitches,
//! the outside of it alone, or a rounded rectangle), a cross through
//! the design's middle with its arms past the outline, to line up with
//! the marks on the cloth, and rulers as long as the design, to hold a
//! real one against: a printer that fits a page to its paper prints it
//! smaller, and the rulers say so. Where the design doesn't fit the
//! paper there's no page, and what would fit is said ([`Instead`]).
//!
//! [`sheet`] works out where everything is on the page, for a picture
//! of it to be drawn from, and [`Sheet::pdf`] is the file. Like the
//! worksheet's, the page's own words are in English.

use super::Paper;
use super::pdf::{self, Face, Pdf};
use crate::geom::{Area, Point, Polygon, Rect, pt};
use crate::model::Color;
use crate::plan::StitchPlan;

/// The line round the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// The design's own contour, the margin away from its stitches.
    #[default]
    Contour,
    /// A rectangle with rounded corners, the margin away from the
    /// stitches' box.
    Rectangle,
}

/// What a template is made with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Template {
    pub shape: Shape,
    /// How far the outline is from the stitches, mm.
    pub margin: f64,
    pub paper: Paper,
    /// The design in its threads' colors; a grey silhouette otherwise,
    /// for a printer with black alone.
    pub color: bool,
}

impl Template {
    /// The margin a template has at first, mm.
    pub const MARGIN: f64 = 2.0;
    /// The widest margin, mm.
    pub const WIDEST: f64 = 20.0;
    /// The margin's step, mm: what it's set in, and what a narrower
    /// one that fits is worked out to.
    pub const STEP: f64 = 0.5;
}

impl Default for Template {
    fn default() -> Self {
        Template {
            shape: Shape::default(),
            margin: Template::MARGIN,
            paper: Paper::default(),
            color: true,
        }
    }
}

/// Why there's no sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoSheet {
    /// The design has nothing to sew.
    NothingSewn,
    /// The design at its own size, with its outline and the cross, is
    /// larger than the paper, whichever way the page is turned; and
    /// what would fit.
    TooBig(Instead),
}

/// What would fit, where the design with its margin doesn't fit the
/// paper: never the design made smaller, nor spread over more pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Instead {
    /// The same paper with a narrower margin: the widest that fits, in
    /// the margin's steps ([`Template::STEP`]), mm.
    Margin(f64),
    /// The other paper, with the margin asked for.
    Paper(Paper),
    /// The other paper with a narrower margin, the widest that fits
    /// there, mm: the paper asked for doesn't take the design at any.
    PaperAndMargin(Paper, f64),
    /// Neither paper, at any margin.
    Neither,
}

/// A paper's name, as it's said.
pub fn paper_name(paper: Paper) -> &'static str {
    match paper {
        Paper::A4 => "A4",
        Paper::Letter => "Letter",
    }
}

impl std::fmt::Display for Instead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Instead::Margin(margin) => write!(f, "It fits with a margin of {} mm.", super::num(margin)),
            Instead::Paper(paper) => write!(f, "It fits on {}.", paper_name(paper)),
            Instead::PaperAndMargin(paper, margin) => write!(
                f,
                "It fits on {} with a margin of {} mm.",
                paper_name(paper),
                super::num(margin)
            ),
            Instead::Neither => f.write_str("It's larger than A4 and Letter at any margin."),
        }
    }
}

impl std::fmt::Display for NoSheet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoSheet::NothingSewn => f.write_str("There's nothing in the design to sew."),
            NoSheet::TooBig(instead) => write!(f, "The design at its own size doesn't fit the page. {instead}"),
        }
    }
}

/// Which edge of the page a ruler is along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Left,
}

/// A ruler on the page: as long as the design is wide (along the top)
/// or tall (down the left), beginning level with the design's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruler {
    pub side: Side,
    /// Its zero, on the page.
    pub from: Point,
    /// Its length, mm.
    pub length: f64,
}

/// A mark of a ruler: one for each millimetre, longer at the fives and
/// the tens, the tens with their number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    pub from: Point,
    pub to: Point,
    pub number: Option<u32>,
}

impl Ruler {
    /// The ruler's own line, from its zero to its end.
    pub fn line(&self) -> (Point, Point) {
        (self.from, self.from + self.along() * self.length)
    }

    fn along(&self) -> Point {
        match self.side {
            Side::Top => pt(1.0, 0.0),
            Side::Left => pt(0.0, 1.0),
        }
    }

    /// Its marks, which stand away from the design.
    pub fn ticks(&self) -> Vec<Tick> {
        let away = match self.side {
            Side::Top => pt(0.0, -1.0),
            Side::Left => pt(-1.0, 0.0),
        };
        (0..=(self.length + 1e-6).floor() as u32)
            .map(|mm| {
                let long = match mm {
                    mm if mm % 10 == 0 => 3.5,
                    mm if mm % 5 == 0 => 2.5,
                    _ => 1.5,
                };
                let from = self.from + self.along() * f64::from(mm);
                Tick {
                    from,
                    to: from + away * long,
                    number: (mm % 10 == 0).then_some(mm),
                }
            })
            .collect()
    }
}

/// A template laid out: where everything is on its page, in the page's
/// millimetres from its top left corner, a millimetre of the cloth
/// being a millimetre of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The page, so wide and tall: the paper on its side when `turned`.
    pub page: (f64, f64),
    /// The paper is on its side, the design not fitting it upright.
    pub turned: bool,
    /// What's added to a place of the cloth for its place on the page.
    pub shift: Point,
    /// The stitches' box.
    pub design: Rect,
    /// The line round the design: closed rings, one round each piece
    /// that can be cut out, none in a hole of another.
    pub outline: Vec<Vec<Point>>,
    /// The design in its threads' colors, or as `body` in grey.
    pub color: bool,
    /// The design's silhouette, closed rings, the ones inside another
    /// being holes: what's drawn where it isn't in color, and empty
    /// where it is.
    pub body: Vec<Vec<Point>>,
    /// The design's middle, where the cross's lines meet.
    pub centre: Point,
    /// The cross: a line across and one down, through the middle, each
    /// past the outline at both ends.
    pub cross: [(Point, Point); 2],
    /// The rulers: along the top and down the left, or one of them
    /// where there's no room for both.
    pub rulers: Vec<Ruler>,
    /// The design's name, at the head of the page.
    pub name: String,
    /// The line under the name: the design's size and its outline.
    pub facts: String,
    /// The line at the foot: how it's to be printed.
    pub foot: String,
}

/// The page's edge, kept clear: a printer leaves a few millimetres.
const EDGE: f64 = 10.0;
/// The room the name and the line under it take.
const HEAD: f64 = 12.0;
/// The room the line at the foot takes.
const FOOT: f64 = 6.0;
/// The room a ruler takes, with its numbers.
const RULER: f64 = 9.0;
/// How far the cross's arms go past the outline.
const ARM: f64 = 5.0;
/// How wide a stitch is taken to lie on the cloth, for the silhouette.
const THREAD: f64 = 0.6;

const NAME: f64 = 12.0;
const SMALL: f64 = 8.5;
const FIGURES: f64 = 6.0;
const INK: Color = Color::rgb(17, 17, 17);
const QUIET: Color = Color::rgb(102, 102, 102);
const GREY: Color = Color::rgb(190, 190, 190);

/// The cloth a plan's stitches cover, each a thread wide: what the
/// contour goes round, and the design in grey. It's the long part of
/// laying a sheet out, and the same whatever the template's choices:
/// worked out once for a plan, it serves them all ([`sheet_of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Silhouette(Area);

impl Silhouette {
    pub fn of(plan: &StitchPlan) -> Silhouette {
        let mut parts: Vec<Area> = plan
            .runs()
            .filter(|run| run.points.len() >= 2)
            .map(|run| Area::stroke(&[(run.points.clone(), false)], THREAD))
            .collect();
        // (Joined two by two: one by one, each is joined to all before it.)
        while parts.len() > 1 {
            parts = parts
                .chunks(2)
                .map(|pair| match pair {
                    [one, other] => one.union(other),
                    _ => pair[0].clone(),
                })
                .collect();
        }
        Silhouette(parts.pop().unwrap_or_else(Area::empty))
    }
}

/// Words of the sheet: where they begin, on the line they stand on, how
/// large they are, in points, and whether they're the heading's.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub at: Point,
    pub size: f64,
    pub heading: bool,
    pub words: String,
}

/// The template of a plan, laid out on its page; or why there's none.
///
/// The paper is upright where the design fits it so, and on its side
/// where it doesn't; a design that fits neither way with both rulers
/// has one of them alone, and one that still doesn't fit has no sheet:
/// it's never made smaller, nor spread over more pages, and what would
/// fit is said instead ([`Instead`]).
pub fn sheet(plan: &StitchPlan, template: &Template) -> Result<Sheet, NoSheet> {
    // (A rectangle round a design in color needs no silhouette.)
    let body = if template.shape == Shape::Contour || !template.color {
        Silhouette::of(plan)
    } else {
        Silhouette(Area::empty())
    };
    sheet_of(plan, &body, template)
}

/// The template of a plan ([`sheet`]) whose silhouette is worked out
/// already.
pub fn sheet_of(plan: &StitchPlan, body: &Silhouette, template: &Template) -> Result<Sheet, NoSheet> {
    let stitched = plan.bounds();
    if plan.is_empty() || stitched.is_empty() {
        return Err(NoSheet::NothingSewn);
    }
    let Silhouette(body) = body;
    let margin = if template.margin.is_finite() {
        template.margin.clamp(0.0, Template::WIDEST)
    } else {
        Template::MARGIN
    };
    let outline = outline_of(body, stitched, template.shape, margin);
    let content = reach(stitched, &outline);
    let (wide, tall) = size(template.paper);
    let Some(Placed {
        turned,
        top,
        left,
        room,
    }) = placed(content, template.paper)
    else {
        let reach_at = |margin: f64| reach(stitched, &outline_of(body, stitched, template.shape, margin));
        return Err(NoSheet::TooBig(instead(reach_at, content, margin, template.paper)));
    };
    // Up against the rulers, which begin level with the design: what's
    // cut away is one corner of the paper.
    let shift = room.min - content.min;
    let moved = |ring: &Vec<Point>| ring.iter().map(|&p| p + shift).collect::<Vec<Point>>();
    let design = Rect::new(stitched.min + shift, stitched.max + shift);
    let centre = design.center();
    let (from, to) = (content.min + shift, content.max + shift);
    let mut rulers = Vec::new();
    if top {
        rulers.push(Ruler {
            side: Side::Top,
            from: pt(design.min.x, room.min.y - 1.0),
            length: design.width(),
        });
    }
    if left {
        rulers.push(Ruler {
            side: Side::Left,
            from: pt(room.min.x - 1.0, design.min.y),
            length: design.height(),
        });
    }
    let tenth = |v: f64| super::num((v * 10.0).round() / 10.0);
    Ok(Sheet {
        page: if turned { (tall, wide) } else { (wide, tall) },
        turned,
        shift,
        design,
        outline: outline.iter().map(moved).collect(),
        color: template.color,
        body: if template.color {
            Vec::new()
        } else {
            body.rings().map(|ring| moved(&thinned(ring))).collect()
        },
        centre,
        cross: [
            (pt(from.x, centre.y), pt(to.x, centre.y)),
            (pt(centre.x, from.y), pt(centre.x, to.y)),
        ],
        rulers,
        name: if plan.name.is_empty() {
            "Untitled".into()
        } else {
            plan.name.clone()
        },
        facts: format!(
            "Design {} × {} mm  ·  {} {} mm from the stitches",
            tenth(stitched.width()),
            tenth(stitched.height()),
            match template.shape {
                Shape::Contour => "Contour",
                Shape::Rectangle => "Rectangle",
            },
            tenth(margin),
        ),
        foot: "Print at actual size (100%, no fitting to the page), then hold a ruler against the ones printed here."
            .into(),
    })
}

/// The template of a plan as a PDF of one page; or why there's none.
pub fn template_pdf(plan: &StitchPlan, template: &Template) -> Result<Vec<u8>, NoSheet> {
    Ok(sheet(plan, template)?.pdf(plan))
}

/// The line round the design, closed rings, the margin away from its
/// stitches: the contour of `body`, the design's silhouette, or a
/// rectangle round the stitches' box.
///
/// It's a line to cut along, and only what can be cut is drawn: the
/// outside of each piece of the contour. The paper is laid on the cloth
/// whole, so a piece's holes aren't cut out (the cross's lines meet in
/// the hole of a ring, and cut away they'd be gone); and a piece in a
/// hole, the dot in an O, is on paper that's kept, so it has no line of
/// its own either. Pieces apart are cut round each.
fn outline_of(body: &Area, stitched: Rect, shape: Shape, margin: f64) -> Vec<Vec<Point>> {
    match shape {
        Shape::Contour => {
            let grown = margin - THREAD / 2.0;
            let offset;
            let round = if grown > 1e-6 {
                offset = body.offset(grown);
                &offset
            } else {
                body
            };
            outermost(round).map(|polygon| thinned(&polygon.outer)).collect()
        }
        Shape::Rectangle => vec![rounded(stitched.inflated(margin), margin.max(3.0))],
    }
}

/// What would fit where the design doesn't at `margin` on `paper`,
/// `content` being what it needs room for there, and `reach_at` what
/// it needs at another margin (the line round it being worked out
/// again for each, and the room it takes growing with the margin): a
/// narrower margin on the same paper first, the widest in the margin's
/// steps; then the other paper at that margin, or at the widest
/// narrower one that fits there; or neither.
fn instead(reach_at: impl Fn(f64) -> Rect, content: Rect, margin: f64, paper: Paper) -> Instead {
    let other = match paper {
        Paper::A4 => Paper::Letter,
        Paper::Letter => Paper::A4,
    };
    // The steps narrower than the margin asked for, each worked out
    // once whichever paper it's tried on.
    let narrower = (margin / Template::STEP - 1e-9).ceil().max(0.0) as usize;
    let mut known: Vec<Option<Rect>> = vec![None; narrower];
    let mut fits = |step: usize, paper: Paper| {
        let content = *known[step].get_or_insert_with(|| reach_at(step as f64 * Template::STEP));
        placed(content, paper).is_some()
    };
    // The widest step that fits a paper, by halves: the narrower the
    // margin, the less room it takes.
    let mut widest = |paper: Paper| {
        if narrower == 0 || !fits(0, paper) {
            return None;
        }
        let (mut fitting, mut not) = (0, narrower);
        while not - fitting > 1 {
            let middle = (fitting + not) / 2;
            if fits(middle, paper) {
                fitting = middle;
            } else {
                not = middle;
            }
        }
        Some(fitting as f64 * Template::STEP)
    };
    if let Some(fitting) = widest(paper) {
        Instead::Margin(fitting)
    } else if placed(content, other).is_some() {
        Instead::Paper(other)
    } else if let Some(fitting) = widest(other) {
        Instead::PaperAndMargin(other, fitting)
    } else {
        Instead::Neither
    }
}

/// The pieces of an area that aren't in a hole of another.
fn outermost(area: &Area) -> impl Iterator<Item = &Polygon> {
    let polygons = &area.polygons;
    polygons.iter().enumerate().filter_map(move |(i, piece)| {
        let (bounds, &at) = (piece.bounds(), piece.outer.first()?);
        // (Pieces never cross: one is in another where any point of its
        // edge is.)
        let inside = |(j, other): (usize, &Polygon)| {
            j != i && !other.holes.is_empty() && other.bounds().contains_rect(&bounds) && other.encloses(at)
        };
        (!polygons.iter().enumerate().any(inside)).then_some(piece)
    })
}

/// What a sheet needs room for: the stitches and the line round them,
/// with the cross's arms past it.
fn reach(stitched: Rect, outline: &[Vec<Point>]) -> Rect {
    (outline.iter())
        .fold(stitched, |around, ring| around.union(Rect::of(ring)))
        .inflated(ARM)
}

/// The paper, so wide and tall upright, mm.
fn size(paper: Paper) -> (f64, f64) {
    match paper {
        Paper::A4 => (210.0, 297.0),
        Paper::Letter => (215.9, 279.4),
    }
}

/// How a sheet is laid on its paper: on its side or not, which rulers
/// it has, and the room left for the design.
struct Placed {
    turned: bool,
    top: bool,
    left: bool,
    room: Rect,
}

/// Where what's so large goes on the paper: upright with both rulers,
/// on its side, then with one ruler alone. None: it fits no way.
fn placed(content: Rect, paper: Paper) -> Option<Placed> {
    let (wide, tall) = size(paper);
    let tries = [
        (false, true, true),
        (true, true, true),
        (false, false, true),
        (false, true, false),
        (true, false, true),
        (true, true, false),
    ];
    tries.into_iter().find_map(|(turned, top, left)| {
        let page = if turned { (tall, wide) } else { (wide, tall) };
        let room = Rect::new(
            pt(
                EDGE + if left { RULER } else { 0.0 },
                EDGE + HEAD + if top { RULER } else { 0.0 },
            ),
            pt(page.0 - EDGE, page.1 - EDGE - FOOT),
        );
        (content.width() <= room.width() && content.height() <= room.height()).then_some(Placed {
            turned,
            top,
            left,
            room,
        })
    })
}

impl Sheet {
    /// The sheet as a PDF of one page, of the plan it was laid out for.
    pub fn pdf(&self, plan: &StitchPlan) -> Vec<u8> {
        let mut pdf = Pdf::new(&self.name, self.page);
        if self.color {
            pdf.stitches(plan, Point::ZERO, (self.shift.x, self.shift.y), 1.0);
        } else {
            pdf.filled(&self.body, GREY);
        }
        for ring in &self.outline {
            pdf.outline(ring, true, INK, 0.25, Some((2.0, 1.2)));
        }
        for (from, to) in self.cross {
            pdf.line((from.x, from.y), (to.x, to.y), INK, 0.2);
        }
        for ruler in &self.rulers {
            let (from, to) = ruler.line();
            pdf.line((from.x, from.y), (to.x, to.y), INK, 0.2);
            for tick in ruler.ticks() {
                pdf.line((tick.from.x, tick.from.y), (tick.to.x, tick.to.y), INK, 0.15);
                let Some(number) = tick.number else { continue };
                let said = number.to_string();
                let at = Sheet::number_at(ruler, &tick, pdf::width(&said, FIGURES));
                pdf.words((at.x, at.y), Face::Regular, FIGURES, QUIET, &said);
            }
        }
        for said in self.said() {
            let (face, ink) = if said.heading {
                (Face::Bold, INK)
            } else {
                (Face::Regular, QUIET)
            };
            pdf.words((said.at.x, said.at.y), face, said.size, ink, &said.words);
        }
        pdf.finish()
    }

    /// The sheet's words where they're printed: the name, the line
    /// under it and the line at the foot, each cut short where it's
    /// longer than the page is wide.
    pub fn said(&self) -> [Said; 3] {
        let wide = self.page.0 - 2.0 * EDGE;
        let said = |down: f64, size: f64, heading: bool, words: &str| Said {
            at: pt(EDGE, down),
            size,
            heading,
            words: pdf::fitted(words, size, wide),
        };
        [
            said(EDGE + 4.5, NAME, true, &self.name),
            said(EDGE + 9.5, SMALL, false, &self.facts),
            said(self.page.1 - EDGE, SMALL, false, &self.foot),
        ]
    }

    /// How large a ruler's numbers are, in points; and where one
    /// begins, on the line it stands on, by how wide it is, mm.
    pub const FIGURES: f64 = FIGURES;

    pub fn number_at(ruler: &Ruler, tick: &Tick, wide: f64) -> Point {
        match ruler.side {
            Side::Top => pt(tick.to.x - wide / 2.0, tick.to.y - 0.7),
            Side::Left => pt(tick.to.x - 0.6 - wide, tick.to.y + 0.75),
        }
    }
}

/// A ring with the points it doesn't need left out: a rounded line is
/// worked out far finer than a printer draws.
fn thinned(ring: &[Point]) -> Vec<Point> {
    crate::geom::polyline::simplify(ring, 0.02)
}

/// A box's line with its corners rounded.
fn rounded(around: Rect, radius: f64) -> Vec<Point> {
    const STEPS: usize = 8;
    let radius = radius.min(around.width() / 2.0).min(around.height() / 2.0).max(0.0);
    let corners = [
        (pt(around.max.x - radius, around.min.y + radius), -90.0_f64),
        (pt(around.max.x - radius, around.max.y - radius), 0.0),
        (pt(around.min.x + radius, around.max.y - radius), 90.0),
        (pt(around.min.x + radius, around.min.y + radius), 180.0),
    ];
    let mut ring = Vec::with_capacity(4 * (STEPS + 1));
    for (middle, from) in corners {
        for step in 0..=STEPS {
            let angle = (from + 90.0 * step as f64 / STEPS as f64).to_radians();
            ring.push(middle + pt(angle.cos(), angle.sin()) * radius);
        }
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::testing::sample;
    use crate::geom::Path;
    use crate::model::{Design, Object, RunStitch, Stitch};

    /// A box so wide and tall sewn round with a run.
    fn boxed(wide: f64, tall: f64) -> StitchPlan {
        let mut design = Design::new("Box");
        design.add(Object::new(
            Path::rect(Rect::new(pt(0.0, 0.0), pt(wide, tall))),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
        crate::plan::plan(&design)
    }

    fn far(p: Point, a: Point, b: Point) -> f64 {
        let along = b - a;
        let length = along.x * along.x + along.y * along.y;
        let t = if length > 0.0 {
            (((p.x - a.x) * along.x + (p.y - a.y) * along.y) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(a + along * t)
    }

    fn sides(ring: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
        (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
    }

    fn inside(ring: &[Point], p: Point) -> bool {
        sides(ring)
            .filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x))
            .count()
            % 2
            == 1
    }

    #[test]
    fn the_contour_keeps_the_margin_from_every_stitch() {
        let plan = sample();
        for margin in [2.0, 5.0] {
            let sheet = sheet(
                &plan,
                &Template {
                    margin,
                    ..Template::default()
                },
            )
            .unwrap();
            assert!(!sheet.outline.is_empty());
            // Every stitch is within the line, and no nearer to it than
            // the margin.
            for run in plan.runs() {
                for &stitch in &run.points {
                    let at = stitch + sheet.shift;
                    assert!(sheet.outline.iter().any(|ring| inside(ring, at)), "{stitch:?}");
                    let nearest = sheet
                        .outline
                        .iter()
                        .flat_map(|ring| sides(ring))
                        .map(|(a, b)| far(at, a, b))
                        .fold(f64::INFINITY, f64::min);
                    assert!(nearest >= margin - 0.05, "{stitch:?} is {nearest} from the line");
                }
            }
            // And the line is no further from the stitches than it: it
            // follows the design, it isn't a box round it.
            let stitches: Vec<(Point, Point)> = plan
                .runs()
                .flat_map(|run| run.points.windows(2).map(|pair| (pair[0], pair[1])))
                .collect();
            for &corner in sheet.outline.iter().flatten() {
                let nearest = stitches
                    .iter()
                    .map(|&(a, b)| far(corner - sheet.shift, a, b))
                    .fold(f64::INFINITY, f64::min);
                assert!(nearest <= margin + 0.2, "the line is {nearest} from the stitches");
            }
        }
        // The sample's parts are apart: each has a line of its own with
        // a small margin, and one line holds them all with a wide one.
        let lines = |margin: f64| {
            sheet(
                &plan,
                &Template {
                    margin,
                    ..Template::default()
                },
            )
            .unwrap()
            .outline
            .len()
        };
        assert!(lines(1.0) > 1, "{}", lines(1.0));
        assert_eq!(lines(12.0), 1);
        // The rectangle is one line, the margin from the stitches' box,
        // with its corners rounded.
        let sheet = sheet(
            &plan,
            &Template {
                shape: Shape::Rectangle,
                margin: 4.0,
                ..Template::default()
            },
        )
        .unwrap();
        assert_eq!(sheet.outline.len(), 1);
        let around = Rect::of(&sheet.outline[0]);
        let meant = sheet.design.inflated(4.0);
        assert!(around.min.distance(meant.min) < 1e-6 && around.max.distance(meant.max) < 1e-6);
        assert!(sheet.outline[0].iter().all(|p| p.distance(meant.min) > 1.0));
        assert!(sheet.facts.contains("Rectangle 4 mm"), "{}", sheet.facts);
        // The design is as large on the page as it sews.
        assert!((sheet.design.width() - plan.bounds().width()).abs() < 1e-9);
        assert!((sheet.design.min - plan.bounds().min).distance(sheet.shift) < 1e-9);
    }

    /// Rings sewn round with a run, each about a middle and so wide.
    fn rings(rings: &[(Point, f64)]) -> StitchPlan {
        let mut design = Design::new("Rings");
        for &(middle, radius) in rings {
            design.add(Object::new(
                Path::circle(middle, radius),
                Stitch::Run(RunStitch::default()),
                Color::BLACK,
            ));
        }
        crate::plan::plan(&design)
    }

    #[test]
    fn a_hole_and_what_is_in_it_have_no_line_to_cut() {
        let contour = |plan: &StitchPlan| sheet(plan, &Template::default()).unwrap();
        // A ring with a dot in its middle, as an O with something in it:
        // the paper is cut along the outside alone. The ring's hole has
        // no line, and the dot in it none of its own either.
        let middle = pt(0.0, 0.0);
        let dotted = contour(&rings(&[(middle, 25.0), (middle, 3.0)]));
        assert_eq!(dotted.outline.len(), 1, "{} lines", dotted.outline.len());
        // The one there is goes round the outside, the margin away.
        let at = middle + dotted.shift;
        for &point in &dotted.outline[0] {
            assert!((point.distance(at) - 27.0).abs() < 0.2, "{}", point.distance(at));
        }
        // A ring in a ring with a dot in that: still the outside alone.
        let nested = contour(&rings(&[(middle, 40.0), (middle, 20.0), (middle, 3.0)]));
        assert_eq!(nested.outline.len(), 1, "{} lines", nested.outline.len());
        // With the margin so wide the ring's hole closes up, one line as
        // before.
        let wide = Template {
            margin: 20.0,
            ..Template::default()
        };
        assert_eq!(
            sheet(&rings(&[(middle, 25.0), (middle, 3.0)]), &wide)
                .unwrap()
                .outline
                .len(),
            1
        );
        // In black alone the design is drawn whole, its ring's hole and
        // the dot in it as they are; the line round it is the same.
        let grey = Template {
            color: false,
            ..Template::default()
        };
        let drawn = sheet(&rings(&[(middle, 25.0), (middle, 3.0)]), &grey).unwrap();
        assert_eq!(drawn.outline, dotted.outline);
        assert!(drawn.body.len() >= 3, "{} rings", drawn.body.len());
    }

    #[test]
    fn pieces_apart_keep_a_line_each() {
        let contour = |plan: &StitchPlan| sheet(plan, &Template::default()).unwrap();
        // Side by side.
        let apart = contour(&rings(&[(pt(0.0, 0.0), 10.0), (pt(40.0, 0.0), 10.0)]));
        assert_eq!(apart.outline.len(), 2);
        // A dot in the mouth of a C is inside the C's box, but not in a
        // hole of it: it's cut round as a piece of its own.
        let mut design = Design::new("C");
        let arc: Vec<Point> = (0..=50)
            .map(|step| {
                let turn = (30.0 + 300.0 * f64::from(step) / 50.0).to_radians();
                pt(turn.cos(), turn.sin()) * 20.0
            })
            .collect();
        for path in [Path::polyline(&arc, false), Path::circle(pt(0.0, 0.0), 3.0)] {
            design.add(Object::new(path, Stitch::Run(RunStitch::default()), Color::BLACK));
        }
        let mouth = contour(&crate::plan::plan(&design));
        assert_eq!(mouth.outline.len(), 2);
        // And a ring and a dot beside it, not in it.
        let beside = contour(&rings(&[(pt(0.0, 0.0), 25.0), (pt(40.0, 0.0), 3.0)]));
        assert_eq!(beside.outline.len(), 2);
    }

    #[test]
    fn the_cross_is_at_the_designs_middle_and_goes_past_the_outline() {
        let plan = sample();
        for shape in [Shape::Contour, Shape::Rectangle] {
            let sheet = sheet(
                &plan,
                &Template {
                    shape,
                    ..Template::default()
                },
            )
            .unwrap();
            assert!(sheet.centre.distance(plan.bounds().center() + sheet.shift) < 1e-9);
            let around = sheet
                .outline
                .iter()
                .fold(Rect::EMPTY, |around, ring| around.union(Rect::of(ring)));
            let [(left, right), (up, down)] = sheet.cross;
            // One line across and one down, both through the middle.
            assert!(left.y == sheet.centre.y && right.y == sheet.centre.y);
            assert!(up.x == sheet.centre.x && down.x == sheet.centre.x);
            // Each end is past the outline, and on the page.
            assert!(left.x < around.min.x - 3.0 && right.x > around.max.x + 3.0);
            assert!(up.y < around.min.y - 3.0 && down.y > around.max.y + 3.0);
            let page = Rect::new(pt(5.0, 5.0), pt(sheet.page.0 - 5.0, sheet.page.1 - 5.0));
            for end in [left, right, up, down] {
                assert!(page.contains(end), "{end:?}");
            }
        }
    }

    #[test]
    fn the_rulers_are_as_long_as_the_design() {
        let plan = sample();
        let sheet = sheet(&plan, &Template::default()).unwrap();
        assert_eq!(sheet.page, (210.0, 297.0));
        assert!(!sheet.turned);
        let [top, left] = sheet.rulers[..] else {
            panic!("{:?}", sheet.rulers)
        };
        // Along the top from the design's left edge to its right, and
        // down the left from its top to its bottom.
        assert_eq!(top.side, Side::Top);
        assert!((top.from.x - sheet.design.min.x).abs() < 1e-9 && top.from.y < sheet.design.min.y);
        assert!((top.length - plan.bounds().width()).abs() < 1e-9);
        assert_eq!(left.side, Side::Left);
        assert!((left.from.y - sheet.design.min.y).abs() < 1e-9 && left.from.x < sheet.design.min.x);
        assert!((left.length - plan.bounds().height()).abs() < 1e-9);
        // A mark each millimetre, a millimetre apart on the page, the
        // tens numbered; and they stand away from the design.
        let ticks = top.ticks();
        assert_eq!(ticks.len(), top.length.floor() as usize + 1);
        assert!(
            ticks
                .windows(2)
                .all(|pair| (pair[1].from.x - pair[0].from.x - 1.0).abs() < 1e-9)
        );
        assert_eq!(ticks[0].number, Some(0));
        assert_eq!(ticks[10].number, Some(10));
        assert!(ticks[1].number.is_none() && ticks[5].number.is_none());
        assert!(ticks.iter().all(|tick| tick.to.y < tick.from.y && tick.to.y > 10.0));
        assert!(
            left.ticks()
                .iter()
                .all(|tick| tick.to.x < tick.from.x && tick.to.x > 10.0)
        );
        // Neither is in the way of the cross.
        assert!(top.from.y < sheet.cross[1].0.y && left.from.x < sheet.cross[0].0.x);
    }

    #[test]
    fn the_page_turns_then_a_ruler_goes_then_it_doesnt_fit() {
        let laid = |wide: f64, tall: f64, paper: Paper| {
            sheet(
                &boxed(wide, tall),
                &Template {
                    paper,
                    ..Template::default()
                },
            )
        };
        let sides = |sheet: &Sheet| sheet.rulers.iter().map(|ruler| ruler.side).collect::<Vec<Side>>();
        // Upright, with both rulers.
        let small = laid(100.0, 100.0, Paper::A4).unwrap();
        assert!(!small.turned && small.page == (210.0, 297.0));
        assert_eq!(sides(&small), [Side::Top, Side::Left]);
        // Too wide for the page upright: the page is on its side.
        let wide = laid(200.0, 100.0, Paper::A4).unwrap();
        assert!(wide.turned && wide.page == (297.0, 210.0));
        assert_eq!(sides(&wide), [Side::Top, Side::Left]);
        // Too tall with the ruler above it, either way up: that ruler
        // goes, and the one down the left stays.
        let tall = laid(150.0, 240.0, Paper::A4).unwrap();
        assert!(!tall.turned);
        assert_eq!(sides(&tall), [Side::Left]);
        // Too wide with the ruler beside it: that one goes.
        let broad = laid(172.0, 190.0, Paper::A4).unwrap();
        assert!(!broad.turned);
        assert_eq!(sides(&broad), [Side::Top]);
        // Everything is on the page, clear of its edge, in all four.
        for sheet in [&small, &wide, &tall, &broad] {
            let page = Rect::new(pt(9.0, 9.0), pt(sheet.page.0 - 9.0, sheet.page.1 - 9.0));
            let drawn = sheet
                .outline
                .iter()
                .flatten()
                .copied()
                .chain(sheet.cross.iter().flat_map(|&(from, to)| [from, to]))
                .chain(sheet.rulers.iter().flat_map(|ruler| [ruler.line().0, ruler.line().1]));
            for point in drawn {
                assert!(page.contains(point), "{point:?} on {:?}", sheet.page);
            }
        }
        // Larger than the paper: no sheet, and nothing made smaller.
        assert_eq!(laid(300.0, 300.0, Paper::A4), Err(NoSheet::TooBig(Instead::Neither)));
        assert_eq!(laid(160.0, 260.0, Paper::A4), Err(NoSheet::TooBig(Instead::Neither)));
        // Letter is wider and shorter than A4.
        assert_eq!(laid(100.0, 100.0, Paper::Letter).unwrap().page, (215.9, 279.4));
        assert_eq!(sides(&laid(150.0, 225.0, Paper::Letter).unwrap()), [Side::Left]);
        assert_eq!(sides(&laid(150.0, 225.0, Paper::A4).unwrap()), [Side::Top, Side::Left]);
    }

    /// A box so wide and tall on a paper, its line a margin from it.
    fn laid(wide: f64, tall: f64, shape: Shape, paper: Paper, margin: f64) -> Result<Sheet, NoSheet> {
        sheet(
            &boxed(wide, tall),
            &Template {
                shape,
                margin,
                paper,
                ..Template::default()
            },
        )
    }

    #[test]
    fn where_it_doesnt_fit_the_widest_margin_that_does_is_said() {
        // 157.4 × 200 mm on A4 is upright with the ruler down the left
        // gone, 190 mm across for the design, its margin either side and
        // the cross's arms past it (5 mm each): a margin of 11.3 mm at
        // most, 11 in the margin's steps.
        for shape in [Shape::Contour, Shape::Rectangle] {
            let at = |margin: f64| laid(157.4, 200.0, shape, Paper::A4, margin);
            for asked in [20.0, 15.0, 11.5, 11.4] {
                assert_eq!(
                    at(asked),
                    Err(NoSheet::TooBig(Instead::Margin(11.0))),
                    "{shape:?} {asked}"
                );
            }
            // And with that, it fits.
            let sides: Vec<Side> = at(11.0).unwrap().rulers.iter().map(|ruler| ruler.side).collect();
            assert_eq!(sides, [Side::Top], "{shape:?}");
        }
        // A narrower margin on the paper asked for comes before the
        // other paper, which may not be to hand: 176.6 × 165 mm fits A4
        // at a margin of 1.5 mm, though Letter at 2.
        let both = |paper: Paper, margin: f64| laid(176.6, 165.0, Shape::Contour, paper, margin);
        assert_eq!(both(Paper::A4, 2.0), Err(NoSheet::TooBig(Instead::Margin(1.5))));
        assert!(both(Paper::A4, 1.5).is_ok() && both(Paper::Letter, 2.0).is_ok());
    }

    #[test]
    fn where_no_margin_fits_the_paper_the_other_paper_is_said() {
        // Letter is wider than A4: 181 × 165 mm is too wide for A4
        // upright and too tall for it on its side, at any margin, and
        // fits Letter at the margin asked for.
        assert_eq!(
            laid(181.0, 165.0, Shape::Contour, Paper::A4, 2.0),
            Err(NoSheet::TooBig(Instead::Paper(Paper::Letter)))
        );
        assert!(laid(181.0, 165.0, Shape::Contour, Paper::Letter, 2.0).is_ok());
        // A4 is taller than Letter.
        assert_eq!(
            laid(150.0, 240.0, Shape::Rectangle, Paper::Letter, 2.0),
            Err(NoSheet::TooBig(Instead::Paper(Paper::A4)))
        );
        assert!(laid(150.0, 240.0, Shape::Rectangle, Paper::A4, 2.0).is_ok());
        // 184 × 165 mm fits Letter on its side at a margin of 1 mm at
        // most, and A4 at none.
        for shape in [Shape::Contour, Shape::Rectangle] {
            assert_eq!(
                laid(184.0, 165.0, shape, Paper::A4, 2.0),
                Err(NoSheet::TooBig(Instead::PaperAndMargin(Paper::Letter, 1.0))),
                "{shape:?}"
            );
            let letter = laid(184.0, 165.0, shape, Paper::Letter, 1.0).unwrap();
            assert!(letter.turned);
            assert!(laid(184.0, 165.0, shape, Paper::Letter, 1.5).is_err());
        }
    }

    #[test]
    fn larger_than_either_paper_at_any_margin_is_said() {
        for (wide, tall) in [(300.0, 300.0), (160.0, 260.0), (250.0, 250.0)] {
            for paper in [Paper::A4, Paper::Letter] {
                for margin in [0.0, 2.0, 20.0] {
                    assert_eq!(
                        laid(wide, tall, Shape::Contour, paper, margin),
                        Err(NoSheet::TooBig(Instead::Neither)),
                        "{wide} × {tall} on {paper:?} at {margin}"
                    );
                }
            }
        }
        // At no margin at all, nothing narrower is offered; the other
        // paper is, where it fits.
        assert_eq!(
            laid(181.0, 165.0, Shape::Contour, Paper::A4, 0.0),
            Err(NoSheet::TooBig(Instead::Paper(Paper::Letter)))
        );
    }

    #[test]
    fn nothing_sewn_is_no_sheet() {
        let empty = StitchPlan::default();
        assert_eq!(sheet(&empty, &Template::default()), Err(NoSheet::NothingSewn));
        assert_eq!(template_pdf(&empty, &Template::default()), Err(NoSheet::NothingSewn));
        assert_eq!(
            NoSheet::NothingSewn.to_string(),
            "There's nothing in the design to sew."
        );
        // Where it doesn't fit, what would.
        assert_eq!(
            NoSheet::TooBig(Instead::Neither).to_string(),
            "The design at its own size doesn't fit the page. It's larger than A4 and Letter at any margin."
        );
        assert_eq!(
            NoSheet::TooBig(Instead::Margin(1.5)).to_string(),
            "The design at its own size doesn't fit the page. It fits with a margin of 1.5 mm."
        );
        assert_eq!(Instead::Paper(Paper::Letter).to_string(), "It fits on Letter.");
        assert_eq!(
            Instead::PaperAndMargin(Paper::A4, 11.0).to_string(),
            "It fits on A4 with a margin of 11 mm."
        );
    }

    #[test]
    fn the_file_is_one_page_at_actual_size() {
        let plan = sample();
        let file = template_pdf(&plan, &Template::default()).unwrap();
        assert!(file.starts_with(b"%PDF-1.4\n"));
        let text = String::from_utf8_lossy(&file).into_owned();
        assert!(text.contains("/Count 1") && text.contains("/MediaBox [0 0 595.28 841.89]"));
        let pages = pdf::drawn(&file);
        assert_eq!(pages.len(), 1);
        let drawn = &pages[0];
        // The stitches a millimetre to a millimetre, in their threads.
        let laid = sheet(&plan, &Template::default()).unwrap();
        assert!(
            drawn.contains(&format!(
                "q 1.0000 0 0 1.0000 {} {} cm",
                crate::io::num(laid.shift.x),
                crate::io::num(laid.shift.y)
            )),
            "{drawn}"
        );
        assert!(drawn.contains("0.929 0.090 0.122 RG"));
        // The outline in dashes, closed; the name and how to print it.
        assert_eq!(drawn.matches("[2 1.2] 0 d").count(), laid.outline.len());
        assert!(drawn.contains("(Sample) Tj"));
        assert!(drawn.contains("Contour 2 mm from the stitches"), "{drawn}");
        assert!(drawn.contains("(Print at actual size \\(100%"), "{drawn}");
        // The rulers' numbers.
        assert!(drawn.contains("(0) Tj") && drawn.contains("(50) Tj"));
        // In black alone the design is a grey shape and no thread's
        // color is on the page.
        let grey = Template {
            color: false,
            shape: Shape::Rectangle,
            ..Template::default()
        };
        let drawn = &pdf::drawn(&template_pdf(&plan, &grey).unwrap())[0];
        assert!(drawn.contains("0.745 0.745 0.745 rg") && drawn.contains("f*"));
        assert!(!drawn.contains("0.929 0.090 0.122") && !drawn.contains("0.039 0.333 0.639"));
        assert!(!sheet(&plan, &grey).unwrap().body.is_empty());
        assert!(laid.body.is_empty());
        // Letter, and a page on its side.
        let letter = Template {
            paper: Paper::Letter,
            ..Template::default()
        };
        assert!(String::from_utf8_lossy(&template_pdf(&plan, &letter).unwrap()).contains("/MediaBox [0 0 612 792]"));
        let turned = template_pdf(&boxed(200.0, 100.0), &Template::default()).unwrap();
        assert!(String::from_utf8_lossy(&turned).contains("/MediaBox [0 0 841.89 595.28]"));
        // The same sheet, the same bytes.
        assert_eq!(file, template_pdf(&plan, &Template::default()).unwrap());
    }
}
