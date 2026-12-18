//! File › Print, drawn with no window as the app's other screens are
//! (see `screens.rs`): that it's a submenu of the File menu with the
//! worksheet and the template in it, and nowhere else; that the
//! template's window shows the sheet and remembers what's chosen in it,
//! and that the sheet is saved where it's asked; and that the worksheet
//! is printed as the Export window's PDF of it is, straight to the
//! system's print panel where that asks first, and after a window of
//! the app's own has said what's to be printed where it doesn't. With
//! `BROIDY_SCREENS` naming a folder, what it looks like, as pictures.
//!
//! (No test presses Save PDF… without first handing the app the place
//! to save in: the system's own dialog is never opened. Nor is anything
//! printed: what Print… and Worksheet… hand their pages to is the
//! test's own.)

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::export::{self, Kind};
use broidy_desktop::settings::Settings;
use broidy_desktop::unit::Unit;
use broidy_engine::geom::{Path as Outline, Rect, pt};
use broidy_engine::io::template::{Instead, NoSheet, Pages, Shape, Sheet, Side};
use broidy_engine::io::{self, Paper, Template};
use broidy_engine::model::{Color, Design, FillStitch, Object, RunStitch, SatinStitch, Stitch};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::path::{Path, PathBuf};

/// A flower of sorts: a filled middle, satin petals, a running stem.
fn flower() -> Design {
    let mut design = Design::new("Flower");
    for i in 0..6 {
        let turn = f64::from(i) * std::f64::consts::TAU / 6.0;
        let (from, to) = (pt(9.0, 0.0).rotated(turn), pt(24.0, 0.0).rotated(turn));
        design.add(Object::new(
            Outline::line(from + pt(0.0, -8.0), to + pt(0.0, -8.0)),
            Stitch::Satin(SatinStitch::of_width(5.0)),
            Color::rgb(0xC8, 0x10, 0x2E),
        ));
    }
    design.add(Object::new(
        Outline::rect(Rect::new(pt(-7.0, -15.0), pt(7.0, -1.0))),
        Stitch::Fill(FillStitch::default()),
        Color::rgb(0xF6, 0xC3, 0x24),
    ));
    design.add(Object::new(
        Outline::line(pt(0.0, 18.0), pt(0.0, 40.0)),
        Stitch::Run(RunStitch::default()),
        Color::rgb(0x2E, 0x8B, 0x57),
    ));
    design
}

/// A box so wide and tall sewn round with a run.
fn boxed(name: &str, wide: f64, tall: f64) -> Design {
    let mut design = Design::new(name);
    design.add(Object::new(
        Outline::rect(Rect::new(pt(0.0, 0.0), pt(wide, tall))),
        Stitch::Run(RunStitch::default()),
        Color::BLACK,
    ));
    design
}

/// A folder of this run's own, by a name.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-template-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The app in the work area on a new design, with these settings
/// remembered (and kept nowhere: not the settings of whoever runs the
/// tests).
fn harness<'a>(theme: egui::Theme, menu_bar: MenuBar, settings: Settings) -> Harness<'a, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(0.25)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, menu_bar);
            // (Never the clipboard of whoever runs the tests.)
            app.clipboard = Clipboard::Handed(None);
            // (Nor the system's dialog, whatever a test forgets, nor its
            // printing.)
            app.template_file = |_, _| None;
            app.template_print = |_, _| Ok(false);
            app.worksheet_print = |_, _| Ok(false);
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    harness
}

fn app<'a>(harness: &'a mut Harness<'_, App>) -> &'a mut App {
    harness.state_mut()
}

/// Keeps a picture of the screen, where a folder for them is named.
fn keep(harness: &mut Harness<'_, App>, name: &str) {
    let Some(folder) = std::env::var_os("BROIDY_SCREENS") else {
        return;
    };
    let picture = harness.render().expect("the screen is drawn");
    std::fs::create_dir_all(&folder).unwrap();
    picture.save(Path::new(&folder).join(format!("{name}.png"))).unwrap();
}

/// Opens a design in the work area, from a file written for it.
fn open(harness: &mut Harness<'_, App>, folder: &Path, design: &Design) {
    let file = folder.join(format!("{}.svg", design.name));
    std::fs::write(&file, io::design_to_svg(design)).unwrap();
    app(harness).open(&file);
    for _ in 0..500 {
        harness.run_steps(1);
        if app(harness).opening().is_empty() {
            harness.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("waited too long for the file to open");
}

/// Shows the window, as the File menu's item does.
fn asked(harness: &mut Harness<'_, App>) {
    let ctx = harness.ctx.clone();
    app(harness).run(Command::PrintTemplate, &ctx);
    harness.run_steps(3);
}

fn tap(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(3);
}

/// What's so named in the window: of all that is, in the bars and
/// panels under it too, the one nearest the window's own button.
fn within<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    let button = harness.get_by_label("Save PDF…").rect().center();
    (harness.query_all_by_label(name))
        .min_by(|one, other| {
            let far = |node: &egui_kittest::Node<'_>| node.rect().center().distance(button);
            far(one).total_cmp(&far(other))
        })
        .unwrap_or_else(|| panic!("{name}, in the window"))
}

/// Presses what's so named in the window.
fn choose(harness: &mut Harness<'_, App>, name: &str) {
    within(harness, name).click();
    harness.run_steps(3);
}

/// Worksheet…'s key: ⌘P on a Mac, Ctrl+P on Windows and Linux.
const PRINT: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::P);

/// File › Print, opened as Open Recent is.
fn print_menu(harness: &mut Harness<'_, App>) {
    tap(harness, "File");
    tap(harness, "Print");
}

/// The File menu's Print › Worksheet…, said with its key after it:
/// whether it's there to press.
fn worksheet_item(harness: &Harness<'_, App>) -> bool {
    let item = harness.get_by_label_contains("Worksheet…");
    let said = item.accesskit_node().label().unwrap_or_default();
    let keys = harness.ctx.format_shortcut(&PRINT);
    assert!(said.contains(&keys), "{said}, with {keys}");
    !item.accesskit_node().is_disabled()
}

