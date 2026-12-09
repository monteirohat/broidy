//! The app's screens, drawn with no window: that each is there, does
//! what's asked of it, and (with `BROIDY_SCREENS` naming a folder) what
//! each looks like, as a picture to look at.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::settings::Settings;
use broidy_desktop::unit::Unit;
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
    assert_eq!(app(&mut harness).document().title(), "Untitled");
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
        assert_eq!(app.document().title(), "Rose");
        assert!(app.document().stats.stitches > 500);
        assert_eq!(app.document().colors().len(), 3);
        assert_eq!(app.settings.recent, [folder.join("Rose.pes")]);
        assert_eq!(app.notice(), None);
        keep(&mut harness, name);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_foot_has_the_zoom_on_the_left_and_the_design_in_the_middle() {
    let folder = folder("foot");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    harness.run_steps(4);
    let across = 1180.0;
    // Zoom out, the percentage with the arrow for its sizes joined to
    // it, zoom in, fit: from the left edge.
    let zoom: Vec<f32> = ["Zoom out", "Zoom sizes", "Zoom in", "Fit the hoop"]
        .iter()
        .map(|name| harness.get_by_label(name).rect().center().x)
        .collect();
    assert!(zoom.windows(2).all(|two| two[0] < two[1]), "{zoom:?}");
    assert!(zoom[0] < 40.0 && zoom[3] < 180.0, "{zoom:?}");
    let percent = format!("{}%", app(&mut harness).zoom_percent());
    let (field, sizes) = (
        typed_in(&harness, &percent).rect(),
        harness.get_by_label("Zoom sizes").rect(),
    );
    assert!(
        field.left() > zoom[0] && (field.right() - sizes.left()).abs() < 1.0,
        "{field:?} {sizes:?}"
    );
    // The name starts what's said, and the time to sew ends it: the two
    // as far from the middle as each other. (Its name is on its tab too:
    // the foot's is the lower of the two.)
    let name = (harness.query_all_by_label("Rose").map(|said| said.rect()))
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the foot names the design");
    let stitches = harness.get_by_label("1,128 stitches").rect();
    // After the stitches, in brackets, about how long they take to sew: 1,128
    // at 600 a minute, with two changes of thread and the cuts between.
    let seconds = app(&mut harness)
        .document()
        .seconds()
        .expect("there's something to sew");
    assert!((173.0..600.0).contains(&seconds), "{seconds}");
    let time = harness
        .get_by_label(&format!("(~{} min)", (seconds / 60.0).round()))
        .rect();
    assert!(
        stitches.right() < time.left() && time.left() - stitches.right() < 8.0,
        "{stitches:?} {time:?}"
    );
    let middle = (name.left() + time.right()) / 2.0;
    assert!((middle - across / 2.0).abs() < 2.0, "{middle}");
    // Between them the hoop's size, and the unit it's in as a box of its own.
    let (sides, unit) = (
        harness.get_by_label("100 × 100").rect(),
        harness.get_by_label("mm").rect(),
    );
    assert!(name.right() < sides.left() && sides.right() < unit.left() && unit.right() < stitches.left());
    assert!(unit.left() - sides.right() < 8.0, "{sides:?} {unit:?}");
    // The threads aren't told there.
    assert_eq!(harness.query_all_by_label_contains("threads").count(), 0);
    keep(&mut harness, "foot");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_zoom_is_typed_in_its_field_or_chosen_from_its_sizes() {
    let folder = folder("zoom");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    harness.run_steps(4);
    let fitted = app(&mut harness).zoom_percent();
    let field = |harness: &mut Harness<'_, App>| {
        let percent = format!("{}%", app(harness).zoom_percent());
        typed_in(harness, &percent).rect().center()
    };
    let click = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(2);
        harness.drag_at(at);
        harness.run_steps(2);
        harness.drop_at(at);
        harness.run_steps(3);
    };

    // Typed, and Enter: what was there is typed over, with or without the sign.
    let at = field(&mut harness);
    click(&mut harness, at);
    typed_in(&harness, &format!("{fitted}%")).type_text("300");
    harness.run_steps(2);
    keep(&mut harness, "zoom-typed");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).zoom_percent(), 300);
    typed_in(&harness, "300%");

    // Escape leaves it as it was, and so does what isn't a number.
    for (typed, key) in [("50", egui::Key::Escape), ("big", egui::Key::Enter)] {
        let at = field(&mut harness);
        click(&mut harness, at);
        typed_in(&harness, "300%").type_text(typed);
        harness.run_steps(2);
        harness.key_press(key);
        harness.run_steps(3);
        assert_eq!(app(&mut harness).zoom_percent(), 300, "{typed}");
        typed_in(&harness, "300%");
    }

    // Past what the zoom goes to, it goes as far as it does.
    let at = field(&mut harness);
    click(&mut harness, at);
    typed_in(&harness, "300%").type_text("5");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).zoom_percent(), 20);

    // The arrow opens the sizes, largest first, with fitting the hoop under them.
    harness.get_by_label("Zoom sizes").click();
    harness.run_steps(4);
    keep(&mut harness, "zoom-sizes");
    let down: Vec<f32> = ["800%", "600%", "400%", "300%", "200%", "150%", "100%", "50%", "25%"]
        .iter()
        .map(|size| harness.get_by_label(size).rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    harness.get_by_label("150%").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).zoom_percent(), 150);
    assert_eq!(harness.query_all_by_label("800%").count(), 0);

    harness.get_by_label("Zoom sizes").click();
    harness.run_steps(4);
    let fit = (harness.query_all_by_label_contains("Fit the hoop"))
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap();
    assert!(fit.rect().top() > down[8] - 300.0);
    fit.click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).zoom_percent(), fitted);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_unit_sizes_are_shown_in_is_chosen_by_the_size() {
    let folder = folder("unit");
    let mut harness = harness(egui::Theme::Dark, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    harness.run_steps(4);
    assert_eq!(app(&mut harness).settings.unit, Unit::Millimeters);

    // The box opens the units by name, in their order, the one in use marked.
    harness.get_by_label("mm").click();
    harness.run_steps(4);
    keep(&mut harness, "units");
    let named = [
        "Millimeters (mm)",
        "Centimeters (cm)",
        "Inches (in)",
        "Points (pt)",
        "Pixels (px)",
    ];
    let down: Vec<f32> = (named.iter())
        .map(|unit| harness.get_by_label(unit).rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");

    // The one in use chosen again changes nothing.
    harness.get_by_label("Millimeters (mm)").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).settings.unit, Unit::Millimeters);
    harness.get_by_label("100 × 100");

    // Another chosen, the size is said in it, there and for every tab.
    let mut shown = "mm";
    for (unit, name, sides, symbol) in [
        (Unit::Inches, "Inches (in)", "3.94 × 3.94", "in"),
        (Unit::Pixels, "Pixels (px)", "378 × 378", "px"),
        (Unit::Centimeters, "Centimeters (cm)", "10 × 10", "cm"),
        (Unit::Points, "Points (pt)", "283.5 × 283.5", "pt"),
    ] {
        harness.get_by_label(shown).click();
        harness.run_steps(4);
        harness.get_by_label(name).click();
        harness.run_steps(4);
        assert_eq!(app(&mut harness).settings.unit, unit);
        harness.get_by_label(sides);
        harness.get_by_label(symbol);
        assert_eq!(harness.query_all_by_label("Millimeters (mm)").count(), 0);
        shown = symbol;
        // (The rulers count in it too: seen in the pictures kept.)
        keep(&mut harness, &format!("rulers-{symbol}"));
    }
    app(&mut harness).show_tab(0);
    harness.run_steps(3);
    harness.get_by_label("283.5 × 283.5");
    keep(&mut harness, "foot-points");

    // And the gallery tells each file's size in it.
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    keep(&mut harness, "gallery-points");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The field that has this in it. (A field and the words in it are both
/// told to have them: the field is the first.)
fn typed_in<'a>(harness: &'a Harness<'_, App>, value: &'a str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_value(value).next()).expect("there's a field with that in it")
}

