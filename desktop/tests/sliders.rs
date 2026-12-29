//! The app's sliders (since 0.4.1): where each comes set is marked on
//! its rail, its knob is caught there as it's pressed or dragged, and
//! two clicks put it back there, one change to go back over.
//!
//! The window is the harness's and so is its time. Nothing here reaches
//! a dialog, the clipboard or the settings of whoever runs it.

use broidy_desktop::app::{App, Command, MenuBar};
use broidy_desktop::clipboard::Clipboard;
use broidy_desktop::panels::Panel;
use broidy_desktop::settings::Settings;
use broidy_desktop::shapes;
use broidy_desktop::theme;
use broidy_desktop::tools::{Asked, Tool, ToolSettings};
use broidy_engine::geom::pt;
use broidy_engine::model::{CouchingStitch, Object, Stitch};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::path::Path;

/// A frame of the harness, seconds: two clicks a few frames apart are
/// within the time two clicks are a double-click in.
const FRAME: f32 = 0.05;

/// The app in the work area on a new design, with a tool in hand.
fn at_work<'a>(theme: egui::Theme, tool: Tool) -> Harness<'a, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(move |created| {
            let mut app = App::new(&created.egui_ctx, Settings::default(), MenuBar::Systems);
            // (Never the clipboard of whoever runs the tests, and never a
            // dialog of the system's: a file or a folder asked for is none.)
            app.clipboard = Clipboard::Handed(None);
            app.import_file = |_| None;
            app.export_folder = |_| None;
            app.run(Command::New, &created.egui_ctx);
            app
        });
    harness.run_steps(3);
    app(&mut harness).tools.take(tool);
    harness.run_steps(3);
    harness
}

/// The app at work with a ready shape picked in the middle of the hoop
/// and the Stitch panel given the side: the panels over it folded to
/// their heads.
fn at_stitches<'a>(theme: egui::Theme, shaped: &str) -> Harness<'a, App> {
    let mut harness = at_work(theme, Tool::Select);
    for over in [Panel::Layers, Panel::Sequence] {
        app(&mut harness).settings.collapses(over.name(), true);
    }
    harness.run_steps(2);
    let shape = shapes::item(shaped, &Settings::default()).unwrap();
    app(&mut harness).give(Asked::Shape(shape));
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

/// Keeps a picture of a part of the screen, each of its dots so many
/// across, where a folder for them is named.
fn keep_close(harness: &mut Harness<'_, App>, name: &str, part: egui::Rect, times: u32) {
    let Some(folder) = std::env::var_os("BROIDY_SCREENS") else {
        return;
    };
    let picture = harness.render().expect("the screen is drawn");
    let (left, top) = ((part.left() * 2.0) as u32, (part.top() * 2.0) as u32);
    let (wide, tall) = ((part.width() * 2.0) as u32, (part.height() * 2.0) as u32);
    let part = image::imageops::crop_imm(&picture, left, top, wide, tall).to_image();
    let close = image::imageops::resize(&part, wide * times, tall * times, image::imageops::FilterType::Nearest);
    std::fs::create_dir_all(&folder).unwrap();
    close.save(Path::new(&folder).join(format!("{name}.png"))).unwrap();
}

fn objects(harness: &mut Harness<'_, App>) -> Vec<Object> {
    app(harness).document().design.objects.clone()
}

/// How the one object there is is sewn.
fn sewn(harness: &mut Harness<'_, App>) -> Stitch {
    objects(harness)[0].stitch.clone()
}

/// A slider, by the name it's told by.
fn slider<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    (harness.query_all_by_role(egui::accesskit::Role::Slider))
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(name))
        })
        .unwrap_or_else(|| panic!("a slider for {name}"))
}

/// A slider, scrolled to where it's out of sight: where it is.
fn found(harness: &mut Harness<'_, App>, name: &str) -> egui::Rect {
    slider(harness, name).scroll_to_me();
    harness.run_steps(6);
    slider(harness, name).rect()
}

