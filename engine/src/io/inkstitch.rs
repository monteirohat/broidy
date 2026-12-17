//! Drawings made with Ink/Stitch, the embroidery extension for Inkscape:
//! each shape sewn as the file says, with the nearest stitch there is
//! here.
//!
//! Ink/Stitch keeps how a shape is sewn in attributes of its own
//! namespace on the shape (`inkstitch:row_spacing_mm="0.3"`), and what's
//! done between shapes in commands: a symbol joined to a shape by a
//! connector line, to cut the thread after it, stop the machine after
//! it, or say where its sewing starts. A drawing that has any of it is
//! read by Ink/Stitch's rules and not by how its shapes look: a line is
//! a running stitch however wide it's drawn, unless it's said to be a
//! satin. Its settings are in millimetres whatever the drawing's scale.
//!
//! What's read here is what the file says (its attributes, what they
//! mean, what they are when they're left out); how it's sewn is this
//! engine's own. What has nothing like it here is sewn with the nearest
//! there is, and said, naming the shape and the setting.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use usvg::roxmltree::{Document, Node, NodeId};

use super::svg::{PIXEL, color};
use crate::geom::{FillRule, Path, Point, Segment, Subpath, Transform, segment_intersection};
use crate::model::{
    Color, ContourStitch, CrossStitch, FillStitch, FillUnderlay, MeanderStitch, Object, RippleStitch, RunStitch,
    SatinColumn, SatinStitch, SatinStyle, SatinUnderlay, Stitch, defaults,
};

/// Ink/Stitch's own namespace.
const NAMESPACE: &str = "http://inkstitch.org/namespace";
const INKSCAPE: &str = "http://www.inkscape.org/namespaces/inkscape";
const SODIPODI: &str = "http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd";
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// The version of its files Ink/Stitch writes now.
const CURRENT: u32 = 3;

/// The id given here to what has none, so it can be found once read.
const GIVEN: &str = "broidy-inkstitch-";
/// The id of what's put where a command's symbol is, to find the place
/// once the drawing's read: this, then the id of the symbol's `use`.
const PLACE: &str = "broidy-inkstitch-place-";

/// The kinds of element a shape is drawn with, and a clone.
const SHAPES: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "use",
];

/// The rows of an underlay under a fill, as Ink/Stitch's is.
const ROWS: FillUnderlay = FillUnderlay {
    edge: false,
    rows: true,
};

/// A drawing made with Ink/Stitch: what's learned of it before it's
/// read, and what's found as it is.
pub(super) struct File {
    version: u32,
    /// Each shape, by its id (or the one given it here).
    shapes: HashMap<String, Shape>,
    /// The lines from a command's symbol to its shape: not sewn.
    lines: HashSet<String>,
    /// In the drawing's order.
    commands: Vec<Command>,
    /// Each command, by the id of its symbol's `use`.
    by_use: HashMap<String, usize>,
    /// Each clone's shapes, by the clone's id: what it's a clone of, in
    /// the order they're drawn in.
    clones: HashMap<String, Vec<String>>,
    /// The clones being read, the last inside the others.
    frames: Vec<Frame>,
    /// Guide lines, each with the group it's in.
    guides: Vec<(Option<NodeId>, Path)>,
    /// What each object read was made of: its place among them, and its
    /// shape (or the clone it was drawn as).
    made: Vec<(usize, String)>,
    /// What's to be said, with the names of the shapes it's said of.
    notes: Vec<(String, Vec<String>)>,
}

/// A shape as the file has it.
#[derive(Clone, Debug, Default)]
struct Shape {
    /// Its settings, by their names in Ink/Stitch's namespace.
    settings: BTreeMap<String, String>,
    /// What it's called in the drawing: its label, else its own id.
    name: Option<String>,
    tag: String,
    dashed: bool,
    locked: bool,
    /// Not to be sewn, as a command says of it or of its layer.
    ignored: bool,
    /// The group it's in.
    within: Option<NodeId>,
    marker: Option<Marker>,
}

/// What a line marked by one of Ink/Stitch's markers is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Marker {
    /// The rows of a guided fill in its group follow it.
    Guide,
    /// A pattern sewn along the shapes in its group.
    Pattern,
    /// Where a ripple's lines are drawn from.
    Anchor,
}

#[derive(Clone, Debug)]
struct Command {
    name: String,
    /// The `use` that puts its symbol.
    symbol: String,
    /// What it's of: the id at the other end of its line.
    of: Option<String>,
    /// Where its symbol is, where that's wanted.
    at: Option<Point>,
}

/// A clone being read.
struct Frame {
    clone: String,
    /// The shapes it's of, and how many have been read.
    shapes: Vec<String>,
    next: usize,
    /// How it's turned and stretched from what it's of: `[a, b, c, d]`
    /// as SVG's matrix has them.
    turn: [f64; 4],
}

/// What's done with a group, as it's read.
pub(super) enum Enter {
    /// Gone into as any group is.
    Read,
    /// A clone: its shapes are those it's of (see [`File::leave`]).
    Clone,
    /// Passed over: it's a command's symbol.
    Skip,
}

