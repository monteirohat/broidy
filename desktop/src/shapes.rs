//! The shapes there are to add to a design: the ready ones (the
//! engine's), the ones a person added from a file of theirs, and the
//! ones downloaded from the catalog; and the catalog itself, read from
//! where it's kept.

use crate::settings::Settings;
use crate::words::Language;
use broidy_engine::geom::Point;
use broidy_engine::shapes::catalog::{self, Catalog, CatalogShape, Names};
use broidy_engine::shapes::{self as engine, Group};
use eframe::egui::{self, Color32, ColorImage, Id, Painter, Rect, TextureHandle, TextureOptions};
use resvg::tiny_skia;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The language the app speaks, as the shapes' names are said in.
pub fn language() -> &'static str {
    match Language::spoken() {
        Language::Portuguese => "pt-BR",
        Language::English => "en",
    }
}

/// A shape there is to add to a design: a ready one, one the person
/// added, or one downloaded. The same outline is what's shown to choose
/// it by and what's sewn.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeItem {
    /// "heart", "label-3", or "own-" and something of its own.
    pub id: String,
    /// What it's called in each language. (One of the person's own has
    /// the one name.)
    names: Names,
    /// The group it's in (`basic`, `stars`). None: among the person's
    /// own.
    pub group: Option<String>,
    /// The way round it, back to where it starts: in a box one unit a
    /// side with its middle at zero, y down.
    pub outline: Vec<Point>,
}

impl ShapeItem {
    /// What it's called, in the language the app speaks.
    pub fn title(&self) -> &str {
        catalog::said_in(&self.names, language())
    }
}

/// The ready shapes: the ones the app has without downloading them.
struct Ready {
    shapes: Vec<ShapeItem>,
    /// How many of them, from the first, are the usual ones.
    usual: usize,
}

fn built() -> &'static Ready {
    static READY: OnceLock<Ready> = OnceLock::new();
    READY.get_or_init(|| Ready {
        shapes: (engine::ready().into_iter())
            .map(|shape| ShapeItem {
                group: Some(shape.group.id().to_string()),
                names: shape.titles,
                outline: shape.outline,
                id: shape.id,
            })
            .collect(),
        usual: engine::usual().len(),
    })
}

/// Every ready shape there is.
pub fn ready() -> &'static [ShapeItem] {
    &built().shapes
}

/// The shapes offered straight from the tools; the gallery has them all.
pub fn usual() -> &'static [ShapeItem] {
    &built().shapes[..built().usual]
}

/// The groups the ready shapes are in, in the order they're shown: what
/// each goes by, and what it's called.
pub fn groups() -> Vec<(&'static str, String)> {
    (Group::ALL.iter())
        .map(|group| (group.id(), catalog::said_in(&group.titles(), language()).to_string()))
        .collect()
}

/// Whether a shape is one the app has without downloading it.
pub fn is_ready(id: &str) -> bool {
    ready().iter().any(|shape| shape.id == id)
}

/// A shape the person added, from a file of theirs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnShape {
    pub id: String,
    pub name: String,
    /// Its outline, as an outline is kept: "x,y x,y", in ten-thousandths.
    outline: String,
}

impl OwnShape {
    pub fn item(&self) -> ShapeItem {
        ShapeItem {
            id: self.id.clone(),
            names: Names::from([(String::new(), self.name.clone())]),
            group: None,
            outline: engine::outline_from(&self.outline),
        }
    }

    /// The shapes found in a file called `name`: by that name, numbered
    /// if there's more than one.
    pub fn named(name: &str, outlines: &[Vec<Point>]) -> Vec<OwnShape> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let now = (SystemTime::now().duration_since(UNIX_EPOCH)).map_or(0, |since| since.as_nanos());
        (outlines.iter().enumerate())
            .map(|(place, outline)| OwnShape {
                id: format!("own-{now:x}-{}", MADE.fetch_add(1, Ordering::Relaxed)),
                name: if outlines.len() > 1 {
                    format!("{name} {}", place + 1)
                } else {
                    name.to_string()
                },
                outline: engine::outline_kept(outline),
            })
            .collect()
    }
}

/// A shape downloaded from the catalog: kept on the computer, offered in
/// the gallery with the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DownloadedShape {
    /// What it goes by in the catalog: `fox`.
    pub id: String,
    /// The catalog's group it's in.
    #[serde(default)]
    pub group: String,
    /// What it's called in each language (`en`, `pt-BR`).
    pub titles: Names,
    outline: String,
}

impl DownloadedShape {
    pub fn of(shape: &CatalogShape) -> DownloadedShape {
        DownloadedShape {
            id: shape.id.clone(),
            group: shape.group.clone(),
            titles: shape.title.clone(),
            outline: shape.outline.clone(),
        }
    }

    pub fn item(&self) -> ShapeItem {
        ShapeItem {
            id: self.id.clone(),
            names: self.titles.clone(),
            group: Some(self.group.clone()),
            outline: engine::outline_from(&self.outline),
        }
    }
}

