//! The app's screens, drawn with no window: that each is there, does
//! what's asked of it, and (with `BROIDY_SCREENS` naming a folder) what
//! each looks like, as a picture to look at.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::canvas::ClothView;
use broidy_desktop::settings::Settings;
use broidy_desktop::shapes::{self, Source};
use broidy_desktop::threads::Thread;
use broidy_desktop::tools::{self, Asked, Tool, ToolSettings};
use broidy_desktop::unit::Unit;
use broidy_engine::formats::{self, Format};
use broidy_engine::geom::{Path as Outline, Rect, Segment, pt};
use broidy_engine::model::{
    Carry, Color, Design, FillStitch, Object, ObjectId, RunStitch, SatinColumn, SatinStitch, SatinStyle, Stitch,
};
use broidy_engine::weave::Weave;
use broidy_engine::{io, plan};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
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
    harness_stepping(theme, menu_bar, 0.25)
}

/// A harness whose every step is so many seconds long.
fn harness_stepping<'a>(theme: egui::Theme, menu_bar: MenuBar, step: f32) -> Harness<'a, App> {
    Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(step)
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
    // it, zoom in, fit: from the foot's left edge, which is the tools' right.
    let zoom: Vec<f32> = ["Zoom out", "Zoom sizes", "Zoom in", "Fit the hoop"]
        .iter()
        .map(|name| harness.get_by_label(name).rect().center().x)
        .collect();
    assert!(zoom.windows(2).all(|two| two[0] < two[1]), "{zoom:?}");
    assert!(
        zoom[0] < tools::WIDE + 40.0 && zoom[3] < tools::WIDE + 180.0,
        "{zoom:?}"
    );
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
    assert!((middle - (tools::WIDE + across) / 2.0).abs() < 2.0, "{middle}");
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

#[test]
fn the_tools_are_in_a_bar_down_the_left_one_of_them_in_hand() {
    let folder = folder("tools");
    for (theme, name) in [(egui::Theme::Light, "tools"), (egui::Theme::Dark, "tools-dark")] {
        let mut harness = harness(theme, MenuBar::Systems);
        harness.run_steps(2);
        app(&mut harness).open(&folder.join("Rose.pes"));
        harness.run_steps(3);
        // One under another, from under the bar, with the thread after them.
        let shown = [
            "Select",
            "Running stitch",
            "Satin stitch",
            "Fill stitch",
            "Pen",
            "Eraser",
            "Shapes",
            "Type",
            "Thread color",
        ];
        let down: Vec<egui::Rect> = shown.iter().map(|tool| harness.get_by_label(tool).rect()).collect();
        assert!(down.windows(2).all(|two| two[0].bottom() <= two[1].top()), "{down:?}");
        assert!(
            down.iter()
                .all(|tool| (tool.center().x - tools::WIDE / 2.0).abs() < 0.5),
            "{down:?}"
        );
        assert!(down[0].top() > harness.get_by_label("New").rect().bottom());
        // The tabs, the rulers and the foot are beside it.
        assert!(tab(&harness, "Rose").left() >= tools::WIDE);
        assert!(harness.get_by_label("Zoom out").rect().left() >= tools::WIDE);
        assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);

        // One clicked is the one in hand.
        harness.get_by_label("Pen").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).tools.in_hand(), Tool::Pen);
        keep(&mut harness, name);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_arrows_over_the_tools_show_them_all_in_two_columns_and_back() {
    let folder = folder("columns");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).open(&folder.join("Rose.pes"));
    harness.run_steps(3);
    // The arrows are over Select, in the middle of the bar.
    let arrows = harness.get_by_label("Show the tools in two columns").rect();
    assert!(arrows.bottom() <= harness.get_by_label("Select").rect().top());
    assert!((arrows.center().x - tools::WIDE / 2.0).abs() < 0.5);
    assert!(harness.query_by_label("Border").is_none());
    let beside = harness.get_by_label("Zoom out").rect().left();
    harness.get_by_label("Show the tools in two columns").click();
    harness.run_steps(3);
    assert!(app(&mut harness).tools.in_two_columns());
    // Every tool is in the bar, two to a row, none behind another:
    // the last on its own, under the left of the two.
    let every = [
        ["Select", "Hand"],
        ["Running stitch", "Line"],
        ["Border", "Satin stitch"],
        ["Satin Column", "Fill stitch"],
        ["Blob Brush", "Pen"],
        ["Curvature", "Eraser"],
        ["Scissors", "Shapes"],
    ];
    let rows: Vec<[egui::Rect; 2]> = (every.iter())
        .map(|row| row.map(|tool| harness.get_by_label(tool).rect()))
        .collect();
    for row in &rows {
        assert_eq!(row[0].top(), row[1].top());
        assert_eq!(row[0].left(), rows[0][0].left());
        assert_eq!(row[1].left(), rows[0][1].left());
        assert!(row[0].right() < row[1].left() && row[1].right() < tools::WIDE_IN_TWO);
    }
    assert!(rows.windows(2).all(|two| two[0][0].bottom() <= two[1][0].top()));
    let middle = (rows[0][0].left() + rows[0][1].right()) / 2.0;
    assert!((middle - tools::WIDE_IN_TWO / 2.0).abs() < 0.5, "{middle}");
    // The work area gives the bar its room.
    assert!(tab(&harness, "Rose").left() >= tools::WIDE_IN_TWO);
    let wider = tools::WIDE_IN_TWO - tools::WIDE;
    assert_eq!(harness.get_by_label("Zoom out").rect().left(), beside + wider);
    let last = harness.get_by_label("Type").rect();
    assert!(last.top() >= rows[6][0].bottom());
    assert_eq!(last.left(), rows[0][0].left());
    assert!(harness.get_by_label("Thread color").rect().top() >= last.bottom());
    keep(&mut harness, "tools-two-columns");
    // One clicked is in hand; with the other button, it has none to offer.
    harness.get_by_label("Border").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Border);
    harness.get_by_label("Running stitch").click_secondary();
    harness.run_steps(4);
    assert_eq!(harness.query_all_by_label("Line").count(), 1);

    // The arrows point back: one column, the tool taken showing in its
    // place and the others behind it.
    assert!(harness.query_by_label("Show the tools in two columns").is_none());
    harness.get_by_label("Show the tools in one column").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).tools.in_two_columns());
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Border);
    harness.get_by_label("Border");
    for hidden in [
        "Running stitch",
        "Line",
        "Satin Column",
        "Blob Brush",
        "Curvature",
        "Scissors",
    ] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }
    assert_eq!(harness.get_by_label("Zoom out").rect().left(), beside);
    harness.get_by_label("Show the tools in two columns");
    keep(&mut harness, "tools-one-column");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_tool_with_others_behind_it_offers_them_to_take_its_place() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    // With the other button, the tools that share the place are beside it.
    let place = harness.get_by_label("Running stitch").rect();
    harness.get_by_label("Running stitch").click_secondary();
    harness.run_steps(4);
    keep(&mut harness, "tools-behind");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let offered: Vec<egui::Rect> = (["Line", "Border"].iter())
        .map(|tool| harness.get_by_label(tool).rect())
        .collect();
    assert!(offered.iter().all(|tool| tool.left() > place.right()), "{offered:?}");
    assert!(offered[0].bottom() <= offered[1].top(), "{offered:?}");
    assert_eq!(harness.query_all_by_label("Running stitch").count(), 2);

    // One taken is in hand, and is what the place shows from then on.
    harness.get_by_label("Border").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Border);
    assert_eq!(app(&mut harness).tools.shown()[2], Tool::Border);
    assert_eq!(harness.get_by_label("Border").rect(), place);
    assert_eq!(harness.query_all_by_label("Line").count(), 0);
    assert_eq!(harness.query_all_by_label("Running stitch").count(), 0);

    // Another tool in hand, and the border still has its place.
    harness.get_by_label("Select").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    harness.get_by_label("Border");

    // Held, they're offered too; and a press elsewhere puts them away.
    let at = place.center();
    harness.hover_at(at);
    harness.run_steps(2);
    harness.drag_at(at);
    harness.run_steps(2);
    std::thread::sleep(std::time::Duration::from_millis(500));
    harness.run_steps(3);
    harness.get_by_label("Line");
    harness.drop_at(at);
    harness.run_steps(3);
    harness.get_by_label("Line");
    harness.get_by_label("Zoom out").click();
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Line").count(), 0);

    // A tool alone in its place offers nothing.
    harness.get_by_label("Select").click_secondary();
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Line").count(), 0);

    // In the gallery there are no tools.
    let folder = folder("no-tools");
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(4);
    assert_eq!(harness.query_all_by_label("Select").count(), 0);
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

/// Presses on the cloth at the first of some places (mm from the hoop's
/// middle), goes through the rest, and lets go at the last.
fn stroke(harness: &mut Harness<'_, App>, places: &[(f64, f64)]) {
    let points: Vec<egui::Pos2> = places.iter().map(|(x, y)| app(harness).on_screen(pt(*x, *y))).collect();
    press(harness, points[0]);
    for point in &points[1..] {
        harness.hover_at(*point);
        harness.run_steps(1);
    }
    harness.drop_at(points[points.len() - 1]);
    harness.run_steps(2);
}

/// Presses at a point of the screen, and holds.
fn press(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
}

/// Clicks on the cloth at a place, mm from the hoop's middle.
fn click_at(harness: &mut Harness<'_, App>, x: f64, y: f64) {
    stroke(harness, &[(x, y)]);
}

/// From one point of the screen to another, held down.
fn pull(harness: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2) {
    press(harness, from);
    for share in [0.5, 1.0] {
        harness.hover_at(from + (to - from) * share);
        harness.run_steps(1);
    }
    harness.drop_at(to);
    harness.run_steps(2);
}

/// A harness in the work area, with a tool in hand.
fn at_work<'a>(tool: Tool) -> Harness<'a, App> {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    app(&mut harness).tools.take(tool);
    harness.run_steps(1);
    harness
}

fn objects(harness: &mut Harness<'_, App>) -> Vec<Object> {
    app(harness).document().design.objects.clone()
}

fn picked(harness: &mut Harness<'_, App>) -> Vec<ObjectId> {
    app(harness).document().selection().to_vec()
}

/// A ready shape in the middle of the hoop, picked, with Select in hand.
fn shape(harness: &mut Harness<'_, App>, id: &str) -> ObjectId {
    let shape = shapes::item(id, &Settings::default()).unwrap();
    app(harness).give(Asked::Shape(shape));
    harness.run_steps(2);
    picked(harness)[0]
}

/// A wavy line across the cloth, `down` mm below its middle.
fn wave(down: f64) -> Vec<(f64, f64)> {
    (0..=30)
        .map(|i| {
            let along = f64::from(i) / 30.0;
            (-30.0 + 60.0 * along, down + 5.0 * (along * 9.0).sin())
        })
        .collect()
}

const UNDO: egui::Modifiers = egui::Modifiers::COMMAND;

#[test]
fn drawing_by_hand_sews_what_the_tool_in_hand_draws() {
    let mut harness = at_work(Tool::Run);
    stroke(&mut harness, &wave(-34.0));
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(app(&mut harness).document().stats.stitches > 10);
    // (What's drawn isn't picked.)
    assert!(picked(&mut harness).is_empty());

    app(&mut harness).tools.take(Tool::Line);
    stroke(&mut harness, &[(-30.0, -20.0), (0.0, -12.0), (30.0, -20.0)]);
    app(&mut harness).tools.take(Tool::Satin);
    stroke(&mut harness, &wave(-4.0));
    app(&mut harness).tools.take(Tool::Fill);
    let round: Vec<(f64, f64)> = (0..=24)
        .map(|i| {
            let turn = f64::from(i) / 24.0 * std::f64::consts::TAU;
            (14.0 * turn.cos(), 28.0 + 12.0 * turn.sin())
        })
        .collect();
    // (While it's drawn, it's shown sewn already.)
    let points: Vec<egui::Pos2> = (round.iter())
        .map(|(x, y)| app(&mut harness).on_screen(pt(*x, *y)))
        .collect();
    press(&mut harness, points[0]);
    for point in &points[1..20] {
        harness.hover_at(*point);
        harness.run_steps(1);
    }
    keep(&mut harness, "drawing");
    assert_eq!(objects(&mut harness).len(), 3);
    for point in &points[20..] {
        harness.hover_at(*point);
        harness.run_steps(1);
    }
    harness.drop_at(points[24]);
    harness.run_steps(2);

    let drawn = objects(&mut harness);
    let names: Vec<&str> = drawn.iter().map(|object| object.name.as_str()).collect();
    assert_eq!(names, ["Run 1", "Run 2", "Satin 1", "Fill 1"]);
    assert!(matches!(drawn[0].stitch, Stitch::Run(_)));
    // A line is straight, from where it was pressed to where it was let go.
    let line = &drawn[1].path.subpaths[0];
    assert_eq!(line.segments.len(), 1);
    assert!(line.start.distance(pt(-30.0, -20.0)) < 0.2 && line.end().distance(pt(30.0, -20.0)) < 0.2);
    assert!(matches!(&drawn[2].stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails));
    assert!(matches!(drawn[3].stitch, Stitch::Fill(_)));
    assert!(drawn.iter().all(|object| object.thread == tools::FIRST_THREAD));
    // A click draws nothing.
    click_at(&mut harness, 40.0, 40.0);
    assert_eq!(objects(&mut harness).len(), 4);
    keep(&mut harness, "drawn");

    // Each stroke is a change to go back over, and to make again.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 3);
    harness.key_press_modifiers(UNDO | egui::Modifiers::SHIFT, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 4);
}

