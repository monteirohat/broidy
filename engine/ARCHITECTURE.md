# Broidy engine: architecture

The engine turns a drawn design into stitches and machine files. It has
no window and draws nothing: an app (desktop, iPad) hands it a `Design`
and gets back a `StitchPlan` to show and check, and the bytes of a file
a machine sews.

It is one crate, `broidy-engine`, in the workspace at the repository's
root. Everything below is under `engine/src/`.

## Ground rules

- **Millimetres, `f64`, everywhere.** x runs right, y runs down, and the
  origin is the middle of the hoop. A machine's tenth of a millimetre
  exists only inside `formats`, which rounds to it last of all.
- **The design is data; stitches are derived.** Nothing in `model` makes
  a stitch, and planning never changes the design. The same design
  always plans to the same stitches.
- **Typed settings for each kind of stitch.** An object's `Stitch` is an
  enum with one struct of settings per kind. A setting left as `None`
  follows the design's cloth, so changing the cloth changes every object
  that hasn't been told otherwise.
- **Generators are pure functions.** Each kind of stitch is a function
  from geometry and numbers to needle points. They know nothing of
  threads, order, cuts or files.
- **Ties come last.** Lock stitches are added when the command stream is
  built, so a plan can be shown, edited and re-exported without them
  piling up.
- **Its file is an SVG.** A design is worked on in an SVG
  (`io::design_to_svg`, `io::design_from_svg`): a drawing any program
  opens, each object a shape named for how it's sewn, that is also the
  whole design (below, under Lettering and SVG). What it keeps of the
  design it keeps as JSON (`"broidy": 1` is the file version): paths
  are SVG path data, points are `[x, y]`, colors are `"#rrggbb"`, and a
  photo's picture is the image file as base64. `Design::to_json` is the
  same design as JSON alone. Machine files are opened and written, not
  worked in.

## Layers

Each layer stands on the ones above it in this table and knows nothing
of the ones below.