/// Whether a drawing was made with Ink/Stitch and, if so, how it's read:
/// its text as it's to be read (None: as it is), and what's learned of it.
/// The text is changed so what Ink/Stitch puts in a drawing that isn't to
/// be sewn can be told once it's read: everything that will be read is
/// given an id, the markers on its guide lines are taken off, the
/// commands' symbols are shown if they're hidden, and where a command
/// says where sewing starts or ends, a small square is put at its
/// symbol to find the place by.
pub(super) fn prepare(text: &str, document: &Document) -> Option<(Option<String>, File)> {
    let elements = || document.descendants().filter(|node| node.is_element());
    let legacy = elements().any(|node| {
        (node.attributes())
            .any(|attribute| attribute.namespace().is_none() && attribute.name().starts_with("embroider_"))
    });
    let declared = (document.root_element().namespaces()).any(|namespace| namespace.uri() == NAMESPACE);
    let used = || {
        elements().any(|node| {
            node.tag_name().namespace() == Some(NAMESPACE)
                || node
                    .attributes()
                    .any(|attribute| attribute.namespace() == Some(NAMESPACE))
                || command_of(node).is_some()
        })
    };
    if !(declared || legacy || used()) {
        return None;
    }
    let version = (elements())
        .find(|node| node.tag_name().name() == "inkstitch_svg_version")
        .and_then(|node| node.text()?.trim().parse().ok())
        .unwrap_or(if legacy { 0 } else { CURRENT });
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    // Every element's id: its own, or for a shape, a clone or a command's
    // symbol with none, one given here.
    let mut ids: HashMap<NodeId, String> = HashMap::new();
    let mut given: HashSet<NodeId> = HashSet::new();
    for node in elements() {
        let id = match node.attribute("id") {
            Some(id) => id.to_string(),
            None if SHAPES.contains(&node.tag_name().name()) => {
                let id = format!("{GIVEN}{}", given.len() + 1);
                let from = node.range().start + 1;
                let named = text
                    .get(from..)?
                    .find(|c: char| c.is_whitespace() || c == '/' || c == '>')?;
                edits.push((from + named..from + named, format!(" id=\"{id}\"")));
                given.insert(node.id());
                id
            }
            None => continue,
        };
        ids.insert(node.id(), id);
    }
    let by_id: HashMap<&str, Node> = (elements())
        .filter_map(|node| Some((node.attribute("id")?, node)))
        .collect();
    // The commands, and what each is of.
    let mut commands = Vec::new();
    let mut symbols = Vec::new();
    for node in elements() {
        if let (Some(name), Some(id)) = (command_of(node), ids.get(&node.id())) {
            commands.push(Command {
                name,
                symbol: id.clone(),
                of: None,
                at: None,
            });
            symbols.push(node);
        }
    }
    let by_use: HashMap<String, usize> = (commands.iter().enumerate())
        .map(|(at, command)| (command.symbol.clone(), at))
        .collect();
    let mut lines = HashSet::new();
    for node in elements() {
        let start = node.attribute((INKSCAPE, "connection-start"));
        let end = node.attribute((INKSCAPE, "connection-end"));
        if start.is_none() && end.is_none() && !node.has_attribute((INKSCAPE, "connector-type")) {
            continue;
        }
        if let Some(id) = ids.get(&node.id()) {
            lines.insert(id.clone());
        }
        let (start, end) = (start.map(linked), end.map(linked));
        for (from, to) in [(start, end), (end, start)] {
            if let (Some(from), Some(to)) = (from, to)
                && let Some(&at) = by_use.get(from)
            {
                commands[at].of = Some(to.to_string());
            }
        }
    }
    // What's not to be sewn: what a command says so of, and every layer
    // with the command that says so in it.
    let ignored: HashSet<&str> = (commands.iter())
        .filter(|command| command.name == "ignore_object")
        .filter_map(|command| command.of.as_deref())
        .collect();
    let ignored_layers: HashSet<NodeId> = (commands.iter().zip(&symbols))
        .filter(|(command, _)| command.name == "ignore_layer")
        .filter_map(|(_, symbol)| {
            let layer = symbol
                .ancestors()
                .skip(1)
                .find(|above| above.is_element() && above.attribute((INKSCAPE, "groupmode")) == Some("layer"));
            layer.or(symbol.parent_element()).map(|layer| layer.id())
        })
        .collect();
    let mut shapes = HashMap::new();
    let mut unmarked = HashSet::new();
    for node in elements().filter(|node| SHAPES.contains(&node.tag_name().name())) {
        let Some(id) = ids.get(&node.id()) else {
            continue;
        };
        let settings = (node.attributes())
            .filter_map(|attribute| match attribute.namespace() {
                Some(NAMESPACE) => Some((attribute.name(), attribute.value())),
                None if legacy => Some((attribute.name().strip_prefix("embroider_")?, attribute.value())),
                _ => None,
            })
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        let marker = marker_of(node);
        if marker.is_some() {
            unmarked.insert(node.id());
        }
        let shape = Shape {
            settings,
            name: (node.attribute((INKSCAPE, "label")).map(str::to_string))
                .or_else(|| (!given.contains(&node.id())).then(|| id.clone())),
            tag: node.tag_name().name().to_string(),
            dashed: styled(node, "stroke-dasharray").is_some_and(|dashes| !matches!(dashes.trim(), "" | "none")),
            locked: (node.ancestors()).any(|above| above.attribute((SODIPODI, "insensitive")) == Some("true")),
            ignored: node.ancestors().any(|above| {
                ignored_layers.contains(&above.id())
                    || ids.get(&above.id()).is_some_and(|id| ignored.contains(id.as_str()))
            }),
            within: node.parent_element().map(|parent| parent.id()),
            marker,
        };
        shapes.insert(id.clone(), shape);
    }
    // Each clone's shapes.
    let mut clones = HashMap::new();
    for node in elements().filter(|node| node.tag_name().name() == "use" && command_of(*node).is_none()) {
        if let (Some(id), Some(of)) = (ids.get(&node.id()), href(node).and_then(|of| by_id.get(of))) {
            let mut found = Vec::new();
            shapes_in(*of, &ids, &by_id, 0, &mut found);
            clones.insert(id.clone(), found);
        }
    }
    // The commands' symbols shown, and where a place is wanted, a square
    // put there.
    let mut unhidden = HashSet::new();
    for (command, symbol) in commands.iter().zip(&symbols) {
        unhidden.insert(symbol.id());
        if let Some(group) = symbol
            .parent_element()
            .filter(|group| commands_only(*group, &by_use, &lines, &ids))
        {
            unhidden.insert(group.id());
        }
        if matches!(command.name.as_str(), "starting_point" | "ending_point") {
            let number = |name: &str| symbol.attribute(name).and_then(|n| n.trim().parse::<f64>().ok());
            let (x, y) = (number("x").unwrap_or(0.0), number("y").unwrap_or(0.0));
            let turned = (symbol.attribute("transform"))
                .map(|transform| format!(" transform=\"{}\"", escaped(transform)))
                .unwrap_or_default();
            let end = symbol.range().end;
            edits.push((
                end..end,
                format!(
                    "<path id=\"{PLACE}{}\" d=\"M {x},{y} h 1 v 1 h -1 z\"{turned} \
                     style=\"display:inline;visibility:visible;opacity:1;fill:#000000;fill-opacity:1;stroke:none\"/>",
                    escaped(&command.symbol)
                ),
            ));
        }
    }
    for node in elements() {
        let (show, unmark) = (unhidden.contains(&node.id()), unmarked.contains(&node.id()));
        if !show && !unmark {
            continue;
        }
        let dropped = |property: &str, value: &str| {
            (show && property == "display" && value == "none")
                || (unmark && property.starts_with("marker") && value.contains("inkstitch-"))
        };
        if let Some(style) = node.attribute_node("style") {
            let kept: Vec<&str> = (style.value().split(';'))
                .filter(|declaration| {
                    let (property, value) = declaration.split_once(':').unwrap_or((declaration, ""));
                    !dropped(property.trim(), value.trim())
                })
                .collect();
            let kept = kept.join(";");
            if kept != style.value() {
                edits.push((style.range_value(), escaped(&kept)));
            }
        }
        for name in ["display", "marker", "marker-start", "marker-mid", "marker-end"] {
            if let Some(attribute) = node.attribute_node(name)
                && dropped(name, attribute.value().trim())
            {
                let with = if name == "display" { "inline" } else { "none" };
                edits.push((attribute.range_value(), with.to_string()));
            }
        }
    }
    let file = File {
        version,
        shapes,
        lines,
        commands,
        by_use,
        clones,
        frames: Vec::new(),
        guides: Vec::new(),
        made: Vec::new(),
        notes: Vec::new(),
    };
    if edits.is_empty() {
        return Some((None, file));
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text.to_string();
    for (range, with) in edits {
        if range.end > text.len() || !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) {
            return None;
        }
        text.replace_range(range, &with);
    }
    Some((Some(text), file))
}

/// The command a `use` puts the symbol of, by Ink/Stitch's name for it
/// now: None, if it's not one of its commands.
fn command_of(node: Node) -> Option<String> {
    if node.tag_name().name() != "use" {
        return None;
    }
    let mut name = href(node)?.strip_prefix("inkstitch_")?;
    // (A symbol copied into another drawing is renamed with a number.)
    while let Some((before, number)) = name.rsplit_once('-')
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
    {
        name = before;
    }
    // The names its first versions had.
    let name = match name {
        "fill_start" => "starting_point",
        "fill_end" => "ending_point",
        "satin_start" | "run_start" => "autoroute_start",
        "satin_end" | "run_end" => "autoroute_end",
        "ripple_target" => "target_point",
        name => name,
    };
    Some(name.to_string())
}

/// The id what links to: `#id` as it's written.
fn linked(link: &str) -> &str {
    link.trim().trim_start_matches('#')
}

fn href<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    (node.attribute((XLINK, "href")).or(node.attribute("href"))).map(linked)
}

/// A property of an element's own, from its style or as an attribute.
fn styled<'a>(node: Node<'a, '_>, property: &str) -> Option<&'a str> {
    let in_style = node.attribute("style").and_then(|style| {
        (style.split(';')).find_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            (name.trim() == property).then_some(value)
        })
    });
    in_style.or(node.attribute(property))
}

fn marker_of(node: Node) -> Option<Marker> {
    (["marker", "marker-start", "marker-mid", "marker-end"].iter())
        .filter_map(|property| styled(node, property))
        .find_map(|marker| {
            if marker.contains("inkstitch-guide-line-marker") {
                Some(Marker::Guide)
            } else if marker.contains("inkstitch-pattern-marker") {
                Some(Marker::Pattern)
            } else if marker.contains("inkstitch-anchor-line-marker") {
                Some(Marker::Anchor)
            } else {
                None
            }
        })
}

/// Whether a group holds nothing but commands' symbols and their lines:
/// a command's own group, and not a layer.
fn commands_only(
    group: Node,
    by_use: &HashMap<String, usize>,
    lines: &HashSet<String>,
    ids: &HashMap<NodeId, String>,
) -> bool {
    group.tag_name().name() == "g"
        && group.attribute((INKSCAPE, "groupmode")) != Some("layer")
        && (group.children().filter(|child| child.is_element())).all(|child| {
            ids.get(&child.id())
                .is_some_and(|id| by_use.contains_key(id) || lines.contains(id))
        })
}