#[test]
fn select_picks_moves_and_deletes_what_its_pressed_on() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -20.0), (30.0, -20.0)]);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    let ids: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    app(&mut harness).tools.take(Tool::Select);

    // A click on its thread picks it, and on another picks that one in its place.
    click_at(&mut harness, 0.0, -20.0);
    assert_eq!(picked(&mut harness), [ids[0]]);
    click_at(&mut harness, 12.0, 10.4);
    assert_eq!(picked(&mut harness), [ids[1]]);
    // On nothing, nothing's picked.
    click_at(&mut harness, 0.0, 35.0);
    assert!(picked(&mut harness).is_empty());

    // Pressed on and dragged, it's picked and moved.
    stroke(&mut harness, &[(0.0, -20.0), (5.0, -15.0), (10.0, -10.0)]);
    assert_eq!(picked(&mut harness), [ids[0]]);
    let moved = objects(&mut harness)[0].path.subpaths[0].start;
    assert!(moved.distance(pt(-20.0, -10.0)) < 0.3, "{moved:?}");

    // A band round both picks both, in the order they're sewn.
    stroke(&mut harness, &[(-45.0, -30.0), (0.0, 0.0), (45.0, 25.0)]);
    assert_eq!(picked(&mut harness), ids);
    keep(&mut harness, "select");
    // And moves them as one.
    stroke(&mut harness, &[(0.0, 10.0), (0.0, 20.0)]);
    let starts: Vec<f64> = (objects(&mut harness).iter())
        .map(|object| object.path.subpaths[0].start.y)
        .collect();
    assert!(
        (starts[0] - 0.0).abs() < 0.3 && (starts[1] - 20.0).abs() < 0.3,
        "{starts:?}"
    );

    // Delete takes away what's picked; going back brings it again.
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    // Escape leaves nothing picked.
    click_at(&mut harness, 0.0, 20.0);
    assert_eq!(picked(&mut harness).len(), 1);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
}

#[test]
fn the_frame_round_whats_picked_resizes_stretches_and_turns_it() {
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "rectangle");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let size = |harness: &mut Harness<'_, App>| {
        let round = objects(harness)[0].path.tight_bounds();
        (round.width(), round.height())
    };
    let (wide, tall) = size(&mut harness);
    assert!((wide - 40.0).abs() < 0.01 && tall < wide, "{wide} {tall}");
    assert_eq!(picked(&mut harness), [id]);
    keep(&mut harness, "frame");

    // The frame is round what's sewn, with a little room.
    let frame = |harness: &mut Harness<'_, App>| {
        let round = app(harness).document().extent().unwrap();
        let (min, max) = (app(harness).on_screen(round.min), app(harness).on_screen(round.max));
        (egui::Rect::from_min_max(min, max).expand(6.0), round)
    };
    // Its bottom right corner taken out as far again: twice the size.
    let (shown, round) = frame(&mut harness);
    let to = app(&mut harness).on_screen(pt(round.max.x + round.width(), round.max.y + round.height()));
    pull(&mut harness, shown.right_bottom(), to + egui::vec2(6.0, 6.0));
    let (wider, taller) = size(&mut harness);
    assert!(
        (wider - 2.0 * wide).abs() < 0.3 && (taller - 2.0 * tall).abs() < 0.3,
        "{wider} {taller}"
    );
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!((size(&mut harness).0 - wide).abs() < 1e-6);

    // The middle of its right side taken 10 mm out: wider, and no taller.
    let (shown, round) = frame(&mut harness);
    let to = app(&mut harness).on_screen(pt(round.max.x + 10.0, 0.0));
    pull(&mut harness, shown.right_center(), to + egui::vec2(6.0, 0.0));
    let (wider, taller) = size(&mut harness);
    let stretched = wide * (round.width() + 10.0) / round.width();
    assert!(
        (wider - stretched).abs() < 0.3 && (taller - tall).abs() < 1e-6,
        "{wider} {taller}"
    );
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);

    // The knob above it taken round to its right: a quarter turn.
    let (shown, _) = frame(&mut harness);
    let knob = egui::pos2(shown.center().x, shown.top() - 24.0);
    let far = shown.center().y - knob.y;
    pull(&mut harness, knob, shown.center() + egui::vec2(far, 0.0));
    let (wider, taller) = size(&mut harness);
    assert!(
        (wider - tall).abs() < 0.3 && (taller - wide).abs() < 0.3,
        "{wider} {taller}"
    );
    assert_eq!(picked(&mut harness), [id]);
}

#[test]
fn the_border_tool_sews_round_what_its_clicked_on() {
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "circle");
    app(&mut harness).tools.take(Tool::Border);
    click_at(&mut harness, 0.0, 0.0);
    let there = objects(&mut harness);
    assert_eq!(there.len(), 2);
    assert!(matches!(there[1].stitch, Stitch::Border(_)));
    assert_eq!(there[1].thread, there[0].thread.dark_tone());
    assert_eq!(picked(&mut harness), [there[1].id]);
    assert!(there[1].id != id);
    // It goes round the outside of the fill's stitches: as far past its
    // outline as its rows are carried (0.2 mm, on the cloth a design
    // starts on), all round.
    let (fill, border) = (there[0].path.tight_bounds(), there[1].path.tight_bounds());
    assert!(
        (border.width() - fill.width() - 0.4).abs() < 0.01,
        "{fill:?} {border:?}"
    );
    assert!(
        (border.height() - fill.height() - 0.4).abs() < 0.01,
        "{fill:?} {border:?}"
    );
    assert!(border.center().distance(fill.center()) < 0.01);
    keep(&mut harness, "border");
    // Clicked again, the border it has is picked, and not sewn twice.
    click_at(&mut harness, 3.0, 4.0);
    assert_eq!(objects(&mut harness).len(), 2);
    // A click on nothing sews nothing.
    click_at(&mut harness, 40.0, 40.0);
    assert_eq!(objects(&mut harness).len(), 2);
}

#[test]
fn a_border_keeps_the_corners_of_what_it_goes_round() {
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "star");
    app(&mut harness).tools.take(Tool::Border);
    click_at(&mut harness, 0.0, 0.0);
    let there = objects(&mut harness);
    assert_eq!(there.len(), 2);
    // Ten corners to the star, and ten to the border round it.
    let corners = |object: &Object| object.path.flatten(0.01)[0].points.len();
    assert_eq!((corners(&there[0]), corners(&there[1])), (10, 10));
    keep(&mut harness, "border-star");
}

#[test]
fn a_satin_column_is_placed_side_to_side_and_finished() {
    let mut harness = at_work(Tool::SatinColumn);
    // The second pair is placed the other way round, and turned about.
    for (x, y) in [(-25.0, -3.0), (-25.0, 3.0), (0.0, 5.0), (0.0, -5.0), (25.0, -3.0)] {
        click_at(&mut harness, x, y);
    }
    assert!(objects(&mut harness).is_empty());
    click_at(&mut harness, 25.0, 3.0);
    harness.get_by_label("Finish");
    keep(&mut harness, "column");
    harness.get_by_label("Finish").click();
    harness.run_steps(2);
    let made = objects(&mut harness);
    assert_eq!(made.len(), 1);
    assert!(matches!(&made[0].stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Rails));
    // One side through the first of each pair, the other through the second, and a rung between.
    let sides = &made[0].path.subpaths;
    assert_eq!(sides.len(), 3);
    assert!(sides[0].start.distance(pt(-25.0, -3.0)) < 0.2 && sides[0].end().distance(pt(25.0, -3.0)) < 0.2);
    assert!(sides[1].start.distance(pt(-25.0, 3.0)) < 0.2 && sides[1].end().distance(pt(25.0, 3.0)) < 0.2);
    assert_eq!(picked(&mut harness), [made[0].id]);
    assert!(harness.query_by_label("Finish").is_none());
    assert!(app(&mut harness).document().stats.stitches > 100);

    // The last point placed is taken back; too few make nothing, and
    // another tool in hand ends the placing.
    for (x, y) in [(-25.0, 20.0), (-25.0, 26.0), (0.0, 20.0), (0.0, 26.0)] {
        click_at(&mut harness, x, y);
    }
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(2);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(harness.query_by_label("Finish").is_none());
}

#[test]
fn the_pen_places_points_for_a_line_or_a_shape() {
    let mut harness = at_work(Tool::Pen);
    click_at(&mut harness, -25.0, -20.0);
    click_at(&mut harness, 0.0, -30.0);
    // Dragged as it's placed, a point is smooth.
    stroke(&mut harness, &[(25.0, -20.0), (28.0, -17.0), (31.0, -14.0)]);
    keep(&mut harness, "pen");
    assert!(objects(&mut harness).is_empty());
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let made = objects(&mut harness);
    assert_eq!(made.len(), 1);
    assert!(matches!(made[0].stitch, Stitch::Run(_)));
    let line = &made[0].path.subpaths[0];
    assert!(!line.closed);
    assert!(matches!(line.segments[0], Segment::Line(_)) && matches!(line.segments[1], Segment::Cubic(..)));
    assert_eq!(picked(&mut harness), [made[0].id]);

    // Back on its first point, the line is closed: a fill.
    for (x, y) in [(-15.0, 5.0), (15.0, 5.0), (0.0, 30.0), (-15.0, 5.0)] {
        click_at(&mut harness, x, y);
    }
    let made = objects(&mut harness);
    assert_eq!(made.len(), 2);
    assert!(matches!(made[1].stitch, Stitch::Fill(_)));
    assert!((made[1].area().area() - 375.0).abs() < 5.0, "{}", made[1].area().area());

    // A point is taken back as it's placed; one alone makes nothing.
    click_at(&mut harness, 30.0, 30.0);
    click_at(&mut harness, 40.0, 40.0);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    // A click on its last point ends a line there.
    click_at(&mut harness, 30.0, -40.0);
    click_at(&mut harness, 40.0, -35.0);
    click_at(&mut harness, 40.0, -35.0);
    assert_eq!(objects(&mut harness).len(), 3);
}

#[test]
fn the_curvature_tool_draws_a_curve_through_its_points() {
    let mut harness = at_work(Tool::Curvature);
    for (x, y) in [(-20.0, -10.0), (0.0, -30.0), (20.0, -10.0), (0.0, 10.0)] {
        click_at(&mut harness, x, y);
    }
    keep(&mut harness, "curvature");
    // Back on its first point, it's closed: a fill, curved all round.
    click_at(&mut harness, -20.0, -10.0);
    let made = objects(&mut harness);
    assert_eq!(made.len(), 1);
    assert!(matches!(made[0].stitch, Stitch::Fill(_)));
    let round = &made[0].path.subpaths[0];
    assert!(round.closed && round.segments.iter().all(|s| matches!(s, Segment::Cubic(..))));
    // Rounder than the four points joined straight.
    assert!(made[0].area().area() > 850.0);

    // A point clicked on is a corner; dragged, it's moved.
    for (x, y) in [(-20.0, 25.0), (0.0, 35.0), (20.0, 25.0)] {
        click_at(&mut harness, x, y);
    }
    click_at(&mut harness, 0.0, 35.0);
    stroke(&mut harness, &[(20.0, 25.0), (22.0, 28.0), (25.0, 30.0)]);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let made = objects(&mut harness);
    assert_eq!(made.len(), 2);
    let line = &made[1].path.subpaths[0];
    assert!(matches!(made[1].stitch, Stitch::Run(_)) && !line.closed);
    assert!(line.segments.iter().all(|s| matches!(s, Segment::Line(_))));
    assert!(line.end().distance(pt(25.0, 30.0)) < 0.3);
}

