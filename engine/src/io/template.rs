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

/// How many pages a template may be printed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pages {
    /// One: a design larger than either paper at any margin has no
    /// sheet, and how many pages it would take is said.
    #[default]
    One,
    /// As many as it takes, where no one page holds the design at any
    /// margin on either paper, to be cut and taped together; one where
    /// one does.
    Several,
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
    /// One page, or several where one won't do.
    pub pages: Pages,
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
            pages: Pages::One,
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
/// paper: never the design made smaller. One page comes first, being
/// easier than several: a narrower margin, then the other paper; then,
/// where neither paper holds it at any margin, several pages.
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
    /// Neither paper at any margin; so many pages of the paper asked
    /// for, at the margin asked for ([`Pages::Several`]).
    Pages(Paper, usize),
    /// Neither paper, at any margin, nor [`Tiles::MOST`] pages of it.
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
            Instead::Pages(paper, pages) => write!(f, "It takes {pages} pages of {}.", paper_name(paper)),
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
/// being a millimetre of the page. A sheet on several pages
/// ([`Sheet::tiles`]) is laid out whole, as it is once they're taped
/// together, and each page prints a part of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The page, so wide and tall: the paper on its side when `turned`.
    /// On several pages, the whole sheet they make.
    pub page: (f64, f64),
    /// The paper is on its side, the design not fitting it upright; or,
    /// on several pages, for fewer of them.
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
    /// The pages it's printed on, where it's more than one. None: it's
    /// one page, `page`.
    pub tiles: Option<Tiles>,
}

/// A sheet larger than its paper, printed a part on each page of a grid
/// of them, to be cut and taped together: each page prints so much of
/// the sheet ([`Tiles::window`]), and goes over the next by
/// [`Tiles::OVERLAP`], so that what's printed near an edge is on both
/// and they're laid one on the other by it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiles {
    /// Each page, so wide and tall as it's printed: the paper, on its
    /// side where `turned`.
    pub paper: (f64, f64),
    pub turned: bool,
    /// How many pages the grid has across, and down.
    pub across: usize,
    pub down: usize,
    /// Every page of the grid, row by row from the top left: printed, or
    /// left out where there's nothing of the design on it.
    pub pages: Vec<Tile>,
}

/// A page of a sheet on several.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Its row, from the top, and its column, from the left, from 0.
    pub row: usize,
    pub column: usize,
    /// Its name: its row's letter and its column's number ("B2").
    pub name: String,
    /// The part of the sheet it prints, in the sheet's millimetres.
    pub shows: Rect,
    /// The part of the sheet that's this page's own: what it shows less
    /// the strip where it goes over the page before it, across and down,
    /// which that page prints too. The pages' own parts lie side by
    /// side and cover the grid once.
    pub own: Rect,
    /// Something of the design, the line round it or its cross is in its
    /// own part; a page with none of them is left out.
    pub printed: bool,
}

impl Tiles {
    /// How far a page goes over the next, mm.
    pub const OVERLAP: f64 = 10.0;
    /// The most pages a sheet is printed on: a design that would take
    /// more has none.
    pub const MOST: usize = 100;

    /// The pages printed, in the order they're printed: row by row.
    pub fn printed(&self) -> impl Iterator<Item = &Tile> {
        self.pages.iter().filter(|tile| tile.printed)
    }

    /// How many pages are printed.
    pub fn count(&self) -> usize {
        self.printed().count()
    }

    /// Where on each page its part of the sheet is printed: within the
    /// paper's clear edge, under the line that names the page.
    pub fn window(&self) -> Rect {
        Rect::new(pt(EDGE, EDGE + STRIP), pt(self.paper.0 - EDGE, self.paper.1 - EDGE))
    }

    /// The page at a row and a column, printed or not; none past the
    /// grid's edge.
    pub fn at(&self, row: usize, column: usize) -> Option<&Tile> {
        (row < self.down && column < self.across).then(|| &self.pages[row * self.across + column])
    }
}

