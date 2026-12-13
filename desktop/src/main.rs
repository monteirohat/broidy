//! Broidy for Mac, Windows and Linux.

// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use broidy_desktop::app::{App, MenuBar};
use broidy_desktop::settings::Settings;
use broidy_desktop::words::Language;
use broidy_engine::raster::Raster;
use eframe::egui;

/// The app's icon: the capybara sewn on its cloth.
fn icon() -> egui::IconData {
    let drawn = Raster::decode(include_bytes!("../assets/icon.png")).expect("the icon is a picture");
    let (width, height) = (drawn.width(), drawn.height());
    let mut rgba = drawn.rgba().to_vec();
    if cfg!(target_os = "macos") {
        rgba = on_a_mac(&drawn);
    }
    egui::IconData { rgba, width, height }
}

/// The icon as the Mac shows its apps': a little smaller than its
/// square, with the corners rounded off.
fn on_a_mac(drawn: &Raster) -> Vec<u8> {
    let side = drawn.width() as f32;
    // Apple's grid: the body is 824 of 1024, its corners 185.4.
    let (body, corner) = (side * 824.0 / 1024.0, side * 185.4 / 1024.0);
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
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // The language was set otherwise: the menu bar, which says
        // things once, is put up again to say them in it.
        #[cfg(target_os = "macos")]
        if self.app.speaks_anew() && self.menu.is_some() {
            self.menu = broidy_desktop::system_menu::SystemMenu::new(ui.ctx());
        }
        #[cfg(not(target_os = "macos"))]
        self.app.speaks_anew();
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            for command in menu.commands(self.app.settings.recent_listed()) {
                self.app.run(command, ui.ctx());
            }
            menu.shows(
                &self.app.panels_shown(),
                self.app.grid_shown(),
                self.app.rulers_shown(),
                self.app.settings.look,
                self.app.settings.gantt,
            );
            menu.offers(
                self.app.can_paste(ui.ctx()),
                self.app.can_group(ui.ctx()),
                self.app.can_ungroup(ui.ctx()),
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
    // (The language the settings say, or the computer's: before
    // anything is said.)
    let settings = Settings::load();
    Language::chosen(settings.language.as_deref()).speak();
    let options = eframe::NativeOptions {
        viewport: viewport().with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Broidy",
        options,
        Box::new(move |created| {
            let ctx = &created.egui_ctx;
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
            // (And what an update left beside this copy is taken away.)
            broidy_desktop::install::tidy();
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
}