#[test]
fn the_blob_brush_paints_a_fill_and_the_eraser_rubs_out() {
    let mut harness = at_work(Tool::BlobBrush);
    stroke(&mut harness, &[(-20.0, 0.0), (0.0, 0.0), (20.0, 0.0)]);
    let painted = objects(&mut harness);
    assert_eq!(painted.len(), 1);
    assert!(matches!(painted[0].stitch, Stitch::Fill(_)));
    assert_eq!(painted[0].name, "Fill 1");
    let round = painted[0].path.tight_bounds();
    assert!(
        (round.width() - 44.0).abs() < 1.0 && (round.height() - 4.0).abs() < 0.5,
        "{round:?}"
    );
    // Paint on it in the same thread is one shape with it.
    stroke(&mut harness, &[(0.0, -15.0), (0.0, 0.0), (0.0, 15.0)]);
    let painted = objects(&mut harness);
    assert_eq!(painted.len(), 1);
    assert!((painted[0].path.tight_bounds().height() - 34.0).abs() < 1.0);
    // In another thread, it's a shape of its own.
    app(&mut harness).give(Asked::Thread(Thread::of(Color::rgb(0xC8, 0x10, 0x2E))));
    stroke(&mut harness, &[(-20.0, 5.0), (20.0, 5.0)]);
    assert_eq!(objects(&mut harness).len(), 2);
    keep(&mut harness, "blob");

    // The eraser across an arm of the first leaves it in two.
    app(&mut harness).tools.take(Tool::Eraser);
    let whole = objects(&mut harness)[0].area().area();
    stroke(&mut harness, &[(-12.0, -8.0), (-12.0, 1.2)]);
    let left = objects(&mut harness);
    assert_eq!(left.len(), 3);
    let now: f64 = left.iter().take(2).map(|object| object.area().area()).sum();
    assert!(now < whole - 5.0 && now > whole - 20.0, "{whole} {now}");
    // Rubbed where there's nothing, nothing changes.
    stroke(&mut harness, &[(30.0, 30.0), (40.0, 40.0)]);
    assert_eq!(objects(&mut harness).len(), 3);
    keep(&mut harness, "erased");
}

#[test]
fn the_scissors_cut_a_line_in_two_where_theyre_clicked() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    app(&mut harness).tools.take(Tool::Scissors);
    harness.run_steps(1);
    // Aimed, it's shown where they'd cut.
    let aim = app(&mut harness).on_screen(pt(10.0, 0.6));
    harness.hover_at(aim);
    harness.run_steps(2);
    keep(&mut harness, "scissors");
    click_at(&mut harness, 10.0, 0.6);
    let pieces = objects(&mut harness);
    assert_eq!(pieces.len(), 2);
    let ends: Vec<_> = (pieces.iter())
        .map(|piece| (piece.path.subpaths[0].start.x, piece.path.subpaths[0].end().x))
        .collect();
    assert!(
        (ends[0].0 + 30.0).abs() < 0.3 && (ends[0].1 - 10.0).abs() < 0.3,
        "{ends:?}"
    );
    assert!(
        (ends[1].0 - 10.0).abs() < 0.3 && (ends[1].1 - 30.0).abs() < 0.3,
        "{ends:?}"
    );
    // The second is sewn straight after the first, and both are picked.
    assert_eq!(pieces[0].carry_after, Some(Carry::Jump));
    assert_eq!(picked(&mut harness), [pieces[0].id, pieces[1].id]);
    // Away from any line, they cut nothing.
    click_at(&mut harness, 0.0, 20.0);
    assert_eq!(objects(&mut harness).len(), 2);
}

#[test]
fn a_shape_chosen_from_the_bar_is_added_in_the_middle_of_the_hoop() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Shapes);
    // The usual ones, each once (none has been added yet), and the way
    // to the rest.
    for name in ["Circle", "Square", "Star", "Heart", "Plus"] {
        harness.get_by_label(name);
    }
    harness.get_by_label("More shapes…");
    keep(&mut harness, "shapes");
    harness.get_by_label("Star").click();
    harness.run_steps(3);
    let added = objects(&mut harness);
    assert_eq!(added.len(), 1);
    assert!(matches!(added[0].stitch, Stitch::Fill(_)));
    assert_eq!(added[0].name, "Fill 1");
    // Two fifths of the hoop across, about its middle.
    let round = added[0].path.tight_bounds();
    assert!((round.width().max(round.height()) - 40.0).abs() < 0.01, "{round:?}");
    assert!(round.center().distance(pt(0.0, 0.0)) < 2.5);
    // It's picked, with Select in hand to move it, and the shapes are put away.
    assert_eq!(picked(&mut harness), [added[0].id]);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert!(harness.query_by_label("Heart").is_none());
    keep(&mut harness, "shape-added");
}

#[test]
fn the_shapes_added_lately_are_offered_again_before_the_usual_ones() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    for name in ["Star", "Heart"] {
        harness.get_by_label("Shapes").click();
        harness.run_steps(3);
        harness.get_by_label(name).click();
        harness.run_steps(3);
    }
    assert_eq!(app(&mut harness).settings.recent_shapes, ["heart", "star"]);
    // Each is there twice now: among the ones added lately, over the
    // usual ones, the latest first.
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    let place = |harness: &Harness<'_, App>, name: &str| {
        let mut places: Vec<egui::Rect> = harness.query_all_by_label(name).map(|shape| shape.rect()).collect();
        assert_eq!(places.len(), 2, "{name}");
        places.sort_by(|one, other| one.top().total_cmp(&other.top()));
        places[0]
    };
    let (heart, star) = (place(&harness, "Heart"), place(&harness, "Star"));
    assert!(
        heart.top() == star.top() && heart.left() < star.left(),
        "{heart:?} {star:?}"
    );
    assert_eq!(harness.query_all_by_label("Circle").count(), 1);
    keep(&mut harness, "shapes-recent");
    // One of them pressed is added as any other, and they're put away.
    let lately = (harness.query_all_by_label("Star"))
        .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap();
    lately.click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 3);
    assert_eq!(app(&mut harness).settings.recent_shapes, ["star", "heart"]);
    assert!(harness.query_by_label("Circle").is_none());
    // Escape puts them away with nothing added.
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    harness.get_by_label("More shapes…");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("More shapes…").is_none());
    assert_eq!(objects(&mut harness).len(), 3);
}

/// The gallery of shapes, opened from the shapes beside their button.
fn shape_gallery<'a>(theme: egui::Theme) -> Harness<'a, App> {
    let mut harness = harness(theme, MenuBar::Systems);
    harness.run_steps(3);
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    harness.get_by_label("More shapes…").click();
    harness.run_steps(3);
    assert!(app(&mut harness).choosing_shape());
    assert!(harness.query_by_label("More shapes…").is_none());
    harness
}

#[test]
fn the_gallery_has_every_shape_by_its_group_and_one_pressed_is_added() {
    let mut harness = shape_gallery(egui::Theme::Light);
    for name in ["Get shapes", "Add a shape", "Cancel", "Circle", "Heart"] {
        harness.get_by_label(name);
    }
    keep(&mut harness, "shape-gallery");
    harness.get_by_label("Heart").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).choosing_shape());
    let added = objects(&mut harness);
    assert_eq!(added.len(), 1);
    assert_eq!(picked(&mut harness), [added[0].id]);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert_eq!(app(&mut harness).settings.recent_shapes, ["heart"]);

    // Put away by its button, or by Escape, nothing is added.
    for leave in ["button", "key"] {
        harness.get_by_label("Shapes").click();
        harness.run_steps(3);
        harness.get_by_label("More shapes…").click();
        harness.run_steps(3);
        assert!(app(&mut harness).choosing_shape());
        match leave {
            "button" => harness.get_by_label("Cancel").click(),
            _ => harness.key_press(egui::Key::Escape),
        }
        harness.run_steps(3);
        assert!(!app(&mut harness).choosing_shape(), "{leave}");
    }
    assert_eq!(objects(&mut harness).len(), 1);

    let mut dark = shape_gallery(egui::Theme::Dark);
    keep(&mut dark, "shape-gallery-dark");
}

/// Has the gallery read files for shapes, and waits for it to have.
fn add_shapes_from(harness: &mut Harness<'_, App>, files: &[&Path]) {
    let ctx = harness.ctx.clone();
    app(harness).add_shapes_from(files.iter().map(|file| file.to_path_buf()).collect(), &ctx);
    assert!(app(harness).reading_shapes());
    for _ in 0..1000 {
        harness.run_steps(1);
        if !app(harness).reading_shapes() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!app(harness).reading_shapes(), "the files were never read");
    harness.run_steps(2);
}

#[test]
fn a_shape_of_ones_own_is_added_from_a_drawing_and_can_be_deleted() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-shapes-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let leaf = folder.join("leaf.svg");
    let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <path d="M50 5 C90 30 90 70 50 95 C10 70 10 30 50 5 Z"/></svg>"#;
    std::fs::write(&leaf, drawing).unwrap();
    let nothing = folder.join("nothing.png");
    std::fs::write(&nothing, "not a picture").unwrap();

    let mut harness = shape_gallery(egui::Theme::Light);
    assert!(harness.query_by_label("leaf").is_none());
    add_shapes_from(&mut harness, &[&leaf]);
    // It's the person's own from now on, called by its file's name.
    let own = app(&mut harness).settings.own_shapes.clone();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].name, "leaf");
    harness.get_by_label("leaf");
    keep(&mut harness, "shape-gallery-own");

    // A file with no shape in it is said to have none.
    add_shapes_from(&mut harness, &[&nothing]);
    let (title, lines) = app(&mut harness)
        .notice()
        .map(|(title, lines)| (title.to_string(), lines.to_vec()))
        .unwrap();
    assert_eq!(title, "No shape found");
    assert!(lines[0].starts_with("Choose a drawing (SVG) or a picture"), "{lines:?}");
    keep(&mut harness, "shape-none-found");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(app(&mut harness).notice().is_none());
    assert!(app(&mut harness).choosing_shape());
    assert_eq!(app(&mut harness).settings.own_shapes.len(), 1);

    // Pressed, it's added as any other; and it's among the ones added lately.
    harness.get_by_label("leaf").click();
    harness.run_steps(3);
    let added = objects(&mut harness);
    assert_eq!(added.len(), 1);
    let round = added[0].path.tight_bounds();
    assert!((round.width().max(round.height()) - 40.0).abs() < 0.01, "{round:?}");
    assert_eq!(app(&mut harness).settings.recent_shapes, [own[0].id.clone()]);
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    harness.get_by_label("leaf");
    harness.get_by_label("More shapes…").click();
    harness.run_steps(3);

    // With the other button: Delete. It's gone, from the ones added
    // lately too.
    harness.get_by_label("leaf").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("leaf").is_none());
    assert!(app(&mut harness).settings.own_shapes.is_empty());
    assert!(app(&mut harness).settings.recent_shapes.is_empty());
    assert!(app(&mut harness).choosing_shape());
    // (A ready one has no such thing.)
    harness.get_by_label("Circle").click_secondary();
    harness.run_steps(3);
    assert!(harness.query_by_label("Delete").is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The catalog of shapes as the repository has it.
fn catalog() -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../shapes/index.json")).unwrap()
}

#[test]
fn shapes_the_app_hasnt_are_downloaded_from_the_catalog() {
    let mut harness = shape_gallery(egui::Theme::Light);
    app(&mut harness).shape_source = Source::Handed(catalog());
    harness.get_by_label("Get shapes").click();
    harness.run_steps(3);
    // The new ones first: what the app has isn't among them.
    assert!(ringed(&harness.get_by_label("New shapes")));
    assert!(!ringed(&harness.get_by_label("All shapes")));
    assert!(can(&harness, "Fish, Download"));
    assert!(harness.query_by_label("Circle, In the app").is_none());
    keep(&mut harness, "shape-catalog");

    // Searched by part of a name, whatever its letters' case.
    field(&harness).click();
    harness.run_steps(2);
    field(&harness).type_text("ROCK");
    harness.run_steps(3);
    harness.get_by_label("Rocket, Download");
    assert!(harness.query_by_label("Fish, Download").is_none());
    keep(&mut harness, "shape-catalog-searched");
    field(&harness).type_text("zzz");
    harness.run_steps(3);
    assert!(harness.query_by_label("Rocket, Download").is_none());
    keep(&mut harness, "shape-catalog-none-found");
    harness.get_by_label("Clear").click();
    harness.run_steps(3);

    // One pressed is downloaded: kept, and said to be.
    harness.get_by_label("Fish, Download").click();
    harness.run_steps(3);
    assert!(!can(&harness, "Fish, Downloaded"));
    let downloaded = app(&mut harness).settings.downloaded_shapes.clone();
    assert_eq!(downloaded.len(), 1);
    assert_eq!(downloaded[0].id, "fish");

    // All of them: the ones the app has are there, and can't be pressed.
    harness.get_by_label("All shapes").click();
    harness.run_steps(3);
    assert!(ringed(&harness.get_by_label("All shapes")));
    assert!(!can(&harness, "Circle, In the app"));
    keep(&mut harness, "shape-catalog-all");

    // Done: back in the gallery, where the one downloaded is with the
    // rest, to add as any other.
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    assert!(app(&mut harness).choosing_shape());
    harness.get_by_label("Add a shape");
    keep(&mut harness, "shape-gallery-downloaded");
    harness.get_by_label("Fish").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).choosing_shape());
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(app(&mut harness).settings.recent_shapes, ["fish"]);

    // Deleted from the gallery, it's there to download again.
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Fish").count(), 1);
    harness.get_by_label("More shapes…").click();
    harness.run_steps(3);
    harness.get_by_label("Fish").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.downloaded_shapes.is_empty());
    assert!(app(&mut harness).settings.recent_shapes.is_empty());
    harness.get_by_label("Get shapes").click();
    harness.run_steps(3);
    assert!(can(&harness, "Fish, Download"));
    // Escape leaves the catalog for the gallery, and then the gallery.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    harness.get_by_label("Add a shape");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).choosing_shape());
}