/// Where along a slider a value is that's `share` of the way from its
/// least to its most: along its rail, which its knob's middle goes
/// along, half the knob (8) short of each end.
fn along(slider: egui::Rect, share: f64) -> egui::Pos2 {
    let rail = slider.shrink2(egui::vec2(8.0, 0.0));
    egui::pos2(rail.left() + rail.width() * share as f32, rail.center().y)
}

/// Presses at a point of the screen, and holds.
fn press(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
}

/// Goes to a point of the screen with the button held.
fn carry(harness: &mut Harness<'_, App>, to: egui::Pos2) {
    harness.hover_at(to);
    harness.run_steps(1);
}

fn let_go(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.drop_at(at);
    harness.run_steps(3);
}

/// Presses at one point, goes to another with the button held, and lets
/// go there.
fn drag(harness: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2) {
    press(harness, from);
    carry(harness, to);
    let_go(harness, to);
}

/// A click: pressed and let go at a point, a frame apart.
fn click(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.drag_at(at);
    harness.run_steps(1);
    harness.drop_at(at);
    harness.run_steps(1);
}

/// Two clicks at a point, as a hand makes them: each pressed and let go
/// a frame apart, the second straight after the first.
fn click_twice(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    click(harness, at);
    click(harness, at);
    harness.run_steps(3);
}

/// A modifier key held from here on, or let go.
fn held(harness: &mut Harness<'_, App>, keys: egui::Modifiers) {
    harness.event(egui::Event::ModifiersChanged(keys));
    harness.run_steps(1);
}

fn undo(harness: &mut Harness<'_, App>) {
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(3);
}

/// The color the window is drawn in at a point of it.
fn seen_at(harness: &mut Harness<'_, App>, at: egui::Pos2) -> [u8; 4] {
    let picture = harness.render().expect("the screen is drawn");
    picture.get_pixel((at.x * 2.0) as u32, (at.y * 2.0) as u32).0
}

/// A kind's tile in the Stitch panel, pressed: the highest of what's
/// called that.
fn tap(harness: &mut Harness<'_, App>, name: &str) {
    let tile = |harness: &Harness<'_, App>| {
        (harness.query_all_by_label(name))
            .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
            .unwrap_or_else(|| panic!("a tile for {name}"))
            .rect()
    };
    (harness.query_all_by_label(name))
        .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap_or_else(|| panic!("a tile for {name}"))
        .scroll_to_me();
    harness.run_steps(6);
    let at = tile(harness).center();
    click(harness, at);
    harness.run_steps(3);
}

/// The eraser's Size, in the bar under the cloth: 1 to 40 mm by halves,
/// 3 mm as it comes.
const ERASER: (f64, f64) = (1.0, 40.0);

fn eraser_share(mm: f64) -> f64 {
    (mm - ERASER.0) / (ERASER.1 - ERASER.0)
}

fn eraser(harness: &mut Harness<'_, App>) -> f64 {
    app(harness).tools.set.eraser_size
}

