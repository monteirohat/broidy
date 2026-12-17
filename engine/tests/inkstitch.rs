//! Drawings made with Ink/Stitch, the embroidery extension for Inkscape,
//! opened here: each shape comes in sewn as the file says, with the
//! nearest stitch there is here, its settings in millimetres whatever
//! the drawing's scale, and what's done between shapes (a trim, a stop,
//! where sewing starts and ends) as the file's commands say. What has
//! no counterpart is said, naming the shape and the setting.
//!
//! Every drawing here is written by hand for these tests.

use broidy_engine::geom::{Point, pt};
use broidy_engine::io::{self, Place, SvgOptions};
use broidy_engine::model::{
    Color, ContourStitch, CrossStitch, Design, FillStitch, FillUnderlay, Object, RunStitch, SatinColumn, SatinStyle,
    SatinUnderlay, Stitch,
};
use broidy_engine::plan;

const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" xmlns:inkstitch="http://inkstitch.org/namespace" width="100mm" height="100mm" viewBox="0 0 100 100">"#;

/// A page 100 mm square, a unit a millimetre, with this in it.
fn drawing(body: &str) -> String {
    format!("{HEAD}{body}</svg>")
}

/// A drawing opened as a design, the middle of its page the middle of
/// the hoop: what's at (50, 50) on the page is at (0, 0).
fn open(svg: &str) -> (Design, Vec<String>) {
    let options = SvgOptions {
        place: Place::PageCentered,
        ..SvgOptions::default()
    };
    io::design_from_svg(svg.as_bytes(), "from Ink/Stitch", &options).expect("it opens")
}

fn named<'a>(design: &'a Design, name: &str) -> &'a Object {
    (design.objects.iter())
        .find(|object| object.name == name)
        .unwrap_or_else(|| panic!("{name} in {:?}", names(design)))
}

fn names(design: &Design) -> Vec<&str> {
    design.objects.iter().map(|object| object.name.as_str()).collect()
}

fn kinds(design: &Design) -> Vec<(&str, &str)> {
    (design.objects.iter())
        .map(|object| (object.name.as_str(), object.stitch.kind()))
        .collect()
}

fn close(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-3
}

fn satin(object: &Object) -> &broidy_engine::model::SatinStitch {
    match &object.stitch {
        Stitch::Satin(satin) => satin,
        other => panic!("{} is a {}", object.name, other.kind()),
    }
}

fn fill(object: &Object) -> &FillStitch {
    match &object.stitch {
        Stitch::Fill(fill) => fill,
        other => panic!("{} is a {}", object.name, other.kind()),
    }
}

/// Every object sews: it has stitches of its own in the plan.
fn all_sewn(design: &Design) {
    let sewn = plan::plan(design).object_stitches();
    for object in design.objects.iter().filter(|object| !object.hidden) {
        assert!(
            sewn.get(&object.id).is_some_and(|stitches| *stitches > 2),
            "{} isn't sewn",
            object.name
        );
    }
}

