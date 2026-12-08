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
- **Its own file.** A design is saved as JSON (`"broidy": 1` is the file
  version). Paths are SVG path data, points are `[x, y]`, colors are
  `"#rrggbb"`, and a photo's picture is the image file as base64.

## Layers

Each layer stands on the ones above it in this table and knows nothing
of the ones below.

| Layer     | What it holds                                                                 |
|-----------|-------------------------------------------------------------------------------|
| `geom`    | `Point`, `Transform`, `Rect`, `Path` (lines and Béziers, SVG path data in and out), polyline tools (measure, resample, offset, simplify), `Area` (polygons with holes: union, difference, intersection, offset, stroke, scanline spans) |
| `raster`  | `Raster` (PNG and JPEG read into pixels, EXIF orientation applied), `Picture` (a picture as stitches read it), `Tone` (how dark, at the size it's sewn), `Mask` (which of it is the subject) |
| `model`   | `Design`, `Object`, `Stitch` and each kind's settings, `Color`, `Fabric` and its presets, `Hoop`, `Lock`, `Settings`, `Image` |
| `stitch`  | One generator per kind: `running`, `satin`, `fill`, `contour`, `blanket`, `cross`, `applique`, `photo` (`flash`, `reef`) |
| `plan`    | `plan(&Design) -> StitchPlan`: resolves settings against the cloth, removes fill under fill, orders and joins pieces, hides travel under an object's own stitches, cuts where it can't, splits into threads and stops |
| `formats` | `Stream` (stitch, jump, trim, color change, end, in 0.1 mm), and DST, EXP, PES, PEC, JEF and VP3 written from it and read back to it |
| `checks`  | `check(&Design, &StitchPlan) -> Vec<Issue>`: hoop, long stitches, short runs, density, narrow or wide satin, tiny fills |
| `io`      | A machine file opened as a design of manual stitches; SVG pictures of a design and of a plan |

## From drawing to machine file

```
Design ──plan::plan──▶ StitchPlan ──Stream::from_plan──▶ Stream ──formats::write_stream──▶ bytes
  │                        │                               ▲
  │                        ├── checks::check ─▶ issues     └── formats::read_stream ◀── bytes
  │                        └── stats, steps (simulation)
  └── to_json / from_json (the design file)
```

1. **`Design`** holds objects in sewing order. An `Object` is a `Path`,
   a `Stitch` (kind and settings), a thread `Color`, and a few flags
   (`hidden`, `locked`, `trim_after`, `stop_after`).
2. **`plan::sew`** turns one object into `Group`s of `Piece`s. A piece is
   a run of needle points with a count of leading underlay and a note of
   how it may be entered (`Ends`: fixed, reversible, a ring, or with
   alternative starts).
3. **`plan::plan`** walks the objects in order. Within a group it takes
   the nearest piece next. Between pieces it sews straight across a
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
| `Run`      | Along the path: even stitches, corners kept, passes and bean repeats                    |
| `Satin`    | A column across a centerline of a given width, or between two drawn rails; center, edge and zigzag underlay chosen by width; pull compensation; short stitches inside bends; long stitches split |
| `Fill`     | Rows across an area at an angle, in sections that follow one another, staggered so needle holes don't line up; edge walk and cross-row underlay; pull compensation |
| `Contour`  | Rings of running stitch following the outline inward                                    |
| `Blanket`  | A line with a prong at every step                                                       |
| `Cross`    | A grid of crosses over an area                                                          |
| `Applique` | Placement line, stop, tack-down, stop, satin cover                                      |
| `Photo`    | A picture in one thread: Flash rows or a Reef line (below)                              |
| `Manual`   | The needle goes down at each point of the path                                          |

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
tones and measuring the thread.

## Not here yet

Listed so the gaps are known, not as a promise of order:

- SVG import, and lettering (fonts, text on a path)
- Satin columns found automatically from a filled shape
- More fills: guided, fading, motif, tartan, meander, ripple, spiral
- Start and end points chosen by hand; reordering to shorten travel
- Groups and layers in the design
- Thread charts by manufacturer
- More formats: PEN, INF, and a printable worksheet
- Sending to a machine (Bluetooth, Wi-Fi, USB)