#[test]
fn a_catalog_that_cant_be_read_is_said_so_and_asked_for_again() {
    let mut harness = shape_gallery(egui::Theme::Light);
    app(&mut harness).shape_source = Source::Handed(b"<html>not the catalog</html>".to_vec());
    harness.get_by_label("Get shapes").click();
    harness.run_steps(3);
    harness.get_by_label("Try again");
    assert!(harness.query_by_label("New shapes").is_none());
    keep(&mut harness, "shape-catalog-failed");
    // Still not there, it's said again; there, it's shown.
    harness.get_by_label("Try again").click();
    harness.run_steps(3);
    harness.get_by_label("Try again");
    app(&mut harness).shape_source = Source::Handed(catalog());
    harness.get_by_label("Try again").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Try again").is_none());
    assert!(can(&harness, "Fish, Download"));
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    harness.get_by_label("Add a shape");
}

#[test]
fn words_are_typed_onto_the_cloth_where_its_clicked() {
    let mut harness = at_work(Tool::Type);
    click_at(&mut harness, 5.0, -10.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    // (Shown sewn as they're typed, in their box, before they're in
    // the design.)
    assert!(objects(&mut harness).is_empty());
    keep(&mut harness, "type");
    // A click among them puts the caret there, and they go on being
    // typed: here before the first, then past the one after.
    click_at(&mut harness, 5.3, -10.0);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
    harness.event(egui::Event::Text("A".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    harness.event(egui::Event::Text("b".into()));
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    assert_eq!(typed[0].lettering.as_ref().unwrap().text, "AObi");
    // They start where it was clicked, as far above it as below.
    let round = typed[0].path.tight_bounds();
    assert!(
        (round.min.x - 5.0).abs() < 1.0 && (round.center().y + 10.0).abs() < 1.0,
        "{round:?}"
    );
    assert_eq!(picked(&mut harness), [typed[0].id]);
    assert!(app(&mut harness).document().stats.stitches > 30);

    // Clicked on, its words are typed again.
    let thread = &app(&mut harness).document().threads[0];
    let on = thread.points[thread.points.len() / 2];
    click_at(&mut harness, f64::from(on[0]), f64::from(on[1]));
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("Bom dia".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    assert_eq!(typed[0].lettering.as_ref().unwrap().text, "Bom dia");

    // Escape gives up what's typed, and no words add nothing.
    click_at(&mut harness, 0.0, 25.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("no".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    click_at(&mut harness, 0.0, 25.0);
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
}

#[test]
fn a_thread_chosen_is_for_whats_drawn_next_and_for_whats_picked() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    stroke(&mut harness, &[(-30.0, 15.0), (30.0, 15.0)]);
    app(&mut harness).tools.take(Tool::Select);
    click_at(&mut harness, 0.0, 0.0);
    // The threads to choose from: the way to add one, the app's own
    // colors, and over them the chart they are.
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    assert!(app(&mut harness).tools.choosing_thread());
    for name in ["New color", "Black", "White", "Navy", "Brown", "Thread chart"] {
        harness.get_by_label(name);
    }
    assert!(in_use(&harness, "Navy"));
    assert!(!in_use(&harness, "Red"));
    keep(&mut harness, "threads");
    harness.get_by_label("Red").click();
    harness.run_steps(3);
    let red = Color::rgb(0xC8, 0x10, 0x2E);
    assert!(!app(&mut harness).tools.choosing_thread());
    assert_eq!(app(&mut harness).tools.thread(), red);
    let threads: Vec<Color> = objects(&mut harness).iter().map(|object| object.thread).collect();
    assert_eq!(threads, [red, tools::FIRST_THREAD]);
    assert!(harness.query_by_label("Brown").is_none());
    // It's the latest of the ones chosen lately: offered again, over
    // the chart, the next time.
    let recent: Vec<String> = (app(&mut harness).settings.recent_threads.iter())
        .map(|thread| thread.title())
        .collect();
    assert_eq!(recent, ["Red"]);
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Red").count(), 2);
    assert!(harness.query_all_by_label("Red").all(|node| ringed(&node)));
    keep(&mut harness, "threads-recent");
    // A press away from them puts them away, and Escape does.
    click_at(&mut harness, 40.0, -30.0);
    assert!(!app(&mut harness).tools.choosing_thread());
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    assert!(app(&mut harness).tools.choosing_thread());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).tools.choosing_thread());
    assert_eq!(app(&mut harness).tools.thread(), red);
    // What's drawn next is in it.
    app(&mut harness).tools.take(Tool::Line);
    stroke(&mut harness, &[(-30.0, 30.0), (30.0, 30.0)]);
    assert_eq!(objects(&mut harness)[2].thread, red);
    // Threading what's picked is a change to go back over.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    let threads: Vec<Color> = objects(&mut harness).iter().map(|object| object.thread).collect();
    assert_eq!(threads, [tools::FIRST_THREAD, tools::FIRST_THREAD]);
}

/// Whether the thread of that name, among the ones to choose from, is
/// the one in use.
fn in_use(harness: &Harness<'_, App>, name: &str) -> bool {
    ringed(&harness.get_by_label(name))
}

/// Whether a thread to choose from is shown as the one in use.
fn ringed(thread: &egui_kittest::Node<'_>) -> bool {
    thread.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The field being typed in, in what's up over the window: the highest
/// there is (the zoom's is in the foot).
fn field<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .expect("a field to type in")
}

#[test]
fn a_makers_chart_of_threads_is_browsed_and_searched() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    // The charts there are, in a list under the one being browsed.
    harness.get_by_label("Thread chart").click();
    harness.run_steps(3);
    for chart in [
        "Madeira Polyneon",
        "Sulky Rayon",
        "Brother",
        "Isacord Polyester",
        "Robison-Anton Rayon",
        "Janome",
    ] {
        harness.get_by_label(chart);
    }
    keep(&mut harness, "threads-charts");
    harness.get_by_label("Brother").click();
    harness.run_steps(3);
    assert!(app(&mut harness).tools.choosing_thread());
    assert_eq!(app(&mut harness).settings.thread_chart(), "Brother");
    assert!(harness.query_by_label("Janome").is_none());
    assert!(harness.query_by_label("New color").is_none());
    keep(&mut harness, "threads-chart");
    // Searched by a name, or by a number.
    let search = field(&harness);
    search.focus();
    search.type_text("red");
    harness.run_steps(3);
    harness.get_by_label("Brother 800 Red");
    assert!(harness.query_by_label("Brother 007 Prussian Blue").is_none());
    keep(&mut harness, "threads-searched");
    harness.get_by_label("Clear").click();
    harness.run_steps(3);
    harness.get_by_label("Brother 007 Prussian Blue");
    let search = field(&harness);
    search.focus();
    search.type_text("no such thread");
    harness.run_steps(3);
    harness.get_by_label("No threads found");
    harness.get_by_label("Clear").click();
    harness.run_steps(3);
    let search = field(&harness);
    search.focus();
    search.type_text("800");
    harness.run_steps(3);
    harness.get_by_label("Brother 800 Red").click();
    harness.run_steps(3);
    // The thread chosen is the one to sew with, known by its chart.
    assert!(!app(&mut harness).tools.choosing_thread());
    let recent = app(&mut harness).settings.recent_threads.clone();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].title(), "Brother 800 Red");
    assert_eq!(app(&mut harness).tools.thread(), recent[0].color);
    stroke(&mut harness, &[(-30.0, 15.0), (30.0, 15.0)]);
    assert_eq!(objects(&mut harness)[1].thread, recent[0].color);
    // The chart is the one browsed the next time, with the thread in
    // use ringed in it and among the ones chosen lately.
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Brother 800 Red").count(), 2);
    assert!(harness.query_all_by_label("Brother 800 Red").all(|node| ringed(&node)));
    keep(&mut harness, "threads-chart-in-use");
}

#[test]
fn a_color_of_ones_own_is_added_to_the_apps_and_can_be_deleted() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    app(&mut harness).tools.take(Tool::Select);
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    harness.get_by_label("New color").click();
    harness.run_steps(4);
    // The threads have gone, and the color is asked for.
    assert!(!app(&mut harness).tools.choosing_thread());
    assert!(app(&mut harness).asking_for_color());
    harness.get_by_label("Choose a color, or type its hex code.");
    keep(&mut harness, "new-color");
    // Cancelled, nothing is added.
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).asking_for_color());
    assert!(app(&mut harness).settings.own_threads.is_empty());

    // Typed as its hex code: not to be added until all of it is there.
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    harness.get_by_label("New color").click();
    harness.run_steps(4);
    field(&harness).type_text("c81e");
    harness.run_steps(3);
    assert!(harness.get_by_label("Add").accesskit_node().is_disabled());
    field(&harness).type_text("3a");
    harness.run_steps(3);
    keep(&mut harness, "new-color-typed");
    harness.get_by_label("Add").click();
    harness.run_steps(3);
    // It's kept with the app's own, and the one to sew with: what's
    // picked is sewn in it.
    let rose = Color::rgb(0xC8, 0x1E, 0x3A);
    assert!(!app(&mut harness).asking_for_color());
    assert_eq!(app(&mut harness).tools.thread(), rose);
    assert_eq!(objects(&mut harness)[0].thread, rose);
    let own: Vec<String> = (app(&mut harness).settings.own_threads.iter())
        .map(|thread| thread.title())
        .collect();
    assert_eq!(own, ["#C81E3A"]);
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    // (Among the ones chosen lately, and first of the colors.)
    assert_eq!(harness.query_all_by_label("#C81E3A").count(), 2);
    keep(&mut harness, "threads-own");

    // With the other button, one of the person's own can be deleted:
    // the app's can't. (The bar under the cloth has a Delete of its own,
    // for what's picked: it's not that one.)
    let bars = harness.get_by_label("Delete").rect();
    let offered = |harness: &Harness<'_, App>| {
        (harness.query_all_by_label("Delete"))
            .find(|node| node.rect() != bars)
            .map(|node| node.rect().center())
    };
    harness.get_by_label("Black").click_secondary();
    harness.run_steps(3);
    assert!(offered(&harness).is_none());
    let own = harness.query_all_by_label("#C81E3A").last().expect("the color added");
    own.click_secondary();
    harness.run_steps(3);
    keep(&mut harness, "threads-own-delete");
    let delete = offered(&harness).expect("a color of one's own can be deleted");
    harness.hover_at(delete);
    harness.run_steps(1);
    harness.drag_at(delete);
    harness.drop_at(delete);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(app(&mut harness).settings.own_threads.is_empty());
    assert!(app(&mut harness).settings.recent_threads.is_empty());
    assert!(app(&mut harness).tools.choosing_thread());
    assert!(harness.query_by_label("#C81E3A").is_none());
    harness.get_by_label("Black");
}

/// Whether a button of the bar can be pressed.
fn can(harness: &Harness<'_, App>, name: &str) -> bool {
    !harness.get_by_label(name).accesskit_node().is_disabled()
}

#[test]
fn the_bar_goes_back_over_a_change_and_makes_it_again() {
    let mut harness = at_work(Tool::Run);
    // With nothing changed, there's nothing to go back over.
    assert!(!can(&harness, "Undo") && !can(&harness, "Redo"));
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    stroke(&mut harness, &wave(-20.0));
    stroke(&mut harness, &wave(10.0));
    assert!(can(&harness, "Undo") && !can(&harness, "Redo"));
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(can(&harness, "Undo") && can(&harness, "Redo"));
    keep(&mut harness, "undo-redo");
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
    assert!(!can(&harness, "Undo") && can(&harness, "Redo"));
    harness.get_by_label("Redo").click();
    harness.run_steps(2);
    harness.get_by_label("Redo").click();
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(can(&harness, "Undo") && !can(&harness, "Redo"));

    // While points are placed, the last of them is what's taken back,
    // and there's nothing to make again.
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    app(&mut harness).tools.take(Tool::Pen);
    harness.run_steps(1);
    for (x, y) in [(-30.0, 30.0), (0.0, 36.0), (30.0, 30.0)] {
        click_at(&mut harness, x, y);
    }
    assert!(can(&harness, "Undo") && !can(&harness, "Redo"));
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let made = objects(&mut harness);
    assert_eq!(made.len(), 2);
    assert_eq!(made[1].path.subpaths[0].segments.len(), 1);

    // In the gallery there's no design showing to change.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(3);
    assert!(!can(&harness, "Undo") && !can(&harness, "Redo"));
    app(&mut harness).run(Command::Undo, &ctx);
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(can(&harness, "Undo"));
}