#[test]
fn lines_are_sewn_as_ink_stitch_says_and_not_by_how_wide_they_are_drawn() {
    // A stroke 2 mm wide is a satin in a plain drawing; in Ink/Stitch
    // it's a running stitch unless it's asked to be something else.
    let (design, notes) = open(&drawing(
        r##"<path id="bean" d="M 10 10 L 90 10" fill="none" stroke="#c00000" stroke-width="2"
                inkstitch:running_stitch_length_mm="1.5" inkstitch:repeats="3" inkstitch:bean_stitch_repeats="1"/>
            <path id="plain" d="M 10 20 L 90 20" fill="none" stroke="#00c000" stroke-width="2"/>
            <path id="zigzag" d="M 10 30 L 90 30" fill="none" stroke="#0000c0" stroke-width="3"
                inkstitch:stroke_method="zigzag_stitch" inkstitch:zigzag_spacing_mm="0.6" inkstitch:stroke_pull_compensation_mm="0.2"/>
            <polyline id="by_hand" points="10,40 20,45 30,40" fill="none" stroke="#000000" stroke-width="0.3"
                inkstitch:stroke_method="manual_stitch"/>"##,
    ));
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        kinds(&design),
        [
            ("bean", "run"),
            ("plain", "run"),
            ("zigzag", "satin"),
            ("by_hand", "manual")
        ]
    );
    // A bean repeat goes back over a stitch and on again: three times.
    assert_eq!(
        design.objects[0].stitch,
        Stitch::Run(RunStitch {
            length: Some(1.5),
            passes: 3,
            bean: 3,
            joined: false,
        })
    );
    assert_eq!(design.objects[1].stitch, Stitch::Run(RunStitch::default()));
    // A zigzag along a line: a satin as wide as the line, as open as
    // the file says, with no underlay, its stitches leaning both ways.
    let zigzag = satin(&design.objects[2]);
    assert_eq!(zigzag.column, SatinColumn::Centerline);
    assert!((zigzag.width - 3.0).abs() < 1e-6, "{}", zigzag.width);
    assert_eq!(
        (zigzag.spacing, zigzag.pull, zigzag.underlay, zigzag.square),
        (Some(0.6), Some(0.2), Some(SatinUnderlay::NONE), false)
    );
    let threads: Vec<Color> = design.objects.iter().map(|object| object.thread).collect();
    assert_eq!(
        threads,
        [
            Color::rgb(0xc0, 0, 0),
            Color::rgb(0, 0xc0, 0),
            Color::rgb(0, 0, 0xc0),
            Color::BLACK
        ]
    );
    all_sewn(&design);
}

#[test]
fn a_satin_column_is_sewn_between_its_rails_with_its_rungs() {
    let (design, notes) = open(&drawing(
        r##"<path id="column" d="M 30 8 L 32 18 M 10 10 L 60 10 M 60 16 L 10 16" fill="none" stroke="#123456" stroke-width="0.3"
                inkstitch:satin_column="true" inkstitch:zigzag_spacing_mm="0.3" inkstitch:pull_compensation_mm="0.25"
                inkstitch:max_stitch_length_mm="5" inkstitch:contour_underlay="true" inkstitch:zigzag_underlay="true"
                inkstitch:zigzag_underlay_spacing_mm="2" inkstitch:contour_underlay_inset_mm="0.5"/>
            <path id="band" d="M 10 30 L 60 30" fill="none" stroke="#654321" stroke-width="2.5"
                inkstitch:satin_column="true" inkstitch:satin_method="s_stitch"/>
            <path id="ladder" d="M 10 40 L 30 40 L 50 42 M 10 46 L 30 47 L 50 48" fill="none" stroke="#000000" stroke-width="0.3"
                inkstitch:satin_column="true" inkstitch:satin_method="zigzag"/>
            <path id="swapped" d="M 10 60 L 60 60 M 10 66 L 60 66" fill="none" stroke="#000000" stroke-width="0.3"
                inkstitch:satin_column="true" inkstitch:swap_satin_rails="true"/>
            <path id="hairline" d="M 10 80 L 60 80" fill="none" stroke="#000000" stroke-width="0.2"
                inkstitch:satin_column="true"/>"##,
    ));
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        kinds(&design),
        [
            ("column", "satin"),
            ("band", "satin"),
            ("ladder", "satin"),
            ("swapped", "satin"),
            ("hairline", "run")
        ]
    );
    // Its rails first, as drawn, whatever order they're drawn in; its
    // rung after them.
    let column = named(&design, "column");
    let starts: Vec<Point> = column.path.subpaths.iter().map(|line| line.start).collect();
    assert_eq!(starts.len(), 3, "{starts:?}");
    assert!(
        close(starts[0], pt(-40.0, -40.0)) && close(starts[1], pt(10.0, -34.0)) && close(starts[2], pt(-20.0, -42.0)),
        "{starts:?}"
    );
    let column = satin(column);
    assert_eq!(column.column, SatinColumn::Rails);
    assert_eq!(
        (column.spacing, column.pull, column.split, column.style, column.square),
        (Some(0.3), Some(0.25), Some(5.0), SatinStyle::Satin, true)
    );
    assert_eq!(
        column.underlay,
        Some(SatinUnderlay {
            center: false,
            edge: true,
            zigzag: true
        })
    );
    // (Ink/Stitch's zigzag underlay is measured peak to peak: here
    // it's from one needle point to the next, half as far.)
    assert_eq!((column.underlay_spacing, column.underlay_inset), (Some(1.0), Some(0.5)));
    // A single line asked to be a satin is one as wide as it's drawn.
    let band = satin(named(&design, "band"));
    assert_eq!(
        (band.column, band.style, band.underlay),
        (SatinColumn::Centerline, SatinStyle::SStitch, Some(SatinUnderlay::NONE))
    );
    assert!((band.width - 2.5).abs() < 1e-6);
    // Two rails with as many points as each other, and no rungs: each
    // point on one faces the point on the other, as a rung across them.
    let ladder = named(&design, "ladder");
    assert_eq!(satin(ladder).column, SatinColumn::Rails);
    assert!(!satin(ladder).square);
    assert_eq!(ladder.path.subpaths.len(), 3);
    let rung = &ladder.path.subpaths[2];
    let (from, to) = (rung.start, rung.end());
    assert!(
        (from.x - -20.0).abs() < 1e-6
            && (to.x - -20.0).abs() < 1e-6
            && from.y.min(to.y) < -10.0
            && from.y.max(to.y) > -3.0,
        "{from:?} {to:?}"
    );
    // Swapped: the second rail drawn is its first side.
    assert!(close(named(&design, "swapped").path.subpaths[0].start, pt(-40.0, 16.0)));
    // A single line too thin to be a column is a running stitch.
    assert_eq!(named(&design, "hairline").stitch, Stitch::Run(RunStitch::default()));
    all_sewn(&design);
}