#[test]
fn a_slider_marks_where_it_comes_set_and_one_that_comes_nowhere_has_no_mark() {
    for (theme, named) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
        let mut harness = at_work(theme, Tool::Eraser);
        let colors = theme::palette(&harness.ctx);
        let mark = colors.text_secondary.to_array();
        let usual = ToolSettings::default().eraser_size;
        assert_eq!(eraser(&mut harness), usual);
        let size = slider(&harness, "Size").rect();
        // (Its rail is 4 tall: 4 over its middle is over the rail, and
        // within the mark, which is 10 tall.)
        let over = egui::vec2(0.0, -4.0);
        let under = egui::vec2(0.0, 4.0);
        let marked = along(size, eraser_share(usual));
        // As it comes, its knob is over where it comes set: the knob's
        // white is all there is to see there.
        assert_eq!(
            seen_at(&mut harness, marked + over),
            [255, 255, 255, 255],
            "{named}: the knob, as it comes"
        );
        keep(&mut harness, &format!("slider-at-default-{named}"));
        keep_close(
            &mut harness,
            &format!("slider-at-default-close-{named}"),
            size.expand(8.0),
            6,
        );
        // Set otherwise, the place it comes at is marked: a tick across
        // the rail, in the quiet text's color, 2 wide and no wider.
        drag(&mut harness, marked, along(size, eraser_share(20.0)));
        assert_eq!(eraser(&mut harness), 20.0);
        let ground = seen_at(&mut harness, marked + over + egui::vec2(0.0, -4.0));
        assert_ne!(ground, mark, "{named}: the bar's own color isn't the mark's");
        for (place, at) in [("over the rail", marked + over), ("under the rail", marked + under)] {
            assert_eq!(seen_at(&mut harness, at), mark, "{named}: the mark {place}, at {at:?}");
        }
        for aside in [-3.0, 3.0] {
            let at = marked + over + egui::vec2(aside, 0.0);
            assert_eq!(seen_at(&mut harness, at), ground, "{named}: beside the mark, at {at:?}");
        }
        // (No taller than 10: 7 over the rail's middle is the bar.)
        assert_eq!(seen_at(&mut harness, marked + egui::vec2(0.0, -7.0)), ground, "{named}");
        keep(&mut harness, &format!("slider-away-from-default-{named}"));
        keep_close(
            &mut harness,
            &format!("slider-away-from-default-close-{named}"),
            size.expand(8.0),
            6,
        );
        // Under the knob again once it's back: nothing of the mark shows.
        drag(&mut harness, along(size, eraser_share(20.0)), marked);
        assert_eq!(eraser(&mut harness), usual);
        assert_eq!(seen_at(&mut harness, marked + over), [255, 255, 255, 255], "{named}");

        // A tartan's stripe is as wide as its sett has it: it comes
        // nowhere, and its slider has no mark wherever its knob is.
        let mut harness = at_stitches(theme, "square");
        tap(&mut harness, "Tartan");
        let stripe = found(&mut harness, "Stripe 1");
        let ground = seen_at(&mut harness, along(stripe, 0.97) + egui::vec2(0.0, -8.0));
        drag(&mut harness, along(stripe, 0.5), along(stripe, 1.0));
        let stripe = found(&mut harness, "Stripe 1");
        // (All along the rail short of the knob, 4 over its middle is
        // the panel and nothing else.)
        let picture = harness.render().expect("the screen is drawn");
        let knob = along(stripe, 1.0).x;
        let mut x = stripe.left();
        while x < knob - 10.0 {
            let seen = picture
                .get_pixel((x * 2.0) as u32, ((stripe.center().y - 4.0) * 2.0) as u32)
                .0;
            assert_eq!(seen, ground, "{named}: a mark on a stripe's slider, at {x}");
            x += 0.5;
        }
        keep(&mut harness, &format!("slider-no-default-{named}"));
        keep_close(
            &mut harness,
            &format!("slider-no-default-close-{named}"),
            stripe.expand(8.0),
            6,
        );
    }
}