#[test]
fn print_is_a_submenu_of_the_file_menu_with_the_worksheet_and_the_template_which_wait_with_nothing_sewn() {
    let folder = folder("menu");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    // (Nothing's printed with nothing sewn: not by the menu, nor its
    // key, nor the command.)
    app(&mut harness).printing_asks = true;
    app(&mut harness).worksheet_print = |_, _| panic!("there's nothing to print");
    // Under Send to Machine, the last of the File menu: Print, which
    // opens as Open Recent does. Print Template… is gone.
    tap(&mut harness, "File");
    let (send, print) = (
        harness.get_by_label_contains("Send to Machine…").rect(),
        harness.get_by_label("Print").rect(),
    );
    assert!(send.bottom() <= print.top(), "{send:?} {print:?}");
    assert!(harness.query_by_label_contains("Print Template").is_none());
    keep(&mut harness, "print-menu-closed");
    tap(&mut harness, "Print");
    // In it, Worksheet… with its key, over Template…; with nothing
    // sewn, both waiting.
    let (worksheet, template) = (
        harness.get_by_label_contains("Worksheet…").rect(),
        harness.get_by_label("Template…").rect(),
    );
    assert!(worksheet.bottom() <= template.top(), "{worksheet:?} {template:?}");
    assert!(!worksheet_item(&harness));
    assert!(harness.get_by_label("Template…").accesskit_node().is_disabled());
    keep(&mut harness, "print-menu-waiting");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).can_print_template());
    asked(&mut harness);
    assert!(app(&mut harness).print_template().is_none());
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::PrintWorksheet, &ctx);
    harness.run_steps(3);
    harness.key_press_modifiers(PRINT.modifiers, PRINT.logical_key);
    harness.run_steps(3);
    app(&mut harness).printing_asks = false;
    app(&mut harness).run(Command::PrintWorksheet, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).print_worksheet().is_none());
    assert!(app(&mut harness).notice().is_none());

    // The top bar has no button for either: its right end is as it
    // was, Clean view and the panels' button.
    assert!(harness.query_by_label("Print Template").is_none());
    assert!(harness.query_by_label_contains("Worksheet").is_none());
    harness.get_by_label("Clean view");

    // With something sewn both are there to press, and Template… shows
    // the template's window.
    app(&mut harness).worksheet_print = |_, _| Ok(false);
    open(&mut harness, &folder, &flower());
    assert!(app(&mut harness).can_print_template());
    print_menu(&mut harness);
    assert!(worksheet_item(&harness));
    assert!(!harness.get_by_label("Template…").accesskit_node().is_disabled());
    keep(&mut harness, "print-menu");
    tap(&mut harness, "Template…");
    assert!(app(&mut harness).print_template().is_some());
    assert!(app(&mut harness).print_worksheet().is_none());
    // (Still no button of that name in the bar: the one thing so named
    // is the window's own heading.)
    assert_eq!(harness.query_all_by_label("Print Template").count(), 1);

    // Its close button, Escape and Cancel put it away.
    tap(&mut harness, "Close");
    assert!(app(&mut harness).print_template().is_none());
    asked(&mut harness);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(app(&mut harness).print_template().is_none());
    asked(&mut harness);
    tap(&mut harness, "Cancel");
    assert!(app(&mut harness).print_template().is_none());

    // Not on the start screen: there's no design showing. Both wait
    // there, and the worksheet's key does nothing.
    tap(&mut harness, "Designs");
    assert!(!app(&mut harness).can_print_template());
    asked(&mut harness);
    assert!(app(&mut harness).print_template().is_none());
    app(&mut harness).worksheet_print = |_, _| panic!("there's no design showing");
    print_menu(&mut harness);
    assert!(!worksheet_item(&harness));
    assert!(harness.get_by_label("Template…").accesskit_node().is_disabled());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    harness.key_press_modifiers(PRINT.modifiers, PRINT.logical_key);
    harness.run_steps(3);
    assert!(app(&mut harness).print_worksheet().is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A design of many threads, each a line of its own color: its
/// worksheet's rows go on to a second page.
fn many_threads() -> Design {
    let mut design = Design::new("Sampler");
    for i in 0..24 {
        let y = f64::from(i) * 3.0;
        design.add(Object::new(
            Outline::line(pt(0.0, y), pt(40.0, y)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(10 * i as u8, 200 - 8 * i as u8, 90),
        ));
    }
    design
}

/// The worksheet the Export window writes as a PDF of the design that's
/// showing, with the same settings: what's to be printed.
fn worksheet(harness: &mut Harness<'_, App>) -> Vec<u8> {
    let app = app(harness);
    let sheet = export::sheet(&app.settings);
    let (files, _) = export::files(app.document(), &[Kind::WorksheetPdf], &sheet);
    assert_eq!(files.len(), 1);
    files[0].1.clone()
}

/// What the tests' printing of the worksheet was handed, in the test
/// that goes straight to the print panel: each worksheet, and what it
/// was to be called.
static PANEL: std::sync::Mutex<Vec<(Vec<u8>, String)>> = std::sync::Mutex::new(Vec::new());

#[test]
fn worksheet_goes_straight_to_the_systems_print_panel_where_that_asks_first() {
    let folder = folder("worksheet-panel");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    // (As on a Mac: its print panel asks what's printed, and where.)
    app(&mut harness).printing_asks = true;
    app(&mut harness).template_file = |_, _| panic!("nothing's saved");
    app(&mut harness).export_folder = |_| panic!("nothing's exported");
    open(&mut harness, &folder, &flower());
    // Given up in the print panel: nothing more's done, and nothing's
    // said.
    app(&mut harness).worksheet_print = |sheet, name| {
        PANEL.lock().unwrap().push((sheet.to_vec(), name.to_string()));
        Ok(false)
    };
    print_menu(&mut harness);
    harness.get_by_label_contains("Worksheet…").click();
    harness.run_steps(3);
    assert!(app(&mut harness).print_worksheet().is_none());
    assert!(app(&mut harness).notice().is_none());
    // Its key does the same; and, held with it, P doesn't take the Pen.
    let tool = app(&mut harness).tools.in_hand();
    harness.key_press_modifiers(PRINT.modifiers, PRINT.logical_key);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), tool);
    // Printed: as given up, nothing more.
    app(&mut harness).worksheet_print = |sheet, name| {
        PANEL.lock().unwrap().push((sheet.to_vec(), name.to_string()));
        Ok(true)
    };
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::PrintWorksheet, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).print_worksheet().is_none());
    assert!(app(&mut harness).notice().is_none());
    // Each time, the pages the Export window's worksheet PDF has, called
    // by the design's name; and no file kept anywhere.
    let printed = std::mem::take(&mut *PANEL.lock().unwrap());
    let pages = worksheet(&mut harness);
    assert_eq!(printed.len(), 3);
    for (sheet, name) in &printed {
        assert!(*sheet == pages, "not the Export window's worksheet");
        assert_eq!(name, "Flower worksheet");
    }
    // The Mac's print panel is handed it as the page it is, A4 upright,
    // where sizes are shown in millimetres.
    #[cfg(target_os = "macos")]
    {
        let (wide, high) = broidy_desktop::printing::page_size(&pages).expect("the Mac reads it");
        assert!(
            (wide - 595.28).abs() < 0.01 && (high - 841.89).abs() < 0.01,
            "{wide} × {high}"
        );
    }
    assert!(std::fs::read_dir(&folder).unwrap().all(|file| {
        let file = file.unwrap().path();
        file.extension().is_some_and(|ending| ending == "svg")
    }));
    // Where it can't be printed, it's said why, as the template's
    // Print… says it.
    app(&mut harness).worksheet_print = |_, _| Err("No printer is set up.".into());
    print_menu(&mut harness);
    harness.get_by_label_contains("Worksheet…").click();
    harness.run_steps(3);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "The worksheet couldn't be printed");
    assert_eq!(lines, ["No printer is set up."]);
    assert!(app(&mut harness).print_worksheet().is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

/// What the tests' printing of the worksheet was handed, in the test of
/// the app's own window.
static ASKED: std::sync::Mutex<Vec<(Vec<u8>, String)>> = std::sync::Mutex::new(Vec::new());

/// What's so named in the Print Worksheet window: of all that is, the
/// one nearest the window's Cancel.
fn in_worksheet<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    let cancel = harness.get_by_label("Cancel").rect().center();
    (harness.query_all_by_label(name))
        .min_by(|one, other| {
            let far = |node: &egui_kittest::Node<'_>| node.rect().center().distance(cancel);
            far(one).total_cmp(&far(other))
        })
        .unwrap_or_else(|| panic!("{name}, in the window"))
}

