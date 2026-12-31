//! The pictures of the tools' documentation (`docs/tools`): each tool at
//! work in the app, drawn with no window as the screens' tests draw it,
//! cut to what matters and written as PNG, and as GIF where the tool is
//! about a movement.
//!
//! They're made only when asked, by the docs skill
//! (`.claude/skills/broidy-docs`), after a release:
//!
//! ```sh
//! BROIDY_DOCS=write cargo test -p broidy-desktop --test docs -- --ignored
//! ```
//!
//! `BROIDY_DOCS=write` writes them into `docs/tools/images`; the path of
//! a folder in its place writes them there instead, to look at first.
//! Without it every test here does nothing, and in the ordinary `cargo
//! test` they're all ignored. A test is named for its page (`shape_tools`
//! for `shape-tools.md`; `type_tool` for `type.md`, Rust keeping `type` for
//! itself; `index` for the index), so one page's pictures are made again
//! by naming it (`-- --ignored --exact pen`).
//!
//! The same app draws the same pictures: a picture whose pixels haven't
//! changed is left as it is, byte for byte, and a GIF (put together by
//! ffmpeg, the one thing needed besides) is made again only when its
//! frames have changed, as `images/frames.sha256` keeps them.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::icons::{self, Icon};
use broidy_desktop::panels::Panel;
use broidy_desktop::settings::Settings;
use broidy_desktop::shapes;
use broidy_desktop::threads::Thread;
use broidy_desktop::tools::{PLACES, RepeatWay, Tool};
use broidy_engine::geom::{Path as Outline, Transform, pt};
use broidy_engine::io;
use broidy_engine::model::smart::SmartKind;
use broidy_engine::model::{
    BrushStyle, Color, Design, Expression, Eye, EyePair, EyeStyle, FillStitch, Flower, FlowerHandle, FlowerStyle,
    IrisPattern, Object, RunStitch, SatinPattern, SatinStitch, Stitch,
};
use eframe::egui::{self, Color32, CursorIcon, Key, Modifiers, Pos2, Rect, Stroke, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use image::RgbaImage;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// How many pixels a point is: as on a Mac's screen. (A GIF's frames are
/// made half as large, a pixel a point, for the GIFs to stay small.)
const PPP: f32 = 2.0;
/// A GIF's frames come a twelfth and a half of a second apart: so many
/// hundredths of a second. The app's clock goes as far at each step.
const TICK: u32 = 8;
/// How a GIF is made: when this changes, every GIF is made again.
const RECIPE: &str =
    "ffmpeg palettegen max_colors=255 stats_mode=full; paletteuse bayer 5, rectangle; 1 px a point; 8 cs";
/// The zoom the cloth is shown at: twice its size, the stitches seen.
const ZOOM: u32 = 200;

// ------------------------------------------------------------- where

/// Where the pictures go, where they're asked for.
struct Out {
    folder: PathBuf,
}

/// The pictures' folder in the repository.
fn images() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/tools/images")
}

/// Where the pictures are asked to go: `BROIDY_DOCS=write`, into the
/// documentation; a folder's path, there. Unasked, nowhere.
fn out() -> Option<Out> {
    let asked = std::env::var("BROIDY_DOCS").ok().filter(|asked| !asked.is_empty())?;
    let folder = match asked.as_str() {
        "write" => images(),
        folder => PathBuf::from(folder),
    };
    std::fs::create_dir_all(&folder).expect("the pictures' folder");
    Some(Out { folder })
}

/// One test at a time reads and writes the GIFs' sums.
static SUMS: Mutex<()> = Mutex::new(());

impl Out {
    /// Writes a picture as PNG, unless the one there is the same to the
    /// eye: then it's left as it is.
    fn png(&self, name: &str, picture: &RgbaImage) {
        let file = self.folder.join(format!("{name}.png"));
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        if let Ok(old) = image::open(&file)
            && same(&old.to_rgba8(), picture)
        {
            println!("kept {name}.png");
            return;
        }
        let mut bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new_with_quality(
            &mut bytes,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        );
        image::ImageEncoder::write_image(
            encoder,
            picture.as_raw(),
            picture.width(),
            picture.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("the PNG made");
        std::fs::write(&file, bytes).expect("the PNG written");
        println!("wrote {name}.png ({} × {})", picture.width(), picture.height());
    }

    /// Writes a film as a GIF, unless its frames are those it was made
    /// of last time.
    fn gif(&self, name: &str, film: Film) {
        assert!(!film.frames.is_empty(), "{name}: no frames");
        let (wide, tall) = film.frames[0].0.dimensions();
        let mut sum = Sha256::new();
        sum.update(RECIPE.as_bytes());
        sum.update(wide.to_le_bytes());
        sum.update(tall.to_le_bytes());
        for (frame, ticks) in &film.frames {
            sum.update(ticks.to_le_bytes());
            sum.update(frame.as_raw());
        }
        let sum: String = sum.finalize().iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        let file = self.folder.join(format!("{name}.gif"));
        let sums_file = self.folder.join("frames.sha256");
        let _held = SUMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut sums: Vec<(String, String)> = (std::fs::read_to_string(&sums_file).unwrap_or_default().lines())
            .filter_map(|line| line.split_once("  "))
            .map(|(sum, named)| (named.to_string(), sum.to_string()))
            .collect();
        let named = format!("{name}.gif");
        if file.exists() && sums.iter().any(|(was, kept)| *was == named && *kept == sum) {
            println!("kept {named}");
            return;
        }
        // The frames, each once, for as long as it shows; ffmpeg finds
        // the colors they share and puts them together, each frame only
        // where it's changed.
        let room = std::env::temp_dir().join(format!("broidy-docs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&room);
        std::fs::create_dir_all(&room).unwrap();
        let mut list = String::from("ffconcat version 1.0\n");
        for (at, (frame, ticks)) in film.frames.iter().enumerate() {
            frame.save(room.join(format!("{at:04}.png"))).unwrap();
            let _ = writeln!(
                list,
                "file '{at:04}.png'\nduration {:.2}",
                f64::from(ticks * TICK) / 100.0
            );
        }
        // (The last is listed twice, for its time to be kept.)
        let _ = writeln!(list, "file '{:04}.png'", film.frames.len() - 1);
        std::fs::write(room.join("frames.ffconcat"), list).unwrap();
        let made = std::process::Command::new(ffmpeg())
            .current_dir(&room)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "concat",
                "-safe",
                "0",
                "-i",
                "frames.ffconcat",
            ])
            .args([
                "-filter_complex",
                "[0:v]split[a][b];[a]palettegen=max_colors=255:reserve_transparent=1:stats_mode=full[p];\
                 [b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle",
            ])
            .args(["-fps_mode", "vfr", "-loop", "0", "-f", "gif", "film.gif"])
            .output()
            .expect("ffmpeg runs: it puts the GIFs together, and needs to be installed");
        assert!(
            made.status.success(),
            "ffmpeg: {}",
            String::from_utf8_lossy(&made.stderr)
        );
        std::fs::copy(room.join("film.gif"), &file).unwrap();
        let _ = std::fs::remove_dir_all(&room);
        sums.retain(|(was, _)| *was != named);
        sums.push((named.clone(), sum));
        sums.sort();
        let kept: String = sums.iter().map(|(named, sum)| format!("{sum}  {named}\n")).collect();
        std::fs::write(&sums_file, kept).unwrap();
        println!("wrote {named} ({} frames, {wide} × {tall})", film.frames.len());
    }
}

/// Where ffmpeg is: where Homebrew and the systems put it, or on the
/// path.
fn ffmpeg() -> PathBuf {
    for there in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"] {
        if Path::new(there).exists() {
            return PathBuf::from(there);
        }
    }
    PathBuf::from("ffmpeg")
}

/// Whether two pictures are the same to the eye: as large, and no
/// pixel more than a shade apart (what drawing it again on another
/// graphics card may give).
fn same(old: &RgbaImage, new: &RgbaImage) -> bool {
    old.dimensions() == new.dimensions()
        && (old.as_raw().iter())
            .zip(new.as_raw())
            .all(|(a, b)| a.abs_diff(*b) <= 3)
}

// ------------------------------------------------------------ the app

/// Draws the pointer over each frame while it's asked to: the system's
/// pointer isn't in a picture of the app, and a GIF says little without
/// it. It's drawn as the app asks for it: an arrow, a cross, the bar
/// words are typed at, a hand; and nothing where the app draws its own.
struct Pointer {
    shown: Arc<AtomicBool>,
}

impl egui::Plugin for Pointer {
    fn debug_name(&self) -> &'static str {
        "the docs' pointer"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.shown.load(Ordering::Relaxed) {
            return;
        }
        let Some(at) = ctx.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        let icon = ctx.output(|output| output.cursor_icon);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("docs pointer")));
        let ink = Color32::from_gray(20);
        let lines = |painter: &egui::Painter, pieces: &[(egui::Vec2, egui::Vec2)]| {
            for (width, color) in [(3.0, Color32::WHITE), (1.0, ink)] {
                for (from, to) in pieces {
                    painter.line_segment([at + *from, at + *to], Stroke::new(width, color));
                }
            }
        };
        match icon {
            CursorIcon::None => {}
            CursorIcon::Crosshair => lines(
                &painter,
                &[(vec2(-9.0, 0.0), vec2(9.0, 0.0)), (vec2(0.0, -9.0), vec2(0.0, 9.0))],
            ),
            CursorIcon::Text => lines(
                &painter,
                &[
                    (vec2(0.0, -8.0), vec2(0.0, 8.0)),
                    (vec2(-3.0, -8.0), vec2(3.0, -8.0)),
                    (vec2(-3.0, 8.0), vec2(3.0, 8.0)),
                ],
            ),
            CursorIcon::ResizeHorizontal | CursorIcon::ResizeColumn => lines(
                &painter,
                &[
                    (vec2(-8.0, 0.0), vec2(8.0, 0.0)),
                    (vec2(-8.0, 0.0), vec2(-5.0, -3.0)),
                    (vec2(-8.0, 0.0), vec2(-5.0, 3.0)),
                    (vec2(8.0, 0.0), vec2(5.0, -3.0)),
                    (vec2(8.0, 0.0), vec2(5.0, 3.0)),
                ],
            ),
            CursorIcon::ResizeVertical | CursorIcon::ResizeRow => lines(
                &painter,
                &[
                    (vec2(0.0, -8.0), vec2(0.0, 8.0)),
                    (vec2(0.0, -8.0), vec2(-3.0, -5.0)),
                    (vec2(0.0, -8.0), vec2(3.0, -5.0)),
                    (vec2(0.0, 8.0), vec2(-3.0, 5.0)),
                    (vec2(0.0, 8.0), vec2(3.0, 5.0)),
                ],
            ),
            CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move | CursorIcon::AllScroll => {
                painter.circle_filled(at, 10.0, Color32::from_white_alpha(210));
                icons::paint(&painter, Icon::Hand, Rect::from_center_size(at, vec2(16.0, 16.0)), ink);
            }
            _ => {
                // An arrow, its tip where the pointer is.
                let arrow = [
                    (0.0, 0.0),
                    (0.0, 16.0),
                    (4.0, 12.5),
                    (6.8, 18.5),
                    (9.2, 17.4),
                    (6.5, 11.6),
                    (11.5, 11.6),
                ]
                .map(|(x, y)| at + vec2(x, y))
                .to_vec();
                painter.add(egui::Shape::Path(egui::epaint::PathShape {
                    points: arrow,
                    closed: true,
                    fill: ink,
                    stroke: Stroke::new(1.5, Color32::WHITE).into(),
                }));
            }
        }
    }
}

