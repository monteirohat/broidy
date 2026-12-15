//! The app's screens, drawn with no window: that each is there, does
//! what's asked of it, and (with `BROIDY_SCREENS` naming a folder) what
//! each looks like, as a picture to look at.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::canvas::ClothView;
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::home::Which;
use broidy_desktop::panels::{self, Panel};
use broidy_desktop::settings::{Dock, Floating, Settings};
use broidy_desktop::shapes::{self, Source};
use broidy_desktop::threads::Thread;
use broidy_desktop::tools::{self, Asked, Tool, ToolSettings};
use broidy_desktop::unit::Unit;
use broidy_desktop::update;
use broidy_engine::formats::{self, Format};
use broidy_engine::geom::{Path as Outline, Point, Rect, Segment, pt};
use broidy_engine::model::{
    Carry, Color, Design, FillStitch, Object, ObjectId, Reference, ReferenceId, RunStitch, SatinColumn, SatinPattern,
    SatinStitch, SatinStyle, Stitch,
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
            Some(format) => std::fs::write(
                file,
                formats::write(&plan::plan(&design), format, design.settings.lock).unwrap(),
            ),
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
    harness_remembering(theme, menu_bar, step, Settings::default())
}

/// A harness for the app with these settings remembered, in the work
/// area on a new design: New asked for on the start screen it opens on.
fn harness_remembering<'a>(theme: egui::Theme, menu_bar: MenuBar, step: f32, settings: Settings) -> Harness<'a, App> {
    harness_from(theme, menu_bar, step, settings, true)
}

/// A harness for the app as it opens with these settings remembered: on
/// the start screen, the designs there are.
fn harness_at_home<'a>(theme: egui::Theme, menu_bar: MenuBar, settings: Settings) -> Harness<'a, App> {
    harness_from(theme, menu_bar, 0.25, settings, false)
}

fn harness_from<'a>(
    theme: egui::Theme,
    menu_bar: MenuBar,
    step: f32,
    settings: Settings,
    in_the_work_area: bool,
) -> Harness<'a, App> {
    Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(step)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, settings, menu_bar);
            // (Never the clipboard of whoever runs the tests.)
            app.clipboard = Clipboard::Handed(None);
            if in_the_work_area {
                app.run(Command::New, &created.egui_ctx);
            }
            app
        })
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

/// A design's card on the start screen, by the design's name. (It's
/// read with its hoop and when it was changed after it.)
fn card<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    let starts = format!("{name}, ");
    (harness.query_all_by_role(egui::accesskit::Role::Button))
        .find(|node| (node.accesskit_node().label()).is_some_and(|label| label.starts_with(&starts)))
        .unwrap_or_else(|| panic!("the card of {name}"))
}

#[test]
fn it_opens_on_the_designs_there_are_and_one_clicked_is_in_the_work_area() {
    let folder = folder("home");
    let mut settings = Settings::default();
    // (The latest first; and one that's gone since, which isn't shown.)
    settings.recent = vec![
        folder.join("Rose.pes"),
        folder.join("Bluebell.svg"),
        folder.join("Gone.svg"),
        folder.join("Marigold.dst"),
    ];
    for (theme, name) in [(egui::Theme::Light, "home"), (egui::Theme::Dark, "home-dark")] {
        let mut harness = harness_at_home(theme, MenuBar::InWindow, settings.clone());
        settle(&mut harness);
        assert!(app(&mut harness).at_home() && !app(&mut harness).in_gallery());
        harness.get_by_label("Your designs, 3 designs · last edited now");
        // A card each, in the order they were opened; the hoop on each,
        // and on the latest that it was the last one opened.
        harness.get_by_label("Rose, 100 × 100 mm, PES · now, Last opened");
        harness.get_by_label("Bluebell, 100 × 100 mm, now");
        let cards: Vec<egui::Rect> = (["Rose", "Bluebell", "Marigold"].iter())
            .map(|name| card(&harness, name).rect())
            .collect();
        assert!(cards.windows(2).all(|two| two[0].right() < two[1].left()), "{cards:?}");
        assert!(cards.iter().all(|card| card.top() == cards[0].top()), "{cards:?}");
        // (Taller than wide: its picture is three by four.)
        assert!(cards[0].height() > cards[0].width() * 1.3, "{cards:?}");
        assert_eq!(harness.query_all_by_label_contains("Gone").count(), 0);
        keep(&mut harness, name);
        // Its bar is its own: at its left end a new design, then the
        // gallery; and at its right end the app's name, its mark
        // before it. Nothing of the work area's bar, which is for the
        // design that's showing.
        let (name, gallery, new) = (
            harness.get_by_label("Broidy").rect(),
            harness.get_by_label("Gallery").rect(),
            harness.get_by_label("New").rect(),
        );
        assert!((new.left() - 16.0).abs() < 0.5, "{new:?}");
        assert!(
            (gallery.left() - new.right() - 8.0).abs() < 0.5 && gallery.right() < name.left() - 40.0,
            "{name:?} {gallery:?} {new:?}"
        );
        assert!((name.right() - (1180.0 - 16.0)).abs() < 0.5, "{name:?}");
        assert!((name.center().y - new.center().y).abs() < 2.0, "{name:?} {new:?}");
        for theirs in [
            "Designs",
            "Save",
            "Undo",
            "Redo",
            "Player",
            "Clean view",
            "Hide panel",
            "Open",
        ] {
            assert!(harness.query_by_label(theirs).is_none(), "{theirs}");
        }

        // One clicked opens in the work area: the only tab there is.
        open_by_card(&mut harness, "Bluebell");
        assert!(!app(&mut harness).at_home());
        assert_eq!(app(&mut harness).tab_names(), ["Bluebell"]);
        assert!(app(&mut harness).document().stats.stitches > 500);
        // The arrow goes back to them: the one left is the latest now,
        // and it's still open behind them.
        harness.get_by_label("Designs").click();
        settle(&mut harness);
        assert!(app(&mut harness).at_home());
        harness.get_by_label("Bluebell, 100 × 100 mm, now, Last opened");
        let cards: Vec<egui::Rect> = (["Bluebell", "Rose", "Marigold"].iter())
            .map(|name| card(&harness, name).rect())
            .collect();
        assert!(cards.windows(2).all(|two| two[0].right() < two[1].left()), "{cards:?}");
        open_by_card(&mut harness, "Rose");
        assert_eq!(app(&mut harness).tab_names(), ["Bluebell", "Rose"]);
        assert_eq!(app(&mut harness).current_tab(), 1);
        // One that's open already is shown, not opened again.
        harness.get_by_label("Designs").click();
        harness.run_steps(3);
        card(&harness, "Bluebell").click();
        harness.run_steps(3);
        assert_eq!(app(&mut harness).tab_names(), ["Bluebell", "Rose"]);
        assert_eq!(app(&mut harness).current_tab(), 0);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// The start screen with five designs there are, the first of them the
/// last one opened; and their files, in that order.
fn at_home_with_five<'a>(folder: &Path, theme: egui::Theme) -> (Harness<'a, App>, Vec<PathBuf>) {
    let files: Vec<PathBuf> = ["Rose.pes", "Bluebell.svg", "Marigold.dst", "Violet.jef", "Peony.vp3"]
        .iter()
        .map(|name| folder.join(name))
        .collect();
    let mut settings = Settings::default();
    settings.recent = files.clone();
    let mut harness = harness_at_home(theme, MenuBar::InWindow, settings);
    settle(&mut harness);
    (harness, files)
}

/// The design that's picked on the start screen, where it's a file.
fn picked_file(harness: &mut Harness<'_, App>) -> Option<PathBuf> {
    match app(harness).home().picked() {
        Some(Which::File(file)) => Some(file.clone()),
        _ => None,
    }
}

/// Whether a design's card says it's the one picked.
fn is_picked(harness: &Harness<'_, App>, name: &str) -> bool {
    card(harness, name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

fn key(harness: &mut Harness<'_, App>, key: egui::Key) {
    harness.key_press(key);
    harness.run_steps(2);
}

#[test]
fn the_designs_are_shown_as_cards_or_as_a_list_from_the_bar() {
    let folder = folder("home-list");
    for (theme, name) in [(egui::Theme::Light, "home-list"), (egui::Theme::Dark, "home-list-dark")] {
        let (mut harness, _) = at_home_with_five(&folder, theme);
        // Two buttons before the settings' and the mark, cards then
        // list: cards to begin with.
        let (grid, list, gear, broidy, gallery) = (
            harness.get_by_label("Show as a grid").rect(),
            harness.get_by_label("Show as a list").rect(),
            harness.get_by_label("Settings").rect(),
            harness.get_by_label("Broidy").rect(),
            harness.get_by_label("Gallery").rect(),
        );
        assert!(
            gallery.right() < grid.left() && grid.right() <= list.left() && list.right() < gear.left(),
            "{grid:?} {list:?} {gear:?}"
        );
        assert!(
            gear.right() < broidy.left() && broidy.left() - list.right() < 110.0,
            "{list:?} {gear:?} {broidy:?}"
        );
        assert!((grid.center().y - broidy.center().y).abs() < 2.0);
        assert!(!app(&mut harness).settings.home_list);
        let cards = ["Rose", "Bluebell", "Marigold", "Violet"].map(|name| card(&harness, name).rect());
        assert!(cards.windows(2).all(|two| two[0].right() < two[1].left()), "{cards:?}");

        // As a list: one to a row, each across the window, saying the same.
        harness.get_by_label("Show as a list").click();
        harness.run_steps(3);
        assert!(app(&mut harness).settings.home_list);
        let rows = ["Rose", "Bluebell", "Marigold", "Violet", "Peony"].map(|name| card(&harness, name).rect());
        assert!(rows.windows(2).all(|two| two[0].bottom() < two[1].top()), "{rows:?}");
        assert!(
            rows.iter()
                .all(|row| row.left() == rows[0].left() && row.width() > 1100.0 && row.height() < 80.0),
            "{rows:?}"
        );
        harness.get_by_label("Rose, 100 × 100 mm, PES · now, Last opened");
        harness.get_by_label("Your designs, 5 designs · last edited now");
        keep(&mut harness, name);
        // A row clicked opens in the work area; and it's a list still
        // when the designs are shown again.
        open_by_card(&mut harness, "Bluebell");
        assert!(!app(&mut harness).at_home());
        assert_eq!(app(&mut harness).tab_names(), ["Bluebell"]);
        harness.get_by_label("Designs").click();
        settle(&mut harness);
        let rows = ["Bluebell", "Rose"].map(|name| card(&harness, name).rect());
        assert!(rows[0].bottom() < rows[1].top(), "{rows:?}");
        // And cards again.
        harness.get_by_label("Show as a grid").click();
        harness.run_steps(3);
        assert!(!app(&mut harness).settings.home_list);
        let cards = ["Bluebell", "Rose"].map(|name| card(&harness, name).rect());
        assert!(cards[0].right() < cards[1].left(), "{cards:?}");
    }
    // With no design yet there's nothing to show either way.
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    harness.run_steps(3);
    assert!(harness.query_by_label("Show as a list").is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_arrows_pick_a_design_enter_opens_it_and_the_foot_says_where_its_file_is() {
    let folder = folder("home-keys");
    let (mut harness, files) = at_home_with_five(&folder, egui::Theme::Light);
    // The one that was opened last is picked: it has the accent round
    // it, and the foot, across the bottom, says where its file is.
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    assert!(is_picked(&harness, "Rose") && !is_picked(&harness, "Bluebell"));
    let foot = harness.get_by_label(&files[0].display().to_string()).rect();
    assert!(foot.bottom() <= 760.0 && foot.top() > 760.0 - 30.0, "{foot:?}");
    assert!(card(&harness, "Rose").rect().bottom() < foot.top());

    // Four to a row here, and the fifth under the first. Right and
    // left pick the one beside, no further than the ends.
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    assert!(is_picked(&harness, "Bluebell") && !is_picked(&harness, "Rose"));
    harness.get_by_label(&files[1].display().to_string());
    assert!(harness.query_by_label(&files[0].display().to_string()).is_none());
    keep(&mut harness, "home-picked");
    key(&mut harness, egui::Key::ArrowLeft);
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    // Down and up, the one under and over; under the second there's
    // none, so it's the last.
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(picked_file(&mut harness), Some(files[4].clone()));
    key(&mut harness, egui::Key::ArrowDown);
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[4].clone()));
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    key(&mut harness, egui::Key::ArrowUp);
    key(&mut harness, egui::Key::ArrowRight);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(picked_file(&mut harness), Some(files[4].clone()));
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(picked_file(&mut harness), Some(files[3].clone()));

    // Enter opens the one picked; and shown again, the designs have
    // the one that was just open picked.
    key(&mut harness, egui::Key::Enter);
    harness.run_steps(2);
    assert!(!app(&mut harness).at_home());
    assert_eq!(app(&mut harness).tab_names(), ["Violet"]);
    harness.get_by_label("Designs").click();
    settle(&mut harness);
    assert_eq!(picked_file(&mut harness), Some(files[3].clone()));
    assert!(is_picked(&harness, "Violet"));

    // In a list they're one under another: down and up, and nothing
    // to either side.
    harness.get_by_label("Show as a list").click();
    harness.run_steps(3);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    key(&mut harness, egui::Key::ArrowRight);
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    key(&mut harness, egui::Key::ArrowDown);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(picked_file(&mut harness), Some(files[2].clone()));
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    assert!(is_picked(&harness, "Bluebell"));
    harness.get_by_label(&files[1].display().to_string());
    keep(&mut harness, "home-list-picked");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn delete_asks_before_a_design_is_deleted_from_the_start_screen() {
    let folder = folder("home-delete");
    let (mut harness, files) = at_home_with_five(&folder, egui::Theme::Light);
    // (Its file is taken away for good here, not put in the Trash.)
    app(&mut harness).discards = |file| std::fs::remove_file(file).map_err(|why| why.to_string());
    key(&mut harness, egui::Key::ArrowRight);
    // Delete asks first, by the design's name; Escape and Cancel leave it.
    key(&mut harness, egui::Key::Delete);
    harness.get_by_label("Delete “Bluebell”?");
    harness.get_by_label_contains("Its file will be moved to the");
    keep(&mut harness, "home-delete");
    // (While it's asked, the arrows pick no other.)
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    key(&mut harness, egui::Key::Escape);
    assert!(harness.query_by_label("Delete “Bluebell”?").is_none());
    key(&mut harness, egui::Key::Backspace);
    harness.get_by_label("Delete “Bluebell”?");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Delete “Bluebell”?").is_none());
    assert!(files[1].is_file());
    harness.get_by_label("Your designs, 5 designs · last edited now");

    // The bar's Delete, after Export and Send, asks the same of the one
    // picked.
    let (export, delete) = (
        harness.get_by_label("Send").rect(),
        harness.get_by_label("Delete").rect(),
    );
    assert!(
        (delete.left() - export.right() - 8.0).abs() < 0.5,
        "{export:?} {delete:?}"
    );
    assert!((delete.center().y - export.center().y).abs() < 0.5);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    harness.get_by_label("Delete “Bluebell”?");
    assert!(files[1].is_file());
    // Answered yes, by the window's button: the file is gone, and so
    // is its card, and it's not among the files opened lately.
    let yes = (harness.query_all_by_label("Delete"))
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the window's Delete");
    assert!(yes.rect().top() > delete.bottom());
    yes.click();
    harness.run_steps(3);
    assert!(!files[1].exists());
    assert!(!app(&mut harness).settings.recent.contains(&files[1]));
    assert_eq!(harness.query_all_by_label_contains("Bluebell").count(), 0);
    harness.get_by_label("Your designs, 4 designs · last edited now");
    // Another is picked in its place: the one opened last.
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    // Or by Enter. The last one opened deleted, the first there is
    // is picked.
    key(&mut harness, egui::Key::Delete);
    harness.get_by_label("Delete “Rose”?");
    key(&mut harness, egui::Key::Enter);
    assert!(!files[0].exists());
    assert!(app(&mut harness).at_home());
    assert_eq!(picked_file(&mut harness), Some(files[2].clone()));

    // A file that can't be taken away stays, and it's said.
    app(&mut harness).discards = |_| Err("It's in use.".to_string());
    key(&mut harness, egui::Key::Delete);
    key(&mut harness, egui::Key::Enter);
    assert_eq!(
        app(&mut harness)
            .notice()
            .map(|(title, lines)| (title.to_string(), lines.to_vec())),
        Some((
            "The file couldn't be deleted".to_string(),
            vec!["It's in use.".to_string()]
        ))
    );
    assert!(files[2].is_file());
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    harness.get_by_label("Your designs, 3 designs · last edited now");
    app(&mut harness).discards = |file| std::fs::remove_file(file).map_err(|why| why.to_string());

    // One that's open goes with its tab.
    open_by_card(&mut harness, "Violet");
    assert_eq!(app(&mut harness).tab_names(), ["Violet"]);
    harness.get_by_label("Designs").click();
    settle(&mut harness);
    assert_eq!(picked_file(&mut harness), Some(files[3].clone()));
    key(&mut harness, egui::Key::Delete);
    key(&mut harness, egui::Key::Enter);
    assert!(!files[3].exists());
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    harness.get_by_label("Your designs, 2 designs · last edited now");
    // With no design there is, there's none for the bar's Delete.
    for _ in 0..2 {
        key(&mut harness, egui::Key::Delete);
        key(&mut harness, egui::Key::Enter);
    }
    assert!(harness.get_by_label("Delete").accesskit_node().is_disabled());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_design_never_saved_is_deleted_with_its_tab() {
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    harness.run_steps(3);
    harness.get_by_label("New design").click();
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Run);
    harness.run_steps(1);
    stroke(&mut harness, &wave(0.0));
    harness.get_by_label("Designs").click();
    harness.run_steps(3);
    // It's the one picked, and the foot says it has no file yet.
    assert_eq!(app(&mut harness).home().picked(), Some(&Which::Tab(0)));
    harness.get_by_label("Untitled, 100 × 100 mm, Not saved yet, Last opened");
    assert_eq!(harness.query_all_by_label("Not saved yet").count(), 1);
    key(&mut harness, egui::Key::Delete);
    harness.get_by_label("Delete “Untitled”?");
    harness.get_by_label("It was never saved: it can't be brought back.");
    keep(&mut harness, "home-delete-unsaved");
    key(&mut harness, egui::Key::Enter);
    // Gone, with what was drawn in it: no design is left to show.
    assert!(app(&mut harness).at_home());
    harness.get_by_label("Draw your first embroidery");
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    assert!(app(&mut harness).document().design.objects.is_empty());
}

#[test]
fn with_no_design_yet_the_start_screen_offers_the_first_and_a_new_one_is_listed_unsaved() {
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    harness.run_steps(3);
    assert!(app(&mut harness).at_home());
    harness.get_by_label("Draw your first embroidery");
    assert_eq!(harness.query_all_by_label_contains("Your designs").count(), 0);
    keep(&mut harness, "home-first");
    // Save has nothing to save here, by its key either.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Save, &ctx);
    harness.run_steps(2);
    assert!(app(&mut harness).at_home());

    harness.get_by_label("New design").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).at_home());
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    app(&mut harness).tools.take(Tool::Run);
    harness.run_steps(1);
    stroke(&mut harness, &wave(0.0));
    assert_eq!(objects(&mut harness).len(), 1);

    // Back among the designs, it's one of them, though it has no file:
    // clicked, it's the same design in the same tab.
    harness.get_by_label("Designs").click();
    harness.run_steps(3);
    assert!(app(&mut harness).at_home());
    harness.get_by_label("Your designs, 1 design · last edited now");
    harness.get_by_label("Untitled, 100 × 100 mm, Not saved yet, Last opened");
    keep(&mut harness, "home-unsaved");
    // A new one from here is another tab.
    harness.get_by_label("New").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Untitled 2"]);
    harness.get_by_label("Designs").click();
    harness.run_steps(3);
    // (The one just left is the last opened; the first is the other.)
    harness.get_by_label("Untitled 2, 100 × 100 mm, Not saved yet, Last opened");
    harness.get_by_label("Untitled, 100 × 100 mm, Not saved yet").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).at_home());
    assert_eq!(app(&mut harness).current_tab(), 0);
    assert_eq!(objects(&mut harness).len(), 1);
}

#[test]
fn a_file_the_app_is_started_with_opens_straight_in_the_work_area() {
    let folder = folder("started");
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::Systems, Settings::default());
    // (As the app does with each file it's started with, before it's shown.)
    open_now(&mut harness, &folder.join("Rose.pes"));
    harness.run_steps(3);
    assert!(!app(&mut harness).at_home());
    assert_eq!(app(&mut harness).tab_names(), ["Rose"]);
    assert_eq!(
        tab(&harness, "Rose").top(),
        harness.get_by_label("Gallery").rect().bottom() + 4.0
    );
    // One that can't be read is said, on the start screen.
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::Systems, Settings::default());
    open_now(&mut harness, &folder.join("Torn.pes"));
    harness.run_steps(3);
    assert!(app(&mut harness).at_home());
    assert!(app(&mut harness).notice().is_some());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_gallery_opened_from_the_start_screen_is_left_back_to_it() {
    let folder = folder("home-gallery");
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::Systems, Settings::default());
    harness.run_steps(2);
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    harness.get_by_label("Gallery").click();
    settle(&mut harness);
    assert!(app(&mut harness).in_gallery());
    // The gallery's bar is its own as well: the way back, the folder
    // and the way up from it, and nothing of the work area's bar.
    let (back, up, name) = (
        harness.get_by_label("Back").rect(),
        harness.get_by_label("Up a folder").rect(),
        // (The folder's name, in the bar: it's down the left as well.)
        (harness.query_all_by_label(&folder.file_name().unwrap().to_string_lossy()))
            .map(|named| named.rect())
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap(),
    );
    assert!(back.left() < 24.0 && back.right() < up.left() && up.right() < name.left());
    assert!(back.bottom() < 60.0 && (back.center().y - name.center().y).abs() < 6.0);
    for theirs in [
        "Designs",
        "Gallery",
        "Save",
        "Export",
        "Undo",
        "Redo",
        "Player",
        "Clean view",
        "Hide panel",
    ] {
        assert!(harness.query_by_label(theirs).is_none(), "{theirs}");
    }
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery() && app(&mut harness).at_home());
    harness.get_by_label("Draw your first embroidery");
    // Its arrow goes back the same way.
    harness.get_by_label("Gallery").click();
    settle(&mut harness);
    harness.get_by_label("Back").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery() && app(&mut harness).at_home());
    // A file opened from it is in the work area, the only tab.
    harness.get_by_label("Gallery").click();
    settle(&mut harness);
    harness.get_by_label("Peony.vp3").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery() && !app(&mut harness).at_home());
    assert_eq!(app(&mut harness).tab_names(), ["Peony"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_new_design_is_in_the_work_area_under_the_bar() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    assert!(!app(&mut harness).in_gallery() && !app(&mut harness).at_home());
    assert_eq!(app(&mut harness).document().title(), "Untitled");
    // The File menu; and in the bar the arrow back to the designs, the
    // gallery, Save and Export, in that order, and then Undo.
    harness.get_by_label("File");
    for name in [
        "Designs",
        "Gallery",
        "Save",
        "Export",
        "Zoom in",
        "Zoom out",
        "Fit the hoop",
    ] {
        harness.get_by_label(name);
    }
    let across: Vec<f32> = (["Designs", "Gallery", "Save", "Export", "Undo"].iter())
        .map(|name| harness.get_by_label(name).rect().left())
        .collect();
    assert!(across.windows(2).all(|two| two[0] < two[1]), "{across:?}");
    assert_eq!(harness.query_all_by_label("New").count(), 0);
    assert_eq!(harness.query_all_by_label("Open").count(), 0);
    keep(&mut harness, "work-area-new");
}

#[test]
fn a_design_opened_is_shown_on_the_cloth() {
    let folder = folder("opened");
    for (theme, name) in [(egui::Theme::Light, "work-area"), (egui::Theme::Dark, "work-area-dark")] {
        let mut harness = harness(theme, MenuBar::Systems);
        harness.run_steps(2);
        open_now(&mut harness, &folder.join("Rose.pes"));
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
    open_now(&mut harness, &folder.join("Rose.pes"));
    harness.run_steps(4);
    // (The foot runs to the window's right edge, under the panels.)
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
    // (As many as the design has here: a handful more or fewer from one
    // system to another, 1,128 on a Mac.)
    let count = app(&mut harness).document().stats.stitches;
    assert!((1_100..1_160).contains(&count), "{count}");
    let stitches = harness
        .get_by_label(&format!("{},{:03} stitches", count / 1000, count % 1000))
        .rect();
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
    // After the eye, how large the embroidery itself is, with its unit:
    // the box round all that's sewn, which isn't the hoop's.
    let sewn = app(&mut harness).document().stats.bounds;
    assert!(sewn.width() > 1.0 && sewn.width() < 100.0 && sewn.height() > 1.0 && sewn.height() < 100.0);
    let said =
        broidy_desktop::words::words().size(sewn.width(), sewn.height(), broidy_desktop::unit::Unit::Millimeters);
    assert!(said.ends_with(" mm") && said != "100 × 100 mm", "{said}");
    let (eye, size) = (
        harness.get_by_label_contains("view options").rect(),
        harness.get_by_label(&said).rect(),
    );
    assert!(
        size.left() > eye.right() && size.left() - eye.right() < 12.0 && size.right() < name.left(),
        "{eye:?} {size:?} {name:?}"
    );
    assert!((size.center().y - eye.center().y).abs() < 2.0);
    // In another unit, it's told in that.
    app(&mut harness)
        .settings
        .shows_in(broidy_desktop::unit::Unit::Centimeters);
    harness.run_steps(2);
    let said =
        broidy_desktop::words::words().size(sewn.width(), sewn.height(), broidy_desktop::unit::Unit::Centimeters);
    assert!(
        said.ends_with(" cm") && harness.query_by_label(&said).is_some(),
        "{said}"
    );
    app(&mut harness)
        .settings
        .shows_in(broidy_desktop::unit::Unit::Millimeters);
    harness.run_steps(2);
    // The threads aren't told there.
    assert_eq!(harness.query_all_by_label_contains("threads").count(), 0);
    keep(&mut harness, "foot");
    std::fs::remove_dir_all(folder).unwrap();
}

/// Opens a file as the app does, and waits till it's open: one that's
/// slow to read (as on a busy machine) opens some frames later, and
/// what's done to the window before then is done to the tab before it.
fn open_now(harness: &mut Harness<'_, App>, file: &Path) {
    app(harness).open(file);
    until(harness, "the file to open", |harness| app(harness).opening().is_empty());
    harness.run_steps(2);
}

/// Opens a design by a click on its card among the designs, and waits
/// till it's open, as `open_now` does.
fn open_by_card(harness: &mut Harness<'_, App>, name: &str) {
    card(harness, name).click();
    harness.run_steps(3);
    until(harness, "the file to open", |harness| app(harness).opening().is_empty());
    harness.run_steps(2);
}

#[test]
fn the_zoom_is_typed_in_its_field_or_chosen_from_its_sizes() {
    let folder = folder("zoom");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Rose.pes"));
    assert_eq!(app(&mut harness).document().title(), "Rose");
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
    open_now(&mut harness, &folder.join("Rose.pes"));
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
        open_now(&mut harness, &folder.join("Rose.pes"));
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
            "Measure",
            "Thread color",
        ];
        let down: Vec<egui::Rect> = shown.iter().map(|tool| harness.get_by_label(tool).rect()).collect();
        assert!(down.windows(2).all(|two| two[0].bottom() <= two[1].top()), "{down:?}");
        assert!(
            down.iter()
                .all(|tool| (tool.center().x - tools::WIDE / 2.0).abs() < 0.5),
            "{down:?}"
        );
        assert!(down[0].top() > harness.get_by_label("Gallery").rect().bottom());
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
    open_now(&mut harness, &folder.join("Rose.pes"));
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
    // Every tool is in the bar, two to a row, none behind another.
    let every = [
        ["Select", "Nodes"],
        ["Hand", "Running stitch"],
        ["Line", "Border"],
        ["Satin stitch", "Satin Column"],
        ["Fill stitch", "Blob Brush"],
        ["Brush", "Pen"],
        ["Curvature", "Eraser"],
        ["Scissors", "Shapes"],
        ["Repeat", "Type"],
        ["Type on a Path", "Measure"],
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
    // (An odd one out, the last, has a row to itself, at the left.)
    let last = harness.get_by_label("Eyedropper").rect();
    assert_eq!(last.left(), rows[0][0].left());
    assert!(rows[rows.len() - 1][0].bottom() <= last.top());
    let middle = (rows[0][0].left() + rows[0][1].right()) / 2.0;
    assert!((middle - tools::WIDE_IN_TWO / 2.0).abs() < 0.5, "{middle}");
    // The work area gives the bar its room.
    assert!(tab(&harness, "Rose").left() >= tools::WIDE_IN_TWO);
    let wider = tools::WIDE_IN_TWO - tools::WIDE;
    assert_eq!(harness.get_by_label("Zoom out").rect().left(), beside + wider);
    // (The last of them, the twenty-first, is under them all.)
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
        "Type on a Path",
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
    assert_eq!(app(&mut harness).tools.shown()[Tool::Run.place()], Tool::Border);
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

/// One of the buttons in a panel's head: the one so called that's in a
/// line with the panel's title, after it.
fn in_head<'a>(harness: &'a Harness<'_, App>, panel: &str, button: &'a str) -> egui_kittest::Node<'a> {
    let title = (harness.query_all_by_label(panel))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .unwrap_or_else(|| panic!("the head of {panel}"))
        .rect();
    (harness.query_all_by_label(button))
        .find(|node| {
            let at = node.rect();
            (at.center().y - title.center().y).abs() < 14.0
                && at.left() > title.right()
                && at.left() < title.left() + panels::WIDE
        })
        .unwrap_or_else(|| panic!("{button} in the head of {panel}"))
}

/// What's so called in a panel: of those there are, the first under
/// the panel's title (another panel has one so called too, further
/// down: the Sequence has an eye for each object, as the Layers has).
fn under_head<'a>(harness: &'a Harness<'_, App>, panel: &str, label: &'a str) -> egui_kittest::Node<'a> {
    let title = (harness.query_all_by_label(panel))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .unwrap_or_else(|| panic!("the head of {panel}"))
        .rect();
    (harness.query_all_by_label(label))
        .filter(|node| node.rect().top() > title.bottom())
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("{label} in {panel}"))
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
    // The mark isn't in the bar: the arrow back to the designs is the
    // first thing in it.
    assert!(harness.get_by_label("Designs").rect().left() < 24.0);

    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Untitled 2"]);
    assert_eq!(app(&mut harness).current_tab(), 1);

    open_now(&mut harness, &folder.join("Rose.pes"));
    open_now(&mut harness, &folder.join("Violet.jef"));
    harness.run_steps(3);
    assert_eq!(
        app(&mut harness).tab_names(),
        ["Untitled", "Untitled 2", "Rose", "Violet"]
    );
    assert_eq!(app(&mut harness).document().title(), "Violet");
    // A file that's open already is shown, not opened a second time.
    open_now(&mut harness, &folder.join("Rose.pes"));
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
    open_now(&mut harness, &folder.join("Rose.pes"));
    open_now(&mut harness, &folder.join("Violet.jef"));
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
    open_now(&mut harness, &folder.join("Daisy.svg"));
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    assert_eq!(app(&mut harness).current_tab(), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn export_on_the_start_screen_writes_the_design_thats_picked_there() {
    let folder = folder("home-export");
    let into = exported_from_home();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let (mut harness, files) = at_home_with_five(&folder, egui::Theme::Light);
    app(&mut harness).export_folder = |_| Some(exported_from_home());
    // In the bar, after the gallery and the designs to download.
    let (gallery, get, export) = (
        harness.get_by_label("Gallery").rect(),
        harness.get_by_label("Get designs").rect(),
        harness.get_by_label("Export").rect(),
    );
    assert!((get.left() - gallery.right() - 8.0).abs() < 0.5, "{gallery:?} {get:?}");
    assert!((export.left() - get.right() - 8.0).abs() < 0.5, "{get:?} {export:?}");
    assert!((export.center().y - gallery.center().y).abs() < 0.5);

    // Of the design that's picked: a file that isn't open is read for
    // it, and no tab is made of it.
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    harness.get_by_label("Export 1 file");
    keep(&mut harness, "home-export");
    // (While it's up, the arrows pick no other, and Enter is its own.)
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    key(&mut harness, egui::Key::Enter);
    assert_eq!(app(&mut harness).exporting(), None);
    assert!(into.join("Bluebell.dst").is_file());
    assert!(app(&mut harness).at_home());
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);

    // From the File menu, the same, of the one picked now.
    key(&mut harness, egui::Key::ArrowRight);
    harness.get_by_label("File").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Export…").click();
    harness.run_steps(4);
    key(&mut harness, egui::Key::Enter);
    assert!(into.join("Marigold.dst").is_file());

    // One that's open in a tab is written as it is there.
    open_by_card(&mut harness, "Violet");
    harness.get_by_label("Designs").click();
    settle(&mut harness);
    assert_eq!(picked_file(&mut harness), Some(files[3].clone()));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    key(&mut harness, egui::Key::Enter);
    assert!(into.join("Violet.dst").is_file());
    assert!(app(&mut harness).at_home());

    // A file that can't be read is said to be so, and nothing's shown.
    // (The one opened last comes first now, and Rose after it.)
    std::fs::write(&files[0], "#PES0001 and nothing more").unwrap();
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[0].clone()));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).exporting(), None);
    let (title, _) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "Couldn't open “Rose.pes”");
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn export_writes_the_worksheet_as_a_page_and_a_pdf_and_everything_as_one_archive() {
    let folder = folder("export-all");
    let into = exported_all();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Rose.pes"));
    harness.run_steps(2);
    app(&mut harness).export_folder = |_| Some(exported_all());
    harness.get_by_label("Export").click();
    harness.run_steps(4);

    // The worksheet's two kinds, chosen like any other and remembered.
    for tile in [".dst, Tajima · universal", ".html, Web page", ".pdf, PDF document"] {
        harness.get_by_label(tile).click();
        harness.run_steps(2);
    }
    assert_eq!(
        app(&mut harness).settings.exported(),
        ["worksheet-html", "worksheet-pdf"]
    );
    keep(&mut harness, "export-worksheet");
    harness.get_by_label("Export 2 files").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), None);
    // A page that needs nothing outside it, headed by the design's
    // name, with a row for each thread; and the same as a PDF.
    let page = std::fs::read_to_string(into.join("Rose-worksheet.html")).unwrap();
    assert!(
        page.starts_with("<!DOCTYPE html>") && page.contains("<h1>Rose</h1>"),
        "{page}"
    );
    assert!(page.contains("<div><span>Hoop</span>100 × 100 mm</div>"), "{page}");
    let stops = app(&mut harness).document().plan.blocks.len();
    assert_eq!(page.matches("<tr><td><span class=\"tick\">").count(), stops);
    let pdf = std::fs::read(into.join("Rose-worksheet.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 595.28 841.89]"));

    // Everything at once, whatever's chosen: no archive kept, the
    // window stays; one kept, where it's asked (the dialog starts in
    // the design's folder and offers its name), has every maker's
    // file, the worksheet both ways, a picture and the note.
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    app(&mut harness).export_archive = |_, _| None;
    harness.get_by_label("Export All Formats…").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    app(&mut harness).export_archive = |at, name| {
        assert!(at.is_some_and(|at| at.ends_with(format!("broidy-screens-export-all-{}", std::process::id()))));
        assert_eq!(name, "Rose.zip");
        // (Typed without its ending.)
        Some(exported_all().join("All of Rose"))
    };
    harness.get_by_label("Export All Formats…").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), None);
    assert!(app(&mut harness).notice().is_none());
    let archive = io::zip::unzip(&std::fs::read(into.join("All of Rose.zip")).unwrap()).unwrap();
    let names: Vec<&str> = archive.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "README.txt",
            "Rose.pes",
            "Rose.dst",
            "Rose.exp",
            "Rose.inf",
            "Rose.jef",
            "Rose.vp3",
            "Rose.pec",
            "Rose-worksheet.html",
            "Rose-worksheet.pdf",
            "Rose.svg",
        ]
    );
    assert!(archive.iter().all(|file| !file.bytes.is_empty()));
    assert!(formats::read(&archive[1].bytes, Format::Pes).is_ok());
    assert_eq!(archive[9].bytes, pdf);
    // Kept again where it is, it's a whole new file moved over the one
    // there was: not that one emptied and written onto, to be left cut
    // short if the app is stopped just then.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let which = || std::fs::metadata(exported_all().join("All of Rose.zip")).unwrap().ino();
        let first = which();
        harness.get_by_label("Export").click();
        harness.run_steps(4);
        harness.get_by_label("Export All Formats…").click();
        harness.run_steps(3);
        assert!(app(&mut harness).notice().is_none());
        assert_ne!(which(), first);
        assert!(io::zip::unzip(&std::fs::read(into.join("All of Rose.zip")).unwrap()).is_ok());
    }

    // Where it can't be kept, it's said why.
    app(&mut harness).export_archive = |_, _| Some(exported_all().join("none-such").join("Rose.zip"));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    harness.get_by_label("Export All Formats…").click();
    harness.run_steps(3);
    let (title, _) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "The design couldn't be exported");

    // Of a design that sews nothing, it waits.
    let mut harness = self::harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    assert!(
        harness
            .get_by_label("Export All Formats…")
            .accesskit_node()
            .is_disabled()
    );
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

/// Where the tests have Export write everything: a folder of this
/// run's own.
fn exported_all() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-exported-all-{}", std::process::id()))
}

/// Where the tests have Export Sizes keep its archive: a folder of this
/// run's own.
fn exported_sizes() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-exported-sizes-{}", std::process::id()))
}

#[test]
fn export_sizes_keeps_the_design_as_large_as_each_hoop_takes_in_one_archive() {
    let folder = folder("export-sizes");
    let into = exported_sizes();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Bluebell.svg"));
    harness.run_steps(2);
    let drawn = app(&mut harness).document().design.clone();
    app(&mut harness).export_archive = |_, _| panic!("no archive's asked for yet");
    harness.get_by_label("Export").click();
    harness.run_steps(4);

    // Before Export All Formats, in a row of the two under where the
    // files go, at the window's right.
    let (sizes, all, before, tile) = (
        harness.get_by_label("Export Sizes…").rect(),
        harness.get_by_label("Export All Formats…").rect(),
        harness.get_by_label("Choose the folder when exporting").rect(),
        harness.get_by_label(".pdf, PDF document").rect(),
    );
    assert!((sizes.center().y - all.center().y).abs() < 0.5, "{sizes:?} {all:?}");
    assert!(
        sizes.top() > before.bottom() && sizes.right() < all.left(),
        "{before:?} {sizes:?} {all:?}"
    );
    assert!((all.right() - tile.right()).abs() < 0.5, "{all:?} {tile:?}");
    harness.get_by_label("Export Sizes…").click();
    harness.run_steps(3);

    // Its panel, over Export's window: the sizes hoops come in, four to
    // a row, the three most sold chosen until another choice is made.
    harness.get_by_label("Export Sizes");
    harness.get_by_label("HOOP");
    let tiles = [
        "20 × 60 mm, 0.79 × 2.36 in",
        "70 × 70 mm, 2.76 × 2.76 in",
        "100 × 100 mm, 4 × 4 in",
        "110 × 110 mm, 4.33 × 4.33 in",
        "130 × 180 mm, 5 × 7 in",
        "140 × 200 mm, 5.51 × 7.87 in",
        "160 × 260 mm, 6 × 10 in",
        "200 × 200 mm, 8 × 8 in",
        "200 × 300 mm, 8 × 12 in",
        "240 × 360 mm, 9.45 × 14.17 in",
    ];
    let places: Vec<egui::Rect> = tiles.iter().map(|tile| harness.get_by_label(tile).rect()).collect();
    assert!((places[0].top() - places[3].top()).abs() < 0.5 && places[4].top() > places[3].bottom());
    assert!((places[1].left() - places[0].right() - 10.0).abs() < 0.5, "{places:?}");
    assert!((places[8].left() - places[0].left()).abs() < 0.5, "{places:?}");
    let chosen: Vec<bool> = tiles.iter().map(|tile| exports(&harness, tile)).collect();
    assert_eq!(
        chosen,
        [false, false, true, false, true, false, true, false, false, false]
    );
    let hoops = |harness: &mut Harness<'_, App>| -> Vec<(f64, f64)> {
        let sizes = app(harness).settings.sizes_exported();
        sizes.iter().map(|hoop| (hoop.width, hoop.height)).collect()
    };
    assert_eq!(hoops(&mut harness), [(100.0, 100.0), (130.0, 180.0), (160.0, 260.0)]);

    // Each size chosen is worked out, off to one side: until they all
    // are, the button waits. Then each has a row saying how large the
    // design is in it, how many times what was drawn, and its stitches.
    harness.get_by_label("One .zip, with a folder for each size.");
    until(&mut harness, "the sizes to be worked out", |harness| {
        can(harness, "Export 3 sizes")
    });
    assert_eq!(harness.query_all_by_label_contains("% · ").count(), 3);
    assert_eq!(harness.query_all_by_label("Working out…").count(), 0);
    keep(&mut harness, "export-sizes");

    // A press chooses a hoop, another leaves it: remembered.
    for tile in [tiles[6], tiles[1]] {
        harness.get_by_label(tile).click();
        harness.run_steps(2);
    }
    assert_eq!(hoops(&mut harness), [(70.0, 70.0), (100.0, 100.0), (130.0, 180.0)]);
    assert!(exports(&harness, tiles[1]) && !exports(&harness, tiles[6]));
    until(&mut harness, "the size added to be worked out", |harness| {
        can(harness, "Export 3 sizes")
    });
    assert_eq!(harness.query_all_by_label_contains("% · ").count(), 3);

    // With nowhere chosen to keep the archive, the panel stays; kept,
    // where it's asked (the dialog starts in the design's folder and
    // offers the design's name with "sizes"), it's put away with
    // Export's window.
    app(&mut harness).export_archive = |_, _| None;
    harness.get_by_label("Export 3 sizes").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    harness.get_by_label("Export 3 sizes");
    app(&mut harness).export_archive = |at, name| {
        assert!(at.is_some_and(|at| at.ends_with(format!("broidy-screens-export-sizes-{}", std::process::id()))));
        assert_eq!(name, "Bluebell-sizes.zip");
        Some(exported_sizes().join("Bluebell-sizes.zip"))
    };
    harness.get_by_label("Export 3 sizes").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), None);
    assert!(app(&mut harness).notice().is_none());

    // In the archive: a note, and a folder for each size with every
    // maker's file, the worksheet both ways, a picture of the stitches
    // and the preview.
    let archive = io::zip::unzip(&std::fs::read(into.join("Bluebell-sizes.zip")).unwrap()).unwrap();
    let names: Vec<&str> = archive.iter().map(|file| file.name.as_str()).collect();
    let mut expected = vec!["README.txt".to_string()];
    let folders = [
        ("70x70mm", "Bluebell-70x70mm", 70.0, 70.0),
        ("4x4_100x100mm", "Bluebell-4x4", 100.0, 100.0),
        ("5x7_130x180mm", "Bluebell-5x7", 130.0, 180.0),
    ];
    for (folder, stem, ..) in folders {
        expected.push(format!("{folder}/README.txt"));
        for ending in [
            ".pes",
            ".dst",
            ".exp",
            ".inf",
            ".jef",
            ".vp3",
            ".pec",
            "-worksheet.html",
            "-worksheet.pdf",
            ".svg",
            ".png",
        ] {
            expected.push(format!("{folder}/{stem}{ending}"));
        }
    }
    assert_eq!(names, expected);
    assert!(archive.iter().all(|file| !file.bytes.is_empty()));
    // Each machine's file is the design as large as its hoop takes,
    // with 2 mm to the hoop's edge (the flower is taller than wide:
    // upright in them all), and more stitches the larger it is.
    let mut stitches = Vec::new();
    for (folder, stem, wide, tall) in folders {
        let file = (archive.iter())
            .find(|file| file.name == format!("{folder}/{stem}.pes"))
            .unwrap();
        let sewn = formats::read(&file.bytes, Format::Pes).unwrap().stats();
        let (across, down) = (sewn.bounds.width(), sewn.bounds.height());
        assert!(across <= wide - 3.8 && down <= tall - 3.8, "{folder}: {across} {down}");
        assert!(across > wide - 5.0 || down > tall - 5.0, "{folder}: {across} {down}");
        stitches.push(sewn.stitches);
        let picture = (archive.iter())
            .find(|file| file.name == format!("{folder}/{stem}.png"))
            .unwrap();
        assert!(picture.bytes.starts_with(b"\x89PNG"));
    }
    assert!(stitches[0] < stitches[1] && stitches[1] < stitches[2], "{stitches:?}");
    let note = String::from_utf8(archive[0].bytes.clone()).unwrap();
    assert!(
        note.starts_with("Bluebell\n\nIn 3 sizes, each in a folder of its own."),
        "{note}"
    );
    // The design that's open is as it was.
    assert!(app(&mut harness).document().design == drawn);
    assert!(!app(&mut harness).document().unsaved());
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

/// Where the tests have Export write from the start screen: a folder
/// of this run's own.
fn exported_from_home() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-exported-home-{}", std::process::id()))
}

/// Where they have it write from the work area: another.
fn exported_to() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-exported-{}", std::process::id()))
}

/// A kind of file's tile in Export's window is chosen.
fn exports(harness: &Harness<'_, App>, tile: &str) -> bool {
    harness.get_by_label(tile).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn export_is_in_the_file_menu_and_in_the_bar_and_shows_the_kinds_of_file() {
    let folder = folder("export-window");
    for (theme, name) in [(egui::Theme::Light, "export"), (egui::Theme::Dark, "export-dark")] {
        let mut harness = harness(theme, MenuBar::InWindow);
        harness.run_steps(2);
        open_now(&mut harness, &folder.join("Rose.pes"));
        harness.run_steps(2);
        assert_eq!(app(&mut harness).exporting(), None);
        // From the File menu, after Save as…
        harness.get_by_label("File").click();
        harness.run_steps(4);
        let (save_as, export) = (
            harness.get_by_label_contains("Save as…").rect(),
            harness.get_by_label_contains("Export…").rect(),
        );
        assert!(save_as.bottom() <= export.top(), "{save_as:?} {export:?}");
        harness.get_by_label_contains("Export…").click();
        harness.run_steps(4);
        assert_eq!(app(&mut harness).exporting(), Some(false));
        // Which design it is, after the window's name and before its
        // close button.
        let close = harness.get_by_label("Close").rect();
        let named = (harness.query_all_by_label("Rose"))
            .map(|name| name.rect())
            .find(|name| (name.center().y - close.center().y).abs() < 6.0)
            .expect("the design's name in the window's head");
        assert!(
            named.right() < close.left() && named.left() > close.left() - 520.0,
            "{named:?}"
        );

        // The kinds of file under what they're for, four to a row: a
        // DST chosen until another is.
        for said in [
            "MACHINE FILE",
            "IMAGE",
            "ARTWORK",
            "PRODUCTION WORKSHEET",
            "Destination",
            "Your selection is remembered.",
            "Export Sizes…",
            "Export All Formats…",
        ] {
            harness.get_by_label(said);
        }
        let tiles = [
            ".dst, Tajima · universal",
            ".exp, Melco",
            ".exp + .inf, Bernina EXP",
            ".pes, Brother · Baby Lock",
            ".pec, Brother · older",
            ".jef, Janome · Elna",
            ".vp3, Husqvarna · Pfaff",
            ".pen, Brother Skitch",
            ".png, Transparent preview",
            ".svg, Broidy design",
            ".html, Web page",
            ".pdf, PDF document",
        ];
        let places: Vec<egui::Rect> = tiles.iter().map(|tile| harness.get_by_label(tile).rect()).collect();
        assert!((places[0].top() - places[3].top()).abs() < 0.5 && places[4].top() > places[3].bottom());
        assert!((places[1].left() - places[0].right() - 10.0).abs() < 0.5, "{places:?}");
        assert!((places[4].left() - places[0].left()).abs() < 0.5, "{places:?}");
        // (The picture, the drawing and the worksheet's two share a
        // row, each under its own name.)
        // (The machines' fill two rows.)
        assert!((places[7].right() - places[3].right()).abs() < 0.5, "{places:?}");
        assert!((places[7].top() - places[4].top()).abs() < 0.5, "{places:?}");
        assert!(places[8].top() > places[7].bottom());
        for pair in places[8..].windows(2) {
            assert!((pair[1].left() - pair[0].right() - 10.0).abs() < 0.5, "{places:?}");
            assert!((pair[1].top() - pair[0].top()).abs() < 0.5, "{places:?}");
        }
        assert!((places[11].right() - places[3].right()).abs() < 0.5, "{places:?}");
        let (artwork, worksheet) = (
            harness.get_by_label("ARTWORK").rect(),
            harness.get_by_label("PRODUCTION WORKSHEET").rect(),
        );
        assert!((artwork.left() - places[9].left()).abs() < 0.5 && (worksheet.left() - places[10].left()).abs() < 0.5);
        let chosen: Vec<bool> = tiles.iter().map(|tile| exports(&harness, tile)).collect();
        assert_eq!(chosen.iter().filter(|chosen| **chosen).count(), 1);
        assert!(chosen[0]);
        harness.get_by_label("Export 1 file");

        // A press chooses a kind, another leaves it: the button says
        // how many files that makes (a BERNINA's are two), and the
        // choice is remembered.
        for tile in [tiles[2], tiles[3], tiles[8]] {
            harness.get_by_label(tile).click();
            harness.run_steps(2);
        }
        harness.get_by_label("Export 5 files");
        assert_eq!(app(&mut harness).settings.exported(), ["dst", "exp+inf", "pes", "png"]);
        keep(&mut harness, name);
        harness.get_by_label(tiles[0]).click();
        harness.run_steps(2);
        assert!(!exports(&harness, tiles[0]) && exports(&harness, tiles[3]));
        harness.get_by_label("Export 4 files");

        // Escape puts it away, and so does its close button; the bar's
        // button, beside Save, brings it back as it was left, and so
        // does its key, which the button says to hover for and the
        // menu beside its name.
        key(&mut harness, egui::Key::Escape);
        assert_eq!(app(&mut harness).exporting(), None);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
        harness.run_steps(4);
        assert_eq!(app(&mut harness).exporting(), Some(false));
        harness.get_by_label("Export 4 files");
        key(&mut harness, egui::Key::Escape);
        harness.get_by_label("Export").click();
        harness.run_steps(4);
        harness.get_by_label("Export 4 files");
        harness.get_by_label("Close").click();
        harness.run_steps(2);
        assert_eq!(app(&mut harness).exporting(), None);

        // A design previewed on a fabric has it behind its picture.
        let mut woven = flower("Woven", Color::rgb(0xC8, 0x10, 0x2E));
        woven.view.weave = Some(Weave::Jersey);
        std::fs::write(folder.join("Woven.svg"), io::design_to_svg(&woven)).unwrap();
        open_now(&mut harness, &folder.join("Woven.svg"));
        harness.run_steps(2);
        harness.get_by_label("Export").click();
        harness.run_steps(4);
        harness.get_by_label(".png, Preview on its fabric");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn export_writes_the_kinds_chosen_into_the_folder_asked_for() {
    let folder = folder("export-files");
    let into = exported_to();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Rose.pes"));
    harness.run_steps(2);
    for kind in ["exp+inf", "png", "svg"] {
        app(&mut harness).settings.exports(kind, true);
    }
    app(&mut harness).export_archive = |_, _| panic!("no archive's asked for");
    harness.get_by_label("Export").click();
    harness.run_steps(4);

    // No folder chosen: nothing's written, and the window stays.
    app(&mut harness).export_folder = |_| None;
    harness.get_by_label("Export 5 files").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    assert_eq!(std::fs::read_dir(&into).unwrap().count(), 0);

    // A folder chosen (the dialog starts in the design's own): each
    // file by the design's name, and the window's put away.
    app(&mut harness).export_folder = |at| {
        assert!(at.is_some_and(|at| at.ends_with(format!("broidy-screens-export-files-{}", std::process::id()))));
        Some(exported_to())
    };
    harness.get_by_label("Export 5 files").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), None);
    assert!(app(&mut harness).notice().is_none());
    let mut written: Vec<String> = (std::fs::read_dir(&into).unwrap())
        .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    written.sort();
    assert_eq!(written, ["Rose.dst", "Rose.exp", "Rose.inf", "Rose.png", "Rose.svg"]);
    // What a machine reads sews what the design does; the picture is a
    // PNG; and the drawing opens as the design.
    let read = formats::read(&std::fs::read(into.join("Rose.dst")).unwrap(), Format::Dst);
    assert!(read.is_ok_and(|read| read.stats().stitches > 100));
    assert!(std::fs::read(into.join("Rose.png")).unwrap().starts_with(b"\x89PNG"));
    let drawing = broidy_desktop::document::Document::open(&into.join("Rose.svg")).ok();
    let drawn = drawing.map(|(drawing, _)| drawing.design.objects.len());
    assert_eq!(drawn, Some(app(&mut harness).document().design.objects.len()));

    // Into a folder that has some of them already, it asks first, by
    // their names; Escape and Cancel leave them and the window.
    std::fs::remove_file(into.join("Rose.inf")).unwrap();
    std::fs::remove_file(into.join("Rose.svg")).unwrap();
    std::fs::write(into.join("Rose.dst"), "an older one").unwrap();
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    key(&mut harness, egui::Key::Enter);
    assert_eq!(app(&mut harness).exporting(), Some(true));
    harness.get_by_label("Replace 3 files?");
    harness.get_by_label_contains("already has Rose.dst, Rose.exp, Rose.png.");
    keep(&mut harness, "export-replace");
    key(&mut harness, egui::Key::Escape);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    assert_eq!(std::fs::read(into.join("Rose.dst")).unwrap(), b"an older one");
    assert!(!into.join("Rose.svg").exists());
    harness.get_by_label("Export 5 files").click();
    harness.run_steps(3);
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    assert_eq!(std::fs::read(into.join("Rose.dst")).unwrap(), b"an older one");
    // Replace writes them all.
    harness.get_by_label("Export 5 files").click();
    harness.run_steps(3);
    harness.get_by_label("Replace").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).exporting(), None);
    assert_ne!(std::fs::read(into.join("Rose.dst")).unwrap(), b"an older one");
    assert!(into.join("Rose.svg").is_file() && into.join("Rose.inf").is_file());

    // Where they can't be written, it's said why.
    app(&mut harness).export_folder = |_| Some(exported_to().join("none-such"));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    key(&mut harness, egui::Key::Enter);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "The design couldn't be exported");
    assert_eq!(lines.len(), 1);
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

/// Where the test of a design too many-threaded for some files has
/// Export write: a folder of this run's own.
fn exported_many() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-exported-many-{}", std::process::id()))
}

#[test]
fn export_leaves_out_a_machines_file_that_cant_hold_the_design_and_says_why() {
    let folder = folder("export-many");
    let into = exported_many();
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir_all(&into).unwrap();
    // 260 threads, one after another: more than a Brother file (256)
    // or a VP3 (255) lists.
    let mut many = Design::new("Many");
    for k in 0..260 {
        let (x, y) = (f64::from(k % 20) * 3.0 - 30.0, f64::from(k / 20) * 6.0 - 40.0);
        many.add(Object::new(
            Outline::line(pt(x, y), pt(x, y + 4.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb((k % 256) as u8, (k / 256) as u8 * 200, 60),
        ));
    }
    std::fs::write(folder.join("Many.svg"), io::design_to_svg(&many)).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Many.svg"));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().plan.blocks.len(), 260);
    for kind in ["pes", "vp3"] {
        app(&mut harness).settings.exports(kind, true);
    }
    app(&mut harness).export_folder = |_| Some(exported_many());
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    harness.get_by_label("Export 3 files").click();
    harness.run_steps(3);
    // The one that holds it is written, whole; the two that can't
    // aren't, and it's said of each, with why.
    assert_eq!(app(&mut harness).exporting(), None);
    let written: Vec<String> = (std::fs::read_dir(&into).unwrap())
        .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(written, ["Many.dst"]);
    let read = formats::read(&std::fs::read(into.join("Many.dst")).unwrap(), Format::Dst).unwrap();
    assert_eq!(read.blocks.len(), 260);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "Some files weren't exported");
    let why = "the design has 260 threads (a stop counts as one more), and this kind of file holds";
    assert_eq!(
        lines,
        [
            format!("Many.pes: {why} 256 at most."),
            format!("Many.vp3: {why} 255 at most."),
        ]
    );
    keep(&mut harness, "export-left-out");
    key(&mut harness, egui::Key::Enter);
    assert!(app(&mut harness).notice().is_none());

    // Nothing chosen but what can't hold it: nothing's written, and
    // the design is said not to have been exported.
    std::fs::remove_file(into.join("Many.dst")).unwrap();
    app(&mut harness).settings.exports("dst", false);
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    harness.get_by_label("Export 2 files").click();
    harness.run_steps(3);
    assert_eq!(std::fs::read_dir(&into).unwrap().count(), 0);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!((title, lines.len()), ("The design couldn't be exported", 2));
    key(&mut harness, egui::Key::Enter);

    // Everything at once has the files that hold it, and its note
    // says which were left out.
    app(&mut harness).export_archive = |_, _| Some(exported_many().join("Many.zip"));
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    harness.get_by_label("Export All Formats…").click();
    harness.run_steps(3);
    assert!(app(&mut harness).notice().is_none());
    let archive = io::zip::unzip(&std::fs::read(into.join("Many.zip")).unwrap()).unwrap();
    let names: Vec<&str> = archive.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "README.txt",
            "Many.dst",
            "Many.exp",
            "Many.inf",
            "Many.jef",
            "Many-worksheet.html",
            "Many-worksheet.pdf",
            "Many.svg",
        ]
    );
    let note = String::from_utf8(archive[0].bytes.clone()).unwrap();
    assert!(note.contains("Left out, as the design doesn't fit them"), "{note}");
    assert!(note.contains("Many.pes  The design has 260 threads"), "{note}");

    // In another language, it's said in it.
    let portuguese = broidy_desktop::words::Language::Portuguese.words();
    let said = portuguese.too_many_threads("Many.pes", 260, 256);
    assert_eq!(
        said,
        "Many.pes: o design tem 260 linhas (uma parada conta como mais uma), e este tipo de arquivo comporta no máximo 256."
    );
    std::fs::remove_dir_all(into).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn export_waits_for_something_drawn_and_for_the_work_area() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    app(&mut harness).export_folder = |_| panic!("nothing's exported of nothing");
    // Of a design with nothing sewn there's nothing to write: the
    // button can't be pressed, and Enter does nothing.
    // (The panels say so too, of their own.)
    let said = harness.query_all_by_label("Nothing drawn yet.").count();
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    assert_eq!(harness.query_all_by_label("Nothing drawn yet.").count(), said + 1);
    assert!(harness.get_by_label("Export 1 file").accesskit_node().is_disabled());
    key(&mut harness, egui::Key::Enter);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    // With no kind chosen, either.
    harness.get_by_label(".dst, Tajima · universal").click();
    harness.run_steps(2);
    assert!(harness.get_by_label("Export 0 files").accesskit_node().is_disabled());
    key(&mut harness, egui::Key::Escape);
    assert_eq!(app(&mut harness).exporting(), None);

    // On the start screen it's the same of the design picked there,
    // from the bar's button and from the menu.
    harness.get_by_label("Designs").click();
    harness.run_steps(3);
    assert!(app(&mut harness).at_home());
    harness.get_by_label("Export").click();
    harness.run_steps(4);
    assert!(harness.get_by_label("Export 0 files").accesskit_node().is_disabled());
    key(&mut harness, egui::Key::Escape);
    harness.get_by_label("File").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Export…").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    key(&mut harness, egui::Key::Enter);
    assert_eq!(app(&mut harness).exporting(), Some(false));
    key(&mut harness, egui::Key::Escape);

    // With no design there, the button waits and the menu does nothing.
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    harness.run_steps(3);
    app(&mut harness).export_folder = |_| panic!("nothing's exported of nothing");
    assert!(harness.get_by_label("Export").accesskit_node().is_disabled());
    harness.get_by_label("File").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Export…").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).exporting(), None);
}

#[test]
fn the_file_menu_lists_its_commands_and_the_files_opened_lately() {
    let folder = folder("menu");
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Violet.jef"));
    harness.run_steps(2);
    harness.get_by_label("File").click();
    harness.run_steps(4);
    keep(&mut harness, "file-menu");
    // (An item's name is said with its keys after it.)
    for name in ["Open…", "Open Recent", "Save as…", "Export…"] {
        assert_eq!(harness.query_all_by_label_contains(name).count(), 1, "{name}");
    }
    // Three more are in the bar as well; New is here alone.
    for name in ["Gallery", "Save", "Export"] {
        assert!(harness.query_all_by_label_contains(name).count() >= 2, "{name}");
    }
    assert_eq!(
        harness.query_all_by_label_contains("New").count(),
        2,
        "New, and the tabs' New design"
    );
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
        // (The folders down the side are opened as far as the one that's
        // showing by the names its path has. Windows gives the tests a
        // folder whose path has a name cut short, RUNNER~1, that no
        // folder is listed by: there the one inside it isn't looked for.)
        if cfg!(windows) && name == "Patches" {
            continue;
        }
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
    open_now(&mut harness, &folder.join("Rose.pes"));
    open_now(&mut harness, &folder.join("Torn.pes"));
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

/// A file that's slow to come (one kept somewhere else, fetched when
/// it's read) doesn't hold the window up: it's read apart, said to be
/// on its way over the rest of the window, and opened when it's there;
/// or given up on, and then it isn't opened.
#[cfg(unix)]
#[test]
fn a_file_thats_slow_to_come_is_opened_without_holding_the_window_up() {
    use std::io::Write as _;
    use std::time::{Duration, Instant};
    let folder = std::env::temp_dir().join(format!("broidy-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A file that gives nothing until it's written to, and is read to
    // its end once whoever writes is done: as one that's being fetched.
    let slow = |name: &str| {
        let file = folder.join(name);
        let made = std::process::Command::new("mkfifo").arg(&file).status().unwrap();
        assert!(made.success());
        file
    };
    let comes = |file: &std::path::Path, bytes: &[u8]| {
        let mut to = std::fs::OpenOptions::new().write(true).open(file).unwrap();
        to.write_all(bytes).unwrap();
    };
    // Steps taken until something's so, or for a few seconds.
    fn until(harness: &mut Harness<'_, App>, so: impl Fn(&mut Harness<'_, App>) -> bool) -> bool {
        for _ in 0..300 {
            harness.run_steps(1);
            if so(harness) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    shape(&mut harness, "rectangle");
    let design = io::design_to_svg(&app(&mut harness).document().design);
    let was = app(&mut harness).document().title();

    // Asked for, the window goes on without it. (Were it read here, it
    // would never come: so it's let through after a while, to be seen
    // to have held the window up.)
    let cloud = slow("Cloud.svg");
    let (asked, waited) = std::sync::mpsc::channel::<()>();
    let stuck = cloud.clone();
    std::thread::spawn(move || {
        if waited.recv_timeout(Duration::from_secs(20)).is_err() {
            drop(std::fs::OpenOptions::new().write(true).open(stuck));
        }
    });
    let began = Instant::now();
    app(&mut harness).open(&cloud);
    let took = began.elapsed();
    let _ = asked.send(());
    assert!(took < Duration::from_secs(5), "the window was held up for {took:?}");
    harness.run_steps(2);
    assert_eq!(app(&mut harness).opening(), ["Cloud.svg"]);
    assert!(harness.query_by_label("Opening “Cloud.svg”…").is_some());
    assert_eq!(app(&mut harness).document().title(), was);
    keep(&mut harness, "opening");
    // It's there: opened, in a tab of its own, with nothing more said.
    comes(&cloud, design.as_bytes());
    assert!(until(&mut harness, |harness| app(harness).opening().is_empty()));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().title(), "Cloud");
    assert_eq!(app(&mut harness).document().design.objects.len(), 1);
    assert!(harness.query_by_label("Opening “Cloud.svg”…").is_none());
    assert_eq!(app(&mut harness).notice(), None);

    // One given up on isn't opened when it comes.
    let other = slow("Other.svg");
    app(&mut harness).open(&other);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).opening(), ["Other.svg"]);
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert!(app(&mut harness).opening().is_empty());
    assert!(harness.query_by_label("Opening “Other.svg”…").is_none());
    comes(&other, design.as_bytes());
    std::thread::sleep(Duration::from_millis(50));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().title(), "Cloud");

    // And one that comes but can't be read is said not to have opened.
    let torn = slow("Torn.svg");
    app(&mut harness).open(&torn);
    harness.run_steps(2);
    comes(&torn, b"not a drawing");
    assert!(until(&mut harness, |harness| app(harness).notice().is_some()));
    let (title, _) = app(&mut harness).notice().unwrap();
    assert_eq!(title, "Couldn't open “Torn.svg”");
    assert_eq!(app(&mut harness).document().title(), "Cloud");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A folder with a file in it that's slow to come doesn't hold the
/// window up either: the gallery says it's reading the folder, and
/// shows its files once they're told apart.
#[cfg(unix)]
#[test]
fn a_folder_with_a_file_thats_slow_to_come_is_listed_without_waiting_for_it() {
    use std::time::{Duration, Instant};
    let folder = std::env::temp_dir().join(format!("broidy-slow-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    shape(&mut harness, "rectangle");
    let design = io::design_to_svg(&app(&mut harness).document().design);
    // A design that's there, and beside it a file that gives nothing
    // until it's written to: as one that's being fetched. A folder is
    // listed by its files' names, not by what's in them, so the list
    // doesn't wait for it.
    std::fs::write(folder.join("Here.svg"), &design).unwrap();
    let slow = folder.join("Slow.svg");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&slow)
            .status()
            .unwrap()
            .success()
    );
    // (Were it read, it would never come: it's let through after a
    // while, to be seen to have held the list up.)
    let (asked, waited) = std::sync::mpsc::channel::<()>();
    let stuck = slow.clone();
    std::thread::spawn(move || {
        if waited.recv_timeout(Duration::from_secs(20)).is_err() {
            drop(std::fs::OpenOptions::new().write(true).open(stuck));
        }
    });
    let ctx = harness.ctx.clone();
    let began = Instant::now();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    for _ in 0..300 {
        harness.run_steps(1);
        if !app(&mut harness).gallery_mut().unwrap().is_listing() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    harness.run_steps(2);
    let took = began.elapsed();
    let _ = asked.send(());
    assert!(took < Duration::from_secs(5), "the list was held up for {took:?}");
    // The folder's designs are there, and the slow file still hasn't come.
    assert!(!app(&mut harness).gallery_mut().unwrap().is_listing());
    assert!(harness.query_by_label("Here.svg").is_some());
    keep(&mut harness, "gallery-listed");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_design_is_saved_to_its_file_and_listed_as_opened_lately() {
    let folder = folder("saved");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Marigold.dst"));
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
    // It's named as a new object of its stitch is, and its row in the
    // Layers panel says so.
    assert_eq!(there[1].name, "Border 1");
    harness.run_steps(1);
    under_head(&harness, "Layers", "Border 1");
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
fn a_border_picked_is_taken_away_by_delete_as_by_the_bars_button() {
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "circle");
    app(&mut harness).tools.take(Tool::Border);
    click_at(&mut harness, 0.0, 0.0);
    let border = objects(&mut harness)[1].id;
    assert_eq!(picked(&mut harness), [border]);

    // Just sewn, with the Border tool still in hand: Delete takes it away,
    // and what it went round stays.
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    let left: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    assert_eq!(left, [id]);

    // Picked again with the arrow, Backspace (a Mac's delete) does it too.
    click_at(&mut harness, 0.0, 0.0);
    let border = objects(&mut harness)[1].id;
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let edge = objects(&mut harness)[1].path.tight_bounds();
    click_at(&mut harness, edge.max.x, edge.center().y);
    assert_eq!(picked(&mut harness), [border]);
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(2);
    let left: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    assert_eq!(left, [id]);

    // Picked by its row in the Layers panel (a border's line is thin to
    // click on the cloth), Delete takes it away as well.
    app(&mut harness).tools.take(Tool::Border);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, 0.0);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let border = objects(&mut harness)[1].clone();
    click_at(&mut harness, 45.0, 45.0);
    assert!(picked(&mut harness).is_empty());
    // (Its row is the one over the circle's.)
    let under = under_head(&harness, "Layers", "Fill 1").rect();
    let row = under.center() - egui::vec2(0.0, under.height());
    click_with(&mut harness, row, egui::Modifiers::NONE);
    assert_eq!(picked(&mut harness), [border.id]);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    let left: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    assert_eq!(left, [id]);

    // With Nodes in hand, its nodes show as it's picked; with none of
    // them picked, Delete takes the whole of it away, as the bar's
    // button does with the arrow.
    app(&mut harness).tools.take(Tool::Border);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, 0.0);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let border = objects(&mut harness)[1].id;
    assert_eq!(picked(&mut harness), [border]);
    harness.get_by_label("Nodes").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    let left: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    assert_eq!(left, [id]);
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
fn the_pen_goes_on_with_the_line_picked_from_either_of_its_ends() {
    let mut harness = at_work(Tool::Pen);
    let ends = |harness: &mut Harness<'_, App>| {
        let made = objects(harness);
        assert_eq!(made.len(), 1);
        let line = &made[0].path.subpaths[0];
        let last = line.segments.last().expect("a segment").end();
        (
            made[0].id,
            line.segments.len(),
            (line.start.x, line.start.y),
            (last.x, last.y),
        )
    };
    let near = |(x, y): (f64, f64), (to_x, to_y): (f64, f64)| (x - to_x).hypot(y - to_y) < 0.5;
    click_at(&mut harness, -30.0, 0.0);
    click_at(&mut harness, -10.0, -10.0);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let (id, segments, ..) = ends(&mut harness);
    assert_eq!((segments, picked(&mut harness)), (1, vec![id]));
    let name = objects(&mut harness)[0].name.clone();
    keep(&mut harness, "pen-line-picked");

    // Pressed on its last point, the line picked is taken up again: the
    // points placed next go on from there, and finished, it's the same
    // line, longer, still picked. One change.
    click_at(&mut harness, -10.0, -10.0);
    harness.get_by_label("Finish");
    click_at(&mut harness, 10.0, 0.0);
    keep(&mut harness, "pen-going-on");
    assert_eq!(ends(&mut harness).1, 1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let (again, segments, start, end) = ends(&mut harness);
    assert_eq!((again, segments), (id, 2));
    assert!(near(start, (-30.0, 0.0)) && near(end, (10.0, 0.0)), "{start:?} {end:?}");
    assert_eq!(objects(&mut harness)[0].name, name);
    assert!(matches!(objects(&mut harness)[0].stitch, Stitch::Run(_)));
    assert_eq!(picked(&mut harness), [id]);

    // Pressed on its first, it goes on from there, the line turned
    // round: what was its start is its end.
    click_at(&mut harness, -30.0, 0.0);
    click_at(&mut harness, -30.0, 20.0);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let (_, segments, start, end) = ends(&mut harness);
    assert_eq!(segments, 3);
    assert!(
        near(start, (10.0, 0.0)) && near(end, (-30.0, 20.0)),
        "{start:?} {end:?}"
    );

    // Gone on with and closed on its first point, it's a shape, filled,
    // as a line placed and closed is, and named for it.
    click_at(&mut harness, -30.0, 20.0);
    click_at(&mut harness, 10.0, 20.0);
    click_at(&mut harness, 10.0, 0.0);
    let shape = &objects(&mut harness)[0];
    assert_eq!(shape.id, id);
    assert!(shape.path.subpaths[0].closed && matches!(shape.stitch, Stitch::Fill(_)));
    assert!((shape.area().area() - 1000.0).abs() < 10.0, "{}", shape.area().area());
    assert_ne!(shape.name, name);
    keep(&mut harness, "pen-closed-going-on");
    // Each going on was one change.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(ends(&mut harness).1, 3);
    assert_eq!(objects(&mut harness)[0].name, name);

    // Taken up and its point taken back at once, nothing's gone on with:
    // the line is as it was.
    let before = objects(&mut harness);
    assert_eq!(picked(&mut harness), [id]);
    click_at(&mut harness, -30.0, 20.0);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(harness.query_by_label("Finish").is_none());
    assert_eq!(objects(&mut harness), before);
    // And a press away from its ends begins a line of its own, as ever.
    click_at(&mut harness, 30.0, 30.0);
    click_at(&mut harness, 40.0, 30.0);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
}

#[test]
fn whats_being_placed_or_typed_is_finished_before_its_design_is_saved_or_its_tab_closed() {
    let folder = folder("placing-saved");
    let read = |file: &std::path::Path| {
        let (saved, _) = broidy_desktop::document::Document::open(file).expect("the design");
        saved.design.objects
    };
    // A line being placed with the Pen, not ended yet: Save ends it,
    // and it's in the file.
    let mut harness = at_work(Tool::Pen);
    for (x, y) in [(-25.0, -20.0), (0.0, -30.0), (25.0, -20.0)] {
        click_at(&mut harness, x, y);
    }
    assert!(objects(&mut harness).is_empty());
    let file = folder.join("Line.svg");
    assert!(app(&mut harness).save(&file));
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(read(&file).len(), 1);
    assert!(!app(&mut harness).document().unsaved());
    // (And it's no longer being placed: Enter adds no other.)
    key(&mut harness, egui::Key::Enter);
    assert_eq!(objects(&mut harness).len(), 1);

    // Another begun on the design as it's saved: its tab isn't closed
    // with the line gone, but asks, and Save keeps it.
    for (x, y) in [(-25.0, 20.0), (25.0, 20.0)] {
        click_at(&mut harness, x, y);
    }
    assert!(!app(&mut harness).document().unsaved());
    let showing = app(&mut harness).current_tab();
    app(&mut harness).close_tab(showing);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).asking_to_save().as_deref(), Some("Line"));
    assert_eq!(objects(&mut harness).len(), 2);
    harness.get_by_label("Save the changes to “Line”?");
    // (Save, with Enter.)
    key(&mut harness, egui::Key::Enter);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).asking_to_save(), None);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    assert_eq!(read(&file).len(), 2);

    // A curve through points, a column between two sides and words
    // being typed are each ended the same.
    let made = |tool: Tool, begin: &dyn Fn(&mut Harness<'_, App>)| {
        let mut harness = at_work(tool);
        begin(&mut harness);
        assert!(objects(&mut harness).is_empty(), "{tool:?}");
        let file = folder.join(format!("{tool:?}.svg"));
        assert!(app(&mut harness).save(&file));
        assert_eq!(read(&file).len(), 1, "{tool:?}");
        assert!(!app(&mut harness).document().unsaved(), "{tool:?}");
    };
    made(Tool::Curvature, &|harness| {
        for (x, y) in [(-20.0, -10.0), (0.0, -30.0), (20.0, -10.0)] {
            click_at(harness, x, y);
        }
    });
    made(Tool::SatinColumn, &|harness| {
        for (x, y) in [(-25.0, 20.0), (-25.0, 26.0), (0.0, 20.0), (0.0, 26.0)] {
            click_at(harness, x, y);
        }
    });
    made(Tool::Type, &|harness| {
        click_at(harness, 5.0, -10.0);
        harness.run_steps(2);
        harness.event(egui::Event::Text("Oi".into()));
        harness.run_steps(2);
    });

    // Nothing being placed, nothing's changed by Save: a design saved
    // again is as it was, with nothing to take back.
    let mut harness = at_work(Tool::Pen);
    assert!(app(&mut harness).save(&folder.join("Empty.svg")));
    assert!(objects(&mut harness).is_empty());
    std::fs::remove_dir_all(folder).unwrap();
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
fn shapes_for_patches_are_downloaded_shields_to_fill_and_round_badges_with_their_words_on_arcs() {
    let mut harness = shape_gallery(egui::Theme::Light);
    app(&mut harness).shape_source = Source::Handed(catalog());
    harness.get_by_label("Get shapes").click();
    harness.run_steps(3);
    let seek = |harness: &mut Harness<'_, App>, word: &str| {
        field(harness).click();
        harness.run_steps(2);
        field(harness).type_text(word);
        harness.run_steps(3);
    };

    // The shields, six of them, and the round badges, with a circle
    // within and words over the top (and of the second, round the
    // bottom too).
    seek(&mut harness, "shield");
    for number in 1..=6 {
        assert!(can(&harness, &format!("Shield {number}, Download")));
    }
    keep(&mut harness, "shape-catalog-shields");
    harness.get_by_label("Shield 1, Download").click();
    harness.run_steps(3);
    harness.get_by_label("Clear").click();
    harness.run_steps(3);
    seek(&mut harness, "round");
    assert!(can(&harness, "Round badge 1, Download"));
    keep(&mut harness, "shape-catalog-round-badges");
    harness.get_by_label("Round badge 2, Download").click();
    harness.run_steps(3);
    let downloaded = app(&mut harness).settings.downloaded_shapes.clone();
    let ids: Vec<&str> = downloaded.iter().map(|shape| shape.id.as_str()).collect();
    assert_eq!(ids, ["round-badge-2", "shield-1"]);
    // (Kept from one day to the next with what's within it.)
    let kept = serde_json::to_string(&downloaded).unwrap();
    assert!(kept.contains(r#""emblem":{"line":"#) && kept.contains(r#"{"kind":"words","radius":-0.44,"height":0.09}"#));
    let badge = downloaded[0].item();
    assert_eq!(badge.emblem.as_ref().map(|emblem| emblem.parts.len()), Some(3));
    assert!(badge.outline.len() > 30 && downloaded[1].item().emblem.is_none());
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    keep(&mut harness, "shape-gallery-patches");

    // A shield is a shape as any other: filled, two fifths of the hoop
    // down its longer side.
    harness.get_by_label("Shield 1").click();
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    assert!(matches!(drawn[0].stitch, Stitch::Fill(_)));
    let shield = drawn[0].path.tight_bounds();
    assert!(
        (shield.height() - 40.0).abs() < 0.1 && shield.width() < 36.0,
        "{shield:?}"
    );

    // A round badge is its circle within, its words on their arcs and
    // its ring, seven tenths of the hoop across: all picked, a group by
    // the shape's name, and one change to go back over.
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    harness.get_by_label("More shapes…").click();
    harness.run_steps(3);
    harness.get_by_label("Round badge 2").click();
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 5);
    let badge = &drawn[1..];
    assert_eq!(
        picked(&mut harness),
        badge.iter().map(|object| object.id).collect::<Vec<_>>()
    );
    let satin = |object: &Object| match &object.stitch {
        Stitch::Satin(satin) => (satin.column, satin.width),
        other => panic!("{other:?}"),
    };
    assert_eq!(satin(&badge[0]), (SatinColumn::Centerline, 1.4));
    assert!((badge[0].path.tight_bounds().width() - 42.0).abs() < 0.1);
    for (words, upper) in [(&badge[1], true), (&badge[2], false)] {
        let set = words.lettering.as_ref().expect("lettering");
        assert_eq!((set.text.as_str(), set.bold), ("YOUR TEXT", true));
        let radius = if upper { 24.5 } else { -30.8 };
        assert!(matches!(set.baseline, Baseline::Arc { radius: on } if (on - radius).abs() < 1e-6));
        // Sewn as the Type tool's words are, in the band between the
        // circle and the ring.
        assert!(matches!(&words.stitch, Stitch::Satin(satin) if satin.column == SatinColumn::Auto));
        let bounds = words.path.tight_bounds();
        assert_eq!(bounds.center().y < 0.0, upper, "{bounds:?}");
        assert!(bounds.center().x.abs() < 1.0 && bounds.width() < 66.0, "{bounds:?}");
        assert_eq!(words.name, "YOUR TEXT");
    }
    assert_eq!(satin(&badge[3]), (SatinColumn::Centerline, 2.8));
    let ring = badge[3].path.tight_bounds();
    assert!(
        (ring.width() - 70.0).abs() < 0.1 && ring.center().length() < 0.1,
        "{ring:?}"
    );
    let groups = app(&mut harness).document().design.groups.clone();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Round badge 2");
    assert!(badge.iter().all(|object| object.group == Some(groups[0].id)));
    assert!(drawn[0].group.is_none());
    harness.run_steps(6);
    keep(&mut harness, "round-badge-on-the-cloth");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(app(&mut harness).document().design.groups.is_empty());
}

#[test]
fn christmas_shapes_are_drawings_of_lines_added_at_the_size_drawn_and_sewn_where_drawn() {
    let mut harness = shape_gallery(egui::Theme::Light);
    app(&mut harness).shape_source = Source::Handed(catalog());
    harness.get_by_label("Get shapes").click();
    harness.run_steps(3);
    let seek = |harness: &mut Harness<'_, App>, word: &str| {
        field(harness).click();
        harness.run_steps(2);
        field(harness).type_text(word);
        harness.run_steps(3);
    };

    // Three Christmas trees, a pine sprig and a Christmas star: each a
    // drawing of lines, pictured by its lines.
    seek(&mut harness, "christmas");
    for name in [
        "Christmas tree 1",
        "Christmas tree 2",
        "Christmas tree 3",
        "Christmas star",
    ] {
        assert!(can(&harness, &format!("{name}, Download")), "{name}");
    }
    keep(&mut harness, "shape-catalog-christmas");
    harness.get_by_label("Christmas tree 1, Download").click();
    harness.run_steps(3);
    harness.get_by_label("Christmas star, Download").click();
    harness.run_steps(3);
    harness.get_by_label("Clear").click();
    harness.run_steps(3);
    seek(&mut harness, "sprig");
    harness.get_by_label("Pine sprig, Download").click();
    harness.run_steps(3);
    // (Kept from one day to the next with its lines and the size they
    // were drawn at.)
    let downloaded = app(&mut harness).settings.downloaded_shapes.clone();
    let kept = serde_json::to_string(&downloaded).unwrap();
    assert!(kept.contains(r#""lines":{"size":187.8,"paths":[""#), "{}", &kept[..300]);
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    keep(&mut harness, "shape-gallery-christmas");

    // A tree is its lines, one object, the needle going down at every
    // point of them as they were drawn: at the size it was drawn (187.8
    // mm tall), or, where the hoop hasn't room for that, as large as
    // nine tenths of it: 90 mm, in the middle of the hoop, picked.
    harness.get_by_label("Christmas tree 1").click();
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].stitch, Stitch::Manual);
    assert_eq!(picked(&mut harness), vec![drawn[0].id]);
    let tree = drawn[0].path.tight_bounds();
    assert!(
        (tree.height() - 90.0).abs() < 0.1 && (tree.width() - 66.8).abs() < 0.2 && tree.center().length() < 0.1,
        "{tree:?}"
    );
    let points: usize = (drawn[0].path.subpaths.iter())
        .map(|line| line.segments.len() + 1)
        .sum();
    assert!(points > 5300, "{points}");
    harness.run_steps(6);
    keep(&mut harness, "christmas-tree-on-the-cloth");

    // The star, drawn 7 mm tall, is added 7 mm tall.
    harness.get_by_label("Shapes").click();
    harness.run_steps(3);
    harness.get_by_label("More shapes…").click();
    harness.run_steps(3);
    harness.get_by_label("Christmas star").click();
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 2);
    let star = drawn[1].path.tight_bounds();
    assert!(
        (star.height() - 7.0).abs() < 0.05 && star.center().length() < 0.1,
        "{star:?}"
    );
    assert_eq!(drawn[1].stitch, Stitch::Manual);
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
    // typed: here before the first (they're centred on where it was
    // clicked, as the next words are set to be in the Lettering panel),
    // then past the one after.
    click_at(&mut harness, 0.0, -10.0);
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
    // They're centred on where it was clicked, as far above it as
    // below.
    let round = typed[0].path.tight_bounds();
    assert!(
        (round.center().x - 5.0).abs() < 1.0 && (round.center().y + 10.0).abs() < 1.0,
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
    // The charts there are, in a list under the one being browsed:
    // the app's own colors, and the makers' by name, more of them than
    // show at once.
    harness.get_by_label("Thread chart").click();
    harness.run_steps(3);
    let down: Vec<f32> = [
        "Anchor",
        "Brother",
        "DMC",
        "Gütermann Creativ Dekor",
        "Isacord Polyester",
        "Janome",
        "Madeira Burmilana",
        "Madeira Polyneon",
        "Madeira Rayon",
        "Marathon Rayon",
        "Robison-Anton Rayon",
        "Sulky Polyester",
        "Sulky Rayon",
        "WonderFil Polyester",
    ]
    .iter()
    .map(|chart| in_menu(&harness, chart).rect().top())
    .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(in_menu(&harness, "Basic").rect().top() < down[0]);
    assert!(down[13] - down[0] > 340.0, "{down:?}");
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

/// The Add that adds the color being asked for. (The layers' panel
/// has an Add of its own, in its head: it's not that one.)
fn adds_color<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    let layers = in_head(harness, "Layers", "Add").rect();
    (harness.query_all_by_label("Add"))
        .find(|node| node.rect() != layers)
        .expect("Add, where the color is asked for")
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
    assert!(adds_color(&harness).accesskit_node().is_disabled());
    field(&harness).type_text("3a");
    harness.run_steps(3);
    keep(&mut harness, "new-color-typed");
    adds_color(&harness).click();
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

    // In the gallery there's no design showing to change: its bar has
    // neither button, and the keys do nothing.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(3);
    assert!(harness.query_by_label("Undo").is_none() && harness.query_by_label("Redo").is_none());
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

    // In the gallery there's no cloth to show one way or another: its
    // bar has none of the three.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(3);
    for called in ["Shapes view", "Thread view", "Stitch Lines view"] {
        assert!(harness.query_by_label(called).is_none(), "{called}");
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
    // The grid is on the cloth and the rulers are along it, under the
    // grid in the list, and nothing else is on.
    assert!(ringed(&look_row(&harness, "Grid")));
    assert!(ringed(&look_row(&harness, "Rulers")));
    let down = ["Grid", "Rulers", "Needle points"].map(|name| look_row(&harness, name).rect().top());
    assert!(down[0] < down[1] && down[1] < down[2], "{down:?}");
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

    // The rulers: hidden, the cloth has their room, and shown again
    // it's where it was. They're the app's to remember, as the View
    // menu has them: nothing of the design's.
    let (middle, unsaved) = (
        app(&mut harness).on_screen(pt(0.0, 0.0)),
        app(&mut harness).document().unsaved(),
    );
    look_row(&harness, "Rulers").click();
    harness.run_steps(2);
    assert!(!app(&mut harness).rulers_shown() && app(&mut harness).settings.rulers_hidden);
    assert!(!ringed(&look_row(&harness, "Rulers")));
    assert!(app(&mut harness).on_screen(pt(0.0, 0.0)).y < middle.y);
    assert_eq!(app(&mut harness).document().unsaved(), unsaved);
    keep(&mut harness, "look-no-rulers");
    look_row(&harness, "Rulers").click();
    harness.run_steps(2);
    assert!(app(&mut harness).rulers_shown() && ringed(&look_row(&harness, "Rulers")));
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);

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

/// Clicks the mouse's middle button at a point of the screen.
fn middle_click(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Middle,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(1);
    }
    harness.run_steps(2);
}

#[test]
fn the_foot_says_the_apps_version_in_its_right_corner() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    let version = harness.get_by_label(&format!("v{}", update::VERSION)).rect();
    let foot = harness.get_by_label("Zoom out").rect();
    assert!((version.center().y - foot.center().y).abs() < 2.0, "{version:?}");
    assert!((version.right() - (1180.0 - 12.0)).abs() < 0.5, "{version:?}");
    keep(&mut harness, "foot-version");
}

#[test]
fn check_for_updates_looks_now_and_says_what_it_finds() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let looked = |harness: &mut Harness<'_, App>| {
        for _ in 0..10 {
            harness.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let listing = |versions: &[&str]| {
        let listed: Vec<String> = (versions.iter())
            .map(|version| format!(r#"{{"tag_name": "v{version}", "draft": false, "prerelease": false}}"#))
            .collect();
        update::Source::Handed(format!("[{}]", listed.join(",")).into_bytes())
    };
    // In the Help menu here, under About (the Mac has it in the app's
    // own menu).
    app(&mut harness).notes_source = listing(&[update::VERSION]);
    harness.get_by_label("Help").click();
    harness.run_steps(4);
    let (about, check, news) = (
        harness.get_by_label("About Broidy").rect(),
        harness.get_by_label("Check for Updates…").rect(),
        harness.get_by_label("What's New in Broidy").rect(),
    );
    assert!(about.bottom() <= check.top() + 0.5 && check.bottom() <= news.top() + 0.5);
    harness.get_by_label("Check for Updates…").click();
    looked(&mut harness);

    // None newer: it says so, and which this is.
    harness.get_by_label("Broidy is up to date");
    harness.get_by_label(&format!("Version {} is the newest there is.", update::VERSION));
    keep(&mut harness, "check-for-updates");
    assert_eq!(app(&mut harness).updates.asked(), Some(Some(&update::Looked::Newest)));
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).updates.asked(), None);
    assert!(harness.query_by_label("Update").is_none());

    // A newer one: which, and which this is; Not now leaves it, and
    // the bar has Update from then on.
    let ctx = harness.ctx.clone();
    app(&mut harness).notes_source = listing(&[update::VERSION, "9.1.0", "9.0.2"]);
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    looked(&mut harness);
    harness.get_by_label("Broidy 9.1.0 is available");
    harness.get_by_label(&format!("You have version {}.", update::VERSION));
    keep(&mut harness, "check-for-updates-newer");
    harness.get_by_label("Not now").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).updates.asked(), None);
    assert!(pages_asked(&harness).is_empty());
    harness.get_by_label("Update");
    // Update shows the version's page, and so does Enter. (The lower
    // of the two is the panel's: the other is the bar's.)
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    looked(&mut harness);
    let update = (harness.query_all_by_label("Update"))
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap();
    update.click();
    harness.run_steps(1);
    assert_eq!(
        pages_asked(&harness),
        ["https://github.com/monteirohat/broidy/releases/tag/v9.1.0"]
    );
    harness.run_steps(2);
    assert_eq!(app(&mut harness).updates.asked(), None);
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    looked(&mut harness);
    assert!(app(&mut harness).updates.asked().is_some());
    key(&mut harness, egui::Key::Enter);
    assert_eq!(app(&mut harness).updates.asked(), None);

    // The releases not to be read: that's said, and the newer one
    // found before is still offered.
    app(&mut harness).notes_source = update::Source::Handed(br#"{"message": "API rate limit exceeded"}"#.to_vec());
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    looked(&mut harness);
    harness.get_by_label("Couldn't check for updates");
    harness.get_by_label("The releases couldn't be reached. Check the connection and try again.");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).updates.asked(), None);
    harness.get_by_label("Update");
}

#[test]
fn a_newer_version_puts_update_in_the_bar_before_the_clean_view() {
    let releases = br#"[
        {"tag_name": "v0.1.0", "draft": false, "prerelease": false},
        {"tag_name": "v1.0.1", "draft": false, "prerelease": false},
        {"tag_name": "v1.2.0", "draft": false, "prerelease": false}
    ]"#;
    let found = |harness: &mut Harness<'_, App>, version: &'static str| {
        let ctx = harness.ctx.clone();
        (app(harness).updates).look_past(&ctx, update::Source::Handed(releases.to_vec()), version);
        for _ in 0..10 {
            harness.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let mut harness = harness(theme, MenuBar::Systems);
        harness.run_steps(3);
        assert!(harness.query_by_label("Update").is_none());
        // With none newer than the one this is, there's still no button.
        found(&mut harness, "1.2.0");
        assert!(harness.query_by_label("Update").is_none());

        found(&mut harness, "1.0.0");
        let update = harness.get_by_label("Update").rect();
        let clean = harness.get_by_label("Clean view").rect();
        assert!(update.right() <= clean.left(), "{update:?} {clean:?}");
        assert!(clean.left() - update.right() < 16.0, "{update:?} {clean:?}");
        assert!(
            (update.center().y - clean.center().y).abs() < 1.0,
            "{update:?} {clean:?}"
        );
        let name = if theme == egui::Theme::Light {
            "update"
        } else {
            "update-dark"
        };
        keep(&mut harness, name);

        // Pressed, it asks for the newest version's page to be shown.
        harness.get_by_label("Update").click();
        let mut asked = Vec::new();
        for _ in 0..4 {
            harness.step();
            asked.extend(
                harness
                    .output()
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|command| match command {
                        egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                        _ => None,
                    }),
            );
        }
        assert_eq!(asked, ["https://github.com/monteirohat/broidy/releases/tag/v1.2.0"]);

        // It's in the start screen's bar as well, before the mark and
        // the app's name at its right end; and in the gallery's, at
        // its right end.
        harness.get_by_label("Designs").click();
        harness.run_steps(3);
        assert!(app(&mut harness).at_home());
        let (update, gallery, name) = (
            harness.get_by_label("Update").rect(),
            harness.get_by_label("Gallery").rect(),
            harness.get_by_label("Broidy").rect(),
        );
        assert!(
            gallery.right() < update.left() && update.right() < name.left() - 40.0,
            "{gallery:?} {update:?} {name:?}"
        );
        harness.get_by_label("Gallery").click();
        harness.run_steps(3);
        assert!(app(&mut harness).in_gallery());
        let update = harness.get_by_label("Update").rect();
        assert!(update.right() > 1180.0 - 16.0 && update.top() < 52.0, "{update:?}");
    }
}

/// Where the test of the app updating itself keeps a copy of the app
/// to update, and the release it's updated from: a folder of this
/// run's own.
fn updating_in() -> PathBuf {
    std::env::temp_dir().join(format!("broidy-screens-updating-{}", std::process::id()))
}

/// A release's file as the tests fetch it: from the folder, a piece at
/// a time.
fn fetched_from_the_folder(
    file: &broidy_desktop::install::Asset,
    into: &Path,
    progress: &broidy_desktop::install::Progress,
) -> Result<String, broidy_desktop::install::Failure> {
    let mut from = std::fs::File::open(updating_in().join("release").join(&file.name))
        .map_err(|_| broidy_desktop::install::Failure::Unreached)?;
    broidy_desktop::install::pour(&mut from, into, progress)
}

/// Half of a release's file come, and no more of it until it's given up.
fn fetched_by_half_and_held(
    file: &broidy_desktop::install::Asset,
    _: &Path,
    progress: &broidy_desktop::install::Progress,
) -> Result<String, broidy_desktop::install::Failure> {
    use std::sync::atomic::Ordering;
    progress.come.store(file.size / 2, Ordering::Relaxed);
    while !progress.stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err(broidy_desktop::install::Failure::Stopped)
}

/// The newer version as the tests start it: written down, not run.
fn started_on_paper(how: &broidy_desktop::install::Restart) -> Result<(), String> {
    std::fs::write(updating_in().join("started"), format!("{how:?}")).map_err(|why| why.to_string())
}

#[test]
fn update_fetches_the_newer_version_puts_it_in_this_ones_place_and_starts_it() {
    use broidy_desktop::install::{Copy, Progress, Restart};
    use broidy_engine::io::zip::Filed;
    let folder = updating_in();
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("release")).unwrap();
    std::fs::create_dir_all(folder.join("Broidy")).unwrap();
    // A copy of the app as the Windows zip leaves it, and a release
    // with a newer one: 3 MB of it, to see it come.
    let program = folder.join("Broidy").join("Broidy.exe");
    std::fs::write(&program, "the one before").unwrap();
    let newer = Filed {
        name: "Broidy-9.9.9-windows-x64/Broidy.exe".to_string(),
        bytes: b"the newer one ".repeat(3_000_000 / 14),
    };
    let zipped = folder.join("release").join("Broidy-9.9.9-windows-x64.zip");
    std::fs::write(&zipped, io::zip::zip(std::slice::from_ref(&newer))).unwrap();
    let size = std::fs::metadata(&zipped).unwrap().len();
    let sum = {
        let mut read = std::fs::File::open(&zipped).unwrap();
        broidy_desktop::install::pour(&mut read, &folder.join("summed"), &Progress::default()).unwrap()
    };
    let listing = |sum: &str| {
        let listed = format!(
            r#"[{{"tag_name": "v9.9.9", "assets": [{{"name": "Broidy-9.9.9-windows-x64.zip", "size": {size},
            "digest": "sha256:{sum}",
            "browser_download_url": "https://github.com/monteirohat/broidy/releases/download/v9.9.9/Broidy-9.9.9-windows-x64.zip"}}]}}]"#
        );
        update::Source::Handed(listed.into_bytes())
    };
    let found = |harness: &mut Harness<'_, App>, listed: update::Source| {
        let ctx = harness.ctx.clone();
        (app(harness).updates).look_past(&ctx, listed, "1.0.0");
        for _ in 0..10 {
            harness.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    // Until what's fetching has said what it came to.
    let settled = |harness: &mut Harness<'_, App>| {
        for _ in 0..200 {
            harness.run_steps(2);
            let fetching = harness.query_by_label("Updating to Broidy 9.9.9").is_some();
            if !fetching {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("it never came");
    };
    let before = |program: &Path| std::fs::read_to_string(program).is_ok_and(|holds| holds == "the one before");
    let page = "https://github.com/monteirohat/broidy/releases/tag/v9.9.9";

    let mut harness = at_work(Tool::Run);
    app(&mut harness).updates.means = update::Means {
        copy: Copy::WindowsFile(program.clone()),
        fetch: fetched_by_half_and_held,
        restart: started_on_paper,
    };
    found(&mut harness, listing(&sum));

    // With a design that isn't saved, it's named, and nothing's fetched:
    // closing the app would lose it.
    stroke(&mut harness, &wave(-20.0));
    harness.get_by_label("Update").click();
    harness.run_steps(3);
    harness.get_by_label("Save your designs first");
    harness.get_by_label("Not saved yet: Untitled. Save or close them, then press Update again.");
    keep(&mut harness, "update-unsaved");
    key(&mut harness, egui::Key::Enter);
    assert!(!app(&mut harness).updates.installing() && before(&program));
    assert!(app(&mut harness).save(&folder.join("Mine.svg")));
    harness.run_steps(2);

    // Saved, Update fetches the release's file for this copy, showing
    // how much has come; Cancel gives it up, with nothing changed.
    harness.get_by_label("Update").click();
    harness.run_steps(3);
    harness.get_by_label("Updating to Broidy 9.9.9");
    for _ in 0..200 {
        if harness.query_by_label("Downloading: 1.5 of 3 MB").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.run_steps(2);
    }
    harness.get_by_label("Downloading: 1.5 of 3 MB");
    keep(&mut harness, "update-downloading");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).updates.installing() && before(&program));
    assert!(pages_asked(&harness).is_empty());
    assert_eq!(app(&mut harness).restarting(), None);

    // What isn't the file the release says it has is put nowhere; nor
    // is anything where it can't be fetched, and the release's page is
    // there to get it from by hand.
    app(&mut harness).updates.means.fetch = fetched_from_the_folder;
    found(&mut harness, listing(&"00".repeat(32)));
    harness.get_by_label("Update").click();
    settled(&mut harness);
    harness.get_by_label("Couldn't update Broidy");
    harness.get_by_label("What was downloaded isn't the file the release has. Nothing was changed.");
    keep(&mut harness, "update-failed");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).updates.installing() && before(&program));
    found(&mut harness, listing(&sum));
    std::fs::rename(&zipped, folder.join("release").join("away")).unwrap();
    harness.get_by_label("Update").click();
    settled(&mut harness);
    harness.get_by_label("The new version couldn't be downloaded. Check the connection and try again.");
    harness.get_by_label("Release Page").click();
    harness.run_steps(1);
    assert_eq!(pages_asked(&harness), [page]);
    harness.run_steps(2);
    assert!(!app(&mut harness).updates.installing() && before(&program));
    std::fs::rename(folder.join("release").join("away"), &zipped).unwrap();

    // A copy the Microsoft Store put there is shown the store's own
    // updates, by Update and by Check for Updates… alike.
    let ctx = harness.ctx.clone();
    app(&mut harness).updates.means.copy = Copy::Store;
    harness.get_by_label("Update").click();
    let mut asked = Vec::new();
    for _ in 0..3 {
        harness.step();
        asked.extend(pages_asked(&harness));
    }
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    harness.step();
    asked.extend(pages_asked(&harness));
    assert_eq!(asked, ["ms-windows-store://downloadsandupdates"; 2]);
    assert!(!app(&mut harness).updates.installing() && app(&mut harness).updates.asked().is_none());
    harness.run_steps(2);

    // Fetched whole and checked, the newer program is where this one
    // was, the newer version is started, and the app closes: from the
    // panel Check for Updates… shows, as from the bar.
    app(&mut harness).updates.means.copy = Copy::WindowsFile(program.clone());
    app(&mut harness).notes_source = listing(&sum);
    app(&mut harness).run(Command::CheckForUpdates, &ctx);
    for _ in 0..10 {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.get_by_label("Broidy 9.9.9 is available");
    key(&mut harness, egui::Key::Enter);
    settled(&mut harness);
    assert!(pages_asked(&harness).is_empty());
    assert_eq!(app(&mut harness).restarting(), Some(&Restart::Run(program.clone())));
    assert_eq!(std::fs::read(&program).unwrap(), newer.bytes);
    assert!(before(&folder.join("Broidy").join("Broidy.exe.old")));
    assert_eq!(
        std::fs::read_to_string(folder.join("started")).unwrap(),
        format!("{:?}", Restart::Run(program))
    );
    assert!(!app(&mut harness).updates.installing());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_tab_clicked_with_the_middle_button_is_closed_and_asks_first_with_changes_unsaved() {
    let folder = folder("middle");
    let mut harness = at_work(Tool::Run);
    open_now(&mut harness, &folder.join("Rose.pes"));
    open_now(&mut harness, &folder.join("Violet.jef"));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Rose", "Violet"]);
    // One that isn't showing: it's closed, and the one showing stays.
    let rose = tab(&harness, "Rose").center();
    middle_click(&mut harness, rose);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Violet"]);
    assert_eq!(app(&mut harness).document().title(), "Violet");
    assert_eq!(app(&mut harness).asking_to_save(), None);
    // On its cross as well.
    let cross = harness.get_by_label("Close Violet").rect().center();
    middle_click(&mut harness, cross);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);

    // One with changes that aren't saved is shown, and asks first.
    stroke(&mut harness, &wave(-20.0));
    open_now(&mut harness, &folder.join("Peony.vp3"));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).current_tab(), 1);
    let untitled = tab(&harness, "Untitled").center();
    middle_click(&mut harness, untitled);
    assert_eq!(app(&mut harness).asking_to_save().as_deref(), Some("Untitled"));
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Peony"]);
    assert_eq!(app(&mut harness).current_tab(), 0);
    harness.get_by_label("Save the changes to “Untitled”?");
    std::fs::remove_dir_all(folder).unwrap();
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
    open_now(&mut harness, &file);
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
fn the_arrow_with_shift_held_picks_along_with_whats_picked() {
    // Three lines, one under the other.
    let mut harness = at_work(Tool::Line);
    for down in [-30.0, 0.0, 30.0] {
        stroke(&mut harness, &[(-30.0, down), (0.0, down), (30.0, down)]);
    }
    let lines: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    assert_eq!(lines.len(), 3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let shift = |harness: &mut Harness<'_, App>, held: bool| {
        let keys = if held {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        harness.event(egui::Event::ModifiersChanged(keys));
        harness.run_steps(1);
    };

    // A click picks one, alone; with Shift held, each one clicked is
    // picked with it, and none of them is moved.
    click_at(&mut harness, 0.0, -30.0);
    assert_eq!(picked(&mut harness), [lines[0]]);
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [lines[1]]);
    let before = objects(&mut harness);
    shift(&mut harness, true);
    click_at(&mut harness, 0.0, -30.0);
    assert_eq!(picked(&mut harness), [lines[0], lines[1]]);
    click_at(&mut harness, 0.0, 30.0);
    assert_eq!(picked(&mut harness), lines);
    keep(&mut harness, "select-shift-click");
    // One that's picked, clicked, is let go; and dragged from there,
    // nothing goes with the pointer.
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [lines[0], lines[2]]);
    stroke(&mut harness, &[(0.0, 30.0), (10.0, 40.0), (20.0, 45.0)]);
    assert_eq!(picked(&mut harness), [lines[0]]);
    assert_eq!(objects(&mut harness), before);
    // A click on nothing lets nothing go.
    click_at(&mut harness, 40.0, 45.0);
    assert_eq!(picked(&mut harness), [lines[0]]);
    // A band picks what it reaches besides.
    stroke(&mut harness, &[(-40.0, 20.0), (0.0, 30.0), (40.0, 40.0)]);
    assert_eq!(picked(&mut harness), [lines[0], lines[2]]);
    // One clicked that wasn't picked is, and goes where it's dragged
    // with the rest.
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 3.0), (0.0, 6.0)]);
    assert_eq!(picked(&mut harness), lines);
    let moved = objects(&mut harness);
    assert!(
        (moved.iter().zip(&before)).all(|(now, was)| (now.bounds().min.y - was.bounds().min.y - 6.0).abs() < 0.2),
        "all three, 6 mm down"
    );

    // Without it, as it was: a press on nothing lets everything go,
    // and a band picks what it reaches alone.
    shift(&mut harness, false);
    click_at(&mut harness, 40.0, 45.0);
    assert!(picked(&mut harness).is_empty());
    click_at(&mut harness, 0.0, -24.0);
    assert_eq!(picked(&mut harness), [lines[0]]);
    stroke(&mut harness, &[(-40.0, 30.0), (0.0, 36.0), (40.0, 42.0)]);
    assert_eq!(picked(&mut harness), [lines[2]]);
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
    // the panels down the right, but for what it keeps from them (16,
    // and its line and 16 inside itself), its buttons in the middle of it.
    let window = harness.ctx.content_rect();
    let across = timeline(&harness).rect();
    assert!(
        (across.right() - (window.right() - panels::WIDE - 33.0)).abs() < 1.0,
        "{across:?} in {window:?}"
    );
    assert!((across.left() - (44.0 + 22.0 + 33.0)).abs() < 1.0, "{across:?}");
    let (first, last) = (harness.get_by_label("Back to start").rect(), bar);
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

/// What the measure tool's bar reads of something, by its name: none,
/// while it says nothing.
fn read(harness: &Harness<'_, App>, name: &str) -> Option<String> {
    let named = format!("{name}: ");
    (harness.query_all_by_role(egui::accesskit::Role::Label))
        .filter_map(|node| node.accesskit_node().value())
        .find_map(|said| said.strip_prefix(&named).map(str::to_string))
}

/// A reading of the measure tool's bar as a number, whatever it's in.
fn figure(read: Option<String>) -> f64 {
    let read = read.expect("something measured");
    let number: String = (read.chars())
        .take_while(|letter| letter.is_ascii_digit() || matches!(letter, '.' | '-'))
        .collect();
    number.parse().unwrap_or_else(|_| panic!("{read}"))
}

#[test]
fn the_measure_tool_says_how_far_it_is_between_two_places_and_which_way() {
    let mut harness = at_work(Tool::Select);
    // Under Type in the bar, the last of the tools, with its key to
    // hover for.
    let (above, measure, thread) = (
        harness.get_by_label("Type").rect(),
        harness.get_by_label("Measure").rect(),
        harness.get_by_label("Thread color").rect(),
    );
    assert_eq!(measure.left(), above.left());
    assert!(
        above.bottom() <= measure.top() && measure.top() - above.bottom() < 4.0,
        "{above:?} {measure:?}"
    );
    assert!(measure.bottom() <= thread.top());
    harness.get_by_label("Measure").hover();
    harness.run_steps(40);
    harness.get_by_label("Measure (M)");
    let away = app(&mut harness).on_screen(pt(40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);
    harness.get_by_label("Measure").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Measure);
    assert!(ringed(&harness.get_by_label("Measure")));
    // Nothing's said until something's measured.
    assert_eq!(read(&harness, "Distance"), None);
    assert_eq!(app(&mut harness).measured(), None);

    // Dragged from one place to another: how far, which way (the way a
    // clock's hands go from level), and how far across and down.
    let at = app(&mut harness).on_screen(pt(-15.0, -20.0));
    press(&mut harness, at);
    let at = app(&mut harness).on_screen(pt(15.0, 20.0));
    harness.hover_at(at);
    harness.run_steps(2);
    // (It says so as it's dragged.)
    assert!((figure(read(&harness, "Distance")) - 50.0).abs() < 0.3);
    harness.drop_at(at);
    harness.run_steps(2);
    let measured = app(&mut harness).measured().expect("measured");
    assert!(measured.from.distance(pt(-15.0, -20.0)) < 0.2 && measured.to.distance(pt(15.0, 20.0)) < 0.2);
    assert!((figure(read(&harness, "Distance")) - 50.0).abs() < 0.3);
    assert!((figure(read(&harness, "Angle")) - 53.1).abs() < 0.4);
    assert!((figure(read(&harness, "Width")) - 30.0).abs() < 0.3);
    assert!((figure(read(&harness, "Height")) - 40.0).abs() < 0.3);
    assert!(read(&harness, "Distance").is_some_and(|read| read.ends_with(" mm")));
    assert!(read(&harness, "Angle").is_some_and(|read| read.ends_with('°')));
    // In the bar under the cloth, in the middle, in that order.
    let across: Vec<egui::Rect> = (["Distance", "Angle", "Width", "Height"].iter())
        .map(|name| harness.get_by_label(name).rect())
        .collect();
    assert!(
        across.windows(2).all(|two| two[0].right() < two[1].left()),
        "{across:?}"
    );
    assert!(across.iter().all(|name| name.top() > at.y.min(600.0)), "{across:?}");
    keep(&mut harness, "measure");
    // Nothing of the design is changed by it.
    assert!(objects(&mut harness).is_empty());
    assert!(!app(&mut harness).document().can_undo());

    // It's said in the unit sizes are shown in.
    app(&mut harness).settings.unit = Unit::Inches;
    harness.run_steps(2);
    assert!((figure(read(&harness, "Distance")) - 50.0 / 25.4).abs() < 0.02);
    assert!(read(&harness, "Width").is_some_and(|read| read.ends_with(" in")));
    app(&mut harness).settings.unit = Unit::Millimeters;
    harness.run_steps(2);

    // The other way, up the cloth and to the left.
    stroke(&mut harness, &[(20.0, 10.0), (-10.0, -30.0)]);
    assert!((figure(read(&harness, "Angle")) + 126.9).abs() < 0.4);
    assert!((figure(read(&harness, "Width")) - 30.0).abs() < 0.3);

    // With Shift held it's kept level, upright or half way between.
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    stroke(&mut harness, &[(-30.0, 30.0), (0.0, 32.0), (30.0, 34.0)]);
    let measured = app(&mut harness).measured().expect("measured level");
    assert!((measured.to.y - measured.from.y).abs() < 1e-9 && (measured.to.x - 30.0).abs() < 0.2);
    assert_eq!(read(&harness, "Angle").as_deref(), Some("0°"));
    assert_eq!(read(&harness, "Height").as_deref(), Some("0 mm"));
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run_steps(1);

    // What was measured stays until Escape takes it off the cloth,
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).measured(), None);
    assert_eq!(read(&harness, "Distance"), None);
    // or a click that measures nothing does,
    stroke(&mut harness, &[(-10.0, 0.0), (10.0, 0.0)]);
    assert!(app(&mut harness).measured().is_some());
    click_at(&mut harness, 25.0, 25.0);
    assert_eq!(app(&mut harness).measured(), None);
    // or another tool is taken.
    stroke(&mut harness, &[(-10.0, 0.0), (10.0, 0.0)]);
    assert!(read(&harness, "Distance").is_some());
    harness.key_press(egui::Key::V);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert_eq!(app(&mut harness).measured(), None);
    harness.key_press(egui::Key::M);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Measure);
    assert_eq!(read(&harness, "Distance"), None);
}

#[test]
fn a_measures_ends_are_taken_to_the_points_and_lines_near_them() {
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "rectangle");
    let design = objects(&mut harness);
    let bounds = design.iter().find(|object| object.id == id).unwrap().bounds();
    harness.key_press(egui::Key::M);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Measure);
    // From near one corner of it to near the corner across: from the
    // one to the other, exactly, and as wide and as tall as it is.
    let (a, b) = (bounds.min, bounds.max);
    stroke(
        &mut harness,
        &[(a.x - 0.8, a.y + 0.6), (0.0, 3.0), (b.x + 0.7, b.y - 0.5)],
    );
    let measured = app(&mut harness).measured().expect("measured");
    assert!(
        measured.from.distance(a) < 1e-9 && measured.to.distance(b) < 1e-9,
        "{measured:?}"
    );
    assert!((measured.width() - bounds.width()).abs() < 1e-9);
    assert!((measured.height() - bounds.height()).abs() < 1e-9);
    keep(&mut harness, "measure-taken");
    // Near a side of it, away from its corners: on the side.
    let middle = (a.y + b.y) / 2.0;
    stroke(&mut harness, &[(a.x + 0.7, middle), (b.x - 0.6, middle + 4.0)]);
    let measured = app(&mut harness).measured().expect("measured");
    assert!(
        (measured.from.x - a.x).abs() < 1e-6 && (measured.to.x - b.x).abs() < 1e-6,
        "{measured:?}"
    );
    // The hoop's middle, and a side of the hoop.
    stroke(&mut harness, &[(0.6, -0.5), (49.3, -20.0)]);
    let measured = app(&mut harness).measured().expect("measured");
    assert_eq!(measured.from, pt(0.0, 0.0));
    assert!((measured.to.x - 50.0).abs() < 1e-9, "{measured:?}");
    // Away from everything, an end is where the pointer is.
    stroke(&mut harness, &[(-40.0, -40.0), (-38.0, 40.0)]);
    let measured = app(&mut harness).measured().expect("measured");
    assert!(measured.from.distance(pt(-40.0, -40.0)) < 0.2 && measured.to.distance(pt(-38.0, 40.0)) < 0.2);
    // The design is as it was, and what was picked is picked.
    assert_eq!(objects(&mut harness), design);
    assert_eq!(picked(&mut harness), [id]);
}

#[test]
fn the_brush_draws_a_stroke_in_the_style_set_in_the_bar_under_the_cloth() {
    use broidy_engine::model::BrushStyle;
    let mut harness = at_work(Tool::Brush);
    harness.run_steps(3);
    // It has a place of its own in the bar, after the fills', and its
    // bar has a button for each style, Round set to begin with, over
    // how wide it is.
    assert_eq!(tools::PLACES[6], [Tool::Brush]);
    assert!(ringed(&harness.get_by_label("Brush")));
    let names = [
        "Round",
        "Tapered",
        "Calligraphy",
        "Feathered",
        "Bristles",
        "Scribble",
        "Grass",
        "Stars",
        "Hearts",
        "Leaves",
    ];
    keep(&mut harness, "brush-bar");
    let buttons: Vec<egui::Rect> = names.iter().map(|name| harness.get_by_label(name).rect()).collect();
    assert!(
        buttons
            .windows(2)
            .all(|pair| (pair[1].left() - pair[0].right() - 4.0).abs() < 0.01)
    );
    assert!(ringed(&harness.get_by_label("Round")) && !ringed(&harness.get_by_label("Grass")));
    let size = harness.get_by_label("Size").rect();
    assert!(size.top() > buttons[0].bottom());
    assert_eq!(set_to(&harness, "Size"), "4 mm");

    // A stroke in each style, one under the other: each an object of
    // its own, a satin or a running stitch as its style is sewn.
    for (row, (name, style)) in names.iter().zip(BrushStyle::ALL).enumerate() {
        harness.get_by_label(name).click();
        harness.run_steps(2);
        assert!(ringed(&harness.get_by_label(name)), "{name}");
        assert_eq!(app(&mut harness).tools.set.paint_style, style);
        let y = -40.0 + row as f64 * 8.0;
        let places: Vec<(f64, f64)> = (0..=16)
            .map(|i| {
                let x = -32.0 + i as f64 * 4.0;
                (x, y + 1.5 * (x / 7.0).sin())
            })
            .collect();
        stroke(&mut harness, &places);
        let drawn = objects(&mut harness);
        assert_eq!(drawn.len(), row + 1, "{name}");
        let object = &drawn[row];
        let satin = row < 4;
        assert_eq!(matches!(object.stitch, Stitch::Satin(_)), satin, "{name}");
        assert_eq!(matches!(object.stitch, Stitch::Run(_)), !satin, "{name}");
        let round = object.path.tight_bounds();
        assert!(round.width() > 58.0 && round.width() < 70.0, "{name}: {round:?}");
        assert!((round.center().y - y).abs() < 4.0, "{name}: {round:?}");
        // (Nothing's picked after it: the next stroke is drawn at once.)
        assert!(picked(&mut harness).is_empty());
    }
    keep(&mut harness, "brush-styles");

    // A tap with a brush that stamps leaves one figure; with another, nothing.
    let had = objects(&mut harness).len();
    click_at(&mut harness, 40.0, 40.0);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), had + 1);
    let leaf = drawn[had].path.tight_bounds();
    // (A leaf 4 mm long, turned a little off level.)
    assert!(leaf.center().distance(pt(40.0, 40.0)) < 0.5, "{leaf:?}");
    assert!(
        leaf.width() > 3.2 && leaf.width() < 4.0 && leaf.height() > 2.0,
        "{leaf:?}"
    );
    harness.get_by_label("Round").click();
    harness.run_steps(2);
    click_at(&mut harness, 40.0, 30.0);
    assert_eq!(objects(&mut harness).len(), had + 1);
    // Each stroke is a change to go back over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), had);
}

#[test]
fn every_tool_is_taken_by_a_key_of_its_own() {
    let mut harness = at_work(Tool::Select);
    let keys = [
        (egui::Key::N, Tool::Nodes),
        (egui::Key::H, Tool::Hand),
        (egui::Key::R, Tool::Run),
        (egui::Key::L, Tool::Line),
        (egui::Key::O, Tool::Border),
        (egui::Key::S, Tool::Satin),
        (egui::Key::C, Tool::SatinColumn),
        (egui::Key::F, Tool::Fill),
        (egui::Key::B, Tool::BlobBrush),
        (egui::Key::D, Tool::Brush),
        (egui::Key::P, Tool::Pen),
        (egui::Key::U, Tool::Curvature),
        (egui::Key::E, Tool::Eraser),
        (egui::Key::X, Tool::Scissors),
        (egui::Key::W, Tool::Repeat),
        (egui::Key::T, Tool::Type),
        (egui::Key::Y, Tool::TypeOnPath),
        (egui::Key::M, Tool::Measure),
        (egui::Key::I, Tool::Eyedropper),
        (egui::Key::V, Tool::Select),
    ];
    for (key, tool) in keys {
        harness.key_press(key);
        harness.run_steps(2);
        assert_eq!(app(&mut harness).tools.in_hand(), tool, "{key:?}");
        assert_eq!(tool.key(), key);
        // Its place in the bar shows it, lit; and its name to hover
        // for says its key.
        assert!(ringed(&harness.get_by_label(tool.name())), "{tool:?}");
        assert_eq!(tool.hint(), format!("{} ({})", tool.name(), key.name()));
    }
    assert_eq!(
        tools::PLACES.iter().map(|place| place.len()).sum::<usize>(),
        keys.len() + 1
    );
    // (A tool behind another is hovered for by its key too.)
    harness.key_press(egui::Key::X);
    harness.run_steps(2);
    harness.get_by_label("Scissors").hover();
    harness.run_steps(40);
    harness.get_by_label("Scissors (X)");
    let away = app(&mut harness).on_screen(pt(40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);

    // The shapes' key opens the shapes beside their button, as a press
    // on it does; and again, it shuts them.
    assert!(harness.query_by_label("More shapes…").is_none());
    harness.key_press(egui::Key::A);
    harness.run_steps(4);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Shapes);
    assert_eq!(Tool::Shapes.key(), egui::Key::A);
    harness.get_by_label("More shapes…");
    keep(&mut harness, "shapes-by-key");
    harness.key_press(egui::Key::A);
    harness.run_steps(4);
    assert!(harness.query_by_label("More shapes…").is_none());

    // With a command's key held, a letter is the command's.
    harness.key_press(egui::Key::V);
    harness.run_steps(2);
    for held in [egui::Modifiers::COMMAND, egui::Modifiers::ALT, egui::Modifiers::CTRL] {
        harness.key_press_modifiers(held, egui::Key::P);
        harness.run_steps(2);
        assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select, "{held:?}");
    }
    // Nor is it a tool's while words are typed into a field: the zoom's.
    let percent = format!("{}%", app(&mut harness).zoom_percent());
    let at = typed_in(&harness, &percent).rect().center();
    harness.hover_at(at);
    harness.run_steps(2);
    harness.drag_at(at);
    harness.run_steps(2);
    harness.drop_at(at);
    harness.run_steps(2);
    harness.key_press(egui::Key::P);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
}

#[test]
fn the_hand_drags_the_cloth_about_as_space_held_does() {
    let mut harness = at_work(Tool::Select);
    let circle = shape(&mut harness, "circle");
    // Under Select and Nodes in the bar, with its key to hover for.
    let (select, hand) = (
        harness.get_by_label("Nodes").rect(),
        harness.get_by_label("Hand").rect(),
    );
    assert_eq!(hand.left(), select.left());
    assert!(
        select.bottom() <= hand.top() && hand.top() - select.bottom() < 4.0,
        "{select:?} {hand:?}"
    );
    assert!(hand.bottom() <= harness.get_by_label("Running stitch").rect().top());
    assert_eq!(Tool::Hand.key(), egui::Key::H);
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
        "Round Corners",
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
    // (Nodes isn't among them: it's a tool, in the tools' bar, and
    // Split is in that tool's bar.)
    assert!(harness.get_by_label("Nodes").rect().right() < places[0].left());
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

    // The angle, pressed, opens a slider to set it by. (The stitch
    // panel has its own, for what's picked: none of them the angle's.)
    let angles = |harness: &Harness<'_, App>| {
        (harness.query_all_by_role(egui::accesskit::Role::Slider))
            .filter(|node| (node.accesskit_node().label()).is_some_and(|label| label.starts_with("Angle")))
            .count()
    };
    assert_eq!(angles(&harness), 0);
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
    assert_eq!(angles(&harness), 0);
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

/// Something of the Repeat tool's bar, under the cloth: not the tool of
/// the same name in the tools' bar.
fn in_repeats_bar<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_label(name))
        .find(|node| node.rect().left() > tools::WIDE_IN_TWO)
        .unwrap_or_else(|| panic!("{name} in the Repeat tool's bar"))
}

#[test]
fn the_repeat_tool_draws_copies_of_whats_picked_out_in_a_row_or_round_a_circle_or_reflects_it() {
    let mut harness = at_work(Tool::Fill);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    let shift = |harness: &mut Harness<'_, App>, held: bool| {
        let keys = if held {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        };
        harness.event(egui::Event::ModifiersChanged(keys));
        harness.run_steps(1);
    };
    // The box round each object's thread, in the order they're sewn.
    let boxes = |harness: &mut Harness<'_, App>| -> Vec<Rect> {
        let ids: Vec<ObjectId> = objects(harness).iter().map(|object| object.id).collect();
        let plan = &app(harness).document().plan;
        ids.iter().map(|id| plan.extent_of(&[*id])).collect()
    };
    // A small box of fill in the middle of the hoop, 8 by 6.
    stroke(
        &mut harness,
        &[(-4.0, -3.0), (4.0, -3.0), (4.0, 3.0), (-4.0, 3.0), (-4.0, -3.0)],
    );
    assert_eq!(objects(&mut harness).len(), 1);
    let own = objects(&mut harness)[0].id;
    let round = boxes(&mut harness)[0];
    assert!(
        (round.width() - 8.0).abs() < 1.0 && (round.height() - 6.0).abs() < 1.0,
        "{round:?}"
    );
    let sewn = app(&mut harness).document().stats.stitches;

    // The tool, under Shapes in the tools' bar; W takes it. Its bar,
    // under the cloth: the three ways, a row to begin with; and, with
    // nothing picked, what to do first.
    assert!(harness.get_by_label("Shapes").rect().bottom() <= harness.get_by_label("Repeat").rect().top());
    harness.key_press(egui::Key::W);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Repeat);
    let ways = ["Line", "Circle", "Mirror"].map(|way| in_repeats_bar(&harness, way).rect());
    assert!(ways.windows(2).all(|two| two[0].right() <= two[1].left()), "{ways:?}");
    assert_eq!(set_to(&harness, "Gap"), "2 mm");
    harness.get_by_label("Click what to repeat");
    assert!(picked(&mut harness).is_empty());
    keep(&mut harness, "repeat-nothing-picked");

    // A row: pressed on, the box is picked; drawn out level, there's a
    // copy for each step of its width and the gap, shown faint before
    // it's let go, and the bar says how many and how many stitches.
    let step = round.width() + 2.0;
    let from = app(&mut harness).on_screen(pt(0.0, 0.0));
    press(&mut harness, from);
    assert_eq!(picked(&mut harness), [own]);
    assert!(harness.query_by_label("Click what to repeat").is_none());
    for along in [0.5, 1.2, 2.2] {
        let at = app(&mut harness).on_screen(pt(step * along, 0.0));
        harness.hover_at(at);
        harness.run_steps(1);
    }
    harness.run_steps(2);
    assert_eq!(app(&mut harness).repeating(), Some((2, 2 * sewn)));
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("Copies");
    keep(&mut harness, "repeat-row-going");
    let to = app(&mut harness).on_screen(pt(step * 2.2, 0.0));
    harness.drop_at(to);
    harness.run_steps(3);
    assert!(app(&mut harness).repeating().is_none());
    // Two more, each a step on from the one before, level with it;
    // sewn after it, one group of the three, all picked: one change.
    let row = objects(&mut harness);
    assert_eq!(row.len(), 3);
    assert_eq!(row[0].id, own);
    let all: Vec<ObjectId> = row.iter().map(|object| object.id).collect();
    assert_eq!(picked(&mut harness), all);
    assert!(row[0].group.is_some() && row.iter().all(|object| object.group == row[0].group));
    assert_eq!(app(&mut harness).document().design.groups.len(), 1);
    let stand = boxes(&mut harness);
    for (at, copy) in stand.iter().enumerate() {
        assert!(
            (copy.min.x - (round.min.x + step * at as f64)).abs() < 0.3,
            "{at}: {copy:?}"
        );
        assert!((copy.min.y - round.min.y).abs() < 0.3 && (copy.width() - round.width()).abs() < 0.3);
    }
    assert_eq!(app(&mut harness).document().stats.stitches, 3 * sewn);
    keep(&mut harness, "repeat-row");
    undo(&mut harness);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(objects(&mut harness)[0].group.is_none());
    assert!(app(&mut harness).document().design.groups.is_empty());

    // With Shift held the row keeps to the angles: drawn out a little
    // off upright, it's upright, a step of the box's height and the gap.
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [own]);
    shift(&mut harness, true);
    let down = round.height() + 2.0;
    stroke(&mut harness, &[(0.0, 0.0), (0.6, down * 0.6), (1.5, down * 2.1)]);
    shift(&mut harness, false);
    let stand = boxes(&mut harness);
    assert_eq!(stand.len(), 3);
    for (at, copy) in stand.iter().enumerate() {
        assert!((copy.min.x - round.min.x).abs() < 0.3, "{at}: {copy:?}");
        assert!(
            (copy.min.y - (round.min.y + down * at as f64)).abs() < 0.3,
            "{at}: {copy:?}"
        );
    }
    undo(&mut harness);
    // (Drawn out less than half a step, there's none; and a click on
    // nothing lets go of what's picked.)
    click_at(&mut harness, 0.0, 0.0);
    stroke(&mut harness, &[(0.0, 0.0), (step * 0.2, 0.0), (step * 0.4, 0.0)]);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(objects(&mut harness)[0].group.is_none());
    click_at(&mut harness, 30.0, 30.0);
    assert!(picked(&mut harness).is_empty());

    // A row's copies are turned too, by as much as its bar is set to:
    // by nothing to begin with, as above. By a quarter turn, each is a
    // quarter on from the one before, about its own middle: the first
    // as wide as the box is tall, the second upside down; level with
    // the box, and the gap from the one before, as they stand.
    assert_eq!(set_to(&harness, "Turn"), "0°");
    slide(&mut harness, "Turn", 0.72);
    assert_eq!(set_to(&harness, "Turn"), "90°");
    assert_eq!(set_to(&harness, "Gap"), "2 mm");
    click_at(&mut harness, 0.0, 0.0);
    let step = (round.width() + round.height()) / 2.0 + 2.0;
    stroke(&mut harness, &[(0.0, 0.0), (step * 0.5, 0.0), (step * 2.2, 0.0)]);
    let stand = boxes(&mut harness);
    assert_eq!(stand.len(), 3);
    assert!(
        (stand[1].width() - round.height()).abs() < 0.6 && (stand[1].height() - round.width()).abs() < 0.6,
        "{:?}",
        stand[1]
    );
    assert!(
        (stand[2].width() - round.width()).abs() < 0.6 && (stand[2].height() - round.height()).abs() < 0.6,
        "{:?}",
        stand[2]
    );
    for two in stand.windows(2) {
        assert!((two[1].min.x - two[0].max.x - 2.0).abs() < 0.6, "{two:?}");
        assert!((two[1].center().y - two[0].center().y).abs() < 0.5, "{two:?}");
    }
    assert_eq!(picked(&mut harness).len(), 3);
    keep(&mut harness, "repeat-row-turned");
    undo(&mut harness);
    slide(&mut harness, "Turn", 0.5);
    assert_eq!(set_to(&harness, "Turn"), "0°");
    click_at(&mut harness, 30.0, 30.0);
    assert!(picked(&mut harness).is_empty());

    // Round a circle: where it's dragged to is the circle's middle.
    // As many as go round stand on it, evenly, each turned as it goes;
    // none is over the next, and one more would be.
    in_repeats_bar(&harness, "Circle").click();
    harness.run_steps(3);
    assert!(ringed(&in_repeats_bar(&harness, "Automatic")) && ringed(&in_repeats_bar(&harness, "Turn")));
    let middle = pt(0.0, 22.0);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 10.0), (middle.x, middle.y)]);
    let ring = boxes(&mut harness);
    let standing = ring.len();
    assert!((8..=16).contains(&standing), "{standing}");
    let turn = std::f64::consts::TAU / standing as f64;
    for (at, copy) in ring.iter().enumerate() {
        let out = copy.center() - middle;
        assert!((out.length() - 22.0).abs() < 0.5, "{at}: {copy:?}");
        let there = pt(0.0, -22.0).rotated(turn * at as f64);
        assert!((out - there).length() < 0.6, "{at}: {out:?} for {there:?}");
    }
    // (Across from it, it's upside down: as wide and as tall; a quarter
    // of the way round, where there's one, as tall as it was wide.)
    assert!(
        ring.windows(2)
            .all(|two| !two[0].inflated(-0.3).intersects(&two[1].inflated(-0.3)))
    );
    let group = objects(&mut harness)[0].group;
    assert!(group.is_some() && objects(&mut harness).iter().all(|object| object.group == group));
    assert_eq!(picked(&mut harness).len(), standing);
    keep(&mut harness, "repeat-circle");
    undo(&mut harness);

    // So many, in place of as many as go round; and upright, each as
    // the box is.
    in_repeats_bar(&harness, "Automatic").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Count"), "8");
    click_at(&mut harness, 0.0, 0.0);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 10.0), (middle.x, middle.y)]);
    let eight = boxes(&mut harness);
    assert_eq!(eight.len(), 8);
    // (A quarter of the way round, turned a quarter: as tall as it was wide.)
    assert!((eight[2].height() - round.width()).abs() < 0.6, "{:?}", eight[2]);
    assert!((eight[2].center() - pt(22.0, 22.0)).length() < 0.6);
    undo(&mut harness);
    in_repeats_bar(&harness, "Turn").click();
    harness.run_steps(3);
    click_at(&mut harness, 0.0, 0.0);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 10.0), (middle.x, middle.y)]);
    let upright = boxes(&mut harness);
    assert_eq!(upright.len(), 8);
    assert!((upright[2].width() - round.width()).abs() < 0.3 && (upright[2].center() - pt(22.0, 22.0)).length() < 0.6);
    undo(&mut harness);

    // Reflected, by the buttons of the bar: at the box's right, as far
    // from it as the bar has set; and both ways, three of them.
    in_repeats_bar(&harness, "Mirror").click();
    harness.run_steps(3);
    click_at(&mut harness, 30.0, 30.0);
    for name in ["Mirror horizontally", "Mirror vertically", "Mirror both ways"] {
        assert!(!can(&harness, name), "{name}");
    }
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(set_to(&harness, "Distance"), "4 mm");
    // (Dragged, there's nothing drawn out this way.)
    stroke(&mut harness, &[(0.0, 0.0), (10.0, 0.0), (30.0, 0.0)]);
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("Mirror horizontally").click();
    harness.run_steps(3);
    let two = boxes(&mut harness);
    assert_eq!(two.len(), 2);
    assert!((two[1].min.x - two[0].max.x - 4.0).abs() < 0.3, "{two:?}");
    assert!((two[1].min.y - two[0].min.y).abs() < 0.3);
    assert_eq!(picked(&mut harness).len(), 2);
    undo(&mut harness);
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("Mirror vertically").click();
    harness.run_steps(3);
    let two = boxes(&mut harness);
    assert!((two[1].min.y - two[0].max.y - 4.0).abs() < 0.3 && (two[1].min.x - two[0].min.x).abs() < 0.3);
    undo(&mut harness);
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("Mirror both ways").click();
    harness.run_steps(3);
    let four = boxes(&mut harness);
    assert_eq!(four.len(), 4);
    let all = four.iter().fold(Rect::EMPTY, |all, each| all.union(*each));
    assert!((all.width() - (2.0 * round.width() + 4.0)).abs() < 0.5, "{all:?}");
    assert!((all.height() - (2.0 * round.height() + 4.0)).abs() < 0.5, "{all:?}");
    let group = objects(&mut harness)[0].group;
    assert!(group.is_some() && objects(&mut harness).iter().all(|object| object.group == group));
    keep(&mut harness, "repeat-mirror");
    // The four, picked, are repeated as one: a row of them is eight in
    // the one group.
    in_repeats_bar(&harness, "Line").click();
    harness.run_steps(3);
    let wide = all.width() + 2.0;
    stroke(&mut harness, &[(0.0, 0.0), (wide * 0.5, 0.0), (wide * 1.1, 0.0)]);
    let eight = objects(&mut harness);
    assert_eq!(eight.len(), 8);
    assert!(eight.iter().all(|object| object.group == group));
    assert_eq!(app(&mut harness).document().design.groups.len(), 1);
}

/// The box round each object's thread, in the order they're sewn.
fn sewn_round(harness: &mut Harness<'_, App>) -> Vec<Rect> {
    let ids: Vec<ObjectId> = objects(harness).iter().map(|object| object.id).collect();
    let plan = &app(harness).document().plan;
    ids.iter().map(|id| plan.extent_of(&[*id])).collect()
}

/// A small box of fill in the middle of the hoop, 8 by 6, with the
/// Repeat tool in hand and nothing picked: the box's id.
fn a_box_to_repeat(harness: &mut Harness<'_, App>) -> ObjectId {
    stroke(
        harness,
        &[(-4.0, -3.0), (4.0, -3.0), (4.0, 3.0), (-4.0, 3.0), (-4.0, -3.0)],
    );
    let own = objects(harness)[0].id;
    harness.key_press(egui::Key::W);
    harness.run_steps(3);
    assert_eq!(app(harness).tools.in_hand(), Tool::Repeat);
    own
}

/// Picks one object alone, by its row in the layers: the one sewn
/// `place`th among those of its name (the first sewn is the lowest row).
fn pick_in_layers(harness: &mut Harness<'_, App>, name: &str, place: usize) {
    let head = harness.get_by_label("Layers").rect();
    let mut rows: Vec<egui::Rect> = (harness.query_all_by_label(name))
        .map(|node| node.rect())
        .filter(|row| row.top() > head.bottom() && row.left() >= head.left() - 120.0)
        .collect();
    rows.sort_by(|a, b| b.top().total_cmp(&a.top()));
    let row = rows[place];
    harness.hover_at(row.center());
    harness.run_steps(1);
    harness.drag_at(row.center());
    harness.run_steps(1);
    harness.drop_at(row.center());
    harness.run_steps(3);
}

#[test]
fn copies_made_with_the_repeat_tool_follow_the_one_theyre_of() {
    let mut harness = at_work(Tool::Fill);
    for over in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(over.name(), true);
    }
    let own = a_box_to_repeat(&mut harness);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    let thread = |harness: &mut Harness<'_, App>, name: &str| {
        harness.get_by_label("Thread color").click();
        harness.run_steps(3);
        // (One chosen lately is offered twice: either is it.)
        let named = harness.query_all_by_label(name).next().expect("a thread of that name");
        named.click();
        harness.run_steps(3);
    };
    let threads = |harness: &mut Harness<'_, App>| -> Vec<Color> {
        objects(harness).iter().map(|object| object.thread).collect()
    };
    // Two more of the box, in a row: each says it's a copy of the box.
    stroke(&mut harness, &[(0.0, 0.0), (5.0, 0.0), (22.0, 0.0)]);
    let row = objects(&mut harness);
    assert_eq!(row.len(), 3);
    assert!(row[0].copy_of.is_none());
    assert!(row[1..].iter().all(|copy| copy.copy_of.is_some_and(|of| of.of == own)));
    let stand = sewn_round(&mut harness);

    // The box picked alone, and sewn in another thread: so are its
    // copies, one change.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(3);
    pick_in_layers(&mut harness, &row[0].name, 0);
    assert_eq!(picked(&mut harness), [own]);
    thread(&mut harness, "Red");
    let red = Color::rgb(0xC8, 0x10, 0x2E);
    assert_eq!(threads(&mut harness), [red; 3]);
    undo(&mut harness);
    assert_eq!(threads(&mut harness), [tools::FIRST_THREAD; 3]);
    thread(&mut harness, "Red");
    keep(&mut harness, "repeat-copies-follow");

    // Moved alone, with the arrows: its copies stay where they are, and
    // follow it still.
    for _ in 0..3 {
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowUp);
        harness.run_steps(2);
    }
    let moved = sewn_round(&mut harness);
    assert!((moved[0].min.y - (stand[0].min.y - 3.0)).abs() < 0.05, "{:?}", moved[0]);
    for (was, now) in stand[1..].iter().zip(&moved[1..]) {
        assert!(
            (was.min - now.min).length() < 0.05 && (was.max - now.max).length() < 0.05,
            "{now:?}"
        );
    }
    thread(&mut harness, "Brown");
    let brown = threads(&mut harness)[0];
    assert!(brown != red);
    assert_eq!(threads(&mut harness), [brown; 3]);

    // A copy sewn in another thread by itself is its own from then on:
    // it keeps its thread when the box's is changed, and the other
    // copy follows.
    pick_in_layers(&mut harness, &row[0].name, 1);
    assert_eq!(picked(&mut harness), [row[1].id]);
    thread(&mut harness, "White");
    let white = threads(&mut harness)[1];
    assert_eq!(threads(&mut harness), [brown, white, brown]);
    assert!(objects(&mut harness)[1].copy_of.is_none() && objects(&mut harness)[2].copy_of.is_some());
    pick_in_layers(&mut harness, &row[0].name, 0);
    thread(&mut harness, "Red");
    assert_eq!(threads(&mut harness), [red, white, red]);
    // All picked together and sewn in one thread: the copy that
    // followed still does.
    click_at(&mut harness, 40.0, 40.0);
    click_at(&mut harness, 0.0, -3.0);
    assert_eq!(picked(&mut harness).len(), 3);
    thread(&mut harness, "Black");
    assert!(objects(&mut harness)[2].copy_of.is_some_and(|of| of.of == own));
    let where_ = sewn_round(&mut harness);
    for (was, now) in moved.iter().zip(&where_) {
        assert!((was.min - now.min).length() < 0.05, "{now:?}");
    }
}

#[test]
fn the_repeat_tools_distance_moves_the_reflection_thats_picked() {
    let mut harness = at_work(Tool::Fill);
    let own = a_box_to_repeat(&mut harness);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    // (How far apart the bar says, mm.)
    let said = |harness: &Harness<'_, App>| -> f64 {
        let said = set_to(harness, "Distance");
        said.trim_end_matches(" mm")
            .parse()
            .unwrap_or_else(|_| panic!("{said}"))
    };
    in_repeats_bar(&harness, "Mirror").click();
    harness.run_steps(3);
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [own]);
    harness.get_by_label("Mirror horizontally").click();
    harness.run_steps(3);
    let two = sewn_round(&mut harness);
    assert!((two[1].min.x - two[0].max.x - 4.0).abs() < 0.3, "{two:?}");

    // The box and its reflection being what's picked, Distance sets how
    // far apart they are: the reflection is moved, the box isn't; one
    // change each time it's set.
    slide(&mut harness, "Distance", 0.5);
    let far = said(&harness);
    assert!((20.0..=40.0).contains(&far), "{far}");
    let apart = sewn_round(&mut harness);
    assert_eq!(apart.len(), 2);
    assert!((apart[0].min - two[0].min).length() < 0.05);
    assert!((apart[1].min.x - apart[0].max.x - far).abs() < 0.3, "{apart:?}");
    assert!((apart[1].min.y - apart[0].min.y).abs() < 0.3 && (apart[1].width() - two[1].width()).abs() < 0.05);
    assert_eq!(picked(&mut harness).len(), 2);
    keep(&mut harness, "repeat-mirror-distance");
    undo(&mut harness);
    let back = sewn_round(&mut harness);
    assert_eq!(back.len(), 2);
    assert!((back[1].min.x - back[0].max.x - 4.0).abs() < 0.3, "{back:?}");
    assert_eq!(set_to(&harness, "Distance"), "4 mm");

    // Picked again later, it says how far apart they are, and sets it
    // from there: also once they've been moved together.
    slide(&mut harness, "Distance", 0.5);
    click_at(&mut harness, 30.0, 30.0);
    assert!(picked(&mut harness).is_empty());
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(3);
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness).len(), 2);
    for _ in 0..5 {
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
        harness.run_steps(2);
    }
    harness.key_press(egui::Key::W);
    harness.run_steps(3);
    assert!((said(&harness) - far).abs() < 1e-6, "{}", said(&harness));
    slide(&mut harness, "Distance", 0.2);
    let nearer = said(&harness);
    assert!((5.0..=15.0).contains(&nearer), "{nearer}");
    let near = sewn_round(&mut harness);
    assert!((near[1].min.x - near[0].max.x - nearer).abs() < 0.3, "{near:?}");
    assert!((near[0].min.y - (two[0].min.y + 5.0)).abs() < 0.05 && (near[1].min.y - near[0].min.y).abs() < 0.3);
    for _ in 0..12 {
        if objects(&mut harness).len() > 1 {
            undo(&mut harness);
        }
    }

    // Both ways: the three reflections are moved, about the one middle.
    assert_eq!(objects(&mut harness).len(), 1);
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("Mirror both ways").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Distance"), "4 mm");
    slide(&mut harness, "Distance", 0.5);
    assert!((said(&harness) - far).abs() < 1e-6);
    let four = sewn_round(&mut harness);
    assert_eq!(four.len(), 4);
    let all = four.iter().fold(Rect::EMPTY, |all, each| all.union(*each));
    assert!((all.width() - (2.0 * two[0].width() + far)).abs() < 0.5, "{all:?}");
    assert!((all.height() - (2.0 * two[0].height() + far)).abs() < 0.5, "{all:?}");
    assert!((four[0].min - two[0].min).length() < 0.05);
    // With nothing picked, or what's picked no reflection, it's set for
    // the next one, and nothing is moved.
    click_at(&mut harness, 40.0, -40.0);
    assert!(picked(&mut harness).is_empty());
    slide(&mut harness, "Distance", 0.25);
    assert_eq!(sewn_round(&mut harness), four);
}

#[test]
fn the_repeat_tools_kaleidoscope_turns_every_other_copy_over_round_the_circle() {
    let mut harness = at_work(Tool::Fill);
    let own = a_box_to_repeat(&mut harness);
    // The fourth of the ways, between Circle and Mirror; set as a
    // circle is, but for Turn: its copies are turned as they go.
    let ways = ["Line", "Circle", "Kaleidoscope", "Mirror"].map(|way| in_repeats_bar(&harness, way).rect());
    assert!(ways.windows(2).all(|two| two[0].right() <= two[1].left()), "{ways:?}");
    in_repeats_bar(&harness, "Kaleidoscope").click();
    harness.run_steps(3);
    assert!(ringed(&in_repeats_bar(&harness, "Automatic")));
    assert_eq!(set_to(&harness, "Gap"), "2 mm");
    assert!(
        harness
            .query_all_by_label("Turn")
            .all(|node| node.rect().left() <= tools::WIDE_IN_TWO)
    );

    // As many as go round, in pairs: evenly, each as far from the
    // middle; every other one turned over, none over the next.
    let middle = pt(0.0, 22.0);
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [own]);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 10.0), (middle.x, middle.y)]);
    let ring = sewn_round(&mut harness);
    let standing = ring.len();
    assert!((8..=16).contains(&standing) && standing.is_multiple_of(2), "{standing}");
    let turn = std::f64::consts::TAU / standing as f64;
    for (at, copy) in ring.iter().enumerate() {
        let out = copy.center() - middle;
        let there = pt(0.0, -22.0).rotated(turn * at as f64);
        assert!((out - there).length() < 0.6, "{at}: {out:?} for {there:?}");
    }
    assert!(
        ring.windows(2)
            .all(|two| !two[0].inflated(-0.3).intersects(&two[1].inflated(-0.3)))
    );
    let made = objects(&mut harness);
    for (at, copy) in made.iter().enumerate().skip(1) {
        let by = copy.copy_of.expect("a copy").by;
        assert_eq!(by.determinant() < 0.0, at % 2 == 1, "{at}");
    }
    assert!(made[0].group.is_some() && made.iter().all(|object| object.group == made[0].group));
    assert_eq!(picked(&mut harness).len(), standing);
    keep(&mut harness, "repeat-kaleidoscope");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);

    // So many: an odd number asked for is one less, as they go in pairs.
    in_repeats_bar(&harness, "Automatic").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Count"), "8");
    app(&mut harness).tools.set.repeat_count = 7;
    harness.run_steps(2);
    click_at(&mut harness, 0.0, 0.0);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 10.0), (middle.x, middle.y)]);
    assert_eq!(objects(&mut harness).len(), 6);
}

/// Clicks twice on the cloth as a hand does, each press and each
/// letting go in a frame of its own, at a place in mm from the hoop's
/// middle. (For a harness whose steps are short, as above.)
fn click_twice_by_hand_at(harness: &mut Harness<'_, App>, x: f64, y: f64) {
    let at = app(harness).on_screen(pt(x, y));
    harness.hover_at(at);
    harness.run_steps(1);
    for _ in 0..2 {
        harness.drag_at(at);
        harness.run_steps(1);
        harness.drop_at(at);
        harness.run_steps(1);
    }
    harness.run_steps(2);
}

#[test]
fn lettering_clicked_twice_with_the_arrow_has_its_words_typed_again_and_clicked_twice_more_theyre_all_chosen() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    // (Long enough for the next click not to be one with the last.)
    let wait = |harness: &mut Harness<'_, App>| harness.run_steps(20);
    let text = |harness: &mut Harness<'_, App>| objects(harness)[0].lettering.as_ref().unwrap().text.clone();
    // Words, and a box beside them; the arrow in hand.
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(2);
    click_at(&mut harness, 0.0, -10.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Bom dia".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let words = objects(&mut harness)[0].id;
    // (A point of their thread some way along them: in a letter past
    // the first.)
    let on = {
        let round = objects(&mut harness)[0].path.tight_bounds();
        let along = f64::from(round.min.x as f32) + 0.7 * round.width();
        let threads = &app(&mut harness).document().threads;
        let on = (threads.iter().flat_map(|thread| thread.points.iter()))
            .min_by(|a, b| {
                (f64::from(a[0]) - along)
                    .abs()
                    .total_cmp(&(f64::from(b[0]) - along).abs())
            })
            .unwrap();
        (f64::from(on[0]), f64::from(on[1]))
    };
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    wait(&mut harness);

    // Clicked once, they're picked, as anything is: nothing's typed.
    click_at(&mut harness, 30.0, 30.0);
    wait(&mut harness);
    click_at(&mut harness, on.0, on.1);
    assert_eq!(picked(&mut harness), [words]);
    assert!(app(&mut harness).typing().is_none());
    wait(&mut harness);

    // Clicked twice, their words are typed again, the caret among them
    // where they were clicked and none of them chosen; the arrow's
    // still in hand.
    click_twice_by_hand_at(&mut harness, on.0, on.1);
    let (typed, caret, from) = app(&mut harness).typing().expect("the words typed again");
    assert_eq!(typed, "Bom dia");
    assert!(caret == from && (1..=6).contains(&caret), "{caret} {from}");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert_eq!(picked(&mut harness), [words]);
    // (Meanwhile the arrow's bar is away: its Delete isn't the words'.)
    assert!(harness.query_by_label("Delete").is_none());
    keep(&mut harness, "select-types-again");
    // What's typed goes in where the caret is, with the rest.
    harness.event(egui::Event::Text("!".into()));
    harness.run_steps(2);
    let (typed, ..) = app(&mut harness).typing().unwrap();
    assert!(typed.len() == 8 && typed.replace('!', "") == "Bom dia", "{typed}");
    wait(&mut harness);

    // Clicked twice among them, they're all chosen: what's typed next
    // is in their place.
    click_twice_by_hand_at(&mut harness, on.0, on.1);
    let (typed, caret, from) = app(&mut harness).typing().expect("still typed");
    assert_eq!((caret.min(from), caret.max(from)), (0, typed.chars().count()));
    keep(&mut harness, "select-types-all-chosen");
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).typing().map(|typing| typing.0).as_deref(), Some("Oi"));
    // Enter keeps them: the lettering's, picked, one change.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).typing().is_none());
    assert_eq!(
        (text(&mut harness), picked(&mut harness)),
        ("Oi".to_string(), vec![words])
    );
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    harness.get_by_label("Delete");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(text(&mut harness), "Bom dia");
    wait(&mut harness);

    // All at once, as clicks that come together do.
    click_twice_at(&mut harness, on.0, on.1);
    assert_eq!(
        app(&mut harness).typing().map(|typing| typing.0).as_deref(),
        Some("Bom dia")
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(app(&mut harness).typing().is_none());
    wait(&mut harness);

    // What isn't lettering is clicked twice to no end.
    let side = shape(&mut harness, "rectangle");
    harness.run_steps(2);
    wait(&mut harness);
    let at = objects(&mut harness)[1].path.tight_bounds().center();
    click_twice_by_hand_at(&mut harness, at.x, at.y);
    assert!(app(&mut harness).typing().is_none());
    assert_eq!(picked(&mut harness), [side]);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    wait(&mut harness);

    // With the Type tool one click is enough to type them again, as it
    // was, and the click after it only puts the caret: it takes two
    // among the words, once they're typed, to choose them all.
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(2);
    click_twice_by_hand_at(&mut harness, on.0, on.1);
    let (typed, caret, from) = app(&mut harness).typing().expect("typed again");
    assert_eq!((typed.as_str(), caret == from), ("Bom dia", true));
}

/// A change made to the design while a node of it is held ends the
/// drag: going back over the last change takes back how far the node
/// had gone, and what an agent makes of the design meanwhile stays as
/// the agent made it. The node isn't put back over the change, where
/// the hand had it of the outline as it was when it was pressed.
#[test]
fn a_change_made_to_the_design_under_a_drag_ends_the_drag() {
    use serde_json::json;
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    let id = shape(&mut harness, "rectangle");
    let nodes = |harness: &mut Harness<'_, App>| objects(harness)[0].nodes().unwrap();
    let corners = nodes(&mut harness);
    harness.get_by_label("Nodes").click();
    harness.run_steps(2);
    let corner = corners.points[0].at;
    let by = |harness: &mut Harness<'_, App>, x: f64, y: f64| app(harness).on_screen(pt(corner.x + x, corner.y + y));
    let (on, part, far) = (
        by(&mut harness, 0.0, 0.0),
        by(&mut harness, -3.0, -2.0),
        by(&mut harness, -6.0, -4.0),
    );

    // A corner held and taken some way, and the last change gone back
    // over with it still held: it's where it was, and stays there
    // however the pointer goes on and wherever it's let go.
    press(&mut harness, on);
    harness.hover_at(part);
    harness.run_steps(1);
    let taken = nodes(&mut harness).points[0].at;
    assert!(taken.distance(pt(corner.x - 3.0, corner.y - 2.0)) < 0.3, "{taken:?}");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(1);
    assert_eq!(nodes(&mut harness), corners);
    harness.hover_at(far);
    harness.run_steps(1);
    assert_eq!(nodes(&mut harness), corners);
    harness.drop_at(far);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);
    // (Pressed again, it's dragged as ever.)
    stroke(
        &mut harness,
        &[
            (corner.x, corner.y),
            (corner.x - 3.0, corner.y - 2.0),
            (corner.x - 6.0, corner.y - 4.0),
        ],
    );
    let again = nodes(&mut harness).points[0].at;
    assert!(again.distance(pt(corner.x - 6.0, corner.y - 4.0)) < 0.3, "{again:?}");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);

    // An agent moves the shape while the corner's held: it's where the
    // agent put it, the corner as far as it had been taken, and the
    // hand's hold of it is over.
    {
        let app = app(&mut harness);
        app.agents.listen_at(0);
        app.agents.lend(&mut app.settings);
    }
    harness.run_steps(2);
    let address = app(&mut harness).agents.address().expect("the server's address");
    press(&mut harness, on);
    harness.hover_at(part);
    harness.run_steps(1);
    called(
        &mut harness,
        &address,
        "transform_objects",
        json!({"design": "Untitled", "ids": [id], "move": [20, 0]}),
    );
    harness.run_steps(1);
    let moved = nodes(&mut harness);
    let there = pt(corner.x - 3.0 + 20.0, corner.y - 2.0);
    assert!(moved.points[0].at.distance(there) < 0.3, "{:?}", moved.points[0].at);
    assert!((1..4).all(|i| (moved.points[i].at.x - corners.points[i].at.x - 20.0).abs() < 1e-6));
    harness.hover_at(far);
    harness.run_steps(1);
    harness.drop_at(far);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), moved);
}

/// Nodes is a tool of its own, in the tools' bar under the arrow, and not
/// a button of the arrow's bar: in hand, the one object picked shows the
/// points of its outline, and the bar under the cloth is its own, with
/// Split; with the arrow in hand again, the frame is back.
#[test]
fn nodes_is_a_tool_of_its_own_in_the_tools_bar() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    let id = shape(&mut harness, "rectangle");
    let nodes = |harness: &mut Harness<'_, App>| objects(harness)[0].nodes().unwrap();
    let corners = nodes(&mut harness);
    let lit = |harness: &Harness<'_, App>, name: &str| ringed(&harness.get_by_label(name));

    // Its place is right under the arrow's, and N is its key.
    assert_eq!(tools::PLACES[Tool::Select.place() + 1], [Tool::Nodes]);
    assert_eq!(Tool::Nodes.hint(), "Nodes (N)");
    let place = |harness: &Harness<'_, App>, name: &str| harness.get_by_label(name).rect();
    let (arrow, tool, hand) = (
        place(&harness, "Select"),
        place(&harness, "Nodes"),
        place(&harness, "Hand"),
    );
    assert!(arrow.left() == tool.left() && arrow.bottom() <= tool.top() && tool.bottom() <= hand.top());
    assert!(lit(&harness, "Select") && !lit(&harness, "Nodes"));
    // The arrow's bar hasn't it any more (there's the one Nodes, in the
    // tools' bar: two would not be found by the name), nor Split.
    let copy = place(&harness, "Copy");
    assert!(tool.right() < copy.left(), "{tool:?} {copy:?}");
    assert!(harness.query_by_label("Split").is_none());

    // Taken by its key: what's picked stays picked, and the bar under
    // the cloth is the tool's own, Split waiting for a node to split.
    harness.key_press(egui::Key::N);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Nodes);
    assert!(lit(&harness, "Nodes") && !lit(&harness, "Select"));
    assert_eq!(picked(&mut harness), [id]);
    assert!(!can(&harness, "Split"));
    for name in ["Copy", "Round Corners", "Turn left", "Delete"] {
        assert!(harness.query_by_label(name).is_none(), "{name}");
    }
    keep(&mut harness, "nodes-tool");

    // A corner dragged goes where it's taken, and the rest stay.
    let corner = corners.points[0].at;
    let away = pt(corner.x - 6.0, corner.y - 4.0);
    let drag = |harness: &mut Harness<'_, App>| {
        stroke(
            harness,
            &[(corner.x, corner.y), (corner.x - 3.0, corner.y - 2.0), (away.x, away.y)],
        );
    };
    drag(&mut harness);
    let moved = nodes(&mut harness);
    assert!(moved.points[0].at.distance(away) < 0.3, "{:?}", moved.points[0].at);
    assert!((1..4).all(|i| moved.points[i] == corners.points[i]));
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);

    // On nothing, it lets go of what's picked, and there's no bar; on
    // an object, it picks it, as the arrow does, and its nodes show.
    click_at(&mut harness, 0.0, corners.points[0].at.y - 12.0);
    assert!(picked(&mut harness).is_empty());
    assert!(harness.query_by_label("Split").is_none());
    let side = corners.points[0].at.lerp(corners.points[1].at, 0.5);
    click_at(&mut harness, side.x, side.y);
    assert_eq!(picked(&mut harness), [id]);
    assert!(!can(&harness, "Split"));
    assert_eq!(nodes(&mut harness), corners);

    // With the arrow in hand again, the bar is the arrow's and the
    // frame is back: taken by the same corner, the whole of it goes.
    harness.key_press(egui::Key::V);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert!(harness.query_by_label("Split").is_none());
    harness.get_by_label("Copy");
    drag(&mut harness);
    let whole = nodes(&mut harness);
    assert!((1..4).any(|i| whole.points[i] != corners.points[i]), "{whole:?}");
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

    // Nodes in hand: Split is there, with no node picked to split yet.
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

    // The arrow in hand again: the frame's back, and its handles resize.
    harness.get_by_label("Select").click();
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

#[test]
fn the_arrow_keys_move_whats_picked_with_select_in_hand_a_tenth_of_a_millimetre_or_one_with_shift() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    let id = shape(&mut harness, "rectangle");
    let ctx = harness.ctx.clone();
    let middle = |harness: &mut Harness<'_, App>| objects(harness)[0].path.tight_bounds().center();
    let was = middle(&mut harness);
    let moved = |harness: &mut Harness<'_, App>, x: f64, y: f64| {
        let now = middle(harness);
        assert!((now - was - pt(x, y)).length() < 1e-6, "{:?}", now - was);
    };

    // Each press a tenth of a millimetre, that way; with Shift, a
    // millimetre. What's picked stays picked.
    for key in [egui::Key::ArrowRight, egui::Key::ArrowRight, egui::Key::ArrowUp] {
        harness.key_press(key);
        harness.run_steps(2);
    }
    moved(&mut harness, 0.2, -0.1);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    harness.run_steps(2);
    moved(&mut harness, -0.8, 0.9);
    assert_eq!(picked(&mut harness), [id]);

    // Each press is one change: going back over the last takes back
    // that press alone.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    moved(&mut harness, -0.8, -0.1);

    // Held, it goes on, a step each time the key repeats; and all it
    // went while it was held is one change, kept as it's let go.
    harness.key_down(egui::Key::ArrowRight);
    harness.run_steps(1);
    for _ in 0..4 {
        harness.event(egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(1);
    }
    moved(&mut harness, -0.3, -0.1);
    harness.key_up(egui::Key::ArrowRight);
    harness.run_steps(2);
    moved(&mut harness, -0.3, -0.1);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    moved(&mut harness, -0.8, -0.1);

    // With another tool in hand, or nothing picked, the keys move
    // nothing.
    app(&mut harness).tools.take(Tool::Run);
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    moved(&mut harness, -0.8, -0.1);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    moved(&mut harness, -0.8, -0.1);
}

#[test]
fn delete_with_a_node_picked_takes_that_node_away_and_not_the_object() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 1.0 / 30.0);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    let id = shape(&mut harness, "rectangle");
    let nodes = |harness: &mut Harness<'_, App>| objects(harness)[0].nodes().unwrap();
    let corners = nodes(&mut harness);
    assert_eq!(corners.points.len(), 4);
    harness.get_by_label("Nodes").click();
    harness.run_steps(2);
    let ctx = harness.ctx.clone();

    // A corner clicked is picked; Delete takes it away, and the object
    // stays, picked, its nodes showing: one change.
    let corner = corners.points[1].at;
    click_at(&mut harness, corner.x, corner.y);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    let fewer = nodes(&mut harness);
    assert_eq!(fewer.points.len(), 3);
    assert!(fewer.points.iter().all(|node| node.at != corner));
    assert_eq!(picked(&mut harness), [id]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(nodes(&mut harness), corners);

    // Backspace (a Mac's delete) does it as well.
    let corner = corners.points[2].at;
    click_at(&mut harness, corner.x, corner.y);
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(nodes(&mut harness).points.len(), 3);

    // With none picked (the one taken away was), pressed again, it
    // takes nothing away: neither a node nor the object.
    let left = nodes(&mut harness);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(nodes(&mut harness), left);

    // Down to three of a shape, a node picked isn't taken away, and
    // nor is the object.
    click_at(&mut harness, left.points[0].at.x, left.points[0].at.y);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(nodes(&mut harness), left);

    // With the arrow in hand, Delete takes the object away, as ever.
    harness.get_by_label("Select").click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [id]);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());
}

#[test]
fn the_layers_are_in_a_panel_down_the_right_that_the_bar_puts_away() {
    let mut harness = at_work(Tool::Line);
    // Nothing in the design yet: the panel says so, under its title.
    let window = harness.ctx.content_rect();
    let panel = window.right() - panels::WIDE;
    let title = harness.get_by_label("Layers").rect();
    assert!(
        title.left() > panel && (52.0..92.0).contains(&title.center().y),
        "{title:?}"
    );
    // (So does the sequence, under the layers.)
    let nothing: Vec<egui::Rect> = (harness.query_all_by_label("Nothing drawn yet."))
        .map(|said| said.rect())
        .collect();
    assert!(
        nothing.len() == 2 && nothing.iter().all(|said| said.left() > panel),
        "{nothing:?}"
    );

    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let (first, second) = (drawn[0].name.clone(), drawn[1].name.clone());
    assert_eq!(harness.query_all_by_label("Nothing drawn yet.").count(), 0);
    // A row each under the title, the last sewn at the top.
    let rows = [
        harness.get_by_label(&first).rect(),
        harness.get_by_label(&second).rect(),
    ];
    assert!(
        rows[1].left() >= panel && rows[1].top() >= title.bottom() && rows[1].bottom() <= rows[0].top() + 0.5,
        "{rows:?}"
    );
    // The cloth has the room that's left: what's on it is clear of the panel.
    assert!(app(&mut harness).on_screen(pt(50.0, 0.0)).x < panel);

    // A click on one picks it out, alone.
    harness.get_by_label(&second).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [drawn[1].id]);
    keep(&mut harness, "layers");
    harness.get_by_label(&first).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [drawn[0].id]);
    // Its check picks it with the others, or lets it go.
    harness.get_by_label(&format!("Select {second}")).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [drawn[0].id, drawn[1].id]);
    harness.get_by_label(&format!("Deselect {first}")).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [drawn[1].id]);

    // Its eye takes it off the cloth: it's in the design still, and its
    // row says how many stitches it would be; nothing of it is sewn.
    let both = app(&mut harness).document().stats.stitches;
    under_head(&harness, "Layers", &format!("Hide {first}")).click();
    harness.run_steps(2);
    assert!(objects(&mut harness)[0].hidden);
    let one = app(&mut harness).document().stats.stitches;
    assert!(one > 0 && one < both, "{one} of {both}");
    harness.get_by_label(&first);
    keep(&mut harness, "layers-hidden");
    under_head(&harness, "Layers", &format!("Show {first}")).click();
    harness.run_steps(2);
    assert!(!objects(&mut harness)[0].hidden);
    assert_eq!(app(&mut harness).document().stats.stitches, both);
    // (Each a change to go back over.)
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(objects(&mut harness)[0].hidden);
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(2);

    // Its lock keeps it where it is.
    harness.get_by_label(&format!("Lock {second}")).click();
    harness.run_steps(2);
    assert!(objects(&mut harness)[1].locked);
    harness.get_by_label(&format!("Unlock {second}")).click();
    harness.run_steps(2);
    assert!(!objects(&mut harness)[1].locked);

    // F2 names the one that's picked: typed in its row, kept with Enter.
    harness.key_press(egui::Key::F2);
    harness.run_steps(3);
    harness.event(egui::Event::Text("Stem".into()));
    harness.run_steps(2);
    keep(&mut harness, "layers-naming");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[1].name, "Stem");
    harness.get_by_label("Stem");
    // Escape gives up what's typed, and no name is no change.
    harness.key_press(egui::Key::F2);
    harness.run_steps(3);
    harness.event(egui::Event::Text("Other".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[1].name, "Stem");

    // Its menu: another of it, which is what's picked then; or none of it.
    harness.get_by_label(&first).click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Copy").click();
    harness.run_steps(3);
    let with = objects(&mut harness);
    assert_eq!(with.len(), 3);
    assert_eq!(picked(&mut harness), [with[1].id]);
    let copy = with[1].name.clone();
    harness.get_by_label(&copy).click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    // (A locked one has no Delete in its menu.)
    harness.get_by_label("Lock Stem").click();
    harness.run_steps(2);
    harness.get_by_label("Stem").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Copy");
    assert!(harness.query_by_label("Delete").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    // At the bar's right end, the button that puts the panel away, to
    // a bar of icons: the cloth has the room that leaves, and the
    // button brings the panel back.
    let hide = harness.get_by_label("Hide panel").rect();
    assert!(
        hide.right() > window.right() - 16.0 && hide.center().y < 52.0,
        "{hide:?}"
    );
    let before = app(&mut harness).on_screen(pt(0.0, 0.0)).x;
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.panels_hidden);
    assert!(harness.query_by_label("2 layers").is_none() && harness.query_by_label("Stem").is_none());
    assert!(app(&mut harness).on_screen(pt(0.0, 0.0)).x > before + 100.0);
    keep(&mut harness, "layers-away");
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.panels_hidden);
    harness.get_by_label("Layers");
    harness.get_by_label("Stem");
}

#[test]
fn layers_are_picked_together_with_ctrl_held_and_in_a_row_with_shift() {
    let mut harness = at_work(Tool::Line);
    // (The panels under the layers folded, for the five to be in sight.)
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    for down in [-20.0, -10.0, 0.0, 10.0, 20.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let click = |harness: &mut Harness<'_, App>, at: usize, held: egui::Modifiers| {
        harness.get_by_label(&drawn[at].name).click_modifiers(held);
        harness.run_steps(2);
    };
    let (ctrl, shift) = (egui::Modifiers::COMMAND, egui::Modifiers::SHIFT);

    // With Ctrl held, one more of them is picked, or one of them let go.
    click(&mut harness, 1, egui::Modifiers::NONE);
    click(&mut harness, 3, ctrl);
    assert_eq!(picked(&mut harness), [ids[1], ids[3]]);
    click(&mut harness, 1, ctrl);
    assert_eq!(picked(&mut harness), [ids[3]]);
    // (The Mac's Ctrl does it as its ⌘ does.)
    click(&mut harness, 0, egui::Modifiers::CTRL);
    assert_eq!(picked(&mut harness), [ids[0], ids[3]]);

    // With Shift held, all from the one last clicked through to it: up
    // the list or down it, in place of what was picked.
    click(&mut harness, 1, egui::Modifiers::NONE);
    click(&mut harness, 3, shift);
    assert_eq!(picked(&mut harness), ids[1..=3]);
    click(&mut harness, 0, shift);
    assert_eq!(picked(&mut harness), ids[0..=1]);
    keep(&mut harness, "layers-together");
    // With both held, besides what was picked.
    click(&mut harness, 4, ctrl);
    click(&mut harness, 3, shift | ctrl);
    assert_eq!(picked(&mut harness), [ids[0], ids[1], ids[3], ids[4]]);
    // After a check, it's from the one checked.
    click(&mut harness, 0, egui::Modifiers::NONE);
    harness.get_by_label(&format!("Select {}", drawn[2].name)).click();
    harness.run_steps(2);
    click(&mut harness, 4, shift);
    assert_eq!(picked(&mut harness), ids[2..=4]);
    // With nothing picked, the one clicked alone.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    click(&mut harness, 2, shift);
    assert_eq!(picked(&mut harness), [ids[2]]);
    // A plain click is that one alone again.
    click(&mut harness, 4, egui::Modifiers::NONE);
    assert_eq!(picked(&mut harness), [ids[4]]);
}

/// Three level lines down the cloth, with Select in hand and the panels
/// under the layers folded, for the layers' rows to be in sight.
fn three_lines<'a>() -> (Harness<'a, App>, Vec<Object>) {
    let mut harness = at_work(Tool::Line);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    for down in [-20.0, 0.0, 20.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    (harness, drawn)
}

#[test]
fn whats_picked_is_made_a_group_thats_picked_moved_and_listed_as_one() {
    let (mut harness, drawn) = three_lines();
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let can =
        |harness: &Harness<'_, App>, label: &str| !harness.get_by_label_contains(label).accesskit_node().is_disabled();
    let groups = |harness: &mut Harness<'_, App>| app(harness).document().design.groups.clone();

    // One thing picked is no group to make; two are.
    click_at(&mut harness, 0.0, -20.0);
    assert_eq!(picked(&mut harness), [ids[0]]);
    assert!(!can(&harness, "Group (") && !can(&harness, "Ungroup ("));
    harness
        .get_by_label(&drawn[1].name)
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    assert!(can(&harness, "Group ("));
    harness.get_by_label_contains("Group (").click();
    harness.run_steps(2);
    let made = groups(&mut harness);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].name, "Group 1");
    let now = objects(&mut harness);
    assert_eq!(
        (now[0].group, now[1].group, now[2].group),
        (Some(made[0].id), Some(made[0].id), None)
    );
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    assert!(!can(&harness, "Group (") && can(&harness, "Ungroup ("));
    // The layers have its row, over the rows of what's in it.
    let head = harness.get_by_label("Group 1").rect();
    let (first, second) = (
        harness.get_by_label(&drawn[0].name).rect(),
        harness.get_by_label(&drawn[1].name).rect(),
    );
    assert!(
        head.bottom() <= second.top() + 1.0 && second.bottom() <= first.top() + 1.0,
        "{head} {second} {first}"
    );
    keep(&mut harness, "layers-group");

    // A click on one of them on the cloth picks the group whole, and
    // it's moved as one; so does a band drawn over one of them.
    click_at(&mut harness, 40.0, 40.0);
    assert!(picked(&mut harness).is_empty());
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    stroke(&mut harness, &[(0.0, 0.0), (0.0, 3.0), (0.0, 5.0)]);
    let moved = objects(&mut harness);
    for at in [0, 1] {
        let (was, is) = (drawn[at].path.tight_bounds(), moved[at].path.tight_bounds());
        assert!((is.min.y - was.min.y - 5.0).abs() < 0.01, "{at}: {was:?} {is:?}");
    }
    assert_eq!(moved[2].path, drawn[2].path);
    click_at(&mut harness, 40.0, 40.0);
    stroke(&mut harness, &[(-40.0, -22.0), (-20.0, -12.0), (-10.0, -10.0)]);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);

    // In the layers, a row of one of them picks it alone; the group's
    // row, all of it. Folded, its rows are put away.
    harness.get_by_label(&drawn[0].name).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[0]]);
    harness.get_by_label("Group 1").click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    harness.get_by_label("Fold Group 1").click();
    harness.run_steps(2);
    assert!(harness.query_by_label(&drawn[0].name).is_none() && harness.query_by_label(&drawn[1].name).is_none());
    harness.get_by_label(&drawn[2].name);
    harness.get_by_label("Unfold Group 1").click();
    harness.run_steps(2);
    harness.get_by_label(&drawn[0].name);

    // Its eye takes all of it off the cloth, and puts it back.
    harness.get_by_label("Hide Group 1").click();
    harness.run_steps(2);
    let off = objects(&mut harness);
    assert_eq!((off[0].hidden, off[1].hidden, off[2].hidden), (true, true, false));
    harness.get_by_label("Show Group 1").click();
    harness.run_steps(2);
    assert!(objects(&mut harness).iter().all(|object| !object.hidden));

    // Ungrouped with its keys, they're loose again, and still picked;
    // grouped again with the others' keys. Each is one change.
    harness.get_by_label("Group 1").click();
    harness.run_steps(2);
    let (group, ungroup) = (
        egui::Modifiers::COMMAND,
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    );
    harness.key_press_modifiers(ungroup, egui::Key::G);
    harness.run_steps(2);
    assert!(groups(&mut harness).is_empty());
    assert!(objects(&mut harness).iter().all(|object| object.group.is_none()));
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    assert!(harness.query_by_label("Group 1").is_none());
    harness.key_press_modifiers(group, egui::Key::G);
    harness.run_steps(2);
    assert_eq!(groups(&mut harness).len(), 1);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(groups(&mut harness).is_empty());

    // A layer's menu makes the group too, and undoes it.
    harness.get_by_label(&drawn[1].name).click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Group").click();
    harness.run_steps(2);
    assert_eq!(groups(&mut harness).len(), 1);
    harness.get_by_label(&drawn[1].name).click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Ungroup").click();
    harness.run_steps(2);
    assert!(groups(&mut harness).is_empty());
}

#[test]
fn the_layers_have_folders_that_are_named_hidden_locked_and_taken_away() {
    let (mut harness, drawn) = three_lines();
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let folders = |harness: &mut Harness<'_, App>| app(harness).document().design.layers.clone();
    let order = |harness: &mut Harness<'_, App>| objects(harness).iter().map(|object| object.id).collect::<Vec<_>>();

    // A new folder, from Add in the layers' head, has what's picked in
    // it, and is named at once: it's sewn after what's in none.
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness), [ids[1]]);
    harness.get_by_label("Add").click();
    harness.run_steps(2);
    harness.get_by_label("New Folder").click();
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("Front".into()));
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let made = folders(&mut harness);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].name, "Front");
    let front = made[0].id;
    assert_eq!(order(&mut harness), [ids[0], ids[2], ids[1]]);
    assert_eq!(objects(&mut harness)[2].layer, Some(front));
    // Its row is over the row of what's in it, which is set in.
    let head = harness.get_by_label("Front").rect();
    let inside = harness.get_by_label(&drawn[1].name).rect();
    let loose = harness.get_by_label(&drawn[2].name).rect();
    assert!(
        head.bottom() <= inside.top() + 1.0 && inside.bottom() <= loose.top() + 1.0,
        "{head} {inside} {loose}"
    );
    keep(&mut harness, "layers-folder");

    // Its row picks what's in it; its eye takes it all off the cloth,
    // and none of it is sewn; its lock keeps the arrow off it.
    click_at(&mut harness, 40.0, 40.0);
    harness.get_by_label("Front").click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[1]]);
    let sewn = app(&mut harness).document().stats.stitches;
    harness.get_by_label("Hide Front").click();
    harness.run_steps(2);
    assert!(folders(&mut harness)[0].hidden);
    assert!(app(&mut harness).document().stats.stitches < sewn);
    harness.get_by_label("Show Front").click();
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().stats.stitches, sewn);
    harness.get_by_label("Lock Front").click();
    harness.run_steps(2);
    assert!(folders(&mut harness)[0].locked);
    click_at(&mut harness, 40.0, 40.0);
    click_at(&mut harness, 0.0, 0.0);
    assert!(picked(&mut harness).is_empty());
    harness.get_by_label("Unlock Front").click();
    harness.run_steps(2);

    // A layer's menu puts it in a folder, and takes it out of them all.
    harness.get_by_label(&drawn[0].name).click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Move to Folder").click();
    harness.run_steps(2);
    let named: Vec<_> = harness.query_all_by_label("Front").collect();
    assert_eq!(named.len(), 2, "its row, and it in the menu");
    let item = named
        .iter()
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap();
    item.click();
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[2], ids[1], ids[0]]);
    assert_eq!(objects(&mut harness)[2].layer, Some(front));
    harness.get_by_label(&drawn[1].name).click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Move to Folder").click();
    harness.run_steps(2);
    harness.get_by_label("No Folder").click();
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[2], ids[1], ids[0]]);
    assert_eq!(objects(&mut harness)[1].layer, None);

    // Folded, what's in it has no row.
    harness.get_by_label("Fold Front").click();
    harness.run_steps(2);
    assert!(harness.query_by_label(&drawn[0].name).is_none());
    harness.get_by_label("Unfold Front").click();
    harness.run_steps(2);

    // Removed, what was in it stays, in no folder; deleted with what's
    // in it, that goes too. Each is one change to go back over.
    harness.get_by_label("Front").click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Remove Folder").click();
    harness.run_steps(2);
    assert!(folders(&mut harness).is_empty());
    assert_eq!(objects(&mut harness).len(), 3);
    assert!(objects(&mut harness).iter().all(|object| object.layer.is_none()));
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(folders(&mut harness).len(), 1);
    harness.get_by_label("Front").click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Delete Folder and Contents").click();
    harness.run_steps(2);
    assert!(folders(&mut harness).is_empty());
    assert_eq!(order(&mut harness), [ids[2], ids[1]]);
}

#[test]
fn a_layer_clicked_twice_is_given_another_name_in_its_row() {
    // (Two clicks four tenths of a second apart, as an unhurried hand
    // makes them: each step here is a tenth, and a click is four.)
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 0.1);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    // Twice on its name, as a mouse clicks: down and up, down and up.
    let at = harness.get_by_label(&drawn[0].name).rect().center();
    harness.hover_at(at);
    harness.run_steps(1);
    for _ in 0..2 {
        harness.drag_at(at);
        harness.drop_at(at);
    }
    harness.run_steps(4);
    assert_eq!(picked(&mut harness), [drawn[0].id]);
    // The field's there in its row, with the keys, the name all chosen:
    // what's typed takes its place.
    let field = field(&harness).rect();
    assert!(field.contains(at), "{field:?} {at:?}");
    harness.event(egui::Event::Text("Stem".into()));
    harness.run_steps(2);
    keep(&mut harness, "layers-clicked-twice");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[0].name, "Stem");
    // Left by a click elsewhere, what's typed is kept too.
    let at = harness.get_by_label(&drawn[1].name).rect().center();
    harness.hover_at(at);
    harness.run_steps(1);
    for _ in 0..2 {
        harness.drag_at(at);
        harness.drop_at(at);
    }
    harness.run_steps(4);
    harness.event(egui::Event::Text("Leaf".into()));
    harness.run_steps(2);
    harness.get_by_label("Stem").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[1].name, "Leaf");
    // Its menu names it too.
    harness.get_by_label("Leaf").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Rename").click();
    harness.run_steps(4);
    harness.event(egui::Event::Text("Petal".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[1].name, "Petal");
}

/// Draws until the design's issues are those of the design as it is.
fn checked(harness: &mut Harness<'_, App>) {
    for _ in 0..500 {
        harness.run_steps(1);
        if app(harness).document().is_checked() {
            harness.run_steps(1);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the design's issues weren't found");
}

#[test]
fn whats_likely_to_go_wrong_is_signed_on_its_layer_and_listed() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    checked(&mut harness);
    // Nothing wrong with it: no sign on it. The way to the list is in
    // the window's foot all the same, before the app's version.
    assert!(app(&mut harness).document().issues().is_empty());
    assert!(harness.query_by_label("Has issues").is_none());
    let (none, version) = (
        harness.get_by_label("Issues").rect(),
        harness.get_by_label(&format!("v{}", update::VERSION)).rect(),
    );
    assert!(none.right() <= version.left() - 7.5 && version.left() - none.right() < 10.0);
    keep(&mut harness, "issues-none-foot");

    // A scrap of thread that won't hold, and a line past the hoop's edge.
    stroke(&mut harness, &[(0.0, 30.0), (1.2, 30.0)]);
    stroke(&mut harness, &[(30.0, 10.0), (60.0, 10.0)]);
    checked(&mut harness);
    let drawn = objects(&mut harness);
    let found: Vec<(&str, Option<ObjectId>)> = (app(&mut harness).document().issues().iter())
        .map(|issue| (issue.title(), issue.object))
        .collect();
    assert_eq!(
        found,
        [
            ("Past the hoop's edge", None),
            ("Thread too short to hold", Some(drawn[1].id))
        ]
    );
    // The sign's on the layer it's about, after its stitches, and on no other.
    let signs: Vec<egui::Rect> = harness
        .query_all_by_label("Has issues")
        .map(|sign| sign.rect())
        .collect();
    let row = harness.get_by_label(&drawn[1].name).rect();
    assert_eq!(signs.len(), 1);
    assert!(
        row.contains(signs[0].center()) && signs[0].center().y > row.center().y,
        "{signs:?} {row:?}"
    );
    // And in the window's foot, at its right end, just before the
    // app's version, whatever they're about: it opens the list. The
    // panel's head has none.
    let (foot, sign, version) = (
        harness.get_by_label("Fit the hoop").rect(),
        harness.get_by_label("Issues").rect(),
        harness.get_by_label(&format!("v{}", update::VERSION)).rect(),
    );
    assert!(
        sign.right() <= version.left() - 7.5 && version.left() - sign.right() < 10.0,
        "{sign:?} {version:?}"
    );
    assert!((sign.center().y - foot.center().y).abs() < 2.0, "{sign:?} {foot:?}");
    // The sign is where it was with nothing found, and how many there
    // are is said just before it; that opens the list as the sign does.
    assert!((sign.center().x - none.center().x).abs() < 1.0, "{sign:?} {none:?}");
    let count = harness.get_by_label("2 issues").rect();
    assert!(
        count.right() <= sign.left() && sign.left() - count.right() < 4.0,
        "{count:?} {sign:?}"
    );
    assert!((count.center().y - sign.center().y).abs() < 2.0);
    harness.get_by_label("2 issues").click();
    harness.run_steps(3);
    harness.get_by_label("Past the hoop's edge");
    key(&mut harness, egui::Key::Escape);
    keep(&mut harness, "layers-issues");
    // (It's there with the panels put away, too.)
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!((harness.get_by_label("Issues").rect().center().x - sign.center().x).abs() < 1.0);
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    // The list: the most serious first, each with what it is.
    let (whole, short) = (
        harness.get_by_label("Past the hoop's edge").rect(),
        harness.get_by_label("Thread too short to hold").rect(),
    );
    assert!(whole.bottom() <= short.top() + 0.5, "{whole:?} {short:?}");
    keep(&mut harness, "issues");
    // Done closes it; so does Escape.
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Done").is_none());
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Done").is_none());
    assert!(picked(&mut harness).is_empty());

    // One about a layer, chosen, picks that layer out with the arrow in
    // hand, and closes the list.
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    harness.get_by_label("Thread too short to hold").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Done").is_none());
    assert_eq!(picked(&mut harness), [drawn[1].id]);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);

    // Put right, an issue's sign goes: the layer's with the layer, the
    // head's once nothing's left to say.
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    checked(&mut harness);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(harness.query_by_label("Has issues").is_none());
    harness.get_by_label("Issues");
    harness.get_by_label(&drawn[2].name).click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    checked(&mut harness);
    // (With nothing left to say, it's where it was, saying so.)
    assert!((harness.get_by_label("Issues").rect().center().x - sign.center().x).abs() < 1.0);
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    harness.get_by_label("No issues");
}

#[test]
fn the_layers_panel_has_its_order_its_menu_and_its_foot() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    // Its foot says how many layers there are, and stands on the head
    // of the sequence, docked under it at the same side: whose own
    // foot stands on the head of the stitch panel, the last down the
    // side, which stands on the window's foot: neither over it nor
    // behind it.
    let foot = harness.get_by_label("Fit the hoop").rect();
    let none = harness.get_by_label("0 layers").rect();
    assert!(none.left() > window.right() - panels::WIDE, "{none:?}");
    let under = harness.get_by_label("Sequence").rect();
    assert!(
        none.bottom() <= under.top() && none.bottom() > under.top() - 26.0,
        "{none:?} {under:?}"
    );
    let (whole, last) = (
        harness.get_by_label("0 colors · 0 stitches").rect(),
        harness.get_by_label("Stitch").rect(),
    );
    assert!(
        whole.bottom() <= last.top() && whole.bottom() > last.top() - 26.0,
        "{whole:?} {last:?}"
    );
    let kind = harness.get_by_label("Fill").rect();
    assert!(
        kind.top() > last.bottom() && kind.bottom() < foot.top(),
        "{kind:?} {foot:?}"
    );
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    harness.get_by_label("1 layer");
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    harness.run_steps(2);
    let counted = harness.get_by_label("3 layers").rect();
    assert!((counted.center().y - none.center().y).abs() < 1.0);
    let drawn = objects(&mut harness);
    let tops = |harness: &Harness<'_, App>| -> Vec<f32> {
        (drawn.iter())
            .map(|object| harness.get_by_label(&object.name).rect().top())
            .collect()
    };
    // The rows are between the panel's head and its foot.
    let title = harness.get_by_label("Layers").rect();
    let listed = tops(&harness);
    assert!(
        listed[2] >= title.bottom() && listed[0] + 48.0 <= counted.top(),
        "{listed:?}"
    );

    // In its head, at the right, side by side: Add first, then the
    // order, its menu, and last of all the pin.
    let (add, order, menu) = (
        in_head(&harness, "Layers", "Add").rect(),
        harness.get_by_label("List in Sewing Order").rect(),
        in_head(&harness, "Layers", "Panel options").rect(),
    );
    let pin = in_head(&harness, "Layers", "Pin").rect();
    assert!(
        add.left() > title.right() && add.right() <= order.left() && add.right() > order.left() - 4.0,
        "{add:?} {order:?}"
    );
    assert!(
        order.right() <= menu.left() && order.right() > menu.left() - 4.0,
        "{order:?} {menu:?}"
    );
    assert!(
        menu.right() <= pin.left() && menu.right() > pin.left() - 4.0 && pin.right() > window.right() - 12.0,
        "{menu:?} {pin:?}"
    );
    assert!((pin.center().y - order.center().y).abs() < 0.5 && pin.size() == order.size());
    assert!(add.size() == order.size() && (add.center().y - order.center().y).abs() < 0.5);
    assert!((order.center().y - title.center().y).abs() < 2.0 && (menu.center().y - title.center().y).abs() < 2.0);
    // The button's off at first: the last sewn is at the top. On,
    // they're listed in the order they're sewn, the first at the top.
    assert!(!app(&mut harness).settings.layers_in_sewing_order);
    assert!(listed[2] < listed[1] && listed[1] < listed[0], "{listed:?}");
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.layers_in_sewing_order);
    let turned = tops(&harness);
    assert!(turned[0] < turned[1] && turned[1] < turned[2], "{turned:?}");
    assert_eq!(turned[0], listed[2]);
    keep(&mut harness, "layers-sewing-order");
    // (With Shift held, a click still picks all between the two.)
    harness.get_by_label(&drawn[2].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[0].name)).click_modifiers(egui::Modifiers::SHIFT);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness).len(), 3);
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.layers_in_sewing_order);
    assert_eq!(tops(&harness), listed);

    // Its menu docks the panels at the window's other side: it offers
    // the left while they're at the right, and nothing of the right.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Dock Right").is_none());
    harness.get_by_label("Float");
    keep(&mut harness, "layers-menu");
    harness.get_by_label("Dock Left").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Left);
    assert!(harness.query_by_label("Dock Left").is_none());
    // At the left they're beside the tools, the cloth to their right,
    // and still stand on the foot.
    let title = harness.get_by_label("Layers").rect();
    assert!(
        title.left() > tools::WIDE && title.right() < tools::WIDE + panels::WIDE,
        "{title:?}"
    );
    assert!(app(&mut harness).on_screen(pt(-50.0, 0.0)).x > tools::WIDE + panels::WIDE);
    let counted = harness.get_by_label("3 layers").rect();
    assert!(
        counted.left() > tools::WIDE && counted.bottom() <= foot.top() - 1.0,
        "{counted:?}"
    );
    keep(&mut harness, "layers-left");
    // The bar's button puts them away and brings them back there.
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("3 layers").is_none());
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert!(harness.get_by_label("Layers").rect().left() < tools::WIDE + panels::WIDE);
    // There, the menu offers the right, and nothing of the left.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Dock Left").is_none());
    harness.get_by_label("Dock Right").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Right);
    assert!(harness.get_by_label("Layers").rect().left() > window.right() - panels::WIDE);
}

#[test]
fn the_clean_view_has_neither_the_tools_nor_the_panels_until_its_pressed_again() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    // Its button is beside the one that puts the panels away, at the
    // bar's right end.
    let (clean, hide) = (
        harness.get_by_label("Clean view").rect(),
        harness.get_by_label("Hide panel").rect(),
    );
    assert!(
        clean.right() <= hide.left() && clean.right() > hide.left() - 12.0 && hide.right() > window.right() - 16.0,
        "{clean:?} {hide:?}"
    );
    assert!((clean.center().y - hide.center().y).abs() < 0.5 && clean.size() == hide.size());
    let (select, layers, foot) = (
        harness.get_by_label("Select").rect(),
        harness.get_by_label("Layers").rect(),
        harness.get_by_label("Fit the hoop").rect(),
    );
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));

    // Pressed, the tools and the panels are gone, and the cloth has
    // their room, from the window's left edge to its right; the bar,
    // the tabs and the foot are there still.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    assert!(harness.query_by_label("Select").is_none() && harness.query_by_label("Layers").is_none());
    assert!(harness.query_by_label("1 layer").is_none());
    let cleared = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(
        (cleared.x - window.center().x).abs() < 20.0 && cleared.x > middle.x,
        "{cleared:?} {middle:?}"
    );
    assert!(harness.get_by_label("Fit the hoop").rect().left() < foot.left());
    assert!(harness.query_all_by_label("Untitled").count() >= 1);
    harness.get_by_label("Player");
    keep(&mut harness, "clean-view");
    // (The Hand's key takes it still; the other button has nothing
    // to put away.)
    harness.key_press(egui::Key::H);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Hand);
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.panels_hidden);

    // Pressed again, all is back as it was.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).clean);
    assert_eq!(harness.get_by_label("Select").rect(), select);
    assert_eq!(harness.get_by_label("Layers").rect(), layers);
    assert_eq!(harness.get_by_label("Fit the hoop").rect(), foot);
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);

    // Panels that were put away are put away still when it's back:
    // the bar of their icons, which the clean view hasn't either.
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("1 layer").is_none());
    harness.get_by_label("Layers");
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Select").is_none() && harness.query_by_label("Layers").is_none());
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Select").rect(), select);
    assert!(harness.query_by_label("1 layer").is_none());
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Layers").rect(), layers);
}

#[test]
fn the_clean_view_has_none_of_the_tools_bars_under_the_cloth_either() {
    // With the arrow and something picked, there's the bar of what's
    // done to it, under the cloth.
    let mut harness = at_work(Tool::Select);
    let leaf = shape(&mut harness, "circle");
    harness.run_steps(2);
    for name in ["Round Corners", "Copy", "Delete"] {
        harness.get_by_label(name);
    }
    // The clean view hasn't it, though the leaf is picked still.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    assert_eq!(picked(&mut harness), [leaf]);
    for name in ["Round Corners", "Copy", "Delete", "Turn left"] {
        assert!(harness.query_by_label(name).is_none(), "{name}");
    }
    keep(&mut harness, "clean-view-picked");
    // Nor the bar of how a tool is set, with another tool in hand.
    app(&mut harness).tools.take(Tool::Eraser);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Eraser);
    assert!(
        harness
            .query_all_by_role(egui::accesskit::Role::Slider)
            .next()
            .is_none()
    );
    assert!(harness.query_by_label("Square eraser").is_none());
    // Pressed again, the tool's bar is back; and with the arrow, the
    // bar of what's picked.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    slider(&harness, "Size");
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [leaf]);
    for name in ["Round Corners", "Copy", "Delete"] {
        harness.get_by_label(name);
    }
}

#[test]
fn put_away_the_docked_panels_are_a_bar_of_icons_that_bring_them_out_beside_it() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let foot = harness.get_by_label("Fit the hoop").rect();
    // The panel's head has the arrow that folds it, then its icon, then
    // its name: the name is 8 after the icon, 8 + 22 + 4 + 18 + 8 from
    // the panel's edge.
    let title = harness.get_by_label("Layers").rect();
    assert!(
        (title.left() - (window.right() - panels::WIDE + 60.0)).abs() < 1.5,
        "{title:?}"
    );
    let arrow = harness.get_by_label("Collapse Layers").rect();
    assert!(
        (arrow.left() - (window.right() - panels::WIDE + 8.0)).abs() < 1.5 && arrow.right() < title.left() - 18.0,
        "{arrow:?}"
    );
    // Where each "Layers" is: the panel's title, and the bar's icon.
    let named = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        let mut all: Vec<egui::Rect> = harness.query_all_by_label("Layers").map(|node| node.rect()).collect();
        all.sort_by(|a, b| a.left().total_cmp(&b.left()));
        all
    };
    let press = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(1);
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run_steps(3);
    };

    // Put away, they're a bar 44 wide down the same side, from under
    // the bar to the foot, with the layers' icon at its top; the cloth
    // has the rest of the room.
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    let icon = harness.get_by_label("Layers").rect();
    assert_eq!(icon.size(), egui::vec2(32.0, 32.0));
    assert!(
        (icon.center().x - (window.right() - panels::STRIP / 2.0)).abs() < 1.0,
        "{icon:?}"
    );
    assert!(
        icon.top() > title.top() - 12.0 && icon.top() < title.top() + 12.0,
        "{icon:?} {title:?}"
    );
    assert!(harness.query_by_label("1 layer").is_none() && harness.query_by_label(&drawn[0].name).is_none());
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(app(&mut harness).on_screen(pt(50.0, 0.0)).x < window.right() - panels::STRIP);
    keep(&mut harness, "layers-strip");

    // Its icon brings the panel out at its left, over the work area:
    // its top at the icon's, whole above the foot, the cloth where it
    // was.
    press(&mut harness, icon.center());
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Layers));
    let both = named(&harness);
    assert_eq!(both.len(), 2);
    let (title, counted) = (both[0], harness.get_by_label("1 layer").rect());
    let row = harness.get_by_label(&drawn[0].name).rect();
    let edge = icon.center().x - panels::STRIP / 2.0;
    assert!(
        row.right() < edge - 6.0 && row.left() > edge - 6.0 - panels::WIDE - 2.0,
        "{row:?}"
    );
    assert!(
        title.top() > icon.top() && title.top() < icon.top() + 14.0,
        "{title:?} {icon:?}"
    );
    assert!(counted.bottom() < foot.top(), "{counted:?}");
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);
    keep(&mut harness, "layers-strip-out");
    // It's the panel, working: a layer pressed there is picked; and
    // it's out still when the cloth is drawn on.
    harness.get_by_label(&drawn[0].name).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [drawn[0].id]);
    stroke(&mut harness, &[(-45.0, 20.0), (-20.0, 20.0)]);
    harness.run_steps(2);
    harness.get_by_label("2 layers");
    // Its head doesn't drag it about there.
    let from = egui::pos2(title.right() + 40.0, title.center().y);
    harness.hover_at(from);
    harness.run_steps(1);
    harness.drag_at(from);
    harness.run_steps(1);
    harness.hover_at(from + egui::vec2(-150.0, 80.0));
    harness.run_steps(1);
    harness.drop_at(from + egui::vec2(-150.0, 80.0));
    harness.run_steps(3);
    assert_eq!(named(&harness)[0], title);
    // Its foot's lower edge makes it taller or shorter, as it does
    // the panel that floats: the pointer says so over it, the head
    // stays where it is, and the foot goes no lower than the bar of
    // icons does, nor nearer the head than two layers.
    let lower = |harness: &Harness<'_, App>| {
        let counted = harness.get_by_label("2 layers").rect();
        egui::pos2(counted.left() + 100.0, counted.center().y + 13.0)
    };
    let pull = |harness: &mut Harness<'_, App>, from: egui::Pos2, by: f32| {
        harness.hover_at(from);
        harness.run_steps(1);
        harness.drag_at(from);
        harness.run_steps(1);
        harness.hover_at(from + egui::vec2(0.0, by));
        harness.run_steps(1);
        harness.drop_at(from + egui::vec2(0.0, by));
        harness.run_steps(3);
    };
    let low = lower(&harness);
    assert!(
        (low.y - title.center().y + 20.0 - 440.0).abs() < 1.5,
        "{low:?} {title:?}"
    );
    harness.hover_at(low - egui::vec2(0.0, 2.0));
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeVertical
    );
    pull(&mut harness, low - egui::vec2(0.0, 2.0), 80.0);
    assert!((lower(&harness).y - low.y - 80.0).abs() < 1.5, "{:?}", lower(&harness));
    assert_eq!(named(&harness)[0], title);
    let tall = app(&mut harness).settings.floating(Panel::Layers.name()).tall.unwrap();
    assert!((tall - 520.0).abs() < 1.5, "{tall}");
    keep(&mut harness, "layers-strip-out-taller");
    let low = lower(&harness);
    pull(&mut harness, low - egui::vec2(0.0, 2.0), 3000.0);
    let low = lower(&harness);
    // (The foot's button is 3 inside the foot: the panel ends 6 over
    // the foot, and its line is 1.)
    assert!((low.y - (foot.top() - 3.0 - 7.0)).abs() < 1.5, "{low:?} {foot:?}");
    pull(&mut harness, low - egui::vec2(0.0, 2.0), -3000.0);
    let low = lower(&harness);
    assert!((low.y - title.center().y + 20.0 - 162.0).abs() < 1.5, "{low:?}");
    assert_eq!(named(&harness)[0], title);
    pull(&mut harness, low - egui::vec2(0.0, 2.0), 150.0);
    // The icon again puts it back.
    press(&mut harness, icon.center());
    assert!(app(&mut harness).panels.out.is_none());
    assert!(harness.query_by_label("2 layers").is_none());
    assert_eq!(named(&harness), [icon]);

    // The bar's button brings the panels back, docked; put away again,
    // the panel isn't out until its icon is pressed.
    press(&mut harness, icon.center());
    harness.get_by_label("2 layers");
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert_eq!(named(&harness).len(), 1);
    let (whole, last) = (
        harness.get_by_label_contains("stitches ·").rect(),
        harness.get_by_label("Stitch").rect(),
    );
    assert!(
        harness.get_by_label("2 layers").rect().bottom() < whole.top() && whole.bottom() > last.top() - 26.0,
        "{whole:?} {last:?}"
    );
    assert!(last.bottom() < foot.top());
    // Docked at the left, the bar of icons is beside the tools, and
    // the panel comes out at its right.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Dock Left").click();
    harness.run_steps(3);
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("2 layers").is_none());
    let icon = harness.get_by_label("Layers").rect();
    assert!(
        (icon.center().x - (tools::WIDE + panels::STRIP / 2.0)).abs() < 1.0,
        "{icon:?}"
    );
    press(&mut harness, icon.center());
    let row = harness.get_by_label(&drawn[0].name).rect();
    let edge = tools::WIDE + panels::STRIP;
    assert!(
        row.left() > edge + 6.0 && row.right() < edge + 6.0 + panels::WIDE + 2.0,
        "{row:?}"
    );
    keep(&mut harness, "layers-strip-out-left");
    // From its menu, the panel is docked again, where it's chosen.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Dock Left").is_none());
    harness.get_by_label("Dock Right").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.panels_hidden && app(&mut harness).panels.out.is_none());
    assert!(harness.get_by_label("Layers").rect().left() > window.right() - panels::WIDE);
}

#[test]
fn the_panels_head_clicked_twice_folds_it_to_the_head_alone_and_opens_it_again() {
    // (Steps short enough for two clicks to be one after the other.)
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 0.1);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let twice = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(1);
        for _ in 0..2 {
            harness.drag_at(at);
            harness.drop_at(at);
        }
        harness.run_steps(4);
    };
    let beside = |title: egui::Rect| egui::pos2(title.right() + 40.0, title.center().y);

    // Docked: once does nothing; twice, the layers and the foot are
    // gone and the head is where it was, the cloth with the room it
    // had.
    let title = harness.get_by_label("Layers").rect();
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    harness.hover_at(beside(title));
    harness.run_steps(1);
    harness.drag_at(beside(title));
    harness.drop_at(beside(title));
    harness.run_steps(8);
    harness.get_by_label("1 layer");
    twice(&mut harness, beside(title));
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("1 layer").is_none() && harness.query_by_label(&drawn[0].name).is_none());
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    harness.get_by_label("List in Sewing Order");
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);
    keep(&mut harness, "layers-folded");
    // Twice again, on the title itself, it's open as it was.
    twice(&mut harness, title.center());
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    let counted = harness.get_by_label("1 layer").rect();
    harness.get_by_label(&drawn[0].name);
    // Its menu does the same: Collapse under the places it can be,
    // and Expand once it's folded.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Expand").is_none());
    let (place, fold) = (
        harness.get_by_label("Float").rect(),
        harness.get_by_label("Collapse").rect(),
    );
    assert!(fold.top() > place.bottom(), "{place:?} {fold:?}");
    keep(&mut harness, "layers-menu-collapse");
    harness.get_by_label("Collapse").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("1 layer").is_none() && harness.query_by_label("Collapse").is_none());
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Collapse").is_none());
    harness.get_by_label("Expand").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert_eq!(harness.get_by_label("1 layer").rect(), counted);
    // And so does the arrow before its icon, pressed once: it's Collapse
    // while the panel is open and Expand once it's folded, where it was.
    assert!(harness.query_by_label("Expand Layers").is_none());
    let arrow = harness.get_by_label("Collapse Layers").rect();
    assert!(arrow.right() < title.left() && title.y_range().contains(arrow.center().y));
    harness.get_by_label("Collapse Layers").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("1 layer").is_none() && harness.query_by_label("Collapse Layers").is_none());
    assert_eq!(harness.get_by_label("Expand Layers").rect(), arrow);
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    keep(&mut harness, "layers-folded-by-arrow");
    harness.get_by_label("Expand Layers").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert_eq!(harness.get_by_label("1 layer").rect(), counted);
    // (The other panels have their own.)
    harness.get_by_label("Collapse Sequence");

    // Floating, it folds to its head too: nothing under the head, and
    // no edge to make it taller by.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Float").click();
    harness.run_steps(3);
    let title = harness.get_by_label("Layers").rect();
    let foot = harness.get_by_label("1 layer").rect();
    assert!(
        foot.top() > counted.top() && foot.top() - title.top() > 400.0,
        "{title:?} {foot:?}"
    );
    twice(&mut harness, beside(title));
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("1 layer").is_none() && harness.query_by_label(&drawn[0].name).is_none());
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    let under = egui::pos2(title.left() + 100.0, title.center().y + 19.0);
    harness.hover_at(under);
    harness.run_steps(2);
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeVertical
    );
    // (What was under it is the cloth's again: a stroke there is drawn.)
    let through = egui::pos2(title.left() + 100.0, title.center().y + 200.0);
    harness.hover_at(through);
    harness.run_steps(1);
    harness.drag_at(through);
    harness.run_steps(1);
    harness.hover_at(through + egui::vec2(60.0, 0.0));
    harness.run_steps(1);
    harness.drop_at(through + egui::vec2(60.0, 0.0));
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    keep(&mut harness, "layers-float-folded");
    // Folded, it's dragged by its head still, and stays folded.
    let from = beside(title);
    harness.hover_at(from);
    harness.run_steps(1);
    harness.drag_at(from);
    harness.run_steps(1);
    harness.hover_at(from + egui::vec2(-200.0, 100.0));
    harness.run_steps(1);
    harness.drop_at(from + egui::vec2(-200.0, 100.0));
    harness.run_steps(8);
    let moved = harness.get_by_label("Layers").rect();
    assert!(
        (moved.left() - title.left() + 200.0).abs() < 1.5 && (moved.top() - title.top() - 100.0).abs() < 1.5,
        "{title:?} {moved:?}"
    );
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    // Opened again, it's as tall as it was.
    twice(&mut harness, beside(moved));
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    let again = harness.get_by_label("2 layers").rect();
    assert!(
        ((again.top() - moved.top()) - (foot.top() - title.top())).abs() < 1.5,
        "{again:?} {moved:?}"
    );

    // Out beside its icon, where the docked panels are put away, its
    // head folds it and opens it the same: there alone, which leaves
    // the panel as it is where it's docked.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Dock Right").click();
    harness.run_steps(3);
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    let icon = harness.get_by_label("Layers").rect();
    harness.hover_at(icon.center());
    harness.run_steps(1);
    harness.drag_at(icon.center());
    harness.drop_at(icon.center());
    harness.run_steps(8);
    let title = |harness: &Harness<'_, App>| {
        let all = harness.query_all_by_label("Layers").map(|node| node.rect());
        all.min_by(|a, b| a.left().total_cmp(&b.left())).unwrap()
    };
    let (out, foot) = (title(&harness), harness.get_by_label("2 layers").rect());
    assert!(out.right() < icon.left());
    twice(&mut harness, beside(out));
    assert!(!app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("2 layers").is_none() && harness.query_by_label(&drawn[0].name).is_none());
    assert_eq!(title(&harness), out);
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Layers));
    in_head(&harness, "Layers", "Panel options");
    let under = egui::pos2(out.left() + 100.0, out.center().y + 19.0);
    harness.hover_at(under);
    harness.run_steps(2);
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeVertical
    );
    keep(&mut harness, "layers-strip-out-folded");
    twice(&mut harness, beside(out));
    assert_eq!(harness.get_by_label("2 layers").rect(), foot);
    assert_eq!(title(&harness), out);

    // Brought out, it's open, however it was left: folded there and put
    // back, it comes out open again.
    let tap = |harness: &mut Harness<'_, App>| {
        harness.hover_at(icon.center());
        harness.run_steps(1);
        harness.drag_at(icon.center());
        harness.drop_at(icon.center());
        harness.run_steps(8);
    };
    twice(&mut harness, beside(out));
    assert!(harness.query_by_label("2 layers").is_none());
    tap(&mut harness);
    assert_eq!(app(&mut harness).panels.out, None);
    tap(&mut harness);
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Layers));
    assert_eq!(harness.get_by_label("2 layers").rect(), foot);
    // And open too where the panel was folded while it stood docked:
    // which it still is, shown down the side again.
    tap(&mut harness);
    app(&mut harness).settings.collapses(Panel::Layers.name(), true);
    harness.run_steps(3);
    tap(&mut harness);
    assert_eq!(harness.get_by_label("2 layers").rect(), foot);
    keep(&mut harness, "layers-strip-out-open-though-folded-docked");
    app(&mut harness).settings.hides_panels(false);
    harness.run_steps(3);
    assert!(app(&mut harness).settings.is_collapsed(Panel::Layers.name()));
    assert!(harness.query_by_label("2 layers").is_none());
}

#[test]
fn the_docked_panels_head_dragged_lets_it_float_and_follow_the_pointer() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let title = harness.get_by_label("Layers").rect();
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    let from = egui::pos2(title.right() + 40.0, title.center().y);

    // Pressed and let go where it is, or held there, or barely moved,
    // it stays docked.
    press(&mut harness, from);
    harness.run_steps(5);
    harness.hover_at(from + egui::vec2(3.0, 2.0));
    harness.run_steps(2);
    harness.drop_at(from + egui::vec2(3.0, 2.0));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Right);
    assert_eq!(harness.get_by_label("Layers").rect(), title);

    // Dragged by its head, it floats: it follows the pointer from
    // where the head was taken, and the cloth has the room it stood
    // in.
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(-200.0, 100.0));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    let taken = harness.get_by_label("Layers").rect();
    assert!(
        (taken.left() - title.left() + 200.0).abs() < 1.5 && (taken.top() - title.top() - 100.0).abs() < 1.5,
        "{title:?} {taken:?}"
    );
    // The sequence, docked under it, has the side to itself from
    // there, its head where the layers' was: the cloth stays where it
    // is.
    assert!((app(&mut harness).on_screen(pt(0.0, 0.0)).x - middle.x).abs() < 1.0);
    assert_eq!(harness.get_by_label("Sequence").rect().top(), title.top());
    harness.get_by_label("1 layer");
    keep(&mut harness, "layers-torn-off");
    harness.hover_at(from + egui::vec2(-350.0, 160.0));
    harness.run_steps(2);
    let further = harness.get_by_label("Layers").rect();
    assert!(
        (further.left() - title.left() + 350.0).abs() < 1.5 && (further.top() - title.top() - 160.0).abs() < 1.5,
        "{title:?} {further:?}"
    );
    // Let go, it's left there: where it is is the settings', and the
    // pointer moving on doesn't take it along.
    harness.drop_at(from + egui::vec2(-350.0, 160.0));
    harness.run_steps(3);
    harness.hover_at(from + egui::vec2(-100.0, 300.0));
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Layers").rect(), further);
    let [x, y] = app(&mut harness).settings.floating(Panel::Layers.name()).at.unwrap();
    assert!(
        (x - further.left() + 61.0).abs() < 1.5 && y < further.top(),
        "{x} {y} {further:?}"
    );
    // It's the floating panel from there: dragged about by its head.
    let from = egui::pos2(further.right() + 40.0, further.center().y);
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(60.0, -40.0));
    harness.run_steps(1);
    harness.drop_at(from + egui::vec2(60.0, -40.0));
    harness.run_steps(3);
    let moved = harness.get_by_label("Layers").rect();
    assert!(
        (moved.left() - further.left() - 60.0).abs() < 1.5 && (moved.top() - further.top() + 40.0).abs() < 1.5,
        "{further:?} {moved:?}"
    );
}

/// Whether the pin in a panel's head is on: the panel docked.
fn pinned(harness: &Harness<'_, App>, panel: &str) -> bool {
    in_head(harness, panel, "Pin").accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// How much of the pin in a panel's head is inked, and whether any of
/// it is in the accent's blue: the picture's pixels in the middle of
/// its button that aren't the bar's own color, counted.
fn pin_ink(harness: &mut Harness<'_, App>, panel: &str) -> (usize, bool) {
    let button = in_head(harness, panel, "Pin").rect();
    let picture = harness.render().expect("the screen is drawn");
    // (The bar's color: the button's corner, which nothing's drawn on.)
    let ground = picture
        .get_pixel((button.left() * 2.0) as u32, (button.top() * 2.0) as u32)
        .0;
    let (mut inked, mut blue) = (0, false);
    for y in (button.top() * 2.0) as u32..(button.bottom() * 2.0) as u32 {
        for x in (button.left() * 2.0) as u32..(button.right() * 2.0) as u32 {
            let [r, g, b, _] = picture.get_pixel(x, y).0;
            let far = |a: u8, b: u8| i32::from(a).abs_diff(i32::from(b));
            if far(r, ground[0]) + far(g, ground[1]) + far(b, ground[2]) > 150 {
                inked += 1;
                blue |= i32::from(b) > i32::from(r) + 60;
            }
        }
    }
    (inked, blue)
}

#[test]
fn the_pin_in_the_panels_head_lets_it_float_and_docks_it_where_it_last_was() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let docked = harness.get_by_label("Layers").rect();
    // Docked, the pin is on, and filled: in the color the other icons
    // of the head are in, on no ground of its own. It's the last of the
    // head's buttons, at the panel's right.
    assert!(pinned(&harness, "Layers"));
    let at = in_head(&harness, "Layers", "Pin").rect();
    assert!(
        at.right() > window.right() - 12.0 && at.left() >= in_head(&harness, "Layers", "Panel options").rect().right()
    );
    // (The pointer away from it: hovered, it has the quiet ground.)
    let away = app(&mut harness).on_screen(pt(0.0, 30.0));
    harness.hover_at(away);
    harness.run_steps(2);
    let (filled, blue) = pin_ink(&mut harness, "Layers");
    assert!(!blue, "the pin is in the accent");
    keep(&mut harness, "panel-head-pin");
    // Pressed, it lets the panel float, with the pin in its head
    // still: only its outline now.
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    assert!(!pinned(&harness, "Layers"));
    let floating = harness.get_by_label("Layers").rect();
    assert!(
        floating.left() < docked.left() && floating.top() > docked.top(),
        "{floating:?}"
    );
    harness.hover_at(away);
    harness.run_steps(2);
    let (outline, blue) = pin_ink(&mut harness, "Layers");
    assert!(!blue && outline > 20 && filled > outline * 3 / 2, "{filled} {outline}");
    // (The others, docked still, have theirs filled.)
    assert!(pinned(&harness, "Sequence") && pinned(&harness, "Stitch"));
    keep(&mut harness, "layers-pin-off");
    // Pressed again, the panel is docked where it was: at the right.
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Right);
    assert!(pinned(&harness, "Layers"));
    assert_eq!(harness.get_by_label("Layers").rect(), docked);
    keep(&mut harness, "layers-pin-on");

    // Docked at the left and let float, by the pin, by its menu or by
    // its head dragged, it's the left the pin puts it back at.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Dock Left").click();
    harness.run_steps(3);
    let left = harness.get_by_label("Layers").rect();
    assert!(left.right() < tools::WIDE + panels::WIDE);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Left);
    assert_eq!(harness.get_by_label("Layers").rect(), left);
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Float").click();
    harness.run_steps(3);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Layers").rect(), left);
    let from = egui::pos2(left.right() + 40.0, left.center().y);
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(300.0, 120.0));
    harness.run_steps(2);
    harness.drop_at(from + egui::vec2(300.0, 120.0));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Left);
    assert_eq!(harness.get_by_label("Layers").rect(), left);

    // Out beside its icon, where the docked panels are put away, it's
    // docked still: the pin lets it float from there, and brings it
    // back docked, there to see.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Dock Right").click();
    harness.run_steps(3);
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    harness.get_by_label("Layers").click();
    harness.run_steps(3);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Right);
    assert!(!app(&mut harness).settings.panels_hidden);
    assert_eq!(harness.get_by_label("Layers").rect(), docked);
    assert!(docked.left() > window.right() - panels::WIDE);
}

#[test]
fn a_floating_panel_is_where_it_was_left_and_as_tall_the_next_time() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-floating-{}", std::process::id()));
    let file = folder.join("settings.json");
    let mut settings = Settings::kept_in(file.clone());
    settings.docks_panel("layers", Dock::Float);
    let left = Floating {
        at: Some([200.0, 150.0]),
        tall: Some(300.0),
        wide: None,
    };
    settings.floats(Panel::Layers.name(), left);
    settings.keep();
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::Systems, 0.25, settings);
    harness.run_steps(3);
    let (title, counted) = (
        harness.get_by_label("Layers").rect(),
        harness.get_by_label("0 layers").rect(),
    );
    assert!(
        (title.left() - 261.0).abs() < 1.5 && (title.center().y - 171.0).abs() < 1.5,
        "{title:?}"
    );
    assert!((counted.center().y + 13.0 - 451.0).abs() < 1.5, "{counted:?}");
    assert_eq!(app(&mut harness).settings.floating(Panel::Layers.name()), left);
    keep(&mut harness, "layers-float-remembered");

    // Dragged elsewhere and let go, where it is then is written down:
    // it's there however the app is closed.
    let from = title.center();
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(50.0, 40.0));
    harness.run_steps(1);
    assert_eq!(Settings::kept_in(file.clone()).floating(Panel::Layers.name()), left);
    harness.drop_at(from + egui::vec2(50.0, 40.0));
    harness.run_steps(3);
    let written = Settings::kept_in(file.clone());
    assert_eq!(written.at("layers"), Dock::Float);
    assert_eq!(written.floating(Panel::Layers.name()).at, Some([250.0, 190.0]));
    // And as tall as it's made by its foot's lower edge.
    let from = egui::pos2(counted.left() + 150.0, counted.center().y + 40.0 + 11.0);
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(0.0, 60.0));
    harness.run_steps(1);
    harness.drop_at(from + egui::vec2(0.0, 60.0));
    harness.run_steps(3);
    let written = Settings::kept_in(file).floating(Panel::Layers.name());
    assert_eq!(written.at, Some([250.0, 190.0]));
    assert!((written.tall.unwrap() - 360.0).abs() < 0.01, "{written:?}");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_layers_panel_floats_over_the_work_area_and_is_dragged_by_its_head() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let foot = harness.get_by_label("Fit the hoop").rect();
    let docked = app(&mut harness).on_screen(pt(0.0, 0.0));
    let head = harness.get_by_label("Layers").rect().top();

    // Its menu lets it float.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Float").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    // The sequence has the side to itself, and the cloth stays where
    // it is; the layers are over the work area's top right, 12 from
    // its edges, under the tabs and clear of the foot.
    assert!((app(&mut harness).on_screen(pt(0.0, 0.0)).x - docked.x).abs() < 1.0);
    let title = harness.get_by_label("Layers").rect();
    let counted = harness.get_by_label("1 layer").rect();
    let left = window.right() - panels::WIDE - 12.0 - panels::WIDE;
    assert!(title.left() > left && title.left() < left + 66.0, "{title:?}");
    assert!(
        title.top() > head + 12.0 && counted.bottom() < foot.top() - 12.0,
        "{title:?} {counted:?}"
    );
    keep(&mut harness, "layers-float");

    // It's dragged about by its head: by the room beside the title, or
    // by the title itself.
    let drag = |harness: &mut Harness<'_, App>, from: egui::Pos2, by: egui::Vec2| {
        press(harness, from);
        harness.hover_at(from + by);
        harness.run_steps(1);
        harness.drop_at(from + by);
        harness.run_steps(3);
    };
    drag(
        &mut harness,
        egui::pos2(title.right() + 40.0, title.center().y),
        egui::vec2(-300.0, 120.0),
    );
    let moved = harness.get_by_label("Layers").rect();
    assert!(
        (moved.left() - title.left() + 300.0).abs() < 1.5 && (moved.top() - title.top() - 120.0).abs() < 1.5,
        "{title:?} {moved:?}"
    );
    drag(&mut harness, moved.center(), egui::vec2(-50.0, 30.0));
    let again = harness.get_by_label("Layers").rect();
    assert!(
        (again.left() - moved.left() + 50.0).abs() < 1.5 && (again.top() - moved.top() - 30.0).abs() < 1.5,
        "{moved:?} {again:?}"
    );
    keep(&mut harness, "layers-float-dragged");
    // (Where it was dragged to is the settings', for the next time.)
    let there = app(&mut harness).settings.floating(Panel::Layers.name());
    let [x, y] = there.at.unwrap();
    assert!(
        (x - again.left() + 61.0).abs() < 1.5 && y < again.top() && y > again.top() - 20.0,
        "{there:?}"
    );
    assert_eq!(there.tall, None);
    // It's over the bar under the cloth, where it's dragged onto it,
    // and stays over it when the bar is pressed.
    let top = |harness: &Harness<'_, App>| {
        let top = (harness.ctx).memory(|memory| memory.areas().top_layer_id(egui::Order::Middle));
        top.map(|layer| layer.id)
    };
    assert_eq!(top(&harness), Some(Panel::Layers.float_id()));
    let under = harness.get_by_label("Stitch length").rect();
    drag(&mut harness, under.center(), egui::vec2(0.0, 0.0));
    assert_eq!(top(&harness), Some(Panel::Layers.float_id()));
    let to = egui::pos2(under.left() - 60.0, under.center().y - 420.0);
    drag(&mut harness, again.center(), to - again.left_top());
    assert_eq!(top(&harness), Some(Panel::Layers.float_id()));
    keep(&mut harness, "layers-float-over-bar");
    let again = harness.get_by_label("Layers").rect();
    // A press on it is its own, not the cloth's under it: nothing's
    // drawn through it.
    let body = egui::pos2(again.left() + 100.0, again.bottom() + 200.0);
    drag(&mut harness, body, egui::vec2(60.0, 40.0));
    assert_eq!(objects(&mut harness).len(), 1);
    let still = harness.get_by_label("Layers").rect();
    assert_eq!(still, again);

    // It's dragged anywhere in the window, over the foot, the bar and
    // the tools too, and kept whole inside it however far it's dragged.
    drag(&mut harness, still.center(), egui::vec2(3000.0, 3000.0));
    let (title, counted) = (
        harness.get_by_label("Layers").rect(),
        harness.get_by_label("1 layer").rect(),
    );
    assert!(
        counted.bottom() > foot.top() && counted.bottom() <= window.bottom(),
        "{counted:?}"
    );
    let right = window.right() - panels::WIDE;
    assert!(title.left() > right && title.left() < right + 66.0, "{title:?}");
    keep(&mut harness, "layers-float-over-foot");
    let select = harness.get_by_label("Select").rect();
    drag(&mut harness, title.center(), egui::vec2(-3000.0, -3000.0));
    let title = harness.get_by_label("Layers").rect();
    assert!(
        title.left() > window.left() && title.left() < window.left() + 66.0,
        "{title:?}"
    );
    assert!(
        title.top() > window.top() && title.top() < window.top() + 20.0,
        "{title:?}"
    );
    // (What's under it there isn't pressed through it: the tool in
    // hand is the same.)
    drag(&mut harness, select.center(), egui::vec2(0.0, 0.0));
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Line);
    keep(&mut harness, "layers-float-over-bar-and-tools");
    // From there it's dragged back over the work area.
    drag(&mut harness, title.center(), egui::vec2(200.0, 150.0));
    let title = harness.get_by_label("Layers").rect();
    assert!(title.left() > tools::WIDE + 100.0 && title.top() > head, "{title:?}");

    // Its foot's lower edge makes it taller or shorter, its head
    // staying where it is: the pointer says so over it.
    let lower = |harness: &Harness<'_, App>| {
        let counted = harness.get_by_label("1 layer").rect();
        egui::pos2(counted.left() + 100.0, counted.center().y + 13.0)
    };
    let low = lower(&harness);
    assert!((low.y - title.center().y - 420.0).abs() < 1.5, "{low:?} {title:?}");
    harness.hover_at(low - egui::vec2(0.0, 2.0));
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeVertical
    );
    harness.hover_at(low - egui::vec2(0.0, 14.0));
    harness.run_steps(2);
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeVertical
    );
    drag(&mut harness, low - egui::vec2(0.0, 2.0), egui::vec2(0.0, 80.0));
    assert!((lower(&harness).y - low.y - 80.0).abs() < 1.5, "{:?}", lower(&harness));
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    let tall = app(&mut harness).settings.floating(Panel::Layers.name()).tall.unwrap();
    assert!((tall - 520.0).abs() < 1.5, "{tall}");
    keep(&mut harness, "layers-float-taller");
    // No shorter than its head, two layers and its foot; nor past the
    // window's lower edge.
    let low = lower(&harness);
    drag(&mut harness, low - egui::vec2(0.0, 2.0), egui::vec2(0.0, -3000.0));
    let low = lower(&harness);
    assert!((low.y - title.center().y + 20.0 - 162.0).abs() < 1.5, "{low:?}");
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    keep(&mut harness, "layers-float-shortest");
    drag(&mut harness, low - egui::vec2(0.0, 2.0), egui::vec2(0.0, 3000.0));
    let low = lower(&harness);
    assert!(low.y <= window.bottom() && low.y > window.bottom() - 3.0, "{low:?}");
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    drag(&mut harness, low - egui::vec2(0.0, 2.0), egui::vec2(0.0, -200.0));
    assert!((lower(&harness).y - low.y + 200.0).abs() < 1.5);

    // The bar's button puts away the panels that are docked, not one
    // that floats: the sequence is its icon in the bar down the side,
    // and the layers stay where they are.
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    assert!(app(&mut harness).settings.panels_hidden);
    let icon = harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Sequence")
        .rect();
    assert!(icon.left() > window.right() - panels::STRIP, "{icon:?}");
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.panels_hidden);
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    // The clean view does, and brings it back where it was.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Layers").is_none());
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert_eq!(harness.get_by_label("Layers").rect(), title);
    // Floating, its menu offers the two sides, and nothing of floating.
    in_head(&harness, "Layers", "Panel options").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Float").is_none());
    harness.get_by_label("Dock Left");
    keep(&mut harness, "layers-float-menu");
    harness.get_by_label("Dock Right").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Right);
    assert!(harness.get_by_label("Layers").rect().left() > window.right() - panels::WIDE);
}

#[test]
fn the_sequence_lists_the_sewing_a_color_block_at_a_time_and_whats_done_after_each_object() {
    let mut harness = at_work(Tool::Line);
    let window = harness.ctx.content_rect();
    // Docked under the layers, at the same side: its head, with the
    // pin and the menu every panel has (and before them its own
    // button, the Gantt chart's); and nothing to list yet.
    let (layers, title) = (
        harness.get_by_label("Layers").rect(),
        harness.get_by_label("Sequence").rect(),
    );
    assert!(
        (title.left() - layers.left()).abs() < 0.5 && title.top() > layers.bottom() + 200.0,
        "{layers:?} {title:?}"
    );
    let (pin, menu) = (
        in_head(&harness, "Sequence", "Pin").rect(),
        in_head(&harness, "Sequence", "Panel options").rect(),
    );
    // (The pin is the last of its head's buttons, after its menu.)
    assert!(
        menu.right() <= pin.left() && pin.left() - menu.right() < 4.0,
        "{pin:?} {menu:?}"
    );
    harness.get_by_label("0 colors · 0 stitches");

    // Two lines in one thread, then one in another: a bar for each
    // block, with its number, its thread and its stitches, and under
    // each the objects it sews, in the order they're sewn.
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    let red = (broidy_desktop::threads::basic().iter())
        .find(|thread| thread.name == "Red")
        .expect("a red among the app's own")
        .clone();
    app(&mut harness).tools.set_thread(red);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let names: Vec<String> = drawn.iter().map(|object| object.name.clone()).collect();
    let grips = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        (names.iter())
            .map(|name| harness.get_by_label(&format!("Move {name}")).rect())
            .collect()
    };
    let bars = [
        harness.get_by_label("1 · Navy · 52 stitches").rect(),
        harness.get_by_label("2 · Red · 26 stitches").rect(),
    ];
    let rows = grips(&harness);
    let down = [bars[0], rows[0], rows[1], bars[1], rows[2]];
    assert!(
        down[0].top() > title.bottom() && down.windows(2).all(|pair| pair[0].bottom() <= pair[1].top() + 0.5),
        "{down:?}"
    );
    assert!(down.iter().all(|part| part.left() > window.right() - panels::WIDE));
    // Its foot has the whole of it in a line, on the head of the
    // panel under it.
    let whole = harness.get_by_label_contains("2 colors · 78 stitches · ~").rect();
    let (last, foot) = (
        harness.get_by_label("Stitch").rect(),
        harness.get_by_label("Fit the hoop").rect(),
    );
    assert!(
        whole.bottom() <= last.top() && whole.bottom() > last.top() - 26.0 && last.bottom() < foot.top(),
        "{whole:?} {last:?}"
    );
    keep(&mut harness, "sequence");

    // Every object but the last has the button of what the thread
    // does after it, before the handle: as planned, until it's told
    // otherwise.
    let after = format!("After {}", names[0]);
    assert!(harness.query_by_label(&format!("After {}", names[2])).is_none());
    let button = harness.get_by_label(&after).rect();
    assert!(
        button.right() <= rows[0].left() && (button.center().y - rows[0].center().y).abs() < 1.0,
        "{button:?} {:?}",
        rows[0]
    );
    harness.get_by_label(&after).click();
    harness.run_steps(3);
    let ways = ["As Planned", "Trim After", "Jump to Next", "Run to Next", "Stop"];
    let offered = ways.map(|way| harness.get_by_label(way).rect());
    assert!(offered.windows(2).all(|pair| pair[0].bottom() <= pair[1].top()));
    let chosen = |harness: &Harness<'_, App>| ways.map(|way| ringed(&harness.get_by_label(way)));
    assert_eq!(chosen(&harness), [true, false, false, false, false]);
    keep(&mut harness, "sequence-after");
    // A cut said is said, though the plan cuts there anyway: a line
    // far from the next. As Planned leaves it to the plan again.
    harness.get_by_label("Trim After").click();
    harness.run_steps(3);
    assert!(objects(&mut harness)[0].trim_after);
    harness.get_by_label(&after).click();
    harness.run_steps(3);
    assert_eq!(chosen(&harness), [false, true, false, false, false]);
    harness.get_by_label("As Planned").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[0].said_after(), None);
    harness.get_by_label(&after).click();
    harness.run_steps(3);
    // One chosen is what the thread does from then on, and the others
    // are put away.
    harness.get_by_label("Jump to Next").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[0].carry_after, Some(Carry::Jump));
    assert!(harness.query_by_label("Jump to Next").is_none());
    harness.get_by_label(&after).click();
    harness.run_steps(3);
    assert_eq!(chosen(&harness), [false, false, true, false, false]);
    // A stop: the machine stops there, and what's sewn after is a
    // block of its own, though the thread is the same.
    harness.get_by_label("Stop").click();
    harness.run_steps(3);
    let first = objects(&mut harness)[0].clone();
    assert!(first.stop_after && first.carry_after.is_none());
    harness.get_by_label("1 · Navy · 26 stitches");
    harness.get_by_label("2 · Navy · Stop · 26 stitches");
    harness.get_by_label("3 · Red · 26 stitches");
    harness.get_by_label_contains("3 colors · 78 stitches · ~");
    keep(&mut harness, "sequence-stop");
    // Each is one change, to go back over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    let first = objects(&mut harness)[0].clone();
    assert!(!first.stop_after && first.carry_after == Some(Carry::Jump));
    harness.get_by_label("1 · Navy · 52 stitches");

    // Dragged by its handle, an object is sewn elsewhere in the
    // order: a line shows where, and let go past the last it's the
    // last, in a block of its own after the other thread's.
    let rows = grips(&harness);
    let to = egui::pos2(rows[0].center().x, rows[2].bottom() + 8.0);
    press(&mut harness, rows[0].center());
    harness.hover_at(rows[0].center() + egui::vec2(0.0, 30.0));
    harness.run_steps(1);
    harness.hover_at(to);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn_with(&drawn, &first));
    keep(&mut harness, "sequence-dragging");
    harness.drop_at(to);
    harness.run_steps(3);
    let order: Vec<String> = objects(&mut harness).into_iter().map(|object| object.name).collect();
    assert_eq!(order, [names[1].clone(), names[2].clone(), names[0].clone()]);
    harness.get_by_label("1 · Navy · 26 stitches");
    harness.get_by_label("2 · Red · 26 stitches");
    harness.get_by_label("3 · Navy · 26 stitches");
    let rows = grips(&harness);
    assert!(
        rows[1].top() < rows[2].top() && rows[2].top() < rows[0].top(),
        "{rows:?}"
    );
    keep(&mut harness, "sequence-moved");
    // Taken and let go where it is, it stays where it's sewn.
    press(&mut harness, rows[1].center());
    harness.hover_at(rows[1].center() + egui::vec2(0.0, 9.0));
    harness.run_steps(2);
    harness.drop_at(rows[1].center() + egui::vec2(0.0, 9.0));
    harness.run_steps(3);
    let still: Vec<String> = objects(&mut harness).into_iter().map(|object| object.name).collect();
    assert_eq!(still, order);
    // And that's one change too.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    let back: Vec<String> = objects(&mut harness).into_iter().map(|object| object.name).collect();
    assert_eq!(back, names);
}

/// The objects as they were drawn, the first as it is now.
fn drawn_with(drawn: &[Object], first: &Object) -> Vec<Object> {
    let mut all = drawn.to_vec();
    all[0] = first.clone();
    all
}

#[test]
fn each_panel_is_docked_let_float_folded_and_put_away_on_its_own() {
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 0.1);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    let window = harness.ctx.content_rect();
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let foot = harness.get_by_label("Fit the hoop").rect();
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    let title = |harness: &Harness<'_, App>, panel: &str| {
        (harness.query_all_by_label(panel))
            .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
            .map(|node| node.rect())
    };
    let whole = |harness: &Harness<'_, App>| harness.get_by_label_contains("1 color · 26 stitches · ~").rect();
    let twice = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(1);
        for _ in 0..2 {
            harness.drag_at(at);
            harness.drop_at(at);
        }
        harness.run_steps(4);
    };
    let click = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(1);
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run_steps(3);
    };
    let beside = |title: egui::Rect| egui::pos2(title.right() + 40.0, title.center().y);
    let at = |harness: &mut Harness<'_, App>| {
        let settings = &app(harness).settings;
        (settings.at("layers"), settings.at("sequence"))
    };

    // Docked at the same side, the three share its height alike: the
    // layers over the sequence, and that over the stitch panel, which
    // stands on the window's foot.
    let (layers, sequence, stitch) = (
        title(&harness, "Layers").unwrap(),
        title(&harness, "Sequence").unwrap(),
        title(&harness, "Stitch").unwrap(),
    );
    let (counted, summed) = (harness.get_by_label("1 layer").rect(), whole(&harness));
    let tall = [counted.bottom() - layers.top(), summed.bottom() - sequence.top()];
    assert!((tall[0] - tall[1]).abs() < 2.0 && tall[0] > 180.0, "{tall:?}");
    // (From name to name, and from the last, a little down its head,
    // to the window's foot.)
    let each = [
        sequence.top() - layers.top(),
        stitch.top() - sequence.top(),
        foot.top() - stitch.top(),
    ];
    assert!(
        (each[0] - each[1]).abs() < 2.0 && (each[1] - each[2]).abs() < 16.0,
        "{each:?}"
    );
    assert!(summed.bottom() < stitch.top() && summed.bottom() > stitch.top() - 40.0);

    // Folded, the layers are their head alone, and the two under them
    // have the rest of the side; opened again, they share it as before.
    twice(&mut harness, beside(layers));
    let settings = &app(&mut harness).settings;
    assert!(settings.is_collapsed("layers") && !settings.is_collapsed("sequence"));
    assert_eq!(title(&harness, "Layers"), Some(layers));
    let under = title(&harness, "Sequence").unwrap();
    assert!((under.top() - layers.top() - 40.0).abs() < 1.0, "{layers:?} {under:?}");
    let lower = title(&harness, "Stitch").unwrap();
    let shared = [lower.top() - under.top(), foot.top() - lower.top()];
    assert!(
        (shared[0] - shared[1]).abs() < 16.0 && shared[0] > each[0] + 60.0,
        "{shared:?}"
    );
    assert!(harness.query_by_label("1 layer").is_none());
    keep(&mut harness, "panels-one-folded");
    twice(&mut harness, beside(layers));
    assert_eq!(title(&harness, "Sequence"), Some(sequence));
    assert_eq!(title(&harness, "Stitch"), Some(stitch));
    assert_eq!(harness.get_by_label("1 layer").rect(), counted);

    // The sequence's menu docks it at the left, alone: the layers
    // and the stitch panel have the right to themselves.
    in_head(&harness, "Sequence", "Panel options").click();
    harness.run_steps(3);
    harness.get_by_label("Dock Left").click();
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Right, Dock::Left));
    let moved = title(&harness, "Sequence").unwrap();
    assert!(
        moved.left() > tools::WIDE && moved.right() < tools::WIDE + panels::WIDE && moved.top() == layers.top(),
        "{moved:?}"
    );
    assert_eq!(title(&harness, "Layers"), Some(layers));
    let lower = title(&harness, "Stitch").unwrap();
    assert!(
        lower.top() > stitch.top() - 200.0 && lower.top() < stitch.top() - 60.0,
        "{lower:?}"
    );
    assert!(harness.get_by_label("1 layer").rect().bottom() > lower.top() - 40.0);
    assert!(whole(&harness).left() > tools::WIDE && whole(&harness).right() < tools::WIDE + panels::WIDE);
    keep(&mut harness, "panels-both-sides");

    // Put away, there's a bar of icons at each side; one panel is out
    // beside its icon at a time.
    harness.get_by_label("Hide panel").click();
    harness.run_steps(3);
    assert!(title(&harness, "Layers").is_none() && title(&harness, "Sequence").is_none());
    let icon = |harness: &Harness<'_, App>, panel: &str| {
        (harness.get_by_role_and_label(egui::accesskit::Role::Button, panel)).rect()
    };
    let (right, left) = (icon(&harness, "Layers"), icon(&harness, "Sequence"));
    assert!(right.left() > window.right() - panels::STRIP, "{right:?}");
    assert!(
        left.left() >= tools::WIDE && left.right() <= tools::WIDE + panels::STRIP,
        "{left:?}"
    );
    click(&mut harness, left.center());
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Sequence));
    let out = title(&harness, "Sequence").unwrap();
    assert!(
        out.left() > tools::WIDE + panels::STRIP && out.left() < tools::WIDE + panels::STRIP + 80.0,
        "{out:?}"
    );
    keep(&mut harness, "panels-strips");
    click(&mut harness, right.center());
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Layers));
    assert!(title(&harness, "Sequence").is_none());
    let out = title(&harness, "Layers").unwrap();
    assert!(out.right() < window.right() - panels::STRIP, "{out:?}");
    harness.get_by_label("Show panel").click();
    harness.run_steps(3);
    assert!(app(&mut harness).panels.out.is_none());
    assert_eq!(title(&harness, "Layers"), Some(layers));

    // Their pins let them float, each where it's put: the one that's
    // pressed is over the others, and with none docked the cloth has
    // the whole work area, and the bar's button nothing to put away.
    in_head(&harness, "Stitch", "Pin").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("stitch"), Dock::Float);
    assert!(can(&harness, "Hide panel"));
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Float, Dock::Left));
    in_head(&harness, "Sequence", "Pin").click();
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Float, Dock::Float));
    assert!(!can(&harness, "Hide panel"));
    let top = |harness: &Harness<'_, App>| {
        let top = (harness.ctx).memory(|memory| memory.areas().top_layer_id(egui::Order::Middle));
        top.map(|layer| layer.id)
    };
    let (over, under) = (title(&harness, "Layers").unwrap(), title(&harness, "Sequence").unwrap());
    assert!(
        under.top() > over.top() + 30.0 && under.left() < over.left(),
        "{over:?} {under:?}"
    );
    keep(&mut harness, "panels-floating");
    click(&mut harness, beside(over));
    assert_eq!(top(&harness), Some(Panel::Layers.float_id()));
    keep(&mut harness, "panels-floating-layers-over");
    // (What shows of the sequence beside the layers: its left edge.)
    click(&mut harness, egui::pos2(under.left() - 50.0, under.center().y + 100.0));
    assert_eq!(top(&harness), Some(Panel::Sequence.float_id()));
    assert_eq!(title(&harness, "Layers"), Some(over));
    assert_eq!(title(&harness, "Sequence"), Some(under));

    // The clean view has neither, and brings both back.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert!(title(&harness, "Layers").is_none() && title(&harness, "Sequence").is_none());
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    assert_eq!(title(&harness, "Sequence"), Some(under));

    // Pinned again, each is docked at the side it was last docked at.
    in_head(&harness, "Sequence", "Pin").click();
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Float, Dock::Left));
    assert_eq!(title(&harness, "Sequence"), Some(moved));
    in_head(&harness, "Layers", "Pin").click();
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Right, Dock::Left));
    assert_eq!(title(&harness, "Layers"), Some(layers));

    // And the sequence's head dragged lets it float as the layers'
    // does: the cloth has the room it stood in.
    let cloth = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(cloth.x > middle.x + 100.0, "{middle:?} {cloth:?}");
    let from = beside(moved);
    press(&mut harness, from);
    harness.hover_at(from + egui::vec2(200.0, 120.0));
    harness.run_steps(3);
    assert_eq!(at(&mut harness), (Dock::Right, Dock::Float));
    let taken = title(&harness, "Sequence").unwrap();
    assert!(
        (taken.left() - moved.left() - 200.0).abs() < 1.5 && (taken.top() - moved.top() - 120.0).abs() < 1.5,
        "{moved:?} {taken:?}"
    );
    harness.drop_at(from + egui::vec2(200.0, 120.0));
    harness.run_steps(3);
    assert!((app(&mut harness).on_screen(pt(0.0, 0.0)).x - middle.x).abs() < 1.0);
    assert_eq!(title(&harness, "Layers"), Some(layers));
    keep(&mut harness, "panels-sequence-torn-off");
}

/// The app at work with a shape picked and the stitch panel given the
/// side: the panels over it folded to their heads.
fn at_stitches<'a>(shaped: &str) -> (Harness<'a, App>, ObjectId) {
    let mut harness = at_work(Tool::Select);
    for over in [Panel::Layers, Panel::Sequence] {
        app(&mut harness).settings.collapses(over.name(), true);
    }
    harness.run_steps(2);
    let id = shape(&mut harness, shaped);
    (harness, id)
}

/// How an object is sewn now.
fn sewn(harness: &mut Harness<'_, App>, id: ObjectId) -> Stitch {
    app(harness)
        .document()
        .design
        .object(id)
        .expect("the object")
        .stitch
        .clone()
}

/// A kind's tile in the stitch panel: the highest of what's called
/// that (a satin's own stitch is one called Satin, and a motif's
/// picture is called Motif).
fn kind_tile<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_label(name))
        .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap_or_else(|| panic!("a tile for {name}"))
}

/// Presses what's called so in the stitch panel, scrolled to if it's
/// out of sight.
fn tap(harness: &mut Harness<'_, App>, name: &str) {
    kind_tile(harness, name).scroll_to_me();
    harness.run_steps(6);
    kind_tile(harness, name).click();
    harness.run_steps(3);
}

/// Drags a slider of the stitch panel from where its knob is to a share
/// of the way along it, and lets go.
fn slide(harness: &mut Harness<'_, App>, name: &str, to: f32) {
    slider(harness, name).scroll_to_me();
    harness.run_steps(6);
    let rail = slider(harness, name).rect();
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    press(harness, at(to));
    harness.hover_at(at(to) + egui::vec2(3.0, 0.0));
    harness.run_steps(1);
    harness.hover_at(at(to));
    harness.run_steps(1);
    harness.drop_at(at(to));
    harness.run_steps(3);
}

#[test]
fn the_stitch_panel_sews_whats_picked_as_the_kind_pressed() {
    // It stands under the layers and the sequence, down the right: with
    // nothing picked, its kinds can't be pressed, and it says to pick
    // something.
    let mut harness = at_work(Tool::Select);
    for over in [Panel::Layers, Panel::Sequence] {
        app(&mut harness).settings.collapses(over.name(), true);
    }
    harness.run_steps(2);
    let window = harness.ctx.content_rect();
    let head = harness.get_by_label("Stitch").rect();
    assert!(head.left() > window.right() - panels::WIDE, "{head:?}");
    let (pin, menu) = (
        in_head(&harness, "Stitch", "Pin").rect(),
        in_head(&harness, "Stitch", "Panel options").rect(),
    );
    assert!(menu.right() <= pin.left() && pin.right() > window.right() - 12.0);
    let names = [
        "Fill",
        "Satin",
        "Run",
        "Contour",
        "Blanket",
        "Appliqué",
        "Meander",
        "Ripple",
        "Cross-stitch",
        "Tartan",
        "Motif",
        "Manual",
    ];
    // Four to a row, in three rows.
    let tiles: Vec<egui::Rect> = names.iter().map(|name| kind_tile(&harness, name).rect()).collect();
    for (place, tile) in tiles.iter().enumerate() {
        let (across, down) = (place % 4, place / 4);
        assert!((tile.top() - tiles[down * 4].top()).abs() < 0.5, "{tile:?}");
        assert!((tile.left() - tiles[across].left()).abs() < 0.5, "{tile:?}");
        assert!(tile.left() > window.right() - panels::WIDE && tile.right() < window.right());
    }
    assert!(tiles[1].left() > tiles[0].right() && tiles[4].top() > tiles[0].bottom());
    assert!(names.iter().all(|name| !can(&harness, name)));
    harness.get_by_label("Select an object to change its stitch.");
    assert!(harness.query_by_label("Reset to Defaults").is_none());
    keep(&mut harness, "stitch-none");

    // A shape picked: its kind is lit, the panel's foot says what's
    // picked, and what there is to set of a fill is under the kinds.
    let id = shape(&mut harness, "circle");
    assert!(names.iter().all(|name| can(&harness, name)));
    assert!(ringed(&kind_tile(&harness, "Fill")) && !ringed(&kind_tile(&harness, "Contour")));
    harness.get_by_label("Fill · 1 layer");
    for name in ["Angle", "Spacing", "Fade", "Length", "Pull comp."] {
        slider(&harness, name);
    }
    for name in [
        "Sashiko",
        "Sew Straight",
        "Arc",
        "Peak",
        "Wave",
        "Fill Angle",
        "Reset to Defaults",
    ] {
        harness.get_by_label(name);
    }
    assert!(
        harness
            .query_by_label("Select an object to change its stitch.")
            .is_none()
    );
    keep(&mut harness, "stitch-fill");

    // Another kind pressed sews it as that, set as that kind usually
    // is, and names it for what it is now: one change.
    let was = objects(&mut harness)[0].name.clone();
    tap(&mut harness, "Contour");
    assert_eq!(sewn(&mut harness, id).kind(), "contour");
    assert_eq!(objects(&mut harness)[0].name, "Contour 1");
    assert!(ringed(&kind_tile(&harness, "Contour")) && !ringed(&kind_tile(&harness, "Fill")));
    harness.get_by_label("Contour · 1 layer");
    assert!(ringed(&harness.get_by_label("Rings")) && !ringed(&harness.get_by_label("Spiral")));
    assert!(harness.query_by_label("Sashiko").is_none() && harness.query_by_label("Fill Angle").is_none());
    keep(&mut harness, "stitch-contour");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(sewn(&mut harness, id).kind(), "fill");
    assert_eq!(objects(&mut harness)[0].name, was);

    // Each of the kinds a shape can be sewn as has its own to set.
    for (name, kind, has) in [
        ("Satin", "satin", "Density"),
        ("Run", "run", "Triple"),
        ("Blanket", "blanket", "Prong"),
        ("Appliqué", "applique", "Under the cover"),
        ("Meander", "meander", "Spacing"),
        ("Ripple", "ripple", "Spiral"),
        ("Cross-stitch", "cross", "Cell"),
        ("Tartan", "tartan", "Angle"),
        ("Motif", "motif", "Tile width"),
    ] {
        tap(&mut harness, name);
        assert_eq!(sewn(&mut harness, id).kind(), kind);
        assert!(ringed(&kind_tile(&harness, name)), "{name}");
        assert!(
            harness.query_all_by_label_contains(has).count() >= 1,
            "{has} for {name}"
        );
        assert!(app(&mut harness).document().stats.stitches > 0, "{name}");
    }
    keep(&mut harness, "stitch-motif");
    // (Manual: each stitch where it is, with nothing to set.)
    tap(&mut harness, "Manual");
    assert_eq!(sewn(&mut harness, id).kind(), "manual");
    assert!(harness.query_by_label("Reset to Defaults").is_none());

    // (And that's a change to go back over, as each was.)
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(sewn(&mut harness, id).kind(), "motif");
}

#[test]
fn a_run_is_sewn_once_twice_or_three_times_over_as_a_border_is() {
    let (mut harness, id) = at_stitches("circle");
    tap(&mut harness, "Run");
    let passes = |harness: &mut Harness<'_, App>| match sewn(harness, id) {
        Stitch::Run(run) => run.passes,
        other => panic!("{other:?}"),
    };
    let stitches = |harness: &mut Harness<'_, App>| app(harness).document().stats.stitches;
    let lit = |harness: &Harness<'_, App>| -> Vec<bool> {
        (["Single", "Double", "Triple"].iter())
            .map(|name| ringed(&harness.get_by_label(name)))
            .collect()
    };
    // Once round, to begin with.
    assert_eq!((passes(&mut harness), lit(&harness)), (1, vec![true, false, false]));
    let once = stitches(&mut harness);
    // Double: round and back again, where it began.
    tap(&mut harness, "Double");
    assert_eq!((passes(&mut harness), lit(&harness)), (2, vec![false, true, false]));
    let twice = stitches(&mut harness);
    assert!(twice > once * 3 / 2, "{once} {twice}");
    keep(&mut harness, "stitch-run-double");
    // Triple: once more.
    tap(&mut harness, "Triple");
    assert_eq!((passes(&mut harness), lit(&harness)), (3, vec![false, false, true]));
    assert!(stitches(&mut harness) > twice);
    // Each is a change to go back over.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(passes(&mut harness), 2);
    tap(&mut harness, "Single");
    assert_eq!((passes(&mut harness), stitches(&mut harness)), (1, once));
}

#[test]
fn a_setting_of_the_stitch_panel_dragged_is_one_change_and_reset_puts_them_back() {
    let (mut harness, id) = at_stitches("circle");
    let fill = |harness: &mut Harness<'_, App>| match sewn(harness, id) {
        Stitch::Fill(fill) => fill,
        other => panic!("{other:?}"),
    };
    let usual = fill(&mut harness);
    assert_eq!(usual.spacing, None);
    let stitches = app(&mut harness).document().stats.stitches;

    // The spacing, dragged wider: fewer stitches, and what the slider
    // says is what the fill has. However far, it's one change.
    slide(&mut harness, "Spacing", 0.9);
    let wide = fill(&mut harness).spacing.expect("a spacing of its own");
    assert!(wide > 0.6 && wide <= 0.8, "{wide}");
    assert!(app(&mut harness).document().stats.stitches < stitches);
    assert_eq!(set_to(&harness, "Spacing"), format!("{wide:.2} mm"));
    keep(&mut harness, "stitch-spacing");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(fill(&mut harness), usual);
    assert_eq!(app(&mut harness).document().stats.stitches, stitches);

    // The angle turns its rows; a fade has Flip, and nothing under it.
    slide(&mut harness, "Angle", 0.75);
    let turned = fill(&mut harness).angle;
    assert!(turned > 20.0 && turned < 70.0, "{turned}");
    harness.get_by_label_contains("Underlay");
    assert!(harness.query_by_label("Flip").is_none());
    slide(&mut harness, "Fade", 0.5);
    let fade = fill(&mut harness).fade;
    assert!(fade > 30.0 && fade < 70.0, "{fade}");
    tap(&mut harness, "Flip");
    assert_eq!(fill(&mut harness).fade, -fade);
    assert!(harness.query_by_label_contains("Underlay").is_none());

    // Reset to Defaults: as a fill usually is again, in one change.
    tap(&mut harness, "Reset to Defaults");
    assert_eq!(fill(&mut harness), usual);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(fill(&mut harness).fade, -fade);
    tap(&mut harness, "Reset to Defaults");

    // What's sewn under: left to the app, or each part on or off.
    tap(&mut harness, "Underlay: Automatic");
    keep(&mut harness, "stitch-underlay");
    tap(&mut harness, "Rows");
    let under = fill(&mut harness).underlay.expect("an underlay of its own");
    assert!(!under.rows);

    // The rows along an arc, and the other way over when it's pressed
    // again; Sew Straight has them straight again.
    tap(&mut harness, "Arc");
    let arc = fill(&mut harness).guide.expect("a line for its rows");
    assert!(ringed(&harness.get_by_label("Arc")) && !ringed(&harness.get_by_label("Sew Straight")));
    tap(&mut harness, "Arc");
    assert_ne!(fill(&mut harness).guide, Some(arc));
    keep(&mut harness, "stitch-arc");
    tap(&mut harness, "Sew Straight");
    assert_eq!(fill(&mut harness).guide, None);

    // A satin's: one of a few in a rail, and switches.
    tap(&mut harness, "Satin");
    let satin = |harness: &mut Harness<'_, App>| match sewn(harness, id) {
        Stitch::Satin(satin) => satin,
        other => panic!("{other:?}"),
    };
    assert_eq!(satin(&mut harness).style, SatinStyle::Satin);
    tap(&mut harness, "Zig-zag");
    assert_eq!(satin(&mut harness).style, SatinStyle::Zigzag);
    assert!(ringed(&harness.get_by_label("Zig-zag")));
    slider(&harness, "Split over");
    tap(&mut harness, "Auto split");
    assert_eq!(satin(&mut harness).split, Some(0.0));
    assert!(
        (harness.query_all_by_role(egui::accesskit::Role::Slider))
            .all(|node| !(node.accesskit_node().label()).is_some_and(|label| label.starts_with("Split over")))
    );
    keep(&mut harness, "stitch-satin");
}

#[test]
fn a_satins_figure_is_picked_in_the_stitch_panel() {
    let (mut harness, id) = at_stitches("circle");
    tap(&mut harness, "Satin");
    let satin = |harness: &mut Harness<'_, App>| match sewn(harness, id) {
        Stitch::Satin(satin) => satin,
        other => panic!("{other:?}"),
    };
    let points = |harness: &mut Harness<'_, App>| -> Vec<Point> {
        let plan = &app(harness).document().plan;
        (plan.blocks.iter().flat_map(|block| &block.runs))
            .flat_map(|run| run.points.iter().copied())
            .collect()
    };
    // Picked in a box that opens on the figures there are.
    let pick = |harness: &mut Harness<'_, App>, now: &str, figure: &str| {
        tap(harness, &format!("Pattern: {now}"));
        tap(harness, figure);
        harness.get_by_label(&format!("Pattern: {figure}"));
    };
    // A satin's holes draw no figure at first: nor is there a size, a
    // margin or a flip for one.
    assert_eq!(satin(&mut harness).pattern, None);
    harness.get_by_label("Pattern: None");
    let sliders = |harness: &Harness<'_, App>, name: &str| {
        (harness.query_all_by_role(egui::accesskit::Role::Slider))
            .filter(|node| (node.accesskit_node().label()).is_some_and(|label| label.starts_with(name)))
            .count()
    };
    assert_eq!(sliders(&harness, "Margin"), 0);
    assert!(harness.query_by_label("Flip").is_none());
    let plain = points(&mut harness);
    tap(&mut harness, "Pattern: None");
    let listed = [
        "Wave",
        "Double Wave",
        "Chevron",
        "Hearts",
        "Leaves",
        "Diamonds",
        "Stars",
    ];
    let mut down = f32::NEG_INFINITY;
    for figure in listed {
        let at = harness.get_by_label(figure).rect().center().y;
        assert!(at > down, "{figure}");
        down = at;
    }
    keep(&mut harness, "stitch-satin-patterns");
    tap(&mut harness, "Hearts");

    // Hearts: each stitch is sewn in parts where it crosses them, and
    // how long each is along the column and how far in from the sides
    // can be set.
    assert_eq!(satin(&mut harness).pattern, Some(SatinPattern::Hearts));
    let hearts = points(&mut harness);
    assert!(hearts.len() > plain.len() + 50, "{} {}", plain.len(), hearts.len());
    slide(&mut harness, "Size", 0.25);
    let long = satin(&mut harness).pattern_length.expect("a length asked");
    assert!(long > 6.0 && long < 15.0, "{long}");
    // Flip: turned to point back along the column, and back again.
    let before = points(&mut harness);
    tap(&mut harness, "Flip");
    assert!(satin(&mut harness).pattern_flip);
    assert_ne!(points(&mut harness), before);
    keep(&mut harness, "stitch-satin-hearts");
    tap(&mut harness, "Flip");
    assert!(!satin(&mut harness).pattern_flip);
    assert_eq!(points(&mut harness), before);
    slide(&mut harness, "Margin", 0.5);
    let margin = satin(&mut harness).pattern_margin.expect("a margin asked");
    assert!(margin > 1.2 && margin < 2.1, "{margin}");

    // Another figure: as long as suits it again.
    pick(&mut harness, "Hearts", "Chevron");
    let chevron = satin(&mut harness);
    assert_eq!(
        (chevron.pattern, chevron.pattern_length),
        (Some(SatinPattern::Chevron), None)
    );
    pick(&mut harness, "Chevron", "Leaves");
    assert_eq!(satin(&mut harness).pattern, Some(SatinPattern::Leaves));
    keep(&mut harness, "stitch-satin-leaves");
    pick(&mut harness, "Leaves", "Diamonds");
    assert_eq!(satin(&mut harness).pattern, Some(SatinPattern::Diamonds));
    pick(&mut harness, "Diamonds", "Stars");
    assert_eq!(satin(&mut harness).pattern, Some(SatinPattern::Stars));
    pick(&mut harness, "Stars", "Double Wave");
    assert_eq!(satin(&mut harness).pattern, Some(SatinPattern::DoubleWave));
    // None: plain again, as it was.
    pick(&mut harness, "Double Wave", "None");
    assert_eq!(satin(&mut harness).pattern, None);
    assert_eq!(points(&mut harness), plain);
    assert_eq!(sliders(&harness, "Margin"), 0);

    // An S-stitch's holes are where they are: it has no figure.
    pick(&mut harness, "None", "Wave");
    tap(&mut harness, "S-stitch");
    assert!(harness.query_by_label("Pattern: Wave").is_none() && harness.query_by_label("Flip").is_none());
    assert_eq!(sliders(&harness, "Margin"), 0);
}

#[test]
fn the_satin_tools_bar_picks_the_figure_a_satin_is_drawn_with() {
    let mut harness = at_work(Tool::Select);
    app(&mut harness).tools.take(Tool::Satin);
    harness.run_steps(3);
    // None at first, nor Flip; picked in a box that opens over the bar.
    harness.get_by_label("Pattern: None");
    assert!(harness.query_by_label("Flip").is_none());
    harness.get_by_label("Pattern: None").click();
    harness.run_steps(3);
    keep(&mut harness, "settings-satin-patterns");
    harness.get_by_label("Leaves").click();
    harness.run_steps(3);
    harness.get_by_label("Pattern: Leaves");
    assert_eq!(app(&mut harness).tools.set.satin_pattern, Some(SatinPattern::Leaves));
    // Flip, lit while it's on.
    harness.get_by_label("Flip").click();
    harness.run_steps(3);
    assert!(app(&mut harness).tools.set.satin_flip);
    assert!(ringed(&harness.get_by_label("Flip")));
    // How long each of its repeats is and how far in it's drawn: as
    // suits a satin as wide as it's set (4 mm) till they're set, in a
    // row of their own over its width and spacing.
    assert_eq!(
        (set_to(&harness, "Size"), set_to(&harness, "Margin")),
        ("6.4 mm".to_string(), "0.8 mm".to_string())
    );
    assert!(slider(&harness, "Size").rect().bottom() < slider(&harness, "Width").rect().top());
    keep(&mut harness, "settings-satin-leaves");
    slide(&mut harness, "Size", 0.5);
    slide(&mut harness, "Margin", 0.5);
    let set = app(&mut harness).tools.set;
    let (size, margin) = (set.satin_pattern_length, set.satin_pattern_margin);
    assert!(size.is_some_and(|size| (15.0..25.0).contains(&size)), "{size:?}");
    assert!(margin.is_some_and(|margin| (1.2..2.1).contains(&margin)), "{margin:?}");
    // A satin drawn now has it.
    stroke(&mut harness, &[(-30.0, -20.0), (0.0, -20.0), (30.0, -20.0)]);
    let drawn = objects(&mut harness);
    let Stitch::Satin(satin) = &drawn[0].stitch else {
        panic!("a satin");
    };
    assert_eq!(
        (
            satin.pattern,
            satin.pattern_flip,
            satin.pattern_length,
            satin.pattern_margin
        ),
        (Some(SatinPattern::Leaves), true, size, margin)
    );
    // An open zigzag has none: nor is it asked for.
    harness.get_by_label("Open Zigzag").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Pattern: Leaves").is_none() && harness.query_by_label("Flip").is_none());
    stroke(&mut harness, &[(-30.0, 0.0), (0.0, 0.0), (30.0, 0.0)]);
    let drawn = objects(&mut harness);
    let Stitch::Satin(zigzag) = &drawn[1].stitch else {
        panic!("a satin");
    };
    assert_eq!(
        (zigzag.style, zigzag.pattern, zigzag.pattern_flip),
        (SatinStyle::Zigzag, None, false)
    );
    assert_eq!((zigzag.pattern_length, zigzag.pattern_margin), (None, None));
    // Back to a satin, the figure's there again.
    harness.get_by_label("Satin 3 mm").click();
    harness.run_steps(3);
    harness.get_by_label("Pattern: Leaves");
    // Another figure picked is as long as suits it, again; drawn as far in.
    harness.get_by_label("Pattern: Leaves").click();
    harness.run_steps(3);
    harness.get_by_label("Diamonds").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Size"), "3 mm");
    let set = app(&mut harness).tools.set;
    assert_eq!((set.satin_pattern_length, set.satin_pattern_margin), (None, margin));
    // Stars, and two waves side by side, among them: the list fits over
    // the bar.
    harness.get_by_label("Pattern: Diamonds").click();
    harness.run_steps(3);
    assert!(harness.get_by_label("Wave").rect().top() > 0.0);
    keep(&mut harness, "settings-satin-figures");
    harness.get_by_label("Stars").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Size"), "2.7 mm");
    harness.get_by_label("Pattern: Stars").click();
    harness.run_steps(3);
    harness.get_by_label("Double Wave").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Size"), "3.8 mm");
    assert_eq!(
        app(&mut harness).tools.set.satin_pattern,
        Some(SatinPattern::DoubleWave)
    );
}

#[test]
fn the_fill_angle_tool_sets_a_fills_rows_on_the_cloth() {
    let (mut harness, id) = at_stitches("circle");
    let fill = |harness: &mut Harness<'_, App>| match sewn(harness, id) {
        Stitch::Fill(fill) => fill,
        other => panic!("{other:?}"),
    };
    let usual = fill(&mut harness);
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(2);

    // Its button in the panel takes the arrow in hand and turns the
    // tool on: a bar under the cloth says what there is to do, with
    // Done, in place of the arrow's own.
    tap(&mut harness, "Fill Angle");
    assert!(app(&mut harness).panels.stitch.aiming);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    assert!(ringed(&harness.get_by_label("Fill Angle")));
    harness.get_by_label_contains("Drag across the fill to set its angle.");
    assert!(harness.query_by_label("Flip horizontal").is_none());
    keep(&mut harness, "stitch-fill-angle");

    // Dragged across the fill, its rows run the way it's dragged: one
    // change, and the fill stays where it is.
    let bounds = objects(&mut harness)[0].bounds();
    stroke(&mut harness, &[(2.0, 8.0), (6.0, 4.0), (10.0, 0.0), (14.0, -4.0)]);
    let turned = fill(&mut harness).angle;
    assert!((turned.abs() - 45.0).abs() <= 2.0 && turned != usual.angle, "{turned}");
    assert_eq!(objects(&mut harness)[0].bounds(), bounds);
    assert_eq!(set_to(&harness, "Angle"), format!("{}°", turned.round() as i64));
    keep(&mut harness, "stitch-fill-angle-dragged");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(fill(&mut harness), usual);

    // The line clicked has one more point, and the rows follow it; a
    // point of it dragged bends it.
    let (line, own) = usual.aim_line(bounds);
    assert!(!own);
    let ends = line.anchors();
    let between = ends[1].at + (ends[2].at - ends[1].at) * 0.5;
    click_at(&mut harness, between.x, between.y);
    let bent = fill(&mut harness).guide.expect("a line for its rows");
    assert_eq!(bent.subpaths[0].anchors().len(), 4);
    stroke(
        &mut harness,
        &[
            (between.x, between.y),
            (between.x + 2.0, between.y + 6.0),
            (between.x + 3.0, between.y + 9.0),
        ],
    );
    let dragged = fill(&mut harness).guide.expect("a line for its rows");
    assert_ne!(dragged, bent);
    assert_eq!(dragged.subpaths[0].anchors().len(), 4);
    keep(&mut harness, "stitch-fill-angle-bent");

    // With no fill in hand it stays on, and says to pick one: a click
    // on one picks it.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(fill(&mut harness), usual);
    app(&mut harness).settings.collapses(Panel::Layers.name(), false);
    harness.run_steps(2);
    let name = objects(&mut harness)[0].name.clone();
    harness.get_by_label(&format!("Deselect {name}")).click();
    harness.run_steps(3);
    assert!(picked(&mut harness).is_empty());
    assert!(app(&mut harness).panels.stitch.aiming);
    harness.get_by_label("Pick a fill to set which way its stitches run");
    click_at(&mut harness, 0.0, 12.0);
    assert_eq!(picked(&mut harness), [id]);
    assert_eq!(fill(&mut harness), usual);
    harness.get_by_label_contains("Drag across the fill to set its angle.");
    app(&mut harness).settings.collapses(Panel::Layers.name(), true);
    harness.run_steps(2);

    // Done turns it off, and so does Escape, or another tool taken.
    tap(&mut harness, "Done");
    assert!(!app(&mut harness).panels.stitch.aiming);
    assert!(!ringed(&harness.get_by_label("Fill Angle")));
    harness.get_by_label("Flip horizontal");
    tap(&mut harness, "Fill Angle");
    assert!(app(&mut harness).panels.stitch.aiming);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).panels.stitch.aiming);
    assert_eq!(picked(&mut harness), [id]);
    tap(&mut harness, "Fill Angle");
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(3);
    assert!(!app(&mut harness).panels.stitch.aiming);
}

/// Opens the Stitch panel's Start or End menu from its box, scrolled
/// to: gives what the box says it's set to, after its name.
fn sewing(harness: &mut Harness<'_, App>, which: &str) -> String {
    let head = format!("{which}: ");
    let label = (harness.get_by_label_contains(&head).accesskit_node().label())
        .map(|label| label.to_string())
        .unwrap_or_default();
    tap(harness, &label);
    label[head.len()..].to_string()
}

#[test]
fn the_start_and_end_menus_say_what_the_thread_does_either_side_of_whats_picked() {
    let (mut harness, id) = at_stitches("circle");
    let object = |harness: &mut Harness<'_, App>| app(harness).document().design.object(id).unwrap().clone();
    let chosen = |harness: &Harness<'_, App>, ways: &[&str]| -> Vec<bool> {
        ways.iter().map(|way| ringed(&harness.get_by_label(way))).collect()
    };
    let ctx = harness.ctx.clone();

    // At the foot of the panel, under Reset to Defaults: Start, then
    // End, each as planned until it's told otherwise.
    let reset = harness.get_by_label("Reset to Defaults").rect();
    let (start, end) = (
        harness.get_by_label("Start: As Planned").rect(),
        harness.get_by_label("End: As Planned").rect(),
    );
    assert!(
        reset.bottom() <= start.top() && start.bottom() <= end.top(),
        "{reset:?} {start:?} {end:?}"
    );
    // Start offers its point, a cut before it, and the plan's way.
    assert_eq!(sewing(&mut harness, "Start"), "As Planned");
    let firsts = ["Set Start Point", "Trim Before", "As Planned"];
    let offered = firsts.map(|way| harness.get_by_label(way).rect());
    assert!(offered.windows(2).all(|pair| pair[0].bottom() <= pair[1].top()));
    assert_eq!(chosen(&harness, &firsts), [false, false, true]);
    keep(&mut harness, "stitch-start");
    // A cut before it: one change, and the box says so.
    harness.get_by_label("Trim Before").click();
    harness.run_steps(3);
    assert!(object(&mut harness).trim_before);
    assert_eq!(sewing(&mut harness, "Start"), "Trim Before");
    assert_eq!(chosen(&harness, &firsts), [false, true, false]);
    // Pressed again, it's taken back.
    harness.get_by_label("Trim Before").click();
    harness.run_steps(3);
    assert!(!object(&mut harness).trim_before);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(object(&mut harness).trim_before);

    // End offers its point, and what the thread does once it's sewn.
    assert_eq!(sewing(&mut harness, "End"), "As Planned");
    let lasts = [
        "Set End Point",
        "Trim After",
        "Jump to Next",
        "Run to Next",
        "Stop",
        "As Planned",
    ];
    let offered = lasts.map(|way| harness.get_by_label(way).rect());
    assert!(offered.windows(2).all(|pair| pair[0].bottom() <= pair[1].top()));
    assert_eq!(chosen(&harness, &lasts), [false, false, false, false, false, true]);
    keep(&mut harness, "stitch-end");
    harness.get_by_label("Jump to Next").click();
    harness.run_steps(3);
    assert_eq!(object(&mut harness).carry_after, Some(Carry::Jump));
    assert_eq!(sewing(&mut harness, "End"), "Jump to Next");
    assert_eq!(chosen(&harness, &lasts), [false, false, true, false, false, false]);
    // Another in its place; a cut said is said, though it's what the
    // plan does where the next object is far.
    harness.get_by_label("Trim After").click();
    harness.run_steps(3);
    let first = object(&mut harness);
    assert!(first.trim_after && first.carry_after.is_none());
    assert_eq!(sewing(&mut harness, "End"), "Trim After");
    // Pressed again, it's left to the plan.
    harness.get_by_label("Trim After").click();
    harness.run_steps(3);
    assert_eq!(object(&mut harness).said_after(), None);
    harness.get_by_label("End: As Planned");
    // As Planned takes back all that's said, of the start or the end.
    sewing(&mut harness, "End");
    harness.get_by_label("Stop").click();
    harness.run_steps(3);
    assert!(object(&mut harness).stop_after);
    assert_eq!(sewing(&mut harness, "End"), "Stop");
    harness.get_by_label("As Planned").click();
    harness.run_steps(3);
    assert_eq!(object(&mut harness).said_after(), None);
    assert_eq!(sewing(&mut harness, "Start"), "Trim Before");
    harness.get_by_label("As Planned").click();
    harness.run_steps(3);
    assert!(!object(&mut harness).trim_before);
    harness.get_by_label("Start: As Planned");

    // With two picked, what's said is said of both; but a point is
    // put for one at a time.
    let other = shape(&mut harness, "square");
    let all = (objects(&mut harness).iter()).fold(Rect::EMPTY, |all, object| all.union(object.bounds()));
    let (corner, across) = (
        app(&mut harness).on_screen(pt(all.min.x - 4.0, all.min.y - 4.0)),
        app(&mut harness).on_screen(pt(all.max.x + 4.0, all.max.y + 4.0)),
    );
    pull(&mut harness, corner, across);
    let mut both = picked(&mut harness);
    both.sort();
    assert_eq!(both, [id, other]);
    sewing(&mut harness, "End");
    assert!(harness.get_by_label("Set End Point").accesskit_node().is_disabled());
    harness.get_by_label("Run to Next").click();
    harness.run_steps(3);
    let said: Vec<Option<Carry>> = objects(&mut harness).iter().map(|o| o.carry_after.clone()).collect();
    assert_eq!(said, [Some(Carry::Run), Some(Carry::Run)]);
}

#[test]
fn a_start_or_end_point_is_put_on_the_outline_with_a_click_and_dragged_along_it() {
    let (mut harness, id) = at_stitches("circle");
    let object = |harness: &mut Harness<'_, App>| app(harness).document().design.object(id).unwrap().clone();
    let ctx = harness.ctx.clone();
    let bounds = object(&mut harness).bounds();
    let (middle, round) = (bounds.center(), bounds.width() / 2.0);
    let (right, top, bottom) = (
        pt(middle.x + round, middle.y),
        pt(middle.x, middle.y - round),
        pt(middle.x, middle.y + round),
    );
    let marking = |harness: &mut Harness<'_, App>| app(harness).panels.stitch.marking.is_some();
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(2);

    // Set Start Point takes the arrow in hand: a bar under the cloth
    // says what to do, in place of the arrow's own.
    sewing(&mut harness, "Start");
    harness.get_by_label("Set Start Point").click();
    harness.run_steps(3);
    assert!(marking(&mut harness));
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    harness.get_by_label("Click on the outline where sewing starts");
    assert!(harness.query_by_label("Flip horizontal").is_none());
    keep(&mut harness, "stitch-set-start");
    // A click beside the outline: sewing starts at the nearest place on
    // it, one change; it's done, and the object stays picked where it
    // was.
    click_at(&mut harness, right.x + 3.0, right.y);
    let start = object(&mut harness).start.expect("a start point");
    assert!(start.distance(right) < 0.3, "{start:?} {right:?}");
    assert!(!marking(&mut harness));
    assert_eq!(picked(&mut harness), [id]);
    assert_eq!(object(&mut harness).bounds(), bounds);
    harness.get_by_label("Start: Start Point");
    harness.get_by_label("Flip horizontal");
    // The needle goes in there.
    let first = app(&mut harness).document().plan.blocks[0].runs[0].points[0];
    assert!(first.distance(right) < round / 2.0, "{first:?} {right:?}");
    keep(&mut harness, "stitch-start-point");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(object(&mut harness).start, None);
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(3);

    // Its mark dragged goes along the outline, one change; and nothing
    // else is moved.
    let (from, to) = (
        app(&mut harness).on_screen(right),
        app(&mut harness).on_screen(pt(top.x + 0.5, top.y - 2.0)),
    );
    pull(&mut harness, from, to);
    let start = object(&mut harness).start.expect("a start point");
    assert!(start.distance(top) < 0.6, "{start:?} {top:?}");
    assert_eq!(object(&mut harness).bounds(), bounds);
    assert_eq!(picked(&mut harness), [id]);
    keep(&mut harness, "stitch-start-dragged");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    let start = object(&mut harness).start.expect("a start point");
    assert!(start.distance(right) < 0.3, "{start:?}");

    // The end likewise, from End's menu. Escape gives up a point not
    // put yet, and leaves the object picked; so does Cancel.
    sewing(&mut harness, "End");
    harness.get_by_label("Set End Point").click();
    harness.run_steps(3);
    harness.get_by_label("Click on the outline where sewing ends");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!marking(&mut harness));
    assert_eq!(object(&mut harness).end, None);
    assert_eq!(picked(&mut harness), [id]);
    sewing(&mut harness, "End");
    harness.get_by_label("Set End Point").click();
    harness.run_steps(3);
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!marking(&mut harness));
    sewing(&mut harness, "End");
    harness.get_by_label("Set End Point").click();
    harness.run_steps(3);
    click_at(&mut harness, bottom.x, bottom.y + 2.0);
    let end = object(&mut harness).end.expect("an end point");
    assert!(end.distance(bottom) < 0.3, "{end:?} {bottom:?}");
    harness.get_by_label("End: End Point");
    // The needle comes out there.
    let plan = app(&mut harness).document().plan.clone();
    let last = *plan.blocks[0].runs.last().unwrap().points.last().unwrap();
    assert!(last.distance(bottom) < round / 2.0, "{last:?} {bottom:?}");
    keep(&mut harness, "stitch-end-point");

    // As Planned takes a point away.
    sewing(&mut harness, "Start");
    harness.get_by_label("As Planned").click();
    harness.run_steps(3);
    assert_eq!(object(&mut harness).start, None);
    assert!(object(&mut harness).end.is_some());
}

#[test]
fn a_sashiko_is_chosen_for_the_fills_picked_and_counted_before_its_applied() {
    let (mut harness, id) = at_stitches("square");
    let window = harness.ctx.content_rect();
    tap(&mut harness, "Sashiko");
    assert!(app(&mut harness).panels.stitch.choosing_sashiko());
    // Its patterns, five to a row; how it's run; and its size, its
    // stitch and its angle.
    let names = [
        "Asanoha", "Uroko", "Kikko", "Igeta", "Sayagata", "Seigaiha", "Amime", "Shippo", "Yabane", "Tatewaku",
    ];
    let tiles: Vec<egui::Rect> = names.iter().map(|name| harness.get_by_label(name).rect()).collect();
    assert!(tiles[..5].iter().all(|tile| tile.top() == tiles[0].top()) && tiles[5].top() > tiles[0].bottom());
    assert!(tiles[5].left() == tiles[0].left() && window.contains_rect(tiles[9]));
    for run in ["Running Stitch", "Fine Run", "Bean Stitch", "Heavy Bean", "Basting"] {
        harness.get_by_label(run);
    }
    for name in ["Scale", "Stitch length", "Angle"] {
        slider(&harness, name);
    }
    // What it would take is counted as it's set.
    let counted = |harness: &mut Harness<'_, App>| {
        for _ in 0..60 {
            harness.run_steps(2);
            let found = (harness.query_all_by_label_contains(" stitches"))
                .filter_map(|node| node.accesskit_node().value().or(node.accesskit_node().label()))
                .find(|said| said.ends_with(" stitches") && !said.contains('·'));
            if let Some(found) = found {
                let figures: String = found.chars().filter(char::is_ascii_digit).collect();
                return figures.parse::<usize>().unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("the stitches are counted");
    };
    let first = counted(&mut harness);
    assert!(first > 0);
    keep(&mut harness, "sashiko");
    tap(&mut harness, "Seigaiha");
    assert!(ringed(&harness.get_by_label("Seigaiha")) && !ringed(&harness.get_by_label("Asanoha")));
    tap(&mut harness, "Bean Stitch");
    std::thread::sleep(std::time::Duration::from_millis(200));
    let bean = counted(&mut harness);
    assert!(bean > 0);
    keep(&mut harness, "sashiko-seigaiha");

    // Cancel leaves the fill as it was.
    tap(&mut harness, "Cancel");
    assert!(!app(&mut harness).panels.stitch.choosing_sashiko());
    assert_eq!(sewn(&mut harness, id).kind(), "fill");

    // Applied, the fill is sewn as the sashiko chosen, named for it,
    // and the panel has the sashiko's button, by its pattern's name.
    tap(&mut harness, "Sashiko");
    tap(&mut harness, "Kikko");
    tap(&mut harness, "Apply");
    assert!(!app(&mut harness).panels.stitch.choosing_sashiko());
    let Stitch::Sashiko(sashiko) = sewn(&mut harness, id) else {
        panic!("a sashiko");
    };
    assert_eq!(sashiko.pattern, broidy_engine::model::SashikoPattern::Kikko);
    assert_eq!(objects(&mut harness)[0].name, "Sashiko 1");
    assert!(app(&mut harness).document().stats.stitches > 0);
    harness.get_by_label("Sashiko · 1 layer");
    keep(&mut harness, "stitch-sashiko");
    // Its button, which says the pattern it is, opens the chooser on
    // that, to set it otherwise.
    tap(&mut harness, "Sashiko: Kikko");
    assert!(app(&mut harness).panels.stitch.choosing_sashiko());
    assert!(harness.query_all_by_label("Kikko").any(|node| ringed(&node)));
    assert!(!ringed(&harness.get_by_label("Asanoha")));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).panels.stitch.choosing_sashiko());
    // One change to go back over.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(sewn(&mut harness, id).kind(), "fill");
}

#[test]
fn a_drawing_picked_with_shapes_is_used_as_their_motif() {
    let (mut harness, id) = at_stitches("square");
    assert!(harness.query_by_label("Use as Motif").is_none());
    // A small line drawn, and picked with the shape.
    app(&mut harness).tools.take(Tool::Run);
    harness.run_steps(2);
    let peak: Vec<(f64, f64)> = (0..=12)
        .map(|i| {
            (
                -46.0 + 0.5 * f64::from(i),
                -44.0 - 0.6 * f64::from(6 - (i - 6i32).abs()),
            )
        })
        .collect();
    stroke(&mut harness, &peak);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 2);
    let line = drawn.iter().find(|object| object.id != id).unwrap().id;
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    stroke(&mut harness, &[(-49.0, -49.5), (0.0, 0.0), (49.0, 49.0)]);
    harness.run_steps(3);
    assert_eq!(picked(&mut harness).len(), 2);
    harness.get_by_label("Use as Motif");
    harness.get_by_label_contains("The line picked is repeated over the shapes");
    keep(&mut harness, "stitch-use-as-motif");

    // Pressed, the shape is a motif fill of the line, which is gone;
    // the shape stays picked, with its motif to set.
    tap(&mut harness, "Use as Motif");
    let left = objects(&mut harness);
    assert_eq!(left.len(), 1);
    assert!(left.iter().all(|object| object.id != line));
    assert_eq!(sewn(&mut harness, id).kind(), "motif");
    assert_eq!(picked(&mut harness), [id]);
    assert!(ringed(&kind_tile(&harness, "Motif")));
    for name in ["Size", "Tile width", "Tile height", "Length"] {
        slider(&harness, name);
    }
    keep(&mut harness, "stitch-motif-drawn");
    harness.get_by_label("Layout: Brick");
    // Its copies laid out otherwise, and further apart; Fit has them
    // touching again.
    tap(&mut harness, "Layout: Brick");
    tap(&mut harness, "Hexagon");
    harness.get_by_label("Layout: Hexagon");
    assert!(harness.query_by_label("Fit").is_none());
    slide(&mut harness, "Tile width", 0.6);
    tap(&mut harness, "Fit");
    assert!(harness.query_by_label("Fit").is_none());
    // Use as Motif was one change.
    let ctx = harness.ctx.clone();
    for _ in 0..4 {
        app(&mut harness).run(Command::Undo, &ctx);
        harness.run_steps(2);
    }
    assert_eq!(objects(&mut harness).len(), 2);
    assert_eq!(sewn(&mut harness, id).kind(), "fill");
}

/// The order the design is sewn in, by its objects' ids.
fn order(harness: &mut Harness<'_, App>) -> Vec<ObjectId> {
    objects(harness).iter().map(|object| object.id).collect()
}

/// Presses at a point of the screen, drags by way of a point between to
/// another, and holds there.
fn drag_to(harness: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2) {
    press(harness, from);
    for share in [0.5, 1.0] {
        harness.hover_at(from + (to - from) * share);
        harness.run_steps(1);
    }
    harness.run_steps(1);
}

#[test]
fn a_layers_row_dragged_up_or_down_the_list_has_it_sewn_earlier_or_later() {
    let mut harness = at_work(Tool::Line);
    // (The panels under the layers folded, for the four to be in sight.)
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    for down in [-15.0, -5.0, 5.0, 15.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let rows = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        (drawn.iter())
            .map(|object| harness.get_by_label(&object.name).rect())
            .collect()
    };
    let ctx = harness.ctx.clone();

    // The last sewn is at the top. Pressed and pulled no further than
    // a click's unsteady hand goes, its row isn't taken: let go there,
    // it's a click, which picks it.
    let at = rows(&harness);
    assert!(at[3].top() < at[2].top() && at[1].top() < at[0].top(), "{at:?}");
    press(&mut harness, at[3].center());
    harness.hover_at(at[3].center() + egui::vec2(0.0, 4.0));
    harness.run_steps(1);
    harness.drop_at(at[3].center() + egui::vec2(0.0, 4.0));
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[3]]);
    assert_eq!(order(&mut harness), ids);

    // Pulled down the list past the two under it, it's held: nothing
    // is changed until it's let go, and a line shows where it would go.
    let to = egui::pos2(at[3].center().x, at[1].center().y + 10.0);
    drag_to(&mut harness, at[3].center(), to);
    assert_eq!(order(&mut harness), ids);
    keep(&mut harness, "layers-dragging");
    // Let go, it's sewn there: before the two it was sewn after, the
    // further down the list the earlier.
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[3], ids[1], ids[2]]);
    let at = rows(&harness);
    assert!(
        at[2].top() < at[1].top() && at[1].top() < at[3].top() && at[3].top() < at[0].top(),
        "{at:?}"
    );
    // (Dragged, it isn't clicked: what was picked stays picked.)
    assert_eq!(picked(&mut harness), [ids[3]]);
    keep(&mut harness, "layers-moved");
    // One change, to go back over.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);

    // Taken and let go where it was, nothing changes: the change gone
    // back over is still there to make again.
    let at = rows(&harness);
    let near = at[2].center() + egui::vec2(0.0, 12.0);
    drag_to(&mut harness, at[2].center(), near);
    harness.drop_at(near);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    assert!(can(&harness, "Redo"));

    // Up the list: the first sewn, from the bottom to the top, is the
    // last sewn.
    let above = egui::pos2(at[0].center().x, at[3].top() + 4.0);
    drag_to(&mut harness, at[0].center(), above);
    harness.drop_at(above);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[1], ids[2], ids[3], ids[0]]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);

    // Listed in the order they're sewn, the first at the top, a row
    // pulled down is sewn later: as far down the order as down the list.
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    let at = rows(&harness);
    assert!(at[0].top() < at[1].top() && at[2].top() < at[3].top(), "{at:?}");
    let to = egui::pos2(at[0].center().x, at[2].center().y + 10.0);
    drag_to(&mut harness, at[0].center(), to);
    keep(&mut harness, "layers-dragging-sewing-order");
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[1], ids[2], ids[0], ids[3]]);
    let at = rows(&harness);
    assert!(
        at[1].top() < at[2].top() && at[2].top() < at[0].top() && at[0].top() < at[3].top(),
        "{at:?}"
    );
    // And pulled up, earlier.
    let to = egui::pos2(at[3].center().x, at[1].top() + 4.0);
    drag_to(&mut harness, at[3].center(), to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[3], ids[1], ids[2], ids[0]]);

    // A row's buttons and its menu are its own still, and a click on
    // it picks it as it did, with Ctrl held too.
    harness.get_by_label(&drawn[1].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[2].name)).click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[1], ids[2]]);
    harness.get_by_label(&format!("Hide {}", drawn[0].name)).click();
    harness.run_steps(2);
    assert!(objects(&mut harness)[3].hidden);
    harness.get_by_label(&drawn[0].name).click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Rename");
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[3], ids[1], ids[2]]);
}

#[test]
fn the_layers_picked_are_dragged_up_or_down_the_list_together() {
    let mut harness = at_work(Tool::Line);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    for down in [-20.0, -10.0, 0.0, 10.0, 20.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let rows = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        (drawn.iter())
            .map(|object| harness.get_by_label(&object.name).rect())
            .collect()
    };
    let ctx = harness.ctx.clone();
    // The second and the fourth sewn picked, with Ctrl (or ⌘) held.
    harness.get_by_label(&drawn[1].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[3].name)).click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[1], ids[3]]);

    // One of them pulled to the top of the list (the last sewn first):
    // both are sewn last, one after the other as they were, and stay
    // picked. One change, to go back over.
    let at = rows(&harness);
    let above = egui::pos2(at[1].center().x, at[4].top() + 4.0);
    drag_to(&mut harness, at[1].center(), above);
    keep(&mut harness, "layers-dragging-picked");
    harness.drop_at(above);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[2], ids[4], ids[1], ids[3]]);
    assert_eq!(picked(&mut harness), [ids[1], ids[3]]);
    keep(&mut harness, "layers-moved-picked");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);

    // The other pulled to the bottom: both are sewn first.
    let at = rows(&harness);
    let under = egui::pos2(at[3].center().x, at[0].center().y + 10.0);
    drag_to(&mut harness, at[3].center(), under);
    harness.drop_at(under);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[1], ids[3], ids[0], ids[2], ids[4]]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);

    // Let go between the two of them, over the one sewn between: they
    // come together there, the one between sewn before them.
    let at = rows(&harness);
    let between = egui::pos2(at[1].center().x, at[2].top() + 4.0);
    drag_to(&mut harness, at[1].center(), between);
    harness.drop_at(between);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[2], ids[1], ids[3], ids[4]]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);

    // A row that isn't picked goes alone, as ever: those picked stay.
    let at = rows(&harness);
    let above = egui::pos2(at[2].center().x, at[4].top() + 4.0);
    drag_to(&mut harness, at[2].center(), above);
    harness.drop_at(above);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[3], ids[4], ids[2]]);
    assert_eq!(picked(&mut harness), [ids[1], ids[3]]);
}

/// A row let go among a group's rows, or on the group's own row, is in
/// that group from then on, and so are the others picked with it: the
/// group isn't left in two runs with a row over each. Let go elsewhere,
/// a row of the group has left it.
#[test]
fn a_layers_row_dragged_into_a_group_is_in_the_group() {
    let mut harness = at_work(Tool::Line);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    for down in [-25.0, -15.0, -5.0, 5.0, 15.0, 25.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let row = |harness: &Harness<'_, App>, at: usize| harness.get_by_label(&drawn[at].name).rect();
    let ctx = harness.ctx.clone();
    let undo = |harness: &mut Harness<'_, App>| {
        app(harness).run(Command::Undo, &ctx);
        harness.run_steps(3);
    };
    let drag = |harness: &mut Harness<'_, App>, at: usize, to: egui::Pos2| {
        let from = row(harness, at).center();
        drag_to(harness, from, to);
        harness.drop_at(to);
        harness.run_steps(3);
    };
    // Which group each is in, as they're sewn.
    let groups = |harness: &mut Harness<'_, App>| -> Vec<Option<broidy_engine::model::GroupId>> {
        let now = objects(harness);
        (ids.iter())
            .map(|id| now.iter().find(|object| object.id == *id).unwrap().group)
            .collect()
    };
    let heads = |harness: &Harness<'_, App>, name: &str| harness.query_all_by_label(name).count();

    // The second and third sewn are a group. Down the list: the sixth,
    // fifth and fourth, the group's row, the third and second, the first.
    harness.get_by_label(&drawn[1].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[2].name)).click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::G);
    harness.run_steps(2);
    let group = app(&mut harness).document().design.groups[0].id;
    let grouped = [None, Some(group), Some(group), None, None, None];
    assert_eq!(groups(&mut harness), grouped);
    harness.get_by_label(&drawn[0].name).click();
    harness.run_steps(2);

    // The fifth let go between the two of the group: sewn between them,
    // and the group's, under its one row.
    let between = egui::pos2(row(&harness, 1).center().x, row(&harness, 1).top() + 4.0);
    let from = row(&harness, 4).center();
    drag_to(&mut harness, from, between);
    keep(&mut harness, "layers-dragging-into-group");
    harness.drop_at(between);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[4], ids[2], ids[3], ids[5]]);
    assert_eq!(groups(&mut harness)[4], Some(group));
    assert_eq!(heads(&harness, "Group 1"), 1);
    keep(&mut harness, "layers-into-group");
    // One change.
    undo(&mut harness);
    assert_eq!(
        (order(&mut harness), groups(&mut harness)),
        (ids.clone(), grouped.to_vec())
    );

    // The fifth and sixth picked, and one of them let go there: both
    // are the group's, and no other group is made.
    harness.get_by_label(&drawn[4].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[5].name)).click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    let between = egui::pos2(row(&harness, 1).center().x, row(&harness, 1).top() + 4.0);
    drag(&mut harness, 4, between);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[4], ids[5], ids[2], ids[3]]);
    assert_eq!(groups(&mut harness)[4..], [Some(group), Some(group)]);
    assert_eq!(app(&mut harness).document().design.groups.len(), 1);
    assert_eq!(heads(&harness, "Group 1"), 1);
    assert_eq!(picked(&mut harness), [ids[4], ids[5]]);
    undo(&mut harness);
    assert_eq!(
        (order(&mut harness), groups(&mut harness)),
        (ids.clone(), grouped.to_vec())
    );
    harness.get_by_label(&drawn[0].name).click();
    harness.run_steps(2);

    // The fourth, the one just over the group's row, let go on that
    // row: it's the group's, the first under its row, sewn where it was.
    let head = harness.get_by_label("Group 1").rect();
    drag(&mut harness, 3, head.center());
    assert_eq!(order(&mut harness), ids);
    assert_eq!(groups(&mut harness)[3], Some(group));
    let head = harness.get_by_label("Group 1").rect();
    assert!(head.bottom() <= row(&harness, 3).top() + 1.0 && row(&harness, 3).bottom() <= row(&harness, 2).top() + 1.0);
    assert_eq!(heads(&harness, "Group 1"), 1);
    undo(&mut harness);
    // From further up, let go on the group's row: the same, sewn after
    // the group's last.
    let head = harness.get_by_label("Group 1").rect();
    drag(&mut harness, 5, head.center());
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[2], ids[5], ids[3], ids[4]]);
    assert_eq!(groups(&mut harness)[5], Some(group));
    undo(&mut harness);
    // Let go just over the group's row, it's sewn there and in no group.
    let over = egui::pos2(head.center().x, head.top() - 4.0);
    let from = row(&harness, 5).center();
    drag_to(&mut harness, from, over);
    keep(&mut harness, "layers-dragging-over-group");
    harness.drop_at(over);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[2], ids[5], ids[3], ids[4]]);
    assert_eq!(groups(&mut harness), grouped);
    undo(&mut harness);

    // One of the group's taken elsewhere among them stays the group's:
    // the second over the third, and the third under the second.
    let over = egui::pos2(row(&harness, 2).center().x, row(&harness, 2).top() + 4.0);
    drag(&mut harness, 1, over);
    assert_eq!(order(&mut harness)[..3], [ids[0], ids[2], ids[1]]);
    assert_eq!(groups(&mut harness), grouped);
    undo(&mut harness);
    let under = egui::pos2(row(&harness, 1).center().x, row(&harness, 1).bottom() - 4.0);
    drag(&mut harness, 2, under);
    assert_eq!(order(&mut harness)[..3], [ids[0], ids[2], ids[1]]);
    assert_eq!(groups(&mut harness), grouped);
    undo(&mut harness);
    // Taken out from among them, it has left the group, which keeps
    // the other; and one that's no part of the group, let go just under
    // its last row, isn't in it.
    let out = egui::pos2(row(&harness, 4).center().x, row(&harness, 4).top() + 4.0);
    drag(&mut harness, 1, out);
    assert_eq!(order(&mut harness), [ids[0], ids[2], ids[3], ids[4], ids[1], ids[5]]);
    assert_eq!(groups(&mut harness), [None, None, Some(group), None, None, None]);
    undo(&mut harness);
    let under = egui::pos2(row(&harness, 1).center().x, row(&harness, 1).bottom() - 4.0);
    drag(&mut harness, 3, under);
    assert_eq!(order(&mut harness), [ids[0], ids[3], ids[1], ids[2], ids[4], ids[5]]);
    assert_eq!(groups(&mut harness), grouped);
    undo(&mut harness);

    // With the group's rows folded away, a row let go on the group's
    // is the group's: sewn after its last.
    harness.get_by_label("Fold Group 1").click();
    harness.run_steps(2);
    let head = harness.get_by_label("Group 1").rect();
    let from = row(&harness, 5).center();
    drag_to(&mut harness, from, head.center());
    keep(&mut harness, "layers-dragging-onto-folded-group");
    harness.drop_at(head.center());
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[2], ids[5], ids[3], ids[4]]);
    assert_eq!(groups(&mut harness)[5], Some(group));
    assert!(harness.query_by_label(&drawn[5].name).is_none());
    undo(&mut harness);
    harness.get_by_label("Unfold Group 1").click();
    harness.run_steps(2);

    // A whole group let go among another's rows goes into it whole: a
    // group in the group.
    harness.get_by_label(&drawn[4].name).click();
    harness.run_steps(2);
    (harness.get_by_label(&drawn[5].name)).click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::G);
    harness.run_steps(2);
    let between = egui::pos2(row(&harness, 1).center().x, row(&harness, 1).top() + 4.0);
    drag(&mut harness, 4, between);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[4], ids[5], ids[2], ids[3]]);
    let design = app(&mut harness).document().design.clone();
    let other = design.groups.iter().find(|other| other.id != group).unwrap();
    assert_eq!(other.parent, Some(group));
    assert_eq!(groups(&mut harness)[4..], [Some(other.id), Some(other.id)]);
    assert_eq!(design.group_objects(group), [ids[1], ids[4], ids[5], ids[2]]);
}

#[test]
fn an_objects_row_dragged_in_the_sequence_is_sewn_elsewhere_as_by_its_handle() {
    let mut harness = at_work(Tool::Line);
    // (The panels over and under the sequence folded, for it to have
    // the room.)
    for other in [Panel::Layers, Panel::Stitch] {
        app(&mut harness).settings.collapses(other.name(), true);
    }
    for down in [-10.0, 0.0, 10.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let ctx = harness.ctx.clone();
    // A row, by its handle: and a place on it well before its buttons,
    // on its name.
    let grips = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        (drawn.iter())
            .map(|object| harness.get_by_label(&format!("Move {}", object.name)).rect())
            .collect()
    };
    let on_name = |grip: egui::Rect| egui::pos2(grip.left() - 150.0, grip.center().y);

    // Pressed on its name and let go there, it's picked, as a layer's
    // row is, and stays where it's sewn.
    let rows = grips(&harness);
    press(&mut harness, on_name(rows[0]));
    harness.drop_at(on_name(rows[0]));
    harness.run_steps(2);
    assert_eq!(order(&mut harness), ids);
    assert_eq!(picked(&mut harness), [ids[0]]);

    // Pulled down past the last, it's held, with the line where it
    // would go; let go, it's sewn last.
    let to = egui::pos2(on_name(rows[0]).x, rows[2].bottom() + 8.0);
    drag_to(&mut harness, on_name(rows[0]), to);
    assert_eq!(order(&mut harness), ids);
    keep(&mut harness, "sequence-row-dragging");
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[1], ids[2], ids[0]]);
    let rows = grips(&harness);
    assert!(
        rows[1].top() < rows[2].top() && rows[2].top() < rows[0].top(),
        "{rows:?}"
    );
    // One change, to go back over.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    // Taken and let go where it was, it stays where it's sewn.
    let rows = grips(&harness);
    let near = on_name(rows[1]) + egui::vec2(0.0, 12.0);
    drag_to(&mut harness, on_name(rows[1]), near);
    harness.drop_at(near);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    assert!(can(&harness, "Redo"));

    // Up the list, from the last to before the first: sewn first.
    let to = egui::pos2(on_name(rows[2]).x, rows[0].top() + 4.0);
    drag_to(&mut harness, on_name(rows[2]), to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[2], ids[0], ids[1]]);

    // Its handle moves it still, and the button of what the thread
    // does after it is pressed as it was: a drag from the button
    // doesn't take the row.
    let rows = grips(&harness);
    let to = egui::pos2(rows[2].center().x, rows[1].bottom() + 8.0);
    drag_to(&mut harness, rows[2].center(), to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[1], ids[2]]);
    let after = format!("After {}", drawn[0].name);
    let button = harness.get_by_label(&after).rect();
    let rows = grips(&harness);
    drag_to(
        &mut harness,
        button.center(),
        egui::pos2(button.center().x, rows[2].bottom() + 8.0),
    );
    harness.drop_at(egui::pos2(button.center().x, rows[2].bottom() + 8.0));
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    harness.get_by_label(&after).click();
    harness.run_steps(3);
    harness.get_by_label("Run to Next").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness)[0].carry_after, Some(Carry::Run));
}

/// Clicks at a point of the screen with these keys held.
fn click_with(harness: &mut Harness<'_, App>, at: egui::Pos2, held: egui::Modifiers) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.event(egui::Event::ModifiersChanged(held));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: held,
        });
    }
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run_steps(2);
}

#[test]
fn alt_held_with_a_brush_is_an_eyedropper_that_takes_the_thread_under_it() {
    let red = Color::rgb(0xC8, 0x10, 0x2E);
    for tool in [Tool::Brush, Tool::BlobBrush] {
        // A line in red, under the pointer later; navy in hand.
        let mut harness = at_work(Tool::Line);
        app(&mut harness).tools.set_thread(Thread::of(red));
        stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
        app(&mut harness).tools.set_thread(Thread::first());
        app(&mut harness).tools.take(tool);
        harness.run_steps(2);
        let on_line = app(&mut harness).on_screen(pt(0.0, -10.0));
        let bare = app(&mut harness).on_screen(pt(0.0, 30.0));
        let cursor = |harness: &Harness<'_, App>| harness.output().platform_output.cursor_icon;

        // Without Alt, it's the brush: the cross. Alt held, the pointer
        // is an eyedropper the app draws, with its tip where it is.
        harness.hover_at(on_line);
        harness.run_steps(2);
        assert_eq!(cursor(&harness), egui::CursorIcon::Crosshair, "{tool:?}");
        harness.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
        harness.run_steps(2);
        assert_eq!(cursor(&harness), egui::CursorIcon::None, "{tool:?}");
        if tool == Tool::Brush {
            keep(&mut harness, "eyedropper");
        }
        harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        harness.run_steps(2);
        assert_eq!(cursor(&harness), egui::CursorIcon::Crosshair, "{tool:?}");

        // A click with it on the line takes the line's thread for what's
        // drawn from now on, among the threads used lately, and draws
        // nothing; on the cloth alone it takes nothing.
        click_with(&mut harness, bare, egui::Modifiers::ALT);
        assert_eq!(app(&mut harness).tools.thread(), tools::FIRST_THREAD, "{tool:?}");
        click_with(&mut harness, on_line, egui::Modifiers::ALT);
        assert_eq!(app(&mut harness).tools.thread(), red, "{tool:?}");
        assert_eq!(app(&mut harness).settings.recent_threads[0].color, red);
        assert_eq!(objects(&mut harness).len(), 1, "{tool:?}");
        // What's drawn after, without Alt, is in it.
        stroke(&mut harness, &[(-30.0, 20.0), (0.0, 25.0), (30.0, 20.0)]);
        let drawn = objects(&mut harness);
        assert_eq!(drawn.len(), 2, "{tool:?}");
        assert_eq!(drawn[1].thread, red, "{tool:?}");
    }

    // Another tool, Alt held, is as it was.
    let mut harness = at_work(Tool::Line);
    let at = app(&mut harness).on_screen(pt(0.0, 0.0));
    harness.hover_at(at);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::Crosshair
    );
}

/// The Eyedropper is a tool of its own, the last in the tools' bar: a
/// click with it on thread gives that thread to what's picked, and it's
/// the thread of what's drawn from then on. What's picked stays picked,
/// and the tool stays in hand.
#[test]
fn the_eyedropper_tool_gives_whats_picked_the_thread_thats_clicked() {
    let red = Color::rgb(0xC8, 0x10, 0x2E);
    // A line in red and a square in navy, with a border round it sewn
    // in navy too: the border picked.
    let mut harness = at_work(Tool::Line);
    app(&mut harness).tools.set_thread(Thread::of(red));
    stroke(&mut harness, &[(-30.0, -25.0), (30.0, -25.0)]);
    app(&mut harness).tools.set_thread(Thread::first());
    let square = shape(&mut harness, "rectangle");
    app(&mut harness).tools.take(Tool::Border);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, 0.0);
    let border = picked(&mut harness)[0];
    assert_ne!(border, square);
    let thread = |harness: &mut Harness<'_, App>, id: ObjectId| {
        (objects(harness).iter().find(|object| object.id == id)).unwrap().thread
    };
    // (A border is sewn in a darker shade of what it goes round.)
    let was = thread(&mut harness, border);
    assert_ne!(was, red);
    let cursor = |harness: &Harness<'_, App>| harness.output().platform_output.cursor_icon;

    // Its place is the last, under Measure's, and I is its key.
    assert_eq!(tools::PLACES[tools::PLACES.len() - 1], [Tool::Eyedropper]);
    assert_eq!(Tool::Eyedropper.hint(), "Eyedropper (I)");
    let (measure, dropper) = (
        harness.get_by_label("Measure").rect(),
        harness.get_by_label("Eyedropper").rect(),
    );
    assert!(measure.left() == dropper.left() && measure.bottom() <= dropper.top());
    harness.key_press(egui::Key::I);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Eyedropper);
    assert!(ringed(&harness.get_by_label("Eyedropper")));
    assert_eq!(picked(&mut harness), [border]);
    // Over the cloth, the pointer is the eyedropper the app draws.
    let on_line = app(&mut harness).on_screen(pt(0.0, -25.0));
    harness.hover_at(on_line);
    harness.run_steps(2);
    assert_eq!(cursor(&harness), egui::CursorIcon::None);
    keep(&mut harness, "eyedropper-tool");

    // A click on the cloth alone takes nothing.
    let changes = app(&mut harness).document().changes();
    click_at(&mut harness, 40.0, 40.0);
    assert_eq!(app(&mut harness).document().changes(), changes);
    assert_eq!(
        (picked(&mut harness), app(&mut harness).tools.thread()),
        (vec![border], tools::FIRST_THREAD)
    );

    // A click on the red line: the border is sewn in red, still picked,
    // and red is the thread in hand, the latest of those used lately.
    // The line isn't picked, and nothing else is changed.
    click_at(&mut harness, 0.0, -25.0);
    assert_eq!(thread(&mut harness, border), red);
    assert_eq!(thread(&mut harness, square), tools::FIRST_THREAD);
    assert_eq!(picked(&mut harness), [border]);
    assert_eq!(app(&mut harness).tools.thread(), red);
    assert_eq!(app(&mut harness).settings.recent_threads[0].color, red);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Eyedropper);
    assert_eq!(objects(&mut harness).len(), 3);
    // One change, to go back over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(thread(&mut harness, border), was);

    // With nothing picked, it takes the thread for what's drawn from
    // then on, and nothing of the design is changed.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    click_at(&mut harness, 40.0, 40.0);
    assert!(picked(&mut harness).is_empty());
    app(&mut harness).tools.set_thread(Thread::first());
    app(&mut harness).tools.take(Tool::Eyedropper);
    harness.run_steps(1);
    let changes = app(&mut harness).document().changes();
    click_at(&mut harness, 0.0, -25.0);
    assert_eq!(app(&mut harness).tools.thread(), red);
    assert_eq!(app(&mut harness).document().changes(), changes);
    assert!(picked(&mut harness).is_empty());
}

/// A thread chosen from a maker's chart is that spool in the design:
/// what's picked, and what's drawn with it from then on, is known by
/// its chart and number where the design's threads are said (the
/// sequence's blocks), not by its color's code. The eyedropper hands it
/// on with the color; a color of the app's own takes it away.
#[test]
fn a_thread_chosen_from_a_chart_is_known_by_its_chart_and_number() {
    let madeira = broidy_desktop::threads::threads_of("Madeira Polyneon")[40].clone();
    assert!(madeira.chart == "Madeira Polyneon" && !madeira.code.is_empty());
    let spool = |harness: &mut Harness<'_, App>, at: usize| objects(harness)[at].spool.clone();
    // What a block of the sequence says of its thread, by its number.
    let block = |harness: &Harness<'_, App>, number: &str| -> String {
        let begins = format!("{number} · ");
        (harness.query_all_by_role(egui::accesskit::Role::Label))
            .filter_map(|node| node.accesskit_node().value().or(node.accesskit_node().label()))
            .find(|label| label.starts_with(&begins) && label.ends_with("stitches"))
            .unwrap_or_else(|| panic!("the block {number}"))
    };

    // A line in navy, picked, and the thread chosen for it from the chart.
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, -10.0);
    assert_eq!(picked(&mut harness).len(), 1);
    assert!(block(&harness, "1").contains("Navy"));
    app(&mut harness).give(Asked::Thread(madeira.clone()));
    harness.run_steps(2);
    let said = spool(&mut harness, 0).expect("its spool");
    assert_eq!(
        (said.chart.as_str(), said.number.as_str(), said.name.as_str()),
        (madeira.chart.as_str(), madeira.code.as_str(), madeira.name.as_str())
    );
    assert_eq!(objects(&mut harness)[0].thread, madeira.color);
    assert!(
        block(&harness, "1").contains(&madeira.title()),
        "{}",
        block(&harness, "1")
    );
    assert!(madeira.title().starts_with("Madeira Polyneon "));
    keep(&mut harness, "sequence-chart-thread");

    // What's drawn with it in hand is that spool too: one block of two.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    assert_eq!(spool(&mut harness, 1), Some(said.clone()));
    assert!(block(&harness, "1").contains(&madeira.title()));

    // A color of the app's own chosen for the first: it's known by that
    // color's name, and no spool. One change, to go back over.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, -10.0);
    app(&mut harness).give(Asked::Thread(Thread::of(Color::rgb(0xC8, 0x10, 0x2E))));
    harness.run_steps(2);
    assert_eq!(spool(&mut harness, 0), None);
    assert!(block(&harness, "1").contains("Red"));
    assert!(block(&harness, "2").contains(&madeira.title()));
    // The eyedropper, on the other line, hands its spool back with its
    // color.
    app(&mut harness).tools.take(Tool::Eyedropper);
    harness.run_steps(1);
    click_at(&mut harness, 0.0, 10.0);
    assert_eq!(spool(&mut harness, 0), Some(said.clone()));
    assert_eq!(objects(&mut harness)[0].thread, madeira.color);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(spool(&mut harness, 0), None);
}

/// The color on the screen at a point of it.
fn pixel(harness: &mut Harness<'_, App>, at: egui::Pos2) -> [u8; 4] {
    let picture = harness.render().expect("the screen is drawn");
    picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
}

#[test]
fn a_row_of_the_sequence_is_picked_and_hidden_and_a_blocks_bar_dragged_moves_all_under_it() {
    let mut harness = at_work(Tool::Line);
    // (The panels over and under the sequence folded, for it to have
    // the room, and for the eyes to be its own.)
    for other in [Panel::Layers, Panel::Stitch] {
        app(&mut harness).settings.collapses(other.name(), true);
    }
    // Two lines in one thread, then one in another: two blocks.
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    let red = (broidy_desktop::threads::basic().iter())
        .find(|thread| thread.name == "Red")
        .expect("a red among the app's own")
        .clone();
    app(&mut harness).tools.set_thread(red);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    click_at(&mut harness, 0.0, 60.0);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    assert!(picked(&mut harness).is_empty());
    let ctx = harness.ctx.clone();
    let grips = |harness: &Harness<'_, App>| -> Vec<egui::Rect> {
        (drawn.iter())
            .map(|object| harness.get_by_label(&format!("Move {}", object.name)).rect())
            .collect()
    };
    let on_name = |grip: egui::Rect| egui::pos2(grip.left() - 150.0, grip.center().y);

    // Each row has its eye, before what the thread does after it (the
    // last, which has none, has it where the others have theirs).
    let eyes: Vec<egui::Rect> = (drawn.iter())
        .map(|object| harness.get_by_label(&format!("Hide {}", object.name)).rect())
        .collect();
    let rows = grips(&harness);
    let after = harness.get_by_label(&format!("After {}", drawn[0].name)).rect();
    assert!(
        eyes[0].right() <= after.left() && after.right() <= rows[0].left(),
        "{eyes:?} {after:?}"
    );
    assert!(
        eyes.iter().all(|eye| (eye.left() - eyes[0].left()).abs() < 0.5),
        "{eyes:?}"
    );

    // Clicked, a row picks its object, as a layer's row does, and shows
    // it on the accent's soft wash, until it's let go.
    let spot = egui::pos2(eyes[1].left() - 8.0, rows[1].top() + 5.0);
    let plain = pixel(&mut harness, spot);
    click_with(&mut harness, on_name(rows[1]), egui::Modifiers::NONE);
    assert_eq!(picked(&mut harness), [ids[1]]);
    assert_eq!(order(&mut harness), ids);
    let washed = pixel(&mut harness, spot);
    assert!(washed != plain, "{washed:?} {plain:?}");
    keep(&mut harness, "sequence-picked");
    // With Ctrl held, one more; with Shift, all from the one last
    // clicked through to it.
    click_with(&mut harness, on_name(rows[2]), egui::Modifiers::COMMAND);
    assert_eq!(picked(&mut harness), [ids[1], ids[2]]);
    click_with(&mut harness, on_name(rows[2]), egui::Modifiers::NONE);
    click_with(&mut harness, on_name(rows[0]), egui::Modifiers::SHIFT);
    assert_eq!(picked(&mut harness), ids);
    assert!(pixel(&mut harness, spot) == washed);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    assert!(pixel(&mut harness, spot) == plain);

    // Its eye takes it off the cloth: its row stays where it was, under
    // its block's bar, faded, with the eye that puts it back, in the
    // accent; one change.
    let both = app(&mut harness).document().stats.stitches;
    harness.get_by_label(&format!("Hide {}", drawn[0].name)).click();
    harness.run_steps(3);
    assert!(objects(&mut harness)[0].hidden);
    assert!(app(&mut harness).document().stats.stitches < both);
    let rows = grips(&harness);
    let navy = harness.get_by_label("1 · Navy · 26 stitches").rect();
    assert!(navy.bottom() <= rows[0].top() + 0.5, "{navy:?} {rows:?}");
    keep(&mut harness, "sequence-hidden");
    // The only one of its block hidden, the block's bar stays over it,
    // with no number, as it isn't sewn.
    harness.get_by_label(&format!("Hide {}", drawn[2].name)).click();
    harness.run_steps(3);
    let rows = grips(&harness);
    let red = harness.get_by_label("Red · 0 stitches").rect();
    assert!(
        rows[1].bottom() <= red.top() + 0.5 && red.bottom() <= rows[2].top() + 0.5,
        "{red:?} {rows:?}"
    );
    keep(&mut harness, "sequence-block-hidden");
    harness.get_by_label(&format!("Show {}", drawn[2].name)).click();
    harness.run_steps(3);
    harness.get_by_label("2 · Red · 26 stitches");
    harness.get_by_label(&format!("Show {}", drawn[0].name)).click();
    harness.run_steps(3);
    assert!(!objects(&mut harness)[0].hidden);
    assert_eq!(app(&mut harness).document().stats.stitches, both);
    for _ in 0..2 {
        app(&mut harness).run(Command::Undo, &ctx);
        harness.run_steps(3);
    }
    assert!(objects(&mut harness)[0].hidden && objects(&mut harness)[2].hidden);
    for _ in 0..2 {
        app(&mut harness).run(Command::Undo, &ctx);
        harness.run_steps(3);
    }
    assert!(!objects(&mut harness)[0].hidden && !objects(&mut harness)[2].hidden);

    // A block's bar pressed and let go where it was: nothing moves.
    let bar = |harness: &Harness<'_, App>, said: &str| harness.get_by_label(said).rect();
    let red_bar = bar(&harness, "2 · Red · 26 stitches");
    press(&mut harness, red_bar.center());
    harness.drop_at(red_bar.center());
    harness.run_steps(2);
    assert_eq!(order(&mut harness), ids);
    // Pulled up over the first block's bar, it's held with all that's
    // under it, the line where it would go; let go, the block is sewn
    // first, all of it, in one change.
    let navy_bar = bar(&harness, "1 · Navy · 52 stitches");
    let to = egui::pos2(red_bar.center().x, navy_bar.top() + 2.0);
    drag_to(&mut harness, red_bar.center(), to);
    assert_eq!(order(&mut harness), ids);
    keep(&mut harness, "sequence-block-dragging");
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[2], ids[0], ids[1]]);
    harness.get_by_label("1 · Red · 26 stitches");
    harness.get_by_label("2 · Navy · 52 stitches");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    // The block of two, pulled down past the last row: both are sewn
    // last, in the order they were.
    let navy_bar = bar(&harness, "1 · Navy · 52 stitches");
    let rows = grips(&harness);
    let to = egui::pos2(navy_bar.center().x, rows[2].bottom() + 6.0);
    drag_to(&mut harness, navy_bar.center(), to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[2], ids[0], ids[1]]);
}

/// A picture as a BMP file's bytes: so many pixels across and down,
/// all of one color.
fn bmp(across: u32, down: u32, color: [u8; 3]) -> Vec<u8> {
    let row = (across as usize * 3).div_ceil(4) * 4;
    let mut file = b"BM".to_vec();
    file.extend_from_slice(&((54 + row * down as usize) as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&54u32.to_le_bytes());
    file.extend_from_slice(&40u32.to_le_bytes());
    file.extend_from_slice(&(across as i32).to_le_bytes());
    file.extend_from_slice(&(down as i32).to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&24u16.to_le_bytes());
    file.extend_from_slice(&[0; 24]);
    let [red, green, blue] = color;
    for _ in 0..down {
        for _ in 0..across {
            file.extend_from_slice(&[blue, green, red]);
        }
        file.resize(file.len() + row - across as usize * 3, 0);
    }
    file
}

/// The color on the screen at a place on the cloth, mm from the hoop's
/// middle.
fn color_at(harness: &mut Harness<'_, App>, x: f64, y: f64) -> [u8; 4] {
    let at = app(harness).on_screen(pt(x, y)) * 2.0;
    let picture = harness.render().expect("the screen is drawn");
    picture.get_pixel(at.x as u32, at.y as u32).0
}

/// How much red there is in a color, against its blue.
fn redness(color: [u8; 4]) -> i32 {
    i32::from(color[0]) - i32::from(color[2])
}

#[test]
fn a_reference_image_is_added_from_the_layers_and_lies_under_whats_sewn() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-reference-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A picture twice as wide as it's tall, all red.
    let sketch = folder.join("sketch.bmp");
    std::fs::write(&sketch, bmp(60, 30, [220, 30, 30])).unwrap();
    let notes = folder.join("notes.png");
    std::fs::write(&notes, "not a picture").unwrap();

    let mut harness = at_work(Tool::Select);
    // (The panels under the layers folded, for its rows to be in sight.)
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    // Something sewn in the middle of the hoop, in the thread a new
    // design starts with, which is no red.
    let circle = shape(&mut harness, "circle");
    click_at(&mut harness, -45.0, -45.0);
    assert!(picked(&mut harness).is_empty());
    let name = objects(&mut harness)[0].name.clone();
    let ctx = harness.ctx.clone();

    // In the head of the layers, the first of its buttons, before
    // their order and the menu: Add, as wide and as tall as they are.
    let (listed, add, menu) = (
        harness.get_by_label("List in Sewing Order").rect(),
        in_head(&harness, "Layers", "Add").rect(),
        in_head(&harness, "Layers", "Panel options").rect(),
    );
    assert!(
        add.right() <= listed.left() && listed.left() - add.right() < 4.0 && listed.right() <= menu.left(),
        "{listed:?} {add:?} {menu:?}"
    );
    assert!(add.size() == menu.size() && (add.center().y - menu.center().y).abs() < 0.5);
    // Pressed, a menu under it with what there is to add.
    assert!(harness.query_by_label("Reference Image…").is_none());
    in_head(&harness, "Layers", "Add").click();
    harness.run_steps(3);
    let offered = harness.get_by_label("Reference Image…").rect();
    assert!(offered.top() >= add.bottom(), "{offered:?} {add:?}");
    keep(&mut harness, "layers-add");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Reference Image…").is_none());

    // The cloth beside what's sewn, and what's sewn, before there's a
    // picture: neither is red.
    let (cloth, thread) = (color_at(&mut harness, 36.0, 0.0), color_at(&mut harness, 0.0, 0.0));
    assert!(redness(cloth) < 20 && redness(thread) < 20, "{cloth:?} {thread:?}");

    // A file chosen: its picture is laid on the cloth, in the middle of
    // the hoop and as large as goes in it with 5 to spare, half as
    // strongly as it is. The design has a change that isn't saved.
    app(&mut harness).add_reference_image(&sketch);
    harness.run_steps(3);
    let laid = app(&mut harness).document().design.references.clone();
    assert_eq!(laid.len(), 1);
    let round = laid[0].bounds();
    assert!(
        (round.width() - 90.0).abs() < 1e-6 && (round.height() - 45.0).abs() < 1e-6 && round.center().length() < 1e-6,
        "{round:?}"
    );
    assert_eq!((laid[0].strength, laid[0].hidden), (0.5, false));
    assert!(app(&mut harness).document().unsaved());
    // The cloth shows it, beside what's sewn and not past its edge;
    // what's sewn is over it, as it was.
    let tinted = color_at(&mut harness, 36.0, 0.0);
    assert!(redness(tinted) > 60, "{tinted:?}");
    assert_eq!(color_at(&mut harness, 36.0, 30.0), color_at(&mut harness, -36.0, 30.0));
    assert!(redness(color_at(&mut harness, 36.0, 30.0)) < 20);
    assert_eq!(color_at(&mut harness, 0.0, 0.0), thread);
    // It isn't sewn, nor an object: the layers are as many as they
    // were, and the sequence has no row for it.
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("1 layer");
    assert!(harness.query_by_label("Move sketch").is_none());
    // It has a row of its own under the layers that are sewn, called
    // by its file's name, with its eye under theirs; and, at the row's
    // left, where theirs have their thread, the button of how strongly
    // it shows.
    let (layer, row) = (
        harness.get_by_label(&name).rect(),
        harness.get_by_label("sketch").rect(),
    );
    assert!(
        row.top() >= layer.bottom() - 0.5 && row.left() == layer.left(),
        "{layer:?} {row:?}"
    );
    let (eyes, eye, opacity) = (
        harness.get_by_label(&format!("Hide {name}")).rect(),
        harness.get_by_label("Hide sketch").rect(),
        harness.get_by_label("Opacity sketch").rect(),
    );
    assert!(
        (eye.center().x - eyes.center().x).abs() < 0.5 && (eye.center().y - row.center().y).abs() < 0.5,
        "{eye:?} {eyes:?}"
    );
    assert!(
        opacity.left() >= row.left() && opacity.right() < row.left() + 46.0,
        "{row:?} {opacity:?}"
    );
    assert!((opacity.center().y - row.center().y).abs() < 0.5);
    keep(&mut harness, "reference-image");
    // Listed in the order they're sewn, it's under them still.
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert!(harness.get_by_label("sketch").rect().top() >= harness.get_by_label(&name).rect().bottom() - 0.5);
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    // A click on its row picks it, and no object; a pull on it up
    // among the layers that are sewn moves nothing: it lies under them.
    harness.get_by_label("sketch").click();
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    assert_eq!(app(&mut harness).document().picked_references(), [laid[0].id]);
    drag_to(&mut harness, row.center(), layer.center() - egui::vec2(0.0, 30.0));
    harness.drop_at(layer.center() - egui::vec2(0.0, 30.0));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().design.references, laid);
    assert_eq!(order(&mut harness), [circle]);
    // (Let go, for the cloth to show it without its frame.)
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(!app(&mut harness).document().has_picked());

    // It shows under the design as shapes and as the lines of its
    // stitches too, and while the player sews it.
    for view in ["Shapes view", "Stitch Lines view", "Player"] {
        view_button(&harness, view).click();
        harness.run_steps(2);
        assert_eq!(color_at(&mut harness, 36.0, 0.0), tinted, "{view}");
    }
    keep(&mut harness, "reference-image-player");
    harness.get_by_label("Close player").click();
    harness.run_steps(2);
    view_button(&harness, "Thread view").click();
    harness.run_steps(2);

    // The button of how strongly it shows opens a slider under it,
    // from not at all to as it is, set where it's shown at.
    assert!(harness.query_all_by_role(egui::accesskit::Role::Slider).count() == 0);
    harness.get_by_label("Opacity sketch").click();
    harness.run_steps(3);
    assert_eq!(set_to(&harness, "Opacity"), "50%");
    let rail = slider(&harness, "Opacity").rect();
    assert!(rail.top() >= opacity.bottom(), "{rail:?} {opacity:?}");
    keep(&mut harness, "reference-image-opacity");
    // Dragged, the picture on the cloth is shown as strongly as the
    // slider has it, as it goes.
    let along = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    press(&mut harness, along(0.7));
    let strength = |harness: &mut Harness<'_, App>| app(harness).document().design.references[0].strength;
    let held = strength(&mut harness);
    assert!((0.6..0.8).contains(&held), "{held}");
    let stronger = color_at(&mut harness, 36.0, 0.0);
    assert!(redness(stronger) > redness(tinted) + 20, "{stronger:?} {tinted:?}");
    harness.hover_at(along(0.9));
    harness.run_steps(1);
    harness.hover_at(along(1.2));
    harness.run_steps(2);
    assert_eq!(strength(&mut harness), 1.0);
    // As it is, it's the picture's own color.
    let whole = color_at(&mut harness, 36.0, 0.0);
    assert!(
        whole[0].abs_diff(220) <= 2 && whole[1].abs_diff(30) <= 2 && whole[2].abs_diff(30) <= 2,
        "{whole:?}"
    );
    assert_eq!(set_to(&harness, "Opacity"), "100%");
    keep(&mut harness, "reference-image-whole");
    harness.drop_at(along(1.2));
    harness.run_steps(3);
    // However far it was dragged, it was one change.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(strength(&mut harness), 0.5);
    assert_eq!(color_at(&mut harness, 36.0, 0.0), tinted);
    assert_eq!(app(&mut harness).document().design.references.len(), 1);
    // Not at all, at the slider's left end: the cloth is as it was
    // without it.
    let rail = slider(&harness, "Opacity").rect();
    press(&mut harness, egui::pos2(rail.left() + 1.0, rail.center().y));
    harness.drop_at(egui::pos2(rail.left() + 1.0, rail.center().y));
    harness.run_steps(3);
    assert_eq!(strength(&mut harness), 0.0);
    assert_eq!(color_at(&mut harness, 36.0, 0.0), cloth);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(strength(&mut harness), 0.5);
    // A press elsewhere puts the slider away, and does what it does
    // there besides: on a layer's row, it picks the layer.
    harness.get_by_label(&name).click();
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [circle]);
    assert!(harness.query_all_by_role(egui::accesskit::Role::Slider).count() == 0);
    // Escape puts it away too, and what's picked stays picked.
    harness.get_by_label("Opacity sketch").click();
    harness.run_steps(3);
    slider(&harness, "Opacity");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_all_by_role(egui::accesskit::Role::Slider).count() == 0);
    assert_eq!(picked(&mut harness), [circle]);
    // And so does its button pressed again.
    harness.get_by_label("Opacity sketch").click();
    harness.run_steps(3);
    slider(&harness, "Opacity");
    harness.get_by_label("Opacity sketch").click();
    harness.run_steps(3);
    assert!(harness.query_all_by_role(egui::accesskit::Role::Slider).count() == 0);

    // Its eye takes it off the cloth and puts it back: a change each.
    harness.get_by_label("Hide sketch").click();
    harness.run_steps(3);
    assert!(app(&mut harness).document().design.references[0].hidden);
    assert_eq!(color_at(&mut harness, 36.0, 0.0), cloth);
    keep(&mut harness, "reference-image-hidden");
    harness.get_by_label("Show sketch").click();
    harness.run_steps(3);
    assert_eq!(color_at(&mut harness, 36.0, 0.0), tinted);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).document().design.references[0].hidden);
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(3);

    // Saved, it's in the design's file: opened again, it's there as
    // strongly as it was shown.
    let rail_of = |harness: &Harness<'_, App>| slider(harness, "Opacity").rect();
    harness.get_by_label("Opacity sketch").click();
    harness.run_steps(3);
    let rail = rail_of(&harness);
    press(
        &mut harness,
        egui::pos2(rail.left() + rail.width() * 0.3, rail.center().y),
    );
    harness.drop_at(egui::pos2(rail.left() + rail.width() * 0.3, rail.center().y));
    harness.run_steps(3);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    let kept = strength(&mut harness);
    assert!((0.2..0.4).contains(&kept), "{kept}");
    let saved = folder.join("traced.svg");
    assert!(app(&mut harness).save(&saved));
    harness.run_steps(2);
    assert!(!app(&mut harness).document().unsaved());
    let (opened, said) = broidy_desktop::document::Document::open(&saved).unwrap();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(opened.design.references, app(&mut harness).document().design.references);
    assert_eq!(opened.reference_name(opened.design.references[0].id), "sketch");
    // No machine file has it: what's written for a machine is what's
    // sewn, the same with it as without.
    let with = formats::write(&plan::plan(&opened.design), Format::Dst, opened.design.settings.lock).unwrap();
    let mut without = opened.design.clone();
    without.references.clear();
    without.drop_unused_images();
    assert_eq!(
        with,
        formats::write(&plan::plan(&without), Format::Dst, without.settings.lock).unwrap()
    );

    // Its menu deletes it: one change, and it's back gone back over.
    harness.get_by_label("sketch").click_secondary();
    harness.run_steps(3);
    // (A layer's menu: it's named anew and copied there too.)
    harness.get_by_label("Rename");
    // (Its menu's Delete: the one by the row, not the bar's under the
    // cloth.)
    let by = |harness: &Harness<'_, App>, row: egui::Rect| {
        (harness.query_all_by_label("Delete"))
            .map(|node| node.rect().center())
            .min_by(|a, b| a.distance(row.center()).total_cmp(&b.distance(row.center())))
            .expect("Delete, in the menu")
    };
    let deletes = by(&harness, harness.get_by_label("sketch").rect());
    assert!(deletes.distance(row.center()) < 140.0, "{deletes:?} {row:?}");
    harness.hover_at(deletes);
    harness.run_steps(1);
    harness.drag_at(deletes);
    harness.drop_at(deletes);
    harness.run_steps(3);
    assert!(app(&mut harness).document().design.references.is_empty());
    assert!(app(&mut harness).document().design.images.is_empty());
    assert!(harness.query_by_label("sketch").is_none());
    assert_eq!(color_at(&mut harness, 36.0, 0.0), cloth);
    assert_eq!(objects(&mut harness).len(), 1);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().design.references.len(), 1);
    harness.get_by_label("sketch");

    // A file that's no picture is said to be none, and nothing's laid.
    app(&mut harness).add_reference_image(&notes);
    harness.run_steps(3);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert!(title.contains("notes.png"), "{title}");
    assert!(lines[0].contains("PNG"), "{lines:?}");
    assert_eq!(app(&mut harness).document().design.references.len(), 1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    // With nothing sewn, the picture alone has a row; with neither,
    // the panel says there's nothing.
    harness.get_by_label(&name).click_secondary();
    harness.run_steps(3);
    let at = by(&harness, layer);
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(3);
    assert!(objects(&mut harness).is_empty());
    harness.get_by_label("sketch");
    harness.get_by_label("0 layers");
    keep(&mut harness, "reference-image-alone");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_player_goes_back_to_its_first_stitch_and_hides_the_panels() {
    // (Enough to sew that it's still sewing a good while on.)
    let mut harness = at_work(Tool::Run);
    for down in [-30.0, -18.0, -6.0, 6.0, 18.0, 30.0] {
        stroke(&mut harness, &wave(down));
    }
    harness.run_steps(2);
    let total = app(&mut harness).document().stats.stitches;
    view_button(&harness, "Player").click();
    harness.run_steps(2);

    // Its buttons, in a row in the middle of its bar: Back to start
    // the first of them, before Previous color; Hide panels before
    // Close player, the last. All of them within the bar.
    let across = timeline(&harness).rect();
    let (back, previous, hide, close) = (
        harness.get_by_label("Back to start").rect(),
        harness.get_by_label("Previous color").rect(),
        harness.get_by_label("Hide panels").rect(),
        harness.get_by_label("Close player").rect(),
    );
    assert!(
        back.right() <= previous.left() && previous.left() - back.right() < 8.0 && back.size() == previous.size(),
        "{back:?} {previous:?}"
    );
    assert!(
        hide.right() <= close.left() && close.left() - hide.right() < 8.0 && hide.size() == close.size(),
        "{hide:?} {close:?}"
    );
    assert!(
        back.left() >= across.left() && close.right() <= across.right(),
        "{back:?} {close:?} in {across:?}"
    );
    let middle = (back.left() + close.right()) / 2.0;
    assert!((middle - across.center().x).abs() < 1.0, "{middle} {across:?}");
    // The shows under them are within it too.
    for name in ["Jump stitches", "Color changes"] {
        let show = look_row(&harness, name).rect();
        assert!(
            show.left() >= across.left() && show.right() <= across.right(),
            "{show:?}"
        );
    }

    // Back to start, while it's sewing: it sews on, from the first.
    harness.run_steps(4);
    let far = played(&mut harness);
    assert!(
        far > 0 && far < total / 2 && app(&mut harness).player().unwrap().on,
        "{far} of {total}"
    );
    harness.get_by_label("Back to start").click();
    harness.run_steps(1);
    let again = *app(&mut harness).player().unwrap();
    assert!(again.on && again.at < far, "{again:?} from {far}");
    harness.run_steps(2);
    assert!(played(&mut harness) > again.at);
    // Paused part way, it goes back to the first and waits there:
    // where it has nowhere to go back to.
    harness.get_by_label("Pause").click();
    harness.run_steps(2);
    assert!(played(&mut harness) > 0);
    harness.get_by_label("Back to start").click();
    harness.run_steps(3);
    let waiting = *app(&mut harness).player().unwrap();
    assert_eq!((waiting.at, waiting.on), (0, false));
    assert!(!can(&harness, "Back to start") && !can(&harness, "Previous color"));
    keep(&mut harness, "player-back-at-start");
    // From the last stitch too.
    for _ in 0..2 {
        harness.get_by_label("Next color").click();
        harness.run_steps(2);
    }
    assert_eq!(played(&mut harness), total);
    harness.get_by_label("Back to start").click();
    harness.run_steps(2);
    assert_eq!(played(&mut harness), 0);

    // Hide panels: the tools and the panels are gone, the cloth and
    // the player have their room, and the button is lit. It's the
    // clean view, on.
    let (select, layers) = (
        harness.get_by_label("Select").rect(),
        harness.get_by_label("Layers").rect(),
    );
    assert!(!app(&mut harness).clean);
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    assert!(harness.query_by_label("Select").is_none() && harness.query_by_label("Layers").is_none());
    let wider = timeline(&harness).rect();
    let window = harness.ctx.content_rect();
    assert!(
        wider.left() < across.left() && wider.right() > window.right() - 60.0,
        "{wider:?} {across:?}"
    );
    keep(&mut harness, "player-panels-hidden");
    // Pressed again, they're back as they were.
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).clean);
    assert_eq!(harness.get_by_label("Select").rect(), select);
    assert_eq!(harness.get_by_label("Layers").rect(), layers);
    assert_eq!(timeline(&harness).rect(), across);

    // Hidden by the player's button, they're back when the player is
    // closed: by its own Close, or by the bar's button.
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    harness.get_by_label("Close player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).player().is_none() && !app(&mut harness).clean);
    assert_eq!(harness.get_by_label("Layers").rect(), layers);
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    view_button(&harness, "Player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).player().is_none() && !app(&mut harness).clean);

    // The clean view on before the player is opened is left on when
    // it's closed; and the player's button, lit, turns it off.
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);
    view_button(&harness, "Player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean && app(&mut harness).player().is_some());
    harness.get_by_label("Close player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean && harness.query_by_label("Layers").is_none());
    view_button(&harness, "Player").click();
    harness.run_steps(3);
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).clean);
    assert_eq!(harness.get_by_label("Layers").rect(), layers);
    // Turned on by the player's button and then off and on by the
    // bar's own, it's the bar's: left on when the player is closed.
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    for _ in 0..2 {
        harness.get_by_label("Clean view").click();
        harness.run_steps(3);
    }
    assert!(app(&mut harness).clean);
    harness.get_by_label("Close player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    harness.get_by_label("Clean view").click();
    harness.run_steps(3);

    // A tab closed with its player open and the panels hidden by it
    // has them back too.
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    harness.get_by_label("Hide panels").click();
    harness.run_steps(3);
    assert!(app(&mut harness).clean);
    let showing = app(&mut harness).current_tab();
    app(&mut harness).close_tab(showing);
    harness.run_steps(2);
    if app(&mut harness).asking_to_save().is_some() {
        harness.get_by_label("Don't save").click();
        harness.run_steps(3);
    }
    assert!(!app(&mut harness).clean);
    harness.get_by_label("Layers");
}

/// The pictures laid on the cloth to draw over, and those of them that
/// are picked.
fn laid(harness: &mut Harness<'_, App>) -> Vec<Reference> {
    app(harness).document().design.references.clone()
}

fn pictures_picked(harness: &mut Harness<'_, App>) -> Vec<ReferenceId> {
    app(harness).document().picked_references().to_vec()
}

#[test]
fn a_reference_images_row_is_a_layers_row_with_how_strongly_it_shows_where_the_thread_is() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-reference-row-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sketch = folder.join("sketch.bmp");
    std::fs::write(&sketch, bmp(60, 30, [220, 30, 30])).unwrap();

    // (Two clicks four tenths of a second apart, for a row clicked
    // twice: each step here is a tenth.)
    let mut harness = harness_stepping(egui::Theme::Light, MenuBar::Systems, 0.1);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    harness.run_steps(1);
    let circle = shape(&mut harness, "circle");
    let name = objects(&mut harness)[0].name.clone();
    app(&mut harness).add_reference_image(&sketch);
    harness.run_steps(3);
    let id = laid(&mut harness)[0].id;
    let ctx = harness.ctx.clone();
    let place = |harness: &Harness<'_, App>, of: &str| harness.get_by_label(of).rect();
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(!app(&mut harness).document().has_picked());

    // Its row is a layer's row: as tall and as wide, from the same
    // left, with its check, its eye and its lock under theirs.
    let (layer, row) = (place(&harness, &name), place(&harness, "sketch"));
    assert!(
        row.size() == layer.size() && row.left() == layer.left() && row.top() >= layer.bottom() - 0.5,
        "{layer:?} {row:?}"
    );
    for does in ["Select", "Hide", "Lock"] {
        let (theirs, its) = (
            place(&harness, &format!("{does} {name}")),
            place(&harness, &format!("{does} sketch")),
        );
        assert!(
            (theirs.center().x - its.center().x).abs() < 0.5 && theirs.size() == its.size(),
            "{does}: {theirs:?} {its:?}"
        );
        assert!((its.center().y - row.center().y).abs() < 0.5, "{does}");
    }
    // Where theirs begin with their thread, how strongly it shows.
    let opacity = place(&harness, "Opacity sketch");
    assert!(
        opacity.left() >= row.left() && opacity.right() < row.left() + 46.0,
        "{row:?} {opacity:?}"
    );

    // (Pressed with the pointer, that button is what's pressed, and
    // not the row under it: its slider opens, and nothing's picked.)
    harness.hover_at(opacity.center());
    harness.run_steps(1);
    harness.drag_at(opacity.center());
    harness.drop_at(opacity.center());
    harness.run_steps(4);
    slider(&harness, "Opacity");
    assert!(!app(&mut harness).document().has_picked());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_all_by_role(egui::accesskit::Role::Slider).count() == 0);

    // A click picks it, alone: on the cloth too, where the arrow's bar
    // is under it.
    harness.get_by_label(&name).click();
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [circle]);
    harness.get_by_label("sketch").click();
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    assert_eq!(pictures_picked(&mut harness), [id]);
    assert!(ringed(&harness.get_by_label("sketch")) && !ringed(&harness.get_by_label(&name)));
    harness.get_by_label("Deselect sketch");
    harness.get_by_label("Center in hoop");
    // With Ctrl held, with the others picked; and let go again.
    let (ctrl, shift) = (egui::Modifiers::COMMAND, egui::Modifiers::SHIFT);
    harness.get_by_label(&name).click_modifiers(ctrl);
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![id])
    );
    keep(&mut harness, "reference-layer-picked-with");
    harness.get_by_label("sketch").click_modifiers(ctrl);
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![])
    );
    // With Shift held, all from the one last clicked through to it.
    harness.get_by_label(&name).click();
    harness.run_steps(2);
    harness.get_by_label("sketch").click_modifiers(shift);
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![id])
    );
    // A plain click on a layer that's sewn lets it go.
    harness.get_by_label(&name).click();
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![])
    );
    // Its check picks it with what's picked, and lets it go.
    harness.get_by_label("Select sketch").click();
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![id])
    );
    harness.get_by_label("Deselect sketch").click();
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![])
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // Its lock: a change. Locked, it isn't picked on the cloth, and
    // its menu names and copies it, and doesn't delete it.
    harness.get_by_label("Lock sketch").click();
    harness.run_steps(2);
    assert!(laid(&mut harness)[0].locked);
    harness.get_by_label("Unlock sketch");
    click_at(&mut harness, 36.0, 0.0);
    assert!(!app(&mut harness).document().has_picked());
    harness.get_by_label("sketch").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Rename");
    harness.get_by_label("Copy");
    assert!(harness.query_by_label("Delete").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(!laid(&mut harness)[0].locked);
    harness.get_by_label("Lock sketch");

    // Clicked twice, it's given another name, typed in its row: it
    // alone, its file keeping its own.
    let at = place(&harness, "sketch").center();
    harness.hover_at(at);
    harness.run_steps(1);
    for _ in 0..2 {
        harness.drag_at(at);
        harness.drop_at(at);
    }
    harness.run_steps(4);
    assert_eq!(pictures_picked(&mut harness), [id]);
    let typed = field(&harness).rect();
    assert!(typed.contains(at), "{typed:?} {at:?}");
    harness.event(egui::Event::Text("Tracing".into()));
    harness.run_steps(2);
    keep(&mut harness, "reference-layer-named");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().reference_name(id), "Tracing");
    assert_eq!(app(&mut harness).document().design.images[0].name, "sketch");
    harness.get_by_label("Hide Tracing");
    assert!(harness.query_by_label("sketch").is_none());
    // F2 names the one that's picked, as it does a layer that's sewn.
    harness.key_press(egui::Key::F2);
    harness.run_steps(4);
    harness.event(egui::Event::Text("Cat".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().reference_name(id), "Cat");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().reference_name(id), "Tracing");

    // Its menu copies it: the copy lies right over it, a little down
    // and to the right, from the same file, and is what's picked.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    harness.get_by_label("Tracing").click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Copy").click();
    harness.run_steps(3);
    let both = laid(&mut harness);
    assert_eq!((both.len(), both[0].id), (2, id));
    let copy = both[1].id;
    assert_eq!(pictures_picked(&mut harness), [copy]);
    assert!((both[1].bounds().center() - pt(5.0, 5.0)).length() < 1e-6);
    assert_eq!(app(&mut harness).document().design.images.len(), 1);
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("1 layer");
    harness.key_press(egui::Key::F2);
    harness.run_steps(4);
    harness.event(egui::Event::Text("Over".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    // The one over the others is listed first of them, under the
    // layers that are sewn.
    let (over, under) = (place(&harness, "Over"), place(&harness, "Tracing"));
    assert!(
        over.top() >= layer.bottom() - 0.5 && under.top() >= over.bottom() - 0.5,
        "{over:?} {under:?}"
    );
    // The other hidden and locked: faded, its eye and its lock on.
    harness.get_by_label("Hide Tracing").click();
    harness.run_steps(2);
    harness.get_by_label("Lock Tracing").click();
    harness.run_steps(2);
    keep(&mut harness, "reference-layer-row");
    for _ in 0..2 {
        app(&mut harness).run(Command::Undo, &ctx);
        harness.run_steps(3);
    }

    // Its row pulled down under the other's, it lies under it: one
    // change. They're under what's sewn still.
    let lie = |harness: &mut Harness<'_, App>| laid(harness).iter().map(|r| r.id).collect::<Vec<_>>();
    let to = under.center() + egui::vec2(0.0, 30.0);
    drag_to(&mut harness, over.center(), to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(lie(&mut harness), [copy, id]);
    assert_eq!(order(&mut harness), [circle]);
    assert!(place(&harness, "Tracing").top() < place(&harness, "Over").top());
    assert!(place(&harness, "Tracing").top() >= place(&harness, &name).bottom() - 0.5);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(lie(&mut harness), [id, copy]);

    // Delete takes the one that's picked out, as it does an object.
    assert_eq!(pictures_picked(&mut harness), [copy]);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(3);
    assert_eq!(lie(&mut harness), [id]);
    assert!(!app(&mut harness).document().has_picked());
    assert!(harness.query_by_label("Over").is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_reference_image_is_picked_on_the_cloth_and_the_arrows_bar_works_on_it() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-reference-picked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sketch = folder.join("sketch.bmp");
    std::fs::write(&sketch, bmp(60, 30, [220, 30, 30])).unwrap();

    let mut harness = at_work(Tool::Select);
    app(&mut harness).settings.collapses(Panel::Sequence.name(), true);
    let circle = shape(&mut harness, "circle");
    app(&mut harness).add_reference_image(&sketch);
    harness.run_steps(3);
    let id = laid(&mut harness)[0].id;
    let of = |harness: &mut Harness<'_, App>, id: ReferenceId| {
        (laid(harness).into_iter())
            .find(|reference| reference.id == id)
            .expect("the picture's there")
    };
    let round = |harness: &mut Harness<'_, App>| of(harness, id).bounds();
    let sized =
        |round: Rect, wide: f64, tall: f64| (round.width() - wide).abs() < 0.5 && (round.height() - tall).abs() < 0.5;
    assert!(sized(round(&mut harness), 90.0, 45.0));

    // With the arrow, a click on what's sewn picks that; on the picture
    // beside it, the picture, which has the frame round it.
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![])
    );
    click_at(&mut harness, 36.0, 0.0);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![], vec![id])
    );
    assert_eq!(app(&mut harness).document().extent(), Some(round(&mut harness)));
    // Under the cloth, the arrow's bar, for it: all of it but what
    // needs an outline.
    for does in [
        "Copy",
        "Center in hoop",
        "Flip horizontal",
        "Flip vertical",
        "Turn left",
        "Turn right",
        "Delete",
    ] {
        assert!(can(&harness, does), "{does}");
    }
    assert!(harness.query_by_label("Split").is_none());
    angle_field(&harness, "0°");
    // (And the Stitch panel has nothing to set for it.)
    harness.get_by_label("Select an object to change its stitch.");
    keep(&mut harness, "reference-picked");

    // Dragged, it's moved: one change. What's sewn stays.
    let sewn = objects(&mut harness);
    stroke(&mut harness, &[(36.0, 0.0), (40.0, 4.0), (46.0, 10.0)]);
    assert!((round(&mut harness).center() - pt(10.0, 10.0)).length() < 0.3);
    assert_eq!(objects(&mut harness), sewn);
    assert_eq!(pictures_picked(&mut harness), [id]);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(round(&mut harness).center().length() < 1e-6);
    assert_eq!(pictures_picked(&mut harness), [id]);

    // The frame's bottom right corner taken out a fifth as far again:
    // larger by as much, at its proportions, its top left where it was.
    let frame = |harness: &mut Harness<'_, App>| {
        let round = app(harness).document().extent().unwrap();
        let (min, max) = (app(harness).on_screen(round.min), app(harness).on_screen(round.max));
        (egui::Rect::from_min_max(min, max).expand(6.0), round)
    };
    let (shown, was) = frame(&mut harness);
    let to = app(&mut harness).on_screen(pt(was.max.x + was.width() / 5.0, was.max.y + was.height() / 5.0));
    pull(&mut harness, shown.right_bottom(), to + egui::vec2(6.0, 6.0));
    let larger = round(&mut harness);
    assert!(
        sized(larger, 108.0, 54.0) && (larger.min - was.min).length() < 0.3,
        "{larger:?}"
    );
    keep(&mut harness, "reference-resized");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert!(sized(round(&mut harness), 90.0, 45.0));
    // It has no handle in the middle of a side: a picture isn't
    // stretched. A pull from there is a pull on the bare cloth.
    let (shown, was) = frame(&mut harness);
    pull(
        &mut harness,
        shown.right_center(),
        shown.right_center() + egui::vec2(30.0, 0.0),
    );
    assert_eq!(round(&mut harness), was);
    assert!(!app(&mut harness).document().has_picked());
    click_at(&mut harness, 36.0, 0.0);
    assert_eq!(pictures_picked(&mut harness), [id]);

    // The knob above it taken round to its right: a quarter turn, and
    // the bar says so.
    let (shown, _) = frame(&mut harness);
    let knob = egui::pos2(shown.center().x, shown.top() - 24.0);
    let far = shown.center().y - knob.y;
    pull(&mut harness, knob, shown.center() + egui::vec2(far, 0.0));
    assert!(sized(round(&mut harness), 45.0, 90.0), "{:?}", round(&mut harness));
    angle_field(&harness, "90°");
    keep(&mut harness, "reference-turned");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    angle_field(&harness, "0°");

    // The bar's quarter turns, and its angle set by its slider:
    // however far it's dragged, one change.
    harness.get_by_label("Turn right").click();
    harness.run_steps(2);
    assert!(sized(round(&mut harness), 45.0, 90.0));
    angle_field(&harness, "90°");
    harness.get_by_label("Turn left").click();
    harness.run_steps(2);
    assert!(sized(round(&mut harness), 90.0, 45.0));
    angle_field(&harness, "0°").click();
    harness.run_steps(3);
    let rail = slider(&harness, "Angle").rect();
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    press(&mut harness, at(0.6));
    for share in [0.65, 0.7, 0.75] {
        harness.hover_at(at(share));
        harness.run_steps(1);
    }
    let turned = app(&mut harness).document().selection_angle().unwrap();
    assert!((80.0..100.0).contains(&turned), "{turned}");
    assert_eq!(of(&mut harness, id).angle, turned);
    harness.drop_at(at(0.75));
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(pictures_picked(&mut harness), [id]);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(of(&mut harness, id).angle, 0.0);
    assert!(sized(round(&mut harness), 90.0, 45.0));

    // Turned over, the picture's left is at its right, where it lay.
    let left = of(&mut harness, id).corners()[0];
    harness.get_by_label("Flip horizontal").click();
    harness.run_steps(2);
    assert!((of(&mut harness, id).corners()[1] - left).length() < 1e-6);
    harness.get_by_label("Flip vertical").click();
    harness.run_steps(2);
    assert!((of(&mut harness, id).corners()[2] - left).length() < 1e-6);
    assert!(round(&mut harness).center().length() < 1e-6);
    // Moved aside, and into the middle of the hoop again.
    stroke(&mut harness, &[(36.0, 0.0), (30.0, -6.0), (26.0, -10.0)]);
    assert!((round(&mut harness).center() - pt(-10.0, -10.0)).length() < 0.3);
    harness.get_by_label("Center in hoop").click();
    harness.run_steps(2);
    assert!(round(&mut harness).center().length() < 1e-6);

    // Copy: another, right over it, a little down and to the right,
    // picked in its place. Delete takes that away.
    harness.get_by_label("Copy").click();
    harness.run_steps(2);
    let both = laid(&mut harness);
    assert_eq!((both.len(), both[0].id), (2, id));
    let copy = both[1].id;
    assert_eq!(pictures_picked(&mut harness), [copy]);
    assert!((both[1].bounds().center() - pt(5.0, 5.0)).length() < 1e-6);
    harness.get_by_label("Delete").click();
    harness.run_steps(2);
    assert_eq!(laid(&mut harness).len(), 1);
    assert!(harness.query_by_label("Copy").is_none());
    assert_eq!(app(&mut harness).document().design.images.len(), 1);

    // Picked with something sewn, in the layers, they're turned as
    // one thing: and the two are let go together.
    click_at(&mut harness, 0.0, 0.0);
    harness.get_by_label("sketch").click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(
        (picked(&mut harness), pictures_picked(&mut harness)),
        (vec![circle], vec![id])
    );
    harness.get_by_label("Turn right").click();
    harness.run_steps(2);
    assert_eq!(
        (objects(&mut harness)[0].angle, of(&mut harness, id).angle),
        (90.0, 90.0)
    );
    assert!(sized(round(&mut harness), 45.0, 90.0));
    keep(&mut harness, "reference-picked-with");
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!((objects(&mut harness)[0].angle, of(&mut harness, id).angle), (0.0, 0.0));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(!app(&mut harness).document().has_picked());

    // Locked, or off the cloth, a click on it picks nothing; and
    // what's picked in the layers isn't moved by the keys nor the bar.
    harness.get_by_label("Lock sketch").click();
    harness.run_steps(2);
    click_at(&mut harness, 36.0, 0.0);
    assert!(!app(&mut harness).document().has_picked());
    harness.get_by_label("sketch").click();
    harness.run_steps(2);
    assert_eq!(pictures_picked(&mut harness), [id]);
    assert!(can(&harness, "Copy") && !can(&harness, "Turn right") && !can(&harness, "Delete"));
    harness.key_press(egui::Key::Delete);
    harness.run_steps(2);
    assert_eq!(laid(&mut harness).len(), 1);
    harness.get_by_label("Unlock sketch").click();
    harness.run_steps(2);
    harness.get_by_label("Hide sketch").click();
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    click_at(&mut harness, 36.0, 0.0);
    assert!(!app(&mut harness).document().has_picked());
    harness.get_by_label("Show sketch").click();
    harness.run_steps(2);

    // With another tool in hand, a press on it is that tool's.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(30.0, 15.0), (40.0, 15.0)]);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(pictures_picked(&mut harness).is_empty());
    assert!(sized(round(&mut harness), 90.0, 45.0) && round(&mut harness).center().length() < 1e-6);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A harness in the work area with the Transform panel alone down the
/// side, and a tool in hand.
fn at_transform<'a>(tool: Tool) -> Harness<'a, App> {
    let mut harness = at_work(tool);
    for other in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    app(&mut harness).settings.closes_panel(Panel::Transform.name(), false);
    harness.run_steps(3);
    harness
}

/// What's so called in the panels down the window's right: the
/// Transform panel's own, and not the one in the bar under the cloth
/// that's called the same.
fn in_transform<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    let left = harness.ctx.content_rect().right() - panels::WIDE;
    (harness.query_all_by_label(name))
        .find(|node| node.rect().left() >= left)
        .unwrap_or_else(|| panic!("{name} in the Transform panel"))
}

/// One of the Transform panel's fields, by what it's the field of.
fn transform_field<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("the field of {name}"))
}

/// What one of them has in it.
fn transform_says(harness: &Harness<'_, App>, name: &str) -> String {
    let field = transform_field(harness, name);
    field.accesskit_node().value().unwrap_or_default()
}

/// Types in one of them, in place of what's there, and leaves the keys
/// in it.
fn type_in_transform(harness: &mut Harness<'_, App>, name: &str, typed: &str) {
    transform_field(harness, name).click();
    harness.run_steps(3);
    harness.event(egui::Event::Text(typed.into()));
    harness.run_steps(2);
}

/// Types in one of them, and Enter.
fn enter_in_transform(harness: &mut Harness<'_, App>, name: &str, typed: &str) {
    type_in_transform(harness, name, typed);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
}

#[test]
fn the_transform_panel_says_where_whats_picked_is_and_how_large_and_takes_them_typed() {
    let mut harness = at_transform(Tool::Select);
    let said = broidy_desktop::words::words();
    let mm = |mm: f64| said.setting(mm, 1, Unit::Millimeters);
    let round = |harness: &mut Harness<'_, App>| app(harness).document().extent().unwrap();
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    // With nothing picked, it says to pick something, and its foot
    // says nothing.
    harness.get_by_label("Select something to move, resize or turn it.");
    assert!(harness.query_by_label("Position").is_none());
    keep(&mut harness, "transform-nothing-picked");

    // With something: where its middle is, from the hoop's middle, how
    // wide and how tall the box round it is, and how far it's turned.
    let id = shape(&mut harness, "rectangle");
    harness.run_steps(2);
    let was = round(&mut harness);
    let middle = was.center();
    let down: Vec<f32> = ["Position", "Size", "Angle", "Flip horizontal", "Center in hoop", "Copy"]
        .iter()
        .map(|name| in_transform(&harness, name).rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert_eq!(
        ["X", "Y", "Width", "Height", "Angle"].map(|name| transform_says(&harness, name)),
        [
            mm(was.center().x),
            mm(was.center().y),
            mm(was.width()),
            mm(was.height()),
            "0°".to_string()
        ]
    );
    harness.get_by_label(&format!(
        "1 layer · {}",
        said.size(was.width(), was.height(), Unit::Millimeters)
    ));
    assert!(ringed(&in_transform(&harness, "Reference point: center")));
    assert!(ringed(&in_transform(&harness, "Keep proportions")));
    // (With one shape picked, there are no shapes to make of it.)
    assert!(harness.query_by_label("Shape Modes").is_none());
    keep(&mut harness, "transform-picked");

    // X typed, with a comma and its unit, and Enter: its middle is
    // there. One change; and it's still what's picked.
    type_in_transform(&mut harness, "X", "12,5 mm");
    keep(&mut harness, "transform-typing");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!((round(&mut harness).center() - pt(12.5, middle.y)).length() < 0.02);
    assert_eq!(transform_says(&harness, "X"), "12.5 mm");
    assert_eq!(picked(&mut harness), [id]);
    undo(&mut harness);
    assert!((round(&mut harness).center() - middle).length() < 1e-6);
    // Escape gives up what was typed, and isn't the cloth's to let go
    // of what's picked by; and what isn't a length is nothing.
    type_in_transform(&mut harness, "Y", "33");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    enter_in_transform(&mut harness, "Y", "down a bit");
    assert!((round(&mut harness).center() - middle).length() < 1e-6);
    assert_eq!(picked(&mut harness), [id]);
    assert_eq!(transform_says(&harness, "Y"), mm(middle.y));
    // (Nothing was changed by either: what was undone is still there
    // to redo.)
    assert!(app(&mut harness).document().can_redo());
    // Further than it goes, it goes as far as it does.
    enter_in_transform(&mut harness, "X", "-9999");
    assert!((round(&mut harness).center().x + 500.0).abs() < 0.02);
    undo(&mut harness);
    // The keys taken elsewhere, what was typed is taken too.
    type_in_transform(&mut harness, "Y", "-8");
    transform_field(&harness, "X").click();
    harness.run_steps(3);
    assert!((round(&mut harness).center() - pt(middle.x, -8.0)).length() < 0.02);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [id]);

    // Another of the nine points chosen: X and Y are that point's.
    in_transform(&harness, "Reference point: top left").click();
    harness.run_steps(3);
    assert!(ringed(&in_transform(&harness, "Reference point: top left")));
    assert!(!ringed(&in_transform(&harness, "Reference point: center")));
    let now = round(&mut harness);
    assert_eq!(
        (transform_says(&harness, "X"), transform_says(&harness, "Y")),
        (mm(now.min.x), mm(now.min.y))
    );
    // A width typed: that wide, as much taller, and that corner where
    // it was. One change.
    enter_in_transform(&mut harness, "Width", "80");
    let wider = round(&mut harness);
    assert!((wider.width() - 80.0).abs() < 0.05, "{}", wider.width());
    assert!((wider.height() / wider.width() - now.height() / now.width()).abs() < 0.02);
    assert!((wider.min - now.min).length() < 0.05);
    assert_eq!(transform_says(&harness, "Width"), "80 mm");
    undo(&mut harness);
    assert!((round(&mut harness).width() - now.width()).abs() < 1e-6);
    // Let go of each other, the height typed leaves the width.
    in_transform(&harness, "Keep proportions").click();
    harness.run_steps(3);
    assert!(!ringed(&in_transform(&harness, "Keep proportions")));
    enter_in_transform(&mut harness, "Height", "1 cm");
    let shorter = round(&mut harness);
    assert!((shorter.height() - 10.0).abs() < 0.05 && (shorter.width() - now.width()).abs() < 0.05);
    assert!((shorter.min - now.min).length() < 0.05);
    undo(&mut harness);

    // An angle typed, and Enter: turned to it, and the field says how
    // far it's turned. Another typed, it's turned to that and not by
    // it; there's nothing to press after it, and it's one change.
    enter_in_transform(&mut harness, "Angle", "90");
    assert_eq!(app(&mut harness).document().selection_angle(), Some(90.0));
    assert_eq!(transform_says(&harness, "Angle"), "90°");
    enter_in_transform(&mut harness, "Angle", "45°");
    assert_eq!(app(&mut harness).document().selection_angle(), Some(45.0));
    assert_eq!(transform_says(&harness, "Angle"), "45°");
    assert!(harness.query_by_label("Apply").is_none());
    undo(&mut harness);
    assert_eq!(app(&mut harness).document().selection_angle(), Some(90.0));
    assert_eq!(transform_says(&harness, "Angle"), "90°");
    // The quarter turns beside it, as the bar under the cloth has them:
    // the field follows.
    in_transform(&harness, "Turn left").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().selection_angle(), Some(0.0));
    assert_eq!(transform_says(&harness, "Angle"), "0°");
    in_transform(&harness, "Turn right").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).document().selection_angle(), Some(90.0));
    assert_eq!(transform_says(&harness, "Angle"), "90°");
    keep(&mut harness, "transform-turned");
}

/// What's so called in the bar under the cloth, and not in the panels
/// down the window's right.
fn under_cloth<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    let left = harness.ctx.content_rect().right() - panels::WIDE;
    (harness.query_all_by_label(name))
        .find(|node| node.rect().left() < left)
        .unwrap_or_else(|| panic!("{name} under the cloth"))
}

#[test]
fn whats_picked_is_put_in_the_hoops_middle_one_way_alone_across_it_or_down_it() {
    let mut harness = at_transform(Tool::Line);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    stroke(&mut harness, &[(-10.0, -15.0), (20.0, 0.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    click_at(&mut harness, 5.0, -7.5);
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
    let drawn = ((-10.0, -15.0), (20.0, 0.0));
    assert!(near(ends(&mut harness, line), drawn.0, drawn.1));

    // In the bar under the cloth, right after Center in hoop, and in the
    // panel's row of the hoop between it and Fit to hoop.
    let (across, down) = ("Center horizontally in hoop", "Center vertically in hoop");
    let row = |of: &dyn Fn(&str) -> egui::Rect| ["Center in hoop", across, down].map(of);
    let bar = row(&|name| under_cloth(&harness, name).rect());
    assert!(bar.windows(2).all(|two| two[0].right() <= two[1].left()), "{bar:?}");
    assert!(bar[2].right() <= harness.get_by_label_contains("Group (").rect().left());
    let panel = row(&|name| in_transform(&harness, name).rect());
    assert!(panel.windows(2).all(|two| two[0].right() <= two[1].left()), "{panel:?}");
    assert!(panel[2].right() <= in_transform(&harness, "Fit to hoop").rect().left());
    assert!(in_transform(&harness, "Fit to hoop").rect().right() <= harness.ctx.content_rect().right());
    keep(&mut harness, "center-one-way");

    // Across: it's moved left or right alone, until its middle is the
    // hoop's that way, and it's as far up as it was. Down: the other.
    // The same from the bar and from the panel, one change each.
    for (name, a, b) in [
        (across, (-15.0, -15.0), (15.0, 0.0)),
        (down, (-10.0, -7.5), (20.0, 7.5)),
    ] {
        under_cloth(&harness, name).click();
        harness.run_steps(3);
        let put = ends(&mut harness, line);
        assert!(near(put, a, b), "{name}: {put:?}");
        assert_eq!(picked(&mut harness), [line]);
        // (There already, it's nothing to go back over.)
        under_cloth(&harness, name).click();
        harness.run_steps(3);
        undo(&mut harness);
        assert!(near(ends(&mut harness, line), drawn.0, drawn.1), "{name}");
        in_transform(&harness, name).click();
        harness.run_steps(3);
        assert_eq!(ends(&mut harness, line), put, "{name}");
        undo(&mut harness);
    }
    // One after the other, it's in the hoop's middle, as Center in hoop
    // puts it.
    under_cloth(&harness, across).click();
    harness.run_steps(3);
    under_cloth(&harness, down).click();
    harness.run_steps(3);
    assert!(near(ends(&mut harness, line), (-15.0, -7.5), (15.0, 7.5)));
    undo(&mut harness);
    undo(&mut harness);
    assert!(near(ends(&mut harness, line), drawn.0, drawn.1));
}

#[test]
fn the_transform_panels_buttons_flip_center_fit_and_copy_whats_picked_as_the_bar_does() {
    let mut harness = at_transform(Tool::Line);
    let said = broidy_desktop::words::words();
    let mm = |mm: f64| said.setting(mm, 1, Unit::Millimeters);
    let round = |harness: &mut Harness<'_, App>| app(harness).document().extent().unwrap();
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    stroke(&mut harness, &[(-10.0, -15.0), (20.0, 0.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    click_at(&mut harness, 5.0, -7.5);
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
    assert!(near(ends(&mut harness, line), (-10.0, -15.0), (20.0, 0.0)));

    // Each of the two flips, as the bar under the cloth does it: the
    // same line of it, from the panel or from the bar. One change each.
    for (name, a, b) in [
        ("Flip horizontal", (20.0, -15.0), (-10.0, 0.0)),
        ("Flip vertical", (-10.0, 0.0), (20.0, -15.0)),
    ] {
        in_transform(&harness, name).click();
        harness.run_steps(3);
        let flipped = ends(&mut harness, line);
        assert!(near(flipped, a, b), "{name}: {flipped:?}");
        undo(&mut harness);
        assert!(near(ends(&mut harness, line), (-10.0, -15.0), (20.0, 0.0)));
        under_cloth(&harness, name).click();
        harness.run_steps(3);
        assert_eq!(ends(&mut harness, line), flipped, "{name}");
        undo(&mut harness);
    }

    // Into the middle of the hoop; then the size that just goes in it,
    // 2 mm to spare at each side of the 100 there are, still in the
    // middle: as wide as that, and as much taller. One change.
    in_transform(&harness, "Center in hoop").click();
    harness.run_steps(3);
    assert!(near(ends(&mut harness, line), (-15.0, -7.5), (15.0, 7.5)));
    in_transform(&harness, "Fit to hoop").click();
    harness.run_steps(3);
    let fitted = ends(&mut harness, line);
    assert!(near(fitted, (-48.0, -24.0), (48.0, 24.0)), "{fitted:?}");
    assert_eq!(picked(&mut harness), [line]);
    assert_eq!(
        ["X", "Y", "Width", "Height"].map(|name| transform_says(&harness, name)),
        [mm(0.0), mm(0.0), mm(96.0), mm(48.0)]
    );
    keep(&mut harness, "transform-fitted");
    // (There already, it's nothing to go back over.)
    in_transform(&harness, "Fit to hoop").click();
    harness.run_steps(3);
    undo(&mut harness);
    assert!(near(ends(&mut harness, line), (-15.0, -7.5), (15.0, 7.5)));

    // Copy: another over it, a little down and to the right, picked in
    // its place, as the bar's Copy leaves it.
    in_transform(&harness, "Copy").click();
    harness.run_steps(3);
    let both = objects(&mut harness);
    assert_eq!(both.len(), 2);
    let copy = both[1].id;
    assert_eq!(picked(&mut harness), [copy]);
    assert!(near(ends(&mut harness, copy), (-10.0, -2.5), (20.0, 12.5)));

    // Dragged on the cloth, the fields say where it is as it goes, and
    // where it's let go.
    let was = round(&mut harness);
    let from = app(&mut harness).on_screen(pt(5.0, 5.0));
    press(&mut harness, from);
    for along in [4.0, 8.0, 12.0] {
        let at = app(&mut harness).on_screen(pt(5.0 + along, 5.0));
        harness.hover_at(at);
        harness.run_steps(1);
    }
    harness.run_steps(2);
    let going: f64 = transform_says(&harness, "X").trim_end_matches(" mm").parse().unwrap();
    assert!((going - (was.center().x + 12.0)).abs() < 0.35, "{going}");
    assert_eq!(transform_says(&harness, "Width"), mm(was.width()));
    keep(&mut harness, "transform-dragging");
    let to = app(&mut harness).on_screen(pt(17.0, 5.0));
    harness.drop_at(to);
    harness.run_steps(3);
    let now = round(&mut harness);
    assert!((now.center().x - (was.center().x + 12.0)).abs() < 0.35);
    assert_eq!(transform_says(&harness, "X"), mm(now.center().x));
}

#[test]
fn what_cant_be_changed_is_only_said_and_copied_by_the_transform_panel() {
    let mut harness = at_transform(Tool::Select);
    let round = |harness: &mut Harness<'_, App>| app(harness).document().extent().unwrap();
    // The layers are beside it, for the lock in their rows.
    app(&mut harness).settings.closes_panel(Panel::Layers.name(), false);
    let id = shape(&mut harness, "rectangle");
    harness.run_steps(3);
    let name = objects(&mut harness)[0].name.clone();
    harness.get_by_label(&format!("Lock {name}")).click();
    harness.run_steps(3);
    assert!(objects(&mut harness)[0].locked);
    assert_eq!(picked(&mut harness), [id]);
    let was = round(&mut harness);
    let outline = objects(&mut harness)[0].path.subpaths.clone();

    // Where it is and how large is still said; nothing of it is typed,
    // and what would move, resize or turn it can't be pressed.
    for name in ["X", "Y", "Width", "Height", "Angle"] {
        assert!(transform_field(&harness, name).accesskit_node().is_disabled(), "{name}");
    }
    for name in [
        "Turn left",
        "Turn right",
        "Flip horizontal",
        "Flip vertical",
        "Center in hoop",
        "Center horizontally in hoop",
        "Center vertically in hoop",
        "Fit to hoop",
    ] {
        assert!(in_transform(&harness, name).accesskit_node().is_disabled(), "{name}");
        in_transform(&harness, name).click();
        harness.run_steps(2);
    }
    assert_eq!(round(&mut harness), was);
    assert_eq!(objects(&mut harness)[0].path.subpaths, outline);
    keep(&mut harness, "transform-locked");
    // The point X and Y are of is still chosen: it's said of, not done to.
    in_transform(&harness, "Reference point: bottom right").click();
    harness.run_steps(3);
    assert!(ringed(&in_transform(&harness, "Reference point: bottom right")));
    let said = broidy_desktop::words::words();
    assert_eq!(
        transform_says(&harness, "X"),
        said.setting(was.max.x, 1, Unit::Millimeters)
    );
    // And it can be copied: the copy is free.
    assert!(!in_transform(&harness, "Copy").accesskit_node().is_disabled());
    in_transform(&harness, "Copy").click();
    harness.run_steps(3);
    let both = objects(&mut harness);
    assert_eq!(both.len(), 2);
    assert_eq!(picked(&mut harness), [both[1].id]);
}

#[test]
fn two_shapes_picked_are_made_into_others_from_the_transform_panel() {
    use broidy_engine::model::Pathfinder;
    let mut harness = at_transform(Tool::Select);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    let both = |harness: &mut Harness<'_, App>| {
        stroke(harness, &[(-49.0, -49.5), (0.0, 0.0), (49.0, 49.0)]);
        harness.run_steps(3);
    };
    // One shape picked: there's nothing to make of it with another.
    let back = shape(&mut harness, "rectangle");
    enter_in_transform(&mut harness, "X", "-12");
    assert!(harness.query_by_label("Shape Modes").is_none());
    assert!(harness.query_by_label("Pathfinders").is_none());
    // Two, one over the other: the four shape modes, and under them the
    // six pathfinders, each a button with its name to hover for.
    let front = shape(&mut harness, "circle");
    both(&mut harness);
    assert_eq!(picked(&mut harness).len(), 2);
    let modes = ["Unite", "Minus Front", "Intersect", "Exclude"];
    let finders = ["Divide", "Trim", "Merge", "Crop", "Outline", "Minus Back"];
    for (title, row) in [("Shape Modes", &modes[..]), ("Pathfinders", &finders[..])] {
        let title = in_transform(&harness, title).rect();
        let places: Vec<egui::Rect> = row.iter().map(|name| in_transform(&harness, name).rect()).collect();
        assert!(places.windows(2).all(|two| two[0].right() <= two[1].left()));
        assert!(
            places
                .iter()
                .all(|place| place.top() >= title.bottom() - 0.5 && place.top() < title.bottom() + 12.0)
        );
    }
    assert!(in_transform(&harness, "Shape Modes").rect().top() > in_transform(&harness, "Copy").rect().bottom());
    assert!(in_transform(&harness, "Pathfinders").rect().top() > in_transform(&harness, "Unite").rect().bottom());
    keep(&mut harness, "transform-shapes");
    in_transform(&harness, "Minus Front").hover();
    harness.run_steps(40);
    harness.get_by_label("The one at the back, less what the others cover.");
    keep(&mut harness, "transform-shapes-hover");
    let away = app(&mut harness).on_screen(pt(40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);

    // Each pressed makes what the engine makes of the two, which is
    // what's picked then; and it's one change to go back over.
    let ways = [
        ("Unite", Pathfinder::Unite),
        ("Minus Front", Pathfinder::MinusFront),
        ("Intersect", Pathfinder::Intersect),
        ("Exclude", Pathfinder::Exclude),
        ("Divide", Pathfinder::Divide),
        ("Trim", Pathfinder::Trim),
        ("Merge", Pathfinder::Merge),
        ("Crop", Pathfinder::Crop),
        ("Outline", Pathfinder::Outline),
        ("Minus Back", Pathfinder::MinusBack),
    ];
    let mut counts = Vec::new();
    for (name, how) in ways {
        let mut expected = app(&mut harness).document().design.clone();
        let mut made = expected.pathfinder(&[back, front], how).expect(name);
        in_transform(&harness, name).click();
        harness.run_steps(3);
        let now = objects(&mut harness);
        let outlines = |objects: &[Object]| -> Vec<_> {
            objects
                .iter()
                .map(|object| (object.id, object.path.subpaths.clone()))
                .collect()
        };
        assert_eq!(outlines(&now), outlines(&expected.objects), "{name}");
        let mut chosen = picked(&mut harness);
        chosen.sort();
        made.sort();
        assert_eq!(chosen, made, "{name}");
        // Each has a name of its own.
        let mut names: Vec<&str> = now.iter().map(|object| object.name.as_str()).collect();
        assert!(names.iter().all(|name| !name.is_empty()), "{name}: {names:?}");
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), now.len(), "{name}");
        counts.push(now.len());
        if how == Pathfinder::Divide {
            keep(&mut harness, "transform-divided");
        }
        undo(&mut harness);
        assert_eq!(
            objects(&mut harness).iter().map(|object| object.id).collect::<Vec<_>>(),
            [back, front],
            "{name}"
        );
        both(&mut harness);
        assert_eq!(picked(&mut harness).len(), 2, "{name}");
    }
    // (One shape of the two, but for the three parts they're divided
    // into, and the two that are trimmed.)
    assert_eq!(counts[..6], [1, 1, 1, 1, 3, 2], "{counts:?}");

    // Apart, there's nothing where they overlap: nothing's changed.
    click_at(&mut harness, -45.0, -45.0);
    click_at(&mut harness, 12.0, 0.0);
    assert_eq!(picked(&mut harness), [front]);
    enter_in_transform(&mut harness, "X", "38");
    both(&mut harness);
    assert_eq!(picked(&mut harness).len(), 2);
    let before = objects(&mut harness).len();
    in_transform(&harness, "Intersect").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), before);
    assert_eq!(picked(&mut harness).len(), 2);
}

/// A row of the Path panel, by its name.
fn in_path<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    let left = harness.ctx.content_rect().right() - panels::WIDE;
    (harness.query_all_by_label(name))
        .filter(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .find(|node| node.rect().left() >= left)
        .unwrap_or_else(|| panic!("{name} in the Path panel"))
}

#[test]
fn the_path_panel_makes_objects_from_the_ones_picked() {
    use broidy_engine::model::{Design, Pathfinder};
    // The Path panel alone down the side; the Transform panel over
    // it only while something's typed there.
    let mut harness = at_transform(Tool::Select);
    app(&mut harness).settings.closes_panel(Panel::Path.name(), false);
    let transform = |harness: &mut Harness<'_, App>, shown: bool| {
        app(harness).settings.closes_panel(Panel::Transform.name(), !shown);
        harness.run_steps(3);
    };
    transform(&mut harness, false);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    let both = |harness: &mut Harness<'_, App>| {
        stroke(harness, &[(-49.0, -49.5), (0.0, 0.0), (49.0, 49.0)]);
        harness.run_steps(3);
    };
    let pressable = |harness: &Harness<'_, App>, name: &str| !in_path(harness, name).accesskit_node().is_disabled();
    let names = [
        "Union",
        "Difference",
        "Intersection",
        "Exclusion",
        "Division",
        "Cut Path",
        "Combine",
        "Break Apart",
        "Split Path",
        "Fracture",
        "Flatten",
    ];

    // With nothing picked, all eleven are there, one under the other
    // in three groups, and none can be pressed.
    let places: Vec<egui::Rect> = names.iter().map(|name| in_path(&harness, name).rect()).collect();
    assert!(places.windows(2).all(|two| two[0].bottom() <= two[1].top() + 0.5));
    let gaps: Vec<f32> = places.windows(2).map(|two| two[1].top() - two[0].bottom()).collect();
    let wide: Vec<usize> = (0..gaps.len()).filter(|&at| gaps[at] > 8.0).collect();
    assert_eq!(wide, [5, 8], "{gaps:?}");
    assert!(names.iter().all(|name| !pressable(&harness, name)));
    // One says what it makes, and what it wants picked.
    in_path(&harness, "Union").hover();
    harness.run_steps(40);
    harness.get_by_label("All of them as one shape, sewn as the one in front.");
    harness.get_by_label("Select two shapes or more: fills, satins or appliqués.");
    keep(&mut harness, "path-panel-nothing-picked");
    let away = app(&mut harness).on_screen(pt(40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);

    // Two shapes, one over the other: all but taking one apart.
    let back = shape(&mut harness, "rectangle");
    transform(&mut harness, true);
    enter_in_transform(&mut harness, "X", "-12");
    transform(&mut harness, false);
    let front = shape(&mut harness, "circle");
    both(&mut harness);
    assert_eq!(picked(&mut harness).len(), 2);
    for name in names {
        let apart = name == "Break Apart" || name == "Split Path";
        assert_eq!(pressable(&harness, name), !apart, "{name}");
    }
    harness.get_by_label("2 layers");
    keep(&mut harness, "path-panel");

    // Each pressed makes what the engine makes of the two, which is
    // what's picked then; and it's one change to go back over.
    type Way = fn(&mut Design, &[ObjectId]) -> Option<Vec<ObjectId>>;
    let ways: [(&str, Way); 9] = [
        ("Union", |design, ids| design.pathfinder(ids, Pathfinder::Unite)),
        ("Difference", |design, ids| {
            design.pathfinder(ids, Pathfinder::MinusFront)
        }),
        ("Intersection", |design, ids| {
            design.pathfinder(ids, Pathfinder::Intersect)
        }),
        ("Exclusion", |design, ids| design.pathfinder(ids, Pathfinder::Exclude)),
        ("Division", |design, ids| design.cut_by_front(ids)),
        ("Cut Path", |design, ids| design.cut_outlines(ids)),
        ("Combine", |design, ids| design.combine(ids).map(|one| vec![one])),
        ("Fracture", |design, ids| design.pathfinder(ids, Pathfinder::Divide)),
        ("Flatten", |design, ids| design.pathfinder(ids, Pathfinder::Trim)),
    ];
    let mut counts = Vec::new();
    for (name, way) in ways {
        let mut expected = app(&mut harness).document().design.clone();
        let mut made = way(&mut expected, &[back, front]).expect(name);
        in_path(&harness, name).click();
        harness.run_steps(3);
        let now = objects(&mut harness);
        let outlines = |objects: &[Object]| -> Vec<_> {
            objects
                .iter()
                .map(|object| (object.id, object.path.subpaths.clone()))
                .collect()
        };
        assert_eq!(outlines(&now), outlines(&expected.objects), "{name}");
        let mut chosen = picked(&mut harness);
        chosen.sort();
        made.sort();
        assert_eq!(chosen, made, "{name}");
        // Each has a name of its own.
        let mut called: Vec<&str> = now.iter().map(|object| object.name.as_str()).collect();
        assert!(called.iter().all(|name| !name.is_empty()), "{name}: {called:?}");
        called.sort_unstable();
        called.dedup();
        assert_eq!(called.len(), now.len(), "{name}");
        counts.push(now.len());
        if name == "Division" {
            keep(&mut harness, "path-divided");
        }
        undo(&mut harness);
        assert_eq!(
            objects(&mut harness).iter().map(|object| object.id).collect::<Vec<_>>(),
            [back, front],
            "{name}"
        );
        both(&mut harness);
        assert_eq!(picked(&mut harness).len(), 2, "{name}");
    }
    // (One of the two; the back one in two by the front one; the
    // three parts they cut each other into; the two, flattened.)
    assert_eq!(counts[..5], [1, 1, 1, 1, 2], "{counts:?}");
    assert_eq!(counts[6..], [1, 3, 2], "{counts:?}");

    // Made one, they're one object drawn with two lines, which can be
    // taken apart again: each line an object.
    in_path(&harness, "Combine").click();
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [front]);
    assert_eq!(objects(&mut harness)[0].path.subpaths.len(), 2);
    assert!(pressable(&harness, "Break Apart") && !pressable(&harness, "Combine"));
    harness.get_by_label("1 layer");
    keep(&mut harness, "path-combined");
    in_path(&harness, "Break Apart").click();
    harness.run_steps(3);
    assert_eq!((objects(&mut harness).len(), picked(&mut harness).len()), (2, 2));
    assert!(!pressable(&harness, "Break Apart"));
    undo(&mut harness);
    undo(&mut harness);
    assert_eq!(objects(&mut harness).len(), 2);

    // Apart, there's nothing where they overlap: nothing's changed,
    // and the panel's foot says so.
    click_at(&mut harness, -45.0, -45.0);
    click_at(&mut harness, 12.0, 0.0);
    assert_eq!(picked(&mut harness), [front]);
    transform(&mut harness, true);
    enter_in_transform(&mut harness, "X", "38");
    transform(&mut harness, false);
    both(&mut harness);
    assert_eq!(picked(&mut harness).len(), 2);
    let before = objects(&mut harness);
    in_path(&harness, "Intersection").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), before);
    assert_eq!(picked(&mut harness).len(), 2);
    harness.get_by_label("Nothing changed: nothing to make that way.");
    keep(&mut harness, "path-panel-unchanged");
}

#[test]
fn a_reference_image_picked_is_placed_and_resized_whole_from_the_transform_panel() {
    let folder = std::env::temp_dir().join(format!("broidy-screens-transform-reference-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sketch = folder.join("sketch.bmp");
    std::fs::write(&sketch, bmp(60, 30, [220, 30, 30])).unwrap();

    let mut harness = at_transform(Tool::Select);
    let said = broidy_desktop::words::words();
    let mm = |mm: f64| said.setting(mm, 1, Unit::Millimeters);
    let undo = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(UNDO, egui::Key::Z);
        harness.run_steps(3);
    };
    app(&mut harness).add_reference_image(&sketch);
    harness.run_steps(3);
    let id = laid(&mut harness)[0].id;
    let round = |harness: &mut Harness<'_, App>| laid(harness)[0].bounds();
    let sized =
        |round: Rect, wide: f64, tall: f64| (round.width() - wide).abs() < 0.05 && (round.height() - tall).abs() < 0.05;
    click_at(&mut harness, 36.0, 0.0);
    assert_eq!(pictures_picked(&mut harness), [id]);

    // Where it lies and how large, as of an object; and the two sides
    // are linked, which can't be undone for a picture: it says why.
    assert_eq!(
        ["X", "Y", "Width", "Height"].map(|name| transform_says(&harness, name)),
        [mm(0.0), mm(0.0), mm(90.0), mm(45.0)]
    );
    harness.get_by_label(&format!("1 layer · {}", said.size(90.0, 45.0, Unit::Millimeters)));
    let link = in_transform(&harness, "Keep proportions");
    assert!(ringed(&link) && link.accesskit_node().is_disabled());
    link.hover();
    harness.run_steps(40);
    harness.get_by_label("Proportions locked: a reference image is always resized whole");
    keep(&mut harness, "transform-reference");
    in_transform(&harness, "Keep proportions").click();
    harness.run_steps(3);
    assert!(ringed(&in_transform(&harness, "Keep proportions")));

    // A height typed: as much narrower, about its middle. One change.
    enter_in_transform(&mut harness, "Height", "30");
    assert!(sized(round(&mut harness), 60.0, 30.0), "{:?}", round(&mut harness));
    assert!(round(&mut harness).center().length() < 1e-6);
    assert_eq!(transform_says(&harness, "Width"), mm(60.0));
    undo(&mut harness);
    assert!(sized(round(&mut harness), 90.0, 45.0));
    // Its left side typed: there, the same size.
    in_transform(&harness, "Reference point: left").click();
    harness.run_steps(3);
    assert_eq!(transform_says(&harness, "X"), mm(-45.0));
    enter_in_transform(&mut harness, "X", "-30");
    assert!((round(&mut harness).min.x + 30.0).abs() < 1e-6 && sized(round(&mut harness), 90.0, 45.0));
    // Turned by an angle typed, and sized to the hoop, in its middle.
    enter_in_transform(&mut harness, "Angle", "90");
    assert!(sized(round(&mut harness), 45.0, 90.0), "{:?}", round(&mut harness));
    in_transform(&harness, "Fit to hoop").click();
    harness.run_steps(3);
    assert!(sized(round(&mut harness), 48.0, 96.0), "{:?}", round(&mut harness));
    assert!(round(&mut harness).center().length() < 1e-6);
    assert_eq!(pictures_picked(&mut harness), [id]);
    undo(&mut harness);
    assert!(sized(round(&mut harness), 45.0, 90.0));
    // (A picture is nothing to make shapes of.)
    assert!(harness.query_by_label("Shape Modes").is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_players_keys_play_and_pause_it_and_go_a_stitch_back_and_on() {
    let mut harness = at_work(Tool::Run);
    for down in [-30.0, -18.0, -6.0, 6.0, 18.0, 30.0] {
        stroke(&mut harness, &wave(down));
    }
    harness.run_steps(2);
    let total = app(&mut harness).document().stats.stitches;
    view_button(&harness, "Player").click();
    harness.run_steps(3);
    assert!(app(&mut harness).player().unwrap().on);

    // Space pauses: nothing more is sewn as time goes by.
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    let at = played(&mut harness);
    assert!(!app(&mut harness).player().unwrap().on);
    assert!(at > 0 && at < total, "{at} of {total}");
    harness.run_steps(3);
    assert_eq!(played(&mut harness), at);
    harness.get_by_label("Play");

    // The arrow to the right goes a stitch on, and the one to the left
    // a stitch back, each as many times as it's pressed; and waits.
    harness.key_press(egui::Key::ArrowRight);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(played(&mut harness), at + 2);
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(played(&mut harness), at + 1);
    assert!(!app(&mut harness).player().unwrap().on);
    // (No further back than the first stitch.)
    app(&mut harness).player().unwrap();
    for _ in 0..3 {
        harness.key_press(egui::Key::ArrowLeft);
    }
    harness.run_steps(2);
    assert_eq!(played(&mut harness), at - 2);

    // Space again, and it sews on from there.
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    assert!(app(&mut harness).player().unwrap().on);
    harness.run_steps(2);
    assert!(played(&mut harness) > at - 2);
    harness.get_by_label("Pause");

    // Sewing, an arrow stops it where it goes.
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(1);
    assert!(!app(&mut harness).player().unwrap().on);

    // Plus sews faster and minus slower, a step of the slider each (a
    // quarter of a doubling), as many as they're pressed; `=`, the key
    // plus is on, does as plus does. Neither starts the sewing, nor
    // moves it.
    let speed = |harness: &mut Harness<'_, App>| app(harness).player().unwrap().speed;
    let (was, at) = (speed(&mut harness), played(&mut harness));
    harness.key_press(egui::Key::Plus);
    harness.key_press(egui::Key::Equals);
    harness.run_steps(2);
    assert!((speed(&mut harness) / was - 2f64.sqrt()).abs() < 1e-9);
    harness.key_press(egui::Key::Minus);
    harness.run_steps(2);
    assert!((speed(&mut harness) / was - 2f64.powf(0.25)).abs() < 1e-9);
    harness.key_press(egui::Key::Minus);
    harness.run_steps(2);
    assert!((speed(&mut harness) / was - 1.0).abs() < 1e-9);
    assert_eq!(played(&mut harness), at);
    assert!(!app(&mut harness).player().unwrap().on);
    // With ⌘ held they're the zoom's still, and the speed stays.
    let zoom = app(&mut harness).zoom_percent();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Plus);
    harness.run_steps(2);
    assert!(app(&mut harness).zoom_percent() > zoom);
    assert!((speed(&mut harness) / was - 1.0).abs() < 1e-9);
    // Sewing, they change how fast and it sews on.
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    harness.key_press(egui::Key::Plus);
    harness.run_steps(2);
    assert!(app(&mut harness).player().unwrap().on && speed(&mut harness) > was);
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    // And Space held doesn't take the cloth along with the pointer,
    // as it does while the player's shut.
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    harness.key_down(egui::Key::Space);
    harness.run_steps(1);
    pull(&mut harness, middle, middle + egui::vec2(60.0, 0.0));
    harness.key_up(egui::Key::Space);
    harness.run_steps(1);
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);
}

#[test]
fn a_plus_after_the_tabs_opens_a_new_design() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    // It's after the last tab, in a line with it.
    let (last, plus) = (tab(&harness, "Untitled"), harness.get_by_label("New design").rect());
    assert!(
        plus.left() >= last.right() && plus.left() < last.right() + 12.0,
        "{plus:?} {last:?}"
    );
    assert!((plus.center().y - last.center().y).abs() < 1.0);
    harness.get_by_label("New design").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Untitled 2"]);
    assert_eq!(app(&mut harness).current_tab(), 1);
    let (last, plus) = (tab(&harness, "Untitled 2"), harness.get_by_label("New design").rect());
    assert!(
        plus.left() >= last.right() && plus.left() < last.right() + 12.0,
        "{plus:?} {last:?}"
    );
    keep(&mut harness, "tabs-plus");
}

/// Presses on a tab, drags it to where another is and past its middle,
/// a little at a time, and lets go there.
fn drag_tab(harness: &mut Harness<'_, App>, name: &str, to: &str, picture: Option<&str>) {
    let (from, to) = (tab(harness, name).center(), tab(harness, to).center());
    let to = to + egui::vec2(10.0f32.copysign(to.x - from.x), 0.0);
    press(harness, from);
    for part in 1..=12 {
        harness.hover_at(from + (to - from) * (part as f32 / 12.0));
        harness.run_steps(1);
        if let (9, Some(picture)) = (part, picture) {
            keep(harness, picture);
        }
    }
    harness.drop_at(to);
    harness.run_steps(3);
}

#[test]
fn a_tab_dragged_along_is_put_among_the_rest_where_its_dragged_to() {
    let folder = folder("tabs-dragged");
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &folder.join("Rose.pes"));
    open_now(&mut harness, &folder.join("Violet.jef"));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Rose", "Violet"]);
    assert_eq!(app(&mut harness).current_tab(), 2);

    // The first, dragged to where the last is, is the last: and it's
    // the one showing, as a tab pressed is.
    drag_tab(&mut harness, "Untitled", "Violet", Some("tabs-dragging"));
    assert_eq!(app(&mut harness).tab_names(), ["Rose", "Violet", "Untitled"]);
    assert_eq!(app(&mut harness).document().title(), "Untitled");
    let across: Vec<f32> = (["Rose", "Violet", "Untitled"].iter())
        .map(|name| tab(&harness, name).left())
        .collect();
    assert!(across[0] < across[1] && across[1] < across[2], "{across:?}");
    keep(&mut harness, "tabs-dragged");

    // The middle one, dragged to the first's place, is the first.
    drag_tab(&mut harness, "Violet", "Rose", None);
    assert_eq!(app(&mut harness).tab_names(), ["Violet", "Rose", "Untitled"]);
    assert_eq!(app(&mut harness).document().title(), "Violet");
    // Each is still the design it was.
    harness.get_by_label("Rose").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).current_tab(), 1);
    assert_eq!(app(&mut harness).document().title(), "Rose");

    // Pressed and let go where it is, or pulled a little, a tab is
    // shown and stays where it is.
    let at = tab(&harness, "Untitled").center();
    pull(&mut harness, at, at + egui::vec2(20.0, 0.0));
    assert_eq!(app(&mut harness).tab_names(), ["Violet", "Rose", "Untitled"]);
    assert_eq!(app(&mut harness).document().title(), "Untitled");
    // Its cross still closes it.
    harness.get_by_label("Close Untitled").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Violet", "Rose"]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A row of the menu that's open in the window's own menu bar.
fn in_menu<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_label(name))
        .filter(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .min_by(|one, other| one.rect().left().total_cmp(&other.rect().left()))
        .unwrap_or_else(|| panic!("{name} in the menu"))
}

#[test]
fn the_view_menu_zooms_the_cloth_and_shows_and_closes_each_panel() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let fitted = app(&mut harness).zoom_percent();
    let choose = |harness: &mut Harness<'_, App>, name: &str| {
        harness.get_by_label("View").click();
        harness.run_steps(2);
        in_menu(harness, name).click();
        harness.run_steps(3);
    };

    // After File, in the bar of menus.
    let (file, view) = (harness.get_by_label("File").rect(), harness.get_by_label("View").rect());
    assert!(view.left() >= file.right() && (view.center().y - file.center().y).abs() < 1.0);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    // What it has, down it: the zoom's four, then the rulers between
    // two lines, with their check, then the panels, each with its
    // check, in the order they stand in.
    let rows = [
        "Zoom In",
        "Zoom Out",
        "Zoom to Fit",
        "Actual Size",
        "Rulers",
        "Layers",
        "Sequence",
        "Stitch",
        "Lettering",
        "Transform",
        "Path",
        "Document",
    ];
    let down: Vec<f32> = rows.iter().map(|name| in_menu(&harness, name).rect().top()).collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(down[4] - down[3] > down[1] - down[0] + 4.0, "a line between: {down:?}");
    assert!(down[5] - down[4] > down[1] - down[0] + 4.0, "a line between: {down:?}");
    assert!(ringed(&in_menu(&harness, "Rulers")));
    // (Four of them are closed until they're asked for.)
    for panel in ["Layers", "Sequence", "Stitch"] {
        assert!(ringed(&in_menu(&harness, panel)), "{panel}");
    }
    for panel in ["Lettering", "Transform", "Path", "Document"] {
        assert!(!ringed(&in_menu(&harness, panel)), "{panel}");
    }
    assert_eq!(in_menu(&harness, "Zoom In").accesskit_node().toggled(), None);
    keep(&mut harness, "view-menu");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // The zoom: a stop nearer, the real size, a stop further off, and
    // the hoop whole in the view again.
    choose(&mut harness, "Zoom In");
    let nearer = app(&mut harness).zoom_percent();
    assert!(nearer > fitted, "{nearer} from {fitted}");
    choose(&mut harness, "Actual Size");
    assert_eq!(app(&mut harness).zoom_percent(), 100);
    choose(&mut harness, "Zoom Out");
    assert!(app(&mut harness).zoom_percent() < 100);
    choose(&mut harness, "Zoom to Fit");
    assert_eq!(app(&mut harness).zoom_percent(), fitted);
    // (And its key: the real size.)
    harness.key_press_modifiers(UNDO, egui::Key::Num1);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).zoom_percent(), 100);

    // A panel chosen is closed: it's nowhere, the others have its
    // room, and it has no check in the menu.
    let stitch = in_head(&harness, "Stitch", "Panel options").rect();
    choose(&mut harness, "Sequence");
    assert!(!app(&mut harness).panel_shown(Panel::Sequence));
    assert!(app(&mut harness).settings.is_closed("sequence"));
    assert!(harness.query_by_label("Sequence").is_none());
    assert!(in_head(&harness, "Stitch", "Panel options").rect().top() < stitch.top());
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(!ringed(&in_menu(&harness, "Sequence")) && ringed(&in_menu(&harness, "Layers")));
    keep(&mut harness, "view-menu-panel-closed");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // All of them closed, the cloth has the side to itself, and there
    // are none for the bar's button to put away.
    let window = harness.ctx.content_rect();
    choose(&mut harness, "Layers");
    choose(&mut harness, "Stitch");
    assert_eq!(app(&mut harness).panels_shown(), [false; 8]);
    assert!(!can(&harness, "Hide panel"));
    let right = app(&mut harness).on_screen(pt(0.0, 0.0)).x;
    assert!(right > window.center().x - 20.0, "{right}");
    keep(&mut harness, "view-menu-panels-closed");

    // Chosen again, a panel is back where and as it was.
    choose(&mut harness, "Sequence");
    assert!(app(&mut harness).panel_shown(Panel::Sequence));
    let head = in_head(&harness, "Sequence", "Pin").rect();
    assert!(head.right() > window.right() - 16.0, "{head:?}");
    assert!(can(&harness, "Hide panel"));

    // One that's put away with the docked ones, shown, is there to see;
    // and so is one shown from a clean view.
    choose(&mut harness, "Layers");
    harness.get_by_label("Hide panel").click();
    harness.run_steps(2);
    choose(&mut harness, "Layers");
    choose(&mut harness, "Layers");
    assert!(!app(&mut harness).settings.panels_hidden);
    in_head(&harness, "Layers", "Panel options");
    harness.get_by_label("Clean view").click();
    harness.run_steps(2);
    assert!(app(&mut harness).clean);
    choose(&mut harness, "Stitch");
    assert!(!app(&mut harness).clean);
    assert_eq!(
        app(&mut harness).panels_shown(),
        [true, true, true, false, false, false, false, false]
    );
    in_head(&harness, "Stitch", "Panel options");

    // One that's closed until it's asked for is shown as the rest are,
    // under them at the side, and closed again the same way; and it's
    // remembered that it was asked for.
    choose(&mut harness, "Transform");
    assert!(app(&mut harness).panel_shown(Panel::Transform));
    assert!(app(&mut harness).settings.opened.contains("transform"));
    let (over, head) = (
        in_head(&harness, "Stitch", "Panel options").rect(),
        in_head(&harness, "Transform", "Panel options").rect(),
    );
    assert!(head.top() > over.bottom() && (head.right() - over.right()).abs() < 0.5);
    keep(&mut harness, "view-menu-panel-opened");
    choose(&mut harness, "Transform");
    assert!(!app(&mut harness).panel_shown(Panel::Transform));
    assert!(app(&mut harness).settings.opened.is_empty() && app(&mut harness).settings.closed.is_empty());
    assert!(harness.query_by_label("Transform").is_none());
}

#[test]
fn the_edit_menu_groups_whats_picked_and_lets_it_go() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    for down in [-20.0, 0.0] {
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let groups = |harness: &mut Harness<'_, App>| app(harness).document().design.groups.len();
    let open = |harness: &mut Harness<'_, App>| {
        harness.get_by_label("Edit").click();
        harness.run_steps(2);
    };
    let waits = |harness: &Harness<'_, App>, name: &str| in_menu(harness, name).accesskit_node().is_disabled();

    // Between File and View, in the bar of menus.
    let at = |name: &str| harness.get_by_label(name).rect();
    let (file, edit, view) = (at("File"), at("Edit"), at("View"));
    assert!(edit.left() >= file.right() && view.left() >= edit.right());
    assert!((edit.center().y - file.center().y).abs() < 1.0);

    // Its two, one under the other; with one thing picked there's no
    // group to make, nor one to let go.
    click_at(&mut harness, 0.0, -20.0);
    assert_eq!(picked(&mut harness), [ids[0]]);
    open(&mut harness);
    let (group, ungroup) = (in_menu(&harness, "Group").rect(), in_menu(&harness, "Ungroup").rect());
    assert!(ungroup.top() >= group.bottom() - 0.5 && (ungroup.left() - group.left()).abs() < 0.5);
    assert!(waits(&harness, "Group") && waits(&harness, "Ungroup"));
    keep(&mut harness, "edit-menu");
    // (Chosen while it waits, it does nothing.)
    in_menu(&harness, "Group").click();
    harness.run_steps(3);
    assert_eq!(groups(&mut harness), 0);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // Two picked: Group makes one group of them.
    click_at(&mut harness, 0.0, -20.0);
    harness
        .get_by_label(&drawn[1].name)
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), ids);
    open(&mut harness);
    assert!(!waits(&harness, "Group") && waits(&harness, "Ungroup"));
    in_menu(&harness, "Group").click();
    harness.run_steps(3);
    assert_eq!(groups(&mut harness), 1);
    let now = objects(&mut harness);
    assert!(now[0].group.is_some() && now[0].group == now[1].group);
    assert_eq!(picked(&mut harness), ids);

    // And Ungroup lets them go again, still picked.
    open(&mut harness);
    assert!(waits(&harness, "Group") && !waits(&harness, "Ungroup"));
    in_menu(&harness, "Ungroup").click();
    harness.run_steps(3);
    assert_eq!(groups(&mut harness), 0);
    assert!(objects(&mut harness).iter().all(|object| object.group.is_none()));
    assert_eq!(picked(&mut harness), ids);
}

/// What Inkscape puts on the clipboard, in the kind that's its own,
/// for three things copied out of a page in millimetres: a box 30 × 20,
/// a ring 24 across with a 2 mm line, and a thin wave.
const COPIED_IN_INKSCAPE: &[u8] = include_bytes!("copied-in-inkscape.svg");

#[test]
fn paste_adds_a_drawing_copied_in_another_program_to_the_design() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -30.0), (30.0, -30.0)]);
    let line = objects(&mut harness)[0].id;
    let open = |harness: &mut Harness<'_, App>| {
        harness.get_by_label("Edit").click();
        harness.run_steps(2);
    };
    let waits = |harness: &Harness<'_, App>, name: &str| in_menu(harness, name).accesskit_node().is_disabled();
    let said = |harness: &mut Harness<'_, App>| {
        (app(harness).notice()).map(|(title, lines)| (title.to_string(), lines.to_vec()))
    };

    // Paste heads the Edit menu, with its keys, over a line and the
    // two that group; it's there to choose with a design showing.
    open(&mut harness);
    let (paste, group) = (in_menu(&harness, "Paste").rect(), in_menu(&harness, "Group").rect());
    assert!(group.top() > paste.bottom() + 4.0 && (group.left() - paste.left()).abs() < 0.5);
    assert!(!waits(&harness, "Paste"));
    keep(&mut harness, "edit-menu-paste");

    // With no drawing on the clipboard that's said, and nothing changes.
    in_menu(&harness, "Paste").click();
    harness.run_steps(3);
    let (title, lines) = said(&mut harness).expect("it's said");
    assert_eq!(title, "Nothing to paste");
    assert_eq!(
        lines,
        [
            "There's nothing to paste on the clipboard. Copy what's picked in a design, or shapes in a drawing program such as Inkscape, and paste here."
        ]
    );
    key(&mut harness, egui::Key::Enter);
    assert!(said(&mut harness).is_none());
    assert_eq!(objects(&mut harness).len(), 1);

    // What was copied in Inkscape comes in as it was drawn: the box a
    // fill 30 × 20 mm in its red, the ring's fill and its line a satin
    // 2 mm wide, the wave a running stitch; sewn after what was there,
    // the middle of them all at the hoop's, all picked with the arrow
    // in hand, each called what the drawing calls its shape.
    app(&mut harness).clipboard = Clipboard::Handed(Some(COPIED_IN_INKSCAPE.to_vec()));
    open(&mut harness);
    in_menu(&harness, "Paste").click();
    harness.run_steps(3);
    assert!(said(&mut harness).is_none());
    let now = objects(&mut harness);
    assert_eq!(now.len(), 5);
    assert_eq!(now[0].id, line);
    let pasted: Vec<ObjectId> = now[1..].iter().map(|object| object.id).collect();
    assert_eq!(picked(&mut harness), pasted);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    let names: Vec<&str> = now[1..].iter().map(|object| object.name.as_str()).collect();
    assert_eq!(names, ["box", "dot", "dot", "wave"]);
    let bounds = |object: &Object| object.path.tight_bounds();
    let (wide, high) = (bounds(&now[1]).width(), bounds(&now[1]).height());
    assert!(
        (wide - 30.0).abs() < 1e-3 && (high - 20.0).abs() < 1e-3,
        "{wide} × {high}"
    );
    assert_eq!(now[1].thread, Color::rgb(0xc0, 0x39, 0x2b));
    assert!(matches!(now[1].stitch, Stitch::Fill(_)));
    assert!(matches!(&now[3].stitch, Stitch::Satin(satin) if (satin.width - 2.0).abs() < 1e-3));
    assert!(matches!(now[4].stitch, Stitch::Run(_)));
    let all = now[1..]
        .iter()
        .fold(Rect::EMPTY, |all, object| all.union(bounds(object)));
    assert!(all.center().distance(pt(0.0, 0.0)) < 1e-3, "{all:?}");
    keep(&mut harness, "pasted");

    // The key that pastes does the same (it comes as what the
    // clipboard has, a text or a picture): once more, over the first.
    harness.event(egui::Event::Paste("box".into()));
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 9);
    assert_eq!(picked(&mut harness).len(), 4);
    // One change each: gone back over, the second pasting is away
    // whole, then the first.
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 5);
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);

    // While words are typed (onto the cloth, here) the key is theirs:
    // what's pasted is text among them, and no drawing comes in.
    let ctx = harness.ctx.clone();
    assert!(app(&mut harness).can_paste(&ctx));
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(1);
    click_at(&mut harness, 5.0, 20.0);
    harness.run_steps(2);
    assert!(!app(&mut harness).can_paste(&ctx));
    harness.event(egui::Event::Paste("Oi".into()));
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(said(&mut harness).is_none());
    key(&mut harness, egui::Key::Enter);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 2);
    assert_eq!(
        typed[1].lettering.as_ref().map(|lettering| lettering.text.as_str()),
        Some("Oi")
    );
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    assert!(app(&mut harness).can_paste(&ctx));

    // A drawing with something in it that isn't sewn is pasted without
    // that, which is said.
    let with_a_picture = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="40mm" viewBox="0 0 40 40">
        <rect width="10" height="10"/>
        <image width="2" height="1" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII="/>
    </svg>"##;
    app(&mut harness).clipboard = Clipboard::Handed(Some(with_a_picture.to_vec()));
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(3);
    let (title, lines) = said(&mut harness).expect("it's said");
    assert_eq!(title, "Pasted, with something left out");
    assert!(
        lines.len() == 1 && lines[0].starts_with("1 picture left out"),
        "{lines:?}"
    );
    assert_eq!(objects(&mut harness).len(), 2);
    // (An object the drawing gives no name is called as a new one is.)
    assert_eq!(objects(&mut harness)[1].name, "Fill 1");
    key(&mut harness, egui::Key::Enter);

    // One with nothing in it to sew can't be, and that's said.
    let nothing = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#;
    app(&mut harness).clipboard = Clipboard::Handed(Some(nothing.to_vec()));
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(3);
    let (title, lines) = said(&mut harness).expect("it's said");
    assert_eq!(title, "Couldn't paste");
    assert_eq!(lines, ["there's nothing in the drawing to sew"]);
    assert_eq!(objects(&mut harness).len(), 2);
    key(&mut harness, egui::Key::Enter);

    // Not on the start screen: there's no design showing there, and
    // the menu's Paste waits.
    app(&mut harness).clipboard = Clipboard::Handed(Some(COPIED_IN_INKSCAPE.to_vec()));
    app(&mut harness).run(Command::Designs, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).can_paste(&ctx));
    open(&mut harness);
    assert!(waits(&harness, "Paste"));
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    assert!(said(&mut harness).is_none());
}

/// A design of two boxes of fill opened from a file of its own, with
/// the arrow in hand: one up on the left, 20 by 20; one down on the
/// right, 24 by 16. With them, the two and the folder the file's in.
fn two_boxes<'a>(tag: &str) -> (Harness<'a, App>, Vec<ObjectId>, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("broidy-screens-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut design = Design::new("Boxes");
    for (box_, thread) in [
        (
            Rect::new(pt(-40.0, -30.0), pt(-20.0, -10.0)),
            Color::rgb(0x2B, 0x6C, 0xC4),
        ),
        (Rect::new(pt(10.0, 6.0), pt(34.0, 22.0)), Color::rgb(0xC8, 0x10, 0x2E)),
    ] {
        design.add(Object::new(
            Outline::rect(box_),
            Stitch::Fill(FillStitch::default()),
            thread,
        ));
    }
    let file = folder.join("Boxes.svg");
    std::fs::write(&file, io::design_to_svg(&design)).unwrap();
    let mut harness = at_work(Tool::Select);
    open_now(&mut harness, &file);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let ids: Vec<ObjectId> = objects(&mut harness).iter().map(|object| object.id).collect();
    (harness, ids, folder)
}

#[test]
fn whats_dragged_is_lined_up_with_the_other_objects_and_a_line_shows_where() {
    let (mut harness, ids, folder) = two_boxes("lined-up");
    let extent = |harness: &mut Harness<'_, App>, id: ObjectId| app(harness).document().plan.extent_of(&[id]);
    let (still, moved) = (extent(&mut harness, ids[0]), extent(&mut harness, ids[1]));
    // Holds the second box by its middle and carries it so far, mm,
    // from where it is.
    let carry = |harness: &mut Harness<'_, App>, by: (f64, f64)| {
        let at = extent(harness, ids[1]).center();
        let taken = app(harness).on_screen(at);
        press(harness, taken);
        for share in [0.5, 1.0] {
            let to = app(harness).on_screen(pt(at.x + by.0 * share, at.y + by.1 * share));
            harness.hover_at(to);
            harness.run_steps(1);
        }
        to_drop(harness, pt(at.x + by.0, at.y + by.1))
    };
    fn to_drop(harness: &mut Harness<'_, App>, at: Point) -> egui::Pos2 {
        app(harness).on_screen(at)
    }
    let near = |a: f64, b: f64| (a - b).abs() < 0.02;

    // Carried to where its top is all but level with the other's (a
    // third of a mm off), it's level with it: and while it's held, a
    // line along those tops says so, from the one box's far side to
    // the other's.
    let up = still.min.y - moved.min.y + 0.3;
    let held = carry(&mut harness, (3.0, up));
    assert_eq!(picked(&mut harness), [ids[1]]);
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (from, to) = lines[0];
    assert!(near(from.y, still.min.y) && near(to.y, still.min.y), "{lines:?}");
    assert!(near(from.x, still.min.x) && near(to.x, moved.max.x + 3.0), "{lines:?}");
    keep(&mut harness, "dragging-lined-up");
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!(near(now.min.y, still.min.y), "{now:?} {still:?}");
    // (Across, where nothing was near, it went as far as it was
    // carried.)
    assert!((now.min.x - moved.min.x - 3.0).abs() < 0.2, "{now:?}");
    // Let go, the line's gone; and it was one change.
    assert!(app(&mut harness).lined_up().is_empty());
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert!(near(extent(&mut harness, ids[1]).min.y, moved.min.y));

    // Bottom to bottom, and its left to the other's right at once: a
    // line each way.
    let by = (still.max.x - moved.min.x - 0.3, still.max.y - moved.max.y - 0.3);
    let held = carry(&mut harness, by);
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 2, "{lines:?}");
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!(
        near(now.max.y, still.max.y) && near(now.min.x, still.max.x),
        "{now:?} {still:?}"
    );
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // Middle to middle, down the cloth.
    let by = (still.center().x - moved.center().x + 0.3, 0.0);
    let held = carry(&mut harness, by);
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(near(lines[0].0.x, still.center().x) && near(lines[0].1.x, still.center().x));
    harness.drop_at(held);
    harness.run_steps(2);
    assert!(near(extent(&mut harness, ids[1]).center().x, still.center().x));
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // Carried to nowhere near a side or a middle of the other, it's
    // where it was let go, and no line shows.
    let held = carry(&mut harness, (-4.0, -9.0));
    assert!(app(&mut harness).lined_up().is_empty());
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!((now.min.y - moved.min.y + 9.0).abs() < 0.2 && (now.min.x - moved.min.x + 4.0).abs() < 0.2);
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // With Command held it goes where it's carried, lined up or not.
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND));
    let held = carry(&mut harness, (3.0, up));
    assert!(app(&mut harness).lined_up().is_empty());
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!((now.min.y - still.min.y - 0.3).abs() < 0.1, "{now:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn whats_resized_by_the_frame_is_lined_up_with_the_other_objects_and_a_line_shows_where() {
    let (mut harness, ids, folder) = two_boxes("lined-up-resized");
    let extent = |harness: &mut Harness<'_, App>, id: ObjectId| app(harness).document().plan.extent_of(&[id]);
    let (still, resized) = (extent(&mut harness, ids[0]), extent(&mut harness, ids[1]));
    // The second box picked, as a click on it picks it.
    let middle = app(&mut harness).on_screen(resized.center());
    press(&mut harness, middle);
    harness.drop_at(middle);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[1]]);
    // Holds a handle of the frame (so far out of the box round the
    // thread, on the screen) and takes it so far, mm.
    let take = |harness: &mut Harness<'_, App>, of: Point, out: egui::Vec2, by: (f64, f64)| {
        let from = app(harness).on_screen(of) + out;
        let to = app(harness).on_screen(pt(of.x + by.0, of.y + by.1)) + out;
        press(harness, from);
        for share in [0.5, 1.0] {
            harness.hover_at(from + (to - from) * share);
            harness.run_steps(1);
        }
        to
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.02;
    // (What's sewn of a box resized is worked out again, and isn't to
    // the hundredth what the frame was let go at: its rows go as far
    // past its outline at any size, and the frame was that much larger
    // with the rest.)
    let about = |a: f64, b: f64| (a - b).abs() < 0.3;

    // The middle of its top taken up to all but the foot of the other
    // box (a third of a mm short): its top is level with that foot, and
    // while it's held a line along there says so, from the one box's
    // far side to the other's.
    let top = pt(resized.center().x, resized.min.y);
    let held = take(
        &mut harness,
        top,
        egui::vec2(0.0, -8.0),
        (0.0, still.max.y - resized.min.y + 0.3),
    );
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (from, to) = lines[0];
    assert!(near(from.y, still.max.y) && near(to.y, still.max.y), "{lines:?}");
    assert!(near(from.x, still.min.x) && near(to.x, resized.max.x), "{lines:?}");
    keep(&mut harness, "resizing-lined-up");
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!(about(now.min.y, still.max.y), "{now:?} {still:?}");
    // (Its foot stayed, and it's no wider.)
    assert!(
        about(now.max.y, resized.max.y) && about(now.width(), resized.width()),
        "{now:?}"
    );
    // Let go, the line's gone; and it was one change.
    assert!(app(&mut harness).lined_up().is_empty());
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert!(near(extent(&mut harness, ids[1]).min.y, resized.min.y));

    // The middle of its left side taken to all but the other's right.
    let left = pt(resized.min.x, resized.center().y);
    let held = take(
        &mut harness,
        left,
        egui::vec2(-8.0, 0.0),
        (still.max.x - resized.min.x + 0.3, 0.0),
    );
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        near(lines[0].0.x, still.max.x) && near(lines[0].1.x, still.max.x),
        "{lines:?}"
    );
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!(
        about(now.min.x, still.max.x) && about(now.max.x, resized.max.x),
        "{now:?}"
    );
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // Its top left corner taken up and out, whole, until its top is all
    // but level with the other's foot: level with it, its foot and its
    // right side where they were, and as wide as that makes it.
    let taller = resized.max.y - still.max.y - 0.3;
    let times = taller / resized.height();
    let corner = resized.min;
    let held = take(
        &mut harness,
        corner,
        egui::vec2(-8.0, -8.0),
        (-(times - 1.0) * resized.width(), -(times - 1.0) * resized.height()),
    );
    let lines = app(&mut harness).lined_up();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        near(lines[0].0.y, still.max.y) && near(lines[0].1.y, still.max.y),
        "{lines:?}"
    );
    harness.drop_at(held);
    harness.run_steps(2);
    let now = extent(&mut harness, ids[1]);
    assert!(about(now.min.y, still.max.y), "{now:?} {still:?}");
    assert!(
        about(now.max.y, resized.max.y) && about(now.max.x, resized.max.x),
        "{now:?}"
    );
    let whole = (resized.max.y - still.max.y) / resized.height();
    // (Its two sides each that little off.)
    assert!((now.width() - resized.width() * whole).abs() < 0.5, "{now:?}");
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // Taken to nowhere near a side or a middle of the other, it's as
    // large as it was let go, and no line shows.
    let held = take(&mut harness, top, egui::vec2(0.0, -8.0), (0.0, -4.0));
    assert!(app(&mut harness).lined_up().is_empty());
    harness.drop_at(held);
    harness.run_steps(2);
    assert!(about(extent(&mut harness, ids[1]).min.y, resized.min.y - 4.0));
    harness.get_by_label("Undo").click();
    harness.run_steps(2);

    // With Command held it's as large as it's made, lined up or not.
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND));
    let held = take(
        &mut harness,
        top,
        egui::vec2(0.0, -8.0),
        (0.0, still.max.y - resized.min.y + 0.3),
    );
    assert!(app(&mut harness).lined_up().is_empty());
    harness.drop_at(held);
    harness.run_steps(2);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run_steps(1);

    // The knob that turns it lines nothing up.
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    let knob = app(&mut harness).on_screen(top) + egui::vec2(0.0, -32.0);
    press(&mut harness, knob);
    harness.hover_at(knob + egui::vec2(40.0, 10.0));
    harness.run_steps(1);
    assert!(app(&mut harness).lined_up().is_empty());
    harness.drop_at(knob + egui::vec2(40.0, 10.0));
    harness.run_steps(2);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn whats_picked_is_copied_cut_and_pasted_within_the_app() {
    let (mut harness, drawn) = three_lines();
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let ctx = harness.ctx.clone();
    let bounds = |object: &Object| object.path.tight_bounds();
    let said = |harness: &mut Harness<'_, App>| app(harness).notice().map(|(title, _)| title.to_string());
    let copied = |harness: &mut Harness<'_, App>| match &app(harness).clipboard {
        Clipboard::Handed(copied) => copied.clone(),
        _ => panic!("the tests' own clipboard"),
    };

    // With nothing picked there's nothing to copy or to cut, and the
    // commands do nothing; with nothing copied, Paste says so.
    assert!(!app(&mut harness).can_copy(&ctx));
    app(&mut harness).run(Command::Copy, &ctx);
    app(&mut harness).run(Command::Cut, &ctx);
    harness.run_steps(2);
    assert_eq!(copied(&mut harness), None);
    assert_eq!(objects(&mut harness), drawn);

    // What's picked is copied: the design is as it was, and what's on
    // the clipboard is a drawing, the design's own, that any program
    // that draws can take.
    click_at(&mut harness, 0.0, -20.0);
    assert_eq!(picked(&mut harness), [ids[0]]);
    assert!(app(&mut harness).can_copy(&ctx));
    app(&mut harness).run(Command::Copy, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn);
    let drawing = copied(&mut harness).expect("a drawing on the clipboard");
    assert!(io::is_svg(&drawing) && io::is_design_svg(&drawing));

    // Pasted, it's a copy of what was copied: the same line sewn the
    // same way in the same thread under the same name, 5 mm right and
    // down of it so that both show, sewn last, and picked with the
    // arrow in hand. Nothing's said.
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    assert_eq!(said(&mut harness), None);
    let now = objects(&mut harness);
    assert_eq!(now.len(), 4);
    assert_eq!(now[..3], drawn[..]);
    let copy = now[3].clone();
    assert!(!ids.contains(&copy.id));
    assert_eq!(
        (&copy.stitch, copy.thread, &copy.name),
        (&drawn[0].stitch, drawn[0].thread, &drawn[0].name)
    );
    let (was, is) = (bounds(&drawn[0]), bounds(&copy));
    // (To a thousandth of a mm: a drawing's numbers are written so.)
    assert!(
        (is.min.x - was.min.x - 5.0).abs() < 2e-3 && (is.min.y - was.min.y - 5.0).abs() < 2e-3,
        "{was:?} {is:?}"
    );
    assert!((is.width() - was.width()).abs() < 2e-3);
    assert_eq!(picked(&mut harness), [copy.id]);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Select);
    // Again, another: 5 mm further, so that it isn't over the last.
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    let now = objects(&mut harness);
    assert_eq!(now.len(), 5);
    assert!((bounds(&now[4]).min.x - was.min.x - 10.0).abs() < 2e-3);
    assert_eq!(picked(&mut harness), [now[4].id]);
    // Each paste is one change to go back over.
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    harness.get_by_label("Undo").click();
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn);

    // Cut takes what's picked out of the design, one change, and has
    // it on the clipboard; pasted, it's back where it was.
    click_at(&mut harness, 0.0, 20.0);
    assert_eq!(picked(&mut harness), [ids[2]]);
    app(&mut harness).run(Command::Cut, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn[..2]);
    assert!(picked(&mut harness).is_empty());
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    let now = objects(&mut harness);
    assert_eq!(now.len(), 3);
    let (back, cut) = (bounds(&now[2]), bounds(&drawn[2]));
    assert!((back.min - cut.min).length() < 2e-3 && (back.max - cut.max).length() < 2e-3);
    assert_eq!(picked(&mut harness), [now[2].id]);
    // And once more it's a copy, 5 mm from that.
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    let now = objects(&mut harness);
    assert!((bounds(&now[3]).min.x - bounds(&drawn[2]).min.x - 5.0).abs() < 2e-3);

    // A group copied is pasted as a group of its own: the copies are
    // together, and not in the group they were copied from.
    click_at(&mut harness, 0.0, -20.0);
    harness
        .get_by_label(&drawn[1].name)
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    app(&mut harness).run(Command::Group, &ctx);
    harness.run_steps(2);
    let group = objects(&mut harness)[0].group.expect("a group");
    app(&mut harness).run(Command::Copy, &ctx);
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    let now = objects(&mut harness);
    assert_eq!(now.len(), 6);
    let pasted = [&now[4], &now[5]];
    let other = pasted[0].group.expect("a group of the copies' own");
    assert!(other != group && pasted[1].group == Some(other));
    assert_eq!(app(&mut harness).document().design.groups.len(), 2);
    assert_eq!(picked(&mut harness), [now[4].id, now[5].id]);

    // Into another design: copied in one, pasted in a new one, it's
    // there where it was in the first.
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    assert!(objects(&mut harness).is_empty());
    app(&mut harness).run(Command::Paste, &ctx);
    harness.run_steps(2);
    let there = objects(&mut harness);
    assert_eq!(there.len(), 2);
    assert!((bounds(&there[0]).min - bounds(&now[0]).min).length() < 2e-3);
    assert!(there[0].group.is_some() && there[0].group == there[1].group);
}

#[test]
fn the_keys_that_copy_cut_and_paste_are_the_designs_and_the_edit_menu_has_them() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    for under in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.collapses(under.name(), true);
    }
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -30.0), (30.0, -30.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let line = objects(&mut harness)[0].clone();
    let copied = |harness: &mut Harness<'_, App>| match &app(harness).clipboard {
        Clipboard::Handed(copied) => copied.clone(),
        _ => panic!("the tests' own clipboard"),
    };
    let open = |harness: &mut Harness<'_, App>| {
        harness.get_by_label("Edit").click();
        harness.run_steps(2);
    };
    let waits = |harness: &Harness<'_, App>, name: &str| in_menu(harness, name).accesskit_node().is_disabled();

    // Cut, Copy and Paste head the Edit menu, in that order, each with
    // its keys: the first two wait while nothing's picked.
    click_at(&mut harness, 0.0, 30.0);
    assert!(picked(&mut harness).is_empty());
    open(&mut harness);
    let rows: Vec<egui::Rect> = (["Cut", "Copy", "Paste", "Group"].iter())
        .map(|name| in_menu(&harness, name).rect())
        .collect();
    assert!(
        rows.windows(2).all(|pair| pair[0].bottom() <= pair[1].top()),
        "{rows:?}"
    );
    assert!(waits(&harness, "Cut") && waits(&harness, "Copy") && !waits(&harness, "Paste"));
    key(&mut harness, egui::Key::Escape);
    // (And their keys do nothing then.)
    harness.event(egui::Event::Copy);
    harness.event(egui::Event::Cut);
    harness.run_steps(2);
    assert_eq!((copied(&mut harness), objects(&mut harness).len()), (None, 1));

    // With the line picked, the key that copies has it on the
    // clipboard, and the key that pastes adds a copy beside it.
    click_at(&mut harness, 0.0, -30.0);
    assert_eq!(picked(&mut harness), [line.id]);
    harness.event(egui::Event::Copy);
    harness.run_steps(2);
    let drawing = copied(&mut harness).expect("the line, as a drawing");
    assert!(io::is_design_svg(&drawing));
    harness.event(egui::Event::Paste(String::from_utf8(drawing).unwrap()));
    harness.run_steps(2);
    let now = objects(&mut harness);
    assert_eq!(now.len(), 2);
    assert!((now[1].path.tight_bounds().min.y - line.path.tight_bounds().min.y - 5.0).abs() < 2e-3);
    assert_eq!(picked(&mut harness), [now[1].id]);
    // The key that cuts takes what's picked out; the menu's Paste puts
    // it back.
    harness.event(egui::Event::Cut);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), std::slice::from_ref(&line));
    open(&mut harness);
    in_menu(&harness, "Paste").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    // And the menu's own Copy and Cut do as the keys do.
    open(&mut harness);
    assert!(!waits(&harness, "Cut") && !waits(&harness, "Copy"));
    in_menu(&harness, "Cut").click();
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), [line]);
}

#[test]
fn the_systems_edit_menu_does_the_same_by_its_commands() {
    let (mut harness, drawn) = three_lines();
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    // (No Edit in the window: it's along the top of the screen.)
    assert!(harness.query_by_label("Edit").is_none());
    let ctx = harness.ctx.clone();
    let groups = |harness: &mut Harness<'_, App>| app(harness).document().design.groups.len();

    // What the menu offers: nothing with one thing picked, and chosen
    // all the same (by its keys, say) it does nothing.
    click_at(&mut harness, 0.0, -20.0);
    assert_eq!(picked(&mut harness), [ids[0]]);
    assert!(!app(&mut harness).can_group(&ctx) && !app(&mut harness).can_ungroup(&ctx));
    app(&mut harness).run(Command::Group, &ctx);
    harness.run_steps(2);
    assert_eq!(groups(&mut harness), 0);

    harness
        .get_by_label(&drawn[1].name)
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ids[0], ids[1]]);
    assert!(app(&mut harness).can_group(&ctx) && !app(&mut harness).can_ungroup(&ctx));
    app(&mut harness).run(Command::Group, &ctx);
    harness.run_steps(2);
    assert_eq!(groups(&mut harness), 1);
    assert_eq!(app(&mut harness).document().design.groups[0].name, "Group 1");
    assert!(!app(&mut harness).can_group(&ctx) && app(&mut harness).can_ungroup(&ctx));

    // Not on the start screen: there's no design showing there.
    app(&mut harness).run(Command::Designs, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).can_ungroup(&ctx));
    app(&mut harness).run(Command::Ungroup, &ctx);
    harness.run_steps(2);
    assert_eq!(groups(&mut harness), 1);
}

#[test]
fn the_systems_view_menu_does_the_same_by_its_commands() {
    let mut harness = harness(egui::Theme::Light, MenuBar::Systems);
    harness.run_steps(3);
    // (No View in the window: it's along the top of the screen.)
    assert!(harness.query_by_label("View").is_none());
    let ctx = harness.ctx.clone();
    let fitted = app(&mut harness).zoom_percent();
    app(&mut harness).run(Command::ActualSize, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).zoom_percent(), 100);
    app(&mut harness).run(Command::ZoomIn, &ctx);
    harness.run_steps(2);
    assert!(app(&mut harness).zoom_percent() > 100);
    app(&mut harness).run(Command::ZoomOut, &ctx);
    app(&mut harness).run(Command::ZoomOut, &ctx);
    harness.run_steps(2);
    assert!(app(&mut harness).zoom_percent() < 100);
    app(&mut harness).run(Command::ZoomToFit, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).zoom_percent(), fitted);

    app(&mut harness).run(Command::Panel(Panel::Layers), &ctx);
    harness.run_steps(2);
    assert_eq!(
        app(&mut harness).panels_shown(),
        [false, true, true, false, false, false, false, false]
    );
    assert!(harness.query_by_label("Layers").is_none());
    app(&mut harness).run(Command::Panel(Panel::Layers), &ctx);
    app(&mut harness).run(Command::Panel(Panel::Document), &ctx);
    harness.run_steps(2);
    assert_eq!(
        app(&mut harness).panels_shown(),
        [true, true, true, false, false, false, true, false]
    );
    harness.get_by_label("Document");
    app(&mut harness).run(Command::Panel(Panel::Document), &ctx);
    harness.get_by_label("Layers");
    // An issue's layer, chosen in the list, shows the layers again
    // where they were closed: see the list's own test for the rest.
    // And what's closed is remembered.
    app(&mut harness).run(Command::Panel(Panel::Stitch), &ctx);
    let settings = app(&mut harness).settings.clone();
    assert!(settings.closed.contains("stitch") && settings.closed.len() == 1);
    // (The zoom's commands are the cloth's: the gallery has none.)
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(2);
    app(&mut harness).run(Command::ActualSize, &ctx);
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).zoom_percent(), fitted);
}

// The Lettering panel.
use broidy_desktop::lettering;
use broidy_engine::model::{Align, Baseline, Lettering};

/// A harness in the work area with the Type tool in hand, which shows
/// the Lettering panel: alone down the side, the other panels closed.
fn at_lettering<'a>() -> Harness<'a, App> {
    let mut harness = at_work(Tool::Select);
    for other in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    assert!(app(&mut harness).panel_shown(Panel::Lettering));
    harness
}

/// What's called so in the Lettering panel, under its head and between
/// its sides, from the top down. (The tools are called Satin, Fill and
/// Run too, and the thread's button in their bar is Thread color.)
fn in_lettering<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let title = (harness.query_all_by_label("Lettering"))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the head of Lettering")
        .rect();
    let mut found: Vec<_> = (harness.query_all_by_label(name))
        .filter(|node| {
            let at = node.rect();
            at.top() > title.bottom() && at.left() > title.left() - 60.0 && at.left() < title.left() + panels::WIDE
        })
        .collect();
    found.sort_by(|one, other| one.rect().top().total_cmp(&other.rect().top()));
    found
}

/// Presses what's called so in the Lettering panel: the lowest of them,
/// scrolled to if it's out of sight.
fn tap_lettering(harness: &mut Harness<'_, App>, name: &str) {
    let lowest = |harness: &Harness<'_, App>| {
        let found = in_lettering(harness, name);
        found.last().unwrap_or_else(|| panic!("{name} in Lettering")).rect()
    };
    if let Some(node) = in_lettering(harness, name).last() {
        node.scroll_to_me();
    }
    harness.run_steps(6);
    let at = lowest(harness).center();
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
    harness.drop_at(at);
    harness.run_steps(3);
}

/// The panel's field of words.
fn words_field<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Text"))
        .expect("the field of words")
}

/// Where the fonts to pick from are searched, while they're open.
fn font_search<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().placeholder() == Some("Search fonts"))
        .expect("the search of the fonts")
}

/// Types words in the panel's field in place of the ones there, a
/// stretch at a time, and leaves the keys in it.
fn word(harness: &mut Harness<'_, App>, stretches: &[&str]) {
    words_field(harness).click();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    for stretch in stretches {
        match *stretch {
            "\n" => harness.key_press(egui::Key::Enter),
            typed => harness.event(egui::Event::Text(typed.into())),
        }
        harness.run_steps(2);
    }
}

/// Takes the keys from the panel's field: a press on the panel's head.
fn leave_words(harness: &mut Harness<'_, App>) {
    let head = (harness.query_all_by_label("Lettering"))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the head of Lettering")
        .rect();
    let at = head.center();
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
    harness.drop_at(at);
    harness.run_steps(3);
}

/// The lettering of the object sewn at a place in the order.
fn set_of(harness: &mut Harness<'_, App>, at: usize) -> Lettering {
    objects(harness)[at].lettering.clone().expect("lettering")
}

fn undo(harness: &mut Harness<'_, App>) {
    harness.key_press_modifiers(UNDO, egui::Key::Z);
    harness.run_steps(3);
}

#[test]
fn an_arcs_radius_goes_on_until_the_words_are_as_good_as_straight_again() {
    let mut harness = at_lettering();
    word(&mut harness, &["Bordado feito"]);
    leave_words(&mut harness);
    tap_lettering(&mut harness, "Add to Design");
    let level = objects(&mut harness)[0].path.tight_bounds();
    assert!(level.width() > 30.0, "{level:?}");
    let radius = |harness: &mut Harness<'_, App>| match set_of(harness, 0).baseline {
        Baseline::Arc { radius } => radius,
        _ => 0.0,
    };
    let key = |harness: &mut Harness<'_, App>, key: egui::Key| {
        harness.key_press(key);
        harness.run_steps(3);
    };

    // Over an arc, 20 mm round; at the rail's far end it's 5 m round,
    // and the words as good as on a straight line: no taller than they
    // were by a thread's width.
    for (way, sign) in [("Arc Over", 1.0), ("Arc Under", -1.0)] {
        tap_lettering(&mut harness, way);
        slide(&mut harness, "Radius", 0.0);
        assert_eq!(radius(&mut harness), sign * 8.0, "{way}");
        let bent = objects(&mut harness)[0].path.tight_bounds();
        assert!(bent.height() > level.height() + 5.0, "{way}: {bent:?}");
        slide(&mut harness, "Radius", 1.0);
        assert_eq!(radius(&mut harness), sign * 5000.0, "{way}");
        assert_eq!(set_to(&harness, "Radius"), "5000 mm");
        let straight = objects(&mut harness)[0].path.tight_bounds();
        assert!(
            (straight.height() - level.height()).abs() < 0.4 && (straight.width() - level.width()).abs() < 0.4,
            "{way}: {straight:?} against {level:?}"
        );
    }
    keep(&mut harness, "lettering-arc-straight");

    // Along the rail the curve grows gentler evenly: each stretch of it
    // as many times the radius. Halfway, 200 mm; a quarter, 40.
    tap_lettering(&mut harness, "Arc Over");
    slide(&mut harness, "Radius", 0.5);
    let half = radius(&mut harness);
    assert!((180.0..=220.0).contains(&half), "{half}");
    slide(&mut harness, "Radius", 0.25);
    let quarter = radius(&mut harness);
    assert!((36.0..=44.0).contains(&quarter), "{quarter}");

    // With the keys on it, the arrows go a step at a time: half a mm
    // under 100, 5 from there to a metre, 50 beyond; and no further
    // than the ends.
    slide(&mut harness, "Radius", 0.0);
    slider(&harness, "Radius").focus();
    harness.run_steps(2);
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(radius(&mut harness), 8.0);
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(radius(&mut harness), 8.5);
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(radius(&mut harness), 9.0);
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(radius(&mut harness), 8.5);
    slide(&mut harness, "Radius", 1.0);
    slider(&harness, "Radius").focus();
    harness.run_steps(2);
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(radius(&mut harness), 5000.0);
    key(&mut harness, egui::Key::ArrowLeft);
    assert_eq!(radius(&mut harness), 4950.0);
}

#[test]
fn the_type_tool_shows_the_lettering_panel_which_sets_the_next_words() {
    // Closed until it's asked for; the Type tool taken in hand shows
    // it, beside whatever else is shown.
    let mut harness = at_work(Tool::Select);
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    assert_eq!(
        app(&mut harness).panels_shown(),
        [true, true, true, true, false, false, false, false]
    );
    keep(&mut harness, "lettering-with-the-rest");
    // Closed from the View menu, it stays closed with the tool still in
    // hand; and the tool taken again shows it again.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Panel(Panel::Lettering), &ctx);
    harness.run_steps(3);
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    assert!(app(&mut harness).panel_shown(Panel::Lettering));

    // With nothing picked it has the next words in hand: "Text", in the
    // usual font, bold, their capitals 8 mm tall, centred, in satin.
    let mut harness = at_lettering();
    let usual = lettering::usual_font().expect("a font");
    assert_eq!(words_field(&harness).accesskit_node().value().as_deref(), Some("Text"));
    harness.get_by_label(&format!("Font: {usual}"));
    harness.get_by_label(&format!("{usual} · 8 mm"));
    assert!(ringed(&in_lettering(&harness, "Bold")[0]) && !ringed(&in_lettering(&harness, "Italic")[0]));
    assert!(ringed(&in_lettering(&harness, "Align Center")[0]) && !ringed(&in_lettering(&harness, "Align Left")[0]));
    assert!(ringed(&in_lettering(&harness, "Straight")[0]) && ringed(&in_lettering(&harness, "Satin")[0]));
    assert_eq!(
        (
            set_to(&harness, "Height"),
            set_to(&harness, "Tracking"),
            set_to(&harness, "Kern")
        ),
        ("8 mm".to_string(), "0.4 mm".to_string(), "0 mm".to_string())
    );
    harness.get_by_label("T e");
    // (One line: no leading. Not stretched: no width. Not picked: no path.)
    for none in ["Leading", "Width", "Reset", "Put on a Path", "Radius"] {
        assert!(harness.query_by_label_contains(none).is_none(), "{none}");
    }
    harness.get_by_label("Add to Design");
    harness.get_by_label("Or click the cloth where the text goes.");
    keep(&mut harness, "lettering-next");

    // Set otherwise, they aren't a change to go back over: there's no
    // lettering yet.
    tap_lettering(&mut harness, "Italic");
    tap_lettering(&mut harness, "Bold");
    tap_lettering(&mut harness, "Align Right");
    slide(&mut harness, "Height", 0.25);
    slide(&mut harness, "Tracking", 0.5);
    tap_lettering(&mut harness, "Arc Over");
    assert_eq!(set_to(&harness, "Radius"), "20 mm");
    slide(&mut harness, "Radius", 0.5);
    tap_lettering(&mut harness, "Fill");
    word(&mut harness, &["Bom dia", "\n", "mundo"]);
    leave_words(&mut harness);
    assert_eq!(set_to(&harness, "Leading"), "1.50 ×");
    slide(&mut harness, "Leading", 0.5);
    assert!(!can(&harness, "Undo") && objects(&mut harness).is_empty());
    keep(&mut harness, "lettering-next-set");

    // Add to Design puts them in the middle of the hoop, picked: one
    // change. They're what the panel has in hand then, and the way to
    // add them is gone.
    tap_lettering(&mut harness, "Add to Design");
    let added = objects(&mut harness);
    assert_eq!(added.len(), 1);
    assert_eq!(picked(&mut harness), [added[0].id]);
    let set = set_of(&mut harness, 0);
    assert_eq!(set.text, "Bom dia\nmundo");
    assert_eq!(added[0].name, "Bom dia");
    assert_eq!((set.bold, set.italic, set.align), (false, true, Align::End));
    assert_eq!(set.font, usual);
    let tall = lettering::height(&set);
    assert!((10.0..=14.0).contains(&tall) && (tall * 2.0).fract() == 0.0, "{tall}");
    assert!((1.5..=2.5).contains(&set.letter_spacing), "{}", set.letter_spacing);
    assert!(matches!(set.baseline, Baseline::Arc { radius } if (180.0..=220.0).contains(&radius)));
    let apart = lettering::leading(&set);
    assert!((2.5..=3.0).contains(&apart), "{apart}");
    assert!(matches!(added[0].stitch, Stitch::Fill(_)));
    assert!(added[0].path.tight_bounds().center().distance(pt(0.0, 0.0)) < 1e-6);
    assert!(harness.query_by_label("Add to Design").is_none());
    harness.get_by_label("Put on a Path");
    keep(&mut harness, "lettering-added");
    undo(&mut harness);
    assert!(objects(&mut harness).is_empty() && !can(&harness, "Undo"));
    // No words, nothing to add.
    word(&mut harness, &[" "]);
    leave_words(&mut harness);
    assert!(harness.get_by_label("Add to Design").accesskit_node().is_disabled());
}

#[test]
fn the_lettering_panel_sets_the_lettering_picked() {
    let mut harness = at_lettering();
    tap_lettering(&mut harness, "Add to Design");
    let id = picked(&mut harness)[0];
    let was = objects(&mut harness)[0].clone();
    assert_eq!(was.name, "Text");

    // Its words: sewn again at each key, and called by them; all that's
    // typed while the keys stay in the field is one change.
    word(&mut harness, &["Bom", " dia"]);
    assert_eq!(set_of(&mut harness, 0).text, "Bom dia");
    assert_eq!(objects(&mut harness)[0].name, "Bom dia");
    assert!(objects(&mut harness)[0].path != was.path);
    // (None typed: it stays as it was until there are some.)
    word(&mut harness, &[" "]);
    assert_eq!(set_of(&mut harness, 0).text, "Text");
    word(&mut harness, &["Oi", "\n", "Ana"]);
    leave_words(&mut harness);
    assert_eq!(set_of(&mut harness, 0).text, "Oi\nAna");
    assert_eq!(objects(&mut harness)[0].name, "Oi");
    assert_eq!(picked(&mut harness), [id]);
    undo(&mut harness);
    assert_eq!(objects(&mut harness)[0], was);
    harness.key_press_modifiers(UNDO | egui::Modifiers::SHIFT, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(set_of(&mut harness, 0).text, "Oi\nAna");

    // Bold and italic; where the lines line up: a change each.
    tap_lettering(&mut harness, "Bold");
    tap_lettering(&mut harness, "Italic");
    tap_lettering(&mut harness, "Align Left");
    let set = set_of(&mut harness, 0);
    assert_eq!((set.bold, set.italic, set.align), (false, true, Align::Start));
    undo(&mut harness);
    assert_eq!(set_of(&mut harness, 0).align, Align::Middle);

    // The height of its capitals, the room between its letters and
    // between its lines: however far a slider's dragged, one change.
    slide(&mut harness, "Height", 0.5);
    let tall = lettering::height(&set_of(&mut harness, 0));
    assert!((20.0..=23.0).contains(&tall), "{tall}");
    assert_eq!(set_to(&harness, "Height"), format!("{tall} mm"));
    harness.get_by_label(&format!("{} · {tall} mm", set.font));
    let round = objects(&mut harness)[0].path.tight_bounds();
    // (Larger from where its first line stands: its lines stay centred.)
    assert!(round.height() > 2.0 * tall && round.center().x.abs() < 3.0, "{round:?}");
    undo(&mut harness);
    assert_eq!(lettering::height(&set_of(&mut harness, 0)), 8.0);
    slide(&mut harness, "Tracking", 0.0);
    assert_eq!(set_of(&mut harness, 0).letter_spacing, -1.0);
    slide(&mut harness, "Leading", 1.0);
    assert_eq!(lettering::leading(&set_of(&mut harness, 0)), 5.0);
    assert_eq!(set_to(&harness, "Leading"), "5.00 ×");

    // The room between one pair of letters: the pair is gone through
    // with the arrows, what can't be seen shown by a sign.
    harness.get_by_label("O i");
    tap_lettering(&mut harness, "Next pair");
    harness.get_by_label("i ⏎");
    tap_lettering(&mut harness, "Previous pair");
    tap_lettering(&mut harness, "Previous pair");
    harness.get_by_label("n a");
    slide(&mut harness, "Kern", 0.75);
    let kerned = set_of(&mut harness, 0).kerning;
    assert_eq!(kerned.len(), 1);
    assert!(kerned[0].at == 5 && (1.3..=1.7).contains(&kerned[0].by), "{kerned:?}");
    tap_lettering(&mut harness, "Previous pair");
    assert_eq!(set_to(&harness, "Kern"), "0 mm");
    tap_lettering(&mut harness, "Next pair");
    keep(&mut harness, "lettering-picked");
    undo(&mut harness);
    assert!(set_of(&mut harness, 0).kerning.is_empty());

    // What its letters stand on: an arc over, with its radius, or
    // under; and a straight line again.
    tap_lettering(&mut harness, "Arc Over");
    assert_eq!(set_of(&mut harness, 0).baseline, Baseline::Arc { radius: 20.0 });
    slide(&mut harness, "Radius", 1.0);
    assert_eq!(set_of(&mut harness, 0).baseline, Baseline::Arc { radius: 5000.0 });
    tap_lettering(&mut harness, "Arc Under");
    assert_eq!(set_of(&mut harness, 0).baseline, Baseline::Arc { radius: -5000.0 });
    assert_eq!(set_to(&harness, "Radius"), "5000 mm");
    keep(&mut harness, "lettering-arc");
    tap_lettering(&mut harness, "Straight");
    assert_eq!(set_of(&mut harness, 0).baseline, Baseline::Level);
    assert!(harness.query_by_label_contains("Radius").is_none());

    // The stitch its letters are sewn in.
    assert!(matches!(sewn(&mut harness, id), Stitch::Satin(_)));
    tap_lettering(&mut harness, "Fill");
    assert!(matches!(sewn(&mut harness, id), Stitch::Fill(_)));
    tap_lettering(&mut harness, "Run");
    assert!(matches!(sewn(&mut harness, id), Stitch::Run(run) if !run.joined));
    undo(&mut harness);
    assert!(matches!(sewn(&mut harness, id), Stitch::Fill(_)));
    tap_lettering(&mut harness, "Satin");
    assert_eq!(objects(&mut harness)[0].name, "Oi");

    // Its thread: the dot opens the threads there are, and the one
    // chosen is what it's sewn in, and what's drawn next.
    tap_lettering(&mut harness, "Thread color");
    assert!(in_use(&harness, "Navy"));
    keep(&mut harness, "lettering-threads");
    harness.get_by_label("Red").click();
    harness.run_steps(3);
    let red = Color::rgb(0xC8, 0x10, 0x2E);
    assert_eq!(objects(&mut harness)[0].thread, red);
    assert_eq!(app(&mut harness).tools.thread(), red);
    assert!(harness.query_by_label("Brown").is_none());

    // The next words are set as it is now, but for what they say.
    let next = app(&mut harness)
        .panels
        .lettering
        .next()
        .cloned()
        .expect("the next words");
    assert_eq!(next.set.text, "Text");
    assert_eq!((next.set.bold, next.set.italic), (false, true));
    assert_eq!(lettering::leading(&next.set), 5.0);
    assert!(next.set.kerning.is_empty());
}

#[test]
fn the_fonts_are_picked_from_a_list_thats_searched_and_the_stitch_follows_the_font() {
    let mut harness = at_lettering();
    tap_lettering(&mut harness, "Add to Design");
    let id = picked(&mut harness)[0];
    let usual = lettering::usual_font().expect("a font");
    assert!(matches!(sewn(&mut harness, id), Stitch::Satin(_)));

    // The font's box opens the fonts there are, the one in use checked:
    // the computer's and Broidy's own, in the order of their names.
    tap_lettering(&mut harness, &format!("Font: {usual}"));
    assert!(ringed(&in_lettering(&harness, usual)[0]));
    for kinds in ["All", "Run", "Satin"] {
        assert!(!in_lettering(&harness, kinds).is_empty(), "{kinds}");
    }
    assert!(ringed(&in_lettering(&harness, "All")[0]));
    keep(&mut harness, "lettering-fonts");
    // Searched by some of a name, whatever its letters' case: the ones
    // made for embroidery say so.
    font_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("hershey".into()));
    harness.run_steps(3);
    assert!(harness.query_by_label(usual).is_none());
    let found = (
        in_lettering(&harness, "Hershey Sans")[0].rect(),
        in_lettering(&harness, "Hershey Script")[0].rect(),
    );
    assert!(found.1.top() >= found.0.bottom() - 0.5);
    assert_eq!(harness.query_all_by_label("Made for embroidery").count(), 2);
    keep(&mut harness, "lettering-fonts-searched");
    // One chosen is the font, and the list has gone. Changed to one
    // drawn in single lines, a satin is a running stitch along them,
    // its capitals as tall as they were: one change.
    in_lettering(&harness, "Hershey Sans")[0].click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Hershey Script").is_none());
    let set = set_of(&mut harness, 0);
    assert_eq!((set.font.as_str(), lettering::height(&set)), ("Hershey Sans", 8.0));
    assert!(matches!(sewn(&mut harness, id), Stitch::Run(run) if run.joined));
    harness.get_by_label("Font: Hershey Sans");
    harness.get_by_label("Hershey Sans · 8 mm");
    assert!(ringed(in_lettering(&harness, "Run").last().unwrap()));
    // Along its lines, a satin is as thin as one is sewn; and what would
    // fill them is the running stitch.
    tap_lettering(&mut harness, "Satin");
    assert!(matches!(sewn(&mut harness, id), Stitch::Satin(satin) if satin.width == 1.0));
    keep(&mut harness, "lettering-line-font");
    tap_lettering(&mut harness, "Fill");
    assert!(matches!(sewn(&mut harness, id), Stitch::Run(run) if run.joined));

    // Only the fonts of a kind: the ones made for embroidery are Run's.
    tap_lettering(&mut harness, "Font: Hershey Sans");
    in_lettering(&harness, "Run")[0].click();
    harness.run_steps(3);
    assert!(ringed(&in_lettering(&harness, "Hershey Sans")[0]));
    for (family, listed) in [("EMS Allure", true), ("Relief SingleLine", true), ("Graduate", false)] {
        assert_eq!(!in_lettering(&harness, family).is_empty(), listed, "{family}");
    }
    in_lettering(&harness, "Satin")[0].click();
    harness.run_steps(3);
    assert!(in_lettering(&harness, "Hershey Sans").is_empty() && in_lettering(&harness, "EMS Tech").is_empty());
    font_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("GRAD".into()));
    harness.run_steps(3);
    keep(&mut harness, "lettering-fonts-satin");
    // Back in a font of outlines, the running stitch is a satin again.
    in_lettering(&harness, "Graduate")[0].click();
    harness.run_steps(3);
    assert_eq!(set_of(&mut harness, 0).font, "Graduate");
    assert!(matches!(sewn(&mut harness, id), Stitch::Satin(_)));
    undo(&mut harness);
    assert_eq!(set_of(&mut harness, 0).font, "Hershey Sans");
    assert!(matches!(sewn(&mut harness, id), Stitch::Run(run) if run.joined));
    // A press away from the list puts it away, and nothing's chosen.
    tap_lettering(&mut harness, "Font: Hershey Sans");
    assert!(!in_lettering(&harness, "All").is_empty());
    click_at(&mut harness, -40.0, -40.0);
    harness.run_steps(2);
    assert!(harness.query_by_label("All").is_none());
    assert_eq!(set_of(&mut harness, 0).font, "Hershey Sans");

    // The next words are in the font last chosen, sewn as it was sewn
    // then. (Going back over a change isn't choosing.)
    let next = app(&mut harness)
        .panels
        .lettering
        .next()
        .cloned()
        .expect("the next words");
    assert_eq!(
        (next.set.font.as_str(), next.kind),
        ("Graduate", lettering::Kind::Satin)
    );
}

#[test]
fn the_list_of_fonts_shows_each_fonts_name_in_the_font_itself() {
    let mut harness = at_lettering();
    let usual = lettering::usual_font().expect("a font");
    // The names in their own fonts are set off to one side, the ones in
    // sight first: waited for, they're what their rows show.
    let own = |harness: &mut Harness<'_, App>, wanted: &[&str]| {
        for _ in 0..400 {
            harness.run_steps(1);
            let own = app(harness).fonts_in_their_own();
            if wanted.iter().all(|family| own.iter().any(|shown| shown == family)) {
                return own;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("{wanted:?} in their own fonts: {:?}", app(harness).fonts_in_their_own());
    };
    // With the list shut, none is.
    assert!(app(&mut harness).fonts_in_their_own().is_empty());
    tap_lettering(&mut harness, &format!("Font: {usual}"));
    // The font in use, in the middle of the list, among them; and still
    // found by its name, checked.
    own(&mut harness, &[usual]);
    assert!(ringed(&in_lettering(&harness, usual)[0]));
    keep(&mut harness, "lettering-fonts-in-their-own");
    // Searched, the ones found the same: of Broidy's own, the ones
    // drawn in single lines and the ones with outlines.
    font_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("hershey".into()));
    harness.run_steps(3);
    let shown = own(&mut harness, &["Hershey Sans", "Hershey Script"]);
    assert_eq!(shown, ["Hershey Sans", "Hershey Script"]);
    assert_eq!(harness.query_all_by_label("Made for embroidery").count(), 2);
    keep(&mut harness, "lettering-fonts-in-their-own-lines");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("sacramento".into()));
    harness.run_steps(3);
    let shown = own(&mut harness, &["Sacramento"]);
    assert_eq!(shown, ["Sacramento"]);
    keep(&mut harness, "lettering-fonts-in-their-own-searched");
    // One picked, the list has gone, and with it what it showed.
    in_lettering(&harness, "Sacramento")[0].click();
    harness.run_steps(3);
    assert!(app(&mut harness).fonts_in_their_own().is_empty());
    harness.get_by_label("Font: Sacramento");
}

#[test]
fn the_fonts_window_tries_words_out_in_a_font_and_applies_what_was_set_when_its_told_to() {
    let mut harness = at_lettering();
    let usual = lettering::usual_font().expect("a font");
    assert!(app(&mut harness).fonts_browsed().is_none());
    // In the window, what's on top of what's behind it: the last of
    // what's called so.
    fn last<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> egui_kittest::Node<'a> {
        (harness.query_all_by_label(name).last()).unwrap_or_else(|| panic!("{name} in the fonts' window"))
    }
    let font = |harness: &mut Harness<'_, App>, family: &str| {
        font_search(harness).click();
        harness.run_steps(2);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.run_steps(1);
        harness.event(egui::Event::Text(family.to_lowercase()));
        harness.run_steps(3);
        last(harness, family).click();
        harness.run_steps(3);
    };
    let browsed = |harness: &mut Harness<'_, App>| app(harness).fonts_browsed().expect("the fonts' window");

    // Beside the font's box, a button opens the fonts' window: on the
    // lettering in hand, here the next words, as they're set.
    tap_lettering(&mut harness, "Browse Fonts");
    let set = browsed(&mut harness);
    assert_eq!((set.text.as_str(), set.font.as_str()), ("Text", usual));
    assert_eq!(lettering::height(&set), 8.0);
    assert_eq!(
        harness.query_all_by_label("Browse Fonts").count(),
        2,
        "the button and the window's title"
    );
    // Its picture has the words as large as they'd be on the cloth, the
    // hoop's width (100 mm) across it all but a little room either
    // side: capitals 8 mm tall are that many times as many points.
    let (scale, round) = app(&mut harness).fonts_previewed().expect("the words pictured");
    assert!((scale - 5.28).abs() < 0.01, "{scale}");
    assert!((round.height() - 8.0).abs() < 0.6, "{round:?}");
    keep(&mut harness, "fonts-window");
    // A font pressed in its list is the one tried, its capitals as tall.
    font(&mut harness, "Oswald");
    let set = browsed(&mut harness);
    assert_eq!((set.font.as_str(), lettering::height(&set)), ("Oswald", 8.0));
    // Nothing is set until it's told to: the next words are as they were.
    let next = |harness: &mut Harness<'_, App>| app(harness).panels.lettering.next().expect("the next words").clone();
    assert_eq!(next(&mut harness).set.font, usual);
    last(&harness, "Apply").click();
    harness.run_steps(3);
    assert!(app(&mut harness).fonts_browsed().is_none());
    assert_eq!(next(&mut harness).set.font, "Oswald");
    assert!(objects(&mut harness).is_empty());
    harness.get_by_label("Font: Oswald");

    // With lettering picked, it's that lettering's: words typed, a font
    // chosen, slanted, its capitals made taller.
    tap_lettering(&mut harness, "Add to Design");
    let id = picked(&mut harness)[0];
    let was = set_of(&mut harness, 0);
    assert_eq!(was.font, "Oswald");
    tap_lettering(&mut harness, "Browse Fonts");
    font(&mut harness, "Sacramento");
    let field = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .rfind(|node| node.accesskit_node().label().as_deref() == Some("Text"))
        .expect("the window's field of words");
    field.click();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("Broidy".into()));
    harness.run_steps(2);
    last(&harness, "Italic").click();
    harness.run_steps(2);
    let (_, before) = app(&mut harness).fonts_previewed().expect("the words pictured");
    let rail = (harness.query_all_by_role(egui::accesskit::Role::Slider))
        .rfind(|node| {
            let label = node.accesskit_node().label();
            label.is_some_and(|label| label.starts_with("Height"))
        })
        .expect("the window's slider of the capitals' height")
        .rect();
    let at = egui::pos2(rail.left() + rail.width() * 0.5, rail.center().y);
    press(&mut harness, at);
    harness.hover_at(at + egui::vec2(3.0, 0.0));
    harness.run_steps(1);
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drop_at(at);
    harness.run_steps(3);
    let set = browsed(&mut harness);
    assert_eq!(
        (set.text.as_str(), set.font.as_str(), set.italic),
        ("Broidy", "Sacramento", true)
    );
    let tall = lettering::height(&set);
    assert!((tall - 21.5).abs() < 1.0, "{tall}");
    // The picture follows: the words taller on it.
    let (_, after) = app(&mut harness).fonts_previewed().expect("the words pictured");
    assert!(after.height() > 2.0 * before.height(), "{before:?} {after:?}");
    keep(&mut harness, "fonts-window-set");
    // (The design behind it as it was.)
    assert_eq!(set_of(&mut harness, 0), was);
    last(&harness, "Apply").click();
    harness.run_steps(3);
    assert!(app(&mut harness).fonts_browsed().is_none());
    let now = set_of(&mut harness, 0);
    assert_eq!(
        (now.text.as_str(), now.font.as_str(), now.italic),
        ("Broidy", "Sacramento", true)
    );
    assert!((lettering::height(&now) - tall).abs() < 1e-6);
    assert_eq!(picked(&mut harness), [id]);
    harness.get_by_label("Font: Sacramento");
    // All of it one change.
    undo(&mut harness);
    assert_eq!(set_of(&mut harness, 0), was);

    // Cancel, or Escape, and nothing is set.
    for leave in ["Cancel", "Escape"] {
        tap_lettering(&mut harness, "Browse Fonts");
        font(&mut harness, "Satisfy");
        assert_eq!(browsed(&mut harness).font, "Satisfy");
        match leave {
            "Cancel" => last(&harness, "Cancel").click(),
            _ => harness.key_press(egui::Key::Escape),
        }
        harness.run_steps(3);
        assert!(app(&mut harness).fonts_browsed().is_none(), "{leave}");
        assert_eq!(set_of(&mut harness, 0), was, "{leave}");
    }
}

#[test]
fn the_fonts_window_goes_through_its_list_with_the_up_and_down_arrows() {
    let mut harness = at_lettering();
    let usual = lettering::usual_font().expect("a font");
    let fonts: Vec<&str> = lettering::fonts().iter().map(|font| font.family.as_str()).collect();
    let place = fonts
        .iter()
        .position(|family| *family == usual)
        .expect("the usual font listed");
    let tried = |harness: &mut Harness<'_, App>| app(harness).fonts_browsed().expect("the fonts' window").font;
    let key = |harness: &mut Harness<'_, App>, key: egui::Key| {
        harness.key_press(key);
        harness.run_steps(2);
    };
    // The one tried, in sight in the list and checked there.
    let checked = |harness: &Harness<'_, App>, family: &str| {
        let row = (harness.query_all_by_label(family).last()).unwrap_or_else(|| panic!("{family} in sight"));
        ringed(&row)
    };
    tap_lettering(&mut harness, "Browse Fonts");
    assert_eq!(tried(&mut harness), usual);

    // Down is the font under the one tried, and Up the one over it: the
    // picture and the check follow, and nothing's set by it.
    let (under, over) = (fonts[(place + 1).min(fonts.len() - 1)], fonts[place.saturating_sub(1)]);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(tried(&mut harness), under);
    assert!(checked(&harness, under));
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(tried(&mut harness), usual);
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(tried(&mut harness), over);
    assert!(checked(&harness, over));
    // Its capitals as tall, whatever the font.
    let set = app(&mut harness).fonts_browsed().unwrap();
    assert!((lettering::height(&set) - 8.0).abs() < 1e-6);
    // Further than the list shows at once, it's scrolled for the one
    // tried to stay in sight.
    // (Not to one the search below finds: which font is 30 down depends on
    // the fonts the system has, and from one that's found the arrows go
    // on from it, not from the first.)
    let found = |family: &str| family.to_lowercase().contains("hershey");
    let far = (place + 30).min(fonts.len() - 1);
    let far = (far..fonts.len())
        .chain((place + 1..far).rev())
        .find(|at| !found(fonts[*at]))
        .expect("a font further down that the search doesn't find");
    for _ in place.saturating_sub(1)..far {
        key(&mut harness, egui::Key::ArrowDown);
    }
    assert_eq!(tried(&mut harness), fonts[far]);
    assert!(checked(&harness, fonts[far]));
    keep(&mut harness, "fonts-window-arrows");

    // Searched, with the keys in the search: among what's found, from
    // its first (the one tried isn't among them) to its last and no
    // further, and back.
    font_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("hershey".into()));
    harness.run_steps(3);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(tried(&mut harness), "Hershey Sans");
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(tried(&mut harness), "Hershey Script");
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(tried(&mut harness), "Hershey Script");
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(tried(&mut harness), "Hershey Sans");
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(tried(&mut harness), "Hershey Sans");
    // (The search still has what was typed.)
    let searched = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .any(|field| field.accesskit_node().value().as_deref() == Some("hershey"));
    assert!(searched);

    // With the keys in the field of words, the arrows are the words':
    // from line to line of them, and the font stays.
    let field = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .rfind(|node| node.accesskit_node().label().as_deref() == Some("Text"))
        .expect("the window's field of words");
    field.click();
    harness.run_steps(2);
    key(&mut harness, egui::Key::ArrowDown);
    key(&mut harness, egui::Key::ArrowUp);
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(tried(&mut harness), "Hershey Sans");

    // Nothing of it was set: cancelled, the next words are in the font
    // they were.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(app(&mut harness).fonts_browsed().is_none());
    assert_eq!(app(&mut harness).panels.lettering.next().unwrap().set.font, usual);
}

#[test]
fn the_font_tried_in_the_fonts_window_is_lit_and_the_light_follows_the_arrows() {
    let mut harness = at_lettering();
    let usual = lettering::usual_font().expect("a font");
    let fonts: Vec<&str> = lettering::fonts().iter().map(|font| font.family.as_str()).collect();
    let place = fonts
        .iter()
        .position(|family| *family == usual)
        .expect("the usual font listed");
    assert!(place + 3 < fonts.len());
    let key = |harness: &mut Harness<'_, App>, key: egui::Key| {
        harness.key_press(key);
        harness.run_steps(2);
    };
    // A font's row in the window's list, and the color of a place in it
    // clear of its name and of its check.
    let row = |harness: &Harness<'_, App>, family: &str| {
        let row = (harness.query_all_by_label(family).last()).unwrap_or_else(|| panic!("{family} in sight"));
        row.rect()
    };
    let ground = |harness: &mut Harness<'_, App>, family: &str| {
        let row = row(harness, family);
        pixel(harness, egui::pos2(row.right() - 60.0, row.center().y))
    };
    // (The accent's wash: bluer than the window's own ground, which is
    // a gray.)
    let lit = |color: [u8; 4]| i32::from(color[2]) > i32::from(color[0]) + 8;
    tap_lettering(&mut harness, "Browse Fonts");
    harness.run_steps(2);
    let (first, second, third) = (fonts[place + 1], fonts[place + 2], fonts[place + 3]);

    // The font tried has the wash behind its row, and no other has.
    let plain = ground(&mut harness, second);
    assert!(lit(ground(&mut harness, usual)), "{:?}", ground(&mut harness, usual));
    assert!(!lit(plain), "{plain:?}");
    // It goes with the arrows, as the check does.
    key(&mut harness, egui::Key::ArrowDown);
    assert!(lit(ground(&mut harness, first)));
    assert_eq!(ground(&mut harness, usual), plain);
    keep(&mut harness, "fonts-window-lit");

    // The pointer over a row has it darker, as anything to press is:
    // but once an arrow has gone on, no row is so for the pointer's
    // sake until the pointer moves again, for one light to be seen and
    // not two.
    let over = row(&harness, third).center();
    harness.hover_at(over);
    harness.run_steps(2);
    let hovered = ground(&mut harness, third);
    assert!(hovered != plain && !lit(hovered), "{hovered:?} {plain:?}");
    key(&mut harness, egui::Key::ArrowDown);
    assert!(lit(ground(&mut harness, second)));
    assert_eq!(ground(&mut harness, third), plain);
    assert_eq!(ground(&mut harness, first), plain);
    harness.hover_at(over + egui::vec2(3.0, 1.0));
    harness.run_steps(2);
    assert_eq!(ground(&mut harness, third), hovered);
    // A row pressed is the one tried, and lit.
    harness.get_by_label(third).click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).fonts_browsed().unwrap().font, third);
    harness.hover_at(over + egui::vec2(300.0, -200.0));
    harness.run_steps(2);
    assert!(lit(ground(&mut harness, third)));
    assert_eq!(ground(&mut harness, second), plain);
    // And from there the arrows go on, the row that was pressed as
    // plain as the rest once they've left it.
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(app(&mut harness).fonts_browsed().unwrap().font, second);
    assert!(lit(ground(&mut harness, second)));
    assert_eq!(ground(&mut harness, third), plain);
}

#[test]
fn a_design_with_lettering_in_a_font_the_computer_hasnt_says_so_when_its_opened() {
    // A design whose words were set where there was a font this
    // computer hasn't: it keeps their outline, and the font's name.
    let folder = programs("font-missing");
    let fonts = broidy_desktop::document::fonts();
    let mut words = broidy_engine::text::object(Lettering::new("CAMP", "Graduate", 12.0), fonts, Color::rgb(0, 0, 120))
        .expect("words set");
    let outline = words.path.clone();
    words.lettering.as_mut().unwrap().font = "Nowhere Sans".into();
    let mut design = Design::new("Badge");
    let id = design.add(words);
    let file = folder.join("Badge.svg");
    std::fs::write(&file, io::design_to_svg(&design)).unwrap();

    let mut harness = at_lettering();
    open_now(&mut harness, &file);
    harness.run_steps(3);
    // It's opened, sewn as it was kept, and what's missing is said.
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Badge"]);
    let (kept, was) = (objects(&mut harness)[0].path.tight_bounds(), outline.tight_bounds());
    assert!(
        kept.min.distance(was.min) < 0.01 && kept.max.distance(was.max) < 0.01,
        "{kept:?} {was:?}"
    );
    assert!(app(&mut harness).document().stats.stitches > 100);
    let line = "“Nowhere Sans” isn't on this computer. The lettering set in it sews as it was saved; \
                to change it, choose another font for it first.";
    assert_eq!(
        app(&mut harness).notice(),
        Some(("A font is missing", [line.to_string()].as_slice()))
    );
    keep(&mut harness, "font-missing");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).notice(), None);

    // Picked, the Lettering panel says it under the font's box, where
    // words typed and sizes set would otherwise change nothing with
    // nothing said.
    let here = "This font isn't on this computer. Choose another to change the lettering.";
    assert!(in_lettering(&harness, here).is_empty());
    let (area, round) = (objects(&mut harness)[0].area(), outline.tight_bounds());
    let within = (1..40)
        .flat_map(|across| (1..20).map(move |down| (across as f64 / 40.0, down as f64 / 20.0)))
        .map(|(across, down)| {
            pt(
                round.min.x + across * round.width(),
                round.min.y + down * round.height(),
            )
        })
        .find(|at| area.contains(*at) && area.contains(pt(at.x + 0.3, at.y)) && area.contains(pt(at.x - 0.3, at.y)))
        .expect("a place on a letter");
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    click_at(&mut harness, within.x, within.y);
    assert_eq!(picked(&mut harness), [id]);
    if !app(&mut harness).panel_shown(Panel::Lettering) {
        let ctx = harness.ctx.clone();
        app(&mut harness).run(Command::Panel(Panel::Lettering), &ctx);
        harness.run_steps(3);
    }
    let (said, font) = (
        in_lettering(&harness, here)[0].rect(),
        in_lettering(&harness, "Font: Nowhere Sans")[0].rect(),
    );
    assert!(
        said.top() >= font.bottom() && said.top() - font.bottom() < 12.0,
        "{font:?} {said:?}"
    );
    keep(&mut harness, "font-missing-panel");
    // Another font chosen, it's lettering like any other again.
    tap_lettering(&mut harness, "Font: Nowhere Sans");
    font_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("GRAD".into()));
    harness.run_steps(3);
    in_lettering(&harness, "Graduate")[0].click();
    harness.run_steps(3);
    assert_eq!(set_of(&mut harness, 0).font, "Graduate");
    assert!(in_lettering(&harness, here).is_empty());

    // A design whose fonts are all here says nothing.
    let mut design = Design::new("Plain");
    design.add(
        broidy_engine::text::object(Lettering::new("CAMP", "Graduate", 12.0), fonts, Color::rgb(0, 0, 120)).unwrap(),
    );
    let file = folder.join("Plain.svg");
    std::fs::write(&file, io::design_to_svg(&design)).unwrap();
    open_now(&mut harness, &file);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Badge", "Plain"]);
    assert_eq!(app(&mut harness).notice(), None);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn lettering_stretched_by_its_frame_says_how_wide_and_is_reset() {
    let mut harness = at_lettering();
    tap_lettering(&mut harness, "Add to Design");
    assert!(harness.query_by_label_contains("Width").is_none());
    let was = objects(&mut harness)[0].path.tight_bounds();
    // The middle of the frame's right side taken out, with the arrow:
    // wider, and no taller.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    let round = app(&mut harness).document().extent().unwrap();
    let (min, max) = (
        app(&mut harness).on_screen(round.min),
        app(&mut harness).on_screen(round.max),
    );
    let shown = egui::Rect::from_min_max(min, max).expand(6.0);
    let to = app(&mut harness).on_screen(pt(round.max.x + round.width() / 2.0, 0.0));
    pull(&mut harness, shown.right_center(), to + egui::vec2(6.0, 0.0));
    let wide = objects(&mut harness)[0].path.tight_bounds();
    assert!((wide.width() / was.width() - 1.5).abs() < 0.05 && (wide.height() - was.height()).abs() < 1e-6);
    // The panel says how wide its letters are now, and that they're as
    // tall as they were.
    let said = set_to(&harness, "Width");
    let percent: f64 = said.trim_end_matches('%').parse().expect("a share");
    assert!((145.0..=155.0).contains(&percent), "{said}");
    assert_eq!(set_to(&harness, "Height"), "8 mm");
    harness.get_by_label("Reset");
    keep(&mut harness, "lettering-width");
    // Set along its slider: one change, and it's the lettering's own.
    slide(&mut harness, "Width", 0.0);
    let set = set_of(&mut harness, 0);
    assert_eq!(set.stretch, (0.5, 1.0));
    assert_eq!(lettering::height(&set), 8.0);
    let narrow = objects(&mut harness)[0].path.tight_bounds();
    // (Its letters half as wide; the room between them is as it was.)
    assert!((narrow.width() / was.width() - 0.5).abs() < 0.1, "{narrow:?}");
    undo(&mut harness);
    assert!((objects(&mut harness)[0].path.tight_bounds().width() - wide.width()).abs() < 1e-6);
    // Reset: the font's own shape again, and nothing more to say of it.
    tap_lettering(&mut harness, "Reset");
    let set = set_of(&mut harness, 0);
    assert_eq!(set.stretch, (1.0, 1.0));
    let again = objects(&mut harness)[0].path.tight_bounds();
    // (The room between its letters is what the stretch made of it,
    // as Tracking says: the frame stretched that too.)
    assert!((again.width() - was.width()).abs() < 1.0 && (again.height() - was.height()).abs() < 0.01);
    assert!((set.letter_spacing - 0.6).abs() < 0.01 && set_to(&harness, "Tracking") == "0.6 mm");
    assert!(harness.query_by_label_contains("Width").is_none() && harness.query_by_label("Reset").is_none());
    // Made larger by a corner, it's its height that's said.
    let round = app(&mut harness).document().extent().unwrap();
    let (min, max) = (
        app(&mut harness).on_screen(round.min),
        app(&mut harness).on_screen(round.max),
    );
    let shown = egui::Rect::from_min_max(min, max).expand(6.0);
    let to = app(&mut harness).on_screen(pt(round.max.x + round.width(), round.max.y + round.height()));
    pull(&mut harness, shown.right_bottom(), to + egui::vec2(6.0, 6.0));
    let said = set_to(&harness, "Height");
    let tall: f64 = said.trim_end_matches(" mm").parse().expect("a height");
    assert!((15.5..=16.5).contains(&tall), "{said}");
    assert!(harness.query_by_label_contains("Width").is_none());
}

#[test]
fn lettering_is_put_on_a_path_thats_clicked_and_straightened_again() {
    let mut harness = at_lettering();
    let circle = shape(&mut harness, "circle");
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    // (A shape picked isn't lettering: the panel has the next words.)
    tap_lettering(&mut harness, "Add to Design");
    let id = picked(&mut harness)[0];
    assert_eq!(objects(&mut harness).len(), 2);

    // Put on a Path waits for the path, and says so; Escape gives the
    // wait up, and so does the button pressed again.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    tap_lettering(&mut harness, "Put on a Path");
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::Type);
    harness.get_by_label("Click the path it should follow");
    keep(&mut harness, "lettering-path-waiting");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Click the path it should follow").is_none());
    assert_eq!(picked(&mut harness), [id]);
    tap_lettering(&mut harness, "Put on a Path");
    tap_lettering(&mut harness, "Put on a Path");
    assert!(harness.query_by_label("Click the path it should follow").is_none());
    // A click on nothing while it waits is no path, and no place for
    // other words either: it waits no more.
    tap_lettering(&mut harness, "Put on a Path");
    click_at(&mut harness, 40.0, -40.0);
    harness.run_steps(2);
    assert!(harness.query_by_label("Click the path it should follow").is_none());
    harness.event(egui::Event::Text("no".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    assert_eq!(set_of(&mut harness, 1).baseline, Baseline::Level);

    // The shape clicked is the path: the letters stand round it, and
    // it's gone from the design. One change.
    click_at(&mut harness, 40.0, 40.0);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    click_at(&mut harness, 0.0, 0.0);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [id]);
    tap_lettering(&mut harness, "Put on a Path");
    click_at(&mut harness, 0.0, 15.0);
    harness.run_steps(3);
    let all = objects(&mut harness);
    assert_eq!(all.len(), 1);
    assert!(all[0].id == id && all[0].id != circle);
    let set = set_of(&mut harness, 0);
    assert!(
        matches!(&set.baseline, Baseline::Along { line, start, end: None, flip: false } if *start == 0.0 && line.is_closed())
    );
    // (Round a closed path its lines stay as they were lined up.)
    assert_eq!(set.align, Align::Middle);
    let round = all[0].path.tight_bounds();
    assert!(
        round.width() > 15.0 && round.center().distance(pt(0.0, 0.0)) > 15.0,
        "{round:?}"
    );
    assert_eq!(picked(&mut harness), [id]);
    // The panel says it's on a path: the way off it, where on it its
    // room is, and its side.
    for there in ["On a path", "Straighten", "Flip"] {
        harness.get_by_label(there);
    }
    assert_eq!(
        (set_to(&harness, "Start"), set_to(&harness, "End")),
        ("0%".to_string(), "100%".to_string())
    );
    for gone in ["Put on a Path", "Straight", "Arc Over", "Width"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    keep(&mut harness, "lettering-on-a-path");

    // Its room on the path, from its start to its end: the lines are
    // lined up in it.
    let started = |harness: &mut Harness<'_, App>| match set_of(harness, 0).baseline {
        Baseline::Along { start, flip, .. } => (start, flip),
        other => panic!("on a path: {other:?}"),
    };
    slide(&mut harness, "Start", 0.25);
    let (from, _) = started(&mut harness);
    assert!((0.2..=0.3).contains(&from), "{from}");
    slide(&mut harness, "End", 0.75);
    let (middle, _) = started(&mut harness);
    assert!((0.45..=0.55).contains(&middle), "{middle}");
    tap_lettering(&mut harness, "Align Left");
    assert_eq!(started(&mut harness).0, from);
    tap_lettering(&mut harness, "Align Right");
    let (to, _) = started(&mut harness);
    assert!((0.7..=0.8).contains(&to), "{to}");
    assert_eq!(set_to(&harness, "Start"), format!("{:.0}%", from * 100.0));
    // The other side of the path: the letters over on it.
    let before = objects(&mut harness)[0].path.clone();
    tap_lettering(&mut harness, "Flip");
    assert!(started(&mut harness).1);
    assert!(objects(&mut harness)[0].path != before);
    keep(&mut harness, "lettering-path-flipped");
    // Straighten: on a straight line again, where it was. The path
    // isn't drawn again.
    let round = objects(&mut harness)[0].path.tight_bounds();
    tap_lettering(&mut harness, "Straighten");
    assert_eq!(set_of(&mut harness, 0).baseline, Baseline::Level);
    assert!(
        objects(&mut harness)[0]
            .path
            .tight_bounds()
            .center()
            .distance(round.center())
            < 1e-6
    );
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("Put on a Path");
    // Each was a change: gone back over, it's on its path again, and
    // then the shape is back under words on a straight line.
    undo(&mut harness);
    assert!(started(&mut harness).1);
    for _ in 0..6 {
        undo(&mut harness);
    }
    assert_eq!(objects(&mut harness).len(), 2);
    assert_eq!(set_of(&mut harness, 1).baseline, Baseline::Level);

    // Along a line that's open, it starts where the line does: lined up
    // at its left. Lettering itself is no path for lettering.
    let mut harness = at_lettering();
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(2);
    stroke(&mut harness, &[(-30.0, 20.0), (30.0, 20.0)]);
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    click_at(&mut harness, 40.0, -40.0);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(picked(&mut harness).is_empty());
    tap_lettering(&mut harness, "Add to Design");
    let id = picked(&mut harness)[0];
    tap_lettering(&mut harness, "Put on a Path");
    click_at(&mut harness, 0.0, 0.0);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(harness.query_by_label("Click the path it should follow").is_none());
    tap_lettering(&mut harness, "Put on a Path");
    click_at(&mut harness, 10.0, 20.0);
    harness.run_steps(3);
    let all = objects(&mut harness);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, id);
    assert_eq!(set_of(&mut harness, 0).align, Align::Start);
    let round = all[0].path.tight_bounds();
    assert!(
        (round.min.x + 30.0).abs() < 2.0 && (round.max.y - 20.0).abs() < 1.0,
        "{round:?}"
    );
    keep(&mut harness, "lettering-on-a-line");
}

#[test]
fn words_typed_onto_the_cloth_are_set_as_the_panel_has_the_next() {
    let mut harness = at_lettering();
    tap_lettering(&mut harness, "Italic");
    tap_lettering(&mut harness, "Align Left");
    slide(&mut harness, "Height", 0.25);
    tap_lettering(&mut harness, "Run");
    let tall = lettering::height(&app(&mut harness).panels.lettering.next().expect("the next words").set);
    assert!((10.0..=14.0).contains(&tall), "{tall}");

    // Typed where the cloth is clicked, they're set so: here from the
    // click on to the right, in italics, that tall, in a running stitch.
    click_at(&mut harness, -20.0, -10.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    keep(&mut harness, "lettering-typed-on-the-cloth");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    let set = set_of(&mut harness, 0);
    assert_eq!(
        (set.text.as_str(), set.italic, set.bold, set.align),
        ("Oi", true, true, Align::Start)
    );
    assert_eq!(lettering::height(&set), tall);
    assert!(matches!(typed[0].stitch, Stitch::Run(_)));
    let round = typed[0].path.tight_bounds();
    assert!(
        (round.min.x + 20.0).abs() < 2.5 && (round.center().y + 10.0).abs() < 1.5,
        "{round:?}"
    );
    // They're picked: the panel has them in hand now, by their words.
    assert_eq!(picked(&mut harness), [typed[0].id]);
    assert_eq!(words_field(&harness).accesskit_node().value().as_deref(), Some("Oi"));
    assert!(harness.query_by_label("Add to Design").is_none());

    // With their words being typed in the panel, a click on the cloth
    // is done typing them: it isn't a place for other words.
    word(&mut harness, &["Olá"]);
    click_at(&mut harness, 30.0, 30.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("no".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(set_of(&mut harness, 0).text, "Olá");
    undo(&mut harness);
    assert_eq!(set_of(&mut harness, 0).text, "Oi");

    // With nothing picked, the words typed in the panel are the next:
    // the cloth clicked, they're there to go on typing, or to keep.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(picked(&mut harness).is_empty());
    assert_eq!(words_field(&harness).accesskit_node().value().as_deref(), Some("Text"));
    word(&mut harness, &["Ana"]);
    click_at(&mut harness, 10.0, 25.0);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
    harness.event(egui::Event::Text("!".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 2);
    assert_eq!(set_of(&mut harness, 1).text, "Ana!");
    assert_eq!(typed[1].name, "Ana!");
    assert!((typed[1].path.tight_bounds().min.x - 10.0).abs() < 2.5);
    // New words begun on the cloth with others picked: the panel has
    // the next in hand while they're typed.
    click_at(&mut harness, -30.0, 35.0);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    harness.get_by_label("Add to Design");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
}

#[test]
fn type_on_a_path_is_behind_type_and_shows_the_lettering_panel() {
    let mut harness = at_work(Tool::Select);
    for other in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    harness.run_steps(2);
    // It shares Type's place, the one before Measure's, and is behind it.
    assert_eq!(tools::PLACES[Tool::Measure.place() - 1], [Tool::Type, Tool::TypeOnPath]);
    assert!(harness.query_by_label("Type on a Path").is_none());
    let place = harness.get_by_label("Type").rect();
    harness.get_by_label("Type").click_secondary();
    harness.run_steps(4);
    let offered = harness.get_by_label("Type on a Path").rect();
    assert!(offered.left() > place.right(), "{offered:?}");
    keep(&mut harness, "type-on-a-path-behind");
    // Taken, it's in hand and in the place, and the Lettering panel
    // shows, as it does for Type.
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
    harness.get_by_label("Type on a Path").click();
    harness.run_steps(4);
    assert_eq!(app(&mut harness).tools.in_hand(), Tool::TypeOnPath);
    assert_eq!(app(&mut harness).tools.shown()[Tool::Type.place()], Tool::TypeOnPath);
    assert_eq!(harness.get_by_label("Type on a Path").rect(), place);
    assert!(app(&mut harness).panel_shown(Panel::Lettering));
    harness.get_by_label("Add to Design");
    // From one to the other the panel stays as it is.
    app(&mut harness).settings.closes_panel(Panel::Lettering.name(), true);
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(3);
    assert!(!app(&mut harness).panel_shown(Panel::Lettering));
}

/// What the lettering of the `i`th object stands on, where that's a
/// line: the line, where along it the words start, and whether they're
/// on its other side.
fn along(harness: &mut Harness<'_, App>, i: usize) -> (Outline, f64, bool) {
    match set_of(harness, i).baseline {
        Baseline::Along {
            line,
            start,
            end: None,
            flip,
        } => (line, start, flip),
        other => panic!("{other:?}"),
    }
}

#[test]
fn type_on_a_path_types_words_along_the_line_thats_clicked() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    let line = drawn[0].clone();
    app(&mut harness).tools.take(Tool::TypeOnPath);
    harness.run_steps(2);

    // Off any line there's nothing to type on.
    click_at(&mut harness, 0.0, -20.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("no".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), drawn);

    // Over the line, it lights up; clicked, the words are typed along
    // it from there, shown sewn before they're in the design.
    let over = app(&mut harness).on_screen(pt(-15.0, 10.2));
    harness.hover_at(over);
    harness.run_steps(2);
    keep(&mut harness, "type-on-a-path-over");
    click_at(&mut harness, -15.0, 10.2);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn);
    keep(&mut harness, "type-on-a-path");
    // Escape gives them up, and the line is as it was.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), drawn);
    // And so do no words at all.
    click_at(&mut harness, -15.0, 10.2);
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), drawn);

    // Typed and left, they're in the design in the line's place: it's
    // what they stand on, from where it was clicked.
    click_at(&mut harness, -15.0, 10.2);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    assert_eq!(picked(&mut harness), [typed[0].id]);
    assert_eq!(set_of(&mut harness, 0).text, "Oi");
    assert_eq!(set_of(&mut harness, 0).align, Align::Start);
    let (on, start, flip) = along(&mut harness, 0);
    assert_eq!(on, line.path);
    assert!((start - 0.25).abs() < 0.01 && !flip, "{start} {flip}");
    let round = typed[0].path.tight_bounds();
    assert!((round.min.x + 15.0).abs() < 1.5, "{round:?}");
    assert!(round.max.y < 10.6 && round.min.y < 6.0, "{round:?}");
    assert!(app(&mut harness).document().stats.stitches > 10);
    harness.get_by_label("On a path");
    keep(&mut harness, "type-on-a-path-typed");

    // Clicked on, their words are typed again, where they are.
    let thread = &app(&mut harness).document().threads[0];
    let on_words = thread.points[thread.points.len() / 2];
    click_at(&mut harness, f64::from(on_words[0]), f64::from(on_words[1]));
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("Ana".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 1);
    assert_eq!(set_of(&mut harness, 0).text, "Ana");
    assert_eq!(along(&mut harness, 0).0, line.path);

    // One change each: back over them, the words as they were first
    // typed, then the line with no words.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(set_of(&mut harness, 0).text, "Oi");
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn);
}

#[test]
fn type_takes_an_open_line_thats_clicked_and_no_closed_shape() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    let line = drawn[0].clone();
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(2);

    // Over the open line it lights up, as with Type on a Path; clicked,
    // the words are typed along it from there and are in its place.
    let over = app(&mut harness).on_screen(pt(-15.0, 10.2));
    harness.hover_at(over);
    harness.run_steps(2);
    keep(&mut harness, "type-over-an-open-line");
    click_at(&mut harness, -15.0, 10.2);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    assert_eq!(set_of(&mut harness, 0).text, "Oi");
    let (on, start, flip) = along(&mut harness, 0);
    assert_eq!(on, line.path);
    assert!((start - 0.25).abs() < 0.01 && !flip, "{start} {flip}");

    // Away from any line, the words are new ones from where it's
    // clicked, on a level line.
    click_at(&mut harness, 0.0, -25.0);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Ana".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness).len(), 2);
    assert_eq!(set_of(&mut harness, 1).text, "Ana");
    assert_eq!(set_of(&mut harness, 1).baseline, Baseline::Level);

    // A closed shape's edge isn't a line to type along with this tool:
    // the words go where it's clicked, and the shape stays.
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "circle");
    let ring = objects(&mut harness)[0].clone();
    let round = ring.path.tight_bounds();
    app(&mut harness).tools.take(Tool::Type);
    harness.run_steps(2);
    click_at(&mut harness, round.center().x, round.min.y);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let both = objects(&mut harness);
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], ring);
    assert_eq!(set_of(&mut harness, 1).baseline, Baseline::Level);
}

#[test]
fn lettering_on_a_path_has_three_brackets_on_the_cloth() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    app(&mut harness).tools.take(Tool::TypeOnPath);
    harness.run_steps(2);
    click_at(&mut harness, -15.0, 10.2);
    harness.run_steps(2);
    harness.event(egui::Event::Text("Oi".into()));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    assert_eq!(picked(&mut harness).len(), 1);
    keep(&mut harness, "path-brackets");
    // Where its room on the line is, as the panel and the brackets
    // have it, and where that leaves the words: where they start, and
    // on which side.
    fn room(harness: &mut Harness<'_, App>) -> (f64, Option<f64>) {
        let room = app(harness).document().lettering_room.expect("a room");
        (
            (room.start * 1000.0).round() / 1000.0,
            room.end.map(|end| (end * 1000.0).round() / 1000.0),
        )
    }
    fn stands(harness: &mut Harness<'_, App>) -> (f64, bool) {
        let (_, start, flip) = along(harness, 0);
        ((start * 1000.0).round() / 1000.0, flip)
    }
    assert_eq!(stands(&mut harness), (0.25, false));

    // The bracket at the room's start, taken along the line: the words
    // start there.
    stroke(&mut harness, &[(-15.0, 10.0), (-8.0, 10.0), (0.0, 10.0)]);
    assert_eq!((room(&mut harness), stands(&mut harness)), ((0.5, None), (0.5, false)));
    keep(&mut harness, "path-brackets-start");
    // The middle one, between there and the line's end, slides them.
    stroke(&mut harness, &[(15.0, 10.0), (12.0, 10.0), (9.0, 10.0)]);
    assert_eq!((room(&mut harness), stands(&mut harness)), ((0.4, None), (0.4, false)));
    // The one at the room's end is taken where it's to end: words set
    // from its start stay where they are.
    stroke(&mut harness, &[(30.0, 10.0), (20.0, 10.0), (15.0, 10.0)]);
    assert_eq!(
        (room(&mut harness), stands(&mut harness)),
        ((0.4, Some(0.75)), (0.4, false))
    );
    // The Lettering panel says the same room.
    assert_eq!(
        (set_to(&harness, "Start"), set_to(&harness, "End")),
        ("40%".to_string(), "75%".to_string())
    );
    // Slid again, the whole room goes along.
    stroke(&mut harness, &[(4.5, 10.0), (6.0, 10.0), (7.5, 10.0)]);
    assert_eq!(
        (room(&mut harness), stands(&mut harness)),
        ((0.45, Some(0.8)), (0.45, false))
    );

    // Taken across the line, the middle one puts the words on its other
    // side: the same stretch of it, read from its other end.
    stroke(&mut harness, &[(7.5, 10.0), (7.5, 13.0), (7.5, 16.0)]);
    assert_eq!(
        (room(&mut harness), stands(&mut harness)),
        ((0.2, Some(0.55)), (0.8, true))
    );
    keep(&mut harness, "path-brackets-across");
    // With Command held it only slides: they stay on their side.
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::COMMAND));
    stroke(&mut harness, &[(7.5, 10.0), (7.5, 7.0), (7.5, 4.0)]);
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run_steps(1);
    assert_eq!(
        (room(&mut harness), stands(&mut harness)),
        ((0.2, Some(0.55)), (0.8, true))
    );
    // Without, back across they go.
    stroke(&mut harness, &[(7.5, 10.0), (7.5, 7.0), (7.5, 4.0)]);
    assert_eq!(
        (room(&mut harness), stands(&mut harness)),
        ((0.45, Some(0.8)), (0.45, false))
    );

    // Each of those is one change to go back over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(stands(&mut harness), (0.8, true));
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(stands(&mut harness), (0.45, false));
    app(&mut harness).run(Command::Undo, &ctx);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(stands(&mut harness), (0.5, false));

    // They're Select's: with nodes showing in the frame's place, or
    // another tool in hand, there are none to take.
    app(&mut harness).tools.take(Tool::Scissors);
    harness.run_steps(2);
    stroke(&mut harness, &[(0.0, 10.0), (5.0, 10.0), (10.0, 10.0)]);
    assert_eq!(stands(&mut harness), (0.5, false));
}

#[test]
fn type_on_a_path_goes_round_a_shape_from_where_its_edge_is_clicked() {
    let mut harness = at_work(Tool::Select);
    let circle = shape(&mut harness, "circle");
    let ring = objects(&mut harness)[0].clone();
    assert_eq!(ring.id, circle);
    let round = ring.path.tight_bounds();
    app(&mut harness).tools.take(Tool::TypeOnPath);
    harness.run_steps(2);
    // Inside it, away from its edge, isn't on its line.
    click_at(&mut harness, round.center().x, round.center().y);
    harness.run_steps(2);
    harness.event(egui::Event::Text("no".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(objects(&mut harness), std::slice::from_ref(&ring));
    // On its top: round it from there, the letters outside it.
    click_at(&mut harness, round.center().x, round.min.y);
    harness.run_steps(2);
    harness.event(egui::Event::Text("BROIDY".into()));
    harness.run_steps(2);
    keep(&mut harness, "type-on-a-path-round");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let typed = objects(&mut harness);
    assert_eq!(typed.len(), 1);
    assert_eq!(set_of(&mut harness, 0).text, "BROIDY");
    let (on, _, _) = along(&mut harness, 0);
    assert_eq!(on, ring.path);
    let words = typed[0].path.tight_bounds();
    assert!(words.min.y < round.min.y - 2.0, "{words:?} {round:?}");
    assert!(words.min.x > round.center().x - 2.0, "{words:?} {round:?}");
    // Every letter is outside the ring. (Capitals: none hangs under
    // the line.)
    let middle = round.center();
    let within = round.width() / 2.0 - 0.6;
    assert!(
        (typed[0].path.flatten(0.1).iter())
            .flat_map(|flat| flat.points.iter())
            .all(|point| point.distance(middle) > within),
        "{words:?}"
    );
}

use broidy_engine::machines;
use broidy_engine::model::{After, Fabric, Hoop};

/// A harness in the work area with the Document panel chosen in the
/// View menu: alone down the side, the other panels closed.
fn at_document<'a>(tool: Tool) -> Harness<'a, App> {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    app(&mut harness).tools.take(tool);
    for other in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    harness.run_steps(1);
    assert!(!app(&mut harness).panel_shown(Panel::Document));
    harness.get_by_label("View").click();
    harness.run_steps(2);
    in_menu(&harness, "Document").click();
    harness.run_steps(3);
    assert!(app(&mut harness).panel_shown(Panel::Document));
    harness
}

/// What's called so in the Document panel, or in what it has open over
/// it: under its head and between its sides, from the top down.
fn in_document<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let title = (harness.query_all_by_label("Document"))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the head of Document")
        .rect();
    let mut found: Vec<_> = (harness.query_all_by_label(name))
        .filter(|node| {
            let at = node.rect();
            at.top() > title.bottom() && at.left() > title.left() - 60.0 && at.left() < title.left() + panels::WIDE
        })
        .collect();
    found.sort_by(|one, other| one.rect().top().total_cmp(&other.rect().top()));
    found
}

/// Presses what's called so in the Document panel: the highest of them,
/// scrolled to if it's out of sight.
fn tap_document(harness: &mut Harness<'_, App>, name: &str) {
    let first = |harness: &Harness<'_, App>| {
        let found = in_document(harness, name);
        found.first().unwrap_or_else(|| panic!("{name} in Document")).rect()
    };
    if let Some(node) = in_document(harness, name).first() {
        node.scroll_to_me();
    }
    harness.run_steps(6);
    let at = first(harness).center();
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
    harness.drop_at(at);
    harness.run_steps(3);
}

/// Where the machines to pick from are searched, while they're open.
fn machine_search<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().placeholder() == Some("Search machines"))
        .expect("the search of the machines")
}

/// The field one side of the hoop is typed in, by its name.
fn hoop_side<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("the field of the {name}"))
}

/// Types a side of the hoop in its field, in place of what's there, and
/// leaves the keys in it.
fn type_side(harness: &mut Harness<'_, App>, name: &str, typed: &str) {
    hoop_side(harness, name).click();
    harness.run_steps(3);
    harness.event(egui::Event::Text(typed.into()));
    harness.run_steps(2);
}

#[test]
fn the_document_panel_says_what_the_design_is_made_for_and_chooses_its_machine() {
    let mut harness = at_document(Tool::Select);
    let made_for = |harness: &mut Harness<'_, App>| {
        let design = &app(harness).document().design;
        (design.machine().map(|machine| machine.id.clone()), design.hoop)
    };
    // Down it: the machine (any, to begin with), the cloth, the hoop,
    // and how it's all sewn: fills cut back under what covers them, and
    // nothing else, until it's asked for.
    let down: Vec<f32> = [
        "Machine: Any machine",
        "Fabric: Woven",
        "Hoop: 100 × 100 mm",
        "SEWING",
        "Remove overlaps",
        "Group threads",
        "Cap order",
        "Sew over fill",
    ]
    .iter()
    .map(|name| {
        let found = in_document(&harness, name);
        found.first().unwrap_or_else(|| panic!("{name}")).rect().top()
    })
    .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(ringed(&in_document(&harness, "Remove overlaps")[0]));
    for off in ["Group threads", "Cap order", "Sew over fill"] {
        assert!(!ringed(&in_document(&harness, off)[0]), "{off}");
    }
    assert_eq!(set_to(&harness, "Narrow satin"), "1 mm");
    assert!(slider(&harness, "Narrow satin").rect().top() > down[7]);
    // Its foot: for any machine, the hoop's size.
    assert_eq!(in_document(&harness, "100 × 100 mm").len(), 1);
    keep(&mut harness, "document-panel");

    // The machine's box opens the machines there are: any machine
    // first, checked, then each maker's under its name; and a search.
    tap_document(&mut harness, "Machine: Any machine");
    assert!(ringed(&in_document(&harness, "Any machine")[0]));
    let (any, maker, first) = (
        in_document(&harness, "Any machine")[0].rect(),
        in_document(&harness, "Brother")[0].rect(),
        in_document(&harness, "Brother Skitch (PP1)")[0].rect(),
    );
    assert!(any.bottom() <= maker.top() + 0.5 && maker.bottom() <= first.top() + 0.5);
    assert!(
        in_document(&harness, "Janome Memory Craft 550E").is_empty(),
        "further down"
    );
    keep(&mut harness, "document-machines");
    // Searched by some of a name, whatever its letters' case: the
    // machines that have it, each under its maker.
    machine_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("memory craft 5".into()));
    harness.run_steps(3);
    assert!(harness.query_by_label("Any machine").is_none() && harness.query_by_label("Brother").is_none());
    let found = (
        in_document(&harness, "Janome")[0].rect(),
        in_document(&harness, "Janome Memory Craft 550E")[0].rect(),
        in_document(&harness, "Janome Memory Craft 500E")[0].rect(),
    );
    assert!(found.0.bottom() <= found.1.top() + 0.5 && found.1.bottom() <= found.2.top() + 0.5);
    keep(&mut harness, "document-machines-searched");

    // One chosen is the machine, and the list has gone: a design with
    // nothing in it takes the machine's usual hoop. Its foot says the
    // file the machine reads and the shortest stitch sewn.
    in_document(&harness, "Janome Memory Craft 550E")[0].click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Janome Memory Craft 500E").is_none());
    assert_eq!(
        made_for(&mut harness),
        (Some("janome-550e".to_string()), Hoop::new(200.0, 360.0))
    );
    assert_eq!(in_document(&harness, "Machine: Janome Memory Craft 550E").len(), 1);
    assert_eq!(in_document(&harness, "Hoop: 200 × 360 mm").len(), 1);
    assert_eq!(in_document(&harness, "JEF · shortest stitch 0.3 mm").len(), 1);
    keep(&mut harness, "document-machine-chosen");
    // One change: gone back over, it's for any machine again, in the
    // hoop it had.
    undo(&mut harness);
    assert_eq!(made_for(&mut harness), (None, Hoop::default()));
    harness.key_press_modifiers(UNDO.plus(egui::Modifiers::SHIFT), egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(made_for(&mut harness).0.as_deref(), Some("janome-550e"));

    // Opened again, the one chosen is in sight, checked; and any
    // machine, chosen, leaves the hoop as it is.
    tap_document(&mut harness, "Machine: Janome Memory Craft 550E");
    assert!(ringed(&in_document(&harness, "Janome Memory Craft 550E")[0]));
    assert!(in_document(&harness, "Any machine").is_empty(), "scrolled past");
    // A press away from the list puts it away, and nothing's chosen.
    click_at(&mut harness, -40.0, -40.0);
    harness.run_steps(2);
    assert!(harness.query_by_label("Janome Memory Craft 500E").is_none());
    assert_eq!(made_for(&mut harness).0.as_deref(), Some("janome-550e"));
    tap_document(&mut harness, "Machine: Janome Memory Craft 550E");
    machine_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("no such machine".into()));
    harness.run_steps(3);
    assert_eq!(in_document(&harness, "No machines found").len(), 1);
    harness.get_by_label("Clear").click();
    harness.run_steps(3);
    in_document(&harness, "Any machine")[0].click();
    harness.run_steps(3);
    assert_eq!(made_for(&mut harness), (None, Hoop::new(200.0, 360.0)));
    assert_eq!(in_document(&harness, "200 × 360 mm").len(), 1);
}

#[test]
fn the_cloth_and_the_hoop_are_chosen_in_the_document_panel_and_a_hoop_of_ones_own_is_typed() {
    let mut harness = at_document(Tool::Select);
    let hoop = |harness: &mut Harness<'_, App>| app(harness).document().design.hoop;
    let fabric = |harness: &mut Harness<'_, App>| app(harness).document().design.fabric;

    // The cloth's box opens the kinds of cloth there are, the one it's
    // sewn on checked; another chosen is the cloth: one change.
    tap_document(&mut harness, "Fabric: Woven");
    let kinds = [
        "Woven",
        "Light woven",
        "Knit",
        "Stretch knit",
        "Cap",
        "Soft cap",
        "Towel and pile",
        "Leather and vinyl",
    ];
    let down: Vec<f32> = (kinds.iter())
        .map(|kind| in_document(&harness, kind)[0].rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(ringed(&in_document(&harness, "Woven")[0]) && !ringed(&in_document(&harness, "Knit")[0]));
    keep(&mut harness, "document-fabrics");
    in_document(&harness, "Knit")[0].click();
    harness.run_steps(3);
    assert_eq!(fabric(&mut harness), Fabric::Knit);
    assert_eq!(in_document(&harness, "Fabric: Knit").len(), 1);
    assert!(
        in_document(&harness, "Leather and vinyl").is_empty(),
        "the kinds have gone"
    );
    undo(&mut harness);
    assert_eq!(fabric(&mut harness), Fabric::Woven);

    // The hoop's box, for any machine: the sizes hoops usually come
    // in, smallest first, the one it has checked; and one of a size of
    // its own, last.
    tap_document(&mut harness, "Hoop: 100 × 100 mm");
    let sizes: Vec<String> = (Hoop::SIZES.iter())
        .map(|size| format!("{} × {} mm", size.width, size.height))
        .collect();
    let mut down: Vec<f32> = (sizes.iter())
        .map(|size| in_document(&harness, size)[0].rect().top())
        .collect();
    down.push(in_document(&harness, "Custom")[0].rect().top());
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(ringed(&in_document(&harness, "100 × 100 mm")[0]) && !ringed(&in_document(&harness, "Custom")[0]));
    keep(&mut harness, "document-hoops");
    in_document(&harness, "130 × 180 mm")[0].click();
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(130.0, 180.0));
    assert_eq!(in_document(&harness, "Hoop: 130 × 180 mm").len(), 1);
    // (The foot of the window says it too, and the panel's.)
    assert_eq!(in_document(&harness, "130 × 180 mm").len(), 1);
    assert!(harness.query_by_label("Hoop width").is_none());
    undo(&mut harness);
    assert_eq!(hoop(&mut harness), Hoop::default());

    // One of a size of its own: its two sides are there to type, as
    // they are. Nothing's changed by asking.
    tap_document(&mut harness, "Hoop: 100 × 100 mm");
    in_document(&harness, "Custom")[0].click();
    harness.run_steps(3);
    assert_eq!(in_document(&harness, "Hoop: Custom").len(), 1);
    let (box_of, across, down) = (
        in_document(&harness, "Hoop: Custom")[0].rect(),
        hoop_side(&harness, "Hoop width").rect(),
        hoop_side(&harness, "Hoop height").rect(),
    );
    assert!(
        across.top() > box_of.bottom() && (across.left() - box_of.left()).abs() < 10.0 && across.right() < down.left(),
        "{box_of:?} {across:?} {down:?}"
    );
    assert!((across.center().y - down.center().y).abs() < 0.5 && (across.width() - down.width()).abs() < 0.5);
    assert_eq!(
        hoop_side(&harness, "Hoop width").accesskit_node().value().as_deref(),
        Some("100")
    );
    assert_eq!(hoop(&mut harness), Hoop::default());
    // Typed, and Enter pressed: that side is the hoop's. One change.
    type_side(&mut harness, "Hoop width", "150");
    assert_eq!(hoop(&mut harness), Hoop::default(), "not until it's entered");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(150.0, 100.0));
    keep(&mut harness, "document-hoop-custom");
    // The other, with a comma in it, and the keys taken elsewhere.
    type_side(&mut harness, "Hoop height", "62,5");
    tap_document(&mut harness, "SEWING");
    assert_eq!(hoop(&mut harness), Hoop::new(150.0, 62.5));
    assert_eq!(
        hoop_side(&harness, "Hoop height").accesskit_node().value().as_deref(),
        Some("62.5")
    );
    assert_eq!(in_document(&harness, "150 × 62.5 mm").len(), 1);
    // Escape leaves the side as it was, and so does what's no number.
    type_side(&mut harness, "Hoop width", "999");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(150.0, 62.5));
    assert_eq!(
        hoop_side(&harness, "Hoop width").accesskit_node().value().as_deref(),
        Some("150")
    );
    type_side(&mut harness, "Hoop width", "wide");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(150.0, 62.5));
    // No shorter than 10 mm, and no longer than 1000.
    type_side(&mut harness, "Hoop width", "3");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    type_side(&mut harness, "Hoop height", "5000");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(10.0, 1000.0));
    // Each side entered was a change: gone back over one at a time, to
    // the hoop there was, which is one of the usual sizes again.
    undo(&mut harness);
    assert_eq!(hoop(&mut harness), Hoop::new(10.0, 62.5));
    undo(&mut harness);
    undo(&mut harness);
    assert_eq!(hoop(&mut harness), Hoop::new(150.0, 100.0));
    assert_eq!(
        in_document(&harness, "Hoop: Custom").len(),
        1,
        "it's none of the sizes listed"
    );
    undo(&mut harness);
    assert_eq!(hoop(&mut harness), Hoop::default());
    assert_eq!(in_document(&harness, "Hoop: 100 × 100 mm").len(), 1);
    assert!(harness.query_by_label("Hoop width").is_none());

    // Made for a machine, its hoops come first, the usual one at the
    // top, then the usual sizes it hasn't.
    tap_document(&mut harness, "Machine: Any machine");
    machine_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("550e".into()));
    harness.run_steps(3);
    in_document(&harness, "Janome Memory Craft 550E")[0].click();
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(200.0, 360.0));
    tap_document(&mut harness, "Hoop: 200 × 360 mm");
    let janome = machines::find("janome-550e").unwrap();
    let mut down: Vec<f32> = (janome.hoops.iter())
        .map(|size| {
            let named = format!("{} × {} mm", size.width, size.height);
            let found = in_document(&harness, &named);
            assert_eq!(found.len(), 1, "{named}: once");
            found[0].rect().top()
        })
        .collect();
    down.push(in_document(&harness, "20 × 60 mm")[0].rect().top());
    down.push(in_document(&harness, "Custom")[0].rect().top());
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(down[4] - down[3] > down[1] - down[0] + 2.0, "a line between: {down:?}");
    assert!(ringed(&in_document(&harness, "200 × 360 mm")[0]));
    keep(&mut harness, "document-hoops-of-a-machine");
    in_document(&harness, "140 × 200 mm")[0].click();
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(140.0, 200.0));

    // In another unit, the sizes are said in it, and a side is typed in
    // it.
    app(&mut harness).settings.unit = Unit::Inches;
    harness.run_steps(2);
    tap_document(&mut harness, "Hoop: 5.51 × 7.87 in");
    keep(&mut harness, "document-hoops-inches");
    in_document(&harness, "Custom")[0].click();
    harness.run_steps(3);
    assert_eq!(
        hoop_side(&harness, "Hoop width").accesskit_node().value().as_deref(),
        Some("5.51")
    );
    type_side(&mut harness, "Hoop width", "4");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(hoop(&mut harness), Hoop::new(101.6, 200.0));
}

#[test]
fn how_the_whole_design_is_sewn_is_switched_in_the_document_panel_and_the_sequence_follows() {
    let mut harness = at_work(Tool::Line);
    // (The sequence and the document's panel alone, down the side.)
    for other in [Panel::Layers, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    app(&mut harness).settings.closes_panel(Panel::Document.name(), false);
    harness.run_steps(3);
    let ctx = harness.ctx.clone();
    let said = broidy_desktop::words::words();
    // Four lines clear of each other, navy, red, navy and red.
    let thread = |name: &str| {
        let found = broidy_desktop::threads::basic()
            .iter()
            .find(|thread| thread.name == name);
        found.expect("one of the app's own").clone()
    };
    for (down, color) in [(-15.0, "Navy"), (-5.0, "Red"), (5.0, "Navy"), (15.0, "Red")] {
        app(&mut harness).tools.set_thread(thread(color));
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let set = |harness: &mut Harness<'_, App>| app(harness).document().design.settings;
    let changes = |harness: &mut Harness<'_, App>| app(harness).document().stats.color_changes;
    let stitches = app(&mut harness).document().stats.stitches;
    // The rows of the sequence, from the top down, by their objects.
    let rows = |harness: &Harness<'_, App>| -> Vec<ObjectId> {
        let mut rows: Vec<(f32, ObjectId)> = (drawn.iter())
            .map(|object| {
                let top = harness.get_by_label(&format!("Move {}", object.name)).rect().top();
                (top, object.id)
            })
            .collect();
        rows.sort_by(|one, other| one.0.total_cmp(&other.0));
        rows.into_iter().map(|(_, id)| id).collect()
    };
    let grip = |harness: &Harness<'_, App>, at: usize| harness.get_by_label(&format!("Move {}", drawn[at].name)).rect();
    let folds = |harness: &mut Harness<'_, App>, folded: bool| {
        app(harness).settings.collapses(Panel::Document.name(), folded);
        harness.run_steps(3);
    };

    // Sewn as it's listed: a thread change between each line and the
    // next.
    assert_eq!((changes(&mut harness), rows(&harness)), (3, ids.clone()));
    harness.get_by_label_contains(&format!("4 colors · {stitches} stitches"));

    // Its threads grouped, each is sewn once: the sequence lists the
    // lines as they're sewn now, and the layers stay listed as they
    // were. What it does is there to hover for.
    tap_document(&mut harness, "Group threads");
    assert!(set(&mut harness).group_threads && ringed(&in_document(&harness, "Group threads")[0]));
    assert_eq!(changes(&mut harness), 1);
    assert_eq!(app(&mut harness).document().stats.stitches, stitches);
    assert_eq!(order(&mut harness), ids);
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[1], ids[3]]);
    harness.get_by_label_contains(&format!("2 colors · {stitches} stitches"));
    in_document(&harness, "Group threads")[0].hover();
    harness.run_steps(40);
    harness.get_by_label(said.sewing_options[1].2);
    keep(&mut harness, "document-group-threads");
    let away = app(&mut harness).on_screen(pt(-40.0, 40.0));
    harness.hover_at(away);
    harness.run_steps(3);
    // One change: gone back over, it's sewn as listed again.
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!((changes(&mut harness), rows(&harness)), (3, ids.clone()));
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(3);
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[1], ids[3]]);

    // A row dragged goes before the object whose row it's let go over,
    // whatever place that has in the list: the second red line, pulled
    // over the first, is listed before it.
    folds(&mut harness, true);
    let (from, to) = (grip(&harness, 3).center(), grip(&harness, 1));
    let to = egui::pos2(from.x, to.top() + 4.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[3], ids[1], ids[2]]);
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[3], ids[1]]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    // What the thread does after an object is that object's, wherever
    // its row stands: the first navy line's row is over the second's.
    harness.get_by_label(&format!("After {}", drawn[0].name)).click();
    harness.run_steps(2);
    harness.get_by_label("Jump to Next").click();
    harness.run_steps(3);
    let after: Vec<After> = objects(&mut harness).iter().map(|object| object.after()).collect();
    assert_eq!(after, [After::Jump, After::Trim, After::Trim, After::Trim]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    folds(&mut harness, false);

    // Sewn as a cap is: the order is the cap's, a note over the rows
    // says so, and the rows aren't dragged.
    assert!(harness.query_by_label(said.cap_order_note).is_none());
    tap_document(&mut harness, "Cap order");
    assert!(set(&mut harness).cap_order && !set(&mut harness).order_by_hand());
    let note = harness.get_by_label(said.cap_order_note).rect();
    let sewn = rows(&harness);
    assert!(note.bottom() <= grip(&harness, 0).top().min(grip(&harness, 3).top()));
    assert_eq!(order(&mut harness), ids);
    for object in &drawn {
        let handle = format!("Move {}", object.name);
        assert!(harness.get_by_label(&handle).accesskit_node().is_disabled(), "{handle}");
    }
    keep(&mut harness, "document-cap-order");
    folds(&mut harness, true);
    let first = objects(&mut harness)
        .iter()
        .position(|object| object.id == sewn[0])
        .unwrap();
    let (from, to) = (
        grip(&harness, first).center(),
        grip(&harness, first).center() + egui::vec2(0.0, 120.0),
    );
    drag_to(&mut harness, from, to);
    keep(&mut harness, "sequence-cap-order-not-dragged");
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!((order(&mut harness), rows(&harness)), (ids.clone(), sewn.clone()));
    let on_name = egui::pos2(from.x - 150.0, from.y);
    drag_to(&mut harness, on_name, on_name + egui::vec2(0.0, 120.0));
    harness.drop_at(on_name + egui::vec2(0.0, 120.0));
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    // Nor is a block's bar.
    let bar = (harness.query_all_by_label_contains("1 · "))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the first block's bar")
        .rect();
    drag_to(&mut harness, bar.center(), bar.center() + egui::vec2(0.0, 160.0));
    harness.drop_at(bar.center() + egui::vec2(0.0, 160.0));
    harness.run_steps(3);
    assert_eq!((order(&mut harness), rows(&harness)), (ids.clone(), sewn));
    folds(&mut harness, false);
    // Turned off, the order is the person's again, with its threads
    // grouped still.
    tap_document(&mut harness, "Cap order");
    assert!(!set(&mut harness).cap_order && set(&mut harness).group_threads);
    assert!(harness.query_by_label(said.cap_order_note).is_none());
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[1], ids[3]]);
    let handle = format!("Move {}", drawn[0].name);
    assert!(!harness.get_by_label(&handle).accesskit_node().is_disabled());

    // Thread sewn over a fill, and how narrow a satin passes: each set
    // is one change.
    tap_document(&mut harness, "Sew over fill");
    assert!(set(&mut harness).sew_over_fill);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(!set(&mut harness).sew_over_fill && set(&mut harness).group_threads);
    assert_eq!(set(&mut harness).narrow_satin, 1.0);
    slide(&mut harness, "Narrow satin", 0.5);
    assert_eq!(set(&mut harness).narrow_satin, 1.5);
    assert_eq!(set_to(&harness, "Narrow satin"), "1.5 mm");
    slider(&harness, "Narrow satin").hover();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(set(&mut harness).narrow_satin, 1.0);
    assert!(
        set(&mut harness).group_threads,
        "one change, however far it was dragged"
    );
}

#[test]
fn fills_are_sewn_whole_once_overlaps_arent_removed() {
    let mut harness = at_document(Tool::Select);
    // A circle over a rectangle, both fills in the middle of the hoop:
    // the rectangle isn't filled where the circle covers it.
    shape(&mut harness, "rectangle");
    shape(&mut harness, "circle");
    let stitches = |harness: &mut Harness<'_, App>| app(harness).document().stats.stitches;
    let cut_back = stitches(&mut harness);
    assert!(app(&mut harness).document().design.settings.remove_overlaps);
    // Switched off, each is sewn whole, one over the other: more
    // stitches, which the window's foot counts.
    tap_document(&mut harness, "Remove overlaps");
    assert!(!app(&mut harness).document().design.settings.remove_overlaps);
    assert!(!ringed(&in_document(&harness, "Remove overlaps")[0]));
    let whole = stitches(&mut harness);
    assert!(whole > cut_back + 100, "{whole} from {cut_back}");
    harness.get_by_label_contains(&format!("{} stitches", words_number(whole)));
    keep(&mut harness, "document-overlaps-kept");
    // One change.
    undo(&mut harness);
    assert!(app(&mut harness).document().design.settings.remove_overlaps);
    assert_eq!(stitches(&mut harness), cut_back);
}

#[test]
fn the_layers_listed_as_theyre_sewn_follow_the_order_the_design_is_really_sewn_in() {
    let mut harness = at_work(Tool::Line);
    // (The layers and the document's panel alone, down the side.)
    for other in [Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    app(&mut harness).settings.closes_panel(Panel::Document.name(), false);
    harness.run_steps(3);
    let ctx = harness.ctx.clone();
    let said = broidy_desktop::words::words();
    // Four lines clear of each other, navy, red, navy and red.
    let thread = |name: &str| {
        let found = broidy_desktop::threads::basic()
            .iter()
            .find(|thread| thread.name == name);
        found.expect("one of the app's own").clone()
    };
    for (down, color) in [(-15.0, "Navy"), (-5.0, "Red"), (5.0, "Navy"), (15.0, "Red")] {
        app(&mut harness).tools.set_thread(thread(color));
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();
    let row = |harness: &Harness<'_, App>, at: usize| harness.get_by_label(&drawn[at].name).rect();
    // The rows of the layers, from the top down, by their objects.
    let rows = |harness: &Harness<'_, App>| -> Vec<ObjectId> {
        let mut rows: Vec<(f32, ObjectId)> = (0..drawn.len())
            .map(|at| (row(harness, at).top(), drawn[at].id))
            .collect();
        rows.sort_by(|one, other| one.0.total_cmp(&other.0));
        rows.into_iter().map(|(_, id)| id).collect()
    };
    let folds = |harness: &mut Harness<'_, App>, folded: bool| {
        app(harness).settings.collapses(Panel::Document.name(), folded);
        harness.run_steps(3);
    };
    let back: Vec<ObjectId> = ids.iter().rev().copied().collect();

    // As they lie on the cloth, the last listed at the top; listed as
    // they're sewn, the first.
    assert_eq!(rows(&harness), back);
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert_eq!(rows(&harness), ids);

    // Its threads grouped, the rows are in the order sewn now, the two
    // navy lines and then the two red; the design lists them as it did.
    tap_document(&mut harness, "Group threads");
    assert!(app(&mut harness).document().design.settings.group_threads);
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[1], ids[3]]);
    assert_eq!(order(&mut harness), ids);
    keep(&mut harness, "layers-as-sewn-grouped");

    // A row dragged goes before the object whose row it's let go over:
    // the second red line, pulled over the first, is sewn before it.
    folds(&mut harness, true);
    let from = row(&harness, 3).center();
    let to = egui::pos2(from.x, row(&harness, 1).top() + 4.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), [ids[0], ids[3], ids[1], ids[2]]);
    assert_eq!(rows(&harness), [ids[0], ids[2], ids[3], ids[1]]);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert_eq!(order(&mut harness), ids);
    folds(&mut harness, false);

    // As they lie on the cloth, they're listed as the design lists
    // them, however it's sewn.
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert_eq!(rows(&harness), back);
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);

    // Sewn as a cap is, the order is the cap's: a note over the rows
    // says so, and a row pulled stays where it is.
    assert!(harness.query_by_label(said.cap_order_note).is_none());
    tap_document(&mut harness, "Cap order");
    assert!(!app(&mut harness).document().design.settings.order_by_hand());
    let note = harness.get_by_label(said.cap_order_note).rect();
    let sewn = rows(&harness);
    assert!(note.bottom() <= row(&harness, 0).top().min(row(&harness, 3).top()));
    keep(&mut harness, "layers-as-sewn-cap");
    folds(&mut harness, true);
    let (first, last) = (sewn[0], sewn[3]);
    let at = |id: ObjectId| ids.iter().position(|other| *other == id).expect("one of the four");
    let from = row(&harness, at(last)).center();
    let to = egui::pos2(from.x, row(&harness, at(first)).top() + 4.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!((order(&mut harness), rows(&harness)), (ids.clone(), sewn));
    // As they lie on the cloth, there's no such note, and a row is
    // dragged as ever.
    harness.get_by_label("List in Sewing Order").click();
    harness.run_steps(3);
    assert!(harness.query_by_label(said.cap_order_note).is_none());
    assert_eq!(rows(&harness), back);
}

#[test]
fn the_players_arrows_up_and_down_go_a_thread_on_and_a_thread_back() {
    let mut harness = at_work(Tool::Line);
    // Three lines, navy, red and navy: three threads, one after another.
    let thread = |name: &str| {
        let found = broidy_desktop::threads::basic()
            .iter()
            .find(|thread| thread.name == name);
        found.expect("one of the app's own").clone()
    };
    for (down, color) in [(-15.0, "Navy"), (0.0, "Red"), (15.0, "Navy")] {
        app(&mut harness).tools.set_thread(thread(color));
        stroke(&mut harness, &[(-30.0, down), (30.0, down)]);
    }
    harness.run_steps(2);
    let total = app(&mut harness).document().stats.stitches;
    let threads = app(&mut harness).document().plan.threads();
    let begins: Vec<usize> = (threads.iter())
        .scan(0, |sewn, (_, stitches)| {
            *sewn += stitches;
            Some(*sewn - stitches)
        })
        .collect();
    assert_eq!((threads.len(), begins[0]), (3, 0));
    view_button(&harness, "Player").click();
    harness.run_steps(3);
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    harness.get_by_label("Back to start").click();
    harness.run_steps(2);
    assert_eq!(played(&mut harness), 0);

    // Up goes on to where the next thread begins, and waits there; from
    // the last thread, to the end.
    for to in [begins[1], begins[2], total, total] {
        harness.key_press(egui::Key::ArrowUp);
        harness.run_steps(2);
        assert_eq!(played(&mut harness), to);
        assert!(!app(&mut harness).player().unwrap().on);
    }
    // Down goes back to where the thread being sewn begins, and from
    // there to where the one before it does: no further than the first.
    for to in [begins[2], begins[1], 0, 0] {
        harness.key_press(egui::Key::ArrowDown);
        harness.run_steps(2);
        assert_eq!(played(&mut harness), to);
    }
    // From within a thread, down is to where that thread begins.
    harness.key_press(egui::Key::ArrowUp);
    harness.key_press(egui::Key::ArrowRight);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(played(&mut harness), begins[1] + 2);
    harness.key_press(egui::Key::ArrowDown);
    harness.run_steps(2);
    assert_eq!(played(&mut harness), begins[1]);
    // Sewing, an arrow up stops it where it goes.
    harness.key_press(egui::Key::Space);
    harness.run_steps(1);
    assert!(app(&mut harness).player().unwrap().on);
    harness.key_press(egui::Key::ArrowUp);
    harness.run_steps(1);
    assert!(!app(&mut harness).player().unwrap().on);
    assert_eq!(played(&mut harness), begins[2]);
}

#[test]
fn a_docked_panels_head_dragged_down_the_side_puts_it_over_or_under_the_others() {
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    let head = |harness: &Harness<'_, App>, panel: &str| {
        (harness.query_all_by_label(panel))
            .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
            .unwrap_or_else(|| panic!("the head of {panel}"))
            .rect()
    };
    // The panels down the side, from the top.
    let down = |harness: &Harness<'_, App>| -> Vec<&'static str> {
        let mut heads: Vec<(f32, &str)> = (["Layers", "Sequence", "Stitch"].into_iter())
            .map(|panel| (head(harness, panel).top(), panel))
            .collect();
        heads.sort_by(|one, other| one.0.total_cmp(&other.0));
        heads.into_iter().map(|(_, panel)| panel).collect()
    };
    let grip = |harness: &Harness<'_, App>, panel: &str| {
        let title = head(harness, panel);
        egui::pos2(title.right() + 20.0, title.center().y)
    };
    let docked = |harness: &mut Harness<'_, App>| {
        let settings = &app(harness).settings;
        ["layers", "sequence", "stitch"].map(|panel| settings.at(panel))
    };
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    let side = head(&harness, "Layers").left();

    // The sequence's head, pulled up over the layers' middle: it's held,
    // docked still and where it was, and a line over the layers shows
    // where it would go.
    let from = grip(&harness, "Sequence");
    let to = egui::pos2(from.x - 10.0, head(&harness, "Layers").bottom() + 30.0);
    drag_to(&mut harness, from, to);
    assert_eq!(docked(&mut harness), [Dock::Right; 3]);
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    keep(&mut harness, "panels-moving");
    // Let go, it's put there, over the layers; and the app remembers.
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Sequence", "Layers", "Stitch"]);
    assert_eq!(docked(&mut harness), [Dock::Right; 3]);
    assert_eq!(head(&harness, "Sequence").left(), side);
    // (Kept with those that aren't shown: the document's, which comes
    // first of all until it's put elsewhere, then these.)
    let kept = app(&mut harness).settings.panel_order.clone();
    assert_eq!(kept[..4], ["document", "sequence", "layers", "stitch"]);
    keep(&mut harness, "panels-moved");

    // The layers' head, pulled down under the stitch panel's middle, is
    // put under it: the last down the side.
    let from = grip(&harness, "Layers");
    let to = egui::pos2(from.x, harness.ctx.content_rect().bottom() - 60.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Sequence", "Stitch", "Layers"]);

    // Let go no further than its own place, it stays where it was.
    let from = grip(&harness, "Stitch");
    let to = from + egui::vec2(-20.0, 30.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Sequence", "Stitch", "Layers"]);
    assert_eq!(docked(&mut harness), [Dock::Right; 3]);

    // Dragged out past the side, it's let float, and follows the
    // pointer from there; the others keep their order.
    let (from, was) = (grip(&harness, "Stitch"), head(&harness, "Stitch"));
    let to = from + egui::vec2(-300.0, 40.0);
    drag_to(&mut harness, from, to);
    assert_eq!(app(&mut harness).settings.at("stitch"), Dock::Float);
    let floats = head(&harness, "Stitch");
    assert!(
        (floats.left() - was.left() + 300.0).abs() < 1.5 && (floats.top() - was.top() - 40.0).abs() < 1.5,
        "{was:?} {floats:?}"
    );
    harness.drop_at(to);
    harness.run_steps(3);
    assert!(head(&harness, "Sequence").top() < head(&harness, "Layers").top());
    assert_eq!(app(&mut harness).settings.at("stitch"), Dock::Float);

    // Floating, its head dragged back over the side: it floats still,
    // following the pointer, and the line shows where it would go, here
    // under the last of them.
    let from = grip(&harness, "Stitch");
    let to = egui::pos2(side + 150.0, harness.ctx.content_rect().bottom() - 60.0);
    drag_to(&mut harness, from, to);
    assert_eq!(app(&mut harness).settings.at("stitch"), Dock::Float);
    keep(&mut harness, "panels-bringing-back");
    // Let go there, it's docked at that side, in that place.
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(docked(&mut harness), [Dock::Right; 3]);
    assert_eq!(down(&harness), ["Sequence", "Layers", "Stitch"]);
    assert_eq!(head(&harness, "Stitch").left(), side);
    // Out again, and back over the middle of the first: it's put over
    // it, the first down the side.
    let from = grip(&harness, "Stitch");
    let out = from + egui::vec2(-300.0, -40.0);
    drag_to(&mut harness, from, out);
    harness.drop_at(out);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("stitch"), Dock::Float);
    let from = grip(&harness, "Stitch");
    let to = egui::pos2(side + 150.0, head(&harness, "Sequence").bottom() + 20.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(docked(&mut harness), [Dock::Right; 3]);
    assert_eq!(down(&harness), ["Stitch", "Sequence", "Layers"]);
    // Let go over the cloth, a floating panel is left floating there.
    let from = grip(&harness, "Layers");
    let out = from + egui::vec2(-320.0, 10.0);
    drag_to(&mut harness, from, out);
    harness.drop_at(out);
    harness.run_steps(3);
    let from = grip(&harness, "Layers");
    let to = from + egui::vec2(-80.0, 30.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.at("layers"), Dock::Float);
    assert_eq!(down(&harness)[..1], ["Stitch"]);
}

#[test]
fn a_panels_icon_held_and_dragged_along_the_bar_of_icons_puts_it_among_the_others() {
    let mut harness = at_work(Tool::Line);
    app(&mut harness).settings.hides_panels(true);
    harness.run_steps(3);
    let icon = |harness: &Harness<'_, App>, panel: &str| harness.get_by_label(panel).rect();
    // The icons down the bar, from the top.
    let down = |harness: &Harness<'_, App>| -> Vec<&'static str> {
        let mut icons: Vec<(f32, &str)> = (["Layers", "Sequence", "Stitch"].into_iter())
            .map(|panel| (icon(harness, panel).top(), panel))
            .collect();
        icons.sort_by(|one, other| one.0.total_cmp(&other.0));
        icons.into_iter().map(|(_, panel)| panel).collect()
    };
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);

    // The stitch panel's icon, held and pulled up over the layers': the
    // icons stay as they are while it's held, a line over the layers'
    // shows where it would go, and no panel comes out.
    let from = icon(&harness, "Stitch").center();
    let to = egui::pos2(from.x - 4.0, icon(&harness, "Layers").top() + 6.0);
    drag_to(&mut harness, from, to);
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    assert_eq!(app(&mut harness).panels.out, None);
    keep(&mut harness, "panel-icons-moving");
    // Let go, it's put there; and the app remembers.
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Stitch", "Layers", "Sequence"]);
    assert_eq!(app(&mut harness).panels.out, None);
    assert_eq!(
        app(&mut harness).settings.panel_order[..4],
        ["document", "stitch", "layers", "sequence"]
    );
    keep(&mut harness, "panel-icons-moved");

    // Pulled down past the last, it's the last.
    let from = icon(&harness, "Stitch").center();
    let to = egui::pos2(from.x, icon(&harness, "Sequence").bottom() + 30.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    // Let go no further than its own place, nothing changes.
    let from = icon(&harness, "Sequence").center();
    let to = from + egui::vec2(0.0, 12.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    assert_eq!(app(&mut harness).panels.out, None);

    // Clicked, an icon brings its panel out as ever.
    harness.get_by_label("Sequence").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).panels.out, Some(Panel::Sequence));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // The order is the panels' own: shown again down the side, they
    // stand in it.
    let from = icon(&harness, "Stitch").center();
    let to = egui::pos2(from.x, icon(&harness, "Layers").top() + 6.0);
    drag_to(&mut harness, from, to);
    harness.drop_at(to);
    harness.run_steps(3);
    app(&mut harness).settings.hides_panels(false);
    harness.run_steps(3);
    let head = |harness: &Harness<'_, App>, panel: &str| {
        (harness.query_all_by_label(panel))
            .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
            .unwrap_or_else(|| panic!("the head of {panel}"))
            .rect()
            .top()
    };
    assert!(head(&harness, "Stitch") < head(&harness, "Layers"));
    assert!(head(&harness, "Layers") < head(&harness, "Sequence"));
}

#[test]
fn the_sewing_order_numbers_the_objects_on_the_cloth_from_the_view_menu_and_from_the_eye() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    // A circle in the middle of the hoop, a wavy line under it, and a
    // star over the circle: sewn in that order.
    app(&mut harness).tools.take(Tool::Select);
    shape(&mut harness, "circle");
    app(&mut harness).tools.take(Tool::Run);
    stroke(&mut harness, &wave(35.0));
    app(&mut harness).tools.take(Tool::Select);
    shape(&mut harness, "star");
    click_at(&mut harness, -40.0, -40.0);
    assert!(picked(&mut harness).is_empty());
    // Each has its number where the Sequence panel counts it, at the
    // middle of what it sews.
    let numbered = app(&mut harness).document().numbered().to_vec();
    assert_eq!(
        numbered.iter().map(|(number, _)| *number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    let [circle, line, star] = [numbered[0].1, numbered[1].1, numbered[2].1];
    assert!(circle[0].abs() < 0.5 && circle[1].abs() < 0.5, "{circle:?}");
    assert!((line[1] - 35.0).abs() < 3.0, "{line:?}");
    assert!(star[0].abs() < 0.5 && star[1].abs() < 0.5, "{star:?}");

    // They aren't on the cloth until they're asked for, in the View
    // menu: there with a check from then on, and the app remembers.
    assert!(!app(&mut harness).sewing_order_shown());
    let ink = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        let picture = harness.render().expect("the screen is drawn");
        picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
    };
    let at = |harness: &mut Harness<'_, App>, mark: [f32; 2]| {
        app(harness).on_screen(pt(f64::from(mark[0]), f64::from(mark[1])))
    };
    // (Where the numbers will be: a little off the middle of each
    // pill, clear of its figures; and beside the circle's, the star's.)
    let (second, first) = (at(&mut harness, line), at(&mut harness, circle));
    let marks = [
        second + egui::vec2(7.0, 6.0),
        first + egui::vec2(7.0, 6.0),
        first + egui::vec2(30.0, 6.0),
    ];
    let bare = marks.map(|mark| ink(&mut harness, mark));
    let choose = |harness: &mut Harness<'_, App>, menu: &str, name: &str| {
        harness.get_by_label(menu).click();
        harness.run_steps(2);
        in_menu(harness, name).click();
        harness.run_steps(3);
    };
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(!ringed(&in_menu(&harness, "Sewing Order")));
    let (rulers, order, layers) = (
        in_menu(&harness, "Rulers").rect().top(),
        in_menu(&harness, "Sewing Order").rect().top(),
        in_menu(&harness, "Layers").rect().top(),
    );
    assert!(rulers < order && order < layers, "{rulers} {order} {layers}");
    in_menu(&harness, "Sewing Order").click();
    harness.run_steps(3);
    assert!(app(&mut harness).sewing_order_shown() && app(&mut harness).settings.look.sewing_order);
    // A number is a dark pill: over the line's middle, and over the
    // circle's, with the star's beside it (the two have one middle).
    let dark = |ink: [u8; 4]| ink[0] < 60 && ink[1] < 60 && ink[2] < 60;
    for (mark, bare) in marks.iter().zip(bare) {
        let now = ink(&mut harness, *mark);
        assert!(dark(now) && now != bare, "{now:?} {bare:?}");
    }
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(ringed(&in_menu(&harness, "Sewing Order")));
    keep(&mut harness, "sewing-order-menu");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    keep(&mut harness, "sewing-order");

    // The eye in the foot has it too, on; turned off there, the cloth
    // is as it was, and the View menu has no check at it.
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    assert!(ringed(&look_row(&harness, "Sewing order")));
    let down = ["Realistic thread", "Sewing order", "Fabric color"].map(|name| look_row(&harness, name).rect().top());
    assert!(down[0] < down[1] && down[1] < down[2], "{down:?}");
    keep(&mut harness, "look-sewing-order");
    look_row(&harness, "Sewing order").click();
    harness.run_steps(2);
    assert!(!ringed(&look_row(&harness, "Sewing order")));
    assert!(!app(&mut harness).sewing_order_shown());
    harness.get_by_label("Hide view options").click();
    harness.run_steps(3);
    assert_eq!(marks.map(|mark| ink(&mut harness, mark)), bare);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(!ringed(&in_menu(&harness, "Sewing Order")));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    // With one of them gone, the rest are numbered as they're sewn
    // then.
    choose(&mut harness, "View", "Sewing Order");
    assert!(dark(ink(&mut harness, marks[2])));
    click_at(&mut harness, 0.0, 0.0);
    assert_eq!(picked(&mut harness).len(), 1);
    harness.key_press(egui::Key::Delete);
    harness.run_steps(3);
    let numbered = app(&mut harness).document().numbered().to_vec();
    assert_eq!(numbered.iter().map(|(number, _)| *number).collect::<Vec<_>>(), [1, 2]);
    assert!(dark(ink(&mut harness, marks[1])) && !dark(ink(&mut harness, marks[2])));
    // The system's menu does the same by its command.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::SewingOrder, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).sewing_order_shown());
}

#[test]
fn the_view_menu_hides_the_rulers_and_shows_them_again() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let choose = |harness: &mut Harness<'_, App>, menu: &str, name: &str| {
        harness.get_by_label(menu).click();
        harness.run_steps(2);
        in_menu(harness, name).click();
        harness.run_steps(3);
    };
    // The color under a point of the screen.
    let ink = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        let picture = harness.render().expect("the screen is drawn");
        picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
    };
    // Shown, the rulers are along the top and the left of the work
    // area, the cloth's table in the room they leave: their corner is
    // in their own color, not the table's.
    assert!(app(&mut harness).rulers_shown());
    let tab = tab(&harness, "Untitled");
    let tools = harness.get_by_label("Select").rect();
    let corner = egui::pos2(tools.right() + 14.0, tab.bottom() + 12.0);
    let (ruler, table) = (
        ink(&mut harness, corner),
        ink(&mut harness, corner + egui::vec2(30.0, 30.0)),
    );
    assert_ne!(ruler, table);
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    keep(&mut harness, "rulers-shown");

    // Chosen in the View menu, they're hidden: the table has their
    // room, the hoop's middle that much further up and to the left,
    // and they've no check in the menu. The app remembers.
    choose(&mut harness, "View", "Rulers");
    assert!(!app(&mut harness).rulers_shown() && app(&mut harness).settings.rulers_hidden);
    assert_eq!(ink(&mut harness, corner), table);
    let without = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(
        (middle.x - without.x - 11.0).abs() < 1.0 && (middle.y - without.y - 11.0).abs() < 1.0,
        "{middle:?} {without:?}"
    );
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(!ringed(&in_menu(&harness, "Rulers")));
    keep(&mut harness, "rulers-hidden");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    // The cloth is drawn on as ever: a line where it's pulled.
    app(&mut harness).tools.take(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);

    // Chosen again, they're back, and the cloth where it was.
    choose(&mut harness, "View", "Rulers");
    assert!(app(&mut harness).rulers_shown());
    assert_eq!(ink(&mut harness, corner), ruler);
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);
    // The system's menu does the same by its command.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Rulers, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).rulers_shown());
}

#[test]
fn the_view_menu_has_all_that_the_eye_in_the_foot_turns_on_and_off() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let open = |harness: &mut Harness<'_, App>| {
        harness.get_by_label("View").click();
        harness.run_steps(2);
    };
    let shut = |harness: &mut Harness<'_, App>| {
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
    };
    // They stand in the eye's order, between the zoom and the panels,
    // each with a check while it's on: the grid and the rulers to
    // begin with.
    const NAMES: [&str; 8] = [
        "Grid",
        "Rulers",
        "Needle Points",
        "Jump Stitches",
        "Realistic Thread",
        "Sewing Order",
        "Embroidery Area",
        "Density Heatmap",
    ];
    open(&mut harness);
    let tops: Vec<f32> = (["Actual Size"].iter().chain(&NAMES).chain(&["Layers"]))
        .map(|name| in_menu(&harness, name).rect().top())
        .collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    let checked = NAMES.map(|name| ringed(&in_menu(&harness, name)));
    assert_eq!(checked, [true, true, false, false, false, false, false, false]);
    keep(&mut harness, "view-menu-look");
    shut(&mut harness);

    // Chosen, each is turned on, with its check from then on, as the
    // eye has it; chosen again, it's off. The app remembers them.
    let looked = |harness: &mut Harness<'_, App>| {
        let look = app(harness).settings.look;
        [
            look.needle_points,
            look.jumps,
            look.realistic_thread,
            look.sewing_order,
            look.sewing_area,
            look.density,
        ]
    };
    for (i, name) in NAMES[2..].iter().enumerate() {
        open(&mut harness);
        in_menu(&harness, name).click();
        harness.run_steps(3);
        let mut on = [false; 6];
        on[i] = true;
        assert_eq!(looked(&mut harness), on, "{name}");
        open(&mut harness);
        assert!(ringed(&in_menu(&harness, name)), "{name}");
        shut(&mut harness);
        // (The eye's own row for it is lit.)
        harness.get_by_label("Show view options").click();
        harness.run_steps(2);
        let lit = (harness.query_all_by_role(egui::accesskit::Role::Button))
            .filter(|row| ringed(row))
            .filter_map(|row| row.accesskit_node().label())
            .any(|label| label.eq_ignore_ascii_case(name));
        assert!(lit, "{name} in the eye");
        shut(&mut harness);
        open(&mut harness);
        in_menu(&harness, name).click();
        harness.run_steps(3);
        assert_eq!(looked(&mut harness), [false; 6], "{name}");
    }

    // The grid is the design's own: off the cloth, and ruled again.
    assert_eq!(app(&mut harness).grid_shown(), Some(true));
    open(&mut harness);
    in_menu(&harness, "Grid").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).document().has_grid());
    open(&mut harness);
    assert!(!ringed(&in_menu(&harness, "Grid")));
    in_menu(&harness, "Grid").click();
    harness.run_steps(3);
    assert!(app(&mut harness).document().has_grid());

    // The system's menu does the same by their commands.
    let ctx = harness.ctx.clone();
    for command in [
        Command::Grid,
        Command::NeedlePoints,
        Command::JumpStitches,
        Command::RealisticThread,
        Command::SewingArea,
        Command::DensityHeatmap,
    ] {
        app(&mut harness).run(command, &ctx);
    }
    harness.run_steps(2);
    assert_eq!(looked(&mut harness), [true, true, true, false, true, true]);
    assert_eq!(app(&mut harness).grid_shown(), Some(false));

    // On the start screen no design is showing: the grid waits there,
    // and its command does nothing; the rest are the app's, as ever.
    harness.get_by_label("Designs").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).grid_shown(), None);
    open(&mut harness);
    assert!(in_menu(&harness, "Grid").accesskit_node().is_disabled());
    assert!(!in_menu(&harness, "Rulers").accesskit_node().is_disabled());
    assert!(ringed(&in_menu(&harness, "Embroidery Area")));
    shut(&mut harness);
    app(&mut harness).run(Command::Grid, &ctx);
    harness.run_steps(2);
    assert_eq!(app(&mut harness).grid_shown(), None);
}

#[test]
fn the_gantt_chart_under_the_cloth_shows_the_sequence_against_the_time_it_takes() {
    use broidy_desktop::gantt::{self, lasting};
    use broidy_engine::plan::Waited;
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    // Two lines in one thread, then one in another.
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    let red = (broidy_desktop::threads::basic().iter())
        .find(|thread| thread.name == "Red")
        .expect("a red among the app's own")
        .clone();
    app(&mut harness).tools.set_thread(red);
    stroke(&mut harness, &[(-30.0, 10.0), (30.0, 10.0)]);
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    let ids: Vec<ObjectId> = drawn.iter().map(|object| object.id).collect();

    // It isn't there until it's asked for: by the button in the
    // Sequence panel's head, lit from then on. The app remembers.
    assert!(!app(&mut harness).settings.gantt);
    assert!(harness.query_by_label("Close Gantt Chart").is_none());
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    in_head(&harness, "Sequence", "Gantt Chart").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.gantt);
    // It's a strip under the cloth, on the foot, from the tools to the
    // panels: its head's title at the left, the button that closes it
    // at the right. The cloth has the room that's left, over it.
    let (close, foot, tools, panel) = (
        harness.get_by_label("Close Gantt Chart").rect(),
        harness.get_by_label("Fit the hoop").rect(),
        harness.get_by_label("Select").rect(),
        harness.ctx.content_rect().right() - panels::WIDE,
    );
    let top = close.center().y - 16.0;
    assert!((foot.top() - top - gantt::TALL).abs() < 8.0, "{close:?} {foot:?}");
    assert!(
        close.right() < panel && close.right() > panel - 40.0,
        "{close:?} {panel}"
    );
    let title = (harness.query_all_by_label("Gantt Chart"))
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - close.center().y).abs() < 6.0 && rect.right() < close.left())
        .expect("the strip's title");
    assert!(
        title.left() > tools.right() && title.left() < tools.right() + 60.0,
        "{title:?}"
    );
    let raised = app(&mut harness).on_screen(pt(0.0, 0.0));
    assert!(raised.y < middle.y - 40.0 && raised.y < top, "{middle:?} {raised:?}");
    // The whole of the sewing is in its head, as the Sequence's foot
    // has it.
    let whole = (harness.query_all_by_label_contains("2 colors · 78 stitches · ~"))
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - close.center().y).abs() < 6.0);
    assert!(whole.is_some());

    // The times are the engine's: three stretches of sewing, with a
    // cut between the first two and a change of thread before the
    // third.
    let schedule = app(&mut harness).gantt.schedule().clone();
    let kinds: Vec<Waited> = schedule.waits.iter().map(|wait| wait.kind).collect();
    assert_eq!(kinds, [Waited::Cut, Waited::Change]);
    assert_eq!(schedule.stretches.len(), 3);
    // Each object has a bar, in the order they're sewn, a row under
    // the one before; begun where the wait before it ends.
    let bars: Vec<(ObjectId, egui::Rect)> = app(&mut harness).gantt.drawn().to_vec();
    assert_eq!(bars.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ids);
    let bars: Vec<egui::Rect> = bars.into_iter().map(|(_, bar)| bar).collect();
    assert!(
        bars.windows(2)
            .all(|pair| pair[0].right() < pair[1].left() && pair[0].bottom() < pair[1].top())
    );
    assert!(
        bars.iter()
            .all(|bar| bar.top() > close.bottom() && bar.bottom() < foot.top())
    );
    assert!(
        bars.iter()
            .all(|bar| bar.left() > tools.right() + 100.0 && bar.right() < panel)
    );
    // Along the line of time: as wide as its sewing is long, and as far
    // from the one before as the machine waits.
    let a_second = f64::from(bars[2].right() - bars[0].left()) / schedule.seconds;
    for (bar, stretch) in bars.iter().zip(&schedule.stretches) {
        let wide = (stretch.to - stretch.from) * a_second;
        assert!((f64::from(bar.width()) - wide).abs() < 1.0, "{bar:?} {stretch:?}");
    }
    let (cut, change) = (bars[1].left() - bars[0].right(), bars[2].left() - bars[1].right());
    assert!((f64::from(cut) - 8.0 * a_second).abs() < 1.0, "{cut}");
    assert!((f64::from(change) - 30.0 * a_second).abs() < 1.0, "{change}");
    // A bar is in its thread: navy, and red.
    let ink = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        let picture = harness.render().expect("the screen is drawn");
        picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
    };
    let (navy, red) = (ink(&mut harness, bars[0].center()), ink(&mut harness, bars[2].center()));
    assert!(navy[2] > navy[0] + 30 && red[0] > red[2] + 80, "{navy:?} {red:?}");
    // A color block has a row over its objects, with how long it takes;
    // and an object's says from when to when it's sewn.
    let blocks = [
        format!("1 · Navy · {}", lasting(schedule.stretches[1].to)),
        format!(
            "2 · Red · {}",
            lasting(schedule.stretches[2].to - schedule.stretches[2].from)
        ),
    ];
    let rows: Vec<String> = (drawn.iter().zip(&schedule.stretches))
        .map(|(object, stretch)| {
            let (from, to) = (gantt::clock(stretch.from), gantt::clock(stretch.to));
            format!("{}, {from}–{to}", object.name)
        })
        .collect();
    let down = [
        harness.get_by_label(&blocks[0]).rect(),
        harness.get_by_label(&rows[0]).rect(),
        harness.get_by_label(&rows[1]).rect(),
        harness.get_by_label(&blocks[1]).rect(),
        harness.get_by_label(&rows[2]).rect(),
    ];
    assert!(
        down.windows(2).all(|pair| pair[0].bottom() <= pair[1].top() + 0.5),
        "{down:?}"
    );
    keep(&mut harness, "gantt");

    // A row clicked picks its object on the cloth, and is lit.
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    harness.get_by_label(&rows[2]).click();
    harness.run_steps(3);
    assert_eq!(picked(&mut harness), [ids[2]]);
    assert!(ringed(&harness.get_by_label(&rows[2])) && !ringed(&harness.get_by_label(&rows[0])));
    keep(&mut harness, "gantt-picked");

    // Its top edge dragged up makes it taller, and the app remembers
    // how tall; no shorter than its least, however far it's dragged
    // down.
    let edge = egui::pos2(title.center().x + 200.0, top + 2.0);
    pull(&mut harness, edge, edge - egui::vec2(0.0, 60.0));
    let tall = app(&mut harness).settings.gantt_tall.expect("how tall it is");
    assert!((tall - gantt::TALL - 60.0).abs() < 6.0, "{tall}");
    let close = harness.get_by_label("Close Gantt Chart").rect();
    assert!((close.center().y - 16.0 - (top - 60.0)).abs() < 6.0, "{close:?}");
    let edge = egui::pos2(edge.x, close.center().y - 14.0);
    pull(&mut harness, edge, edge + egui::vec2(0.0, 400.0));
    assert_eq!(app(&mut harness).settings.gantt_tall, Some(gantt::SHORTEST));

    // Its own button closes it; the View menu shows it again, with a
    // check there while it's shown, and closes it.
    harness.get_by_label("Close Gantt Chart").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.gantt);
    assert!(harness.query_by_label("Close Gantt Chart").is_none());
    assert_eq!(app(&mut harness).on_screen(pt(0.0, 0.0)), middle);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    let (area, chart, layers) = (
        in_menu(&harness, "Embroidery Area").rect(),
        in_menu(&harness, "Gantt Chart").rect(),
        in_menu(&harness, "Layers").rect(),
    );
    assert!(area.bottom() < chart.top() && chart.bottom() < layers.top());
    assert!(!ringed(&in_menu(&harness, "Gantt Chart")));
    in_menu(&harness, "Gantt Chart").click();
    harness.run_steps(3);
    assert!(app(&mut harness).settings.gantt);
    harness.get_by_label("Close Gantt Chart");
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(ringed(&in_menu(&harness, "Gantt Chart")));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    // The system's menu does the same by its command.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Gantt, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).settings.gantt);

    // With nothing drawn, it says so.
    app(&mut harness).run(Command::New, &ctx);
    app(&mut harness).run(Command::Gantt, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).gantt.drawn().is_empty());
    keep(&mut harness, "gantt-empty");
}

#[test]
fn the_density_heatmap_shows_over_the_stitches_where_a_design_is_heavy_with_thread() {
    use broidy_desktop::heat;
    use broidy_engine::checks::DENSE;
    let mut harness = at_work(Tool::Line);
    // A line, and under it a circle that's filled: little thread on a
    // square of cloth, and a good deal.
    stroke(&mut harness, &[(-30.0, -35.0), (30.0, -35.0)]);
    app(&mut harness).tools.take(Tool::Select);
    shape(&mut harness, "circle");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    let ink = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        let picture = harness.render().expect("the screen is drawn");
        picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
    };
    let (filled, bare) = (
        app(&mut harness).on_screen(pt(0.5, 0.5)),
        app(&mut harness).on_screen(pt(40.5, 40.5)),
    );
    let before = [ink(&mut harness, filled), ink(&mut harness, bare)];
    // (Thread in the app's first color, navy: more blue than red.)
    assert!(before[0][2] > before[0][0], "{before:?}");
    assert!(!app(&mut harness).settings.look.density);
    assert_eq!(app(&mut harness).density_legend_on_screen(), None);

    // The eye in the foot turns it on, after the embroidery's area.
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    let down = ["Embroidery area", "Density heatmap", "Fabric color"].map(|name| look_row(&harness, name).rect().top());
    assert!(down[0] < down[1] && down[1] < down[2], "{down:?}");
    assert!(!ringed(&look_row(&harness, "Density heatmap")));
    look_row(&harness, "Density heatmap").click();
    harness.run_steps(2);
    assert!(ringed(&look_row(&harness, "Density heatmap")));
    assert!(app(&mut harness).settings.look.density);
    harness.get_by_label("Hide view options").click();
    harness.run_steps(3);

    // The map is the engine's: a fill has a few millimetres of thread
    // to the square, the line less, and bare cloth none.
    let (fill, line, none) = (
        app(&mut harness).density_at(pt(0.5, 0.5)),
        app(&mut harness).density_at(pt(0.5, -35.0)),
        app(&mut harness).density_at(pt(40.5, 40.5)),
    );
    assert!(
        (3.0..12.0).contains(&fill) && line > 0.0 && line < fill && none == 0.0,
        "{fill} {line}"
    );
    let (heaviest, most) = app(&mut harness).density_heaviest().expect("something's sewn");
    assert!(most >= fill && most < DENSE, "{most}");
    // It's counted a square millimetre at a time, at every quarter of
    // one: a finer map than whole millimetres make.
    assert_eq!(app(&mut harness).density_side(), Some(0.25));
    // Round the heaviest place, a ring: a dark line 16 across, over the
    // map there.
    let mark = app(&mut harness).density_mark_on_screen().expect("the mark");
    assert!((mark - app(&mut harness).on_screen(heaviest)).length() < 0.01);
    assert_eq!(app(&mut harness).density_at(heaviest), most);
    for side in [egui::vec2(8.0, 0.0), egui::vec2(-8.0, 0.0), egui::vec2(0.0, 8.0)] {
        let line = ink(&mut harness, mark + side);
        assert!(line[0] < 160 && line[1] < 160 && line[2] < 160, "{side:?} {line:?}");
    }
    // Over the fill, the cloth shows the color of that much thread, not
    // the thread's own: warm, as all the ramp is. Bare cloth is as it
    // was.
    let now = [ink(&mut harness, filled), ink(&mut harness, bare)];
    let meant = heat::ink(fill);
    assert!(now[0][0] > now[0][2] + 60, "{now:?}");
    for (channel, (seen, meant)) in now[0].iter().zip(meant.to_array()).enumerate().take(3) {
        assert!(
            (i32::from(*seen) - i32::from(meant)).abs() < 40,
            "{channel}: {now:?} {meant:?}"
        );
    }
    assert_eq!(now[1], before[1]);

    // Its legend is in the upper right corner of the cloth's room: the
    // ramp across it, from pale at its left to dark red at its right.
    let legend = app(&mut harness).density_legend_on_screen().expect("the legend");
    let room_right = harness.ctx.content_rect().right() - panels::WIDE;
    assert!((room_right - legend.right() - 12.0).abs() < 1.0, "{legend:?}");
    let bar = legend.top() + 33.0;
    let (pale, dark) = (
        ink(&mut harness, egui::pos2(legend.left() + 16.0, bar)),
        ink(&mut harness, egui::pos2(legend.right() - 16.0, bar)),
    );
    assert!(pale[1] > 200 && dark[1] < 60 && dark[0] > 150, "{pale:?} {dark:?}");
    keep(&mut harness, "density-heatmap");

    // The View menu's command takes it off again, and the legend with
    // it: the thread shows in its own color.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::DensityHeatmap, &ctx);
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.look.density);
    assert_eq!(app(&mut harness).density_legend_on_screen(), None);
    assert_eq!(app(&mut harness).density_mark_on_screen(), None);
    assert_eq!(ink(&mut harness, filled), before[0]);
}

#[test]
fn the_window_menu_has_the_window_fill_the_screen() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    // After View, in the bar of menus; and View has nothing of it.
    let (view, window) = (
        harness.get_by_label("View").rect(),
        harness.get_by_label("Window").rect(),
    );
    assert!(window.left() >= view.right() && (window.center().y - view.center().y).abs() < 1.0);
    harness.get_by_label("View").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Enter Full Screen").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    // What it has: the window made to fill the screen, with its key
    // (F11) beside it.
    harness.get_by_label("Window").click();
    harness.run_steps(2);
    in_menu(&harness, "Enter Full Screen");
    keep(&mut harness, "window-menu");
    // Chosen, it asks the window to: as its key does.
    let asked = |harness: &Harness<'_, App>| {
        let commands = harness
            .output()
            .viewport_output
            .values()
            .flat_map(|output| &output.commands);
        commands
            .filter(|command| matches!(command, egui::ViewportCommand::Fullscreen(true)))
            .count()
    };
    in_menu(&harness, "Enter Full Screen").click();
    harness.run_steps(1);
    assert_eq!(asked(&harness), 1);
    harness.run_steps(2);
    assert_eq!(asked(&harness), 0);
    harness.key_down(egui::Key::F11);
    harness.run_steps(1);
    assert_eq!(asked(&harness), 1);
    harness.key_up(egui::Key::F11);
    harness.run_steps(1);
}

use broidy_engine::model::{PhotoStitch, PhotoStyle, ReefLine};

/// A picture's file (a BMP) with light and dark in it: a dark disc,
/// lighter towards its edge, on a light ground.
fn disc_bmp(across: u32, down: u32) -> Vec<u8> {
    let row = (across as usize * 3).div_ceil(4) * 4;
    let mut file = b"BM".to_vec();
    file.extend_from_slice(&((54 + row * down as usize) as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&54u32.to_le_bytes());
    file.extend_from_slice(&40u32.to_le_bytes());
    file.extend_from_slice(&(across as i32).to_le_bytes());
    file.extend_from_slice(&(down as i32).to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&24u16.to_le_bytes());
    file.extend_from_slice(&[0; 24]);
    let (middle, reach) = ((across as f32 / 2.0, down as f32 / 2.0), across.min(down) as f32 * 0.42);
    for y in 0..down {
        for x in 0..across {
            let from = ((x as f32 - middle.0).powi(2) + (y as f32 - middle.1).powi(2)).sqrt() / reach;
            let tone = if from < 1.0 { 20.0 + 150.0 * from * from } else { 235.0 };
            file.extend_from_slice(&[tone as u8; 3]);
        }
        file.resize(file.len() + row - across as usize * 3, 0);
    }
    file
}

/// Draws until the photo being set has been sewn the way it's set, and
/// shown; how many stitches it takes.
fn photo_sewn(harness: &mut Harness<'_, App>) -> usize {
    for _ in 0..800 {
        harness.run_steps(1);
        if let Some(stitches) = app(harness).photo_stitches() {
            // (Once more, for what's said of it to be on the screen.)
            harness.run_steps(2);
            return stitches;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the photo was never sewn");
}

/// The photo placed in the design that's showing: how it's sewn.
fn photo_placed(harness: &mut Harness<'_, App>) -> (Object, PhotoStitch) {
    let objects = objects(harness);
    assert_eq!(objects.len(), 1, "the photo, and nothing else");
    let Stitch::Photo(photo) = objects[0].stitch.clone() else {
        panic!("it's sewn as a photo");
    };
    (objects[0].clone(), photo)
}

#[test]
fn a_picture_opened_from_the_gallery_is_set_in_a_window_and_placed_as_a_photo_in_a_design_of_its_own() {
    let folder = folder("photo");
    std::fs::write(folder.join("Portrait.bmp"), disc_bmp(120, 160)).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(2);
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    // The gallery opens on the embroidery alone, the picture not among
    // it, and the bar says which kinds of file those are: the designs'
    // and the machines'. What's shown is chosen from a rail of three:
    // the embroidery first, then the pictures, then all of them.
    let button = egui::accesskit::Role::Button;
    assert_eq!(app(&mut harness).gallery_mut().unwrap().count(), 6);
    harness.get_by_label("6 files");
    harness.get_by_label("Opens: SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE");
    harness.get_by_label("Rose.pes");
    assert_eq!(harness.query_all_by_label("Portrait.bmp").count(), 0);
    let rail = ["Embroidery", "Pictures", "All"].map(|name| harness.get_by_role_and_label(button, name).rect());
    assert!(
        rail.windows(2).all(|two| two[0].right() <= two[1].left() + 0.5),
        "{rail:?}"
    );
    keep(&mut harness, "gallery-embroidery-only");

    // All of them: the picture is among the embroidery, and the bar says
    // the pictures' kinds too.
    harness.get_by_role_and_label(button, "All").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).gallery_mut().unwrap().count(), 7);
    harness.get_by_label(
        "Opens: SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE · Pictures, as a photo or shapes: PNG, JPG, BMP, GIF",
    );
    harness.get_by_label("7 files");
    harness.get_by_label("Rose.pes");
    harness.get_by_label("Portrait.bmp").click();
    harness.run_steps(3);
    keep(&mut harness, "gallery-picture");

    // The pictures alone, the bar saying how many and of which kinds;
    // and the one picked out stays so while it's among them.
    harness.get_by_role_and_label(button, "Pictures").click();
    harness.run_steps(3);
    harness.get_by_label("1 file");
    harness.get_by_label("Pictures, as a photo or shapes: PNG, JPG, BMP, GIF");
    harness.get_by_role_and_label(button, "Portrait.bmp");
    assert_eq!(harness.query_all_by_label("Rose.pes").count(), 0);
    assert_eq!(
        app(&mut harness).gallery_mut().unwrap().chosen(),
        Some(folder.join("Portrait.bmp").as_path())
    );
    keep(&mut harness, "gallery-pictures-only");
    // The embroidery again: it's not among it, and nothing is picked out.
    harness.get_by_role_and_label(button, "Embroidery").click();
    harness.run_steps(3);
    harness.get_by_label("6 files");
    assert_eq!(harness.query_all_by_label("Portrait.bmp").count(), 0);
    assert_eq!(app(&mut harness).gallery_mut().unwrap().chosen(), None);
    // A folder with none of the kind shown says so.
    {
        let gallery = app(&mut harness).gallery_mut().unwrap();
        gallery.go(folder.join("Patches"));
        assert_eq!(gallery.count(), 0);
    }
    settle(&mut harness);
    harness.get_by_label("0 files");
    keep(&mut harness, "gallery-no-embroidery");
    // And the gallery opened again shows the embroidery, whatever was
    // shown when it was put away.
    harness.get_by_role_and_label(button, "Pictures").click();
    harness.run_steps(3);
    app(&mut harness).run(Command::Gallery, &ctx);
    harness.run_steps(2);
    assert!(!app(&mut harness).in_gallery());
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    assert_eq!(app(&mut harness).gallery_mut().unwrap().count(), 6);
    assert_eq!(harness.query_all_by_label("Portrait.bmp").count(), 0);
    harness.get_by_role_and_label(button, "Pictures").click();
    harness.run_steps(3);
    harness.get_by_role_and_label(button, "Portrait.bmp").click();
    harness.run_steps(3);

    // Opened, it's no design yet: it's set first in a window of its
    // own, over the gallery, which shows it sewn.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert!(app(&mut harness).setting_photo() && app(&mut harness).in_gallery());
    let rows = photo_sewn(&mut harness);
    assert!(rows > 200, "{rows}");
    // It's sewn as a photo, until it's asked for as shapes.
    harness.get_by_label("Picture");
    for name in ["Photo", "Shapes"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Button, name);
    }
    harness.get_by_role_and_label(egui::accesskit::Role::Image, "Stitched");
    // Three wide for four tall: as large as fits four fifths of the hoop.
    harness.get_by_label_contains("stitches · 60 × 80 mm");
    for name in ["Width", "Angle", "Spacing", "Contrast"] {
        slider(&harness, name);
    }
    for name in ["Flash", "Reef", "Light", "Dark", "Remove background", "Cancel", "Place"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Button, name);
    }
    assert_eq!(harness.query_all_by_label("Tolerance").count(), 0);
    keep(&mut harness, "photo-window");

    // The picture itself, beside its stitches; and its background left
    // bare, which has its tolerance to set.
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Original")
        .click();
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::accesskit::Role::Image, "Original");
    keep(&mut harness, "photo-window-original");
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Stitched")
        .click();
    harness.get_by_label("Remove background").click();
    let bare = photo_sewn(&mut harness);
    assert!(bare > 0 && bare < rows, "{bare} of {rows}");
    slider(&harness, "Tolerance");
    keep(&mut harness, "photo-window-bare");
    harness.get_by_label("Remove background").click();
    assert_eq!(photo_sewn(&mut harness), rows);

    // For dark cloth it's shown on one, in a light thread.
    harness.get_by_label("Dark").click();
    let on_dark = photo_sewn(&mut harness);
    assert!(on_dark > 200, "{on_dark}");
    keep(&mut harness, "photo-window-dark");

    // Placed, it's a design of its own called as the file is, in the
    // work area, the photo picked in the middle of the hoop: nothing of
    // it saved yet, on the dark cloth it was set for.
    harness.get_by_label("Place").click();
    harness.run_steps(4);
    assert!(!app(&mut harness).setting_photo() && !app(&mut harness).in_gallery());
    assert_eq!(app(&mut harness).document().title(), "Portrait");
    let (object, photo) = photo_placed(&mut harness);
    assert_eq!(picked(&mut harness), [object.id]);
    assert_eq!(object.thread, PhotoStitch::LIGHT_THREAD);
    assert!(photo.dark_cloth && photo.background.is_none());
    assert!(matches!(photo.style, PhotoStyle::Flash(_)));
    let bounds = object.bounds();
    assert_eq!((bounds.width(), bounds.height()), (60.0, 80.0));
    let document = app(&mut harness).document();
    assert!(document.unsaved() && document.file.is_none() && document.source.is_none());
    assert!(document.design.view.cloth.is_some());
    assert_eq!(document.stats.stitches, on_dark);
    assert_eq!(document.folder.as_deref(), Some(folder.as_path()));
    settle(&mut harness);
    keep(&mut harness, "photo-placed");
    std::fs::remove_dir_all(folder).unwrap();
}

/// A picture's file (a BMP), 240 by 160: a red disc and a blue bar on
/// white, and a thin dark line under them.
fn badge_bmp() -> Vec<u8> {
    let (across, down) = (240u32, 160u32);
    let row = (across as usize * 3).div_ceil(4) * 4;
    let mut file = b"BM".to_vec();
    file.extend_from_slice(&((54 + row * down as usize) as u32).to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&54u32.to_le_bytes());
    file.extend_from_slice(&40u32.to_le_bytes());
    file.extend_from_slice(&(across as i32).to_le_bytes());
    file.extend_from_slice(&(down as i32).to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&24u16.to_le_bytes());
    file.extend_from_slice(&[0; 24]);
    // (Its rows from the bottom one up, each color blue first.)
    for y in (0..down).rev() {
        for x in 0..across {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let color = if (x - 70.0).hypot(y - 70.0) <= 45.0 {
                [40, 30, 200]
            } else if (140.0..220.0).contains(&x) && (40.0..100.0).contains(&y) {
                [160, 60, 20]
            } else if (30.0..210.0).contains(&x) && (138.0..142.0).contains(&y) {
                [20, 20, 20]
            } else {
                [255, 255, 255]
            };
            file.extend_from_slice(&color);
        }
        file.resize(file.len() + row - across as usize * 3, 0);
    }
    file
}

/// How many of the objects are filled, how many satin columns, and how
/// many running stitches.
fn kinds(objects: &[Object]) -> (usize, usize, usize) {
    let of = |wanted: fn(&Stitch) -> bool| objects.iter().filter(|object| wanted(&object.stitch)).count();
    (
        of(|stitch| matches!(stitch, Stitch::Fill(_))),
        of(|stitch| matches!(stitch, Stitch::Satin(_))),
        of(|stitch| matches!(stitch, Stitch::Run(_))),
    )
}

/// The picture window's Shapes, which makes the picture shapes: not the
/// tool of that name down the side of the work area behind it.
fn as_shapes<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role_and_label(egui::accesskit::Role::Button, "Shapes"))
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .expect("Shapes, in the window")
}

#[test]
fn a_picture_is_made_shapes_in_the_window_and_placed_as_shapes_in_a_design_of_its_own() {
    let folder = folder("picture-shapes");
    let badge = folder.join("Badge.bmp");
    std::fs::write(&badge, badge_bmp()).unwrap();
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(2);
    open_now(&mut harness, &badge);
    let as_photo = photo_sewn(&mut harness);
    harness.get_by_label_contains("stitches · 80 × 53.3 mm");

    // Asked for as shapes, it has other things to set: in how many
    // colors, how small a shape is kept, whether what's thin is sewn as
    // lines and how wide those can be, and whether its background is
    // left bare, which it is. Under it, in how many colors it came out.
    as_shapes(&harness).click();
    let shapes = photo_sewn(&mut harness);
    assert!(
        shapes > 500 && shapes != as_photo,
        "{shapes} as shapes, {as_photo} as a photo"
    );
    harness.get_by_label_contains("stitches · 80 × 53.3 mm · 3 colors");
    for name in ["Width", "Colors", "Smallest shape", "Widest line"] {
        slider(&harness, name);
    }
    assert!(
        slider(&harness, "Colors")
            .accesskit_node()
            .label()
            .unwrap()
            .contains('6')
    );
    for name in ["Photo", "Thin parts as lines", "Remove background", "Cancel", "Place"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Button, name);
    }
    for name in ["Flash", "Reef", "Light", "Dark"] {
        assert_eq!(harness.query_all_by_label(name).count(), 0, "{name}");
    }
    assert!((harness.query_all_by_role(egui::accesskit::Role::Slider)).all(|node| {
        let label = node.accesskit_node().label().unwrap_or_default();
        !label.starts_with("Angle") && !label.starts_with("Contrast")
    }));
    harness.get_by_label_contains("Each color of the picture is a shape filled in its own thread");
    keep(&mut harness, "picture-window-shapes");

    // With its background sewn there's a color more, and more to sew.
    harness.get_by_label("Remove background").click();
    let whole = photo_sewn(&mut harness);
    assert!(whole > shapes, "{whole} with its ground, {shapes} without");
    harness.get_by_label_contains("· 4 colors");
    keep(&mut harness, "picture-window-shapes-ground");
    harness.get_by_label("Remove background").click();
    assert_eq!(photo_sewn(&mut harness), shapes);

    // With nothing sewn as a line there's no width of one to set, and
    // the thin line is filled as the others are; and in two colors, two
    // of the three are one.
    harness.get_by_label("Thin parts as lines").click();
    let filled = photo_sewn(&mut harness);
    assert!(filled != shapes, "{filled}");
    assert!((harness.query_all_by_role(egui::accesskit::Role::Slider)).all(|node| {
        !node
            .accesskit_node()
            .label()
            .unwrap_or_default()
            .starts_with("Widest line")
    }));
    harness.get_by_label("Thin parts as lines").click();
    assert_eq!(photo_sewn(&mut harness), shapes);
    slide(&mut harness, "Colors", 0.0);
    photo_sewn(&mut harness);
    harness.get_by_label_contains("· 2 colors");
    keep(&mut harness, "picture-window-shapes-two-colors");
    slide(&mut harness, "Colors", 0.3);
    assert_eq!(photo_sewn(&mut harness), shapes);
    harness.get_by_label_contains("· 3 colors");

    // The picture itself is shown as a photo's is; and as a photo again
    // it's as it was.
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Original")
        .click();
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::accesskit::Role::Image, "Original");
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Stitched")
        .click();
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Photo")
        .click();
    assert_eq!(photo_sewn(&mut harness), as_photo);
    as_shapes(&harness).click();
    assert_eq!(photo_sewn(&mut harness), shapes);

    // Placed, they're a design of their own called as the file is: the
    // disc and the bar filled, the line a satin column, each in its
    // thread, one group that's picked; and no photo, nor the picture.
    harness.get_by_label("Place").click();
    harness.run_steps(4);
    assert!(!app(&mut harness).setting_photo() && !app(&mut harness).at_home());
    assert_eq!(app(&mut harness).document().title(), "Badge");
    let placed = objects(&mut harness);
    assert_eq!((placed.len(), kinds(&placed)), (3, (2, 1, 0)));
    assert_eq!(
        picked(&mut harness),
        placed.iter().map(|object| object.id).collect::<Vec<_>>()
    );
    let group = placed[0].group.expect("they're one group");
    assert!(
        placed
            .iter()
            .all(|object| object.group == Some(group) && object.name == "Badge")
    );
    let red = placed.iter().find(|object| object.thread.r > 150).expect("the disc");
    assert!(matches!(red.stitch, Stitch::Fill(_)));
    assert!((red.bounds().width() - 30.0).abs() < 0.5, "{:?}", red.bounds());
    let document = app(&mut harness).document();
    assert!(document.unsaved() && document.file.is_none() && document.source.is_none());
    assert!(document.design.view.cloth.is_none() && document.design.images.is_empty());
    assert_eq!(document.stats.stitches, shapes);
    assert_eq!(document.folder.as_deref(), Some(folder.as_path()));
    settle(&mut harness);
    keep(&mut harness, "shapes-placed");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_photo_is_set_as_reef_in_the_window_and_back_to_flash_in_the_stitch_panel() {
    let folder = folder("reef");
    let portrait = folder.join("Portrait.bmp");
    std::fs::write(&portrait, disc_bmp(120, 160)).unwrap();
    let mut harness = harness(egui::Theme::Dark, MenuBar::Systems);
    harness.run_steps(2);
    open_now(&mut harness, &portrait);
    let rows = photo_sewn(&mut harness);

    // Reef is the other way a photo is sewn: one wandering line, with
    // its own things to set where Flash has its rows' angle.
    harness.get_by_label("Reef").click();
    let coral = photo_sewn(&mut harness);
    assert!(coral > 200 && coral != rows, "{coral} as a line, {rows} in rows");
    for name in ["Coral", "Maze"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Button, name);
    }
    for name in ["Width", "Spacing", "Detail", "Contrast"] {
        slider(&harness, name);
    }
    assert!(
        slider(&harness, "Spacing")
            .accesskit_node()
            .label()
            .unwrap()
            .contains("0.8")
    );
    assert!(
        (harness.query_all_by_role(egui::accesskit::Role::Slider)).all(|node| !node
            .accesskit_node()
            .label()
            .unwrap_or_default()
            .starts_with("Angle"))
    );
    harness.get_by_label_contains("One line of running stitch wandering over the photo");
    keep(&mut harness, "photo-window-reef");

    // Its line in long winding passages is another line.
    harness.get_by_label("Maze").click();
    let maze = photo_sewn(&mut harness);
    assert!(maze > 200, "{maze}");
    keep(&mut harness, "photo-window-reef-maze");

    // Back to Flash and to Reef again, each is as it was left.
    harness.get_by_label("Flash").click();
    assert_eq!(photo_sewn(&mut harness), rows);
    harness.get_by_label("Reef").click();
    assert_eq!(photo_sewn(&mut harness), maze);

    // Placed (with Enter), the design sews that line.
    harness.key_press(egui::Key::Enter);
    harness.run_steps(4);
    assert!(!app(&mut harness).setting_photo() && !app(&mut harness).at_home());
    let (_, photo) = photo_placed(&mut harness);
    let PhotoStyle::Reef(line) = &photo.style else {
        panic!("it's sewn as Reef");
    };
    assert_eq!((line.winding, line.spacing), (ReefLine::MAZE, 0.8));
    assert_eq!(app(&mut harness).document().stats.stitches, maze);
    keep(&mut harness, "photo-placed-reef");

    // The Stitch panel has the same Style row, and Reef's rows under
    // it: set to Flash there, the photo is sewn in rows as Flash first
    // comes, and to Reef again as Reef first comes.
    for name in ["Coral", "Maze"] {
        kind_tile(&harness, name);
    }
    slider(&harness, "Detail");
    tap(&mut harness, "Coral");
    let (_, photo) = photo_placed(&mut harness);
    assert!(matches!(&photo.style, PhotoStyle::Reef(line) if line.winding == ReefLine::CORAL));
    tap(&mut harness, "Flash");
    let (_, photo) = photo_placed(&mut harness);
    assert!(matches!(&photo.style, PhotoStyle::Flash(rows) if rows.spacing == 1.6));
    slider(&harness, "Angle");
    assert_eq!(harness.query_all_by_label("Maze").count(), 0);
    keep(&mut harness, "photo-panel-flash");
    tap(&mut harness, "Reef");
    let (_, photo) = photo_placed(&mut harness);
    assert_eq!(photo.style, PhotoStyle::Reef(ReefLine::default()));
    // (One change each, to go back over.)
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    let (_, photo) = photo_placed(&mut harness);
    assert!(matches!(photo.style, PhotoStyle::Flash(_)));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_thats_no_picture_is_said_to_be_none_and_the_window_cancelled_leaves_things_as_they_were() {
    let folder = folder("no-photo");
    let (torn, portrait) = (folder.join("Torn.png"), folder.join("Portrait.bmp"));
    std::fs::write(&torn, "not a picture").unwrap();
    std::fs::write(&portrait, disc_bmp(120, 160)).unwrap();
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, Settings::default());
    harness.run_steps(2);

    // The app started with a picture's file sets it over the start
    // screen; one that's called a picture and isn't is said not to be.
    open_now(&mut harness, &torn);
    for _ in 0..200 {
        harness.run_steps(1);
        if !app(&mut harness).setting_photo() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    harness.run_steps(2);
    assert!(!app(&mut harness).setting_photo() && app(&mut harness).at_home());
    harness.get_by_label("Couldn't open “Torn.png”");
    harness.get_by_label_contains("not a PNG, a JPEG, a BMP or a GIF");
    keep(&mut harness, "photo-refused");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);

    // Escape puts the window away, and nothing was made of the picture.
    open_now(&mut harness, &portrait);
    photo_sewn(&mut harness);
    keep(&mut harness, "photo-window-home");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(!app(&mut harness).setting_photo() && app(&mut harness).at_home());
    harness.get_by_label_contains("Draw your first embroidery");

    // From the gallery, Cancel leaves the gallery where it was.
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.gallery_folder = Some(folder.clone());
    app(&mut harness).run(Command::Gallery, &ctx);
    settle(&mut harness);
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Pictures")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Portrait.bmp").click();
    harness.key_press(egui::Key::Enter);
    photo_sewn(&mut harness);
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert!(!app(&mut harness).setting_photo() && app(&mut harness).in_gallery());
    assert_eq!(
        app(&mut harness).gallery_mut().unwrap().chosen(),
        Some(portrait.as_path())
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// The pages asked to be shown in the browser at the frame just drawn.
fn pages_asked(harness: &Harness<'_, App>) -> Vec<String> {
    (harness.output().platform_output.commands.iter())
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn notes_longer_than_the_window_is_wide_are_wrapped_inside_it() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let ctx = harness.ctx.clone();
    // Notes as a release has them: a paragraph, and points with points
    // under them, each longer than the window is wide.
    let long = "A satin can carry a figure along it: Wave, Chevron, Hearts, Leaves or Diamonds. Where the figure's \
        lines cross a stitch, the stitch is sewn in parts, so the needle holes draw the figure as grooves.";
    let body = format!(
        "{long}\n\n## New\n\n- **Patterned satins.** {long}\n  - **Size** is how long. {long}\n  - **Margin**: {long}\n- **Agents.** {long}\n\nEverything in [0.3.4](https://example.com) is in it too."
    );
    let listed = serde_json::json!([{"tag_name": format!("v{}", update::VERSION), "body": body}]).to_string();
    app(&mut harness).notes_source = update::Source::Handed(listed.into_bytes());
    app(&mut harness).run(Command::WhatsNew, &ctx);
    for _ in 0..10 {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    keep(&mut harness, "whats-new-long");
    // Every line of them is inside the window, between its heading's
    // left and its OK's right, on lines of its own under one another.
    let left = harness
        .get_by_label(&format!("What's new in Broidy {}", update::VERSION))
        .rect()
        .left();
    let right = harness.get_by_label("OK").rect().right();
    assert!(right - left <= 461.0, "{left} {right}");
    let mut lines = 0;
    for node in harness.query_all_by_label_contains("A satin can carry") {
        let said = node.accesskit_node().label().unwrap_or_default();
        lines += 1;
        let rect = node.rect();
        assert!(
            rect.left() >= left - 0.5 && rect.right() <= right + 0.5,
            "{said}: {rect:?}"
        );
        // (Wrapped: over several lines.)
        assert!(rect.height() > 40.0, "{said}: {rect:?}");
    }
    assert_eq!(lines, 5);
    // A point's words begin after its dot, further in under another's.
    let begins = |harness: &Harness<'_, App>, with: &str| harness.get_by_label_contains(with).rect().left();
    let (point, under) = (
        begins(&harness, "Patterned satins."),
        begins(&harness, "Size is how long."),
    );
    assert!(point > left + 8.0 && under > point + 12.0, "{left} {point} {under}");
}

#[test]
fn the_help_menu_says_what_the_app_is_whats_new_in_it_and_takes_a_message_to_support() {
    use broidy_desktop::help;
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    let ctx = harness.ctx.clone();
    // The last of the menus, after Window: what the app is and what's
    // new in it, a line, and a message to support.
    let (window, help_menu) = (
        harness.get_by_label("Window").rect(),
        harness.get_by_label("Help").rect(),
    );
    assert!(help_menu.left() >= window.right() && (help_menu.center().y - window.center().y).abs() < 1.0);
    harness.get_by_label("Help").click();
    harness.run_steps(2);
    // Looking for a newer version is under About here, there being no
    // menu of the app's own to have it in.
    let down: Vec<f32> = [
        "About Broidy",
        "Check for Updates…",
        "What's New in Broidy",
        "Contact Support…",
    ]
    .iter()
    .map(|name| in_menu(&harness, name).rect().top())
    .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!((down[2] - down[1] - (down[1] - down[0])).abs() < 0.5, "{down:?}");
    assert!(down[3] - down[2] > down[2] - down[1], "{down:?}");
    keep(&mut harness, "help-menu");

    // About: the app's name and version, whose it is, its thanks, and
    // the ways to its credits and its repository.
    in_menu(&harness, "About Broidy").click();
    harness.run_steps(3);
    harness.get_by_label(&format!("Version {}", update::VERSION));
    let rights = harness.get_by_label("© The Broidy authors. MIT License.").rect();
    // The thanks are under whose it is and over the buttons, a line
    // as that one is.
    let thanks = harness
        .get_by_label("With thanks to ZigZag and the people who make it.")
        .rect();
    let credits = harness.get_by_label("Credits").rect();
    assert!(thanks.top() > rights.bottom() && thanks.bottom() < credits.top());
    assert!(
        thanks.width() <= 320.0 && (thanks.height() - rights.height()).abs() < 0.5,
        "{thanks:?}"
    );
    assert!(
        (thanks.center().x - rights.center().x).abs() < 1.0,
        "{thanks:?} {rights:?}"
    );
    keep(&mut harness, "about");
    harness.get_by_label("Credits").click();
    harness.run_steps(1);
    assert_eq!(pages_asked(&harness), [help::CREDITS]);
    harness.get_by_label("GitHub").click();
    harness.run_steps(1);
    assert_eq!(pages_asked(&harness), [help::REPOSITORY]);
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("© The Broidy authors. MIT License.").is_none());

    // What's new: this version's release notes, read a line at a time.
    let listed = format!(
        r###"[{{"tag_name": "v9.9.9", "body": "Not this one."}},
            {{"tag_name": "v{}", "body": "The **first** one.\n\n## In it\n\n- draws\n  - and [sews](https://example.com)\n"}}]"###,
        update::VERSION
    );
    let read = |harness: &mut Harness<'_, App>| {
        for _ in 0..10 {
            harness.run_steps(2);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    app(&mut harness).notes_source = update::Source::Handed(listed.into_bytes());
    app(&mut harness).run(Command::WhatsNew, &ctx);
    read(&mut harness);
    harness.get_by_label(&format!("What's new in Broidy {}", update::VERSION));
    let down: Vec<f32> = ["The first one.", "In it", "draws", "and sews"]
        .iter()
        .map(|said| harness.get_by_label(said).rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(harness.query_by_label("Not this one.").is_none());
    keep(&mut harness, "whats-new");
    harness.get_by_label("All Release Notes").click();
    harness.run_steps(1);
    assert_eq!(pages_asked(&harness), [update::ALL_RELEASES]);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(harness.query_by_label("All Release Notes").is_none());
    // Where there are none to show, it says where they're read.
    app(&mut harness).notes_source = update::Source::Handed(b"[]".to_vec());
    app(&mut harness).run(Command::WhatsNew, &ctx);
    read(&mut harness);
    harness.get_by_label("This version's changes are in its release notes.");
    harness.get_by_label("All Release Notes");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("All Release Notes").is_none());

    // A message to support: what it's about and the message; nothing
    // goes on while there's no message.
    app(&mut harness).run(Command::ContactSupport, &ctx);
    harness.run_steps(3);
    harness.get_by_label("Contact Support");
    for topic in ["Bug", "Feature request", "Question", "Something else"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Button, topic);
    }
    harness.get_by_label(&format!("Goes with it: {}", help::this_app()));
    assert!(
        harness
            .get_by_label("Continue on GitHub")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Continue on GitHub").click();
    harness.run_steps(2);
    assert!(pages_asked(&harness).is_empty());
    keep(&mut harness, "contact-support");
    // Written, it goes on to the page that takes it, filled in; and
    // the window is gone.
    harness.get_by_label("Feature request").click();
    harness.run_steps(2);
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Message"))
        .expect("the field of the message")
        .click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("A hoop of 200 × 300".into()));
    harness.run_steps(2);
    assert!(
        !harness
            .get_by_label("Continue on GitHub")
            .accesskit_node()
            .is_disabled()
    );
    keep(&mut harness, "contact-support-written");
    harness.get_by_label("Continue on GitHub").click();
    harness.run_steps(1);
    assert_eq!(
        pages_asked(&harness),
        [help::issue_page(1, "A hoop of 200 × 300", &help::this_app())]
    );
    harness.run_steps(2);
    assert!(harness.query_by_label("Continue on GitHub").is_none());
    // Cancelled, nothing is asked for; and it's begun anew the next time.
    app(&mut harness).run(Command::ContactSupport, &ctx);
    harness.run_steps(3);
    harness.event(egui::Event::Text("Never mind".into()));
    harness.run_steps(2);
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert!(pages_asked(&harness).is_empty() && harness.query_by_label("Continue on GitHub").is_none());
    app(&mut harness).run(Command::ContactSupport, &ctx);
    harness.run_steps(3);
    assert!(
        harness
            .get_by_label("Continue on GitHub")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_color_table_added_from_a_file_or_put_in_their_folder_is_a_chart_of_threads() {
    // (The settings are kept in a folder of their own: the color
    // tables go in one beside them.)
    let home = std::env::temp_dir().join(format!("broidy-screens-color-tables-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("elsewhere")).unwrap();
    let settings = Settings::kept_in(home.join("settings.json"));
    let tables = settings.charts_folder().unwrap();
    assert_eq!(tables, home.join("palettes"));
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::Systems, 0.25, settings);
    harness.run_steps(3);

    // At the right of the popover's title, a plus: a color table from a
    // file, or the folder they're kept in.
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    let (plus, chart) = (
        harness.get_by_label("Add color table").rect(),
        harness.get_by_label("Thread chart").rect(),
    );
    assert!(
        (plus.right() - chart.right()).abs() < 5.0 && plus.bottom() <= chart.top() + 1.0,
        "{plus:?} {chart:?}"
    );
    harness.get_by_label("Add color table").click();
    harness.run_steps(3);
    harness.get_by_label("Import Color Table…");
    harness.get_by_label("Open Color Tables Folder");
    assert!(app(&mut harness).tools.choosing_thread());
    keep(&mut harness, "color-table-add");
    // (Escape puts both away.)
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).tools.choosing_thread());
    // No table yet: the charts are the app's own colors and the makers'.
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    harness.get_by_label("Thread chart").click();
    harness.run_steps(3);
    in_menu(&harness, "Janome");
    assert!(harness.query_by_label("My threads").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).tools.choosing_thread());

    // A GIMP palette added from its file: it's copied to the folder,
    // and is the chart browsed, by the name the file gives it.
    let file = home.join("elsewhere/Box of spools.gpl");
    let palette =
        "GIMP Palette\nName: My threads\nColumns: 4\n#\n200 30 58\tRed\t1147\n29 47 95\tNavy\t1643\n250 250 247\n";
    std::fs::write(&file, palette).unwrap();
    app(&mut harness).add_color_table(&file);
    assert_eq!(app(&mut harness).notice(), None);
    assert_eq!(app(&mut harness).settings.thread_chart(), "My threads");
    assert_eq!(
        std::fs::read_to_string(tables.join("Box of spools.gpl")).unwrap(),
        palette
    );
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    // Its threads, each by its number, or its name, or its color; and
    // it's searched as a maker's chart is.
    for thread in ["My threads 1147 Red", "My threads 1643 Navy", "My threads #FAFAF7"] {
        harness.get_by_label(thread);
    }
    assert!(harness.query_by_label("New color").is_none());
    keep(&mut harness, "color-table");
    let search = field(&harness);
    search.focus();
    search.type_text("navy");
    harness.run_steps(3);
    assert!(harness.query_by_label("My threads 1147 Red").is_none());
    harness.get_by_label("My threads 1643 Navy").click();
    harness.run_steps(3);
    // One chosen is the thread to sew with, known by its table.
    assert_eq!(app(&mut harness).tools.thread(), Color::rgb(29, 47, 95));
    assert_eq!(
        app(&mut harness).settings.recent_threads[0].title(),
        "My threads 1643 Navy"
    );

    // One put in the folder is a chart the next time the popover is
    // opened: after the app's own colors in the list, and before the
    // makers', which come under a line. (Its file's
    // name, where it gives itself none.)
    std::fs::write(tables.join("Offcuts.gpl"), "GIMP Palette\n10 20 30 Dusk\n").unwrap();
    std::fs::write(tables.join("notes.txt"), "not a table").unwrap();
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    harness.get_by_label("Thread chart").click();
    harness.run_steps(3);
    let down: Vec<f32> = ["Basic", "My threads", "Offcuts", "Anchor", "Janome"]
        .iter()
        .map(|name| in_menu(&harness, name).rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(harness.query_by_label("notes").is_none());
    keep(&mut harness, "color-table-charts");
    in_menu(&harness, "Offcuts").click();
    harness.run_steps(3);
    harness.get_by_label("Offcuts Dusk");
    // Taken out of the folder, it's gone the next time; and the chart
    // browsed is the app's own colors again.
    std::fs::remove_file(tables.join("Offcuts.gpl")).unwrap();
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.thread_chart(), "Basic");
    harness.get_by_label("New color");
    harness.get_by_label("Thread color").click();
    harness.run_steps(3);

    // What isn't a color table is said so, and isn't kept; nor is one
    // with no colors.
    let not = home.join("elsewhere/Drawing.gpl");
    std::fs::write(&not, "<svg/>").unwrap();
    app(&mut harness).add_color_table(&not);
    harness.run_steps(3);
    let (title, lines) = app(&mut harness)
        .notice()
        .map(|(t, l)| (t.to_string(), l.to_vec()))
        .unwrap();
    assert_eq!(title, "Couldn't add “Drawing.gpl”");
    assert!(lines[0].contains("GIMP palette (.gpl)"), "{lines:?}");
    assert!(!tables.join("Drawing.gpl").exists());
    keep(&mut harness, "color-table-refused");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    let bare = home.join("elsewhere/Bare.gpl");
    std::fs::write(&bare, "GIMP Palette\nName: Bare\n").unwrap();
    app(&mut harness).add_color_table(&bare);
    harness.run_steps(3);
    assert_eq!(
        app(&mut harness).notice().map(|(_, lines)| lines.to_vec()),
        Some(vec!["The color table has no colors in it.".to_string()])
    );
    assert!(!tables.join("Bare.gpl").exists());

    // The app opened again has the table that was added.
    let again = Settings::kept_in(home.join("settings.json"));
    let names: Vec<&str> = again.own_charts().iter().map(|chart| chart.name.as_str()).collect();
    assert_eq!(names, ["My threads"]);
    std::fs::remove_dir_all(home).unwrap();
}

/// What the MCP server says back to a message posted at `address`: the
/// status it's answered with, and what comes with it. The app is drawn
/// meanwhile, as it answers for its designs between one frame and the
/// next. `headers` are sent with it, each ended as a line.
fn posted(harness: &mut Harness<'_, App>, address: &str, headers: &str, message: &str) -> (String, String) {
    use std::io::{Read as _, Write as _};
    let (host, path) = (address.strip_prefix("http://").unwrap()).split_once('/').unwrap();
    let (host, path) = (host.to_string(), format!("/{path}"));
    let (headers, message) = (headers.to_string(), message.to_string());
    let asked = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(&host).unwrap();
        let long = message.len();
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: some-agent/2\r\n{headers}Content-Length: {long}\r\nConnection: close\r\n\r\n{message}"
        )
        .unwrap();
        let mut said = String::new();
        stream.read_to_string(&mut said).unwrap();
        said
    });
    while !asked.is_finished() {
        harness.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let said = asked.join().unwrap();
    let (head, body) = said.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

/// What a tool of the MCP server's says, called at `address` with
/// these arguments.
fn called(
    harness: &mut Harness<'_, App>,
    address: &str,
    tool: &str,
    arguments: serde_json::Value,
) -> serde_json::Value {
    let message = serde_json::json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    });
    let (status, body) = posted(harness, address, "", &message.to_string());
    assert_eq!(status, "HTTP/1.1 200 OK", "{body}");
    let said: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_ne!(said["result"]["isError"], true, "{said}");
    let blocks = said["result"]["content"].as_array().expect("what it says");
    let text = (blocks.iter())
        .find(|block| block["type"] == "text")
        .expect("something said");
    serde_json::from_str(text["text"].as_str().expect("text")).expect("said as JSON")
}

/// The MCP server's switch, in its window.
fn server_switch<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    (harness.query_all_by_label("MCP Server"))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
        .expect("the server's switch")
}

#[test]
fn an_agent_has_the_shapes_downloaded_here_and_adds_them_as_the_gallery_does() {
    use serde_json::json;
    let mut harness = at_work(Tool::Select);
    let catalog = Source::Handed(catalog()).load().unwrap();
    for id in ["fish", "pine-sprig"] {
        let shape = shapes::DownloadedShape::of(catalog.shape(id).unwrap());
        app(&mut harness).settings.downloaded_shapes.push(shape);
    }
    harness.get_by_label("MCP Server: Stopped").click();
    harness.run_steps(3);
    app(&mut harness).agents.listen_at(0);
    server_switch(&harness).click();
    harness.run_steps(3);
    let address = app(&mut harness).agents.address().expect("its address");

    // Listed with the ready ones, each with what it is.
    let listed = called(&mut harness, &address, "list_shapes", json!({"group": "downloaded"}));
    assert_eq!(
        listed["downloaded"],
        json!([
            {"id": "fish", "name": "Fish", "group": "animals", "kind": "outline"},
            {"id": "pine-sprig", "name": "Pine sprig", "group": "christmas", "kind": "lines", "drawn_size": 113.6},
        ])
    );

    // The sprig is its lines, sewn where they're drawn, nine tenths of
    // the hoop across (it was drawn wider): one change of the design's.
    let design = app(&mut harness).document().title();
    called(
        &mut harness,
        &address,
        "add_shape",
        json!({"design": design, "shape": {"kind": "ready", "id": "pine-sprig"}, "thread": "#3c6b72"}),
    );
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].stitch, Stitch::Manual);
    let sprig = drawn[0].path.tight_bounds();
    assert!(
        (sprig.width() - 90.0).abs() < 0.1 && sprig.center().length() < 0.1,
        "{sprig:?}"
    );
    called(&mut harness, &address, "undo", json!({"design": design}));
    harness.run_steps(3);
    assert!(objects(&mut harness).is_empty());
    server_switch(&harness).click();
    harness.run_steps(3);
}

#[test]
fn a_border_or_an_outline_an_agent_sews_is_named_as_the_apps_own_are() {
    use serde_json::json;
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "circle");
    harness.get_by_label("MCP Server: Stopped").click();
    harness.run_steps(3);
    app(&mut harness).agents.listen_at(0);
    server_switch(&harness).click();
    harness.run_steps(3);
    let address = app(&mut harness).agents.address().expect("its address");
    let design = app(&mut harness).document().title();

    // Named as one the Border tool sews is, and as a new line of the
    // stitch it's sewn in is: in the app's words.
    called(
        &mut harness,
        &address,
        "add_border",
        json!({"design": design, "ids": [id.0]}),
    );
    harness.run_steps(3);
    called(
        &mut harness,
        &address,
        "add_outline",
        json!({"design": design, "ids": [id.0]}),
    );
    harness.run_steps(3);
    let names: Vec<String> = objects(&mut harness).iter().map(|object| object.name.clone()).collect();
    assert_eq!(names, ["Fill 1", "Border 1", "Run 1"]);
    server_switch(&harness).click();
    harness.run_steps(3);
}

#[test]
fn an_agent_has_the_whole_of_a_design_its_files_and_whats_picked_through_the_app() {
    use serde_json::json;
    let folder = std::env::temp_dir().join(format!("broidy-screens-agent-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut harness = at_work(Tool::Select);
    harness.get_by_label("MCP Server: Stopped").click();
    harness.run_steps(3);
    app(&mut harness).agents.listen_at(0);
    server_switch(&harness).click();
    harness.run_steps(3);
    let address = app(&mut harness).agents.address().expect("its address");

    // What it's offered here: the whole of a design, files, what's
    // picked, and layers and groups; a file is opened, not made a
    // design in a file of its own.
    let listed = r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{}}"#;
    let (_, said) = posted(&mut harness, &address, "", listed);
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    let tools = said["result"]["tools"].as_array().expect("the tools");
    let names: Vec<&str> = tools.iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert_eq!(names.len(), 69, "{names:?}");
    for there in [
        "list_art_styles",
        "get_art_style",
        "add_drawing",
        "export",
        "add_photo",
        "redo",
        "open_design",
        "save_design",
        "get_selection",
        "select_objects",
        "list_machines",
        "combine_shapes",
        "trace_reference",
        "set_stitches",
        "measure",
        "add_layer",
        "move_to_layer",
        "group_objects",
        "ungroup_objects",
    ] {
        assert!(names.contains(&there), "{there} isn't offered");
    }
    assert!(!names.contains(&"import_design"));
    // And the window says as many.
    harness.get_by_label("Tools (69)");

    // All that a design says is kept: its name, its notes, its machine.
    let designs = called(&mut harness, &address, "list_designs", json!({}));
    let design = designs["designs"][0]["design"]
        .as_str()
        .expect("what it goes by")
        .to_string();
    let makers = called(&mut harness, &address, "list_machines", json!({}));
    let maker = makers["brands"][0]["brand"].clone();
    let machine = called(&mut harness, &address, "list_machines", json!({"brand": maker}))["machines"][0]["id"].clone();
    called(
        &mut harness,
        &address,
        "set_design",
        json!({"design": design, "notes": "for the jacket", "machine": machine}),
    );
    assert_eq!(app(&mut harness).document().design.notes, "for the jacket");
    assert_eq!(app(&mut harness).document().design.machine.as_deref(), machine.as_str());

    // Two shapes made one: one change of the design's, taken back and made again.
    let circle = |x: f64| {
        json!({
            "design": design,
            "shape": {"kind": "circle", "center": [x, 0], "radius": 10},
            "stitch": {"kind": "fill"},
            "thread": "#1d4ed8",
        })
    };
    let one = called(&mut harness, &address, "add_shape", circle(0.0))["objects"][0]["id"].clone();
    let two = called(&mut harness, &address, "add_shape", circle(8.0))["objects"][0]["id"].clone();
    // What the agent picks is picked on the screen, and what the person picks is what it's told.
    let chosen = called(
        &mut harness,
        &address,
        "select_objects",
        json!({"design": design, "ids": [two]}),
    );
    assert_eq!(chosen["selected"], json!([two]));
    harness.run_steps(2);
    assert_eq!(picked(&mut harness), [ObjectId(two.as_u64().unwrap())]);
    let star = shape(&mut harness, "star");
    let told = called(&mut harness, &address, "get_selection", json!({"design": design}));
    assert_eq!(told["selected"], json!([star.0]));
    called(
        &mut harness,
        &address,
        "combine_shapes",
        json!({"design": design, "ids": [one, two], "how": "unite"}),
    );
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    called(&mut harness, &address, "undo", json!({"design": design}));
    assert_eq!(objects(&mut harness).len(), 3);
    called(&mut harness, &address, "redo", json!({"design": design}));
    assert_eq!(objects(&mut harness).len(), 2);

    // A group and a layer an agent makes are the app's: the group is
    // picked whole on the cloth, and the layer is a folder in the Layers
    // panel, with what was put in it.
    let both: Vec<serde_json::Value> = (objects(&mut harness).iter())
        .map(|object| json!(object.id.0))
        .collect();
    let grouped = called(
        &mut harness,
        &address,
        "group_objects",
        json!({"design": design, "ids": both, "name": "Pair"}),
    );
    assert!(grouped["group"].is_u64(), "{grouped}");
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.groups.len(), 1);
    // (Its row is in the layers; a click on either of them on the cloth
    // would pick both.)
    harness.get_by_label("Pair");
    let first = ObjectId(both[0].as_u64().unwrap());
    assert_eq!(app(&mut harness).document().with_their_groups(&[first]).len(), 2);
    let layered = called(
        &mut harness,
        &address,
        "add_layer",
        json!({"design": design, "name": "Ground", "objects": [both[0]]}),
    );
    assert!(layered["layer"].is_u64(), "{layered}");
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.layers.len(), 1);
    harness.get_by_label("Ground");
    called(
        &mut harness,
        &address,
        "ungroup_objects",
        json!({"design": design, "group": grouped["group"]}),
    );
    called(
        &mut harness,
        &address,
        "remove_layer",
        json!({"design": design, "id": layered["layer"]}),
    );
    harness.run_steps(2);
    assert!(app(&mut harness).document().design.groups.is_empty());
    assert!(app(&mut harness).document().design.layers.is_empty());
    assert_eq!(objects(&mut harness).len(), 2);

    // A whole drawing an agent puts in is the app's at once: its
    // shapes on the cloth, a group by its name in the Layers panel,
    // and one change of the design's, taken back whole.
    let drawing = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60mm" height="60mm" viewBox="0 0 60 60">
        <circle id="head fill a=0" cx="30" cy="30" r="18" fill="#d9a066"/>
        <ellipse id="nose" cx="30" cy="34" rx="3" ry="2.2" fill="#3a2a20"/>
        <path id="smile run r=2 l=1.3" d="M25 40 Q30 44 35 40" fill="none" stroke="#3a2a20" stroke-width="0.5"/>
    </svg>"##;
    let drawn = called(
        &mut harness,
        &address,
        "add_drawing",
        json!({"design": design, "svg": drawing, "name": "Puppy"}),
    );
    assert_eq!(drawn["objects"].as_array().map(Vec::len), Some(3), "{drawn}");
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 5);
    assert_eq!(app(&mut harness).document().design.groups.len(), 1);
    harness.get_by_label("Puppy");
    called(&mut harness, &address, "undo", json!({"design": design}));
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    assert!(app(&mut harness).document().design.groups.is_empty());

    // Saved where it's said, its file from then on; and written for the machine.
    let file = folder.join("Badge.svg");
    let saved = called(
        &mut harness,
        &address,
        "save_design",
        json!({"design": design, "path": file}),
    );
    assert_eq!(saved["saved"], json!(file));
    assert!(file.is_file());
    assert_eq!(app(&mut harness).document().file.as_deref(), Some(file.as_path()));
    assert!(!app(&mut harness).document().unsaved());
    assert_eq!(app(&mut harness).tab_names(), ["Badge"]);
    called(
        &mut harness,
        &address,
        "set_design",
        json!({"design": design, "notes": "for the cap"}),
    );
    assert!(app(&mut harness).document().unsaved());
    called(&mut harness, &address, "save_design", json!({"design": design}));
    assert!(!app(&mut harness).document().unsaved());
    assert!(std::fs::read_to_string(&file).unwrap().contains("for the cap"));
    let pes = folder.join("Badge.pes");
    let written = called(&mut harness, &address, "export", json!({"design": design, "path": pes}));
    assert_eq!(written["written"], json!([pes]));
    assert!(std::fs::read(&pes).unwrap().starts_with(b"#PES"));

    // A file is opened as a tab beside the rest, the one showing still
    // showing; one that's open already is that one.
    let other = folder.join("Other.svg");
    std::fs::copy(&file, &other).unwrap();
    let opened = called(&mut harness, &address, "open_design", json!({"path": other}));
    harness.run_steps(2);
    assert_ne!(opened["design"], json!(design));
    assert_eq!(opened["notes"], "for the cap");
    assert_eq!(app(&mut harness).tab_names(), ["Badge", "Other"]);
    assert_eq!(app(&mut harness).current_tab(), 0);
    let again = called(&mut harness, &address, "open_design", json!({"path": other}));
    assert_eq!(again["design"], opened["design"]);
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    keep(&mut harness, "mcp-whole");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_plug_at_the_tools_end_says_how_the_mcp_server_is_and_an_agent_draws_through_it() {
    use broidy_desktop::agents::State;
    let mut harness = at_work(Tool::Select);
    // The plug stands at the end of the tools' bar, under the thread:
    // plain, while the server is off.
    let plug = harness.get_by_label("MCP Server: Stopped").rect();
    let thread = harness.get_by_label("Thread color").rect();
    assert!(plug.top() > thread.bottom() + 40.0, "{plug:?} {thread:?}");
    assert!((plug.center().x - thread.center().x).abs() < 1.0);
    assert!((760.0 - 6.0 - plug.bottom()).abs() < 1.0, "{plug:?}");
    assert_eq!(app(&mut harness).agents.state(), State::Off);
    keep(&mut harness, "mcp-off");

    // Its window: the switch, off, how the server is and what it's for;
    // and nothing of an address yet.
    harness.get_by_label("MCP Server: Stopped").click();
    harness.run_steps(3);
    assert!(app(&mut harness).agents.is_open());
    harness.get_by_label("Stopped");
    assert!(harness.query_by_label("ADDRESS").is_none());
    keep(&mut harness, "mcp-window-off");

    // Where another program listens already, it says why it couldn't
    // start, and so does the plug, in red.
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    app(&mut harness).agents.listen_at(port);
    server_switch(&harness).click();
    harness.run_steps(3);
    let why = format!("Couldn't start: port {port} is in use by another program");
    assert_eq!(
        app(&mut harness).agents.state(),
        State::Failed(why["Couldn't start: ".len()..].to_string())
    );
    harness.get_by_label(&why);
    harness.get_by_label(&format!("MCP Server: {why}"));
    assert!(app(&mut harness).settings.mcp_server);
    keep(&mut harness, "mcp-failed");
    server_switch(&harness).click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).agents.state(), State::Off);
    drop(taken);

    // Turned on, it runs: the plug says so, in green, and the window
    // gives the address, which ends in a code, and how to connect.
    app(&mut harness).agents.listen_at(0);
    server_switch(&harness).click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).agents.state(), State::Running);
    harness.get_by_label("Running");
    harness.get_by_label("MCP Server: Running");
    let address = app(&mut harness).agents.address().expect("its address");
    let code = app(&mut harness).settings.mcp_code.clone().expect("its code");
    assert!(
        address.starts_with("http://127.0.0.1:") && address.ends_with(&format!("/mcp/{code}")),
        "{address}"
    );
    assert_eq!(code.len(), 16);
    harness.get_by_label(&address);
    harness.get_by_label(&format!("claude mcp add --transport http broidy {address}"));
    keep(&mut harness, "mcp-running");
    harness.get_by_label("Codex").click();
    harness.run_steps(2);
    harness.get_by_label(&format!("codex mcp add broidy --url {address}"));
    harness.get_by_label("Antigravity").click();
    harness.run_steps(2);
    harness.get_by_label("Add this to ~/.gemini/config/mcp_config.json:");
    harness.get_by_label("Other").click();
    harness.run_steps(2);
    harness.get_by_label(&format!(
        r#"{{"mcpServers":{{"broidy":{{"type":"http","url":"{address}"}}}}}}"#
    ));
    harness.get_by_label("No agent has connected since Broidy opened.");
    harness.get_by_label("No tool calls yet.");

    // It answers only at its address, and not a page in a browser.
    let hello = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"an-agent","version":"1.2"}}}"#;
    let elsewhere = format!("{}x", address);
    assert_eq!(posted(&mut harness, &elsewhere, "", hello).0, "HTTP/1.1 404 Not Found");
    assert_eq!(
        posted(&mut harness, &address, "Origin: https://example.com\r\n", hello).0,
        "HTTP/1.1 403 Forbidden"
    );
    let (status, said) = posted(&mut harness, &address, "", hello);
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(said.contains(r#""name":"broidy""#), "{said}");
    let (status, said) = posted(
        &mut harness,
        &address,
        "",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );
    assert_eq!((status.as_str(), said.as_str()), ("HTTP/1.1 202 Accepted", ""));

    // An agent is told of the designs that are open, and draws in the
    // one in front: one change of the design's, to go back over.
    let listed = called(&mut harness, &address, "list_designs", serde_json::json!({}));
    let designs = listed["designs"].as_array().expect("the designs").clone();
    assert_eq!(designs.len(), 1, "{listed}");
    assert_eq!(designs[0]["name"], "Untitled");
    assert_eq!(designs[0]["in_front"], true);
    let design = designs[0]["design"].as_str().expect("what it goes by").to_string();
    called(
        &mut harness,
        &address,
        "add_shape",
        serde_json::json!({
            "design": design,
            "shape": {"kind": "circle", "radius": 12},
            "stitch": {"kind": "fill"},
            "thread": "#1d4ed8",
            "name": "From an agent",
        }),
    );
    harness.run_steps(2);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].name, "From an agent");
    assert!(app(&mut harness).document().unsaved() && app(&mut harness).document().can_undo());
    // (By its name too, and what the person draws is there for it.)
    shape(&mut harness, "star");
    let told = called(
        &mut harness,
        &address,
        "get_design",
        serde_json::json!({"design": "Untitled"}),
    );
    assert_eq!(told["objects"].as_array().map(Vec::len), Some(2), "{told}");
    // Undo, asked by the agent, takes back the last change, whoever
    // made it; and the person's own takes back the agent's.
    called(&mut harness, &address, "undo", serde_json::json!({"design": design}));
    assert_eq!(objects(&mut harness).len(), 1);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty());

    // A design an agent starts is a tab beside the rest, and the one
    // showing stays showing.
    called(
        &mut harness,
        &address,
        "new_design",
        serde_json::json!({"name": "Made by an agent"}),
    );
    harness.run_steps(2);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled", "Made by an agent"]);
    assert_eq!(app(&mut harness).current_tab(), 0);

    // The window says who has called and what they've done.
    harness.get_by_label("an-agent 1.2");
    harness.get_by_label("5 calls · 7 requests");
    assert_eq!(app(&mut harness).agents.clients(), ["an-agent 1.2"]);
    let calls = app(&mut harness).agents.calls();
    let tools: Vec<&str> = calls.iter().map(|call| call.tool.as_str()).collect();
    assert_eq!(tools, ["new_design", "undo", "get_design", "add_shape", "list_designs"]);
    assert_eq!(calls[3].design.as_deref(), Some("Untitled"));
    assert!(calls.iter().all(|call| !call.failed));
    keep(&mut harness, "mcp-activity");

    // Another code: asked first, and then the old address isn't
    // answered any more.
    harness.get_by_label("New Code").click();
    harness.run_steps(2);
    harness.get_by_label("Change the address's code?");
    harness.get_by_label("Change").click();
    harness.run_steps(2);
    let renewed = app(&mut harness).agents.address().expect("its address");
    assert_ne!(renewed, address);
    assert_eq!(posted(&mut harness, &address, "", hello).0, "HTTP/1.1 404 Not Found");
    assert_eq!(posted(&mut harness, &renewed, "", hello).0, "HTTP/1.1 200 OK");

    // Turned off, nothing listens there; and the plug is plain again.
    server_switch(&harness).click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).agents.state(), State::Off);
    assert!(!app(&mut harness).settings.mcp_server);
    let at = renewed
        .strip_prefix("http://")
        .unwrap()
        .split('/')
        .next()
        .unwrap()
        .to_string();
    assert!(std::net::TcpStream::connect(&at).is_err());
    harness.get_by_label("Done").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).agents.is_open());
    harness.get_by_label("MCP Server: Stopped");
}

/// A folder of this test's own, for the agents' programs to be looked
/// for in: empty, until a test puts one there.
fn programs(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("broidy-screens-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_agents_button_stands_over_the_plug_and_opens_its_panel_on_setup() {
    let folder = programs("no-agents");
    let mut harness = at_work(Tool::Select);
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    // At the end of the tools' bar, over the MCP server's plug.
    let button = harness.get_by_label("Agent").rect();
    let plug = harness.get_by_label("MCP Server: Stopped").rect();
    assert!((plug.top() - button.bottom() - 2.0).abs() < 1.0, "{button:?} {plug:?}");
    assert!((plug.center().x - button.center().x).abs() < 1.0);
    assert_eq!(button.size(), plug.size());
    assert!(!app(&mut harness).panel_shown(Panel::Assistant));
    keep(&mut harness, "agent-button");

    // Pressed, it shows the panel, floating beside it: with no agent
    // chosen yet, on Setup, which offers the three to install, the
    // guide, and everything for AI turned off.
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    assert!(app(&mut harness).panel_shown(Panel::Assistant));
    assert_eq!(app(&mut harness).settings.at("assistant"), Dock::Float);
    let title = harness.get_by_label("Choose Agent: Setup").rect();
    assert!(title.left() < 120.0 && title.top() > button.top() - 520.0, "{title:?}");
    harness.get_by_label("Set up an AI assistant");
    harness.get_by_label("It works on your design while you watch.");
    harness.get_by_label("Read the guide");
    let rows: Vec<f32> = ["Install Codex", "Install Claude Code", "Install Antigravity"]
        .map(|name| harness.get_by_label(name).rect().center().y)
        .to_vec();
    assert!(rows[0] < rows[1] && rows[1] < rows[2], "{rows:?}");
    assert!(can(&harness, "Install Codex"));
    harness.get_by_label("Turn Off AI Features");
    // (In its head, the chats there were and a new one, which has
    // nothing to leave yet; then the panel's menu and its pin.)
    assert!(!can(&harness, "New Chat"));
    harness.get_by_label("Chat History");
    keep(&mut harness, "agent-setup");

    // How each is installed from a terminal is folded until asked for.
    // (Each system is told its own way.)
    let claude = if cfg!(windows) {
        "irm https://claude.ai/install.ps1 | iex"
    } else {
        "curl -fsSL https://claude.ai/install.sh | bash"
    };
    assert!(harness.query_by_label(claude).is_none());
    harness.get_by_label("Install from a terminal instead").click();
    harness.run_steps(3);
    harness.get_by_label(claude);
    harness.get_by_label("Check Again");
    keep(&mut harness, "agent-setup-terminal");

    // The agents, offered where the panel's title would be.
    harness.get_by_label("Choose Agent: Setup").click();
    harness.run_steps(3);
    let offered: Vec<f32> = ["Setup", "Codex", "Claude Code", "Antigravity"]
        .map(|name| in_menu(&harness, name).rect().center().y)
        .to_vec();
    assert!(offered.windows(2).all(|pair| pair[0] < pair[1]), "{offered:?}");
    keep(&mut harness, "agent-menu");
    // One that isn't installed, chosen, is still to install: Setup stays.
    in_menu(&harness, "Codex").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.assistant.as_deref(), Some("codex"));
    harness.get_by_label("Choose Agent: Setup");
    harness.get_by_label("Install Codex");

    // Pressed again, the button closes the panel.
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).panel_shown(Panel::Assistant));
    assert!(harness.query_by_label("Set up an AI assistant").is_none());
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(unix)]
#[test]
fn an_agent_asked_from_the_panel_draws_on_the_cloth_through_the_apps_server() {
    use broidy_desktop::agents::State;
    use broidy_desktop::assistant::Line;
    use std::os::unix::fs::PermissionsExt as _;
    // A program that stands for Claude Code: it says it's signed in,
    // and, asked something, calls a tool of the server it's told of
    // and prints what Claude Code would.
    let folder = programs("an-agent");
    let program = folder.join("claude");
    let script = r##"#!/bin/sh
if [ "$1" = "auth" ]; then echo '{"loggedIn": true}'; exit 0; fi
url=""; again=""
while [ $# -gt 0 ]; do
  case "$1" in
    --mcp-config) url=$(printf '%s' "$2" | sed 's/.*"url":"\([^"]*\)".*/\1/'); shift;;
    --resume) again="$2"; shift;;
  esac
  shift
done
asked=$(cat)
echo '{"type":"system","subtype":"init","session_id":"s-1"}'
if [ -n "$again" ]; then
  echo '{"type":"assistant","message":{"content":[{"type":"text","text":"Going on with '"$again"': '"$asked"'"}]}}'
  echo '{"type":"result","subtype":"success","is_error":false,"num_turns":1,"duration_ms":400,"result":"","session_id":"s-1"}'
  exit 0
fi
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"On it."},{"type":"tool_use","id":"t1","name":"mcp__broidy__add_shape","input":{"design":"Untitled"}}]}}'
curl -s -X POST -H 'Content-Type: application/json' -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"add_shape","arguments":{"design":"Untitled","shape":{"kind":"circle","radius":12},"stitch":{"kind":"fill"},"thread":"#1d4ed8","name":"From the panel"}}}' "$url" > /dev/null
echo '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","is_error":false,"content":"ok"}]}}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"A circle, as asked."}]}}'
echo '{"type":"result","subtype":"success","is_error":false,"num_turns":2,"duration_ms":1500,"result":"","session_id":"s-1"}'
"##;
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut harness = at_work(Tool::Select);
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    app(&mut harness).agents.listen_at(0);
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    // Setup says which are installed: that one is there to use.
    harness.get_by_label("Install Codex");
    harness.get_by_label("Use Claude Code").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.assistant.as_deref(), Some("claude"));
    harness.get_by_label("Choose Agent: Claude Code");
    harness.get_by_label("Ask Claude Code for a design, or a change to this one. It works on the canvas as you watch.");
    assert!(!can(&harness, "Send"));
    keep(&mut harness, "agent-chat-empty");

    // What's written is sent: the agent is started with the app's
    // server, which runs for it though it's off in the settings, and
    // what it does there is on the cloth.
    let wait = |harness: &mut Harness<'_, App>| {
        for _ in 0..2000 {
            harness.run_steps(1);
            if !app(harness).panels.assistant.glance().0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        harness.run_steps(2);
        assert!(!app(harness).panels.assistant.glance().0, "the agent is still at it");
    };
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("A circle");
    harness.run_steps(2);
    assert!(can(&harness, "Send"));
    harness.get_by_label("Send").click();
    wait(&mut harness);
    assert_eq!(app(&mut harness).agents.state(), State::Running);
    assert!(!app(&mut harness).settings.mcp_server);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 1, "{:?}", app(&mut harness).panels.assistant.lines());
    assert_eq!(drawn[0].name, "From the panel");
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[0], Line::You("A circle".into()));
    assert_eq!(lines[1], Line::Said("On it.".into()));
    assert!(
        matches!(&lines[2], Line::Step { tool, failed: None, running: false, .. } if tool == "add_shape"),
        "{lines:?}"
    );
    assert_eq!(lines[3], Line::Said("A circle, as asked.".into()));
    assert_eq!(lines[4], Line::Done("2 turns · 2 s".into()));
    // It's all there to read: the step as one line, to unfold.
    harness.get_by_label("A circle");
    harness.get_by_label("A circle, as asked.");
    harness.get_by_label("Done · 2 turns · 2 s");
    harness.get_by_label("Show: 1 step · Drawing").click();
    harness.run_steps(2);
    harness.get_by_label("Hide: 1 step · Drawing");
    keep(&mut harness, "agent-chat");

    // The next message goes on with the same conversation, sent with Enter.
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("Bigger");
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    wait(&mut harness);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(
        lines[5..7],
        [
            Line::You("Bigger".into()),
            Line::Said("Going on with s-1: Bigger".into())
        ]
    );

    // What there is to ask for by a name is listed by its button, over
    // the field: one pressed is written there, a slash before it, for
    // what's wanted to be written after.
    let check = "/check, What would sew badly, found and put right";
    let design = "/design, A new design, from what you describe";
    assert!(harness.query_by_label(design).is_none());
    harness.get_by_label("What You Can Ask For").click();
    harness.run_steps(3);
    harness.get_by_label(check);
    keep(&mut harness, "agent-requests");
    harness.get_by_label(design).click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).panels.assistant.draft(), "/design ");
    assert!(harness.query_by_label(check).is_none());
    // A slash written lists them too, those that begin as what's
    // written after it; Enter writes the first of them out, and then
    // sends it: shown as it was written, and asked of the agent in full.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("/ex");
    harness.run_steps(3);
    harness.get_by_label("/explain, What the design holds: size, stitches, threads, time");
    harness.get_by_label("/export, A machine's file of the design");
    assert!(harness.query_by_label(check).is_none());
    keep(&mut harness, "agent-requests-typed");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("/che");
    harness.run_steps(3);
    harness.get_by_label(check);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).panels.assistant.draft(), "/check ");
    assert_eq!(app(&mut harness).panels.assistant.lines().len(), 8);
    harness.key_press(egui::Key::Enter);
    wait(&mut harness);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(lines[8], Line::You("/check".into()));
    assert_eq!(
        lines[9],
        Line::Said("Going on with s-1: Check this design and put right what would sew badly.".into())
    );

    // A new chat leaves it, and the agent begins again.
    assert!(can(&harness, "New Chat"));
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    assert!(app(&mut harness).panels.assistant.lines().is_empty());
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("Another");
    harness.run_steps(2);
    harness.get_by_label("Send").click();
    wait(&mut harness);
    assert_eq!(
        app(&mut harness).panels.assistant.lines()[1],
        Line::Said("On it.".into())
    );
    assert_eq!(objects(&mut harness).len(), 2);
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(unix)]
#[test]
fn the_bar_under_the_agents_field_attaches_pictures_and_chooses_the_model_and_the_effort() {
    use broidy_desktop::assistant::Line;
    use std::os::unix::fs::PermissionsExt as _;
    // A program that stands for Claude Code: it keeps what it was
    // started with and what it was asked beside itself, and says how
    // much of what its model holds the conversation takes up.
    let folder = programs("agents-bar");
    let program = folder.join("claude");
    let script = r##"#!/bin/sh
if [ "$1" = "auth" ]; then echo '{"loggedIn": true}'; exit 0; fi
here=$(dirname "$0")
echo "$@" > "$here/started-with"
cat > "$here/asked"
echo '{"type":"system","subtype":"init","session_id":"s-1"}'
echo '{"type":"assistant","message":{"model":"claude-stand-in","usage":{"input_tokens":1000,"cache_creation_input_tokens":20000,"cache_read_input_tokens":28000,"output_tokens":1000},"content":[{"type":"text","text":"Seen."}]}}'
echo '{"type":"result","subtype":"success","is_error":false,"num_turns":1,"duration_ms":400,"result":"","session_id":"s-1","modelUsage":{"claude-stand-in":{"contextWindow":200000}}}'
"##;
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    // A picture, and a file that's called one and isn't.
    let sketch = folder.join("sketch.bmp");
    std::fs::write(&sketch, bmp(60, 30, [220, 30, 30])).unwrap();
    let notes = folder.join("notes.png");
    std::fs::write(&notes, "not a picture").unwrap();
    let other = folder.join("other.bmp");
    std::fs::write(&other, bmp(20, 20, [30, 30, 220])).unwrap();

    let mut harness = at_work(Tool::Select);
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    app(&mut harness).agents.listen_at(0);
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    harness.get_by_label("Use Claude Code").click();
    harness.run_steps(3);

    // Under the field, a bar: a picture to attach and what there is to
    // ask for at its left; the model and the effort, then the button
    // that sends, at its right. Nothing of the conversation's size
    // before the agent has said it.
    let field = harness.get_by_label("Prompt").rect();
    let bar: Vec<egui::Rect> = [
        "Attach a Picture",
        "What You Can Ask For",
        "Model and Effort: Default",
        "Send",
    ]
    .map(|name| harness.get_by_label(name).rect())
    .to_vec();
    assert!(
        bar.iter().all(|button| button.top() >= field.bottom()),
        "{field:?} {bar:?}"
    );
    assert!(
        bar.iter()
            .all(|button| (button.center().y - bar[0].center().y).abs() < 1.0),
        "{bar:?}"
    );
    assert!(
        bar.windows(2).all(|pair| pair[0].right() <= pair[1].left() + 1.0),
        "{bar:?}"
    );
    assert!(bar[2].left() - bar[1].right() > 40.0, "{bar:?}");
    assert!(harness.query_by_label_contains("Conversation Size").is_none());
    keep(&mut harness, "agent-bar");

    // The model and the effort: each listed, the agent's own first;
    // what's chosen is said by the button and kept for that agent.
    harness.get_by_label("Model and Effort: Default").click();
    harness.run_steps(3);
    let listed: Vec<f32> = [
        "Fable",
        "Opus",
        "Sonnet",
        "Haiku",
        "Low",
        "Medium",
        "High",
        "Extra High",
        "Max",
    ]
    .map(|name| in_menu(&harness, name).rect().center().y)
    .to_vec();
    assert!(listed.windows(2).all(|pair| pair[0] < pair[1]), "{listed:?}");
    keep(&mut harness, "agent-bar-models");
    in_menu(&harness, "Sonnet").click();
    harness.run_steps(3);
    harness.get_by_label("Model and Effort: Sonnet").click();
    harness.run_steps(3);
    in_menu(&harness, "High").click();
    harness.run_steps(3);
    harness.get_by_label("Model and Effort: Sonnet · High");
    let settings = &app(&mut harness).settings;
    assert_eq!(
        settings.assistant_models.get("claude").map(String::as_str),
        Some("sonnet")
    );
    assert_eq!(
        settings.assistant_efforts.get("claude").map(String::as_str),
        Some("high")
    );

    // Pictures attached are named over the field, each with a button
    // that takes it off again.
    for file in [&sketch, &other, &notes] {
        app(&mut harness).panels.assistant.attach(file.clone());
    }
    harness.run_steps(3);
    let chip = harness.get_by_label("Remove sketch.bmp").rect();
    let field = harness.get_by_label("Prompt").rect();
    assert!(chip.bottom() <= field.top() + 1.0, "{chip:?} {field:?}");
    // (Two to a row, each within the panel.)
    let (second, third) = (
        harness.get_by_label("Remove other.bmp").rect(),
        harness.get_by_label("Remove notes.png").rect(),
    );
    assert!(
        (second.center().y - chip.center().y).abs() < 1.0 && second.left() > chip.right(),
        "{chip:?} {second:?}"
    );
    assert!(
        third.top() >= chip.bottom() && third.right() <= field.right(),
        "{chip:?} {third:?} {field:?}"
    );
    assert!(third.bottom() <= field.top() + 1.0, "{third:?} {field:?}");
    keep(&mut harness, "agent-bar-attached");
    harness.get_by_label("Remove other.bmp").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Remove other.bmp").is_none());
    assert_eq!(
        app(&mut harness).panels.assistant.attached(),
        [sketch.clone(), notes.clone()]
    );

    // Sent, they're laid on the design that's showing before the
    // agent is asked, which is told where they are; one that couldn't
    // be is said. The agent is started on the model and at the effort
    // chosen.
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness.get_by_label("Prompt").type_text("Draw over it");
    harness.run_steps(2);
    harness.get_by_label("Send").click();
    for _ in 0..2000 {
        harness.run_steps(1);
        if !app(&mut harness).panels.assistant.glance().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run_steps(2);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[0], Line::You("Draw over it".into()));
    assert!(
        matches!(&lines[1], Line::Error(why) if why.starts_with("“notes.png” couldn't be attached: ")),
        "{lines:?}"
    );
    assert_eq!(lines[2], Line::Info("Attached: sketch".into()));
    assert_eq!(lines[3], Line::Said("Seen.".into()));
    assert!(app(&mut harness).panels.assistant.attached().is_empty());
    assert!(harness.query_by_label("Remove sketch.bmp").is_none());
    let design = app(&mut harness).document().design.clone();
    assert_eq!(design.references.len(), 1);
    assert_eq!(design.reference_name(design.references[0].id), "sketch");
    let asked = std::fs::read_to_string(folder.join("asked")).unwrap();
    assert!(asked.starts_with("Draw over it\n\n[Attached by the person"), "{asked}");
    let reference = format!("as reference {}, to draw over.", design.references[0].id.0);
    assert!(
        asked.contains("the picture \"sketch\" is laid on the design ") && asked.contains(&reference),
        "{asked}"
    );
    assert!(
        asked.contains("`references: true`") && !asked.contains("notes"),
        "{asked}"
    );
    let started = std::fs::read_to_string(folder.join("started-with")).unwrap();
    assert!(started.contains("--model sonnet --effort high"), "{started}");

    // What the agent said of the conversation's size is a ring in the
    // bar, after what there is to ask for.
    let ring = harness
        .get_by_label("Conversation Size: 25% of what the agent holds at once is taken up: 50,000 of 200,000 tokens")
        .rect();
    let lists = harness.get_by_label("What You Can Ask For").rect();
    let chip = harness.get_by_label("Model and Effort: Sonnet · High").rect();
    assert!(
        lists.right() <= ring.left() && ring.right() <= chip.left(),
        "{lists:?} {ring:?} {chip:?}"
    );
    keep(&mut harness, "agent-bar-used");

    // Laying the picture was one change, to go back over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).document().design.references.is_empty());

    // A new chat has no size yet.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Conversation Size").is_none());
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(unix)]
#[test]
fn an_issue_in_the_list_is_given_to_the_agent_thats_set_up_to_fix() {
    use broidy_desktop::assistant::Line;
    use std::os::unix::fs::PermissionsExt as _;
    // A program that stands for Claude Code: it keeps what it was
    // asked beside itself, and takes its time answering.
    let folder = programs("agent-fixes");
    let program = folder.join("claude");
    let script = r##"#!/bin/sh
if [ "$1" = "auth" ]; then echo '{"loggedIn": true}'; exit 0; fi
here=$(dirname "$0")
cat > "$here/asked"
echo '{"type":"system","subtype":"init","session_id":"s-1"}'
while [ ! -e "$here/go" ]; do sleep 0.02; done
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"Put right."}]}}'
echo '{"type":"result","subtype":"success","is_error":false,"num_turns":1,"duration_ms":400,"result":"","session_id":"s-1"}'
"##;
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    // A scrap of thread that won't hold, and a line past the hoop's edge.
    let mut harness = at_work(Tool::Line);
    stroke(&mut harness, &[(-30.0, -10.0), (30.0, -10.0)]);
    stroke(&mut harness, &[(0.0, 30.0), (1.2, 30.0)]);
    stroke(&mut harness, &[(30.0, 10.0), (60.0, 10.0)]);
    checked(&mut harness);
    let drawn = objects(&mut harness);
    let fix = "Fix with Claude Code";

    // With no agent set up, the list is as it is without one: nothing
    // to ask with.
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    app(&mut harness).agents.listen_at(0);
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    harness.get_by_label("Thread too short to hold");
    assert!(harness.query_by_label(fix).is_none());
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    // With one set up, each issue has a button at its right that asks
    // it to put that one right, before the arrow of one about a layer.
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    harness.get_by_label("Use Claude Code").click();
    harness.run_steps(3);
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).panel_shown(Panel::Assistant));
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    let rows = [
        harness.get_by_label("Past the hoop's edge").rect(),
        harness.get_by_label("Thread too short to hold").rect(),
    ];
    let buttons: Vec<egui::Rect> = harness.query_all_by_label(fix).map(|button| button.rect()).collect();
    assert_eq!(buttons.len(), 2);
    for (row, button) in rows.iter().zip(&buttons) {
        assert!(
            row.contains_rect(*button) && button.center().x > row.center().x + 120.0,
            "{row:?} {button:?}"
        );
        assert!((button.center().y - row.center().y).abs() < 1.0);
    }
    assert!(buttons.iter().all(|button| can_at(&harness, fix, *button)));
    keep(&mut harness, "issues-agent");

    // Pressed, the list is put away, the layer it's about is picked,
    // the Agent panel is shown, and the agent is asked: what's wrong
    // as the list says it, of which object of which design.
    harness
        .query_all_by_label(fix)
        .find(|button| button.rect() == buttons[1])
        .unwrap()
        .click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Done").is_none());
    assert_eq!(picked(&mut harness), [drawn[1].id]);
    assert!(app(&mut harness).panel_shown(Panel::Assistant));
    for _ in 0..500 {
        harness.run_steps(1);
        if folder.join("asked").exists() && !std::fs::read_to_string(folder.join("asked")).unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    assert_eq!(
        lines[0],
        Line::You(format!(
            "Fix this issue: Thread too short to hold (2 · {})",
            drawn[1].name
        ))
    );
    let asked = std::fs::read_to_string(folder.join("asked")).unwrap();
    let detail = app(&mut harness).document().issues()[1].detail();
    assert!(
        asked.starts_with("Fix this issue, which Broidy's checks found in the design design-"),
        "{asked}"
    );
    assert!(
        asked.contains(&format!("Thread too short to hold. {detail}")),
        "{asked}"
    );
    let about = format!(
        "It's about the object {} (\"{}\"), number 2 in the sewing order",
        drawn[1].id.0, drawn[1].name
    );
    assert!(asked.contains(&about) && asked.contains("check_design"), "{asked}");

    // While the agent is at work there's no asking it for another.
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    let buttons: Vec<egui::Rect> = harness.query_all_by_label(fix).map(|button| button.rect()).collect();
    assert_eq!(buttons.len(), 2);
    assert!(buttons.iter().all(|button| !can_at(&harness, fix, *button)));
    keep(&mut harness, "issues-agent-at-work");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    std::fs::write(folder.join("go"), "").unwrap();
    for _ in 0..2000 {
        harness.run_steps(1);
        if !app(&mut harness).panels.assistant.glance().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run_steps(2);
    assert_eq!(
        app(&mut harness).panels.assistant.lines()[1],
        Line::Said("Put right.".into())
    );

    // One about the design as a whole is asked the same way, of no object.
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    let first = harness.query_all_by_label(fix).next().unwrap().rect();
    assert!(can_at(&harness, fix, first));
    harness.query_all_by_label(fix).next().unwrap().click();
    harness.run_steps(3);
    for _ in 0..2000 {
        harness.run_steps(1);
        if !app(&mut harness).panels.assistant.glance().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let asked = std::fs::read_to_string(folder.join("asked")).unwrap();
    assert!(
        asked.contains("Past the hoop's edge. ") && asked.contains("It's about the design as a whole."),
        "{asked}"
    );
    assert_eq!(
        app(&mut harness).panels.assistant.lines()[3],
        Line::You("Fix this issue: Past the hoop's edge".into())
    );

    // With the AI features off, the list has no such button.
    app(&mut harness).settings.turns_ai(true);
    harness.get_by_label("Issues").click();
    harness.run_steps(3);
    harness.get_by_label("Past the hoop's edge");
    assert!(harness.query_by_label(fix).is_none());
    let _ = std::fs::remove_dir_all(folder);
}

/// Whether the button called so at a place can be pressed.
#[cfg(unix)]
fn can_at(harness: &Harness<'_, App>, name: &str, at: egui::Rect) -> bool {
    let button = (harness.query_all_by_label(name))
        .find(|button| button.rect() == at)
        .expect("the button there");
    !button.accesskit_node().is_disabled()
}

#[test]
fn ai_features_turned_off_are_put_away_until_the_view_menu_shows_the_agent_again() {
    let folder = programs("ai-off");
    let mut harness = at_work(Tool::Select);
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    harness.get_by_label("Turn Off AI Features").click();
    harness.run_steps(3);
    // Off: the panel is closed, its button and the plug are gone from
    // the tools' bar, and it's said how they come back.
    assert!(app(&mut harness).settings.ai_off);
    assert!(!app(&mut harness).panel_shown(Panel::Assistant));
    assert!(!app(&mut harness).settings.mcp_server);
    assert_eq!(
        app(&mut harness).notice().map(|(title, _)| title.to_string()),
        Some("AI features are off".to_string())
    );
    keep(&mut harness, "agent-off");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Agent").is_none());
    assert!(harness.query_by_label("MCP Server: Stopped").is_none());
    assert!(harness.query_by_label("Set up an AI assistant").is_none());
    harness.get_by_label("Thread color");

    // View › Agent turns them on again, and shows the panel.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Panel(Panel::Assistant), &ctx);
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.ai_off);
    assert!(app(&mut harness).panel_shown(Panel::Assistant));
    harness.get_by_label("Agent");
    harness.get_by_label("MCP Server: Stopped");
    harness.get_by_label("Set up an AI assistant");
    let _ = std::fs::remove_dir_all(folder);
}

/// One of the real agents, asked from the panel for a shape: run by
/// hand, with the agent named in `BROIDY_REAL_AGENT` (claude, codex or
/// antigravity) installed and signed in on this computer. It's that
/// account's to spend.
#[test]
#[ignore = "runs a real agent, on its account"]
fn a_real_agent_asked_from_the_panel_draws_on_the_cloth() {
    use broidy_desktop::assistant::Line;
    let key = std::env::var("BROIDY_REAL_AGENT").expect("BROIDY_REAL_AGENT names the agent");
    let folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap()).collect();
    let mut harness = at_work(Tool::Select);
    app(&mut harness).panels.assistant.look_in(&folders);
    app(&mut harness).agents.listen_at(0);
    app(&mut harness).settings.assistant = Some(key);
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    harness.get_by_label("Prompt").click();
    harness.run_steps(2);
    harness
        .get_by_label("Prompt")
        .type_text("Add one small red filled circle, 20 mm across, in the middle.");
    harness.run_steps(2);
    harness.get_by_label("Send").click();
    for _ in 0..60_000 {
        harness.run_steps(1);
        if !app(&mut harness).panels.assistant.glance().0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run_steps(3);
    let lines = app(&mut harness).panels.assistant.lines().to_vec();
    println!("{lines:#?}");
    keep(&mut harness, "agent-real");
    assert!(matches!(lines.last(), Some(Line::Done(_))), "{lines:?}");
    assert!(!objects(&mut harness).is_empty(), "{lines:?}");
}

#[test]
fn the_eye_shows_a_line_round_the_embroiderys_area() {
    let mut harness = at_work(Tool::Select);
    shape(&mut harness, "circle");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    let ink = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        let picture = harness.render().expect("the screen is drawn");
        picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
    };
    // All the design sews is what the foot says the size of: where
    // that is on the screen. Its corner is bare cloth, a circle's.
    let sewn = app(&mut harness).document().stats.bounds;
    let area = app(&mut harness).sewn_area_on_screen().expect("something's sewn");
    let corner = app(&mut harness).on_screen(sewn.min);
    assert!((area.min - corner).length() < 0.01, "{area:?} {corner:?}");
    assert!((area.max - app(&mut harness).on_screen(sewn.max)).length() < 0.01);
    // (And where the tag with its size will be, on the line over that corner.)
    let marks = [
        corner + egui::vec2(3.0, 0.0),
        area.right_bottom() - egui::vec2(0.0, 3.0),
        corner + egui::vec2(2.5, -9.0),
    ];
    let bare = marks.map(|mark| ink(&mut harness, mark));
    assert!(!app(&mut harness).settings.look.sewing_area);

    // The eye in the foot turns it on, after the sewing order: a
    // dashed line goes round it.
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    assert!(!ringed(&look_row(&harness, "Embroidery area")));
    let down = ["Sewing order", "Embroidery area", "Fabric color"].map(|name| look_row(&harness, name).rect().top());
    assert!(down[0] < down[1] && down[1] < down[2], "{down:?}");
    look_row(&harness, "Embroidery area").click();
    harness.run_steps(2);
    assert!(ringed(&look_row(&harness, "Embroidery area")));
    assert!(app(&mut harness).settings.look.sewing_area);
    keep(&mut harness, "look-embroidery-area");
    harness.get_by_label("Hide view options").click();
    harness.run_steps(3);
    for (mark, bare) in marks.iter().zip(bare) {
        let now = ink(&mut harness, *mark);
        // (A color of its own: not the accent's, which what's picked has.)
        assert!(
            now != bare && now[0] > now[1] + 100 && now[0] > now[2],
            "{now:?} {bare:?}"
        );
    }
    keep(&mut harness, "embroidery-area");

    // It follows the design: with nothing sewn there's none, and
    // turned off the cloth is as it was.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).sewn_area_on_screen().is_none());
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(3);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    harness.get_by_label("Show view options").click();
    harness.run_steps(3);
    look_row(&harness, "Embroidery area").click();
    harness.run_steps(2);
    harness.get_by_label("Hide view options").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).settings.look.sewing_area);
    assert_eq!(marks.map(|mark| ink(&mut harness, mark)), bare);
}

#[test]
fn the_agent_panel_is_made_wider_and_narrower_by_its_sides() {
    let folder = programs("agent-wide");
    let mut harness = at_work(Tool::Select);
    app(&mut harness)
        .panels
        .assistant
        .look_in(std::slice::from_ref(&folder));
    harness.get_by_label("Agent").click();
    harness.run_steps(3);
    // As wide as the others, until a side is taken: its pin is 8 from
    // its right, and the arrow that folds it 8 from its left.
    let sides = |harness: &Harness<'_, App>| {
        let title = harness.get_by_label("Choose Agent: Setup").rect();
        let pin = (harness.query_all_by_label("Pin"))
            .map(|pin| pin.rect())
            .find(|pin| (pin.center().y - title.center().y).abs() < 14.0 && pin.left() < 700.0)
            .expect("the agent's pin");
        let fold = harness.get_by_label("Collapse Agent").rect();
        (fold.left() - 8.0, pin.right() + 8.0, title.center().y)
    };
    let (left, right, head) = sides(&harness);
    assert!((right - left - panels::WIDE).abs() < 0.5, "{left} {right}");
    assert_eq!(app(&mut harness).settings.floating("assistant").wide, None);

    // Over a side, the pointer says the panel is made wider there.
    let on_right = egui::pos2(right - 1.5, head + 120.0);
    harness.hover_at(on_right);
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeHorizontal
    );
    // Its right side dragged out makes it wider, its left staying.
    pull(&mut harness, on_right, on_right + egui::vec2(140.0, 0.0));
    let (now_left, now_right, _) = sides(&harness);
    assert!(
        (now_left - left).abs() < 0.5 && (now_right - right - 140.0).abs() < 0.5,
        "{now_left} {now_right}"
    );
    let kept = app(&mut harness).settings.floating("assistant");
    assert!(
        (kept.wide.expect("how wide it was made") - 440.0).abs() < 0.5,
        "{kept:?}"
    );
    // (The agents' rows have the room: whose each is, whole.)
    keep(&mut harness, "agent-wider");

    // Its left side dragged in makes it narrower, its right staying;
    // and no narrower than the others are.
    let on_left = egui::pos2(left + 1.5, head + 120.0);
    harness.hover_at(on_left);
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeHorizontal
    );
    pull(&mut harness, on_left, on_left + egui::vec2(60.0, 0.0));
    let (now_left, now_right, _) = sides(&harness);
    assert!(
        (now_left - left - 60.0).abs() < 0.5 && (now_right - right - 140.0).abs() < 0.5,
        "{now_left} {now_right}"
    );
    let from = egui::pos2(now_left + 1.5, head + 120.0);
    pull(&mut harness, from, from + egui::vec2(400.0, 0.0));
    let (now_left, now_right, _) = sides(&harness);
    assert!(
        (now_right - now_left - panels::WIDE).abs() < 0.5,
        "{now_left} {now_right}"
    );
    assert!((now_right - right - 140.0).abs() < 0.5);
    let kept = app(&mut harness).settings.floating("assistant");
    assert_eq!(kept.wide, Some(panels::WIDE));

    // The others stay as wide as they are: a side of theirs isn't held.
    assert!(!Panel::Layers.widens() && Panel::Assistant.widens());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn an_agent_at_work_shows_on_the_cloth_where_its_just_changed_the_design() {
    use serde_json::json;
    let mut harness = at_work(Tool::Select);
    let ctx = harness.ctx.clone();
    {
        let app = app(&mut harness);
        app.agents.listen_at(0);
        app.agents.lend(&mut app.settings);
    }
    harness.run_steps(2);
    let address = app(&mut harness).agents.address().expect("the server's address");
    // With no agent at it, nothing shows.
    assert_eq!(app(&mut harness).agent_shown(&ctx), None);

    // A call that reads says so over the whole hoop, for a moment.
    called(&mut harness, &address, "list_designs", json!({}));
    harness.run_steps(1);
    let hoop = egui::Rect::from_min_max(
        app(&mut harness).on_screen(pt(-50.0, -50.0)),
        app(&mut harness).on_screen(pt(50.0, 50.0)),
    );
    let (area, doing) = app(&mut harness).agent_shown(&ctx).expect("the agent at work");
    assert_eq!(doing, "Reading");
    assert!(
        (area.min - hoop.min).length() < 0.5 && (area.max - hoop.max).length() < 0.5,
        "{area:?}"
    );

    // One that draws shows round what it drew, a little out from it,
    // and says it's drawing.
    called(
        &mut harness,
        &address,
        "add_shape",
        json!({
            "design": "Untitled",
            "shape": {"kind": "circle", "radius": 12},
            "stitch": {"kind": "fill"},
            "thread": "#1d4ed8",
        }),
    );
    harness.run_steps(1);
    let drawn = objects(&mut harness)[0].bounds();
    let round = egui::Rect::from_min_max(
        app(&mut harness).on_screen(drawn.min),
        app(&mut harness).on_screen(drawn.max),
    )
    .expand(6.0);
    let (area, doing) = app(&mut harness).agent_shown(&ctx).expect("the agent at work");
    assert_eq!(doing, "Drawing");
    assert!(
        (area.min - round.min).length() < 0.5 && (area.max - round.max).length() < 0.5,
        "{area:?} {round:?}"
    );
    // (Its line and its tag are in a color of their own: on the line's
    // corner, and in the tag hung under it.)
    let picture = harness.render().expect("the screen is drawn");
    let ink = |at: egui::Pos2| picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0;
    let violet = |ink: [u8; 4]| ink[2] > 200 && ink[2] > ink[0] + 60 && ink[0] > ink[1];
    let tag = ink(area.left_bottom() + egui::vec2(2.0, 8.0));
    assert!(violet(tag), "{tag:?}");
    keep(&mut harness, "agent-at-work");

    // It moves while it's shown, and is gone a moment after.
    let before = harness.render().expect("the screen is drawn").into_raw();
    harness.run_steps(1);
    assert!(app(&mut harness).agent_shown(&ctx).is_some());
    assert!(harness.render().expect("the screen is drawn").into_raw() != before);
    harness.run_steps(12);
    assert_eq!(app(&mut harness).agent_shown(&ctx), None);

    // One that takes something away shows where it was.
    let id = objects(&mut harness)[0].id;
    called(
        &mut harness,
        &address,
        "remove_objects",
        json!({"design": "Untitled", "ids": [id]}),
    );
    harness.run_steps(1);
    assert!(objects(&mut harness).is_empty());
    let (area, doing) = app(&mut harness).agent_shown(&ctx).expect("the agent at work");
    assert_eq!(doing, "Removing");
    assert!(
        (area.min - round.min).length() < 0.5 && (area.max - round.max).length() < 0.5,
        "{area:?} {round:?}"
    );
}

#[test]
fn a_texts_layer_opens_to_its_letters_each_with_what_the_thread_does_after_it() {
    use broidy_engine::model::{LetterLink, Link};
    // A text, with the layers shown alone down the side.
    let mut harness = at_lettering();
    tap_lettering(&mut harness, "Add to Design");
    word(&mut harness, &["Bom"]);
    leave_words(&mut harness);
    let id = picked(&mut harness)[0];
    app(&mut harness).tools.take(Tool::Select);
    app(&mut harness).settings.closes_panel(Panel::Lettering.name(), true);
    app(&mut harness).settings.closes_panel(Panel::Layers.name(), false);
    harness.run_steps(3);
    let links = |harness: &mut Harness<'_, App>| set_of(harness, 0).links;
    let runs = |harness: &mut Harness<'_, App>| app(harness).document().plan.runs().count();
    let tap = |harness: &mut Harness<'_, App>, name: &str| {
        harness.get_by_label(name).click();
        harness.run_steps(3);
    };

    // Its row has the arrow that lists its letters under it: none
    // listed until it's pressed, then a row each, as they stand, every
    // one but the last with what the thread does after it.
    assert!(harness.query_by_label("After letter 1").is_none());
    tap(&mut harness, "Show the Letters of Bom");
    for letter in ["B", "o", "m"] {
        assert!(harness.query_by_label(letter).is_some(), "{letter}");
    }
    assert!(harness.query_by_label("After letter 2").is_some());
    assert!(harness.query_by_label("After letter 3").is_none());
    assert!(harness.query_by_label("Hide the Letters of Bom").is_some());
    keep(&mut harness, "letters-under-a-text");

    // The button's menu: left to Broidy until something's said.
    assert!(links(&mut harness).is_empty());
    tap(&mut harness, "After letter 1");
    let ways = ["Automatic", "Trim After", "Jump to Next", "Run to Next"];
    let chosen = |harness: &Harness<'_, App>| ways.map(|way| ringed(&harness.get_by_label(way)));
    assert_eq!(chosen(&harness), [true, false, false, false]);
    keep(&mut harness, "letters-after-menu");
    // One chosen is what the thread does there from then on, where the
    // two letters now stand, and the others are put away.
    tap(&mut harness, "Run to Next");
    assert!(harness.query_by_label("Run to Next").is_none());
    let said = links(&mut harness);
    assert!(
        matches!(
            said[..],
            [LetterLink {
                after: 0,
                how: Link::Run,
                gate: Some(_)
            }]
        ),
        "{said:?}"
    );
    tap(&mut harness, "After letter 1");
    assert_eq!(chosen(&harness), [false, false, false, true]);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    // Sewn along from each letter to the next, and then cut after the
    // first: one more length of thread than there was.
    tap(&mut harness, "After letter 2");
    tap(&mut harness, "Run to Next");
    let along = runs(&mut harness);
    tap(&mut harness, "After letter 1");
    tap(&mut harness, "Trim After");
    assert_eq!(runs(&mut harness), along + 1);
    let hows = |harness: &mut Harness<'_, App>| -> Vec<(usize, Link)> {
        links(harness).iter().map(|link| (link.after, link.how)).collect()
    };
    assert_eq!(hows(&mut harness), [(0, Link::Trim), (1, Link::Run)]);
    // (It's a text still, with the words it had.)
    assert_eq!(set_of(&mut harness, 0).text, "Bom");
    keep(&mut harness, "letters-linked");
    // Each is a change, gone back over; and left to Broidy again,
    // nothing's said of it any more.
    undo(&mut harness);
    assert_eq!(hows(&mut harness), [(0, Link::Run), (1, Link::Run)]);
    tap(&mut harness, "After letter 2");
    tap(&mut harness, "Automatic");
    assert_eq!(hows(&mut harness), [(0, Link::Run)]);

    // A click on a letter's row picks its text.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert!(picked(&mut harness).is_empty());
    tap(&mut harness, "o");
    assert_eq!(picked(&mut harness), [id]);
    // While the text is locked, what its thread does stays as it is.
    tap(&mut harness, "Lock Bom");
    tap(&mut harness, "After letter 1");
    assert!(harness.query_by_label("Trim After").is_none());
    tap(&mut harness, "Unlock Bom");
    // And the arrow puts the letters away again.
    tap(&mut harness, "Hide the Letters of Bom");
    assert!(harness.query_by_label("After letter 1").is_none());
    assert!(harness.query_by_label("Show the Letters of Bom").is_some());
}

use broidy_desktop::settings::Appearance;
use broidy_desktop::settings_window::Section;

/// What's called so in the Settings window, or in what it has open
/// over it: right of the window's left edge and under its top, from
/// the top down.
fn in_settings<'a>(harness: &'a Harness<'_, App>, name: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let title = (harness.query_all_by_label("Settings"))
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the Settings window")
        .rect();
    let mut found: Vec<_> = (harness.query_all_by_label(name))
        .filter(|node| {
            let at = node.rect();
            at.left() > title.left() - 30.0 && at.left() < title.left() + 740.0 && at.top() > title.top() - 30.0
        })
        .collect();
    found.sort_by(|one, other| one.rect().top().total_cmp(&other.rect().top()));
    found
}

/// Presses what's called so in the Settings window: the highest of
/// them, scrolled to if it's out of sight.
fn tap_settings(harness: &mut Harness<'_, App>, name: &str) {
    if let Some(node) = in_settings(harness, name).first() {
        node.scroll_to_me();
    }
    harness.run_steps(4);
    {
        let found = in_settings(harness, name);
        found.first().unwrap_or_else(|| panic!("{name} in Settings")).click();
    }
    harness.run_steps(3);
}

/// The field of the Settings window that's told by this name.
fn settings_field<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("the field of the {name}"))
}

/// Types in a field of the Settings window, in place of what's there,
/// and leaves the keys in it.
fn type_setting(harness: &mut Harness<'_, App>, name: &str, typed: &str) {
    settings_field(harness, name).scroll_to_me();
    harness.run_steps(4);
    settings_field(harness, name).click();
    harness.run_steps(3);
    harness.event(egui::Event::Text(typed.into()));
    harness.run_steps(3);
}

#[test]
fn settings_open_from_the_edit_menu_by_their_keys_and_from_the_start_screen() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), None);
    // At the foot of Edit, under the rest.
    harness.get_by_label("Edit").click();
    harness.run_steps(2);
    let (ungroup, settings) = (
        in_menu(&harness, "Ungroup").rect(),
        in_menu(&harness, "Settings…").rect(),
    );
    assert!(settings.top() > ungroup.bottom(), "{settings:?} {ungroup:?}");
    in_menu(&harness, "Settings…").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::General));

    // Down its left, its four parts in their order, the first showing.
    let names = ["General", "Appearance", "Agent", "Machines"];
    let down: Vec<egui::Rect> = (names.iter())
        .map(|name| in_settings(&harness, name)[0].rect())
        .collect();
    assert!(
        down.windows(2).all(|two| two[0].bottom() <= two[1].top() + 0.5),
        "{down:?}"
    );
    assert!(down.iter().all(|at| (at.left() - down[0].left()).abs() < 0.5));
    let done = in_settings(&harness, "Done")[0].rect();
    assert!(done.left() > down[0].right() && done.top() > down[3].bottom());
    keep(&mut harness, "settings-general");
    // One clicked is the one showing, and the only one marked.
    for (name, section) in names.iter().zip(Section::ALL) {
        tap_settings(&mut harness, name);
        assert_eq!(app(&mut harness).settings_shown(), Some(section));
        for other in names {
            assert_eq!(ringed(&in_settings(&harness, other)[0]), other == *name, "{other}");
        }
        keep(&mut harness, &format!("settings-{}", name.to_lowercase()));
    }

    // Done puts it away; its keys bring it back, at its first part; and
    // so does Escape put it away.
    tap_settings(&mut harness, "Done");
    assert_eq!(app(&mut harness).settings_shown(), None);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::General));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), None);

    // The system's menu asks for it by its command.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Settings, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::General));
}

#[test]
fn the_start_screen_has_a_button_for_the_settings() {
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::Systems, Settings::default());
    harness.run_steps(3);
    // In its bar along the top, at the right.
    let gear = harness.get_by_label("Settings").rect();
    assert!(gear.left() > 1180.0 * 0.75 && gear.bottom() < 52.0, "{gear:?}");
    harness.get_by_label("Settings").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::General));
    assert_eq!(in_settings(&harness, "Machines").len(), 1);
    keep(&mut harness, "settings-at-home");
    tap_settings(&mut harness, "Done");
    assert_eq!(app(&mut harness).settings_shown(), None);
}

#[test]
fn the_general_settings_choose_the_language_the_unit_and_the_looking_for_updates() {
    let mut harness = at_work(Tool::Select);
    app(&mut harness).show_settings(Section::General);
    harness.run_steps(3);

    // The unit sizes are shown in: the foot's, chosen here too.
    assert_eq!(app(&mut harness).settings.unit, Unit::Millimeters);
    tap_settings(&mut harness, "Unit: Millimeters (mm)");
    assert!(ringed(&in_settings(&harness, "Millimeters (mm)")[0]));
    keep(&mut harness, "settings-units");
    tap_settings(&mut harness, "Inches (in)");
    assert_eq!(app(&mut harness).settings.unit, Unit::Inches);
    assert_eq!(in_settings(&harness, "Unit: Inches (in)").len(), 1);
    assert!(
        in_settings(&harness, "Millimeters (mm)").is_empty(),
        "the list has gone"
    );

    // The language: the computer's, until one is chosen; the app is
    // told to say everything again.
    assert_eq!(app(&mut harness).settings.language, None);
    assert!(!app(&mut harness).speaks_anew());
    tap_settings(&mut harness, "Language: Same as the Computer");
    assert!(ringed(&in_settings(&harness, "Same as the Computer")[0]));
    // (Each language the app speaks, by what it's called in itself.)
    let spoken = [
        "Deutsch",
        "English",
        "Español",
        "Français",
        "Italiano",
        "Nederlands",
        "Polski",
        "Português (Brasil)",
        "Türkçe",
    ];
    let mut tops = Vec::new();
    for language in spoken {
        let found = in_settings(&harness, language);
        assert_eq!(found.len(), 1, "{language}");
        tops.push(found[0].rect().top());
    }
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    keep(&mut harness, "settings-languages");
    tap_settings(&mut harness, "English");
    assert_eq!(app(&mut harness).settings.language.as_deref(), Some("en"));
    assert_eq!(in_settings(&harness, "Language: English").len(), 1);
    assert!(app(&mut harness).speaks_anew() && !app(&mut harness).speaks_anew());

    // A newer version is looked for as the app opens, until it's
    // switched off.
    let name = "Check for updates when Broidy opens";
    assert!(ringed(&in_settings(&harness, name)[0]));
    tap_settings(&mut harness, name);
    assert!(app(&mut harness).settings.updates_unasked);
    assert!(!ringed(&in_settings(&harness, name)[0]));
    tap_settings(&mut harness, name);
    assert!(!app(&mut harness).settings.updates_unasked);

    // And it's looked for now: what's found is said over the window.
    let listed = format!(
        r#"[{{"tag_name": "v{}", "draft": false, "prerelease": false}}]"#,
        update::VERSION
    );
    app(&mut harness).notes_source = update::Source::Handed(listed.into_bytes());
    assert_eq!(in_settings(&harness, &format!("Version {}", update::VERSION)).len(), 0);
    tap_settings(&mut harness, "Check Now");
    for _ in 0..10 {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.get_by_label("Broidy is up to date");
    keep(&mut harness, "settings-check-now");
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    assert_eq!(app(&mut harness).updates.asked(), None);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::General));
}

#[test]
fn the_appearance_settings_choose_the_theme_the_interface_size_and_what_the_cloth_shows() {
    let mut harness = at_work(Tool::Select);
    app(&mut harness).show_settings(Section::Appearance);
    harness.run_steps(3);
    let theme = |harness: &Harness<'_, App>| harness.ctx.options(|options| options.theme_preference);

    // As the computer is, until it's light or dark whatever that is.
    assert_eq!(app(&mut harness).settings.appearance, Appearance::System);
    assert!(ringed(&in_settings(&harness, "System")[0]));
    tap_settings(&mut harness, "Dark");
    assert_eq!(app(&mut harness).settings.appearance, Appearance::Dark);
    assert_eq!(theme(&harness), egui::ThemePreference::Dark);
    assert_eq!(harness.ctx.theme(), egui::Theme::Dark);
    assert!(ringed(&in_settings(&harness, "Dark")[0]) && !ringed(&in_settings(&harness, "System")[0]));
    keep(&mut harness, "settings-dark");
    tap_settings(&mut harness, "Light");
    assert_eq!(app(&mut harness).settings.appearance, Appearance::Light);
    assert_eq!(harness.ctx.theme(), egui::Theme::Light);
    tap_settings(&mut harness, "System");
    assert_eq!(theme(&harness), egui::ThemePreference::System);

    // Everything in the window is drawn larger, or smaller, at once.
    assert_eq!(app(&mut harness).settings.interface_size(), 100);
    assert!(ringed(&in_settings(&harness, "100%")[0]));
    let wide = in_settings(&harness, "Done")[0].rect().width();
    tap_settings(&mut harness, "125%");
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.interface_size(), 125);
    assert!((harness.ctx.zoom_factor() - 1.25).abs() < 0.001);
    assert!(ringed(&in_settings(&harness, "125%")[0]));
    // (A point is more of the screen: the window has fewer of them.)
    assert!((harness.ctx.content_rect().width() - 1180.0 / 1.25).abs() < 1.0);
    assert!((in_settings(&harness, "Done")[0].rect().width() - wide).abs() < 0.5);
    keep(&mut harness, "settings-larger");
    tap_settings(&mut harness, "90%");
    harness.run_steps(3);
    assert!((harness.ctx.zoom_factor() - 0.9).abs() < 0.001);
    tap_settings(&mut harness, "100%");
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.interface_size, None);
    assert!((harness.ctx.zoom_factor() - 1.0).abs() < 0.001);

    // What the cloth shows, as the eye in the foot has it: the rulers
    // at first, and nothing else.
    let look = |harness: &mut Harness<'_, App>| {
        let app = app(harness);
        let look = app.settings.look;
        [
            app.rulers_shown(),
            look.needle_points,
            look.jumps,
            look.realistic_thread,
            look.sewing_order,
            look.sewing_area,
        ]
    };
    let names = [
        "Rulers",
        "Needle Points",
        "Jump Stitches",
        "Realistic Thread",
        "Sewing Order",
        "Embroidery Area",
    ];
    assert_eq!(look(&mut harness), [true, false, false, false, false, false]);
    for (at, name) in names.iter().enumerate() {
        let was = look(&mut harness);
        assert_eq!(ringed(&in_settings(&harness, name)[0]), was[at], "{name}");
        tap_settings(&mut harness, name);
        let mut now = was;
        now[at] = !was[at];
        assert_eq!(look(&mut harness), now, "{name}");
        assert_eq!(ringed(&in_settings(&harness, name)[0]), now[at], "{name}");
    }
    assert_eq!(look(&mut harness), [false, true, true, true, true, true]);
    keep(&mut harness, "settings-cloth");
}

#[test]
fn the_agent_settings_turn_the_ai_features_choose_the_agent_and_run_the_server() {
    use broidy_desktop::agents::State;
    let mut harness = at_work(Tool::Select);
    app(&mut harness).show_settings(Section::Agent);
    harness.run_steps(3);
    let buttons = |harness: &Harness<'_, App>, name: &str| {
        (harness.query_all_by_label(name))
            .filter(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
            .count()
    };

    // The agent the Agent panel talks to: none, until one's chosen.
    assert_eq!(app(&mut harness).settings.assistant, None);
    tap_settings(&mut harness, "Agent panel's agent: None chosen");
    let offered: Vec<f32> = ["Codex", "Claude Code", "Antigravity"]
        .iter()
        .map(|name| in_settings(&harness, name)[0].rect().top())
        .collect();
    assert!(offered.windows(2).all(|two| two[0] < two[1]), "{offered:?}");
    assert!(!ringed(&in_settings(&harness, "Claude Code")[0]));
    keep(&mut harness, "settings-agents");
    tap_settings(&mut harness, "Claude Code");
    assert_eq!(app(&mut harness).settings.assistant.as_deref(), Some("claude"));
    assert_eq!(in_settings(&harness, "Agent panel's agent: Claude Code").len(), 1);

    // The MCP server: off, and nothing of an address; switched on, it
    // runs, as it will when the app next opens, and its address is
    // there to copy.
    let name = "Run when Broidy opens";
    assert!(!ringed(&in_settings(&harness, name)[0]));
    assert_eq!(in_settings(&harness, "Stopped").len(), 1);
    assert!(in_settings(&harness, "Copy").is_empty());
    app(&mut harness).agents.listen_at(0);
    tap_settings(&mut harness, name);
    assert_eq!(app(&mut harness).agents.state(), State::Running);
    assert!(app(&mut harness).settings.mcp_server);
    assert!(ringed(&in_settings(&harness, name)[0]));
    assert_eq!(in_settings(&harness, "Running").len(), 1);
    let address = app(&mut harness).agents.address().expect("its address");
    assert_eq!(in_settings(&harness, &address).len(), 1);
    keep(&mut harness, "settings-server-running");
    tap_settings(&mut harness, "Copy");
    assert_eq!(in_settings(&harness, "Copied").len(), 1);
    tap_settings(&mut harness, name);
    assert_eq!(app(&mut harness).agents.state(), State::Off);
    assert!(!app(&mut harness).settings.mcp_server);
    assert!(in_settings(&harness, &address).is_empty());

    // The AI features switched off: the server stops, the agent's
    // button and the plug leave the tools' bar, and the window has the
    // switch alone, with nothing said over it.
    app(&mut harness).agents.listen_at(0);
    tap_settings(&mut harness, name);
    assert_eq!(app(&mut harness).agents.state(), State::Running);
    assert_eq!(buttons(&harness, "Agent"), 2, "the part, and the tools' button");
    assert!(ringed(&in_settings(&harness, "AI features")[0]));
    tap_settings(&mut harness, "AI features");
    assert!(app(&mut harness).settings.ai_off);
    assert_eq!(app(&mut harness).agents.state(), State::Off);
    assert!(!app(&mut harness).settings.mcp_server);
    assert!(app(&mut harness).notice().is_none());
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::Agent));
    assert!(!ringed(&in_settings(&harness, "AI features")[0]));
    assert!(in_settings(&harness, name).is_empty());
    assert!(in_settings(&harness, "Agent panel's agent: Claude Code").is_empty());
    assert!(in_settings(&harness, "Connect an Agent…").is_empty());
    assert_eq!(buttons(&harness, "Agent"), 1);
    assert!(harness.query_by_label("MCP Server: Stopped").is_none());
    keep(&mut harness, "settings-ai-off");
    // On again, they're all back, the agent chosen still.
    tap_settings(&mut harness, "AI features");
    assert!(!app(&mut harness).settings.ai_off);
    assert_eq!(buttons(&harness, "Agent"), 2);
    assert_eq!(in_settings(&harness, "Agent panel's agent: Claude Code").len(), 1);
    harness.get_by_label("MCP Server: Stopped");

    // How an agent is given the server is the server's own window's to
    // say: it's shown in place of this one.
    assert!(!app(&mut harness).agents.is_open());
    tap_settings(&mut harness, "Connect an Agent…");
    assert_eq!(app(&mut harness).settings_shown(), None);
    assert!(app(&mut harness).agents.is_open());
}

#[test]
fn the_machines_settings_say_what_new_designs_are_for_and_keep_machines_of_ones_own() {
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    app(&mut harness).show_settings(Section::Machines);
    harness.run_steps(3);
    let own = |harness: &mut Harness<'_, App>| app(harness).settings.own_machines.clone();
    // (What the list over the window offers: under the box it hangs
    // from, not the rows of the window's own list, further left.)
    let offered = |harness: &Harness<'_, App>, name: &str| {
        let boxed = (harness.query_all_by_role(egui::accesskit::Role::Button))
            .find(|node| {
                (node.accesskit_node().label()).is_some_and(|label| label.starts_with("New designs are for: "))
            })
            .expect("the box of what new designs are for")
            .rect();
        (harness.query_all_by_label(name))
            .find(|node| node.rect().left() > boxed.left() - 20.0)
            .map(|node| node.rect().center())
    };
    let choose = |harness: &mut Harness<'_, App>, name: &str| {
        let at = offered(harness, name).unwrap_or_else(|| panic!("{name} offered"));
        harness.hover_at(at);
        harness.run_steps(1);
        harness.drag_at(at);
        harness.run_steps(1);
        harness.drop_at(at);
        harness.run_steps(3);
    };

    // New designs are for any machine, and there are none of one's own.
    assert_eq!(app(&mut harness).settings.machine, None);
    assert_eq!(in_settings(&harness, "New designs are for: Any machine").len(), 1);
    assert_eq!(
        in_settings(&harness, "None yet. Make one, or copy one of the list to change it.").len(),
        1
    );
    keep(&mut harness, "settings-machines");

    // A new one is listed, picked, and under the list to change: called
    // My Machine, with the hoop of the design showing, writing DST.
    tap_settings(&mut harness, "New Machine");
    let made = own(&mut harness);
    assert_eq!(made.len(), 1);
    assert_eq!(
        (made[0].id.as_str(), made[0].name.as_str(), made[0].format.as_deref()),
        ("own-my-machine", "My Machine", Some("dst"))
    );
    assert_eq!((&made[0].hoops, made[0].min_stitch), (&vec![[100.0, 100.0]], None));
    assert!(ringed(&in_settings(&harness, "My Machine")[0]));
    assert_eq!(
        settings_field(&harness, "Name").accesskit_node().value().as_deref(),
        Some("My Machine")
    );
    keep(&mut harness, "settings-machine-new");

    // Its name, typed, is its name as it's typed; what it goes by in a
    // design stays.
    type_setting(&mut harness, "Name", "Garage Pfaff");
    assert_eq!(own(&mut harness)[0].name, "Garage Pfaff");
    assert_eq!(own(&mut harness)[0].id, "own-my-machine");
    assert_eq!(in_settings(&harness, "Garage Pfaff").len(), 1);
    // Its hoop's sides, typed in the unit sizes are shown in.
    type_setting(&mut harness, "Hoop width 1", "130");
    type_setting(&mut harness, "Hoop height 1", "180,5");
    assert_eq!(own(&mut harness)[0].hoops, [[130.0, 180.5]]);
    // (Escape, while something's typed, leaves the field: the window
    // stays.)
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), Some(Section::Machines));
    // Another hoop is as the last, to be typed otherwise; moved up,
    // it's the one a design starts in; and any but the last is removed.
    assert!(in_settings(&harness, "Remove Hoop 1").is_empty(), "the only one stays");
    tap_settings(&mut harness, "Add Hoop");
    assert_eq!(own(&mut harness)[0].hoops, [[130.0, 180.5], [130.0, 180.5]]);
    type_setting(&mut harness, "Hoop width 2", "260");
    type_setting(&mut harness, "Hoop height 2", "200");
    assert_eq!(own(&mut harness)[0].hoops, [[130.0, 180.5], [260.0, 200.0]]);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    keep(&mut harness, "settings-machine-hoops");
    tap_settings(&mut harness, "Move Up 2");
    assert_eq!(own(&mut harness)[0].hoops, [[260.0, 200.0], [130.0, 180.5]]);
    assert_eq!(
        settings_field(&harness, "Hoop width 1")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("260")
    );
    tap_settings(&mut harness, "Remove Hoop 1");
    assert_eq!(own(&mut harness)[0].hoops, [[130.0, 180.5]]);
    // The file it reads, and its shortest stitch: none, with nothing
    // typed.
    tap_settings(&mut harness, "File it reads: DST");
    assert!(ringed(&in_settings(&harness, "DST")[0]));
    tap_settings(&mut harness, "PES");
    assert_eq!(own(&mut harness)[0].format.as_deref(), Some("pes"));
    tap_settings(&mut harness, "File it reads: PES");
    tap_settings(&mut harness, "Not said");
    assert_eq!(own(&mut harness)[0].format, None);
    tap_settings(&mut harness, "File it reads: Not said");
    tap_settings(&mut harness, "JEF");
    type_setting(&mut harness, "Shortest stitch", "0,4");
    assert_eq!(own(&mut harness)[0].min_stitch, Some(0.4));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    keep(&mut harness, "settings-machine-set");

    // It's offered for new designs, before the makers', under a name
    // of its own; chosen, a new design is for it: in its hoop, with its
    // shortest stitch.
    tap_settings(&mut harness, "New designs are for: Any machine");
    assert!(offered(&harness, "My machines").is_some() && offered(&harness, "Brother").is_some());
    keep(&mut harness, "settings-machines-offered");
    choose(&mut harness, "Garage Pfaff");
    assert_eq!(app(&mut harness).settings.machine.as_deref(), Some("own-my-machine"));
    assert_eq!(in_settings(&harness, "New designs are for: Garage Pfaff").len(), 1);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    {
        let app = app(&mut harness);
        let design = &app.document().design;
        assert_eq!(design.machine.as_deref(), Some("own-my-machine"));
        assert_eq!(design.hoop, Hoop::new(130.0, 180.5));
        assert_eq!(design.settings.min_stitch, 0.4);
        let machine = broidy_desktop::machines::of(&app.settings.own_machines, design).expect("the design's machine");
        assert_eq!(
            (machine.name.as_str(), machine.format),
            ("Garage Pfaff", Some(Format::Jef))
        );
    }

    // Another of it, by the button on its line, is its copy: picked,
    // with all it has.
    tap_settings(&mut harness, "Duplicate Garage Pfaff");
    let two = own(&mut harness);
    assert_eq!(two.len(), 2);
    assert_eq!(
        (two[1].id.as_str(), two[1].name.as_str()),
        ("own-garage-pfaff-copy", "Garage Pfaff copy")
    );
    assert_eq!(
        (&two[1].hoops, two[1].format.as_deref(), two[1].min_stitch),
        (&two[0].hoops, Some("jef"), Some(0.4))
    );
    assert!(
        ringed(&in_settings(&harness, "Garage Pfaff copy")[0]) && !ringed(&in_settings(&harness, "Garage Pfaff")[0])
    );
    // One of the list is copied to change: its hoops, its file and its
    // shortest stitch, under its name with "copy" after it.
    tap_settings(&mut harness, "Copy a Listed Machine…");
    machine_search(&harness).click();
    harness.run_steps(2);
    harness.event(egui::Event::Text("memory craft 550".into()));
    harness.run_steps(3);
    {
        let found = harness.get_by_label("Janome Memory Craft 550E").rect().center();
        harness.hover_at(found);
        harness.run_steps(1);
        harness.drag_at(found);
        harness.run_steps(1);
        harness.drop_at(found);
        harness.run_steps(3);
    }
    let three = own(&mut harness);
    assert_eq!(three.len(), 3);
    let listed = machines::find("janome-550e").unwrap();
    assert_eq!(three[2].name, "Janome Memory Craft 550E copy");
    assert_eq!(three[2].hoops.len(), listed.hoops.len());
    assert_eq!(three[2].hoops[0], [200.0, 360.0]);
    assert_eq!(
        (three[2].format.as_deref(), three[2].min_stitch),
        (Some("jef"), listed.min_stitch)
    );
    keep(&mut harness, "settings-machines-three");

    // A line clicked picks its machine to change; clicked again, it's
    // put away.
    tap_settings(&mut harness, "Garage Pfaff");
    assert!(ringed(&in_settings(&harness, "Garage Pfaff")[0]));
    assert_eq!(
        settings_field(&harness, "Name").accesskit_node().value().as_deref(),
        Some("Garage Pfaff")
    );
    tap_settings(&mut harness, "Garage Pfaff");
    assert!(!ringed(&in_settings(&harness, "Garage Pfaff")[0]));
    let named = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .filter(|node| node.accesskit_node().label().as_deref() == Some("Name"))
        .count();
    assert_eq!(named, 0, "nothing to change");

    // Deleted, it's gone from the list; and new designs, which were
    // for it, are for any machine again. The design made for it keeps
    // its hoop.
    tap_settings(&mut harness, "Delete Garage Pfaff");
    let left = own(&mut harness);
    assert_eq!(left.len(), 2);
    assert!(left.iter().all(|machine| machine.name != "Garage Pfaff"));
    assert_eq!(app(&mut harness).settings.machine, None);
    assert_eq!(in_settings(&harness, "New designs are for: Any machine").len(), 1);
    assert_eq!(app(&mut harness).document().design.hoop, Hoop::new(130.0, 180.5));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings_shown(), None);
}

#[test]
fn the_machines_settings_choose_the_hoop_new_designs_are_in() {
    // (Settings kept in a file from before, to be read again.)
    let file = folder("the-hoop-of-new-designs").join("settings.json");
    std::fs::write(&file, "{}").unwrap();
    let mut settings = Settings::kept_in(file.clone());
    let mut mine = broidy_desktop::machines::OwnMachine::new("Garage Pfaff", Hoop::new(130.0, 180.0), &[]);
    mine.hoops.push([260.0, 160.0]);
    mine.min_stitch = Some(0.5);
    settings.keeps_machines(vec![mine]);
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
    harness.run_steps(3);
    app(&mut harness).show_settings(Section::Machines);
    harness.run_steps(3);
    // What the list hung from the hoop's box offers, by its size.
    let offered = |harness: &Harness<'_, App>, size: &str| {
        let boxed = (harness.query_all_by_role(egui::accesskit::Role::Button))
            .find(|node| (node.accesskit_node().label()).is_some_and(|label| label.starts_with("Hoop: ")))
            .expect("the box of the hoop new designs are in")
            .rect();
        (harness.query_all_by_label(size))
            .filter(|node| node.accesskit_node().role() == egui::accesskit::Role::Button)
            .find(|node| node.rect().top() > boxed.bottom() - 2.0)
            .map(|node| node.rect())
    };
    let choose = |harness: &mut Harness<'_, App>, size: &str| {
        let at = offered(harness, size)
            .unwrap_or_else(|| panic!("{size} offered"))
            .center();
        harness.hover_at(at);
        harness.run_steps(1);
        harness.drag_at(at);
        harness.run_steps(1);
        harness.drop_at(at);
        harness.run_steps(3);
    };
    let new_design = |harness: &mut Harness<'_, App>| {
        let ctx = harness.ctx.clone();
        app(harness).run(Command::New, &ctx);
        harness.run_steps(3);
        let design = &app(harness).document().design;
        (design.machine.clone(), design.hoop, design.settings.min_stitch)
    };

    // For any machine, new designs are in the hoop a design has at
    // first, and none was chosen; the box is under the machine's.
    assert_eq!(app(&mut harness).settings.hoop, None);
    let machine = in_settings(&harness, "New designs are for: Any machine")[0].rect();
    let hoop = in_settings(&harness, "Hoop: 100 × 100 mm")[0].rect();
    assert!(hoop.top() > machine.bottom() && (hoop.right() - machine.right()).abs() < 0.5);
    assert_eq!(hoop.size(), machine.size());
    // It opens the sizes hoops usually come in, the one new designs are
    // in checked; none of a size of its own (a machine of one's own has
    // those).
    tap_settings(&mut harness, "Hoop: 100 × 100 mm");
    let down: Vec<f32> = (Hoop::SIZES.iter())
        .map(|size| format!("{} × {} mm", size.width, size.height))
        .map(|size| offered(&harness, &size).unwrap_or_else(|| panic!("{size}")).top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    assert!(harness.query_by_label("Custom").is_none());
    keep(&mut harness, "settings-hoops");
    choose(&mut harness, "130 × 180 mm");
    assert_eq!(app(&mut harness).settings.hoop, Some(Hoop::new(130.0, 180.0)));
    assert_eq!(in_settings(&harness, "Hoop: 130 × 180 mm").len(), 1);
    assert!(offered(&harness, "100 × 100 mm").is_none(), "the sizes have gone");
    // A new design is in it, for any machine.
    assert_eq!(
        new_design(&mut harness),
        (None, Hoop::new(130.0, 180.0), Design::new("").settings.min_stitch)
    );

    // New designs made for a machine: in its usual hoop, the one chosen
    // for any machine put by.
    let ctx = harness.ctx.clone();
    app(&mut harness).settings.makes_in(Hoop::new(200.0, 300.0));
    app(&mut harness).settings.makes_for(Some("own-garage-pfaff"));
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.hoop, None);
    assert_eq!(in_settings(&harness, "New designs are for: Garage Pfaff").len(), 1);
    assert_eq!(in_settings(&harness, "Hoop: 130 × 180 mm").len(), 1);
    assert_eq!(
        new_design(&mut harness),
        (Some("own-garage-pfaff".to_string()), Hoop::new(130.0, 180.0), 0.5)
    );
    // Its own hoops are offered first, then the usual ones but for
    // those it has; another of its own chosen is the one new designs
    // are in, for that machine still, with its shortest stitch.
    tap_settings(&mut harness, "Hoop: 130 × 180 mm");
    let theirs = ["130 × 180 mm", "260 × 160 mm", "100 × 100 mm"].map(|size| offered(&harness, size).unwrap().top());
    assert!(theirs.windows(2).all(|two| two[0] < two[1]), "{theirs:?}");
    keep(&mut harness, "settings-hoops-of-a-machine");
    choose(&mut harness, "260 × 160 mm");
    assert_eq!(in_settings(&harness, "Hoop: 260 × 160 mm").len(), 1);
    assert_eq!(
        new_design(&mut harness),
        (Some("own-garage-pfaff".to_string()), Hoop::new(260.0, 160.0), 0.5)
    );
    // (A design that's open keeps the hoop it has.)
    app(&mut harness).settings.makes_in(Hoop::new(100.0, 100.0));
    harness.run_steps(2);
    assert_eq!(app(&mut harness).document().design.hoop, Hoop::new(260.0, 160.0));
    app(&mut harness).settings.makes_in(Hoop::new(260.0, 160.0));

    // The app remembers both; and the machine gone, new designs are for
    // any machine, in the hoop a design has at first.
    let again = Settings::kept_in(file.clone());
    assert_eq!(again.machine.as_deref(), Some("own-garage-pfaff"));
    assert_eq!(again.new_designs_hoop(), Hoop::new(260.0, 160.0));
    app(&mut harness).settings.keeps_machines(Vec::new());
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    assert_eq!(app(&mut harness).settings.hoop, None);
    assert_eq!(in_settings(&harness, "Hoop: 100 × 100 mm").len(), 1);
    assert_eq!(app(&mut harness).document().design.hoop, Hoop::default());
    let again = Settings::kept_in(file);
    assert_eq!(
        (again.machine.clone(), again.new_designs_hoop()),
        (None, Hoop::default())
    );
}

#[test]
fn the_first_time_the_app_is_opened_the_document_panel_is_shown_first_down_the_side() {
    // The panels' heads down the side, from the top.
    let down = |harness: &Harness<'_, App>| -> Vec<&'static str> {
        let mut heads: Vec<(f32, &str)> = (["Document", "Layers", "Sequence", "Stitch"].into_iter())
            .filter_map(|panel| {
                let head = (harness.query_all_by_label(panel))
                    .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)?;
                Some((head.rect().top(), panel))
            })
            .collect();
        heads.sort_by(|one, other| one.0.total_cmp(&other.0));
        heads.into_iter().map(|(_, panel)| panel).collect()
    };
    let opened_with = |settings: Settings| {
        let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
        harness.run_steps(3);
        harness
    };
    let folder = folder("the-first-time");
    let file = folder.join("settings.json");
    let _ = std::fs::remove_file(&file);

    // With nothing kept yet, the Document panel is shown, the first
    // down the side, over the layers: the machine and the hoop are
    // there to see.
    let mut harness = opened_with(Settings::kept_in(file.clone()));
    assert!(app(&mut harness).panel_shown(Panel::Document));
    assert_eq!(down(&harness), ["Document", "Layers", "Sequence", "Stitch"]);
    harness.get_by_label("Machine: Any machine");
    harness.get_by_label("Hoop: 100 × 100 mm");
    keep(&mut harness, "first-time");
    // Something else set, it's shown the next time as well.
    app(&mut harness).settings.shows_rulers(false);
    let mut harness = opened_with(Settings::kept_in(file.clone()));
    assert_eq!(down(&harness), ["Document", "Layers", "Sequence", "Stitch"]);
    // Closed, it stays closed: the first time is over.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Panel(Panel::Document), &ctx);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    let mut harness = opened_with(Settings::kept_in(file.clone()));
    assert!(!app(&mut harness).panel_shown(Panel::Document));
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);

    // What was kept before this is as it was: the panel closed until
    // it's asked for; asked for, it's the first, where the panels were
    // never put in an order of one's own.
    std::fs::write(&file, r#"{"rulers_hidden": true}"#).unwrap();
    let mut harness = opened_with(Settings::kept_in(file.clone()));
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch"]);
    app(&mut harness).run(Command::Panel(Panel::Document), &ctx);
    harness.run_steps(3);
    assert_eq!(down(&harness), ["Document", "Layers", "Sequence", "Stitch"]);
    // And where they were, it's where it was put: here the last.
    std::fs::write(
        &file,
        r#"{"opened": ["document"], "panel_order": ["layers", "sequence", "stitch", "document"]}"#,
    )
    .unwrap();
    let harness = opened_with(Settings::kept_in(file.clone()));
    assert_eq!(down(&harness), ["Layers", "Sequence", "Stitch", "Document"]);
    // (In an order that hasn't it, kept before there was one for it to
    // be first in: after those that are there.)
    std::fs::write(
        &file,
        r#"{"opened": ["document"], "panel_order": ["stitch", "layers", "sequence"]}"#,
    )
    .unwrap();
    let harness = opened_with(Settings::kept_in(file));
    assert_eq!(down(&harness), ["Stitch", "Layers", "Sequence", "Document"]);
}

#[test]
fn a_machine_of_ones_own_is_chosen_for_a_design_in_the_document_panel() {
    let mut settings = Settings::default();
    let mut mine = broidy_desktop::machines::OwnMachine::new("Garage Pfaff", Hoop::new(130.0, 180.0), &[]);
    mine.min_stitch = Some(0.5);
    settings.keeps_machines(vec![mine]);
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
    harness.run_steps(3);
    for other in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
        app(&mut harness).settings.closes_panel(other.name(), true);
    }
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Panel(Panel::Document), &ctx);
    harness.run_steps(3);
    // Its machines are offered first, under a name of their own, then
    // the makers'.
    tap_document(&mut harness, "Machine: Any machine");
    let down: Vec<f32> = ["Any machine", "My machines", "Garage Pfaff", "Brother"]
        .iter()
        .map(|name| in_document(&harness, name)[0].rect().top())
        .collect();
    assert!(down.windows(2).all(|two| two[0] < two[1]), "{down:?}");
    keep(&mut harness, "document-machines-own");
    in_document(&harness, "Garage Pfaff")[0].click();
    harness.run_steps(3);
    let design = app(&mut harness).document().design.clone();
    assert_eq!(design.machine.as_deref(), Some("own-garage-pfaff"));
    assert_eq!(
        (design.hoop, design.settings.min_stitch),
        (Hoop::new(130.0, 180.0), 0.5)
    );
    assert_eq!(in_document(&harness, "Machine: Garage Pfaff").len(), 1);
    assert_eq!(in_document(&harness, "DST · shortest stitch 0.5 mm").len(), 1);
}

#[test]
fn round_corners_in_the_arrows_bar_takes_the_corners_off_whats_picked() {
    use broidy_engine::geom::{Corner, Subpath};
    let mut harness = at_work(Tool::Select);
    let id = shape(&mut harness, "rectangle");
    let outline = |harness: &mut Harness<'_, App>| -> Subpath {
        let all = objects(harness);
        all.iter().find(|object| object.id == id).unwrap().path.subpaths[0].clone()
    };
    let curves = |outline: &Subpath| {
        (outline.segments.iter())
            .filter(|segment| matches!(segment, Segment::Cubic(..)))
            .count()
    };
    let sliders = |harness: &Harness<'_, App>| {
        (harness.query_all_by_role(egui::accesskit::Role::Slider))
            .filter(|node| (node.accesskit_node().label()).is_some_and(|label| label.starts_with("Corner radius")))
            .count()
    };
    let was = outline(&mut harness);
    assert_eq!(curves(&was), 0);
    let changes = |harness: &mut Harness<'_, App>| app(harness).document().can_undo();

    // In the bar under the cloth, the first, before Copy: plain,
    // until it's pressed.
    let (round, copy, delete) = (
        harness.get_by_label("Round Corners").rect(),
        harness.get_by_label("Copy").rect(),
        harness.get_by_label("Delete").rect(),
    );
    assert!(
        round.right() <= copy.left() && copy.right() <= delete.left(),
        "{round:?}"
    );
    assert_eq!(sliders(&harness), 0);

    // Pressed, over it: how far, none yet, on a slider,
    // and the three ways, the first chosen.
    harness.get_by_label("Round Corners").click();
    harness.run_steps(3);
    assert_eq!(sliders(&harness), 1);
    assert_eq!(set_to(&harness, "Corner radius"), "0 mm");
    let rail = slider(&harness, "Corner radius").rect();
    assert!(rail.bottom() < round.top());
    let ways = ["Round", "Inverted", "Chamfer"];
    let places: Vec<egui::Rect> = ways.iter().map(|way| harness.get_by_label(way).rect()).collect();
    assert!(places.windows(2).all(|two| two[0].right() <= two[1].left() + 0.5));
    assert!(places[0].top() > rail.bottom() && places[0].bottom() < round.top());
    assert!(ringed(&harness.get_by_label("Round")) && !ringed(&harness.get_by_label("Chamfer")));
    assert_eq!(outline(&mut harness), was);
    keep(&mut harness, "round-corners");

    // Dragged along, the corners come off on the cloth as it goes: an
    // arc at each of the four, and nothing yet to go back over that
    // wasn't before.
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    press(&mut harness, at(0.2));
    let slight = outline(&mut harness);
    assert_eq!((slight.segments.len(), curves(&slight)), (8, 4));
    for share in [0.3, 0.4, 0.5] {
        harness.hover_at(at(share));
        harness.run_steps(1);
    }
    harness.drop_at(at(0.5));
    harness.run_steps(2);
    let rounded = outline(&mut harness);
    assert_eq!((rounded.segments.len(), curves(&rounded)), (8, 4));
    assert_ne!(rounded, slight);
    assert!(app(&mut harness).document().trying());
    // (As far as the slider goes is as far as the corners can: half
    // the rectangle's short side.)
    let reach = app(&mut harness).document().corner_reach(Corner::Round).unwrap();
    let around = objects(&mut harness)[0].bounds();
    let short = around.height().min(around.width());
    assert!((reach - short / 2.0).abs() < 1e-6, "{reach} {short}");
    let set: f64 = set_to(&harness, "Corner radius")
        .trim_end_matches(" mm")
        .parse()
        .unwrap();
    assert!(set > reach * 0.4 && set < reach * 0.6, "{set} of {reach}");
    keep(&mut harness, "round-corners-round");

    // Another way, chosen: the same corners, of the rectangle as it
    // was, cut straight across; or bitten out.
    harness.get_by_label("Chamfer").click();
    harness.run_steps(3);
    let cut = outline(&mut harness);
    assert_eq!((cut.segments.len(), curves(&cut)), (8, 0));
    assert!(ringed(&harness.get_by_label("Chamfer")) && !ringed(&harness.get_by_label("Round")));
    keep(&mut harness, "round-corners-chamfer");
    harness.get_by_label("Inverted").click();
    harness.run_steps(3);
    let bitten = outline(&mut harness);
    assert_eq!((bitten.segments.len(), curves(&bitten)), (8, 4));
    assert_ne!(bitten, rounded);
    keep(&mut harness, "round-corners-inverted");

    // Escape shuts it, with the rectangle picked still and its corners
    // off: one change, which Undo goes back over whole.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(sliders(&harness), 0);
    assert_eq!(picked(&mut harness), [id]);
    assert!(!app(&mut harness).document().trying());
    assert_eq!(outline(&mut harness), bitten);
    undo(&mut harness);
    assert_eq!(outline(&mut harness), was);
    assert!(changes(&mut harness), "the rectangle's still there to go back over");

    // Opened again, it's the way last chosen, from none; and shut with
    // nothing set, there's no change.
    harness.get_by_label("Round Corners").click();
    harness.run_steps(3);
    assert!(ringed(&harness.get_by_label("Inverted")));
    assert_eq!(set_to(&harness, "Corner radius"), "0 mm");
    harness.get_by_label("Round Corners").click();
    harness.run_steps(3);
    assert_eq!(sliders(&harness), 0);
    assert_eq!(outline(&mut harness), was);
    undo(&mut harness);
    assert!(
        objects(&mut harness).is_empty(),
        "that went back over the rectangle itself"
    );

    // What has no corner has none to take off: with a straight line
    // picked, the button waits.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -30.0), (30.0, -30.0)]);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(2);
    click_at(&mut harness, 0.0, -30.0);
    assert_eq!(picked(&mut harness).len(), 1);
    assert!(harness.get_by_label("Round Corners").accesskit_node().is_disabled());
}

/// The catalog of designs as the repository keeps it, read from its
/// folder: nothing here asks the repository itself.
fn designs_kept() -> broidy_desktop::designs::Source {
    broidy_desktop::designs::Source::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../designs"))
}

/// The card, in the Get designs window, of the design called so: what
/// it's read as.
fn design_to_get(harness: &Harness<'_, App>, name: &str) -> Option<(String, egui::Rect)> {
    let starts = format!("{name}, ");
    (harness.query_all_by_role(egui::accesskit::Role::Label))
        .filter_map(|node| {
            let read = node.accesskit_node();
            Some((read.value().or_else(|| read.label())?, node.rect()))
        })
        .find(|(label, _)| label.starts_with(&starts))
}

/// The buttons called so, as they're read: across, then down.
fn buttons_called<'a>(harness: &'a Harness<'_, App>, name: &str) -> Vec<egui_kittest::Node<'a>> {
    let mut found: Vec<_> = (harness.query_all_by_role(egui::accesskit::Role::Button))
        .filter(|node| node.accesskit_node().label().as_deref() == Some(name))
        .collect();
    found.sort_by(|one, other| {
        let (one, other) = (one.rect(), other.rect());
        (one.top().round(), one.left())
            .partial_cmp(&(other.top().round(), other.left()))
            .unwrap()
    });
    found
}

#[test]
fn get_designs_on_the_start_screen_downloads_a_design_to_open() {
    let home = folder("get-designs");
    let mut harness = harness_at_home(
        egui::Theme::Light,
        MenuBar::Systems,
        Settings::kept_in(home.join("settings.json")),
    );
    app(&mut harness).designs_source = designs_kept();
    harness.run_steps(3);
    assert!(!app(&mut harness).getting_designs());

    // In the start screen's bar, after the gallery.
    let (gallery, get) = (
        harness.get_by_label("Gallery").rect(),
        harness.get_by_label("Get designs").rect(),
    );
    assert!(get.bottom() < 52.0 && get.left() > gallery.right(), "{get:?}");
    assert!(get.left() - gallery.right() < 12.0, "{get:?} is next to {gallery:?}");
    harness.get_by_label("Get designs").click();
    harness.run_steps(6);
    assert!(app(&mut harness).getting_designs());

    // The designs of the catalog, by their groups, each with what's
    // said of it; none downloaded yet.
    let headings: Vec<String> = (harness.query_all_by_role(egui::accesskit::Role::Heading))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    for heading in ["Get designs", "Patches", "Nature"] {
        assert!(headings.iter().any(|said| said == heading), "{heading} in {headings:?}");
    }
    let (heart, at) = design_to_get(&harness, "Heart Patch").expect("the heart's card");
    assert!(heart.starts_with("Heart Patch, 62.4 × 56.9 mm, "), "{heart}");
    assert!(
        heart.contains(" stitches · 3 colors") && !heart.contains("Downloaded"),
        "{heart}"
    );
    assert!(design_to_get(&harness, "Star Badge").is_some());
    assert!(design_to_get(&harness, "Daisy").is_some());
    let offered = buttons_called(&harness, "Download").len();
    assert!(offered >= 6, "{offered}");
    assert!(buttons_called(&harness, "Open").is_empty());
    keep(&mut harness, "get-designs");

    // Downloaded: its file is among the app's own, called by its title,
    // it's the latest of the designs the start screen has, and its card
    // has Open in place of Download.
    {
        let buttons = buttons_called(&harness, "Download");
        let first = buttons[0].rect();
        assert!(at.contains(first.center()), "{first:?} is on the heart's card, {at:?}");
        buttons[0].click();
    }
    harness.run_steps(4);
    let file = home.join("designs").join("Heart Patch.svg");
    assert!(file.is_file());
    assert_eq!(app(&mut harness).settings.recent.first(), Some(&file));
    assert_eq!(buttons_called(&harness, "Download").len(), offered - 1);
    let (heart, at) = design_to_get(&harness, "Heart Patch").unwrap();
    assert!(heart.ends_with(", Downloaded"), "{heart}");
    card(&harness, "Heart Patch");
    keep(&mut harness, "get-designs-downloaded");

    // Open, on its card: the window's put away, and the design is in
    // the work area.
    {
        let buttons = buttons_called(&harness, "Open");
        assert_eq!(buttons.len(), 1);
        assert!(at.contains(buttons[0].rect().center()));
        buttons[0].click();
    }
    harness.run_steps(6);
    assert!(!app(&mut harness).getting_designs());
    assert!(!app(&mut harness).at_home());
    assert_eq!(objects(&mut harness).len(), 3);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn the_designs_window_says_when_the_catalog_couldnt_be_loaded_and_is_put_away() {
    let mut harness = harness_at_home(egui::Theme::Dark, MenuBar::Systems, Settings::default());
    // (A catalog that isn't there.)
    let nowhere = folder("no-designs").join("none");
    app(&mut harness).designs_source = broidy_desktop::designs::Source::Folder(nowhere);
    harness.run_steps(3);
    harness.get_by_label("Get designs").click();
    harness.run_steps(4);
    harness.get_by_label("Couldn't load the designs");
    harness.get_by_label("Check the connection and try again.");
    assert!(buttons_called(&harness, "Download").is_empty());
    keep(&mut harness, "get-designs-failed");

    // Asked for again, where it's there now.
    app(&mut harness).designs_source = designs_kept();
    harness.get_by_label("Try again").click();
    harness.run_steps(6);
    assert!(harness.query_by_label("Couldn't load the designs").is_none());
    assert!(design_to_get(&harness, "Heart Patch").is_some());
    // With the settings kept nowhere there's nowhere to keep one: it
    // says so on the card, and nothing's among the designs.
    buttons_called(&harness, "Download")[0].click();
    harness.run_steps(4);
    assert!(app(&mut harness).settings.recent.is_empty());
    assert!(buttons_called(&harness, "Open").is_empty());
    keep(&mut harness, "get-designs-couldnt");

    // Escape puts the window away; so does Done.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).getting_designs());
    harness.get_by_label("Get designs").click();
    harness.run_steps(4);
    assert!(app(&mut harness).getting_designs());
    buttons_called(&harness, "Done")[0].click();
    harness.run_steps(3);
    assert!(!app(&mut harness).getting_designs());
    assert!(app(&mut harness).at_home());
}

/// The app as it's seen in each language it speaks, for someone to look
/// the pictures over: the work area with a shape picked and the File
/// menu open, the Settings window and the start screen. The language
/// is the whole program's, so this is run alone:
/// `BROIDY_SCREENS=… cargo test -p broidy-desktop --test screens every_language -- --ignored`.
#[test]
#[ignore = "speaks each language in turn, which every other test would hear"]
fn every_language_is_seen_on_the_screen() {
    use broidy_desktop::words::{Language, words};
    for language in Language::ALL {
        language.speak();
        let code = language.code();
        let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
        harness.run_steps(3);
        app(&mut harness).tools.take(Tool::Select);
        shape(&mut harness, "heart");
        harness.run_steps(3);
        keep(&mut harness, &format!("language-{code}-work"));
        in_menu(&harness, words().file).click();
        harness.run_steps(3);
        keep(&mut harness, &format!("language-{code}-file"));
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        in_menu(&harness, words().edit).click();
        harness.run_steps(3);
        keep(&mut harness, &format!("language-{code}-edit"));
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        in_menu(&harness, words().view).click();
        harness.run_steps(3);
        keep(&mut harness, &format!("language-{code}-view"));
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        for (section, name) in [
            (Section::General, "general"),
            (Section::Appearance, "appearance"),
            (Section::Agent, "agent"),
            (Section::Machines, "machines"),
        ] {
            app(&mut harness).show_settings(section);
            harness.run_steps(3);
            keep(&mut harness, &format!("language-{code}-settings-{name}"));
        }
        // The panels with the tightest rooms for their words: Transform's
        // letters before its fields, and the Agent panel's buttons.
        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        click_at(&mut harness, 0.0, 0.0);
        for panel in [Panel::Layers, Panel::Sequence, Panel::Stitch] {
            app(&mut harness).settings.closes_panel(panel.name(), true);
        }
        for panel in [Panel::Transform, Panel::Assistant] {
            app(&mut harness).settings.closes_panel(panel.name(), false);
        }
        harness.run_steps(4);
        keep(&mut harness, &format!("language-{code}-panels"));

        let mut harness = harness_at_home(egui::Theme::Light, MenuBar::Systems, Settings::default());
        app(&mut harness).designs_source = designs_kept();
        harness.run_steps(3);
        keep(&mut harness, &format!("language-{code}-home"));
        let ctx = harness.ctx.clone();
        app(&mut harness).show_designs(&ctx);
        harness.run_steps(6);
        keep(&mut harness, &format!("language-{code}-designs"));
    }
    Language::English.speak();
}

/// What every stand-in extension begins with: a way to call one of the
/// server's tools, at the address it was told.
#[cfg(unix)]
const EXTENSION_CALLS: &str = r##"#!/bin/sh
call() {
  curl -s -X POST -H 'Content-Type: application/json' \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"$1\",\"arguments\":$2}}" \
    "$BROIDY_MCP_URL"
}
circle() {
  call add_shape "{\"design\":\"$BROIDY_DESIGN\",\"shape\":{\"kind\":\"circle\",\"center\":[$1,0],\"radius\":5},\"stitch\":{\"kind\":\"fill\"},\"thread\":\"#1d4ed8\"}"
}
"##;

/// The app in the work area, its menu in the window, with its settings
/// kept in a folder of the test's own and these extensions beside them:
/// each by its folder's name, with its `extension.json` and what its
/// `run.sh` does. Gives the folder the settings are in.
#[cfg(unix)]
fn extended<'a>(name: &str, extensions: &[(&str, &str, &str)]) -> (Harness<'a, App>, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = programs(name);
    for (id, manifest, script) in extensions {
        let own = folder.join("extensions").join(id);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("extension.json"), manifest).unwrap();
        let program = own.join("run.sh");
        std::fs::write(&program, format!("{EXTENSION_CALLS}{script}")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let settings = Settings::kept_in(folder.join("settings.json"));
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
    harness.run_steps(3);
    app(&mut harness).agents.listen_at(0);
    // (Its programs where the tests' own are: no one's shell is asked.)
    app(&mut harness).extensions.search_in(None);
    (harness, folder)
}

/// Draws until something is so, for ten seconds at most.
fn until(harness: &mut Harness<'_, App>, what: &str, mut so: impl FnMut(&mut Harness<'_, App>) -> bool) {
    for _ in 0..500 {
        harness.run_steps(1);
        if so(harness) {
            harness.run_steps(1);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("waited too long for {what}");
}

/// Chooses something in the Extensions menu.
fn extension_chosen(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label("Extensions").click();
    harness.run_steps(3);
    in_menu(harness, name).click();
    harness.run_steps(3);
}

/// Run, in what's asked before an extension is: not the tool so called.
fn run_button<'a>(harness: &'a Harness<'_, App>) -> egui_kittest::Node<'a> {
    let beside = harness.get_by_label("Cancel").rect();
    (harness.query_all_by_label("Run"))
        .find(|node| (node.rect().center().y - beside.center().y).abs() < 1.0 && node.rect().left() > beside.right())
        .expect("Run, after Cancel")
}

const EXTENSION_TRUST: &str = "An extension is a program someone wrote. It runs on this computer and can do there whatever you can. Run it only if you trust where it came from.";

#[test]
fn the_extensions_menu_lists_the_extensions_there_are_and_shows_their_folder() {
    use std::sync::Mutex;
    static SHOWN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    fn shown(folder: &Path) -> Result<(), String> {
        SHOWN.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    }
    fn not_shown(_: &Path) -> Result<(), String> {
        Err("no room".to_string())
    }

    // With the settings kept nowhere, there's nowhere to keep any.
    let mut harness = harness(egui::Theme::Light, MenuBar::InWindow);
    harness.run_steps(3);
    harness.get_by_label("Extensions").click();
    harness.run_steps(3);
    assert!(!can(&harness, "No Extensions Yet") && !can(&harness, "Open Extensions Folder"));
    keep(&mut harness, "extensions-none");
    drop(harness);

    // With none yet, the menu says so, and shows where they go.
    let folder = programs("extensions-menu");
    let settings = Settings::kept_in(folder.join("settings.json"));
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
    harness.run_steps(3);
    app(&mut harness).reveals = shown;
    app(&mut harness).extensions.search_in(None);
    harness.get_by_label("Extensions").click();
    harness.run_steps(3);
    assert!(!can(&harness, "No Extensions Yet"));
    in_menu(&harness, "Open Extensions Folder").click();
    harness.run_steps(3);
    assert_eq!(*SHOWN.lock().unwrap(), [folder.join("extensions")]);

    // One put there is in the menu a moment later, by the name it
    // gives itself, with three dots where it asks something first; one
    // whose file can't be gone by is there by its folder's name, and
    // can't be chosen.
    for (id, manifest) in [
        (
            "b-stars",
            r#"{"name": "Scatter Stars", "run": ["./run.sh"], "changes": true,
            "params": [{"id": "count", "kind": "number", "default": 5}]}"#,
        ),
        (
            "a-count",
            r#"{"name": "Count Stitches", "description": "Says how many there are.", "run": ["./run.sh"]}"#,
        ),
        ("torn", r#"{"name": "Torn", "run": []}"#),
    ] {
        std::fs::create_dir_all(folder.join("extensions").join(id)).unwrap();
        std::fs::write(folder.join("extensions").join(id).join("extension.json"), manifest).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(1100));
    harness.get_by_label("Extensions").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("No Extensions Yet").is_none());
    let rows: Vec<f32> = [
        "Count Stitches",
        "Scatter Stars…",
        "torn (can't be read)",
        "Open Extensions Folder",
    ]
    .map(|name| in_menu(&harness, name).rect().center().y)
    .to_vec();
    assert!(rows.is_sorted(), "{rows:?}");
    assert!(can(&harness, "Count Stitches") && can(&harness, "Scatter Stars…"));
    assert!(!can(&harness, "torn (can't be read)"));
    keep(&mut harness, "extensions-menu");
    assert_eq!(
        app(&mut harness).extensions_listed(),
        [
            ("a-count".to_string(), "Count Stitches".to_string(), true),
            ("b-stars".to_string(), "Scatter Stars…".to_string(), true),
            ("torn".to_string(), "torn (can't be read)".to_string(), false),
        ]
    );
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    // Where the folder couldn't be shown, that's said.
    app(&mut harness).reveals = not_shown;
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::ExtensionsFolder, &ctx);
    let (title, lines) = app(&mut harness).notice().expect("it's said");
    assert_eq!(title, "Open Extensions Folder");
    assert_eq!(lines, ["The extensions folder couldn't be opened: no room"]);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    // On the start screen there's no design to run one on: they wait.
    app(&mut harness).run(Command::Designs, &ctx);
    harness.run_steps(3);
    harness.get_by_label("Extensions").click();
    harness.run_steps(3);
    assert!(!can(&harness, "Count Stitches") && can(&harness, "Open Extensions Folder"));
    app(&mut harness).run(Command::Extension("a-count".into()), &ctx);
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_asking() && !app(&mut harness).extensions.is_running());
}

#[cfg(unix)]
#[test]
fn an_extension_run_on_the_design_is_asked_what_it_asks_and_what_it_does_is_one_change() {
    let manifest = r#"{
        "name": "Circles",
        "description": "Adds circles in a row.",
        "run": ["./run.sh"],
        "changes": true,
        "params": [
            {"id": "count", "label": "How many", "kind": "number", "default": 2, "min": 1, "max": 5},
            {"id": "outline", "label": "Outlined", "kind": "toggle"},
            {"id": "style", "label": "Style", "kind": "choice", "options": ["Plain", "Sparkle"]}
        ]
    }"#;
    let script = r#"
echo "$BROIDY_MCP_URL" > url
echo "$BROIDY_DESIGN_NAME|$BROIDY_PARAMS|$BROIDY_PARAM_COUNT|$BROIDY_PARAM_OUTLINE|$BROIDY_PARAM_STYLE|$BROIDY_LANGUAGE" > told
echo "Adding the first" >&2
circle 0 > /dev/null
while [ ! -e go ]; do sleep 0.02; done
i=1
while [ $i -lt "$BROIDY_PARAM_COUNT" ]; do circle $((i * 12)) > /dev/null; i=$((i + 1)); done
echo "Added $BROIDY_PARAM_COUNT circles"
"#;
    let (mut harness, folder) = extended("extension-runs", &[("circles", manifest, script)]);
    let own = folder.join("extensions/circles");
    let ctx = harness.ctx.clone();
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -20.0), (30.0, -20.0)]);
    assert_eq!(objects(&mut harness).len(), 1);

    // Chosen, it's asked what it asks before anything is run; and,
    // this first time, what an extension is, what this one may do to
    // the design, and the program it runs.
    extension_chosen(&mut harness, "Circles…");
    assert!(app(&mut harness).extensions.is_asking() && !own.join("told").exists());
    harness.get_by_label("Adds circles in a row.");
    harness.get_by_label(EXTENSION_TRUST);
    harness.get_by_label("It can change this design. Everything it does is one change, which Undo takes back.");
    harness.get_by_label("./run.sh");
    assert!(!run_button(&harness).accesskit_node().is_disabled());
    keep(&mut harness, "extension-asked");

    // A number outside what it may be is said, and it isn't run.
    let click = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.hover_at(at);
        harness.run_steps(2);
        harness.drag_at(at);
        harness.run_steps(2);
        harness.drop_at(at);
        harness.run_steps(3);
    };
    let at = typed_in(&harness, "2").rect().center();
    click(&mut harness, at);
    typed_in(&harness, "2").type_text("9");
    harness.run_steps(3);
    harness.get_by_label("“How many” takes a number from 1 to 5.");
    assert!(run_button(&harness).accesskit_node().is_disabled());
    keep(&mut harness, "extension-asked-wrong");
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(2);
    typed_in(&harness, "").type_text("3");
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("“How many” takes a number from 1 to 5.")
            .is_none()
    );
    harness.get_by_label("Outlined").click();
    harness.run_steps(3);
    harness.get_by_label("Style: Plain").click();
    harness.run_steps(3);
    harness.get_by_label("Sparkle").click();
    harness.run_steps(3);
    harness.get_by_label("Style: Sparkle");

    // Run, it's started: told where the server is, which design, and
    // what it was asked; and it's said to be running, with the last
    // line it printed.
    run_button(&harness).click();
    harness.run_steps(2);
    assert!(app(&mut harness).extensions.is_running() && !app(&mut harness).extensions.is_asking());
    until(&mut harness, "its first circle", |harness| objects(harness).len() == 2);
    assert_eq!(
        std::fs::read_to_string(own.join("told")).unwrap().trim(),
        r#"Untitled|{"count":3,"outline":true,"style":"Sparkle"}|3|true|Sparkle|en"#
    );
    until(&mut harness, "what it printed", |harness| {
        harness.query_by_label("Adding the first").is_some()
    });
    harness.get_by_label("Running “Circles”…");
    keep(&mut harness, "extension-running");
    // (Nothing's gone back over under it.)
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);
    // An agent at the server's own address reads the design meanwhile,
    // and is told to try again in a moment when it would change it.
    let address = app(&mut harness).agents.address().expect("the server runs for it");
    let design = called(&mut harness, &address, "list_designs", serde_json::json!({}))["designs"][0]["design"].clone();
    called(
        &mut harness,
        &address,
        "get_design",
        serde_json::json!({"design": design}),
    );
    let message = serde_json::json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": "add_shape", "arguments": {
            "design": design,
            "shape": {"kind": "circle", "center": [0, 20], "radius": 4},
            "stitch": {"kind": "fill"},
            "thread": "#1d4ed8",
        }},
    });
    let (_, body) = posted(&mut harness, &address, "", &message.to_string());
    let said: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(said["result"]["isError"], true, "{said}");
    assert!(body.contains("busy just now"), "{body}");
    assert_eq!(objects(&mut harness).len(), 2);

    // Over, what it printed is said; and all it did is one change.
    std::fs::write(own.join("go"), "").unwrap();
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert_eq!(objects(&mut harness).len(), 4);
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!((title, lines), ("Circles", &["Added 3 circles".to_string()][..]));
    keep(&mut harness, "extension-done");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    for (command, left) in [
        (Command::Undo, 1),
        (Command::Redo, 4),
        (Command::Undo, 1),
        (Command::Undo, 0),
    ] {
        app(&mut harness).run(command, &ctx);
        harness.run_steps(2);
        assert_eq!(objects(&mut harness).len(), left);
    }
    assert!(!app(&mut harness).document().can_undo());

    // The server, which was off, is off again.
    assert_eq!(app(&mut harness).agents.state(), broidy_desktop::agents::State::Off);

    // It's let run from then on: asked what it asks alone, as it was
    // last set.
    assert!(app(&mut harness).settings.extensions_trusted.contains_key("circles"));
    extension_chosen(&mut harness, "Circles…");
    assert!(harness.query_by_label(EXTENSION_TRUST).is_none());
    typed_in(&harness, "3");
    harness.get_by_label("Style: Sparkle");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_asking() && !app(&mut harness).extensions.is_running());

    // Until its program is another: then it's asked about again.
    std::fs::write(own.join("run.sh"), format!("{EXTENSION_CALLS}echo another\n")).unwrap();
    extension_chosen(&mut harness, "Circles…");
    harness.get_by_label(EXTENSION_TRUST);
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_asking());
    assert_eq!(objects(&mut harness).len(), 0);
}

#[cfg(unix)]
#[test]
fn an_extension_that_ends_badly_or_is_stopped_leaves_the_design_as_it_was() {
    let breaks = r#"{"name": "Breaks", "run": ["./run.sh"], "changes": true}"#;
    let breaking = r#"
circle 0 > /dev/null
circle 12 > /dev/null
echo "There's no thread like that" >&2
exit 3
"#;
    let hangs = r#"{"name": "Hangs", "run": ["sh", "run.sh"], "changes": true}"#;
    let hanging = r#"
echo "$BROIDY_MCP_URL" > url
echo $$ > pid
circle 0 > /dev/null
echo "Working on it"
while :; do sleep 0.05; done
"#;
    let silent = r#"{"name": "Silent", "run": ["./run.sh"]}"#;
    let extensions = [
        ("breaks", breaks, breaking),
        ("hangs", hangs, hanging),
        ("silent", silent, "exit 1\n"),
        (
            "nowhere",
            r#"{"name": "Nowhere", "run": ["no-such-program-of-broidys"]}"#,
            "",
        ),
    ];
    let (mut harness, folder) = extended("extension-fails", &extensions);
    let ctx = harness.ctx.clone();
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -20.0), (30.0, -20.0)]);
    let drawn = objects(&mut harness);

    // One that ends badly: what it did is gone, with nothing of it to
    // go back over, and why is said as it said it.
    extension_chosen(&mut harness, "Breaks");
    harness.get_by_label(EXTENSION_TRUST);
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert_eq!(objects(&mut harness), drawn);
    let (title, lines) = app(&mut harness).notice().expect("why it didn't finish");
    assert_eq!(title, "“Breaks” didn't finish");
    assert_eq!(lines, ["There's no thread like that", "The design is as it was."]);
    keep(&mut harness, "extension-failed");
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(!app(&mut harness).document().can_redo());
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty() && !app(&mut harness).document().can_undo());
    app(&mut harness).run(Command::Redo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness), drawn);

    // One that's stopped: its program is, what it did is gone, and
    // nothing's said. Its address is none any more, at a server that
    // runs on: one the person turned on.
    {
        let app = app(&mut harness);
        app.agents.turn(true, &mut app.settings);
    }
    extension_chosen(&mut harness, "Hangs");
    harness.get_by_label("sh run.sh");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its circle", |harness| objects(harness).len() == 2);
    until(&mut harness, "what it printed", |harness| {
        harness.query_by_label("Working on it").is_some()
    });
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_running() && app(&mut harness).notice().is_none());
    assert_eq!(objects(&mut harness), drawn);
    let own = folder.join("extensions/hangs");
    let pid = std::fs::read_to_string(own.join("pid")).unwrap();
    let alive = || {
        (std::process::Command::new("kill").args(["-0", pid.trim()]))
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    for _ in 0..100 {
        if !alive() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!alive());
    let url = std::fs::read_to_string(own.join("url")).unwrap();
    let (status, _) = posted(
        &mut harness,
        url.trim(),
        "",
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
    );
    assert_eq!(status, "HTTP/1.1 404 Not Found");
    assert_eq!(app(&mut harness).agents.state(), broidy_desktop::agents::State::Running);

    // One that says nothing of why; and one whose program isn't there.
    extension_chosen(&mut harness, "Silent");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("that it didn't finish");
    assert_eq!(
        (title, lines),
        (
            "“Silent” didn't finish",
            &["It stopped without saying why.".to_string()][..]
        )
    );
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    extension_chosen(&mut harness, "Nowhere");
    run_button(&harness).click();
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("that it couldn't be started");
    assert_eq!(title, "“Nowhere” couldn't be started");
    assert_eq!(
        lines,
        ["The program “no-such-program-of-broidys” wasn't found on this computer."]
    );
    assert_eq!(objects(&mut harness), drawn);
}

#[cfg(unix)]
#[test]
fn an_extension_that_reads_the_design_cant_change_it_nor_reach_another() {
    let manifest = r#"{"name": "Count", "description": "Says how much there is.", "run": ["./run.sh"]}"#;
    let script = r#"
call list_designs '{}' > designs
call get_design "{\"design\":\"$BROIDY_DESIGN\"}" > read
circle 0 > refused
call new_design '{"name":"Another"}' > started
call undo "{\"design\":\"$BROIDY_DESIGN\"}" > undone
call save_design "{\"design\":\"$BROIDY_DESIGN\",\"path\":\"$PWD/saved.svg\"}" > saved
echo "One object"
echo "and a hoop"
"#;
    let (mut harness, folder) = extended("extension-reads", &[("count", manifest, script)]);
    let own = folder.join("extensions/count");
    let ctx = harness.ctx.clone();
    // Two designs open, each with a line; it's run on the second.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, -20.0), (30.0, -20.0)]);
    app(&mut harness).run(Command::New, &ctx);
    harness.run_steps(3);
    stroke(&mut harness, &[(-30.0, 20.0), (30.0, 20.0)]);
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    let drawn = objects(&mut harness);

    // The first time, it's said that it reads the design alone.
    extension_chosen(&mut harness, "Count");
    harness.get_by_label("It reads this design and can't change it.");
    keep(&mut harness, "extension-asked-reads");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());

    // What it printed is said, a line each.
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!(title, "Count");
    assert_eq!(lines, ["One object", "and a hoop"]);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    // It was shown the one design, and read it; all else was refused.
    let said = |file: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(own.join(file)).unwrap();
        let said: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|_| panic!("{file}: {text}"));
        said["result"].clone()
    };
    let text = |said: &serde_json::Value| said["content"][0]["text"].as_str().unwrap_or_default().to_string();
    let designs: serde_json::Value = serde_json::from_str(&text(&said("designs"))).unwrap();
    assert_eq!(designs["designs"].as_array().map(Vec::len), Some(1), "{designs}");
    assert_ne!(said("read")["isError"], true);
    for (file, why) in [
        ("refused", "reads the design alone"),
        ("started", "it starts no other"),
        ("undone", "takes nothing back"),
        ("saved", "doesn't save the design"),
    ] {
        let said = said(file);
        assert_eq!(said["isError"], true, "{file}: {said}");
        assert!(text(&said).contains(why), "{file}: {said}");
    }
    assert!(!own.join("saved.svg").exists());
    // Nothing of either design is another, nor is there more to go
    // back over.
    assert_eq!(objects(&mut harness), drawn);
    assert_eq!(app(&mut harness).tab_names().len(), 2);
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert!(objects(&mut harness).is_empty() && !app(&mut harness).document().can_undo());
}

/// (Where there's a Python to run it with: it's the example a person
/// who writes extensions starts from.)
#[cfg(unix)]
#[test]
fn the_example_extension_scatters_its_stars_clear_of_whats_there() {
    let found = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|folder| folder.join("python3").is_file()));
    if !found {
        return;
    }
    let (mut harness, folder) = extended("extension-example", &[]);
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../extensions/scatter-stars");
    let own = folder.join("extensions/scatter-stars");
    std::fs::create_dir_all(&own).unwrap();
    for file in ["extension.json", "scatter.py"] {
        std::fs::copy(example.join(file), own.join(file)).unwrap();
    }
    let ctx = harness.ctx.clone();
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    let line = objects(&mut harness)[0].bounds();

    std::thread::sleep(std::time::Duration::from_millis(1100));
    extension_chosen(&mut harness, "Scatter Stars…");
    harness.get_by_label(
        "Scatters stars over the hoop, each clear of the others and of what's sewn already. Needs Python 3.",
    );
    harness.get_by_label("python3 scatter.py");
    keep(&mut harness, "extension-example");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!((title, lines), ("Scatter Stars", &["12 stars added.".to_string()][..]));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    keep(&mut harness, "extension-example-done");

    // Twelve stars, each in the hoop, 8 mm across, clear of the line
    // and of one another; and one change to go back over.
    let stars = objects(&mut harness)[1..].to_vec();
    assert_eq!(stars.len(), 12);
    for (place, star) in stars.iter().enumerate() {
        let bounds = star.bounds();
        assert_eq!(star.name, format!("Star {}", place + 1));
        assert!(bounds.width() < 8.01 && bounds.height() < 8.01, "{bounds:?}");
        assert!(bounds.min.x > -50.0 && bounds.max.x < 50.0 && bounds.min.y > -50.0 && bounds.max.y < 50.0);
        assert!(!bounds.intersects(&line), "{bounds:?}");
        // (Clear as the extension keeps them: as rounds, the room of
        // one star and 1.5 mm between their middles at least. The
        // squares round two that are clear cornerwise can overlap.)
        for other in &stars[..place] {
            let apart = bounds.center().distance(other.bounds().center());
            assert!(apart > 9.4, "{bounds:?} {:?}", other.bounds());
        }
    }
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
}

/// (Where there's a Python to run it with: it's the extension the guide
/// to writing one builds, read out of the guide's own page, so that what
/// the page says to type is what works.)
#[cfg(unix)]
#[test]
fn the_guides_extension_frames_whats_in_the_design() {
    let found = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|folder| folder.join("python3").is_file()));
    if !found {
        return;
    }
    let guide = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/writing-an-extension.md"))
        .expect("the guide");
    // The first piece of code of a kind, from a heading on.
    let written = |from: &str, kind: &str| {
        let after = &guide[guide.find(from).unwrap_or_else(|| panic!("{from} in the guide"))..];
        let starts = format!("```{kind}\n");
        let code = &after[after.find(&starts).unwrap_or_else(|| panic!("{kind} after {from}")) + starts.len()..];
        code[..code.find("```").expect("where the code ends")].to_string()
    };
    let (mut harness, folder) = extended("extension-guide", &[]);
    let own = folder.join("extensions/frame");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("extension.json"), written("## The whole of it", "json")).unwrap();
    std::fs::write(own.join("frame.py"), written("## The whole of it", "python")).unwrap();
    std::fs::write(own.join("frame.svg"), written("## 7. Give it a button", "svg")).unwrap();
    let ctx = harness.ctx.clone();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    harness.run_steps(3);

    // It has its button in the bar, with the picture the guide draws.
    assert_eq!(app(&mut harness).extensions_listed().len(), 1);
    harness.get_by_label("Frame");

    // On a design with nothing in it, it says so, and nothing's changed.
    extension_chosen(&mut harness, "Frame…");
    harness.get_by_label("Sews a frame round what's in the design.");
    harness.get_by_label("Clear of the design (mm)");
    harness.get_by_label("python3 frame.py");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("why it didn't finish");
    assert_eq!(
        (title, lines),
        (
            "“Frame” didn't finish",
            &[
                "There's nothing to frame yet.".to_string(),
                "The design is as it was.".to_string()
            ][..]
        )
    );
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(objects(&mut harness).is_empty() && !app(&mut harness).document().can_undo());

    // Round a line, the frame is 4 mm clear of it all round, in satin,
    // and says how big it is; one change to go back over.
    app(&mut harness).tools.take(Tool::Line);
    harness.run_steps(1);
    stroke(&mut harness, &[(-30.0, 0.0), (30.0, 0.0)]);
    let line = objects(&mut harness)[0].bounds();
    extension_chosen(&mut harness, "Frame…");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!(title, "Frame");
    assert_eq!(
        lines,
        &[format!(
            "A frame of {:.0} × {:.0} mm added.",
            line.width() + 8.0,
            line.height() + 8.0
        )][..]
    );
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    let drawn = objects(&mut harness);
    assert_eq!(drawn.len(), 2);
    let frame = &drawn[1];
    assert_eq!(frame.name, "Frame");
    assert!(matches!(frame.stitch, Stitch::Satin(_)), "{:?}", frame.stitch);
    let around = frame.path.bounds();
    assert!(
        (around.min.x - (line.min.x - 4.0)).abs() < 0.01 && (around.max.y - (line.max.y + 4.0)).abs() < 0.01,
        "{around:?} round {line:?}"
    );
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 1);
}

#[cfg(unix)]
#[test]
fn extensions_are_added_listed_run_and_removed_in_their_window() {
    use broidy_engine::io::zip;
    use std::sync::Mutex;
    static CHOSEN: Mutex<Option<PathBuf>> = Mutex::new(None);
    fn chosen() -> Option<PathBuf> {
        CHOSEN.lock().unwrap().clone()
    }
    static SHOWN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    fn shown(folder: &Path) -> Result<(), String> {
        SHOWN.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    }
    /// (What stands for the Trash: never that of whoever runs the tests.)
    fn gone(folder: &Path) -> Result<(), String> {
        std::fs::remove_dir_all(folder).map_err(|why| why.to_string())
    }
    let circles = r#"{
        "name": "Circles",
        "description": "Adds circles in a row.",
        "version": "1.2",
        "author": "Ana",
        "run": ["./run.sh"],
        "changes": true
    }"#;
    let (mut harness, folder) = extended(
        "extension-managed",
        &[
            ("circles", circles, "circle 0 > /dev/null\n"),
            ("torn", r#"{"name": "Torn"}"#, ""),
        ],
    );
    {
        let app = app(&mut harness);
        (app.adds_extension, app.reveals, app.discards) = (chosen, shown, gone);
    }
    let kept = folder.join("extensions");
    let filed = |name: &str, bytes: &str| zip::Filed {
        name: name.to_string(),
        bytes: bytes.as_bytes().to_vec(),
    };
    // (The button of that name in a line with something said.)
    let beside = |harness: &Harness<'_, App>, button: &str, said: &str| -> egui::Rect {
        let row = harness.get_by_label(said).rect();
        (harness.query_all_by_label(button))
            .map(|node| node.rect())
            .filter(|rect| rect.left() > row.right() - 1.0)
            .min_by(|one, other| {
                let far = |rect: &egui::Rect| (rect.center().y - row.center().y).abs();
                far(one).total_cmp(&far(other))
            })
            .unwrap_or_else(|| panic!("{button} beside {said}"))
    };
    let click = |harness: &mut Harness<'_, App>, at: egui::Rect| {
        harness.hover_at(at.center());
        harness.run_steps(2);
        harness.drag_at(at.center());
        harness.run_steps(2);
        harness.drop_at(at.center());
        harness.run_steps(3);
    };
    // (Pressed where it is once the window has come to rest.)
    let press = |harness: &mut Harness<'_, App>, button: &str| {
        harness.run_steps(4);
        let at = harness.get_by_label(button).rect();
        click(harness, at);
    };

    // The window lists those there are: each by its name, with its
    // version, what it does, and what it may do to the design and
    // whose it is; one that can't be gone by says why.
    extension_chosen(&mut harness, "Manage Extensions…");
    assert!(app(&mut harness).extensions.is_managing());
    for said in [
        "Circles",
        "1.2",
        "Adds circles in a row.",
        "Changes the design · by Ana",
        "torn",
    ] {
        harness.get_by_label(said);
    }
    harness.get_by_label("Can't be read: missing field `run` at line 1 column 16");
    keep(&mut harness, "extensions-window");

    // One added from the archive it came as is there with the rest,
    // its program one that can be run.
    let archive = folder.join("stars.zip");
    let packed = zip::zip(&[
        filed(
            "stars/extension.json",
            r#"{"name": "Stars", "description": "Reads them.", "run": ["./run.sh"]}"#,
        ),
        filed("stars/run.sh", "#!/bin/sh\necho 'No stars'\n"),
    ]);
    std::fs::write(&archive, packed).unwrap();
    *CHOSEN.lock().unwrap() = Some(archive.clone());
    press(&mut harness, "Add Extension…");
    assert!(kept.join("stars/run.sh").is_file() && app(&mut harness).extensions.is_managing());
    harness.get_by_label("Stars");
    harness.get_by_label("Reads the design");
    keep(&mut harness, "extensions-window-added");

    // What isn't one isn't added: why is said.
    std::fs::write(&archive, zip::zip(&[filed("stars/run.sh", "echo")])).unwrap();
    press(&mut harness, "Add Extension…");
    let (title, lines) = app(&mut harness).notice().expect("why it wasn't added");
    assert_eq!(title, "The extension couldn't be added");
    assert_eq!(
        lines,
        ["There's no extension.json in it: the file that makes a folder an extension."]
    );
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).extensions.is_managing());

    // Its folder is shown; and so is the folder they're all kept in.
    let at = beside(&harness, "Show in Folder", "Stars");
    click(&mut harness, at);
    press(&mut harness, "Open Extensions Folder");
    assert_eq!(*SHOWN.lock().unwrap(), [kept.join("stars"), kept.clone()]);

    // Run from its row, the window is put away, and it runs as it does
    // from the menu: asked about, the first time.
    let at = beside(&harness, "Run", "Stars");
    click(&mut harness, at);
    assert!(!app(&mut harness).extensions.is_managing() && app(&mut harness).extensions.is_asking());
    harness.get_by_label("It reads this design and can't change it.");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!((title, lines), ("Stars", &["No stars".to_string()][..]));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert!(app(&mut harness).settings.extensions_trusted.contains_key("stars"));

    // Removed, it's asked first, under its row; then its folder is
    // gone, it's out of the list, and it's no longer one let run.
    extension_chosen(&mut harness, "Manage Extensions…");
    let at = beside(&harness, "Remove", "Stars");
    click(&mut harness, at);
    let ask = "Remove “Stars”? Its folder goes to the Trash.";
    harness.get_by_label(ask);
    keep(&mut harness, "extensions-window-removing");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label(ask).is_none() && app(&mut harness).extensions.is_managing());
    let at = beside(&harness, "Remove", "Stars");
    click(&mut harness, at);
    let at = beside(&harness, "Remove", ask);
    click(&mut harness, at);
    assert!(!kept.join("stars").exists() && kept.join("circles").exists());
    assert!(harness.query_by_label("Stars").is_none());
    assert!(!app(&mut harness).settings.extensions_trusted.contains_key("stars"));

    // Done puts it away. Add Extension in the menu takes the file in
    // an extension's folder too, and shows the window with it there.
    press(&mut harness, "Done");
    assert!(!app(&mut harness).extensions.is_managing());
    let moons = folder.join("downloads/moons");
    std::fs::create_dir_all(&moons).unwrap();
    std::fs::write(
        moons.join("extension.json"),
        r#"{"name": "Moons", "run": ["sh", "run.sh"]}"#,
    )
    .unwrap();
    std::fs::write(moons.join("run.sh"), "echo moons").unwrap();
    *CHOSEN.lock().unwrap() = Some(moons.join("extension.json"));
    extension_chosen(&mut harness, "Add Extension…");
    assert!(app(&mut harness).extensions.is_managing() && kept.join("moons/run.sh").is_file());
    harness.get_by_label("Moons");
    // With none chosen in the dialog, nothing's done.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    *CHOSEN.lock().unwrap() = None;
    extension_chosen(&mut harness, "Add Extension…");
    assert!(!app(&mut harness).extensions.is_managing() && app(&mut harness).notice().is_none());
}

#[cfg(unix)]
#[test]
fn extensions_are_downloaded_and_brought_up_to_date_from_their_catalog() {
    use broidy_desktop::extension_catalog::Source;
    use broidy_engine::extensions::{Catalog, CatalogExtension, Manifest, VERSION};
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Mutex;
    static GONE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    /// (What stands for the Trash: never that of whoever runs the tests.)
    fn gone(folder: &Path) -> Result<(), String> {
        GONE.lock().unwrap().push(folder.to_path_buf());
        std::fs::remove_dir_all(folder).map_err(|why| why.to_string())
    }
    // One is there already, in an earlier version than the catalog's.
    let old = r#"{"name": "Dots", "description": "Old dots.", "version": "1.0", "author": "Ana",
        "run": ["./run.sh"], "changes": true}"#;
    let (mut harness, folder) = extended("extension-catalog", &[("dots", old, "circle 0 > /dev/null\n")]);
    let kept = folder.join("extensions");
    let catalog = folder.join("catalog");
    {
        let app = app(&mut harness);
        app.discards = gone;
        app.extensions_source = Source::Folder(catalog.clone());
    }
    let put = |file: &str, text: &str| {
        let file = catalog.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    // (The button of that name in a line with something said.)
    let beside = |harness: &Harness<'_, App>, button: &str, said: &str| -> egui::Rect {
        let row = harness.get_by_label(said).rect();
        (harness.query_all_by_label(button))
            .map(|node| node.rect())
            .filter(|rect| rect.left() > row.right() - 1.0)
            .min_by(|one, other| {
                let far = |rect: &egui::Rect| (rect.center().y - row.center().y).abs();
                far(one).total_cmp(&far(other))
            })
            .unwrap_or_else(|| panic!("{button} beside {said}"))
    };
    let click = |harness: &mut Harness<'_, App>, at: egui::Rect| {
        harness.hover_at(at.center());
        harness.run_steps(2);
        harness.drag_at(at.center());
        harness.run_steps(2);
        harness.drop_at(at.center());
        harness.run_steps(4);
    };
    let said = |harness: &Harness<'_, App>, what: &str| harness.query_all_by_label(what).count();

    // With the catalog out of reach, that's said in the list's place,
    // with a way to ask again.
    extension_chosen(&mut harness, "Get Extensions…");
    harness.run_steps(4);
    assert!(app(&mut harness).extensions.is_managing());
    harness.get_by_label("Couldn't load the extensions");
    harness.get_by_label("Check the connection and try again.");
    keep(&mut harness, "extensions-catalog-out-of-reach");

    // The catalog: Dots in a later version, one that reads the design,
    // and one whose index names a file that isn't there.
    let dots = r#"{"name": "Dots", "description": "New dots.", "version": "1.1", "author": "Ana",
        "run": ["./run.sh"], "changes": true}"#;
    let counted = r#"{"name": "Counted", "description": "Says how many objects there are.", "version": "2.0",
        "author": "Bia", "run": ["./lib/run.sh"]}"#;
    let broken = r#"{"name": "Broken", "description": "Half of it is missing.", "version": "0.1",
        "author": "Caio", "run": ["sh", "missing.sh"]}"#;
    put("dots/extension.json", dots);
    put("dots/run.sh", "#!/bin/sh\necho 'New dots'\n");
    put("counted/extension.json", counted);
    put("counted/lib/run.sh", "#!/bin/sh\necho 'Counted'\n");
    put("broken/extension.json", broken);
    let listed = |id: &str, says: &str, files: &[&str]| {
        let files = files.iter().map(|file| (*file).to_string()).collect();
        CatalogExtension::of(id, &Manifest::read(says).unwrap(), files)
    };
    let index = Catalog {
        version: VERSION,
        extensions: vec![
            listed("broken", broken, &["extension.json", "missing.sh"]),
            listed("counted", counted, &["extension.json", "lib/run.sh"]),
            listed("dots", dots, &["extension.json", "run.sh"]),
        ],
    };
    put("index.json", &index.to_json());
    let at = harness.get_by_label("Try again").rect();
    click(&mut harness, at);
    for what in [
        "Counted",
        "2.0",
        "Says how many objects there are.",
        "Reads the design · by Bia",
        "New dots.",
        "1.1",
        "Changes the design · by Ana",
    ] {
        harness.get_by_label(what);
    }
    // What's not there is to download; what's there in another version,
    // to bring up to date.
    assert_eq!((said(&harness, "Download"), said(&harness, "Update")), (2, 1));
    keep(&mut harness, "extensions-catalog");

    // Downloaded, it's a folder among the others, its program one that
    // can be run; it's said to be installed, and is in the menu.
    let at = beside(&harness, "Download", "Counted");
    click(&mut harness, at);
    let program = kept.join("counted/lib/run.sh");
    assert_eq!(
        std::fs::read_to_string(&program).unwrap(),
        "#!/bin/sh\necho 'Counted'\n"
    );
    assert_eq!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o111, 0o111);
    assert_eq!(
        std::fs::read_to_string(kept.join("counted/extension.json")).unwrap(),
        counted
    );
    // (The list's own name, and the row's word.)
    assert_eq!((said(&harness, "Download"), said(&harness, "Installed")), (1, 2));
    let names: Vec<String> = (app(&mut harness).extensions_listed().into_iter())
        .map(|(_, name, _)| name)
        .collect();
    assert_eq!(names, ["Counted", "Dots"]);
    assert!(GONE.lock().unwrap().is_empty());

    // Brought up to date, the one that was there goes to the Trash and
    // the catalog's is in its place.
    let at = beside(&harness, "Update", "New dots.");
    click(&mut harness, at);
    assert_eq!(*GONE.lock().unwrap(), [kept.join("dots")]);
    assert_eq!(std::fs::read_to_string(kept.join("dots/extension.json")).unwrap(), dots);
    assert_eq!(
        std::fs::read_to_string(kept.join("dots/run.sh")).unwrap(),
        "#!/bin/sh\necho 'New dots'\n"
    );
    assert_eq!((said(&harness, "Update"), said(&harness, "Installed")), (0, 3));

    // One that doesn't come whole isn't put there: it says so, and can
    // be asked for again.
    let at = beside(&harness, "Download", "Broken");
    click(&mut harness, at);
    harness.get_by_label("Couldn't download");
    assert!(!kept.join("broken").exists() && app(&mut harness).notice().is_none());
    keep(&mut harness, "extensions-catalog-couldnt");
    put("broken/missing.sh", "echo found\n");
    let at = beside(&harness, "Try again", "Broken");
    click(&mut harness, at);
    assert!(kept.join("broken/missing.sh").is_file());
    assert!(harness.query_by_label("Couldn't download").is_none());
    assert_eq!((said(&harness, "Download"), said(&harness, "Installed")), (0, 4));

    // The other list has them all, as any that are there; and one
    // downloaded is run as any is: asked about, the first time.
    let lists: Vec<egui::Rect> = harness
        .query_all_by_label("Installed")
        .map(|node| node.rect())
        .collect();
    let list = lists
        .into_iter()
        .min_by(|one, other| one.top().total_cmp(&other.top()))
        .unwrap();
    click(&mut harness, list);
    for what in ["Broken", "Counted", "Dots", "1.1", "New dots."] {
        harness.get_by_label(what);
    }
    for name in ["Broken", "Counted", "Dots"] {
        beside(&harness, "Run", name);
    }
    keep(&mut harness, "extensions-catalog-installed");
    let at = beside(&harness, "Run", "Counted");
    click(&mut harness, at);
    assert!(!app(&mut harness).extensions.is_managing() && app(&mut harness).extensions.is_asking());
    harness.get_by_label("It reads this design and can't change it.");
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    let (title, lines) = app(&mut harness).notice().expect("what it printed");
    assert_eq!((title, lines), ("Counted", &["Counted".to_string()][..]));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    // Manage Extensions shows the window at the ones there are; Get
    // Extensions, at the ones to download, asked for anew.
    extension_chosen(&mut harness, "Manage Extensions…");
    harness.run_steps(3);
    beside(&harness, "Run", "Broken");
    assert_eq!(said(&harness, "Download"), 0);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(!app(&mut harness).extensions.is_managing());
    put(
        "index.json",
        &Catalog {
            version: VERSION,
            extensions: Vec::new(),
        }
        .to_json(),
    );
    extension_chosen(&mut harness, "Get Extensions…");
    harness.run_steps(4);
    harness.get_by_label("No extensions to download yet");
    keep(&mut harness, "extensions-catalog-none");
}

#[cfg(unix)]
#[test]
fn extensions_have_buttons_in_the_bar_and_among_the_tools() {
    let star = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black"
        stroke-width="2" stroke-linejoin="round"><path d="M12 3 L14.6 9.2 L21 9.8 L16.2 14 L17.6 20.5 L12 17.2 L6.4 20.5 L7.8 14 L3 9.8 L9.4 9.2 Z"/></svg>"#;
    let barred = r#"{"name": "Bar Circle", "description": "Adds a circle.", "run": ["./run.sh"], "changes": true,
        "button": {"place": "bar", "icon": "star.svg"}}"#;
    let tooled = r#"{"name": "Tool Circle", "run": ["./run.sh"], "changes": true, "button": {"place": "tools"}}"#;
    let plain = r#"{"name": "Menu Circle", "run": ["./run.sh"], "changes": true}"#;
    let later = r#"{"name": "Panel Circle", "run": ["./run.sh"], "button": {"place": "panel"}}"#;
    let (mut harness, folder) = extended(
        "extension-buttons",
        &[
            ("barred", barred, "circle 0 > /dev/null\n"),
            ("tooled", tooled, "circle 1 > /dev/null\n"),
            ("plain", plain, "circle 2 > /dev/null\n"),
            ("later", later, "true\n"),
        ],
    );
    let kept = folder.join("extensions");
    std::fs::write(kept.join("barred/star.svg"), star).unwrap();
    // (A window tall enough for two of them under the tools, in one
    // column.)
    harness.set_size(egui::vec2(1180.0, 860.0));
    app(&mut harness).extensions.relist();
    harness.run_steps(3);

    // One that asks for it is in the bar, after the player's, past a
    // line: by its name, under its picture. One that asks for it is
    // among the tools, under the thread. One that asks for neither, or
    // for somewhere this version doesn't know of, is in the menu alone.
    let bar = harness.get_by_label("Bar Circle").rect();
    let player = harness.get_by_label("Player").rect();
    let export = harness.get_by_label("Export").rect();
    assert!(
        bar.left() > player.right() + 8.0 && bar.left() < player.right() + 20.0,
        "{bar:?} {player:?}"
    );
    assert_eq!((bar.top(), bar.height()), (export.top(), export.height()));
    let tool = harness.get_by_label("Tool Circle").rect();
    let thread = harness.get_by_label("Thread color").rect();
    assert_eq!((tool.left(), tool.size()), (thread.left(), thread.size()));
    assert!(
        tool.top() > thread.bottom() + 8.0 && tool.top() < thread.bottom() + 20.0,
        "{tool:?} {thread:?}"
    );
    assert!(harness.query_by_label("Menu Circle").is_none() && harness.query_by_label("Panel Circle").is_none());
    keep(&mut harness, "extension-buttons");

    // Pressed, it runs as it does from the menu: asked about, the first
    // time; and what it did is one change.
    harness.get_by_label("Bar Circle").click();
    harness.run_steps(3);
    assert!(app(&mut harness).extensions.is_asking());
    harness.get_by_label(EXTENSION_TRUST);
    // (Neither is pressed while that's asked.)
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert_eq!(objects(&mut harness).len(), 1);
    harness.get_by_label("Tool Circle").click();
    harness.run_steps(3);
    assert!(app(&mut harness).extensions.is_asking());
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert_eq!(objects(&mut harness).len(), 2);
    // Let run once, it runs at a press.
    harness.get_by_label("Bar Circle").click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert_eq!(objects(&mut harness).len(), 3);
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::Undo, &ctx);
    harness.run_steps(2);
    assert_eq!(objects(&mut harness).len(), 2);

    // With the tools in two columns, theirs are two to a row.
    std::fs::create_dir_all(kept.join("second")).unwrap();
    std::fs::write(
        kept.join("second/extension.json"),
        r#"{"name": "Another Tool", "run": ["true"], "button": {"place": "tools", "icon": "none.svg"}}"#,
    )
    .unwrap();
    app(&mut harness).extensions.relist();
    harness.run_steps(3);
    // (A picture that isn't there: it's drawn with every extension's.)
    let (one, other) = (
        harness.get_by_label("Another Tool").rect(),
        harness.get_by_label("Tool Circle").rect(),
    );
    assert!(other.top() > one.bottom() && other.left() == one.left());
    harness.get_by_label("Show the tools in two columns").click();
    harness.run_steps(3);
    let (one, other) = (
        harness.get_by_label("Another Tool").rect(),
        harness.get_by_label("Tool Circle").rect(),
    );
    assert!(other.top() == one.top() && other.left() > one.right());
    keep(&mut harness, "extension-buttons-two-columns");

    // More than there's room for: those there's room for are there,
    // clear of what's at the bar's right end and of what's at the
    // tools' foot; the rest are in the menu, as all are.
    for place in 0..30 {
        let id = format!("many-{place:02}");
        std::fs::create_dir_all(kept.join(&id)).unwrap();
        let where_ = if place % 2 == 0 { "bar" } else { "tools" };
        let says = format!(
            r#"{{"name": "Extension Number {place:02} With A Long Name", "run": ["true"], "button": {{"place": "{where_}"}}}}"#
        );
        std::fs::write(kept.join(&id).join("extension.json"), says).unwrap();
    }
    app(&mut harness).extensions.relist();
    harness.run_steps(3);
    let shown = |harness: &Harness<'_, App>, parity: usize| -> Vec<egui::Rect> {
        (0..30)
            .filter(|place| place % 2 == parity)
            .filter_map(|place| {
                let name = format!("Extension Number {place:02} With A Long Name");
                harness.query_by_label(&name).map(|node| node.rect())
            })
            .collect()
    };
    let (in_bar, in_tools) = (shown(&harness, 0), shown(&harness, 1));
    assert!(!in_bar.is_empty() && in_bar.len() < 15, "{}", in_bar.len());
    assert!(!in_tools.is_empty() && in_tools.len() < 15, "{}", in_tools.len());
    let clean = harness.get_by_label("Clean view").rect();
    assert!(
        in_bar
            .iter()
            .all(|button| button.right() < clean.left() - 4.0 && button.width() <= 100.0)
    );
    // (The plug, and over it the Agent panel's button, as tall.)
    let plug = (harness
        .query_all_by_label_contains("MCP Server")
        .map(|node| node.rect()))
    .find(|rect| rect.left() < 80.0)
    .expect("the plug");
    assert!(
        in_tools
            .iter()
            .all(|button| button.bottom() < plug.top() - plug.height())
    );
    keep(&mut harness, "extension-buttons-many");
    assert_eq!(app(&mut harness).extensions_listed().len(), 35);

    // And they wait on a design that isn't being worked on: with a
    // window up over it.
    let ctx = harness.ctx.clone();
    app(&mut harness).run(Command::ManageExtensions, &ctx);
    harness.run_steps(3);
    assert!(app(&mut harness).extensions.is_managing());
    assert!(!app(&mut harness).runs_extensions(&ctx));
}

/// The pictures the README and the guides show, written anew in
/// `docs/images`: the catalog's designs to download and on the start
/// screen, one of them in the work area as the thread it's sewn in, the
/// player part of the way through another, the extensions to download,
/// and the one there is asking what it asks and what it did. Run alone,
/// when the app looks other than it did (it needs Python, which the
/// extension is written in):
/// `cargo test -p broidy-desktop --test screens the_pictures_the_readme_shows -- --ignored`.
#[cfg(unix)]
#[test]
#[ignore = "writes the pictures in docs/images anew"]
fn the_pictures_the_readme_shows() {
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/images");
    std::fs::create_dir_all(&pictures).unwrap();
    // (With the pointer off the window: it's drawn where it is.)
    let shown = |harness: &mut Harness<'_, App>, name: &str| {
        harness.event(egui::Event::PointerGone);
        harness.run_steps(3);
        let picture = harness.render().expect("the screen is drawn");
        picture.save(pictures.join(format!("{name}.png"))).unwrap();
    };
    let click = |harness: &mut Harness<'_, App>, at: egui::Rect| {
        harness.hover_at(at.center());
        harness.run_steps(2);
        harness.drag_at(at.center());
        harness.run_steps(1);
        harness.drop_at(at.center());
        harness.run_steps(4);
    };
    // (Its files in a folder of the tests', named from where it's run:
    // the start screen says where the design picked is.)
    let room = std::env::temp_dir().join(format!("broidy-pictures-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&room);
    std::fs::create_dir_all(room.join("Broidy")).unwrap();
    std::env::set_current_dir(&room).unwrap();
    let home = PathBuf::from("Broidy");
    let mut settings = Settings::kept_in(home.join("settings.json"));
    settings.look.realistic_thread = true;
    let mut harness = harness_at_home(egui::Theme::Light, MenuBar::InWindow, settings);
    app(&mut harness).designs_source = designs_kept();
    app(&mut harness).extensions_source =
        broidy_desktop::extension_catalog::Source::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../extensions"));
    app(&mut harness).agents.listen_at(0);
    app(&mut harness).extensions.search_in(None);
    harness.run_steps(3);

    // The designs to download; and every one of them downloaded, on the
    // start screen.
    harness.get_by_label("Get designs").click();
    harness.run_steps(6);
    settle(&mut harness);
    shown(&mut harness, "get-designs");
    // (The ones further down the list are scrolled to, and are there to
    // press only once they're in sight.)
    let mut none = 0;
    while none < 4 {
        let offered: Vec<egui::Rect> = (buttons_called(&harness, "Download").iter())
            .map(|button| button.rect())
            .collect();
        none = if offered.is_empty() { none + 1 } else { 0 };
        match offered.iter().find(|at| at.top() > 120.0 && at.bottom() < 700.0) {
            Some(at) => click(&mut harness, *at),
            None => {
                harness.hover_at(egui::pos2(590.0, 400.0));
                harness.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                });
                harness.run_steps(3);
            }
        }
    }
    assert_eq!(std::fs::read_dir(home.join("designs")).unwrap().count(), 8);
    buttons_called(&harness, "Done")[0].click();
    harness.run_steps(3);
    settle(&mut harness);
    shown(&mut harness, "start");

    // One of them in the work area, as the thread it's sewn in, with a
    // piece of it picked; and the player, part of the way through
    // another.
    let design = |name: &str| home.join("designs").join(format!("{name}.svg"));
    open_now(&mut harness, &design("Heart Patch"));
    harness.run_steps(6);
    app(&mut harness).tools.take(Tool::Select);
    harness.run_steps(1);
    click_at(&mut harness, -20.0, -12.0);
    harness.run_steps(4);
    shown(&mut harness, "work-area");
    open_now(&mut harness, &design("Star Badge"));
    harness.run_steps(6);
    view_button(&harness, "Player").click();
    harness.run_steps(2);
    let total = app(&mut harness).document().stats.stitches;
    for _ in 0..400 {
        if played(&mut harness) * 5 >= total * 3 {
            break;
        }
        harness.run_steps(1);
    }
    harness.get_by_label("Pause").click();
    harness.run_steps(2);
    shown(&mut harness, "player");
    harness.get_by_label("Close player").click();
    harness.run_steps(3);

    // The extensions to download, the one there is downloaded; it asking
    // what it asks, its button in the bar behind it; and what it did.
    open_now(&mut harness, &design("Butterfly"));
    harness.run_steps(6);
    extension_chosen(&mut harness, "Get Extensions…");
    until(&mut harness, "the catalog", |harness| {
        harness.query_by_label("Download").is_some()
    });
    let at = harness.get_by_label("Download").rect();
    click(&mut harness, at);
    until(&mut harness, "its files", |harness| {
        harness.query_by_label("Download").is_none()
    });
    shown(&mut harness, "extensions");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    harness.get_by_label("Scatter Stars").click();
    harness.run_steps(4);
    shown(&mut harness, "extension-asking");
    let sewn = objects(&mut harness).len();
    run_button(&harness).click();
    harness.run_steps(2);
    until(&mut harness, "its end", |harness| !app(harness).extensions.is_running());
    assert!(objects(&mut harness).len() > sewn, "{:?}", app(&mut harness).notice());
    harness.key_press(egui::Key::Enter);
    harness.run_steps(4);
    shown(&mut harness, "extension-ran");
    drop(harness);
    std::fs::remove_dir_all(room).unwrap();
}

/// A machine made up at an address and folders that stand for drives:
/// what the app sends with in these tests, never the computer's own
/// network or drives. `files`: what Add Files… is answered with.
fn sends_with(
    harness: &mut Harness<'_, App>,
    machine: &broidy_desktop::wifi::Pretend,
    drives: &broidy_desktop::drives::Folders,
    files: fn(Option<&Path>) -> Vec<PathBuf>,
) {
    app(harness).send_means = broidy_desktop::send::Means {
        network: std::sync::Arc::new(machine.clone()),
        drives: std::sync::Arc::new(drives.clone()),
        files,
    };
}

/// Draws until the Send to Machine window has looked, read and sent
/// all it was about to.
fn sent(harness: &mut Harness<'_, App>) {
    for _ in 0..200 {
        harness.run_steps(2);
        if app(harness).sending().is_none_or(|window| !window.is_busy()) {
            harness.run_steps(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("the Send to Machine window is still busy");
}

/// What the Send to Machine window says where a drive would be, with
/// none plugged in.
const NO_DRIVE: &str = "USB drive, None plugged in: plug one in to send to it.";

/// What the Send to Machine window says of a design in its list.
fn said_of(harness: &Harness<'_, App>, name: &str) -> String {
    (harness.query_all_by_role(egui::accesskit::Role::Label))
        .filter_map(|node| node.accesskit_node().value().or(node.accesskit_node().label()))
        .find(|said| said.starts_with(&format!("{name}, ")))
        .unwrap_or_else(|| panic!("{name} is in the list"))
}

/// The designs in the Send to Machine window, and what came of each.
fn sent_designs(harness: &mut Harness<'_, App>) -> Vec<(String, broidy_desktop::send::State)> {
    app(harness).sending().expect("the window is open").designs()
}

#[test]
fn send_is_after_export_and_sends_the_design_thats_open_to_the_machine_on_the_network() {
    use broidy_desktop::send::{Place, State};
    let folder = folder("send-wifi");
    let mut settings = Settings::default();
    settings.makes_for(Some("brother-nv880e"));
    let mut harness = harness_remembering(egui::Theme::Light, MenuBar::InWindow, 0.25, settings);
    harness.run_steps(2);
    let machine = broidy_desktop::wifi::Pretend::new("192.168.0.23", "NV880E");
    let drives = broidy_desktop::drives::Folders::default();
    sends_with(&mut harness, &machine, &drives, |_| Vec::new());
    open_now(&mut harness, &folder.join("Rose.pes"));
    harness.run_steps(2);

    // In the bar, just after Export; and in the File menu, under it.
    let (export, send) = (
        harness.get_by_label("Export").rect(),
        harness.get_by_label("Send to Machine").rect(),
    );
    assert!((send.left() - export.right() - 4.0).abs() < 0.5, "{export:?} {send:?}");
    assert!((send.center().y - export.center().y).abs() < 0.5);
    harness.get_by_label("File").click();
    harness.run_steps(4);
    let (export, send) = (
        harness.get_by_label_contains("Export…").rect(),
        harness.get_by_label_contains("Send to Machine…").rect(),
    );
    assert!(send.top() >= export.bottom() - 0.5 && send.top() < export.bottom() + 8.0);
    harness.get_by_label_contains("Send to Machine…").click();
    harness.run_steps(4);

    // The window: for the machine new designs are made for, as the
    // file it reads; the design that's open in its list; and the
    // machine found on the network, the one place there is, chosen.
    sent(&mut harness);
    let window = app(&mut harness).sending().expect("the window is open");
    let (is_for, kind) = window.is_for();
    assert_eq!(
        is_for.map(|machine| machine.name.as_str()),
        Some("Brother Innov-is NV880E")
    );
    assert_eq!(kind, Format::Pes);
    assert_eq!(window.sends_to(), Some(&Place::Machine("192.168.0.23".into())));
    assert_eq!(sent_designs(&mut harness), [("Rose".to_string(), State::Waiting)]);
    harness.get_by_label("Machine: Brother Innov-is NV880E");
    harness.get_by_label("File: .pes");
    let place = harness.get_by_label("NV880E, Wi-Fi · 192.168.0.23 · 160 × 260 mm · 4.2 MB free");
    assert_eq!(place.accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    let said = said_of(&harness, "Rose");
    assert!(said.contains(" mm · ") && said.ends_with(" stitches"), "{said}");
    // With no drive plugged in, the way onto one is still there to see,
    // under the machine.
    let (machine_row, no_drive) = (
        harness.get_by_label_contains("NV880E, Wi-Fi").rect(),
        harness.get_by_label(NO_DRIVE).rect(),
    );
    assert!(no_drive.top() > machine_row.bottom() && no_drive.width() == machine_row.width());
    keep(&mut harness, "send");

    // Sent: the machine has the design's file, under the name it gave
    // it, and its address is remembered.
    harness.get_by_label("Send 1 design").click();
    sent(&mut harness);
    assert_eq!(
        sent_designs(&mut harness),
        [("Rose".to_string(), State::Sent("32769.PES".into()))]
    );
    // (It's open in a tab: what's sent is the design as it is there,
    // written as the machine's file.)
    let lock = app(&mut harness).document().design.settings.lock;
    let written = formats::write(&app(&mut harness).document().plan, Format::Pes, lock).unwrap();
    assert!(machine.sent() == [written], "the machine has the design as a .pes");
    harness.get_by_label("Rose, Sent as 32769.PES");
    harness.get_by_label("On the machine, they're with the patterns received over the wireless network.");
    assert_eq!(app(&mut harness).settings.sent_to.as_deref(), Some("192.168.0.23"));
    // (Nothing more to send: the button waits.)
    assert!(harness.query_by_label("Send 1 design").is_none());
    keep(&mut harness, "send-sent");

    // A drive plugged in is seen by itself, with no Refresh: it's
    // listed where it was said there's none, and the machine is still
    // where they're sent. Pulled out, it's gone as it came.
    let stick = folder.join("stick");
    std::fs::create_dir_all(&stick).unwrap();
    drives.plug("STICK", "Generic Flash Disk", &stick, Some(7_200_000_000));
    until(&mut harness, "the drive plugged in is listed", |harness| {
        harness.query_by_label("STICK, USB drive · 7.2 GB free").is_some()
    });
    assert!(harness.query_by_label(NO_DRIVE).is_none());
    assert_eq!(
        app(&mut harness).sending().unwrap().sends_to(),
        Some(&Place::Machine("192.168.0.23".into()))
    );
    drives.pull(&stick);
    until(&mut harness, "the drive pulled out is gone", |harness| {
        harness.query_by_label(NO_DRIVE).is_some()
    });
    assert!(harness.query_by_label_contains("STICK, USB drive").is_none());

    // Escape puts it away; from the bar it's there again, and the
    // machine sent to last is asked first.
    key(&mut harness, egui::Key::Escape);
    assert!(app(&mut harness).sending().is_none());
    harness.get_by_label("Send to Machine").click();
    harness.run_steps(2);
    sent(&mut harness);
    let window = app(&mut harness).sending().expect("the window is open");
    assert_eq!(window.sends_to(), Some(&Place::Machine("192.168.0.23".into())));
    std::fs::remove_dir_all(folder).unwrap();
}

fn added_files() -> Vec<PathBuf> {
    let folder = std::env::temp_dir().join(format!("broidy-screens-send-many-{}", std::process::id()));
    vec![folder.join("Torn.pes"), folder.join("Marigold.dst")]
}

#[test]
fn several_designs_are_sent_at_once_to_a_usb_drive_or_to_the_machine() {
    use broidy_desktop::send::{Place, State, Why};
    use broidy_desktop::wifi::NotSent;
    let folder = folder("send-many");
    let stick = folder.join("stick");
    std::fs::create_dir_all(&stick).unwrap();
    let (mut harness, files) = at_home_with_five(&folder, egui::Theme::Light);
    let machine = broidy_desktop::wifi::Pretend::new("192.168.0.23", "NV880E");
    let drives = broidy_desktop::drives::Folders::default();
    drives.plug("STICK", "Generic Flash Disk", &stick, Some(7_200_000_000));
    sends_with(&mut harness, &machine, &drives, |at| {
        assert!(at.is_some_and(|at| at.ends_with(format!("broidy-screens-send-many-{}", std::process::id()))));
        added_files()
    });

    // On the start screen, Send is after Export, and is of the design
    // that's picked: read from its file, with no tab made of it.
    let (export, send) = (
        harness.get_by_label("Export").rect(),
        harness.get_by_label("Send").rect(),
    );
    assert!((send.left() - export.right() - 8.0).abs() < 0.5, "{export:?} {send:?}");
    key(&mut harness, egui::Key::ArrowRight);
    assert_eq!(picked_file(&mut harness), Some(files[1].clone()));
    harness.get_by_label("Send").click();
    harness.run_steps(3);
    sent(&mut harness);
    assert_eq!(sent_designs(&mut harness), [("Bluebell".to_string(), State::Waiting)]);
    assert_eq!(app(&mut harness).tab_names(), ["Untitled"]);
    // For any machine, a .pes; and with two places to send to, none is
    // chosen yet, which is said.
    harness.get_by_label("Machine: Any machine");
    harness.get_by_label("File: .pes");
    harness.get_by_label_contains("NV880E, Wi-Fi");
    harness.get_by_label("STICK, USB drive · 7.2 GB free");
    assert_eq!(app(&mut harness).sending().unwrap().sends_to(), None);
    harness.get_by_label("Choose where to send.");

    // More designs: from the files opened lately that aren't in the
    // list, and from anywhere.
    harness.get_by_label("Add").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Bluebell.svg").is_none());
    harness.get_by_label("Peony.vp3");
    harness.get_by_label("Rose.pes").click();
    harness.run_steps(3);
    harness.get_by_label("Add").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Rose.pes").is_none());
    harness.get_by_label("Add Files…").click();
    harness.run_steps(3);
    sent(&mut harness);
    let names: Vec<String> = (sent_designs(&mut harness).into_iter()).map(|(name, _)| name).collect();
    assert_eq!(names, ["Bluebell", "Rose", "Torn", "Marigold"]);
    // One that can't be read says why, and isn't among those to send.
    assert!(!said_of(&harness, "Torn").contains("stitches"));

    // To the drive: each as a .pes under its own name, the machine's
    // file that's one already as it was read.
    harness.get_by_label_contains("STICK, USB drive").click();
    harness.run_steps(3);
    assert_eq!(
        app(&mut harness).sending().unwrap().sends_to(),
        Some(&Place::Drive(stick.clone()))
    );
    keep(&mut harness, "send-many");
    harness.get_by_label("Send 3 designs").click();
    sent(&mut harness);
    let states = sent_designs(&mut harness);
    assert_eq!(states[0].1, State::Sent("Bluebell.pes".into()));
    assert_eq!(states[1].1, State::Sent("Rose.pes".into()));
    assert_eq!(states[2].1, State::Waiting);
    assert_eq!(states[3].1, State::Sent("Marigold.pes".into()));
    assert!(
        std::fs::read(stick.join("Rose.pes")).unwrap() == std::fs::read(&files[0]).unwrap(),
        "the .pes is on the drive as it was read"
    );
    for written in ["Bluebell.pes", "Marigold.pes"] {
        assert!(
            std::fs::read(stick.join(written)).unwrap().starts_with(b"#PES"),
            "{written}"
        );
    }
    harness.get_by_label("Eject the drive before unplugging it.");
    keep(&mut harness, "send-many-sent");

    // Eject lets the drive go, and says it can be unplugged. Till the
    // system answers, the window is busy with it.
    let slow = drives.hold();
    harness.get_by_label("Eject STICK").click();
    harness.run_steps(3);
    assert!(app(&mut harness).sending().unwrap().is_busy());
    drop(slow);
    sent(&mut harness);
    assert!(harness.query_by_label_contains("STICK, USB drive").is_none());
    harness.get_by_label("STICK can be unplugged now.");
    assert_eq!(app(&mut harness).sending().unwrap().sends_to(), None);

    // One is taken off the list by its cross.
    harness.get_by_label("Remove Torn").click();
    harness.run_steps(3);
    assert_eq!(sent_designs(&mut harness).len(), 3);

    // To the machine, they're all to be sent again. One larger than it
    // takes says so, and the rest are tried.
    machine.set(|info, _| info.most = Some(10));
    harness.get_by_label_contains("NV880E, Wi-Fi").click();
    harness.run_steps(3);
    harness.get_by_label("Send 3 designs").click();
    sent(&mut harness);
    for (name, state) in sent_designs(&mut harness) {
        let State::NotSent(Why::Machine(NotSent::TooLarge { most: 10, .. })) = state else {
            panic!("{name}: {state:?}");
        };
    }
    assert!(machine.sent().is_empty());
    let said = said_of(&harness, "Rose");
    assert!(said.ends_with("the machine takes 1 KB at most."), "{said}");
    // A machine that doesn't answer isn't asked for each of the rest.
    machine.set(|info, _| info.most = Some(3_000_000));
    machine.turn(false);
    harness.get_by_label("Send 3 designs").click();
    sent(&mut harness);
    let states = sent_designs(&mut harness);
    assert!(
        matches!(&states[0].1, State::NotSent(Why::Machine(NotSent::Unreached(_)))),
        "{states:?}"
    );
    assert_eq!((&states[1].1, &states[2].1), (&State::Waiting, &State::Waiting));
    // Back on, they go, each under the name the machine gives it.
    machine.turn(true);
    harness.get_by_label("Send 3 designs").click();
    sent(&mut harness);
    let states: Vec<State> = (sent_designs(&mut harness).into_iter())
        .map(|(_, state)| state)
        .collect();
    assert_eq!(
        states,
        ["32769.PES", "32770.PES", "32771.PES"].map(|named| State::Sent(named.into()))
    );
    assert_eq!(machine.sent().len(), 3);
    assert!(
        machine.sent()[1] == std::fs::read(&files[0]).unwrap(),
        "the .pes as it was read"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_machine_that_isnt_found_is_asked_at_its_address_and_the_kind_of_file_is_chosen() {
    use broidy_desktop::send::{Place, State, Why};
    use broidy_desktop::wifi::NotSent;
    let folder = folder("send-address");
    let mut harness = harness(egui::Theme::Dark, MenuBar::InWindow);
    harness.run_steps(2);
    let machine = broidy_desktop::wifi::Pretend::new("10.0.0.7", "Sewing room");
    machine.turn(false);
    let drives = broidy_desktop::drives::Folders::default();
    sends_with(&mut harness, &machine, &drives, |_| Vec::new());
    open_now(&mut harness, &folder.join("Marigold.dst"));
    harness.run_steps(2);
    harness.get_by_label("Send to Machine").click();
    harness.run_steps(3);
    sent(&mut harness);

    // Nowhere to send: that's said, with what to do, and the button
    // waits.
    harness.get_by_label_contains("No machine found on the network.");
    harness.get_by_label(NO_DRIVE);
    harness.get_by_label("Choose where to send.");
    keep(&mut harness, "send-nowhere");
    // A drive plugged in then, the one place there is, is where they're
    // sent, by itself; pulled out, there's nowhere again.
    let stick = folder.join("stick");
    std::fs::create_dir_all(&stick).unwrap();
    drives.plug("STICK", "Generic Flash Disk", &stick, None);
    until(&mut harness, "the drive plugged in is chosen", |harness| {
        (harness.query_by_label("STICK, USB drive"))
            .is_some_and(|drive| drive.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
    });
    assert_eq!(
        app(&mut harness).sending().unwrap().sends_to(),
        Some(&Place::Drive(stick.clone()))
    );
    drives.pull(&stick);
    until(&mut harness, "the drive pulled out is gone", |harness| {
        harness.query_by_label(NO_DRIVE).is_some()
    });
    assert_eq!(app(&mut harness).sending().unwrap().sends_to(), None);
    // An address typed where no machine answers.
    let address = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Machine's address"))
        .expect("the address' field");
    address.focus();
    address.type_text("10.0.0.7");
    harness.run_steps(3);
    harness.get_by_label("Connect").click();
    harness.run_steps(3);
    sent(&mut harness);
    harness.get_by_label("No machine answered at 10.0.0.7. (Couldn't connect to the machine.)");
    // The machine on: it's found there, and it's where they're sent.
    machine.turn(true);
    harness.get_by_label("Connect").click();
    harness.run_steps(3);
    sent(&mut harness);
    harness.get_by_label_contains("Sewing room, Wi-Fi");
    assert!(harness.query_by_label_contains("No machine answered").is_none());
    assert_eq!(
        app(&mut harness).sending().unwrap().sends_to(),
        Some(&Place::Machine("10.0.0.7".into()))
    );
    // Looked for again, it's asked at its address as before.
    harness.get_by_label("Refresh").click();
    harness.run_steps(3);
    sent(&mut harness);
    harness.get_by_label_contains("Sewing room, Wi-Fi");

    // The kind of file is chosen from its box: one these machines
    // don't read over the network isn't sent, and says so.
    let choose = |harness: &mut Harness<'_, App>, now: &str, kind: &str| {
        harness.get_by_label(&format!("File: {now}")).click();
        harness.run_steps(4);
        harness.get_by_label(kind).click();
        harness.run_steps(4);
    };
    choose(&mut harness, ".pes", ".jef");
    assert_eq!(app(&mut harness).sending().unwrap().is_for().1, Format::Jef);
    harness.get_by_label("Send 1 design").click();
    sent(&mut harness);
    assert_eq!(
        sent_designs(&mut harness)[0].1,
        State::NotSent(Why::Machine(NotSent::NotRead("jef".into())))
    );
    harness.get_by_label("Marigold, The machine doesn't read .jef files over the network.");
    keep(&mut harness, "send-not-read");
    // As a .dst, it goes: the design as it is in its tab, written so.
    choose(&mut harness, ".jef", ".dst");
    harness.get_by_label("Send 1 design").click();
    sent(&mut harness);
    assert_eq!(sent_designs(&mut harness)[0].1, State::Sent("32769.PES".into()));
    let lock = app(&mut harness).document().design.settings.lock;
    let written = formats::write(&app(&mut harness).document().plan, Format::Dst, lock).unwrap();
    assert!(machine.sent() == [written], "the machine has the design as a .dst");
    std::fs::remove_dir_all(folder).unwrap();
}