#[test]
fn a_sliders_knob_is_caught_where_it_comes_set_and_let_go_past_it_and_not_with_command_held() {
    let mut harness = at_work(egui::Theme::Light, Tool::Eraser);
    let usual = ToolSettings::default().eraser_size;
    let size = slider(&harness, "Size").rect();
    let marked = along(size, eraser_share(usual));
    let aside = |by: f32| marked + egui::vec2(by, 0.0);
    // (A millimetre is 3.9 along this rail, and it's set by halves: 3
    // along from where it comes set is 4 mm, and 6 along is 4.5.)
    let far = along(size, eraser_share(30.0));
    press(&mut harness, far);
    assert_eq!(eraser(&mut harness), 30.0);
    // Dragged to just short of where it comes set: it's set there.
    carry(&mut harness, aside(3.0));
    assert_eq!(eraser(&mut harness), usual, "3 short of it, from above");
    carry(&mut harness, aside(4.0));
    assert_eq!(eraser(&mut harness), usual, "4 short of it");
    // Dragged on past it, it's let go: and caught again from the other
    // side.
    carry(&mut harness, aside(-6.0));
    assert_eq!(eraser(&mut harness), 1.5, "6 past it");
    carry(&mut harness, aside(-3.0));
    assert_eq!(eraser(&mut harness), usual, "3 short of it, from below");
    carry(&mut harness, aside(6.0));
    assert_eq!(eraser(&mut harness), 4.5, "6 past it, the other way");
    // With Command held it goes where it's taken, caught nowhere: what
    // could be set beside where it comes set can be still.
    held(&mut harness, egui::Modifiers::COMMAND);
    carry(&mut harness, aside(3.0));
    assert_eq!(eraser(&mut harness), 4.0, "3 from it, with Command held");
    carry(&mut harness, aside(-3.0));
    assert_eq!(eraser(&mut harness), 2.0, "3 from it the other way, with Command held");
    // (Let go of, it's caught where the pointer is.)
    held(&mut harness, egui::Modifiers::NONE);
    carry(&mut harness, aside(-3.0));
    assert_eq!(eraser(&mut harness), usual);
    let_go(&mut harness, aside(-3.0));
    assert_eq!(eraser(&mut harness), usual);
    // A press beside it is caught as a drag is, and not with Command.
    drag(&mut harness, marked, far);
    click(&mut harness, aside(3.0));
    assert_eq!(eraser(&mut harness), usual, "pressed 3 from it");
    drag(&mut harness, marked, far);
    held(&mut harness, egui::Modifiers::COMMAND);
    click(&mut harness, aside(3.0));
    held(&mut harness, egui::Modifiers::NONE);
    assert_eq!(eraser(&mut harness), 4.0, "pressed 3 from it, with Command held");
    // The arrows step it as they did, from where it comes set and
    // through it.
    drag(&mut harness, aside(3.0), marked);
    assert_eq!(eraser(&mut harness), usual);
    slider(&harness, "Size").focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(eraser(&mut harness), 3.5);
    harness.key_press(egui::Key::ArrowLeft);
    harness.key_press(egui::Key::ArrowLeft);
    harness.run_steps(2);
    assert_eq!(eraser(&mut harness), 2.5);
    harness.key_press(egui::Key::ArrowRight);
    harness.run_steps(2);
    assert_eq!(eraser(&mut harness), usual);

    // A number typed is the number typed, however near: an eye's Look
    // across, which comes at none, typed as 2%.
    let mut harness = at_work(egui::Theme::Light, Tool::Eye);
    for over in [Panel::Layers, Panel::Sequence] {
        app(&mut harness).settings.collapses(over.name(), true);
    }
    let middle = app(&mut harness).on_screen(pt(0.0, 0.0));
    click(&mut harness, middle);
    harness.run_steps(3);
    let look = |harness: &mut Harness<'_, App>| {
        let design = &app(harness).document().design;
        let eye = design
            .groups
            .iter()
            .find_map(|group| match group.smart.as_ref().map(|smart| &smart.of) {
                Some(broidy_engine::model::SmartKind::Eye(eye)) => Some(eye.look.x),
                _ => None,
            });
        eye.expect("an eye")
    };
    assert_eq!(look(&mut harness), 0.0);
    let across = found(&mut harness, "Look across");
    // (Its slider is 1% for each 1.2 or so along it: 2% is within the
    // catch's reach, and slid there it's none.)
    drag(&mut harness, along(across, 0.8), along(across, 0.51));
    assert_eq!(look(&mut harness), 0.0, "slid to 2%");
    let field = (harness.query_all_by_role(egui::accesskit::Role::TextInput))
        .find(|node| node.accesskit_node().label().as_deref() == Some("Look across"))
        .expect("Look across's field")
        .rect();
    click(&mut harness, field.center());
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(1);
    harness.event(egui::Event::Text("2".into()));
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(look(&mut harness), 0.02, "typed as 2%");
}