/// The app as the screens' tests draw it, in the light look with the
/// thread drawn as yarn (as the README's pictures are), at work on a new
/// design. Never the settings of whoever runs it, nor their clipboard.
fn harness<'a>() -> (Harness<'a, App>, Arc<AtomicBool>) {
    let shown = Arc::new(AtomicBool::new(false));
    let pointer = Pointer { shown: shown.clone() };
    let mut settings = Settings::default();
    settings.look.realistic_thread = true;
    let harness = Harness::builder()
        .with_size(vec2(1180.0, 760.0))
        .with_pixels_per_point(PPP)
        .with_theme(egui::Theme::Light)
        .with_step_dt(TICK as f32 / 100.0)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |created| {
            created.egui_ctx.add_plugin(pointer);
            let mut app = App::new(&created.egui_ctx, settings, MenuBar::Systems);
            app.clipboard = Clipboard::Handed(None);
            app.run(Command::New, &created.egui_ctx);
            app
        });
    (harness, shown)
}

/// A scene: the app, whether the pointer's drawn, and what's filmed.
struct Scene<'a> {
    h: Harness<'a, App>,
    pointer: Arc<AtomicBool>,
    /// The folder the design's file was written in, where one was.
    room: Option<PathBuf>,
    /// The GIF being filmed, where one is.
    film: Option<Film>,
}

impl Drop for Scene<'_> {
    fn drop(&mut self) {
        if let Some(room) = &self.room {
            let _ = std::fs::remove_dir_all(room);
        }
    }
}