/// The shapes drawn by what a clone is of, in the order they're drawn:
/// a shape, or what's in a group or symbol, or what another clone's of.
fn shapes_in(
    node: Node,
    ids: &HashMap<NodeId, String>,
    by_id: &HashMap<&str, Node>,
    depth: usize,
    found: &mut Vec<String>,
) {
    if depth > 8 || styled(node, "display").is_some_and(|shown| shown.trim() == "none") {
        return;
    }
    match node.tag_name().name() {
        "use" if command_of(node).is_some() => {}
        "use" => {
            if let Some(of) = href(node).and_then(|of| by_id.get(of)) {
                shapes_in(*of, ids, by_id, depth + 1, found);
            }
        }
        tag if SHAPES.contains(&tag) => found.extend(ids.get(&node.id()).cloned()),
        "g" | "symbol" | "svg" | "a" | "switch" => {
            for child in node.children().filter(|child| child.is_element()) {
                shapes_in(child, ids, by_id, depth, found);
            }
        }
        _ => {}
    }
}

/// Text as it can stand in an attribute's value.
fn escaped(text: &str) -> String {
    (text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")).replace('\'', "&apos;")
}

impl File {
    /// A group, as it's come to: what's to be done with it.
    pub(super) fn enter(&mut self, group: &usvg::Group) -> Enter {
        let id = group.id();
        if self.by_use.contains_key(id) || self.lines.contains(id) {
            return Enter::Skip;
        }
        match self.clones.get(id) {
            Some(shapes) => {
                let t = group.transform();
                self.frames.push(Frame {
                    clone: id.to_string(),
                    shapes: shapes.clone(),
                    next: 0,
                    turn: [f64::from(t.sx), f64::from(t.ky), f64::from(t.kx), f64::from(t.sy)],
                });
                Enter::Clone
            }
            None => Enter::Read,
        }
    }

    /// Out of a clone ([`Enter::Clone`]) again.
    pub(super) fn leave(&mut self) {
        self.frames.pop();
    }

    /// The objects a path is, read as Ink/Stitch reads it: `placed`, as
    /// what's read is put; `at`, where the first of them goes among
    /// those read already.
    pub(super) fn path(&mut self, path: &usvg::Path, placed: Option<Transform>, at: usize) -> Vec<Object> {
        let outline = || {
            let (outline, to_mm) = crate::text::outline_of(path, PIXEL);
            match placed {
                Some(placed) => (outline.transformed(placed), to_mm),
                None => (outline, to_mm),
            }
        };
        let id = path.id();
        if let Some(symbol) = id.strip_prefix(PLACE) {
            let (outline, _) = outline();
            if let (Some(&command), Some(first)) = (self.by_use.get(symbol), outline.subpaths.first()) {
                self.commands[command].at = Some(first.start);
            }
            return Vec::new();
        }
        if self.lines.contains(id) || self.by_use.contains_key(id) {
            return Vec::new();
        }
        // Its shape: its own, or in a clone, the next of those it's of.
        let (key, of, turn) = match self.frames.last_mut() {
            Some(frame) if id.is_empty() => {
                let of = frame.shapes.get(frame.next).cloned();
                frame.next += 1;
                (frame.clone.clone(), of, Some(frame.turn))
            }
            _ => (id.to_string(), Some(id.to_string()), None),
        };
        let shape = of.and_then(|of| self.shapes.get(&of)).cloned().unwrap_or_default();
        // As it's put in the drawing: a clone as the clone is.
        let own = self.shapes.get(&key).cloned().unwrap_or_default();
        let name = own.name.clone().unwrap_or_default();
        match shape.marker {
            Some(Marker::Guide) => {
                self.guides.push((shape.within, outline().0));
                return Vec::new();
            }
            Some(Marker::Pattern) => {
                self.say(
                    &name,
                    "Ink/Stitch's pattern along the shapes in its group is left out, and so is the line it's drawn with.",
                );
                return Vec::new();
            }
            Some(Marker::Anchor) => {
                self.say(
                    &name,
                    "Ink/Stitch's anchor line for a ripple is left out, and isn't sewn.",
                );
                return Vec::new();
            }
            None => {}
        }
        if !path.is_visible() {
            return Vec::new();
        }
        let (outline, to_mm) = outline();
        if outline.is_empty() {
            return Vec::new();
        }
        let mut made = self.sew(&shape, path, &outline, to_mm.mean_scale(), &name);
        for object in &mut made {
            object.name = name.clone();
            object.locked = own.locked;
            object.hidden = own.ignored;
            // A clone's rows are turned as it is, unless it says its own.
            if let (Some(turn), Stitch::Fill(fill)) = (turn, &mut object.stitch) {
                let mut said = Settings::of(&own);
                fill.angle = match said.number("angle") {
                    Some(angle) => 0.0 - angle,
                    None => turned(fill.angle, turn),
                };
                if said.flag("flip_angle") == Some(true) {
                    fill.angle = 0.0 - fill.angle;
                }
            }
        }
        self.made.extend((0..made.len()).map(|i| (at + i, key.clone())));
        made
    }

    /// The objects a shape is sewn as: its fill, and its line.
    fn sew(&mut self, shape: &Shape, path: &usvg::Path, outline: &Path, scale: f64, name: &str) -> Vec<Object> {
        let mut said = Settings::of(shape);
        let mut uses = Uses::default();
        let mut made = Vec::new();
        // (A fill that can't be seen isn't sewn: Ink/Stitch's own rule.)
        if let Some(fill) = path.fill().filter(|fill| fill.opacity().get() > 0.0) {
            let method = said.fill_method();
            let stitch = self.fill(&mut said, &method, name);
            uses.fill = Some(method);
            let mut object = Object::new(outline.clone(), stitch, color(fill.paint()));
            object.fill_rule = match fill.rule() {
                usvg::FillRule::NonZero => FillRule::NonZero,
                usvg::FillRule::EvenOdd => FillRule::EvenOdd,
            };
            made.push(object);
        }
        let satin = said.flag("satin_column") == Some(true);
        if let Some(stroke) = path.stroke() {
            let width = f64::from(stroke.width().get()) * scale;
            let lines = outline.subpaths.iter().filter(|line| !line.segments.is_empty()).count();
            let mut object = if satin && (lines > 1 || width > 0.3) {
                uses.satin = true;
                self.satin(&mut said, outline, width, name)
            } else {
                let method = said.stroke_method(shape, self.version);
                let object = self.stroke(&mut said, &method, outline, width, name);
                uses.stroke = Some(method);
                object
            };
            object.thread = color(stroke.paint());
            made.push(object);
        }
        if said.flag("stroke_first") == Some(true) {
            made.reverse();
        }
        if let Some(last) = made.last_mut() {
            last.trim_after |= said.flag("trim_after") == Some(true);
            last.stop_after |= said.flag("stop_after") == Some(true);
        }
        self.left_out(shape, &said.read, &uses, name);
        made
    }

    fn fill(&mut self, said: &mut Settings, method: &str, name: &str) -> Stitch {
        // (Its first versions put no underlay under a fill.)
        let underlaid = said.flag("fill_underlay").unwrap_or(self.version > 0);
        let spacing = said.positive("row_spacing_mm");
        match method {
            "contour_fill" => {
                let strategy = said.number("contour_strategy").map_or(0, |n| n.round() as i64);
                if strategy == 2 {
                    self.say(name, "Ink/Stitch's double spiral is sewn here as a single spiral.");
                }
                self.no_underlay(said, underlaid, "contour fill", name);
                Stitch::Contour(ContourStitch {
                    spacing,
                    length: said.positive("max_stitch_length_mm"),
                    spiral: strategy == 1 || strategy == 2,
                })
            }
            "circular_fill" => {
                self.say(
                    name,
                    "Ink/Stitch's circular fill is sewn here as a spiral from the outline in, the nearest there is.",
                );
                self.no_underlay(said, underlaid, "circular fill", name);
                Stitch::Contour(ContourStitch {
                    spacing,
                    length: said.positive("running_stitch_length_mm"),
                    spiral: true,
                })
            }
            "meander_fill" => {
                for unsewn in ["meander_pattern", "meander_scale_percent", "meander_angle"] {
                    said.text(unsewn);
                }
                self.say(
                    name,
                    "Ink/Stitch's meander fill is sewn here in Broidy's own meander: its pattern, scale and angle aren't the file's.",
                );
                self.no_underlay(said, underlaid, "meander fill", name);
                Stitch::Meander(MeanderStitch {
                    length: said.positive("running_stitch_length_mm"),
                    ..MeanderStitch::default()
                })
            }
            "cross_stitch" => {
                // (Ink/Stitch puts no underlay under its crosses.)
                for unsewn in UNDERLAY {
                    said.text(unsewn);
                }
                Stitch::Cross(CrossStitch {
                    cell: said.positive("pattern_size_mm"),
                })
            }
            _ => {
                match method {
                    "auto_fill" | "legacy_fill" | "guided_fill" => {}
                    "linear_gradient_fill" => self.say(
                        name,
                        "Ink/Stitch's linear gradient fill is sewn here as one fill in the gradient's first color.",
                    ),
                    "tartan_fill" => {
                        said.text("tartan");
                        self.say(
                            name,
                            "Ink/Stitch's tartan fill is sewn here as a plain fill: its stripes aren't read.",
                        );
                    }
                    other => self.say(
                        name,
                        format!("Ink/Stitch's fill method \"{other}\" isn't known here: it's sewn as a fill in rows."),
                    ),
                }
                if method == "guided_fill" && said.number("guided_fill_strategy").is_some_and(|n| n.round() == 1.0) {
                    self.say(
                        name,
                        "Ink/Stitch's guided fill in parallel offsets is sewn here as copies of its guide line.",
                    );
                }
                let angle = said.number("angle").unwrap_or(0.0);
                let mut fill = FillStitch {
                    angle: 0.0 - angle,
                    spacing,
                    length: said.positive("max_stitch_length_mm"),
                    stagger: (said.number("staggers"))
                        .filter(|staggers| *staggers >= 1.0)
                        .map(|staggers| staggers.round() as u32),
                    pull: said.number("pull_compensation_mm"),
                    ..FillStitch::default()
                };
                if said.flag("enable_random_stitch_length") == Some(true) {
                    let jitter = said.number("random_stitch_length_jitter_percent").unwrap_or(10.0);
                    fill.randomness = jitter.clamp(0.0, 100.0);
                }
                // (No underlay under the fill of its first versions.)
                let underlaid = underlaid && method != "legacy_fill";
                fill.underlay = Some(if underlaid { ROWS } else { FillUnderlay::NONE });
                if underlaid {
                    fill.underlay_spacing = (said.positive("fill_underlay_row_spacing_mm"))
                        .map(|s| s.clamp(defaults::UNDERLAY_SPACING_LEAST, defaults::UNDERLAY_SPACING_MOST));
                    fill.underlay_inset = (said.number("fill_underlay_inset_mm"))
                        .map(|inset| inset.clamp(0.0, defaults::UNDERLAY_INSET_MOST));
                    let angles = said.numbers("fill_underlay_angle");
                    let square = |turn: f64| ((turn - angle - 90.0).rem_euclid(180.0) + 0.5).rem_euclid(180.0) < 1.0;
                    if angles.len() > 1 {
                        self.say(
                            name,
                            "Ink/Stitch's fill_underlay_angle gives more than one layer of underlay: one is sewn here, square to the fill's rows.",
                        );
                    } else if angles.first().is_some_and(|turn| !square(*turn)) {
                        self.say(
                            name,
                            "Ink/Stitch's fill_underlay_angle is left out: an underlay's rows here are square to its fill's.",
                        );
                    }
                    let length = fill.length.unwrap_or(3.0);
                    if said
                        .positive("fill_underlay_max_stitch_length_mm")
                        .is_some_and(|l| (l - length).abs() > 1e-6)
                    {
                        self.say(
                            name,
                            "Ink/Stitch's fill_underlay_max_stitch_length_mm is left out: an underlay's stitches here are as long as its fill's.",
                        );
                    }
                } else {
                    for unsewn in UNDERLAY {
                        said.text(unsewn);
                    }
                }
                Stitch::Fill(fill)
            }
        }
    }

    /// A fill with no underlay here: its underlay's settings read, and if
    /// it's to have one, that said.
    fn no_underlay(&mut self, said: &mut Settings, underlaid: bool, what: &str, name: &str) {
        if underlaid {
            self.say(
                name,
                format!("the underlay Ink/Stitch puts under its {what} isn't sewn: there's none under one here."),
            );
        }
        for unsewn in UNDERLAY {
            said.text(unsewn);
        }
    }

    /// A line that isn't a satin column, sewn as Ink/Stitch's `method`.
    fn stroke(&mut self, said: &mut Settings, method: &str, outline: &Path, width: f64, name: &str) -> Object {
        let stitch = match method {
            "zigzag_stitch" => {
                // (Its pull was said as a satin's is, twice as far, before
                // version 3.)
                let pull = said.number("stroke_pull_compensation_mm").or_else(|| {
                    (self.version < 3)
                        .then(|| said.number("pull_compensation_mm").map(|pull| pull / 2.0))
                        .flatten()
                });
                Stitch::Satin(SatinStitch {
                    spacing: said.positive("zigzag_spacing_mm"),
                    pull,
                    underlay: Some(SatinUnderlay::NONE),
                    ..SatinStitch::of_width(width)
                })
            }
            "manual_stitch" => Stitch::Manual,
            "ripple_stitch" if outline.subpaths.iter().all(|line| line.closed) => {
                // Its lines from the outline to the middle, so many of
                // them, unless it says how far apart.
                let bounds = outline.bounds();
                let lines = said.number("line_count").filter(|n| *n >= 1.0).unwrap_or(10.0);
                let spacing = (said.positive("min_line_dist_mm"))
                    .unwrap_or(bounds.width().min(bounds.height()) / 2.0 / lines.round());
                Stitch::Ripple(RippleStitch {
                    spacing: Some(spacing).filter(|spacing| *spacing > 0.0),
                    length: said.positive("running_stitch_length_mm"),
                    spiral: false,
                })
            }
            _ => {
                match method {
                    "running_stitch" => {}
                    "ripple_stitch" => self.say(
                        name,
                        "Ink/Stitch's ripple stitch along an open line is sewn here as a running stitch along it.",
                    ),
                    other => self.say(
                        name,
                        format!(
                            "Ink/Stitch's stroke method \"{other}\" isn't known here: it's sewn as a running stitch."
                        ),
                    ),
                }
                let lengths = said.numbers("running_stitch_length_mm");
                let beans = said.numbers("bean_stitch_repeats");
                for (setting, values) in [("running_stitch_length_mm", &lengths), ("bean_stitch_repeats", &beans)] {
                    if values.len() > 1 {
                        self.say(
                            name,
                            format!("Ink/Stitch's {setting} goes through more than one value: it's sewn here with the first."),
                        );
                    }
                }
                // (A running stitch was shorter in its first versions.)
                let length = (lengths.first().copied())
                    .filter(|length| *length > 0.0)
                    .or((self.version == 0).then_some(1.5));
                Stitch::Run(RunStitch {
                    length,
                    passes: said.number("repeats").map_or(1, |n| n.round().max(1.0) as u32),
                    // Each bean repeat goes back over a stitch and on again.
                    bean: beans.first().map_or(1, |n| 1 + 2 * n.round().max(0.0) as u32),
                    joined: false,
                })
            }
        };
        Object::new(outline.clone(), stitch, Color::BLACK)
    }

    /// A satin column: between two rails with rungs across them, or
    /// along a single line as wide as it's drawn.
    fn satin(&mut self, said: &mut Settings, outline: &Path, width: f64, name: &str) -> Object {
        let method = said.satin_method();
        match method.as_str() {
            "satin_column" | "s_stitch" | "zigzag" => {}
            "e_stitch" => self.say(
                name,
                "Ink/Stitch's E stitch is sewn here as a satin, the nearest there is.",
            ),
            other => self.say(
                name,
                format!("Ink/Stitch's satin method \"{other}\" isn't known here: it's sewn as a satin."),
            ),
        }
        let lines: Vec<&Subpath> = outline
            .subpaths
            .iter()
            .filter(|line| !line.segments.is_empty())
            .collect();
        let swap = said.flag("swap_satin_rails") == Some(true);
        let (path, column) = match lines[..] {
            [_] => (outline.clone(), SatinColumn::Centerline),
            _ => (railed(&lines, swap), SatinColumn::Rails),
        };
        let underlay = SatinUnderlay {
            center: said.flag("center_walk_underlay") == Some(true),
            edge: said.flag("contour_underlay") == Some(true),
            zigzag: said.flag("zigzag_underlay") == Some(true),
        };
        // What's set of an underlay that isn't sewn isn't anything to say.
        for (on, settings) in [
            (underlay.center, &CENTER_UNDERLAY[..]),
            (underlay.edge, &EDGE_UNDERLAY[..]),
            (underlay.zigzag, &ZIGZAG_UNDERLAY[..]),
        ] {
            if !on {
                for setting in settings {
                    said.text(setting);
                }
            }
        }
        let edge_inset = said.number("contour_underlay_inset_mm").filter(|_| underlay.edge);
        let zigzag_inset = said.number("zigzag_underlay_inset_mm").filter(|_| underlay.zigzag);
        if let (Some(edge), Some(zigzag)) = (edge_inset, zigzag_inset)
            && (edge - zigzag).abs() > 1e-6
        {
            self.say(
                name,
                "Ink/Stitch's zigzag_underlay_inset_mm is left out: both underlays here are as far in as the contour underlay.",
            );
        }
        let pulls = said.numbers("pull_compensation_mm");
        let short = |said: &mut Settings, setting: &str| {
            let zero = said.peek(setting).is_some_and(|n| n == 0.0);
            if zero {
                said.text(setting);
            }
            zero
        };
        let unshortened = short(said, "short_stitch_inset") | short(said, "short_stitch_distance_mm");
        let satin = SatinStitch {
            column,
            spacing: said.positive("zigzag_spacing_mm"),
            style: match method.as_str() {
                "s_stitch" => SatinStyle::SStitch,
                _ => SatinStyle::Satin,
            },
            underlay: Some(underlay),
            underlay_inset: (edge_inset.or(zigzag_inset)).map(|inset| inset.clamp(0.0, 3.0)),
            // (Measured peak to peak there: from one needle point to the
            // next here.)
            underlay_spacing: (said.positive("zigzag_underlay_spacing_mm"))
                .filter(|_| underlay.zigzag)
                .map(|spacing| (spacing / 2.0).clamp(0.5, 6.0)),
            pull: (!pulls.is_empty()).then(|| pulls.iter().sum::<f64>() / pulls.len() as f64),
            split: said.positive("max_stitch_length_mm"),
            short_stitches: unshortened.then_some(false),
            // Its satin column goes straight across and back aslant; its
            // zigzag leans both ways.
            square: method != "zigzag" && method != "s_stitch",
            ..SatinStitch::of_width(width)
        };
        let mut object = Object::new(path, Stitch::Satin(satin), Color::BLACK);
        // Where it starts and ends, where it's not to be as near as can be
        // to what's sewn before and after (as of version 3; not before).
        let near = self.version >= CURRENT;
        if let Some(first) = object.path.subpaths.first() {
            if !said.flag("start_at_nearest_point").unwrap_or(near) {
                object.start = Some(first.start);
            }
            if !said.flag("end_at_nearest_point").unwrap_or(near) {
                object.end = Some(first.end());
            }
        }
        object
    }

    /// What's said of a shape that's been left out: each of its settings
    /// that hasn't been read, unless it's what Ink/Stitch takes anyway
    /// or isn't of how the shape is sewn.
    fn left_out(&mut self, shape: &Shape, read: &HashSet<String>, uses: &Uses, name: &str) {
        for (setting, value) in &shape.settings {
            if read.contains(setting) || QUIET.contains(&setting.as_str()) {
                continue;
            }
            let known: Vec<&(&str, &str, For)> =
                KNOWN.iter().filter(|(known, ..)| *known == setting.as_str()).collect();
            if known.is_empty() {
                self.say(
                    name,
                    format!("Ink/Stitch's {setting} isn't known here, and is left out."),
                );
            } else if (known.iter()).any(|(_, usual, of)| uses.take(of) && !same(value, usual)) {
                let why = match setting.as_str() {
                    "ties" | "force_lock_stitches" => "the knots at a shape's ends here are the design's",
                    lock if lock.starts_with("lock_") => "the knots at a shape's ends here are the design's",
                    "min_stitch_length_mm" | "min_jump_stitch_length_mm" => "the shortest stitch here is the design's",
                    _ => "there's nothing like it here",
                };
                self.say(name, format!("Ink/Stitch's {setting} is left out: {why}."));
            }
        }
    }

    /// Says something of a shape. Said of more than one, it's said once,
    /// naming them all.
    fn say(&mut self, name: &str, sentence: impl Into<String>) {
        let sentence = sentence.into();
        let name = if name.is_empty() { "A shape with no name" } else { name };
        match self.notes.iter_mut().find(|(said, _)| *said == sentence) {
            Some((_, names)) if names.iter().any(|named| named == name) => {}
            Some((_, names)) => names.push(name.to_string()),
            None => self.notes.push((sentence, vec![name.to_string()])),
        }
    }

    /// Says something of the drawing.
    fn say_of_all(&mut self, sentence: &str) {
        if !self.notes.iter().any(|(said, _)| said == sentence) {
            self.notes.push((sentence.to_string(), Vec::new()));
        }
    }

    /// What's done once all of it's read: what the commands say of the
    /// objects their shapes were made into, a guided fill's guide line
    /// given it, and what's to be said said.
    pub(super) fn finish(mut self, objects: &mut [(Option<u32>, Object)], notes: &mut Vec<String>) {
        let mut of: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, key) in &self.made {
            of.entry(key.clone()).or_default().push(*at);
        }
        let commands = std::mem::take(&mut self.commands);
        for command in &commands {
            let made = command
                .of
                .as_ref()
                .and_then(|key| of.get(key))
                .cloned()
                .unwrap_or_default();
            let filled = || {
                (made.iter().copied())
                    .find(|at| objects[*at].1.stitch.covers_area())
                    .or(made.first().copied())
            };
            let named = || {
                (command.of.as_ref())
                    .and_then(|key| self.shapes.get(key)?.name.clone())
                    .unwrap_or_default()
            };
            match command.name.as_str() {
                "trim" => {
                    if let Some(&last) = made.last() {
                        objects[last].1.trim_after = true;
                    }
                }
                "stop" => {
                    if let Some(&last) = made.last() {
                        objects[last].1.stop_after = true;
                    }
                }
                "starting_point" => {
                    if let (Some(at), Some(place)) = (filled(), command.at) {
                        objects[at].1.start = Some(place);
                    }
                }
                "ending_point" => {
                    if let (Some(at), Some(place)) = (filled(), command.at) {
                        objects[at].1.end = Some(place);
                    }
                }
                "ignore_object" | "ignore_layer" => {}
                "origin" => self.say_of_all(
                    "Ink/Stitch's origin command is left out: a machine's file made here has the middle of the hoop as its origin.",
                ),
                "stop_position" => {
                    self.say_of_all("Ink/Stitch's stop position command is left out: where the frame goes at a stop is the machine's here.")
                }
                "autoroute_start" | "autoroute_end" => {
                    let name = named();
                    self.say(
                        &name,
                        "Ink/Stitch's auto-route start and end commands are left out: what's here is sewn in the file's order.",
                    );
                }
                "satin_cut_point" => {
                    let name = named();
                    self.say(&name, "Ink/Stitch's satin cut point is left out: it's for cutting a satin there.");
                }
                "target_point" => {
                    let name = named();
                    self.say(&name, "Ink/Stitch's target point is left out: a ripple here goes to its shape's middle.");
                }
                other => self.say_of_all(&format!("Ink/Stitch's {other} command isn't known here, and is left out.")),
            }
        }
        // A guided fill's rows follow the guide line in its group.
        for (at, key) in std::mem::take(&mut self.made) {
            // (A clone's is what it's a clone of.)
            let shape = (self.clones.get(&key))
                .and_then(|shapes| self.shapes.get(shapes.first()?))
                .or_else(|| self.shapes.get(&key));
            let Some(shape) = shape else {
                continue;
            };
            let (guided, within) = (Settings::of(shape).fill_method() == "guided_fill", shape.within);
            let object = &mut objects[at].1;
            if let (true, Stitch::Fill(fill)) = (guided, &mut object.stitch) {
                match self.guides.iter().find(|(guide_within, _)| *guide_within == within) {
                    Some((_, guide)) => fill.guide = Some(guide.clone()),
                    None => {
                        let name = object.name.clone();
                        self.say(
                            &name,
                            "Ink/Stitch's guided fill has no guide line in its group: it's sewn in straight rows.",
                        );
                    }
                }
            }
        }
        for (sentence, names) in self.notes {
            notes.push(match names.len() {
                0 => sentence,
                _ => format!("{}: {sentence}", listed(&names)),
            });
        }
    }
}