/// One of the bar's three buttons for how the design is shown.
fn view_button<'a>(harness: &'a Harness<'_, App>, called: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::accesskit::Role::Button, called)
}

/// The colors on the screen along a slant of the cloth, from 6 mm up
/// and left of its middle to 6 mm down and right.
fn seen_across(harness: &mut Harness<'_, App>) -> Vec<[u8; 4]> {
    let (from, to) = (
        app(harness).on_screen(pt(-6.0, -6.0)),
        app(harness).on_screen(pt(6.0, 6.0)),
    );
    let picture = harness.render().expect("the screen is drawn");
    let steps = ((to.x - from.x) * 2.0) as u32;
    (0..steps)
        .map(|step| {
            let at = (from + (to - from) * (step as f32 / steps as f32)) * 2.0;
            picture.get_pixel(at.x as u32, at.y as u32).0
        })
        .collect()
}

#[test]
fn the_design_is_shown_as_shapes_as_thread_or_as_the_lines_of_its_stitches() {
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "circle");
    // (Let go of, for nothing of its frame to lie over it.)
    click_at(&mut harness, -40.0, 40.0);
    assert!(picked(&mut harness).is_empty());
    let thread = objects(&mut harness)[0].thread;
    let thread = [thread.r, thread.g, thread.b, 255];
    // The cloth's own color, where nothing's sewn and no line of the
    // grid runs.
    let bare = app(&mut harness).on_screen(pt(-37.0, -37.0));
    let picture = harness.render().expect("the screen is drawn");
    let cloth = picture.get_pixel((bare.x * 2.0) as u32, (bare.y * 2.0) as u32).0;
    assert_ne!(cloth, thread);

    // As thread, to begin with: after Redo, a line and the three views.
    assert_eq!(app(&mut harness).view, ClothView::Thread);
    assert!(ringed(&view_button(&harness, "Thread view")));
    assert!(!ringed(&view_button(&harness, "Shapes view")) && !ringed(&view_button(&harness, "Stitch Lines view")));
    let redo = harness.get_by_label("Redo").rect();
    let views = ["Shapes view", "Thread view", "Stitch Lines view"].map(|called| view_button(&harness, called).rect());
    assert!(redo.right() < views[0].left() && views[0].right() < views[1].left() && views[1].right() < views[2].left());
    keep(&mut harness, "view-thread");

    // As shapes: the circle flat in its thread, with none of the cloth
    // showing through.
    view_button(&harness, "Shapes view").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).view, ClothView::Shapes);
    assert!(ringed(&view_button(&harness, "Shapes view")) && !ringed(&view_button(&harness, "Thread view")));
    let seen = seen_across(&mut harness);
    assert!(seen.iter().all(|color| *color == thread), "{:?}", &seen[..4]);
    keep(&mut harness, "view-shapes");

    // As the lines of its stitches: thin, with the cloth between them.
    view_button(&harness, "Stitch Lines view").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).view, ClothView::Lines);
    assert!(ringed(&view_button(&harness, "Stitch Lines view")));
    let seen = seen_across(&mut harness);
    let light = seen
        .iter()
        .filter(|color| color[0] > thread[0] / 2 + cloth[0] / 2)
        .count();
    assert!(
        light > seen.len() / 10 && light < seen.len(),
        "{light} of {}",
        seen.len()
    );
    keep(&mut harness, "view-lines");

    // What's made in a view is shown in it, and the design is the same
    // design whichever it's seen in.
    app(&mut harness).tools.take(Tool::Run);
    stroke(&mut harness, &wave(30.0));
    assert_eq!(objects(&mut harness).len(), 2);
    view_button(&harness, "Shapes view").click();
    harness.run_steps(2);
    keep(&mut harness, "view-shapes-line");
    view_button(&harness, "Thread view").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).view, ClothView::Thread);

    // In the gallery there's no cloth to show one way or another.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(3);
    for called in ["Shapes view", "Thread view", "Stitch Lines view"] {
        assert!(view_button(&harness, called).accesskit_node().is_disabled());
        assert!(!ringed(&view_button(&harness, called)));
    }
}

/// A row of what the eye in the foot brings up.
fn look_row<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::accesskit::Role::Button, name)
}

/// The whole screen, as it's drawn now.
fn seen(harness: &mut Harness<'_, App>) -> Vec<u8> {
    harness.render().expect("the screen is drawn").into_raw()
}

#[test]
fn the_eye_in_the_foot_turns_on_and_off_how_the_cloth_is_looked_at() {
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "circle");
    app(&mut harness).tools.take(Tool::Run);
    stroke(&mut harness, &wave(35.0));
    app(&mut harness).tools.take(Tool::Select);
    click_at(&mut harness, -40.0, -40.0);
    assert!(picked(&mut harness).is_empty());

    // Beside Fit the hoop, the eye: shut, to begin with.
    let fit = harness.get_by_label("Fit the hoop").rect();
    let eye = harness.get_by_label("Show view options").rect();
    assert!(fit.right() <= eye.left() && eye.left() - fit.right() < 12.0);
    assert!(harness.query_by_label("Grid").is_none());
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    harness.get_by_label("Hide view options");
    // The grid is on the cloth, and nothing else is on.
    assert!(ringed(&look_row(&harness, "Grid")));
    for name in ["Needle points", "Jump stitches", "Realistic thread"] {
        assert!(!ringed(&look_row(&harness, name)), "{name}");
    }
    look_row(&harness, "Fabric color");
    assert_eq!(
        look_row(&harness, "Preview fabric").accesskit_node().value(),
        Some("No Fabric".to_string())
    );
    keep(&mut harness, "look");
    let plain = seen(&mut harness);

    // The grid: off the cloth, and back as it was. It's the design's,
    // and nothing to go back over.
    look_row(&harness, "Grid").click();
    harness.run_steps(2);
    assert!(!app(&mut harness).document().has_grid());
    assert!(!ringed(&look_row(&harness, "Grid")));
    assert!(app(&mut harness).document().unsaved());
    keep(&mut harness, "look-no-grid");
    assert_ne!(seen(&mut harness), plain);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(!app(&mut harness).document().has_grid());
    app(&mut harness).run(Command::Redo, &ctx);
    look_row(&harness, "Grid").click();
    harness.run_steps(2);
    assert!(app(&mut harness).document().has_grid());
    assert_eq!(objects(&mut harness).len(), 2);

    // A dot at each needle point, the way from one piece of thread to
    // the next, and thread as yarn: each kept by the app, whatever the
    // design.
    let mut before = seen(&mut harness);
    for (name, picture) in [
        ("Needle points", "look-needle-points"),
        ("Jump stitches", "look-jumps"),
        ("Realistic thread", "look-realistic"),
    ] {
        look_row(&harness, name).click();
        harness.run_steps(2);
        assert!(ringed(&look_row(&harness, name)), "{name}");
        keep(&mut harness, picture);
        let now = seen(&mut harness);
        assert_ne!(now, before, "{name}");
        before = now;
    }
    let look = app(&mut harness).settings.look;
    assert!(look.needle_points && look.jumps && look.realistic_thread);
    assert_eq!(app(&mut harness).document().jumps.len(), 1);
    // As shapes there are no stitches to show as yarn, nor needle
    // points; the jumps still show.
    app(&mut harness).view = ClothView::Shapes;
    harness.run_steps(2);
    keep(&mut harness, "look-shapes");
    app(&mut harness).view = ClothView::Thread;

    // Escape puts it away.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(harness.query_by_label("Grid").is_none());
    harness.get_by_label("Show view options");
    keep(&mut harness, "look-all");
    // Closer, the yarn's plies show.
    for _ in 0..6 {
        harness.get_by_label("Zoom in").click();
        harness.run_steps(2);
    }
    keep(&mut harness, "look-yarn-close");
}

#[test]
fn a_design_is_previewed_on_a_cloth_of_a_color_and_a_weave() {
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "heart");
    click_at(&mut harness, -40.0, -40.0);
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);

    // The weaves, each a tile in the cloth's color: none, to begin with.
    look_row(&harness, "Preview fabric").click();
    harness.run_steps(3);
    assert!(ringed(&look_row(&harness, "No Fabric")));
    for name in ["T-shirt", "Polo", "Denim", "Canvas", "Towel"] {
        assert!(!ringed(&look_row(&harness, name)), "{name}");
    }
    look_row(&harness, "Denim").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.view.weave, Some(Weave::Denim));
    assert!(ringed(&look_row(&harness, "Denim")) && !ringed(&look_row(&harness, "No Fabric")));
    assert!(app(&mut harness).document().unsaved());
    // (A tile takes a moment to work out, the first time.)
    for _ in 0..600 {
        harness.run_steps(2);
        if !app(&mut harness).making_fabrics() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(!app(&mut harness).making_fabrics());
    harness.run_steps(2);
    keep(&mut harness, "look-fabrics");
    // The cloth under the hoop is woven now: not all of one color.
    let colors = seen_across_at(&mut harness, -40.0);
    assert!(colors.iter().any(|color| *color != colors[0]));

    // Back to the rest, where the weave is named.
    harness.get_by_label("Back").click();
    harness.run_steps(3);
    assert_eq!(
        look_row(&harness, "Preview fabric").accesskit_node().value(),
        Some("Denim".to_string())
    );

    // The cloth's color: asked for in a panel of its own, the eye's put
    // away.
    keep(&mut harness, "look-back");
    look_row(&harness, "Fabric color").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Grid").is_none());
    assert!(app(&mut harness).asking_for_fabric_color());
    harness.get_by_label("Choose a color, or type its hex code.");
    field(&harness).type_text("d1e6f7");
    harness.run_steps(3);
    keep(&mut harness, "look-fabric-color");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).asking_for_fabric_color());
    assert_eq!(
        app(&mut harness).document().design.view.cloth,
        Some(Color::rgb(0xD1, 0xE6, 0xF7))
    );
    for _ in 0..600 {
        harness.run_steps(2);
        if !app(&mut harness).making_fabrics() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    keep(&mut harness, "look-denim-blue");

    // No weave again: a cloth of its color and nothing more.
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    look_row(&harness, "Preview fabric").click();
    harness.run_steps(3);
    look_row(&harness, "No Fabric").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().design.view.weave, None);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    let colors = seen_across_at(&mut harness, -40.0);
    assert!(
        colors.iter().all(|color| *color == [0xD1, 0xE6, 0xF7, 255]),
        "{:?}",
        colors[0]
    );
}

/// The colors on the screen along a short slant of the cloth round a
/// place `down` mm under the hoop's middle and as far to its left,
/// between the lines of the grid.
fn seen_across_at(harness: &mut Harness<'_, App>, down: f64) -> Vec<[u8; 4]> {
    let from = app(harness).on_screen(pt(down + 2.0, down + 2.0));
    let to = app(harness).on_screen(pt(down + 8.0, down + 8.0));
    let picture = harness.render().expect("the screen is drawn");
    let steps = ((to.x - from.x) * 2.0) as u32;
    (0..steps)
        .map(|step| {
            let at = (from + (to - from) * (step as f32 / steps as f32)) * 2.0;
            picture.get_pixel(at.x as u32, at.y as u32).0
        })
        .collect()
}