/// The shape that goes by `id`: one of the person's own, one
/// downloaded, or a ready one.
pub fn item(id: &str, settings: &Settings) -> Option<ShapeItem> {
    let own = (settings.own_shapes.iter())
        .find(|shape| shape.id == id)
        .map(OwnShape::item);
    let downloaded = || {
        (settings.downloaded_shapes.iter())
            .find(|shape| shape.id == id)
            .map(DownloadedShape::item)
    };
    own.or_else(downloaded)
        .or_else(|| ready().iter().find(|shape| shape.id == id).cloned())
}

/// Words as they're compared when searched for: small letters, without
/// their accents.
fn plain(words: &str) -> String {
    (words.to_lowercase().chars())
        .map(|letter| match letter {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Whether a shape called `title` is one searched for by `sought`:
/// nothing searched for finds them all.
pub fn found_by(title: &str, sought: &str) -> bool {
    let sought = plain(sought.trim());
    sought.is_empty() || plain(title).contains(&sought)
}

/// The shapes in files someone chose, each a drawing (SVG) or a picture,
/// as the engine finds them: each thing drawn apart from the rest a
/// shape, called by its file's name.
pub fn in_files(files: &[PathBuf]) -> Vec<OwnShape> {
    let mut found = Vec::new();
    for file in files {
        let Ok(data) = std::fs::read(file) else {
            continue;
        };
        let outlines = engine::in_file(&data, crate::document::fonts());
        let name = file.file_stem().map(|stem| stem.to_string_lossy().into_owned());
        found.extend(OwnShape::named(name.as_deref().unwrap_or(""), &outlines));
    }
    found
}

/// Where the catalog of shapes is: the `shapes` folder of the engine's
/// repository, read as it is on `main`. Any shape added there since the
/// app was built is there to download.
pub const CATALOG: &str = "https://raw.githubusercontent.com/monteirohat/broidy/main/shapes/index.json";

/// What went wrong getting the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It couldn't be reached: no connection, or no answer.
    Unreachable,
    /// What came isn't a catalog.
    Unreadable,
}

/// Where the catalog is read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Source {
    /// The repository, at [`CATALOG`].
    #[default]
    Repository,
    /// A catalog handed over as it would have come, for what can't reach
    /// the repository: the tests.
    Handed(Vec<u8>),
}

impl Source {
    /// The catalog as it is now. (It waits for the answer: not to be
    /// asked for where the window is drawn.)
    pub fn load(&self) -> Result<Catalog, Failure> {
        let json = match self {
            Source::Handed(json) => json.clone(),
            Source::Repository => {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(20)))
                    .build()
                    .into();
                let mut answer = agent.get(CATALOG).call().map_err(|_| Failure::Unreachable)?;
                (answer.body_mut().read_to_vec()).map_err(|_| Failure::Unreachable)?
            }
        };
        Catalog::read(&json).map_err(|_| Failure::Unreadable)
    }
}

/// The room left round a shape's picture for the line it's drawn with.
const ROOM: f32 = 2.0;

/// The pictures drawn so far, by the outline and how large.
#[derive(Default)]
struct Drawn {
    textures: HashMap<(u64, u32), Option<TextureHandle>>,
}

/// A shape's picture as pixels: its outline in white, faintly filled, to
/// tint; `across` pixels a side and `room` more round it, the line `pen`
/// wide.
fn pixels(outline: &[Point], across: f32, room: f32, pen: f32) -> Option<ColorImage> {
    let side = (across + 2.0 * room).ceil().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let mut way = tiny_skia::PathBuilder::new();
    for (place, point) in outline.iter().enumerate() {
        let (x, y) = (
            room + (0.5 + point.x as f32) * across,
            room + (0.5 + point.y as f32) * across,
        );
        if place == 0 {
            way.move_to(x, y);
        } else {
            way.line_to(x, y);
        }
    }
    way.close();
    let way = way.finish()?;
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..Default::default()
    };
    let flat = tiny_skia::Transform::identity();
    paint.set_color_rgba8(255, 255, 255, 36);
    pixmap.fill_path(&way, &paint, tiny_skia::FillRule::Winding, flat, None);
    paint.set_color_rgba8(255, 255, 255, 255);
    let line = tiny_skia::Stroke {
        width: pen,
        line_cap: tiny_skia::LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    pixmap.stroke_path(&way, &paint, &line, flat, None);
    Some(ColorImage::from_rgba_premultiplied(
        [side as usize, side as usize],
        pixmap.data(),
    ))
}