/// Names one after another: "a, b and c", "a, b, c and 2 more".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] if names.len() <= 3 => format!("{} and {last}", first.join(", ")),
        _ => format!("{} and {} more", names[..3].join(", "), names.len() - 3),
    }
}

/// Where a level row points once turned and stretched by `turn`.
fn turned(angle: f64, turn: [f64; 4]) -> f64 {
    let [a, b, c, d] = turn;
    let (x, y) = (angle.to_radians().cos(), angle.to_radians().sin());
    let (x, y) = (a * x + c * y, b * x + d * y);
    if x.hypot(y) < 1e-9 {
        angle
    } else {
        y.atan2(x).to_degrees()
    }
}

/// A satin column's lines as they're sewn here: its two rails first, as
/// drawn, then the rungs across them. Ink/Stitch tells them apart by
/// what crosses what, and where there are only two, takes each point of
/// one as facing the same point of the other.
fn railed(lines: &[&Subpath], swap: bool) -> Path {
    let flat: Vec<Vec<Point>> = (lines.iter())
        .map(|line| {
            let mut points = line.flatten(0.05);
            if line.closed
                && let Some(&first) = points.first()
            {
                points.push(first);
            }
            points
        })
        .collect();
    let long = |points: &[Point]| points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f64>();
    let rails: Vec<usize> = if lines.len() <= 2 {
        (0..lines.len()).collect()
    } else {
        let crosses = |a: &[Point], b: &[Point]| {
            (a.windows(2)).any(|p| (b.windows(2)).any(|q| segment_intersection(p[0], p[1], q[0], q[1]).is_some()))
        };
        let counts: Vec<usize> = (0..flat.len())
            .map(|i| {
                (0..flat.len())
                    .filter(|&j| j != i && crosses(&flat[i], &flat[j]))
                    .count()
            })
            .collect();
        // With one rung, each rail crosses one other line; with more, the
        // rails cross more than two.
        let possible: Vec<usize> = (0..flat.len())
            .filter(|&i| {
                long(&flat[i]) > 0.001
                    && if lines.len() == 3 {
                        counts[i] == 1
                    } else {
                        counts[i] > 2
                    }
            })
            .collect();
        if possible.len() == 2 {
            possible
        } else {
            // Like a #, or like no ladder at all: the two longest.
            let mut by_length: Vec<usize> = (0..flat.len()).collect();
            by_length.sort_by(|&i, &j| long(&flat[j]).total_cmp(&long(&flat[i])));
            let mut longest = by_length[..2].to_vec();
            longest.sort_unstable();
            longest
        }
    };
    let mut sides: Vec<Subpath> = rails.iter().map(|&i| lines[i].clone()).collect();
    if swap && sides.len() == 2 {
        sides.swap(0, 1);
    }
    let mut rungs: Vec<Subpath> = (0..lines.len())
        .filter(|i| !rails.contains(i))
        .map(|i| lines[i].clone())
        .collect();
    if lines.len() == 2 {
        rungs = implied_rungs(&sides[0], &sides[1]);
    }
    Path {
        subpaths: sides.into_iter().chain(rungs).collect(),
    }
}