#[test]
fn where_the_systems_printing_asks_nothing_a_window_says_what_will_be_printed_and_prints_it_when_asked() {
    let folder = folder("worksheet-window");
    for (theme, name) in [(egui::Theme::Light, "worksheet"), (egui::Theme::Dark, "worksheet-dark")] {
        let mut harness = harness(theme, MenuBar::InWindow, Settings::default());
        // (As on Windows and Linux: what the system prints with asks
        // nothing more, Linux's lp printing at once.)
        app(&mut harness).printing_asks = false;
        app(&mut harness).worksheet_print = |_, _| panic!("nothing's printed till Print is pressed");
        open(&mut harness, &folder, &flower());
        print_menu(&mut harness);
        keep(&mut harness, &format!("{name}-menu"));
        harness.get_by_label_contains("Worksheet…").click();
        harness.run_steps(3);
        assert!(app(&mut harness).print_worksheet().is_some());
        // What's to be printed: the worksheet of the design named, what
        // it has on it, its paper and how many pages; where it goes;
        // and Cancel and Print.
        for said in [
            "Print Worksheet",
            "Flower",
            "Paper",
            "A4",
            "Pages",
            "1",
            "Cancel",
            "Print",
        ] {
            in_worksheet(&harness, said);
        }
        harness.get_by_label(
            "The design's size, hoop, stitches, threads and time, a picture of its stitches, and a row for each \
             thread in the order they go on.",
        );
        harness.get_by_label(if cfg!(windows) {
            "Print hands it to the program that prints PDF files on this computer."
        } else {
            "Print sends it straight to the printer set as the default, with nothing more asked."
        });
        let (cancel, print) = (
            harness.get_by_label("Cancel").rect(),
            in_worksheet(&harness, "Print").rect(),
        );
        assert!(cancel.right() <= print.left(), "{cancel:?} {print:?}");
        keep(&mut harness, name);

        // Its close button, Cancel and Escape put it away, with nothing
        // printed.
        tap(&mut harness, "Close");
        assert!(app(&mut harness).print_worksheet().is_none());
        let ctx = harness.ctx.clone();
        app(&mut harness).run(Command::PrintWorksheet, &ctx);
        harness.run_steps(3);
        tap(&mut harness, "Cancel");
        assert!(app(&mut harness).print_worksheet().is_none());
        // (By its key, too.)
        harness.key_press_modifiers(PRINT.modifiers, PRINT.logical_key);
        harness.run_steps(3);
        assert!(app(&mut harness).print_worksheet().is_some());
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert!(app(&mut harness).print_worksheet().is_none());

        // Print hands it to the system's printing, the pages the Export
        // window's worksheet PDF has, called by the design's name: the
        // window's put away once it's printed; given up, it stays.
        app(&mut harness).worksheet_print = |sheet, name| {
            ASKED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
            Ok(false)
        };
        app(&mut harness).run(Command::PrintWorksheet, &ctx);
        harness.run_steps(3);
        tap(&mut harness, "Print");
        assert!(app(&mut harness).print_worksheet().is_some());
        app(&mut harness).worksheet_print = |sheet, name| {
            ASKED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
            Ok(true)
        };
        tap(&mut harness, "Print");
        assert!(app(&mut harness).print_worksheet().is_none());
        assert!(app(&mut harness).notice().is_none());
        // (Enter prints too.)
        app(&mut harness).run(Command::PrintWorksheet, &ctx);
        harness.run_steps(3);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        assert!(app(&mut harness).print_worksheet().is_none());
        let printed = std::mem::take(&mut *ASKED.lock().unwrap());
        let pages = worksheet(&mut harness);
        assert_eq!(printed.len(), 3);
        for (sheet, name) in &printed {
            assert!(*sheet == pages, "not the Export window's worksheet");
            assert_eq!(name, "Flower worksheet");
        }

        // Where it can't be printed, the window stays and it's said why.
        app(&mut harness).worksheet_print = |_, _| Err("lp: Error - No default destination.".into());
        app(&mut harness).run(Command::PrintWorksheet, &ctx);
        harness.run_steps(3);
        tap(&mut harness, "Print");
        let (title, lines) = app(&mut harness).notice().expect("it's said");
        assert_eq!(title, "The worksheet couldn't be printed");
        assert_eq!(lines, ["lp: Error - No default destination."]);
        assert!(app(&mut harness).print_worksheet().is_some());
        keep(&mut harness, &format!("{name}-couldnt"));
    }

    // A design of many threads: two pages, which it says; on Letter,
    // where sizes are shown in inches, as the Export window's is.
    let mut settings = Settings::default();
    settings.unit = Unit::Inches;
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow, settings);
    app(&mut harness).printing_asks = false;
    open(&mut harness, &folder, &many_threads());
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::PrintWorksheet, &ctx);
    harness.run_steps(3);
    for said in ["Sampler", "Letter", "2"] {
        in_worksheet(&harness, said);
    }
    keep(&mut harness, "worksheet-two-pages");
    app(&mut harness).worksheet_print = |sheet, name| {
        ASKED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
        Ok(true)
    };
    tap(&mut harness, "Print");
    let printed = std::mem::take(&mut *ASKED.lock().unwrap());
    let pages = worksheet(&mut harness);
    assert!(String::from_utf8_lossy(&pages).contains("/Count 2"));
    assert_eq!(printed, [(pages, "Sampler worksheet".to_string())]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_window_shows_the_sheet_and_what_is_chosen_is_remembered() {
    let folder = folder("window");
    for (theme, name) in [(egui::Theme::Light, "template"), (egui::Theme::Dark, "template-dark")] {
        let mut harness = harness(theme, MenuBar::Systems, Settings::default());
        open(&mut harness, &folder, &flower());
        asked(&mut harness);
        // Headed by its name and the design's; its choices; its buttons.
        for said in [
            "Print Template",
            "Flower",
            "Shape",
            "Contour",
            "Rectangle",
            "Paper",
            "A4",
            "Letter",
            "Print",
            "Color",
            "Black & White",
            "Cancel",
            "Save PDF…",
        ] {
            within(&harness, said);
        }
        harness.get_by_label("Margin: 2 mm");
        harness.get_by_label("Print it at actual size (100%) and check its rulers with a real one.");
        // The sheet, as it is at first: the design's contour 2 mm from
        // its stitches, in color, on A4 upright, with both rulers.
        let plan = app(&mut harness).document().plan.clone();
        let window = app(&mut harness).print_template().unwrap();
        let sheet = window.sheet().unwrap().clone().unwrap();
        assert_eq!(
            sheet,
            io::template::sheet(
                &{
                    let mut named = plan.clone();
                    named.name = "Flower".into();
                    named
                },
                &Template::default()
            )
            .unwrap()
        );
        assert!(sheet.page == (210.0, 297.0) && sheet.color && sheet.rulers.len() == 2);
        assert_eq!(sheet.name, "Flower");
        // Laid out once, and not again while nothing changes.
        assert_eq!(window.times_laid(), 1);
        harness.run_steps(12);
        assert_eq!(app(&mut harness).print_template().unwrap().times_laid(), 1);
        keep(&mut harness, name);

        // Each choice is a new sheet, and is remembered.
        let chosen = |harness: &mut Harness<'_, App>| app(harness).settings.template();
        let laid = |harness: &mut Harness<'_, App>| {
            let window = app(harness).print_template().unwrap();
            (window.sheet().unwrap().clone().unwrap(), window.times_laid())
        };
        choose(&mut harness, "Rectangle");
        assert_eq!(chosen(&mut harness).shape, Shape::Rectangle);
        let (sheet, times) = laid(&mut harness);
        assert!(sheet.outline.len() == 1 && times == 2);
        choose(&mut harness, "Letter");
        assert_eq!(chosen(&mut harness).paper, Paper::Letter);
        assert_eq!(laid(&mut harness).0.page, (215.9, 279.4));
        choose(&mut harness, "Black & White");
        assert!(!chosen(&mut harness).color);
        let (sheet, times) = laid(&mut harness);
        assert!(!sheet.color && !sheet.body.is_empty() && times == 4);
        // The margin, by its slider: with the keys on it, a step is
        // half a millimetre.
        harness.get_by_label("Margin: 2 mm").focus();
        harness.run_steps(2);
        harness.key_press(egui::Key::ArrowRight);
        harness.run_steps(3);
        harness.key_press(egui::Key::ArrowRight);
        harness.run_steps(3);
        assert_eq!(chosen(&mut harness).margin, 3.0);
        harness.get_by_label("Margin: 3 mm");
        let (sheet, times) = laid(&mut harness);
        assert!(sheet.facts.contains("Rectangle 3 mm"), "{}", sheet.facts);
        assert_eq!(times, 6);
        harness.run_steps(8);
        assert_eq!(laid(&mut harness).1, 6);
        keep(&mut harness, &format!("{name}-rectangle-grey"));

        // Put away and shown again, it's as it was left.
        tap(&mut harness, "Cancel");
        assert!(app(&mut harness).print_template().is_none());
        asked(&mut harness);
        let (sheet, _) = laid(&mut harness);
        assert!(sheet.outline.len() == 1 && sheet.page == (215.9, 279.4) && !sheet.color);
        assert_eq!(
            chosen(&mut harness),
            Template {
                shape: Shape::Rectangle,
                margin: 3.0,
                paper: Paper::Letter,
                color: false,
                pages: Pages::One,
            }
        );
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_paper_is_letter_at_first_where_sizes_are_in_inches_and_the_page_turns_for_a_wide_design() {
    let folder = folder("turned");
    let mut settings = Settings::default();
    settings.unit = Unit::Inches;
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems, settings);
    assert_eq!(app(&mut harness).settings.template().paper, Paper::Letter);
    // Too wide for the page upright: it's on its side, which is said.
    open(&mut harness, &folder, &boxed("Banner", 230.0, 90.0));
    asked(&mut harness);
    let sheet = (app(&mut harness).print_template().unwrap().sheet().unwrap())
        .clone()
        .unwrap();
    assert!(sheet.turned && sheet.page == (279.4, 215.9));
    harness.get_by_label("The page is on its side, for the design to fit.");
    keep(&mut harness, "template-turned");
    tap(&mut harness, "Cancel");

    // Too tall with a ruler over it: the one down the left alone,
    // which is said too.
    open(&mut harness, &folder, &boxed("Tall", 150.0, 225.0));
    asked(&mut harness);
    let sheet = (app(&mut harness).print_template().unwrap().sheet().unwrap())
        .clone()
        .unwrap();
    assert_eq!(
        sheet.rulers.iter().map(|ruler| ruler.side).collect::<Vec<Side>>(),
        [Side::Left]
    );
    harness.get_by_label("There's room for one ruler alone.");
    tap(&mut harness, "Cancel");

    // Larger than the paper either way: said, with nothing to save, by
    // the button or by Enter.
    open(&mut harness, &folder, &boxed("Huge", 250.0, 250.0));
    asked(&mut harness);
    let window = app(&mut harness).print_template().unwrap();
    assert_eq!(
        window.sheet().unwrap().clone(),
        Err(NoSheet::TooBig(Instead::Pages(Paper::Letter, 4)))
    );
    harness.get_by_label("The design at its own size doesn't fit this paper.");
    // Larger than the other paper too, at any margin: said, with how
    // many pages of this one it takes and a button for them (since
    // 0.3.16; nothing to set before).
    harness.get_by_label("It's larger than A4 and Letter at any margin.");
    harness.get_by_label("It takes 4 pages of Letter.");
    harness.get_by_label("Use 4 pages");
    assert!(harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
    assert!(harness.get_by_label("Print…").accesskit_node().is_disabled());
    keep(&mut harness, "template-too-big");
    app(&mut harness).template_file = |_, _| panic!("there's nothing to save");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).print_template().is_some());
    std::fs::remove_dir_all(folder).unwrap();
}