/// Paints a picture of a shape in `rect` (a square): its outline in
/// `tint`, faintly filled.
pub fn paint(painter: &Painter, shape: &ShapeItem, rect: Rect, tint: Color32) {
    let ctx = painter.ctx();
    let sharp = ctx.pixels_per_point();
    let across = (rect.width() * sharp).round().max(1.0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for point in &shape.outline {
        (point.x.to_bits(), point.y.to_bits()).hash(&mut hasher);
    }
    let key = (hasher.finish(), across as u32);
    let drawn = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Drawn>>>(Id::unique("broidy-shapes"))
            .clone()
    });
    let Ok(mut drawn) = drawn.lock() else {
        return;
    };
    let texture = (drawn.textures.entry(key))
        .or_insert_with(|| {
            // (A larger picture has a heavier line.)
            let pen = if rect.width() > 48.0 { 2.2 } else { 1.8 };
            let image = pixels(&shape.outline, across, ROOM * sharp, pen * sharp)?;
            Some(ctx.load_texture(format!("shape-{}", shape.id), image, TextureOptions::LINEAR))
        })
        .clone();
    if let Some(texture) = texture {
        let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(texture.id(), rect.expand(ROOM), whole, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::pt;

    #[test]
    fn the_ready_shapes_are_the_engines_with_the_usual_ones_first() {
        assert_eq!((ready().len(), usual().len(), groups().len()), (119, 16, 11));
        assert_eq!(usual()[0].id, "circle");
        assert_eq!(usual()[0].title(), "Circle");
        assert!(is_ready("heart") && !is_ready("own-1"));
        for shape in ready() {
            let group = shape.group.as_deref().expect("a ready shape has its group");
            assert!(groups().iter().any(|(id, _)| *id == group), "{}", shape.id);
            assert!(shape.outline.len() >= 3 && !shape.title().is_empty(), "{}", shape.id);
        }
    }

    #[test]
    fn shapes_found_in_a_file_go_by_its_name() {
        let square = vec![pt(-0.5, -0.5), pt(0.5, -0.5), pt(0.5, 0.5), pt(-0.5, 0.5)];
        let one = OwnShape::named("leaf", std::slice::from_ref(&square));
        assert_eq!(one[0].name, "leaf");
        assert_eq!(one[0].item().outline, square);
        assert_eq!(one[0].item().title(), "leaf");
        assert!(one[0].item().group.is_none());
        let two = OwnShape::named("leaves", &[square.clone(), square]);
        assert_eq!((two[0].name.as_str(), two[1].name.as_str()), ("leaves 1", "leaves 2"));
        assert!(two[0].id.starts_with("own-") && two[0].id != two[1].id && two[0].id != one[0].id);
        // (Kept, and read back.)
        let kept = serde_json::to_string(&one[0]).unwrap();
        assert_eq!(serde_json::from_str::<OwnShape>(&kept).unwrap(), one[0]);
    }

    #[test]
    fn a_shape_is_found_by_part_of_its_name_whatever_its_letters_case_or_accents() {
        assert!(found_by("Coração", "coracao") && found_by("Coração", " COR ") && found_by("Whale", ""));
        assert!(!found_by("Whale", "fox"));
    }

    #[test]
    fn the_catalog_handed_over_is_read_and_what_isnt_one_is_said() {
        let index = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shapes/index.json");
        let catalog = Source::Handed(std::fs::read(index).unwrap()).load().unwrap();
        assert!(catalog.shapes.len() >= 129, "{} shapes", catalog.shapes.len());
        let whale = catalog.shape("whale").expect("no whale");
        let downloaded = DownloadedShape::of(whale);
        assert_eq!(downloaded.item().title(), "Whale");
        assert_eq!(downloaded.item().group.as_deref(), Some(whale.group.as_str()));
        assert!(downloaded.item().outline.len() > 10);
        let kept = serde_json::to_string(&downloaded).unwrap();
        assert_eq!(serde_json::from_str::<DownloadedShape>(&kept).unwrap(), downloaded);
        assert_eq!(Source::Handed(b"<html>".to_vec()).load(), Err(Failure::Unreadable));
    }

    /// (It reaches the repository: asked for by name, with `--ignored`.)
    #[test]
    #[ignore = "reads the catalog from the repository"]
    fn the_catalog_is_read_from_the_repository() {
        let catalog = Source::Repository.load().expect("the catalog, from the repository");
        assert!(catalog.shapes.len() >= 129, "{} shapes", catalog.shapes.len());
        assert!(catalog.shape("circle").is_some());
    }

    #[test]
    fn a_shapes_picture_has_its_outline_and_a_faint_fill() {
        let square = vec![pt(-0.5, -0.5), pt(0.5, -0.5), pt(0.5, 0.5), pt(-0.5, 0.5)];
        let image = pixels(&square, 40.0, 4.0, 2.0).unwrap();
        assert_eq!(image.size, [48, 48]);
        // Nothing in the room round it, its line at the edge, faint inside.
        assert_eq!(image[(0, 0)].a(), 0);
        assert_eq!(image[(4, 24)].a(), 255);
        assert_eq!(image[(24, 24)].a(), 36);
    }
}