#[test]
fn a_tab_with_changes_that_arent_saved_asks_before_its_closed() {
    let folder = folder("leaving");
    let mut harness = at_work(Tool::Run);
    stroke(&mut harness, &wave(-20.0));
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save().as_deref(), Some("Untitled"));
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    harness.get_by_label("Save the changes to “Untitled”?");
    keep(&mut harness, "leaving");
    // (While it's asked, the keys aren't the cloth's.)
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);

    // Cancel, or Escape, leaves it open as it was.
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert!(app(&mut harness).asking_to_save().is_some());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(objects(&mut harness).len(), 1);

    // Don't save closes it as it is: the last, so a new design is left.
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    harness.get_by_label("Don't save").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    assert!(objects(&mut harness).is_empty());

    // What was drawn and gone back over isn't asked about.
    stroke(&mut harness, &wave(-20.0));
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);

    // Save (Enter) writes it to its file, and closes it.
    stroke(&mut harness, &wave(-20.0));
    let file = folder.join("Mine.svg");
    assert!(app(&mut harness).save(&file));
    stroke(&mut harness, &wave(10.0));
    harness.get_by_label("Close Mine").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save().as_deref(), Some("Mine"));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    let (saved, _) = io::design_from_svg(&std::fs::read(&file).unwrap(), "Mine", &io::SvgOptions::default()).unwrap();
    assert_eq!(saved.objects.len(), 2);

    // Saved, and not changed since, it closes without a word.
    app(&mut harness).open(&file);
    harness.run_steps(3);
    harness.get_by_label("Close Mine").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);

    // One that isn't showing is shown, for what's asked about to be seen.
    stroke(&mut harness, &wave(-20.0));
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).current_tab(), 1);
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).asking_to_save().as_deref(), Some("Untitled"));
    assert_eq!(app(&mut harness).current_tab(), 0);
    harness.get_by_label("Don't save").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled 2"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_line_drawn_with_shift_held_keeps_to_the_angles() {
    let mut harness = at_work(Tool::Line);
    let on_screen = |harness: &mut Harness<'_, App>, x: f64, y: f64| app(harness).on_screen(pt(x, y));
    let ends = |harness: &mut Harness<'_, App>| {
        let drawn = objects(harness);
        let line = &drawn[drawn.len() - 1].path.subpaths[0];
        (line.start, line.end())
    };
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    // Nearly level: level.
    stroke(&mut harness, &[(-30.0, -30.0), (0.0, -27.0), (30.0, -25.0)]);
    let (from, to) = ends(&mut harness);
    assert!(from.distance(pt(-30.0, -30.0)) < 0.2);
    assert!((to.y - from.y).abs() < 1e-9 && (to.x - 30.0).abs() < 0.2);
    // Nearly upright: upright.
    stroke(&mut harness, &[(-35.0, -20.0), (-32.0, 30.0)]);
    let (from, to) = ends(&mut harness);
    assert!((to.x - from.x).abs() < 1e-9 && (to.y - 30.0).abs() < 0.2);
    // Between the two: half way.
    let at = on_screen(&mut harness, -20.0, -10.0);
    press(&mut harness, at);
    let at = on_screen(&mut harness, 15.0, 20.0);
    harness.hover_at(at);
    harness.run_steps(2);
    keep(&mut harness, "line-angles");
    let at = on_screen(&mut harness, 15.0, 20.0);
    harness.drop_at(at);
    harness.run_steps(2);
    let (from, to) = ends(&mut harness);
    let way = to - from;
    assert!((way.x - way.y).abs() < 1e-9 && (way.x - 32.5).abs() < 0.2);

    // Shift let go with the line held: it goes to the pointer, and back
    // to its angle when Shift is pressed again, the pointer where it was.
    let pointer = on_screen(&mut harness, 30.0, 6.0);
    let at = on_screen(&mut harness, -30.0, 0.0);
    press(&mut harness, at);
    harness.hover_at(pointer);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run_steps(2);
    harness.drop_at(pointer);
    harness.run_steps(2);
    let (_, to) = ends(&mut harness);
    assert!(to.distance(pt(30.0, 6.0)) < 0.2);
    let at = on_screen(&mut harness, -30.0, 10.0);
    press(&mut harness, at);
    let at = on_screen(&mut harness, 30.0, 16.0);
    harness.hover_at(at);
    harness.run_steps(2);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    harness.run_steps(2);
    let at = on_screen(&mut harness, 30.0, 16.0);
    harness.drop_at(at);
    harness.run_steps(2);
    let (from, to) = ends(&mut harness);
    assert!((to.y - from.y).abs() < 1e-9 && (to.x - 30.0).abs() < 0.2);
    assert_eq!(objects(&mut harness).len(), 5);
}

#[test]
fn the_pen_with_shift_held_keeps_its_points_and_handles_to_the_angles() {
    let mut harness = at_work(Tool::Pen);
    click_at(&mut harness, -30.0, -20.0);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    // Nearly level with the point before: level with it. Then nearly
    // upright from that one: upright.
    click_at(&mut harness, 10.0, -16.0);
    click_at(&mut harness, 13.0, 10.0);
    // Pulled as it's placed, its handles keep to the angles too: half
    // way between level and upright, here.
    stroke(&mut harness, &[(-10.0, 12.0), (-5.0, 15.0), (0.0, 18.0)]);
    keep(&mut harness, "pen-angles");
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let made = objects(&mut harness);
    let line = &made[0].path.subpaths[0];
    assert!(line.start.distance(pt(-30.0, -20.0)) < 0.2);
    let second = line.segments[0].end();
    assert!((second.y - line.start.y).abs() < 1e-9 && (second.x - 10.0).abs() < 0.2);
    let third = line.segments[1].end();
    assert!((third.x - second.x).abs() < 1e-9 && (third.y - 10.0).abs() < 0.2);
    // (The last is level with the third; the handle its curve reaches
    // it by is across from the one that was pulled.)
    let Segment::Cubic(_, reaches, last) = line.segments[2] else {
        panic!("a curve into the point that was pulled");
    };
    assert!((last.y - third.y).abs() < 1e-9 && (last.x + 10.0).abs() < 0.2);
    let pulled = last - reaches;
    assert!(
        (pulled.x - pulled.y).abs() < 1e-9 && (pulled.x - 9.0).abs() < 0.2,
        "{pulled:?}"
    );

    // Without Shift they go where the pointer does.
    click_at(&mut harness, -30.0, 30.0);
    click_at(&mut harness, 10.0, 34.0);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let made = objects(&mut harness);
    assert!(made[1].path.subpaths[0].end().distance(pt(10.0, 34.0)) < 0.2);
}

#[test]
fn a_design_with_changes_that_arent_saved_has_a_dot_on_its_tab() {
    let folder = folder("dot");
    let mut harness = at_work(Tool::Run);
    assert!(!app(&mut harness).document().unsaved());
    stroke(&mut harness, &wave(-20.0));
    assert!(app(&mut harness).document().unsaved());
    // (Beside one with nothing to save, which has its cross.)
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    keep(&mut harness, "tab-unsaved");
    // (Its cross is where it was, to point at and close it by.)
    let cross = harness.get_by_label("Close Untitled").rect().center();
    harness.hover_at(cross);
    harness.run_steps(3);
    keep(&mut harness, "tab-unsaved-pointed");

    // Gone back over, or saved, there's nothing to tell.
    app(&mut harness).show_tab(0);
    harness.run_steps(2);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(!app(&mut harness).document().unsaved());
    harness.key_press_modifiers(UNDO | egui::Modifiers::SHIFT, egui::Key::Z);
    harness.run_steps(2);
    assert!(app(&mut harness).document().unsaved());
    assert!(app(&mut harness).save(&folder.join("Mine.svg")));
    harness.run_steps(2);
    assert!(!app(&mut harness).document().unsaved());
    keep(&mut harness, "tab-saved");
    std::fs::remove_dir_all(folder).unwrap();
}

/// The slider a setting of the tool in hand is set along, by its name.
fn slider<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::Slider))
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(name))
        })
        .unwrap_or_else(|| panic!("a slider for {name}"))
}

/// What a setting of the tool in hand is set to, as its slider says it.
fn set_to(harness: &Harness<'_, App>, name: &str) -> String {
    let said = slider(harness, name).accesskit_node().label().unwrap_or_default();
    said.split_once(": ")
        .map(|(_, value)| value.to_string())
        .unwrap_or(said)
}

#[test]
fn the_tool_in_hand_is_set_in_a_bar_under_the_cloth() {
    // Select has nothing to set: no bar.
    let mut harness = at_work(Tool::Select);
    assert_eq!(app(&mut harness).tools.set, ToolSettings::default());
    assert_eq!(harness.query_all_by_role(egui::accesskit::Role::Slider).count(), 0);

    // The eraser: how wide, and square or round.
    app(&mut harness).tools.take(Tool::Eraser);
    harness.run_steps(3);
    harness.get_by_label("Size");
    assert_eq!(set_to(&harness, "Size"), "3 mm");
    keep(&mut harness, "settings-eraser");
    harness.get_by_label("Square eraser").click();
    harness.run_steps(2);
    assert!(app(&mut harness).tools.set.eraser_square);
    harness.get_by_label("Round eraser").click();
    harness.run_steps(2);
    assert!(!app(&mut harness).tools.set.eraser_square);
    // With the keys on its slider, the arrows step it.
    slider(&harness, "Size").focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.set.eraser_size, 3.5);
    assert_eq!(set_to(&harness, "Size"), "3.5 mm");
    harness.key_press(egui::Key::ArrowLeft);
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.set.eraser_size, 2.5);
    // Pressed along it, it's set to where it's pressed: its far end here.
    let far = slider(&harness, "Size").rect().right_center() - egui::vec2(1.0, 0.0);
    harness.hover_at(far);
    harness.run_steps(1);
    harness.drag_at(far);
    harness.run_steps(1);
    harness.drop_at(far);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.set.eraser_size, 40.0);
    // (A press on the bar is no press on the cloth under it.)
    assert!(objects(&mut harness).is_empty());

    // Each tool that draws has its own: the running stitch and the line
    // their stitch's length, in the unit sizes are shown in.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(3);
    harness.get_by_label("Stitch length");
    assert_eq!(set_to(&harness, "Stitch length"), "2.5 mm");
    app(&mut harness).settings.unit = Unit::Inches;
    harness.run_steps(2);
    assert_eq!(set_to(&harness, "Stitch length"), "0.098 in");
    app(&mut harness).settings.unit = Unit::Millimeters;
    // The satin, satins ready to pick over its width and spacing.
    app(&mut harness).tools.take(Tool::Satin);
    harness.run_steps(3);
    for name in [
        "Satin 2 mm",
        "Satin 3 mm",
        "Satin 5 mm",
        "Open Zigzag",
        "Width",
        "Spacing",
    ] {
        harness.get_by_label(name);
    }
    harness.get_by_label("Open Zigzag").click();
    harness.run_steps(3);
    let set = app(&mut harness).tools.set;
    assert_eq!(
        (set.satin_width, set.satin_spacing, set.satin_style),
        (3.0, 0.65, SatinStyle::Zigzag)
    );
    assert_eq!(set.satin_preset(), Some(3));
    keep(&mut harness, "settings-satin");
    harness.get_by_label("Satin 5 mm").click();
    harness.run_steps(2);
    let set = app(&mut harness).tools.set;
    assert_eq!(
        (set.satin_width, set.satin_spacing, set.satin_style),
        (5.0, 0.4, SatinStyle::Satin)
    );
    // (Set to a width of its own, it's none of them.)
    slider(&harness, "Width").focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.set.satin_width, 5.5);
    assert_eq!(app(&mut harness).tools.set.satin_preset(), None);
    // The fill, its rows' angle and spacing; the blob brush, its size
    // and how much it steadies the hand.
    app(&mut harness).tools.take(Tool::Fill);
    harness.run_steps(3);
    harness.get_by_label("Angle");
    assert_eq!(set_to(&harness, "Angle"), "0°");
    assert_eq!(set_to(&harness, "Spacing"), "0.25 mm");
    keep(&mut harness, "settings-fill");
    app(&mut harness).tools.take(Tool::BlobBrush);
    harness.run_steps(3);
    harness.get_by_label("Smoothness");
    assert_eq!(set_to(&harness, "Smoothness"), "40%");
    assert_eq!(set_to(&harness, "Size"), "4 mm");
    keep(&mut harness, "settings-blob");
    // The pen has none.
    app(&mut harness).tools.take(Tool::Pen);
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_role(egui::accesskit::Role::Slider).count(), 0);
}

#[test]
fn what_a_tool_is_set_to_is_how_it_draws() {
    let mut harness = at_work(Tool::Run);
    // A running stitch, and a line, by the stitch length.
    stroke(&mut harness, &[(-30.0, -40.0), (0.0, -40.0), (30.0, -40.0)]);
    let short = app(&mut harness).document().stats.stitches;
    app(&mut harness).tools.set.stitch_length = 5.0;
    app(&mut harness).tools.take(Tool::Line);
    stroke(&mut harness, &[(-30.0, -34.0), (30.0, -34.0)]);
    let drawn = objects(&mut harness);
    assert!(matches!(&drawn[0].stitch, Stitch::Run(run) if run.length == Some(2.5)));
    assert!(matches!(&drawn[1].stitch, Stitch::Run(run) if run.length == Some(5.0)));
    let long = app(&mut harness).document().stats.stitches - short;
    assert!(long * 3 < short * 2, "{long} {short}");

    // A satin, by its width, spacing and the one ready to pick.
    app(&mut harness).tools.take(Tool::Satin);
    harness.run_steps(2);
    harness.get_by_label("Open Zigzag").click();
    harness.run_steps(2);
    app(&mut harness).tools.set.satin_width = 6.0;
    stroke(&mut harness, &[(-30.0, -20.0), (0.0, -20.0), (30.0, -20.0)]);
    let drawn = objects(&mut harness);
    let Stitch::Satin(satin) = &drawn[2].stitch else {
        panic!("a satin");
    };
    assert_eq!((satin.spacing, satin.style), (Some(0.65), SatinStyle::Zigzag));
    let tall = drawn[2].bounds().height();
    assert!((tall - 6.0).abs() < 0.5, "{tall}");

    // A fill, by its rows' angle and spacing.
    app(&mut harness).tools.take(Tool::Fill);
    let set = &mut app(&mut harness).tools.set;
    (set.fill_angle, set.fill_spacing) = (45.0, 0.6);
    let round: Vec<(f64, f64)> = (0..=24)
        .map(|i| {
            let turn = f64::from(i) / 24.0 * std::f64::consts::TAU;
            (10.0 * turn.cos(), 4.0 + 10.0 * turn.sin())
        })
        .collect();
    stroke(&mut harness, &round);
    let drawn = objects(&mut harness);
    assert!(matches!(&drawn[3].stitch, Stitch::Fill(fill) if fill.angle == 45.0 && fill.spacing == Some(0.6)));

    // The blob brush paints as wide as it's set.
    app(&mut harness).tools.take(Tool::BlobBrush);
    app(&mut harness).tools.set.brush_size = 8.0;
    stroke(&mut harness, &[(-30.0, 30.0), (0.0, 30.0), (30.0, 30.0)]);
    let drawn = objects(&mut harness);
    let painted = drawn[4].area().bounds();
    assert!(
        (painted.height() - 8.0).abs() < 0.4 && (painted.width() - 68.0).abs() < 0.6,
        "{painted:?}"
    );

    // The eraser rubs out as wide as it's set, and square where it's
    // set so: straight down across what was painted, a square 10 wide
    // takes 10 of its length, corners and all.
    let before = drawn[4].area().area();
    app(&mut harness).tools.take(Tool::Eraser);
    let set = &mut app(&mut harness).tools.set;
    (set.eraser_size, set.eraser_square) = (10.0, true);
    harness.run_steps(2);
    let above = app_on_screen(&mut harness, 0.0, 20.0);
    press(&mut harness, above);
    let below = app_on_screen(&mut harness, 0.0, 40.0);
    harness.hover_at(below);
    harness.run_steps(2);
    keep(&mut harness, "erasing-square");
    harness.drop_at(below);
    harness.run_steps(2);
    let left: f64 = (objects(&mut harness).iter())
        .filter(|object| matches!(object.stitch, Stitch::Fill(_)) && object.bounds().center().y > 20.0)
        .map(|object| object.area().area())
        .sum();
    assert!((before - left - 80.0).abs() < 2.0, "{before} {left}");
}

