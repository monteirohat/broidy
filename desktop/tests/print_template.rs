//! Print Template, drawn with no window as the app's other screens are
//! (see `screens.rs`): that it's in the File menu and nowhere else, that
//! its window shows the sheet and remembers what's chosen in it, and
//! that the sheet is saved where it's asked. With `BROIDY_SCREENS`
//! naming a folder, what it looks like, as pictures.
//!
//! (No test presses Save PDF… without first handing the app the place
//! to save in: the system's own dialog is never opened. Nor is anything
//! printed: what Print… hands the sheet to is the test's own.)

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::settings::Settings;
use broidy_desktop::unit::Unit;
use broidy_engine::geom::{Path as Outline, Rect, pt};
use broidy_engine::io::template::{NoSheet, Shape, Side};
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

#[test]
fn print_template_is_in_the_file_menu_alone_and_waits_with_nothing_sewn() {
    let folder = folder("menu");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    // Under Send to Machine, the last of the File menu; and, with
    // nothing sewn, waiting.
    tap(&mut harness, "File");
    let (send, print) = (
        harness.get_by_label_contains("Send to Machine…").rect(),
        harness.get_by_label("Print Template…").rect(),
    );
    assert!(send.bottom() <= print.top(), "{send:?} {print:?}");
    assert!(harness.get_by_label("Print Template…").accesskit_node().is_disabled());
    keep(&mut harness, "template-menu-waiting");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).can_print_template());
    asked(&mut harness);
    assert!(app(&mut harness).print_template().is_none());

    // The top bar has no button for it: its right end is as it was,
    // Clean view and the panels' button.
    assert!(harness.query_by_label("Print Template").is_none());
    harness.get_by_label("Clean view");

    // With something sewn it's there to press, and shows the window.
    open(&mut harness, &folder, &flower());
    assert!(app(&mut harness).can_print_template());
    tap(&mut harness, "File");
    assert!(!harness.get_by_label("Print Template…").accesskit_node().is_disabled());
    keep(&mut harness, "template-menu");
    tap(&mut harness, "Print Template…");
    assert!(app(&mut harness).print_template().is_some());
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

    // Not on the start screen: there's no design showing.
    tap(&mut harness, "Designs");
    assert!(!app(&mut harness).can_print_template());
    asked(&mut harness);
    assert!(app(&mut harness).print_template().is_none());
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
                color: false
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
    assert_eq!(window.sheet().unwrap().clone(), Err(NoSheet::TooBig));
    harness.get_by_label("The design at its own size doesn't fit this paper.");
    assert!(harness.get_by_label("Save PDF…").accesskit_node().is_disabled());
    assert!(harness.get_by_label("Print…").accesskit_node().is_disabled());
    keep(&mut harness, "template-too-big");
    app(&mut harness).template_file = |_, _| panic!("there's nothing to save");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).print_template().is_some());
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

/// The window as it's seen in each language the app speaks, for someone
/// to look the pictures over, with the File menu that has its item. The
/// language is the whole program's, so this is run alone:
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
        tap(&mut harness, said.file);
        keep(&mut harness, &format!("template-{code}-menu"));
        tap(&mut harness, &format!("{}…", said.template.title));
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