/// The tab with this name on it.
fn tab(harness: &Harness<'_, App>, name: &str) -> egui::Rect {
    (harness.query_all_by_label(name).map(|said| said.rect()))
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("there's a tab of that name")
}

#[test]
fn new_opens_a_tab_and_so_does_each_file_opened() {
    let folder = folder("tabs");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    // The mark isn't in the bar: New is the first thing in it.
    assert!(harness.get_by_label("New").rect().left() < 24.0);

    harness.get_by_label("New").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Untitled 2"]);
    assert_eq!(app(&mut harness).current_tab(), 1);

    app(&mut harness).open(&folder.join("Rose.pes"));
    app(&mut harness).open(&folder.join("Violet.jef"));
    harness.run_steps(3);
    assert_eq!(
        app(&mut harness).tab_names(),
        ["Untitled", "Untitled 2", "Rose", "Violet"]
    );
    assert_eq!(app(&mut harness).document().title(), "Violet");
    // A file that's open already is shown, not opened a second time.
    app(&mut harness).open(&folder.join("Rose.pes"));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names().len(), 4);
    assert_eq!(app(&mut harness).document().title(), "Rose");
    keep(&mut harness, "tabs");

    // The tabs are in a row over the work area, in the order opened.
    let across: Vec<egui::Rect> = (["Untitled", "Untitled 2", "Rose", "Violet"].iter())
        .map(|name| tab(&harness, name))
        .collect();
    assert!(
        across.windows(2).all(|two| two[0].right() <= two[1].left() + 0.5),
        "{across:?}"
    );
    assert!(
        across
            .iter()
            .all(|tab| tab.top() == across[0].top() && tab.bottom() < 120.0),
        "{across:?}"
    );

    // A tab clicked is the one shown, with its own design in the foot.
    harness.get_by_label("Violet").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).current_tab(), 3);
    assert_eq!(harness.query_all_by_label("Violet").count(), 2);
    assert_eq!(harness.query_all_by_label("Rose").count(), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_tab_is_closed_by_its_cross_and_the_last_leaves_a_new_design() {
    let folder = folder("closed");
    let mut harness = harness(egui::Theme::Dark, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    app(&mut harness).open(&folder.join("Violet.jef"));
    app(&mut harness).show_tab(1);
    harness.run_steps(3);
    keep(&mut harness, "tabs-dark");
    // One before the tab showing: the same design goes on showing.
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Rose", "Violet"]);
    assert_eq!(app(&mut harness).document().title(), "Rose");
    // The one showing: the one after takes its place.
    harness.get_by_label("Close Rose").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Violet"]);
    assert_eq!(app(&mut harness).document().title(), "Violet");
    // The last: a new design is left, as when Broidy opens.
    harness.get_by_label("Close Violet").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    assert_eq!(app(&mut harness).document().stats.stitches, 0);
    // With nothing to sew there's no time to tell.
    harness.get_by_label("0 stitches");
    assert_eq!(app(&mut harness).document().seconds(), None);
    assert_eq!(harness.query_all_by_label_contains(" s)").count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_new_design_takes_its_files_name_when_its_saved() {
    let folder = folder("named");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    app(&mut harness).save(&folder.join("Daisy.svg"));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Daisy"]);
    // And it's that file's tab from then on.
    app(&mut harness).show_tab(0);
    app(&mut harness).open(&folder.join("Daisy.svg"));
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    assert_eq!(app(&mut harness).current_tab(), 1);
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
    assert_eq!(app(&mut harness).document().title(), "Peony");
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
    assert_eq!(app(&mut harness).document().title(), "Untitled");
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
    assert_eq!(app(&mut harness).document().title(), "Rose");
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
    assert_eq!(app(&mut harness).document().file, None);
    let file = folder.join("Marigold.svg");
    app(&mut harness).save(&file);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().file.as_deref(), Some(file.as_path()));
    assert_eq!(app(&mut harness).settings.recent[0], file);
    assert!(io::is_design_svg(&std::fs::read(&file).unwrap()));
    std::fs::remove_dir_all(folder).unwrap();
}