#[test]
fn fills_come_in_with_their_rows_their_underlay_and_their_method() {
    let (design, notes) = open(&drawing(
        r##"<defs>
                <marker id="inkstitch-guide-line-marker" orient="auto" refX="0" refY="0" style="overflow:visible">
                    <circle r="3" fill="#ff0000"/>
                </marker>
            </defs>
            <rect id="tatami" x="5" y="5" width="30" height="20" fill="#aa0000" inkstitch:angle="30"
                inkstitch:row_spacing_mm="0.3" inkstitch:max_stitch_length_mm="4" inkstitch:staggers="3"
                inkstitch:fill_underlay_row_spacing_mm="1.2" inkstitch:fill_underlay_inset_mm="0.6"
                inkstitch:pull_compensation_mm="0.1"/>
            <rect id="bare" x="40" y="5" width="20" height="20" fill="#00aa00" inkstitch:fill_underlay="false"/>
            <rect id="unsaid" x="65" y="5" width="20" height="20" fill="#0000aa"/>
            <rect id="rings" x="5" y="30" width="20" height="20" fill="#aaaa00" inkstitch:fill_method="contour_fill"
                inkstitch:contour_strategy="1" inkstitch:row_spacing_mm="0.5" inkstitch:max_stitch_length_mm="2"
                inkstitch:fill_underlay="false"/>
            <rect id="numbered" x="30" y="30" width="20" height="20" fill="#00aaaa" inkstitch:fill_method="1"
                inkstitch:fill_underlay="false"/>
            <rect id="crosses" x="55" y="30" width="20" height="20" fill="#aa00aa" inkstitch:fill_method="cross_stitch"
                inkstitch:pattern_size_mm="2.5"/>
            <g id="guided_group">
                <path id="guided" d="M 5 60 H 45 V 90 H 5 Z" fill="#333333" inkstitch:fill_method="guided_fill"/>
                <path id="guide" d="M 5 75 C 15 65 35 85 45 75"
                    style="fill:none;stroke:#000000;stroke-width:0.5;marker-start:url(#inkstitch-guide-line-marker)"/>
            </g>"##,
    ));
    assert!(notes.is_empty(), "{notes:?}");
    // The guide line isn't sewn, nor what marks it as one.
    assert_eq!(
        names(&design),
        ["tatami", "bare", "unsaid", "rings", "numbered", "crosses", "guided"]
    );
    // Ink/Stitch's angle goes the other way round from this one's.
    let rows = FillUnderlay {
        edge: false,
        rows: true,
    };
    assert_eq!(
        *fill(named(&design, "tatami")),
        FillStitch {
            angle: -30.0,
            spacing: Some(0.3),
            length: Some(4.0),
            stagger: Some(3),
            underlay: Some(rows),
            underlay_spacing: Some(1.2),
            underlay_inset: Some(0.6),
            pull: Some(0.1),
            ..FillStitch::default()
        }
    );
    assert_eq!(fill(named(&design, "bare")).underlay, Some(FillUnderlay::NONE));
    // Nothing said, it's Ink/Stitch's fill as it first comes: with
    // underlay rows, and the rest as the cloth has it.
    assert_eq!(
        *fill(named(&design, "unsaid")),
        FillStitch {
            underlay: Some(rows),
            ..FillStitch::default()
        }
    );
    assert_eq!(
        named(&design, "rings").stitch,
        Stitch::Contour(ContourStitch {
            spacing: Some(0.5),
            length: Some(2.0),
            spiral: true,
        })
    );
    // (A method by its number, as files of Ink/Stitch's first versions have it.)
    assert_eq!(
        named(&design, "numbered").stitch,
        Stitch::Contour(ContourStitch::default())
    );
    assert_eq!(
        named(&design, "crosses").stitch,
        Stitch::Cross(CrossStitch { cell: Some(2.5) })
    );
    // A guided fill's rows follow the line in its group.
    let guide = fill(named(&design, "guided")).guide.as_ref().expect("a guide");
    assert!(
        close(guide.subpaths[0].start, pt(-45.0, 25.0)) && close(guide.subpaths[0].end(), pt(-5.0, 25.0)),
        "{guide:?}"
    );
    all_sewn(&design);
}

