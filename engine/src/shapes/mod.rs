//! Shapes ready to add to a design, and shapes found in a file someone
//! has: a drawing, or a picture. And the catalog of them all, to
//! download (see [`catalog`]).
//!
//! A shape is one line round: the way round its outside, back to where
//! it starts, in a box one unit a side with its middle at zero, y down,
//! its longer side filling the box. The same outline is what an app
//! shows the shape by and what's sewn.
//!
//! One in the catalog may be more than that: an [`Emblem`], a line sewn
//! as a line with circles and words on arcs within it, as a round badge
//! is; or other than that: [`Lines`], a drawing of lines sewn where
//! they're drawn, as a tree drawn branch by branch is.

mod art;
pub mod catalog;
mod emblem;
mod lines;
mod said;
mod trace;

pub use emblem::{Emblem, Part};
pub use lines::{Lines, lines_of_drawing};
pub use trace::{MOST, in_drawing, in_file, in_picture};

use crate::geom::{Path, Point, Transform, pt};
use catalog::Names;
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

    /// What it goes by, as the catalog has it: `basic`, `stars`.
    pub fn id(self) -> &'static str {
        match self {
            Group::Basic => "basic",
            Group::Symbols => "symbols",
            Group::Nature => "nature",
            Group::Animals => "animals",
            Group::Objects => "objects",
            Group::Stars => "stars",
            Group::Flowers => "flowers",
            Group::Badges => "badges",
            Group::Labels => "labels",
            Group::Blobs => "blobs",
            Group::Abstract => "abstract",
        }
    }

    /// The group that goes by `id`.
    pub fn from_id(id: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|group| group.id() == id)
    }

    pub fn title(self) -> &'static str {
        self.said().0
    }

    /// Its title in each language there is (see [`catalog::LANGUAGES`]
    /// and [`catalog::MORE_LANGUAGES`]).
    pub fn titles(self) -> Names {
        let (en, pt) = self.said();
        names(&format!("group:{}", self.id()), None, en, pt)
    }

    /// Its title in English and in Portuguese.
    fn said(self) -> (&'static str, &'static str) {
        match self {
            Group::Basic => ("Basic", "Básicas"),
            Group::Symbols => ("Symbols", "Símbolos"),
            Group::Nature => ("Nature", "Natureza"),
            Group::Animals => ("Animals", "Animais"),
            Group::Objects => ("Objects", "Objetos"),
            Group::Stars => ("Stars", "Estrelas"),
            Group::Flowers => ("Flowers", "Flores"),
            Group::Badges => ("Badges", "Selos"),
            Group::Labels => ("Labels", "Etiquetas"),
            Group::Blobs => ("Blobs", "Manchas"),
            Group::Abstract => ("Abstract", "Abstratas"),
        }
    }
}

/// A title in each language there is: in English and in Portuguese as
/// they're given, and in the others as what goes by `key` is called in
/// them (see [`said`]); one of a family has its `number` after it.
fn names(key: &str, number: Option<u32>, en: &str, pt: &str) -> Names {
    let numbered = |name: &str| match number {
        Some(number) => format!("{name} {number}"),
        None => name.to_string(),
    };
    let mut names = Names::from([("en".to_string(), numbered(en)), ("pt-BR".to_string(), numbered(pt))]);
    for (language, said) in said::SAID {
        if let Some((_, name)) = said.iter().find(|(named, _)| *named == key) {
            names.insert(language.to_string(), numbered(name));
        }
    }
    names
}

/// A shape there is to add to a design.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// What it goes by: `heart`, `label-3`.
    pub id: String,
    /// Its title in English.
    pub title: String,
    /// Its title in each language there is (see [`catalog::LANGUAGES`]
    /// and [`catalog::MORE_LANGUAGES`]).
    pub titles: Names,
    pub group: Group,
    /// The way round it.
    pub outline: Vec<Point>,
}

