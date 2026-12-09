//! The app's screens, drawn with no window: that each is there, does
//! what's asked of it, and (with `BROIDY_SCREENS` naming a folder) what
//! each looks like, as a picture to look at.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::settings::Settings;
use broidy_engine::formats::{self, Format};
use broidy_engine::geom::{Path as Outline, Rect, pt};
use broidy_engine::model::{Color, Design, FillStitch, Object, RunStitch, SatinStitch, Stitch};
use broidy_engine::{io, plan};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use std::path::{Path, PathBuf};

/// A flower of sorts: a filled middle, satin petals, a running stem.
fn flower(name: &str, petals: Color) -> Design {
    let mut design = Design::new(name);
    for i in 0..6 {
        let turn = f64::from(i) * std::f64::consts::TAU / 6.0;
        let (from, to) = (pt(9.0, 0.0).rotated(turn), pt(24.0, 0.0).rotated(turn));
        design.add(Object::new(
            Outline::line(from + pt(0.0, -8.0), to + pt(0.0, -8.0)),
            Stitch::Satin(SatinStitch::of_width(5.0)),
            petals,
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

/// A folder of embroidery files to browse, and one that isn't.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-screens-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Patches")).unwrap();
    let threads = [
        ("Rose", Color::rgb(0xC8, 0x10, 0x2E), "pes"),
        ("Violet", Color::rgb(0x7A, 0x3E, 0x9D), "jef"),
        ("Bluebell", Color::rgb(0x2B, 0x6C, 0xC4), "svg"),
        ("Marigold", Color::rgb(0xF2, 0x8C, 0x28), "dst"),
        ("Peony", Color::rgb(0xE8, 0x6A, 0x9A), "vp3"),
    ];
    for (name, thread, extension) in threads {
        let design = flower(name, thread);
        let file = folder.join(format!("{name}.{extension}"));
        match Format::from_extension(extension) {
            Some(format) => std::fs::write(file, formats::write(&plan::plan(&design), format, design.settings.lock)),
            None => std::fs::write(file, io::design_to_svg(&design)),
        }
        .unwrap();
    }
    std::fs::write(folder.join("Torn.pes"), "#PES0001 and nothing more").unwrap();
    std::fs::write(folder.join("notes.txt"), "not embroidery").unwrap();
    folder
}

fn harness<'a>(theme: egui::Theme, menu_bar: MenuBar) -> Harness<'a, App> {
    Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .wgpu()
        .build_eframe(move |created| App::new(&created.egui_ctx, Settings::default(), menu_bar))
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

/// Draws until the gallery's pictures have all come in.
fn settle(harness: &mut Harness<'_, App>) {
    for _ in 0..40 {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn app<'a>(harness: &'a mut Harness<'_, App>) -> &'a mut App {
    harness.state_mut()
}

#[test]
fn it_opens_in_the_work_area_on_a_new_design() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery());
    assert_eq!(app(&mut harness).document.title(), "Untitled");
    // The File menu, and its commands as buttons.
    harness.get_by_label("File");
    for name in ["New", "Open", "Gallery", "Save", "Zoom in", "Zoom out", "Fit the hoop"] {
        harness.get_by_label(name);
    }
    keep(&mut harness, "work-area-new");
}

#[test]
fn a_design_opened_is_shown_on_the_cloth() {
    let folder = folder("opened");
    for (theme, name) in [(egui::Theme::Light, "work-area"), (egui::Theme::Dark, "work-area-dark")] {
        let mut harness = harness(theme, MenuBar::Systems);
        harness.run_steps(2);
        app(&mut harness).open(&folder.join("Rose.pes"));
        harness.run_steps(3);
        let app = app(&mut harness);
        assert_eq!(app.document.title(), "Rose");
        assert!(app.document.stats.stitches > 500);
        assert_eq!(app.document.colors().len(), 3);
        assert_eq!(app.settings.recent, [folder.join("Rose.pes")]);
        assert_eq!(app.notice(), None);
        keep(&mut harness, name);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_file_menu_lists_its_commands_and_the_files_opened_lately() {
    let folder = folder("menu");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Violet.jef"));
    harness.run_steps(2);
    harness.get_by_label("File").click();
    harness.run_steps(4);
    keep(&mut harness, "file-menu");
    // (An item's name is said with its keys after it.)
    for name in ["Open…", "Open Recent", "Save as…"] {
        assert_eq!(harness.query_all_by_label_contains(name).count(), 1, "{name}");
    }
    // Three more are in the bar as well.
    for name in ["New", "Gallery", "Save"] {
        assert!(harness.query_all_by_label_contains(name).count() >= 2, "{name}");
    }
    harness.get_by_label("Open Recent").click();
    harness.run_steps(4);
    harness.get_by_label("Violet.jef");
    keep(&mut harness, "file-menu-recent");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_gallery_shows_a_folders_embroidery_and_opens_the_one_chosen() {
    let folder = folder("gallery");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    {
        let gallery = app(&mut harness).gallery_mut().expect("the gallery is showing");
        assert_eq!(gallery.folder(), folder);
        // Five designs and a torn file: not the note, not the folder.
        assert_eq!(gallery.count(), 6);
    }
    for name in [
        "Bluebell.svg",
        "Marigold.dst",
        "Peony.vp3",
        "Rose.pes",
        "Torn.pes",
        "Violet.jef",
        "Patches",
    ] {
        harness.get_by_label(name);
    }
    assert_eq!(harness.query_all_by_label("notes.txt").count(), 0);
    keep(&mut harness, "gallery");

    harness.get_by_label("Peony.vp3").click();
    settle(&mut harness);
    assert_eq!(
        app(&mut harness).gallery_mut().unwrap().chosen(),
        Some(folder.join("Peony.vp3").as_path())
    );
    keep(&mut harness, "gallery-chosen");

    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery());
    assert_eq!(app(&mut harness).document.title(), "Peony");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_gallery_is_left_with_escape_and_an_empty_folder_says_so() {
    let folder = folder("empty");
    let mut harness = harness(egui::Theme::Dark, MenuBar::Systems);
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.join("Patches"));
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    assert_eq!(app(&mut harness).gallery_mut().unwrap().count(), 0);
    keep(&mut harness, "gallery-empty-dark");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery());
    assert_eq!(app(&mut harness).document.title(), "Untitled");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_that_cant_be_read_is_said_and_the_design_is_left() {
    let folder = folder("torn");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    app(&mut harness).open(&folder.join("Torn.pes"));
    harness.run_steps(3);
    let (title, _) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "Couldn't open “Torn.pes”");
    assert_eq!(app(&mut harness).document.title(), "Rose");
    keep(&mut harness, "notice");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).notice(), None);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_the_gallery_couldnt_open_is_answered_before_the_gallery_hears_a_key() {
    let folder = folder("answered");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    harness.get_by_label("Torn.pes").click();
    harness.run_steps(3);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    // It couldn't be opened: said, with the gallery still there behind.
    assert!(app(&mut harness).notice().is_some());
    assert!(app(&mut harness).in_gallery());
    keep(&mut harness, "gallery-notice");
    // Enter answers it, and doesn't open the file again.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).notice(), None);
    assert!(app(&mut harness).in_gallery());
    // And Escape, with nothing to answer, leaves the gallery.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_design_is_saved_to_its_file_and_listed_as_opened_lately() {
    let folder = folder("saved");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Marigold.dst"));
    // A machine file has no file to save to until it's saved as a design.
    assert_eq!(app(&mut harness).document.file, None);
    let file = folder.join("Marigold.svg");
    app(&mut harness).save(&file);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document.file.as_deref(), Some(file.as_path()));
    assert_eq!(app(&mut harness).settings.recent[0], file);
    assert!(io::is_design_svg(&std::fs::read(&file).unwrap()));
    std::fs::remove_dir_all(folder).unwrap();
}