#[test]
fn two_clicks_on_a_slider_put_it_back_where_it_comes_set_as_one_change() {
    // In the bar under the cloth: the eraser's Size, set to 20 mm; two
    // clicks on its rail at 30 mm and it's 3 mm again, not 30.
    let mut harness = at_work(egui::Theme::Light, Tool::Eraser);
    let usual = ToolSettings::default().eraser_size;
    let size = slider(&harness, "Size").rect();
    drag(
        &mut harness,
        along(size, eraser_share(usual)),
        along(size, eraser_share(20.0)),
    );
    assert_eq!(eraser(&mut harness), 20.0);
    // (One click sets it where it's clicked, as it did.)
    click(&mut harness, along(size, eraser_share(30.0)));
    assert_eq!(eraser(&mut harness), 30.0);
    harness.run_steps(12);
    click_twice(&mut harness, along(size, eraser_share(10.0)));
    assert_eq!(eraser(&mut harness), usual, "two clicks on the rail");
    // On its knob too, wherever that is.
    drag(
        &mut harness,
        along(size, eraser_share(usual)),
        along(size, eraser_share(20.0)),
    );
    harness.run_steps(12);
    click_twice(&mut harness, along(size, eraser_share(20.0)));
    assert_eq!(eraser(&mut harness), usual, "two clicks on the knob");
    // Two clicks further apart than a double-click's are two clicks.
    click(&mut harness, along(size, eraser_share(30.0)));
    harness.run_steps(12);
    click(&mut harness, along(size, eraser_share(30.0)));
    assert_eq!(eraser(&mut harness), 30.0, "two clicks, slowly");

    // In the design: a couching's Spacing, dragged from where it comes
    // (one change), then put back by two clicks elsewhere on its rail
    // (one change more, and no third for where the first click landed).
    let mut harness = at_stitches(egui::Theme::Light, "circle");
    tap(&mut harness, "Couching");
    let spacing = |harness: &mut Harness<'_, App>| match sewn(harness) {
        Stitch::Couching(yarn) => yarn.spacing_sewn(),
        other => panic!("{other:?}"),
    };
    let (closest, furthest) = CouchingStitch::SPACINGS;
    let share = |mm: f64| (mm - closest) / (furthest - closest);
    let usual = CouchingStitch::default().spacing_sewn();
    assert_eq!(spacing(&mut harness), usual);
    let as_it_came = objects(&mut harness);
    let rail = found(&mut harness, "Spacing");
    drag(&mut harness, along(rail, share(usual)), along(rail, 1.0));
    assert_eq!(spacing(&mut harness), furthest);
    let dragged = objects(&mut harness);
    harness.run_steps(12);
    let elsewhere = along(rail, 0.0);
    // (After the first of the two it's where that landed.)
    click(&mut harness, elsewhere);
    assert_eq!(spacing(&mut harness), closest, "after the first click");
    click(&mut harness, elsewhere);
    harness.run_steps(3);
    assert_eq!(spacing(&mut harness), usual, "after the second");
    // One Undo takes the two clicks back: it's as far apart as it was
    // dragged to, not where the first click landed.
    undo(&mut harness);
    assert_eq!(spacing(&mut harness), furthest, "one Undo after the two clicks");
    assert_eq!(objects(&mut harness), dragged);
    // Another takes the drag back, and the next the kind it was given.
    undo(&mut harness);
    assert_eq!(objects(&mut harness), as_it_came);
    undo(&mut harness);
    assert!(
        matches!(sewn(&mut harness), Stitch::Fill(_)),
        "{:?}",
        sewn(&mut harness)
    );

    // Where it comes set already, two clicks do nothing and leave
    // nothing to go back over: Undo takes back what was done before
    // them, the kind it was given.
    tap(&mut harness, "Couching");
    assert_eq!(objects(&mut harness), as_it_came);
    let rail = found(&mut harness, "Spacing");
    harness.run_steps(12);
    click_twice(&mut harness, along(rail, 1.0));
    assert_eq!(objects(&mut harness), as_it_came, "two clicks where it comes set");
    undo(&mut harness);
    assert!(
        matches!(sewn(&mut harness), Stitch::Fill(_)),
        "one Undo after two clicks that did nothing: {:?}",
        sewn(&mut harness)
    );
}
