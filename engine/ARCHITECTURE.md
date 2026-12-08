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
| `raster`  | `Raster` (PNG and JPEG read into pixels, EXIF orientation applied), `Picture` (a picture as stitches read it), `Tone` (how dark, at the size it's sewn), `Mask` (which of it is the subject) |
| `model`   | `Design`, `Object`, `Stitch` and each kind's settings, `Color`, `Fabric` and its presets, `Hoop`, `Lock`, `Settings`, `Image`, `Lettering`, layers and groups (`arrange`); a line drawn by hand made into an object (`pen`), and the `Eraser` |
| `text`    | `Fonts` (the font files an app hands over) and lettering: words set in a font as an outline, and set again when they change |
| `stitch`  | One generator per kind: `running`, `satin`, `fill`, `contour`, `blanket`, `cross`, `applique`, `meander`, `motif`, `tartan`, `sashiko`, `border`, `photo` (`flash`, `reef`); `columns` finds the satin columns of a filled shape |
| `plan`    | `plan(&Design) -> StitchPlan`: resolves settings against the cloth, removes fill under fill, orders and joins pieces, hides travel under an object's own stitches, cuts where it can't, splits into threads and stops. `plan::order` betters the order objects are sewn in |
| `formats` | `Stream` (stitch, jump, trim, color change, end, in 0.1 mm), and DST, EXP, PES, PEC, JEF, VP3 and PEN written from it and read back to it; `inf`, the thread list that goes beside an EXP |
| `threads` | Makers' thread charts (Brother, Janome, Isacord, Sulky, Robison-Anton): the nearest thread to a color, by how different the eye finds them (CIEDE2000) |
| `checks`  | `check(&Design, &StitchPlan) -> Vec<Issue>`: hoop, long stitches, short runs, density, narrow or wide satin, tiny fills |
| `io`      | A machine file opened as a design of manual stitches; an SVG drawing brought in as objects (`svg`); SVG pictures of a design and of a plan; the printable `worksheet` |

## From drawing to machine file

```
Design ──plan::plan──▶ StitchPlan ──Stream::from_plan──▶ Stream ──formats::write_stream──▶ bytes
  │                        │                               ▲
  │                        ├── checks::check ─▶ issues     └── formats::read_stream ◀── bytes
  │                        └── stats, steps (simulation)
  └── io::design_to_svg / design_from_svg (the design's file)
```

1. **`Design`** holds objects in sewing order. An `Object` is a `Path`,
   a `Stitch` (kind and settings), a thread `Color`, a few flags
   (`hidden`, `locked`, `trim_after`, `stop_after`), and optionally the
   points its sewing is to `start` and `end` at.
2. **`plan::sew`** turns one object into `Group`s of `Piece`s. A piece is
   a run of needle points with a count of leading underlay and a note of
   how it may be entered (`Ends`: fixed, reversible, a ring, or with
   alternative starts).
3. **`plan::plan`** walks the objects in order. Within a group it takes
   the nearest piece next (the one nearest the object's `start` first,
   and the one that can end nearest its `end` last). Between pieces it sews straight across a
   short gap, runs hidden travel under the object's own cover when a
   route exists (`plan::travel`, a small graph inside the object's
   area), and otherwise ends the run, which becomes a cut. A change of
   thread or a stop starts a new `ColorBlock`.
4. **`StitchPlan`** is `ColorBlock`s of `Run`s of points, each run
   tagged with which object and layer its stitches came from. It answers
   `stats()`, `steps()` (for a simulator) and `object_stitches()`.
5. **`formats::Stream`** is the machine's view: absolute positions in
   0.1 mm with jumps, trims, color changes and ties, long moves split to
   what each format can carry. Each format module is a writer and a
   reader of that stream and nothing else.

## Kinds of stitch

| Kind       | Sews                                                                                   |
|------------|----------------------------------------------------------------------------------------|
| `Run`      | Along the path: even stitches, corners kept, passes and bean repeats; lines that touch can be joined into one length of thread |
| `Satin`    | A column across a centerline of a given width, between two drawn rails (with rungs across them where the stitches' lean is to be said), or along each stroke of a filled shape (below); plain, zigzag or S-stitch (each stitch across in three); stitches square across or leaning, spaced along the outside of a bend or evenly along its middle; center, edge and zigzag underlay chosen by width; pull compensation; short stitches inside bends; long stitches split |
| `Fill`     | Rows across an area at an angle, or following a guide line laid across it (an arc, a peak, a wave, a line bent by hand: each row is the line again, moved over sideways), in sections that follow one another, staggered so needle holes don't line up; edge walk and cross-row underlay; pull compensation; can fade to bare cloth across the shape |
| `Contour`  | Rings of running stitch following the outline inward, or the one spiral they make       |
| `Ripple`   | The same rings or spiral, open: lines a couple of millimetres apart                     |
| `Meander`  | One wandering line that never crosses itself, as quilting is sewn                       |
| `Motif`    | A small figure (wave, chevron, scallop, loop, steps, or one that was drawn) repeated in rows: as a grid, as bricks, or packed as hexagons, along rows or down columns, only whole copies inside the area |
| `Tartan`   | Stripes of several threads woven across each other: the one kind sewn in more than one thread |
| `Blanket`  | A line with a prong at every step                                                       |
| `Sashiko`  | One of ten traditional patterns (asanoha, uroko, kikko, igeta, sayagata, seigaiha, amime, shippo, yabane, tatewaku) drawn over an area in running stitch, as one thread per part of it |
| `Cross`    | A grid of crosses over an area                                                          |
| `Applique` | Placement line, stop, tack-down, stop, satin cover                                      |
| `Photo`    | A picture in one thread: Flash rows or a Reef line (below)                              |
| `Border`   | A dark line round an object (below): a hole in every corner, shorter stitches round a curve, the same holes on every pass |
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
tool does.

## The eraser

`Design::erase` rubs an `Eraser` (a disc, or a square that stays
upright) along a line over the design, or over the objects named. An
object that covers an area loses what's under it (`Area::difference`)
and is left as an outline of straight pieces, with a hole where the
eraser made one. An object sewn along a line is cut where the eraser
passed over the line (`Subpath::without`), and each piece keeps the
curves it had. An object left in more pieces than it was in becomes as
many objects, in its place in the sewing order, its layer and its
group. Lettering, photos and satins between rails are left as they are,
and so is what's hidden or locked.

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

## Lettering and SVG

The engine holds no fonts: an app adds font files to a `Fonts` and
passes it in. `text::object` sets a `Lettering` (words, font, size,
spacing, alignment) as an object whose path is the letters' outline;
the lettering stays on the object, so `text::reset` can set it again
when the words change.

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

A drawing's names can say how it's sewn (`io::names`): `leaf fill a=45
s=0.35` is a fill at 45° with rows 0.35 mm apart, a layer's settings
hold for what's in it, and `stroke.satin` is for the line round a shape
that's filled too. A drawing named so in Illustrator (whose escapes are
read) or Inkscape comes in sewn as it says: kinds and their main
settings, threads, the sewing order, cuts, stops and carried thread,
start and end places, a fill's guide and a motif's figure.

A design's own file is such a drawing (`io::design_to_svg`): each
object's outline on a page that's the hoop, named for how it's sewn.
Beside each name the object is kept whole (a `data-broidy` attribute on
its shape: everything but its outline, which is the shape), and on the
drawing itself the rest of the design: its cloth, settings, layers
and groups. A photo's picture is drawn once and shown over its frame,
so the drawing looks like the design in any program, and the picture
is read back from there. `io::design_from_svg` reads all that as the
design it was, lettering still words and photos still pictures,
outlines to the ten thousandth of a millimetre. A shape redrawn in
another program is the object's new outline; one renamed there is sewn
as its new name says and is otherwise the object it was; one added
there is a new object. A program that keeps only what it knows leaves
the drawing and its names, and then each object is what its name says:
lettering its outlines, a photo its frame.

## Layers, groups and order

Objects are kept in the order they're sewn. A **layer**
(`model::arrange`) is a named stretch of that order: all of a layer is
sewn before the layer above it, and hiding or locking a layer does so to
what's in it. A **group** is objects picked and moved as one; it says
nothing about when they're sewn. `plan::order` offers two better orders
without changing how the piece looks, since an object sewn over another
always stays after it: `fewest_threads` brings objects of one thread
together, `shortest_travel` has each object followed by the nearest.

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

An `Image` reads its file once, on first use, and a copy of the design
shares what was read. Tones for the last few sizes and the last Reef
lines are kept with it, so replanning an unchanged photo is quick.

## Testing

`cargo test` runs the unit tests that sit beside each module, and the
example in the crate's documentation. Every format is tested by writing
a plan and reading it back; photo stitching is tested by sewing known
tones and measuring the thread; the color difference is checked against
its published test data.

## Other people's work

`CREDITS.md`, at the repository's root, lists what the engine learned or
took from other projects, and under what license.

## Not here yet

- Sending to a machine (Bluetooth, Wi-Fi, USB). It needs radio and
  network libraries the engine shouldn't carry, and machines to try it
  on: it belongs in a crate of its own beside this one. What a Skitch is
  sent (`Format::Pen`) is already written here.
- Madeira's thread chart.
- Satin in several threads.
