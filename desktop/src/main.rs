//! Broidy for Mac, Windows and Linux.

// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use broidy_desktop::app::{App, MenuBar};
use broidy_desktop::settings::Settings;
use broidy_desktop::words::Language;
use broidy_engine::raster::Raster;
use eframe::egui;

/// The app's icon: the capybara sewn on its cloth, in the shape the
/// system shows its apps' in.
fn icon() -> egui::IconData {
    let drawn = Raster::decode(include_bytes!("../assets/icon.png")).expect("the icon is a picture");
    let (width, height) = (drawn.width(), drawn.height());
    let rgba = if cfg!(target_os = "macos") {
        on_a_mac(&drawn)
    } else if cfg!(target_os = "windows") {
        on_windows(&drawn)
    } else {
        drawn.rgba().to_vec()
    };
    egui::IconData { rgba, width, height }
}

/// The icon as the Mac shows its apps': a little smaller than its
/// square, with the corners rounded off.
fn on_a_mac(drawn: &Raster) -> Vec<u8> {
    // Apple's grid: the body is 824 of 1024, its corners 185.4.
    rounded(drawn, 824.0 / 1024.0, 185.4 / 1024.0)
}

/// The icon as Windows shows it in the taskbar, on the window and
/// among the windows to go to: the whole of its square, with the
/// corners rounded off as the Mac's are for its size (`desktop/windows/
/// icon.swift` makes Broidy.ico the same).
fn on_windows(drawn: &Raster) -> Vec<u8> {
    rounded(drawn, 1.0, WINDOWS_CORNER)
}

/// How round the corners of the icon are on Windows, of its side: as
/// the Mac's are of its body (185.4 of 824).
const WINDOWS_CORNER: f32 = 0.225;

/// The icon in a square with its corners rounded off, in the middle
/// of the picture: the square's side and its corners' radius, each as
/// a share of the picture's side. Clear outside it.
fn rounded(drawn: &Raster, body: f32, corner: f32) -> Vec<u8> {
    let side = drawn.width() as f32;
    let (body, corner) = (side * body, side * corner);
    let edge = (side - body) / 2.0;
    let mut rgba = vec![0; drawn.rgba().len()];
    for y in 0..drawn.height() {
        for x in 0..drawn.width() {
            let (px, py) = (x as f32 + 0.5 - edge, y as f32 + 0.5 - edge);
            // How far inside the rounded square this pixel is.
            let (dx, dy) = (
                (body / 2.0 - px).abs() - (body / 2.0 - corner),
                (body / 2.0 - py).abs() - (body / 2.0 - corner),
            );
            let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - corner;
            let cover = (0.5 - outside).clamp(0.0, 1.0);
            if cover == 0.0 {
                continue;
            }
            let from = |at: f32| ((at / body * side) as u32).min(drawn.width() - 1);
            let pixel = drawn.pixel(from(px), from(py));
            let at = ((y * drawn.width() + x) * 4) as usize;
            rgba[at..at + 3].copy_from_slice(&pixel[..3]);
            rgba[at + 3] = (cover * 255.0) as u8;
        }
    }
    rgba
}

/// The app in its window, with the menu bar the system has for it.
struct Window {
    app: App,
    #[cfg(target_os = "macos")]
    menu: Option<broidy_desktop::system_menu::SystemMenu>,
}