/// Where on the screen a place on the cloth is, mm from the hoop's middle.
fn app_on_screen(harness: &mut Harness<'_, App>, x: f64, y: f64) -> egui::Pos2 {
    app(harness).on_screen(pt(x, y))
}

/// The player's bar of threads.
fn timeline<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::Slider))
        .find(|slider| {
            slider
                .accesskit_node()
                .label()
                .is_some_and(|name| name.starts_with("Timeline"))
        })
        .expect("the player's bar of threads")
}

/// How many needle points the player has sewn.
fn played(harness: &mut Harness<'_, App>) -> usize {
    app(harness).player().expect("the player is open").at
}

#[test]
fn the_player_sews_the_design_a_stitch_at_a_time() {
    // A circle, then a wave in another thread, then one more in that.
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "circle");
    click_at(&mut harness, -45.0, -45.0);
    app(&mut harness).give(Asked::Thread(Thread::of(Color::rgb(200, 16, 46))));
    app(&mut harness).tools.take(Tool::Run);
    stroke(&mut harness, &wave(35.0));
    stroke(&mut harness, &wave(-35.0));
    harness.run_steps(2);
    let total = app(&mut harness).document().stats.stitches;
    let threads = app(&mut harness).document().plan.threads();
    assert_eq!(threads.len(), 2);
    assert_eq!(threads[0].1 + threads[1].1, total);
    let whole = seen_across(&mut harness);

    // Beside Stitch Lines, the player: shut, to begin with.
    let lines = view_button(&harness, "Stitch Lines view").rect();
    let button = view_button(&harness, "Player").rect();
    assert!(lines.right() <= button.left() && button.left() - lines.right() < 8.0);
    assert!(!ringed(&view_button(&harness, "Player")));
    assert!(app(&mut harness).player().is_none());
    assert!(harness.query_by_label("Close player").is_none());

    // Opened, it sews from the first stitch: nothing's picked, Select is
    // in hand, and there are no shapes to show.
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    assert!(ringed(&view_button(&harness, "Player")));
    assert!(!can(&harness, "Shapes view") && can(&harness, "Thread view"));
    assert!(picked(&mut harness).is_empty());
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let player = *app(&mut harness).player().unwrap();
    assert!(player.on);
    assert_eq!(player.speed, (total as f64 / 15.0).clamp(20.0, 2000.0));
    // Its bar is under the cloth, over the foot.
    let foot = harness.get_by_label("Fit the hoop").rect();
    let bar = harness.get_by_label("Close player").rect();
    assert!(bar.bottom() < foot.top());
    // It runs right across the cloth's room, from beside the ruler to
    // the window's edge, but for what it keeps from them (16, and its
    // line and 16 inside itself), its buttons in the middle of it.
    let window = harness.ctx.content_rect();
    let across = timeline(&harness).rect();
    assert!(
        (across.right() - (window.right() - 33.0)).abs() < 1.0,
        "{across:?} in {window:?}"
    );
    assert!((across.left() - (44.0 + 22.0 + 33.0)).abs() < 1.0, "{across:?}");
    let (first, last) = (harness.get_by_label("Previous color").rect(), bar);
    let middle = (first.left() + last.right()) / 2.0;
    assert!((middle - across.center().x).abs() < 1.0, "{middle} {across:?}");
    // Time goes by: more is sewn at each look, as fast as it's set to.
    let before = played(&mut harness);
    harness.run_steps(4);
    let after = played(&mut harness);
    assert!(after > before && after < total, "{before} then {after} of {total}");
    assert!(
        ((after - before) as f64 - player.speed).abs() <= 2.0,
        "{before} then {after}"
    );
    keep(&mut harness, "player-playing");

    // Paused, it waits; and what's sewn so far is all that shows.
    harness.get_by_label("Pause").click();
    harness.run_steps(2);
    let waiting = played(&mut harness);
    harness.run_steps(4);
    assert_eq!(played(&mut harness), waiting);
    harness.get_by_label("Play");
    assert_ne!(seen_across(&mut harness), whole);

    // On to where the next thread begins, and to the end; back to
    // where the thread being sewn begins, and to the one before.
    for to in [threads[0].1, total] {
        harness.get_by_label("Next color").click();
        harness.run_steps(2);
        assert_eq!(played(&mut harness), to);
    }
    assert!(!can(&harness, "Next color") && !can(&harness, "Next stitch"));
    // With it all sewn, the cloth is as it was with the player shut
    // (but for the needle, which is at the last stitch: off this slant).
    assert_eq!(seen_across(&mut harness), whole);
    keep(&mut harness, "player-end");
    for to in [threads[0].1, 0] {
        harness.get_by_label("Previous color").click();
        harness.run_steps(2);
        assert_eq!(played(&mut harness), to);
    }
    assert!(!can(&harness, "Previous color") && !can(&harness, "Previous stitch"));
    // A stitch on, and a stitch back.
    for (name, to) in [("Next stitch", 1), ("Next stitch", 2), ("Previous stitch", 1)] {
        harness.get_by_label(name).click();
        harness.run_steps(2);
        assert_eq!(played(&mut harness), to);
    }
    // How far it's got, of how many.
    harness.get_by_label(&format!("1 / {}", words_number(total)));
    keep(&mut harness, "player-start");

    // A press on the bar of threads goes there: its middle, half way.
    timeline(&harness).click();
    harness.run_steps(2);
    let half = played(&mut harness);
    assert!(half.abs_diff(total / 2) <= total / 100 + 1, "{half} of {total}");
    assert!(!app(&mut harness).player().unwrap().on);

    // What else there is to see as it's sewn: each off, to begin with.
    for name in ["Jump stitches", "Trims", "Stops", "Color changes"] {
        assert!(!ringed(&look_row(&harness, name)), "{name}");
    }
    assert!(harness.query_by_label("Trim").is_none() && harness.query_by_label("Color change").is_none());
    // Where the thread is cut, over the bar: where another begins, and
    // between the two waves in the one thread.
    look_row(&harness, "Trims").click();
    harness.run_steps(2);
    assert!(ringed(&look_row(&harness, "Trims")));
    let events = app(&mut harness).document().events.clone();
    let kinds: Vec<(plan::Between, bool)> = events.iter().map(|event| (event.kind, event.another)).collect();
    assert_eq!(kinds, [(plan::Between::Trim, true), (plan::Between::Trim, false)]);
    let bar = timeline(&harness).rect();
    let along = |event: &plan::Event| bar.left() + bar.width() * event.at as f32 / total as f32;
    let cuts: Vec<egui::Rect> = harness.query_all_by_label("Trim").map(|mark| mark.rect()).collect();
    assert_eq!(cuts.len(), 2);
    for (mark, event) in cuts.iter().zip(&events) {
        assert!((mark.center().x - along(event)).abs() < 1.0, "{mark:?}");
        assert!(mark.bottom() <= bar.top() + 1.0);
    }
    // And where another thread begins: beside the cut that ended the
    // one before, the two either side of the place.
    look_row(&harness, "Color changes").click();
    harness.run_steps(2);
    assert!(ringed(&look_row(&harness, "Color changes")));
    let change = harness.get_by_label("Color change").rect();
    let cuts: Vec<egui::Rect> = harness.query_all_by_label("Trim").map(|mark| mark.rect()).collect();
    assert!((cuts[0].center().x - (along(&events[0]) - 7.0)).abs() < 1.0, "{cuts:?}");
    assert!(
        (change.center().x - (along(&events[0]) + 7.0)).abs() < 1.0,
        "{change:?}"
    );
    assert!((cuts[1].center().x - along(&events[1])).abs() < 1.0, "{cuts:?}");
    // No stop was asked for in this design: none is marked.
    look_row(&harness, "Stops").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Stop").is_none());
    look_row(&harness, "Stops").click();
    harness.run_steps(2);
    // The ways the needle went without sewing, on the cloth: those it's
    // past.
    harness.get_by_label("Next color").click();
    harness.run_steps(2);
    let without = seen(&mut harness);
    look_row(&harness, "Jump stitches").click();
    harness.run_steps(2);
    assert!(app(&mut harness).player_shows.jumps);
    assert_ne!(seen(&mut harness), without);
    keep(&mut harness, "player-marks");

    // Faster, by the slider's keys.
    let speed = app(&mut harness).player().unwrap().speed;
    let slider = (harness.query_all_by_role(egui::accesskit::Role::Slider))
        .find(|slider| {
            slider
                .accesskit_node()
                .label()
                .is_some_and(|name| name.starts_with("Speed"))
        })
        .unwrap();
    slider.focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert!(app(&mut harness).player().unwrap().speed > speed);

    // Closed, the design is whole again, and the tools are back.
    harness.get_by_label("Close player").click();
    harness.run_steps(2);
    assert!(app(&mut harness).player().is_none());
    assert!(harness.query_by_label("Close player").is_none());
    assert!(can(&harness, "Shapes view"));
    assert_eq!(seen_across(&mut harness), whole);

    // From the shapes, it opens on the thread.
    view_button(&harness, "Shapes view").click();
    harness.run_steps(2);
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).view, ClothView::Thread);
    // And its button closes it.
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    assert!(app(&mut harness).player().is_none());
}

/// A number as the app says it.
fn words_number(n: usize) -> String {
    broidy_desktop::words::words().number(n)
}

#[test]
fn the_hand_drags_the_cloth_about_as_space_held_does() {
    let mut harness = at_work(Tool::Select);
    let circle = shape(&mut harness, "circle");
    // Under Select in the bar, with its key to hover for.
    let (select, hand) = (
        harness.get_by_label("Select").rect(),
        harness.get_by_label("Hand").rect(),
    );
    assert_eq!(hand.left(), select.left());
    assert!(
        select.bottom() <= hand.top() && hand.top() - select.bottom() < 4.0,
        "{select:?} {hand:?}"
    );
    assert!(hand.bottom() <= harness.get_by_label("Running stitch").rect().top());
    assert_eq!(Tool::Hand.key(), Some(egui::Key::H));
    harness.get_by_label("Hand").hover();
    harness.run_steps(40);
    harness.get_by_label("Hand (H)");
    let away = app(&mut harness).on_screen(pt(40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);

    // Pressed, it's the tool in hand.
    harness.get_by_label("Hand").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Hand);
    assert!(ringed(&harness.get_by_label("Hand")));
    // Dragged over the cloth, even from on an object, it takes the
    // cloth with it and does nothing to the design.
    let design = objects(&mut harness);
    let before = app(&mut harness).on_screen(pt(0.0, 0.0));
    pull(&mut harness, before, before + egui::vec2(60.0, -35.0));
    let after = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(
        (after - before - egui::vec2(60.0, -35.0)).length() < 1.0,
        "{before:?} {after:?}"
    );
    assert_eq!(objects(&mut harness), design);
    assert_eq!(picked(&mut harness), [circle]);
    // A click picks nothing, and lets go of nothing.
    click_at(&mut harness, 40.0, 40.0);
    assert_eq!(picked(&mut harness), [circle]);
    keep(&mut harness, "hand");

    // With Select, the same drag moves the object, not the cloth.
    harness.get_by_label("Select").click();
    harness.run_steps(2);
    pull(&mut harness, after, after + egui::vec2(30.0, 0.0));
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), after);
    assert_ne!(objects(&mut harness), design);
    let design = objects(&mut harness);

    // H takes the hand, whatever tool was in hand.
    harness.key_press(egui::Key::H);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Hand);
    pull(&mut harness, after, after + egui::vec2(-20.0, 10.0));
    let moved = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!((moved - after - egui::vec2(-20.0, 10.0)).length() < 1.0);
    assert_eq!(objects(&mut harness), design);

    // But not while words are typed onto the cloth: there it's a letter.
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(1);
    click_at(&mut harness, -30.0, -30.0);
    harness.run_steps(2);
    harness.key_press(egui::Key::H);
    harness.event(egui::Event::Text("h".into()));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Type);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    // Nor with a command's key held.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::H);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Type);
}