/// The page's edge, kept clear: a printer leaves a few millimetres.
const EDGE: f64 = 10.0;
/// The room the line naming a page of several takes, at its top.
const STRIP: f64 = 12.0;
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
/// A page's name on the line the page after it is laid on, points.
const LABEL: f64 = 7.0;
/// How tall the map of a sheet's pages is at most, and a page of it,
/// mm.
const MAP: f64 = 9.0;
const MAP_CELL: f64 = 3.0;
const INK: Color = Color::rgb(17, 17, 17);
const QUIET: Color = Color::rgb(102, 102, 102);
const GREY: Color = Color::rgb(190, 190, 190);
const LIGHT: Color = Color::rgb(225, 225, 225);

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
    let laid = |page: (f64, f64), turned: bool, room: Rect, rulers: (bool, bool)| Laid {
        plan,
        body,
        template,
        margin,
        stitched,
        outline: &outline,
        content,
        page,
        turned,
        room,
        rulers,
    };
    let (wide, tall) = size(template.paper);
    let Some(Placed {
        turned,
        top,
        left,
        room,
    }) = placed(content, template.paper)
    else {
        let reach_at = |margin: f64| reach(stitched, &outline_of(body, stitched, template.shape, margin));
        let instead = instead(reach_at, content, margin, template.paper);
        if instead != Instead::Neither {
            return Err(NoSheet::TooBig(instead));
        }
        // Larger than either paper at any margin: on several pages,
        // laid out whole with both rulers, as it is once they're taped
        // together, with no words at its foot (each page says how it's
        // printed, a page with nothing but those words being left out).
        let page = (
            SPARE + RULER + content.width() + SPARE,
            SPARE + HEAD + RULER + content.height() + SPARE,
        );
        let room = Rect::new(pt(SPARE + RULER, SPARE + HEAD + RULER), pt(page.0, page.1));
        let mut whole = laid(page, false, room, (true, true)).sheet();
        whole.foot = String::new();
        let Some(tiles) = tiles_of(&whole, template.paper) else {
            return Err(NoSheet::TooBig(Instead::Neither));
        };
        if template.pages == Pages::One {
            return Err(NoSheet::TooBig(Instead::Pages(template.paper, tiles.count())));
        }
        return Ok(Sheet {
            turned: tiles.turned,
            tiles: Some(tiles),
            ..whole
        });
    };
    Ok(laid(
        if turned { (tall, wide) } else { (wide, tall) },
        turned,
        room,
        (top, left),
    )
    .sheet())
}

/// The room round a sheet on several pages, mm: each page keeps the
/// paper's edge clear itself.
const SPARE: f64 = 2.0;

/// What a sheet is laid out of: the plan, the line round it and what it
/// needs room for, on a page so large, with room left for the design
/// and the rulers it has.
struct Laid<'a> {
    plan: &'a StitchPlan,
    body: &'a Area,
    template: &'a Template,
    margin: f64,
    stitched: Rect,
    outline: &'a [Vec<Point>],
    content: Rect,
    page: (f64, f64),
    turned: bool,
    room: Rect,
    /// A ruler along the top, and one down the left.
    rulers: (bool, bool),
}

impl Laid<'_> {
    /// The sheet, on one page.
    fn sheet(&self) -> Sheet {
        let Laid {
            plan,
            body,
            template,
            margin,
            stitched,
            content,
            room,
            ..
        } = *self;
        // Up against the rulers, which begin level with the design: what's
        // cut away is one corner of the paper.
        let shift = room.min - content.min;
        let moved = |ring: &Vec<Point>| ring.iter().map(|&p| p + shift).collect::<Vec<Point>>();
        let design = Rect::new(stitched.min + shift, stitched.max + shift);
        let centre = design.center();
        let (from, to) = (content.min + shift, content.max + shift);
        let mut rulers = Vec::new();
        if self.rulers.0 {
            rulers.push(Ruler {
                side: Side::Top,
                from: pt(design.min.x, room.min.y - 1.0),
                length: design.width(),
            });
        }
        if self.rulers.1 {
            rulers.push(Ruler {
                side: Side::Left,
                from: pt(room.min.x - 1.0, design.min.y),
                length: design.height(),
            });
        }
        let tenth = |v: f64| super::num((v * 10.0).round() / 10.0);
        Sheet {
            page: self.page,
            turned: self.turned,
            shift,
            design,
            outline: self.outline.iter().map(moved).collect(),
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
            foot:
                "Print at actual size (100%, no fitting to the page), then hold a ruler against the ones printed here."
                    .into(),
            tiles: None,
        }
    }
}