impl eframe::App for Window {
    /// (Before each drawing, and while nothing's drawn: the window down
    /// in the Dock or the taskbar, or covered.) The window asked to
    /// close, the app quit, with designs whose changes aren't saved is
    /// kept open, and they're asked about.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.heed_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // The language was set otherwise: the menu bar, which says
        // things once, is put up again to say them in it.
        #[cfg(target_os = "macos")]
        if self.app.speaks_anew() && self.menu.is_some() {
            self.menu = broidy_desktop::system_menu::SystemMenu::new(ui.ctx());
        }
        #[cfg(not(target_os = "macos"))]
        self.app.speaks_anew();
        // Files the system asked to have opened (a Mac's, from the
        // Finder, as the app starts or while it runs): each in the work
        // area, as one named on the command line is.
        for file in broidy_desktop::opened::take() {
            if file.is_file() {
                self.app.open(&file);
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            for command in menu.commands(self.app.settings.recent_listed()) {
                self.app.run(command, ui.ctx());
            }
            menu.shows(
                &self.app.panels_shown(),
                self.app.grid_shown(),
                self.app.rulers_shown(),
                (self.app.guides_shown(), self.app.has_guides()),
                self.app.settings.look,
                self.app.settings.gantt,
            );
            menu.prints(self.app.can_print_template());
            menu.imports(self.app.can_import(ui.ctx()));
            menu.asks(self.app.can_ask_agent(ui.ctx()));
            menu.offers(
                self.app.can_copy(ui.ctx()),
                self.app.can_paste(ui.ctx()),
                self.app.can_group(ui.ctx()),
                self.app.can_ungroup(ui.ctx()),
                (
                    self.app.can_create_outlines(ui.ctx()),
                    self.app.can_restore_lettering(ui.ctx()),
                ),
            );
            let extensions = self.app.extensions_listed();
            menu.extends(
                &extensions,
                self.app.runs_extensions(ui.ctx()),
                broidy_desktop::extensions::folder(&self.app.settings).is_some(),
            );
        }
        // (As the app is shown wherever it is: it's told what draws the
        // window, to draw thread as yarn with it.)
        eframe::App::ui(&mut self.app, ui, frame);
        // A page the app asked to be shown (a newer version's) is shown
        // in the system's browser.
        let pages: Vec<String> = ui
            .ctx()
            .output_mut(|output| {
                let (pages, rest) =
                    (output.commands.drain(..)).partition(|command| matches!(command, egui::OutputCommand::OpenUrl(_)));
                output.commands = rest;
                pages
            })
            .into_iter()
            .filter_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some(open.url),
                _ => None,
            })
            .collect();
        for page in pages {
            broidy_desktop::update::show_page(&page);
        }
    }

    fn on_exit(&mut self) {
        eframe::App::on_exit(&mut self.app);
    }
}

/// The window the app opens in: maximized, filling the screen with
/// its title bar and the system's own bars left showing, as a program
/// is expected to open and isn't to be made so by hand each time. Put
/// back to a window it's 1280 × 820, and never under 800 × 560.
fn viewport() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("Broidy")
        .with_app_id("broidy")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([800.0, 560.0])
        .with_maximized(true)
}