/// The rungs two rails with as many points as each other have: across
/// from each point of one between its ends to the point of the other
/// facing it, a little past each.
fn implied_rungs(a: &Subpath, b: &Subpath) -> Vec<Subpath> {
    let nodes = |line: &Subpath| {
        let mut points = vec![line.start];
        points.extend(line.segments.iter().map(Segment::end));
        if line.closed && points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-9 {
            points.pop();
        }
        points
    };
    let (on_a, on_b) = (nodes(a), nodes(b));
    let n = on_a.len();
    if n != on_b.len() {
        return Vec::new();
    }
    let facing: Vec<(Point, Point)> = if a.closed && b.closed {
        (1..n).map(|i| (on_a[i], on_b[i])).collect()
    } else if n > 2 {
        let last = n - 1;
        let reversed = on_a[0].distance(on_b[0]) + on_a[last].distance(on_b[last])
            > on_a[0].distance(on_b[last]) + on_a[last].distance(on_b[0]);
        (1..last)
            .map(|i| (on_a[i], on_b[if reversed { last - i } else { i }]))
            .collect()
    } else {
        Vec::new()
    };
    (facing.into_iter())
        .filter_map(|(p, q)| {
            let past = (q - p) * 0.05;
            Subpath::polyline(&[p - past, q + past], false)
        })
        .collect()
}