impl<'a> Scene<'a> {
    /// A new design, with a tool in hand.
    fn new(tool: Tool) -> Scene<'a> {
        let (h, pointer) = harness();
        let mut scene = Scene {
            h,
            pointer,
            room: None,
            film: None,
        };
        scene.h.run_steps(3);
        scene.zoom();
        scene.take(tool);
        scene
    }

    /// A design of these objects, opened, with a tool in hand.
    fn with(name: &str, objects: Vec<Object>, tool: Tool) -> Scene<'a> {
        let mut design = Design::new(name);
        for object in objects {
            design.add(object);
        }
        Scene::opened(design, tool)
    }

    /// A design made beforehand (one with a smart object in it), opened,
    /// with a tool in hand.
    fn opened(design: Design, tool: Tool) -> Scene<'a> {
        let (h, pointer) = harness();
        let name = design.name.clone();
        let room = std::env::temp_dir().join(format!("broidy-docs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&room);
        std::fs::create_dir_all(&room).unwrap();
        let file = room.join(format!("{name}.svg"));
        std::fs::write(&file, io::design_to_svg(&design)).unwrap();
        let mut scene = Scene {
            h,
            pointer,
            room: Some(room),
            film: None,
        };
        scene.h.run_steps(3);
        scene.app().open(&file);
        scene.until("the design to open", |app| app.opening().is_empty());
        scene.h.run_steps(2);
        scene.zoom();
        scene.take(tool);
        scene
    }

    fn app(&mut self) -> &mut App {
        self.h.state_mut()
    }

    fn take(&mut self, tool: Tool) {
        self.app().tools.take(tool);
        self.h.run_steps(2);
    }

    fn run(&mut self, command: Command) {
        let ctx = self.h.ctx.clone();
        self.app().run(command, &ctx);
        self.h.run_steps(2);
    }

    /// The cloth at twice its size, about the hoop's middle.
    fn zoom(&mut self) {
        for _ in 0..8 {
            if self.h.state().zoom_percent() >= ZOOM {
                break;
            }
            self.run(Command::ZoomIn);
        }
        assert_eq!(self.h.state().zoom_percent(), ZOOM);
    }

    fn until(&mut self, what: &str, so: impl Fn(&App) -> bool) {
        for _ in 0..500 {
            self.h.run_steps(1);
            if so(self.h.state()) {
                self.h.run_steps(1);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("waited too long for {what}");
    }

    /// Draws for a while, for what's drawn off to the side (the smart
    /// objects' pictures, the shapes') to come in: until the screen
    /// hasn't changed for a second and a half.
    fn settle(&mut self) {
        for _ in 0..30 {
            self.h.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut was = self.h.render().expect("the screen is drawn");
        let mut still = 0;
        for _ in 0..120 {
            for _ in 0..5 {
                self.h.run_steps(2);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let now = self.h.render().expect("the screen is drawn");
            still = if now == was { still + 1 } else { 0 };
            if still == 3 {
                return;
            }
            was = now;
        }
        panic!("the screen never came to rest");
    }

    /// Waits for the tiles called so (the generators' styles and
    /// presets) to have their pictures: each is sewn by the engine off to
    /// the side, and some take long, more so in a build for tests; a
    /// screen at rest isn't one with all of them in. A tile has its
    /// picture once there's ink on it, over its name: some pixels far from
    /// the cloth's color at its corner. (The tiles within `room` alone: a
    /// bar's tile of the same name may be under the presets' popover.)
    fn pictures_in(&mut self, names: &[&str], room: Rect) {
        let tiles: Vec<(String, Rect)> = (names.iter())
            .flat_map(|name| (self.h.query_all_by_label(name)).map(|node| (name.to_string(), node.rect())))
            .filter(|(_, tile)| room.contains_rect(*tile))
            .collect();
        assert!(!tiles.is_empty(), "no tiles called {names:?}");
        let mut waiting = Vec::new();
        for _ in 0..600 {
            let screen = self.h.render().expect("the screen is drawn");
            let px = |v: f32| (v * PPP).round() as u32;
            waiting = (tiles.iter())
                .filter(|(_, tile)| {
                    // The picture's square: the top of the tile, in from
                    // its edge, clear of the name under it.
                    let (left, top) = (px(tile.left() + 8.0), px(tile.top() + 8.0));
                    let (right, bottom) = (px(tile.right() - 8.0), px(tile.top() + tile.height() * 0.5));
                    let ground = screen.get_pixel(left, top).0;
                    let inked = (top..bottom)
                        .flat_map(|y| (left..right).map(move |x| (x, y)))
                        .filter(|(x, y)| {
                            let pixel = screen.get_pixel(*x, *y).0;
                            (0..3).map(|c| pixel[c].abs_diff(ground[c]) as u32).sum::<u32>() > 90
                        })
                        .count();
                    inked < 20
                })
                .map(|(name, _)| name.clone())
                .collect();
            if waiting.is_empty() {
                // (And what came in with them, drawn.)
                self.settle();
                return;
            }
            for _ in 0..4 {
                self.h.run_steps(1);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        panic!("these never had their pictures: {waiting:?}");
    }

    /// A place of the cloth on the screen, mm from the hoop's middle.
    fn at(&self, (x, y): (f64, f64)) -> Pos2 {
        self.h.state().on_screen(pt(x, y))
    }

    fn objects(&self) -> Vec<Object> {
        self.h.state().document().design.objects.clone()
    }

    /// Whether the pointer's drawn in what's shown from now on.
    fn pointer(&mut self, shown: bool) {
        self.pointer.store(shown, Ordering::Relaxed);
        self.h.run_steps(1);
    }

    /// The pointer gone from the window: nothing's hovered.
    fn away(&mut self) {
        self.h.event(egui::Event::PointerGone);
        self.h.run_steps(2);
    }

    fn held(&mut self, keys: Modifiers) {
        self.h.event(egui::Event::ModifiersChanged(keys));
        self.h.run_steps(1);
    }

    /// The pointer moved to a place of the screen.
    fn hover(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.h.run_steps(1);
    }

    fn button(&mut self, at: Pos2, pressed: bool, button: egui::PointerButton) {
        self.h.event(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.h.run_steps(1);
    }

    fn down(&mut self, at: Pos2) {
        self.button(at, true, egui::PointerButton::Primary);
    }

    fn up(&mut self, at: Pos2) {
        self.button(at, false, egui::PointerButton::Primary);
    }

    /// A click there, the pointer staying where it is.
    fn click(&mut self, at: Pos2) {
        self.hover(at);
        self.down(at);
        self.up(at);
        self.h.run_steps(1);
    }

    /// Two clicks there, one straight after the other.
    fn click_twice(&mut self, at: Pos2) {
        self.hover(at);
        for pressed in [true, false, true, false] {
            self.h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        self.h.run_steps(2);
    }

    /// A click on what's called so (a button, a tile), the one there is.
    fn click_on(&mut self, name: &str) {
        let at = self.rect_of(name).center();
        self.click(at);
    }

    /// Words typed.
    fn text(&mut self, words: &str) {
        self.h.event(egui::Event::Text(words.to_string()));
        self.h.run_steps(1);
    }

    fn key(&mut self, key: Key) {
        self.h.key_press(key);
        self.h.run_steps(2);
    }

    /// Where what's called so is on the screen: the first of them.
    fn rect_of(&self, name: &str) -> Rect {
        let first = self.h.query_all_by_label(name).next();
        first.unwrap_or_else(|| panic!("{name} on the screen")).rect()
    }

    /// Where what's called so is in the bar under the cloth.
    fn in_bar(&self, name: &str) -> Rect {
        let bar = self.bar().expect("a bar under the cloth");
        (self.h.query_all_by_label(name))
            .map(|node| node.rect())
            .find(|rect| bar.contains_rect(*rect))
            .unwrap_or_else(|| panic!("{name} in the bar"))
    }

    /// The bar under the cloth, where one shows: the tool's, the
    /// selection's (and Nodes'), or another's.
    fn bar(&self) -> Option<Rect> {
        let ctx = &self.h.ctx;
        [
            "tool-settings",
            "selection-bar",
            "stitches-by-hand-bar",
            "sewing-point-bar",
        ]
        .into_iter()
        .map(egui::Id::unique)
        .filter(|id| ctx.memory(|memory| memory.areas().is_visible(&egui::LayerId::new(egui::Order::Middle, *id))))
        .find_map(|id| ctx.memory(|memory| memory.area_rect(id)))
    }

    /// What's shown over the rest, beside a button or over the bar (a
    /// popover, a menu, a list), with its shadow: all of them, where
    /// there are more.
    fn popup(&self) -> Rect {
        let ctx = &self.h.ctx;
        let shown = ctx.memory(|memory| {
            let mut layers: Vec<egui::LayerId> = (memory.areas().visible_layer_ids().into_iter())
                .filter(|layer| layer.order == egui::Order::Foreground)
                .collect();
            layers.sort_by_key(|layer| layer.id.value());
            (layers.into_iter())
                .filter_map(|layer| memory.area_rect(layer.id))
                .reduce(|all, rect| all.union(rect))
        });
        shown.expect("something shown over the rest").expand(12.0)
    }

    /// The bar under the cloth, with its shadow.
    fn bar_alone(&self) -> Rect {
        self.bar().expect("a bar under the cloth").expand2(vec2(10.0, 8.0))
    }

    /// The part of the cloth round these places (mm: left, top, right,
    /// bottom), `room` more each way, and round the bar under the
    /// cloth where there is one: within the cloth's room.
    fn around(&self, (left, top, right, bottom): (f64, f64, f64, f64), room: f32) -> Rect {
        let mut rect = Rect::from_two_pos(self.at((left, top)), self.at((right, bottom))).expand(room);
        if let Some(bar) = self.bar() {
            rect = rect.union(bar.expand(12.0));
        }
        rect.intersect(self.h.state().cloth_room())
    }

    /// The panels down the right of the work area.
    fn panels(&self) -> Rect {
        let room = self.h.state().cloth_room();
        Rect::from_min_max(pos2(room.right(), 52.0), pos2(1180.0, room.bottom()))
    }

    /// The screen as it's drawn now, cut to `crop` (points).
    fn shot(&mut self, crop: Rect) -> RgbaImage {
        let picture = self.h.render().expect("the screen is drawn");
        let px = |v: f32| (v * PPP).round() as u32;
        let (x, y) = (px(crop.left()), px(crop.top()));
        let (wide, tall) = (px(crop.right()) - x, px(crop.bottom()) - y);
        image::imageops::crop_imm(&picture, x, y, wide, tall).to_image()
    }
}

/// Half as large: each pixel the mean of four.
fn half(picture: &RgbaImage) -> RgbaImage {
    let (wide, tall) = (picture.width() / 2, picture.height() / 2);
    RgbaImage::from_fn(wide, tall, |x, y| {
        let mut sum = [0u32; 4];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let pixel = picture.get_pixel(2 * x + dx, 2 * y + dy).0;
            for (sum, value) in sum.iter_mut().zip(pixel) {
                *sum += u32::from(value);
            }
        }
        image::Rgba(sum.map(|sum| ((sum + 2) / 4) as u8))
    })
}

/// The frames of a GIF: the same part of the screen each time, each
/// frame shown for so many ticks.
struct Film {
    crop: Rect,
    frames: Vec<(RgbaImage, u32)>,
}

impl Scene<'_> {
    /// Starts filming this part of the screen: what's done from now on
    /// is a frame at each step, the pointer drawn.
    fn film(&mut self, crop: Rect) {
        self.pointer(true);
        self.film = Some(Film {
            crop,
            frames: Vec::new(),
        });
        self.frame(6);
    }

    /// The film made since it started; and no more filming.
    fn cut(&mut self) -> Film {
        let film = self.film.take().expect("a film rolling");
        self.pointer(false);
        film
    }

    /// The screen as it is now, for so many ticks, where it's filmed.
    fn frame(&mut self, ticks: u32) {
        let Some(crop) = self.film.as_ref().map(|film| film.crop) else {
            return;
        };
        let frame = half(&self.shot(crop));
        let film = self.film.as_mut().expect("a film rolling");
        match film.frames.last_mut() {
            Some((last, shown)) if *last == frame => *shown += ticks,
            _ => film.frames.push((frame, ticks)),
        }
    }

    /// Holds the last frame a while longer.
    fn hold(&mut self, ticks: u32) {
        if let Some((_, shown)) = self.film.as_mut().and_then(|film| film.frames.last_mut()) {
            *shown += ticks;
        }
    }

    /// Moves the pointer from where it is to a place of the screen, a
    /// frame at each of `steps`, eased in and out.
    fn glide(&mut self, to: Pos2, steps: usize) {
        let from = (self.h.ctx.input(|input| input.pointer.hover_pos())).unwrap_or(to);
        for step in 1..=steps {
            let share = step as f32 / steps as f32;
            let share = share * share * (3.0 - 2.0 * share);
            self.hover(from + (to - from) * share);
            self.frame(1);
        }
    }

    fn glide_mm(&mut self, to: (f64, f64), steps: usize) {
        let to = self.at(to);
        self.glide(to, steps);
    }

    /// Presses at the first of these places of the screen, goes through
    /// the rest a frame at each, and lets go at the last.
    fn drag(&mut self, places: &[Pos2]) {
        self.hover(places[0]);
        self.frame(2);
        self.down(places[0]);
        self.frame(1);
        for at in &places[1..] {
            self.hover(*at);
            self.frame(1);
        }
        self.up(places[places.len() - 1]);
        self.h.run_steps(1);
        self.frame(2);
    }

    /// The same, through places of the cloth (mm).
    fn drag_mm(&mut self, places: &[(f64, f64)]) {
        let places: Vec<Pos2> = places.iter().map(|at| self.at(*at)).collect();
        self.drag(&places);
    }

    /// A click at a place of the screen, filmed: the pointer goes there
    /// and clicks.
    fn tap(&mut self, at: Pos2) {
        self.glide(at, 6);
        self.frame(1);
        self.down(at);
        self.up(at);
        self.h.run_steps(1);
        self.frame(4);
    }

    fn tap_mm(&mut self, at: (f64, f64)) {
        let at = self.at(at);
        self.tap(at);
    }

    /// Words typed a letter at a time, filmed.
    fn type_out(&mut self, words: &str) {
        for letter in words.chars() {
            self.text(&letter.to_string());
            self.frame(1);
        }
    }

    /// A still: the screen cut to `crop`, as it is.
    fn still(&mut self, out: &Out, name: &str, crop: Rect) {
        let picture = self.shot(crop);
        out.png(name, &picture);
    }
}

/// The places between two, `steps` of them after the first, the last `to`.
fn line_of(from: Pos2, to: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|step| from + (to - from) * (step as f32 / steps as f32))
        .collect()
}

/// The same between places of the cloth.
fn line_mm(from: (f64, f64), to: (f64, f64), steps: usize) -> Vec<(f64, f64)> {
    (0..=steps)
        .map(|step| {
            let share = step as f64 / steps as f64;
            (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share)
        })
        .collect()
}

// --------------------------------------------------------- the designs

const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);
const CORAL: Color = Color::rgb(0xE0, 0x5A, 0x47);
const TEAL: Color = Color::rgb(0x1F, 0x8A, 0x83);
const GOLD: Color = Color::rgb(0xF2, 0xB1, 0x34);
const ROSE: Color = Color::rgb(0xD9, 0x4F, 0x8A);
const LEAF: Color = Color::rgb(0x3E, 0x8E, 0x41);

/// A ready shape, `side` mm across, its middle at `at`, filled in a thread.
fn shape(id: &str, side: f64, at: (f64, f64), thread: Color) -> Object {
    let item = shapes::item(id, &Settings::default()).unwrap_or_else(|| panic!("the shape {id}"));
    let mut object = shapes::objects(&item, side, thread).remove(0);
    object.transform(Transform::translate(pt(at.0, at.1)));
    object
}

fn filled(path: Outline, thread: Color) -> Object {
    Object::new(path, Stitch::Fill(FillStitch::default()), thread)
}

fn run(path: Outline, thread: Color) -> Object {
    Object::new(path, Stitch::Run(RunStitch::default()), thread)
}

fn satin_line(path: Outline, width: f64, thread: Color) -> Object {
    Object::new(path, Stitch::Satin(SatinStitch::of_width(width)), thread)
}

/// A path from SVG's words for one, in mm.
fn svg(d: &str) -> Outline {
    Outline::from_svg(d).unwrap_or_else(|error| panic!("{d}: {error:?}"))
}

/// A wave across, from `from` to `to` mm along, at `down`, `up` mm
/// either way.
fn wave(from: f64, to: f64, down: f64, up: f64, points: usize) -> Vec<(f64, f64)> {
    (0..=points)
        .map(|i| {
            let along = i as f64 / points as f64;
            (
                from + (to - from) * along,
                down - up * (along * std::f64::consts::TAU).sin(),
            )
        })
        .collect()
}

/// A loop round a middle, `wide` by `tall` mm, a little uneven (an egg's
/// shape), as a hand draws it, closed where it began.
fn round_by_hand(middle: (f64, f64), wide: f64, tall: f64, points: usize) -> Vec<(f64, f64)> {
    (0..=points)
        .map(|i| {
            let turn = i as f64 / points as f64 * std::f64::consts::TAU;
            let wobble = 1.0 + 0.06 * (2.0 * turn + 0.7).sin();
            (
                middle.0 + wide / 2.0 * wobble * turn.cos(),
                middle.1 + tall / 2.0 * wobble * turn.sin(),
            )
        })
        .collect()
}

/// A point of a cubic curve.
fn bezier(points: [(f64, f64); 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let [a, b, c, d] = points;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    (
        w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0,
        w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1,
    )
}

/// A tool's name as a file's: "Satin Column" is satin-column.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for letter in name.chars() {
        if letter.is_ascii_alphanumeric() {
            slug.push(letter.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_string()
}

const SHIFT: Modifiers = Modifiers::SHIFT;
const NONE: Modifiers = Modifiers::NONE;

// -------------------------------------------------------- the index

/// Each tool's icon, as its button in the tools' bar has it (on the
/// bar's ground, its corners round), for the index; and the bar itself,
/// in two columns, every tool in it.
#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn index() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Select);
    // The bar, two columns wide: from the arrows at its head to the
    // thread's dot.
    scene.click_on("Show the tools in two columns");
    scene.away();
    let dot = scene.rect_of("Thread color");
    let bar = Rect::from_min_max(pos2(0.0, 52.0), pos2(78.0, dot.bottom() + 10.0));
    scene.still(&out, "tools-bar", bar);
    scene.click_on("Show the tools in one column");
    scene.away();
    let dot = scene.rect_of("Thread color");
    let bar = Rect::from_min_max(pos2(0.0, 52.0), pos2(44.0, dot.bottom() + 10.0));
    scene.still(&out, "tools-bar-one-column", bar);

    // The icons: each tool's, and Smart Objects'.
    let every: Vec<(String, Icon)> = (PLACES.iter())
        .flat_map(|tools| tools.iter())
        .map(|tool| (slug(tool.name()), tool.icon()))
        .chain([("smart-objects".to_string(), Icon::SmartObjects)])
        .collect();
    let drawn = every.clone();
    let mut tiles = Harness::builder()
        .with_size(vec2(36.0 * every.len() as f32, 36.0))
        .with_pixels_per_point(PPP)
        .with_theme(egui::Theme::Light)
        .with_render_cursor(false)
        .wgpu()
        .build_ui(move |ui| {
            let colors = broidy_desktop::theme::palette(ui.ctx());
            for (at, (_, icon)) in drawn.iter().enumerate() {
                let tile = Rect::from_min_size(pos2(36.0 * at as f32 + 2.0, 2.0), vec2(32.0, 32.0));
                ui.painter().rect(
                    tile,
                    egui::CornerRadius::same(8),
                    colors.bar,
                    Stroke::new(1.0, colors.divider),
                    egui::StrokeKind::Inside,
                );
                icons::paint(
                    ui.painter(),
                    *icon,
                    Rect::from_center_size(tile.center(), vec2(18.0, 18.0)),
                    colors.icon(),
                );
            }
        });
    tiles.run_steps(3);
    let picture = tiles.render().expect("the icons drawn");
    for (at, (name, _)) in every.iter().enumerate() {
        let x = ((36.0 * at as f32 + 2.0) * PPP) as u32;
        let side = (32.0 * PPP) as u32;
        let tile = image::imageops::crop_imm(&picture, x, (2.0 * PPP) as u32, side, side).to_image();
        out.png(&format!("icons/{name}"), &tile);
    }
}

// -------------------------------------------------- the arrow, the hand

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn select() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with(
        "Select",
        vec![
            shape("heart", 22.0, (-22.0, -8.0), CORAL),
            shape("star", 22.0, (20.0, 8.0), TEAL),
        ],
        Tool::Select,
    );
    // (Its bar shows once something's picked: the picture is cut round
    // it.)
    scene.click(scene.at((-22.0, -8.0)));
    let crop = scene.around((-40.0, -24.0, 40.0, 22.0), 10.0);
    scene.key(Key::Escape);
    scene.hover(scene.at((6.0, 24.0)));
    scene.film(crop);
    // A click picks the heart; dragged, it's moved, and lined up with
    // the star as its middle comes level with the star's.
    scene.tap_mm((-22.0, -8.0));
    scene.hold(8);
    let path = line_of(scene.at((-22.0, -6.0)), scene.at((-18.0, 10.0)), 16);
    scene.drag(&path);
    scene.hold(10);
    // A corner of its frame, dragged out: larger.
    let frame = scene.h.state().document().extent().expect("something picked");
    let corner = scene.at((frame.max.x, frame.max.y)) + vec2(6.0, 6.0);
    scene.glide(corner, 8);
    scene.drag(&line_of(corner, corner + vec2(26.0, 22.0), 10));
    scene.hold(8);
    // The knob over the frame, taken round: turned.
    let frame = scene.h.state().document().extent().expect("something picked");
    let (top, middle) = (
        scene.at((frame.center().x, frame.min.y)),
        scene.at((frame.center().x, frame.center().y)),
    );
    let knob = pos2(top.x, top.y - 6.0 - 24.0);
    scene.glide(knob, 8);
    let far = middle.y - knob.y;
    let round: Vec<Pos2> = (0..=12)
        .map(|step| {
            let turn = -std::f32::consts::FRAC_PI_2 + step as f32 / 12.0 * 0.6;
            middle + vec2(turn.cos(), turn.sin()) * far
        })
        .collect();
    scene.drag(&round);
    scene.hold(20);
    out.gif("select", scene.cut());
    scene.away();
    scene.still(&out, "select", crop);

    // One corner alone rounded: its ball dragged in with Option (Alt)
    // held, and the radius beside the pointer saying so.
    let square = Outline::rect(broidy_engine::geom::Rect::new(pt(-14.0, -24.0), pt(14.0, 2.0)));
    let mut scene = Scene::with("One corner", vec![filled(square, CORAL)], Tool::Select);
    scene.click(scene.at((0.0, -11.0)));
    scene.hover(scene.at((30.0, 10.0)));
    let corner = pt(-14.0, -24.0);
    let ball = (scene.app().corner_balls().into_iter())
        .map(|(at, _)| at)
        .min_by(|a, b| a.distance(corner).total_cmp(&b.distance(corner)))
        .expect("a ball in each corner");
    let crop = Rect::from_min_max(scene.at((-21.0, -31.0)), scene.at((25.0, 7.0)));
    scene.hover(scene.at((ball.x, ball.y)));
    scene.held(Modifiers::ALT);
    scene.down(scene.at((ball.x, ball.y)));
    for step in 1..=6 {
        let far = 6.0 * f64::from(step) / 6.0;
        scene.hover(scene.at((ball.x + far, ball.y + far)));
    }
    let said = scene.app().corner_said().expect("the radius said");
    assert!(said.ends_with("One corner"), "{said}");
    scene.pointer(true);
    scene.still(&out, "select-one-corner", crop);
    scene.pointer(false);
    scene.up(scene.at((ball.x + 6.0, ball.y + 6.0)));
    scene.held(NONE);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn nodes() {
    let Some(out) = out() else {
        return;
    };
    let blob = svg("M -18 -2 C -18 -15 -3 -20 6 -14 L 16 -6 C 20 4 12 12 2 12 C -8 12 -18 8 -18 -2 Z");
    let mut scene = Scene::with("Nodes", vec![filled(blob, TEAL)], Tool::Nodes);
    // (The bar shows once it's picked: the picture is cut round it.)
    scene.click(scene.at((0.0, -2.0)));
    let crop = scene.around((-26.0, -26.0, 26.0, 18.0), 8.0);
    scene.key(Key::Escape);
    scene.hover(scene.at((22.0, 18.0)));
    scene.film(crop);
    // Picked, its nodes show.
    scene.tap_mm((0.0, -2.0));
    scene.hold(10);
    let nodes = scene.objects()[0].nodes().expect("its nodes");
    let count = nodes.points.len();
    // A node dragged goes where it's taken, its handles with it.
    let node = nodes.points[1].at;
    let to = (node.x + 4.0, node.y - 6.0);
    scene.glide_mm((node.x, node.y), 8);
    scene.drag_mm(&line_mm((node.x, node.y), to, 10));
    scene.hold(8);
    let moved = scene.objects()[0].nodes().expect("its nodes").points[1].at;
    assert!(moved.distance(pt(to.0, to.1)) < 0.5, "the node went to {moved:?}");
    // A stretch between two dragged: bent.
    let nodes = scene.objects()[0].nodes().expect("its nodes");
    let along = nodes.place(2, 0.5).expect("a place along it");
    scene.glide_mm((along.x, along.y), 8);
    scene.drag_mm(&line_mm((along.x, along.y), (along.x + 3.0, along.y + 4.0), 10));
    scene.hold(8);
    // A place on the outline clicked twice: a node more.
    let nodes = scene.objects()[0].nodes().expect("its nodes");
    let along = nodes.place(3, 0.5).expect("a place along it");
    scene.glide_mm((along.x, along.y), 8);
    let at = scene.at((along.x, along.y));
    scene.click_twice(at);
    scene.frame(4);
    scene.hold(20);
    let now = scene.objects()[0].nodes().expect("its nodes").points.len();
    assert_eq!(now, count + 1, "a node more");
    out.gif("nodes", scene.cut());
    scene.away();
    scene.still(&out, "nodes", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn hand() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with(
        "Hand",
        vec![
            shape("heart", 20.0, (-20.0, -6.0), CORAL),
            shape("star", 20.0, (18.0, -8.0), GOLD),
            shape("circle", 14.0, (0.0, 16.0), TEAL),
        ],
        Tool::Hand,
    );
    let room = scene.h.state().cloth_room();
    let crop = Rect::from_center_size(room.center(), vec2(460.0, 300.0));
    scene.hover(room.center() + vec2(60.0, 90.0));
    scene.film(crop);
    let from = room.center() + vec2(20.0, 30.0);
    scene.glide(from, 6);
    let path: Vec<Pos2> = (0..=16)
        .map(|step| {
            let share = step as f32 / 16.0;
            from + vec2(-110.0 * share, -50.0 * (share * std::f32::consts::PI).sin())
        })
        .collect();
    scene.drag(&path);
    scene.hold(20);
    out.gif("hand", scene.cut());
}

// --------------------------------------------- what's drawn by hand

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn running_stitch() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Run);
    let crop = scene.around((-38.0, -14.0, 38.0, 12.0), 10.0);
    scene.hover(scene.at((10.0, 26.0)));
    scene.film(crop);
    let places = wave(-34.0, 34.0, -2.0, 9.0, 40);
    scene.glide_mm(places[0], 8);
    scene.drag_mm(&places);
    scene.hold(20);
    out.gif("running-stitch", scene.cut());
    scene.still(&out, "running-stitch", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn line() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Line);
    let crop = scene.around((-38.0, -24.0, 38.0, 20.0), 10.0);
    scene.hover(scene.at((10.0, 26.0)));
    scene.film(crop);
    // A straight line, from the press to where it's let go.
    scene.glide_mm((-34.0, -18.0), 8);
    scene.drag_mm(&line_mm((-34.0, -18.0), (32.0, -10.0), 14));
    scene.hold(8);
    // With Shift held: at the nearest of the angles an eighth of a turn
    // apart, here half way between level and upright.
    scene.glide_mm((-30.0, 16.0), 8);
    scene.held(SHIFT);
    scene.drag_mm(&line_mm((-30.0, 16.0), (2.0, -10.0), 14));
    scene.held(NONE);
    scene.hold(20);
    out.gif("line", scene.cut());
    scene.still(&out, "line", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn shape_tools() {
    let Some(out) = out() else {
        return;
    };
    // The four, one after the other, each by its key.
    let mut scene = Scene::new(Tool::Star);
    let crop = scene.around((-44.0, -30.0, 44.0, 22.0), 8.0);
    scene.take(Tool::Rectangle);
    scene.hover(scene.at((0.0, 24.0)));
    scene.film(crop);
    scene.glide_mm((-40.0, -26.0), 8);
    scene.drag_mm(&line_mm((-40.0, -26.0), (-16.0, -6.0), 12));
    scene.hold(4);
    scene.key(Key::K);
    scene.frame(2);
    scene.glide_mm((-8.0, -26.0), 8);
    scene.drag_mm(&line_mm((-8.0, -26.0), (16.0, -6.0), 12));
    scene.hold(4);
    // A polygon from its middle: dragged round, it turns.
    scene.key(Key::J);
    scene.frame(2);
    let middle = (30.0, -16.0);
    scene.glide_mm(middle, 8);
    let round: Vec<(f64, f64)> = std::iter::once(middle)
        .chain((0..=12).map(|step| {
            let share = step as f64 / 12.0;
            let turn = -1.9 + share * 0.9;
            let far = 3.0 + 6.5 * share.min(0.6) / 0.6;
            (middle.0 + far * turn.cos(), middle.1 + far * turn.sin())
        }))
        .collect();
    scene.drag_mm(&round);
    scene.hold(4);
    // A star the same: with ↑ pressed as it's drawn, a point more.
    scene.key(Key::Z);
    scene.frame(2);
    let middle = (-24.0, 8.0);
    scene.glide_mm(middle, 8);
    let at = scene.at(middle);
    scene.down(at);
    scene.frame(1);
    for step in 1..=8 {
        let share = f64::from(step) / 8.0;
        let turn = -std::f64::consts::FRAC_PI_2 - 0.4 + share * 0.4;
        let to = scene.at((
            middle.0 + 11.0 * share * turn.cos(),
            middle.1 + 11.0 * share * turn.sin(),
        ));
        scene.hover(to);
        scene.frame(1);
    }
    for _ in 0..2 {
        scene.key(Key::ArrowUp);
        scene.frame(4);
    }
    let end = scene.at((middle.0, middle.1 - 11.0));
    scene.hover(end);
    scene.frame(1);
    scene.up(end);
    scene.frame(2);
    scene.hold(20);
    out.gif("shape-tools", scene.cut());

    // Their bars: a polygon's sides, a star's points and how far in its
    // notches are.
    scene.away();
    scene.still(&out, "star-bar", scene.bar_alone());
    scene.take(Tool::Polygon);
    scene.still(&out, "polygon-bar", scene.bar_alone());

    // Where the pointer's in line with a corner of what's there before
    // it's pressed: a red line, and "align".
    let mut scene = Scene::with(
        "In line",
        vec![
            filled(
                Outline::rect(broidy_engine::geom::Rect::new(pt(-36.0, -24.0), pt(-14.0, -6.0))),
                TEAL,
            ),
            filled(
                Outline::rect(broidy_engine::geom::Rect::new(pt(8.0, 4.0), pt(30.0, 18.0))),
                CORAL,
            ),
        ],
        Tool::Rectangle,
    );
    scene.pointer(true);
    scene.hover(scene.at((19.3, -6.3)));
    scene.h.run_steps(2);
    let crop = scene.around((-40.0, -30.0, 36.0, 24.0), 8.0);
    scene.still(&out, "shape-tools-in-line", crop);
    scene.pointer(false);

    // The tools behind the running stitch's place: the other button on it.
    let mut scene = Scene::new(Tool::Select);
    scene.h.get_by_label("Running stitch").click_secondary();
    scene.h.run_steps(4);
    let menu = scene.popup();
    let crop = Rect::from_min_max(pos2(0.0, menu.top()), menu.max);
    scene.still(&out, "shape-tools-behind", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn border() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with("Border", vec![shape("star", 32.0, (0.0, -4.0), GOLD)], Tool::Border);
    let crop = scene.around((-24.0, -24.0, 24.0, 16.0), 12.0);
    scene.hover(scene.at((22.0, 20.0)));
    scene.film(crop);
    scene.tap_mm((0.0, -4.0));
    scene.hold(24);
    out.gif("border", scene.cut());
    scene.away();
    scene.still(&out, "border", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn satin() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Satin);
    let crop = scene.around((-38.0, -18.0, 38.0, 10.0), 10.0);
    scene.hover(scene.at((10.0, 16.0)));
    scene.film(crop);
    let places = wave(-34.0, 34.0, -6.0, 8.0, 40);
    scene.glide_mm(places[0], 8);
    scene.drag_mm(&places);
    scene.hold(20);
    out.gif("satin", scene.cut());
    scene.still(&out, "satin", crop);

    // With a figure drawn by its needle holes: hearts, in a satin 7 mm
    // wide (in a light thread, for them to be seen), and the bar set so.
    let mut hearts = SatinStitch::of_width(7.0);
    hearts.pattern = Some(SatinPattern::Hearts);
    let curve = svg("M -34 -4 C -22 -20 -10 -20 0 -6 C 10 8 22 8 34 -8");
    let object = Object::new(curve, Stitch::Satin(hearts), GOLD);
    let mut scene = Scene::with("Hearts", vec![object], Tool::Satin);
    scene.app().tools.set.satin_width = 7.0;
    scene.app().tools.set.satin_pattern = Some(SatinPattern::Hearts);
    scene.h.run_steps(2);
    scene.away();
    let crop = Rect::from_min_max(scene.at((-38.0, -20.0)), scene.at((38.0, 8.0)));
    scene.still(&out, "satin-figure", crop);
    scene.still(&out, "satin-bar", scene.bar_alone());
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn satin_column() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::SatinColumn);
    // High on the cloth, for the Finish capsule over it to be in the picture.
    let room = scene.h.state().cloth_room();
    let (left, right) = (scene.at((-40.0, 0.0)).x, scene.at((40.0, 0.0)).x);
    let crop = Rect::from_min_max(pos2(left, room.top()), pos2(right, scene.at((0.0, -6.0)).y));
    scene.hover(scene.at((0.0, -8.0)));
    scene.film(crop);
    let pairs = [
        ((-34.0, -24.0), (-34.0, -16.0)),
        ((-14.0, -30.0), (-14.0, -20.0)),
        ((8.0, -30.0), (8.0, -20.0)),
        ((30.0, -24.0), (30.0, -16.0)),
    ];
    for (at, (one, other)) in pairs.iter().enumerate() {
        scene.tap_mm(*one);
        scene.tap_mm(*other);
        scene.hold(3);
        if at == 2 {
            // (On to where the next pair begins: the side it carries on
            // is dashed to the pen.)
            scene.glide_mm(pairs[3].0, 8);
            scene.pointer(false);
            scene.still(&out, "satin-column", crop);
            scene.pointer(true);
        }
    }
    let finish = scene.rect_of("Finish").center();
    scene.tap(finish);
    scene.hold(20);
    out.gif("satin-column", scene.cut());
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn fill() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Fill);
    let crop = scene.around((-34.0, -26.0, 34.0, 12.0), 10.0);
    scene.hover(scene.at((24.0, 20.0)));
    scene.film(crop);
    let places = round_by_hand((0.0, -8.0), 52.0, 30.0, 40);
    scene.glide_mm(places[0], 8);
    scene.drag_mm(&places);
    scene.hold(20);
    out.gif("fill", scene.cut());
    scene.away();
    scene.still(&out, "fill", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn blob_brush() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::BlobBrush);
    scene.app().tools.set.brush_size = 7.0;
    scene.h.run_steps(2);
    let crop = scene.around((-36.0, -26.0, 36.0, 14.0), 10.0);
    scene.hover(scene.at((24.0, 22.0)));
    scene.film(crop);
    // Two strokes that run onto each other: one shape.
    let first = wave(-32.0, 14.0, -10.0, 6.0, 30);
    scene.glide_mm(first[0], 8);
    scene.drag_mm(&first);
    scene.hold(4);
    let second = line_mm((4.0, -24.0), (28.0, 8.0), 18);
    scene.glide_mm(second[0], 8);
    scene.drag_mm(&second);
    scene.hold(20);
    out.gif("blob-brush", scene.cut());
    scene.away();
    scene.still(&out, "blob-brush", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn brush() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Brush);
    scene.app().tools.set.paint_size = 5.0;
    scene.h.run_steps(2);
    scene.settle();
    scene.still(&out, "brush-bar", scene.bar_alone());
    // Three strokes, each in a style chosen in the bar.
    let crop = scene.around((-40.0, -34.0, 40.0, 14.0), 8.0);
    scene.hover(scene.at((0.0, 20.0)));
    scene.film(crop);
    for (style, down) in [("Tapered", -26.0), ("Grass", -12.0), ("Stars", 4.0)] {
        let button = scene.in_bar(style).center();
        scene.tap(button);
        let places = wave(-34.0, 34.0, down, 4.0, 30);
        scene.glide_mm(places[0], 8);
        scene.drag_mm(&places);
        scene.hold(4);
    }
    scene.hold(16);
    out.gif("brush", scene.cut());

    // Every style, a stroke of each: in the bar's order, five to a row.
    let mut scene = Scene::new(Tool::Brush);
    scene.app().tools.set.paint_size = 5.0;
    for (at, style) in BrushStyle::ALL.into_iter().enumerate() {
        scene.app().tools.set.paint_style = style;
        scene.h.run_steps(1);
        let (column, row) = ((at % 5) as f64, (at / 5) as f64);
        let (x, y) = (-45.0 + 19.0 * column, -20.0 + 18.0 * row);
        let places = wave(x, x + 14.0, y, 3.0, 16);
        let places: Vec<Pos2> = places.iter().map(|at| scene.at(*at)).collect();
        scene.hover(places[0]);
        scene.down(places[0]);
        for place in &places[1..] {
            scene.hover(*place);
        }
        scene.up(places[places.len() - 1]);
    }
    scene.take(Tool::Select);
    scene.away();
    let crop = scene.around((-49.0, -27.0, 49.0, 5.0), 6.0);
    scene.still(&out, "brush-styles", crop);
}

// ------------------------------------------------- points placed

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn pen() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Pen);
    let crop = scene.around((-36.0, -26.0, 36.0, 20.0), 10.0);
    scene.hover(scene.at((0.0, 26.0)));
    scene.film(crop);
    // Corners, a click each; a smooth point pulled as it's placed; and
    // the first clicked again, closing the shape: a fill.
    scene.tap_mm((-30.0, 12.0));
    scene.tap_mm((-14.0, -20.0));
    let (at, to) = (scene.at((10.0, -20.0)), scene.at((20.0, -12.0)));
    scene.glide(at, 8);
    scene.drag(&line_of(at, to, 8));
    scene.tap_mm((26.0, 14.0));
    scene.glide_mm((0.0, 8.0), 6);
    scene.pointer(false);
    scene.still(&out, "pen", crop);
    scene.pointer(true);
    scene.tap_mm((-30.0, 12.0));
    scene.hold(20);
    out.gif("pen", scene.cut());
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn curvature() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Curvature);
    let crop = scene.around((-36.0, -26.0, 36.0, 20.0), 10.0);
    scene.hover(scene.at((0.0, 26.0)));
    scene.film(crop);
    for at in [(-30.0, 8.0), (-18.0, -18.0), (4.0, -4.0), (22.0, -22.0), (30.0, 10.0)] {
        scene.tap_mm(at);
    }
    scene.glide_mm((8.0, 16.0), 8);
    scene.pointer(false);
    scene.still(&out, "curvature", crop);
    scene.pointer(true);
    scene.tap_mm((-30.0, 8.0));
    scene.hold(20);
    out.gif("curvature", scene.cut());
}

// ---------------------------------------------------- what's cut away

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn eraser() {
    let Some(out) = out() else {
        return;
    };
    let square = Outline::rect(broidy_engine::geom::Rect::new(pt(-26.0, -18.0), pt(26.0, 6.0)));
    let mut scene = Scene::with("Eraser", vec![filled(square, TEAL)], Tool::Eraser);
    scene.app().tools.set.eraser_size = 6.0;
    scene.h.run_steps(2);
    let crop = scene.around((-30.0, -22.0, 30.0, 10.0), 8.0);
    scene.hover(scene.at((24.0, 22.0)));
    scene.film(crop);
    let places = wave(-32.0, 32.0, -6.0, 7.0, 32);
    scene.glide_mm(places[0], 8);
    scene.drag_mm(&places);
    scene.hold(20);
    out.gif("eraser", scene.cut());
    scene.away();
    scene.still(&out, "eraser", crop);

    // A satin column between two sides, rubbed right across: both sides
    // at once, a column either side of the rub.
    let mut scene = Scene::new(Tool::Select);
    column(&mut scene);
    scene.app().tools.set.eraser_size = 4.0;
    scene.take(Tool::Eraser);
    let crop = Rect::from_min_max(scene.at((-38.0, -32.0)), scene.at((38.0, 0.0)));
    scene.hover(scene.at((-24.0, -2.0)));
    scene.film(crop);
    scene.glide_mm((-4.0, -29.0), 8);
    scene.drag_mm(&line_mm((-4.0, -29.0), (2.0, -6.0), 16));
    assert_eq!(scene.objects().len(), 2, "a column either side");
    scene.glide_mm((20.0, -3.0), 8);
    scene.hold(24);
    out.gif("eraser-column", scene.cut());
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn scissors() {
    let Some(out) = out() else {
        return;
    };
    let curve = [(-34.0, 4.0), (-14.0, -30.0), (14.0, 22.0), (34.0, -10.0)];
    let d = format!(
        "M {} {} C {} {} {} {} {} {}",
        curve[0].0, curve[0].1, curve[1].0, curve[1].1, curve[2].0, curve[2].1, curve[3].0, curve[3].1
    );
    let mut scene = Scene::with("Scissors", vec![satin_line(svg(&d), 3.0, ROSE)], Tool::Scissors);
    let crop = scene.around((-38.0, -20.0, 38.0, 14.0), 10.0);
    scene.hover(scene.at((-30.0, 20.0)));
    scene.film(crop);
    // Along the line, they show where they'd cut; a click cuts it there.
    scene.glide_mm(bezier(curve, 0.15), 8);
    for step in 0..=14 {
        let at = scene.at(bezier(curve, 0.15 + 0.35 * f64::from(step) / 14.0));
        scene.hover(at);
        scene.frame(1);
    }
    scene.tap_mm(bezier(curve, 0.5));
    scene.hold(24);
    out.gif("scissors", scene.cut());
    scene.away();
    scene.still(&out, "scissors", crop);

    // A satin column between two sides: pointed at, the cut shows right
    // across it, the way its stitches go there; a click cuts it in two
    // columns.
    let mut scene = Scene::new(Tool::Select);
    column(&mut scene);
    scene.take(Tool::Scissors);
    let crop = Rect::from_min_max(scene.at((-38.0, -30.0)), scene.at((38.0, 0.0)));
    scene.hover(scene.at((-24.0, -2.0)));
    scene.film(crop);
    scene.glide_mm((-20.0, -17.0), 8);
    for at in line_mm((-20.0, -17.0), (6.0, -17.0), 16) {
        let at = scene.at(at);
        scene.hover(at);
        scene.frame(1);
    }
    assert!(
        scene
            .app()
            .scissors_shown()
            .is_some_and(|(_, _, across)| across.is_some())
    );
    scene.hold(6);
    let at = scene
        .h
        .ctx
        .input(|input| input.pointer.hover_pos())
        .expect("the pointer");
    scene.tap(at);
    assert_eq!(scene.objects().len(), 2, "two columns");
    scene.glide_mm((20.0, -2.0), 8);
    scene.hold(24);
    out.gif("scissors-column", scene.cut());
}

/// A satin column between two sides, placed with Satin Column a pair of
/// points at a time in a light thread, 8 mm wide, arched, from 30 mm
/// left of the hoop's middle to 30 mm right of it; finished, the arrow in
/// hand.
fn column(scene: &mut Scene) {
    scene.app().tools.set_thread(Thread::of(GOLD));
    scene.take(Tool::SatinColumn);
    for (x, y) in [(-30.0, -14.0), (-10.0, -19.0), (10.0, -19.0), (30.0, -14.0)] {
        for side in [-4.0, 4.0] {
            scene.click(scene.at((x, y + side)));
        }
    }
    scene.click_on("Finish");
    scene.take(Tool::Select);
    scene.key(Key::Escape);
    assert_eq!(scene.objects().len(), 1, "a column");
}

// ---------------------------------------------------- shapes made

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn shapes() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Select);
    // The shapes, beside their button.
    scene.click_on("Shapes");
    scene.settle();
    scene.away();
    let shown = scene.popup();
    let crop = Rect::from_min_max(pos2(0.0, shown.top()), shown.max);
    scene.still(&out, "shapes-popover", crop);
    // One chosen: in the middle of the hoop, picked.
    scene.click_on("Heart");
    scene.away();
    let crop = scene.around((-26.0, -24.0, 26.0, 24.0), 10.0);
    scene.still(&out, "shapes-added", crop);
    // The gallery of every shape.
    scene.click_on("Shapes");
    scene.click_on("More shapes…");
    scene.settle();
    scene.away();
    // (The window is the most of the app's it can be, up to 860 × 720,
    // in its middle: here 860 × 696, its backdrop round it.)
    let header = scene.rect_of("Get shapes");
    let gallery = Rect::from_center_size(pos2(590.0, 380.0), vec2(880.0, 712.0));
    assert!(gallery.contains_rect(header));
    let picture = half(&scene.shot(gallery));
    out.png("shapes-gallery", &picture);

    // What's behind Shapes' place: the other button on it offers Shapes
    // and Smart Objects.
    let mut scene = Scene::new(Tool::Select);
    scene.h.get_by_label("Shapes").click_secondary();
    scene.h.run_steps(4);
    assert!(
        scene.h.query_all_by_label("Smart Objects").count() > 0,
        "Smart Objects offered"
    );
    let menu = scene.popup();
    let crop = Rect::from_min_max(pos2(0.0, menu.top()), menu.max);
    scene.still(&out, "shapes-behind", crop);
}

/// The Smart Objects' list, for both generators' pages: Smart Objects
/// taken from behind Shapes, as the place offers it with the other
/// button, and its list opened beside the place, which shows it now.
fn smart_objects_list(out: &Out) {
    let mut scene = Scene::new(Tool::Select);
    let place = scene.rect_of("Shapes").center();
    scene.hover(place);
    scene.button(place, true, egui::PointerButton::Secondary);
    scene.button(place, false, egui::PointerButton::Secondary);
    scene.h.run_steps(2);
    scene.click_on("Smart Objects");
    scene.settle();
    scene.away();
    let shown = scene.popup();
    let crop = Rect::from_min_max(pos2(0.0, shown.top()), shown.max);
    scene.still(out, "smart-objects", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn eye_generator() {
    let Some(out) = out() else {
        return;
    };
    smart_objects_list(&out);
    let mut scene = Scene::new(Tool::Eye);
    scene.away();
    let styles = ["Cute", "Animal", "Cartoon", "Realistic", "Anime", "Cat", "Sleeping"];
    scene.pictures_in(&styles, scene.bar_alone());
    scene.still(&out, "eye-generator-bar", scene.bar_alone());
    // The presets, each drawn.
    let preset = scene.rect_of("Preset: None").center();
    scene.click(preset);
    scene.away();
    let presets = [
        "None",
        "Tiny Teddy Bear",
        "Classic Teddy Bear",
        "Cute Bunny",
        "Baby Animal",
        "Golden Retriever",
        "Realistic Dog",
        "Friendly Cartoon",
        "Princess Eye",
        "Realistic Brown",
        "Realistic Blue",
        "Magical Girl",
        "Anime Hero",
        "Tabby Cat",
        "Snake",
        "Sleeping Baby",
        "Sleeping Bunny",
    ];
    scene.pictures_in(&presets, scene.popup());
    let grid = scene.bar_alone().union(scene.popup());
    scene.still(&out, "eye-generator-presets", grid);
    scene.key(Key::Escape);
    // Drawn out, as large as the box; clicked, at the size the bar says.
    let crop = scene.around((-44.0, -36.0, 44.0, 6.0), 8.0);
    scene.hover(scene.at((0.0, 4.0)));
    scene.film(crop);
    scene.glide_mm((-38.0, -32.0), 8);
    scene.drag_mm(&line_mm((-38.0, -32.0), (-6.0, -10.0), 14));
    scene.hold(10);
    scene.tap_mm((22.0, -20.0));
    scene.hold(24);
    out.gif("eye-generator", scene.cut());
    // What it's set as, in the Stitch panel: the Layers and the
    // Sequence put away for it to have the room.
    scene.take(Tool::Select);
    scene.run(Command::Panel(Panel::Layers));
    scene.run(Command::Panel(Panel::Sequence));
    scene.click(scene.at((-22.0, -21.0)));
    scene.settle();
    scene.away();
    scene.still(&out, "eye-generator-panel", scene.panels());

    // Where it looks, dragged on the cloth: a person's eye (its iris
    // shaded, the crease over its lid) drawn out and picked whole, the
    // sight on its pupil dragged with Select, and where it looks said
    // beside the pointer as it goes.
    let mut scene = Scene::new(Tool::Eye);
    scene.app().tools.set.eye_style = EyeStyle::Realistic;
    scene.h.run_steps(2);
    scene.drag_mm(&line_mm((-14.0, -21.0), (14.0, -7.0), 6));
    scene.take(Tool::Select);
    let sight = scene.app().gaze_handle().expect("the sight on the eye picked");
    let crop = Rect::from_min_max(scene.at((-20.0, -31.0)), scene.at((42.0, 1.0)));
    scene.hover(scene.at((22.0, -2.0)));
    scene.film(crop);
    scene.glide_mm((sight.x, sight.y), 10);
    scene.hold(4);
    let (right, left) = ((sight.x + 4.5, sight.y + 0.6), (sight.x - 3.5, sight.y + 0.3));
    let mut places = line_mm((sight.x, sight.y), right, 12);
    places.extend(line_mm(right, left, 18).into_iter().skip(1));
    let places: Vec<Pos2> = places.iter().map(|at| scene.at(*at)).collect();
    scene.hover(places[0]);
    scene.down(places[0]);
    scene.frame(1);
    for (step, at) in places.iter().enumerate().skip(1) {
        scene.hover(*at);
        scene.frame(1);
        if step == 12 {
            scene.hold(10);
            assert!(scene.app().gaze_said().is_some(), "where it looks, said");
        }
    }
    scene.hold(10);
    scene.up(places[places.len() - 1]);
    scene.h.run_steps(1);
    scene.frame(2);
    scene.glide_mm((22.0, -2.0), 8);
    scene.hold(20);
    out.gif("eye-generator-look", scene.cut());

    // A pair of eyes (since 0.4.0): a cartoon's, happy, with eyebrows,
    // natural fibres and an inner ring, 20 mm the smaller way, as the eye
    // sampler has it; picked whole with Select, a sight on each eye, the
    // left one's dragged and both look where it's dragged.
    let cartoon = Eye::of(EyeStyle::Cartoon).with_iris_pattern(IrisPattern::NaturalFibres);
    let times = 20.0 / cartoon.width.min(cartoon.height);
    let mut eye = cartoon.transformed(Transform::scale(times, times).about(cartoon.at));
    eye.at = pt(0.0, -12.0);
    eye.inner_ring = true;
    (eye.expression, eye.expression_intensity) = (Some(Expression::Happy), Some(1.0));
    let mut brow = eye.eyebrow_sewn();
    brow.on = true;
    eye.eyebrow = Some(brow);
    let mut design = Design::new("Pair");
    design.add_smart(SmartKind::EyePair(EyePair::of(&eye)), "Eyes", Default::default());
    let mut scene = Scene::opened(design, Tool::Select);
    let parts = scene.objects();
    assert!(parts.len() > 10, "both eyes' parts: {}", parts.len());
    let (mut left, mut top, mut right, mut bottom) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for part in &parts {
        let bounds = part.bounds();
        (left, top) = (left.min(bounds.min.x), top.min(bounds.min.y));
        (right, bottom) = (right.max(bounds.max.x), bottom.max(bounds.max.y));
    }
    // (On one of the eyes, the pair's middle being bare cloth.)
    scene.click(scene.at((eye.at.x + eye.width, eye.at.y)));
    let sights = scene.app().gaze_handles();
    assert_eq!(sights.len(), 2, "a sight on each eye of the pair picked whole");
    let crop = Rect::from_min_max(scene.at((left, top)), scene.at((right, bottom))).expand2(vec2(32.0, 44.0));
    let resting = (right - 4.0, bottom + 3.0);
    scene.hover(scene.at(resting));
    scene.film(crop);
    scene.hold(6);
    let sight = (sights[0].x, sights[0].y);
    scene.glide_mm(sight, 10);
    scene.hold(4);
    let (aside, back) = ((sight.0 - 2.5, sight.1 - 1.0), (sight.0 + 2.0, sight.1 + 0.4));
    let mut places = line_mm(sight, aside, 12);
    places.extend(line_mm(aside, back, 16).into_iter().skip(1));
    let places: Vec<Pos2> = places.iter().map(|at| scene.at(*at)).collect();
    scene.hover(places[0]);
    scene.down(places[0]);
    scene.frame(1);
    for (step, at) in places.iter().enumerate().skip(1) {
        scene.hover(*at);
        scene.frame(1);
        if step == 12 {
            scene.hold(10);
        }
    }
    scene.hold(8);
    scene.up(places[places.len() - 1]);
    scene.h.run_steps(1);
    scene.frame(2);
    scene.glide_mm(resting, 8);
    scene.hold(20);
    out.gif("eye-generator-pair", scene.cut());
    let design = &scene.h.state().document().design;
    let group = (design.objects.iter())
        .find_map(|object| design.smart_of(object.id))
        .expect("the pair, a smart object still");
    let look = (design.smart(group).and_then(|smart| smart.of.eye_pair()))
        .map(|pair| pair.eye.look)
        .expect("the pair");
    assert!(look.x != 0.0 || look.y != 0.0, "the pair looks aside: {look:?}");

    // The Stitch panel's Eye Pair section, the pair picked: the Layers
    // and the Sequence put away for the panel's room.
    scene.run(Command::Panel(Panel::Layers));
    scene.run(Command::Panel(Panel::Sequence));
    scene.settle();
    scene.away();
    let panels = scene.panels();
    let heading = (scene.h.query_all_by_label("Eye Pair"))
        .map(|node| node.rect())
        .find(|rect| panels.contains_rect(*rect))
        .expect("the Eye Pair section's heading");
    let noted = "Its two eyes become eyes of their own";
    let note = (scene.h.query_all_by_label_contains(noted))
        .map(|node| node.rect())
        .find(|rect| panels.contains_rect(*rect))
        .expect("Unlink Pair's note");
    let crop = Rect::from_min_max(
        pos2(panels.left(), heading.top() - 5.0),
        pos2(panels.right(), note.bottom() + 14.0),
    );
    scene.still(&out, "eye-generator-pair-panel", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn flower_generator() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Flower);
    scene.away();
    let styles = [
        "Daisy",
        "Wildflower",
        "Forget-me-not",
        "Cherry Blossom",
        "Sunflower",
        "Rose",
        "Peony",
        "Tulip",
    ];
    scene.pictures_in(&styles, scene.bar_alone());
    scene.still(&out, "flower-generator-bar", scene.bar_alone());
    let preset = scene.rect_of("Preset: None").center();
    scene.click(preset);
    scene.away();
    let presets = [
        "None",
        "Tiny Baby Flower",
        "Classic Daisy",
        "Delicate Wildflower",
        "Chamomile",
        "Forget-me-not",
        "Cherry Blossom",
        "Sunflower",
        "Botanical Cosmos",
        "Soft Poppy",
        "Garden Rose",
        "Minimalist Tulip",
    ];
    scene.pictures_in(&presets, scene.popup());
    let grid = scene.bar_alone().union(scene.popup());
    scene.still(&out, "flower-generator-presets", grid);
    scene.key(Key::Escape);
    let crop = scene.around((-44.0, -38.0, 44.0, 6.0), 8.0);
    scene.hover(scene.at((0.0, 4.0)));
    scene.film(crop);
    scene.glide_mm((-38.0, -34.0), 8);
    scene.drag_mm(&line_mm((-38.0, -34.0), (-8.0, -6.0), 14));
    scene.hold(10);
    scene.tap_mm((22.0, -20.0));
    scene.hold(24);
    out.gif("flower-generator", scene.cut());
    scene.take(Tool::Select);
    scene.run(Command::Panel(Panel::Layers));
    scene.run(Command::Panel(Panel::Sequence));
    scene.click(scene.at((-23.0, -20.0)));
    scene.settle();
    scene.away();
    scene.still(&out, "flower-generator-panel", scene.panels());

    // Its handles on the cloth: a daisy with a stem, picked whole with
    // Select, and its head's handle dragged out, the capsule beside the
    // pointer saying what it's set to.
    let mut design = Design::new("Handles");
    let daisy = Flower {
        at: pt(0.0, -18.0),
        width: 18.0,
        height: 18.0,
        stem: true,
        ..Flower::of(FlowerStyle::Daisy)
    };
    design.add_smart(SmartKind::Flower(daisy), "Flower", Default::default());
    let mut scene = Scene::opened(design, Tool::Select);
    scene.click(scene.at((4.0, -22.0)));
    let handles = scene.app().flower_handles();
    let head = (handles.iter())
        .find_map(|(which, at)| (*which == FlowerHandle::Head).then_some(*at))
        .unwrap_or_else(|| panic!("the head's handle among {handles:?}"));
    let crop = Rect::from_min_max(scene.at((-20.0, -37.0)), scene.at((36.0, 24.0)));
    scene.hover(scene.at((18.0, 12.0)));
    scene.film(crop);
    scene.hold(8);
    scene.glide_mm((head.x, head.y), 10);
    scene.hold(4);
    scene.drag_mm(&line_mm((head.x, head.y), (head.x + 2.5, head.y - 2.5), 14));
    scene.glide_mm((18.0, 12.0), 8);
    scene.hold(20);
    out.gif("flower-generator-handles", scene.cut());

    // Its center's place, in the Stitch panel's Center: the center dragged
    // by its sight off the head's middle, and Offset X and Y saying how
    // far; and under them, since 0.4.0, the center's Style. (The Layers
    // and the Sequence put away for the panel's room.)
    let center = (scene.app().flower_handles().into_iter())
        .find_map(|(which, at)| (which == FlowerHandle::CenterAt).then_some(at))
        .expect("the center's sight");
    scene.drag_mm(&line_mm((center.x, center.y), (center.x + 1.5, center.y - 1.0), 6));
    scene.run(Command::Panel(Panel::Layers));
    scene.run(Command::Panel(Panel::Sequence));
    let lowest = |scene: &Scene| {
        (scene.h.query_all_by_label_contains("Offset Y"))
            .map(|node| node.rect())
            .max_by(|a, b| a.bottom().total_cmp(&b.bottom()))
            .expect("Offset Y in the Stitch panel")
    };
    // (The center's Style, a box that says the one chosen: the first box
    // called Style under the offsets, the General section's being over
    // them.)
    let style_under = |scene: &Scene, offset: Rect| {
        (scene.h.query_all_by_label_contains("Style: "))
            .map(|node| node.rect())
            .filter(|rect| rect.top() > offset.bottom())
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("the center's Style under its offsets")
    };
    let style = style_under(&scene, lowest(&scene));
    (scene.h.query_all_by_label_contains("Style: "))
        .find(|node| node.rect() == style)
        .expect("the center's Style")
        .scroll_to_me();
    scene.settle();
    scene.away();
    let offset = lowest(&scene);
    let style = style_under(&scene, offset);
    let heading = (scene.h.query_all_by_label("Center"))
        .map(|node| node.rect())
        .filter(|rect| rect.top() < offset.top() && scene.panels().contains_rect(*rect))
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the Center section's heading");
    let panels = scene.panels();
    assert!(panels.contains_rect(style), "the center's Style shown");
    let crop = Rect::from_min_max(
        pos2(panels.left(), heading.top() - 10.0),
        pos2(panels.right(), style.bottom() + 14.0),
    );
    scene.still(&out, "flower-generator-center", crop);
}

// -------------------------------------------- what's done to what's picked

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn repeat() {
    let Some(out) = out() else {
        return;
    };
    // In a row.
    let mut scene = Scene::with("Repeat", vec![shape("heart", 10.0, (-34.0, -12.0), ROSE)], Tool::Repeat);
    let crop = scene.around((-42.0, -24.0, 42.0, 0.0), 10.0);
    scene.hover(scene.at((-20.0, 10.0)));
    scene.film(crop);
    scene.glide_mm((-34.0, -12.0), 8);
    let at = scene.at((-34.0, -12.0));
    scene.down(at);
    scene.frame(2);
    for step in 1..=24 {
        let to = scene.at((-34.0 + 66.0 * f64::from(step) / 24.0, -12.0));
        scene.hover(to);
        scene.frame(1);
        if step == 18 {
            scene.pointer(false);
            scene.still(&out, "repeat-line", crop);
            scene.pointer(true);
        }
    }
    let end = scene.at((32.0, -12.0));
    scene.up(end);
    // The bar is the made repeat's from here, wider than the one it
    // takes the place of, and is where it belongs a step later.
    scene.h.run_steps(1);
    scene.frame(2);
    scene.hold(20);
    out.gif("repeat-line", scene.cut());

    // Round a circle: Circle chosen in the bar, and dragged to its middle.
    let mut scene = Scene::with("Circle", vec![shape("heart", 9.0, (0.0, -26.0), CORAL)], Tool::Repeat);
    let crop = scene.around((-26.0, -36.0, 26.0, 12.0), 8.0);
    scene.hover(scene.at((20.0, 8.0)));
    scene.film(crop);
    let circle = scene.in_bar("Circle").center();
    scene.tap(circle);
    scene.glide_mm((0.0, -26.0), 10);
    scene.drag_mm(&line_mm((0.0, -26.0), (0.0, -10.0), 14));
    scene.hold(24);
    out.gif("repeat-circle", scene.cut());
    scene.away();
    scene.still(&out, "repeat-circle", crop);

    // As a kaleidoscope has them.
    let leaf = svg("M 0 -30 C 6 -26 6 -20 0 -16 C -2 -20 -3 -26 0 -30 Z");
    let mut scene = Scene::with("Kaleidoscope", vec![filled(leaf, LEAF)], Tool::Repeat);
    scene.app().tools.set.repeat_way = RepeatWay::Kaleidoscope;
    scene.h.run_steps(2);
    scene.drag_mm(&line_mm((1.5, -23.0), (0.0, -8.0), 10));
    scene.away();
    let crop = scene.around((-26.0, -34.0, 26.0, 14.0), 8.0);
    scene.still(&out, "repeat-kaleidoscope", crop);

    // Reflected, at a press of a button of its bar.
    let mut scene = Scene::with("Mirror", vec![shape("moon", 16.0, (-12.0, -14.0), NAVY)], Tool::Select);
    let moon = scene.objects()[0].bounds();
    scene.click(scene.at((moon.min.x + 2.5, moon.center().y)));
    scene.app().tools.set.repeat_way = RepeatWay::Mirror;
    scene.take(Tool::Repeat);
    let both = scene.in_bar("Mirror both ways").center();
    scene.click(both);
    scene.away();
    let crop = scene.around((-24.0, -26.0, 24.0, 22.0), 8.0);
    scene.still(&out, "repeat-mirror", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn rotate() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with("Rotate", vec![shape("heart", 22.0, (-8.0, -10.0), TEAL)], Tool::Select);
    scene.click(scene.at((-8.0, -10.0)));
    scene.take(Tool::Rotate);
    let crop = scene.around((-40.0, -40.0, 30.0, 26.0), 6.0);
    scene.hover(scene.at((20.0, 22.0)));
    scene.film(crop);
    scene.hold(8);
    // A click puts the point; a drag takes what's picked round it.
    let point: (f64, f64) = (8.0, 6.0);
    scene.tap_mm(point);
    scene.hold(8);
    let start: (f64, f64) = (-8.0, -16.0);
    scene.glide_mm(start, 8);
    let far = (start.0 - point.0).hypot(start.1 - point.1);
    let from = (start.1 - point.1).atan2(start.0 - point.0);
    let round: Vec<(f64, f64)> = (0..=18)
        .map(|step| {
            let turn = from - 1.2 * f64::from(step) / 18.0;
            (point.0 + far * turn.cos(), point.1 + far * turn.sin())
        })
        .collect();
    let places: Vec<Pos2> = round.iter().map(|at| scene.at(*at)).collect();
    scene.hover(places[0]);
    scene.down(places[0]);
    scene.frame(1);
    for (step, at) in places.iter().enumerate().skip(1) {
        scene.hover(*at);
        scene.frame(1);
        if step == 12 {
            scene.pointer(false);
            scene.still(&out, "rotate", crop);
            scene.pointer(true);
        }
    }
    scene.up(places[places.len() - 1]);
    scene.frame(2);
    scene.hold(20);
    out.gif("rotate", scene.cut());
}

// ---------------------------------------------------------- words

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn type_tool() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::new(Tool::Type);
    let crop = scene.around((-40.0, -16.0, 40.0, 10.0), 10.0);
    scene.hover(scene.at((10.0, 18.0)));
    scene.film(crop);
    scene.tap_mm((0.0, -2.0));
    scene.type_out("Hello");
    scene.hold(4);
    scene.type_out(" there");
    scene.hold(6);
    // (Sewn by Ctrl+Enter, ⌘Enter on a Mac: Enter starts a line.)
    scene.h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    scene.h.run_steps(2);
    scene.frame(4);
    scene.glide_mm((14.0, 18.0), 6);
    scene.hold(24);
    out.gif("type", scene.cut());
    scene.away();
    scene.still(&out, "type", crop);
    // Picked, it's set in the Lettering panel: the Layers and the
    // Sequence put away for it to have the room.
    scene.take(Tool::Select);
    scene.run(Command::Panel(Panel::Layers));
    scene.run(Command::Panel(Panel::Sequence));
    scene.click(scene.at((-20.0, -2.0)));
    scene.settle();
    scene.away();
    assert_eq!(scene.h.state().document().selection().len(), 1);
    scene.still(&out, "type-panel", scene.panels());
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn type_on_a_path() {
    let Some(out) = out() else {
        return;
    };
    let curve = [(-36.0, 8.0), (-20.0, -24.0), (20.0, -24.0), (36.0, 8.0)];
    let d = format!(
        "M {} {} C {} {} {} {} {} {}",
        curve[0].0, curve[0].1, curve[1].0, curve[1].1, curve[2].0, curve[2].1, curve[3].0, curve[3].1
    );
    let mut scene = Scene::with("Along", vec![run(svg(&d), NAVY)], Tool::TypeOnPath);
    let crop = scene.around((-40.0, -30.0, 40.0, 12.0), 10.0);
    scene.hover(scene.at((0.0, 16.0)));
    scene.film(crop);
    // Over the line, it lights up; clicked, the words go along it.
    scene.glide_mm(bezier(curve, 0.5), 10);
    scene.hold(6);
    scene.glide_mm(bezier(curve, 0.12), 10);
    scene.tap_mm(bezier(curve, 0.12));
    scene.type_out("ON A LINE");
    scene.hold(6);
    scene.key(Key::Enter);
    scene.frame(4);
    scene.glide_mm((0.0, 16.0), 6);
    scene.hold(24);
    out.gif("type-on-a-path", scene.cut());
    scene.away();
    scene.still(&out, "type-on-a-path", crop);
}

// -------------------------------------------------- what's measured, taken

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn measure() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with(
        "Measure",
        vec![
            shape("circle", 16.0, (-24.0, -8.0), GOLD),
            shape("star", 20.0, (22.0, -4.0), TEAL),
        ],
        Tool::Measure,
    );
    let crop = Rect::from_min_max(scene.at((-40.0, -24.0)), scene.at((40.0, 12.0))).union(Rect::from_center_size(
        pos2(scene.at((0.0, 0.0)).x, scene.h.state().cloth_room().bottom() - 36.0),
        vec2(440.0, 64.0),
    ));
    scene.hover(scene.at((0.0, 10.0)));
    scene.film(crop);
    scene.glide_mm((-32.0, -8.0), 8);
    scene.drag_mm(&line_mm((-32.0, -8.0), (22.0, -15.0), 18));
    scene.hold(24);
    out.gif("measure", scene.cut());
    scene.away();
    scene.still(&out, "measure", crop);
}

#[test]
#[ignore = "writes the tools' documentation's pictures"]
fn eyedropper() {
    let Some(out) = out() else {
        return;
    };
    let mut scene = Scene::with(
        "Eyedropper",
        vec![
            shape("heart", 18.0, (-26.0, -8.0), NAVY),
            shape("star", 18.0, (2.0, -8.0), CORAL),
            shape("circle", 14.0, (26.0, -8.0), GOLD),
        ],
        Tool::Select,
    );
    // The heart picked; then the thread of what's clicked is its own.
    scene.click(scene.at((-26.0, -8.0)));
    scene.take(Tool::Eyedropper);
    let crop = scene.around((-38.0, -22.0, 36.0, 6.0), 10.0);
    scene.hover(scene.at((-10.0, 8.0)));
    scene.film(crop);
    scene.tap_mm((2.0, -6.0));
    scene.hold(12);
    scene.pointer(false);
    scene.still(&out, "eyedropper", crop);
    scene.pointer(true);
    scene.tap_mm((26.0, -8.0));
    scene.hold(24);
    out.gif("eyedropper", scene.cut());
}