/// The pages a sheet laid out whole is printed on, of a paper: a grid of
/// them from its top left corner, each printing [`Tiles::window`]'s
/// worth and going [`Tiles::OVERLAP`] over the next; upright, or on
/// their side where fewer are printed so (and where as many, fewer in
/// the grid). None: more than [`Tiles::MOST`] either way.
fn tiles_of(whole: &Sheet, paper: Paper) -> Option<Tiles> {
    let (wide, tall) = size(paper);
    let mut best: Option<Tiles> = None;
    for turned in [false, true] {
        let paper = if turned { (tall, wide) } else { (wide, tall) };
        let each = (paper.0 - 2.0 * EDGE, paper.1 - 2.0 * EDGE - STRIP);
        // As many as cover it, each beginning the overlap before the one
        // before ends.
        let count = |whole: f64, each: f64| match whole <= each + 1e-9 {
            true => 1,
            false => ((whole - each) / (each - Tiles::OVERLAP) - 1e-9).ceil() as usize + 1,
        };
        let (across, down) = (count(whole.page.0, each.0), count(whole.page.1, each.1));
        if across * down > 4 * Tiles::MOST {
            continue;
        }
        let step = (each.0 - Tiles::OVERLAP, each.1 - Tiles::OVERLAP);
        let pages = (0..down)
            .flat_map(|row| (0..across).map(move |column| (row, column)))
            .map(|(row, column)| {
                let at = pt(step.0 * column as f64, step.1 * row as f64);
                let shows = Rect::new(at, at + pt(each.0, each.1));
                let own = Rect::new(
                    at + pt(
                        if column > 0 { Tiles::OVERLAP } else { 0.0 },
                        if row > 0 { Tiles::OVERLAP } else { 0.0 },
                    ),
                    shows.max,
                );
                Tile {
                    row,
                    column,
                    name: format!("{}{}", row_name(row), column + 1),
                    shows,
                    own,
                    printed: something_in(whole, own),
                }
            })
            .collect();
        let tiles = Tiles {
            paper,
            turned,
            across,
            down,
            pages,
        };
        let fewer = |than: &Tiles| (tiles.count(), tiles.pages.len()) < (than.count(), than.pages.len());
        if best.as_ref().is_none_or(fewer) {
            best = Some(tiles);
        }
    }
    best.filter(|tiles| tiles.count() <= Tiles::MOST)
}

/// A row's letter, as a spreadsheet's columns are lettered: A to Z, then
/// AA, AB and on.
fn row_name(row: usize) -> String {
    let mut name = Vec::new();
    let mut left = row + 1;
    while left > 0 {
        left -= 1;
        name.push(char::from(b'A' + (left % 26) as u8));
        left /= 26;
    }
    name.iter().rev().collect()
}

/// Whether something of the design, the line round it or its cross is
/// within a part of a sheet: the design being within its line, that's
/// the line or what it goes round, and the cross.
fn something_in(sheet: &Sheet, part: Rect) -> bool {
    let ring_in = |ring: &Vec<Point>| {
        Rect::of(ring).intersects(&part)
            && ((0..ring.len()).any(|i| crosses(ring[i], ring[(i + 1) % ring.len()], part))
                || encloses(ring, part.center()))
    };
    sheet.outline.iter().any(ring_in) || sheet.cross.iter().any(|&(from, to)| crosses(from, to, part))
}

/// Whether a straight line from one point to another has any of it in a
/// box, its edge included.
fn crosses(from: Point, to: Point, part: Rect) -> bool {
    let along = to - from;
    let (mut first, mut last) = (0.0_f64, 1.0_f64);
    for (towards, room) in [
        (-along.x, from.x - part.min.x),
        (along.x, part.max.x - from.x),
        (-along.y, from.y - part.min.y),
        (along.y, part.max.y - from.y),
    ] {
        if towards.abs() < 1e-12 {
            if room < 0.0 {
                return false;
            }
        } else {
            let at = room / towards;
            if towards < 0.0 {
                first = first.max(at);
            } else {
                last = last.min(at);
            }
            if first > last {
                return false;
            }
        }
    }
    true
}