/// A shape's settings, as they're read: what's read is kept count of,
/// so what isn't can be said.
struct Settings<'a> {
    shape: &'a Shape,
    read: HashSet<String>,
}

impl<'a> Settings<'a> {
    fn of(shape: &'a Shape) -> Settings<'a> {
        Settings {
            shape,
            read: HashSet::new(),
        }
    }

    fn text(&mut self, name: &str) -> Option<&'a str> {
        self.read.insert(name.to_string());
        self.shape.settings.get(name).map(String::as_str)
    }

    /// Its numbers: some settings are more than one, one after another.
    fn numbers(&mut self, name: &str) -> Vec<f64> {
        (self.text(name).unwrap_or_default())
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter_map(|number| number.parse::<f64>().ok())
            .filter(|number| number.is_finite())
            .collect()
    }

    fn number(&mut self, name: &str) -> Option<f64> {
        self.numbers(name).first().copied()
    }

    fn positive(&mut self, name: &str) -> Option<f64> {
        self.number(name).filter(|number| *number > 0.0)
    }

    /// A number, without counting it read.
    fn peek(&self, name: &str) -> Option<f64> {
        self.shape.settings.get(name)?.trim().parse().ok()
    }

    fn flag(&mut self, name: &str) -> Option<bool> {
        let said = self.text(name)?.trim().to_lowercase();
        (!said.is_empty()).then_some(matches!(said.as_str(), "yes" | "y" | "true" | "t" | "1"))
    }

    /// Its fill's method, by its name now.
    fn fill_method(&mut self) -> String {
        let old = self.flag("auto_fill");
        match self.text("fill_method").map(str::trim) {
            Some("0") => "auto_fill",
            Some("1") => "contour_fill",
            Some("2") => "guided_fill",
            Some("3") => "legacy_fill",
            Some(method) if !method.is_empty() => method,
            _ if old == Some(false) => "legacy_fill",
            _ => "auto_fill",
        }
        .to_string()
    }

    /// Its line's method, by its name now: what it says, or what it was
    /// as its first versions had it.
    fn stroke_method(&mut self, shape: &Shape, version: u32) -> String {
        let manual = self.flag("manual_stitch") == Some(true);
        let said = self
            .text("stroke_method")
            .map(str::trim)
            .filter(|method| !method.is_empty());
        if version < 2 && shape.tag == "polyline" {
            return "manual_stitch".to_string();
        }
        match said {
            Some("0") => "running_stitch",
            Some("1") => "ripple_stitch",
            Some(method) => method,
            None if manual => "manual_stitch",
            // (A line not dashed was sewn in zigzags at first.)
            None if version == 0 && !shape.dashed => "zigzag_stitch",
            None => "running_stitch",
        }
        .to_string()
    }