#[test]
fn a_method_with_nothing_like_it_here_is_sewn_with_the_nearest_and_said() {
    let (design, notes) = open(&drawing(
        r##"<defs>
                <linearGradient id="shade"><stop offset="0" stop-color="#112233"/><stop offset="1" stop-color="#ffffff"/></linearGradient>
            </defs>
            <circle id="round" cx="20" cy="20" r="10" fill="#aa0000" inkstitch:fill_method="circular_fill"
                inkstitch:fill_underlay="false"/>
            <rect id="maze" x="40" y="10" width="20" height="20" fill="#00aa00" inkstitch:fill_method="meander_fill"
                inkstitch:running_stitch_length_mm="2" inkstitch:fill_underlay="false"/>
            <rect id="shaded" x="70" y="10" width="20" height="20" fill="url(#shade)"
                inkstitch:fill_method="linear_gradient_fill" inkstitch:fill_underlay="false"/>
            <path id="e_satin" d="M 10 50 L 60 50 M 10 56 L 60 56" fill="none" stroke="#000000" stroke-width="0.3"
                inkstitch:satin_column="true" inkstitch:satin_method="e_stitch"/>
            <rect id="ribbed" x="70" y="40" width="20" height="20" fill="#0000aa" inkstitch:fill_method="contour_fill"/>"##,
    ));
    assert_eq!(
        kinds(&design),
        [
            ("round", "contour"),
            ("maze", "meander"),
            ("shaded", "fill"),
            ("e_satin", "satin"),
            ("ribbed", "contour")
        ]
    );
    assert!(matches!(&named(&design, "round").stitch, Stitch::Contour(rings) if rings.spiral));
    assert!(matches!(&named(&design, "maze").stitch, Stitch::Meander(meander) if meander.length == Some(2.0)));
    assert_eq!(named(&design, "shaded").thread, Color::rgb(0x11, 0x22, 0x33));
    // Each said, naming the shape and what of it isn't sewn as asked.
    let said = |name: &str, what: &str| {
        assert!(
            notes.iter().any(|note| note.contains(name) && note.contains(what)),
            "{name}, {what}: {notes:#?}"
        );
    };
    said("round", "circular fill");
    said("maze", "meander");
    said("shaded", "gradient");
    said("e_satin", "E stitch");
    said("ribbed", "underlay");
    assert_eq!(notes.len(), 5, "{notes:#?}");
    all_sewn(&design);
}