/// Whether a point is within a closed ring.
fn encloses(ring: &[Point], point: Point) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a.y > point.y) != (b.y > point.y) && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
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
    /// The sheet as a PDF, of the plan it was laid out for: one page, or
    /// on several each page printed of it, in the order they're named.
    pub fn pdf(&self, plan: &StitchPlan) -> Vec<u8> {
        let Some(tiles) = &self.tiles else {
            let mut pdf = Pdf::new(&self.name, self.page);
            self.draw(&mut pdf, plan, None);
            return pdf.finish();
        };
        let mut pdf = Pdf::new(&self.name, tiles.paper);
        let window = tiles.window();
        for (at, tile) in tiles.printed().enumerate() {
            if at > 0 {
                pdf.page();
            }
            // Its part of the sheet, moved into the window and cut to it.
            pdf.clipped(window, window.min - tile.shows.min);
            self.draw(&mut pdf, plan, Some(tile.shows));
            pdf.unclipped();
            self.marks(&mut pdf, tiles, tile, at + 1);
        }
        pdf.finish()
    }

    /// What's on the sheet, on a page of it: all of it, or what's within
    /// a part of it (what's wholly outside it left out; what's partly in
    /// it drawn whole, the page cutting it).
    fn draw(&self, pdf: &mut Pdf, plan: &StitchPlan, within: Option<Rect>) {
        let shows = |around: Rect| within.is_none_or(|part| around.intersects(&part));
        if self.color {
            let on_cloth = within.map(|part| Rect::new(part.min - self.shift, part.max - self.shift));
            pdf.stitches_within(plan, Point::ZERO, (self.shift.x, self.shift.y), 1.0, on_cloth);
        } else {
            let rings: Vec<Vec<Point>> = (self.body.iter())
                .filter(|ring| shows(Rect::of(ring)))
                .cloned()
                .collect();
            pdf.filled(&rings, GREY);
        }
        for ring in self.outline.iter().filter(|ring| shows(Rect::of(ring))) {
            pdf.outline(ring, true, INK, 0.25, Some((2.0, 1.2)));
        }
        for (from, to) in self.cross {
            pdf.line((from.x, from.y), (to.x, to.y), INK, 0.2);
        }
        for ruler in &self.rulers {
            let (from, to) = ruler.line();
            pdf.line((from.x, from.y), (to.x, to.y), INK, 0.2);
            for tick in ruler.ticks() {
                if !shows(Rect::of(&[tick.from, tick.to]).inflated(FIGURES)) {
                    continue;
                }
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
            // (Points to the millimetre, near enough for whether they're
            // on a page.)
            let tall = said.size * 0.36;
            let wide = pdf::width(&said.words, said.size) * 1.1;
            if shows(Rect::new(said.at - pt(0.0, tall), said.at + pt(wide, tall * 0.3))) {
                pdf.words((said.at.x, said.at.y), face, said.size, ink, &said.words);
            }
        }
    }

    /// What a page of several has of its own, outside its part of the
    /// sheet, `number` being its place among those printed: its name,
    /// which page it is, how they're printed and put together, and a map
    /// of them; a solid line to cut along where it's laid on the page
    /// before it, across or down; and a dotted line where the page after
    /// it is laid on it, named for that page.
    fn marks(&self, pdf: &mut Pdf, tiles: &Tiles, tile: &Tile, number: usize) {
        let window = tiles.window();
        let printed = |row: Option<usize>, column: Option<usize>| tiles.at(row?, column?).filter(|other| other.printed);
        let (row, column) = (tile.row, tile.column);
        // The map, at the right of the line that names the page: a box
        // for each page of the grid, shaped as they are, this one dark,
        // the others printed grey, those left out an empty frame.
        let cell = (MAP / tiles.down as f64).min(MAP_CELL);
        let cell = (cell * window.width() / window.height(), cell);
        let gap = cell.1 * 0.15;
        let map_wide = tiles.across as f64 * cell.0;
        let map_at = pt(window.max.x - map_wide, EDGE);
        for other in &tiles.pages {
            let at = map_at + pt(other.column as f64 * cell.0, other.row as f64 * cell.1);
            let size = (cell.0 - gap, cell.1 - gap);
            let (fill, edge) = match (other.printed, other.row == row && other.column == column) {
                (_, true) => (Some(INK), None),
                (true, false) => (Some(LIGHT), Some((QUIET, 0.1))),
                (false, false) => (None, Some((GREY, 0.1))),
            };
            pdf.boxed((at.x, at.y), size, fill, edge);
        }
        // Its name, then the design's and which page it is; and under
        // them how they're put together.
        let wide = window.width() - map_wide - 4.0;
        pdf.words((EDGE, EDGE + 4.5), Face::Bold, NAME, INK, &tile.name);
        let after = EDGE + pdf::width(&tile.name, NAME) * 1.1 + 3.0;
        let which = format!(
            "{}  ·  page {number} of {}  ·  print at actual size (100%)",
            self.name,
            tiles.count()
        );
        let which = pdf::fitted(&which, SMALL, wide - (after - EDGE));
        pdf.words((after, EDGE + 4.5), Face::Regular, SMALL, QUIET, &which);
        let how = "Cut each page along its solid lines, lay it on the dotted lines with its name, and tape it there.";
        pdf.words(
            (EDGE, EDGE + 9.5),
            Face::Regular,
            SMALL,
            QUIET,
            &pdf::fitted(how, SMALL, wide),
        );
        // Cut along where it's laid on the page before it.
        if printed(row.checked_sub(1), Some(column)).is_some() {
            let (from, to) = (window.min, pt(window.max.x, window.min.y));
            pdf.line((from.x, from.y), (to.x, to.y), QUIET, 0.25);
        }
        if printed(Some(row), column.checked_sub(1)).is_some() {
            let (from, to) = (window.min, pt(window.min.x, window.max.y));
            pdf.line((from.x, from.y), (to.x, to.y), QUIET, 0.25);
        }
        // Where the page after it goes, named for it a few times along,
        // each name on a patch of white to be read over the design.
        let named = |pdf: &mut Pdf, middle: Point, name: &str| {
            let (wide, tall) = (pdf::width(name, LABEL) * 1.1, LABEL * 0.26);
            let patch = Rect::centered(middle, wide + 1.6, tall + 1.6);
            pdf.boxed(
                (patch.min.x, patch.min.y),
                (patch.width(), patch.height()),
                Some(Color::WHITE),
                None,
            );
            pdf.words(
                (middle.x - wide / 2.0, middle.y + tall / 2.0),
                Face::Bold,
                LABEL,
                QUIET,
                name,
            );
        };
        if let Some(next) = printed(Some(row), Some(column + 1)) {
            let x = window.max.x - Tiles::OVERLAP;
            pdf.outline(
                &[pt(x, window.min.y), pt(x, window.max.y)],
                false,
                QUIET,
                0.25,
                Some((0.3, 0.9)),
            );
            for along in [0.15, 0.5, 0.85] {
                let middle = pt(x + Tiles::OVERLAP / 2.0, window.min.y + window.height() * along);
                named(pdf, middle, &next.name);
            }
        }
        if let Some(next) = printed(Some(row + 1), Some(column)) {
            let y = window.max.y - Tiles::OVERLAP;
            pdf.outline(
                &[pt(window.min.x, y), pt(window.max.x, y)],
                false,
                QUIET,
                0.25,
                Some((0.3, 0.9)),
            );
            for along in [0.15, 0.5, 0.85] {
                let middle = pt(window.min.x + window.width() * along, y + Tiles::OVERLAP / 2.0);
                named(pdf, middle, &next.name);
            }
        }
    }

    /// The sheet's words where they're printed: the name, the line
    /// under it and the line at the foot, each cut short where it's
    /// longer than the page is wide.
    pub fn said(&self) -> [Said; 3] {
        let edge = if self.tiles.is_some() { SPARE } else { EDGE };
        let wide = self.page.0 - 2.0 * edge;
        let said = |down: f64, size: f64, heading: bool, words: &str| Said {
            at: pt(edge, down),
            size,
            heading,
            words: pdf::fitted(words, size, wide),
        };
        [
            said(edge + 4.5, NAME, true, &self.name),
            said(edge + 9.5, SMALL, false, &self.facts),
            said(self.page.1 - edge, SMALL, false, &self.foot),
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
        // Larger than the paper: no sheet on one page, and nothing made
        // smaller; how many pages it takes is said.
        assert_eq!(
            laid(300.0, 300.0, Paper::A4),
            Err(NoSheet::TooBig(Instead::Pages(Paper::A4, 4)))
        );
        assert_eq!(
            laid(160.0, 260.0, Paper::A4),
            Err(NoSheet::TooBig(Instead::Pages(Paper::A4, 2)))
        );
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
        // On one page, at no margin on either paper: the pages it takes
        // of the paper asked for are said instead.
        for (wide, tall) in [(300.0, 300.0), (160.0, 260.0), (250.0, 250.0)] {
            for paper in [Paper::A4, Paper::Letter] {
                for margin in [0.0, 2.0, 20.0] {
                    let said = laid(wide, tall, Shape::Contour, paper, margin);
                    assert!(
                        matches!(said, Err(NoSheet::TooBig(Instead::Pages(on, pages))) if on == paper && pages >= 2),
                        "{wide} × {tall} on {paper:?} at {margin}: {said:?}"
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

    /// A box so wide and tall on a paper, on as many pages as it takes.
    fn spread(wide: f64, tall: f64, paper: Paper) -> Result<Sheet, NoSheet> {
        sheet(
            &boxed(wide, tall),
            &Template {
                paper,
                pages: Pages::Several,
                ..Template::default()
            },
        )
    }

    #[test]
    fn larger_than_either_paper_it_takes_several_pages_which_are_offered() {
        // 300 × 300 mm with its line 2 mm away and the cross's arms past
        // it is a sheet of 327 × 345 mm with its rulers and words: on A4,
        // each page printing 190 × 265 mm of it and going 10 mm over the
        // next, two pages across and two down, upright as across.
        assert_eq!(
            laid(300.0, 300.0, Shape::Contour, Paper::A4, 2.0),
            Err(NoSheet::TooBig(Instead::Pages(Paper::A4, 4)))
        );
        assert_eq!(
            laid(300.0, 300.0, Shape::Contour, Paper::Letter, 2.0),
            Err(NoSheet::TooBig(Instead::Pages(Paper::Letter, 4)))
        );
        assert_eq!(
            NoSheet::TooBig(Instead::Pages(Paper::A4, 4)).to_string(),
            "The design at its own size doesn't fit the page. It takes 4 pages of A4."
        );
        // One page comes first, being easier than several: a narrower
        // margin, or the other paper, is said as it was, several pages
        // or not.
        for pages in [Pages::One, Pages::Several] {
            let asked = |wide: f64, tall: f64, margin: f64| {
                sheet(
                    &boxed(wide, tall),
                    &Template {
                        margin,
                        pages,
                        ..Template::default()
                    },
                )
            };
            assert_eq!(asked(157.4, 200.0, 15.0), Err(NoSheet::TooBig(Instead::Margin(11.0))));
            assert_eq!(
                asked(181.0, 165.0, 2.0),
                Err(NoSheet::TooBig(Instead::Paper(Paper::Letter)))
            );
            // And a design that fits one page is that page, as it was.
            let one = asked(100.0, 100.0, 2.0).unwrap();
            assert!(one.tiles.is_none());
            assert_eq!(one, laid(100.0, 100.0, Shape::Contour, Paper::A4, 2.0).unwrap());
        }
        // Larger than a hundred pages of it: neither.
        assert_eq!(
            laid(3000.0, 3000.0, Shape::Rectangle, Paper::A4, 2.0),
            Err(NoSheet::TooBig(Instead::Neither))
        );
        assert_eq!(
            spread(3000.0, 3000.0, Paper::A4),
            Err(NoSheet::TooBig(Instead::Neither))
        );
    }

    #[test]
    fn on_several_pages_each_prints_its_part_of_the_sheet_and_goes_over_the_next() {
        let sheet = spread(300.0, 300.0, Paper::A4).unwrap();
        let tiles = sheet.tiles.as_ref().expect("several pages");
        // Upright A4 pages, two across and two down, all four printed,
        // named by their row's letter and their column's number.
        assert!(!tiles.turned && !sheet.turned);
        assert_eq!(tiles.paper, (210.0, 297.0));
        assert_eq!((tiles.across, tiles.down, tiles.count()), (2, 2, 4));
        let names: Vec<&str> = tiles.printed().map(|tile| tile.name.as_str()).collect();
        assert_eq!(names, ["A1", "A2", "B1", "B2"]);
        // Each prints 190 × 265 mm of the sheet: within the paper's 10 mm
        // edge, under 12 mm that name the page. The next across begins
        // 180 mm on and the next down 255 mm on, 10 mm before the one
        // before ends.
        assert_eq!(tiles.window(), Rect::new(pt(10.0, 22.0), pt(200.0, 287.0)));
        for tile in &tiles.pages {
            let begins = pt(180.0 * tile.column as f64, 255.0 * tile.row as f64);
            assert!(
                tile.shows.min.distance(begins) < 0.05,
                "{} at {:?}",
                tile.name,
                tile.shows.min
            );
            assert!((tile.shows.width() - 190.0).abs() < 0.05 && (tile.shows.height() - 265.0).abs() < 0.05);
        }
        let [a1, a2, b1, _] = &tiles.pages[..] else {
            panic!("{:?}", tiles.pages)
        };
        assert!((a1.shows.max.x - a2.shows.min.x - Tiles::OVERLAP).abs() < 0.05);
        assert!((a1.shows.max.y - b1.shows.min.y - Tiles::OVERLAP).abs() < 0.05);
        // The sheet is laid out whole, as large as it sews, with both
        // rulers, its words at its head and foot, the pages covering it.
        assert!((sheet.design.width() - 300.0).abs() < 1e-9);
        assert_eq!(sheet.rulers.len(), 2);
        let grid = Rect::new(pt(0.0, 0.0), pt(370.0, 520.0));
        assert!(grid.contains_rect(&Rect::new(pt(0.0, 0.0), pt(sheet.page.0, sheet.page.1))));
        // Every point of the line round the design is on a page that's
        // printed, and so is every stitch, and the cross.
        let printed = |at: Point| tiles.printed().any(|tile| tile.shows.contains(at));
        for &point in sheet.outline.iter().flatten() {
            assert!(printed(point), "{point:?}");
        }
        for run in boxed(300.0, 300.0).runs() {
            for &stitch in &run.points {
                assert!(printed(stitch + sheet.shift), "{stitch:?}");
            }
        }
        for (from, to) in sheet.cross {
            assert!(printed(from) && printed(to) && printed(sheet.centre));
        }
        // Letter: 195.9 × 247.4 mm a page, two by two as well.
        let letter = spread(300.0, 300.0, Paper::Letter).unwrap();
        let tiles = letter.tiles.as_ref().unwrap();
        assert_eq!((tiles.paper, tiles.across, tiles.down), ((215.9, 279.4), 2, 2));
        assert!(tiles.pages[3].shows.min.distance(pt(185.9, 237.4)) < 0.05);
    }

    #[test]
    fn the_pages_are_upright_or_across_whichever_are_fewer() {
        // 500 × 150 mm: three pages upright, one row of them, where on
        // their side it would be four.
        let banner = spread(500.0, 150.0, Paper::A4).unwrap();
        let tiles = banner.tiles.as_ref().unwrap();
        assert!(!tiles.turned);
        assert_eq!((tiles.across, tiles.down, tiles.count()), (3, 1, 3));
        // 700 × 100 mm: three on their side, where upright it would be
        // four.
        let long = spread(700.0, 100.0, Paper::A4).unwrap();
        let tiles = long.tiles.as_ref().unwrap();
        assert!(tiles.turned && long.turned);
        assert_eq!(tiles.paper, (297.0, 210.0));
        assert_eq!((tiles.across, tiles.down, tiles.count()), (3, 1, 3));
        assert_eq!(tiles.window(), Rect::new(pt(10.0, 22.0), pt(287.0, 200.0)));
        assert!(tiles.pages[2].shows.min.distance(pt(534.0, 0.0)) < 0.05);
        // 150 × 600 mm: three upright, down.
        let tall = spread(150.0, 600.0, Paper::A4).unwrap();
        let tiles = tall.tiles.as_ref().unwrap();
        assert!(!tiles.turned);
        assert_eq!((tiles.across, tiles.down), (1, 3));
        let names: Vec<&str> = tiles.printed().map(|tile| tile.name.as_str()).collect();
        assert_eq!(names, ["A1", "B1", "C1"]);
    }

    /// Two rings far apart, top left and bottom right, the cross between
    /// them.
    fn apart() -> StitchPlan {
        rings(&[(pt(0.0, 0.0), 40.0), (pt(400.0, 300.0), 40.0)])
    }

    #[test]
    fn a_page_with_nothing_of_the_design_on_it_is_left_out() {
        // Three pages across and two down, and the one at the foot on the
        // left has nothing on it but the paper round the design.
        let plan = apart();
        let several = Template {
            pages: Pages::Several,
            ..Template::default()
        };
        assert_eq!(
            sheet(&plan, &Template::default()),
            Err(NoSheet::TooBig(Instead::Pages(Paper::A4, 5)))
        );
        let sheet = sheet(&plan, &several).unwrap();
        let tiles = sheet.tiles.as_ref().unwrap();
        assert_eq!((tiles.across, tiles.down, tiles.turned), (3, 2, false));
        let left_out: Vec<&str> = (tiles.pages.iter())
            .filter(|tile| !tile.printed)
            .map(|tile| tile.name.as_str())
            .collect();
        assert_eq!(left_out, ["B1"]);
        assert_eq!(tiles.count(), 5);
        assert_eq!(tiles.at(1, 0).map(|tile| tile.name.as_str()), Some("B1"));
        assert!(tiles.at(2, 0).is_none() && tiles.at(0, 3).is_none());
        // Each page's own part of the sheet is what it shows less where
        // it goes under the page before it, across and down: the parts
        // lie side by side, and cover the grid once.
        for tile in &tiles.pages {
            let from = pt(
                tile.shows.min.x + if tile.column > 0 { Tiles::OVERLAP } else { 0.0 },
                tile.shows.min.y + if tile.row > 0 { Tiles::OVERLAP } else { 0.0 },
            );
            assert!(tile.own.min.distance(from) < 1e-9 && tile.own.max.distance(tile.shows.max) < 1e-9);
        }
        // Nothing of the design, its line or its cross is in the part of
        // a page left out; and every page printed has some of it in its
        // own.
        let on = |tile: &Tile| {
            let inner = tile.own;
            (sheet.outline.iter().flatten()).any(|&point| inner.contains(point))
                || sheet.cross.iter().any(|&(from, to)| {
                    (0..=400).any(|step| inner.contains(from + (to - from) * (f64::from(step) / 400.0)))
                })
        };
        for tile in &tiles.pages {
            assert_eq!(on(tile), tile.printed, "{}", tile.name);
        }
        // What's at the edge of a page and on the one before it too, in
        // the strip where they overlap, doesn't cost a page of its own:
        // a box whose line and cross end in that strip of the first row
        // is printed on that row alone, the second being left out.
        let shallow = spread(300.0, 227.0, Paper::A4).unwrap();
        let tiles = shallow.tiles.as_ref().unwrap();
        let reaches = (shallow.outline.iter().flatten()).fold(0.0_f64, |lowest, point| lowest.max(point.y));
        let cross = shallow.cross[1].1.y;
        assert!(
            reaches > 255.0 && cross > reaches && cross < 265.0,
            "{reaches}, {cross}"
        );
        assert!(shallow.page.1 > 265.0);
        assert_eq!((tiles.across, tiles.down, tiles.count()), (2, 2, 2));
    }

    #[test]
    fn the_file_of_several_pages_has_each_page_with_its_name_and_its_part() {
        let plan = boxed(300.0, 300.0);
        let several = Template {
            pages: Pages::Several,
            ..Template::default()
        };
        let laid = sheet(&plan, &several).unwrap();
        let file = template_pdf(&plan, &several).unwrap();
        assert_eq!(file, laid.pdf(&plan));
        let text = String::from_utf8_lossy(&file).into_owned();
        // Four pages of A4, upright.
        assert!(text.contains("/Count 4"), "{text}");
        assert_eq!(text.matches("/MediaBox [0 0 595.28 841.89]").count(), 4);
        let pages = pdf::drawn(&file);
        assert_eq!(pages.len(), 4);
        for (page, (name, at)) in pages.iter().zip([
            ("A1", (0.0, 0.0)),
            ("A2", (180.0, 0.0)),
            ("B1", (0.0, 255.0)),
            ("B2", (180.0, 255.0)),
        ]) {
            // Its part of the sheet, cut to the window and moved there: a
            // place of the sheet less where the page begins on it, plus
            // where the window is on the paper.
            assert!(
                page.contains(&format!(
                    "q 10 22 190 265 re W n 1 0 0 1 {} {} cm",
                    crate::io::num(10.0 - at.0),
                    crate::io::num(22.0 - at.1)
                )),
                "{name}: {page}"
            );
            // Its name, and which page of how many it is, and how they're
            // printed and put together, on each.
            assert!(page.contains(&format!("({name}) Tj")), "{page}");
            let number = ["A1", "A2", "B1", "B2"].iter().position(|n| *n == name).unwrap() + 1;
            assert!(page.contains(&format!("page {number} of 4")), "{page}");
            assert!(page.contains("print at actual size \\(100%\\)"), "{page}");
            assert!(page.contains("(Cut each page along its solid lines"), "{page}");
            // The stitches, the line round them and the words.
            assert!(page.contains("0.000 0.000 0.000 RG"), "{page}");
            assert!(page.contains("[2 1.2] 0 d"), "{page}");
        }
        // The first page has the sheet's heading, and no other: what's
        // on another page alone isn't drawn on it.
        assert!(pages[0].contains("(Box) Tj") && pages[0].contains("Contour 2 mm from the stitches"));
        assert!(pages[1..].iter().all(|page| !page.contains("(Box) Tj")));
        // Where the next page goes, the line it's laid on is dotted and
        // named for it: on A1, A2's down its right and B1's across its
        // foot, 10 mm in from the edge of what it prints; and a solid
        // line to cut along where a page is laid on one before it.
        assert!(pages[0].contains("(A2) Tj") && pages[0].contains("(B1) Tj"));
        assert!(pages[0].contains("190 22 m 190 287 l"), "{}", pages[0]);
        assert!(pages[0].contains("10 277 m 200 277 l"), "{}", pages[0]);
        assert!(pages[3].contains("10 22 m 10 287 l") && pages[3].contains("10 22 m 200 22 l"));
        // A page left out isn't in the file, nor a line for it to be laid
        // on; and the pages are numbered as they're printed.
        let file = template_pdf(&apart(), &several).unwrap();
        assert!(String::from_utf8_lossy(&file).contains("/Count 5"));
        let pages = pdf::drawn(&file);
        for page in &pages {
            assert!(!page.contains("(B1) Tj"), "{page}");
        }
        assert!(pages[3].contains("(B2) Tj") && pages[3].contains("page 4 of 5"));
        // The same sheet, the same bytes.
        assert_eq!(file, template_pdf(&apart(), &several).unwrap());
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