    fn satin_method(&mut self) -> String {
        let e = self.flag("e_stitch") == Some(true);
        match self.text("satin_method").map(str::trim) {
            Some("0") => "satin_column",
            Some(method) if !method.is_empty() => method,
            _ if e => "e_stitch",
            _ => "satin_column",
        }
        .to_string()
    }
}

/// What a shape is sewn as, as Ink/Stitch has it: the method of its fill,
/// of its line, and whether its line is a satin column.
#[derive(Default)]
struct Uses {
    fill: Option<String>,
    stroke: Option<String>,
    satin: bool,
}

impl Uses {
    /// Whether a setting for this is one this shape takes.
    fn take(&self, of: &For) -> bool {
        let among = |method: &Option<String>, methods: &[&str]| {
            method
                .as_deref()
                .is_some_and(|method| methods.is_empty() || methods.contains(&method))
        };
        match of {
            For::Any => true,
            For::Fill(methods) => among(&self.fill, methods),
            For::Stroke(methods) => among(&self.stroke, methods),
            For::Satin => self.satin,
        }
    }
}

/// What a setting of Ink/Stitch's is for: any shape, a fill by one of
/// these methods (any, where there are none), a line by one of these, or
/// a satin column.
enum For {
    Any,
    Fill(&'static [&'static str]),
    Stroke(&'static [&'static str]),
    Satin,
}

/// Whether what's said of a setting is what it is when it isn't said:
/// one of what's given, `|` between them.
fn same(said: &str, usual: &str) -> bool {
    let said = said.trim();
    if (usual.split('|')).any(|usual| usual.trim().eq_ignore_ascii_case(said)) {
        return true;
    }
    let flag = |text: &str| match text.to_lowercase().as_str() {
        "yes" | "y" | "true" | "t" => Some(true),
        "no" | "n" | "false" | "f" => Some(false),
        _ => None,
    };
    match (said.parse::<f64>(), usual.parse::<f64>()) {
        (Ok(said), Ok(usual)) => (said - usual).abs() < 1e-9,
        _ => flag(said).is_some() && flag(said) == flag(usual),
    }
}

/// A fill's underlay's settings.
const UNDERLAY: [&str; 7] = [
    "fill_underlay",
    "fill_underlay_angle",
    "fill_underlay_row_spacing_mm",
    "fill_underlay_max_stitch_length_mm",
    "fill_underlay_inset_mm",
    "fill_underlay_skip_last",
    "underlay_underpath",
];
const CENTER_UNDERLAY: [&str; 4] = [
    "center_walk_underlay_stitch_length_mm",
    "center_walk_underlay_stitch_tolerance_mm",
    "center_walk_underlay_repeats",
    "center_walk_underlay_position",
];
const EDGE_UNDERLAY: [&str; 4] = [
    "contour_underlay_stitch_length_mm",
    "contour_underlay_stitch_tolerance_mm",
    "contour_underlay_inset_mm",
    "contour_underlay_inset_percent",
];
const ZIGZAG_UNDERLAY: [&str; 4] = [
    "zigzag_underlay_spacing_mm",
    "zigzag_underlay_inset_mm",
    "zigzag_underlay_inset_percent",
    "zigzag_underlay_max_stitch_length_mm",
];

/// Ink/Stitch's attributes that aren't how a shape's sewn, or that are
/// only of what's left out and said already.
const QUIET: &[&str] = &[
    "random_seed",
    "clone",
    "polyline",
    "invisible_layers",
    "layer_visibility",
    "sew_stack",
    "inkstitch",
    "grid_size",
    "pattern_interval",
    "pattern_offset",
    "tartan",
];

const AUTO: &str = "auto_fill";
const CONTOUR: &str = "contour_fill";
const GUIDED: &str = "guided_fill";
const MEANDER: &str = "meander_fill";
const CIRCULAR: &str = "circular_fill";
const GRADIENT: &str = "linear_gradient_fill";
const TARTAN: &str = "tartan_fill";
const LEGACY: &str = "legacy_fill";
const CROSS: &str = "cross_stitch";
const RUNNING: &str = "running_stitch";
const RIPPLE: &str = "ripple_stitch";
const ZIGZAG: &str = "zigzag_stitch";
const MANUAL: &str = "manual_stitch";