#[test]
fn commands_say_where_the_thread_is_cut_where_the_machine_stops_and_where_sewing_starts_and_ends() {
    let (design, notes) = open(&drawing(
        r##"<defs>
                <symbol id="inkstitch_trim"><path d="M -4 -4 L 4 4 M -4 4 L 4 -4" fill="none" stroke="#000000"/></symbol>
                <symbol id="inkstitch_stop-3"><circle r="4" fill="#000000"/></symbol>
                <symbol id="inkstitch_starting_point"><circle r="3" fill="#00ff00"/></symbol>
                <symbol id="inkstitch_ending_point"><circle r="3" fill="#ff0000"/></symbol>
                <symbol id="inkstitch_ignore_object"><rect x="-2" y="-2" width="4" height="4" fill="#888888"/></symbol>
                <symbol id="inkstitch_ignore_layer"><rect x="-2" y="-2" width="4" height="4" fill="#444444"/></symbol>
                <symbol id="inkstitch_origin"><circle r="2" fill="#0000ff"/></symbol>
            </defs>
            <g id="layer1" inkscape:groupmode="layer" inkscape:label="Sewn">
                <rect id="first" x="10" y="10" width="20" height="20" fill="#cc0000"/>
                <g id="command_group1">
                    <path id="connector1" d="M 40,5 20,20" style="fill:none;stroke:#000000;stroke-width:1"
                        inkscape:connector-type="polyline" inkscape:connection-start="#use1" inkscape:connection-end="#first"/>
                    <use id="use1" xlink:href="#inkstitch_trim" x="40" y="5"/>
                </g>
                <rect id="second" x="40" y="10" width="20" height="20" fill="#cc0000"/>
                <g id="command_group2">
                    <path id="connector2" d="M 50,20 70,5" style="fill:none;stroke:#000000"
                        inkscape:connection-start="#second" inkscape:connection-end="#use2"/>
                    <use id="use2" xlink:href="#inkstitch_stop-3" x="70" y="5"/>
                </g>
                <g id="moved" transform="translate(5 0)">
                    <rect id="third" x="60" y="40" width="20" height="20" fill="#00cc00"/>
                    <g id="command_group3" style="display:none">
                        <path id="connector3" d="M 63,42 70,50" style="display:none"
                            inkscape:connection-start="#use3" inkscape:connection-end="#third"/>
                        <use id="use3" xlink:href="#inkstitch_starting_point" x="63" y="42"/>
                    </g>
                    <g id="command_group4">
                        <path id="connector4" d="M 78,58 70,50" style="display:none"
                            inkscape:connection-start="#use4" inkscape:connection-end="#third"/>
                        <use id="use4" xlink:href="#inkstitch_ending_point" transform="translate(78 58)"/>
                    </g>
                </g>
                <rect id="skipped" x="10" y="40" width="20" height="20" fill="#0000cc"/>
                <g id="command_group5">
                    <path id="connector5" d="M 5,35 20,50" style="fill:none;stroke:#000000"
                        inkscape:connection-start="#use5" inkscape:connection-end="#skipped"/>
                    <use id="use5" xlink:href="#inkstitch_ignore_object" x="5" y="35"/>
                </g>
                <path id="said_after" d="M 10 70 L 50 70" fill="none" stroke="#000000"
                    inkstitch:trim_after="true" inkstitch:stop_after="true"/>
            </g>
            <g id="layer2" inkscape:groupmode="layer" inkscape:label="Ignored">
                <use id="use6" xlink:href="#inkstitch_ignore_layer" x="90" y="90"/>
                <rect id="in_ignored" x="60" y="75" width="10" height="10" fill="#cccc00"/>
            </g>
            <use id="use7" xlink:href="#inkstitch_origin" x="0" y="0"/>"##,
    ));
    // The commands' symbols and the lines to them aren't sewn.
    assert_eq!(
        names(&design),
        ["first", "second", "third", "skipped", "said_after", "in_ignored"]
    );
    let after = |name: &str| {
        let object = named(&design, name);
        (object.trim_after, object.stop_after)
    };
    assert_eq!(after("first"), (true, false));
    assert_eq!(after("second"), (false, true));
    assert_eq!(after("third"), (false, false));
    assert_eq!(after("said_after"), (true, true));
    // Where its symbols are, moved with the group they're in, however
    // they're placed, and whether they're shown or not.
    let third = named(&design, "third");
    assert!(
        third.start.is_some_and(|at| close(at, pt(18.0, -8.0))),
        "{:?}",
        third.start
    );
    assert!(third.end.is_some_and(|at| close(at, pt(33.0, 8.0))), "{:?}", third.end);
    // What's not to be sewn is there, hidden.
    let hidden: Vec<&str> = (design.objects.iter())
        .filter(|object| object.hidden)
        .map(|object| object.name.as_str())
        .collect();
    assert_eq!(hidden, ["skipped", "in_ignored"]);
    // The origin's for the file a machine reads: it's said.
    assert_eq!(notes.len(), 1, "{notes:#?}");
    assert!(notes[0].contains("origin"), "{notes:#?}");
    all_sewn(&design);
}