fn main() -> eframe::Result {
    // Run to watch a newer version start (the version before is, from
    // where it's kept, as the app closes for the newer one): that alone,
    // with no window, before anything else.
    if let Some(marks) = broidy_desktop::install::watched_from(std::env::args_os()) {
        broidy_desktop::install::watch(&marks);
        return Ok(());
    }
    // (The language the settings say, or the computer's: before
    // anything is said.)
    let settings = Settings::load();
    Language::chosen(settings.language.as_deref()).speak();
    let options = eframe::NativeOptions {
        viewport: viewport().with_icon(icon()),
        // (The app finds the computer's fonts itself, for the letters
        // Inter hasn't: `broidy_desktop::script_fonts`.)
        system_font_fallback: false,
        ..Default::default()
    };
    // (Before it's started, as a Mac says then which files it's started
    // to open.)
    broidy_desktop::opened::listen();
    eframe::run_native(
        "Broidy",
        options,
        Box::new(move |created| {
            let ctx = &created.egui_ctx;
            broidy_desktop::opened::wakes(ctx);
            #[cfg(target_os = "macos")]
            let window = {
                let menu = broidy_desktop::system_menu::SystemMenu::new(ctx);
                let bar = if menu.is_some() {
                    MenuBar::Systems
                } else {
                    MenuBar::InWindow
                };
                Window {
                    app: App::new(ctx, settings, bar),
                    menu,
                }
            };
            #[cfg(not(target_os = "macos"))]
            let window = Window {
                app: App::new(ctx, settings, MenuBar::InWindow),
            };
            // Started with files (one double-clicked, where the system
            // opens its kind with Broidy, or named on the command line):
            // each opens straight in the work area, not the start screen.
            let mut window = window;
            // Whether there's a newer version is looked for once, as the
            // app starts, unless the settings say not to; not by a copy
            // the Microsoft Store put there, which the store updates.
            // (What an update left beside this copy is seen to as the
            // window is first drawn: see `App::settle_update`.)
            let stores = window.app.updates.means.copy == broidy_desktop::install::Copy::Store;
            if !window.app.settings.updates_unasked && !stores {
                (window.app.updates).look(ctx, broidy_desktop::update::Source::Repository);
            }
            for file in std::env::args_os().skip(1).map(std::path::PathBuf::from) {
                if file.is_file() {
                    window.app.open(&file);
                }
            }
            Ok(Box::new(window))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_opens_maximized_on_every_system() {
        let window = viewport();
        assert_eq!(window.maximized, Some(true));
        // Not the whole screen with nothing of the system showing:
        // that's Enter Full Screen's.
        assert_eq!(window.fullscreen, None);
        // And it's still told the size it has as a window, for when
        // it's put back to one.
        assert_eq!(window.inner_size, Some(egui::vec2(1280.0, 820.0)));
        assert_eq!(window.min_inner_size, Some(egui::vec2(800.0, 560.0)));
    }

    /// How much of a picture's pixel shows, across and down.
    fn shows(rgba: &[u8], side: u32, x: u32, y: u32) -> u8 {
        rgba[((y * side + x) * 4 + 3) as usize]
    }

    #[test]
    fn the_icon_has_its_corners_rounded_off_on_windows_as_on_a_mac() {
        let drawn = Raster::decode(include_bytes!("../assets/icon.png")).unwrap();
        let side = drawn.width();
        let (last, middle) = (side - 1, side / 2);
        // The picture itself is a whole square, its corners its own blue.
        assert_eq!(shows(drawn.rgba(), side, 0, 0), 255);
        // On Windows it's the whole of its square but for the corners,
        // which are clear, round from 0.225 of its side in.
        let windows = on_windows(&drawn);
        for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
            assert_eq!(shows(&windows, side, x, y), 0, "the corner at {x}, {y}");
        }
        for (x, y) in [
            (middle, 0),
            (middle, last),
            (0, middle),
            (last, middle),
            (middle, middle),
        ] {
            assert_eq!(shows(&windows, side, x, y), 255, "the side at {x}, {y}");
        }
        let round = (side as f32 * WINDOWS_CORNER) as u32;
        assert_eq!(
            shows(&windows, side, round + 2, 0),
            255,
            "past the corner, the edge is whole"
        );
        assert_eq!(
            shows(&windows, side, round / 4, round / 4),
            0,
            "the corner is cut round"
        );
        assert_eq!(shows(&windows, side, round / 2, round / 2), 255);
        // What shows of it is the picture's own, not made smaller.
        let at = ((middle * side + middle) * 4) as usize;
        assert_eq!(windows[at..at + 3], drawn.rgba()[at..at + 3]);
        // The Mac's is smaller than its square, clear all round it.
        let mac = on_a_mac(&drawn);
        assert_eq!(shows(&mac, side, middle, 0), 0);
        assert_eq!(shows(&mac, side, middle, middle), 255);

        // Broidy.ico, which Windows shows for the app among the programs
        // and on the desktop, is cut the same: its largest picture, a PNG.
        let ico = include_bytes!("../windows/Broidy.ico");
        let pictures = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let four = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]) as usize;
        let entry = 6 + 16 * (pictures - 1);
        let (long, from) = (four(entry + 8), four(entry + 12));
        let largest = Raster::decode(&ico[from..from + long]).expect("the largest is a PNG");
        let side = largest.width();
        assert_eq!(side, 256);
        let (last, middle) = (side - 1, side / 2);
        for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
            assert_eq!(shows(largest.rgba(), side, x, y), 0, "the file's corner at {x}, {y}");
        }
        for (x, y) in [
            (middle, 0),
            (middle, last),
            (0, middle),
            (last, middle),
            (middle, middle),
        ] {
            assert_eq!(shows(largest.rgba(), side, x, y), 255, "the file's side at {x}, {y}");
        }
    }
}