impl Shape {
    /// Its title in `language` ("pt-BR", "en"), or as near as there is.
    pub fn title_in(&self, language: &str) -> &str {
        catalog::said_in(&self.titles, language)
    }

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
/// by, its title in English and in Portuguese, and its group. They're
/// the usual ones.
const WORKED_OUT: [(&str, &str, &str, Group); 16] = [
    ("circle", "Circle", "Círculo", Group::Basic),
    ("ellipse", "Ellipse", "Elipse", Group::Basic),
    ("square", "Square", "Quadrado", Group::Basic),
    ("rectangle", "Rectangle", "Retângulo", Group::Basic),
    ("triangle", "Triangle", "Triângulo", Group::Basic),
    ("diamond", "Diamond", "Losango", Group::Basic),
    ("pentagon", "Pentagon", "Pentágono", Group::Basic),
    ("hexagon", "Hexagon", "Hexágono", Group::Basic),
    ("star", "Star", "Estrela", Group::Symbols),
    ("heart", "Heart", "Coração", Group::Symbols),
    ("flower", "Flower", "Flor", Group::Nature),
    ("cloud", "Cloud", "Nuvem", Group::Nature),
    ("drop", "Drop", "Gota", Group::Nature),
    ("moon", "Moon", "Lua", Group::Nature),
    ("arrow", "Arrow", "Seta", Group::Symbols),
    ("plus", "Plus", "Cruz", Group::Symbols),
];

/// The drawn shapes that go by a name, in the order they're shown.
const NAMED: [(&str, &str, &str, Group); 23] = [
    ("fire", "Fire", "Fogo", Group::Nature),
    ("palm", "Palm", "Palmeira", Group::Nature),
    ("cactus", "Cactus", "Cacto", Group::Nature),
    ("tree", "Tree", "Árvore", Group::Nature),
    ("cherry", "Cherry", "Cereja", Group::Nature),
    ("snowflake", "Snowflake", "Floco de neve", Group::Nature),
    ("monstera", "Monstera", "Costela-de-adão", Group::Nature),
    ("clouds", "Clouds", "Nuvens", Group::Nature),
    ("saturn", "Saturn", "Saturno", Group::Nature),
    ("whale", "Whale", "Baleia", Group::Animals),
    ("whaleTail", "Whale tail", "Cauda de baleia", Group::Animals),
    ("whaleLeaping", "Whale leaping", "Baleia saltando", Group::Animals),
    ("beetle", "Beetle", "Besouro", Group::Animals),
    ("butterfly", "Butterfly", "Borboleta", Group::Animals),
    ("hummingbird", "Hummingbird", "Beija-flor", Group::Animals),
    ("bookmark", "Bookmark", "Marcador", Group::Objects),
    ("banner", "Banner", "Faixa", Group::Objects),
    ("bannerArch", "Banner arch", "Faixa em arco", Group::Objects),
    ("ribbon", "Ribbon", "Fita", Group::Objects),
    ("paperclip", "Paperclip", "Clipe", Group::Objects),
    ("pinwheel", "Pinwheel", "Cata-vento", Group::Objects),
    ("openBook", "Open book", "Livro aberto", Group::Objects),
    ("book", "Book", "Livro", Group::Objects),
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

/// Which group a family of shapes is in, what the family is called in
/// English and in Portuguese, and whether each of it has its number
/// after that.
fn family(name: &str) -> Option<(Group, &'static str, &'static str, bool)> {
    Some(match name {
        "lightning" => (Group::Symbols, "Lightning", "Raio", false),
        "star" => (Group::Stars, "Star", "Estrela", true),
        "flower" => (Group::Flowers, "Flower", "Flor", true),
        "badge" => (Group::Badges, "Badge", "Selo", true),
        "label" => (Group::Labels, "Label", "Etiqueta", true),
        "blob" => (Group::Blobs, "Blob", "Mancha", true),
        "abstract" => (Group::Abstract, "Abstract", "Abstrata", true),
        _ => return None,
    })
}

/// A shape that goes by `id`, called by its `titles`.
fn shape(id: String, titles: Names, group: Group, outline: Vec<Point>) -> Shape {
    Shape {
        title: catalog::said_in(&titles, catalog::FIRST_LANGUAGE).to_string(),
        id,
        titles,
        group,
        outline,
    }
}

/// A shape that goes by a name, called by it in each language.
fn named(id: &str, en: &str, pt: &str, group: Group, outline: Vec<Point>) -> Shape {
    let titles = names(&format!("shape:{id}"), None, en, pt);
    shape(id.to_string(), titles, group, outline)
}

/// The shapes offered straight from the tools: the plain ones. (The
/// gallery has them all: see [`ready`].)
pub fn usual() -> Vec<Shape> {
    WORKED_OUT
        .iter()
        .map(|&(id, en, pt, group)| named(id, en, pt, group, fitted(&worked_out(id))))
        .collect()
}

/// Every ready shape there is: the plain ones, the drawn ones that go
/// by a name, and the families. (More are in the catalog, to download:
/// see [`catalog`].)
pub fn ready() -> Vec<Shape> {
    let mut shapes = usual();
    for (id, en, pt, group) in NAMED {
        let Some((_, kept)) = art::DRAWN.iter().find(|(name, _)| *name == id) else {
            continue;
        };
        shapes.push(named(id, en, pt, group, outline_from(kept)));
    }
    for (name, number, kept) in art::FAMILIES {
        let Some((group, en, pt, numbered)) = family(name) else {
            continue;
        };
        let titles = names(&format!("family:{name}"), numbered.then_some(number), en, pt);
        shapes.push(shape(format!("{name}-{number}"), titles, group, outline_from(kept)));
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

    #[test]
    fn the_ready_shapes_and_their_groups_are_named_in_the_further_languages_too() {
        let languages = catalog::LANGUAGES.iter().chain(&catalog::MORE_LANGUAGES);
        for language in languages {
            for group in Group::ALL {
                let titles = group.titles();
                let said = titles
                    .get(*language)
                    .unwrap_or_else(|| panic!("{} in {language}", group.id()));
                assert!(!said.trim().is_empty());
            }
            for shape in ready() {
                let said = (shape.titles.get(*language)).unwrap_or_else(|| panic!("{} in {language}", shape.id));
                assert!(!said.trim().is_empty(), "{} in {language}", shape.id);
            }
        }
        // One of a family has its number after the family's name, in
        // whichever language; the one that's alone of its family doesn't.
        let star = find("star-3").unwrap();
        assert_eq!(star.title, "Star 3");
        assert_eq!(star.title_in("pt-BR"), "Estrela 3");
        assert!(star.title_in("de").ends_with(" 3"), "{}", star.title_in("de"));
        assert_eq!(find("lightning-1").unwrap().title, "Lightning");
        assert!(!find("lightning-1").unwrap().title_in("fr").contains('1'));
        // A language there's none of is English.
        assert_eq!(find("heart").unwrap().title_in("ja"), "Heart");
    }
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
    fn every_shape_and_group_is_named_in_each_language() {
        for shape in ready() {
            for language in catalog::LANGUAGES {
                assert!(
                    shape.titles.get(language).is_some_and(|said| !said.trim().is_empty()),
                    "{} in {language}",
                    shape.id
                );
            }
            assert_eq!(shape.title_in("en"), shape.title);
        }
        for group in Group::ALL {
            assert_eq!(Group::from_id(group.id()), Some(group));
            assert_eq!(group.titles()["en"], group.title());
            assert!(
                catalog::LANGUAGES
                    .iter()
                    .all(|language| group.titles().contains_key(*language))
            );
        }
        let label = find("label-3").unwrap();
        assert_eq!(
            (label.title_in("pt-BR"), label.title_in("pt-PT")),
            ("Etiqueta 3", "Etiqueta 3")
        );
        assert_eq!(find("whaleTail").unwrap().title_in("pt-BR"), "Cauda de baleia");
        assert_eq!(Group::Blobs.titles()["pt-BR"], "Manchas");
        assert_eq!(Group::from_id("camping"), None);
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