#[test]
fn lengths_are_millimetres_whatever_the_drawings_scale_and_threads_and_order_are_the_files() {
    // Four units to the millimetre, and a group doubled.
    let (design, notes) = open(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
                xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" xmlns:inkstitch="http://inkstitch.org/namespace"
                width="100mm" height="100mm" viewBox="0 0 400 400">
            <defs><linearGradient id="shade"><stop offset="0" stop-color="#abcdef"/><stop offset="1" stop-color="#000000"/></linearGradient></defs>
            <g id="scaled" transform="scale(2)">
                <path id="band" d="M 20 20 L 120 20" fill="none" stroke="#112233" stroke-width="1"
                    inkstitch:satin_column="true" inkstitch:zigzag_spacing_mm="0.4"/>
                <rect id="patch" x="20" y="40" width="40" height="40" fill="#445566"
                    inkstitch:row_spacing_mm="0.3" inkstitch:max_stitch_length_mm="3.5"/>
                <path id="stitched" d="M 20 100 L 120 100" fill="none" stroke="#778899" stroke-width="4"
                    inkstitch:running_stitch_length_mm="2"/>
            </g>
            <rect id="both" inkscape:label="Both ways" x="280" y="40" width="80" height="80"
                style="fill:url(#shade);stroke:#fedcba;stroke-width:2" inkstitch:stroke_first="true" sodipodi:insensitive="true"/>
            <g id="hidden_layer" inkscape:groupmode="layer" style="display:none">
                <rect id="unseen" x="0" y="300" width="40" height="40" fill="#000000"/>
            </g>
        </svg>"##,
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(names(&design), ["band", "patch", "stitched", "Both ways", "Both ways"]);
    // A line a unit wide, doubled, at four units to the millimetre.
    let band = named(&design, "band");
    assert!((satin(band).width - 0.5).abs() < 1e-3, "{}", satin(band).width);
    assert_eq!(satin(band).spacing, Some(0.4));
    assert!((band.bounds().width() - 50.0).abs() < 1e-3);
    let patch = named(&design, "patch");
    let size = patch.bounds();
    assert!((size.width() - 20.0).abs() < 1e-3 && (size.height() - 20.0).abs() < 1e-3);
    assert_eq!((fill(patch).spacing, fill(patch).length), (Some(0.3), Some(3.5)));
    assert!(matches!(&named(&design, "stitched").stitch, Stitch::Run(run) if run.length == Some(2.0)));
    // Its line first, as asked, then its fill in the first of its
    // gradient's colors; locked, as it is in the drawing.
    let both: Vec<&Object> = design.objects.iter().filter(|o| o.name == "Both ways").collect();
    assert_eq!(
        (both[0].stitch.kind(), both[0].thread),
        ("run", Color::rgb(0xfe, 0xdc, 0xba))
    );
    assert_eq!(
        (both[1].stitch.kind(), both[1].thread),
        ("fill", Color::rgb(0xab, 0xcd, 0xef))
    );
    assert!(both.iter().all(|object| object.locked) && !band.locked);
}

#[test]
fn what_isnt_sewn_as_asked_is_said_naming_the_shape_and_the_setting() {
    let (design, notes) = open(&drawing(
        r##"<path id="wide" d="M 10 10 L 60 10 M 10 16 L 60 16" fill="none" stroke="#000000" stroke-width="0.3"
                inkstitch:satin_column="true" inkstitch:random_width_increase_percent="10"
                inkstitch:running_stitch_tolerance_mm="0.1"/>
            <path id="tied" d="M 10 20 L 60 20" fill="none" stroke="#000000" inkstitch:ties="3"
                inkstitch:angle="45" inkstitch:running_stitch_tolerance_mm="0.2"/>
            <rect id="mystery" x="10" y="30" width="10" height="10" fill="#000000" inkstitch:made_up_setting="1"/>
            <rect id="gradual" x="30" y="30" width="10" height="10" fill="#000000" inkstitch:end_row_spacing_mm="0.5"/>
            <rect id="a1" x="10" y="50" width="5" height="5" fill="#000000" inkstitch:expand_mm="1"/>
            <rect id="a2" x="20" y="50" width="5" height="5" fill="#000000" inkstitch:expand_mm="1"/>
            <rect id="a3" x="30" y="50" width="5" height="5" fill="#000000" inkstitch:expand_mm="1"/>
            <rect id="a4" x="40" y="50" width="5" height="5" fill="#000000" inkstitch:expand_mm="1"/>
            <rect id="a5" x="50" y="50" width="5" height="5" fill="#000000" inkstitch:expand_mm="0.5"/>"##,
    ));
    assert_eq!(design.objects.len(), 9);
    let said = |name: &str, what: &str| {
        assert!(
            notes.iter().any(|note| note.contains(name) && note.contains(what)),
            "{name}, {what}: {notes:#?}"
        );
    };
    said("wide", "random_width_increase_percent");
    said("tied", "ties");
    said("mystery", "made_up_setting");
    said("gradual", "end_row_spacing_mm");
    // One setting of many shapes, said once.
    said("a1, a2, a3 and 2 more", "expand_mm");
    // What's set as Ink/Stitch has it anyway, and what's set of a fill
    // on a shape that's only a line, aren't anything to say.
    assert!(
        !notes
            .iter()
            .any(|note| note.contains("angle") || note.contains("tolerance")),
        "{notes:#?}"
    );
    assert_eq!(notes.len(), 5, "{notes:#?}");
}

#[test]
fn a_drawing_copied_in_inkscape_with_ink_stitch_is_pasted_sewn_as_it_says() {
    // What Inkscape puts on the clipboard: lengths in pixels, the shapes
    // in a group that scales them to millimetres.
    let copied = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkstitch="http://inkstitch.org/namespace" width="200" height="100">
        <g transform="matrix(3.7795276,0,0,3.7795276,0,0)">
            <rect id="r" x="10" y="10" width="30" height="20" fill="#c0392b" inkstitch:row_spacing_mm="0.35" inkstitch:angle="90"/>
            <path id="s" d="M 10 40 L 50 40" fill="none" stroke="#000000" stroke-width="2"/>
        </g>
    </svg>"##;
    let mut design = Design::new("pasted into");
    let (ids, notes) = io::add_svg(&mut design, copied.as_bytes(), &SvgOptions::default()).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(ids.len(), 2);
    let r = design.object(ids[0]).unwrap();
    assert_eq!((fill(r).spacing, fill(r).angle), (Some(0.35), -90.0));
    let size = r.bounds();
    assert!((size.width() - 30.0).abs() < 1e-3 && (size.height() - 20.0).abs() < 1e-3);
    assert!(matches!(design.object(ids[1]).unwrap().stitch, Stitch::Run(_)));
}

#[test]
fn a_clone_is_sewn_as_what_its_of_with_its_rows_turned_as_it_is() {
    let (design, notes) = open(&drawing(
        r##"<rect id="tile" x="10" y="10" width="20" height="10" fill="#880000" inkstitch:angle="30"
                inkstitch:row_spacing_mm="0.3"/>
            <use id="turned" xlink:href="#tile" transform="rotate(90 50 50)"/>
            <use id="set" inkscape:label="Set its own way" xlink:href="#tile" y="40" inkstitch:angle="60"/>"##,
    ));
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(names(&design), ["tile", "turned", "Set its own way"]);
    let rows: Vec<(f64, Option<f64>)> = (design.objects.iter())
        .map(|object| (fill(object).angle, fill(object).spacing))
        .collect();
    // A quarter turn clockwise turns its rows with it; a clone that says
    // its own angle has that one.
    assert!((rows[0].0 - -30.0).abs() < 1e-6, "{rows:?}");
    assert!((rows[1].0 - 60.0).abs() < 1e-6, "{rows:?}");
    assert!((rows[2].0 - -60.0).abs() < 1e-6, "{rows:?}");
    assert!(rows.iter().all(|(_, spacing)| *spacing == Some(0.3)), "{rows:?}");
    all_sewn(&design);
}

#[test]
fn a_file_from_ink_stitchs_first_versions_is_read_as_ink_stitch_reads_it() {
    // Before it had a namespace of its own, its settings were plain
    // attributes, and an undashed line was sewn in zigzags.
    let (design, notes) = open(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">
            <path id="old_fill" d="M 10 10 H 40 V 40 H 10 Z" fill="#ff0000" embroider_angle="20" embroider_row_spacing_mm="0.4"/>
            <path id="old_line" d="M 10 50 L 60 50" fill="none" stroke="#000000" stroke-width="0.5"/>
            <path id="old_dashed" d="M 10 60 L 60 60" fill="none" stroke="#000000" stroke-width="0.5" stroke-dasharray="1 1"/>
            <path id="old_satin" d="M 10 70 L 60 70 M 10 76 L 60 76" fill="none" stroke="#000000" stroke-width="0.3"
                embroider_satin_column="true" embroider_zigzag_spacing_mm="0.5"/>
            <polyline id="old_points" points="10,85 20,90 30,85" fill="none" stroke="#000000" stroke-width="0.3"/>
        </svg>"##,
    );
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        kinds(&design),
        [
            ("old_fill", "fill"),
            ("old_line", "satin"),
            ("old_dashed", "run"),
            ("old_satin", "satin"),
            ("old_points", "manual")
        ]
    );
    // Its fill with no underlay, as fills had none then.
    let old_fill = fill(named(&design, "old_fill"));
    assert_eq!(
        (old_fill.angle, old_fill.spacing, old_fill.underlay),
        (-20.0, Some(0.4), Some(FillUnderlay::NONE))
    );
    let old_line = satin(named(&design, "old_line"));
    assert_eq!((old_line.column, old_line.square), (SatinColumn::Centerline, false));
    assert!((old_line.width - 0.5).abs() < 1e-6);
    // A running stitch was shorter then.
    assert!(matches!(&named(&design, "old_dashed").stitch, Stitch::Run(run) if run.length == Some(1.5)));
    let old_satin = satin(named(&design, "old_satin"));
    assert_eq!((old_satin.column, old_satin.spacing), (SatinColumn::Rails, Some(0.5)));
    all_sewn(&design);
}