/// The sheet the window shows, or why there's none.
fn shown(harness: &mut Harness<'_, App>) -> Result<Sheet, NoSheet> {
    (app(harness).print_template().unwrap().sheet())
        .expect("laid out")
        .clone()
}

/// A ring with a dot in its middle, as an O with something in it: a
/// satin ring and a filled dot.
fn dotted() -> Design {
    let mut design = Design::new("Dotted");
    design.add(Object::new(
        Outline::circle(pt(0.0, 0.0), 25.0),
        Stitch::Satin(SatinStitch::of_width(4.0)),
        Color::rgb(0xC8, 0x10, 0x2E),
    ));
    design.add(Object::new(
        Outline::circle(pt(0.0, 0.0), 4.0),
        Stitch::Fill(FillStitch::default()),
        Color::rgb(0xF6, 0xC3, 0x24),
    ));
    design
}

#[test]
fn a_ring_with_a_dot_in_it_has_one_line_to_cut_round_its_outside() {
    let folder = folder("dotted");
    for (theme, name) in [
        (egui::Theme::Light, "template-dotted"),
        (egui::Theme::Dark, "template-dotted-dark"),
    ] {
        let mut harness = harness(theme, MenuBar::Systems, Settings::default());
        open(&mut harness, &folder, &dotted());
        asked(&mut harness);
        keep(&mut harness, name);
        // (Where the pictures are kept, the sheet's file too, to be
        // turned into a picture and looked at.)
        if let Some(screens) = std::env::var_os("BROIDY_SCREENS") {
            let app = app(&mut harness);
            let (_, file) = (app.print_template().unwrap().file(app.document())).expect("a sheet");
            std::fs::write(Path::new(&screens).join(format!("{name}.pdf")), file).unwrap();
        }
        // The paper is cut along the ring's outside alone: not round
        // its hole, nor round the dot in it, which is on paper that's
        // kept.
        let sheet = shown(&mut harness).unwrap();
        assert_eq!(sheet.outline.len(), 1, "{} lines to cut", sheet.outline.len());
        let middle = sheet.design.center();
        assert!(sheet.outline[0].iter().all(|point| point.distance(middle) > 27.0));
        // Each way it's made: in black alone, the dot is still drawn.
        choose(&mut harness, "Black & White");
        let sheet = shown(&mut harness).unwrap();
        assert_eq!(sheet.outline.len(), 1);
        assert!(
            sheet
                .body
                .iter()
                .any(|ring| ring.iter().all(|point| point.distance(middle) < 7.0))
        );
        keep(&mut harness, &format!("{name}-grey"));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn where_the_design_doesnt_fit_what_would_is_said_and_a_button_sets_it() {
    let folder = folder("instead");
    for (theme, name) in [
        (egui::Theme::Light, "template-instead"),
        (egui::Theme::Dark, "template-instead-dark"),
    ] {
        let mut settings = Settings::default();
        settings.set_template(Template {
            margin: 15.0,
            ..Template::default()
        });
        let mut harness = harness(theme, MenuBar::Systems, settings);
        let set = |harness: &mut Harness<'_, App>| app(harness).settings.template();

        // A margin narrower than 15 mm fits this paper: the widest that
        // does, in the margin's steps, is said, with a button that sets
        // it. The button is the one way the window changes.
        open(&mut harness, &folder, &boxed("Tall", 157.4, 200.0));
        asked(&mut harness);
        assert_eq!(shown(&mut harness), Err(NoSheet::TooBig(Instead::Margin(11.0))));
        harness.get_by_label("The design at its own size doesn't fit this paper.");
        harness.get_by_label("It fits with a margin of 11 mm.");
        assert!(harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
        assert_eq!(set(&mut harness).margin, 15.0);
        keep(&mut harness, &format!("{name}-margin"));
        tap(&mut harness, "Use 11 mm");
        assert_eq!(
            set(&mut harness),
            Template {
                margin: 11.0,
                ..Template::default()
            }
        );
        assert!(shown(&mut harness).is_ok());
        harness.get_by_label("Margin: 11 mm");
        assert!(harness.query_by_label("It fits with a margin of 11 mm.").is_none());
        assert!(harness.query_by_label_contains("Use ").is_none());
        assert!(!harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
        keep(&mut harness, &format!("{name}-margin-set"));
        tap(&mut harness, "Cancel");

        // Too wide for A4 at any margin, and not for Letter: the other
        // paper, at the margin there is.
        app(&mut harness).settings.set_template(Template::default());
        open(&mut harness, &folder, &boxed("Wide", 181.0, 165.0));
        asked(&mut harness);
        assert_eq!(shown(&mut harness), Err(NoSheet::TooBig(Instead::Paper(Paper::Letter))));
        harness.get_by_label("It fits on Letter.");
        keep(&mut harness, &format!("{name}-paper"));
        tap(&mut harness, "Use Letter");
        assert_eq!(
            set(&mut harness),
            Template {
                paper: Paper::Letter,
                ..Template::default()
            }
        );
        assert!(shown(&mut harness).is_ok());
        tap(&mut harness, "Cancel");

        // Letter with a narrower margin, and A4 at none: both are set.
        app(&mut harness).settings.set_template(Template::default());
        open(&mut harness, &folder, &boxed("Broad", 184.0, 165.0));
        asked(&mut harness);
        assert_eq!(
            shown(&mut harness),
            Err(NoSheet::TooBig(Instead::PaperAndMargin(Paper::Letter, 1.0)))
        );
        harness.get_by_label("It fits on Letter with a margin of 1 mm.");
        keep(&mut harness, &format!("{name}-paper-margin"));
        tap(&mut harness, "Use Letter, 1 mm");
        assert_eq!(
            set(&mut harness),
            Template {
                margin: 1.0,
                paper: Paper::Letter,
                ..Template::default()
            }
        );
        assert!(shown(&mut harness).unwrap().turned);
        harness.get_by_label("Margin: 1 mm");
        harness.get_by_label("The page is on its side, for the design to fit.");
        keep(&mut harness, &format!("{name}-paper-margin-set"));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// Where the tests have the sheet saved: a folder of this run's own.
fn saved() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-template-saved-{}", std::process::id()))
}

#[test]
fn save_pdf_writes_the_sheet_where_its_asked() {
    let folder = folder("save");
    let into = saved();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems, Settings::default());
    open(&mut harness, &folder, &flower());
    asked(&mut harness);
    // Nowhere chosen: nothing's written, and the window stays.
    app(&mut harness).template_file = |_, _| None;
    tap(&mut harness, "Save PDF…");
    assert!(app(&mut harness).print_template().is_some());
    // Somewhere chosen (the dialog starts in the design's folder and
    // offers its name): the sheet is there, a PDF of one page, the one
    // the engine makes of the design under its name.
    app(&mut harness).template_file = |at, name| {
        assert!(at.is_some_and(|at| at.ends_with(format!("broidy-template-save-{}", std::process::id()))));
        assert_eq!(name, "Flower-template.pdf");
        // (Typed without its ending.)
        Some(saved().join("To place"))
    };
    tap(&mut harness, "Save PDF…");
    assert!(app(&mut harness).print_template().is_none());
    assert!(app(&mut harness).notice().is_none());
    let file = std::fs::read(into.join("To place.pdf")).unwrap();
    assert!(file.starts_with(b"%PDF-1.4") && file.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&file).into_owned();
    assert!(text.contains("/Count 1") && text.contains("/MediaBox [0 0 595.28 841.89]"));
    let mut named = app(&mut harness).document().plan.clone();
    named.name = "Flower".into();
    assert_eq!(file, io::template_pdf(&named, &Template::default()).unwrap());
    // With the choices made in the window, by Enter.
    asked(&mut harness);
    choose(&mut harness, "Rectangle");
    choose(&mut harness, "Black & White");
    app(&mut harness).template_file = |_, _| Some(saved().join("Grey.pdf"));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).print_template().is_none());
    let grey = Template {
        shape: Shape::Rectangle,
        color: false,
        ..Template::default()
    };
    assert_eq!(
        std::fs::read(into.join("Grey.pdf")).unwrap(),
        io::template_pdf(&named, &grey).unwrap()
    );
    // Where it can't be kept, it's said why.
    asked(&mut harness);
    app(&mut harness).template_file = |_, _| Some(saved().join("none-such").join("Flower.pdf"));
    tap(&mut harness, "Save PDF…");
    let (title, _) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "The template couldn't be saved");
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

/// What the tests' printing was handed: each sheet, and what it was to
/// be called.
static PRINTED: std::sync::Mutex<Vec<(Vec<u8>, String)>> = std::sync::Mutex::new(Vec::new());

#[test]
fn print_hands_the_sheet_to_the_systems_printing_with_no_file_saved() {
    let folder = folder("print");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems, Settings::default());
    open(&mut harness, &folder, &flower());
    asked(&mut harness);
    // Print… is beside Save PDF…, between it and Cancel.
    let (cancel, print, save) = (
        within(&harness, "Cancel").rect(),
        harness.get_by_label("Print…").rect(),
        harness.get_by_label("Save PDF…").rect(),
    );
    assert!(
        cancel.right() <= print.left() && print.right() <= save.left(),
        "{print:?}"
    );
    assert!((print.center().y - save.center().y).abs() < 1.0);
    keep(&mut harness, "template-print");
    // Given up in the system's print panel: the window stays.
    app(&mut harness).template_print = |sheet, name| {
        PRINTED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
        Ok(false)
    };
    tap(&mut harness, "Print…");
    assert!(app(&mut harness).print_template().is_some());
    assert!(app(&mut harness).notice().is_none());
    // Printed: the window's put away, nothing's saved anywhere, and what
    // was printed is the sheet the engine makes of the design, called
    // by its name; with the choices made in the window, too.
    choose(&mut harness, "Black & White");
    app(&mut harness).template_file = |_, _| panic!("nothing's saved");
    app(&mut harness).template_print = |sheet, name| {
        PRINTED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
        Ok(true)
    };
    tap(&mut harness, "Print…");
    assert!(app(&mut harness).print_template().is_none());
    assert!(app(&mut harness).notice().is_none());
    let printed = std::mem::take(&mut *PRINTED.lock().unwrap());
    let mut named = app(&mut harness).document().plan.clone();
    named.name = "Flower".into();
    let grey = Template {
        color: false,
        ..Template::default()
    };
    assert_eq!(printed.len(), 2);
    assert_eq!(
        printed[0],
        (
            io::template_pdf(&named, &Template::default()).unwrap(),
            "Flower template".into()
        )
    );
    assert_eq!(
        printed[1],
        (io::template_pdf(&named, &grey).unwrap(), "Flower template".into())
    );
    // The Mac's print panel is handed the sheet as the page it is, a
    // point of it a point of paper: A4, upright.
    #[cfg(target_os = "macos")]
    for (sheet, _) in &printed {
        let (wide, high) = broidy_desktop::printing::page_size(sheet).expect("the Mac reads it");
        assert!(
            (wide - 595.28).abs() < 0.01 && (high - 841.89).abs() < 0.01,
            "{wide} × {high}"
        );
    }
    assert!(std::fs::read_dir(&folder).unwrap().all(|file| {
        let file = file.unwrap().path();
        file.extension().is_some_and(|ending| ending == "svg")
    }));
    // Where it can't be printed, it's said why.
    asked(&mut harness);
    app(&mut harness).template_print = |_, _| Err("No printer is set up.".into());
    tap(&mut harness, "Print…");
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "The template couldn't be printed");
    assert_eq!(lines, ["No printer is set up."]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Rings sewn round with a run, each about a middle and so wide.
fn rings(name: &str, rings: &[(broidy_engine::geom::Point, f64)]) -> Design {
    let mut design = Design::new(name);
    for &(middle, radius) in rings {
        design.add(Object::new(
            Outline::circle(middle, radius),
            Stitch::Run(RunStitch::default()),
            Color::BLACK,
        ));
    }
    design
}

/// The names of the pages the window's picture shows, left to right
/// and top to bottom as they lie in it.
fn pages_shown(harness: &Harness<'_, App>, names: &[&str]) -> Vec<egui::Rect> {
    names
        .iter()
        .map(|name| {
            let found: Vec<_> = harness.query_all_by_label(name).collect();
            assert_eq!(found.len(), 1, "{name}, once in the picture");
            found[0].rect()
        })
        .collect()
}

#[test]
fn larger_than_either_paper_it_is_offered_on_several_pages_and_printed_on_them() {
    let folder = folder("pages");
    let several = Template {
        pages: Pages::Several,
        ..Template::default()
    };
    for (theme, name) in [
        (egui::Theme::Light, "template-pages"),
        (egui::Theme::Dark, "template-pages-dark"),
    ] {
        let mut harness = harness(theme, MenuBar::Systems, Settings::default());
        // Larger than a hundred pages: said as it was, with nothing to set.
        open(&mut harness, &folder, &boxed("Wall", 3000.0, 3000.0));
        asked(&mut harness);
        assert_eq!(shown(&mut harness), Err(NoSheet::TooBig(Instead::Neither)));
        harness.get_by_label("It's larger than A4 and Letter at any margin.");
        assert!(harness.query_by_label_contains("Use ").is_none());
        assert!(harness.query_by_label_contains("pages of").is_none());
        tap(&mut harness, "Cancel");
        // Larger than A4 and Letter at any margin: no sheet on one page;
        // that's said, how many pages of the paper it takes, and a button
        // that has it printed on them.
        open(&mut harness, &folder, &boxed("Huge", 300.0, 300.0));
        asked(&mut harness);
        assert_eq!(shown(&mut harness), Err(NoSheet::TooBig(Instead::Pages(Paper::A4, 4))));
        harness.get_by_label("The design at its own size doesn't fit this paper.");
        harness.get_by_label("It's larger than A4 and Letter at any margin.");
        harness.get_by_label("It takes 4 pages of A4.");
        assert!(harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
        assert!(harness.get_by_label("Print…").accesskit_node().is_disabled());
        keep(&mut harness, &format!("{name}-offered"));
        tap(&mut harness, "Use 4 pages");
        // Set, and remembered as any choice is.
        assert_eq!(app(&mut harness).settings.template(), several);
        let sheet = shown(&mut harness).unwrap();
        let mut named = app(&mut harness).document().plan.clone();
        named.name = "Huge".into();
        assert_eq!(sheet, io::template::sheet(&named, &several).unwrap());
        let tiles = sheet.tiles.as_ref().expect("on several pages");
        assert_eq!((tiles.across, tiles.down, tiles.count()), (2, 2, 4));
        // Said under the choices: how many, how they lie, how they're put
        // together; the error and its button gone.
        harness.get_by_label("Print it at actual size (100%) and check its rulers with a real one.");
        harness.get_by_label("It takes 4 pages of A4, 2 across and 2 down.");
        harness.get_by_label("Cut each page along its solid lines and tape it on the dotted lines with its name.");
        assert!(
            harness
                .query_by_label("The design at its own size doesn't fit this paper.")
                .is_none()
        );
        assert!(harness.query_by_label_contains("Use ").is_none());
        assert!(
            harness
                .query_by_label("Pages with nothing of the design on them are left out.")
                .is_none()
        );
        assert!(!harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
        // The picture shows the pages over the sheet, each named where it
        // lies: A2 right of A1, B1 under it.
        let [a1, a2, b1, b2] = pages_shown(&harness, &["A1", "A2", "B1", "B2"])[..] else {
            unreachable!()
        };
        let picture = within(&harness, "Shape").rect().left();
        assert!(a1.right() < picture && a2.left() > a1.left() && b1.top() > a1.top());
        assert!((a1.center().y - a2.center().y).abs() < 1.0 && (a1.center().x - b1.center().x).abs() < 1.0);
        assert!(b2.left() > b1.left() && b2.top() > a2.top());
        keep(&mut harness, name);
        if let Some(screens) = std::env::var_os("BROIDY_SCREENS") {
            let app = app(&mut harness);
            let (_, file) = (app.print_template().unwrap().file(app.document())).expect("a sheet");
            std::fs::write(Path::new(&screens).join(format!("{name}.pdf")), file).unwrap();
        }
        // Print… hands every page to the system's printing; Save PDF…
        // writes them all in one file.
        app(&mut harness).template_print = |sheet, name| {
            PAGES_PRINTED.lock().unwrap().push((sheet.to_vec(), name.to_string()));
            Ok(true)
        };
        tap(&mut harness, "Print…");
        assert!(app(&mut harness).print_template().is_none());
        let printed = std::mem::take(&mut *PAGES_PRINTED.lock().unwrap());
        assert_eq!(printed.len(), 1);
        let file = io::template_pdf(&named, &several).unwrap();
        assert_eq!(printed[0], (file.clone(), "Huge template".to_string()));
        assert_eq!(broidy_desktop::worksheet::pages(&printed[0].0), 4);
        #[cfg(target_os = "macos")]
        {
            let (wide, high) = broidy_desktop::printing::page_size(&printed[0].0).expect("the Mac reads it");
            assert!(
                (wide - 595.28).abs() < 0.01 && (high - 841.89).abs() < 0.01,
                "{wide} × {high}"
            );
        }
        asked(&mut harness);
        let into = folder.join(format!("saved-{name}"));
        std::fs::create_dir_all(&into).unwrap();
        SAVED_IN.lock().unwrap().replace(into.clone());
        app(&mut harness).template_file = |_, name| {
            assert_eq!(name, "Huge-template.pdf");
            SAVED_IN.lock().unwrap().clone().map(|into| into.join(name))
        };
        tap(&mut harness, "Save PDF…");
        assert!(app(&mut harness).print_template().is_none());
        assert_eq!(std::fs::read(into.join("Huge-template.pdf")).unwrap(), file);

        // Remembered: the next design larger than the paper is on several
        // pages straight away; here, two rings far apart, the page at the
        // foot on the left with nothing on it left out, which is said and
        // shown.
        open(
            &mut harness,
            &folder,
            &rings("Apart", &[(pt(0.0, 0.0), 40.0), (pt(400.0, 300.0), 40.0)]),
        );
        asked(&mut harness);
        let tiles = shown(&mut harness).unwrap().tiles.expect("on several pages");
        assert_eq!((tiles.across, tiles.down, tiles.count()), (3, 2, 5));
        harness.get_by_label("It takes 5 pages of A4, 3 across and 2 down.");
        harness.get_by_label("Pages with nothing of the design on them are left out.");
        let shown_names = pages_shown(&harness, &["A1", "A2", "A3", "B2", "B3"]);
        assert!(harness.query_by_label("B1").is_none());
        assert!(shown_names[2].left() > shown_names[1].left());
        keep(&mut harness, &format!("{name}-left-out"));
        tap(&mut harness, "Cancel");

        // On their side where fewer are needed so: said.
        open(&mut harness, &folder, &boxed("Banner", 700.0, 100.0));
        asked(&mut harness);
        let tiles = shown(&mut harness).unwrap().tiles.expect("on several pages");
        assert!(tiles.turned && tiles.count() == 3);
        harness.get_by_label("It takes 3 pages of A4, 3 across and 1 down.");
        harness.get_by_label("The pages are on their side, for fewer of them.");
        keep(&mut harness, &format!("{name}-turned"));
        tap(&mut harness, "Cancel");

        // And a design that fits one page is that page, as it was, with
        // nothing said of pages.
        open(&mut harness, &folder, &flower());
        asked(&mut harness);
        let sheet = shown(&mut harness).unwrap();
        assert!(sheet.tiles.is_none() && sheet.page == (210.0, 297.0));
        let mut flower_plan = app(&mut harness).document().plan.clone();
        flower_plan.name = "Flower".into();
        assert_eq!(sheet, io::template::sheet(&flower_plan, &Template::default()).unwrap());
        assert!(harness.query_by_label_contains("pages of A4").is_none());
        assert!(harness.query_by_label("A1").is_none());
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// What the tests' printing was handed of a sheet on several pages; and
/// where Save PDF… is to write it.
static PAGES_PRINTED: std::sync::Mutex<Vec<(Vec<u8>, String)>> = std::sync::Mutex::new(Vec::new());
static SAVED_IN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// The windows as they're seen in each language the app speaks, for
/// someone to look the pictures over, with the File menu's Print that
/// has their items. The language is the whole program's, so this is run
/// alone:
/// `BROIDY_SCREENS=… cargo test -p broidy-desktop --test print_template every_language -- --ignored`.
#[test]
#[ignore = "speaks each language in turn, which every other test would hear"]
fn every_language_is_seen_in_the_window() {
    use broidy_desktop::words::{Language, words};
    let folder = folder("words");
    for language in Language::ALL {
        language.speak();
        let code = language.code();
        let said = words();
        let mut harness = harness(egui::Theme::Dark, MenuBar::InWindow, Settings::default());
        open(&mut harness, &folder, &flower());
        // The worksheet's window first, where the system's printing
        // asks nothing.
        app(&mut harness).printing_asks = false;
        tap(&mut harness, said.file);
        tap(&mut harness, said.template.print_it);
        keep(&mut harness, &format!("template-{code}-menu"));
        (harness.get_by_label_contains(&format!("{}…", said.template.worksheet_item))).click();
        harness.run_steps(3);
        for name in [
            said.template.worksheet_title,
            said.template.paper,
            said.template.pages,
            said.template.worksheet_has,
            said.template.print_it,
            said.cancel,
        ] {
            assert!(harness.query_all_by_label(name).count() >= 1, "{code}: {name}");
        }
        keep(&mut harness, &format!("worksheet-{code}"));
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        tap(&mut harness, said.file);
        tap(&mut harness, said.template.print_it);
        tap(&mut harness, &format!("{}…", said.template.template_item));
        for name in [
            said.template.title,
            said.template.shape,
            said.template.contour,
            said.rectangle,
            said.template.paper,
            said.template.print,
            said.template.in_color,
            said.template.black_white,
            said.cancel,
            said.template.save_pdf,
            said.template.print_now,
            said.template.actual_size,
        ] {
            assert!(harness.query_all_by_label(name).count() >= 1, "{code}: {name}");
        }
        harness.get_by_label(&format!("{}: 2 mm", said.margin));
        keep(&mut harness, &format!("template-{code}"));
    }
    Language::English.speak();
    std::fs::remove_dir_all(folder).unwrap();
}