| Layer     | What it holds                                                                 |
|-----------|-------------------------------------------------------------------------------|
| `geom`    | `Point`, `Transform`, `Rect`, `Path` (lines and Béziers, SVG path data in and out), polyline tools (measure, resample, offset, simplify), `Area` (polygons with holes: union, difference, intersection, offset, stroke, scanline spans) |
| `raster`  | `Raster` (PNG, JPEG, BMP and GIF read into pixels, EXIF orientation applied; the last two by readers of the engine's own), `Picture` (a picture as stitches read it), `Tone` (how dark, at the size it's sewn), `Mask` (which of it is the subject), `Matte` (a segmentation model's answer, how much of each place is the subject: read between its cells, cleaned for sewing, and a picture cut out by it, see Photo), `model_input` (a picture as such a model is given it), a picture resized, fitted within a size and written as a PNG, and the lines in a picture's pixels (`strands`: what's darker than so much, or a border between colors, thinned to chains a cell wide, with how wide the stroke is at each cell) |
| `model`   | `Design` (with who made it, its notes, and the `View` it's shown in), `Object`, `Stitch` and each kind's settings, `Color` and the `Spool` a thread is, `Fabric` and its presets, a tartan's ready-made `Sett`s, `Hoop`, `Lock`, `Settings`, `Image`, `Lettering`, layers and groups (`arrange`); smart objects, groups made
from what they're set as and made again when that changes or they're
moved, turned or resized (`smart`), the first of them an `Eye` (`eye`), a `Flower` (`flower`) and, since 0.4.0, an `EyePair` (`eye_pair`); a line drawn by hand made into an object (`pen`), the `Eraser`, a `Measure` from one place to another, a whole design made simpler (`Simplify`) and the swatch for a cloth; pictures laid on the page to draw over (`Reference`), a picture made shapes to fill and lines to sew (`trace`), and a picture made lines alone, down its drawn strokes or along the borders between its colors (`line_trace`); the changes made to a design, to go back over and make again (`History`), where the changes since a `mark` can be made one (`join_since`: what a program does to a design in many steps is one to go back over) or let go as if they hadn't been made (`forget_since`) |
| `text`    | `Fonts` (the font files an app hands over, those of a folder, and the computer's own) and lettering: words set in a font as an outline, and set again when they change; carets, letters a font lacks, and a design made for each of a list of names (`names`) |
| `stitch`  | One generator per kind: `running`, `satin`, `fill`, `contour`, `blanket`, `cross`, `applique`, `meander`, `motif`, `tartan`, `sashiko`, `border`, `couching`, `photo` (`flash`, `reef`); `columns` finds the satin columns of a filled shape |
| `plan`    | `plan(&Design) -> StitchPlan`: resolves settings against the cloth, removes fill under fill, orders and joins pieces, hides travel under an object's own stitches, cuts where it can't (or, where the design asks, sews over a fill that's there), splits into threads and stops. `plan::order` is the order a design is sewn in (`sewing`: as listed, its threads grouped, or as a cap is), and betters the order its objects are listed in |
| `formats` | `Stream` (stitch, jump, trim, color change, end, in 0.1 mm), and DST, EXP, PES, PEC, JEF, VP3 and PEN written from it and read back to it; Zeng Hsing's ZHS read, not written (`read_zhs`); a file cut short read as far as it goes, and said to be (`Stream::cut_short`); every design of a VP3 that holds several read, one after another where each one's middle puts it (`vp3::read_designs`, since 0.3.16); each thread's spool read from a VP3's thread blocks and a PES's list of threads (version 5 on), and written into a VP3's (`read`, `write`, since 0.3.16; a PES is still written as version 1, which names none); `inf`, the thread list that goes beside an EXP; `mend`, a machine file's faults found and put right; a plan kept whole as a file (`write_plan`) |
| `threads` | Makers' thread charts, twenty-four of them (`Chart`: Brother's and Janome's from the machine formats; Isacord Polyester, Sulky Rayon, Robison-Anton Rayon and Madeira Polyneon; and eighteen lines read from the tables in `threads/library/`, a thread a line): the nearest thread to a color, by how different the eye finds them (CIEDE2000). Madeira's has the numbers its card shows in a color another number has too, each a step off the other; its threads' names, and Isacord's, are the library's. `read_palette` reads a color table of someone's own from a GIMP palette (`.gpl`): its name, and each color with what it's called and, where the file says, its number |
| `machines` | The machines a design can be made for (`Machine`: maker, name, its hoops' sewing fields, the file it reads, its shortest stitch, how a file reaches it): `all`, `find`, `brands`, and `Design::set_machine` |
| `checks`  | `check(&Design, &StitchPlan) -> Vec<Issue>`: what's wrong with a design or may sew badly (see "What's checked"), and `density_map`, the thread on each square millimetre |
| `io`      | A machine file opened as a design of manual stitches (Coloreel's CSE and Zeng Hsing's ZHS too), each thread the spool the file names it as (a VP3, a PES of version 5 on, a ZHS), with whether it was cut short and, of a VP3 of several designs, the group each design is in (`Opened`), and with what's beside it (`Beside`: an EXP's thread list, found where `thread_lists_beside` says, and the machine's hoops); an SVG drawing brought in as objects (`svg`), one made with Ink/Stitch as its settings say (`inkstitch`); SVG pictures of a design and of a plan; the printable `worksheet` and `proof`; everything at once as a `bundle`, and `zip` |
| `shapes`  | The ready shapes (`ready`, 119 of them in 11 groups), each and each group named in the nine languages the apps speak (English and Portuguese with the shapes, the rest in `said`; `title_in` gives a name in a language, in English where it has none), the shapes found in a drawing or a picture (`in_drawing`, `in_picture`), and the catalog of them all to download (`catalog`), where a shape may be an `Emblem`: a line sewn as a line with circles and words on arcs within it (its `Part`s), as a round badge is, which `Emblem::objects` makes the objects of, the words set as the app says and centred over the top of their circle or round its bottom |
| `designs` | The catalog of designs to download, the `designs` folder of the repository: its index (`Catalog`, read as an app takes it with `Catalog::read` and checked with `problems`), and what's said of a design before it's downloaded, worked out from its file (`facts_of_design`: the hoop, the size of what's sewn, the stitches and the threads) |
| `extensions` | Extensions, the programs a desktop app runs on a design through its MCP server, as far as the engine has to do with them (it starts nothing): what one says of itself in its `extension.json` (`Manifest`, read and checked with `Manifest::read`; the button it may have in an app's window is its `Button`, at a `Place`), and the catalog of the ones there are to download, the `extensions` folder of the repository: its index (`Catalog`, read as an app takes it with `Catalog::read` and checked with `problems`), an entry of it written from an extension's folder (`CatalogExtension::of`), and what an extension and its files may be named (`good_id`, `good_file`) |

## From drawing to machine file

```
Design ──plan::plan──▶ StitchPlan ──Stream::from_plan──▶ Stream ──formats::write_stream──▶ bytes
  │                        │                               ▲
  │                        ├── checks::check ─▶ issues     └── formats::read_stream ◀── bytes
  │                        └── stats, steps (simulation)
  └── io::design_to_svg / design_from_svg (the design's file)
```

1. **`Design`** holds objects in sewing order, and beside them what
   isn't sewn but is kept with it: its name, who made it, notes, and
   the `View` an app shows it in (unit, grid, the cloth's color).
   `Hoop::fitting` picks the hoop a design of some size goes in, and
   `Design::machine` says which machine it's made for (below, under
   "Machines"). An
   `Object` is a `Path`, a `Stitch` (kind and settings), a thread
   `Color`, a few flags (`hidden`, `locked`, `trim_before`,
   `trim_after`, `stop_after`, and `keep`: sewn whole even under a fill
   sewn later), how its thread goes on to the next object
   (`carry_after`: carried loose, sewn straight across, or sewn along a
   way that was drawn), and optionally the points its sewing is to
   `start` and `end` at.
2. **`plan::sew`** turns one object into `Group`s of `Piece`s. A piece is
   a run of needle points with a count of leading underlay and a note of
   how it may be entered (`Ends`: fixed, reversible, a ring, or with
   alternative starts).
3. **`plan::plan`** walks the objects in the order the design is sewn
   in (`plan::order::sewing`: the order they're listed in, unless the
   design's settings ask for another, below under "Layers, groups and
   order"). Within a group it takes
   the nearest piece next (the one nearest the object's `start` first,
   and the one that can end nearest its `end` last; a fill's parts in
   an order of their own where that one would leave carried thread in
   sight, since 0.4.1: "The thread between a fill's parts", below). Between pieces it sews straight across a
   short gap, runs hidden travel under the object's own cover when a
   route exists (`plan::travel`, a small graph inside the object's
   area), and otherwise ends the run, which becomes a cut (but see
   "Thread sewn over a fill", below; and from one pass to the next of
   a satin's columns that meet, which have no cover known where
   they're drawn as lines, the needle goes straight on under satin
   still to come, since 0.4.1: "A satin's columns that branch",
   below). A change of
   thread or a stop starts a new `ColorBlock`. Where the design's
   `blend` is set, a gap up to that long is sewn across instead of cut
   wherever the thread can't be told from what it lies on (the cloth,
   or what's sewn there already, by how different the two colors
   look), and less far the more it would show. An object whose
   stitches were set by hand is sewn as they are (below).
4. **`StitchPlan`** is `ColorBlock`s of `Run`s of points, each run
   tagged with which object and layer its stitches came from. It answers
   `stats()`, `steps()` (for a simulator), `object_stitches()` and
   `sequence()` (the objects in the order they're sewn, a color block
   at a time; a hidden object with the objects of its thread, where it
   would be sewn, or in a block of its own that isn't sewn).
5. **`formats::Stream`** is the machine's view: absolute positions in
   0.1 mm with jumps, trims, color changes and ties, long moves split to
   what each format can carry. Each format module is a writer and a
   reader of that stream and nothing else. A needle point is the whole
   place nearest it, but where that would make a stitch shorter than
   it was planned: one a tenth of a millimetre long or more that
   would come out under both 0.4 mm and its planned length, its ends
   rounded toward each other, ends at the nearest whole place that
   leaves it long enough (`in_units`). So rounding puts no stitch in a
   file shorter than the shortest the plan was made with.
   `formats::write` and `write_stream` refuse a design a format's file
   can't hold (`WriteError`), where the file would say less than the
   design has: more threads than it lists, a stop counting as one more
   (`Format::most_threads`: 256 for PES and PEC, which count them less
   one in a byte, 255 for VP3; the others hold as many as there are),
   or, for a PES, more sections (a stretch of stitches, or a move
   between two) than its first part counts in two bytes, which a PEC
   holds. A stretch of more stitches than a PES section counts
   (65,535) goes on in the next section, from the point the one before
   ended at.

## Kinds of stitch

| Kind       | Sews                                                                                   |
|------------|----------------------------------------------------------------------------------------|
| `Run`      | Along the path: even stitches, corners kept, passes and bean repeats; lines that touch can be joined into one length of thread |
| `Satin`    | A column across a centerline of a given width, between two drawn rails (with rungs across them where the stitches' lean is to be said), or along each stroke of a filled shape (below); plain, zigzag or S-stitch (each stitch across in three); stitches square across or leaning, spaced along the outside of a bend or evenly along its middle; center, edge and zigzag underlay chosen by width, as far inside the edges as asked; pull compensation; short stitches inside bends; long stitches split; at a sharp corner turned round it, mitred, cut square or overlapped; in up to four threads, a strip of the column each (below) |
| `Fill`     | Rows across an area at an angle, or following a guide line laid across it (an arc, a peak, a wave, a line bent by hand: each row is the line again, moved over sideways), in sections that follow one another, staggered so needle holes don't line up; edge walk and cross-row underlay, as far inside the outline as asked; pull compensation; can fade to bare cloth across the shape; its needle points in a figure (bricks, chevrons, waves, diamonds, scattered); or its rows turning with the shape, as a satin's do (below) |
| `Contour`  | Rings of running stitch following the outline inward, or the one spiral they make       |
| `Ripple`   | The same rings or spiral, open: lines a couple of millimetres apart                     |
| `Meander`  | One wandering line that never crosses itself, as quilting is sewn                       |
| `Motif`    | A small figure (wave, chevron, scallop, loop, steps, or one that was drawn) repeated in rows: as a grid, as bricks, or packed as hexagons, along rows or down columns, only whole copies inside the area |
| `Tartan`   | Stripes of several threads woven across each other, or laid one way only as bands at its angle, each band's rows those of one fill of the whole shape (`one_way`); a stripe the edge leaves too thin for three rows is sewn as the one beside it; ready-made setts (`Sett`: gingham, buffalo check, windowpane, tattersall, pinstripe, awning stripe, nobody's own) set its stripes and their direction in the shape's thread |
| `Blanket`  | A line with a prong at every step                                                       |
| `Sashiko`  | One of ten traditional patterns (asanoha, uroko, kikko, igeta, sayagata, seigaiha, amime, shippo, yabane, tatewaku) drawn over an area in running stitch, as one thread per part of it |
| `Cross`    | A grid of crosses over an area                                                          |
| `Applique` | Placement line, stop, tack-down, stop, satin cover (over a line of underlay, unless asked not) |
| `Photo`    | A picture in one thread: Flash rows or a Reef line (below)                              |
| `Border`   | A dark line round an object (below): a hole in every corner, shorter stitches round a curve, the same holes on every pass |
| `Couching` | A yarn held down for a couching foot: along each line small triangles of three stitches that point the way it's sewn, a stitch from each tip to the next; or, of a closed outline with `fill`, the same along lines of yarn laid over what it encloses (below) |
| `Manual`   | The needle goes down at each point of the path                                          |

## A border round an object

`Design::add_border` puts a line round an object, the way a drawing is
outlined: round a fill and round the holes in it, round a satin column's
two edges, round each letter, round a photo's frame. `Object::covered`
is the area the object's stitches cover and `Object::border` the object
that outlines it: a `Border` stitch along that area's rings, in the
object's own thread darkened (`Color::dark_tone`), right above it. A line
of running stitch has no area and gets none; asking twice gives the
border that's already there.

`stitch::border` sews it: stitches as long as asked on a straight piece
and shorter round a curve, so the thread never cuts more than 0.04 mm
inside it, with a hole exactly in every corner. Each pass goes down the
same holes, so two passes read as one thicker line. A closed outline
starts away from its corners and stops one hole short, so no knot sits
on a corner.

## Sashiko

`stitch::sashiko` lays the pattern out from the middle of the object's
whole area, so it keeps its place when part of the object is left out
of the sewing, keeps the pieces that fall inside what is sewn, and ties
them into a net. The net is walked as one thread per connected part, going
straight on at a crossing where it can and back over a piece only where
the net leaves no other way, with stitches spaced so that a crossing
falls in the middle of a stitch, as it does sewn by hand.

After an object the thread is cut where the next is too far to sew to,
or where the object asks (`trim_after`). An object can ask instead that
it isn't (`Object::carry_after`): `Carry::Jump` carries the thread to
the next object loose, to snip by hand, and `Carry::Run` sews there in
running stitches. Neither holds across a change of thread.

## Drawn by hand

`model::pen` makes an object of what a pen (or a mouse) drew. The pen's
path comes as places unevenly apart with the hand's tremor in them:
`pen::smoothed` spaces them half a millimetre apart and evens them out,
leaving the ends where the pen went down and came up. `Object::drawn`
makes of that the line a running stitch is sewn along, the outline of
an area for a stitch that covers one, or the corners manual stitches go
down at.

`Object::pressed` is a satin that's as wide as the pen pressed hard:
full width at the hardest, three tenths of it at the lightest. It's
kept as a satin between rails, the two sides drawn from the pressure at
each place, with a rung across them every two millimetres so that each
stitch lies across the column as the pen was held.

`pen::blob` is a brush: what a pen of some width paints along its path,
as the outline of an area (a tap is a dot), and `pen::joined` is two
such outlines as one. `Object::brushed` makes an object of it.

`model::Paintbrush` is a brush with a style (`BrushStyle`) and a size:
`stroke` makes of the pen's line what that style sews. The solid ones
are satins: as wide as the brush (Round), swelling and thinning along
the stroke (Tapered), as wide as a nib held at an angle draws that way
(Calligraphy), or with stitches that end unevenly (Feathered); all but
the first are satins between rails (`pen::railed`, the two sides set
apart). The rest are one line of running stitch: a dry brush's hairs
sewn there and back (Bristles), a line from side to side (Scribble),
blades of grass, and figures (stars, hearts, leaves) joined along the
stroke, over each on the way out and under each on the way back. What
looks like chance in them is a hash of how far along the stroke it is,
so a stroke is the same each time and what's drawn so far doesn't
change as the pen goes on.

## Editing a path

`geom::Fit` turns a row of points into as few curves as stay within a
tolerance of them (P. Schneider's curve fitting): `Fit::line` for a
line, `Fit::outline` for an area's rings, corners kept where the line
turns sharply. `Path::fitted` does the same to a path there already, so
a line drawn by hand has a handful of points to move.

A `Subpath` is edited by places on it (`Place`: which segment, how far
along): `nearest` finds the place nearest a point, `inserted` puts a
point there without changing the shape, `split_at` cuts the line in two,
and `bent` pulls the curve at that place to a point, its ends where
they were. `Subpath::through` draws a smooth line through a row of
anchors, turning sharply at those marked as corners, as a curvature
tool does, and `dragged` draws it again with one of them moved.

## The line a fill's rows follow

A fill's `guide` is such a line. `RowShape::laid` lays an arc, a peak or
a wave across the fill at its angle, to either side, and
`FillStitch::lay` makes one the guide (the other way over, where it's
the guide already). `FillStitch::rows` says which of them a guide is,
for an app to show; `turn_to` turns the rows and their guide together,
by the shorter way round; `drag_guide` moves one of the guide's points,
and the rows bend through it.

## The eraser

`Design::erase` rubs an `Eraser` (a disc, or a square that stays
upright) along a line over the design, or over the objects named. An
object that covers an area loses what's under it (`Area::difference`)
and is left as an outline of straight pieces, with a hole where the
eraser made one. An object sewn along a line is cut where the eraser
passed over the line (`Subpath::without`), and each piece keeps the
curves it had. An object left in more pieces than it was in becomes as
many objects, in its place in the sewing order, its layer and its
group. A shape sewn in satin columns found in it keeps each join set by
hand with the piece its middle is in, an end taken in to the piece's
edge where the eraser bit it off (`column_cut::joins_within`).
Lettering and photos are left as they are, and so is what's hidden or
locked.

A satin column between two sides (`Object::is_column`: `SatinColumn::Rails`,
two sides, not lettering; until 0.3.16 left as it was) is rubbed across
it, both sides at once, by `model::column_cut`. The column's stitches are
laid as `stitch::satin::Rails` lays them (`Rails::facing_at`: the places
of its two sides that face each other a distance along it, by its rungs
and then in proportion), and the eraser, looked at every `Eraser::step`
along each stitch, finds the stretches of it where it touched one. A
stretch is taken out only where it goes right across: what's left of the
column's area under the eraser (`Area::difference`) has the stitches
either side of the stretch in no one piece. A graze, a bite or a rub
along the middle leaves the column as it was. What's left either side is
a column of its own, each side cut at the stitch across it there
(`Subpath::stretch`); a rung goes with the piece it crosses, and one
within `column_cut::AT_THE_CUT` of an end goes. A ring is opened. The
scissors cut a column the same way, across it at one place
(`Object::cut_across`): `Design::snip_at` gives a column's `Snip` its
`across` (`column_cut::Across`, the place on each side and its two ends),
anywhere between its sides being on it.

## Measuring

`model::measure`: a `Measure` is from one place on the cloth to another,
and says how far that is (`distance`), which way (`angle`: degrees from
level the way a clock's hands go, −180 to 180, as an object's turn is
kept), and how far across and up and down (`width`, `height`).
`Design::measure_at(at, reach)` is the place an end of one is taken to,
where there's one within `reach`: a point of an outline, the hoop's
middle or a corner of it, before anywhere along an outline or a side of
the hoop; of what's shown, hidden objects left out. Nothing of the design
is changed by either.

## Shapes made from shapes

`model::shape` works on objects that cover cloth (`Object::shape`: a
fill of any kind, a satin column, an appliqué; not lettering, not a
photo). What comes out keeps its object's thread and settings, takes its
place in the sewing order, its layer and its group, and has its outline
drawn again in curves (`Object::reshaped`).

- `Design::pathfinder` makes several shapes into others, ten ways
  (`Pathfinder`): unite, minus front, minus back, intersect, exclude,
  divide, trim, merge, crop, outline. The one in front is the one sewn
  last. `Design::shapes_of` says which of some objects it would work
  on.
- `Design::regions` gives the parts shapes cut the cloth into where they
  overlap, and `Design::build` is the shape builder: the parts a line
  goes over become one shape, or are taken away.
- `Design::cut` is the knife. A shape is cut where the line goes right
  across it (a cut part of the way in closes again); a line is cut
  wherever the knife crosses it, with its curves kept.
- `Design::release` takes apart an object drawn as several separate
  things, a ring keeping its hole; `Design::break_lines` takes it apart
  line by line, so the line round a hole is a shape of its own; and
  `Design::comes_apart` says how many objects either would make of it.
- `Design::combine` makes several objects one, drawn with the lines of
  them all and sewn as the one in front, nothing joined or cut
  (`Design::combinable` says which of some objects it would take).
  Shapes that go by different fill rules are made one under even-odd,
  those that went by the other drawn again round what they covered.
- `Design::cut_by_front` cuts the shapes behind the one in front in
  pieces, what's under it and what isn't, and takes the one in front
  away. `Design::cut_outlines` cuts with its outline instead: a shape
  crossed is its outline in pieces, lines of running stitch, and a line
  crossed is in pieces sewn as it was (`Design::cut_with` says what
  would cut and what it would try).
- `Design::offset_path` makes a copy so much bigger or smaller all
  round; `Design::outline_stroke` makes a line the shape it covers;
  `Design::add_outline` sews a shape's outline as a satin, a running
  stitch or a border.
- `Design::narrow_to_satin` draws a shape in where it's wider than satin
  sews, about the middle of its strokes; `Design::break_into_columns`
  makes each stroke found in a shape a satin between two sides of its
  own, the shape cut first at the joins set by hand
  (`columns::columns_joined`), as it's sewn; `Design::break_apart` makes an appliqué's three steps three
  objects.

## Outlines put right

`Subpath::cornered` takes corners off a line (`Corner`: rounded, bitten
out, cut straight), each as far as the lines either side have length
for; `Subpath::corner_reach` says the largest radius any of its corners
can be taken off by, past which a larger one changes nothing.
`Path::cornered_at` and `Path::corner_reach_at` do the same for the
corners at some points alone (`Path::corner_points` says where a path's
corners are, along each of its lines): two of them at the ends of one
line share it half each, and one beside a corner that isn't taken off
has that line to its end. `Path::rounded_to` rounds every corner by
hand, those rounded already too (known again by `Path::corners_at`),
and `Path::rounded_one` one corner alone, the others as round as they
were. `Path::distorted` pulls a path out of shape (`Distort`: free
distort, pucker and bloat, roughen, tweak, twist, zigzag); what goes by
chance takes a seed, and goes the same way from the same one.
`Subpath::smoothed` draws a stretch of a line again in fewer curves and
`Subpath::joined` makes two lines one by their nearest ends.

`model::reshape` does these to objects: `Design::round_corners` (and
`corner_reach`, how far it's worth asking of it for some objects: what
a slider for it goes to), `round_corners_at` and `corner_reach_at` (of
the corners at some points alone), `round_by_hand` and
`round_one_by_hand` (a corner's ball dragged, all or one), `distort` (each in its own box, or all as one drawing), `smooth` (where
a tool was drawn along), `join`, and `clean_up`, which clears a design
of points on their own, of specks too small to sew and of points its
outlines don't need. Lettering and photos keep their outlines.

## Things put in place

`model::place`: `Design::align` lines objects up with each other, the
hoop or one of them, `distribute` spreads them evenly, `center_in_hoop`
and `fit_in_hoop` put a selection or the whole design in the middle of
the hoop and size it to it (`fit_in_hoop_with`: what's picked alone,
the pictures it was drawn over with it), and `repeat` makes copies each
a step from the last. A group moves as one, by the box round what it sews (a
satin's width counts), and nothing locked moves.

## The shortest stitch, and how a fill's rows turn by it

`Settings::min_stitch` is the shortest stitch a design keeps: 0.3 mm
unless it's set otherwise (a machine's own, by `Design::set_machine`; 0
for a machine file opened to edit, whose stitches stay as they came). A
design's file says its own, so one saved when the usual was 0.2 mm
sews as it did. Within a piece of thread a needle point closer than
that to the one before it is dropped (`polyline::dedupe`).

A fill's rows are usually closer together than that (0.25 mm on woven
cloth), so the step from one row's end to the next row's start would be
dropped, and the next row's first stitch would lean from the row above.
`FillParams::shortest` is the planner's `min_stitch` handed to the
fill: where that step would be shorter, the next row starts a hair
inside its end, as far from where the last row stopped as the shortest
stitch (0.17 mm in, for rows 0.25 mm apart and 0.3 mm). Every row stays
level, with its own needle points, and the pull compensation still
carries it past the outline. A row with no room for it, and rows further
apart than the shortest stitch, start at their ends as before.

## A fill's figure, and rows that turn

`FillStitch::pattern` is the figure a fill's needle points make
(`FillPattern`). Every row's points are a stitch apart on a grid, and
the grid shifts from row to row: a step at a time for a plain fill,
half a stitch every other row for bricks, out and back for chevrons
and waves, two points to a stitch that part and meet for diamonds, and
by a number that only looks random for a scatter. The figure comes
round again every `stagger` rows; left to the engine, that's about as
far down the rows as two stitches are long.

`FillStitch::turning` sews a wide stroke that bends as a satin is sewn,
across it and turning with it, in stitches of the fill's length: the
shape's columns are found as for a satin (below) and each is sewn with
its stitches split, the fill's underlay becoming the column's (an edge
walk, and a zigzag for the rows). A shape with no column in it is
filled in straight rows, and a note says so.

`Design::follow_shape` does the other thing: it lays a fill's rows
*along* its shape. The longest column found gives the line the rows
follow, from one of its ends to the other (or only their angle, where
it's straight). A stroke that turns too far for rows side by side to
follow, as half a ring does, is refused.

## A fill's ragged ends, and a fill sewn over it

`FillStitch::feather` ends a fill's rows unevenly (`stitch::fill`'s
`Feather`): each turn of the thread is one tip, as far short of the
outline, or past it, as chance has it for the row, up to the depth
(`tips`, by `reach`). `fill::solid` is the part every row covers for
certain, the area less the deepest feather row by row: the planner
keeps the fill's underlay and the thread carried across it to that, and
a section of rows starts and ends on its edge.

With overlaps removed, the planner hands a fill what's left of its area
once the fills sewn over it are taken away (`plan::uncovered`), less
the little kept under their edge. The ends of rows at such a cut are no
ends of the fill: they're under what covers it. So, since 0.4.0, a
fill feathered short of its outline is handed its whole outline too
(`FillParams::own`, from `plan::sew` where the area was cut), and a
row's end is feathered only where it's on that outline, within 0.05 mm
of it (0.25 mm where the rows follow a line: bent, an edge is in
straight pieces half a millimetre long, not the same pieces in the
whole and in what's left of it). An end at a cut is sewn to the cut,
as a fill with no feather has it, and the solid part goes there with
it, so the underlay does. Before, every end of what was left was
feathered, and cloth showed between the ragged ends and the fill on
top (up to the depth less what's kept under the edge). At the fill's
own outline every row ends where it did, to the last place; a fill
nothing was cut out of, one with no feather and one feathered past its
outline are sewn as they were (the last still takes its tips on under
what covers it).

Not done: a fill under a fill that's feathered short of its own outline
is still cut back to that outline, so cloth shows between the ragged
ends on top; and with rows along a line, the solid part's edge isn't
bent where a section of rows starts (the ring's last edge is left
straight), which leaves a wedge out of it there.

## Satin at a corner, and in several threads

`SatinStitch::corners` says what a column does at a sharp corner
(`SatinCorners`). Left to turn round it, the stitches fan about the
inside of the corner, where they pile up. Otherwise the column is sewn
as one column for each stretch between corners: `Cut`, the first runs
on to be square with the outside of the corner and the next starts
against its side; `Overlap`, both are square with the outside, and the
corner is sewn twice; `Mitred`, each comes to a point along the line
from the inside of the corner to the outside, its stitches square to
it and shorter and shorter. `Rails::legs` makes them of a centerline
and `Rails::cornered` of a column drawn by its sides, or found in a
shape, where both sides turn sharply facing each other.

`Divided` (since 0.4.0, `stitch::satin::divide`) is how letters are
sewn: straight pieces that butt and lap, nothing mitred and nothing
fanned. At a corner one piece runs straight on to the outline, its
inside edge continued past the corner, and the other ends on that
edge, 0.4 mm under it (`CAP_OVER`, a row of its own stitches; less
under a column narrower than a millimetre). Where the edge lies at a
slant across the piece that ends, that piece comes to a point along
it: its stitches keep the direction they had, shorter and shorter
(`Leg::point`, to where they'd be under `TIP`, 0.5 mm), and their
spacing is measured square across them there (`Rails::straight`), so a
point is no denser than the rest. That's against a cut, where another
piece lies. Where a piece comes instead to the letter's own outline
cut a little aslant to its stitches (within 35°, `END_COS`: the flat
top an M's diagonal comes up to, an A's apex, a V's foot), stitches
kept as they were would step along that edge a millimetre apart, each
ending short of the last. So the stretch is the piece's end
(`Leg::shaped`: of the outline, not across a mouth, and no longer than
1.7 times the piece is wide): the last stitch lies on it, and the
stitches before turn to it little by little over 1.5 times its length
back along the piece (`TURN`). The planner takes two such pieces to
meet where either corner of an end touches the other
(`plan::branch::find`), an end along the outline lying beside the
piece it meets and not on it. The wider of the two runs through
(by 1.27 times, `UNLIKE`); of two as wide the longer, from the corner
to the next or to the column's end (by a fiftieth, `LONGER`); and of
two as long, an A's two legs, the one the other lies clockwise of,
seen from the corner: nothing that changes when the column is turned
on the cloth, so the same piece runs through however a letter is
turned (what the column finder itself reads otherwise in a shape
that's turned, one serif of Graduate's K found the other way across,
is as it was, for a satin that isn't divided too). For the same reason
a piece's
end is shaped with the points of its edge that are as far on as one
another to within the grain (`LEVEL`, four 2048ths of a millimetre)
taken as level, a flat top being flat to the last digit only where it
lies along the cloth's own lines. A corner is where the
inside turns 50° or more at a point, or within a bend short against
the column's width, with the outside turning too or a stroke butting
there; a curve is left to turn. A line's column (`Rails::legs`) is
divided leg by leg the same way: the leg before a corner runs on
square with the outside and the next begins 0.4 mm under its side.

In a shape (`plan::sew::auto_rails`), `Divided` reads the strokes with
`columns::columns_to_divide`: where three meet, the two that run
straightest into each other are always one column and the third butts
against it, so that what's left is a corner to divide and never three
ends at a point; of two pairs as straight as each other (their cosines
within 0.06, `TIED`: an M's two diagonals into the foot of its middle
point, a K's two arms into what joins them to its stem), the one whose
other stroke lies clockwise of the stroke they share, and not
whichever the outline's triangles came to first, which changes with
how the shape is turned. One of the three may be only a link between that
meeting and the next, no longer than 1.5 times as it's wide (`LINK`,
`Shape::link`: the bar an R's bowl comes back to its stem by): where
no two of them are a straight stroke by the usual measure, the link is
never the one that butts, it goes on as one with whichever of the
other two it runs straighter into, and the third butts against them.
So an R is its stem whole, its bowl from the top of the stem round to
the stem's middle, turning as a curve does, and its leg ended on the
bowl; read the other way the bowl and the leg were one stroke with a
corner at the waist and the bar a piece of its own between them. And
a stroke's blunt end is looked for (`columns::blunt`) without the one
step by which each of its sides runs on into the strokes it butts at
its other end, which is no outline: a bar not twice as long as it's
wide, the E's of a rounded face, has its whole side within reach of
its end, and the turn from that step into the side, a hair over the
least a corner turns, made the side the bar's end (longer than the
real one, it was taken for it), the bar a column with one side a
point, sewn as a fan from where it meets its stem, 15 holes in a place
at 25 mm; a satin that isn't divided is read as it was there. A
column found that way has one more kind of corner:
where a stroke butts against it its side goes across that stroke's
mouth (a step longer than `MOUTH_LEAST`), and where the column ends
there turned from the mouth (an N's upright into the top of its
diagonal), it's cut straight on along its own side, and what's past
the cut (a `Tail`) is given to the stroke that butts, which runs on
into it as a point with its own stitches (`divide::divided` hands the
tails round; `Leg::unbutted` squares that stroke's end first). Where a
side leaves its line across a mouth and comes back to it (a K's stem
past its arms), the column is made straight and the triangle is the
butting stroke's. So an M is four pieces: two uprights whole, and two
diagonals that end in points on them and on each other. Everything
that decides this is worked out on the columns' points put on a grain
of a 2048th of a millimetre, with the thresholds as written cosines,
so a letter a hair larger or smaller, or on another system, is divided
the same. A design saved before 0.4.0 has no `Divided` in it and sews
as it did: lettering is given it where it's newly sewn in satin
(`Object::resewn`), and any satin can be set to it.

Round a bend the two sides of a column aren't as long, and its
stitches can be `spacing` apart on one line across it only.
`SatinStitch::spacing_at` (since 0.4.0, fractional spacing) says on
which, as a share of the way from the outside of each bend to the
inside: 0, where it isn't said, the outside, so the stitches are never
further apart than asked and are closer on the inside, where round a
tight bend they pile up; further in, they're as far apart as asked
there, a little further on the outside and less piled on the inside
(0.33 suits letters). `Column::spaced` measures each stretch between
two facing places so: the longer side's length, less that share of
what the shorter lacks. It's kept within 0 and
`defaults::SPACING_AT_MOST` (0.75: further in, the outside of a tight
bend is left too open to cover the cloth), written to the file only
where it's set, and `SatinStitch::measured_at` says what a satin goes
by: `even`, the older word for the middle, is 0.5 to the point where
`spacing_at` isn't said, so a design saved before sews as it did. On a
straight run, and in a piece of a divided corner whose stitches all lie
one way, it changes nothing. Short stitches (`short_stitches`) are
apart from it: where one side passes at under 0.6 of the other's pace,
every other stitch stops short of the inside by up to 0.35 of the
width, whatever the spacing is measured on.

`SatinStitch::colors` adds up to three threads to the object's own.
The column is then sewn in strips side by side along it
(`Rails::strip`), one in each thread, each with its own underlay: a
block of the plan for every thread.

Across a wide column the underlay's stitches are as long as the top's.
They're sewn in even parts as the top's are: none longer than the
length the top is split at (`SatinParams::split`), or, under a top
that isn't split, than the longest stitch a machine sews as one
(12.1 mm); `underlay_longest` says another length, as a fill whose
rows turn does for its own underlay. The stitch from the last of the
underlay over to where the top begins is sewn the same way. A top
stitch that's split is in parts enough for none to be longer than the
split length wherever the parts are placed (`SPLIT_OVER`), and
`split_from` says from what length on stitches are split, where that's
shorter.

## Stitches set by hand

An object can keep stitches of its own (`Object::stitches`): lengths
of thread (`StitchRun`) with every needle point and what each stretch
is for. `plan::stitches_of` gives an object's stitches as the engine
makes them, to start from; `Stitches` moves a point, puts one in,
takes one out, cuts the thread or joins two lengths;
`Design::set_stitches` gives them back. From then on the object is
sewn as they say, not even a stitch shorter than the machine's
shortest merged away.

They're the object's only for as long as it's the object they were
made of. `Object::stitch_key` is a short hash of what its stitches
come from (its outline, how it's sewn, where it starts and ends), and
the stitches keep the key they were set with. Reshaped or set another
way since, the object is sewn as the engine makes it again, the plan
says so, and `Design::drop_stale_stitches` forgets them. Moved, turned
or scaled, they go with it. Lettering, and what's sewn in more than
one thread or with a stop part way, can't be set by hand
(`NoStitchEdit`). In a design's file they're a line of needle points
to the hundredth of a millimetre.

## Satin columns found in a shape

`SatinColumn::Auto` sews a filled shape (a letter, most of all) as satin
along each of its strokes. `stitch::columns` finds them: the outline is
cut into short steps and its points joined into triangles inside the
shape (`geom::delaunay`). A triangle with two sides across the shape is
part of a stroke, one with a single side across is a stroke's end, and
one with all three is where strokes meet (the chordal axis). Stubs, as a
square corner makes, are taken back into their stroke; where strokes
meet, the two that run straightest go on as one and the third butts a
little way into them. A shape with no strokes, or one too wide for
satin, is sewn as a fill, and the plan says so in a note.

A stroke cut off straight ends square, its last stitch along the cut.
However it comes into its end it's seldom followed squarely into it (a
stroke that bends on its way there is followed into one corner of the
cut), so the two corners are looked for on the outline round the end
and a little way back along both sides: two it turns inward at, with a
straight edge between them about as long as the stroke is wide. Each
side is then ended at its own corner, and the stitches turn evenly
into the cut.

## A satin's columns that branch

Thread carried from one of a satin's columns to the next is kept out of
sight on columns sewn already (`plan::Lid`, what a column's top covers;
no more than 1 mm may show), and where it can't be, it's cut. Columns
that meet one another (since 0.3.16) are sewn as one walk instead,
by `plan::branch`, so an H, an E or a K takes no cut. `branch::find`
takes the open columns in plain satin with straight stitches (a
`Piece`'s `column`: its `Rails` and `SatinParams`) whose middle at an
end lies within 0.25 mm of another; where it meets the other is a
place, and each column is cut at its places (those nearer each other
than 2 mm made one, and one near an end that end; two columns each
with an end on the other meet at the end of one) into stretches. The
places and stretches are a graph, kept only where it branches (more
than two stretches meet at a place: columns that only meet end to end,
an L's, a V's or a line's legs at its mitred corners, are sewn one
after another as before; except for a satin divided at its corners,
`find`'s `chains`, where two or more columns in a chain are walked
too, so a V's two pieces and an M's four are one length of thread;
`Branches::pointed` then leaves for last, at each place, the stretch
whose end lies furthest from it, and ends a pass whose last stitch is
split on the side the next begins, sewn back across part by part
(`end_on_side`), a column that wide being too wide for the thread to
cross in sight to a point at its side; and since which place such a
walk begins and ends at says whether the needle gets from each pass to
the next out of sight, the planner counts the cuts the walk would take
and, where there are any, tries it from each place to each and sews
the one that takes fewest, the walk as it would have been where none
takes fewer), and `Branches::sewn` walks it from
the place nearest where the needle comes in, a tree of it found
breadth first: down each stretch with its underlay alone
(`satin::underlay_alone`, with a walk down its middle first where its
own passes would leave the needle at the end it began), on to all
that lies beyond, and back in satin (`satin::top_alone`); a stretch
to a place reached another way out and back, one back to where it
began whole where that takes no walk, and those on the way to where
it's to leave (the place nearest where the next piece begins, or the
object's end) once each, whole, last at each place. Of what's beyond
a place, the stretch going on along the column it was come to by is
sewn last, so the two tops meet. A stretch's top is squared across
only at its column's own ends. Each pass ends on the side nearer the
next (`satin::end_toward`) and is brought back along its last stitch
towards it. The planner takes a lot's columns from the group when the
first of them comes up, sews the passes one after another, each with
what it'll cover for the way to the next, and names the parts in the
order their tops are first sewn. Not walked: a group whose parts are
put in an order (`Object::order`).

From one pass of the walk to the next the planner looks for a way as
it does between any two pieces: a gap of 1 mm (`HOP`) or less is sewn
across, a longer one over the cloth the object is known to cover
(`Sewn::ground`, `plan::travel`), out of sight under what's still to
be sewn (`shows_on`). A satin along a line (`SatinColumn::Centerline`)
has no cloth known, so there every longer gap was a cut: at the far
end of a stretch, where its underlay ends on its middle line and its
top begins at its edge, half its width away. A T of two lines 4 mm
wide was cut twice, an E four times. Since 0.4.1 the needle goes
straight on there (`plan::under_coming`, asked last in
`Builder::object`, after the way over the cloth and a pass's own lead)
where all of the straight way lies under satin still to come: it's
looked at every eighth of a millimetre from its very beginning to its
end, 0.15 mm (`WAY_SIDE`) to either side, and each of those places is
to be within 0.2 mm (`HALF_THREAD`, half a thread's width) of a stitch
of a top the walk has still to sew (`Sewing::follows` says a pass
follows another of a walk; the tops are the `Lid`s of that pass and of
those after it). The way is sewn in stitches of 3 mm or less
(`LED_LENGTH`) in the travel layer; one of a single stitch from a
top's last needle point to the next top's first has no needle point of
its own, and is in the plan as a stitch of the top. A way that would
lie along the edge of the satin to come, half under it, or begin
beside it on stitches sewn already, isn't taken, and the thread is cut
there as before: 0.3 mm (`UNDER`, what `shows_on` allows) was tried
first and left such thread in sight, which the measures by layers
don't count. A column that isn't one of a walk asks the same of its
own top alone (`plan::under_own`), no further than that top's longest
stitch and not under an open one (`under::open`): a column begun a
little way from where the one before it ended. The walk's count of the
cuts it would take (above) isn't taught these ways, and counts as it
did. `tests/columns_meet.rs` plans lines that meet in fifteen ways at
eight widths, with each underlay and in each style, and lettering in
fonts of shapes and of single lines, and measures every stitch: cuts
that needn't be (none left in a walk), the carried thread in sight and
not covered (no more than before in any plan), where the thread was
cut and what joins it now (all of it under top stitches sewn after),
and what had no such cut, pinned as it was. Of 2253 plans 469 moved,
each by fewer cuts and the ways that join them, 2385 cuts to 941; the
top stitches are the same needle points, and a line of twenty letters
takes as long to plan as it did (3.5 ms in a font of single lines 3 mm
wide, built for release).

## Where an object is told to start and to end

An object's `start` and `end` are places on its outline. The planner
begins the first piece of an object at the end of it nearest `start`
and keeps for last the piece that can end nearest `end`
(`ending_nearest`), turned that way: for most kinds that's as near as
their stitches let them get. Since 0.4.1 the kinds below get to the
place itself, along their own stitches or under stitches of their own
still to come, and by no stitch across what's sewn; an object with
neither is sewn stitch for stitch as before (`tests/start_end.rs`
holds a plan of every kind to that).

- **Lines of their own** (`plan::reach`: a running stitch, a blanket
  stitch, a meander, a border, motifs, a sashiko, cross stitch; a
  border round a shape and motifs along a closed line are `Ends::Ring`
  where the object has a point, `sew::border_ring` going on to the hole
  a border began at where it stops short of it, and are as they were
  where it has none). A piece's needle points are places
  and its stitches the ways between them (`Net`, a place by the bits of
  its point), and the way to a point is the shortest over those, one
  way taken for another only where it's shorter by a millionth of a
  millimetre, so it's the same on every computer. A closed line
  (`Ends::Ring`) is begun at the place nearest the point (`begun_at`: a
  needle point made there unless one is within 0.4 mm), and with both
  points goes on from where it ends to the other (`back_to`); an open
  one is sewn whole from the end that takes less going over, with the
  way from the start before it (`out_from`) and the way to the end
  after it; a way of 1 mm or less (`HOP`) is left out. `Reach::Corner`,
  cross stitch's, begins and ends at a needle point there is, of those
  no further from the point than the nearest and a cross's width more
  the one that takes least to get to (legs lead from a corner to every
  other corner only: the one beside the nearest is always one of
  them). `reach::nearest` says which piece a point is
  on, to be the first or the last.
- **Satin** (`plan::branch`). `find` takes the two places (`told`): a
  column one of them is part way along (`Branches::partway`: on it, and
  more than 2 mm from every place along it) makes a lot of that column,
  alone or with those it meets end to end, which `sewn` walks as it
  walks columns that branch, cut at the place (`place_at`). From one
  pass to the next along the same column of such an object
  (`Sewing::led`) the planner sews straight on, in stitches of 3 mm at
  most, where there's no cloth known to carry the thread over (a satin
  along a line has no `Sewn::ground`). A closed line that's one column
  is made from the line begun at the place nearest the point
  (`sew::satin_rails`, `polyline::begun_near`).
- **Satin made whole, and a fill whose rows turn** (`plan::under`):
  the columns `branch` doesn't walk (a closed one, a strip of one in
  several threads, one that leans, an S stitch, one with a pattern, a
  zigzag, and every column of a fill whose rows turn with its shape,
  which `sew_turning` makes as a satin's and which is told to end;
  its start is the fill's lead-in) keep their needle
  points as written, since sewn from their other end they aren't the
  same stitches. `on_top` says which column a point is on (a needle
  point of its top within 1.5 mm, and for the end a stitch's length
  more for each further thread), `top_ending` sews it to end there:
  its underlay, its top as far as the needle point nearest, the thread
  down the middle of the column to its far end as `Layer::Travel`
  (`down_the_middle`, along `middle_line`: the middles of its rows
  across, a row being the stitches from one needle point where the top
  turns back to the next, one of them every 3 mm of the way; in
  stitches of 3 mm), and the rest of the top the other way; `under_top`
  is the way from a start point down the middle to its first needle
  point, put before it by `lead_in`. A top that goes more than 0.4 mm
  along with each row is `open` and has nothing carried under it:
  `in_two` splits its underlay, where that's one line down the middle,
  at the middle of the stitch after the one to end with, and sews each
  part before the top over it; `open_from` begins one so at a start
  point.
- **Contour and ripple** (`stitch::contour`). Told to end,
  `contour_toward` gives the rings in the order they're sewn, each a
  group of its own with `Ends::Fixed`: every ring has the ring outside
  it (the nearest of the level before), `outward_to` orders the family
  that ends with the outline's ring nearest the point from the middle
  out (each after what's inside it) and every other outline's family
  from the outline in, before it; each ring is begun at its place
  nearest where the ring outside it begins, the outermost nearest the
  point. `spiral_toward` does the same with a spiral's lines, turned;
  `spiral_near` begins a spiral at its place nearest a start point.
  `turns` makes the lines for all three and for `spiral` itself.
  All of that is for rings that are simply one inside the next
  (`contour::Rings::nested`: one ring at every level) and for a
  ripple, and is as it was.
- **A contour whose rings part** (a hole, several, a waist; since
  0.4.1; `stitch::contour::route`, reached by `Rings::routed` from
  `sew::sew_rings` for a contour, with or without points). The rings
  are the nodes of a web (`Web`): two are linked where one lies inside
  the other a spacing away (found from places sampled along each,
  looked up in a grid of squares), and, only where a piece of the area
  still holds rings in more than one lot, where two of one level meet
  with none between them and the middle of the step is inside the
  area. A link keeps the places a step apart (its gates). The rings
  joined by links are a part, sewn as one length of thread (`tour`);
  `routed` gives one line a part, and `sew_rings` makes them the pieces
  of one group whose joins are cut (`Joins::Close`), so the planner
  takes the nearest part next, keeps the End Point's for last and
  orders them as said by hand. `tree` hangs a part's rings from the
  ring it begins with (inner rings first), `course` picks the ring to
  end with and the place each ring on the way is come to at, by a pass
  over the gates that counts what's sewn twice (going along a sewn ring
  to a gate, and the steps into and out of what's left aside; the step
  lined up with the cheapest place a ring is come to at, and a spiral's
  turn sliding over from there, take no going along), and
  `tour` sews it: a ring on the way whole and then the step, a ring
  left aside from the ring beside it, which is broken off at the gate
  and gone on with after the step back. A spiral slides from a ring to
  the one inside it (`slides`, with `contour::slide`) where that's the
  only ring on that side and lies beside it all round. Told to end, the
  tour is made from the end point and turned round. Planning one takes
  two to three times what the rings alone took (a square 100 mm across
  with five holes at 0.45 mm: 3 ms before, 9 after, built for release).
- **Appliqué** (`stitch::applique::applique_from`): every ring of the
  area begun at its place nearest the point before its three steps are
  made, the first two from the start (or, with none, the end) and the
  cover from the end (or, with none, the start).
- **Couching** as said under Yarn laid over a shape.
- **Fill** (`plan::under`, `stitch::fill::Rows`). What covers its
  shape hides thread sewn before it, so the start is a lead-in: the
  first pass of the object has `start` and the way from it to its
  first needle point put before it as `Layer::Travel` (`under::lead_in`,
  the way found over the object's cloth as thread is carried between
  its pieces; none where it begins within a hop, or where there's no
  such way). The end is on top: a section of a fill told to end
  carries its `Rows` in `Piece::rows` (the layout `fill` makes its
  stitches from, kept: `Laid`, and which section), the planner keeps
  for last the one whose rows come nearest `end` (`under::last_of`;
  the one that ends nearest it as it is, where that's within 1.5 mm,
  `under::ends_near`, and that's left as it is) and sews it by
  `Rows::ending_at`: the row to end with is the nearest
  row's end, where one is within 1 mm more than the rows are, or else
  the place along the nearest row; `Loom::ending` sews the rows on one
  side of it, carries the thread under those on the other side out to
  the furthest (`Loom::carried`: straight for where it's going, kept
  1 mm inside each row's ends) and sews them back, then that row, in
  two parts toward the place where it ends part way along; of its four
  ways (first row or last first, from the left or the right) the one
  that takes least, counting carried thread, how far it begins from
  where the needle is, and a thousandfold what would lie beside the
  ends of rows already sewn where the outline slants. `fill` itself
  sews by the same `Loom`, a row at a time, and is as it was.

## Lettering and SVG

The engine holds no fonts: an app adds font files to a `Fonts` and
passes it in, or has it read a folder's (`add_folder`) and the
computer's or tablet's own (`add_system`; both behind the
`system-fonts` feature, which is on unless it's turned off). `text::object` sets a `Lettering` (words, font, size,
spacing, alignment) as an object whose path is the letters' outline;
the lettering stays on the object, so `text::reset` can set it again
when the words change. A design opened where its font isn't sews as it
was saved and can't be set again: `text::missing` lists the families a
design's lettering names that the fonts handed over haven't, for an app
to say so.

Lettering can be bold and italic (in the family's own face where it has
one, or one of a variable font; otherwise the plain face is made
thicker all round, or slanted), stretched wider or taller, and given
more or less room before single characters (`Kern`). Its lines stand on
a `Baseline`: level, round a circle (over the top or underneath, each
further line on a circle of its own), or along a line that was drawn,
from a place on it, on either side, or spread from one place to
another. Round an arc or along a line each letter keeps its shape and
is stood where its middle comes; the outlines that are one letter are
found by which lie over one another. Turned over through its
`placement`, lettering reads as in a mirror.

An app that sets lettering by the height of its capitals asks
`text::capitals` how tall a font's are, as a share of its size. The
room before one character is asked and given by `Lettering::kern` and
`set_kern`. And `Lettering::take_size` makes what the placement has
made of its size (resized or stretched as any object is) the
lettering's own (its size, or its stretch, with its spacing, its arc
and its line), leaving the placement to move and turn it: so a size
set afterwards is the size that's seen.

For words typed along something that was drawn, `Design::line_at` finds
what a click takes: of what's sewn and not locked (not lettering, nor a
photo), the one whose line is nearest, within the click's reach, and of
two as near the one in front. A shape's line is its edge, so inside it
isn't on it. With it comes what the words stand on,
`text::baseline_at`: the line of the path that's nearest (alone, of a
path with several), from where it's nearest, and round a closed line
on the side that's outside it, whichever way it was drawn.

For lettering that's along a line to be set by hand on the cloth,
`text::stand_along` gives where a part of that line is, from 0 at its
start to 1 at its end (`Stand`: the place, the way the words read
there and the way the letters stand, each 1 long), and
`text::part_along` goes back: the part of the line nearest a point of
the cloth, and how far the point is off the line, to the letters' side
(less than nothing, on the other).

`text::letters` gives each letter's box where it stands (`LetterBox`,
as tall as its line), for picking a letter. A letter of one straight
stroke in a font of single lines has no width or no height of its own:
an upright stroke's box is as wide as its characters' room along the
line (from the caret before them to the caret after), and a line of
nothing but level strokes (a hyphen) is as tall as a caret on it, so
every letter's box has room in it, a lone stroke stands upright in its
picture, and the line the thread crosses between two letters is
between them. Each says which of the
words' characters it is (`chars`, counted as a caret's place is, and
`said` for the characters themselves), and `holds` whether a point of
the cloth is in it, so an app can list a text's letters and tell its
stitches apart by them. `text::carets` gives where
a caret stands before each character and after the last of each line
(`Caret`: from the line's foot to its head, as tall as the font's
letters go and leaning as they lean), and `caret_near` the one nearest a
place on the cloth. They come from where the layout put each glyph, so
a ligature has a stop for each of its characters, a line read from the
right starts at its right, and a space or an empty line has somewhere
to type. `Lettering::link` says what the thread does on its way from one letter
to the next: cut, carried over to be snipped by hand, or sewn across.
When the lettering is set, each link is given a line between its two
letters (between their two lines, where the next starts a new one),
and the planner does as it says wherever the thread's way from one
piece of the lettering to the next crosses that line.
`Lettering::linked` gives what's been said after a letter, or nothing
where it's left to the planner.

A letter the chosen font hasn't got is set in another of the fonts
that has it; one that no font has isn't sewn (the font's empty box
would be), and the words are as they'd be without it.
`text::stand_ins` says which letters those are and what stood in for
each, so an app can say so before the words are sewn.
`text::lacking` says which letters of some words a font is missing,
bold and italic as they'd be set, without setting them in it: each is
looked up in the map of characters of the face the words would be set
in (skrifa's, the one the text layout reads, so it agrees with it), and
only where one isn't there are the words shaped in that face alone, to
let letters put together from two (an A and a tilde) count as the
shaping does. Spaces and line breaks aren't letters. It opens no file
of its own (the faces are read through the fonts' database, as setting
words reads them), and it's quick enough to ask of every font: the
fonts' window does so to leave out the ones missing letters of the
words tried.

`Lettering::set_case` puts the words in capitals, small letters, or a
capital to each word or sentence, keeping the room given before single
characters where a letter becomes two. `Object::create_outlines` makes
lettering a shape like any other, to be cut and joined as shapes are:
it's sewn as it was, and it keeps its words (`Object::outlined`), so
`text::restore` can make it lettering again, set anew where the shape
now is. A piece of it cut off is a shape and no more.

`text::names` is for one design sewn with many names. `read_names`
takes them from a list kept as text: a spreadsheet's CSV (commas,
semicolons or tabs; cells in quotes), from the column headed Name, Text
or Personalization, or from a shop's column of Variations, or a name to
a line. `named` makes a design for each, the name in place of a
lettering's words, at their size or (with `Names::keep_width`) set
smaller where it would come out wider than they were, and says what's
wrong with each: outside the hoop, too small to read, letters the font
lacks, nothing to sew. `file_names` gives each a file name every
machine reads: plain letters, digits and hyphens, no two the same.

A single-line font's letters are lines, not shapes, but a font file can
only hold outlines: each stroke is an outline that goes out along the
line and back along itself. `Subpath::retraced` reads such an outline
back into its line, and lettering whose every outline is one is kept as
those lines and sewn as a running stitch (`RunStitch::joined`).
`stitch::strokes` then joins a letter's strokes where they cross or
touch and walks them as one length of thread, going back over a stroke
only where there's no other way on, so a letter isn't cut between its
stem and its bar. Strokes the font draws apart (the dot of an i) are
still apart. Unless a stitch length is asked for, such lettering is sewn
in stitches a tenth of the letters' size (no shorter than 1 mm, no
longer than the cloth's running stitch), so small curves stay round.

The font files Broidy offers are in `fonts/`, at the repository's root,
each with its license; `fonts/fonts.json` lists them, and marks the
single-line ones. Those are published as SVG fonts, the one kind that
can hold an open stroke; `tools/linefont` writes each as a TrueType
font, stroke by stroke out and back, from the SVG fonts kept in
`fonts/sources/`:

```text
cargo run -p linefont -- fonts
```

`io::svg` brings an SVG drawing in through
`usvg`, which resolves its transforms, styles and units: a filled shape
becomes a fill, a stroke a satin of its width or (when thin) a running
stitch. Pictures inside an SVG are left out, and the import says so.
Its text is set in the fonts it's given (`SvgOptions::fonts`); words in
a font of single lines, every outline of their letters going out and
back along itself, are sewn along their strokes as lettering in such a
font is, a running stitch from stroke to stroke (`RunStitch::joined`),
or a satin along them where the line round them is as wide as one, in
the thread of that line or else of what fills them. `usvg` sets no text
whose letters have no width or no height (a lone upright stroke, a
hyphen, filled and not drawn round), so where text in a font that's
there was left out, the drawing is read again with a line round all
that has none of its own (`HAIRLINE`, in a color of its own), which is
read as no line.

A drawing's names can say how it's sewn (`io::names`): `leaf fill a=45
s=0.35` is a fill at 45° with rows 0.35 mm apart, a layer's settings
hold for what's in it, and `stroke.satin` is for the line round a shape
that's filled too. A drawing named so in Illustrator (whose escapes are
read) or Inkscape comes in sewn as it says: kinds and their main
settings, threads, the sewing order, cuts, stops and carried thread,
start and end places, a fill's guide and a motif's figure.

A drawing made with Ink/Stitch, the embroidery extension for Inkscape
(`io::inkstitch`, as of 0.3.16), is read by Ink/Stitch's rules and not
by how its shapes look. It's told by Ink/Stitch's namespace (or the
`embroider_` attributes of its first versions, or its commands'
symbols); a design saved here is never taken for one. Before `usvg`
reads it, its text is changed where that's needed to tell its parts
apart once read: whatever has no id is given one, the markers on its
guide lines are taken off, the commands' symbols are shown where
they're hidden, and a small square is put at the symbol of each
command that says where sewing starts or ends, to find the place by.
Each shape's settings (attributes in Ink/Stitch's namespace) are
mapped to the nearest stitch here: a running stitch (length, repeats,
bean repeats), a zigzag along a line (a centerline satin with no
underlay), a satin column (its rails told from its rungs by what
crosses what, as Ink/Stitch tells them; two rails with as many points
have a rung at each point), a fill by its method (rows, rings or a
spiral, a guide line, crosses, Broidy's own meander), its angle the
other way round, its underlay and its settings in millimetres. Its
commands (trim, stop, start and end) are set on the objects their
shapes are made into; what's ignored is hidden; a clone is what it's
of, its rows turned with it. Each setting that isn't read, unless it's
as Ink/Stitch has it when it isn't said or isn't of how that shape is
sewn, is said in a note naming the shapes and the setting. What's read
is the file format's own: no code of Ink/Stitch's is in it, and what
it's sewn as is this engine's.

A design's own file is such a drawing (`io::design_to_svg`): each
object's outline on a page that's the hoop, named for how it's sewn.
Beside each name the object is kept whole (a `data-broidy` attribute on
its shape: everything but its outline, which is the shape), and on the
drawing itself the rest of the design: its cloth, settings, layers
and groups. A photo's picture is drawn once and shown over its frame,
so the drawing looks like the design in any program, and the picture
is read back from there. `io::design_from_svg` reads all that as the
design it was, lettering still words and photos still pictures,
outlines to the ten thousandth of a millimetre. What a file of XML
can't hold (a control character in a name, as a machine file's thread
names sometimes have) is left out of what's written, so the file
always opens again. A shape redrawn in
another program is the object's new outline; one renamed there is sewn
as its new name says and is otherwise the object it was; one added
there is a new object. A program that keeps only what it knows leaves
the drawing and its names, and then each object is what its name says:
lettering its outlines, a photo its frame.

A drawing is also brought into a design that's there already, which is
what pasting one is (`io::add_svg`): its objects as `import_svg` gives
them, at the size they were drawn about the hoop's middle, added to be
sewn last, in no layer and no group (those of a design the drawing was
saved from aren't this one's). One that can't be read, or has nothing
to sew, leaves the design as it was. `io::is_svg` tells an SVG by its
first tag without reading the rest, for picking a drawing out among
what a clipboard holds.

## Threads

An object's `thread` is a color. Where it was picked from a maker's
chart, or named, the object also keeps which `Spool` it is (chart,
number, name: `ChartThread::spool` gives a chart thread's). The spool
goes with the thread into the plan's `ColorBlock`, and the worksheet
and a thread list (`formats::inf::threads`) name the thread by it; a
thread with no spool is named for the nearest of a chart, as before.

## Layers, groups and order

Objects are kept in the order they're sewn. A **layer**
(`model::arrange`) is a named stretch of that order: all of a layer is
sewn before the layer above it, and hiding or locking a layer does so to
what's in it. A **group** is objects picked and moved as one; it says
nothing about when they're sewn. `plan::order` offers better orders to put them in
without changing how the piece looks, since an object sewn over another
always stays after it: `fewest_threads` brings objects of one thread
together, `shortest_travel` has each object followed by the nearest,
and `for_cap` sews from the middle out and from the brim up, as a cap
needs, changing thread only where that costs less than going back.

Two of the design's settings do as much each time it's planned, and
leave the list as it is. `plan::order::sewing` is the order a design is
sewn in as it stands, and everything that sews, lists or checks reads it
(`plan::plan`, `StitchPlan::sequence`, `checks::check`), so what's shown,
what's sewn and what's written to a machine file are one order. With
neither setting on, it's the order the objects are listed in.

- **`Settings::group_threads`**: each thread is sewn in as few color
  blocks as the layering leaves room for. An object stays after one
  listed before it where the two are in the same thread (a thread's
  objects keep their order); where they're in different threads and
  one is over the other (their stitches come within 0.5 mm of each
  other, a satin's or a blanket stitch's width counted, or one lies
  inside what the other covers: measured on the shapes, not the boxes
  round them); and where the machine is stopped after either
  (`stop_after`), which keeps what's listed before a stop before it and
  what's listed after it after. Then, each time, the first listed
  object that can go next in the thread on the machine is sewn, or,
  with none, the first listed of any thread. What isn't sewn holds
  nothing back. With fewer than three objects there's nothing to group.
  What's sewn on to the next object with no cut between stays with it
  (`joined`): one set to run or jump on to the next
  (`Object::carry_after`), and lines that meet end to end, as the
  columns a letter is drawn in do, where the next begins in the thread
  this one leaves on the machine and no cut is asked for between them.
  Such an object waits for whatever the next waits for, and the next
  is sewn straight after it, so grouping doesn't part what's sewn as
  one.
  (`fewest_threads` is the same walk by other rules: it reads boxes a
  millimetre apart, leaves an object with a cut, a stop, a start or an
  end of its own where it is, and lets a thread's objects pass each
  other.)
- **`Settings::cap_order`**: the order is `for_cap`'s, whatever order
  the objects are listed in and whether threads are grouped or not, and
  every fill's rows, and its underlay's, are sewn from the brim up: each
  section of rows from its row nearest the bottom of the design to the
  one furthest from it (rows that stand upright, the last made first).
  A fill whose rows turn with its shape, and stitches set by hand, are
  sewn as they are. While it's on the order isn't the person's to
  change (`Settings::order_by_hand`); `Design::reorder` and `set_order`
  still put the list in the order they're given.

Neither keeps a layer's objects together: an object clear of everything
between may be sewn among another layer's.

`StitchPlan::schedule` says when each part of a plan is sewn, for a chart
of the sewing against its time: the stretches of each object's stitches
one after another, in seconds from the first stitch at a speed given,
and between them what the machine waits for (`Waited`): 8 seconds at a
cut of the thread, none where it's carried, 30 at a change of thread or
a stop. These are the allowances `Stats::seconds` makes, so a schedule
ends at the time the plan's figures say. `Schedule::when_sewn` says,
from the stretches alone, when so many needle points have been sewn
(the last of them a stitch's time after the one before in its stretch,
the waits before it gone by; the whole with them all or more): where
the player's needle is on the desktop's Gantt chart (since 0.3.16).

## Smart objects: the eye and the flower

A **smart object** (`model::smart`) is a group of ordinary objects
made from what it's set as, and made again whenever that changes. The
group (`ObjectGroup::smart`) keeps what it's set as (`Smart::of`, a
`SmartKind`), which of its members is which of its parts (`Smart::parts`,
each a part's key and an object's id) and the names its parts are given
in the language it was made in (`Smart::names`). That's all it keeps, in
the design's file where its group is, so nothing new is written there:
the members are fills, satins and lines like any, and a program that
doesn't know smart objects sees a group.

`Design::add_smart` makes one, `set_smart` sets it otherwise and makes
it again, and `release_smart` leaves its members as an ordinary group
(Convert to Editable Paths). Made again, each part that was there keeps
its object's id, name, and whether it's hidden, locked, cut after,
stopped after or carried on from, in the place of the first member;
a part there wasn't is added with an id and name of its own, and one
left out is taken away. `Design::follow` (what every change made to a
design goes through) has the smart objects follow too (`follow_smart`):
- all its members moved, turned, flipped or resized alike (each one's
  `placed` the same change of where it was, and its paths that change
  of what they were) is the smart object put there: what it's set as
  is put there too (`SmartKind::transformed`), and it's made again, so
  a smart object made larger has its stitches, and what of it there is,
  worked out at that size;
- a member named, hidden, locked or cut after is the member's own, and
  the smart object stays;
- any other change of one member by itself (a node moved, a stitch
  changed, a member taken out or one added) makes it an ordinary group,
  as a copy changed by itself is no longer a copy.
A smart object copied and pasted is one still, its parts the pasted
objects.

### The eye

`model::eye` makes an eye (`Eye`) of up to eight parts (`EyePart`; twelve
in 0.3.16's Phase 2 and thirteen with the lid's crease, below): the
white (sclera), the iris, the pupil, the lashes, the outline or, on a
sleeping eye, the closed lid, and two lights. Its four styles of 0.3.15
(`EyeStyle`; seven since 0.3.16) are Cute (a dark eye with lights), Animal and Cartoon (an
iris and pupil, Cartoon in a white with a round outline) and Sleeping
(a closed lid and lashes). An eye is set in its own frame, its middle at
the origin, and put where it is by `Eye::frame` (its size, turn and
flips): parts are worked out in millimetres in that frame. An eye comes
12 × 10 mm, a closed one 12 × 4.5 (`EyeStyle::usual`); set in another
style (`Eye::styled`) it stays where it is and as wide, and in a style
that comes otherwise shaped it takes the height that style has for that
width, a lid not being as deep as an open eye is high. A preset
(`EyePreset`, ten of them in 0.3.15, sixteen since) is a style at a size
with its own threads and settings, put on an
eye where it is and at its size by `EyePreset::on`.

1. **Shape.** The outline is a rounded shape between an ellipse and
   a lens (`roundness`); the iris and pupil are ellipses (round, or the
   eye's own shape) moved by where it looks (`look`) and cut to what
   shows of the eye; lights are on the side the light comes from
   (`light`, the page's: an eye turned or flipped keeps its lights
   where the light is).
2. **Detail by size.** Under 4 mm across the eye is one dark shape with
   no more; under 8 mm it has no white and one light; a part under
   1 mm across, or a light under 1.3 mm, is left out, and an iris ring
   too thin to sew is sewn as part of the pupil (`EyeMade::left_out`
   says which were).
3. **Layers.** What's under a part 2.5 mm across or more is cut back
   to go 0.25 mm under it (no thread on thread); a light that large is
   cut out of what's under it too; and what's inside a satin outline
   stops 0.25 mm under its inner edge.
4. **Stitches.** Each part is sewn as its width suits: a satin between
   two rails (a part in one piece up to 6 mm wide) or round a ring, if
   it's a millimetre wide on average; a round part over 3.5 mm a fill;
   a part whose columns are all up to 6 mm wide and at least a
   millimetre a satin along them; otherwise a fill. A line a
   millimetre wide or more is a satin along it, one from 0.45 mm a
   triple run, a thinner one a run; a lid a satin that tapers at its
   ends. An eye too thin to have anything inside is its outline sewn
   as a triple run.
5. **Order.** White, iris, pupil, lashes, outline, lights (a sleeping
   eye its lashes, then its lid).

**Since 0.3.16** (the Eye Generator's Phase 2) an eye has twelve parts:
those, and the lashes under it (`LowerLashes`), a thin line under a
person's or an anime eye (`LowerLid`), the line round the iris's rim
(`Limbus`) and its fibers (`Fibers`), and thirteen with the crease over
a person's upper lid (`Crease`, below); a shaded iris is several objects,
its bands, the first keyed `iris` as an iris in one thread is and the
rest `iris-2`, `iris-3`, `iris-4` (`EyeMade::keys`, `EyePart::numbered`,
named "Iris 2" and so on by `eye::part_name` and the app's words). Three
styles more: **Realistic** (28 × 14 mm), **Anime** (14 × 16) and **Cat**
(12 × 10), with their own threads, between Cartoon and Sleeping in
`EyeStyle::ALL`; and six presets more, two of each (Realistic Brown,
Realistic Blue, Magical Girl, Anime Hero, Tabby Cat, Snake), sixteen in
all. What's new in `Eye` (`iris_shading`, `iris_thread_2`, `limbus`,
`fibers`, `pupil_slit`, `lower_lashes`, `lower_lash_count`,
`lower_lash_length`, `crease`) is read as it comes where a file of 0.3.15 hasn't
it (the struct's `#[serde(default)]`), and as it comes it's Phase 1's eye:
an eye kept in 0.3.15 is made, part for part and point for point, as it
was (`engine/tests/eye_0_3_15.rs`, against a file written by 0.3.15).

- **The new styles' lids** (`Lids`): their corners aren't level (a
  person's inner corner lower than its outer, a cat's raised to its
  outer), and each lid has its own peak and roundness, so the upper and
  lower aren't mirrors. Realistic and Anime (`EyeStyle::lidded`) have no
  ring round the eye: the upper lid is a satin thicker at its middle and
  thin to its ends (`banded`), an anime one's going on past the outer
  corner in a flick, and a thin line under the eye (`LowerLid`) along
  part of the lower lid. A person's iris is larger than the opening, cut
  by its lids; an anime one is narrower and taller.
- **Detail by size** (`EyeDetail`, by the eye's smaller side, never by
  what it's set as, so a small eye made large has all it asks for back):
  Micro under 4 mm, Small under 8, Standard under 12, **Detailed** under
  18 (the rim's line, a shaded iris in up to three bands) and
  **Advanced** from 18 (fibers too, four bands). At 12 mm a usual iris
  has a ring 2 mm or more round its pupil, room for a line of half a
  millimetre and a band beside it; at 18 the ring is 3 mm or more, room
  for fibers two stitches long.
- **A shaded iris** (`IrisShading`: Solid, Outward from the pupil,
  Inward from the rim) is sewn as nested discs of the iris, the first the
  whole iris and each after it a smaller one about the same middle,
  cut under the next and the pupil (not under the lights, which are
  sewn over them, nor under a slit, which cut them into pieces), in
  threads from the one at its rim to the one at its pupil, those
  between blends with no spool (`mixed`). Each band is a ring at least
  `BAND` (1.35 mm) wide; the count is the most the ring has room for at
  that detail, down to two while any band would be too narrow a fill to
  sew (`narrow_fill`, the checks' own measures); where two don't fit
  it's sewn in its own thread (`EyeMade::solid`). Bands meet in long
  and short stitches: each disc after the first has a toothed edge
  (`toothed`), out of the ellipse by `TOOTH_DEEP` (0.3 mm) and in by as
  much in straight slopes, a tooth every `TOOTH` (2.4 mm) halfway out
  the ring, its points on the flower's 1/2048 mm grain (`grained`), so
  a satin round the band has stitches long and short at its edge. The
  teeth fade to none within `CALM_NEAR` and `CALM_FADE` of a light, and
  there a band stops where the next begins instead of reaching under
  it, the light covering the edge (three layers would be too dense).
  A band's satin over a toothed edge is spaced by its rails' mean
  (`SatinStitch::even`), not by the longer, toothed rail. The bands are
  made with and without teeth, and kept smooth where the teeth would
  have any band sewn otherwise (`sewn_alike`). Always, with no setting.
- **The crease** (`crease`, `EyePart::Crease`, of Realistic alone:
  `EyeStyle::crease`; on as the style comes, off on an eye kept before)
  is a running stitch once (`CREASE_WIDE`) in the outline's thread,
  along the upper lid's line from 18% to 90% of the way from its inner
  corner, `CREASE_CLEAR` (0.6 mm) over the line's edge at its ends and
  higher over its middle by `CREASE_RISE` of half the eye's height
  (`Lids::crease`), sewn after the upper lashes and before the line; only
  with the outline, and left out (said) under 8 mm.
- **The rim's line** is a line round the iris in the pupil's thread, 4%
  as wide as the eye is across, 0.45 to 1.2 mm (a triple run, a satin
  from 1 mm), where the ring is three times as wide as it: closed, or
  its arcs of 2 mm or more inside the opening; **fibers** are short runs
  there and back from the pupil's edge most of the way to the rim, as
  many as fit 1.4 mm apart (12 to 48), of uneven reach and lean, in a
  shade of the iris's thread (`shade_of`), inside what shows of the
  ring past the lights and the rim's line.
- **A slit** (`pupil_slit`) is a lens nearly as tall as the iris, as
  wide as its share says, inside the iris and the opening wherever the
  eye looks: a satin from 1.7 mm across at its widest (`SLIT_LEAST`, its
  half; a slit averages two thirds of its widest, so its satin is as
  wide as one is made), and narrower a line down its middle, a triple
  run in the pupil's thread from near one end to near the other, the
  longest stretch of that `SLIT_IN` inside what it's in (`slit_line`).
  Until that line (in 0.3.16's Phase 2) a slit was widened to 1.7 mm,
  or left out where it was thinner than a part is sewn. A cat's
  iris, the whole opening with no white, grows as far as it looks aside,
  so none of the opening is left bare.
- **The pupil's shape** (since 0.4.0, item 84: `PupilShape`, Round,
  Oval, Slit, HorizontalSlit and RoundedRectangle; `pupil_shape`, kept
  only for the two new ones, the others by `pupil_round` and
  `pupil_slit` as 0.3.16 kept them, so `Eye::pupil_shape_sewn` reads
  either and `Eye::with_pupil_shape` sets both) adds a **level slit**
  (`level_slit`, an upright slit laid on its side: as long across as an
  upright one is tall, as thick as its share; a satin from 1.7 mm thick
  and under that a level triple run, `level_slit_line`, as an upright
  one is) and a **rounded bar** (`rounded_bar`, as wide as its share of
  the iris and at most `BAR_TALL` of that as tall, its corners rounded
  by `BAR_ROUND` of its smaller half; a satin up to `ROUND_SATIN_MOST`
  tall and a fill taller, the satin's blunt ends crowding it there, and
  thinner than a slit's satin a level line as a thin slit is, nothing
  cut for it then).
  Both are on the grain, inside the iris, cut by the opening and going
  with the iris where it looks; nothing is cut for a level slit, as for
  an upright one (`PupilShape::slit`), and a slit over an iris has no
  underlay of its own. Round either a solid iris
  is a fill wherever one isn't too narrow (`lit_cover`'s `fill_first`),
  a satin there gathering into a knot of strokes; a level slit calms
  the bands' teeth along it (its discs join the lights' in `calm`); a
  bar is never cut for a light (`lit_cover`'s `uncut`, the fill
  `Object::keep`); and a light large enough to be a fill (wider than
  `ROUND_SATIN_MOST`) whose round would come within `LIGHT_NEAR` of its
  radius of a bar without reaching over its edge is drawn onto it, its middle `LIGHT_ONTO` radii outside it (`onto_edge`): a sliver
  of iris between two fills reads as a gap.
- **Sewn clean at every size** (since 0.4.0, item 52):
  `engine/tests/eye_sweep.rs` makes every style (in one thread and
  shaded each way, with fibers, lashes under it and a crease where it
  has them, and an open one with each new pupil) and every preset from
  3 to 60 mm and asks the checks and the planner, wanting nothing told:
  the 159 eyes 0.3.16 had something to tell of at sizes a half
  millimetre apart, and the rest every three millimetres (every half
  millimetre with `--ignored`). What was changed for it, the generator
  and not the checks: a satin a large light is cut from isn't cut, the
  light sewn over it, and a fill still is, where what's left is a fill
  wide enough (`lit_cover`); a light's satin has no underlay and no
  pull, and a slit over an iris no underlay; a satin round a ring is
  spaced along its middle (`SatinStitch::even`, in `cover`); a band or a
  solid iris stops under a light where the next band begins only as a
  fill, and a satin only where the pupil begins, never twisted round a
  band's step (`stopped_under`); teeth only between two bands both
  satin as made without them (`bands`' `teeth`); a band sewn as a fill
  is `Object::keep`, so the planner doesn't cut it back under the light
  and the pupil into rows too short to sew, the generator cutting it
  under a large light itself where what's left is `unsplintered` (no
  more than `SLIVERS` of it in pieces under twice `SLIVER` wide); what's
  cut away under the lights is kept (`bared`), and a light sewn as a
  fill none of it is under has no underlay, one some of it is under
  keeping its underlay `LIGHT_UNDERLAY_INSET` inside its edge, over the
  bare middle; and a bar thicker than a satin's round is a fill.
- **The iris's pattern** (since 0.4.0, item 82: `IrisPattern`, Solid,
  Radial, NaturalFibres, Spiral, TwoTone and IrregularFibres; Solid and
  Radial kept by `fibers` as 0.3.16 kept them, the rest in
  `iris_pattern`, so `Eye::iris_pattern_sewn` reads either and
  `Eye::with_iris_pattern` sets both) is laid as `Eye::texture` says
  (`IrisTexture`: amount, variation, spacing, length, turn; each from
  `texture_amount`, `texture_variation`, `fibre_spacing`,
  `fibre_length` and `spiral_turn` where it's set, else the pattern's
  own), sewn as the part `Fibers` where the eye is Advanced and the ring
  round the pupil `FIBER_RING` wide. Radial and TwoTone are `fibers`
  (out from under the pupil and back, the pupil covering the thread
  between them), laid by a `Laid`: Radial with none of its texture set
  is `Laid::FIBERS`, 0.3.16's as they were, and otherwise, and a
  two-tone collar always, `Laid::of`, which comes no nearer at the
  pupil's edge than `FIBER_EDGE_APART` where it would be nearer than
  0.3.16's. NaturalFibres, Spiral and IrregularFibres are a Flow Run
  (item 85, `flowed`: `FlowPattern::Radial` centred on the iris's middle
  on the grain, turned for a spiral, `FlowJoin::Connected` within
  `FLOW_JUMP`, its spacing never more than `FLOW_SPARSE`, an amount
  under 1 widening it up to that) over the ring as it shows,
  `FLOW_CLEAR` clear of the pupil, its pieces opened by `FLOW_NECK` and
  those under `FLOW_LEAST` left out, so no stroke is alone. A Flow Run
  isn't used for Radial and TwoTone: its strokes are all inside the
  room it's given, and fibers from under the pupil need their thread
  between them under it. Everything but Radial is in `iris_thread_2`
  (the second thread, Pattern Color in the panel, Shades to where it's
  shaded). The **inner ring** (`inner_ring`, `EyePart::InnerRing`, from
  Detailed where the ring is `INNER_RING_ROOM`) is the pupil's edge
  offset `INNER_RING_OUT` or `INNER_RING_SHARE` of the ring, the
  farther, cut where a light is (`arcs_within`), a triple run in
  `iris_thread_2`. The rim line's width can be set (`limbus_width`,
  `LIMBUS_WIDTH`; `Eye::limbus_width_sewn`, 0.3.16's by size where it
  isn't). New fields are at the end of `Eye`, each written only where
  it's set, so an eye of 0.3.15 or 0.3.16 is read, made and written as
  it was. `eye_sweep.rs` makes each open style with an iris in each
  pattern but Solid, with both rings, in one thread and shaded (out:
  shaded in is the same stitches in threads the other way round, swept
  with `--ignored`), and a person's and a cartoon's in each with its texture at both ends
  of what it can be set to, every 3 mm from 3 to 60, wanting nothing
  told.
- **The expression** (since 0.4.0, item 80: `Expression`, Neutral,
  Happy, Sad, Angry, Surprised, Sleepy, Curious and Friendly, in
  `expression`, and `expression_intensity`, 0 to 1, `EXPRESSION_USUAL`
  where it isn't set; `Eye::expression_sewn`) is a `Warp`: how far each
  lid is from the line between the corners, as a share of how far it is
  as made, along it from the inner corner (`Warp::upper`,
  `Warp::lower`), how much larger the pupil, lights and lashes are
  (`Warp::sizes`) and how the eyebrow moves (`Warp::brow`). It's applied
  to what's made and not to what's set: `Eye::made` and `Eye::opening`
  make `sound().expressed()`, the pupil, lights and lashes scaled, and
  `rim` (`rim_by`, `Lids::warp` for a person's, an anime and a cat's
  lids) moves the lids, so the eye's fields stay as they're set (a
  preset given an expression is that preset still, set as before), and
  Neutral, an intensity of 0, a closed eye and one under
  `EyeDetail::Standard` have no warp (`asked_warp`) and are made exactly
  as with none. `Eye::warp` keeps the lids `LID_PUPIL_CLEAR` or
  `LID_PUPIL_SHARE` of the ring from a round, oval or bar pupil, the
  farther, past the upper lid's line where it has one
  (`lid_line_under`), and never nearer than with no expression
  (`clear_of_pupil`): it moves them less where it must, `lid` found by
  `LID_PUPIL_STEPS` halvings on a grain of 1/1024; an upright slit is
  made shorter instead. A pupil made smaller is no smaller than
  `PUPIL_LEAST` across. What's made where the lids move: a shaded
  iris's bands each stop `BAND_SHADOW` farther short of the lids than
  the one before (`opening.offset`), so their edges don't pile on the
  lid's; the lights keep their place on the pupil as it's scaled; the
  white is a fill wherever one isn't too narrow, its pieces and holes
  under `WHITE_LEAST` and pieces too thin to sew left out
  (`expressed_white`).
- **The eyebrow** (since 0.4.0, item 81: `Eyebrow` in `eyebrow`, None
  where none was set, `Eye::eyebrow_sewn` one as it comes in the line's
  thread, off; `BrowShape` Arched, Soft, Straight, Angled; `thickness`
  in `BROW_THICK`, `rise` over the eye as a share of its height in
  `BROW_RISE`; `BrowStitch` Satin or Run; its own `thread`) is
  `EyePart::Eyebrow` (`Eye::brow`): a line from `BROW_ALONG` of half the
  eye's width either side of its middle, arched by its shape and moved
  by `Warp::brow`, on the grain; a satin between rails (`banded`)
  thickest a third of the way along and `BROW_TAPER` of that at its
  outer end, where it's Satin and `SATIN_LINE` thick or more, else a
  triple run. Sewn after the line round the eye, from
  `EyeDetail::Standard`, left out and said under it.
- **The lid's shading** (since 0.4.0, item 83: `lid_shading`, on as
  `EyeStyle::Realistic` comes, written only where it's on so an eye of
  0.3.16 is read without it; `lid_shade_thread`, None for the line's,
  `Eye::lid_shade_thread_sewn`) is `EyePart::LidShading`
  (`lid_shade`): strokes straight down from the upper lid
  `LID_SHADE_APART` apart over `LID_SHADE_ALONG` of it, reaching
  `LID_SHADE_DEPTH` of the way across the opening and `LID_SHADE_SHORT`
  of that by turns, at most `LID_SHADE_MOST`, each begun
  `LID_SHADE_UNDER` under the lid's line; a stroke that would come
  within `LID_SHADE_CLEAR` of the iris's edge (looked at in
  `LID_SHADE_LOOKS` places) is left out, as there the edge, the lid and
  the stroke would be more thread than a square millimetre takes. One
  run down and back up each stroke and on under the line to the next,
  sewn before the line, which covers that; from `EyeDetail::Standard`,
  with the outline on and `LID_SHADE_LEAST` strokes or more, left out
  and said otherwise.
- **Swept with an expression** (since 0.4.0): `eye_sweep.rs` makes each
  open style with each expression but Neutral, as strongly as it goes,
  its eyebrow on, every 3 mm from 3 to 60, wanting nothing told; with
  `--ignored`, at full and half intensity every half millimetre (9,660
  eyes), wanting nothing but the eleven of `TOLD_WITH_AN_EXPRESSION`
  (a stitch alone at a corner of the white or of an iris a lid
  narrows, a hair over the density, two lights a little under 1 mm
  apart).
- **The eye sampler** (since 0.4.0, item 51): `engine/tests/eye_sampler.rs`
  keeps `docs/samples/eye-sampler.svg`, 65 eyes and a pair in a hoop of
  200 by 300 mm (160 by 260 doesn't hold them): every style at 3.5, 6,
  10, 14 and 18 mm the smaller way, one at each `EyeDetail`; every
  preset as it comes; a cartoon's iris in each pattern but Solid with
  its inner ring at 20 mm and its two new pupils at 18; each expression
  but Neutral at full intensity with an eyebrow at 12 mm; and a cartoon
  pair (`EyePair::of`) at 20 mm, happy, with eyebrows, natural fibres
  and an inner ring, both eyes having each; each where it is
  and as large on a 1024th of a millimetre (the file's numbers are then
  read back to the last place), its threads grouped
  (`Settings::group_threads`: eye after eye it would change thread 259
  times, more than `MOST_THREADS`). Read back, each eye is the one
  written, each part within 0.02 mm of where it's made now and each
  eye's stitches within 3% of `STITCHES` (the pair's, both eyes'),
  sewing with nothing to tell of; `BROIDY_SAMPLES=write` writes it anew.
- **The same eye on every system** (since 0.4.0): the line round an
  iris's rim, and the ring round its pupil, is a round or arcs of one
  (`arcs_within`), its points worked out from sines and not on the
  grain. An arc is its own mirror image: the one curve first fitted to
  it strays as far from it at two places, and `Fit` cuts a line where
  its curve strays most, which of the two being whichever the last
  place of a sine made it (0.006510231185346236 mm² against
  0.006510231185345809, squared, for the left arc of the sampler's
  person's eye at 18 mm). Sines differ in their last
  place between systems, and the rim's curves, cut near one end or the
  other, had handles 0.09 mm another way on the Mac, on Linux and on
  Windows, the line as drawn staying within the fit's 0.02 mm.
  `Fit::line_steady` takes places as far off to a part in a thousand
  million (`AS_FAR`) for as far, and cuts at the first of them; the
  rim, the ring and the line round an opening that an expression moves
  alike all along (the warped branch of `Eye::edge`) are fitted with
  it. `Fit::line` is as it was, and so is everything else fitted with
  it (the line round a cartoon's or an animal's opening with no
  expression, from 0.3.15, whose two bows have the same two places:
  its curves may be cut at either on another system, its bounds the
  same where the eye isn't turned). A slit sewn as a line is tried in
  `slit_steps` steps, as many twentieths of a millimetre as go into it
  to a part in a thousand million, where a hair over a whole number of
  them made it one more.
- **A bar's inmost band** (since 0.4.0): a shaded iris's band round a
  rounded rectangle, cut for it, is a fill (`fill_of`) wherever one
  isn't too narrow and it keeps `checks::GAP` clear of the opening's
  edge, as an iris in one thread round a bar is: a satin round it
  gathers its stitches under the bar's straight edges (an anime eye's
  bar made larger by Curious, 23.1 thread per mm² at 20 mm). Near the
  lids it's a satin still: there the white's fill reaches under the band
  outside it, and two fills with a satin's width of cloth between them
  are what the checks take for a gap. `eye_sweep.rs` sweeps each open
  style with a level slit and a bar at each expression that makes the
  pupil larger or smaller, every 3 mm, wanting nothing told.
- **The lashes under it** (`lower_lashes`, of Cartoon, Realistic and
  Anime: `EyeStyle::lower_lashes`) grow from the lower lid toward the
  outer corner, before the lower lid's line, in the line's thread, a
  running stitch. As they come they're long and many enough to be seen
  sewn: `LOWER_LASHES` (5 of 2 mm, a cartoon's), a person's 6 of 2.4, an
  anime eye's 3 of 2.2 (until then 4 of 1.2 mm, all of them). An eye kept
  with its own count and length keeps them.
- **Where it looks** (`look`, −1 to 1 each way) is set on the cloth by
  `Eye::looking_at`, the iris's (or with none the pupil's) middle taken
  toward a place as far as there's room (`Drawn::room`), on the way
  there where there isn't; `Eye::gaze` is where it looks from and
  `Eye::gaze_reach` the line round where it can, both on the cloth,
  turned and flipped as the eye is. The app's handle is these.
- **What it's kept between** (since 0.4.0) is named, for what an agent
  asks of an eye to be held to what `Eye::sound` brings it within:
  `EYE_LEAST` and `EYE_MOST` across, `EYE_TURNS`, `IRIS_SIZES`,
  `PUPIL_SIZES`, `LIGHTS`, `HIGHLIGHT_SIZES`, `HIGHLIGHT_2_SIZES`,
  `OUTLINE_WIDTHS` and `LASH_LENGTHS`. **`Eye::set_as`** is an eye set
  as another is, where it is, as large and as turned: what a preset of
  one's own does, the app keeping an eye as it was set under a name (in
  its own settings, not the engine's; the engine does no file I/O).

### A pair of eyes

Since 0.4.0, `model::eye_pair` makes two eyes as one smart object,
`SmartKind::EyePair` (an `EyePair`): picked, moved, turned, resized and
set as one through what any smart object goes through
(`follow_smart`, `set_smart`), with nothing kept in step between two
groups, which could come apart. It keeps where the pair is and how it's
turned and turned over (its middle, half way between its eyes' inner
corners; `EyePair::frame`), the room between the eyes (`separation`,
`SEPARATION` 1 to 150 mm, from one's inner corner to the other's), four
switches (`mirror`, `linked`, `shared_gaze`, `shared_light`) and one
eye, `EyePair::eye`: the right one, as it's set in the pair's own frame
(its size, its own lean and all the rest, its `at` nothing, where it is
being the pair's to say). The left is made from it (`EyePair::placed`):
turned over left to right where it's mirrored, the inner corners facing,
else as it is; while they aren't linked, from `EyePair::left`, its own,
kept as the right would be before it's turned over.

- **What's mirrored** is the eye's own shape: its opening, lids, lines,
  lashes and its own lean. **Not the light**: an eye's light is the
  page's, so both are lit from the same place and their highlights are
  on the same side of each however the pair's turned; not shared, the
  left's is the right's across the line between them
  (`180 − 2·turn − light`). **Not where they look**: both look the same
  way on the cloth (`same_way`, the left's `look` the right's brought
  over by each one's room to look and its turn), so they're neither
  crossed nor apart; not shared, each the other's mirror image.
- `EyePair::settings(side)` is an eye of it as it's set by itself, and
  `with_settings(side, eye)` sets it: linked, the left set is the right
  set, where it looks and its light brought back to it; an eye set as it
  is leaves the pair as it was, where it looks and its light not brought
  across and back, which could make them a hair otherwise.
  `with_linked` sets them apart, each beginning as it was, or alike
  again. `looking_at(side, place)` is either eye's handle on the cloth.
  `transformed` moves, turns, flips or resizes it whole (the eyes and
  the room between them alike); `EyePair::of` makes a pair of an eye
  (about where it is, as far apart as it's wide, the eye its right one)
  and `single` one eye of it again.
- **Its parts** are each eye's, keyed by its side ("left/iris",
  "right/iris-2"), named by `Smart::names`' side templates where it has
  them ("left": "{} do olho esquerdo") or in English ("Left Iris"), and
  sewn part by part (`part_by_part`): each of the left's, and with it the
  right's of the same, so the thread goes through both eyes before the
  next and two eyes take as many threads as one.
- `Design::unlink_pair` makes it two eyes, each a `SmartKind::Eye` in a
  group of its own, set as it was in the pair and where it was, its parts
  the same members keyed within their eye: the left in the pair's group,
  the right in a new one beside it.
- **What else 0.4.0 brought to an eye** is on both of a pair's, through
  the one eye it keeps: its pupil's shape, its iris's pattern and inner
  ring, its expression, its eyebrow and the shading under its lid.
  Mirrored, the left's are turned over with it, so an expression, which
  moves each lid by how far along it is from its own inner corner, and
  an eyebrow, which runs from over that corner, read the same on both,
  neither crossed. The highlights are where the light puts them on both;
  a light an expression's lid would come near is kept inside the
  opening (`clear_of_edge`), and since that lid's outer corner is on the
  light's side of one eye and not the other, the two can be a hair apart
  (a sad cartoon pair's 0.003 mm). Unlinked, and unlinked into two, each
  keeps its own; `Eye::set_as`, a preset of one's own, keeps all of it.
- In a file it's the group's smart object as an eye's is, `eye_pair`
  with its settings; what isn't there is as it comes, and an eye of
  0.3.16 or before opens as it was.

### The flower

`model::flower` makes a flower (`Flower`) of its parts (`FlowerPart`):
leaves, a stem, its petals, each an object of its own ("petal-1",
"petal-2"…, numbered as the leaves are), a center and a border round it.
Its five styles (`FlowerStyle`) are Daisy, Wildflower, Forget-me-not,
Cherry Blossom and Sunflower, each with its usual size (`usual`), its
petals (how many, their `PetalProfile`, how long and wide) and its
threads; set in another style (`Flower::styled`) it keeps where it is,
how large, its stem and leaves. A preset (`FlowerPreset`, seven of them)
is a style at a size with its own threads and settings, and a palette
(`FlowerPalette`, five) sets every part's thread at once. Its size is
its head's, from one petal's tip to the one across; a stem and leaves go
out from it. As the eye's, it's set in its own frame (`Flower::frame`),
the head's middle at the origin and its stem going down, and worked out
in millimetres there, the points of its petals, leaves and center put on
a 2048th of a millimetre (`grained`) so that every system, whatever the
last place of its sines, makes the same parts of them:

1. **Where the petals are.** Round the middle, the first straight up,
   each from its root (as far in as `petal_length` says) out to the
   head's edge, shaped by its profile (`Shape`: where it's widest and
   how its tip rounds) and as wide as its share of the room round the
   head; `variation` makes each a little longer, shorter, wider or
   turned, by the `seed`.
2. **What's sewn at this size** (`FlowerDetail`, by size where it's
   Auto: the least under 8 mm, all of it over 40). Petals too many for
   the room round the head are fewer, a notch under 0.5 mm deep isn't
   cut, the least detail is six regular petals and no border, a center
   under 1 mm isn't sewn and a border needs a center 3 mm across
   (`FlowerMade::left_out` says what wasn't made, `FlowerLeft`).
3. **What's under.** Each petal is under the next round, all under the
   center, the stem and leaves under the head: under a part 2.5 mm or
   more across, what's covered is cut back to reach only `margin` under
   it (`optimize`); a sliver of cloth between two filled petals, or a
   petal and the center, too narrow to sew cleanly, is filled by the
   petal before it, and so is (since 0.4.1) the pocket of cloth two
   petals' feet and the center close in between them, however wide,
   with the slivers it narrows down to (`cloth_between`: the gaps
   between the three are closed up, grown by half a gap that looks a
   mistake and shrunk again, `Closed`, and a pocket is a hole that
   leaves; a sliver that isn't the petal's own and leads on to open
   cloth is the next petal's. Until then only the pocket's end between
   the two petals was filled, and the checks told of a gap beside the
   center from where another end was 3 mm long: 498 of the 12,350
   flowers of `flower_sweep.rs`'s table, 21 since).
4. **Stitches** (`FlowerMode`). Auto: a satin from root to tip between
   the petal's sides where it's up to 6 mm wide, a fill where it's
   wider, a running stitch out and back where it's narrower on the
   average than a satin can be; a notched petal a fill where it's wide
   enough to fill well and else the satin between its sides, over its
   notch (since 0.4.1: until then a satin along the columns found in it
   came first, up to 3.5 mm, whose stitches fanned out from one place
   under the notch: a Cherry Blossom from 8 to 11.7 mm across had over
   20 mm of thread to the mm² there, somewhere on the cloth at every
   size; `engine/tests/flower_sweep.rs` sweeps its sizes). A satin cut
   back under the center begins across its foot (since 0.4.1,
   `across_the_foot`): its first section is from side to side where
   both sides have come out from under the center, found to a hair,
   where the foot is 1.5 mm wide or more there (`FOOT_FAN`) and the
   corner that came out first is within the margin of it; until then
   it began at that corner, both sides from the one point, and its
   stitches, spaced along the longer side, fanned out from there over
   the whole foot, up to 25.8 mm of thread to the mm² on a Sunflower of
   80 mm (17.9 since). Satin: a
   satin wherever it can be, up to 9 mm (`SatinStitch::split` sews the longest stitches in two), a fill
   where a petal is wider or too round for one. Fill: a fill with its
   rows `Along` or `Across` (`PetalDirection`) where it's wide enough to
   fill well. Outline: each petal's line where it shows; one that's a
   length of thread by itself (the thread running on neither to it nor
   from it, and the way to the next longer than `plan::HOP`) and would
   be sewn in fewer than the four stitches a run needs to hold has
   shorter ones, its length in four and a half, and isn't sewn where
   what's sewn of it would be under 2 mm even so (since 0.4.1, in
   `Flower::make` once the thread between the petals is known). A center too
   small to fill is a dot, a star of stitches across it twice round; a
   stem is a satin narrowing to its foot where it's wide enough, a line
   where it isn't.
5. **Order and the thread between.** The leaves from the top down, the
   stem from its foot (a satin up on its underlay and back down), the
   petals round the head, the center, its border. Each petal begins and
   ends at its root: where the way to the next is hidden under the
   petals and the center sewn after, the thread runs on there
   (`Carry::Run`, or `Carry::Along` to where a fill begins), with no cut.

Then the whole is flipped, turned and moved to where the flower is
(`Flower::made`). `engine/tests/flower_sampler.rs` keeps
`docs/samples/flower-sampler.svg`, every style at six sizes from 5 to
35 mm, sewing with nothing to tell of. And `engine/tests/flower_sweep.rs`
has a table of what the checks tell of every flower (since 0.4.1,
`the_table_of_what_every_flower_is_told_of`, ignored and run for
release, 2 to 5 minutes; written with a line a flower, its stitches and
a number of its parts and of its needle points, where
`BROIDY_FLOWER_TABLE` says): the eight styles and the eleven presets,
each sewn the five ways, at 130 sizes from 3 to 150 mm, 12,350 flowers.
It told of 605 before 0.4.1's changes above and tells of 67 since,
which `STILL_TOLD` and `TOLD_OF_A_SLIVER_FILLED_TWICE` list with why
each is left, and it fails where anything else is told of.

Since 0.3.16 the center can be off the head's middle
(`Flower::center_offset`, across and down as a share of the head's half
width and half height, each held to ±`CENTER_AWAY`, a half): the center
and its border are made there, the petals still round the head's
middle. It's kept in a file only where it isn't nothing, so a flower of
0.3.15 is kept as it was, byte for byte, and a style or a preset sets it
back. And a flower has **handles** (`FlowerHandle`), the places on the
cloth the desktop drags to set it, each one thing and nothing else:
`Head` (on the head's edge up and right of its middle: its size about
its middle, as it's proportioned, between `FLOWER_LEAST` and
`FLOWER_MOST`), `Petal` (where the first petal begins, along it:
`petal_length`, within `PETAL_LENGTHS`), `CenterSize` (on the center's
edge across its middle from there: `center_size`, within
`CENTER_SIZES`), `CenterAt` (the center's middle: `center_offset`),
`StemEnd` (the stem's foot, along the line under the head:
`stem_length`, within `STEM_LENGTHS`) and `StemCurve` (half way down the
stem, across it: `stem_curve`, −1 to 1). The stem's only with a stem
and the center's only with a center. `Flower::handles` says where each
is on the cloth, in the order they're given room where they'd crowd
each other (`FlowerHandle::ALL`, from the outside in);
`Flower::handle_reach` the line each goes along (the center's place, the
corners of the box it's held in); and `Flower::handled` the flower with
a handle taken to a place, as far as it's gone along its line, held to
its range. The ranges are the Stitch panel's: the engine's constants
are what both hold to.

Since 0.4.0 (the Flower Generator's Phase 2, and a petal set by
itself) the flower is in five files, `flower.rs` and, beside it in
`flower/`, `arranged.rs` (a rose's spiral and a tulip's cup),
`center.rs` (the center's styles and the fibers), `leaves.rs` (where
the leaves are, and their veins) and `own.rs` (a petal set by itself).
Every setting it has since is kept in a file only where it isn't as it
comes (`skip_serializing_if`), and what it adds to what's made, or how,
is asked for by it (`Flower::newer`, else as 0.3.16 made it), so a
flower of 0.3.15 or 0.3.16 is kept, made and sewn as it was, byte for
byte (its file the same, and its sampler: it was checked, as it was
made, on 894 flowers of every style at sizes and settings, each made
just as 0.3.16 made it).

- **How the petals stand** (`FlowerArrangement`). `Radial`, round the
  middle as before, in up to three rings (`rings`, `RINGS`): each inner
  one `ring_reach` as far out as the ring round it, turned
  `ring_stagger` of the way from one of its petals to the next, sewn
  after it and over it, in `inner_thread` where it has one; its petals
  are parts of their own (`FlowerPart::InnerPetal`,
  `InnermostPetal`: "inner-petal-3"). `Spiral` (`spiral_petals`, a
  rose's): each petal the golden angle round from the last and less far
  out, curled round the middle from its root to its tip, the innermost
  over the rest, as many as leave each a rim as wide as a petal is sewn
  at this detail. `Cup` (`cup_petals`, a tulip's): `CUP_PETALS`, 2 to 5,
  from the cup's foot up and out, the outer ones bent in toward the
  middle by `curvature`, sewn from the outside in, the middle one in
  front last; a cup has no center, fibers or center handles. A rose, or
  a flower with rings inside rings, is made with the least detail under
  20 mm (`CROWDED_SMALL`), and what's under its center is cut back
  however small that is, half the margin under it; its petals are each
  a fill where they fill well, else an even satin (`rails_satin`), and a
  rose's petal left in small islands keeps only those of 3 mm² or more.
- **Edges** (`Edges`): `curvature` bends a petal aside from its root to
  its tip, `wave` moves its edges in and out by the seed and `scallop`
  lobes them; not on a petal under 3 mm long (`FlowerLeft::Edges`).
- **Texture** (`FlowerMode::Texture`): each petal in strokes of Flow
  Run along it, the cloth between them; one narrower than 1.8 mm on the
  average, or whose strokes would be too short to sew cleanly
  (`flows_well`), is sewn as Auto (`FlowerLeft::Texture`), and the
  leaves are sewn as Auto too.
- **Fibers** (`fibres`, `center::fibres`): a Flow Run radiating from the
  middle over the petals' roots, out to `fibre_length` of a petal, under
  the center, in `fibre_thread` or a shade of the petals' (`shade`:
  lighter or darker by 22 in CIELAB's lightness).
- **The center's style** (`CenterStyle`): `Solid`; `Seeds`, seeds in
  spirals the golden angle apart, each a small loop, over the fill
  (`center_count`, none as many as suit it, `CENTER_COUNTS`); `Stamens`,
  lines out from under it over the petals with a loop at each tip, sewn
  before it; `Textured`, Flow Run curls over it; `Spiral`, a running
  line out round and round from its middle (`spiral_turns`). What's over
  it (`FlowerPart::Detail`) is in `detail_thread` or a shade of the
  center's, and left out where it would be too small to sew cleanly.
- **The stem and leaves**: `stem_angle` leans the stem; the leaves stand
  `Alternate`, `Opposite` or `Random` (`LeafArrangement`), leaning
  `leaf_angle` from it, the first `leaf_from` of the way down and
  spread over `leaf_spread` of it; `veins` puts a line down each leaf's
  middle and `vein_count` pairs branching from it, on a leaf large
  enough (`FlowerLeft::Branches`), a part for each leaf
  (`FlowerPart::Vein`, "vein-2"), in `vein_thread` or a shade of the
  leaves'.
- **A petal set by itself** (`PetalOverride`, in `petal_overrides`):
  its `ring` and number (`petal`), and any of its `length` and `width`
  (shares of what the flower gives it, `OWN_LENGTHS`, `OWN_WIDTHS`),
  `turn` about its root (`OWN_TURNS`), `profile` and `thread`, each in
  place of the flower's. It's kept by its ring and number, the key of
  its part (`petal_key`, `petal_of`), so it's the same petal however
  the flower is set; in a thread of its own it's sewn after the others
  of its ring, over those beside it. One that isn't made (fewer petals,
  too small) is kept and said (`FlowerLeft::PetalSet`).
  `Flower::with_petal` sets one (what's as every petal of its ring is
  isn't its own, and one with nothing of its own isn't kept);
  `Flower::without_petal` is Reset Petal; a style or a preset clears
  them all.

The styles are eight (`Rose`, `Peony`, `Tulip` after `Sunflower`) and
the presets eleven (`BotanicalCosmos`, `SoftPoppy`, `GardenRose`,
`MinimalistTulip` after `Sunflower`). `engine/tests/flower_sampler.rs`
keeps the five styles of before, its sheet as it was;
`engine/tests/flower_sampler_more.rs` keeps the three new ones at the
same six sizes, `docs/samples/flower-sampler-more.svg`, sewing with
nothing to tell of.

## Yarn laid over a shape

`stitch::couching::laid` gives the lines of yarn that fill an area,
rows a triangle's width apart (`CouchingStitch::row_gap`, never under
1 mm), and how many whole parts hold none; the planner
(`sew::sew_yarn_rows`) holds each line down as it does a line that was
drawn, a block of its own with the machine stopped before it. The
object's end point isn't read, it covers nothing
(`Stitch::covers_area` is false of it) and nothing over it cuts it.

- `couching/depth.rs`: how deep in the shape each place of a grid is,
  from the nearest point of the outline carried from place to place in
  two sweeps, and how wide the stroke is there; the depth counted in
  rows closes the rings up in a narrow stroke so that its two sides
  meet a row apart. `rings_at` follows a level of it from square to
  square; `way` is the shortest way through the grid that keeps to the
  middle of the strokes.
- `couching/spiral.rs`: the first ring is the outline moved in half a
  row, the rest the depth's levels; each is under the ring it's inside
  (`Turn`), the yarn following the part that goes deepest and stepping
  aside into the others on its way round. The rings round a hole
  (`Round`) are each under the next one out, and stepped to from it,
  so none is reached across a row.
- `couching/zigzag.rs`: level rows spread evenly over the shape turned
  to the angle, parted where the outline parts them, the parts taken
  in the order that lays the least yarn between them (every order of
  up to twelve; past that, the nearest next), from the corner asked
  for or the best of the four. Rows that follow a line are laid on the
  shape straightened along it (a fill's `Bend`) and bent back.
- `couching/ways.rs`: from one piece of yarn to the next straight
  where that stays inside the shape, else through the middle of the
  strokes, else along the first ring; with no way inside (another
  island), a new line of yarn.
- `couching/narrow.rs`: what's too narrow for rows (what the first
  rings don't reach, or what's left of the shape once it's shrunk and
  grown again) has the middle line of its column
  (`columns::columns`), where that's long enough.

A zigzag's angle and guide are set through a fill's own functions
(`CouchingStitch::aim`, `Object::{has_rows, aim_line, drag_aim,
split_aim, lay_rows, turn_rows}`). A part with no room for any yarn is
a note of the plan that `checks::check` tells as
`Problem::NoRoomForYarn`: a warning where the object sews nothing.

## Thread sewn over a fill

From one piece of an object to the next the planner sews straight
across a hop, carries the thread out of sight over the object's own
cloth (straight where that stays on it, round the inside of its outline
where it doesn't, no further than 60 mm), and cuts where there's no
such way: between the lines of a running stitch, the columns of a
satin, the letters of a word, the parts of a fill that another fill
divides. It doesn't ask whether the object's own rows are sewn there
yet: thread carried over rows already sewn lies on its own color. (Of
a fill sewn in several parts it does ask, since 0.4.1: "The thread
between a fill's parts", below.)

`Settings::sew_over_fill` saves some of those cuts. Where there's no
way out of sight, and the design asks, the planner looks for one over
what's sewn solid already: the fills, contours and tartans sewn before
the object (a fill that fades isn't one), as they're drawn, with the
object's own cloth. Straight across where that stays on them, round
the inside of their outline where it doesn't, and no further than
thread is carried anywhere. It's sewn as travel, in running stitches,
and shows on the fill it crosses; the check for thread that shows
passes over it, since it was asked for. What the lettering says of the
thread between two letters still holds, a cut asked for is still a cut,
and from one object to the next nothing changes.

## The thread between a fill's parts

A fill whose rows a hole or its own outline parts (a ring, a waist, a
U, a letter) is sewn in several parts, each a run of rows back and
forth. Thread carried from one part to the next is out of sight under
rows still to come, and in plain sight on rows sewn already: nothing is
sewn over those again. Taken nearest part first by the shortest way, a
rectangle 40 by 30 mm with a hole in its middle had 19.8 mm of carried
thread lying on its own rows, one of 60 by 40 with six holes at 30°
107.7 mm, the B of 30 mm lettering 19.8. The check for thread that
shows says
nothing of it: stitches of its own color under it count there as hiding
it.

Since 0.4.1 `plan::hide` puts the parts of such a fill in an order, and
finds the ways between them, so that no way from one part to the next
has more than 1 mm of its thread in sight (`IN_SIGHT`, a hop), all its
stretches in sight counted together.

- **Which fills.** `Rows::of` takes an object that is a `Stitch::Fill`
  (plain rows, brick, random, a guide line, a figure: whatever its rows
  are), with no `start` and no `end`, that doesn't fade and has no
  feather, a group of which is sewn in more than one part, its rows no
  further apart than 0.6 mm. Everything else is planned as it was: a
  tartan (thread carried under another thread's stripes shows through
  where they're a line or two wide, and its own stripes are too few to
  go under without many more cuts), a fill that fades (its open rows
  hide nothing), a feathered one (what's under it keeps to the part
  every row covers, which its ground knows), an object told where to
  start or to end, a group whose parts are put in an order by hand, and
  every other kind of stitch.
- **What's in sight.** `Rows` is the object's top stitches found by
  where they are, in squares of 1 mm. A part's rows are over a place
  where one of its stitches is within 0.3 mm of it (`UNDER`) and
  another row of the same part within 0.75 mm (`WIDE`): one row alone
  at the edge of a part hides nothing. `Sight` says how much of a
  stretch of thread is in sight with these parts sewn and those still
  to come: what lies under no part still to come, bare cloth too,
  looked at every 0.25 mm.
- **The usual order first.** `tour` goes through the parts as the
  planner would (`nearest`, and `Cloth::route` between them) and
  measures how much of each way lies on rows sewn already with none
  still to come over it (`Sight::on_sewn`: a sewn stitch within 0.3 mm
  and no other; less than is asked of a way found here, so that what
  was hidden stays as it was). Where no way has more than 1 mm of that
  it answers nothing, and the object is planned as it was, needle
  point for needle point.
- **The order.** Otherwise `Search` looks for one. From which parts are
  beside which alone (`Rows`' `beside`: stitches within 1.6 mm of each
  other, and how near) it tells how many cuts an order of the parts
  still to sew must have (`cuts_yet`: built backwards from each of up
  to 16 last parts, a part put before another where the needle gets
  from its end to under rows still to come and so to the other,
  `gets_to`). Going forwards it takes the nearest part, from either
  end, of those that leave no more cuts to come than must be, and
  looks for the way to it; a part no way is found to is passed over
  for the next nearest, and where there's none the thread is cut
  before the part. The first order gone through to its end is kept
  unless one with fewer cuts is found within a count of steps and of
  ways looked for (20 and 3 for each part, of each). No cut is made
  that would leave a length of thread too short to hold, a part of a
  stitch or two cut off from the rest (`too_short`: fewer than 4
  stitches or under 2 mm, the checks' figures for a run too short, a
  part's stitches counted as the planner sews them, `size`: a needle
  point nearer the last than the design's shortest stitch is left out);
  where every order found would make one, `tour` answers nothing and
  the usual order is kept, its thread in sight as it was.
- **The way.** `Search::way`: straight across where nothing of that
  shows; otherwise from square to square of the rows still to come,
  at each the place on a stitch nearest its middle, the shortest way
  that shows least (a millimetre in sight costs as 20 mm of going
  round, a square at the rim of the stitches 2 mm, so the thread keeps
  a square in from a hole's edge), no longer than 240 mm
  (`FURTHEST`, four times as far as thread is carried elsewhere: the
  other choice is a cut in the middle of one fill). Its corners are
  cut where no more shows for it and the short cut stays inside the
  stitches; then what's in sight along it is measured exactly, and a
  way that shows more than 1 mm is no way. It's sewn as travel, a
  needle point at each corner and running stitches between, and stops
  short of the part's first needle point by a little more than the
  design's shortest stitch (`short_of`), so that point is sewn where
  it was.
- **In the planner.** `Builder::object` asks `Rows::of` once for the
  object and `tour` for each group, where no order is said by hand;
  with an answer, it takes the parts in that order, each turned as it
  says, with its way (or none: then what's done where there's no way,
  the thread sewn over a fill where the design asks and cut
  otherwise). `plan::travel` isn't changed.

What it comes to, `tests/carried.rs`, which measures the thread in
sight of 36 fills in parts (holes, rings, a waist, a U, a comb, an L,
letters, at several angles, with and without underlay, in the fill's
several kinds) by the stitches sewn before and after each stretch, and
not by the planner's own count: none has more than 1 mm in sight on
one way, where 32 had, up to 46.9 mm; 33 of them have none at all.
The thread is cut no more often than it was but in one: the B of
30 mm lettering, of whose seven parts no order was found that leads
to every one out of sight, is cut once where it wasn't cut. A fill of
100 by 100 mm with nine holes at 30° keeps its one cut and has 6.6 mm
in sight in all, in bits of a way under 1 mm, where it had 143.5. The
ways are longer, going round:
that fill carries 953 mm of thread under its rows where it carried
504, and is 42,047 mm of thread for 41,596; the rectangle with one
hole carries 62.5 mm for 80.6 and is 5,267 mm for 5,285.

Of the eight designs in `designs/`, seven are sewn otherwise for it
(their stitch counts in `designs/index.json` are 2 to 37 more), with
no more cuts in any and fewer in four: the star badge had 104.1 mm of
carried thread in sight and has 0.2, the sun and cloud 72.2 and none,
the hello label 68.7 and 3.3 with 5 cuts where it had 10, the monstera
59.2 and 0.2, the butterfly 38.2 and 0.9, the daisy 31.1 and 2.1, the
heart patch 18.9 and 0.7; the cat is as it was.

A group of more than 32 parts (`MOST_PARTS`) isn't put in an order: it
is sewn the nearest part next, as it was. The looking takes many times
as long with each part more, 45 ms for 28 parts and over a second for
60, and a line of lettering in fill is that many, a few to a letter;
before the limit one line of 20 mm lettering took 7 to 14 s to plan
(`tests/carried.rs`'s
`a_line_of_lettering_in_fill_is_planned_in_no_time_to_speak_of`). The
letters of a line are apart from one another, and each could be put in
an order by itself: not done.

What's chosen doesn't turn on the last digit of a sum. Rows are a round
figure apart and thread is looked at at even steps, so two ways under
the rows often cost the same, a place asked about is often just as far
from a row as a limit says, and a square's middle lies between two
rows: which is taken then was decided by the last digit of a length,
and that digit isn't the same on every computer (a sine isn't, on
Windows and on a Mac). So a way's cost is counted in whole millionths
of a millimetre (`units`), of two that cost the same the one through
the earlier square is taken, a length within a millionth of a
micrometre of a limit is on it (`HAIR`), and of two places as near as
each other the first is taken (`NEARER`). `tests/carried.rs`'s
`a_fill_turned_a_whole_turn_more_is_sewn_the_same` sews each of the
catalog's designs with its fills' rows a whole turn more, one, two and
one less, which changes nothing but those digits: before this six of
the eight were sewn otherwise, up to 62 mm apart, and GitHub's Windows
worked out other stitches for the designs' index than the Mac and
Linux. (With five turns more the label's underlay is sewn in another
order: by the planner's own nearest part next, which is as it was.)

## A design planned again

An app plans its design again at every change to it. `plan::planned`
plans every object each time; `plan::planned_with` (since 0.4.1) is
handed a `plan::Memory` that the app keeps beside its design, and
plans only what the change touches. The plan it gives is the one
`planned` gives, to a needle point, with the same parts and notes
(`tests/remembered.rs` holds it to that through the changes a person
makes).

The planner goes object by object, each sewn on to what's sewn
already, and only ever adds to it: needle points to the length of
thread being sewn, more lengths, more threads. What an object adds is
told by the object itself, the cloth it's left to cover once what's
sewn over it is taken away, what holds for the whole design (its
settings, its fabric, its cloth's color), and how the sewing stands
when the needle comes to it (`Stands`): where the needle is, which
thread is being sewn, what the object before asked of the thread (a
cut, a stop, a way to the next), and the last needle point sewn and
whose it is. `Memory` keeps, by object, what each added (`Came`) with
all of that as it was; where it's all as it was again, what was added
then is added again and nothing is worked out. So the object that's
changed is planned again, and the one sewn after it where the needle
now comes to it from somewhere else; that one mostly ends where it
did, and the rest are taken as they were. Not always: an object's
parts are sewn the nearest first, so one the needle comes to from
somewhere else may end somewhere else too, and then the one after it
is planned again, and so on: at the worst everything sewn after the
change, which is what it all cost before. What's sewn before the
change is never planned again. What an object came to is
kept for twelve plannings after it was last what the design had, and
eight ways at the most of each object, so that what Undo brings back,
and what's passed while something is dragged, are still there.

Nothing is kept of a design that sews thread across gaps where it
blends in or over the fills there already (`Settings::blend`,
`Settings::sew_over_fill`): what an object comes to there is told by
every object sewn before it, and such a design is planned whole each
time. Nor of a photo, sewn from one of the design's pictures.

With eight lines of lettering 12 mm tall in a system's Arial ("Feliz
Aniversário"), moving the third or setting its stitches further apart
planned one to three of them at each of 32 steps tried: 29 ms where
the whole took 115 in satin, 10 ms where it took 40 in fill (built for
release, on an M2 Pro). Eight short lines in Fredoka ("Feliz") with
the third's stitches set further apart had the six from it on planned
again.

## Machines

`machines` is the machines a design can be made for. A `Machine` is who
makes it, the name it's sold under, its hoops' sewing fields (the usual
one first), the machine file it reads (None, where the engine doesn't
write what it reads), where it asks for one, the shortest stitch it
sews, where it's known, how a file reaches it from a computer
beyond a stick carried to it (`Link`: over Brother's Wireless LAN, or
on its USB cable, where it shows as a drive), and, where it's said,
how fast it sews at its fastest (`speed`, stitches a minute). The
engine only says which link; the sending is the app's. It only says
the speed too: nothing sews or plays by it yet. `all()` is every machine, a maker's
together; `brands()` the
makers; `find(id)` one by what it goes by. The list is
`src/machines/profiles.json`, kept whole and as it came, under the
Apache License beside it; the engine reads those facts from it and
nothing else it says. The machines that list hasn't are Broidy's own,
in `src/machines/more.json`, written the same way with where what's
said of each is from: each comes after the last of its maker's in the
list, and one that goes by what a machine of the list does is left
out. A machine is added by adding an entry there.

A design keeps the machine it's made for by what it goes by
(`Design::machine`, in its file only when one is chosen).
`Design::set_machine` gives it the machine's usual hoop (a design with
objects keeps its hoop where the machine has one that size) and the
machine's shortest stitch, and moves nothing. What a machine can't do
beyond that (its longest stitch, whether it cuts) isn't here.

## Photo

A photo is an object like any other. Its path is the picture's frame
(four corners from the picture's top left, clockwise), its picture is
kept in the design (`Design::images`), and its stitches are made anew at
the frame's size every time the design is planned. Moving, turning,
stretching or flipping the frame moves the picture with it. A path made
some other shape has the picture upright over the whole of it and sews
what's inside.

- **Flash** (`stitch::photo::flash`): parallel rows. Where the picture
  is dark a row is a satin as wide as the rows are apart; as it lightens
  the satin narrows, then opens into a looser zigzag, then becomes a
  running stitch. Rows are joined along the picture's edge into one line.
- **Reef** (`stitch::photo::reef`): one line of running stitch that
  wanders over the picture and never crosses itself. Points are
  scattered closer where the picture is darker, joined into a tree, and
  the line is the walk round that tree.
- **Background removal**: `PhotoStitch::background` leaves bare what's
  see-through in the picture or, when nothing is, the plain surround its
  edges are in. Each separate piece of the subject is its own line.
- **The subject cut out** (since 0.3.16): where a picture's ground isn't
  plain, an app finds its subject with a segmentation model (or the
  system's own way) and the engine does the rest, with no file read and
  nothing downloaded (`raster::matte`): `model_input` makes the picture
  what the model is given (square, each color less its mean and over
  its deviation), `Matte::from_logits` makes its answer a matte read
  between its cells at any size, `Matte::cleaned` evens its edge out
  for sewing (a majority of each place's neighbours, specks and
  pinholes dropped) and `Raster::cut_out` leaves all but the subject
  see-through. The cut-out is the photo's picture (as a PNG,
  `Raster::png`), so the background removal above leaves it bare; and
  it's what `model::trace` makes shapes of, with `Trace::ground` on,
  since what isn't the subject is see-through already. Running the
  model is the app's (the desktop's `subject`, with tract).

An `Image` reads its file once, on first use, and a copy of the design
shares what was read. Tones for the last few sizes and the last Reef
lines are kept with it, so replanning an unchanged photo is quick.

## Files beside the machine's

**A file from elsewhere, mended.** `formats::mend` reads a machine
file's `Stream` as stretches of stitches and puts right what breaks
thread and needles, without planning anything again: stitches no longer
than a tenth of a millimetre are taken out, stitches longer than
12.1 mm are sewn in parts of 7 mm or less, the thread is cut where it's
carried more than 3 mm without sewing, and it's tied where it starts
and before it's cut, if it isn't already (a tie is found by the needle
coming back to where it's been). A stop for the thread that's already
on is counted, and taken out only when asked: it may be an appliqué's
pause. `mend::faults` counts all of that with nothing changed. A file
the engine wrote has nothing to mend, and comes back as it was.

**An EXP's thread list.** An EXP says nothing of its threads: a BERNINA
reads them from the `.inf` of its name beside it (`formats::inf`), which
Export writes with every EXP. `io::open_machine_file_with` takes it as
`Beside::threads`: each part of the EXP in the list's color, in order,
and the spool the list names it as; a part it doesn't list is in the
stand-ins, and so is all of it where the list can't be read. The engine
reads no file: `io::thread_lists_beside` says where the list may be
(`Name.inf` as Export writes it, then in the capitals a machine's stick
has, `Name.INF` and `Name.Inf`; beside any other file, nowhere), and the
app reads the first of them there is. The desktop does wherever a
machine file opens, an agent's `open_design` among them, and the MCP
server's `import_design` does too (since 0.3.16), so an EXP comes in in
the same threads either way.

**The plan as a file.** `formats::write_plan` keeps a `StitchPlan`
whole (every point as planned, whose stitches they are, which are
underlay, the spools, the planner's notes), where a machine file keeps
tenths of a millimetre and no more than needle and thread. `read_plan`
believes no count that the bytes left couldn't hold.

**Coloreel's CSE.** `io::read_cse` opens the design file of a unit that
colors a white thread as it's sewn: a zip of a DST, a palette of colors
measured in CIELAB under D50 light, and for each thread which color
each stretch of its stitches is. Each stretch of one color becomes a
thread of its own, going on from where the last ended; a gradient is
the color half way along it and stripes are their longest, and the
reader says so.

**Zeng Hsing's ZHS.** `formats::read_zhs` reads the file of the machines
Zeng Hsing makes, sold under other makers' names (the Necchi Logica
NCH01AX takes it), as pyembroidery's reader lays it out: a header that
says where the stitches and the threads are, the threads' colors and
the words naming each (its chart, name and number, kept as the block's
spool), and three bytes a record, a move woven bit by bit through two
of them. It's opened as any machine file is (`io::open_machine_file`,
since 0.3.16) and isn't a `Format`, so nothing that lists what's
written (Export, Send to Machine, a machine's file) has it. There's no
cut in it that's known: a move ends a stretch of stitches, as in a DST.
A file that stops before its end record is cut short (see below).

**A VP3 of several designs.** A VP3 says in its header (the last of
five bytes after its stitch count, where pyembroidery's writer puts
the number of designs) how many design blocks follow, each with its own
middle, threads and stitches; Husqvarna Viking and Pfaff software can
keep several in one file. Since 0.3.16 every one is read
(`vp3::read_designs`): one after another in the file's order, each
thread placed from its own design's middle, all from the first thread's
start as one design's threads always were, so the designs are where the
file has them among each other, with a change of thread between them as
a machine sews them. A file of one design, which nearly every file is,
reads exactly as before (a file saying none is read as one, as it was).
Each later design is looked for where the one before says it ends; the
file's own block, which says how long the file is, settles what the
count can't: where it ends there, the file is whole, however many
designs it said; where it ends before, it's cut short. What's there and
isn't a design's block isn't read; a later design that can't be read (a
block longer than the file, its needle over a metre away) is left out
with what follows, the designs before it kept, and that's said as a
file cut short. `io::open_machine_file` puts each design of a file of
several in a group of its own, `"Design 1"`, `"Design 2"`…, by its
number among those with stitches (`io::DESIGN_WORD`), and hands the
groups on as `Opened::designs`, for an app to call them in its own
language (the desktop does); a file of one has no group, as before.
`Stream::to_plan_threaded` says which thread each of a plan's blocks is
sewn in, so a design's objects are its threads' runs. The engine writes
one design to a VP3 still.

**A thread's spool in a VP3 and a PES.** A VP3's thread block says
what the thread is in three texts after its color, each two bytes of
length and then its bytes: its catalog number, its description and its
maker (the layout pyembroidery reads and writes). Since 0.3.16 they're
read as the thread's spool, its number, name and chart
(`formats::read`, `io::open_machine_file`), every design's threads of a
file of several too, and a plan's spools are written there
(`formats::write`; `Stream::from_plan_spooled` says the spool of each
of the stream's threads): a thread of no spool is written as it always
was, no number, its color's code (`#ed171f`) as its description, no
maker, so a design with no spools is the same file byte for byte, and a
description that's a color's code is read as no name. A PES of version
5 or later lists its threads in its first part, each with a text of a
byte's length for its catalog number, then its color and five bytes,
then its description, its maker and the maker's chart; they're read as
the spool's number, name and chart, the maker and the chart in one
("Madeira" and "Rayon 40": "Madeira Rayon 40", the maker said once
where the chart's name starts with it), each going with the parts its
color goes with (`pec::read_block_listed` says which of the list each
thread is). The engine writes a PES as version 1 still, which lists no
threads: what Brother's machines are sent. A thread's words are read as
UTF-8 where they're that (what the engine and pyembroidery write) and
otherwise in Windows' western code page (1252), with bytes of nothing
and other controls left out (`formats::words_of`): no text can be
refused or panic, and one cut short is a thread cut short. A text too
long for its length (65,535 bytes) is written cut at the last whole
letter that fits.

**A file cut short.** A machine file that stops before it should (a
download that didn't finish, a stick pulled out while it was written)
is read as far as it goes, since 0.3.16: every whole record before it
stops, and nothing for what's missing. A stitch or a change of thread
the file stops in the middle of is left out, as is a block's header;
the threads are those it got to. `Stream::cut_short` says so, and
`io::open_machine_file` hands it on as `Opened::cut_short` beside the
design, for the app to say (the desktop's notice, Send to Machine's
list, an agent's `left_out`). What "before it should" is, each format
says: a DST, a JEF, a PEC (and so a PES), a PEN and a ZHS have an end
mark, and a file without it is cut short; a VP3's blocks say how long
they are, and one longer than what's left is cut short; an EXP has no
end, and is known to be cut short only where it stops part way through
a record. A PEC's pictures come after its end, and a file cut there has
every stitch: it's whole. One that stops before anything in it can be
placed (in its header, its list of threads, or before its second
stitch) is refused as `Truncated`, as is a PES cut before its PEC
block, the first part being read for nothing but where that block is,
and a CSE whose archive is cut (its list of files is at its end; one
whose DST inside is cut short is read as that DST is). What isn't the
format, another's file renamed or anything else, is still refused and
not read as a few stitches: a DST is told by its header's "LA:", a PEN
by the marks only a PEN's records have (the end may be on its last
move, as Respira's encoder puts it), a ZHS without its end only where
each of its records is of a kind a ZHS has; an EXP, which has nothing
to tell it by, reads anything as stitches, as it always has.
`formats::testing` cuts each format's file at every byte and checks
what's read is the needle points before the cut, never more.

**Pages.** The `worksheet` is for a paper size (`Paper`: A4 or Letter)
and says who the piece is for (`Job`: client, order, date, notes).
`io::proof` is the page shown to them before it's sewn: the picture,
its size and its threads, nothing of the sewing, and a line to sign.
`io::worksheet_pdf` is the worksheet as a PDF, ready to print as it
is: what the HTML says, on pages of the sheet's paper, the threads
going on to as many more as they need with their heading again on
each, and the picture drawn as lines, not as dots. The engine writes
the PDF itself (`io::pdf`, its own and small): words in the faces every
reader has (Helvetica, nothing kept in the file, so a letter western
Europe's alphabets haven't is a question mark), boxes, lines and
stitches, each page packed, and the same pages always the same bytes.

`io::template` is the placement template, one page at actual size to
lay on the cloth: the design, a line round it to cut along, a cross
and rulers. With the contour, the line is the design's silhouette grown
by the margin, and only what can be cut is drawn (since 0.3.16): the
outer ring of each piece that isn't in a hole of another, so neither a
hole nor an island in it has a line. Where the design doesn't fit the
paper, `NoSheet::TooBig` carries what would (`Instead`): the widest
narrower margin in steps of `Template::STEP`, found by halving the steps
with the line worked out again at each (the room it takes only grows
with the margin), else the other paper at that margin or a narrower
one, else how many pages of the paper it takes (`Instead::Pages`),
else, past `Tiles::MOST` (100), neither.

Asked with `Template::pages` at `Pages::Several` (since 0.3.16), a
design larger than either paper at any margin is laid out whole, on a
page as large as it needs, with both rulers and no words at its foot,
and `Sheet::tiles` has the pages it's printed on: a grid from its top
left, each page printing `Tiles::window` of it (the paper less 10 mm
round and a 12 mm strip at the top for the page's own words) and going
`Tiles::OVERLAP` (10 mm) over the next, upright or turned whichever
prints fewer. A page whose own part (what it shows less the strip the
page before it has too, so the own parts cover the sheet once) has
none of the outline or the cross (an edge of a ring crossing it, or it
inside a ring, the design being inside its line) is left out, its
place in the grid kept. `Sheet::pdf` writes each page printed: its
part of the sheet clipped and moved into its window (`Pdf::clipped`,
`Pdf::unclipped`), with what's drawn of the design kept to its part
(`Pdf::stitches_within`, the worksheet's bytes as they were), then its
name, the design's, which page it is, how they're put together, a map
of the grid, a solid line where it's laid on the page before it and a
dotted one, named, where the page after it is laid. The same sheet and
pages always the same bytes.

**Thread as wide as it lies.** Every picture of a plan's stitches draws
each thread `plan::THREAD_WIDTH` wide (0.4 mm), how wide a thread lies
on the cloth: `io::plan_to_svg`, the worksheet's and the proof's
picture, the PDF's, and the placement template's in color. The desktop
app's work area and its pictures of a design draw thread that wide
too, and so does the picture an agent is shown (`preview` in the MCP
server, drawn from `plan_to_svg`), so the cloth an agent sees between a
fill's rows is the cloth the person sees there (since 0.3.16: the
pictures drew it 0.3 mm wide before, and showed more cloth). The
template's silhouette in black and white is its own: each stitch taken
0.6 mm wide, a grey shape that reads as one.

**Everything at once.** `io::bundle` makes a design's files together:
its machine file in each maker's format (the thread list beside the
EXP), the pages (the worksheet as a PDF too), a picture, optionally
the plan, and a `README.txt`
that says whose machines read which and lists the threads in the order
they go on. A format that can't hold the design is left out, the others
written all the same, and the note says which and why. Files are named for the design in plain letters, digits and
hyphens. `io::zip::zip` makes them one archive (stored as they are, and
the same bytes every time: no file says when it was made), and `unzip`
reads an archive back, deflated files too.

## What's checked

`checks::check` reads a design and its plan and says what's wrong, the
most serious first. Each `Issue` is a `Problem` with how serious it is
(an error stops the piece being sewn, a warning may sew badly, a note is
worth a look), the object it's about and where on the cloth.

- Of the whole piece: outside the hoop, or off to one side of it by
  more than a tenth of its shorter side; more threads than a file can
  name.
- Of the stitches: one longer than machines sew; a run too short to
  hold; too much thread on one place; many needle holes in a row in all
  but the same place (a knot).
- Of an object: a satin narrower than `Settings::narrow_satin` or wider
  than is sewn unsplit; a fill too small to hold a row, or narrow enough
  to be better as satin (its columns are found as a satin's are, and
  the widest is measured); lettering whose capitals are under 4 mm; a
  motif too small to make out; a part of a shape filled with yarn that's
  too small to hold a line of it.
- Between objects: a sliver of cloth under a millimetre wide left
  between two fills that run side by side; thread sewn across the open
  where it shows.

Thread shows where it's sewn from one place to another (the plan's
`Travel` layer) and nothing hides it: neither stitches sewn after it
over the same square millimetre, nor stitches of its own color under
it. The check goes back through the plan from the last stitch, counting
what's been sewn over each square since, so each stretch of travel
meets exactly what comes after it.

`checks::density_map` gives the thread on each square millimetre as a
`DensityMap`, for a picture of where a design is heavy; `heaviest` is
its worst square. A map is no wider or taller than `WIDEST_MAP`
(600 mm, more than any hoop): a plan that reaches further, by a
stitch gone astray far from the rest, is mapped that far across round
the place half its needle points are either side of, and the thread
outside isn't counted. `density_map_fine` is the same in squares a quarter
of a millimetre across (`FINE`), each with the thread in the square
millimetre round its middle: measured as the coarse map is, at four
times as many places each way, so the heaviest square millimetre is
found wherever it lies and not only on the whole millimetres. That's
the map the check for dense stitching reads, and the one shown:
`smoothed` reads it between its squares' middles, `density_color` is
the color each amount is shown in (`DENSITY_RAMP`: one warm hue that
only gets darker, up to `DENSE`), and `densest_object` says whose a
heavy place is.

## A design made simpler, and a swatch

`Design::simplify` (`model::simplify`) does to a whole design what's
asked of it in a `Simplify`, and says in a `Simplified` how much of each
there was:

- **Fewer threads**: while there are more than asked, the two that look
  most alike (`threads::difference`) become one, the one more cloth is
  sewn in. A satin's other threads and a tartan's stripes change with
  the rest.
- **Nothing too small**: objects neither as wide nor as tall as a size
  are taken out.
- **Lines joined**: lines in the same thread, sewn alike, whose ends are
  within a distance become one line.
- **Shapes united**: shapes in the same thread that touch or overlap
  become one, where they're sewn alike in every way (`Unite::Alike`) or
  in the same kind of stitch (`Unite::SameThread`, the later one saying
  how). Satin is left: two columns made one shape sew worse than apart.
- **Groups**: each thread's loose objects go in a group named after it.

Joining and uniting bring two objects to one place in the sewing order,
so they're not done where an object in another thread, sewn between the
two, lies where the one that moves does: it would change which is on
top. Hidden and locked objects are left alone, and so are those whose
stitches were set by hand.

`Design::swatch(fabric)` (`model::swatch`) is a small design to sew on
a scrap of the cloth first: satin columns from 1.5 to 7 mm, running
stitches of three lengths and a bean stitch, a fill at each of four
angles, a square and a disc 20 mm across with a line sewn round where
they're drawn, and a ring of satin. Nothing in it sets a spacing or a
length of its own, so what's sewn is what the cloth's preset comes to;
measured, the square and the disc say how much the cloth draws in.

## Pictures to draw over, and pictures made shapes

`Design::add_reference` lays a picture on the page: a `Reference` in
`Design::references`, under everything that's sewn and never sewn
itself. It says which of the design's pictures it is, where it lies (a
`Transform` that takes the picture, as a square of one by one, to the
page: so it's moved, turned, stretched and flipped like anything else),
how strongly it shows, whether it's hidden or locked, how far it's
been turned (kept as it's transformed, as an object's angle is), and
what it's called, once it's called something other than its file's name
(`Design::reference_name`, `rename_reference`). `duplicate_reference`
lays another of it right over it, and `reorder_reference` lays it over
or under the other references; `reference_to_pick` is the one a click
picks (the topmost that's shown and isn't locked). References are
turned, turned over, centred in the hoop and sized to it with objects,
as one thing (`turn_with`, `flip_with`, `center_in_hoop_with`,
`fit_in_hoop_with`, `angle_with`), and
copied with them (`reference_copies`). Its file is
kept once in `Design::images`, where a photo's is, and
`drop_unused_images` keeps it while either needs it. In the design's
SVG it's drawn first, as faint as it's shown. Fitting or centring the
whole design in the hoop takes the references along, so what was drawn
over a picture stays over it.

`model::trace` makes a picture shapes to sew (`Design::trace_reference`
does it to a reference, where it lies, and groups what it makes). The
picture's regions and their outlines are found by VectorCraft's Image
Trace (`vendor/vectorcraft-trace`: other people's code, see Other
people's work). What's made of them for sewing is the engine's own:

1. **Regions**: flat art (a logo, a drawing) is traced by its own
   colors, at most ten: its edges placed to a fraction of a pixel, its
   corners put back, a straight run a line and a round one a circle.
   Anything else (a photograph, a painting) is traced in as many colors
   as `Trace::threads`. A region under `Trace::smallest` is left to
   what's round it. A picture of more than 16 million pixels is looked
   at coarser, and so is one whose pixels are under a tenth of a
   millimetre across where it lies: finer than a needle sews, and only
   longer to look at.
2. **Threads**: each color is a thread. Two nearer each other than a
   thread could tell apart (CIE L\*a\*b\*) are one, never white with
   what isn't; and the nearest two are made one until there are no more
   than `Trace::threads` (and one more for the ground, where that's
   left as cloth). A thread's regions that touch are one area.
3. **Ground**: the thread most of the picture's edge is, where it
   reaches the edge, is left as cloth unless `Trace::ground` asks for
   it, whatever its color. The same color shut inside a shape is sewn.
   What's see-through is nothing to sew, so a picture cut out to its
   subject (see Photo) is traced with the ground asked for: its subject
   is kept whole, even where it reaches the edge.
   The ground left as cloth isn't one of `Trace::threads`: where there
   was none to leave, or its color is sewn inside a shape, the nearest
   two threads are made one again.
4. **Lines**: an area nowhere wider than `Trace::lines` is a satin
   column (`SatinColumn::Auto`), unless it's a dot, which is filled.
   One under `trace::RUN` wide (0.8 mm) is a running stitch down its
   middle, which `stitch::columns` finds. A narrow part that runs 4 mm
   or more off a wider area is a running stitch of its own, and the
   area's points and corners stay its own. With no lines asked for (0),
   what's too thin to fill is left out.
5. **Order and overlap**: what's filled is sewn first, the largest
   area first, then the columns, then the lines: an object for each
   thread of each. Each fill runs `Trace::overlap` under what's sewn
   after it, so no cloth shows between two threads. The outlines are
   fitted in curves again (`geom::Fit`), within a twentieth of a
   millimetre of where the tracer drew them.

`model::line_trace` (since 0.3.16) makes a picture lines alone
(`trace_lines`, with a `LineTrace`): line art sewn down the middles of
its strokes, or a photo along the borders between its colors. It's the
engine's own, start to end, and pure: pixels in, objects out.

1. **Cells**: the picture is looked at in cells half its pixels across,
   from a tenth to a fifth of a millimetre where it lies, and coarser
   past four million of them (`raster::strands::Cells`). With
   `LineTrace::bare`, the ground is taken away first: all that's the
   color round the picture's edge, wherever it is (the paper inside a
   ring drawn on it as well as outside it), with the blend where it meets
   something lighter (as dark as a stroke, maybe, and none); what's
   darker than the ground beside it is a stroke's own edge, and kept.
2. **What makes a line**: of `LineSource::Drawn`, what's darker than
   `threshold`, specks under a tenth of a square millimetre left out
   and pinholes filled; of `LineSource::Edges`, where the color changes
   most sharply across a border (as the eye tells colors apart, and how
   solid it is: a cut-out's outline is a border), once the picture's
   blurred by half a millimetre down to 0.15 as `detail` asks for
   fainter borders, each border a cell wide, as far as it goes on
   fading.
3. **Thinning**: what's marked is thinned a layer at a time from each
   side to lines a cell wide down its middle, never broken and never
   closed up, and read as chains from where lines end or meet to the
   next (`strands::thinned`, `strands::chains`); how far each cell is
   from the stroke's side (`strands::distances`, as the crow flies)
   says how wide the stroke is there.
4. **The web**: meetings nearer each other than they're wide are one
   (two strokes that cross thin to two meetings a hair apart); a spur
   that reaches less than `shortest` past the strokes it grows from is
   taken away (a square end leaves one to each corner), over and over,
   and so is a piece of lines shorter than that all told (or than the
   2 mm a run must be).
5. **Runs**: the web is walked from the end of a line nearest where the
   needle is, on through each meeting along the strand that goes on
   straightest, till there's no way on; then from the nearest end left,
   every line of one piece before the next. Inside a meeting the cells
   say nothing of where lines go, so a run goes straight across.
6. **Shaping**: a drawn line goes on to the end of its stroke (a satin
   half that, its square end in the round one), and a satin that ends
   where it meets another goes into that one's column by 0.3 mm. Each
   run is smoothed (each place averaged along it, 0.15 to 1.65 mm as
   `smoothness` asks), its ends kept, and fitted in curves. A running
   or bean stitch's run under 2 mm is sewn there and back along the run
   it meets; one that meets none is left out.
7. **Objects**: one an object, in the order they're sewn, all in
   `LineTrace::thread`: a running stitch or a bean stitch (three
   passes) as long as `length`, shorter where a run would have fewer
   than four; or a satin down the line, as wide as the stroke (from
   1 mm to `satin`) or, along a border, as wide as `satin`.

## Ready shapes, and shapes found in a file

`shapes::ready()` is the shapes an app offers to draw with: 16 worked
out here (circle, star, heart, arrow...), 23 drawn by hand that go by a
name, and 80 more, most of them numbered in families (stars, flowers,
badges, labels, blobs, abstract), each a
`Shape` with an id that doesn't change, a title, its `Group`, and its
outline in a box of one by one about its middle. `Shape::path` gives it
at a size and a place; `outline_kept` and `outline_from` write an
outline as text and read it back, for shapes an app keeps of its user's
own.

Those come from files: `shapes::in_drawing` (an SVG) and
`shapes::in_picture` (pixels) give the shapes in one, each the way round
the outside of something drawn apart from the rest. In a drawing that's
the edge of what its paint covers (fills, and lines as wide as they're
drawn), white counting as paint only where there's nothing else; in a
picture, of what's dark or colored on white or on nothing, followed
through the pixels. Holes aren't kept, nor anything inside another
shape, nor specks (less than about a hundredth of the largest). They
come in reading order, each thinned to the points it needs, at most 60
from one file.

## Testing

`cargo test` runs the unit tests that sit beside each module, and the
example in the crate's documentation. Every format is tested by writing
a plan and reading it back; photo stitching is tested by sewing known
tones and measuring the thread; the color difference is checked against
its published test data; the BMP and GIF readers against files other
programs wrote.

## Other people's work

`CREDITS.md`, at the repository's root, lists what the engine learned or
took from other projects, and under what license.

One part of it is other people's code kept as it came: VectorCraft's
Image Trace and its geometry (`vendor/vectorcraft-trace`,
`vendor/vectorcraft-geom`), which `model::trace` calls. `vendor/README.md`
says which commit they're from and what differs. They're built with the
engine and aren't in the workspace: `cargo fmt`, `cargo clippy` and
`cargo test --workspace` leave them alone.

## Not here yet

- Sending to a machine (Bluetooth, Wi-Fi, USB). It needs radio and
  network libraries the engine shouldn't carry, and machines to try it
  on: it belongs in a crate of its own beside this one. What a Skitch is
  sent (`Format::Pen`) is already written here.
- A design or a plan as a picture in pixels (PNG): what's drawn is SVG,
  and making pixels of it needs a renderer the engine doesn't carry.
- WebP and TIFF pictures: an app that can read one hands its pixels
  over (`Raster::from_rgba`).
- What each make of machine can and can't do beyond its hoops, its
  file and its shortest stitch (its longest stitch, whether it cuts):
  `formats::mend` takes the limits it's given.
- Thread carried from one part of an object to the next under a fill
  that's still to be sewn over the way: the planner carries thread
  under an object's own stitches only.