#[test]
fn a_badge_made_in_ink_stitch_opens_sewn_as_it_was_made() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/inkstitch/badge.svg");
    let bytes = std::fs::read(file).unwrap();
    let (design, notes) = io::design_from_svg(&bytes, "badge", &SvgOptions::default()).unwrap();
    assert_eq!(
        kinds(&design),
        [
            ("Background", "fill"),
            ("Border", "satin"),
            ("Star", "contour"),
            ("Swirl", "run"),
            ("Dot", "contour")
        ]
    );
    let background = named(&design, "Background");
    assert!(background.trim_after);
    assert_eq!(fill(background).angle, -45.0);
    let border = named(&design, "Border");
    assert!(border.stop_after);
    assert_eq!(satin(border).column, SatinColumn::Rails);
    // Its two rings, then its four rungs.
    assert_eq!(border.path.subpaths.len(), 6);
    // The star starts at its top point.
    let star = named(&design, "Star");
    let top = pt(star.bounds().center().x, star.bounds().min.y);
    assert!(
        star.start.is_some_and(|at| at.distance(top) < 0.1),
        "{:?} {top:?}",
        star.start
    );
    // Only the dot's circular fill is said.
    assert_eq!(notes.len(), 1, "{notes:#?}");
    assert!(notes[0].contains("Dot") && notes[0].contains("circular fill"));
    // In the smallest hoop that holds it, and all of it sewn.
    assert_eq!((design.hoop.width, design.hoop.height), (70.0, 70.0));
    all_sewn(&design);
}