/// The field the angle of what's picked is shown in, by what it says.
fn angle_field<'a>(harness: &'a Harness<'_, App>, shown: &str) -> egui_kittest::Node<'a> {
    let said = format!("Angle: {shown}");
    (harness.query_all_by_role(egui::accesskit::Role::Button))
        .find(|node| node.accesskit_node().label().is_some_and(|label| label == said))
        .unwrap_or_else(|| panic!("the angle, at {shown}"))
}

#[test]
fn the_arrow_has_a_bar_under_the_cloth_for_whats_picked() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-20.0, -10.0), (20.0, 10.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    // With nothing picked, there's no bar.
    assert!(harness.query_by_label("Copy").is_none());
    click_at(&mut harness, 0.0, 0.0);
    let line = picked(&mut harness)[0];
    let ends = |harness: &mut Harness<'_, App>, id: ObjectId| {
        let all = objects(harness);
        let outline = &all.iter().find(|object| object.id == id).unwrap().path.subpaths[0];
        (outline.start, outline.end())
    };
    let near =
        |(start, end): (broidy_engine::geom::Point, broidy_engine::geom::Point), a: (f64, f64), b: (f64, f64)| {
            start.distance(pt(a.0, a.1)) < 0.3 && end.distance(pt(b.0, b.1)) < 0.3
        };
    // Under the cloth, in the middle: what's done to it, side by side.
    let names = [
        "Nodes",
        "Copy",
        "Center in hoop",
        "Flip horizontal",
        "Flip vertical",
        "Turn left",
        "Turn right",
        "Delete",
    ];
    let places: Vec<egui::Rect> = names.iter().map(|name| harness.get_by_label(name).rect()).collect();
    assert!(places.windows(2).all(|two| two[0].right() <= two[1].left()));
    let foot = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(places[0].left() < foot.x && foot.x < places[7].right());
    angle_field(&harness, "0°");
    // (Split is there with nodes on only.)
    assert!(harness.query_by_label("Split").is_none());
    keep(&mut harness, "selection-bar");

    // Copy: another, sewn right after, a little down and to the right,
    // and picked in its place.
    harness.get_by_label("Copy").click();
    harness.run_steps(2);
    let all = objects(&mut harness);
    assert_eq!((all.len(), all[0].id), (2, line));
    let copy = all[1].id;
    assert_eq!(picked(&mut harness), [copy]);
    assert_eq!((all[0].name.as_str(), all[1].name.as_str()), ("Run 1", "Run 2"));
    assert!(near(ends(&mut harness, copy), (-15.0, -5.0), (25.0, 15.0)));
    assert!(near(ends(&mut harness, line), (-20.0, -10.0), (20.0, 10.0)));

    // Into the middle of the hoop; going back, it's aside again.
    harness.get_by_label("Center in hoop").click();
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (-20.0, -10.0), (20.0, 10.0)));
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (-15.0, -5.0), (25.0, 15.0)));
    assert_eq!(picked(&mut harness), [copy]);

    // Turned over, left to right and top to bottom, about its middle.
    harness.get_by_label("Flip horizontal").click();
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (25.0, -5.0), (-15.0, 15.0)));
    harness.get_by_label("Flip vertical").click();
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (25.0, 15.0), (-15.0, -5.0)));
    angle_field(&harness, "0°");

    // A quarter turn the way a clock's hands go, and back: the angle
    // says how far it's turned.
    harness.get_by_label("Turn right").click();
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (-5.0, 25.0), (15.0, -15.0)));
    angle_field(&harness, "90°");
    harness.get_by_label("Turn left").click();
    harness.run_steps(2);
    assert!(near(ends(&mut harness, copy), (25.0, 15.0), (-15.0, -5.0)));

    // The angle, pressed, opens a slider to set it by.
    assert_eq!(harness.query_all_by_role(egui::accesskit::Role::Slider).count(), 0);
    angle_field(&harness, "0°").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Angle"), "0°");
    keep(&mut harness, "selection-angle");
    // Dragged along, what's picked turns with it: however far, it's
    // one change to go back over.
    let rail = slider(&harness, "Angle").rect();
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    press(&mut harness, at(0.6));
    for share in [0.65, 0.7, 0.75] {
        harness.hover_at(at(share));
        harness.run_steps(1);
    }
    // (The knob's middle stops its own half, 8, short of each end.)
    let turned = app(&mut harness).document().selection_angle().unwrap();
    let share = f64::from((rail.width() * 0.75 - 8.0) / (rail.width() - 16.0));
    assert!((turned - (360.0 * share - 180.0)).abs() <= 1.0, "{turned}");
    assert!(app(&mut harness).document().selection_angle() != Some(0.0));
    harness.drop_at(at(0.75));
    harness.run_steps(2);
    assert_eq!(set_to(&harness, "Angle"), format!("{}°", turned.round() as i64));
    angle_field(&harness, &format!("{}°", turned.round() as i64));
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().selection_angle(), Some(0.0));
    assert!(near(ends(&mut harness, copy), (25.0, 15.0), (-15.0, -5.0)));
    // With the keys on it, the arrows turn it a degree at a time.
    slider(&harness, "Angle").focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().selection_angle(), Some(-1.0));
    angle_field(&harness, "-1°");
    // Escape shuts it.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_role(egui::accesskit::Role::Slider).count(), 0);
    assert_eq!(picked(&mut harness), [copy]);

    // Delete takes what's picked away, and the bar with it.
    harness.get_by_label("Delete").click();
    harness.run_steps(2);
    let left = objects(&mut harness);
    assert_eq!((left.len(), left[0].id), (1, line));
    assert!(harness.query_by_label("Copy").is_none());
    // (A press on the bar was no press on the cloth under it.)
    assert!(near(ends(&mut harness, line), (-20.0, -10.0), (20.0, 10.0)));

    // It's the arrow's: with another tool in hand, what's picked has none.
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("Copy");
    app(&mut harness).tools.take(Tool::Hand);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [line]);
    assert!(harness.query_by_label("Copy").is_none());
}

/// Clicks twice on the cloth at a place, mm from the hoop's middle:
/// one click right after the other. (For a harness whose steps are
/// short: each press and each letting go is a step of its own, and two
/// clicks too long apart aren't one place clicked twice.)
fn click_twice_at(harness: &mut Harness<'_, App>, x: f64, y: f64) {
    let at = app(harness).on_screen(pt(x, y));
    harness.hover_at(at);
    harness.run_steps(1);
    for _ in 0..2 {
        harness.drag_at(at);
        harness.drop_at(at);
    }
    harness.run_steps(2);
}

#[test]
fn nodes_reshape_whats_picked_by_the_points_of_its_outline() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    let id = shape(&mut harness, "rectangle");
    let nodes = |harness: &mut Harness<'_, App>| objects(harness)[0].nodes().unwrap();
    let corners = nodes(&mut harness);
    assert_eq!(corners.points.len(), 4);
    assert!(corners.closed && corners.points.iter().all(|node| !node.is_smooth()));
    let round = objects(&mut harness)[0].path.tight_bounds();

    // Nodes on: Split is there, with no node picked to split yet.
    harness.get_by_label("Nodes").click();
    harness.run_steps(2);
    assert!(!can(&harness, "Split"));
    keep(&mut harness, "nodes");

    // A corner dragged goes where it's taken, and the rest stay.
    let corner = corners.points[0].at;
    let away = pt(corner.x - 6.0, corner.y - 4.0);
    stroke(
        &mut harness,
        &[(corner.x, corner.y), (corner.x - 3.0, corner.y - 2.0), (away.x, away.y)],
    );
    let moved = nodes(&mut harness);
    assert!(moved.points[0].at.distance(away) < 0.3, "{:?}", moved.points[0].at);
    assert!((1..4).all(|i| moved.points[i] == corners.points[i]));
    assert_eq!(picked(&mut harness), [id]);
    // However far it went, it was one change.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);
    assert!(!app(&mut harness).document().can_undo() || objects(&mut harness).len() == 1);

    // A side taken by its middle bends into a curve, its ends where
    // they were.
    let (a, b) = (corners.points[0].at, corners.points[1].at);
    let middle = a.lerp(b, 0.5);
    let out = (middle - round.center()) * 0.5;
    stroke(
        &mut harness,
        &[
            (middle.x, middle.y),
            (middle.x + out.x / 2.0, middle.y + out.y / 2.0),
            (middle.x + out.x, middle.y + out.y),
        ],
    );
    let bent = nodes(&mut harness);
    assert_eq!(bent.points.len(), 4);
    assert!(!bent.straight(0) && bent.straight(1));
    assert_eq!((bent.points[0].at, bent.points[1].at), (a, b));
    let through = bent.place(0, 0.5).unwrap();
    assert!(through.distance(middle + out) < 0.3, "{through:?}");
    keep(&mut harness, "nodes-bent");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);

    // A place on the outline clicked twice gets a node, picked: one the
    // outline goes smoothly through, the shape as it was.
    let (b, c) = (corners.points[1].at, corners.points[2].at);
    let on = b.lerp(c, 0.5);
    click_twice_at(&mut harness, on.x, on.y);
    let more = nodes(&mut harness);
    assert_eq!(more.points.len(), 5);
    assert!(more.points[2].at.distance(on) < 0.3 && more.points[2].is_smooth());
    assert!((objects(&mut harness)[0].path.tight_bounds().width() - round.width()).abs() < 1e-6);
    // There's it to split: a corner from then on, its handles each
    // their own way.
    assert!(can(&harness, "Split"));
    keep(&mut harness, "nodes-picked");
    harness.get_by_label("Split").click();
    harness.run_steps(2);
    assert!(!can(&harness, "Split"));
    // One of its handles dragged: the other stays where it was.
    let node = more.points[2];
    let to = node.handle_out + (node.at - round.center()) * 0.4;
    stroke(&mut harness, &[(node.handle_out.x, node.handle_out.y), (to.x, to.y)]);
    let turned = nodes(&mut harness);
    assert!(turned.points[2].handle_out.distance(to) < 0.3, "{:?}", turned.points[2]);
    assert_eq!(turned.points[2].handle_in, node.handle_in);
    assert!(!turned.points[2].is_smooth());

    // A node clicked twice is taken away.
    let at = turned.points[2].at;
    click_twice_at(&mut harness, at.x, at.y);
    let fewer = nodes(&mut harness);
    assert_eq!(fewer.points.len(), 4);
    assert!((0..4).all(|i| fewer.points[i].at == corners.points[i].at));
    // (Down to three of a shape, and no further.)
    click_twice_at(&mut harness, corners.points[3].at.x, corners.points[3].at.y);
    assert_eq!(nodes(&mut harness).points.len(), 3);
    click_twice_at(&mut harness, corners.points[2].at.x, corners.points[2].at.y);
    assert_eq!(nodes(&mut harness).points.len(), 3);

    // Pressed on its thread away from the outline, it's moved as ever;
    // and on nothing, nothing's picked.
    let left = nodes(&mut harness);
    let inside = (left.points.iter()).fold(pt(0.0, 0.0), |sum, node| sum + node.at) * (1.0 / 3.0);
    let was = left.points[0].at;
    stroke(
        &mut harness,
        &[
            (inside.x - 4.0, inside.y - 2.0),
            (inside.x, inside.y),
            (inside.x + 6.0, inside.y - 2.0),
        ],
    );
    let now = nodes(&mut harness).points[0].at;
    assert!((now - was).distance(pt(10.0, 0.0)) < 0.3, "{was:?} {now:?}");
    assert_eq!(picked(&mut harness), [id]);

    // Nodes off: the frame's back, and its handles resize.
    harness.get_by_label("Nodes").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Split").is_none());
    let extent = app(&mut harness).document().extent().unwrap();
    let (min, max) = (
        app(&mut harness).on_screen(extent.min),
        app(&mut harness).on_screen(extent.max),
    );
    let shown = egui::Rect::from_min_max(min, max).expand(8.0);
    let wide = objects(&mut harness)[0].path.tight_bounds().width();
    pull(
        &mut harness,
        shown.right_center(),
        shown.right_center() + egui::vec2(40.0, 0.0),
    );
    assert!(objects(&mut harness)[0].path.tight_bounds().width() > wide + 1.0);
}