/// Ink/Stitch's settings, what each is when it isn't said, and what
/// it's for: a setting that's read by what it's mapped to here isn't
/// looked up here; one that isn't is said if it's set otherwise than
/// this, where it's of how the shape is sewn.
const KNOWN: &[(&str, &str, For)] = &[
    // What's read wherever it's of how the shape is sewn, so it's only
    // looked up here where it isn't.
    ("satin_column", "false", For::Any),
    ("stroke_first", "false", For::Any),
    ("trim_after", "false", For::Any),
    ("stop_after", "false", For::Any),
    ("fill_method", "0|auto_fill", For::Fill(&[])),
    ("auto_fill", "true", For::Fill(&[])),
    ("fill_underlay", "true", For::Fill(&[])),
    ("fill_underlay_angle", "", For::Fill(&[])),
    ("fill_underlay_row_spacing_mm", "", For::Fill(&[])),
    ("fill_underlay_max_stitch_length_mm", "", For::Fill(&[])),
    ("fill_underlay_inset_mm", "0", For::Fill(&[])),
    ("meander_pattern", "0", For::Fill(&[MEANDER])),
    ("meander_angle", "0", For::Fill(&[MEANDER])),
    ("meander_scale_percent", "100", For::Fill(&[MEANDER])),
    ("pattern_size_mm", "3", For::Fill(&[CROSS])),
    ("stroke_method", "0|running_stitch", For::Stroke(&[])),
    ("manual_stitch", "false", For::Stroke(&[])),
    ("satin_method", "0|satin_column", For::Satin),
    ("e_stitch", "false", For::Satin),
    ("swap_satin_rails", "false", For::Satin),
    ("center_walk_underlay", "false", For::Satin),
    ("contour_underlay", "false", For::Satin),
    ("zigzag_underlay", "false", For::Satin),
    ("contour_underlay_inset_mm", "0.4", For::Satin),
    ("zigzag_underlay_inset_mm", "", For::Satin),
    ("zigzag_underlay_spacing_mm", "3", For::Satin),
    ("pull_compensation_mm", "0", For::Satin),
    ("max_stitch_length_mm", "", For::Satin),
    ("zigzag_spacing_mm", "0.4", For::Satin),
    ("start_at_nearest_point", "true", For::Satin),
    ("end_at_nearest_point", "true", For::Satin),
    // Any shape.
    ("min_stitch_length_mm", "", For::Any),
    ("min_jump_stitch_length_mm", "", For::Any),
    ("ties", "0|true", For::Any),
    ("force_lock_stitches", "false", For::Any),
    ("lock_start", "half_stitch", For::Any),
    ("lock_custom_start", "", For::Any),
    ("lock_start_scale_mm", "0.7", For::Any),
    ("lock_start_scale_percent", "100", For::Any),
    ("lock_end", "half_stitch", For::Any),
    ("lock_custom_end", "", For::Any),
    ("lock_end_scale_mm", "0.7", For::Any),
    ("lock_end_scale_percent", "100", For::Any),
    ("cutwork_needle", "", For::Any),
    ("sew_stack_only", "false", For::Any),
    ("flip_angle", "false", For::Any),
    // A fill.
    ("join_style", "0", For::Fill(&[CONTOUR])),
    ("avoid_self_crossing", "false", For::Fill(&[CONTOUR])),
    ("clockwise", "true", For::Fill(&[CONTOUR])),
    ("clip", "false", For::Fill(&[MEANDER])),
    ("smoothness_mm", "0", For::Fill(&[CONTOUR, MEANDER])),
    ("expand_mm", "0", For::Fill(&[])),
    ("gap_fill_rows", "0", For::Fill(&[AUTO])),
    ("angle", "0", For::Fill(&[AUTO, LEGACY])),
    ("tartan_angle", "-45", For::Fill(&[TARTAN])),
    (
        "max_stitch_length_mm",
        "3",
        For::Fill(&[AUTO, CONTOUR, GUIDED, GRADIENT, TARTAN, LEGACY]),
    ),
    (
        "row_spacing_mm",
        "0.25",
        For::Fill(&[AUTO, CONTOUR, GUIDED, CIRCULAR, GRADIENT, TARTAN, LEGACY]),
    ),
    ("end_row_spacing_mm", "", For::Fill(&[AUTO, CIRCULAR, LEGACY])),
    ("staggers", "4", For::Fill(&[AUTO, GUIDED, GRADIENT, TARTAN, LEGACY])),
    ("skip_last", "false", For::Fill(&[AUTO, GUIDED, GRADIENT, LEGACY])),
    ("flip", "false", For::Fill(&[LEGACY])),
    ("reverse", "false", For::Fill(&[LEGACY])),
    ("stop_at_ending_point", "false", For::Fill(&[GRADIENT, TARTAN])),
    ("underpath", "true", For::Fill(&[AUTO, GUIDED, CIRCULAR])),
    (
        "running_stitch_length_mm",
        "2.5",
        For::Fill(&[AUTO, GUIDED, MEANDER, CIRCULAR, GRADIENT, TARTAN]),
    ),
    (
        "running_stitch_tolerance_mm",
        "0.1",
        For::Fill(&[AUTO, CONTOUR, GUIDED, MEANDER, CIRCULAR, GRADIENT, TARTAN]),
    ),
    (
        "enable_random_stitch_length",
        "false",
        For::Fill(&[AUTO, CONTOUR, GUIDED, CIRCULAR, GRADIENT]),
    ),
    (
        "random_stitch_length_jitter_percent",
        "10",
        For::Fill(&[AUTO, CONTOUR, GUIDED, CIRCULAR, GRADIENT]),
    ),
    ("repeats", "1", For::Fill(&[MEANDER, CIRCULAR])),
    ("bean_stitch_repeats", "0", For::Fill(&[MEANDER, CIRCULAR, TARTAN])),
    ("zigzag_spacing_mm", "0", For::Fill(&[MEANDER])),
    ("zigzag_width_mm", "3", For::Fill(&[MEANDER])),
    ("rows_per_thread", "2", For::Fill(&[TARTAN])),
    ("herringbone_width_mm", "0", For::Fill(&[TARTAN])),
    ("pull_compensation_mm", "0", For::Fill(&[AUTO])),
    ("pull_compensation_percent", "0", For::Fill(&[AUTO])),
    ("fill_underlay_skip_last", "false", For::Fill(&[])),
    ("underlay_underpath", "true", For::Fill(&[])),
    ("cross_stitch_method", "0|simple_cross", For::Fill(&[CROSS])),
    ("cross_thread_count", "4", For::Fill(&[CROSS])),
    ("canvas_grid_origin", "true", For::Fill(&[CROSS])),
    ("cross_offset_mm", "0", For::Fill(&[CROSS])),
    ("fill_coverage", "50", For::Fill(&[CROSS])),
    ("max_cross_stitch_length_mm", "11", For::Fill(&[CROSS])),
    ("guided_fill_strategy", "0", For::Fill(&[GUIDED])),
    ("contour_strategy", "0", For::Fill(&[CONTOUR])),
    // A line.
    ("repeats", "1", For::Stroke(&[RUNNING, RIPPLE, ZIGZAG])),
    (
        "bean_stitch_repeats",
        "0",
        For::Stroke(&[RUNNING, RIPPLE, MANUAL, ZIGZAG]),
    ),
    ("manual_pattern_placement", "false", For::Stroke(&[RIPPLE])),
    ("running_stitch_length_mm", "2.5", For::Stroke(&[RUNNING, RIPPLE])),
    ("running_stitch_tolerance_mm", "0.2", For::Stroke(&[RUNNING, RIPPLE])),
    ("enable_random_stitch_length", "false", For::Stroke(&[RUNNING, RIPPLE])),
    (
        "random_stitch_length_jitter_percent",
        "10",
        For::Stroke(&[RUNNING, RIPPLE]),
    ),
    ("max_stitch_length_mm", "", For::Stroke(&[MANUAL])),
    ("zigzag_spacing_mm", "0.4", For::Stroke(&[ZIGZAG])),
    ("stroke_pull_compensation_mm", "0", For::Stroke(&[ZIGZAG])),
    ("zigzag_angle", "0", For::Stroke(&[ZIGZAG])),
    ("line_count", "10", For::Stroke(&[RIPPLE])),
    ("min_line_dist_mm", "", For::Stroke(&[RIPPLE])),
    ("satin_guide_pattern_position", "default", For::Stroke(&[RIPPLE])),
    ("staggers", "0", For::Stroke(&[RIPPLE])),
    ("skip_start", "0", For::Stroke(&[RIPPLE])),
    ("skip_end", "0", For::Stroke(&[RIPPLE])),
    ("flip_copies", "true", For::Stroke(&[RIPPLE])),
    ("exponent", "1", For::Stroke(&[RIPPLE])),
    ("flip_exponent", "false", For::Stroke(&[RIPPLE])),
    ("reverse", "false", For::Stroke(&[RIPPLE])),
    ("reverse_rails", "automatic", For::Stroke(&[RIPPLE])),
    ("swap_satin_rails", "false", For::Stroke(&[RIPPLE])),
    ("grid_size_mm", "0", For::Stroke(&[RIPPLE])),
    ("grid_first", "false", For::Stroke(&[RIPPLE])),
    ("scale_axis", "0", For::Stroke(&[RIPPLE])),
    ("scale_start", "100", For::Stroke(&[RIPPLE])),
    ("scale_end", "0", For::Stroke(&[RIPPLE])),
    ("rotate_ripples", "true", For::Stroke(&[RIPPLE])),
    ("join_style", "0", For::Stroke(&[RIPPLE])),
    // A satin column.
    ("random_width_decrease_percent", "0", For::Satin),
    ("random_width_increase_percent", "0", For::Satin),
    ("random_zigzag_spacing_percent", "0", For::Satin),
    ("split_method", "default|0", For::Satin),
    ("random_split_jitter_percent", "0", For::Satin),
    ("random_split_phase", "false", For::Satin),
    ("min_random_split_length_mm", "", For::Satin),
    ("split_staggers", "4", For::Satin),
    ("short_stitch_inset", "15", For::Satin),
    ("short_stitch_distance_mm", "0.25", For::Satin),
    ("pull_compensation_percent", "0", For::Satin),
    ("reverse_rails", "automatic|none", For::Satin),
    ("running_stitch_length_mm", "2.5", For::Satin),
    ("running_stitch_tolerance_mm", "0.1", For::Satin),
    ("running_stitch_position", "50", For::Satin),
    ("contour_underlay_stitch_length_mm", "3", For::Satin),
    ("contour_underlay_stitch_tolerance_mm", "0.2", For::Satin),
    ("contour_underlay_inset_percent", "0", For::Satin),
    ("center_walk_underlay_stitch_length_mm", "3", For::Satin),
    ("center_walk_underlay_stitch_tolerance_mm", "0.2", For::Satin),
    ("center_walk_underlay_repeats", "2", For::Satin),
    ("center_walk_underlay_position", "50", For::Satin),
    ("zigzag_underlay_inset_percent", "", For::Satin),
    ("zigzag_underlay_max_stitch_length_mm", "", For::Satin),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_listed_as_said() {
        let names = |n: usize| (1..=n).map(|i| format!("a{i}")).collect::<Vec<_>>();
        assert_eq!(listed(&names(1)), "a1");
        assert_eq!(listed(&names(2)), "a1 and a2");
        assert_eq!(listed(&names(3)), "a1, a2 and a3");
        assert_eq!(listed(&names(5)), "a1, a2, a3 and 2 more");
    }

    #[test]
    fn what_a_setting_is_when_its_not_said_is_told_however_its_written() {
        assert!(same("0.40", "0.4") && same("True", "true") && same("0", "0|true") && same("True", "0|true"));
        assert!(same("", "") && same("automatic", "automatic|none"));
        assert!(!same("3", "0|true") && !same("0.5", "") && !same("false", "true"));
    }
}
