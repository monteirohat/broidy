# Broidy for Mac, Windows and Linux: visual identity and UI direction

The desktop app is the same Broidy as the iPad app, but it isn't laid out
like it: on a desk it looks like the tool it is, with a menu, bars along the
window's edges and rulers round the work, and it carries the identity in what
those are made of: the mark, the colors, the type, the icons, the cloth and
thread, the words. This document sets down that identity, taken from the iPad
app (`broidy-app`, as of commit `eb56007`), and says how it carries over to a
desktop, where there's a mouse, a keyboard and a window in place of a pen,
fingers and a whole screen.

The app is in `desktop/` (the `broidy-desktop` crate), written in Rust with
egui, the same on all three systems.

It is a working document. Where building the desktop app shows something here
to be wrong or missing, change it here first. The decisions still open are
listed at the end.

Values are given as the iPad app has them (points, pt), and where a desktop
needs something different, a starting value in pixels (px) to tune against
screenshots.

## 1. What the app feels like

- **The cloth is the work.** The window is a table with the hoop on it. On
  the iPad everything else floats over it in small frosted bars and panels,
  away from the middle; on the desktop the bars keep to the window's edges.
- **One thing to do on an empty screen.** With no designs, the start screen
  shows a single call to make one, a little above the middle, where the eye
  rests.
- **Each button says what it is.** Bar and tool buttons have their name under
  their icon. Icon-only buttons have a tooltip.
- **The accent says which is chosen.** Blue marks the tool in hand, the
  view shown, the thing selected and the one button that goes ahead (New,
  Create, Export). Everything else is quiet grey. A round grey button closes;
  a word in blue adds.
- **Plain sewing words.** Thread, cloth, hoop, stitch, sew. Errors say what
  was found, why it matters and what to do.
- **A question is answered Yes or No.**
- **Nothing gets in the way of drawing.** The canvas never animates; what's
  drawn is sewn as it's drawn.

## 2. The mark

- **The capybara.** A capybara side-on, facing right, sewn in fill stitch:
  tan thread on navy cloth. No text, no border.
- **Colors:**

  | Part | Light | Dark icon |
  |---|---|---|
  | Cloth | `#1E3A66` | `#121A26` |
  | Thread | `#C9945F` | `#C9945F` |
  | Shade between the stitches | `#9A6A40` | `#8A5E38` |
  | Eye and nostril | `#1E1610` | `#120D09` |

- **Source.** The icon is drawn by `broidy-app/scripts/make-icon.swift`
  (outline points, stitch length 30, gap 12, rows 11.5 apart, 9 px thick,
  round ends, rows leaning −0.30 rad). The desktop icons (`.icns`, `.ico`,
  PNGs for Linux) are made from the same drawing, not redrawn.
- **In the app:**
  - Next to the name on the start screen: the capybara flat (no stitches) in
    `#C9945F` on a `#1E3A66` rounded square (corner 9), 36 × 36.
  - In About: the same, 72 × 72.
  - On the card of an empty design: the capybara alone in black at 18%,
    76 × 46.
- **The name** is plain text in the UI font, bold. There is no drawn wordmark.
- **The empty start screen's picture** is a zigzag stitch line, 34 turns,
  260 × 64, in the accent at 2.5 wide with round ends.

## 3. Color

### Accent

| Token | Light | Dark | Use |
|---|---|---|---|
| `accent` | `#2B6CC4` | `#8FB4EE` | Chosen tool and view, selection on the cloth, the button that goes ahead, links, the ruler's zero |
| `accent-wash` | accent at 16% | same | Behind a chosen bar button, zoom button or stitch tile |
| `accent-wash-soft` | accent at 14% | same | Behind a chosen layer row or export tile |
| `on-accent` | `#FFFFFF` | `#FFFFFF` | Text and icons on a solid accent fill |

The accent is the Blue of the Basic thread chart.

### Surfaces

The iPad app uses Apple's system colors; these are their values.

| Token | Light | Dark | Use |
|---|---|---|---|
| `window` | `#F2F2F7` | `#000000` | Start screen, gallery pages |
| `card` | `#FFFFFF` | `#1C1C1E` | Design cards, gallery tiles |
| `material` | frosted, see below | frosted | Bars, side panels, the export footer |
| `material-thick` | frosted, more opaque | | Popovers |
| `field` | `rgba(118,118,128,0.12)` | `rgba(118,118,128,0.24)` | Text fields, search |
| `quiet-fill` | text at 7% | | An unchosen chip, a round close button |
| `divider` | `rgba(60,60,67,0.29)` | `rgba(84,84,88,0.6)` | Lines between rows and inside bars |

**Frosted material.** Where the platform can blur what's behind a window
part, use a blur of about 30 px under white at 72% (dark: `#1E1E20` at 72%).
Where it can't, use solid `#F6F6F6` (dark: `#2A2A2C`). The desktop app can't
(egui has no blur), and its bars don't lie over the cloth anyway: they're the
solid color, with a `divider` line where they meet the work.

**On the desktop, in dark,** the gallery's page is `#1A1A1C` (the table's
dark) and its tiles `#242426`: black, as the iPad has it, is too stark on a
desk's screen.

### Text and icons

| Token | Light | Dark |
|---|---|---|
| `text` | `#000000` | `#FFFFFF` |
| `text-secondary` | `rgba(60,60,67,0.6)` | `rgba(235,235,245,0.6)` |
| `icon` (an icon not chosen) | text at 78% | text at 78% |
| disabled | 35% of the normal color | |

### Status

| Token | Light | Dark | Use |
|---|---|---|---|
| `error` | `#FF3B30` | `#FF453A` | Error issues, Delete, a failed server |
| `warning` | `#FF9500` | `#FF9F0A` | Warning issues |
| `success` | `#34C759` | `#30D158` | Server running, a tool call that worked |
| note | `text-secondary` | | Note issues |

### The canvas

| Token | Light | Dark | Use |
|---|---|---|---|
| `table` | `#E6E3DE` | `#1A1A1C` | Around the hoop |
| `hoop-edge` | `#8C8C8C` | same | The hoop's outline, 1.5 wide |
| hoop shadow | black 12%, blur 10, down 3 | same | |
| `ruler` | `#FBFBFA` at 94% | `#2B2B2E` at 94% | Ruler ground; ticks in `text-secondary` |
| jump stitch | `#595959` at 90%, 1.5 wide, dashed 5/4 | | Player, and wherever Jump stitches is on |
| needle | `#FF3C3C` | | Player's needle marker |
| angle guide | `#FFC83C`, black at 45% beneath | | Fill direction tool |
| eraser | `#464646` at 43% | | The eraser's stamp |

The cloth keeps its own color in dark mode; only the table and the
window's parts change.

**Cloths.** Natural is the default.

| Cloth | Color | Grid lines |
|---|---|---|
| Natural | `#FBF9F4` | black at 7% |
| White | `#FFFFFF` | black at 9% |
| Blue | `#D1E6F7` | black at 16% |
| Pink | `#FADBE6` | black at 16% |
| Green | `#D6EDDB` | black at 16% |
| Gray | `#C7C7C9` | black at 22% |
| Black | `#1C1C1F` | white at 24% |

For a cloth of the person's own color: if its luminance is under 0.45, the
grid is white at 24%. Otherwise it's black at 8% + (1 − luminance) × 65%,
between 8% and 30%. Over a fabric texture the grid's opacity is doubled (at
most 50%). The middle lines are the grid's color at 3.2 times its opacity.

**Threads.** The Basic chart, in this order. Navy is the thread a new design
starts with.

| Black | Gray | White | Red | Orange | Yellow | Green |
|---|---|---|---|---|---|---|
| `#1F1F1F` | `#8A8D91` | `#FAFAF7` | `#C8102E` | `#F28C28` | `#F6C324` | `#2E8B57` |

| Teal | Blue | Navy | Purple | Pink | Brown |
|---|---|---|---|---|---|
| `#148F8B` | `#2B6CC4` | `#1D2F5F` | `#7A3E9D` | `#E86A9A` | `#7B4A2B` |

A thread swatch has a black 18% edge. The makers' charts come from the engine.

## 4. Type

The iPad app uses the system font (SF Pro) in Apple's text styles. SF Pro may
only be used on Apple's systems, so the desktop app bundles **Inter** (SIL Open
Font License), the nearest to it, and is the same on all three systems. Code
is set in **JetBrains Mono** (SIL Open Font License). Only the lettering on the
cloth uses Broidy's own fonts (the 17 in `broidy-app/Broidy/Fonts`, which are
never used for the interface).

Inter has Latin, Greek and Cyrillic letters, so Russian is drawn in it. It has
no kana, no Han letters and no hangul, and no font is carried for them: since
0.4.1 Japanese, Korean and Chinese (as it's written simplified) are drawn in
the computer's own font for each (`desktop/src/script_fonts.rs`), found by the
families each system's own programs use (the Mac's Hiragino Sans, Apple SD
Gothic Neo and PingFang SC, then Hiragino Sans GB; Windows' Yu Gothic UI,
Meiryo UI, Malgun Gothic and Microsoft YaHei UI; elsewhere Noto Sans CJK,
Source Han Sans and the like) and, failing those, by what the system falls
back to for the writing.

- **Weights.** The font is asked for in the weight of the interface's family
  it stands in for (regular, medium, semibold, bold). Where it hasn't that
  weight the nearest it has is drawn: Hiragino Sans GB has two, so regular and
  medium are its W3 and semibold and bold its W6. No weight is made up by
  thickening a font.
- **On the line.** A font of one of the three is put on the line Inter's
  letters stand on, by what it says of its own line against what Inter says:
  kana, Han letters and hangul stand level with the Latin letters and the
  figures beside them.
- **Whose shapes.** The three writings share Han letters and draw some of them
  each its own way (直, 骨). The language the app speaks has its font first, so
  they're drawn its way; in a language of none of the three, the computer's
  own language has, where it's one of them; and with neither, a shared letter
  is in the first of the fonts that has it, the Chinese one tried first: a
  design whose Japanese name begins with a Han letter is then drawn whole in
  the Chinese font, kana and all. Among the languages in Settings each of the
  three is named in its own font whichever is spoken.
- **Without a font.** A language whose writing the computer has no font for
  isn't offered among the languages, a setting that names it is taken as Same
  as the Computer, and a computer set to it gets English: nobody is given a
  window of empty boxes. A letter of some other writing (a design named in
  Thai) is in the font the system falls back to for it, or an empty box where
  it has none.
- **When.** The system's fonts are listed the first time one is asked for (a
  quarter of a second or so on a Mac, once): when a window first draws such a
  letter, or when Settings › General first lists the languages. Where nothing
  asks, they never are.
- **Lines.** A line of kana or Han letters ends between any two, but not
  before a stop, a closing bracket, a small kana or a long-vowel mark; Korean
  and Russian end a line between words.
- **Typing.** A field takes what an input method sends it: the letters being
  put together are in the field while they are, and the words chosen take
  their place.

| Role | iPad | Desktop start | Where |
|---|---|---|---|
| Screen title | Title, 28 bold | 24 bold | "Your designs", "Draw your first embroidery" |
| Panel title | Title 3, 20 bold | 16 bold | Layers, Stitch, Sequence, Lettering, Design settings |
| Name | Headline, 17 semibold | 14 semibold | Card names, layer names, popover titles |
| Body | Body, 17 | 14 | Lists, the start screen's Open and New |
| Label | Subheadline, 15 (plain, medium or semibold) | 13 | Setting names and values, chips, panel buttons |
| Hint | Footnote, 13 | 12 | Hints, helper text, bar hints |
| Small | Caption, 12 | 11 | Metadata, badges, zoom percentage |
| Under an icon | 10 medium | 10 medium | Captions of bar and tool buttons |
| Section heading | Caption, uppercase, secondary | 11 uppercase | Export's MACHINE FILE, IMAGE, ARTWORK |
| Code | Monospaced | JetBrains Mono, 12–13 | File types (.dst), MCP commands, hex colors |

- Counters, sizes, stitch counts and the zoom percentage use figures of equal
  width (Inter's tabular figures, `tnum`).
- The bold and italic buttons in Lettering are a heavy B and a serif italic I.
- On the iPad only the 10 pt captions are fixed; the rest follow the system's
  text size. On the desktop, sizes follow the platform's scaling.

## 5. Icons

- **Style.** Outlined, about 1.7–2 wide on a 24 grid, round ends and joins.
  A filled icon only shows a state (a chosen check, a warning triangle, a
  playing player).
- **Two kinds:**
  - **Broidy's own**, drawn in the iPad app's code. They carry over as SVG
    drawn from the same points:
    - the tool icons: Run, Line, Border, Satin, Fill, Pen, Curvature, and
      Satin Column until 0.4.0 (the desktop's has its own since: see
      Tools below);
    - the needle (Stitches), the 12 stitch kinds, the fill rows (straight,
      arc, peak, wave), the sashiko star, the after-object marks, the zigzag
      wave and the capybara;
    - the small corner triangle that says a tool has others behind it.
  - **The rest** are SF Symbols on the iPad. SF Symbols may only be used on
    Apple's systems, so the desktop uses **Lucide** (ISC license; outlined,
    2 wide, round ends), each icon chosen to match.
- **What each icon stands for** (the SF Symbol, to find the match):

  | Where | Role → SF Symbol |
  |---|---|
  | Start screen | AI Agents `sparkles` · MCP Server `powerplug` · Settings `gearshape` · Export `square.and.arrow.up` · Open `folder` · New `plus` · Delete `trash` |
  | Editor, left bar | Designs `chevron.left` · Undo `arrow.uturn.backward` (Lucide `undo-2`) · Redo `arrow.uturn.forward` (Lucide `redo-2`) · Clear design `circle.slash` |
  | Editor, right bar | Layers `square.3.layers.3d` · Sequence `list.number` · Stitches (own needle) · Design `gearshape` · Export `square.and.arrow.up` |
  | View bar | Shapes `seal.fill` (Lucide `badge`) · Thread `scribble.variable` (Lucide `line-squiggle`) · Stitch Lines `point.topleft.down.to.point.bottomright.curvepath` (Lucide `spline`) · Player `play.circle` (Lucide `circle-play`) |
  | Tools | Select `cursorarrow` · Nodes `point.3.connected.trianglepath.dotted` (Lucide `waypoints`; a tool on the desktop, in the tools' bar) · Hand `hand.raised` (Lucide `hand`; the desktop's alone) · Satin Column (the desktop's own since 0.4.0, the user's item 77, `tool-satin-column.svg`, drawn as Lucide's are: a column as wide all along, bending one way and back from the foot's left to the top's right, closed at its ends, with two rungs across between them, so it's the same turned end for end; until then the iPad's, two sides drawing apart from one upright end to the other with rungs across, which in the bar read as a loudspeaker) · Blob Brush `paintbrush` · Brush (the desktop's alone, Lucide `brush`), and the Eyedropper, a tool of its own and the brushes' with Alt held (the desktop's alone, Lucide `pipette`) · Eraser `eraser` · Scissors `scissors` · Shapes `square.on.circle` · Smart Objects (the desktop's alone, since 0.3.15, and Broidy's own, `smart-objects.svg`: Lucide's `shapes`, Shapes' own triangle, square and circle, drawn smaller towards the foot's left, with a spark at the top's right, so the two aren't taken one for the other; the user's picture of it had Shapes' own, which Shapes has here) · Eye Generator (the desktop's alone, since 0.3.15, its picture in the Smart Objects list, and Broidy's own: an eye's opening, pointed at its corners, round an iris with its pupil filled in, and three short lashes over it; the eye's sections in the Stitch panel fold with the panels' own chevrons) · Flower Generator (the desktop's alone, since 0.3.15, its picture in the Smart Objects list under the eye's, and Broidy's own: five round petals in one line round a small round middle; the flower's sections fold as the eye's do) · Repeat (the desktop's alone, and Broidy's own: a row of three small squares, the first inked in and the two after it in outline, the copies of it, under an arrow that arcs from the first over to the last; until 0.3.14 one square and two more in broken lines round a middle point, three things in a triangle as Shapes' triangle, square and circle are, which the user took one for the other on 2026-12-16; its bar's Mirror both ways is Broidy's own too, a square in one corner of two broken lines that cross, and a point in each of the other three) · Rotate (the desktop's alone, since 0.3.14, and Broidy's own: an arrow going most of the way round a point, its head at the top, the point a dot in the middle) · Type `textformat` · Measure (the desktop's alone, and Broidy's own, Lucide having no tape measure: drawn in its lines, a case with round corners and its hub, the tape out of its foot and the hook at the tape's end) · by the pen the pointer is with Satin Column in hand (the desktop's alone, since 0.3.16), Broidy's own `bending-column`: a quarter of a ring, its two sides with four rungs across (Curvature's is its button's own; Satin Column's button, since 0.4.0, is a column in the same lines that bends one way and back) · by the pen, in that place, what a press would do (the desktop's alone, since 0.3.16), Broidy's own: `pen-close` a ring, `pen-end` a tick, `pen-go-on` an arrow on from a bar, `pen-corner` a square corner and `pen-smooth` the same corner rounded · on the desktop, at the bar's end, Agent `sparkles` (Lucide `sparkles`) and under it MCP Server `powerplug` (Lucide `plug`) · in the threads' popover, Add color table `plus` (Lucide `plus`) |
  | Zoom | In `plus.magnifyingglass` · Out `minus.magnifyingglass` · Fit hoop `arrow.up.left.and.arrow.down.right` · Fit between panels `arrow.right.and.line.vertical.and.arrow.left` · Rulers `ruler` |
  | Look | Open `eye` (Lucide `eye`) · Grid `grid` (Lucide `grid-3x3`) · Rulers (the desktop's alone, Lucide `ruler`) · Needle points `circle.dotted` (Lucide `circle-dot-dashed`) · Jump stitches `point.topleft.down.to.point.bottomright.curvepath` (Lucide `spline`) · Realistic thread `wand.and.sparkles` (Lucide `wand-sparkles`) · Sewing order (the desktop's alone, Lucide `arrow-down-0-1`) · Embroidery area (the desktop's alone, Lucide `square-dashed`) · Density heatmap (the desktop's alone, Lucide `flame`) |
  | Selection | Split `arrow.triangle.branch` (Lucide `split`; on the desktop in the Nodes tool's bar) · Round Corners (the desktop's alone, Lucide `square-round-corner`) · Sides and Points (the desktop's alone, Broidy's own `sides-points`) · Copy `doc.on.doc` (Lucide `copy`) · Center `scope` (Lucide `crosshair`) · Group / Ungroup (the desktop's alone, Lucide `group` / `ungroup`; a group's row in the layers has `group` too, and a folder's `folder`) · Flip ⟷ / ↕ (Lucide `flip-vertical-2` / `flip-horizontal-2`: Lucide names them by the line they mirror across, so the one with a shape either side of an upright line is the flip left to right) · Turn `rotate.left` / `rotate.right` (Lucide `rotate-ccw-square` / `rotate-cw-square`) · Delete `trash` (Lucide `trash-2`; red) |
  | Layers | Issues `exclamationmark.triangle.fill` (Lucide `triangle-alert`; in the list, a note is `info.circle.fill`, Lucide `info`) · Hide `eye` / `eye.slash` (Lucide `eye` / `eye-off`) · Lock `lock.fill` / `lock.open` (Lucide `lock` / `lock-open`) · Check `checkmark.circle.fill` / `circle` (Lucide `circle-check` / `circle`) · Close `xmark` |
  | Lettering | Align Left / Center / Right `text.alignleft` / `text.aligncenter` / `text.alignright` (Lucide `text-align-start` / `text-align-center` / `text-align-end`) · Previous / next pair `chevron.left` / `chevron.right` (Lucide the same) · the font's box `chevron.up.chevron.down` (on the desktop, Lucide `chevron-down`) · the font in use `checkmark` (Lucide `check`) |
  | Transform (the desktop's alone) | Keep proportions: Lucide `link-2`, and `unlink-2` while it's off · Fit to hoop `expand` · Unite `squares-unite` · Minus Front `squares-subtract` · Intersect `squares-intersect` · Exclude `squares-exclude` · Merge `merge` · Crop `crop` · Minus Back: `squares-subtract` turned half round, made from it · Broidy's own, drawn in the same lines as two squares with round corners, one over the other: Divide (both whole), Trim (the one in front whole, and what's left of the other a little apart from it), Outline (both in dashes) · Flip, Center, Turn and Copy as in Selection |
  | Path (the desktop's alone) | The panel: Lucide `vector-square` · Union, Difference, Intersection and Exclusion: `squares-unite`, `squares-subtract`, `squares-intersect`, `squares-exclude`, as Transform has them · Division `slice` · Cut Path `scissors-line-dashed` · Combine `combine` · Break Apart `component` · Split Path `square-split-horizontal` · Split into Columns: Broidy's own, a letter's three columns, apart · Fracture and Flatten: Broidy's own Divide and Trim, as Transform has them · Create Outlines: Broidy's own, a letter that's its outline · Restore Lettering: the Type tool's `type` |
  | Agent (the desktop's alone) | Agent `sparkles` (in the tools' bar, and where the chat is empty) · Chat History: Lucide `history` · New Chat `plus` · Send `arrow-up` · Stop `square` · Attach a Picture `plus` · What You Can Ask For `square-slash` · Annotate (since 0.3.16), Broidy's own `annotate`: a speech bubble with a pin in it · Teaching Mode (since 0.4.0), Broidy's own `cap`: a graduation cap, also on a lesson's card · Ask the Teacher (since 0.4.0, on a lesson's bar), Broidy's own `ask-teacher`: a speech bubble with a question mark · Split (since 0.4.0, on a lesson's bar), Broidy's own `split-view`: a rounded rectangle with an upright line through its middle · the model and effort's arrow `chevron-down` · the guide `book-open` |
  | Settings (the desktop's alone) | Settings, on the start screen: Lucide `settings` · in the window's list of parts: General `sliders-horizontal` · Appearance `palette` · Agent `sparkles` · Machines `spool` · on a machine's line: Duplicate `copy` · Delete `trash-2`, in the error color · on a hoop's line: Move Up `arrow-up` · Remove Hoop `x` |
  | Panels (the desktop's alone) | Hide / show the panels down the side: Lucide `panel-right-close` / `panel-right-open`, or `panel-left-close` / `panel-left-open` where they're docked at the left · Clean view `scan` · Pin `pin` while the panel floats, and while it's docked Broidy's own filled pin, made from it (the same drawing, its body filled) · Layers `layers` and Sequence `list-ordered` (each in its panel's head, and in the bar of icons) · List in Sewing Order `arrow-down-0-1` · Gantt Chart `chart-gantt` (in the Sequence panel's head, and in the chart's own) · Fit the whole sewing `maximize-2` (in the Gantt chart's head while its time is zoomed, since 0.3.16) · Add `plus` · how strongly a reference picture shows `blend` · Panel options `menu` · the handle a row of the sequence is dragged by `grip-vertical` · after an object: left to the plan `circle-dashed`, a cut `scissors`, and drawn in lines of 1.7: an arc with a dot at each end (carried over), three dashes (sewn along), a square of 10 with corners of 2 (a stop) · in the Stitch panel's Start and End, the same, and a ring of 6.5 (in lines of 1.5) with a triangle in it, where sewing starts, or a square, where it ends · after a letter of a text, in the Layers panel: the same cut, arc and dashes, and `circle-dashed` where it's left to Broidy · Fold / open a panel, the arrow in its head: Lucide `chevron-down` while it's open, `chevron-right` while it's folded |
  | Player | Previous/next color `backward.end.fill` / `forward.end.fill` (Lucide `skip-back` / `skip-forward`) · Previous/next stitch `minus` / `plus` (Lucide the same) · Play `play.fill` / `pause.fill` (Lucide `play` / `pause`) · Speed `tortoise.fill` / `hare.fill` (Lucide `turtle` / `rabbit`) · Jump stitches as in Look · Trims `scissors` (Lucide `scissors`) · Stops `pause.circle` (Lucide `circle-pause`) · Color changes `paintpalette` (Lucide `palette`) · Close `xmark` (Lucide `x`) · on the desktop alone, Back to start (Lucide `rotate-ccw`) and Hide panels (the clean view's `scan`) · over the timeline: a cut `scissors`, a stop `pause.fill` (Lucide `pause`), another thread `drop.fill` (Lucide `droplet`) |
  | Other | Get shapes `arrow.down.circle` (Lucide `circle-arrow-down`; in the catalog, `check` for a shape the app has and `circle-check` for one downloaded) · Search `magnifyingglass` · Note `info.circle.fill` · Pressure `pencil.tip` · Fill direction `angle` |

## 6. Shape, space and depth

- **Corners** are continuous (squircle) wherever the toolkit can draw them,
  and plain rounded where it can't.

  | Radius | For |
  |---|---|
  | 9 | Small controls: chips, fields, thumbnails, the mark |
  | 14 | Tiles and pictures: export tiles, card thumbnails |
  | 16 | The start screen's bar; the background of a chosen bar or tool button |
  | 18 | Cards inside sheets, gallery tiles |
  | 22 | Floating bars and side panels |
  | 24 | Design cards |
  | capsule | Open, New, presets, badges |
  | circle | Icon-only buttons, the close button, thread swatches |

- **Space.** Mostly multiples of 2 and 4: 4, 6, 8, 10, 12, 16, 20, 24.
  - Bars keep 16 from the window's edge and 12 from each other.
  - Panels have 18 inside their left edge.
  - Bars hold their buttons 4 in from their edge.
- **Depth.** Two shadows, no more:
  - a bar: black 10%, blur 10, down 3;
  - a panel: black 14%, blur 14, down 4.

  The hoop has its own (black 12%, blur 10, down 3).
- **Lines.** 1 for rules, 1.5 for the canvas's selection lines, 2 for the
  ring round a chosen tile, 2.5–3 for the ring round a chosen swatch.

### Sizes

A mouse points more finely than a finger, so the desktop can be denser. These
are the iPad's sizes and a desktop starting point.

| Thing | iPad | Desktop start |
|---|---|---|
| Icon-only button | 44 × 44, icon 18 | 32 × 32, icon 16 |
| Button with its name under | 56 × 50, icon 18 in 26 | 52 × 44, icon 18 |
| Tool | 56 × 54, icon 19 in 24 | 52 × 48, icon 18 |
| Close button | 30 circle in 44 | 24 circle |
| Chip | 32 tall | 26 tall |
| Setting row | at least 40 tall, name 84 wide | 32 tall, name 84 wide |
| Side panel | 324 wide | 300 wide |
| Editor's left bar | 50 tall, at least 330 wide | 44 tall |
| Design card | at least 230 wide, picture 3:4 | same |
| Thread popover | 348 wide, swatches 38 | same |

## 7. Layout

The two apps are laid out differently. The iPad's is set down here for what
it has and what each part is called; the desktop's follows.

### Desktop

It opens on the start screen, the designs there are (see "Start screen
(desktop)" below); started with a file (one double-clicked, where the
system opens its kind with Broidy, or named on the command line), it opens
that file straight in the work area. Each kind of file it opens (a design,
an SVG; a machine's file, PES, DST, JEF and the others; a picture) has
Broidy among the programs offered for it (Open With in the Finder, Open
with in Windows' Explorer, the file manager's on Linux), as one more: what
a kind opens with by itself stays as it was. A file opened so while the app
is already open opens there, in a tab of its own, as one from Open… does
(the system says it to the app, on a Mac; on Windows and Linux it's a new
window). Designs are also found through the File menu (Open, Open Recent,
Gallery: see §12). Each design that's open has a tab. Top to bottom:

- **The menu bar**, in the window on Windows and Linux; the Mac's is the
  system's.
- **The bar**, 52 tall, solid, with a line under it. It's the work area's:
  what it has is for the design that's showing, so the start screen and the
  gallery don't have it, but each a bar of its own in its place (below).
  First, buttons with their names under them (52 × 44, icon 18, name in 10
  medium): Designs, Gallery, Save, Export, Send. Designs is an arrow to the left
  (`chevron-left`), the way back to the start screen, as on the iPad; the
  design left stays open in its tab. Export (`share`) shows the Export
  window (§12, Files). Send (`send`, the paper plane), just after it,
  shows the Send to Machine window (§12, Sending to a machine) with the
  design that's showing in its list; it's told as "Send to Machine" to a
  pointer over it and to a screen reader, the Agent panel having a Send
  of its own. The mark isn't in it, nor are New and
  Open: a new design is asked for on the start screen, by the plus after
  the tabs and in the File menu, and files are opened from the start
  screen, the gallery and the File menu.
  - After Send, an upright line 28 tall, then Undo and Redo, each with
    its keys to hover for. They go back over the last change to the
    design that's showing and make it again, as the keys do (while
    points are placed, Undo takes the last of them back). One with
    nothing to do is shown at 35% and can't be pressed. While the
    pointer holds something on the cloth with its button down (since
    0.4.1; § the keys, Undo with the button down), Undo is lit, for
    what's held is its to give up, and Redo is at 35%.
  - After Redo, another upright line, then how the design is shown on
    the cloth (§8's views): Shapes, Thread and Stitch Lines. One of
    the three is always chosen, in the accent on the accent wash:
    Thread, when the app opens. It's the same for every design that's
    open, and what's being drawn is shown the same way. Each is called
    in full to hover for and to a screen reader ("Shapes view": the
    Shapes tool is "Shapes").
  - Beside Stitch Lines, **Player**: it opens the player on the design
    that's showing (§8), and is in the accent on the accent wash while
    it's open; pressed again, it closes it. While it's open the Shapes
    view is at 35% and can't be chosen.
  - After Player, where an extension has asked for a button here
    ("Extensions' buttons", under the Extensions menu): one more
    upright line, then a button for each such extension, by name. Each
    is as the bar's own are: its picture (18) over its name (10 pt
    medium), which is cut short with an ellipsis past 86 wide. Pressed,
    it runs its extension as its item in the menu does; it's at 35%
    where that item waits. Only as many as there's room for before the
    buttons at the bar's right end are shown; with none, there's no
    line.
  - At the bar's right end, 10 from the window's edge, a button that's
    its icon alone (32 × 32): **Hide panel** (`panel-right-close`) puts
    the panels down the side of the work area away, to a bar of their
    icons (below), and the cloth has the room that leaves; it's then
    **Show panel** (`panel-right-open`), which brings them back. With the panels docked at the left alone (none at the right) its icons are
    `panel-left-close` and `panel-left-open`; it stays where it is. It
    puts away the docked panels alone, at both sides, not one that
    floats: while they all float, and while the view is clean, it's at
    35% and does nothing.
    The app remembers which from one run to the next; docking a
    panel from its menu brings them back.
  - Beside it, to its left, **Clean view** (`scan`, 32 × 32): the cloth
    without the tools or any of the panels, docked or floating, and
    without the bars under the cloth that are the tool's: the one of
    how the tool in hand is set, and the one of what's done to what's
    picked (which stays picked). The work area has their room, from
    the window's left edge to its right. The bar, the tabs, the foot
    and the player's bar stay, and H takes the Hand still. While it's on, the button is
    in the accent on the accent wash; pressed again, everything is back
    as it was (panels that were put away are put away still). It's off
    each time the app is opened.
  - Beside that, to its left and 8 from it, once there's a version of the
    app newer than this one: **Update**, a solid accent capsule, with
    "Broidy 1.0.1 is available" to hover for. Pressed, the app downloads
    the new version, puts it in its own place and starts it. Since
    0.4.0, once the new version has been downloaded by itself, it's
    **Relaunch to Update** there instead, the same capsule, with "Broidy
    1.0.1 is ready. Your designs open again as they are." to hover for.
    The start screen's bar and the gallery's have it as
    well, each at its right end; with no newer version there's no button,
    nor anything said (see "Versions and updates", §12).
- **The tabs**, 30 tall, solid, with a line under them: one for each design
  that's open, in the order opened, at least 110 wide, with its name (12
  medium, secondary; elided past 170) and a line down its right.
  - The one showing has the rulers' ground, so it runs into them, a 2 pt
    line of the accent along its top, and its name in semibold.
  - The one showing, and one pointed at, has a cross at its right to close
    it. The mouse's middle button, clicked anywhere on a tab, closes it
    too, showing or not. The last one closed leaves a new design in its
    place.
  - One with changes that aren't saved has a dot before its name, 8
    across in the name's color and 6 from it, whether it's showing or
    not. Saved, or its changes gone back over, it has none.
  - Closed, one with changes that aren't saved is shown, and asks first
    (below). What was changed and gone back over, or hasn't
    changed since it was opened or saved, closes without a word.
  - New adds a tab ("Untitled", then "Untitled 2", "Untitled 3"), and so
    does each file opened; a file that's open already is shown, not opened
    again. Each tab keeps its own zoom and place on the table.
  - More than fit are scrolled sideways.
  - One pressed and dragged along (6 or more from where it was pressed)
    is held, and showing: as the pointer passes the middle of the tab
    beside it, it takes that one's place, and so on to where it's let
    go. The pointer is a closed hand meanwhile. Each tab stays the
    design it was.
  - After the last, 4 from it, a plus (`plus`, icon-only, 24): New
    design, a new design in a tab of its own, as the bar's New.
- **The tools**, in a bar 44 wide down the left, solid, with a line down its
  right: from under the bar to the window's foot, the tabs, the work area
  and the foot beside it. As in a drawing program, each is its icon alone
  (a button 32 × 32 with corners of 8, icon 18), its name to hover for
  with its key after it in brackets: "Select (V)".
  - At its head, two arrows (Lucide `chevrons-right`, 14, in a button 16
    tall with corners of 5) and a line under them. Pointing right, they
    widen the bar to two columns (78 wide, the buttons 2 apart) with
    every tool in it, two to a row in the order below, none behind
    another: Select and Nodes, Hand and Running stitch, Line and Rectangle,
    Ellipse and Polygon, Star and Border,
    Satin stitch and Satin Column, Fill stitch and Blob Brush, Brush and
    Pen, Curvature and Eraser, Scissors and Shapes, Smart Objects and
    Repeat, Rotate and Type, Type on a Path and Measure, and Eyedropper
    by itself (fourteen rows since 0.3.15, when the Eye Generator came;
    in 0.3.14 thirteen and none by itself, Repeat and Rotate, Type and
    Type on a Path, Measure and Eyedropper; before, Repeat and
    Type, Type on a Path and Measure, and Eyedropper by itself). They then
    point left
    (`chevrons-left`), and put the bar back to one column, each place
    showing the tool last taken of those that share it. The work area
    gives the bar its room. It starts as one column.
  - In order, from the top: Select; Hand; Running stitch (with Line, the four shape tools (since 0.3.14:
    Rectangle, Ellipse, Polygon and Star, in that order) and Border
    behind it); Satin stitch (with Satin Column); Fill stitch (with Blob
    Brush); Pen (with Curvature); Eraser (with Scissors); Shapes (with
    Smart Objects behind it, since 0.3.16: the generators' list, the Eye
    Generator, an eye drawn out on the cloth, or made at a click, that's
    made again as it's set, § the tools on the cloth, below, its icon
    Broidy's own, an eye with its iris, its pupil and three lashes, and
    the Flower Generator under it; in 0.3.15 Smart Objects had a place of
    its own under Shapes'); Repeat
    (since 0.3.10: copies of what's picked, § the tools on the cloth,
    below); Rotate (since 0.3.14: what's picked turned about a point
    that's put with a click, § the tools on the cloth, below; its icon
    Broidy's own, an arrow going round a point); Type
    (with Type on a Path, whose icon is Broidy's own: a T over a wavy
    line); Measure (its icon Broidy's own too: a tape measure, its case
    with the tape drawn a little way out of it);
    then a line 22 across and the thread a new stroke is sewn in, a dot
    20 across (navy, `#1D2F5F`, to start with). Under the thread,
    where an extension has asked for a button here ("Extensions'
    buttons", under the Extensions menu): another line 22 across, then
    a button for each such extension, by name, as a tool's that isn't
    in hand (32 × 32, its picture 18), one under another, or two to a
    row with the bar in two columns. Only as many rows as there's room
    for over what's at the bar's end. At the bar's end, 6
    above the window's foot, the MCP server's plug, and 2 over it the
    Agent panel's button (both below; neither while the AI features
    are off).
  - The dot opens the threads beside it, in a popover laid out as the
    iPad's is: 348 wide with 16 of room round it, its parts 10 apart, its
    top at the dot's (higher, where it wouldn't all be in the window from
    there). One thread chosen is what's drawn next and, with something
    picked, what's picked is sewn in; the popover closes on it, as it does
    on a press away from it, on the dot again, and on Escape. With
    something picked the dot shows its thread. From the top:
    - "Thread color", 15 semibold; and at the right end of its line a
      plus (`plus`, icon-only, 26), **Add color table**. It opens a menu
      of two: **Import Color Table…**, which asks for a file with the
      system's dialog and adds it; and **Open Color Tables Folder**,
      which shows the folder the tables are kept in (made, where there's
      none yet). A color table is a GIMP palette (`.gpl`), the kind
      Inkscape, GIMP and Krita keep swatches in and makers' charts are
      passed around as. The tables are the `.gpl` files in `palettes`,
      beside the app's settings: a file put there by hand is a table
      too, found the next time the popover opens (the folder is read
      each time it does), and a file taken out of it is one no more.
      A file that isn't a palette, or has no colors in it, isn't added,
      and a notice says why.
    - Once a thread has been chosen: "Recent" (11, secondary), the eight
      chosen lately as dots 30 across, the latest first, 8 apart (closer,
      for them all to fit across), and a line under them. They're the
      ones there were when the popover opened.
    - The chart being browsed, 13 semibold with arrows up and down after
      it, a button the popover's width and 32 tall: it opens the charts
      there are, the one being browsed marked. Basic is the app's own
      colors; then the person's color tables, each by its name (the
      palette's `Name:`, or its file's), in the order of their files;
      then, under a line, the makers' charts the engine has, by name:
      Anchor, Brother, Coats Alcazar, Coats Sylko USA, DMC, Fil-Tec
      Glide, Floriani Polyester, Gunold Polyester, Gütermann Creativ
      Dekor, Hemingworth, Isacord Polyester, Janome, Madeira Burmilana,
      Madeira Polyneon, Madeira Rayon, Marathon Polyester, Marathon
      Rayon, Mettler Poly Sheen, Robison-Anton Polyester, Robison-Anton
      Rayon, Simthread Polyester, Sulky Polyester, Sulky Rayon and
      WonderFil Polyester. The list shows as much as 340 tall and
      scrolls past that, opening with the chart being browsed in
      sight. A table is browsed and searched as a maker's chart is:
      each color a swatch with its number under it, or its name, or
      (with neither) its hex code.
    - In a maker's chart, a field to search it by number or name: 38
      tall, corners of 10, a glass, "Search code or name", and (once
      something's typed) a round button that clears it. "No threads
      found" where nothing has what's typed in it.
    - The threads, four across in places 72 wide and 8 apart, as much as
      392 tall and scrolling past that, with the one in use in sight. A
      maker's chart is always that tall; the app's own colors, as tall
      as they are. (Less, in a window too short for it.) It opens
      scrolled by whole rows, never with its first row cut by the
      popover's edge: as far as puts the row of the one in use in the
      middle of the rows there's room for, and not at all while that
      row is in the upper half of what shows from the top (since 0.3.14; before, in a short
      window, it opened scrolled to the one in use wherever that left
      the rows).
      - Basic: first "Add", a dashed ring with a plus in it, which puts
        the popover away and asks for a color of one's own; then the
        colors the person added, the latest first, and the thirteen of
        §3, each a round dab 38 across with its name under it (11). The
        other button on one of the person's own offers Delete.
      - A maker's chart: each thread a swatch 72 × 38 with corners of 9
        and its number under it (its name, where it has no number); its
        chart, number and name to hover for.
      - The one in use is ringed in the accent (2.5 round a dab, 3 round
        a swatch), its name in bold. What the pointer's over has a faint
        ring.
  - **The Agent panel's button**, over the plug: a button as a tool's
    (32 × 32, corners of 8, the icon `sparkles` 20). Pressed, it shows
    the Agent panel (below) with the keys in its field, and pressed
    again closes it, as View › Agent does; it's lit as a tool in hand
    is (the accent on the accent wash) while the panel is shown. While
    an agent is at work the icon is in the accent, and with the panel
    closed a dot in the accent (6 across, ringed in the bar's color) at
    the button's top right says an agent is at work or has answered out
    of sight. Its name to hover for is "Agent", and "Agent · working"
    meanwhile.
  - **The MCP server's plug**, the last thing in the bar: a button as a
    tool's (32 × 32, corners of 8, the icon `plug` 18). The icon says
    how the server is: plain (the icons' own color) while it's off;
    `success` green while it runs; `error` red where it's on and
    couldn't start. On and failed alike have a dot of the same color
    (6 across, ringed in the bar's color) at the button's top right.
    Its name to hover for says it too: "MCP Server: Stopped", "MCP
    Server: Running", "MCP Server: Couldn't start: …". Pressed, it
    brings up the server's window. (The clean view, which has no tools,
    has no plug.)
  - **The MCP server's window** is a panel over the rest, 480 wide with
    20 of room round it, as the iPad's sheet is laid out:
    - the plug (plain) and "MCP Server" (14 semibold), and at the right
      end of that line the switch that turns the server on and off;
      under it how it is (12 semibold): "Stopped" (secondary),
      "Running" (`success`), "Couldn't start: …" and why (`error`); and
      what it's for (12, secondary). The app remembers whether it's on,
      and starts it again as it opens.
    - While it runs, under a line, as much as 420 tall and scrolling
      past that, each part under its name (11 semibold, secondary, in
      capitals):
      - **Address**: where an agent reaches it
        (`http://127.0.0.1:7265/mcp/` and a code of sixteen letters and
        digits), in code type on a field, with **Copy** beside it
        ("Copied" for a moment after); what it is and who to give it
        to ("Whoever has the address can change your designs, and open,
        save and export files on this computer: give it only to your
        own agent."); and **New Code**, which asks first ("Change the address's
        code?", Cancel and Change) and then has the server answer at
        the new address alone.
      - **Connect**: a rail of four (Claude Code, Codex, Antigravity,
        Other) and, for the one chosen, what to do: a command to run in
        a terminal, or an entry to add to a file of the agent's
        settings, each to copy.
      - **Clients**: the agents that have called since the app opened,
        the latest first, as each says it's called.
      - **Activity**, with "5 calls · 7 requests" at the right of its
        name: the last hundred tool calls, the latest first, each a
        check (`circle-check`, `success`) or a warning
        (`triangle-alert`, `error`, and "Failed" at the row's right),
        the tool in code type and the design it was about.
      - **Tools**, with how many there are in brackets after it:
        pressed, the tools an agent is offered, each by its name and
        what it does.
    - **Done**, in the accent, at the bottom right; Escape and a press
      outside close it too.
    The server answers on this computer alone (it listens at
    `127.0.0.1`), only at its address, and never a page in a browser.
    Its answers come in chunks, the empty ones too, and never say how
    long they are (since 0.4.1): on some Windows PCs another program
    rewrites an answer that says its length and damages it, so that
    agents couldn't connect. To a request of HTTP/1.0, which knows no
    chunks, an answer goes as it is and the connection closes after it.
    An agent works on the designs that are open, each a tab: it's told
    which there are and which is in front, what it draws shows on the
    cloth as it's drawn, and each of its calls is one change of the
    design's, taken back by Undo like any other (an agent takes back
    and makes again as the person does). A design an agent starts is a
    new tab beside the rest; the one showing stays showing.
    The app tells the server what its designs hold, and the server
    offers its tools by that (78 of them since 0.4.0, 72 before): the whole of a design (its
    name, notes, cloth and machine; stitches set by hand; a picture
    laid to draw over and made shapes; a swatch; besides what any
    program's designs have: shapes made of shapes, cut with a knife
    and built of their parts, and outlines put right; words made
    shapes; the design made simpler, fitted to its hoop, repeated; a
    fill's rows aimed; the eraser, the scissors, what the thread does
    after an object, the tape measure), files of
    this computer (a file opened as a tab beside the rest, without
    leaving the one showing, and one that's open already not opened
    again; a design saved to its file or to another, its file from
    then on; a photo sewn from a picture's file; and Export's kinds of
    file written where the agent says: a machine's, the worksheet as a
    page or a PDF, a picture, the drawing, or all of them as one zip),
    what's picked on the screen (an agent is told which objects
    the person has picked, and picks others, which shows as picked),
    and how it's arranged: its groups, made and let go, and its
    layers, added, set, moved, merged and removed, which are the
    Layers panel's folders (§7) and show there as an agent makes them;
    and, with both the whole of a design and its groups, flowers made,
    set and made ordinary as the Flower Generator and the Stitch panel
    do (since 0.3.16; see A flower), and eyes and pairs of eyes made,
    set, unlinked and made ordinary as the Eye Generator and the Stitch
    panel do (since 0.4.0; see An eye).
    What couldn't be read of a file an agent opens is said to the
    agent, not in a window here.
  - **The Agent panel** is an AI agent asked from inside the app: one of
    three command-line programs made by others, **Codex** (OpenAI),
    **Claude Code** (Anthropic) and **Antigravity** (Google), which the
    app starts in the background for each message, told of Broidy's MCP
    server and of nothing else on the computer (no shell, no files, no
    web), so what it does it does to the designs open here, a step at a
    time, as the person watches. The server is run for it while the app
    is open, whether or not it's turned on in its window; the plug says
    it runs. It's a panel as the others are (below), closed until its
    button or View › Agent shows it, and floating until it's docked:
    at the lower left of the work area, beside its button. **Ask
    Agent…** (since 0.3.16), at the foot of the View menu under a line
    of its own, and its keys, ⌘K (Ctrl+K on Windows and Linux), show it
    wherever it is with the keys in its field, to write in at once:
    shown where it's closed, opened out where it's folded, taken out
    beside its icon where the panels are put away, the clean view
    left; where it's shown already, its field has the keys again; with
    no agent set up, it's on its Setup. As the menus' other keys are,
    they're heard while a field has the keys too (in that field,
    Ctrl+K no longer deletes to the line's end). They wait on the start
    screen, in the gallery, under a window that waits for an answer,
    and while the AI features are off: View › Agent turns those on
    again, not Ask Agent…. Floating,
    it's made wider and narrower by its sides, as it's made taller by
    its foot's lower edge: the pointer over the last 4 of its left or
    its right is the arrows that say so, and that side dragged takes
    the side with it, the other staying; no narrower than the 300 a
    panel is, nor past the window. The app remembers how wide. (It's
    the one panel that is: the others are laid out for 300. Docked, or
    out beside its icon, it's 300 as they are.)
    - **Its head** has no icon. In the title's place, a button, "Agent:"
      (14, secondary) and the agent's name (14 semibold) with a
      `chevron-down` (12) after it, on the quiet fill while the pointer
      is over it; where the name wouldn't be whole after "Agent:", it
      stands alone. It opens a menu: Setup, a line, then Codex, Claude
      Code, Antigravity, the one the panel talks to marked. Its buttons,
      before the menu and the pin: Chat History (`history`), a list of
      the chats there were (the latest first, each its first line and
      how long ago; 50 are kept, beside the settings), to read or go on
      with; and New Chat (`plus`), which leaves the conversation (the
      agent forgets it) and stops what's at work. The panel's menu has
      "Turn Off AI Features" over its other items.
    - **Setup** is what it shows with no agent chosen, or one that isn't
      installed: "Set up an AI assistant" (15 semibold), "It works on
      your design while you watch." (13, secondary); a card ringed in
      the accent (1.5, corners of 10, 52 tall) with `book-open` and
      "New to AI assistants? / Read the guide to get started", which
      opens the guide (docs/ai-assistant.md) in the browser; then the
      three agents in one tile (corners of 10, a line between), each
      row 54 tall: a round ground 26 across with its maker's initial
      (the makers' own marks are theirs, and aren't shown), its name
      (14 semibold), under it whose it is and the account it's signed
      in with ("OpenAI · ChatGPT account"; the account alone where
      that's too wide; "Installed" once it is), and at the right a
      button 70 × 28: **Install**, solid in the accent, which runs the
      maker's own installer in the background, the row saying what it
      prints beside a spinner; or **Use**, outlined, which has the
      panel talk to that agent. What an installer stopped at is said
      under the tile, on a wash of `warning`. Under that, "Install
      from a terminal instead", folded: opened, each agent's ways to
      install it (the maker's, Homebrew, npm, WinGet, as the system
      has them), each command in a code block with Copy under it, how
      it's signed in, and Check Again, which looks for the programs
      again. Last, "Turn Off AI Features", underlined.
    - **The chat**, with an agent chosen and installed: while it's
      empty, `sparkles` (26, secondary) over "Ask Claude Code for a
      design, or a change to this one. It works on the canvas as you
      watch.", centered. Then, one under the other 10 apart, with the
      latest in sight: what the person wrote on the soft accent wash
      (corners of 8); what the agent says, as plain text (13); its
      steps, those that follow one another as one line (12, secondary)
      which says what it's doing while one isn't over ("Drawing… ·
      3 steps", with a spinner) and then what they were ("3 steps ·
      Reading · Drawing · Checking", with how many failed), and which,
      pressed, lists each under it: what it did, the tool's name in
      monospace, and in short what it was given or why it failed; what
      went wrong, on a wash of `warning`; and "Done · 4 turns · 7 s".
      While the agent works, a spinner with what it's doing and for how
      long ("Drawing · 0:12"). An agent is let work 15 minutes on one
      message.
    - **The field**, at the panel's foot under a line: "Describe a
      design…" where nothing's written, growing to five lines. Enter
      sends and Shift+Enter starts a new line. The next message goes
      on with the same conversation, until New Chat.
    - **The bar**, under the field (30 tall): at its left Attach a
      Picture (`plus`, 28 × 28) and What You Can Ask For
      (`square-slash`, 28 × 28), then the conversation's size once the
      agent has said it; at its right the model and the effort,
      Teaching Mode (the cap, 28 × 28, since 0.4.0: see Teaching
      Mode), Annotate (28 × 28, since 0.3.16), and last a round button 30
      across: Send (`arrow-up`), in the accent once there's something
      to send; while the agent works it's Stop (`square`), which stops
      it and says "Stopped." in the chat.
    - **Annotate** (since 0.3.16), just before Send: a speech bubble
      with a pin in it, Broidy's own (`annotate.svg`, drawn as Lucide's
      are), lit while it's on. On, a click on the cloth pins a comment
      there and a drag marks a box, whatever tool is in hand (the
      pointer is a crosshair; Space still drags the cloth); a small
      field opens beside it with the keys, "What should change here?"
      where nothing's written: Enter keeps it, Escape drops it, and a
      press elsewhere on the cloth keeps what's written and begins the
      next. What's picked stays picked. A comment on an object (the one
      sewn last within reach of the pin, or of the box's middle) is that
      object's, and goes where it goes, moved, turned or resized, as
      it's dragged too; and back with Undo. On the cloth each is a
      small marker in the agent's violet (`#7C4DFF`): a round head 18
      across on a point, its number in it (white, 10.5 bold), the point
      where it was put; a box is a line of 1 round what it marks, with a
      faint wash of the violet and the marker at its top left corner.
      No casing, no halo. Hovered, a marker says what its comment says.
      They're over the stitches and the arrow's lines, and not shown
      while the player is open. Those that wait are listed over the
      field, two to a row and three rows in sight (the rest scrolled
      to), each a capsule like an attached picture's with the number
      on a violet disc, what it says, and a cross that takes it away
      (the rest are numbered again). Annotate goes off with Escape (with
      nothing being written), another tool taken, the player opened,
      the panel closed, folded or put away, or a message sent; the
      comments stay. They go with the next message sent: the chat says
      "2 comments on the cloth" under it (12, secondary), and the agent
      is told, in English after what's written, each by its number:
      what it says, where it is in mm from the middle of the hoop (a
      box by its corners and how wide and tall it is), which design,
      and the object it's on by its id, its number in the sewing order
      and its name, or that it's on none. Sent, they're faded on the
      cloth and no longer listed while the agent works on that message,
      and gone once it's done (or stopped): what they asked is in the
      chat by then, and the cloth is clean. Those put while it works
      wait for the next message, numbered for it. A comment whose
      object is taken away stays where it was, on no object. They're
      the app's while it's open, not kept with the design's file, and
      Turn Off AI Features drops them.
    - **Attach a Picture** asks for pictures of the computer's files
      (PNG, JPEG, BMP, GIF; four to a message at most, each once).
      Those attached are named over the field, two to a row: each a
      capsule (22 tall, on the quiet fill) with its file's name (12)
      and a cross that takes it off again. Sent with the message, each
      is laid on the design that's showing as a reference image (one
      change, to go back over, and a row of the Layers'), "Attached:
      sketch" is said in the chat (12, secondary), and the agent is
      told which reference each is and that the picture of the
      stitches shows them when asked to. One that couldn't be laid is
      said on a wash of `warning`, and the message goes without it.
    - **The model and the effort**, a button that's its words (12
      medium, secondary) and a small arrow down, on the quiet fill
      under the pointer and while its menu is open: "Default" while
      neither is chosen, the model's name once one is, and "Sonnet ·
      High" with an effort too. Its menu opens over it, its right side
      flush with the button's: under "Model", Default and the agent's
      models (Claude Code: Fable, Opus, Sonnet, Haiku; Codex and
      Antigravity: theirs); under a line, "Effort": Default, Low,
      Medium, High, Extra High, Max; the one chosen of each on the
      accent wash. What's chosen is kept for that agent, and is what
      it's started with from the next message on; Default leaves the
      choice to the agent.
    - **The conversation's size**, a ring 13 across after What You Can
      Ask For: a circle in the divider's color (2 thick) with as much
      of it in the accent, round from the top, as the conversation
      takes up of what the agent's model holds at once; from nine
      tenths on it's in `warning`. Under the pointer it says "25% of
      what the agent holds at once is taken up: 50,000 of 200,000
      tokens". It's there once the agent has said both (Claude Code
      does; Codex and Antigravity say how many tokens, not of how
      many, so with them there's no ring), is kept with the chat, and
      a new chat has none.
    - **What You Can Ask For** is lit while its list is
      shown: the list is between the chat and the field, under a line,
      four and a half rows tall and scrolled past that. Each row (40
      tall, on the quiet fill under the pointer) is a request by a
      name: the name after a slash (monospace 12) and under it what
      it's for (12, secondary): `/design`, `/shape`, `/text`, `/photo`,
      `/trace`, `/stitch`, `/color`, `/border`, `/repeat`, `/fit`,
      `/simplify`, `/check`, `/explain`, `/export` (in Portuguese
      their names are Portuguese: `/desenho`, `/forma`, `/verificar`…).
      A row pressed writes its name in the field, the slash before it
      and a space after, for what's wanted to be written there
      ("/shape a red heart, 30 mm"). A slash written at the start of
      the field shows the list too, those that begin as what's written
      after it, and Enter then writes the first of them out where it
      would have sent. Sent, the message is shown as it was written,
      and the agent is asked what the name stands for, in full, with
      what was written after it; a name that isn't one of them is sent
      as it is. The button pressed again, Escape, or anything else
      written puts the list away.
    - **On the cloth, an agent at work shows**, whichever agent it is:
      the panel's, or any other that calls the MCP server. Round what
      a call has just changed (the objects that are new or other than
      they were, or where those it took away were), 6 out from them:
      a dashed line (1.5, dashes of 6 with 4 between) whose dashes go
      round it, 24 a second; over what's inside, a faint wash and a
      slanted band of light, a third as wide as it, that passes across
      from left to right every 1.6 seconds; and hung under its lower
      left corner, flush with its left side, a tag with Broidy's capybara (the
      flat shape the start screen shows, white, 20 × 12) and what the
      agent is doing, as the chat's steps say it ("Drawing",
      "Lettering", "Checking"…; white, 11 medium): it's Broidy's hand
      on the cloth the capybara stands for, whichever agent asks. All of
      it in a violet of its own, `#7C4DFF`: not the accent (what's
      picked), nor the embroidery area's magenta. A call that changes
      nothing (reading, checking, a picture of the stitches) shows the
      same over the whole hoop. It's shown for 2.5 seconds after a
      call, in the design it was about (not on another design's
      cloth), and while the panel's agent is at it between calls it's
      the whole hoop with "Working". It isn't shown while the player
      is open, and it's never sewn or exported.
    - **An agent that isn't signed in** is said so in the chat, in a
      tile: "Sign in to Claude Code", how (its program run once in a
      terminal, with the account it's its maker's), and Check Again.
      Signing in is the agent's own, in a terminal: the app has no
      part in it, and keeps no key or password.
    - **Turn Off AI Features** stops the agent at work, closes the
      panel, turns the MCP server off and takes both buttons out of
      the tools' bar; a notice says so, and that View › Agent turns
      them on again, which it does, showing the panel, as does the
      switch in Settings › Agent (§12).
  - **New color** is a panel like the one that asks about saving: the
    color as it stands, a round dab 120 across; a field 280 × 140 of the
    hue's every strength and lightness, to press or drag on, and under it
    a rail of the hues; "Hex", with the code to read and to type after a
    `#` (hex digits only, six at most, selected when the panel comes up);
    "Choose a color, or type its hex code."; and Cancel and Add, Add in
    the accent and only once all six digits are there. Enter adds, Escape
    and a press outside cancel. A color added is kept with the app's own,
    named by its code ("#C81E3A"), and is the thread chosen.
  - **A thread of a maker's chart is that spool in the design**: its
    chart, its number there and its name are kept with what's sewn in
    it, in the design's file too, and it's by them that the thread is
    known wherever the design says its threads (the sequence's blocks,
    the chart of the sewing, the worksheet, an agent's list of the
    objects), not by its color's code.
    - Chosen with something picked, what's picked is that spool; and
      so is what's made from then on while it's the thread in hand: a
      stroke drawn, a shape added, words typed.
    - The Eyedropper hands the spool on with the color, to what's
      picked and to the thread in hand.
    - A color of the app's own, or of the person's, chosen for what's
      picked takes the spool away: it's known by that color.
    - What was sewn in a chart's color before 0.3.8 has the color alone
      (its code is what's said): the thread chosen for it again from
      the chart names it.
  - The threads chosen lately, the person's own colors and the chart last
    browsed are remembered from one run to the next.
  - **Nodes** has the place under Select's, a place of its own: the
    arrow with the points of the one object picked showing, to reshape
    it by (§ Nodes, below). It was a button of the selection's bar
    until 0.3.7, on while it was lit: it's a tool now, in hand until
    another is taken. N takes it; its name to hover for says so:
    "Nodes (N)".
  - **Hand** drags the cloth about, as Space held does with any tool:
    the pointer is an open hand over the cloth, and a closed one while
    it's dragged. Nothing of the design is picked, moved or drawn with
    it, and what's picked stays picked. H takes it in hand, whatever
    the tool, while the keys are the cloth's (not while words are typed
    onto it, or into a field); its name to hover for says so:
    "Hand (H)".
  - **Each tool has a key**, a letter of its own with nothing held,
    which takes it in hand whatever tool was (a tool behind another
    takes that place in the bar):

    | Tool | Key | | Tool | Key |
    |---|---|---|---|---|
    | Select | V | | Pen | P |
    | Nodes | N | | Curvature | U |
    | Hand | H | | Eraser | E |
    | Running stitch | R | | Scissors | X |
    | Line | L | | Shapes | A |
    | Border | O | | Type | T |
    | Satin stitch | S | | Type on a Path | Y |
    | Satin Column | C | | Measure | M |
    | Fill stitch | F | | Brush | D |
    | Blob Brush | B | | Eyedropper | I |
    | Repeat | W | | Rectangle | Q |
    | Ellipse | K | | Polygon | J |
    | Star | Z | | Rotate | G |
    | Eye Generator | 1 | | Flower Generator | 2 |

    They're the ones drawing programs have for the tool where they have
    one (V, N, H, P, B, E, T, I); else a letter of its name, the first that's
    free (R, L, S, C, F, U, Y, M), or of what it does (X cuts, as ⌘X
    does; a border is an outline, O; A adds a shape; the Brush draws, D,
    every letter of its name being another tool's; and so is every
    letter of Repeat's, which has W, one that was free; of the shape
    tools (since 0.3.14), a rectangle is a quadrilateral, Q, and
    Ellipse, Polygon and Star have what was left over: K, as a circle
    is said, J, and Z, as a star's outline goes; and Rotate (since
    0.3.14) has G, what's turned gyrating, the one letter that was left:
    every letter is a tool's now; so the Eye Generator (since 0.3.15)
    has 1, the first of the figures, and the Flower Generator (since
    0.3.15) 2, the next: on a keyboard where a figure is typed with
    Shift, as a French one's is, that's how it's pressed, which hasn't
    been tried). The keys are the
    same in every language. They're the tools' only while the keys are
    the cloth's: not while words are typed onto it or into a field, nor
    while something waits for an answer; and with Ctrl, Alt or ⌘ held a
    letter is a command's (Ctrl+P, ⌘P on a Mac, prints the worksheet,
    since 0.3.16, and doesn't take the Pen; Ctrl+K, ⌘K, is Ask Agent…,
    since 0.3.16, and doesn't take the Ellipse). While Annotate is on
    (the Agent panel, since 0.3.16) a tool's key still takes its tool,
    which puts Annotate off. The shapes' key opens the shapes beside
    their button, as a press on it does, and pressed again shuts them;
    since 0.3.16, with Smart Objects behind Shapes, it does so whatever
    the place shows, Shapes in hand and in the place again, the shapes
    beside it. A generator's key shows Smart Objects in the place, lit.
  - **Eyedropper** has the last place, under Measure's, a place of
    its own: a click with it on thread takes that thread, for what's
    picked and for what's drawn from then on (§ the tools on the cloth,
    below). I takes it; its name to hover for says so:
    "Eyedropper (I)". With it, Nodes, Repeat and Rotate there are
    fifteen places down the bar since 0.3.16, when Smart Objects came
    behind Shapes (sixteen in 0.3.15, Smart Objects having a place of its
    own; fifteen in 0.3.14, when a window 760 tall had room under the
    thread for one button of an extension; fourteen until then). In a
    window 760 tall, in one column, there's still no room under the
    thread for an extension's button; with the place fewer, a window
    with the menus in it has room for one from 800 tall (834 in 0.3.15)
    and for three at 900 (two in 0.3.15), and two columns for more, the
    rest being in the Extensions menu as all are.
  - **Smart Objects** (since 0.3.15; the user, 2026-12-16, with a
    picture of the list: "No menu de ferramentas eu quero que ele entre
    em um sessao de smart objects, pois vou criar mais itens") is what
    the generators are behind: the Eye
    Generator, the Flower Generator under it (since 0.3.15, the user's
    specification of 2026-12-17), and each other once it's made (its
    picture had Nose, Mouth, Leaf and Feather Generators too, which
    aren't in the list until they're made: a row there does what it
    says). Since 0.3.16 it's behind Shapes, in Shapes' place (the user,
    2026-12-18: "colocar o Smart Objects atrás do Shapes na barra de
    ferramentas"; in 0.3.15 it had a place of its own under Shapes'):
    the place shows Shapes, as it starts, or Smart Objects, whichever
    was used last, with the corner turned up. Held, or clicked with the
    other button, it offers the two, Shapes (A) and Smart Objects (no
    key: its generators have theirs), not the generators one by one, as
    more are to come (the user's word, 2026-12-18); either taken shows
    in the place and opens beside it what its press opens: Shapes, in
    hand, its shapes; Smart Objects its list, nothing taken in hand
    until a generator's chosen (where Shapes was in hand, Select is
    then, for the bar to have the tool in hand lit). Taken by its list or
    its key (1, 2), a generator shows Smart Objects in the place, lit;
    put down, the place still shows Smart Objects, not lit, until
    Shapes is used: pressed from the offer, or A, which opens the shapes
    whatever the place shows. A shape added leaves Shapes in the place,
    Select in hand. Its
    button opens their list beside it, as Shapes' does its shapes, and
    takes none in hand itself; it's lit while one of them is in hand,
    and says "Smart Objects" hovered. The list (`smart_picker.rs`) is
    300 wide, 14 inside its edge: at its head its icon (18) and "Smart
    Objects" (15 semibold), a line, and a row 52 tall for each
    generator, its picture (20) on a square 40 of the quiet fill with
    corners of 9, its name (14 semibold) and under it what it makes
    (12.5, secondary): "Eye Generator", "Parametric eyes"; "Flower
    Generator", "Parametric flowers". The row
    under the pointer is on the quiet fill. One chosen is the tool in
    hand, and the list goes; Escape, the button again or a press
    anywhere else puts it away with nothing chosen. A generator's key
    takes it in hand as before, the list unopened (1, the Eye
    Generator's; 2, the Flower Generator's). In two columns Smart
    Objects is one button still, opening the same list, a button of its
    own after Shapes' (since 0.3.16 too, where neither is behind the
    other, as no tool is in two columns).
  - **Flow Run has no tool in the bar.** A shape is filled with
    strokes of running stitch, as fur, hair and grass are drawn, from
    the Stitch panel: the shape picked with Select, and the Flow Run
    tile pressed (a flow's rows in the Stitch panel, below). While
    0.3.14 was being made it had a tool as well, under the Brush's with
    G for its key, which filled the shape clicked; the user had it
    taken out before the release, since the tile does as much with the
    arrow and the bar needn't say it twice. G was no tool's key for a
    while after, and is the Rotate tool's (since 0.3.14 too).
  - **Measure** says how far it is from one place on the cloth to
    another, and changes nothing of the design: what's picked stays
    picked, and there's nothing to undo.
    - Pressed and dragged, it draws a line from where it was pressed to
      the pointer: 1.5 wide in the accent, with a stroke across each end
      (5 either side). Beside the line's middle, 8 from it (over it, or
      to its right where it's upright), how long it is, in a capsule of
      solid accent (12 medium, white): "50 mm". The pointer is a cross.
    - An end is taken to what's near it, within 8 on the screen: a
      point of an outline (where it starts, and where each stretch of it
      ends), the hoop's middle or one of its corners, before anywhere
      along an outline or a side of the hoop; of what's shown, not of
      what's hidden (the engine's `Design::measure_at`). Before the
      press, a ring (white, edged in the accent, 9 across) shows where
      the end would be taken to, where the pointer's that near
      something.
    - With Shift held the line is kept level, upright or half way
      between, as a Line is, and its end is where that leaves it.
    - What's measured is said in the tool's bar (below): Distance,
      Angle, Width and Height.
    - It stays on the cloth, and in the bar, until something else is
      measured, until Escape (which takes it away before it lets go of
      what's picked), until a click that measures nothing, or until
      another tool is taken. It's the tab's own.
  - **Shapes** opens the shapes in a popover beside it, as the thread's
    dot opens the threads: 330 across with 16 round it, its parts 10
    apart, closing on a shape chosen, on a press away from it, on the
    button again, and on Escape. A shape is drawn by its outline in the
    accent (1.8 wide; 2.2 where it's drawn larger than 48), filled with
    the accent at 14%. From the top:
    - "Shapes", 15 semibold.
    - Once a shape has been added: "Recent" (11, secondary), the four
      added lately, the latest first, and a line under them. They're the
      ones there were when the popover opened.
    - The sixteen usual shapes, four to a row in places 78 × 76 and 6
      apart: the shape 40 across with its name under it (12; a long one
      set smaller to fit, down to three quarters). What the pointer's
      over has the quiet ground.
    - A line, and "More shapes…" with the grid before it (13 medium, in
      the accent, 36 tall): it puts the popover away and opens the
      gallery of shapes.

    One chosen is added as a fill in the middle of the hoop, four tenths
    of the hoop's smaller side across, picked, with Select in hand; and
    it's the latest of the ones added lately.
  - **The gallery of shapes** is a panel over the window (as much of it
    as 860 × 720, on the `window` color, corners of 14). Its head, 52
    tall with a line under it: "Shapes" (16 semibold) and, at its right
    end, Get shapes (Lucide `circle-arrow-down`), Add a shape (`plus`)
    and the round grey button that closes. Under it, scrolling, the
    groups 28 apart with 24 round them, each with its name (15 semibold)
    and its shapes on tiles: My shapes (the ones the person added, the
    latest first), Downloaded, and then the ready ones by their groups
    (Basic, Symbols, Nature, Animals and the rest). A tile is a card with
    corners of 14, at least 112 wide and 122 tall, 12 from the next: the
    shape 64 across, its name under it (13). The pointer over one edges
    it in the accent; pressed, its shape is added as from the popover and
    the gallery closes. An emblem (a round badge, among the shapes for
    patches there are to download) is shown with what's within its line,
    its circle and its words on their arcs, and added it's all of them:
    seven tenths of the hoop across, for its words to be of a size to
    sew; the ring and the circle in satin along them, the words ("YOUR
    TEXT", as the app says it) lettering as the Type tool's first is,
    over the top of the band between the two and round its bottom; all
    picked, a group by the shape's name, and one change to go back
    over. A drawing of lines (the Christmas trees, the pine sprig, the
    Christmas star and three of the snowflakes there are to download) is
    shown by its lines alone, thin, with nothing filled, and added it's
    those lines, one object sewn by hand (Manual: the needle goes down
    at every point drawn) at the size it was drawn, so its stitches are
    as they were made, or smaller where the hoop hasn't room for that:
    no more than nine tenths of the hoop across or down. The other
    button on one of the person's own, or on one downloaded, offers
    Delete. Escape, the round button and a press outside the panel put
    it away.
    - **Add a shape** asks for files (the system's dialog: SVG, PNG and
      JPEG, as many as wanted) and reads them apart from the window's
      drawing, a spinner in the button's place meanwhile. Each thing
      drawn apart from the rest in a drawing, or standing out from what's
      behind it in a picture, is a shape of the person's own, called by
      its file's name (numbered, where a file has several). Where the
      files have none: "No shape found", "Choose a drawing (SVG) or a
      picture with a shape that stands out from what's behind it.", OK.
    - **Get shapes** turns the panel to the catalog: the shapes in the
      `shapes` folder of the engine's repository, read as it stands on
      `main` each time (so a shape added there is there to download with
      no new version of the app). Its head has "Get shapes" and Done, a
      capsule in the accent, which goes back to the gallery, as Escape
      does. While it's read: a spinner and "Loading shapes…". Where it
      can't be: "Couldn't load the shapes", "Check the connection and try
      again." and Try again. Read, it has a field to search the shapes'
      names ("Search shapes", whatever the letters' case or accents) and,
      at the right, a choice of two in a rail 236 × 30 (the one chosen
      raised on the card color): New shapes, the ones the app hasn't, and
      All shapes. It starts on the new ones; on all, where none is new.
      The shapes are on tiles by the catalog's groups, as in the gallery
      (at least 128 wide, 146 tall), each saying under its name (12) what
      it is to the app: "In the app" after a check, in the secondary
      color, its shape at 55%; "Downloaded" after a ringed check, in the
      accent; or "Download" after `circle-arrow-down`, in the accent and
      semibold. Only one still to download can be pressed, and is
      downloaded by it: kept, and in the gallery's Downloaded from then
      on. Where nothing's shown: "No new shapes" / "The app has every
      shape there is.", or, searching, "No shapes found" / "Try another
      word.".
    - The shapes added lately, the person's own and the ones downloaded
      are remembered from one run to the next.
  - The tool in hand is white on a solid accent square. It's the app's,
    whichever tab is showing.
  - A tool with others behind it has a small corner turned up, bottom
    right. Held for 0.4 s, or clicked with the other button, it offers
    them beside it, each with its icon and its name, and its key at the
    row's right (12 medium, secondary), the one the place
    shows on the accent wash. One taken is in hand, and is what the place
    shows from then on. Escape, or a press elsewhere, puts them away.
    Shapes' place (since 0.3.16) offers Shapes and Smart Objects, Smart
    Objects with its icon and no key; either taken opens beside the place
    what a press of it opens (Smart Objects, above). There, a hold that
    brings them out is no press of the place when it's let go (a press
    let go within 0.8 s counting as a click), so what the place opens
    doesn't open over them; a press of the place while they're out puts
    them away and opens what it opens.
  - The gallery has no tools.
- **The panels**, 300 wide down a side of the work area, solid, with a
  line down the side the cloth is at: from under the bar to the foot, on
  which they stand (never over it, nor behind it), the tabs and the work
  area beside them. There are eight: **Layers**, what's in the design,
  **Sequence**, the order it's sewn in, **Stitch**, how what's
  picked is sewn, and five that are closed until they're asked for,
  in the View menu or by what they're for being taken up:
  **Lettering**, the words that are picked and how they're set,
  **Transform**, where what's picked is and how large,
  **Path**, the objects made from the ones picked,
  **Document**, what the design is sewn on and how, and **Agent**, an AI
  agent asked from inside the app (above, with its button in the
  tools' bar), which floats until it's docked and has, in its head,
  the agent it talks to where the others have their icon and name. What's said here of a panel
  is so of them all, and of each there'll be: it's what a panel does. Each
  is where it was put, on its own: at the right when the app first
  opens, the layers over the sequence and that over the stitch panel,
  and over them all, that first time alone, the Document panel, shown
  though it's one of the five, so that the machine and the hoop a
  design is made for are there to see. (The first time is when nothing
  is kept yet of the app's settings. Closed since, it stays closed;
  and settings kept by a version before this are as they were, the
  panel closed until it's asked for: this is never put over what
  someone set.) Or it's
  docked at the left, where it
  stands beside the tools; or let float (below). The button at the
  bar's right end puts those that are docked away. The app remembers
  where each is, and whether they're put away.
  - **Those at a side** stand one over the other, in the order Document,
    Layers, Sequence, Stitch, Lettering, Transform, Path, Agent (what
    the design is made for before what's in it) until they're put in
    another (below: an order someone made is kept, and a panel it
    hasn't comes after those it has), with a line between: they share the side's height
    alike, and one that's folded takes its head's alone and leaves the
    rest to the others. A side with none docked at it has no column, and the
    cloth has its room.
  - A panel's head, 40 tall with a line under it: its icon (`layers`,
    `list-ordered` for the sequence, Broidy's own needle and thread
    for the stitch panel, `type` for the lettering, `scaling` for the
    transform panel, or `file-sliders` for the document's; 18, in the
    text's color), 14
    from the left, and its name (16 bold) 8 after it; and at its right,
    8 from the edge and 2 apart, buttons that are their icons alone
    (28 × 28), from the left: the panel's own, if it has any (the
    layers' Add, and their order); then the menu; and last, at the
    panel's right, the pin. It has no close of
    its own: the bar's button puts the panels away, and the View menu
    closes one.
  - **Closed** in the View menu (§12), a panel is nowhere: not at its
    side, where the others have its room, not among the icons of
    those put away, not floating. Chosen there again, it's back where
    and as it was (docked, floating, folded), and there to see: the
    docked panels are brought back if it's one of them, and the clean
    view is turned off. The app remembers which are closed. With all
    of them closed there's nothing for the bar's button to put away.
  - **Put away**, the docked panels are a bar of their icons: 44 wide,
    solid, down the side they're docked at (beside the tools, at the
    left), from under the bar to the foot, with a line down the side
    the cloth is at; one at each side that has panels docked at it.
    Each panel has its icon there, a button 32 × 32 that's the icon
    alone, the first 6 from the top and 4 apart, in the order Layers,
    Sequence, Stitch. One panel is out at a time: another's icon pressed puts
    the first back. Pressed, it brings its panel out beside it, at the side
    that's the cloth's (its left, where the bar is at the right), 6
    from the bar: over the work area, which keeps its room, with the
    tile's corners, a line round it and the panel's shadow, 300 wide
    and 440 tall (less where there isn't the room), its top at the
    icon's and whole above the foot. The icon is in the accent on the
    accent wash while its panel is out; pressed again, it puts it
    back. Out, the panel works as it does docked; its head doesn't drag
    it about, and clicked twice folds it to the head alone (300 × 40,
    where it is, its icon in the bar still on) and opens it again, as
    it does the panel that floats. Folded there is its own to be:
    brought out, a panel is always open, however it was last left
    there and whether or not it's folded where it's docked, which it
    still is when the panels are shown again. The lower edge of its foot
    makes it taller or shorter as it does the panel that floats (the
    same arrow, the same least), no lower than 6 over the foot: it's
    the one height for both, which the app remembers. It stays out while the cloth
    is worked on. Its menu docks it again, or lets it float; an issue
    chosen in the list brings it out, to show its layer. It's not out
    when the panels are next put away, nor when the app is opened.
    An icon held and dragged up or down the bar (further than 6) is
    put over or under the others, as a docked panel is by its head:
    the pointer a closed hand, and the same line in the accent across
    the bar, between the icons it would go between. Let go there, that's
    its panel's place down the side from then on, put away or shown;
    let go where it was, nothing changes. Dragged, it isn't pressed:
    its panel stays in or out as it was.
  - **Pin** (`pin`), the last of the head's buttons, the first from
    the right: the pin filled while the panel is docked, shown or put
    away, and only its outline while it floats. Either way it's in the
    color the head's other icons are in, on no ground of its own but
    the quiet fill while it's pointed at: it isn't in the accent, nor
    on its wash. Pressed while it's filled, it lets the panel float,
    as Float in the menu does; pressed while it's an outline, it docks
    it at the side it was last
    docked at (the right, if it never was docked at the left), there
    to see. The app remembers that side.
  - **List in Sewing Order** (`arrow-down-0-1`), the layers' own,
    after their Add: off, as it is when the app is first opened, the layers are listed
    the last sewn at the top, as they lie on the cloth. Pressed, it's on
    (in the accent on the accent wash), and they're listed in the order
    they're sewn, the first at the top; pressed again, it's off. Each
    keeps the number it's sewn at either way. The app remembers which.
    That order and those numbers are the ones the design is really sewn
    in, as in the Sequence: where the Document panel's Group threads or
    Cap order make it other than the order the layers are listed in,
    the layers listed as they're sewn follow it, a row let go there is
    sewn before the object it was let go over, and with Cap order on no
    row is dragged there, under the same note as the Sequence has. As
    they lie on the cloth, they're listed and dragged as ever.
  - **Add** (`plus`), the layers' own too, the first of the head's
    buttons from the left, before their order: pressed, a menu under
    it with what there is to add to the
    design: **Reference Image…** and **New Folder** (both below).
  - **Panel options** (`menu`), before the pin: a menu under it with where
    the panel can be: **Dock Left**, **Dock Right**, **Float**, in
    that order. Where it is already isn't offered: the other two
    are. It moves that panel alone.
  - **Dragged by its head**, the docked panel is held, as a layer's
    row is: its head on the accent's soft wash, the pointer a closed
    hand, and a line in the accent (3, with a dot at its left end)
    across the side, between the panels it would go between: over the
    first whose middle the pointer is above, or under the last. Let go
    there, it's put there, over or under the others docked at its
    side, and the app remembers the order (the put-away bar of icons
    has it too); let go where it was, nothing changes. Dragged out
    past the side (16 beyond it), it's let float, as Float in its menu
    does, and follows the pointer from where the head was taken until
    it's let go: there it's left, floating. It takes dragging, further
    than 6: pressed and let go where it is, or held there, it stays as
    it is. A floating panel dragged by its head back over a side that
    has panels docked at it has the same line there, over everything,
    the panel too: let go there, it's docked at that side, between the
    panels the line was between; let go anywhere else, it floats on.
  - **Floating**, the panel is over the window, not beside the work
    area: 300 wide and 440 tall (less where the work area hasn't the
    room), solid, with the tile's corners (14), a line round it and the
    panel's shadow. It's first at the work area's top right, 12 from
    its edges (the sequence 24 to the left of that and 40 down, and the stitch
    panel as far again, so the head of each shows over the next), and is dragged about by its head (the hand open over it,
    closed while it's dragged) anywhere in the window: over the bar,
    the tabs, the tools and the foot too, but never past the window's
    edges, where it's kept whole. The cloth has the whole work area
    under it, and the panel is over whatever it's dragged onto, the
    bars under the cloth too; what's pressed or scrolled on the panel
    is the panel's alone. Of two that float, the one last pressed is
    over the other.
    - The lower edge of its foot (its last 5, and the line under it)
      makes it taller or shorter: the pointer is the up-and-down arrow
      over it, and dragged, the foot follows it, the head staying where
      it is. No shorter than its head, two rows and its foot (162),
      nor past the window's lower edge.
    - Where it floats and how tall it is are the app's to remember, by
      the panel's name ("layers", "sequence", "stitch"), each with its own: written down when it's let go, and as the app closes, so
      it's there the next time however the app was closed. A window
      that's smaller then shows it whole inside, and keeps what was
      remembered.
  - **Folded.** The arrow at the head's left, before the panel's icon
    (a button of 22, 8 from the panel's edge and 4 before the icon:
    Lucide `chevron-down` while the panel is open, "Collapse Layers",
    and `chevron-right` while it's folded, "Expand Layers"), pressed
    once; its head clicked twice (anywhere but on its buttons);
    or **Collapse** in its menu (under a line, after the places; it's
    **Expand** while the panel is folded): each folds the panel to the head
    alone: what it lists and the foot are
    gone, the head's buttons stay. The arrow pressed again, or the head clicked twice again, it's open
    as it was. Floating, it's the head and no more (300 × 40, no line
    under it, no edge to make it taller by; what was under the rest is
    the cloth's again), dragged about by it still, and as tall as it
    was when it's opened. Docked, the column stays, with the head in
    its place and nothing under it but the panel that shares the side.
    An issue chosen in the list opens the layers, to show its layer.
    The app remembers which panels are folded.
  - A panel's foot, 26 tall with a line over it, says the whole of
    what it lists (11, secondary), 14 from the left.
- **Layers.** In its panel:
  - Its foot: how many layers there are ("3 layers").
  - **Issues.** What's likely to go wrong when the design is sewn is
    found a moment after each change to it (the engine's checks, where
    they don't hold the window up; not while something's held down).
    Each layer one's about has a sign 12 across after its stitches
    (`triangle-alert` in the color of the worst of its own: `error`,
    `warning`, or secondary for a note), with what they are to hover
    for. The panel's head has none: the sign for them all, the whole
    design's among them, is at the right end of the window's foot,
    before the app's version (below), and opens the list. It's there
    with nothing found too, as a quiet check.
  - With nothing in the design, sewn or to draw over: "Nothing drawn
    yet." (13, secondary), in the middle, 20 under the head.
  - A row for each layer, 48 tall, with a line under it from 14 in (not
    the last); more than fit are scrolled. From the left: its thread, a
    strip 4 × 34 with corners of 2; where it comes in the sewing (12,
    secondary); a picture of it, 36 across with corners of 7 on
    `#F1EFEA`, its thread as it lies in lines of 1.2; its name (14
    semibold, cut short with an ellipsis) over how many stitches it is
    ("26 stitches", 11, secondary); then three buttons 28 wide, each its
    icon alone with what it does to hover for: its check (18), its eye
    and its lock (15).
  - One that's picked is on the soft accent wash; one pointed at, on the
    quiet fill.
  - A click on a row picks that layer out on the cloth, alone, whatever
    the tool in hand. With Ctrl held (⌘ on a Mac, where Ctrl does it
    too), it picks it with the ones picked already, or lets it go. With
    Shift held, it picks every layer from the one last clicked (or
    checked) through to it, in place of what was picked: with Ctrl held
    as well, besides what was picked. Its check (`circle-check` in the accent, or
    `circle` at 30%) picks it with the others checked, or lets it go.
  - Its eye takes it off the cloth and puts it back: off, it's
    `eye-off` in the accent, its picture, name and stitches at 40%, and
    nothing of it is sewn or counted in the foot, though its row still
    says how many stitches it would be. Its lock (`lock` in the accent,
    or `lock-open`) keeps the arrow from moving or changing it. Each is
    a change to go back over.
  - Clicked twice (the two clicks up to half a second apart, as the
    systems have it, everywhere in the app), or with F2 while it's the
    one picked, or with Rename in its menu, its name is typed in its row: a field on `field` with corners of 5 and the
    accent round it, the name all selected. Enter, or leaving it, keeps
    what's typed; Escape, or no name, leaves the one it had.
  - Right-clicked, a menu: Rename; Copy (another of it, sewn after it, a little
    down and to the right, and picked) and Delete (not for one that's
    locked).
  - **A text's letters.** The row of a layer that's a text has, before
    its three buttons, an arrow 22 wide (14, secondary: `chevron-right`,
    "Show the Letters of Bom" to hover for; `chevron-down` once
    they're shown, "Hide the Letters of Bom"; which texts are opened
    isn't kept with the design, and none is at first). Opened, its
    letters are listed under it, a row each, 34 tall, in the order
    they stand on their lines, line after line (a space isn't one,
    and letters of a script that run into each other are one row):
    a picture of the letter, 26 across with corners of 5 on `#F1EFEA`,
    set in 14 from the text's own, its thread in lines of 1, stood
    upright as it's read however the text is turned or set round an
    arc, at the size a line's height fits the picture (smaller, of a
    letter wider than that); what it says (13 semibold) and, 8 after
    it, how many of the text's stitches are its ("180 stitches", 11,
    secondary: the letters' together are the text's). At the right
    end of every letter's row but the last, a button 26 across on the
    quiet fill with corners of 7, "After letter 2", for **what the
    thread does after it on its way to the next letter**: its menu,
    as the Sequence panel's after an object (rows 230 × 30, a check
    at the one chosen, which is in the accent), has **Automatic**
    (Lucide `circle-dashed`, 15: left to Broidy, which cuts, carries
    or sews along as the way is long or short; what every letter has
    until something's said), **Trim After**, **Jump to Next** and
    **Run to Next**, with the pictures the sequence has. The button
    shows the one chosen: in the icon's ink while it's Automatic, in
    the accent once it's said; to hover for, "After this letter: Trim
    After". Each choice is one change to go back over, kept with the
    design, and the text stays a text: its words, font and size are
    changed as before, and what was said stays between the same two
    letters, counted along the lines, for as long as there are such
    letters. While the text is locked the button is at 35% and opens
    nothing. A click on a letter's row picks the text; the rows are
    on the soft accent wash with it, and at 40% while it's off the
    cloth. A letter of one straight stroke in a font of single lines
    (an I, an l, a hyphen) is a letter as any other is: its picture
    stood upright, and what's said after it done between it and the
    next (since 0.3.16: such a letter had a box with no width or no
    height, so a lone I in a text that was turned was pictured
    leaning, Trim After said between two hyphens or between lines of
    lone I's wasn't done, and a letter set close after a space could
    be taken for the space).
  - **Pressed and dragged**, anywhere on it but its buttons, a row is
    taken to be sewn earlier or later, as a row of the sequence is by
    its handle (below): once it's pulled further than 6, with no
    waiting, the pointer is the closed hand, the row is on the soft
    accent wash, and a line in the accent (2, with a dot at its left
    end) shows between which rows it would go; near the list's top or
    bottom, the list scrolls. Let go, the layer is sewn there: as far
    down the order as it's down the list where they're listed as
    they're sewn, as far up it where the last sewn is listed first.
    Where the row is one of two or more picked, they all go with it, one
    after another in the order they were sewn, and stay picked; let go
    over one of them, they go before the first sewn after it that isn't
    picked. One change to go back over. Let go where it was, nothing
    changes; pressed and let go within the 6, it's a click, and picks.
  - **A group** is objects picked and moved as one; it says nothing of
    when they're sewn. Made with Group (the selection's bar, §8, the
    Edit menu, Ctrl+G, or a layer's menu) of what's picked, two objects
    or more, it's called "Group 1", the next "Group 2". A click on the cloth on
    one of its objects, or the band round one, picks them all; a row
    clicked in the panel still picks that layer alone. Ungroup (the
    bar, the Edit menu, Ctrl+Shift+G, a layer's menu or the group's) lets what's
    picked out of its groups, the outermost of each, and leaves it
    picked. A group made of something that's in a group already holds
    that group whole; only the outermost has a row. Each is one change.
  - **A folder** is a stretch of the sewing with a name: what's in it
    is sewn together, one folder after another, and what's in none is
    sewn before them all. (It's what the engine, the design's file and
    an agent call a layer; here the layers are the objects.) **New
    Folder**, in Add, makes one, "Folder 1", the next "Folder 2", with
    what's picked put in it, and its name is typed at once, as a
    layer's is. One change.
  - **A group's or a folder's row**, over the rows of what it holds,
    34 tall: an arrow (14, secondary) that folds its rows away and
    brings them back ("Fold Group 1", "Unfold Group 1" to hover for;
    which are folded isn't kept with the design); its icon (15,
    secondary: `group`, or `folder`); its name (13 semibold) and,
    8 after it, how many it holds ("3 objects", 11, secondary); then
    the check, the eye and the lock a layer has, which here pick, hide
    and lock all it holds (a folder's eye and lock are its own, and
    what's in it is neither sewn nor moved while they're on; a group's
    are its objects', on when all of them are). The rows of what it
    holds are set in 14 under it, and a group's in a folder 14 more. A
    group whose objects aren't sewn one after another has its row over
    each run of them.
    - A click picks all it holds; with Ctrl held (⌘ on a Mac), with
      what's picked, or lets them go. Picked whole, its row is on the
      soft accent wash.
    - Clicked twice, or with Rename in its menu, its name is typed in
      its row, as a layer's is.
    - Right-clicked, a group's menu: Rename and Ungroup. A folder's:
      Rename; Move Up and Move Down (a place up or down the list among
      the folders, so sewn later or earlier, the one that can't go
      further at 35%); under a line, **Remove Folder** (the folder is
      gone, what was in it stays, in no folder) and **Delete Folder
      and Contents** (what's in it goes with it). Each one change.
    - A folder with nothing in it keeps its row, where it comes among
      the others.
  - A layer's menu has, after Delete, under a line: **Group** (at
    35% unless it's one of two things or more that are picked),
    **Ungroup** (at 35% unless it's in a group, which is the one let
    go), and **Move to Folder**, a menu of the folders by name, the
    one it's in at 35%, and under a line **No Folder**; where the
    layer is one of those picked, they all go. A row dragged and let
    go among a folder's rows is in that folder from then on, and one
    let go among rows in none is in none.
  - **A row dragged into a group** is the group's from then on, and so
    are the others picked with it, sewn where they were let go; one
    change. Where it's let go says which group:
    - On the group's own row, or between that row and the first under
      it: that group, the first under its row. It may be sewn where it
      was (the one just over the group's row, let go on that row): it's
      in the group all the same.
    - Between two rows of one group: that group (the innermost group
      the two are both in), so the group stays one run under its one
      row.
    - On the row of a group whose rows are folded away: that group,
      sewn after its last. Held there, the group's row is ringed in the
      accent (2, corners of 6).
    - Just over a group's row, or just under its last row: in none; but
      one of the group's own, let go under its last row, stays the
      group's. One of a group's let go anywhere else has left it, and
      the group keeps the rest.
    - A group that's wholly among the rows that go goes whole: into
      another group, it's a group in that group; among rows in none, it
      stays the group it was.
    The line that shows where a held row would go is over a group's
    row while the pointer hasn't reached that row (let go there, in no
    group), and under it once it has. In a group, the row is in the
    folder of the group's objects beside it. The Sequence panel's rows,
    dragged, change the order alone, and no group.
  - **Reference Image…**, in Add: the system's dialog asks for a
    picture (PNG, JPEG, BMP or GIF), and it's laid on the cloth to draw
    over: in the middle of the hoop, as large as goes in it with 5 mm
    to spare all round, at half its strength, called by its file's
    name. It's on the cloth under everything that's sewn (§8), is no
    part of the sewing, and is kept in the design's file. A file that
    isn't a picture is said to be none, with why, and nothing is laid.
  - **A reference picture's row**, under the layers' rows whichever way
    they're listed (the one over the others first): a layer's row, 48
    tall, in all but what it begins with. Where a layer that's sewn has
    its thread and its number, it has the button of how strongly it
    shows (`blend`, 15, in a button 28 wide, 10 from the row's left),
    and no number: it has no place in the sewing. Then a small picture
    of it, where a layer's picture is (36 across with corners of 7 on
    `#F1EFEA`, the picture whole within it, 3 in); its name (14
    semibold, cut short with an ellipsis), which is its file's until
    it's given another, over "Reference image" (11, secondary); and its
    check, its eye and its lock, under the layers'. It isn't counted
    in the foot, nor is it in the sequence.
    - It's picked as a layer is: a click on its row picks it, alone,
      on the cloth too (§8), on the soft accent wash; with Ctrl (or ⌘)
      held, with what's picked already, objects among it, or lets it
      go; with Shift held, with every row from the one last clicked
      through to it, the layers that are sewn and the pictures alike;
      and its check picks it with the others checked, or lets it go. A
      plain click on a layer that's sewn lets it go.
    - Its eye takes it off the cloth and puts it back, as a layer's
      does: off, `eye-off` in the accent, its picture and its words at
      40%. Its lock (`lock` in the accent, or `lock-open`) keeps it
      where it lies: locked, it isn't picked on the cloth, moved,
      turned, resized or deleted, and can be copied.
    - Clicked twice, with F2 while it's the one picked, or with Rename
      in its menu, its name is typed in its row, as a layer's is. It's
      that picture's alone: its file keeps its own name, and so does
      another picture laid from the same file.
    - Right-clicked, a layer's menu: Rename; Copy (another of it, laid
      right over it, 5 mm down and to the right, from the same file
      and called the same, neither hidden nor locked, and picked) and
      Delete (not for one that's locked). Deleted, by its menu or with
      the Delete key while it's picked, its file goes from the design
      with it, where nothing else is made from that.
    - **Pressed and dragged**, its row is taken as a layer's is, and
      let go among the pictures' rows: there it lies, over another
      picture or under it. It can't be put among the layers that are
      sewn: the pictures are under them all.
    - **Opacity** (the button, in the accent while its slider is open):
      pressed, a popover under it (the tile's corners, 16 in) with
      "Opacity 50%" (15 semibold) over a slider 150 wide between "0%"
      and "100%" (11, secondary), from not at all to the picture as it
      is, a step for each hundredth. The cloth shows it as the slider
      goes; however far it's dragged, it's one change to go back over.
      The button pressed again, Escape (which then leaves what's picked
      picked) or a press elsewhere (which does what it does there
      besides) puts the slider away.
    - Laid, shown or hidden, locked, named, copied, laid over or under
      another, moved, turned, resized, shown more strongly or less, and
      deleted: each is a change to go back over, and one the design
      isn't saved without. None of them has the stitches worked out
      again. Its place, how far it's turned, how strongly it shows,
      its name, and whether it's hidden or locked are kept in the
      design's file.
- **Sequence.** In its panel, the order the design is sewn in, a color
  block at a time: what the machine sews in one thread before it stops
  for the next.
  - Its foot, the whole of it in a line: how many color blocks, how
    many stitches, and about how long at the machine ("3 colors · 4,210
    stitches · ~12 min"; no time while there's nothing to sew).
  - With nothing in the design: "Nothing drawn yet.", as the layers
    have it.
  - A bar for each block, over the first object it sews: 30 tall, 6 in
    from the panel's sides and 8 under what's over it, on the quiet
    fill with corners of 8. From the left: its number at the machine
    (12 bold, white on an accent capsule 20 tall and at least 24 wide;
    "3–4" for an object that sews several threads, which is a block to
    itself); its thread, a dot 14 across with a faint line round it,
    and what it's called (13 semibold, cut short with an ellipsis): a
    thread of a maker's chart by its chart and its number there
    ("Madeira Polyneon 1557"), one of the app's own by its name
    ("Navy"), any other by its color's code ("#C70156");
    "Stop" (11, secondary, after `pause` at 12) where the machine stops
    for it with the thread it has; and at the right, how many stitches
    the block is (11, secondary).
  - A row for each object under its block's bar, 48 tall, as a layer's
    is: its thread, where it comes in the sewing, its picture, its name
    over its stitches, at 40% while it's off the cloth. At its right
    end, a handle (`grip-vertical`, 16, in a room 22 wide); before it,
    for every object but the last, the button of what the thread does
    once the object is sewn; and before that, for every object, its
    eye, in a room 28 wide, in a line down the rows.
  - **Clicked**, a row picks its object on the cloth, as a layer's row
    does: alone; with Ctrl (or ⌘) held, with the others picked, or lets
    it go; with Shift held, all from the one last clicked through to
    it, down the rows as they're sewn. A row whose object is picked, by
    it or anywhere else, is on the accent's soft wash, as in the Layers
    panel; pointed at, on the quiet fill.
  - **Its eye** (`eye`, 15, in the secondary text's color; `eye-off` in
    the accent while the object is off the cloth), as a layer's: "Hide"
    and its name to hover for, or "Show". Pressed, the object is taken
    off the cloth, or put back, one change to go back over; its row
    stays where it was, faded, under the bar of its block. An object
    that isn't sewn (hidden, or with nothing to sew) is listed with the
    objects of its thread about it, as it would be sewn: in the block
    before it, where that's its thread with no stop between; or else in
    the one after it, whose bar is over it then; or else (its block all
    hidden) under a bar of its own, which stays where the block's was:
    with no number, at 40%, and "0 stitches", as the machine doesn't sew
    it. Where the objects either side of it are sewn as one block, it's
    in that block. A bar counts the stitches of what's sewn.
  - **After an object** (28 × 28, on the quiet fill with corners of 7,
    its picture in the icons' color while it's left to the plan and in
    the accent once something's said of it; "After this object" and
    which it is to hover for): pressed, a menu under it with the five
    there are, each its picture and its name, the one chosen in the
    accent with a check: **As Planned** (`circle-dashed`), left to the
    plan, as it is until told otherwise: sewn straight on to a next
    object a hop away, or where the thread blends into what's there,
    and cut elsewhere; **Trim After**, the thread cut, however near the
    next is; **Jump to Next**, carried over to the next object; **Run to
    Next**, sewn along to it; **Stop**, the machine stopped, which makes
    what's sewn after a block of its own. One chosen is a change to go
    back over. The Stitch panel's End says the same of what's picked.
  - **Dragged by its handle** (the hand open over it, closed while it's
    dragged), or pressed anywhere else on it but its button and pulled
    further than 6, as a layer's row is, a row is on the soft accent wash and a line in the accent
    (2, with a dot at its left end) shows between which rows the object
    would be sewn; near the list's top or bottom, the list scrolls. Let
    go, it's sewn there, and the blocks are what that order makes them:
    one change to go back over. Let go where it was, nothing changes.
  - **A block's bar dragged** (the hand open over it, pressed anywhere
    on it and pulled further than 6) takes all that's under it, to its
    next bar: the bar and its rows on the soft accent wash, and the
    same line in the accent shows before which block they'd be sewn.
    Let go, they're sewn there, one after another in the order they
    were, before the first object of that block (or last, past the
    last): one change to go back over. Let go where it was, nothing
    changes.
  - The rows are in the order the design is really sewn in, which the
    Document panel's Group threads and Cap order make other than the
    order the layers are listed in. A row let go is sewn before the
    object it was let go over, whichever layer that is. With **Cap
    order** on, the order isn't set by hand: the handles are at 35%,
    no row nor bar is dragged, and over the list a note says so (11.5, secondary:
    "Cap order is on: the order is set for you. Turn it off in the
    Document panel to order by hand."). What the thread does after an
    object is chosen as ever.
  - **In its head, the Gantt chart's button** (`chart-gantt`, 28, the
    sequence's own, before the panel's menu; "Gantt Chart" to hover
    for): lit while the chart is shown under the cloth; pressed, it
    shows it, and pressed again closes it, as View › Gantt Chart does.
- **The Gantt chart.** The sequence against the time it takes to sew:
  a strip under the cloth, on the foot, from the tools to the panels,
  on the bars' ground with a line over it. It's closed until it's asked
  for (the Sequence panel's button, or the View menu), the app
  remembers that it's shown, and the clean view hasn't it. The cloth
  has the room that's left over it, and the panels that float, float
  there.
  - 200 tall to begin with. Its top edge (5, the pointer an up-and-down
    arrow over it) is dragged to make it taller or shorter: no shorter
    than 112, no taller than six tenths of the room it and the cloth
    have. The app remembers how tall.
  - **Its head**, 32: `chart-gantt` (16), "Gantt Chart" (13 semibold),
    then the whole of the sewing in a line, as the Sequence's foot has
    it (11, secondary; "Estimated time to sew, at 600 stitches a
    minute" to hover for); and at its right end the round grey button
    that closes it ("Close Gantt Chart"). While its time is zoomed
    (since 0.3.16; below), before that button, 8 apart: how near, as
    so many times the whole ("2.7×", "12×": to a tenth under 10, whole
    from there; 11, secondary; "Zoom" to hover for), and the button
    that fits the whole again (`maximize-2`, 24, the cloth's Fit the
    hoop's own; "Fit the whole sewing"). With the whole in sight
    neither is there, and the head is as it was.
  - **Down its left**, 220 wide (no more than 38% of the strip), what
    the Sequence lists, in the order it's sewn: a color block's row, 26
    (its number at the machine, 11 bold, white on an accent capsule 18
    tall; a dot of its thread, 12 across; what the thread's called,
    12.5 semibold), and under it a row for each of its objects, 24
    (where it comes in the sewing, 11, secondary; its name, 12.5). An
    object that's hidden or sews nothing is at 45%, under the block's
    row the Sequence has it under; a block that isn't sewn has no
    number, the rest at 40%, and nothing in the chart. The rows scroll,
    names and chart as one, once they don't fit.
  - **Beside them, the chart**, under a line of time 22 tall that
    stays while the rows scroll. Time starts at the first stitch, 10
    in from the chart's left, and the whole of the sewing fits the
    width, with 64 kept at the right for the last bar's time. Marks
    along it no nearer than 72, at 1, 2, 5, 10, 15 or 30 seconds, 1, 2,
    5, 10, 15 or 30 minutes, 1 or 2 hours, and (since 0.3.16, zoomed
    in) at 0.1, 0.2 or 0.5 seconds, each with its time as a clock has
    it ("0:45", "12:05", "1:02:10"; 10.5, secondary) and a faint line
    down the chart. Marks less than a second apart have the tenth after
    the seconds, every one of them, in the language's own point
    ("0:45.0", "0:45.5", "1:02:10.2"; in Portuguese "0:45,5").
  - **Zoom** (since 0.3.16; item 26 of the user's list for it). The
    time is looked at nearer about where the pointer is, the time under
    it staying under it: ⌘ and the wheel (Control on Windows and
    Linux), or a pinch of the trackpad, over the chart (its line of
    time or its bars; not the names down the left). Fully out, the
    whole of the sewing fits, as above, and it goes no further out. It
    goes as far in as a tenth of a second, a stitch at the 600 a minute
    the times are reckoned at, being 72 wide, as near as marks may be:
    a mark at every stitch, and the needle (below) a mark on at each
    stitch, nothing on the chart being finer than a stitch to look at
    nearer; a design sewn in less time than fits that way isn't zoomed.
    Zoomed in, a sideways scroll (Shift and the wheel; a trackpad's,
    sideways) moves it along, no earlier than the first stitch at its
    10 and no later than the last at its 64. Up and down the wheel
    scrolls the rows, as ever: a scroll more sideways than up and down
    is the chart's, one more up and down the rows'. Bars, lines, waits
    with their signs and what they say hovered, how long each takes, the
    marks and the rows hovered are as at the whole, at any zoom, cut
    off at the chart's edges. The head says how near and fits the whole
    again (above). The zoom isn't remembered: the chart is the whole
    when the app opens, and it stays as it's zoomed while the app is
    open, as so many times the whole of the sewing there is (a design
    changed, or another tab's, is looked at as near, kept within it).
  - **The player's needle** (since 0.3.16; item 26). While the player
    is open on the design that's showing, a line in the accent, 2 wide,
    down the whole chart, the line of time included, with a head at the
    line of time's top (a triangle pointing down, 10 across and 7
    tall): at the time the stitch the player is at is sewn, reckoned as
    the chart's times are (each stitch a tenth of a second at 600 a
    minute, after the waits before it), so at a block's last stitch it's
    at the end of the block's line, and from there to the next stitch it
    goes over the wait between. It moves as the player sews, steps,
    goes a thread on or back, or is pressed or dragged along its bar;
    with the player shut there's none. **Zoomed in, the chart follows
    a needle in sight**: as it goes out of the chart's sight, sewn on
    or stepped, the chart goes along to have it a tenth of the way in
    from the side it went out by, and so as the player opens on a
    needle out of sight; but a needle the chart was moved along or
    zoomed away from is left out of sight, followed again once it comes
    back into sight, by itself or by being looked for.
  - **An object's bar**, 14 tall with corners of 3, in its thread with
    a faint dark line round it: from when its first stitch is sewn to
    when its last is, no narrower than 2; after it, how long that is
    ("45 s", "1 min 20 s", "1 h 05 min"; 10.5, secondary). An object
    sewn in several threads has a bar for each, in that thread. **A
    block's line**, 4 thick, in its thread, over all its objects, with
    how long the block takes after it (10.5 medium).
  - **What the machine waits for** between them is a band down the
    whole chart, the text's color at 4% for a cut of the thread (8
    seconds) and at 8% for a change of thread or a stop (30 seconds
    each), since nothing is sewn then: so the chart ends at the time
    the foot says. On the line of time, at the band's right end where
    there's room, its sign (12, secondary: `scissors`, `palette`,
    `circle-pause`; a mark's time gives way to it), and hovered there,
    what it is and how long ("Color change · 30 s").
  - **A row hovered** is on the quiet fill, and says the object's
    name, from when to when it's sewn, how long and how many stitches.
    **Clicked, it picks its object on the cloth**, alone; the rows of
    what's picked are on the soft accent wash.
  - With nothing to sew: "Nothing drawn yet.", in its middle.
- **Stitch.** In its panel, how what's picked is sewn: the kind of
  stitch it is, and everything there is to set of that kind. What it
  shows is 14 in from the panel's sides and 12 under its head, and is
  scrolled where there's more than fits.
  - Its foot: what's picked in a line, its kind and how many layers
    ("Fill · 2 layers"; the layers alone where they're of more than one
    kind; nothing with nothing picked).
  - **The kinds**, a tile each, four to a row and 6 apart: Fill, Satin,
    Run, Contour; Blanket, Appliqué, Meander, Cross-stitch; Tartan,
    Pattern Fill (where Motif was, since 0.3.14: see below), Couching
    (since 0.4.1), Manual, Flow Run: thirteen. They were twelve from
    0.3.14, when Ripple's tile went and Contour became the one for both
    (see Contour's Coverage below) and Flow Run came (see a flow's rows
    below; its picture is four short bent strokes); Couching's came in
    0.4.1, between Pattern Fill's and Manual's (see Couching below; its
    picture is a line with three triangles on it, each pointing along
    it, and with the pointer on it the tile says what couching is). A tile is 56 tall on the quiet fill with
    corners of 10: the kind's picture (30 × 22, drawn in lines of 1.7 as
    the iPad app draws it) over its name (10.5 medium; 9.5 where it's
    too long for the tile). The kind of all that's picked is in the
    accent on the accent wash with a line of 1.5 round it. Another
    pressed sews what's picked as that kind, set as that kind usually
    is, and names each object for what it is now ("Contour 1";
    lettering keeps what it says): one change. A line sewn as a kind
    that covers an area is closed to be one, and what has no area isn't
    changed; sewn as Manual, one with curves in it is the corners of the
    line it follows, a stitch at each. The tiles are at 40% and can't be pressed with nothing
    picked that can be changed (what's locked can't), or with a photo
    picked: a photo is sewn as a photo.
  - With nothing picked, under the kinds: "Select an object to change
    its stitch." (11.5, secondary).
  - **An eye** (since 0.3.15, the first of the smart objects; the
    user, 2026-12-16, from their specification of the Eye Generator,
    its Phase 1): where what's picked is an eye made by the Eye
    Generator, all of it and nothing else, the panel shows what the eye
    is set as in place of the kinds and all under them, and its foot
    says "Eye Generator · 6 layers". At the top a line of what it is
    (11.5, secondary): "Moved, turned or resized, the eye is made again
    to suit its size; a part changed by itself makes it an ordinary
    group." Then sections, each under a rule with a head 30 tall that
    folds it shut and open again (a chevron, its name in 12.5
    semibold; shut sections are remembered while the app is open):
    - **Eye Pair** (since 0.4.0; item 9 of the user's list for it,
      "Eye: a pair of eyes", from §15 of their specification), the
      first section. Of one eye, a switch alone, **Generate Pair**: on,
      the eye is made a pair, one change: two eyes made as one smart
      object (`EyePair`), about where it was (the pair's middle, half
      way between their inner corners, where the eye's middle was;
      turned and turned over as it was), as far apart as it's wide, the
      eye its right one and the left the right turned over, so their
      inner corners face each other. The foot then says both eyes'
      parts ("Eye Generator · 12 layers"), each named by its side
      ("Left Sclera", "Right Iris"; in Portuguese "Íris do olho
      esquerdo", each language's own way), and they're sewn a part of
      both at a time (both whites, both irises…), so a pair takes as
      many threads as one eye. Of a pair: Generate Pair, on (off, it's
      one eye again, its right one, where the pair's middle is; one
      change); **Eye Separation**, 1 to 150 mm by 0.5, the room between
      the eyes' inner corners; **Pair Rotation**, −180° to 180°, the
      pair turned whole; then switches, each one change: **Mirror
      Geometry** (the left the right turned over; off, the same eye
      twice, side by side), **Linked Properties** (the sections below
      set both eyes; off, each is set by itself, beginning as it was,
      and under the switches **Eye**, a segmented pick of Left Eye and
      Right Eye, says which the sections below show and set), **Shared
      Gaze Direction** (both look the same way on the cloth, neither
      crossed nor apart; off, each the other's mirror image, both in or
      both out) and **Shared Light Direction** (both lit from the same
      place on the page, their highlights on the same side of each,
      however the pair's turned; off, each from the mirror image of
      the other's light, across the line between them); then **Unlink
      Pair**, a capsule, and under it (11.5, secondary): "Its two eyes
      become eyes of their own, each set and moved by itself." Pressed,
      the two are eyes each in a group of its own, set as they were in
      the pair and where they were, their parts the same objects: the
      left in the pair's group, with its name, the right in a new one
      beside it named as a new eye is ("Eye 2"); one change. All an
      eye is set to since 0.4.0 is on both eyes (the pupil's shape,
      the pattern and inner ring, the expression, the eyebrow and the
      lid's shading), the left's turned over with it where it's
      mirrored, so an expression reads the same on both: a happy pair
      smiles on both sides, an angry pair's eyebrows come down toward
      the middle; Unlink Pair keeps them on both eyes. Of a pair,
      General's Rotation leans each eye by itself, the left the other
      way, and there are no Flip rows: the pair is turned over whole, as
      anything is, from the Transform panel or the bar. Where it differs
      from the specification: as it comes it's as far apart as the eye
      is wide, not 20 mm, so a teddy bear's 4 mm eyes and a person's
      40 mm ones each look a pair; its Linked Properties and Independent
      Adjustment are one switch (off is independent adjustment); each
      eye is placed by the pair (the separation, the pair's turn, its
      own lean), not moved about by itself, which Unlink Pair is for;
      and the separation has no handle on the cloth.
    - **General**: Style, a box that says the style it's set as and
      opens on the seven (Cute, Animal, Cartoon, Realistic, Anime, Cat,
      Sleeping; until 0.3.16 the four in a segmented row, which seven
      don't fit), one chosen making it that style as the style comes,
      where it is and as wide (of a style that comes otherwise shaped,
      it's as high as an eye of that style is for its width: a closed
      eye 12 wide is 4.5 high, an open one 10, a person's 6, an anime
      one 13.7); Preset, a box that opens on the sixteen presets,
      saying Custom where it's none of them, one chosen setting it as
      that preset where it is and at its size; Width and Height, 2 to
      60 mm by 0.5; Rotation, −180° to 180°; Flip horizontal and Flip
      vertical, switches.
      **Presets of one's own** (since 0.4.0; item 9 of the user's list
      for it): the Preset box's list (a menu, in the look of the app's
      menus, open till one's chosen, a press is away from it or Escape
      is pressed, which leaves the eye picked) has after the sixteen,
      under a rule and a heading (11.5 medium, secondary) **My
      presets**, the person's own, each by its name, lit where the eye
      is set as it, the box then saying its name; one chosen sets the
      eye as it was kept, where the eye is, as large and as turned
      (`Eye::set_as`), one change. At the list's foot, under a rule,
      **Save as Preset** keeps the eye as it's set, named "Preset 1"
      (the first number none has, in the app's language: "Predefinição
      1"), and puts a field over its name at once, the name taken
      whole by what's typed: Enter keeps what's typed (nothing but
      spaces leaves it as it was), Escape leaves it as it was. Each of
      them, pressed with the other button, has a menu of **Rename** (the
      field again) and **Delete** (gone at once). They're kept with the app's
      settings, not in the design, so they're there in every design and
      window, and it's the eye's settings that are kept, its style,
      threads and the rest: of a pair, those of the eye the panel shows
      (both, while they're linked), not the pair's separation, turn or
      switches; one chosen for a pair sets that eye, or both.
    - **Shape**: Roundness, 0 to 100% (an almond with a point at each
      corner at 0, an ellipse at 100%; a closed eye's, how round its
      lid dips); and, open, Look across and Look down, −100% to 100%,
      where the iris and pupil sit: since 0.3.16 each its name with
      what it's at in a field 58 × 20 at its right (12.5 medium, set
      right, as the Transform panel's), to type in ("-50", "−50 %",
      "12,5"; Enter or the keys leaving it, one change; Escape leaves
      it), over its slider. The handle on the cloth sets them too (see
      the cloth's overlays), the fields and sliders going with it.
    - Open, since 0.4.0 (item 80 of the Eye Generator's list),
      **Expression**, a section of its own with no switch: Expression,
      a box saying the one chosen that opens on eight (a screen reader
      hears "Expression: Neutral"), Neutral, Happy, Sad, Angry,
      Surprised, Sleepy, Curious and Friendly, Neutral as an eye comes;
      and, but for Neutral, Intensity, 0 to 100% (half way until it's
      set), one change when it's let go. Each chosen is one change;
      what's set elsewhere in the panel is kept, the expression moving
      what's made and not what's set. How it's made is in the Eye
      Generator's row of the work area's table.
    - Open, since 0.4.0 (item 81), **Eyebrow**, a section of its own
      with a switch at the right of its head, off as an eye comes; on:
      its Color (a part's, the line's thread until another's chosen),
      Shape (Arched, Soft, Straight, Angled, a segmented row), Thickness
      (0.4 to 4 mm by 0.1, in the unit in use), Height Above (10 to 100%
      of the eye's height) and Stitch (Satin, Running, a segmented row).
      Where the eye's too small for it, the line under the panel says
      it isn't sewn at this size, as of any part.
    - Open, **Sclera**, **Iris** and **Pupil**, each with a switch at
      the right of its head that leaves the part out and puts it back:
      its Color, a dab of the thread with its name that opens the
      threads as the tartan's stripes do; the iris's and pupil's Size,
      as a share of what they're in (the iris of the opening, 10 to
      100%; the pupil of the iris, 5 to 100%; a slit's, how wide it
      is), and Shape, Round or Oval (the pupil's, since 0.3.16, Round,
      Oval or Slit: an upright slit, a cat's or a snake's, nearly as
      tall as the iris, pointed at its ends, inside the iris and the
      opening wherever the eye looks; a satin from 1.7 mm across at its
      widest, and narrower, since 0.3.16, item 54 of its list, a line
      down its middle in the pupil's thread, a running stitch sewn three
      times, where until then it was made 1.7 mm wide, wider than it
      was set, or, thinner still, left out). Since 0.4.0 (item 84 of
      the Eye Generator's list) the pupil's Shape has five: Round,
      Oval, Slit, **Horizontal Slit** and **Rounded Rectangle**; five
      don't fit the panel's width as a segmented row, so it's a box
      saying the one chosen, with a chevron, that opens on them (a
      screen reader hears "Shape: Round"), as Style's is. A horizontal slit is a goat's: an upright slit laid
      level, as long across as an upright one is tall and as thick as
      its Size makes it, sewn as one is (a satin from 1.7 mm thick, a
      level line in the pupil's thread sewn three times under that,
      nothing cut for it in the iris and no underlay of its own over
      it); a rounded rectangle is a bar wider than tall, its sides
      straight and its corners rounded, as wide as its Size's share of
      the iris and never more than 0.62 of that as tall, a satin up to
      3.5 mm tall and a fill taller (a satin's blunt ends would crowd
      its stitches), and under 1.7 mm tall a level line as a thin slit
      is. Both are inside the iris, on the 1/2048 mm grain,
      and go with it where the eye looks, cut by the opening as the
      round one is; the iris round either is a fill wherever one isn't
      too narrow (a satin there would gather into a knot of strokes),
      a shaded iris's teeth are smooth along a level slit (its satin is
      sewn over them), nothing is cut from a bar for a light, and a
      light sewn as a fill that would all but touch a bar's edge is
      drawn onto it, a sliver of iris between the two reading as a
      gap; an eye of 0.3.16 or before, and Round, Oval and an
      upright Slit, are kept in the file as 0.3.16 kept them (the
      shape is written only for the two new ones).
      Since 0.3.16 the iris has under its Shape:
      Shading, Solid, Outward, Inward (its own thread all over; its own
      at the pupil shading out to another at its rim; or its own at the
      rim shading in), and, shaded, **Shades to**, the other thread, as
      a part's Color is (a dab that opens the threads; a screen reader
      hears "Shades to: …"; since 0.3.16, item 48 of its list, its
      bands meet in long and short stitches, as the Eye Generator's row
      of the work area's table says, with nothing to set for it); where
      it's too small to shade, a line
      under it (11.5, secondary): "Too small at this size to shade:
      sewn in the iris's own thread."; then **Iris Rim** and **Iris
      Fibers**, switches: a line round the iris's rim in the pupil's
      thread, and fibers from the pupil out in a shade of the iris's
      thread, each sewn where the eye is large enough for it (below,
      said as not sewn at this size). Since 0.4.0 (item 82 of the Eye
      Generator's list) the fibers' switch is gone, and under Iris Rim
      are: **Rim Width**, while the rim is on, a slider 0.1 to 3 mm in
      the unit in use (until it's set, as wide as 0.3.16 made it by the
      eye's size); **Pattern**, a box saying the one chosen that opens on
      six (a screen reader hears "Pattern: Solid"): Solid (none), Radial
      (0.3.16's fibers, which an eye with them shows), Natural Fibres,
      Spiral, Two-Tone and Irregular Fibres; with a pattern, **Amount**
      (10 to 100%), **Variation** (0 to 100%), **Spacing** (0.4 to 4 mm,
      in the unit in use), **Length** (10 to 100% of the ring) and, for a
      spiral alone, **Turn** (−80° to 80°), each shown as the pattern has
      it until it's set; **Inner Ring**, a switch; and, where the iris is
      in one thread and a pattern but Radial or the inner ring is on,
      **Pattern Color**, a part's Color row (a shaded iris's are in its
      Shades to thread). How each is sewn is in the Eye Generator's row
      of the work area's table. **Highlights**: Count, None, One,
      Two; their Color, Size (5 to 60% of what they're on), the
      second's Second size (5 to 30%) and Light from, 0° to 360°.
    - **Outline**, open, with its switch; **Lid**, closed: Color and
      Width, 0.2 to 3 mm by 0.1. Under them, on a person's eye
      (Realistic) alone, **Lid Crease** (since 0.3.16, item 49 of its
      list), a switch, on as the style comes and off on an eye kept
      before it: the fold over the upper lid, a running stitch once in
      the line's thread, from a little way out of the inner corner to
      near the outer, 0.6 mm over the lid's line at its ends and higher
      over its middle, sewn with the line (none with the Outline off)
      and from 8 mm the smaller way across (under that it's said as not
      sewn at this size). The other styles have no row for it. Since
      0.4.0 (item 83), on an open eye, **Lid Shading**, a switch
      under them, on as a person's eye comes and off as the others do
      (and off on an eye kept before it): the shadow under the upper
      lid, sewn with the line (none with the Outline off); on, **Shading Color** under it, a
      part's Color row (a screen reader hears "Shading Color: …"), the
      line's thread until another's chosen. Under 8 mm, or where the
      lid has room for fewer than six strokes, it's said as not sewn at
      this size.
    - **Lashes**: Count, 0 to 12, and Length, 0.5 to 6 mm.
    - **Lower Lashes** (since 0.3.16), of a style that has them alone
      (Cartoon, Realistic, Anime; a bear's, a dog's and a cat's have
      none, and a closed eye its own), with a switch at the right of its
      head: Count, 1 to 12, and Length, 0.5 to 6 mm, from the lower lid
      toward the outer corner, in the line's thread. As they come, since
      item 53 of its list, long and many enough to be seen once sewn: a
      cartoon's 5 of 2 mm, a person's 6 of 2.4, an anime eye's 3 of 2.2,
      the Realistic Blue preset's 7 of 2.8 and the Magical Girl's 3 of 2
      (until then 4 of 1.2 mm, lost in the line under the eye; the
      Realistic Blue's 4 of 1.4, the Magical Girl's 2 of 1). The stitch
      is as it was, a running stitch as the upper lashes'. An eye kept
      with them keeps what it was set to.
    - Under a rule, where a part isn't sewn at this size, a line that
      says so ("Not sewn at this size: Highlight 2."); then **Convert to
      Editable Paths**, a capsule, and a line under it: "Its parts become
      objects of their own, to change one by one, and it's no longer an
      eye to set here." Pressed, the eye is an ordinary group of its
      parts, picked still, the kinds showing again: one change.
    Only what the style has shows (a closed eye has no Sclera, Iris,
    Pupil, Highlights or Look). A slider is tried out as it's dragged,
    the eye made again as it goes, and is one change when it's let go;
    a switch, a choice or a thread is one change. The eye stays picked
    whole as it's made again, through a change gone back over too.
    **Agents** (since 0.4.0; item 9 of the user's list for it, "Eye:
    tools for agents", as the flower's are) make and set eyes and pairs
    as the tool and this panel do, through the MCP server, here and on
    its own: `add_eye` makes one from a preset or a style (a Cute one at
    the middle of the hoop where nothing's said), a pair with `pair`,
    named as the tool names one ("Eye 2", its parts Sclera, Iris and so
    on, a pair's by their side, in the app's language), one change;
    `update_eye`, given the eye's group or any part of it, sets only what
    it's given, as this panel does (a preset keeps where it is and how
    large; a style keeps where it is, its width and its threads; `pair`
    makes an eye a pair, or a pair one eye again, as Generate Pair does),
    made again as one change, each part keeping its id and name;
    `unlink_eye_pair` is Unlink Pair; `convert_to_paths` is Convert to
    Editable Paths. Every setting here is one of theirs, by the name the
    engine keeps it under (`iris_size`, `pupil_slit`, `lower_lash_count`…;
    a pair's `separation`, `pair_turn`, `mirror`, `linked`, `shared_gaze`
    and `shared_light`, and, of a pair whose eyes aren't linked, `side`
    for which eye a call sets), each refused with what it takes where
    it's given otherwise, by the engine's own ranges (a width from 1 to
    400 mm, lashes a whole number from 0 to 30, the light from −360° to
    720°), which go past where the sliders here stop, as a flower's do;
    Look across and down are one setting, `look`, a pair of shares
    `[across, down]` each from −1 to 1. `get_object` on the group or a
    part says it's an eye and gives all it's set as in the same names,
    to give back whole (a pair's with `pair` and its own settings, and
    its left eye's apart, `left_eye`, where they aren't linked). A
    preset of one's own isn't theirs: those are the person's, kept in
    the app's settings. They're offered where a design is held whole and
    shows its groups, as here, and not to the iPad app's server.
  - **A flower** (since 0.3.15, the second of the smart objects; the
    user, 2026-12-17, from their specification of the Flower Generator,
    its Phase 1, set as the eye is: what each part is sewn in and with
    is set here and kept on the flower, and a petal changed by itself
    makes it an ordinary group): where what's picked is a flower made
    by the Flower Generator, all of it and nothing else, the panel shows
    what the flower is set as in place of the kinds, as an eye's, and
    its foot says "Flower Generator · 6 layers". At the top: "Moved,
    turned or resized, the flower is made again to suit its size; a
    part changed by itself makes it an ordinary group." Then sections
    that fold as the eye's:
    - **General**: Style, Daisy, Wildflower, Forget-me-not, Cherry
      Blossom, Sunflower (a box, since they don't fit side by side), one
      chosen making it that style where it is and as large, its threads,
      stem and leaves kept; Preset, a box of the seven, saying Custom
      where it's none of them; Width and Height, the head's, 3 to 150
      mm by 0.5; Rotation, −180° to 180°; Flip horizontal and Flip
      vertical.
    - **Petals**: Count, 3 to 48; Shape, Round, Oval, Pointed, Notched
      (Notched with no notch set has one of 16%); Length (how far in
      from the head's edge a petal begins, 20 to 100% of the way to the
      middle), Width (at its widest, 20 to 200% of the room each has
      round the head: over 100% one over the next) and Root width (5 to
      100% of its widest); Notch, 0 to 50% of its length, for Notched
      alone; Rotation, how far the petals are turned round the middle.
    - **Center**, **Border** (only with a center) and **Stem**, each
      with a switch at the right of its head that leaves the part out
      and puts it back: its Color (a dab of the thread that opens the
      threads, as the eye's); the center's Size, 5 to 80% of the head,
      and (since 0.3.16, the user's item 10, from their specification's
      Centre Offset X / Y) Offset X and Offset Y, −50 to 50% each, how
      far its middle is from the head's, a share of the head's half
      width and half height (right and down are more; 0% to begin with,
      and set back to 0% by a style or a preset chosen);
      the stem's Length, 2 to 100 mm, Width, 0.2 to 5 mm, Curve, −100 to
      100% (bowed left or right), and Taper, 0 to 100% (how much
      narrower at its foot). **Leaves** (only with a stem), with its
      switch: Color, Count 1 to 8, Shape (Oval, Pointed), Length 1 to
      40 mm and Width, 15 to 100% of its length.
    - **Appearance**: Stitch, Auto, Outline, Satin, Fill (segmented):
      Auto a satin where a petal is narrow enough and a fill where it's
      wider, Outline each petal's line where it shows (the cloth inside),
      Satin across each petal from its root to its tip, Fill a fill
      (a Notched petal, a Cherry Blossom's, is a fill wherever it's
      wide enough for one, its notch showing, and where it's too narrow
      a satin across it with its notch sewn over, whichever of the four
      is chosen but Outline, since 0.4.1: until then a satin along the
      strokes found in it came first, whose stitches fanned out from one
      place under the notch, and a Cherry Blossom from 8 to 11.7 mm
      across showed no notch and had more thread there than the cloth
      takes, told as too dense at most of those sizes; one of another
      size is sewn as it was);
      a satin petal cut back under the center begins across its foot,
      from side to side where both its sides have come out from under
      the center, since 0.4.1 (until then at the corner of its foot that
      came out first, from where its stitches fanned out across the
      whole foot and leaned all the way up the petal: a Sunflower from
      54 to 86 mm across, a Wildflower from 34 to 43 and the Chamomile
      preset from 90 had more thread there than the cloth takes and
      were told as too dense; the petal is the same shape, its stitches
      straight across it, 3 to 9% fewer of them), and in Outline a
      petal's line that's a length of thread by itself, cut before it
      and after, has at least the four stitches a run needs to hold,
      shorter ones than a line's 1.2 mm where it's that short, since
      0.4.1 (a rose's third petal from 6.5 to 9.5 mm and the Tiny Baby
      Flower's petals at 4 mm were sewn in two or three and told as runs
      too short to hold; where under 2 mm of such a line would be sewn,
      it isn't);
      Direction, Along or Across, the way a fill's rows go (not with
      Outline); the petals' Color; and Palette, a box of Soft Nursery,
      Classic Wildflower, Lavender Garden, Vintage Botanical and
      Minimalist Neutral, each setting every part's thread at once,
      saying Custom where the threads are none of them.
    - **Optimization**: Detail, Auto, Minimal, Standard, Detailed (Auto
      as its size suits: the least under 8 mm across, all of it over
      40); Cut back hidden parts, a switch, on to begin with (what's
      under a large part sewn over it reaches only Overlap under it, and
      a sliver of cloth between two filled petals too narrow to show
      cleanly is filled, and so is, since 0.4.1, the pocket of cloth two
      petals' feet and the center close in between them where the feet
      stand off the center, however wide: until then only its end
      between the two petals was, the rest showed, and the checks told
      of a gap beside the center on the larger flowers, the Soft Poppy
      from 47 mm across, the Forget-me-not preset from 88, the Cherry
      Blossom from 102, the Botanical Cosmos from 104); Overlap, 0 to
      1 mm by 0.05, with it on.
    - **Variation**: Variation, 0 to 100%, how much the petals differ in
      length, width and where they stand; Seed, 0 to 999, the same seed
      the same flower; Regenerate, a capsule, the next seed.
    - Under a rule, what isn't made as asked at this size, each a line:
      "Not sewn at this size: Border." (a part, every leaf with Leaf),
      and "Simplified at this size: 8 petals, no notches, no variation,
      wide petals filled." (fewer petals than asked, where there's no
      room round the head for them; no notch, where it'd be too small
      to show; regular, at Minimal; and with Satin, a petal too wide or
      too round for a satin filled). Then **Convert to Editable
      Paths** and its line: "Its parts become objects of their own, to
      change one by one, and it's no longer a flower to set here."
    A slider is tried out as it's dragged, the flower made again as it
    goes, and is one change when it's let go; a switch, a choice or a
    thread is one change; the flower stays picked whole. (Since 0.3.16 a
    flower picked has handles on the cloth too, that set its head's
    size, its petals' length, its center's size and place, and its
    stem's length and curve: see **A flower's handles** in §8; the rows
    here follow them as they're dragged.) **Each petal is
    an object of its own** (the user's choice, 2026-12-17): Petal 1,
    Petal 2 and so on round the head from the top, the way a clock's
    hands go, each begun and ended at its root so the thread runs on to
    the next under the center, sewn over it, with no cut; the leaves
    first (Leaf 1, Leaf 2, from the top down, the thread run on from
    one to the next along the stem, sewn over it), then the stem, the
    petals, the Center and its Border.
    **Since 0.4.0** (items 12 and 13 of the user's list for it, "one
    petal set by itself" and their specification's Phase 2): three styles
    more, after Sunflower, **Rose** (13 round petals curled round each
    other in a spiral, 30 mm), **Peony** (two rings of eight broad waved
    petals round stamens, 32 mm) and **Tulip** (a cup of three pointed
    petals seen from the side, 18 mm), and four presets, **Botanical
    Cosmos** (a daisy of eight round pink petals in Flow Run strokes
    round a textured center, 25 mm), **Soft Poppy** (four broad waved
    coral petals, filled, round a dark center, 28 × 26), **Garden Rose**
    (a rose in deep pink, 30) and **Minimalist Tulip** (a tulip as lines,
    15 × 22). Each new setting is kept in the file only where it isn't
    as it comes, so a flower of 0.3.15 or 0.3.16 is kept, made and sewn
    as it was; a style or a preset sets them as it has them.
    - **Petals**, at its head, **Arrangement**, Radial, Spiral, Cup
      (segmented): round the middle; curled round each other, each the
      golden angle round from the last and less far out, the innermost
      over the rest (a rose's); a cup seen from the side, its petals from
      its foot up and out, the front one over those behind (a tulip's,
      2 to 5 petals, Count held to them, and no center, fibers or center
      handles). Radial has **Rings**, 1 to 3, and with more than one
      **Ring reach** (40 to 90%: how far out an inner ring reaches, a
      share of the one round it), **Stagger** (0 to 100%: how far it's
      turned from the ring round it, of the way from one petal to the
      next; 50% between them) and **Inner rings**, their thread (the
      petals' where none's chosen), each ring's petals parts of their own,
      Inner Petal 1…, Innermost Petal 1…, sewn after the ring round them,
      over it. But in a spiral, **Curvature** (−100 to 100%, a petal bent
      to the left or the right from its root to its tip), **Wave** (0 to
      100%, its edges in and out by the seed) and **Scallop** (0 to 100%,
      lobes along them); Notch only round the middle.
    - **One Petal**, a section after Petals, shut to begin with (so no
      petal's outlined till it's opened): **Petal**, a box of the
      petals made (Petal 1…, Inner Petal 1…) and those set by themselves,
      the first to begin with; the petal in it is **outlined on the
      cloth**, its line 1 wide in the blue told from its thread, under the
      flower's handles, while the section's open and the petal's made.
      Then that petal's own **Length** (30 to 160% of what the flower
      gives it), **Width** (30 to 250%), **Rotation** (−45° to 45°, about
      its root), **Shape** and **Color**, each in place of the flower's,
      and **Reset Petal**, a capsule, which makes it as every petal is
      (dimmed where it's set as they are). A slider taken back to 100% or
      0°, the flower's shape or the ring's thread isn't its own. It's
      kept by its ring and number, so it's the same petal however the
      flower's moved, turned, resized or set otherwise; in a thread of its
      own it's sewn after the others of its ring, over those beside it. A
      petal set by itself that isn't made (fewer petals, or no room at
      this size) says "This petal isn't made at this size or with this
      many petals; what's set is kept for when it is.", and under the rule
      "Set by itself and not made at this size: Petal 9."; with more
      petals it's made so again. A style or a preset makes every petal
      alike again. The petal's picked here and not by a click on the
      cloth, which picks the flower whole, as before.
    - **Center**, under Offset Y: **Style**, Solid, Seeds, Stamens,
      Textured, Spiral (a box): filled; filled with seeds over it in
      spirals, the golden angle apart, each a small loop; lines out from
      under it over the petals' roots, each with a loop at its tip, sewn
      before it; filled with Flow Run curls over it; filled with a line
      round and round out from its middle. Seeds and Stamens have their
      count (named so, 3 to 100, Auto, the least, as many as suit its
      size), Spiral **Turns** (0.5 to 8), and all but Solid **Center
      Detail**, the thread of what's over it (a shade of the center's
      where none's chosen), a part of its own, Center Detail.
    - **Fibers**, a section with its switch, after Border (not with a
      cup): strokes of Flow Run out from the petals' roots over them,
      under the center, shading them: Color (a shade of the petals'
      where none's chosen) and Length, 20 to 100% of a petal; a part of
      its own, Fibers.
    - **Stem**, under Taper: **Angle**, −90° to 90°, how far it leans
      from straight down. **Leaves**, under Width: **Arrangement**,
      Alternate, Opposite, Random (segmented: one side then the other, in
      pairs across the stem, each where the seed puts it); **Angle**, 15°
      to 85°, how far they lean out; **Start**, 5 to 90% of the stem from
      the head down, where the first is; **Spread**, 0 to 90%, how much of
      the stem they spread over; **Veins**, a switch: a line along each
      leaf's middle, and **Branches**, 0 to 6 pairs from it (on a leaf
      large enough for them), in their **Veins** thread (a shade of the
      leaves' where none's chosen), each leaf's a part of its own, Veins
      1, Veins 2….
    - **Appearance**: Stitch has **Texture** after Fill: each petal in
      Flow Run strokes along it, the cloth showing between them (a petal
      under 1.8 mm wide on the average sewn as Auto has it). With five,
      Stitch is a box, as Style is, since they no longer fit side by
      side.
    - Under the rule, more of what's made simpler: "fewer rings (1)",
      "plain edges" (on petals under 3 mm long), "narrow petals not
      textured", "no branching veins". A rose, or a flower with rings
      inside rings, is made with the least detail under 20 mm across (8
      for the rest), and what's under its center is cut back however
      small that is.
    The flower's sampler of 0.3.16 is as it was; the three new styles at
    the six sizes are a sheet of their own,
    `docs/samples/flower-sampler-more.svg`.
    **Agents** (since 0.3.16; item 11 of the user's list for it, "Flower:
    tools for agents (MCP)") make and set flowers as the tool and this
    panel do, through the MCP server, here and on its own: `add_flower`
    makes one from a preset (at the preset's size) or a style (at its
    usual size), its head's middle where it's asked, a daisy at the
    middle of the hoop where nothing's said, named as the tool names one
    ("Flower 2", its parts Petal 1, Center and so on, in the app's
    language), one change; `update_flower`, given the flower's group or
    any part of it, sets only what it's given, as this panel does (a
    style keeps the threads, stem and leaves; a preset keeps where it is
    and how large; Notched with no notch has one of 16%), the flower
    made again as one change, each part keeping its id and name; and
    `convert_to_paths` is Convert to Editable Paths. Every setting here
    is one of theirs, by the name the engine keeps it under (`petals`,
    `center_size`, `stem_curve`…), each refused with what it takes where
    it's given otherwise (a whole number of petals from 3 to 48; Leaves
    without a stem, a Border without a center), the shares as shares (0.8
    for 80%), and the stem's length up to 150 mm, a leaf's up to 60 and
    Rotation from −360° to 360°, what a flower can be when it's resized
    or turned by hand, where the sliders here stop sooner. Offset X and
    Y, where the center's handle on the cloth leaves it too, are one
    setting, `center_offset`, a pair of shares `[across, down]` each
    from −0.5 to 0.5 (`[0, 0]` in the middle). `get_object` on the group
    or a part says it's a flower and gives all it's set as in the same
    names, to give back whole, a center dragged off the middle with it;
    the design's groups say which are flowers. They're offered where a design is held whole and shows its
    groups, as here, and not to the iPad app's server. Since 0.4.0 the
    styles Rose, Peony and Tulip, the four presets after Sunflower and
    every setting above are theirs too, by the names the flower keeps
    them under (`arrangement`, `rings`, `ring_reach`, `ring_stagger`,
    `inner_thread`, `curvature`, `wave`, `scallop`, `fibres`,
    `fibre_length`, `fibre_thread`, `center_style`, `center_count`,
    `spiral_turns`, `detail_thread`, `stem_angle`, `leaf_arrangement`,
    `leaf_angle`, `leaf_from`, `leaf_spread`, `veins`, `vein_count`,
    `vein_thread`), each checked against what the engine takes; and the
    petals set by themselves are `petal_overrides`, a list of petals, each
    `{"petal": 3}` with its `ring` (1 to begin with) and what it's set as
    (`length` and `width` shares of what the flower gives it, `turn`,
    `profile`, `thread`), given whole by `update_flower` (an empty list
    makes every petal alike again) and given back whole by `get_object`.
  - **Use as Motif** (a capsule in the accent, with a line under it
    that says what it does; under a contour's Coverage where that's
    there, never over it), while a line drawn is picked with one or
    more shapes (or, of shapes alone, the smallest with the others):
    the line becomes the pattern of the shapes, which are sewn as
    pattern fills of it (a fill with a pattern worked in keeps its rows,
    with the line worked into them), and goes. One change; the shapes
    stay picked, the Pattern row saying Custom, with its size and layout
    to set.
  - **What's set**, under a line across the panel, where what's picked
    is all of one kind (the first that isn't locked speaks for them all,
    and what's set is set of each). Manual has nothing to set.
    - A number is its name (12.5, secondary) with what it's at (12.5
      medium, in the unit the sizes are shown in) over a slider as wide
      as the panel's room. Dragged, the design is sewn again as it
      goes, and however far it's dragged it's one change to go back
      over. A value from a file that's past the slider's ends keeps
      them that far apart.
    - One of a few is a rail of them (30 tall) beside its name, or
      under it where they're too long; where they're more than the
      panel is wide for even so, a box with a chevron beside the name,
      saying the one chosen, that opens a list of them with that one
      lit (since 0.3.14: a sashiko's five runs, side by side, ran into
      one another); on or off is a switch (36 × 20)
      at the row's right; one of several is a box with a chevron (26
      tall) that opens a menu of them.
    - **Fill:** **Fill Style** first (below), then **Direction**, a row
      of pictures
      (30 × 30): Sew Straight, Arc, Peak and Wave, the rows along a
      line laid across the fill from side to side the way they run,
      through its middle (an arc 119° of a circle; a peak whose ends
      are a quarter of its length under its point; a wave an eighth of
      its length up and down). The one it has is lit; pressed again,
      it's laid the other way up; and turned by the angle, it's laid
      again across the fill that way. At the row's right, the
      **Fill Angle** tool (below); Angle (−90° to 90°), Spacing (0.15
      to 0.8 mm), Fade (0 to 100%, with **Flip** under it while it
      fades, for the side it thins toward; a fill flipped or turned
      keeps its fade on the part of the shape it was on, since 0.4.0:
      before, one flipped, or a mirrored copy of one, thinned toward
      the other side of the shape), Length (1.5 to 7 mm),
      Pull comp. (0 to 0.6 mm), Underlay (Automatic, or Edge walk and
      Rows each on or off) and its Inset (0 to 3 mm), and, while rows
      go under it, **Row gap** (since 0.3.15; the user, 2026-12-16, of
      the list of what another program has: "Faca o item 1, 2 e 3."):
      how far apart the underlay's rows are, 0.5 to 6 mm by a tenth,
      the cloth's until it's set (1.5 mm on woven cloth), closer for
      more under the fill and further apart for less, what's on top as
      it was. A fill whose rows turn with the shape has a zigzag under
      it for rows, its points as far apart along each column. A fill
      that fades has no underlay to set.
    - **Fill Style** (since 0.3.14, asked by the user 2026-12-16, who
      had it elsewhere, the first of the larger things on their list):
      a fill's first rows. Its name with the style's at the right, as
      a slider has its figure; under it four pictures (44 × 30), a few
      rows drawn as the style sews them, each stitch a dash, the one
      the fill is of lit: **Tatami** (even rows and clean ends, a fill
      as it comes), **Natural** (the needle points a little off their
      places: randomness 30%), **Fur** (75%, and both ends of the rows
      ragged, a feather 1.5 mm deep) and **Thread Painting** (50%, the
      rows' far ends ragged 2.5 mm, to run into the color beside it).
      All four have the needle points come round every four rows. A
      style pressed is one change, and sets those and nothing else:
      the thread, the angle, the spacing, the stitch length, the fade,
      what's under the fill and which side of the outline a feather is
      on stay.
      - At the row's right, an arrow (**Adjust Style**, lit and
        pointing down while it's open) brings out what a style sets,
        to set by hand, and puts it out of sight again as it's set:
        **Stagger** (1 to 8 rows: 1 lines the needle points up in
        ribs, 4 moves each row's a quarter of a stitch along),
        **Randomness** (0 to 100%) and **Feather** (0 to 5 mm); and,
        of a fill with a feather, **Edges** (Start, End, Both: the
        rows' ends where they start, going the way the angle says, the
        left of level rows; where they end; both) and **Position**
        (Inside, Outside), with a line under it saying which it is.
        Each slider is tried on the cloth while it's dragged and is
        one change. Set to what no style has, the name reads
        **Custom** and none of the four is lit; set back to what one
        has, it's that style again: a style is what the settings say,
        and nothing is kept of its name.
      - Randomness: each needle point wanders from the place the
        stagger gives it, and a row's all move along together as far
        as chance has it for the row (half a stitch either way at
        100%), so the lines a tatami's needle points make from row to
        row break up. The grid is closer for it, up to three eighths
        of a stitch at 100%, so no stitch is longer than Length says
        and none shorter than a quarter of it; there are more stitches
        for it (about a sixth more at 30%, two fifths at 75%). The
        same every time: chance is told by the row and the place, so
        a design sews as it did when it's opened or exported again,
        and a fill that's moved is sewn the same.
      - Feather: each turn of the thread, where one row ends and the
        next starts, is one tip, as far short of the outline as chance
        has it, up to the depth: the thread goes out and comes back
        beside itself, and nothing is sewn twice. Inside, a row keeps
        half its width at the least, so a narrow part thins and
        doesn't vanish. Outside, the shape is filled whole and the
        tips go past its edge, and two that face each other across a
        gap stop a quarter of a millimetre short of its middle.
      - What's under a feathered fill, its edge walk and its rows of
        underlay, and thread carried from one part of it to another,
        stay under the part every row covers for certain (the shape
        less the deepest feather, row by row); a section of rows
        starts and ends on that part's edge, so the thread comes to it
        from the underlay without a cut.
      - Under another fill sewn over it (with Remove overlaps on, as
        in a new design), a fill feathered Inside is ragged at its own
        outline alone, since 0.4.0: where the fill on top covers part
        of it, its rows go on under that fill's edge as far as a fill
        with no feather goes, and its underlay with them. Before, it
        was ragged round the shape on top as at its own edge, its rows
        stopping up to the feather's depth short of where the shape on
        top covers them from, with cloth showing between the two (2.46
        mm of it at the most, with a feather of 3 mm). At its own
        outline every row ends where it did. A design saved before with such a fill
        under another has more stitches there from now (about a
        fortieth more in all, for a fill of 40 mm feathered 3 mm under
        a square of 16), and no other fill is sewn otherwise. A
        feather set Outside is as it was, its tips going on under the
        shape on top. Not changed, and still so: a fill under a fill
        that's feathered Inside itself is cut back to that fill's
        outline, so cloth shows between the ragged ends on top.
      - While a feathered fill is picked the shape's own line shows on
        the cloth, as a Pattern Fill's does: the rows end short of the
        outline or past it, and the frame is round what's sewn.
      - Rows that turn with the shape have neither. Reset to Defaults
        is Tatami. The design's file keeps `randomness`, `feather`,
        `edges` (said where it isn't both) and `outside`, and says
        nothing of a fill that has none of them, so files from before
        read as they were; a name written for another program says
        them as `random=`, `feather=`, `edges=` and `outside`, and
        reads `style=fur` too. Agents set them, and a `style` by its
        name, which sets the four and isn't kept.
      - Not built: the pictures aren't the fill's own stitches drawn
        small, but a drawing of each style; nothing was sewn on a
        machine.
    - **Satin:** Stitch (Satin, S-stitch, Zig-zag); with Satin, Pattern,
      a box that opens a list (None, Wave, Double Wave, Chevron, Hearts,
      Leaves, Diamonds, Stars): a figure drawn by where the needle goes
      down across the column, each stitch sewn in parts where the
      figure's lines cross it, so the holes show as grooves in its
      shine. Hearts, chevrons and leaves follow each other along the
      column, their points on along it; a leaf is its outline, widest
      before its middle, with a vein from its stalk most of the way to
      its tip; diamonds go point to point down the column's middle; the
      wave goes from side to side, and a double wave is two of them side
      by side, one in each half of the column, going together. Stars
      are five-pointed, one after another, each with a point to the
      column's left as it was drawn (so upright along a column drawn
      left to right) and two to its right; the lines of a star that run
      nearly the way the stitches do have few holes, and its corners
      are sewn to keep its shape. The figure bends and widens with the
      column and is a whole number of repeats along it. With one, Size
      (1 to 40 mm: one repeat along the column; as suits the column's
      width until it's set: a wave two and a half times as long as the
      column is wide, a double wave one and a quarter, a leaf 1.6 times,
      a chevron, a heart and a diamond as long, a star nine tenths),
      Margin (0.3 to 3 mm: how far in from the sides the figure is
      drawn, and the shortest part it leaves of a stitch; 0.8 until
      it's set, and less on a column narrower than 2.7 mm, three
      tenths of its width and no less than 0.3, since 0.3.13: a figure
      is drawn where a stitch is three margins long or more, so at 0.8
      a column under 2.4 mm, a border made a narrow satin, say, had no
      figure at all, and nothing said why; set, it's as it's set,
      and a column too narrow for it has no figure;
      where two of its lines come nearer each other than that, stitches
      take turns sewing one and the other, and a point where they meet
      is sewn, by the stitch that passes nearest it) and Flip (on: the
      figure turned to point back along the column; stars, the same
      either way along it, to the column's other side). A figure picked
      is as long as suits it again.
      The figure is kept while the stitch is an S-stitch or a zig-zag,
      which have none, and comes back with Satin. Width
      (1 to 10 mm,
      of a satin along a line: one drawn as its two sides, or found in
      a shape, is as wide as that makes it), **Corners** (since
      0.3.13: what the satin does at a sharp corner; **Round**, its
      stitches turning with the column, fanned round the corner, as
      every satin was till then; **Pointed**, two columns that meet
      along the corner's diagonal, their stitches square to each and
      shorter and shorter into its point; **Square**, the first column
      run square right out to the corner and the second begun against
      its side; **Overlap**, both run square out to the corner, the
      second over the first; **Divided**, since 0.4.0, how letters
      are sewn: straight pieces, one run through to the outline and
      the other ended on its side, 0.4 mm under it, as a point where
      it meets it at a slant, each piece's stitches keeping their own
      direction, none fanned and nothing mitred; a piece that comes to
      the letter's own outline where that's cut a little aslant to its
      stitches (the flat top of an M, the apex of an A, the foot of a
      V) ends on it, its last stitches turned to lie along it, so the
      letter's edge is flat there and not stepped; in a shape or in
      lettering a stroke that butts another's side ends the same way,
      so an M is two uprights and two diagonals; which of two pieces
      runs through is the letter's own and the same however it's
      turned on the cloth: the wider, of two as wide the longer, of
      two as long the one the other lies clockwise of; five choices, since
      0.4.0 more than the panel holds side by side, so in a box that
      says the one chosen and opens on them all, as a satin's Pattern
      is; four were side by side, in a row of
      their own under the name where the panel was too narrow for them
      beside it; lettering newly sewn in satin is Divided, since
      0.4.0, and a design saved before sews as it did), Density (0.2 to 1 mm),
      **Fractional spacing** (since 0.4.0, the row under Density: where
      across the column the density is measured round a bend, as a
      share of the way from the outside of the bend to the inside; 0%
      until it's set, the outside, where the stitches are as far apart
      as Density says and closer on the inside; up to 75%, by one in a
      hundred, the stitches as far apart as Density says that far in,
      a little further apart on the outside and less piled up on the
      inside of a tight curve, 33% a usual choice for letters; on a
      straight run it changes nothing; the engine's `spacing_at`, 0 to
      0.75, kept in the design's file only where it's set, `fs=` in an
      object's name, a setting agents have too; back at 0% it isn't
      kept at all; one number and not one for the inside and one for
      the outside, since a column has one number of stitches along it
      and the two spacings come of where it's counted),
      Pull comp., Underlay (Automatic, or Center, Contour and Zigzag)
      and its Inset, and, while a zigzag goes under it, **Zigzag gap**
      (since 0.3.15, asked with the fill's Row gap): how far apart the
      zigzag's needle points are along the column, 0.5 to 6 mm by a
      tenth, 1.5 until it's set (the engine's `underlay_spacing` for
      both, `ug=` in the design's file, a setting agents have too),
      Curves: Short stitches, Stitches: Even, Lean (−60°
      to 60°), Auto split and, while it's on, Split over (3 to 12 mm).
      A shape sewn in columns found in it, or lettering in satin, whose
      joins are set by hand (below, "Where a satin's columns meet") has,
      under Corners, a row
      **Joins** with **Reset Joins** at its right (since 0.3.15): one
      change, and they're where the columns found in it meet again.
      A corner, to Corners, is where the column's line turns more
      than 50° at a point; and, of a satin along a line, a bend that
      turns as much within half the column's width of line, which the
      column can't turn round: the notch of an outline, a border's
      say, is drawn as a tiny curve of many points, none of them a
      corner by itself, and it's the one corner it looks. A curve the
      column can turn round stays round whatever Corners says. A
      pointed corner so sharp that the two columns' outsides would
      meet far off (a hairpin) comes to its point no further out than
      a little over the column's width (1.12 times), both columns to
      the same point. Round a loop with one corner the one column
      starts and ends at it.
    - **An appliqué's Position** (since 0.3.14, asked by the user
      2026-12-16, who had it elsewhere): under Cover, how much of the
      cover's width is inside the piece's edge, in %, 50 as it comes
      (half each side). Under 50 more of the cover is outside the
      piece, over 50 more inside; the line that places the piece and
      the tack-down stay on the edge, and the cover's line of
      underlay goes with it. A quarter of the cover stays on each
      side, and no less than the tack-down reaches from the edge
      (0.6 mm), so the edge and the tack-down are always under it:
      the rail is 25 to 75% of a cover 2.4 mm wide or more, less of a
      narrower one (40 to 60% at 1.5 mm), and what's set further is
      sewn, and shown, no further than that. A line under it says
      what it is. Tried on the cloth while it's dragged, one change;
      Reset to Defaults puts it back to half and half. Break Apart
      Appliqué has the cover a satin along the line it was sewn
      about. The design's file keeps it as `position`, which agents
      set too.
    - **An appliqué's own line** (since 0.3.14, asked by the user
      2026-12-16 with a picture of it elsewhere: a square made an
      appliqué showed nothing of where the square was): while an
      appliqué is picked, the line of its shape shows on the cloth
      over the cover, thin and in the accent, as a Pattern Fill's and
      a Flow Run's does. It's the piece's edge, where the piece is
      cut: down the middle of the cover at a Position of 50%, nearer
      the cover's inner side under 50 and its outer side over, and it
      stays where it is while Position and Cover are dragged, the
      cover going in and out about it. The frame is round what's sewn
      as ever. Moved, the line goes along; it isn't there while the
      nodes show, which have the line through them.
    - **Contour's Coverage** (since 0.3.14; before, Contour and Ripple
      were two tiles for the one way of sewing, lines following the
      outline inward, close together or apart): Contour is the one
      tile, lit for a contour and for a ripple, which stay the kinds
      the design's file keeps and agents name, so files from before
      open as they were and a ripple in one is a contour with its
      coverage open. Its first row is **Coverage**, Solid or Open,
      right under the tiles and a line across the panel, over Use as
      Motif where that's offered (since 0.3.14; a solid one and an open
      one picked together had Use as Motif over it), with
      what the one chosen is in a line under it ("The lines are close
      enough to cover the cloth." / "The lines stand apart, and the
      cloth shows between them.").
      - Solid is the engine's contour, Open its ripple. Choosing the
        other is one change: Style (Rings, Spiral) and Length stay, and
        Spacing is what that one first comes with, 0.45 mm solid and
        2.5 mm open (its rail is 0.25 to 1.5 mm solid, 0.5 to 6 mm
        open). The object keeps its name.
      - Contour pressed on what's a contour already, solid or open,
        changes nothing; pressed on anything else it sews it solid.
      - The foot says Contour of both, and a new object sewn so is
        called Contour and its number, open or not. Reset to Defaults
        leaves the coverage as it is.
      - Some solid and some open picked together: Contour is lit, the
        foot says Contour and how many layers, and Coverage is the one
        row there is, neither choice lit; the one chosen is all's, in
        one change, and the rest of the rows are there then.
      - A solid contour in a shape with a hole or a waist carries no
        thread across its rings (since 0.4.1): how the needle gets
        from ring to ring is under How each kind gets to its points.
        An open one's lines are cut apart, as before.
    - **Run:** Length (1 to 5 mm) and Passes (Single, Double, Triple), as
      a border's: Double is there and back, ending where it began.
      **Border:** Length and Passes (Single, Double, Triple).
      **Contour:** Coverage (Solid, Open), Style (Rings, Spiral),
      Spacing and Length. **Blanket:** Spacing and Prong. **Appliqué:** Cover,
      Position, Density and Underlay: Under the cover (a stitch of the
      cover longer than 7 mm, as a wide cover's are and a narrower one's
      across a corner, is sewn in parts as a satin's is, since 0.4.0:
      before, it was sewn whole, 8.7 mm across the corner of a cover
      6 mm wide). **Meander:** Pattern,
      Scale, Spacing, Stitch length, Smoothness, Randomness, Rotation,
      Seed, Allow crossings and Edge padding. **Cross-stitch:** Cell. **Tartan:** Sett (since
      0.3.16), Stripes, Direction (since 0.3.16), Angle and Spacing.
    - **A tartan's Sett** (since 0.3.16): over the Stripes, a "Sett"
      head with the ready-made sett the tartan is at its right (Custom,
      where its stripes and direction are no sett's), and under it a
      tile for each, three to a row as wide as the panel's rows: a
      swatch of it in the thread of what's picked (the first, with
      several), its stripes laid out and back from the middle as the
      engine lays them, both ways showing through each other where
      they cross, and its name under it; the tile of the one the tartan
      is is lit as a kind's is. They're nobody's: no clan's tartan and
      no maker's check (`broidy_engine::model::Sett`).
      - Gingham: the shape's thread and white, 3 mm each, both ways.
        Buffalo Check: red and black, 10 mm each, both ways, whatever
        the shape's thread. Windowpane: panes of the shape's thread
        10 mm across, white lines 2.5 mm, both ways. Tattersall: lines
        2 mm of the shape's thread and of red by turns, 6 mm of white
        between, both ways. Pinstripe: the shape's thread 5 mm, a
        white line 1 mm, one way. Awning Stripe: the shape's thread and
        white, 6 mm each, one way. Beside a thread white is hardly told
        from, the white is gray; beside a red one, a tattersall's red
        is navy. White, gray, red, black and navy are of the app's own
        colors, shown by their names in the stripes' threads.
      - A tile pressed sets the stripes and the direction of each
        tartan picked, each in its own thread, in one change; its
        Angle and Spacing stay. The rows under them are its stripes,
        to change as any: changed, it's the tartan's own (Custom), and
        nothing of the sett's name is kept.
    - **A tartan's Direction** (since 0.3.16): under the stripes' line,
      Both Ways | One Way. Both Ways, the stripes cross as a check, as
      a tartan was always sewn. One Way, they're bands across the shape
      at the Angle and not a check: each band's rows run along it as
      close as a fill's (the Spacing apart, not twice it), the rows of
      one fill of the whole shape at that angle, so the cloth is
      covered as evenly as by a fill, row after row from one band into
      the next, each row in its band's thread. One change; kept in the
      design's file (a tartan kept before reads as Both Ways).
    - A stripe the shape's edge leaves too thin to hold three rows (or
      1.5 mm) is sewn as the one beside it (since 0.3.16), both ways
      and one way: a sliver, or a corner's tip, in a thread of its own
      would be stitches too few to hold and thread carried along the
      edge to them.
    - **A tartan's Stripes** (since 0.3.14; before, the panel had only
      Angle and Spacing, and the stripes were the two it's first sewn
      with: the object's thread 4 mm wide and a lighter one 2 mm): under
      a "Stripes" head, a row for each stripe of the sett, called
      Stripe 1, Stripe 2… with how wide it is at the row's right, and
      under that a dab of its color, a rail for its width and an × that
      takes the stripe away.
      - The dab opens the threads beside it, the popover the tools'
        bar has, with the stripe's color ringed: the thread chosen is
        that stripe's color and no more (not the object's own thread,
        nor the one in hand), one change, and it's the latest of the
        ones chosen lately. New color there asks for a color of one's
        own, which is kept with the app's own and is that stripe's;
        left unanswered, nothing changes. The color tables asked for
        there are the app's to add and to show, as from the tools' bar.
        Another stripe's dab pressed while one's threads are open
        shows that one's.
      - The width's rail goes from 0.5 to 30 mm in tenths, tried on the
        cloth while it's dragged, one change however far. It's read by
        the square of how far along it, so the narrow widths have the
        most room: 4 mm is about a third of the way along. The arrows
        step it a tenth.
      - The × isn't there while there's one stripe: a tartan with none
        isn't sewn.
      - **Add Stripe**, under the rows, adds one at the end, 2 mm wide,
        in the one of the app's own colors least like any the stripes
        have (a navy tartan's third is red). There are eight at most:
        the button isn't there with eight.
      - Under it, a line says how they repeat: "The stripes are laid
        out and then back again: 1 2 3 2 1 2 3…".
      - With several tartans picked, the rows are the first's, and what
        is set is set of that stripe in each that has it.
      - Reset to Defaults keeps the stripes and their direction, and
        sets the Angle and Spacing as they're first.
    - **Couching** (since 0.4.1): a yarn held down along a line, round
      a shape's outline or in rows over a shape, for a machine's
      couching foot (Brother's "Y"). The yarn is threaded through the
      foot by the person and laid as the machine sews; what's sewn is
      small triangles of three stitches that point the way it goes, a
      straight stitch from each tip to the next. The yarn itself isn't
      drawn, and has no color or thickness to set.
      - **Spacing** (1.5 to 6 mm, 3 as it comes) is from one triangle
        to the next, and **Width** (0.8 to 4 mm, 1.8) how far they
        reach across the yarn. Each says what it sets with the pointer
        on it, and shows what's sewn: a value kept from elsewhere
        outside those is shown within them, and stays as it's kept
        until it's set here. Under them a note: the foot, the yarn
        threaded through it, 350 stitches a minute, the machine
        stopping before each line.
      - **A shape** (a closed outline) has over them **Shape**:
        Outline (one line of yarn round its outline and one round each
        hole, as it comes) or Fill (rows of yarn over it, a triangle's
        width apart and never under 1 mm: Width sets how close the
        rows are). Filled, it has three rows more. **Rows**: Spiral
        (round and round following the outline, as it comes) or Zigzag
        (back and forth in straight rows). **Yarn Start**: of a spiral,
        Edge or Center; of a zigzag a list, Auto (the corner that lays
        the least yarn between the shape's parts) or one of the four
        corners, as the rows are turned by the angle. **Yarn End**:
        Opposite (the far end of its rows) or At Start (some rows laid
        on the way in and the rest on the way back, to end where it
        began). A zigzag has the fill's own **Angle** and **Direction**
        between them (Sew Straight, Arc, Peak, Wave and the Fill Angle
        tool), which work on it as on a fill. Every choice says what it
        is with the pointer on it. What's set for one way of laying the
        yarn stays through a time in another (a corner through a
        spiral, a spiral's start through a zigzag), and a line has none
        of these rows, whatever it keeps. (The rows are called Rows and
        Yarn Start and Yarn End, not Sequence, Start and End: those are
        a panel's name and the Sewing rows' already.)
      - **How a shape is filled.** In as few lines of yarn as it can
        be: a shape in one piece is one line, and each shape apart one
        of its own. A place too narrow for rows has a line of yarn down
        its middle, sewn after the rows; a part too small even for that
        isn't sewn, and the checks say so ("No room for yarn": a
        warning where nothing of the object is sewn, a note where the
        rest is). The rings round a hole are stepped to from the ring
        beside them, so a spiral lays no yarn across a row. A zigzag
        whose rows a hole or a notch parts is taken from part to part
        inside the shape, straight where it can be, and that can lay
        the yarn across rows.
      - **At the machine.** Each line of yarn is a block of its own in
        the Sequence panel: the thread is cut and the machine stopped
        before each one once something's been sewn, and before what's
        sewn after the object, whatever is asked of it. A couched
        object is sewn where it's listed, covers nothing and is cut by
        nothing sewn over it. An end point on a line or an outline has
        it sewn last, towards that point; a shape that's filled ends
        where its rows do, whatever end point it has.
      - **Among the shapes** a line of yarn, or yarn round an outline,
        is drawn as a line, and a shape filled with yarn as the shape.
      - **A spacing kept through the yarn**, by the design while it's
        open and not in its file: what's couched again has the spacing
        it last had couched, and what's sewn again as the kind it was
        before the yarn has the spacing it had then. Any other change
        of kind sets it as that kind usually is, as ever.
      - A design's file keeps it as any stitch. A drawing named
        "…_couching_s=4_w=2.5_yarn=fill_rows=zigzag_begin=tl_finish=start"
        is read as it says: `yarn=fill` or `outline`, `rows=spiral` or
        `zigzag`, `begin=edge`, `center`, `auto`, `tl`, `tr`, `bl` or
        `br`, `finish=opposite` or `start`, and `a=` and `guide=` as a
        fill's. Agents set it by `fill`, `rows`, `center`, `corner`,
        `back`, `angle` and `guide` beside `spacing` and `width`, and
        `aim_fill` aims a zigzag's rows.
    - **A Flow Run's rows** (since 0.3.14): a flow fills a closed
      shape with strokes of running stitch, each a short line of its
      own with the cloth showing between them, as fur, hair and grass
      are drawn (`broidy_engine::stitch::flow`; the kind is `flow`).
      Its tile gives it to what's picked, as any kind's does: with
      Select, the shape is picked and the tile pressed (there's no
      tool for it in the tools' bar). The shape is the object it was:
      its outline is reshaped, moved and resized as before, and the
      strokes are made again inside it. The object is called Flow Run
      and its number, in every language.
      - **Pattern**, a box with a chevron that opens a list of six
        (three, side by side, before Feather, Radial and Curly came):
        Fur (short strokes a little bent, much the same way, in rows
        that don't line up), Hair (long strands side by side, swaying
        together in waves), Feather (a stem through the shape with
        barbs leaving it to both sides), Radial (strokes out from a
        point, a sunburst), Curly (curls, each going round where it
        stands) or Scatter (short strokes each its own way, spread
        evenly over the shape). Another chosen comes with its own
        stroke, spacing, variations, curvature and jitter, and keeps
        the angle, the seed, the padding, the overlap, the stitches,
        the connection and what's set of the direction: one change.
      - **Preset**, a box with a chevron that opens a list: Short
        Animal Fur (Fur, 3 mm strokes 1 mm apart, curvature 20), Long
        Animal Fur (Fur 8 / 1.5 / 45), Soft Teddy Bear (Fur 4 / 1.2 /
        40), Golden Retriever (Fur 10.5 / 1.7 / 79, at 70° with the
        length varied 48%, the angle 22° and the jitter 48%, seed 1),
        Straight Hair (Hair 15 / 1 / 10), Wavy Hair (Hair 20 / 1.5 /
        70), Curly Wool (Curly 5 / 1.5 / 85), Fine Grass (Scatter 5 / 1
        / 15), Sketch Texture (Scatter 4 / 2 / 10), Sunburst (Radial 8
        / 1.5 / 0) and Bird Feather (Feather 14 / 1 / 45); the last
        two aren't in the specification the tool was built from. One
        chosen sets its pattern and those numbers in
        one change and keeps the rest. The box says the preset while
        the flow is set as it, and "Custom" once it isn't.
      - **Seed**, 1 to 99: another number, other strokes of the same
        pattern; the same number, the same strokes, in this design or
        another. **Regenerate**, a capsule under it, takes the next
        seed (round to 1 after 99): one change.
      - Under a line and a small quiet head, **Direction**: what gives
        the strokes their way. Only the rows that say something of the
        pattern and the mode chosen are there, and curls, which go
        round where they stand, have none of them.
        - **Mode**, of Fur, Hair and Scatter, a list of four. **Fixed
          Angle**, as it first comes: the angle, everywhere. **Guide
          Curves**: along lines drawn over the shape (below); beside a
          line its way, between two a way between theirs, turning
          smoothly from the one to the other, and where two go against
          each other and say nothing between them, the nearer one's;
          with none drawn the angle is the way still, and a line under
          the buttons says so. (One mode for one line or many: the
          specification's Single and Multiple Guide Curve are this
          one.) **Radial**: out from a point. **Boundary Following**:
          along the shape's outline, its holes' too, the inside always
          to the same hand. A feather, a sunburst and curls have ways
          of their own and no Mode: the mode a flow had is kept for
          when it's fur again.
        - Capsules under it, as many as fit side by side. **Edit
          Guides** (Guide Curves, and a feather, whose stem its first
          guide is), lit while it's on: it takes the arrow in hand and
          the guides are drawn on the cloth (below). **Clear Guides**
          takes them all away, dim with none. **Move Center** (Radial,
          the mode or the pattern), lit while on: the point is put on
          the cloth; **Reset Center**, dim while the point is the
          shape's middle, puts it back there. **Reverse Direction**
          (all but Radial, which has Inward): every guide turned
          round; with none, the angle half a turn on; along the
          outline, the offset half a turn on.
        - **Inward** (Radial): to the point, not from it. **Angular
          offset** (Radial and Boundary Following), −180° to 180°: how
          far strokes are turned from the way the point or the outline
          gives; a quarter turn goes round the point, or comes in from
          the edge.
        - **Angle** (0 to 360°: 0 to the right, 90 down the cloth) is
          here where it's the way: Fixed Angle, Guide Curves with no
          guide yet, and a feather with none (its stem goes through
          the shape's middle at it).
        - Where the way isn't the same everywhere (a guide, a point,
          the outline, the Radial pattern), strokes are set along
          lines that follow it a spacing apart, side by side as rows
          are, and where strokes that gave way to one another left the
          cloth bare, one more is put.
      - **Guides on the cloth** (`desktop/src/guides.rs`, as the fill
        angle tool is made): on from Edit Guides or Move Center, with
        the arrow in hand, a bar under the cloth in place of the
        arrow's says what there is to do, with Done; Escape, another
        tool or the panel shut puts it down too. The shape stays
        picked, and the frame gives way to the guides.
        - A drag across the cloth draws a guide, yellow as the fill
          angle's line: kept as a smooth line through a few points, no
          further from what was drawn than 3 px (0.2 mm at least), one
          change, and picked. Strokes follow it from where it was
          begun to where it ended; an arrowhead at its end says which
          way, a square its first point, round dots the points
          between. Twelve at most; a dab under 1 mm is none.
        - A point dragged bends the line through where it's put, tried
          on the cloth as it goes and one change when let go. A click
          on a guide picks it (bolder); on the cloth away from them,
          none.
        - The bar's **Reverse** turns the picked guide round and
          **Delete** takes it away, both dim with none picked; the
          Delete key does the same, and takes the guide, not the
          shape. Guides are never sewn, and go with the shape when
          it's moved, turned or resized.
        - With Move Center it's the point that shows, a yellow dot on
          a cross: dragged, or put where the cloth is clicked.
        - With nothing picked that guides or a point say the way of,
          the bar says to pick a Flow Run, and a click on one picks
          it.
      - Under **Geometry**: Stroke length (0.5 to 50 mm; of curls it's
        **Curl size**, how wide a curl is), Length variation (0 to
        100%), then the pattern's own: of curls, **Turns** (0.25 to 4
        times round; 1.25 at first); of a feather, **Branch angle** (10
        to 90°, the angle barbs leave the stem at; 45 at first) and
        **Symmetric** (on, barbs leave in pairs alike; off, by turns,
        each its own length). Then Spacing (0.2 to 10 mm between
        strokes; of a feather, between barbs along the stem), Spacing
        variation, Angle variation (0 to 180° to either side; not of
        curls), Curvature (how much a stroke bends, 0 to
        100%), Curvature variation, Position jitter (how far a stroke
        strays from its place in its row), Edge padding (0 to 5 mm kept
        clear inside the edge; 0.3 at first) and Allow overlap (off,
        strokes give way to one another and none crosses another; on,
        each is drawn as if alone). A curl's Curvature is how far it
        winds in towards its middle, and a feather's how far a barb
        bends back towards the way the stem goes.
      - A curl that has no room among the others is drawn smaller (to
        half its size) before it's left out, and a small one is put
        where the cloth is left bare: a corner, a narrow part.
      - Under **Stitch**: Stitch length (0.5 to 5 mm; 2 at first), Min
        stitch length (0.2 to 2 mm; 0.5 at first: no stitch of a
        stroke is shorter, a bend taking more stitches down to it) and
        Run style (Single, Double there and back, Triple). The knots at
        a length's ends are the design's own (its Lock setting), as
        anywhere.
      - Under **Connections**: Connection, what the thread does from
        one stroke to the next, a list of four with what the one chosen
        does said under it. **Auto**, as it first comes: a stroke's tip
        is sewn on to the root of one further on only where that way is
        no longer than Max jump length, stays inside the shape, comes
        near no other stroke and lies along both strokes, so it reads
        as one longer stroke and never as a rung between two; the
        lengths that makes are cut between (but for a gap under 1 mm,
        sewn across as anywhere in a design), so no thread lies across
        the strokes. **Jump**: nothing is sewn between strokes; the
        needle is carried with the thread uncut over a gap no longer
        than Max jump length, the thread lying there to snip by hand
        and shown on the cloth as it lies, and cut over a longer one.
        **Connected**: every gap no longer than Max jump length that
        stays inside the shape is sewn across, whichever way it lies,
        and the rest cut: the fewest cuts, and the joining stitches
        show. **Trim**: cut after every stroke. **Max jump length**
        (0.5 to 20 mm; 3 at first) isn't there with Trim. It's also the
        distance past which the thread is cut: there's no trim
        threshold apart from it.
      - Connected goes back along the stroke just sewn, over its own
        stitches, to where it's nearest the next one, when the way
        across from there is well shorter than from its tip: the
        joining stitches are short, and what's sewn back lies on the
        stroke. A feather with Auto or Connected is one length of
        thread: along the stem, each barb out and back; with Jump or
        Trim its stem and barbs are strokes apart.
      - Nothing a connection does moves a stroke: the strokes are the
        same in all four. Every stitch is inside the shape and out of
        its holes, the joining ones too.
      - The strokes end short of the shape's edge, here more and there
        less, so while it's picked the shape's own line shows on the
        cloth, as a Pattern Fill's does.
      - Each setting is tried on the cloth while it's dragged and is
        one change once it's let go. Reset to Defaults keeps the
        pattern and what says the way: the angle, the mode, the
        guides, the point, Inward and the offset.
      - A shape with nothing left inside its padding, or too small for
        a stroke, has nothing sewn and the Issues list says so. A flow
        of more than 6000 strokes is sewn further apart than its
        spacing says, and that's said too. Short strokes cut apart are
        lengths of thread the Issues list warns may not hold, once for
        the object.
      - The design's file keeps what's set beside the kind, in words of
        its own (`pattern`, `seed`, `stroke`, `strokevar`, `s`, `svar`,
        `a`, `avar`, `curve`, `curvevar`, `jitter`, `pad`, `over`, `l`,
        `min`, `r`, `link`, `jump`; and of the direction `dir`,
        `turn`, `in`, `at` for the point, `guides` for the lines, each
        as a path, with `/` between two; a feather's `branch` and
        `alt`, curls' `turns`), and a flow with nothing set is `flow`
        alone. Agents ask for `flow` by name and set each by name (the
        MCP server's `stitch` tool: `direction`, `guides` as a list of
        paths, `centre`, `inward`, `turn`, `branch`, `staggered`,
        `turns`).
      - `docs/samples/flow-run-sampler.svg` is a design to sew on a
        machine and judge the thread by: twelve swatches 40 mm wide in
        a hoop of 160 × 260 mm, all of one thread, with every pattern
        and every mode among them (fur left to Auto and fur Connected
        side by side). It's the file as the engine writes it, kept so
        by a test (`engine/tests/flow_sampler.rs`, which writes it
        anew when run with `BROIDY_SAMPLES=write`) that also holds
        each swatch to the stitches it had, within 3%.
      - Not built: a simpler preview while a setting is dragged (every
        change sews the flow whole, as any setting does), and guides
        of a feather's own beyond its stem.
    - **A meander's patterns** (since 0.3.14; before, a meander was
      the one wandering line, with Spacing and Length to set): a
      meander is one line over the area, as quilting, in one of twelve
      patterns of the engine (`broidy_engine::stitch::meander`,
      `MeanderPattern`).
      - **Pattern** is a box with a chevron saying the one in use,
        which opens the gallery under it: twelve tiles (78 × 64, 6
        apart, four across), each the pattern itself drawn small over
        its name, the one in use lit. A tile pressed sews the shape so
        and the gallery stays, to try another; a press outside, or the
        box again, puts it away.
      - The patterns, in the gallery's order: **Classic** (round,
        uneven bends that never cross: the meander there always was,
        and what one is where nothing's said), **Loopy** (small loops
        along the line), **Geometric** (straight lines and square
        corners), **Spiral** (spirals, the line going into each and
        out again), **Hearts**, **Leaves**, **Floral** (small
        flowers), **Pebbles** (rounds side by side), **Stars**,
        **Waves** (one wave under another), **Paisley** (curved
        drops), **Micro** (the classic, small and close).
      - Classic, Geometric, Waves and Micro are a line that turns back
        on itself; the others are figures the line goes from one to
        the next of: each stands in a room of its own beside the line
        (a pebble and a spiral are on it), and the line goes through
        every room once.
      - **Scale** (1 to 20 mm): how large the pattern's forms are, a
        figure across or a bend wide. **Spacing** (1 to 8 mm): how far
        the line keeps from itself, one figure from the next.
        **Stitch length** (1 to 5 mm; the cloth's, until it's set).
        **Smoothness** (0 to 100%): how round the line's corners are,
        none at 0. **Randomness** (0 to 100%): how far the line and
        its figures stray from even. **Rotation** (0° to 360°): the
        whole pattern turned. **Seed** (0 to 99): another number,
        another line of the same pattern, and the same number the
        same line every time. **Allow crossings**, a switch: off, the
        line never crosses itself, and a figure is open by a hair
        (0.4 mm) at its foot; on, the line crosses itself at each
        figure's foot, which closes it, and a line that turns back on
        itself strays further. **Edge padding** (0 to 10 mm): how far
        the line keeps from the shape's edge.
      - A pattern comes with its own Scale, Spacing, Smoothness and
        Randomness, and Loopy with crossings on: choosing another
        takes that one's, whatever these were set to, and keeps Stitch
        length, Rotation, Seed and Edge padding. The classic's Scale
        is its Spacing until it's set. Reset to Defaults keeps the
        pattern and gives back what it comes with.
      - Classic and Geometric are sewn in even stitches, as a meander
        always was: one from a file of before is sewn stitch for
        stitch as it was. The others have stitches no longer than
        Stitch length, shorter round a bend so it stays round, and
        one at each sharp corner.
      - Figures need room: where the shape hasn't four rooms together
        (a room is Scale and Spacing across, a little more for a
        figure on a stem) nothing of it is sewn, and the Issues list
        says it's too small for a meander; a room alone at the end of
        a narrow part stays empty; a curved edge is followed room by
        room, not along its line.
      - The design's file keeps what's set beside the kind (`pattern`,
        `scale`, `s`, `l`, `smooth`, `random`, `rot`, `seed`,
        `crossings`, `pad`), and a meander with nothing set is
        `meander` alone, as before. Agents choose the pattern and set
        each by name (`pattern`, `scale`, `spacing`, `length`,
        `smoothness`, `randomness`, `rotation`, `seed`, `crossings`,
        `padding`).
    - **Pattern Fill** (since 0.3.14, in place of the Motif tile, the
      Sashiko button under Fill and the window it opened): an area sewn
      with one of the engine's patterns (`broidy_engine::patterns`), in
      one of two modes. Its tile is the one lit for a motif fill, a
      sashiko and a fill with a pattern worked into it, which are what
      the design's file keeps (`motif`, `sashiko`, and a `fill` with a
      `texture`): files from before open as they were. Pressed on what
      isn't one yet, the tile sews it with Diamonds in a running stitch;
      Fill pressed on a fill with a pattern worked in takes the pattern
      away and leaves the rows as they're set. Whatever can be sewn
      another way can be given a pattern (not lettering, not a photo):
      where nothing of it fits, the object's note in Issues says so.
      Its rows, each tried on the cloth as it's dragged, one change
      however far:
      - a picture of the pattern as it's laid out (52 tall, on the
        quiet fill), about two rows of it;
      - **Pattern**, a box with the pattern's name ("Custom" for a
        line of one's own, from Use as Motif) that opens the gallery:
        the design's own patterns first, in their folders (see Edit
        Pattern below), then every one of the engine's in its folder
        (Lines, Geometric, Decorative,
        Floral, Nature, Texture, Sashiko; a heading each, in capitals,
        11 semibold, secondary), a tile each (78 × 64, four to a row, its picture
        over its name, the one chosen in the accent on the accent
        wash), scrolled where they're more than 380 tall. A tile
        pressed sews what's picked with it and the gallery stays open
        for another; a click outside, or the box again, shuts it. The
        mode, the angle and the stitch length stay as they were; of
        two sashiko, everything but the pattern. Each that changes its
        kind is named for what it is now. There are 56: the 46 drawn
        for Broidy (each one line from the left of its box to the
        right, so its copies chain into rows), and sashiko's ten;
      - **Edit Pattern** (a pencil, 26 × 26, at the row's end after the
        box; Lucide `pencil`), asked for by the user on 2026-12-16:
        the window a pattern's points are moved in, up over the app's
        (460 wide inside, as the other windows are drawn). Its title;
        a line that says what's being changed; **Name** (a field, 26
        tall) and **Folder** (since 0.4.1 a box as wide and as tall,
        drawn as the panels' boxes are, that says the folder the
        pattern is in, "My Patterns" in none; until then a field as
        Name's, the folder's name typed in it, which said "My
        Patterns" while it was empty); the drawing in a room 280 tall
        on the quiet fill,
        its lines 1.5 in the text's color and every point they go
        through a dot in the accent (4.5, and 6 under the pointer or
        in hand); **Cancel** (Escape, or a click outside) and
        **Save** (Enter) at the right of its foot.
        - A point is dragged, no further than the room goes; the
          points at the same place go together, so lines that meet
          stay met; a curve's handles go with its point. The drawing
          takes six tenths of the room as the window opens and lies
          where it lay until it's shut: the points move, not the page.
          Nothing is sewn otherwise until Save.
        - Of one of the engine's patterns, or a Custom one, it's a
          copy that's changed ("Drag the points to change a copy. The
          pattern it's made from stays in the gallery."): called as
          the pattern and numbered ("Pines 2"; "Pattern 1" of a
          Custom one), as large as it's set on what's picked. Saved,
          it's one of the design's own patterns (the design's file
          keeps them: `patterns`, each a name, a folder, its figure,
          and how its copies are spaced and laid out), and what's
          picked is sewn with it, the way each is sewn, named for it.
          A name that's taken (by one of the engine's, or another of
          the design's own) is numbered on.
        - Of one of the design's own, it's the pattern itself ("Drag
          the points to change this pattern wherever the design uses
          it."): saved, every object sewn with it has the new
          drawing, each as large as it was beside the pattern, and is
          named for what the pattern is called now. **Remove from
          Gallery**, at the left of the foot, takes it from the
          design's own: what's sewn with it stays as it's sewn, a
          Custom drawing from then on.
        - Each is one change to go back over. In the gallery the
          design's own are under their folders' names, those in no
          folder under "My Patterns", in the order they were kept.
        - **Folder's box** (since 0.4.1; the user's item 73): pressed,
          it opens a menu under it, as wide, drawn as the panels'
          menus are: "My Patterns" (no folder) first, then each folder
          the person's own patterns are in (the design's and those
          kept for every design), in the order the gallery has them,
          and after them the folder the pattern is in now where no
          other pattern is in it; the one it's in shown as chosen. One
          pressed is the pattern's folder, and the menu shuts. Under a
          line, **New Folder…**: the menu shuts and the box is a field
          as Name's, empty ("New Folder" in the secondary color until
          something is typed), the keys its own at once. Enter, or a
          press elsewhere in the window (on Save too: the pattern is
          kept in it), and what's typed is the pattern's folder, with
          no space before or after it; a name a folder there is has,
          whatever the case of its letters (the gallery says them in
          capitals), is that folder, and "My Patterns" is none; no
          name, or Escape, and the folder is as it was. While the menu
          is open, Escape and a click outside the window shut the
          menu, not the window; while a name is typed, Escape and
          Enter are the name's, not Cancel and Save, and a click
          outside the window is Cancel, as while Name is typed. A
          folder is there while a pattern is in it: nothing is kept of
          a new one but with the pattern, as before, by Save.
        - A sashiko is drawn by rule and has no points: its pencil is
          at 35% and can't be pressed, and says why to the pointer.
        - **Points put and taken away** (asked for by the user on
          2026-12-16): a line clicked twice has a point more where
          it's clicked (within 7 of the line; smooth, the line as it
          was), and a point clicked twice is taken away, where that
          leaves a line (two points, three round a shape). A line
          that would be none goes whole, where there are others. A
          line under the drawing says it ("Drag a point to move it.
          Click a line twice for a point more there, a point twice to
          take it away."), and what couldn't be done in its place.
        - **New Pattern** (a plus, 26 × 26, the last of the row, after
          the pencil; asked for by the user the same day): the same
          window, titled New Pattern, called "Pattern 1" (or by the
          first number neither the design nor the patterns kept have),
          with nothing drawn ("Nothing drawn yet." in a room 12 mm
          tall) and Save at 35% until there's a line at least 0.5 mm
          across. A click where there's nothing is the line's next
          point (a click on the line is none; two there are a point
          more). Under the drawing, capsules: **From a Shape** (the
          Shapes popover beside it, as the tools' is, with the shapes
          added lately, the usual ones and More shapes…: the shape
          chosen is the drawing, its longer side 8 mm; Escape and a
          click away shut the popover, not the window. More shapes…
          opens the gallery of every shape in place of the window,
          which is out of sight meanwhile: a shape pressed there is
          the drawing, and isn't added to the design; put away, the
          window is back as it was. Until the user asked on
          2026-12-16 the popover here had no way to the gallery),
          **Import
          SVG…** (the system's window of files; every line of the
          drawing in the file, 8 mm on its longer side; "There's no
          line in it to make a pattern of." of one with none, "It has
          too many points to be a pattern." past 400). Begun from
          either, a click where there's nothing adds no point: the
          points there are moved, put and taken away. Saved, it's
          from its own top left corner, one of the design's own, and
          what's picked is sewn with it.
        - **Edit on Canvas** (a capsule under the drawing, of a new
          one and of one there was; asked for by the user the same
          day): the window shuts, and the pattern is in a tab of its
          own, "Pattern: Pines 2", a new design as new designs are
          made: each of its lines an object in a running stitch,
          six tenths of the hoop's narrower side across, in the
          middle, all picked with Nodes in hand (of a new one with
          nothing drawn: nothing, Pen in hand, the hoop taken to be
          twelve patterns tall). All the tools draw there. **Save**
          (the bar's, the menu's, its key; Save As the same) asks for
          no file: every line of what's drawn, in the order it's
          sewn, is the pattern at its own size, kept in the design it
          was begun in (in place of the pattern it was, wherever
          that's used; or one more, what was picked then sewn with
          it) and for every design; the design's tab is shown, the
          pattern's stays open with nothing to save, and saved again
          it's the same pattern that changes. Closed with changes,
          it's asked whether to save, as any tab. With nothing drawn
          it says so ("There's nothing drawn to keep as the
          pattern.") and nothing is kept. With the design's tab
          closed since, it's kept for every design alone. A pattern's
          tab isn't one once the app is opened again.
        - **Kept for every design** (asked for by the user the same
          day): a pattern saved in the window or from its tab is
          kept with what the app remembers too (`patterns` in the
          settings, as the design's file has them), in place of the
          one called the same; Remove from Gallery takes it from
          there as well. The gallery of every design shows them
          among its own, by folder: the design's first, then those
          kept that it hasn't one called as. One of those chosen is
          the design's too from then on, in the same change that
          sews what's picked with it; a design that has its own
          keeps its own, whatever is done to the pattern in another.
      - **The shape's line** (since 0.3.14, asked for by the user on
        2026-12-16, to whom dragging Size looked like resizing the
        object): a shape sewn with a pattern in a running stitch
        (Motif) shows its own outline on the cloth while it's picked,
        1 wide in the accent, solid, under the dashed frame: where
        the shape is, whatever of it is sewn. The pattern's copies
        end short of the edge, here more and there less, and
        differently as Size and the tile are set, so the frame round
        what's sewn goes in and out; the line stays. It goes along
        while what's picked is moved; it isn't shown while the nodes
        show (they have the line through them), nor of a pattern
        worked into a fill (Texture), whose thread covers the shape,
        nor of what isn't picked. Nothing of it is sewn. The frame
        and its handles are still round what's sewn, as of every
        object.
      - **Mode**, a rail: **Motif**, the pattern's lines in a running
        stitch, the cloth showing between, and **Texture**, the
        pattern worked into a solid fill: the needle goes down
        wherever a row crosses one of its lines, so the pattern is
        seen as lines pressed into the thread (a line of it that
        runs along the rows is crossed by none and doesn't show: the
        fill's Angle, or the pattern's, turns one against the other).
        A line under the rail
        says which it is. The pattern stays as it's set either way;
        going to Texture the fill is as a fill first comes, and going
        to Motif the fill's own settings go; and, since 0.3.14,
        **Outline**, the pattern along the shape's outline in a
        running stitch, in place of over all of it (asked by the user
        2026-12-16):
        - a pattern that's a figure has its copies one after another
          along each line of the shape, bent to follow it, the middle
          of their height on the line (half in and half out of the
          shape) and their top outside. Between two corners of the
          line (a turn of more than 45°) there are as many whole
          copies as come nearest to Tile width apart, at least one,
          drawn out or in along the line so they fill it from corner
          to corner: none is bent round a corner, and round a closed
          line the last meets the first. A curve with no corner (a
          circle) is one stretch. A line that goes round nothing has
          the pattern along it, its top to the line's left. Its rows
          are Run, Size, Tile width (how far apart along the outline)
          and Length; Tile height, Layout and Fit say nothing then and
          aren't there;
        - a sashiko, drawn by rule over an area, is sewn in a band
          along the outline, inside it: what of the shape is within
          **Band** of its edge (1 to 30 mm; as wide as the pattern is
          large, 8 mm, when Outline is first chosen). Its other rows
          are Motif's;
        - the design's file keeps it as the motif fill's `outline`
          and the sashiko's `band`, which agents set too; the pattern
          stays as it's set going to Outline and back, another
          pattern chosen in Outline is sewn along the outline too,
          and the shape's own line shows on the cloth while it's
          picked, as in Motif;
      - **Run**, the first of a pattern's rows wherever it's sewn in
        a running stitch (Motif and Outline; not Texture, where
        there's none): a list of Running Stitch (each stitch once, as
        long as the cloth's or as Length says), Fine Run (once,
        1.5 mm), Bean Stitch (each stitch three times: there, back and
        there again), Heavy Bean (five times) and Basting (once,
        4.5 mm); five are more than the panel is wide for. A bean
        stitch keeps the length the stitches have; a plain one goes
        back to the cloth's where the length was a fine run's or a
        basting's. It was a sashiko's alone; since 0.3.14 a pattern
        that's a figure has it too (asked by the user 2026-12-16), in
        the same place, so it stays put from one pattern to another,
        and another pattern chosen is sewn in the run this one was, a
        figure's or a sashiko's. The design's file keeps a figure's as
        the motif's `bean` (nothing where each stitch is sewn once,
        so files from before read as they were), and agents set it;
      - of a pattern that's a figure: Size (1 to 30 mm, the longer
        way), Tile width and Tile height (1 to 50 mm: how far apart
        its copies are), Layout (Grid, Brick, Brick (columns),
        Hexagon, Hexagon (columns)), with **Fit** beside it while the
        copies are set apart, to have them touching again; and, in
        Motif mode, Length;
      - of a sashiko: in Motif mode Stitch
        length (1 to 5 mm); Scale (3 to 20 mm) and Pattern angle (0°
        to 360°) in both;
      - in Texture mode, under a line across the panel, the fill's
        own rows as any fill has them (Direction, Angle, Spacing,
        Length and the rest). Its Length, where it hasn't been set, is
        twice the cloth's (6 mm on the usual cloth, 7 at most): at
        the cloth's own the fill's needle points, a stitch apart,
        hide the pattern's among them. A fill whose rows turn with
        its shape is sewn in columns and has no pattern worked in.
    - **Photo:** Style first, the two ways a photo is sewn by their own
      names in any language: **Flash**, rows across it that are wide
      where it's dark, and **Reef**, one line of running stitch
      wandering over it that never crosses itself, its loops close
      where it's dark. Under it that style's own rows: of Flash, Angle
      and Spacing (0.8 to 4 mm between rows); of Reef, Line (Coral, in
      short twigs; Maze, in long winding passages), Spacing (0.6 to
      3 mm between loops where it's darkest) and Detail (0 to 2: how
      much its features stand out of their shading). Set to the other
      style, a photo is that style as it first comes (rows 1.6 mm
      apart and loops 0.8 mm aren't the same thing). Then what both
      have: Contrast, Fabric (Light, Dark: the thread it starts with
      goes with it), Remove background and, while it's on, its
      Tolerance; and a note of what the style is.
    - **Reset to Defaults**, a quiet capsule at the foot of them: what's
      picked is sewn as its kind usually is again (a satin keeps its
      column, a pattern fill its pattern, a tartan
      its stripes, a photo its picture). One change.
    - **Start** and **End**, under a line across the panel after it:
      where what's picked starts and ends sewing, and what the thread
      does either side of it. Each is a row with its name and a box (as
      Underlay's) that says what's set, "As Planned" where nothing is,
      or what is, with a "·" between ("Start Point · Trim Before",
      "End Point · Jump to Next"). Pressed, a menu under it, as the
      Sequence panel's after an object is: each its picture and its
      name, the ones chosen in the accent with a check, and what each
      does to hover for. **Start:** Set Start Point (a ring with a
      triangle in it), Trim Before (the cut's `scissors`: cut before
      it, however near the one before ends) and As Planned
      (`circle-dashed`). **End:** Set End Point (a ring with a square in
      it), then Trim After, Jump to Next, Run to Next and Stop, one of
      them at a time as in the Sequence panel, and As Planned. One that's
      chosen, chosen again, is taken back; As Planned takes back all
      that's said of the start, or of the end, point and all. What's
      chosen is set of each object picked, one change; a point is put
      for one object at a time, and Set Start Point and Set End Point
      can't be pressed with more than one picked.
    - **Set Start Point** (or End) takes the arrow in hand. In place of
      the selection's bar, a bar under the cloth says "Click on the
      outline where sewing starts" (or ends), with **Cancel** at its
      right; a faint mark follows the pointer along the outline. The
      next press on the cloth puts the point at the place on the
      object's outline nearest it, and it can be dragged on from there
      before it's let go: one change, and the bar goes. Cancel, Escape
      (which leaves the object picked), another tool taken, the player,
      or anything but the one object picked gives it up.
    - **The points on the cloth**, with the arrow in hand and one object
      picked: a round of 7 (9 while it's held), green (`#34C759`) with a
      white triangle where sewing starts, red (`#FF3B30`) with a white
      square where it ends, each with a dark edge over any thread, at
      the place on the outline nearest the point. Dragged (the hand
      open over it, closed while it's held), a mark goes along the
      outline, before the frame's handles and the nodes: however far,
      one change. The needle goes in at the start, and comes out at the
      end, at the nearest place the stitch can.
    - **How each kind gets to its points** (since 0.4.1). The needle
      gets to a point along the object's own stitches, or under
      stitches of its own still to come, and by no line of stitches
      across what's sewn or across the cloth; and what's sewn on to the
      next object (Run to Next) goes on from the End Point, where
      before it went from wherever the object ended by itself, across
      it. An object with neither point is sewn stitch for stitch as it
      was. Asked by the user, who suspected a line of stitches across
      the design.
      - **Run** (once, there and back, three times, a bean stitch, and
        lettering in a single-line font): a closed line is begun at
        the place on it nearest the point, goes round and ends there;
        with both points it goes round from the Start Point and on
        along itself to the End Point, the shorter way. An open line
        is sewn whole, from the end that takes less going over: the
        needle comes along the line from the Start Point to that end
        first, and goes back along it to the End Point after, in its
        own holes. A point no more than 1 mm along the line from one
        of its ends is that end.
      - **Blanket** as Run, along its edge and up no prong.
      - **Satin**: a column the End Point is part way along is sewn
        toward the point from both its ends and finishes there, the
        thread taken out to the far end as underlay, under the satin
        still to come; one the Start Point is part way along begins
        there, and with both it begins at the one and ends at the
        other. Columns that meet end to end (a line with corners) are
        one length of thread that ends at the point. A closed line
        that's one column (a circle) is begun, and so ends, at the
        place nearest the End Point, or else the Start Point. The
        other satins are made whole, each column as it's written (a
        closed column between two drawn sides or found in a shape, an
        O; a satin in several threads; one whose stitches lean, an S
        stitch, one with a pattern), and since 0.4.1 they get to
        their points too, with the stitches they have anyway in
        another order. With an End Point the column it's on is sewn
        last: its top as far as the needle point nearest the point,
        then the thread is carried down the middle of the column,
        under the satin still to come, to its far end, and the rest
        is sewn back, the last stitch ending in the hole the first
        part ended in. With a Start Point the needle goes in there and
        comes down the middle of the column, under its satin, to
        where its stitches begin (round a closed column the shorter
        way). With both it begins at the one and ends at the other. A
        satin in several threads ends on the strip of its last
        thread: at the point where that's the side the point is on,
        and else across the column from it.
        A **zigzag** hides nothing under it, and no thread is carried
        under one: where it has a line of underlay down its middle
        and no other, that line is sewn in two parts, each before the
        zigzag over it, from the point out to one end and back in
        zigzag, then out to the other end and back, so it has no
        thread more than with no point (but from its edge to its
        middle, under the stitch sewn there after). It ends at the
        End Point; with a Start Point alone it begins there and ends
        there too; with both the End Point is the one kept, since the
        way from one to the other would be in sight. A zigzag with
        another underlay, or none, begins and ends at an end of its
        column as before.
      - **Contour**, its rings and its ripple: with an End Point it's
        sewn from the middle out and finishes on its outside ring
        beside the point, each ring begun and ended one step further
        out on one line toward the point. A spiral is the same line
        sewn the other way, from the middle out, its outermost turn
        ending beside the point. With a Start Point and no End Point
        the rings are sewn from the outside in, each begun where the
        needle is, as before, and a spiral is begun on its outside
        turn beside the point. With both it's the End Point that's
        kept, and it begins in the middle: from the outside in it
        can't end on the outside without a line across. That's a
        shape whose rings are simply one inside the next (a
        rectangle, a circle), which is sewn needle point for needle
        point as before. A ripple's thread is cut from one line to
        the next, as it always is.
      - **Contour in a shape with a hole, several, or a waist**
        (since 0.4.1), where the rings part into lots (round each
        hole, each side of a narrowing, in the pockets between), as
        Rings and as a Spiral: no thread crosses its rings. The
        needle goes from a ring only to a ring that lies beside it,
        by the one short step a contour always has, and gets to the
        place for that step along a ring, sewn or still to be sewn,
        never across. On the way from the first ring to the last
        each ring is sewn whole and the next begun a step from where
        it ended, or, where the next isn't beside it there, after
        going on along the ring just sewn (that stretch sewn twice)
        to where it is. Rings off that way (round a hole, in a
        pocket) are sewn from the ring they lie beside: it's left
        where they're a step away, they're sewn, and the needle
        comes back by the same step, sewn twice, and goes on round.
        The last ring is the one that leaves least sewn twice. All
        the rings that can be reached by such steps are one length
        of thread; it's cut only between lots that no step joins
        (two islands, or a neck too thin for a ring to pass), the
        nearest sewn next. A spiral slides over from turn to turn
        where a ring has one ring inside it all the way round, and
        takes the step where rings part or meet. With a Start Point
        it begins on the outside ring nearest it, at the place
        nearest; with an End Point it ends there, sewn as from the
        point and the other way; with both the End Point is the one
        kept, and a Start Point in another lot begins that lot.
        With neither it begins on its first outside ring as drawn,
        where the way in is straightest, and no longer at the place
        nearest where the needle was. The order said by hand
        (Order) puts whole lots in order, where it put single
        rings. Before, the planner took the rings nearest first and
        went straight across to the next: a rectangle 40 by 30 with
        a hole 10 across, in rings 1 mm apart, had 38 mm of thread
        across its rings in carries up to 17 mm, and has none; five
        holes in a square 60 across had 187 mm and have none. The
        thread is 3% less over the shapes measured (from 26% less
        to 15% more: a spiral round a hole near the edge is the one
        that takes more, each ring that others are sewn from being
        gone round whole between the turns that slide in and out of
        it).
      - **Meander**: begun at the place on its line nearest the Start
        Point, and ended at the place nearest the End Point; with
        both, round from the one and on along itself to the other, the
        shorter way, that part of the line sewn twice.
      - **Cross-stitch**: begun and ended at a corner of a cross, and
        never part way along a leg: the nearest corner to the point, or
        one no more than a cross's width further from it that takes
        less sewing to get to (the legs lead from a corner to every
        other corner only). The needle goes from there to where the
        rows begin, and from where they end, leg by leg over the
        crosses, each a leg sewn again.
      - **Appliqué**: every edge of the piece is sewn round from its
        place nearest the point and back to it, in each of the three
        steps: the line it's laid by and its tack-down from the Start
        Point (with none, the End Point), the cover from the End Point
        (with none, the Start Point).
      - **Couching** as its own section says.
      - **Fill** (since 0.4.1; its rows straight or along a line).
        With a Start Point the needle goes in there and comes to where
        the fill's first stitches are, its underlay's, by stitches
        under everything it's still to sew. With an End Point the
        section of rows the point is on is sewn last and ends there
        (one that would end within 1.5 mm of the point anyway, sewn
        from one of its ends, is left as it is: to gain that it would
        carry thread under its rows from one side to the other):
        at the end of the row nearest the point, or, where the point
        is part way along its first or last row (or along a step in
        its outline), part way along that row. The rows on one side of
        that row are sewn toward it as ever; then the thread is
        carried under the rows on its other side, which are still to
        come, out to the furthest of them, and those are sewn back
        toward it; and it's sewn last, toward the point. A row ended
        part way along is sewn toward the place from both its ends,
        the thread carried under its second part. The rows and their
        needle points are the ones the fill has with no point, each
        sewn once, and nothing is carried over a row that's sewn. Of
        the ways there are to do it (from its first row or from its
        last, from the left or from the right) it's one that leaves no
        carried thread beside the rows' ends where the outline slants,
        and of those the one with least thread carried, begun nearest
        where the needle is. A fill that fades, which hides no thread
        under it, and one sewn from the brim up on a cap begin and end
        at the end of a row, as before. A fill in several sections (a
        hole, a notch) has the section the point is on for its last;
        told where to start or to end, the thread gets from one
        section to the next as it did before 0.4.1, the nearest next
        by the shortest way, which leaves some of it in sight over
        rows already sewn (on a rectangle 40 by 30 with a hole 10
        across, 19.5 to 29.5 mm at the six End Points tried, where
        before 0.4.1 it was 34.8 mm at five of them and 26.7 at the
        sixth): not put right yet. With neither point such a fill
        carries none in sight since 0.4.1 ("Thread carried between a
        fill's parts" under Order, below).
      - **Fill whose rows turn** with its shape (since 0.4.1): its
        rows go across the shape as a satin's stitches do, and it
        gets to its points as the satins made whole do. With an End
        Point the rows are sewn as far as the one nearest the point,
        the thread is carried along the middle of the shape, under
        the rows still to come, to its far end, and the rest are sewn
        back to end there. With a Start Point the needle goes in
        there and comes to where its stitches begin under everything
        it's still to sew, as a fill's does: at its end nearer the
        point, told to start alone. The rows are the ones it has with
        no point, each sewn once.
      - **Border, Pattern Fill's motifs and Sashiko** (since 0.4.1)
        as Run: each
        is a running stitch along lines of its own, and gets to its
        points over its own stitches, in their holes. A border along
        an open line is sewn whole, the needle coming along the line
        from the Start Point first and going back along it to the End
        Point after. A border round a shape, and motifs along a closed
        line, are begun at the place nearest the point, go round and
        end there (a border that goes round more than once stops one
        hole short of where it began with no point said; told where
        to start or to end it makes that one stitch more); with both
        points they go round from the Start Point and on along
        themselves to the End Point, the shorter way. Motifs in rows
        and a sashiko have the line the point is on for their first,
        or their last, and go along it, and back along it, to the
        place nearest the point.
      - **Flow Run** as before: each stroke is a length of thread of
        its own that ends at the shape's edge, and the one that ends
        nearest the point is sewn first, or last.
      - **Tartan, Photo and Manual** as before. A tartan begins and
        ends at the end of a row of a stripe, the nearest its threads
        let it: its rows are half as close as a fill's and hide no
        thread carried under them, its last thread has no stitch at a
        point that isn't on one of that thread's stripes, and how the
        thread gets from stripe to stripe is as it was. It carries
        more thread in sight over its own rows with both points than
        with none (82.2 mm for 57.5 on a rectangle 40 by 30): not put
        right yet. A photo is one line of sewing over the whole
        picture (rows as wide as the picture is dark there, or one
        line that wanders over it) and begins and ends where that
        line does: a part of it gone over again would be darker, and
        the picture is made of how dark its thread lies. Stitches
        set by hand are the needle points that were set, in their
        order, and the Stitch panel shows no Start and no End for
        them.
    - **Order** (since 0.3.12), a third row under End, as Start and End
      are: the order the parts of the one object picked are sewn in.
      Asked by the user, who typed an I in satin and found its top bar
      over the stem and its foot under it ("is it possible for me to
      choose which part is behind or in front?"), and chose the
      numbers over a Bring to Front and a Send to Back.
      - **Parts.** An object sewn in more than one length of thread
        that shows has parts: the columns of a satin found in a shape
        (a letter in satin, whole lettering too), the lines of an
        object of several, the sections a fill is sewn in. Where two
        parts meet, the one sewn later lies over the other. Underlay
        alone is no part.
      - Its box says "As Planned", or "By Hand" once an order is said.
        Its menu: **Set Order** (a ring with a 1 in it; in the accent
        with a check while an order is said or being set) and **As
        Planned** (`circle-dashed`), which leaves the parts to the plan
        again, of each object picked, one change. Set Order is for
        one object, and can't be pressed with more than one picked or
        of an object sewn in one part; with neither parts nor an
        order said, the whole row waits (35%).
      - **Set Order** takes the arrow in hand. In place of the frame,
        each part shows **its number in the sewing** as it's sewn now,
        on its middle: a pill 20 tall, dark on white with a dark edge.
        In place of the selection's bar, a bar under the cloth says
        "Click the parts in the order they're sewn: the last is on
        top", with **Cancel** and, at its right, **Done** (the accent).
      - The parts are clicked in the order they're to be sewn. One
        clicked is in the order: its number in the accent, white, with
        a white edge. The parts clicked are sewn one after another as
        they were clicked, whatever is sewn between them, and the rest
        are left to the plan (so in a whole lettering only the letter
        that's wrong need be clicked); the design is sewn anew at each
        click, and the numbers say how it is now. A part clicked again
        is the last of them from then on. A click on no part does
        nothing; the hand points over a part.
      - **Done** keeps it: one change, however many were clicked.
        **Cancel**, Escape, another tool taken, the player, the clean
        view, the Stitch panel closed or another object picked gives
        it up: the object is sewn as it was. A change made to the
        design meanwhile (Undo, an agent, a setting) ends it with
        what's there left as it is.
      - The order is kept with the object as a place on each part
        named (`Object::order`), in the design's file too; it moves,
        turns and resizes with the object, and its copies have it.
        Each place names the part whose thread is nearest it, within
        2 mm: where the object is reshaped (or lettering typed again)
        so that a part is no longer there, its place names none, and
        that's left to the plan. With an End Point said too, the part
        sewn last is the one nearest it among those that may be last:
        the last of the order, or one not in it.
      - **Lettering of several lines is sewn a line at a time** (since
        0.3.14): all of the first line, what's under its stitches too,
        then all of the next, as the words read, however the lettering
        is turned and whatever its lines stand on (level, an arc, a
        line that was drawn). Before, it was sewn whole: a fill's
        underlay went under every line before any was filled, and
        thread went from a letter to the nearest one, in the line over
        or under it as soon as beside it, so three lines of a satin
        were sewn first, second, third, second, first. Which line a
        piece of the outline is of is told from where it lies, by how
        far beneath the first line's baseline its middle is: a mark
        far over or under its letter may be sewn with the next line.
        Sewn whole still: lettering whose parts were put in an order
        with Set Order, and what's sewn in more than one thread, or
        with stops, which a line at a time would have change thread,
        or stop, at every line.
      - **Thread carried between a satin's parts** (since 0.3.12)
        never lies in sight on a part that's sewn already. Asked by
        the user, who had the I's parts in the order they wanted and
        saw a line of thread sewn down its stem, from the top bar to
        the bottom one. Thread is carried from one column to the next
        without a cut only where a column still to be sewn will cover
        it (no more than 1 mm of it may lie on one that's sewn);
        otherwise it's cut. So that this takes few cuts, the plan
        looks one step on: of the four parts nearest the needle, each
        from either of its ends, it sews next the one that takes
        fewest cuts to get to and to go on from, the nearest among
        equals. A column with a walk down its middle under it ends
        where it began, so the nearer end can leave the needle where
        the only way on is back over the column: it's then begun at
        the far end, the thread carried there under it.
      - **A column another meets part way along is sewn in
        stretches** (since 0.3.12), as it is by hand; the user asked
        how the companies that embroider caps do it, and for this. A
        bar ends at one of its tips, and the way from there to the
        stem is over the bar; so where neither end of a column will
        do without a cut, it's entered where the needle is and left
        where the next part begins: the stretch from where it's
        entered out to that end and back, the thread then carried
        under what isn't sewn yet to where it's left, the stretch
        from there out to the other end and back, and last what's
        between the two. A bar the stem meets in its middle is two
        halves, each from the middle out and back. Each stretch has
        the column's own underlay; where that wouldn't bring the
        needle back, a line down its middle takes it out first. The
        last stitch ends on the side of the column the needle goes
        on from. It's left where one of the three nearest parts that
        begin on it does. Only an open column in plain satin with its
        stitches straight across is sewn so: not a loop, a figure,
        stitches that lean, nor a satin in several threads side by
        side. An I, an L, a T and a B then take no cut at all, where
        an I took one; an H took two (it took four), each part still
        sewn whole, so that of the four bars at the ends of its stems
        two were dead ends: since 0.3.16 it takes none (next). An
        order said by hand is kept: only where each part is entered
        and left, and the cuts, are the plan's. Fills, lines and what
        isn't a satin are carried as they were (a fill's own parts
        otherwise since 0.4.1: "Thread carried between a fill's
        parts", below).
      - **Columns that branch are sewn as one length of thread**
        (since 0.3.16), as they are by hand: the user's item 22 for
        that version, an H with no cut. Where a satin's columns
        meet, a column's end on another, part way along it or at one
        of its ends, the places where they meet and the stretches of
        each column between those places are a map, and the columns
        are sewn as one walk over it from where the needle comes in:
        down each stretch with its underlay alone to all that lies
        beyond it, and back up it in satin once that's sewn, so that
        thread is only ever carried under satin still to be sewn.
        Where a stretch's underlay wouldn't take the needle to its
        far end, a walk down its middle does first (underlay where
        the column has a line down its middle, carried thread where it
        hasn't). A stretch to a place reached another way is sewn out
        and back; one that comes back to where it began (a small Q's
        ring, open where its tail crosses it) whole where that takes
        no walk. Where the needle is to leave the columns elsewhere
        than where it came in (the next part, or the End Point), the
        stretches on the way there are sewn once each, whole, after
        all that branches off before them; with nothing after, it
        leaves where that walks least.
        The stretches of one column meet with no stitch across
        between them, as its stitches meet along it, and only its own
        ends are squared; two columns that run into each other, each
        one's end on the other (a K's arm and its serif), meet at the
        end of one, which isn't cut there. Each pass ends on the side
        of its column nearer where the next begins, and is brought
        back along its last stitch towards there, so the thread to the
        next is short. Of the capitals of the satin font, each by
        itself, an A, E, F, H, K, M, N, W, X and Y took 13 cuts at 30
        mm and 12 at 11.4 mm, with 3.2 mm of thread in sight at 30
        mm: now none, and none in sight; a word is cut only between
        its letters. Small letters take a few more stitches (6% at
        11.4 mm: walks under columns too narrow for underlay). The
        Start and End Points are kept, and a part's number in Set
        Order is where its top is first sewn. Not so, each part sewn
        whole as before: columns that only meet end to end and don't
        branch (an L, a V, a line's legs at its mitred corners), a
        satin whose parts were put in an order with Set Order, and
        what isn't an open column in plain satin with its stitches
        straight across, in one thread (a loop, a figure, stitches
        that lean, several threads side by side).
      - **A satin along lines that meet isn't cut where the needle can
        go on under satin still to come** (since 0.4.1, item 150 of
        the list). The walk above carries its thread from pass to
        pass over the cloth an object is known to cover, and a satin
        along a line has none known (one found in a shape has): so
        wherever a pass ended more than a millimetre from where the
        next began, the thread was cut. A T of two lines in satin 4 mm
        wide was cut twice, at the far end of its bar and at the foot
        of its stem, where a column's underlay ends on its middle
        line and its top begins at its edge, half its width away,
        though the stitch from one to the other lies under the top's
        first stitches; an E four times, a comb of three teeth four,
        and so every letter that branches in a font of single lines
        sewn in a satin 2 mm wide or wider, each of its lines being a
        column.
        - Now the needle goes straight on from where a pass ends to
          where the next begins, in stitches of 3 mm or less, where
          all of that way lies under satin the walk has still to sew:
          from its very beginning to its end, and to both its sides,
          thread having a width (each place of it, 0.15 mm to either
          side, within 0.2 mm of a stitch still to come). Nothing else
          is sewn otherwise: the top stitches are needle point for
          needle point as they were, and so is every design with no
          such cut.
        - Still cut, where there's no such way: one that would lie
          along the edge of the satin to come, half under it and half
          out, or begin beside it on stitches sewn already, shows, and
          isn't taken. So an H of lines keeps one cut of its four (the
          way up the middle of its second stem lies on stitches sewn
          already), an E 8 mm wide in split satin three of eight
          (along its stem's seams), a small a 12 mm high in satin 1 mm
          wide its one (the way begins beside the satin to come); a T
          with no underlay at 3 to 6 mm wide, or with the edge
          underlay alone at 4 and 6, one of its two, and five lines at
          one place one of five at 4 mm and three of four from 5. And
          what isn't walked is cut as it was, but for a column here
          and there sewn on to under its own top (below): two lines
          that only cross, or meet end to end as an L (once), zigzag,
          an S stitch or a figure, stitches that lean, two threads
          side by side.
        - What it comes to, of 2253 designs planned before and after
          (lines that meet in fifteen ways at eight widths, with each
          underlay and in each style, 62 letters in six fonts at three
          sizes and three lines of text in each, the catalog's designs
          and the shapes): 469 are sewn otherwise, each with fewer
          cuts and none with more thread in sight, 2385 cuts to 941;
          the other 1784 are the same needle points. The T at 2 to 8
          mm wide 2 cuts to none, with its stem drawn first 3 to none
          at 2 to 4 mm, a Y 3 to none (5 to none from 5 mm), an E 4 to
          none (7 to none at 5 and 6 mm), an H 4 to 1. The 62 letters
          of Relief SingleLine 20 mm high in satin 3 mm wide 81 cuts
          to 8 (one each in A, B, K, X, j, k, x and 3), of Hershey
          Sans 88 to 29, of EMS Readability 13 to 5; "FETCH THE KILT"
          in the first two 29 and 32 cuts to 12, one between each two
          letters and one more (in the K of the first, at the corner
          of the L of the second).
          In satin 1 mm wide, as lettering in a font of single lines
          is first sewn, lines were within the millimetre already and
          next to nothing changes (none to three letters of the 62).
          Lettering in the fonts of shapes (their satin found in the
          shape, the cloth known) is as it was, as are the catalog's
          eight designs and the 154 shapes.
        - A column that isn't one of a walk and begins a little way
          from where the one before it ended (a D's bowl after its
          stem, in Hershey Sans 30 mm high) is sewn on to in the same
          way, under its own top alone and no further than its longest
          stitch.
      - **Thread carried between a fill's parts** (since 0.4.1, item
        148 of the list) lies under rows still to come, and not on
        rows sewn already. A fill with a hole in it, or one its
        outline parts (a ring, a waist, a U, a letter), is sewn in
        several parts, each a run of rows back and forth; the thread
        from one to the next was taken the shortest way to whichever
        part began nearest, sewn or not, and over rows sewn already it
        lay on top of them for good: 19.8 mm of it on a rectangle 40
        by 30 mm with a hole in its middle, 107.7 on one of 60 by 40
        with six holes at 30°, in 32 of the 36 shapes tried. The
        checks said nothing of it (thread on stitches of its own
        color isn't told of), and still don't where it's left.
        - Now the parts are sewn in the order, and each from the end,
          that has a way out of sight to the next: round the far side
          of a hole, or down the very part about to be sewn, where the
          short way is over rows sewn already. Still the nearest part
          next, of those that leave the fewest cuts to come. No way
          from part to part has more than 1 mm of its thread in sight,
          all told, and it keeps a millimetre in from a hole's edge
          where it can.
        - A hidden way first, a cut only where there's none: thread is
          carried up to 240 mm under the fill's own rows rather than
          cut (elsewhere 60), and where no order of the parts leads to
          one of them out of sight, the thread is cut before it. Of
          the shapes tried one is cut where it wasn't: the B of 30 mm
          lettering, once (it had 19.8 mm in sight); the rest are cut
          as often as before, most of them never. No cut is made that
          would leave a part of a stitch or two as a length of thread
          of its own, too short to hold (what the checks call a run
          too short): where there's no order without one, the fill is
          sewn as it was, its thread in sight.
        - More thread, a little: the ways go round. The rectangle with
          one hole is 2,114 needle points and 5,267 mm of thread where
          it was 2,121 and 5,285; the one with six holes at 30° 4,530
          and 10,240 where it was 4,480 and 10,098; a square of 100 mm
          with nine holes at 30° 16,294 and 42,047 where it was 16,097
          and 41,596, with 6.6 mm in sight, in bits of a way under
          1 mm, where it had 143.5.
        - A fill that had nothing in sight is sewn needle point for
          needle point as it was: a shape in one part, and one in
          parts whose usual order hid its thread already.
        - As they were, too: a tartan (thread under another thread's
          stripes shows through where they're a line or two wide: its
          thread is in sight still, 57.5 mm on a rectangle 40 by 30,
          not put right yet), a fill that fades or has a feather, a
          fill told where to start or to end, parts put in an order
          with Set Order, and every other stitch.
        - As it was, too: a fill in more than 32 parts, which a line
          of lettering in fill is (a few parts to a letter: "Maria" is
          about 28, "Feliz Natal" about 36). Looking for an order of
          very many parts took many times as long with each part
          more, 45 ms for 28 and over a second for 60, and seconds for
          a line of 20 mm lettering, each time anything in the design
          was changed (found before 0.4.1 was out). Letters taken one
          at a time would have their thread hidden as a single letter
          has: not done yet.
      - **A change plans only what it touches** (since 0.4.1). The
        design's stitches are worked out again at every change: every
        step of a slider, every press of an arrow key that moves
        what's picked. Until then every object was worked out again
        each time, so with several lines of lettering in a design a
        change to one of them, or moving it, was slow, the more of
        them the slower (the user's finding of 2026-12-30, on
        Windows: with eight lines in satin 20 mm tall, a quarter of a
        second a step on a fast Mac). Now what each object came to is
        kept, with how the sewing stood when the needle came to it,
        and an object that's as it was, reached as it was, is taken as
        it was: the one changed is worked out again, and the one sewn
        after it where the needle now comes to it from somewhere else.
        Where that one then ends somewhere else too, the next is
        worked out again as well, and so on: at the worst everything
        sewn after what was changed, never what's sewn before it.
        The stitches are the same to a needle point as when all of it
        is worked out. With eight lines of lettering 8 mm tall, an
        arrow key's step takes 13 ms in fill and 28 ms in satin on
        that Mac, and with thirty lines 25 and 38. Not where the
        design sews thread across gaps where it blends in, or over
        fills, which make every object's stitches depend on all before
        it: such a design is worked out whole, as before. (The
        engine's `plan::planned_with` and its `Memory`, kept by
        `Document`.)
      - (`crate::order` over the engine's `plan::planned`, which says
        each object's parts with the plan, and `Object::order`. An
        agent has both: `get_object`'s `parts` and `update_object`'s
        `order`.)
  - **Fill Angle** (an angle, 30 × 30, at the right of Direction; in
    the accent on the accent wash while it's on) sets on the cloth
    which way the rows of the one fill picked run. Pressed, it takes
    the arrow in hand, and while it's on:
    - a line lies across the fill in yellow (`#FFC83C`, 2.5 wide over
      a dark shade): through its middle at its angle, with three
      points, or the line its rows follow, where it has one. Its ends
      are squares and the points between them rounds;
    - a drag across the cloth, from anywhere but a point, turns the
      rows the way it's dragged, to a whole degree, with an arrow and
      the angle shown as it goes;
    - an end of the straight line dragged turns it; its middle
      dragged, or any point of a line of the fill's own, bends it, and
      the rows follow the line; a click on the line adds a point there;
    - with no fill in hand (nothing picked, or something else), the
      tool stays on, and a click picks what's under it;
    - each drag and each click is one change to go back over;
    - in place of the selection's bar, a bar under the cloth says what
      there is to do ("Pick a fill to set which way its stitches run"
      with no fill in hand), with **Done** at its right. Done, Escape,
      the button again, another tool taken, the player or the clean
      view turns it off.

- **Lettering.** In its panel, words and how they're set. It has one
  lettering in hand: the one object picked, where that's lettering and
  isn't locked, which is set again and sewn again at each change; or,
  with anything else picked or nothing, the **next words**, the ones
  the Type tool types onto the cloth and Add to Design adds. Setting
  the next words isn't a change to go back over: there's nothing of
  them in the design yet. Taking the Type tool in hand (or Type on a
  Path, from anything but the other of the two) shows the
  panel, where it was closed, beside whatever else is shown; closed
  again in the View menu, it stays closed until the tool is taken
  again. Its foot says the font in hand and how tall its capitals are
  ("Arial · 8 mm").
  - What it sets, down the panel, each a row as the Stitch panel's are
    (a slider under its name with what it's at; a name 92 wide with
    what sets it beside it):
    - **Text:** a field of as many lines as the words have, up to four
      (more scroll), "Your text" in it while it's empty. Enter starts
      a new line in it, as it does in the words typed on the cloth
      (there since 0.4.1; see the Type tool). The next
      words say "Text" until they're typed. Each key sews the
      lettering picked again and calls it by its first line (its first
      24 characters and "…", where it's longer); with none typed it
      stays as it was until there are some. All that's typed while the
      keys stay in the field is one change.
    - **Font:** a box with the family's name and an arrow, which opens
      the fonts (below). The next words are in the first there is of
      Poppins, Inter, Arial, Helvetica, Liberation Sans, DejaVu Sans
      and FreeSans, or else the first font there is. The capitals stay
      as tall in another font, and the lines as far apart.
    - **Style:** **Bold** (a heavy B; on for the next words) and
      **Italic** (a serif I, leaning), each a button 30 × 30 that's on
      or off (quiet fill; on the accent wash with its mark in the
      accent while it's on); and after them the **thread's dot** (20
      across, with its faint edge), which opens the threads there are
      beside it, as the dot under the tools does: the one chosen is
      what's picked is sewn in, and what's drawn next.
    - **Height:** how tall the capitals are, 3 to 40 mm by halves; 8
      for the next words.
    - **Tracking:** the room added between all the letters, by
      tenths of a millimetre, down to half the capitals' height less
      (−4 mm of capitals 8 mm tall, −20 of 40; never less than 1 mm
      closer) and up to their whole height more (8 mm of capitals 8 mm
      tall, 40 of 40; never less than 5 mm further); 0.4 for the next
      words. (It went from −1 to 5 mm whatever the size, which the user
      found far too little at both ends, setting College: that font leaves a seventh of its
      capitals' height between two letters, so a millimetre is next to
      nothing of tall ones. Half the height brings letters to touch and
      into one another. What it's set to stays where the capitals are
      made shorter, the rail reaching as far as it is.)
    - **Kern** and, under it, **Pair:** the room added between one
      pair of letters, −3 to 3 mm by 0.05; which pair, between two
      chevrons (Previous pair, Next pair) that go through them and
      round again, the two letters shown with a space between ("T e";
      a new line shows as ⏎ and a space as ␣). At nothing, the pair
      has no room of its own. Only of words with two characters or
      more. A pair's room stays with the pair as the words change
      (since 0.4.0; before, it stayed at its place in the words, so
      with the V and A of "AVA" brought together, an L typed in front
      left the room between the A and V of "LAVA"): typed before the
      two, or taken away before them, in the panel's field, on the
      cloth or in the fonts' window, the same two letters side by side
      have it still; one of them typed over or taken away, or something
      typed between them, and it's gone with the pair.
    - **Leading:** how far apart the lines are, in capitals: 0.5 to 5
      by 0.05, shown to two places ("1.50 ×"); 1.5 for the next
      words. Only of words on more than one line.
    - **Width** and, under it at the right, **Reset** (a quiet
      capsule): how wide the letters are stretched, 50 to 200%. Only
      of lettering that's been stretched (by the handles of its frame:
      what the frame made of its size is the lettering's own once the
      panel has it in hand, so a corner dragged out shows as its
      height, and a side as its width) and isn't on a path. Reset
      gives the letters the font's own shape again, and the rows go.
    - **Align:** three buttons as the style's (Lucide
      `text-align-start`, `text-align-center`, `text-align-end`, 16):
      Align Left, Align Center, Align Right; centred, for the next
      words. On a path, it's where they stand in the room they have
      on it.
    - **Baseline:** a rail of **Straight**, **Arc Over** and **Arc
      Under** (under its name, where the three are too long to stand
      beside it), and for an arc its **Radius** (200 mm when it's first
      an arc, the middle of its rail: a gentle curve, to be made
      tighter from there. It was 20 mm, where the user found the
      letters all run into one another, and had to drag the radius out
      to 20 cm each time before setting it. An arc turned the other
      way keeps its radius).
      - The radius goes from 8 mm to 5 m (since 0.3.10; it stopped at
        80 mm before, which left no way to a gentle curve): at the far
        end the words a hoop takes are as good as on a straight line
        again (100 mm of them rise a quarter of a mm in the middle).
      - Its rail isn't read evenly: each stretch of it is as many
        times the radius (a quarter of the way along is 40 mm, half
        200 mm, three quarters 1 m), so the curve grows gentler by as
        much all the way along, and the tight arcs aren't crowded
        into the rail's first few points by the wide ones.
      - It's set by half a mm under 100 mm, by 5 from there to a
        metre and by 50 beyond: where the pointer puts it, and a step
        at a time by the arrows with the keys on it, up or down
        across where the step changes. A radius past the ends (words
        made larger with their arc) stays as it is until it's set.
      - (`widgets::slider_by` with a `Scale`, which any slider read
        otherwise than evenly can use; `RADII` in the Lettering
        panel.)
    - **Put on a Path** (a quiet capsule under the rail, for lettering
      that's picked): pressed, it's in the accent, "Click the path it
      should follow" is under it, and the Type tool is in hand; the
      next click on the cloth is the path's. On something drawn that
      isn't lettering, a photo or locked, the letters stand along its
      outline where it lies (its first line, from its start; along an
      open line they're lined up at its left), and what was drawn is
      gone from the design: one change. A click on anything else, on
      nothing, the button again, Escape, another tool taken, or the
      panel closed gives the wait up, and no words are begun by that
      click.
    - **On a path**, in place of the rail, of lettering that's on one:
      "On a path" with **Straighten** at the right (the lettering on a
      straight line again, its middle where it was; the path isn't
      drawn again), **Start** and **End** (0 to 100% of the path: the
      room the letters are lined up in, as Align says; with the end
      at 100% and not yet set, they're lined up at the start), and
      **Side** with a switch, **Flip**, that stands them on the
      path's other side. The cloth has the same three to drag: the
      brackets (§8, lettering on a path).
    - **Stitch:** a rail of **Satin**, **Fill** and **Run**; satin
      for the next words. In a font made for embroidery (below), whose
      letters are single lines, Satin is a satin 1 mm wide along the
      lines, and Fill is the running stitch along them, with nothing
      there to fill. Changed to such a font, a satin or a fill becomes
      that running stitch; changed back to a font of outlines, the
      running stitch becomes a satin. Since 0.4.0 a satin of
      outlined letters is made with its Corners **Divided** (the
      Stitch panel, below): every stroke a straight piece, or one that
      turns only as a curve does, one run through where two meet and
      the other ended on its side, so no thread piles up in a letter's
      points; lettering in a design saved before is left as it was,
      and is sewn so by choosing Divided there. Lettering sewn as some
      other kind (in the Stitch panel) has none of the three lit.
    - With the next words in hand, under a line: **Add to Design**
      (solid accent; not to be pressed with no words), which puts them
      in the middle of the hoop, picked: one change; and "Or click the
      cloth where the text goes."
  - A slider dragged is one change, however far; a button, the rail,
    Reset, Straighten and Flip are one each. Whenever the lettering
    picked is set otherwise, the next words are set as it is, but for
    what they say, where they are, a path, and the room of single
    pairs.
  - **A font that isn't on the computer.** A design keeps its
    lettering's outline, so it opens and sews without the font it was
    set in; the words can't be set again (typed, sized, spaced) until
    they have a font there is. It's said twice: as the design is
    opened, in a notice titled "A font is missing" with a line for each
    such font ("“Nowhere Sans” isn't on this computer. The lettering
    set in it sews as it was saved; to change it, choose another font
    for it first."; with something left out of the file too, the lines
    come after that notice's own); and in this panel, with such
    lettering picked, under the font's box (12, in `warning`): "This
    font isn't on this computer. Choose another to change the
    lettering." Another font chosen, it's lettering like any other.
  - **The fonts** (a popover under the font's box, 272 wide): a search
    ("Search fonts"), a rail of **All**, **Run** and **Satin**, and
    under a line the fonts by name, whatever their letters' case, in a
    list 300 tall that scrolls: the computer's and Broidy's own. Not
    the ones whose names begin with a dot (since 0.3.9): the system's
    own, which it keeps out of sight (the Mac has the pieces of its
    own font so, one of numbers alone, one for each other script) and
    no program lists; lettering that's set in one already is still set
    and sewn in it. Each
    row (28 tall) is the family's name; after it, for a font **made
    for embroidery** (drawn in single lines, to be sewn along: the six
    of Broidy's own that are), three short dashes in the accent, which
    say so when hovered; and at its right a check, in the accent, on
    the one in use, which is in the middle of the list as it opens.
    Run lists the fonts made for embroidery alone, Satin the others. A
    font pressed is the font, and the popover goes: one change. A
    press away from it, or the box again, puts it away.
    - **Each name in its own font** (since 0.3.9): a row's name is set
      in the font it names, as the engine sets words on the cloth, in
      the color of the list's words: at the size that has its capitals
      11.5 pt tall, as lettering is sized by its capitals (no smaller
      than 13 pt nor larger than 24, whatever they are), standing 19 pt
      down its row; a font made for embroidery has its lines drawn with
      a pen 1.1 pt wide. A name wider than its room in the row is made
      narrower, whole. A font that hasn't a letter of its own for each
      of its name's (one of symbols, or of another script; and any the
      engine sets in another font) is named in the app's own letters,
      13 medium, as all were before. The names are set off to one side
      from when the list first opens, the ones in sight first: a row
      says its name in the app's letters for the instant its own takes.
      Read aloud, and found, a row is the family's name either way.
  - **Browse Fonts** (since 0.3.9): at the right of the font's row, 6
    after its box (which is that much narrower), a small button (30
    square, as Bold and Italic are; "Aa", 13 semibold; on the accent's
    wash while its window is open; "Browse Fonts" to hover; the list
    of fonts still hangs from the row's right, under it) opens the
    fonts' window on the lettering in hand, the one picked or the next
    words, as it's set: words tried out in the fonts there are, with
    nothing set until it's told to.
    - A window over the app's (the popup's frame, 20 inside, corners of
      14), 828 wide inside: its title, "Browse Fonts" (16 bold); 14
      under it, two columns 20 apart; 16 under them, at the right,
      **Cancel** and **Apply** (capsules, 8 apart, Apply solid accent).
    - Left, 248 wide: the fonts as the font's box lists them, the same
      search, the same rail of All, Run and Satin, each row's name in
      its own font, the one tried checked and in the middle as it
      opens; the list 388 tall. A font pressed is the one tried, its
      capitals as tall as they were. The Up and Down arrows go through
      the list: each press tries the font over or under the one tried,
      among the ones listed (searched, or of a kind: among those; from
      the first of them, or with Up the last, where the one tried isn't
      among them), no further than the first or the last, and on while
      the key is held; the list is scrolled no more than has that row
      in sight, and the picture follows. They're the list's wherever
      the keys are in the window, the search too, but in the field of
      words, where they go from line to line of them. (Under the font's
      box, where a font pressed is the font chosen and the list goes,
      the arrows aren't the list's.)
      The row of the font tried is lit: on the accent's soft wash (the
      accent at 14%, corners of 6), with its check, and the light goes
      with the arrows as the check does. There's one light to see,
      then: once an arrow has gone on, the row the pointer was left
      over isn't darker for it until the pointer moves again, and the
      row last pressed, which had the keys, gives them up. (Under the
      font's box the font in use has its check alone, as before.)
    - **Fonts missing letters** (since 0.3.16): a font that hasn't a
      letter of the words tried (one the engine would set in another
      font, or not sew) is left out of the list, of the search and of
      All, Run and Satin alike; spaces and line breaks aren't letters,
      and with words every font has, as plain letters are in most,
      nothing is. Under the list, while some of the ones searched or of
      the kind are left out, a row 28 tall (the list 36 shorter, the
      column ending where it did) says how many, "160 fonts missing
      letters" (12, secondary, at its left), and at its right a quiet
      capsule, **Show** ("Show fonts missing letters" to hover and read
      aloud), lists them in their places, marked: the name at 45% of
      its color, and at the row's right, before any check, the letters
      it's missing (12 medium, secondary; four at most, or the first
      three and "…"), "Missing letters: Ł ź" to hover and read aloud.
      Pressed again, **Hide** leaves them out again; the count says the
      same either way, the button saying what it does. It's for the
      words in hand, so it isn't kept: the window opens with them left
      out each time, as it opens with nothing searched. The font tried
      is never left out, whatever it's missing (a window that hid the
      font it's showing the words in would leave its check and the
      arrows nowhere): it stays in its place, marked, and isn't counted;
      once the arrows or a press have gone on from it, it's left out as
      the others are. The arrows go through the ones listed alone. A
      font's letters are looked for in its map of them (the face the
      words would be set in, bold and italic as they are, the letters
      put together as the words would be shaped), off to one side once
      for each change of the words, a newer change taking over at once;
      until it's found for them, the list leaves out what it did for
      the words before (nothing, as the window opens on words new to
      it; at once, opened again on the same words). Where what's left
      out changes, or they're shown or left out again, the one tried is
      brought into the middle of the list again. (The font's box's own
      list leaves none out.)
    - Right, 560 wide, **the picture** (256 tall, corners of 12, on the
      table's color): the hoop, its middle in the picture's, its width
      across the picture all but 16 either side, so what's taller of it
      than the picture is out of sight; its cloth the design's, with a
      line round it, squared every 10 mm (the lines through its middle
      darker); and on it the words as they're set, in the thread
      they're sewn in (what's picked's, or the thread in hand), level,
      their middle in the hoop's, as large as they'd be: a height in
      millimetres is seen against the hoop for what it is. Words that
      wouldn't all show so are shown as much smaller as has them all in
      the picture with 14 round them, the hoop with them. A font made
      for embroidery is drawn in lines 0.4 mm wide. Under it (12.5,
      secondary): the font, how tall its capitals are and how large the
      words come to, "Sacramento · 21.5 mm · 82.7 × 34.3 mm".
    - Under that, what's set here, as the panel's rows are (a name 92
      wide, then what sets it): **Text**, a field three lines tall;
      **Style**, Bold and Italic; **Height**, 3 to 40 mm by 0.5;
      **Tracking**, as the panel's (down to half the capitals' height
      closer, up to their whole height further, by 0.1); and, of more
      than one line,
      **Leading**, 0.5 to 5 by 0.05. The picture follows each.
    - **Apply** sets the lettering in hand so: its words, font, bold
      and italic, height, tracking and leading, one change; where it
      is, what it stands on, how it's stretched and lined up and the
      room before single letters stay its own, and in a font of
      another kind (of lines, of outlines) its stitch follows as the
      font's box has it. It waits (35%) with nothing of the words to
      sew. **Cancel**, Escape or a press outside the window leaves
      everything as it was.
  - With the words of the lettering picked being typed in the panel, a
    click on the cloth is done typing them, as a click away from words
    typed on the cloth is: no other words are begun by it.

- **Transform.** In its panel, where what's picked is, how large, and
  how it's turned: said, and typed. What's picked, objects and pictures
  to draw over alike, is taken as one, by the box round it all: the
  box the frame on the cloth is drawn round. What it shows is 14 in
  from the panel's sides and 12 under its head, and is scrolled where
  there's more than fits.
  - Its foot: how many layers are picked, and the size of the box
    ("2 layers · 40 × 25.5 mm"); nothing with nothing picked.
  - With nothing picked: "Select something to move, resize or turn
    it." (11.5, secondary), and nothing else.
  - **A field** is 26 tall on the field's surface with corners of 7 and
    a line round it, in the accent while it's typed in: what it's at
    (12.5 medium) in the unit the sizes are shown in. Clicked, what's
    there is all selected, to type over. What's typed is taken once,
    at Enter or when the keys go elsewhere: one change; Escape gives
    it up (and isn't the cloth's then, to let go of what's picked by).
    It may be typed with its unit ("12mm", "1 cm", "0.5 in", and a
    comma for the point); with none, it's in the unit shown. What
    isn't a number changes nothing, and what's past the field's ends
    is taken as the end. While what's picked is dragged or resized on
    the cloth, the fields say where it is and how large as it goes.
  - **Position**, under its name (12.5, secondary): the nine points,
    then **X** and **Y**, each a letter before its field. The nine
    points are a square of 30 with a dot at each corner of the box, at
    the middle of each side and in its middle, the one chosen larger
    and in the accent (the middle, when the app opens); hovered, they
    say "Reference point: X and Y show this point; resizing keeps it in
    place". X and Y are where that point is from the hoop's middle, as
    the rulers count (to the right, and down), −500 to 500 mm. One
    typed moves what's picked until the point is there.
  - **Size:** **W** and **H**, how wide and how tall the box is, 0.5
    to 500 mm, with a link between them (Lucide `link-2`, in the accent
    on the accent wash; `unlink-2`, plain, when it's off; "Keep
    proportions"). One typed resizes what's picked until the box is
    that size, the point chosen staying where it is: the other with it
    while the link is on, as it is when the app opens, and alone while
    it's off. With a picture to draw over picked the link is on and
    can't be pressed, and says why: a picture is only resized whole.
    (The box is of what's sewn, which a fill's pull or a satin's width
    keeps a little off its outline: the size is tried until what's sewn
    is the size typed, to within a few hundredths of a mm.)
  - Under a line, four rows, each a name (12.5, secondary) with what
    it has after it, all beginning at the same place across:
    - **Rotate:** a field 72 wide that says how far what's picked is
      turned, from −180° to 180°, the way a clock's hands go (the other
      way with a minus); hovered, it says so. An angle typed turns
      what's picked until it's turned that far, at Enter or when the
      keys go elsewhere, as the other fields take what's typed: there's
      nothing to press after it. Beside it Turn left and Turn right,
      the quarter turns of the arrow's bar, and the field follows them,
      as it follows what's turned by its frame on the cloth. It's
      turned about its middle. One change.
    - **Flip:** Flip horizontal and Flip vertical.
    - **Hoop:** Center in hoop, Center horizontally in hoop, Center
      vertically in hoop (the bar's three, the same way) and **Fit to
      hoop** (Lucide `expand`), which makes what's picked, together as it is, the size that just
      goes in the hoop with 2 mm to spare at each side, and puts it in
      the hoop's middle: one change.
    - **Copy:** Copy (Lucide `copy`).
    The flips, the centring and the copy are the arrow's bar's, done
    the same way. A button here is 30 square on the quiet fill with
    corners of 7, its icon 17, and says its name when hovered.
  - With nothing picked that can be changed (what's locked can't), the
    fields and the buttons are at 35% and can't be pressed, but for
    the nine points, the link and Copy: where it is and how large is
    still said.
  - **Shape Modes** and **Pathfinders**, under a line, with two shapes
    or more picked (objects that cover cloth and aren't lettering, a
    photo, hidden or locked): a row of buttons under each name. Shape
    Modes: Unite, Minus Front, Intersect, Exclude (Lucide
    `squares-unite`, `squares-subtract`, `squares-intersect`,
    `squares-exclude`). Pathfinders: Divide, Trim, Merge, Crop,
    Outline, Minus Back (Broidy's own for Divide, Trim and Outline,
    drawn as two squares the same way; Lucide `merge` and `crop`; and
    for Minus Back, `squares-subtract` turned half round). Hovered,
    each says its name and, under it, what it makes in a line ("The one
    at the back, less what the others cover."). The one in front is
    the one sewn last. Pressed, the shapes picked are made into the
    others, which are what's picked then, each new one named as a new
    object of its stitch is: one change. Where nothing would be left
    (Intersect, of shapes that don't overlap), nothing is changed.

- **Path.** In its panel (Lucide `vector-square`), the objects made
  from the ones picked: what a drawing program has in its Path menu,
  by the names it has there. Fifteen rows, always all there, 8 in
  from the panel's sides and 8 under its head, scrolled where there's
  more than fits; in five groups, a line between with 6 over it and
  under it:
  - **Union**, **Difference**, **Intersection**, **Exclusion**,
    **Division**, **Cut Path**: shapes made of shapes. Union is all of
    them as one shape, sewn as the one in front; Difference, the one
    at the back less what the others cover; Intersection, where they
    all overlap; Exclusion, what they cover less where they overlap
    (the engine's Unite, Minus Front, Intersect and Exclude, which the
    Transform panel has too). Division cuts each shape the one in
    front lies partly over in pieces, what's under it and what isn't,
    and the one in front goes. Cut Path cuts with the outline of the
    shape in front: a shape whose outline it crosses is that outline
    in the pieces between the crossings, lines of running stitch; a
    line it crosses is in pieces sewn as the line was; what it doesn't
    cross is as it was; and the one in front goes.
  - **Combine**, **Break Apart**, **Split Path**, **Split into
    Columns**: Combine makes the
    objects picked one object drawn with the lines of them all, sewn
    as the one in front, nothing joined or cut (lines too: one object
    sewn along them all). Break Apart makes each line an object is
    drawn with an object of its own, so the line round a hole is a
    shape. Split Path makes each separate piece an object, its holes
    still in it. **Split into Columns** (since 0.3.12; asked by the
    user, who had set the order of an I's parts and wanted each of
    them a thing of its own, to cut the thread after: "when we make
    satin by hand, we make it piece by piece") makes each satin
    column found in what's picked an object: a satin between its two
    sides, sewn as it was, in a group by the object's name, each by
    that name and its number ("I 1", "I 2", "I 3"), the first of them
    the object there was. They come in the order the object's parts
    were asked for (Order, in the Stitch panel) where they were, and
    as they were found otherwise. Each is then a layer like any
    other: put in order among the layers, cut after, started and
    ended where it's said, sewn in a thread of its own; between two
    objects the thread is cut unless one begins where the other
    ends. It's done to shapes sewn in satin whose columns are found
    in them and to lettering in satin, which is then no longer its
    words (Undo brings them back); of several picked, each that has
    more than one column is split and the rest are left as they
    are. A column made so is reshaped by the nodes of both its sides
    (§ Nodes), since 0.3.12; until then it had none to move. Since
    0.3.16 (item 21 of its list) it cuts at the joins set by hand
    (§ Where a satin's columns meet): each column between two joins,
    as the satin is sewn with them moved, put in or taken away, is an
    object, lettering's at its letters' joins; before, the columns
    were found again as if no join had been set.
  - **Fracture**, **Flatten**: Fracture makes every part the shapes'
    outlines cut each other into a shape of its own, the topmost's
    that covers it; Flatten leaves each less what's hidden under the
    ones in front of it (the engine's Divide and Trim, which the
    Transform panel has too).
  - **Create Outlines**, **Restore Lettering** (since 0.3.12): the
    lettering picked made its letters, each a shape like any other,
    and letters made so made lettering again: the Edit menu's two
    ("Lettering made shapes", §12), here because this is where the
    user looked for them, among what makes shapes of what's picked.
    A letter of one straight stroke in a font of single lines, round
    an arc or along a line, is a letter made lettering again as any is
    (since 0.3.16: a lone I so set was made a shape that Restore
    Lettering didn't take, its letter's box having no width).
  - **Sides and Points** (since 0.3.15; the user, 2026-12-16, of what
    was offered with it: "Sides and Points para os agentes e no painel
    Path"), alone after a last line, with its icon of the selection's
    bar: the polygon's sides and the star's points set again, as that
    bar's button of the name does (§ The selection's bar). Pressed,
    the row stays filled as pressed and the same popover opens at its
    left, out over the cloth, the panel being at the window's right;
    Escape, the row again, a click anywhere else or another row
    pressed shuts it, as one change. Escape shuts it alone: what's
    picked stays picked. It waits, saying it wants a regular polygon
    or a star picked, where nothing picked is one. The popover's rail
    Polygon | Star at its head (since 0.3.16) is there too.
  - **A row** is 30 tall, the panel's width, with corners of 7: its
    icon, 17, 6 in from its left, and 10 after it its name (13). The
    quiet fill under the pointer, the pressed fill while it's pressed,
    and a ring in the accent while the keys are at it. Hovered, it
    says in a line what it makes.
  - The one in front is the one sewn last. A shape is an object that
    covers cloth (a fill of any kind, a satin column, an appliqué)
    and isn't lettering, a photo, hidden or locked.
  - A row that can't be done with what's picked is at 35% and can't
    be pressed, and says, hovered, under what it makes, what it wants
    picked (secondary): two shapes or more (Union, Difference,
    Intersection, Exclusion, Division, Fracture, Flatten); what's to
    be cut and, in front of it, the shape to cut it with (Cut Path);
    two objects or more (Combine); an object drawn with more than one
    line (Break Apart); an object in separate pieces (Split Path); a
    satin with more than one column to find in it (Split into
    Columns); lettering (Create Outlines); a shape that was made of lettering, in
    a font the computer has (Restore Lettering).
  - Pressed, it's done to what's picked: one change, and what's made
    is what's picked, each new object, and each sewn another way than
    it was, named as a new object of its stitch is (but a column,
    which is named for what it was a column of). Where there's
    nothing for it to do (Intersection of shapes that don't overlap,
    Division by a shape that lies over none of the others), nothing
    is changed, and the foot says so for four seconds: "Nothing
    changed: nothing to make that way."
  - Its foot, otherwise: how many layers are picked ("2 layers");
    nothing with nothing picked.

- **Document.** In its panel, what the whole design is made for: the
  machine, the cloth and the hoop, and how it's sewn. What it shows is
  14 in from the panel's sides and 12 under its head, and is scrolled
  where there's more than fits. Each thing set is a change to go back
  over, kept in the design's file, and has the stitches worked out
  again.
  - Its foot: with a machine, the file it reads and the shortest stitch
    the design keeps to ("PES · shortest stitch 0.4 mm"; 0.3 mm is what a
    design keeps to where its machine asks for none); with none,
    the hoop's size ("100 × 100 mm").
  - **Machine:** under its name, a box as wide as the panel with "Any
    machine" or the machine's name. Pressed, **the machines** (a
    popover under the box, 272 wide): a search ("Search machines"), and
    under a line a list 300 tall that scrolls, Any machine first, then
    the person's own machines under "My machines" (the ones made in
    Settings, §12; none, and the name isn't there), then
    each maker's name (11 semibold, secondary) over its machines, a row
    28 tall each, a check in the accent on the one chosen (a name too
    long for the row is cut short, and said whole when hovered). **In
    alphabetical order** (since 0.3.14, asked by the user 2026-12-16;
    before, the makers and their machines were in the order the list's
    file has them, Brother first and Baby Lock after it, a Janome 550E
    over a 500E, and Broidy's own machine at the end of its maker's):
    the makers by their names, Baby Lock, BAi, bernette, BERNINA,
    Brother… to ZSK, and each maker's machines by theirs, whatever the letters'
    case and a number in a name as the number it is (a PE535 before a
    PE800 before a PR1055X, an SE630 before an SE1900); the person's
    own machines under "My machines" the same, whatever order they
    were made in (in Settings, where they're made and changed, they
    stay in the order they were made). The list is put in order where
    it's read (`machines::all`, `machines::by_name` in the engine), so
    it's in that order wherever it's offered, here, in Settings, in
    Send and to agents, and the list's file stays as it came. The
    machine for any commercial one, "Commercial machine (DST)", is
    among the makers at C, where its name puts it. The
    search is by a machine's name or its maker's; "No machines found"
    where there's none. One pressed is the machine, and the popover
    goes. A design with nothing in it takes the machine's usual hoop;
    one with something in it keeps its hoop where the machine has that
    size, and takes the usual one where it hasn't; and its shortest
    stitch is the machine's, where the machine asks for one. Nothing
    sewn is moved. A press away from it, or the box again, puts it
    away. The makers' machines are a hundred and two (since 0.4.0:
    the list was taken again as its makers have it at their 0.1.27,
    which brought the **Brother Innov-is BP2100** (180 × 300 with the
    130 × 180, 100 × 100 and 60 × 20 frames, PES, on a USB stick or
    its USB cable) and the three of **BAi**, a maker it hadn't, The
    Vision and The Vision 2-Head (500 × 400, 390 × 390 and 290 × 290)
    and The Mirror (500 × 350 and 290 × 290), all DST; none gone, and
    none going by another word than it did. It brought too how fast
    most of them sew, in stitches a minute, which the engine reads
    (`Machine::speed`; none where the list doesn't say, 14 of them)
    and nothing shows or uses yet. Before, since 0.3.16, ninety-eight,
    taken as its makers had it at their 0.1.25, which
    brought the **Brother Innov-is 750E**; the user's item 31 for
    0.3.16; before, since 0.3.14, ninety-seven, taken as the list
    stood on 2026-12-15, with Necchi's Logica NCH01AX and NCH05AX and
    Creator C2000 and VERITAS's Florence and Isabelle, makers it
    hadn't). The Innov-is 750E is the list's (since 0.3.16; from 0.3.15
    it was Broidy's own, asked by the user 2026-12-16, said to take a
    design on a USB cable): 130 × 180 with the 100 × 100 and 20 × 60
    frames, PES, its figures not tried on the machine, and without the
    130 × 300 frame sold for it, which is sewn a part at a time where
    a hoop here is a field sewn whole; a design goes to it on a USB
    stick, there being no cable to a computer: Brother's manual for
    its USB port (the Innov-is 750E's, the NV750E's, and the PE-770's
    and PE-780D's in the US) says "Only a USB flash drive (USB flash
    memory) can be connected to the USB port on this machine."
    Broidy's own beside them is one, the user's: the Brother Innov-is
    NV880E is there once, Broidy's own, which says the machine takes a
    design over its Wireless LAN as was tried on one: the list came to
    have the machine too, and
    that one isn't shown (`replaces`, in
    `engine/src/machines/more.json`); a design that names it by the
    list's word finds Broidy's. Its hoops and its file are the same in
    both; how fast it sews, 850 stitches a minute, Broidy's says since
    0.4.0 as the list's does (its figure, not timed on the machine).
  - **Fabric:** a box beside its name (names are 76 wide here, and a
    row 34 tall) with a menu of the eight kinds of cloth the design is
    worked out for: Woven, Light woven, Knit, Stretch knit, Cap, Soft
    cap, Towel and pile, Leather and vinyl. (The cloth it's previewed
    on, its color and weave, is the eye's in the foot, not this.)
  - **Hoop:** a box with the hoop's size in the unit shown, or
    "Custom". Its menu: the machine's own hoops where one is chosen,
    under a line the usual sizes it hasn't, and under a line
    **Custom**; taller than the window has room for, it scrolls. A hoop
    that's none of those listed shows as Custom.
  - **Size**, of a hoop of one's own: under the Hoop row, two fields
    (26 tall) with "×" between and the unit after, width then height,
    in the unit shown. A side is typed with a comma or a point, taken
    at Enter or a click away, given up with Escape, and kept between 10
    and 1000 mm: one change each.
  - Under a line, **SEWING** (11 semibold, secondary), and four rows,
    each a quiet word for what it's about, what it does, and a switch
    at the right; hovered, a row says in plain words what's sewn with
    it on and with it off (280 wide):
    - Layers, **Remove overlaps** (on in a new design): a fill isn't
      sewn where another fill over it will cover it, but for a little
      kept under the edge.
    - Threads, **Group threads:** each thread sewn in as few goes as
      the layering allows; the layers stay listed as they are.
    - Order, **Cap order:** the design sewn from the middle out and the
      brim up, as a cap needs; the order is then set by the app, not by
      hand.
    - Travel, **Sew over fill:** the thread between the parts of one
      object sewn across a fill that's sewn there already, where it
      shows, in place of being cut.
  - **Narrow satin** (0 to 3 mm by 0.1; 1 in a new design): the width
    under which a satin is listed among the issues as better sewn as a
    running stitch, which is what it says when hovered. Dragged, it's
    one change, however far.

- **The work area:** the table, with the rulers docked along its top and left
  (§8), and the hoop on it. What the tool in hand does there:

  | Tool | On the cloth |
  |---|---|
  | Select | A click picks the object whose thread is under it (the one on top), or, with no thread there, the reference picture under it (the one over the others; not one that's locked or hidden); a drag on one moves what's picked, into line with the other objects it comes near (*Lined up while it's moved or resized*, below); a press on nothing lets go, and dragged from there bands the objects it reaches (objects alone: no picture is picked by a band). With Shift held, what's picked stays picked: a click on an object, or on a picture, picks it along with the rest (an object with all it's grouped with), or, where it was picked, lets it go, and then nothing is moved; a press on nothing lets nothing go, and the band from there picks what it reaches besides. The frame's handles resize, stretch and turn (§8). What's picked has a bar of its own under the cloth (the selection's bar, below). **Lettering clicked twice** (since 0.3.10) has its words typed again where it is, as the Type tool types them at one click: the box that's nothing but its edge, the caret among the words where they were clicked, none of them chosen; Select stays in hand, and Ctrl+Enter (⌘Enter on a Mac) or a click elsewhere leaves the lettering picked with its new words, one change, Escape as it was (Enter did until 0.4.1, and starts a new line of them since, as with the Type tool; along a line, where they are one line, it still does). Two clicks more in the box choose all the words. While they're typed the frame round what's picked, its handles and the selection's bar are away (Delete and the arrows are the words'), and the pointer among the words is the one that types. **Any other object clicked twice** (since 0.3.15) has its stitches opened to be set by hand, Nodes taken in hand (§8, *Stitches set by hand*). What's locked is clicked twice to no end. |
  | Nodes | The arrow, with the points of the outline of the one object picked showing in place of the frame, to reshape it by: a node, a handle or a stretch between two is dragged, a place on the outline clicked twice gets a node and a node clicked twice is taken away (§ Nodes, below). Away from the outline it picks, moves, lets go and bands as Select does, but for picking an object alone, out of its group; what has no nodes to show keeps the frame. Its bar under the cloth has Split. |
  | Running stitch, Satin stitch, Fill stitch | Drawn by hand with the button down, sewn as it's drawn. Satin is 4 mm wide; Fill closes what was drawn. |
  | Line | A straight line from the press to the release. With Shift held it keeps to the nearest of the angles an eighth of a turn apart: level, upright, or half way between. Shift pressed or let go while it's drawn turns it there and back. |
  | Rectangle (since 0.3.14) | A rectangle drawn out from the press to the release, the two its opposite corners, whichever way it's dragged. With Shift held it's a square, as far across as the longer of the two ways, and down; with Option held (Alt) it's drawn about the press, its middle, as far each way; both at once too, and either pressed or let go while it's drawn changes it there and back. Shown sewn while it's drawn, as it will be. Let go, it's a new object, a fill set as the Fill tool is (its angle and spacing), in the thread in use, named as a new fill is ("Fill 1"), last in the order sewn; one change. Nothing is picked after it, as after the other drawing tools, and the tool stays in hand. One too small to take two stitches isn't kept. The press, and the corner that's dragged, are taken into line with what's on the cloth (*In line before a shape is drawn*, below). |
  | Ellipse (since 0.3.14) | An ellipse in the box drawn out from the press to the release, as the Rectangle's: a circle with Shift, about the press with Option (Alt). A fill, as a rectangle is. |
  | Polygon (since 0.3.14) | A polygon of equal sides drawn out from its middle: the press is the middle and the pointer a corner, so dragging round turns it and dragging out grows it. With Shift held it stands upright, a corner straight up, and is as far out as the pointer is from the middle. As many sides as its bar says (6 to start with; 3 to 20); ↑ and ↓ pressed while it's drawn give it a side more and a side less, there and in the bar. A fill, as a rectangle is. |
  | Star (since 0.3.14) | A star drawn out from its middle, as the Polygon: the pointer is one of its points, Shift stands it upright. As many points as its bar says (5 to start with; 3 to 30), ↑ and ↓ a point more and a point less while it's drawn; the corners between the points are as far in as the bar's Inner radius says, a part of the way out to the points (50% to start with; 10 to 90%). A fill, as a rectangle is. |
  | Border | A click on an object sews a border round it, and picks the border, named as a new object of its stitch is ("Border 1", "Border 2"). It goes round the outside of the object's stitches: as far past its outline as a fill's rows or a satin's stitches are carried for the pull on the design's cloth (0.2 mm round a fill on woven cloth), its corners as sharp as the outline's. |
  | Satin Column | Points placed side to side, a pair at a time, a rung drawn across each pair; the column is sewn between the two sides. Before each press a dashed line shows what it would make of the column, the pointer is the Pen's pen with a column bending by it, and the point is taken into line with what's on the cloth (since 0.3.16; see Points). A click on a point placed makes it a corner or smooth again, and a drag moves it; by the pen a mark says which a click would do there (since 0.3.16; see Points, What a press would do). |
  | Pen | A click places a corner; pulled as it's placed, a smooth point with its handles. A press on the first point closes the shape; on the last, ends the line (by the pen a mark says so, a ring and a tick, since 0.3.16; see Points, What a press would do). With Shift held a point keeps to the angles from the one before it, and its handles to the angles from it, as a line does. Finished, the line stays picked, and while nothing's being placed the open line picked alone (not locked, not lettering) shows its points, as the iPad app's resting points: a press on its last point, or its first, takes it up again, and the points placed next go on from that end (from the first, the line is turned round; by the pen an arrow from a bar says so, since 0.3.16). Finished, it's the same object, longer, one change; closed round room of its own, a running stitch is a fill, as a line placed and closed is, and named for it. Ctrl+Z or Delete taking back a point it had lets it go, as it was. |
  | Curvature | A click places a point and the curve runs through them all. A click on a point makes it a corner or smooth again; a drag moves it; a click on the first closes the shape. Before each press a dashed line shows the curve it would add, the pointer is the Pen's pen with the tool's own curve by it, and the point is taken into line with what's on the cloth (since 0.3.16; see Points). Over a point, a mark by the pen in the curve's place says what a click there would do: close the shape, make the point a corner, or make it smooth again (since 0.3.16; see Points, What a press would do). |
  | Blob Brush | Paints a fill 4 mm wide, one shape with the fills of its thread it runs onto. A ring round the pointer shows how much it covers. With Alt (Option) held it's an eyedropper, as the Brush is. |
  | Brush | Drawn by hand with the button down, sewn as it's drawn in the style its bar is set to, 4 mm wide to begin with: a new object each stroke, a satin or a running stitch, set and reshaped afterwards as any other. A ring round the pointer shows how wide it is. A tap leaves one figure, with a style that stamps them, and nothing with another. Grass stands to the left of the way the stroke goes: up, of one drawn left to right. With Alt (Option) held, and nothing being drawn, the pointer is an eyedropper (Lucide `pipette`, 22 px, its tip where the pointer is, near black with a white edge round it, in place of the system's pointer and the ring): a click takes the thread in front there, of whatever object, locked too, the spool the design says it is with it, for what's drawn from now on, the latest of the threads used lately; nothing's drawn, and what's picked stays as it is. On the cloth alone it takes nothing. Let go of Alt, it's the brush again. |
  | Eraser | Rubs out 3 mm wide, from what's picked or, with nothing picked, from everything. **A satin column sewn between two sides** (drawn with Satin Column, or made by Split into Columns) is rubbed across too (since 0.3.16; item 44 of its list, the user, 2026-12-18: "coloque outro agente para fazer o 44"; until then it was left as it was): where the eraser goes right across it, from one side to the other, at any slant, the stretch it went over goes from both sides at once, every stitch across there that it touched, and what's either side is a column of its own, sewn between its own two sides as the column was, in its thread and stitch, with its name, in its place in the sewing order, the thread trimmed after the last as it was after the column. A rung (a line drawn across the two) goes with the piece it crosses, sewn as it was; one within 0.1 mm of where the stretch went, or in it, goes. A graze of one side, a bite into it, a dab narrower than the column, or a rub along it that doesn't come out of it, leaves the column as it was: nothing is narrowed, a side alone never cut. Rubbed along from end to end it goes whole, as a line does; a stretch left shorter than the eraser keeps (0.1 mm at least) goes too. A ring (a column between two closed sides) rubbed across once is opened there, one column; twice, two. It's one change to go back over, with whatever else the stroke rubbed. A shape sewn in satin columns found in it, rubbed into pieces as before, keeps each join set by hand with the piece its middle is in, an end bitten off taken in to the piece's edge and one rubbed out gone with what's rubbed; those found are found again in each piece. Lettering in satin stays as it is, as all lettering does. |
  | Scissors | Pointed at a line, shows where they'd cut; a click cuts it in two there (a closed line is opened), the pieces picked. **A satin column sewn between two sides** (since 0.3.16, item 44, as the Eraser's; until then the scissors left it alone, showing nothing over it, and a click did nothing): pointed at anywhere between its sides, or on them, they show the cut right across it over the column's own lines, a line (the cloth's blue, 1.5) from one side to the other the way a rung would lie there, that is, the way its stitches go there (along its rungs where it has them), with the disc that marks a line's cut (white, 12 across, ringed in the cloth's blue) at each side in place of the one; a click cuts it there into two columns, each with both sides cut at that place, sewn as it was (its stitch and all that's set of it, its thread, its name), the first sewn straight on into the second, its start the first's and its end the second's, and both picked; one change to go back over. A rung goes with the piece it crosses; one within 0.1 mm of the cut goes, the pieces' ends being a rung there of their own. A ring is opened where it's cut, one column, its two sides going round the same way. Not within 0.1 mm of an open column's end. A shape sewn in satin (its columns found in it) is still opened at its outline, and lettering isn't cut. |
  | Eye Generator (since 0.3.15) | Makes an eye, in the style or the preset its bar is set to. **Drawn out** from the press to the release, it's as large as the box drawn, the two its opposite corners, as the Rectangle's is (Shift keeps it as wide as high, Option, or Alt, draws it about the press), shown sewn while it's drawn, as it will be. **A click** makes one at its usual size with its middle there: 12 × 10 mm, a closed eye 12 × 4.5, or the preset's own (a Tiny Teddy Bear's 4 × 5). Let go, it's a new group of the eye's parts, each an object named in the app's language (Sclera, Iris, Pupil, Outline, Highlight, Highlight 2; a closed eye's Lashes and Lid), sewn in that order, the group named "Eye 1", "Eye 2" and so on, last in the order sewn; one change; all of it picked, so the Stitch panel shows what it's set as, and the tool stays in hand. **It's a smart object**: the group keeps what the eye is set as (in the design's file, with the group), and its parts are made from that. Set otherwise in the Stitch panel, it's made again; moved, turned or resized, all of it alike (its frame dragged, among the ways), it's made again there at its new size, so a larger eye has its details back and a smaller one is sewn simpler, not stretched; its parts' names, or one hidden or locked, change nothing of that. One of its parts changed by itself (a node moved, another thread or stitch, one part moved alone) makes it an ordinary group of the parts as they are. What's made at each size, the smaller way across: under 4 mm, its dark part alone (no light, line round it or lashes); under 8, no white and one highlight at most; a part too thin to sew left out (each said in the panel as not sewn at this size). Since 0.3.16 (item 8 of its list, the Eye Generator's Phase 2) two sizes more: from 12 mm, **Detailed**, the line round the iris's rim where it's asked for, and a shaded iris in three bands; from 18, **Advanced**, the iris's fibers too, and four bands (from 8, two; under 8 a shaded iris is sewn in one thread). At 12 mm a usual iris has a ring 2 mm or more wide round its pupil, room for a rim line of half a millimetre and the band inside it; at 18 the ring is 3 mm or more, room for fibers two stitches long. What's asked for is kept, never changed by the size: a small eye made large again has all of it back. A **shaded iris** is sewn as nested rings from its rim in, each a satin round where it fits and a fill or satin in strokes where it doesn't, in threads between its own and the one it shades to (blends with no spool between them), each over the one before and the lights over them all; fewer bands where one of them would be too narrow to sew. **Its bands meet in long and short stitches** (since 0.3.16, item 48 of its list, the Eye Phase 2 offers): each band's edge over the one before goes out 0.3 mm and in as much by turns, a tooth every 2.4 mm halfway round the ring, in straight slopes (each band toothed alike, so it's as wide all the way round), its satin's stitches long and short there as a shade is blended by hand, on the 1/2048 mm grain a flower's points are on, so it's the same on every system; under a light and a little way round it the edge is smooth and the band stops where the next begins (the light covers it, and three layers there would be too dense); where the teeth would have a band sewn otherwise than with none (a narrow lens in strokes, not a satin round), the edges are smooth, as before. Always so, no switch: it's how a shaded iris is sewn, not a look to choose. What's under a part 2.5 mm or more across is cut back to 0.25 under it, so thread isn't piled up; a part up to 6 mm across is satin (between its sides, or round a ring; a round one up to 3.5 mm), a larger one a fill; the line round it a satin from 1 mm wide, under that a running stitch sewn three times or once (a person's and an anime eye's, its upper lid's, thicker at its middle and thin to its ends, with a thin line under the eye, its Lower Lid; and over a person's upper lid, since 0.3.16, its Lid Crease, a running stitch once, from 8 mm the smaller way). A slit too narrow for a satin (under 1.7 mm across at its widest) is a line down its middle, sewn three times (since 0.3.16). Since 0.4.0 (item 84 of its list) a pupil can be a **horizontal slit**, a goat's, sewn as the upright one is (a level line where it's too thin for a satin), or a **rounded rectangle**, a bar wider than tall, a satin up to 3.5 mm tall and a fill taller (a level line under 1.7 mm); both inside the iris and going with it where the eye looks. Since 0.4.0 (item 82 of its list) **an iris has a pattern**, from 18 mm where the ring round its pupil is 2.8 mm or more (left out and said otherwise), over its satin or bands and under the pupil: **Radial** is 0.3.16's fibers, as they were, each out from under the pupil toward the rim and back in a shade of the iris's thread; **Two-Tone** a collar the same way, in the second thread (Pattern Color, or Shades to), its fibers nearer one another and reaching 0.4 of the way out; and **Natural Fibres** (long, alike), **Spiral** (natural fibres turned about the pupil, 35° as it comes) and **Irregular Fibres** (short and unlike, begun and ended all over) a Flow Run in the second thread (item 85: its Radial pattern centred on the pupil, connected, its strokes sewn across to the next within 5 mm, on the 1/2048 mm grain), kept 0.3 mm clear of the pupil, inside the ring (inside the rim line where it has one) and clear of the lights, any piece of that room too narrow (under 0.8 mm) or too small (under 4 mm²) for one stroke to be sewn across to the next left out. Radial and Two-Tone aren't a Flow Run: each fiber goes out from under the pupil and back, and the pupil, sewn after, covers the thread from one to the next, which a Flow Run's strokes, all clear of the pupil, don't do. What's set of a texture is held to what sews cleanly: fibers out from under the pupil come no nearer one another at its edge than 0.7 mm where they'd be nearer than 0.3.16's are; a Flow Run's strokes are never farther apart than 2 mm, an Amount under 100% setting them farther apart up to that, so none is left alone a run too short. **Inner Ring**, from 12 mm where the ring round the pupil is 2 mm or more: a line round the pupil in the second thread, sewn three times, 0.8 mm out of it or a tenth of the ring, the farther, broken where a light is. An eye of 0.3.15 or 0.3.16 is opened and sewn as it was; Solid and Radial are kept in the file as 0.3.16 kept them (`fibers`), the rest as `iris_pattern`, and what's set of a texture, the inner ring and a rim width are written only where they're set. **Every style and preset sews with nothing the checks tell of** from 3 to 60 mm the smaller way (since 0.4.0, item 52 of its list: swept every half millimetre, 0.3.16 had 159 eyes too dense, with a run too short or, one, a fill too narrow, and none has now): a satin a large light is cut from isn't cut, and the light's sewn over it (its stitches piled into the notch or round the hole), where a fill still is, its rows stopping at the hole where what's left is wide enough; a light's satin has no underlay and pulls in nothing, and a slit, which nothing's cut for, has no underlay of its own over the iris; a satin round a ring is spaced along its middle, not its outside, so its inside isn't crowded; a band's satin stops under a light only where the pupil begins (stopped where the next band begins, its stitches twisted); a band's edge is toothed only between two bands sewn as satin (a band sewn as a fill meets the next smoothly); a band sewn as a fill is cut under a large light by the generator only where what's left has no sliver a row or two wide, and otherwise kept whole under it, never cut back by the planner into rows too short to sew; and a light sewn as a fill has no underlay where nothing was cut away under it, and where something was, its underlay keeps 1 mm inside its edge, over the bare cloth in its middle. What a visible change that is: the lights a hair smaller (no pull), a ring's outer edge a little more open, a fill band's edge smooth where it was toothed. Since 0.4.0 (item 80 of its list) **an open eye has an expression**, Neutral as it comes, with an intensity, half way as it comes: it moves what's made and not what's set, so Neutral, or any at 0%, is the eye exactly as it is, and an eye under 8 mm the smaller way is made as it is. Happy pushes the lower lid up into a smile (18% of the way at its middle at full intensity) and makes the pupil 10% and the lights 20% larger; Sad droops the upper lid toward the outer corner and makes the lights larger; Angry brings the upper lid down at the inner corner and the lower up, the pupil and lights smaller; Surprised opens it 20% wider above and a little below, the pupil 35% smaller and the lashes longer; Sleepy brings the upper lid 30% lower all along, the lights smaller and the lashes shorter; Curious opens it a little more above and less below, the pupil larger; Friendly pushes the lower lid up a little at its middle, the lights larger. A lid is never brought over a round, oval or bar pupil: it stops 0.6 mm clear of it or three tenths of the ring round it, the farther, and past the upper lid's line, moving less than the intensity asks where it must (an upright slit is made shorter instead), and a pupil made smaller is no smaller than 2.6 mm across. Where the lids move, a shaded iris's bands each stop 0.5 mm farther short of them than the one before, the lights keep their place on the pupil, and the white is a fill wherever one isn't too narrow, its specks left out. Since 0.4.0 (item 81) **an eyebrow** can be switched on, off as an eye comes: a line from over the inner corner to a little past the outer, Arched, Soft, Straight or Angled, as high over the eye as its Height Above's share of the eye's height (30% as it comes), a satin as thick as it's set (1.6 mm as it comes), thickest a third of the way along and three tenths of that at its outer end, or a line sewn three times where it's set to Running or under 1 mm thick, in its own thread (the line's until another's chosen), sewn after the line round the eye, from 8 mm (left out and said under that). It follows the expression: up 15% of half the eye's height for Happy, its inner end up for Sad and down for Angry, raised and more arched for Surprised, lower and flatter for Sleepy, its outer end up for Curious. Since 0.4.0 (item 83) **the shadow under the upper lid** (Lid Shading), on as a person's eye comes: strokes straight down from the lid, 1.5 mm apart over the middle 72% of it, long and short by turns (the long ones 22% of the way across the opening, 3 mm at most, the short ones 55% of that), begun 1 mm under the lid's line, none within 0.6 mm of the iris's edge, sewn as one running line in the line's thread (or Shading Color) before the line round the eye, which covers it where it goes from one stroke to the next; with the outline on, from 8 mm, and where the lid has room for six strokes or more (left out and said otherwise). An eye of 0.3.16 is read with none. A sampler to sew (since 0.4.0, item 51 of its list), every style at 3.5, 6, 10, 14 and 18 mm the smaller way, every preset, a cartoon's iris in each pattern with its inner ring, the two new pupils each expression with an eyebrow, and a cartoon pair, happy, with eyebrows, natural fibres and an inner ring, in a hoop of 200 × 300 mm, is docs/samples/eye-sampler.svg, kept in step with the engine by its test. Copied and pasted, it's an eye still. |
  | Flower Generator (since 0.3.15) | Makes a flower, in the style or the preset its bar is set to (the user's specification, 2026-12-17, its Phase 1). **Drawn out** from the press to the release, its head is as large as the box drawn, as the eye's is (Shift keeps it as wide as high, Option, or Alt, draws it about the press), shown sewn while it's drawn. **A click** makes one at its usual size with its head's middle there: a Daisy or a Cherry Blossom 18 × 18 mm, a Wildflower 12, a Forget-me-not 10, a Sunflower 30, or the preset's own. Let go, it's a new group of the flower's parts, **each petal an object of its own** (the user's choice, 2026-12-17), each named in the app's language (Leaf 1, Leaf 2…, Stem, Petal 1, Petal 2…, Center, Border; a flower comes with no stem, its stem and leaves switched on in the Stitch panel), sewn in that order, the group named "Flower 1", "Flower 2" and so on, last in the order sewn; one change; all of it picked, and the tool stays in hand. **It's a smart object**, as an eye is: set otherwise in the Stitch panel, moved, turned or resized as a whole, it's made again there at its size; one of its parts changed by itself makes it an ordinary group; copied and pasted, it's a flower still. What's made at each size, as the specification has it: petals too many for the room round the head are fewer, a notch too small to show isn't cut, under 8 mm across a flower is made with the least detail (six petals at most, regular, a center with no border), a center under a millimetre isn't sewn and one under 1.5 mm is a dot (a star of stitches across it, twice round), a petal too narrow for satin is a running stitch out along it and back. What's under a part sewn over it 2.5 mm or more across is cut back to reach only the Overlap under it (each petal under the next, all of them under the center, the stem under the head); a petal is a satin from its root to its tip where it's up to 6 mm wide (a notched one, until 0.4.1, along the columns the engine finds in it, up to 3.5 mm; since 0.4.1 a fill where it's wide enough for one and else the satin from its root to its tip, over its notch: see the Stitch panel's Appearance), a fill where it's wider; each begins and ends at its root, so the thread runs on from petal to petal under the center with no cut, and from leaf to leaf along the stem, under it. Every style at 5, 8, 12, 18, 25 and 35 mm sews with nothing to tell of: `docs/samples/flower-sampler.svg`, a sheet of the thirty in the 160 × 260 hoop (17,961 stitches since 0.4.1, the Cherry Blossom of 8 mm sewn across its petals with 152 where it had 250, the Daisy and the Sunflower of 35 mm with 1,347 and 1,720 where they had 1,442 and 1,833, their satin petals beginning across the foot, 65 thread changes, each flower in its own threads), to sew on a machine. Every style and preset, sewn each of the five ways at 130 sizes from 3 to 150 mm, 12,350 flowers, is swept by `engine/tests/flower_sweep.rs`: the checks told of 605 of them before 0.4.1's three changes to how petals are sewn (the satin's foot, the pocket beside the center, the short outline: see the Stitch panel's Appearance and Optimization) and tell of 67 since, listed there with why each is left (`STILL_TOLD` and `TOLD_OF_A_SLIVER_FILLED_TWICE`). |
  | Repeat | Makes copies of what's picked (since 0.3.10), laid out as its bar has it: in a row, round a circle, round one as a kaleidoscope has them, or reflected. A press on an object that isn't picked picks it first, with all it's grouped with; a click on nothing lets go of what's picked. The pointer, with something picked, is the one that copies. **Line**: dragged, copies are drawn out the way of the drag, one for each step gone: a step is as far as what's picked reaches that way, and the gap its bar is set to; the first copy comes half a step out, so a short drag makes none. With Shift held the row keeps to the angles an eighth of a turn apart, as a line does. With the bar's Turn set, each copy is turned that much more than the one before it, about its own middle, the way a clock's hands go (at 90° the first lies on its side, the second is upside down, the fourth as what's picked is again; at 180° every other one is upside down); a step is then as far as the two copies reach toward each other, each taken as its box turned with it, and the gap, so one turned is no nearer the next than the gap. **Circle**: where it's dragged to is the circle's middle, and the copies go round it from what's picked, evenly: as many as go round with none over the next and the bar's gap between them (Automatic), so the ring closes back on the first, or as many as the bar's Count says, what's picked counted among them; each turned round the middle as it goes (Turn, on to begin with), or kept upright. **Kaleidoscope**: as Circle, its copies turned as they go, but every other one turned over, so each is the reflection of the one before it and of the one after, about the line from the middle that runs half way between the two; they go in pairs, so there's an even number of them with what's picked (a Count that's odd is one less), and Automatic fits as many pairs as go round. While it's dragged the copies show as their shapes, faint, in their own thread (filled at 35%, their lines at 80%), with what they're laid out by, 1 px in the accent at 60%: the row's line, or the circle with its middle a dot (6 across, accent); and the bar says how many they are and the stitches they add. Let go, they're made, one change: sewn right after what they're of, copy by copy; what was picked and its copies in one group, named as a new group is (copies of a group are in that group, and no new one is made), all picked. **Mirror** isn't dragged: its bar's buttons reflect what's picked there and then. Nothing dragged out, nothing changes; no more than 1000 copies at once (the engine's own most). **A copy follows what it's a copy of**: whenever that object is reshaped (its outline, its nodes, its words where it's lettering), sewn some other way (its stitch and all that's set of it, where it starts and ends) or in another thread, each of its copies is made of it again where the copy lies, turned or turned over as it is, in the same change, and as it's tried out while a slider is dragged. Where each one is is its own: a copy moved, turned or resized stays as it's put, and follows from there; the object moved, turned or resized by itself leaves its copies where they are; all of them moved together are each moved as far. So are its name, its group and layer, whether it's hidden or locked, and what the thread does on its way to the next. A copy that's changed by itself some other way (another thread, another stitch, a node moved, rubbed by the eraser) is its own from then on, as it is, and so are the copies of an object that's deleted; changed alike with their object, as what's picked together is, they're its copies still. A copy of a copy follows the first object; one made again beside itself (Duplicate, Paste where its object is pasted with it) is one more copy of it, and pasted without its object it's its own. It's kept in the design's file (the object's `copy_of`: the id it follows and what takes that object to it), so copies follow when the design is opened again. Nothing on the screen marks a copy. |
  | Rotate | Turns what's picked about a point of the cloth (since 0.3.14). With the tool in hand and something picked, the point shows as a small target: a ring 10 across with a cross through it reaching 3 past the ring each way, lines of 1.5 in the cloth's blue, on a white disc 13 across. It starts at the middle of what's picked (of the box round all of it, objects and pictures). **A click puts the point** where it's clicked, on what's picked or off it: nothing of the design changes, nothing else is picked and there's nothing to undo. **Pressed anywhere and dragged**, what's picked goes round the point as the pointer does, as far round as the pointer has gone since the press, either way and any number of times: a dashed line (1 wide, dashes of 6 with 4 between, the cloth's blue, nothing round it) goes from the middle of the target to the pointer, and what's picked is shown sewn as it turns, with its frame and its own line, as the frame's knob shows it; the Transform panel follows. Pressed on the point itself, where there's no telling which way, the turn is measured from where the pointer first goes. **How far it's turned is said beside the pointer** (since 0.3.16): in degrees to a tenth, from −180° to 180°, the way a clock's hands go and the other way with a minus, as the Transform panel says a turn ("55°", "-90°"), in white (12 medium) on a capsule of the cloth's blue, 16 wider and 6 taller than its words, its foot's left 14 right of the pointer and 10 over it, light and dark, as a corner's radius is said while its ball is dragged; nothing while the pointer is on the point. **Shift held** (since 0.3.16) keeps the turn to steps of 45° from where it began (as a line drawn with Shift is kept to eighths of a turn), the nearest to where the pointer is: pressed or let go while it's dragged, it takes effect at once, without the pointer moving, and what's said goes with it. Let go, it's one change to go back over. **Option (Alt) held as it's let go** (since 0.3.16) turns a copy: what was picked stays where it was, and a copy of it is turned that far about the point and is what's picked, one change to go back over. The copy is made as Duplicate makes one (in the menu over the cloth): each object its own copy over the one it's of, not grouped, a Repeat copy's copy still following what it's of, a picture copied too, and a locked object's copy free; it's named as Duplicate names it. While Option is held as it's dragged, a plus is beside the pointer on the white plate the shape tools' figure has (18 × 18, 10 right of the pointer and 10 under it), and what's picked is shown turning as without it; Option let go before the pointer is, the plus goes and it's what's picked that's turned. The point stays where it was, now the copy's, so another drag with Option turns a copy of the copy as far again. **The point is what's picked's own**: it stays where it was put (and where it was turned about, so it isn't taken to the new middle of what's been turned) while the same things are picked, through a change gone back over too, and it's the middle again of anything else picked (one point is kept, the last put). It isn't kept in the design's file. What's locked isn't turned, with the rest picked going round without it; with everything picked locked there's no point, and neither a click nor a drag does anything. **With nothing picked** there's no point: a press on an object picks it, with all it's grouped with, and does no more (the next click puts the point, the next drag turns it); a press on nothing does nothing. Escape lets go of what's picked, as with any tool. The pointer over the cloth is the crosshair with something picked and the arrow with nothing. **The tool's bar** (since 0.3.16; until then the tool had nothing to set and no bar) has an angle typed to turn by, which Enter turns what's picked by about the point, and Copy, which turns a copy by it (see The tool's bar). With another tool in hand the target isn't shown; the point is kept. |
  | Type | A click starts words there, typed in place: a box that's nothing but its edge (1 px, accent, no fill; 6 px of room at the sides and 3 over and under; at least three times as wide as it's tall, growing with the words) with the caret blinking in it (1.5 px, accent, half a second on and half off, steady while typing), and the words shown sewn as they're typed, in the thread chosen, set as the Lettering panel has the next words (their font, bold and italic, the height of their capitals, their tracking and leading, their arc, and the stitch they're sewn in). The click is where their line is lined up: its middle while they're centred, as they are to begin with, its start or its end otherwise. New words begin as the ones typed for the next in the panel, where some were (the caret after them), and with nothing picked, so the panel has the next words in hand while they're typed. The arrows, Home, End, the selecting and the clipboard keys work as in any field; what's chosen is washed in the accent at 25%. A click in the box puts the caret there, and two clicks in it choose all the words, so what's typed next is in their place (since 0.3.10; the click that began them isn't one of the two); what's chosen over several lines is washed line by line. Enter starts a new line under the one the caret is on, with Shift held too (since 0.4.1; until then Enter sewed the words and no key started a line, so words of several lines could only be typed in the Lettering panel: the user's finding of 2026-12-29): the box is a line taller, downward, its top where it was, and no wider for it (at least three times as wide as its first line is tall, since 0.4.1, where it was three times as wide as all its lines were tall), each line lined up with the others as the words are set to be; the up and down arrows take the caret to the line over it or under it, to the place nearest where it stood as the lines are seen (from the first line up, to the words' start; from the last down, to their end; with Shift held, choosing on the way), and Home and End go to the ends of the caret's line. Ctrl+Enter (⌘Enter on a Mac), or a click anywhere else, sews them; Escape gives them up. Sewn, they're without the spaces and the empty lines before the first of them and after the last. A click on lettering types its words again, in the same box, lying as the lettering lies (with Select, it's two clicks: see Select), and Enter gives them a line more the same way (not those on a path, which are one line: there Enter sews them, as with Type on a Path). An open line that was drawn (not a closed shape, which is Type on a Path's), pointed at within a click's reach, lights up as Type on a Path lights it, and a click there starts the words along it as that tool does. |
  | Type on a Path | Over something that was drawn (not lettering, nor a photo; sewn, and not locked), within a click's reach of its line, the line lights up: its outline, 1.5 px in the accent. The line is the edge of a shape, not what's inside it; of something with several lines, the one nearest; of two things as near, the one in front. A click there starts words along it, typed in place as Type's are and set as the Lettering panel has the next words, but lined up at their start, which is where the line was clicked: on along an open line (straight on past its end), round a closed one from there, the letters outside it whichever way it was drawn. While they're typed what was drawn isn't shown sewn, only its line lit, and the box is round the words as they are. Along a line the words are one line: Enter starts no other, as it does with Type since 0.4.1, and what's pasted of several lines is one, a space between. Enter, or a click anywhere else, sews them (Ctrl+Enter too, ⌘Enter on a Mac, the keys that sew words wherever they're typed, since 0.4.1), and they're in the design in the place of what was drawn, which is the path they're on from then on (as Put on a Path leaves it, in the Lettering panel: On a path, with Straighten, Start, End and Flip): one change, the words picked. Escape, or no words typed, leaves what was drawn as it was. A click on lettering types its words again, as with Type, its line lit while they're typed if it's on one; a click on nothing does nothing. |
  | Eyedropper | The pointer over the cloth is the eyedropper the brushes have with Alt held (Lucide `pipette`, 22 px, its tip where the pointer is). A click takes the thread in front there, of whatever object, locked too: what's picked is sewn in it (what's locked stays), as in a thread chosen from the threads, one change; and it's the thread of what's drawn from then on, the latest of the threads used lately. What's picked stays picked, the object clicked isn't picked, and the tool stays in hand, for another thread to be taken. With nothing picked it takes the thread for what's drawn, and nothing of the design is changed. On the cloth alone it takes nothing. It has no bar under the cloth. |
  | Measure | A drag draws a line from the press to the pointer and says how long it is beside it; the tool's bar reads its distance, angle, width and height. Its ends are taken to the points and lines near them; with Shift held it keeps to the angles, as a line does. Nothing is drawn, picked or changed (the tools' bar, above). |

  - While points are being placed (Satin Column, Pen, Curvature) a
    **Finish** capsule, solid accent, sits at the top middle of the work
    area. Enter, Escape, a double click, or taking another tool finish too.
    A closed line with room inside is sewn as a fill, an open one as a run.
    Saving the design (Save, Save as) and closing its tab finish too, and
    end words being typed as a click elsewhere does (as Enter did, until
    0.4.1 made it the key that starts a line of them): what was being placed or typed
    is in the design before it's saved, so it's in the file; and a tab
    closed with it asks whether to save, as for any other change, where
    it would have been closed with it gone.
    Delete, or Ctrl+Z, takes the last point back.
  - Ctrl+Z undoes and Ctrl+Shift+Z redoes (⌘ on the Mac), a whole stroke,
    move or cut at a time, fifty back. Delete or Backspace removes what's
    picked (what's locked stays), or, while its nodes show, the node
    picked (§ Nodes); Escape lets go of it.
  - **Undo with the button down** (since 0.4.1). Pressed while the
    pointer holds something with its button down, Ctrl+Z gives up what's
    held and nothing else: the design is as it was before the press,
    no change before it is gone back over, and what was gone back over
    can still be made again. The rest of the press does nothing, and
    it's pressed again to begin again. That's so for every tool's
    press on the cloth: a stroke or a line being drawn (Run, Line,
    Satin, Fill, Brush, Blob Brush) isn't added, nor a shape being
    pulled out (Rectangle, Ellipse, Polygon, Star, an eye, a flower),
    or a border, and no words are begun; the Eraser's stroke
    rubs nothing out and the Scissors' cuts nothing; Repeat's copies
    aren't made; what Rotate was turning is as it lay; nothing's
    measured; with the arrow, what was being moved, resized or turned
    by the frame is where it was and as it was, and a band picks
    nothing; a node, a handle or a stretch, a corner's
    ball, a satin's join, a bracket of lettering on its line, a start
    or an end point's mark (one being put isn't put), a handle of an
    eye or of a flower, a needle point or a band over needle points, a
    fill's angle line, a flow's guide being drawn or a point of one,
    all are back where they were before the press. A guide held out of
    a ruler, or one that's being moved, is given up as well: none is
    put, and one that was there stays where it was. And a row held in
    the Layers or the Sequence, or a color's bar in the Sequence, is
    let go where it was: nothing's sewn elsewhere, and no picture laid
    elsewhere. Until 0.4.1 the keys went back over the change before,
    or did nothing, and what was held went on and was put in the
    design when let go (but for what the arrow moved, resized or
    turned, which was let go); or, of what's shown in the design as it's
    dragged (a node, a bracket, a needle point), they kept the drag as
    far as it had gone, as a change of its own, and nothing could be
    made again. The bar's Undo, asked for while something's held (a
    lesson can), does the same. Ctrl+Shift+Z does nothing while
    something's held, as
    while points are placed: what was gone back over is made again
    once the button's let go, or after Ctrl+Z gave up what was held.
    Points being placed with the Pen, Curvature or the Satin Column
    are as before: Ctrl+Z takes the last one back, held or not.
    Escape with the button down is as it was: it lets go of what's
    picked, and takes what's measured off the cloth.
  - With the arrow in hand, or Nodes, the arrow keys move what's picked (objects,
    or pictures to draw over), as in a drawing program: a tenth of a
    millimetre at a press, a millimetre with Shift, and on while the key
    is held. A press, or a key held, is one change to go back over; what's
    locked stays. With nothing picked, another tool in hand, or a field
    typed in, they do nothing here.
  - **Lined up while it's moved or resized** (since 0.3.9). What's picked, dragged
    with the arrow or Nodes, is taken into line with the other objects
    it comes near, as in a drawing program: where its left, its middle or
    its right comes within 6 px on the screen of the left, the middle or
    the right of another object, it's moved that little more or less for
    the two to be in line, and the same down, by its top, its middle and
    its bottom; the nearest, each way, and both ways at once. What's
    measured is the box round the thread, as the frame is: of what's
    picked as one, and of each other object that shows (a locked one
    too; not a hidden one, nor a picture to draw over). While they're in
    line, a line says so: 1 px, red (#FF3B30, light and dark, apart from
    the accent of the frame it runs along), along the place they share,
    from the far side of the one to the far side of the other, or of all
    of those in line there; one for each place in line, so two objects
    the same height, level, have one along their tops, one through their
    middles and one along their bottoms. It goes with the pointer let
    go, or out of reach. With Command held (Ctrl) nothing is lined up:
    what's moved goes where it's carried.
    Resized by a handle of the frame (§8), the same of the side the
    handle takes with it: the middle of a side, that side, taken to the
    left, middle or right (or top, middle or bottom) of another object
    within the same 6 px, the side across staying; a corner, which
    resizes whole, whichever of its two sides is nearer one, the other
    following at its proportions, and the corner across staying. The
    line is along that side (and along the corner's other side, where
    that's in line too); what's picked has no line through its own
    middle then. Not where it's as small or as large as it gets; and the
    knob that turns lines nothing up. The line is where the frame is
    while it's held; what's sewn is worked out again at the new size
    once it's let go, and may end a little off it (a fill's rows go as
    far past its outline at any size: at twice the size, 0.1 to 0.2 mm).
    The arrow keys and the numbers typed in the selection's bar line
    nothing up.
  - **In line before a shape is drawn** (since 0.3.14). With Rectangle,
    Ellipse, Polygon or Star in hand and nothing pressed, the cloth
    says what the pointer is in line with, so a shape can be begun
    level or upright with something that's there: where the pointer
    comes within 6 px on the screen of being upright with a point of
    what's on the cloth, or level with one, a line goes from that
    point to the pointer, 1 px, in the red of the lines that say what's
    lined up (#FF3B30, light and dark), with a small cross at each end
    (8 px across, at 45°); one upright and one level at once, where
    it's both. Beside the pointer, up and to the right of it, a tag
    says so: "align" in white (11.5 medium) on a plate of the same red,
    corners of 5. The points are the ones the outlines of the objects
    that show go through (a rectangle's corners, the ends of a line,
    the nodes of a drawn shape) and the middle of each object; the
    nearest, each way, and of several as near, the one nearest the
    pointer. The lines and the tag end at the place the press would be
    taken to, which is exactly in line: a press there begins the shape
    from that place, not from where the pointer was, that little off.
    A level or upright guide within the same 6 px, nearer than any
    point, takes the press to itself and has no line (it's there to
    see). While the shape is drawn, the corner that's dragged (a
    polygon's or a star's corner at the pointer) is taken into line the
    same, with its lines, crosses and tag; not a square's or a
    circle's, whose corner isn't where the pointer is. With Command
    held (Ctrl) nothing is taken into line and nothing says so. No line
    while Space is held for the hand, nor off the cloth. (Of the
    other drawing tools the Pen has it, for each point it places, and
    since 0.3.16 Curvature and Satin Column, see Points; the rest have
    none: a running stitch or a satin drawn by hand begins where it's
    pressed.)
  - **The shape tool beside the pointer** (since 0.3.14). With one of
    the four in hand the pointer over the cloth is the crosshair, as
    the other drawing tools', with the tool's own figure beside it: a
    white plate 18 × 18 with corners of 4 and a hairline round it
    (black at 40 in 255), 10 to the right of the pointer and 10 under
    it, with the tool's icon in it, 13 across, nearly black (24 in
    255), light and dark. It goes with the pointer, while a shape is
    drawn too, and isn't there off the cloth nor while Space is held.
    (Curvature and Satin Column have a figure of their own by the
    Pen's pen since 0.3.16, drawn as the pen is, with no plate, and the
    three a mark there of what a press would do where it places no
    point: see Points.)
  - **Guides** (since 0.3.14): lines ruled straight across the cloth to
    put things by, as in a drawing program. They aren't sewn.
    - A press on the top ruler, dragged down onto the cloth, draws out
      a level one; on the left ruler, dragged across, an upright one;
      with any tool in hand but the Hand. It comes with the pointer (a
      line 1 px, #00A6D6, light and dark, across all the room the
      cloth has), with where it is said beside the ruler it's read on,
      in the design's unit, on the rulers' ground; let go over the
      cloth, it stays there, to a hundredth of a millimetre. Let go on
      a ruler, there's none. Nothing is drawn out of the corner where
      the rulers meet.
    - With the arrow in hand (Select or Nodes), a guide is taken where
      it lies on bare cloth, within 4 px, and dragged elsewhere: the
      pointer says which way it goes (up and down for a level one,
      across for an upright one). Where it lies over an object, a
      picture, or a handle, node, bracket or mark of what's picked,
      that's what the press takes. Dragged onto a ruler and let go,
      it's gone. What's picked stays picked.
    - **Turned.** Taken with Shift held, a guide isn't moved but turned
      about the place it was last let go (where the pointer had it: a
      guide drawn out, or moved, is let go at the place to turn it
      about), to go through where the pointer is: a whole number of
      degrees, and to the nearest of the angles 15° apart within 2° of
      one (so level, upright, 45° are easy to have). While it's turned
      the pointer is a cross, a dot (3 px, the guide's color) marks the
      place it turns about, and the angle is said beside it ("45°").
      One that's turned keeps the dot, is taken anywhere along itself
      (the pointer the one that moves) and goes elsewhere as it's
      turned, the place it's let go the one it turns about from then
      on; turned back to 0° it's level, or upright, again.
    - What's moved or resized is taken to a guide as it is into line
      with another object (*Lined up*, above): its left, middle or
      right to an upright one, its top, middle or bottom to a level
      one, within the same 6 px, the red line along the guide as far
      as what's moved goes; and not with Command held. Nothing else is
      taken to them: what's drawn, a node dragged, the arrow keys. And
      nothing's taken to a guide that's turned: it's to see.
    - They're how the design is shown: kept in its file, and not a
      change to go back over (going back over a move leaves them where
      they are). Not while the player sews. Each tab has its design's.
    - **Shown or hidden** by **View › Guides** (Ctrl+;, ⌘; on the Mac;
      §12), apart from the rulers (since 0.4.0, the user's item 74;
      until then they were there while the rulers were, and hidden
      with them). It's on to begin with, and the app remembers it as it
      does the rulers, whatever the design. Off, they aren't drawn,
      nothing's taken to them, the arrow doesn't take them (a press on
      one is the tool's, as on bare cloth) and none is drawn out of a
      ruler (a press there does nothing); but they're the design's as
      they were, kept in its file, and on again they're back where
      they were. With the rulers hidden (View, or the eye) and Guides
      on, they're shown and taken to as ever, and the arrow takes one
      and moves it; dragged off the work area and let go there (where
      a ruler would be, or further), it's gone, as one let go on a
      ruler is. With no ruler there, none is drawn out: a press at the
      cloth's edge is the tool's.
    - **Clear Guides**, in the View menu after what the eye turns on
      and off, takes them all off the cloth of the design that's
      showing; it waits where there's none (§12), and is to be chosen
      with Guides off as well, for those that are hidden.
  - What's being drawn, moved or typed is shown sewn as it will be.
- **The tool's bar**, floating over the foot of the work area, in the
  middle, 16 from its edge: how the tool in hand is set. Solid, with a line
  round it, corners of 22 and a bar's shadow; 16 inside its ends.
  - Each thing to set is its name (13, secondary), a slider, and what it's
    set to (13 medium), 20 from the next. Lengths are said in the unit
    chosen in the foot, and kept in millimetres.

    | Tool | What's set |
    |---|---|
    | Running stitch, Line | Stitch length, 1 to 5 mm by 0.5 (2.5 to start with) |
    | Polygon (since 0.3.14) | Sides, 3 to 20 by 1 (6) |
    | Star (since 0.3.14) | Points, 3 to 30 by 1 (5); Inner radius, how far in the corners between the points are, 10 to 90% of the way out to the points by 5 (50%) |
    | Satin stitch | Width, 1 to 8 mm by 0.5 (4); Spacing, 0.3 to 1 mm by 0.05 (0.4). Over them, in a row of its own, Pattern: a box (112 wide) that opens the Stitch panel's list of figures over the bar (None to begin with); with a figure, Size (1 to 40 mm by 0.1) and Margin (0.3 to 3 mm by 0.05), as suit a satin as wide as it's set till they're moved, as in the Stitch panel (their sliders 110 long), and a Flip chip, lit while it's on. Another figure picked is as long as suits it, again. A satin drawn has the figure, its Size, Margin and Flip; Open Zigzag has no Pattern row, and the row comes back with a satin. Over them all, satins ready to pick as capsules: Satin 2 mm, Satin 3 mm, Satin 5 mm, Open Zigzag; the one it's set as is solid accent. Each row is in the middle of the bar |
    | Fill stitch | Angle of its rows, −90° to 90° by 5 (0°); Spacing, 0.2 to 0.8 mm by 0.05 (0.25) |
    | Blob Brush | Size, 1 to 40 mm by 0.5 (4); Smoothness, 0 to 100% by 5 (40%): how much of the hand's tremor is taken out |
    | Brush | Size, 1 to 12 mm by 0.5 (4), its slider as long as the row over it. Over it, its styles: ten buttons (40 × 28, corners of 8, 4 apart), each a picture of the stroke the engine itself makes in that style of one wave of the pen, its name to hover for; the one it's set to is in the accent on the accent's wash with a line round it (1.5). In order: Round (to begin with), Tapered, Calligraphy, Feathered, Bristles, Scribble, Grass, Stars, Hearts, Leaves (what each sews, below) |
    | Eraser | Size, 1 to 40 mm by 0.5 (3); then a rule and two round buttons, Square eraser and Round eraser, the one it is solid accent on the accent's wash |
    | Eye Generator (since 0.3.15) | **Each eye is seen drawn before it's made** (the user, 2026-12-16: "do jeito que esta eu nao consigo ver o exemplo do olho antes de criar … nao sei que estilo e qual"): the eye itself, sewn by the engine as a click would make it and drawn as its thread on a piece of the cloth's color (rounded 6, a hairline round it), as large as fits; drawn off to the side once at the size it's shown, so the bar opens at once and the pictures come in (`desktop/src/smart_pictures.rs`). In a row of their own, the seven styles as tiles 68 × 62, 6 apart, each its eye drawn over its name (11.5 medium), the one it's set to on the accent's wash with the accent round it and its name in it: Cute (to begin with: round and dark with its light, a teddy bear's), Animal (an iris from lid to lid round a pupil, in a dark line, a dog's), Cartoon (tall, its white round a large iris), and since 0.3.16 Realistic (a person's, 28 × 14 mm: wide and low, its lids not alike and its inner corner lower, the upper lid's line heavier and thin to its ends, an iris the lids cut, brown shaded out to a darker rim with the line of its rim, one light), Anime (14 × 16: a tall oval iris in blue shaded to its rim, a tall pupil, two large lights, the upper lid heavy with a flick past its outer corner, a short line under it) and Cat (12 × 10: no white, an iris from lid to lid green shading to amber, a slit for a pupil, its corners raised, one light); then Sleeping (closed: its lid and lashes). (Seven don't fit beside the preset in one row: since 0.3.16 the styles are a row of their own over it, as the flower's are, and the bar stands higher on the cloth.) Under them Preset (13, secondary) and a button 210 × 34 with the eye it makes drawn in it, its name and a chevron (None's picture the style's eye as it comes); pressed, it opens over the bar the seventeen drawn, six to a row in tiles 104 × 100 (four to a row until 0.3.16, which seventeen made taller than a small window has room for over the bar), the name in two lines where it needs them, every picture as large: None, and the sixteen presets, each one's style and size its own: Tiny Teddy Bear (4 × 5 mm), Classic Teddy Bear (6 × 8), Cute Bunny (5 × 7), Baby Animal (7 × 9), Golden Retriever (12 × 9), Realistic Dog (18 × 13), Friendly Cartoon (15 × 20), Princess Eye (12 × 17), and since 0.3.16 Realistic Brown (30 × 14), Realistic Blue (40 × 19, with its iris's fibers and lashes over and under it), Magical Girl (15 × 18, violet, with lashes over and under it), Anime Hero (16 × 13, teal, its opening less round), Tabby Cat (13 × 11, green to gold) and Snake (16 × 10, gold to rust, a narrow slit, its opening the most pointed), then Sleeping Baby (16 × 6), Sleeping Bunny (8 × 3); one chosen puts it away, a preset chosen lights its style, and a style pressed is that style with no preset. (Until the user's word the styles were chips of their names and Preset a box of names.) An eye drawn shows its stitches as they are: a fill's last row, at its side, is a straight stitch, and a small one is sewn simpler, so the Tiny Teddy Bear and the Baby Animal look much the same. Under it all a line (12, secondary): "Drag out an eye, or click for one of 12 × 10 mm.", the size a click makes. |
    | Flower Generator (since 0.3.15) | As the Eye Generator's, **each flower seen drawn before it's made**, sewn by the engine as a click would make it, on the cloth's color. In a row of their own, the five styles as tiles 76 × 76, 6 apart, each its flower drawn over its name (two lines where it needs them): Daisy (to begin with: a dozen white petals round a yellow center), Wildflower (six pointed petals as lines, in lavender), Forget-me-not (five round blue petals, a yellow center), Cherry Blossom (five pink petals notched at their tips) and Sunflower (eighteen pointed yellow petals round a large brown center with its border). Under them Preset and a button with the flower it makes drawn in it, opening over the bar the eight drawn, four to a row: None, and the seven presets, each one's style, threads and size its own: Tiny Baby Flower (6 mm, a Forget-me-not in Soft Nursery's pinks), Classic Daisy (20, its petals in satin), Delicate Wildflower (12, five petals), Chamomile (15, a daisy's dozen petals narrower, in satin), Forget-me-not (10), Cherry Blossom (18) and Sunflower (35); one chosen puts it away and lights its style, and a style pressed is that style with no preset. Under it all a line: "Drag out a flower, or click for one of 18 × 18 mm.", the size a click makes. |
    | Repeat | Over what's set, in a row of its own, the four ways it lays copies out, as chips, the one it's set to solid accent: Line (to begin with), Circle, Kaleidoscope, Mirror. **Line**: Gap, 0 to 30 mm by 0.5 (2), the cloth left between one copy and the next; then a rule and Turn, −180° to 180° by 5 (0°, the copies all as what's picked is), how much more each copy is turned than the one before. **Circle**: Automatic, a chip, on to begin with: as many copies as go round, with Gap between them (as Line's); off, Count instead, 2 to 72 by 1 (8), how many there are round the circle with the one they're of; then a rule and Turn, a chip, on to begin with: each copy turned round the middle, as petals are, or all upright as the first. **Kaleidoscope**: Automatic, and Gap or Count, as Circle's and the same ones (a Count that's odd makes one less); no Turn, its copies being turned as they go. **Mirror**: three round buttons (30 across), Mirror horizontally, Mirror vertically and Mirror both ways (the two flips' icons and Broidy's own), each of which makes the reflection at once: beside what's picked to its right, under it, or all three (beside, under, and across the corner); then a rule and Distance, 0 to 60 mm by 0.5 (4), the cloth between what's picked and its reflection. While what's picked is objects with the reflections of them these buttons made (and nothing else: a click on one picks them all, being one group), Distance says how far apart they are and, set, moves the reflections there, the objects staying where they are: tried out as it's dragged, one change once it's let go; also later, when they're picked again, and after they've been moved together. It's read from the reflections themselves (each a copy that follows its object, turned over about a line beside it), so one that's been turned, moved off that line or changed by itself isn't one any more, and then Distance is for the next reflection, as it is with anything else picked or nothing. The buttons wait while nothing is picked. The reflections are grouped with what they're of and picked with it, one change, as the copies dragged out are. While copies are dragged out, in place of what's set: Copies and how many, then the stitches they add ("266 stitches"). With nothing picked, a line under it all (12, secondary): "Click what to repeat". |
    | Rotate (since 0.3.16) | Angle (13, secondary) and, 10 after it, a field 72 × 26 in the look of the Transform panel's (corners of 7, 12.5 medium, the accent round it while it's typed in): how far Enter turns what's picked about the tool's point, from −180° to 180°, the way a clock's hands go and the other way with a minus, 45° to begin with; hovered, it says so. Chosen, all of what's in it is selected, so what's typed takes its place: a number, with or without the degree sign; past a half turn it's the same turn the other way (270 is −90°). **Enter** turns what's picked that far about the point, one change, the point staying where it is and the angle kept, so Enter again turns it as far again; with nothing picked it's only the angle from then on. The keys going elsewhere keep what was typed without turning anything; **Escape** gives it up, and the cloth doesn't hear it (what's picked stays picked); what isn't an angle is nothing, and the field says the angle again. While what's picked is dragged round the field says how far it's turned as it goes (in steps of 45° with Shift), and once it's let go that's the angle. Then a rule and **Copy**, a capsule: a copy of what's picked, made as Duplicate makes one, turned by the angle about the point and picked, what was picked staying where it was; one change. The point stays, so Copy again turns a copy of the copy as far again, and copies go round the point as many times as it's pressed. Copy waits while nothing that can be turned is picked, and at 0°. Hovered, it says what it does. |
    | Measure | Nothing to set: once something's measured, what it reads, each its name (13, secondary) and, 8 after it, what it is (13 medium, in room of its own for the bar not to move as it's dragged out): Distance; Angle, in degrees to a tenth from level, the way a clock's hands go, −180° to 180° (as what's picked is turned, and a fill's rows: to the right is 0°, down the cloth 90°); Width and Height, how far apart the two places are across the cloth and up and down it. Lengths in the unit chosen in the foot. No bar until something's measured |

  - **The Brush's styles** are the families a painting program's
    brushes come in, each made of the stitches that look most like it
    (thread has no soft edge and no gray, and the pictures of such
    brushes aren't traced: the shapes are Broidy's own):

    | Style | From | Sewn as |
    |---|---|---|
    | Round | a hard round tip | a satin as wide as the brush all along |
    | Tapered | a pointed brush pressed and lifted | a satin that swells from a quarter of the brush's width at its start to all of it, over three times the brush's size (or half the stroke), and thins again to its end |
    | Calligraphy | a square or diamond tip: a flat nib | a satin as a nib held up to the right at 45° draws: as wide as the brush across the nib, a quarter of it along |
    | Feathered | a soft tip | a satin whose stitches end unevenly, each side by itself, as far in as half way to the middle |
    | Bristles | a dry brush, charcoal | lines of running stitch side by side, about 0.8 mm apart (2 to 10 of them), each straying a little and starting and stopping where it will, sewn there and back in turn as one line |
    | Scribble | spatter and speckle | a running stitch that goes from side to side of the stroke, as far each time as chance has it |
    | Grass | the grass tip | blades standing on the stroke, a stitch each, of uneven height and lean |
    | Stars, Hearts, Leaves | the tips that stamp a figure | the figure in running stitch, as large as the brush, one and a quarter times its size apart along the stroke, joined so the whole is one line: over each figure on the way out, under each on the way back. Every other leaf is turned off the stroke one way, and the rest the other |

    The same stroke drawn again is sewn the same: what looks like chance
    in a style is the same every time.
  - **A slider** is a rail 4 tall with a white knob 16 across, the rail in
    the accent as far as the knob. Pressed or dragged, it's set to where
    the pointer is; with the keys on it (Tab), the arrows step it.
    Since 0.4.1 a slider that comes set to something says where, here
    and in every panel, popover and window of the app:
    - **Its mark.** Where it comes set is a tick across the rail: 2 wide
      and 10 tall (3 over the rail and 3 under it), its ends rounded, in
      the secondary text's color (`text_secondary`), the same in the
      light look and the dark. It's drawn over the rail and under the
      knob, so a slider set where it comes shows its knob and nothing
      else, and one set otherwise shows how far it is from there.
      Nothing else of a slider is drawn otherwise than it was.
    - **Its catch.** Pressed or dragged to within 4 of the mark, either
      side, it's set to what it comes set to exactly, whatever its
      steps; dragged on past that it goes where the pointer is, as
      before. With Command held (Ctrl) it's caught nowhere, as nothing
      on the cloth is lined up with it held, so what's beside the mark
      can still be set by dragging. The arrows step it as they did,
      through the mark and past it, and a number typed in a field
      beside a slider (an eye's Look) is the number typed.
    - **Two clicks put it back.** Two clicks on it, on its rail or its
      knob, as near in time and place as a double-click's, set it to
      what it comes set to. The first of them has set it where it
      landed, as any click does: the two are one change all the same,
      which Undo takes back in one step to what it was before the
      first. On one that's where it comes set already they do nothing,
      and leave nothing to go back over. A third click is a click
      again, and two slow ones are two.
    - **What it comes set to** is what a new one of its kind has, taken
      from where that's said and not written again beside the slider.
      In the bar under the cloth, the tool as it's first taken up; a
      satin figure's Size and Margin, what suits the satin with neither
      said. In the Stitch panel, the kind as it first comes on this
      cloth (a fill's Spacing, Length and Pull comp. are the cloth's,
      a satin's Density too), and where a setting follows from
      another, the one for that case: a fill's Stagger for its spacing
      and length, an appliqué's Position for its cover, a sashiko's band
      for its size, a satin figure's Size for its column, a meander's
      and a flow's for their pattern, a pattern fill's Size and tiles as
      that pattern comes. An eye's and a flower's are those of a new one
      of its style (not of a preset, which an eye or a flower set
      otherwise is no longer); one petal's own are the flower's. The
      Photo window's are what it opened with for that picture.
      Lettering's are the next words' as they first are (8 mm, 0.4 mm,
      1.5 lines, an arc of 200 mm, no stretch, no room added to a
      pair). Thread's Thickness, a template's Margin, a picture's
      Opacity (50%), Narrow satin (1 mm), and the speed the player
      opens this design at, are theirs; Sides and Points come as the
      Polygon and Star tools do; what's picked comes turned 0°, with 0
      taken off its corners.
    - **One that comes set nowhere** has no mark, is caught nowhere and
      takes two clicks as two: a tartan's stripes, each as wide as its
      sett has it; where lettering begins and ends along its line; a
      pattern fill's Size and tiles where the figure is one drawn by
      hand. So does one whose place for it is off its rail (a value
      from a file past the slider's ends).
  - The ring round the pointer, and what's shown rubbed or painted, are as
    wide as the tool is set; a square eraser's are square.
  - The tools with nothing to set (Select, Hand, Border, Satin Column,
    Pen, Curvature, Scissors, Shapes, Type) have no bar; Select has the
    selection's, below, once something is picked. A pen's line is sewn
    with the stitch length set, and a satin column with the satin's
    spacing and look.
  - The settings are the app's, whichever tab is showing, and start as
    above each time it's opened.
- **The selection's bar**, in the tool's bar's place and its look, with
  Select in hand and something picked: what's done to it. Icon-only
  buttons, 30, each with its name to hover for; 10 inside its ends, 4 from
  one to the next, and a rule 22 tall between its groups. From the left:
  **Round Corners** and **Sides and Points**; a rule; **Copy**,
  **Center in hoop**, **Center
  horizontally in hoop**, **Center vertically in hoop**, **Group** and
  **Ungroup**; a rule; **Flip
  horizontal** and **Flip vertical**; a rule; **Turn left**, **Turn
  right** and the angle; a rule; **Delete**, in red. With another tool in
  hand, or nothing picked, there's no bar; and it gives way to the
  player's while the player is open.
  - What's picked may be a reference picture (§7's layers, §8), by
    itself or with objects: the bar does to it what it does to an
    object, and to them all together as one thing. A picture has no
    outline to reshape: with one picked, the Nodes tool shows no nodes,
    and has no bar.
  - Each is one change to go back over:
    - **Copy** makes another of each object picked, sewn right after the
      one it's of, 5 mm down and to the right, and the copies are what's
      picked. A copy is named as a new object of its stitch is (lettering,
      what it says), and is neither hidden nor locked nor in a group.
      A reference picture's copy is laid right over it, as far aside,
      from the same file and called the same.
    - **Center in hoop** puts what's picked, together as it is, in the
      middle of the hoop.
    - **Center horizontally in hoop** and **Center vertically in hoop**
      (since 0.3.10) put it in the hoop's middle one way alone: the
      first moves it left or right until it's halfway along the hoop,
      no further up or down than it was; the second moves it up or
      down until it's halfway down the hoop, no further along. One
      after the other does what Center in hoop does. Where it's there
      already that way, nothing changes and there's nothing to go back
      over. Their icons are Broidy's own (`center-across.svg`,
      `center-down.svg`): a box halfway along a line that runs down,
      and a box halfway down a line that runs across.
    - **Group** ("Group (Ctrl+G)" to hover for, ⌘G on the Mac) makes
      one group of what's picked, and **Ungroup** ("Ungroup
      (Ctrl+Shift+G)") lets what's picked out of its groups (§7, the
      layers). Group waits (35%) with fewer than two things picked (a
      group counts as one), Ungroup while none of them is in a group.
      The keys do the same, and so do Group and Ungroup in the Edit
      menu (§12).
    - **Flip horizontal** turns it over left to right and **Flip
      vertical** top to bottom, about the middle of the box round it all.
    - **Turn left** and **Turn right** turn it a quarter, about that
      middle.
    - **Delete** takes it out of the design, as the Delete key does.
  - **The angle** is how far what's picked has been turned since it was
    drawn, in whole degrees, the way a clock's hands go: −180° to 180°
    ("90°", 13 medium, in a quiet field 52 × 26 with corners of 8). Turned
    over, it's turned as far the other way. The first object picked that
    isn't locked speaks for them all; with no object picked, the first
    reference picture that isn't (how far it's been turned since it was
    laid).
    - Pressed, it opens a popover over it: the angle (17 semibold) over a
      slider 220 wide, from −180° to 180° by 1, with the two ends said
      beside it (11, secondary).
    - Dragged, what's picked turns with it, each time from what it was
      when the drag began, so nothing drifts; however far it went, it's
      one change. With the keys on it, the arrows turn it a degree.
    - Escape, or a click anywhere else, shuts it.
  - **Round Corners** (Lucide `square-round-corner`) takes the corners
    off the outlines of the objects picked: every corner of each, as
    the engine's `round_corners` does for an agent. It waits (35%)
    where nothing picked has a corner to take off: a line that's
    straight or smooth all the way, lettering, a photo, what's locked,
    a reference picture.
    - Pressed, it's on the accent's wash and opens a popover over it,
      as the angle's: how far back from each corner (17 semibold, in
      the unit sizes are shown in, "6.5 mm") over a slider 220 wide,
      from 0 to as far as any corner picked can go (half the shorter
      of the two lines it's between, where the next corner is taken
      off too, and no further than half the longer side of the box
      round its object), by a tenth of a millimetre, with the two ends
      said beside it (11, secondary); and under it a rail of three,
      as wide: **Round** (an arc that runs smoothly into the lines
      either side; to begin with), **Inverted** (an arc about the
      corner itself, a bite out of it) and **Chamfer** (a straight
      line across).
    - What's set is seen on the cloth as it's set, sewn: each time
      from the outlines as they were when the popover opened, so the
      radius is made smaller as freely as larger and the way changed.
      A corner whose lines are too short for the radius is taken off
      as far as they allow.
    - Escape, the button again, or a click anywhere else shuts it, and
      what was set is one change to go back over; with nothing set,
      there's none. Opened again, it starts from 0, the way last
      chosen: the corners already off are part of the outline now.
    - **Some corners alone** (since 0.3.16; item 25 of its list, the
      user, 2026-12-17: "coloque outro agente para fazer o 25."): the
      Nodes tool's bar has Round Corners too (below), which takes off
      the corners whose nodes are picked and no others, in the same
      popover. Two of them at the ends of one side share it half each,
      as all do; one beside a corner that isn't taken off has that side
      to its end, so one corner alone of a square goes as far as a
      quarter of a disc, and the slider as far as the longer side of
      the box round its object (half of it, all being taken off). The
      engine's `round_corners_at` (and `Path::cornered_at`), with no
      corner said, is every corner; agents have it as `round_corners`'
      `corners` (§ Agents).
  - **Sides and Points** (since 0.3.15; the user, 2026-12-16, of the
    list of what another program has: "Faca o item 1, 2 e 3."; Broidy's
    own icon, a five-sided polygon with a star in it,
    `sides-points.svg`), after Round Corners, sets how many sides a
    polygon picked has, and how many points a star and how far out its
    notches, after it's drawn. It waits (35%) where nothing picked is
    a regular polygon or a star.
    - Nothing is kept with the object to say what it was drawn as: it's
      known by its outline (the engine's `Path::regular`, in
      `geom/regular.rs`). One closed line of straight sides whose
      corners are all as far from their middle and as far round from
      one another is a polygon; one whose corners are by turns at two
      distances, six of them or more, is a star. Wherever it's been
      moved, turned, flipped or resized to as a whole, it's one still,
      with its corners rounded too (by the balls or Round Corners'
      Round), and so is one opened from a file, or a square. One with
      a point moved, stretched one way, with its corners bitten out or
      cut across, or made a satin column of two sides isn't, and is an
      outline and no more, as it is elsewhere ("editing individual
      points turns the shape into a regular path"). Nor is what has
      more than thirty sides: the gallery's circle is drawn in
      ninety-six straight pieces, and is a circle.
    - Pressed, it's on the accent's wash and opens a popover over it,
      as Round Corners': a row for each of what there is among what's
      picked, the name (13, secondary, the names in one column), a
      slider 180 wide and what it's set to (13 medium, at the right).
      **Sides**, 3 to 20, for the polygons; **Points**, 3 to 30, and
      **Inner radius**, 10% to 90% of the way out to the points by 5,
      for the stars: the rows, ranges and words of the Polygon and the
      Star tools' bars. With several picked, each row says the first's
      and sets them all; what isn't a polygon or a star among them
      stays as it is.
    - **Polygon | Star** (since 0.3.16; item 21 of its list, the user,
      2026-12-17: "Coloque outro agente para fazer o item 21."), a rail
      at the popover's head as wide as the rows under it, in the look
      of the app's other rails: what's picked, Polygon or Star, chosen
      (neither, with some of each picked). Star chosen makes each
      polygon picked a star of as many points as it had sides, its
      inner radius 50% (the Star tool's), and the rows are then a
      star's, Points and Inner radius; Polygon chosen makes each star a
      polygon of as many sides as it had points (20 at most, as the
      Sides row has them), its notches gone, and the row is Sides.
      Either way it's made again as the rows make it (the same middle,
      as large, a corner where its first point was, going round the
      same way, as round, its stitch its own still), and the rows then
      set what it's been made; what was set on the rows before is
      carried over (sides set become as many points, points as many
      sides). Chosen back, it's as it was. All of it is one change once
      the popover shuts, as the rows are. Agents have it too:
      `update_object` with `points` (or `inner`) on a polygon makes it
      a star, and with `sides` on a star a polygon.
    - What's set is seen on the cloth as it's set, sewn, each time
      from the outlines as they were when the popover opened: made
      again about the same middle, as large (its corners, a star's
      points, as far out), a corner where its first was and going
      round the same way, its corners as round as they were, its
      stitch, thread and settings its own still.
    - Escape, the button again, or a click anywhere else shuts it, and
      all that was set is one change to go back over; with nothing
      set, there's none. Opening it shuts Round Corners' and the
      angle's, and theirs shut it.
    - The Path panel has it too, as a row of its own, and agents have
      it (§ Agents: `sides`, `points` and `inner` to `update_object`),
      since 0.3.15, the user asking for both the same day.
  - What's locked stays as it is: with nothing picked but what's locked,
    everything but Copy is at 35%.
- **Nodes**, the tool under Select in the tools' bar (N), shows the
  points the outline of the one object picked goes through, in place of
  the frame (§8), to reshape it by, for as long as it's in hand. While
  they show, the bar under the cloth is the tool's own, in the
  selection's bar's place and its look: **Split**, and after it
  **Round Corners** (since 0.3.16). With nothing picked, or what's
  picked having no nodes to show, there's no bar.
  - **Round Corners** there is the selection's bar's (its icon, name and
    popover: the radius, its slider and Round | Inverted | Chamfer, seen
    on the cloth as it's set, one change once it shuts), but of the
    corners whose nodes are picked alone: as the popover opens, the
    picked nodes that are corners of the outline (square nodes where
    the outline turns) are what's taken off, and the other corners stay
    as they are. With no node picked, it's every corner, as the
    selection's bar has it. It waits (35%) where nodes are picked and
    none of them is a corner, or there's no corner to take off. Taken
    off, those corners are nodes no more (a round's two ends are), so
    none is picked after it. Taking the arrow in hand shuts it, as
    taking Nodes shuts the arrow's popovers. (Since 0.3.16, item 25 of
    its list, the user, 2026-12-17: "coloque outro agente para fazer o
    25."; the Nodes tool's bar, where a node's own buttons are, rather
    than the selection's, since with the arrow in hand no nodes are
    picked.)
  - A node dragged goes where it's taken, its handles with it. The node
    pressed is the one picked: it shows its two handles, a line either
    side of it with a ball at its end.
  - A handle dragged turns the outline through its node. Where the
    outline goes smoothly through the node (a ball), the other handle
    turns with it, as long as it was; at a corner (a square) each goes
    its own way. A side with no handle shows one to take hold of, a
    third of the way to the next node (no nearer than 3 mm, no further
    than 15). A handle let go of within 0.3 mm of its node is gone:
    straight in, that side.
  - A stretch between two nodes dragged bends, a straight one into a
    curve, its ends where they were.
  - A place on the outline clicked twice gets a node, picked, the
    outline as it was; a node clicked twice is taken away, down to two
    of a line and three of a shape.
  - **Delete** (or Backspace) takes away the node picked, as it's
    taken away clicked twice, down to as few; the object stays,
    picked, its nodes showing, with none of them picked. With no
    fewer to go down to, nothing is taken away, the object neither.
    With none of its nodes picked, it takes away the object, as it
    does with the arrow in hand and as the selection's Delete, in
    its bar, does; but just after a node went, the key pressed again or held
    takes nothing more, till the pointer's pressed. One change.
  - **Several nodes at once** (since 0.3.14). With Shift held, a node
    clicked is picked besides those that are, and one that's picked is
    let go: all of them are drawn as picked, and the one clicked last
    is the one whose handles show. A click without Shift picks that
    node alone. Delete (or Backspace) takes all of them away in one
    change, as many as leave the outline its two nodes, or its three;
    past that, the rest stay. (A node clicked with Shift twice over
    isn't the two clicks that take one away.)
    - A band drawn from bare cloth picks the nodes it goes round, of
      those that show, in place of those that were picked, or with
      Shift held besides them; the object stays the one picked. A band
      that goes round none of them does as it does with the arrow:
      what's picked is let go, and the objects it reaches are picked.
    - One of several picked, dragged, takes them all as far, their
      handles with them: one change. Clicked and not dragged, it's
      picked alone. One that isn't picked, dragged, moves alone and is
      the one picked. (Handles and stretches are one node's, as ever.)
  - **Split** makes the node picked a corner, its handles where they
    are: there to press while the outline goes smoothly through that
    node, at 35% otherwise. (It's said of the node while the object
    stays picked; what's kept of it is where its handles are taken.)
  - A press on the object's thread away from its outline moves it as
    ever, and on nothing lets go of it.
  - **One object, out of its group** (since 0.3.12). The nodes that
    show are one object's, so with Nodes in hand an object pressed on
    is picked alone, where the arrow picks it with all it's grouped
    with: a letter of lettering made shapes, a part of any group. And
    one of several picked (the whole group, picked with the arrow or
    just made), clicked without being moved, is the one picked from
    then on; dragged, they all move as ever. With Shift held it's as
    the arrow's.
  - A line drawn by hand shows as few nodes as go through it, without
    the hand's tremor, and is that line once one of them is moved.
  - **A satin column sewn between two sides** (what Split into Columns
    makes of a letter's part) shows the nodes of both sides, since
    0.3.12; until then it had none. One side is the one being
    reshaped: its nodes are as any outline's, and the one picked has
    its handles. The other side's show on its line as nodes none of
    which is picked; pressed on (a node of it, or the line between
    two), that side is the one reshaped from then on, and what was
    pressed is held as it is of any outline: a node
    dragged, a stretch bent, a place clicked twice given a node, a
    node clicked twice taken away. Where both sides are under the
    pointer, the one being reshaped has it. A rung drawn across the
    two has no nodes. The column is sewn between its sides as they
    are, so a side moved makes it wider or narrower there. (In the
    engine, `Object::node_lines` says how many of an object's lines
    have nodes, and `nodes_of` and `set_nodes_of` take which.)
  - **A satin's joins** (since 0.3.16; item 21 of its list, the user,
    2026-12-17: "Coloque outro agente para fazer o item 21."): where a
    shape's satin columns meet (§ Where a satin's columns meet) shows
    with its nodes, over the outline through them and under the nodes,
    and is dragged, clicked to be picked, put in, taken away (Delete on
    the join picked) and reset as with the arrow in hand. Where a
    join's end and a node are both under the pointer, the nearer is
    taken, the node where they're as near (within a point on the
    screen): an end on a node, as one found is where the columns meet
    at a corner of the outline, leaves the node to be dragged as ever,
    drawn over it; an end clear of the nodes is taken even with a node
    within reach. A handle of the node picked comes before either, and
    a join's line before the stretch of outline under it. A join
    pressed lets go of the nodes picked; Delete takes away the join
    picked, or with none picked the node picked as above.
  - Lettering, a photo, what's locked or hidden, and more than one
    object picked have no nodes to show: they keep the frame. (A
    shape sewn in satin, its columns found in it, has its outline's,
    since 0.3.12: a letter made a shape, say. Until then no satin but
    one along a line had.)
  - However far a node, a handle or a stretch is dragged, it's one
    change to go back over.
  - A change made to the design while the arrow holds something of it
    (an agent at work on the design) ends the drag there: a node, a
    handle, a stretch, a bracket of lettering on its line, the frame's
    handles, and what's being moved. What the agent made stays as the
    agent made it. It's pressed again to be dragged on. Undo with the
    button down goes back over no change: it gives up what's held,
    which is back where it was before the press (since 0.4.1, § the
    keys; until then Undo took back how far the node had gone, as a
    change of its own, with nothing left to make again).
- **The player's bar**, in the tool's bar's place and its look while the
  player is open on the design, whatever the tool: right across the work
  area, 16 from its sides as from its foot, so the timeline is as long as
  there's room for, with the buttons and the capsules in the middle under
  it. From the top:
  - **The timeline:** the design's threads side by side in a capsule 14
    tall, each as long as its stitches are many, with a thin line between
    one and the next; what isn't sewn yet is faint, and a dark mark 4 × 26
    stands where the needle has got to. Pressed or dragged, it goes
    there (and the sewing pauses); with the keys on it (Tab), the arrows
    go a stitch back and a stitch on, as they do with the keys on
    nothing (below). Over it, 14 tall, small pictures
    where things happen, of those turned on below: scissors where the
    thread is cut, a pause where the machine is stopped, a drop where
    another thread begins, each with its name to hover for. A cut is a
    cut and a stop a stop before another thread as before more of the
    same: there the drop stands beside what ended the thread before, the
    two 7 either side of the place.
  - **The buttons** (icon-only, 28): Back to start, Previous color,
    Previous stitch, Play or Pause, Next stitch, Next color; then how
    many stitches are sewn of how many ("243 / 2,440", 13 medium); a
    rule; a turtle, the speed's slider (110 wide) and a rabbit, with
    the speed after them ("163/s", secondary); a rule; Hide panels and
    Close player. A button with nowhere to go (back at the first
    stitch, on at the last) is at 35%.
    - Back to start (`rotate-ccw`) goes to the first stitch, and leaves
      the sewing as it was: sewing on from there, or waiting there.
    - Previous color goes back to where the thread being sewn began,
      and from there to where the one before did; Next color on to
      where the next begins, and from the last to the end. Either one,
      like a stitch back or on, pauses the sewing.
    - Play at the last stitch sews from the first again.
    - Hide panels (`scan`) is the bar's Clean view (above), from the
      player: pressed, the tools and the panels are out of the cloth's
      way, and the player's bar has the width they had; in the accent
      on the accent wash while the view is clean, however it came to
      be; pressed again, they're back. Where it was this button that
      turned the clean view on, it's off again once the player is
      closed (by Close player, by the bar's Player, or with its tab);
      one turned on at the bar, or turned off and on again there while
      the player is open, stays as the bar left it.
    - The speed is 5 to 2,000 stitches a second, each step along the
      slider as many times as fast as the last. It opens at the speed
      that sews the whole design in about a quarter of a minute, no
      slower than 20 a second.
  - **What else to see**, four capsules (26 tall, icon and name; solid
    accent when on, all off to begin with): Jump stitches (on the cloth,
    §8), and Trims, Stops and Color changes (over the timeline). They're
    the app's, whichever tab is showing.
  - **The keys**, while they're the cloth's (not a field's, nor a
    button's or a slider's the keys are on, nor an answer's): Space
    plays and pauses, as the button does; the arrow to the right goes a
    stitch on and the arrow to the left a stitch back, once for each
    time it's pressed, and the sewing waits there; the arrow up goes on
    to where the next thread begins and the arrow down back to where the
    one being sewn does (from there, to where the one before it does),
    as the two buttons either side of the count do, and the sewing
    waits there too; plus sews faster and minus slower, a step of the
    speed's slider for each time it's pressed (a quarter of a doubling,
    within what the slider goes to), sewing or waiting as it was. Plus
    is the key it's on, with Shift or without (`=`). With Ctrl held the
    two are the zoom's, as ever. (Space held doesn't drag the cloth
    while the player's open: the middle button and the Hand do.)

  Each tab has its own player: one left open on a design is there when
  its tab is come back to. Opened, it sews from the first stitch, with
  Select in hand; nothing is picked or drawn on the cloth until it's
  closed.
- **The foot**, 30 tall, solid, with a line over it:
  - left: zoom out, the zoom field, zoom in, fit the hoop, and the eye
    (the buttons icon-only, 24); and, 6 after the eye, **the size of
    the embroidery itself** ("48 × 70.1 mm", 12, secondary, in the unit
    chosen): the box round every needle point of what's sewn, which is
    what a machine goes by when it's sent the file, whatever the hoop
    the design was made for. Hovered, it says so. A design with nothing
    to sew has none;
  - middle: the design's name in semibold, the hoop's size with the unit
    box after it, and the stitch count with the time to sew after it in
    brackets, a tilde before it for its being an estimate ("1,128 stitches
    (~4 min)"), and nothing else: the threads aren't told there.
  - The time is the engine's estimate at 600 stitches a minute, allowing
    for each cut and each change of thread, said as "45 s", "12 min" or
    "1 h 05 min"; hovered, it says what it's reckoned at. A design with
    nothing to sew has none.
  - right, in the corner, 12 from the window's edge: the app's version,
    "v0.1.0" (11, secondary).
  - Before it, 8 from it, always, **Issues**: a button that's its icon
    alone (24), whether the panels are showing or put away. While
    something's likely to go wrong when the design is sewn (with a layer
    or with the whole design) it's the sign, `triangle-alert` in the
    color of the worst of them, with how many there are before it
    ("3", 11 semibold, in that color, 2 from the sign; it opens the
    list too, and is read as "3 issues found");
    with nothing found it's `check` in
    secondary, and no number. It opens the list, which says "No issues" where there
    are none.
  - It runs from the tools to the window's right edge: the panels stand
    on it.

  **The list of issues** is a dialog 420 wide: "Issues" (16 bold), then
  the issues, the most serious first, one of a kind for each layer
  however many places it's found in; more than 420 tall are scrolled.
  - Each has its sign (16; a note's is `info`), what it is (14
    semibold), whose it is (13 medium: "2 · Run 2" in the accent, or
    "The whole design" in secondary) and all there is to say of it (13,
    secondary, on as many lines as it takes: what was found, why it
    matters, what to do; "Found in 3 places; this is the worst." after
    it where it's found in more than one), with a line under it from 30
    in.
  - One about a layer has an arrow at its right and, clicked, picks
    that layer out with Select in hand, brings its row into sight in
    the panel and closes the list.
  - With an agent set up in the Agent panel (chosen, and its program
    on the computer; not while the AI features are off), each has a
    button at its right, before the arrow: `sparkles` in the accent
    (28 × 28), "Fix with Claude Code" by the agent's name. Pressed, it
    closes the list, picks the layer the issue is about with Select in
    hand, shows the Agent panel, and asks the agent to put that one
    issue right: the chat shows "Fix this issue: Thread too short to
    hold (2 · Run 2)" as the person's, and the agent is asked in full
    (what's wrong as the list says it, which object of which design,
    to change only what it takes and check again). While the agent is
    at work the buttons are faded and can't be pressed. With no agent
    set up there's no such button.
  - **Fix All** (since 0.3.16; the user's item 29 for it, "Issues: one
    button to fix them all with the agent."): with an agent set up, as
    above, and more than one issue told of, the foot has a quiet
    capsule before Done, 8 from it and level with it (28 tall, corners
    of 14): `sparkles` (14) in the accent 14 in from its left, then 6
    after it its words (13 semibold, the text's color), 14 more to its
    right. It's called by the agent's name, "Fix All with Claude Code",
    and says so where the foot has room for it beside Done and, with
    some ignored, Show Ignored at its left (measured as wide as the
    wider of Show Ignored and Hide Ignored, so the words don't change
    as it's pressed); where it hasn't (most languages but English, with
    some ignored), its words are fewer, "Fix All", and its name is
    there to hover for. With one issue told of there's no such
    capsule: that one's own button is beside it. Pressed, it closes the
    list, picks the layers the issues are about with Select in hand
    (each of them, in the order they're sewn; none for an issue of the
    whole design, and with every issue of the whole design what's
    picked stays as it was), shows the Agent panel, and asks the agent
    to put every issue told of right: the chat shows "Fix these 3
    issues" as the person's, in the app's language, and the agent is
    asked in full, in English, with each issue numbered as the list
    says it, of the object it's about (its id, its number in the sewing
    order and its name) or of the design as a whole, and told to put
    them right one by one, changing only what it takes; to say what
    it'd do and ask first wherever putting one right would change how
    the design looks; to check the design again (check_design) when
    it's been through them; and to say in a few lines what it changed
    for each, and why for any it couldn't put right. The ignored ones
    are left out, shown in the list or not. The list opens again with
    the ignored hidden, as after Done. While the agent is at work it's
    shown at 35% and can't be pressed, as each issue's button.
  - Under what's said of it, from 30 in, each has small capsules (22
    tall, 12 medium, 6 under the words), since 0.3.14:
    - **Ignore**: the issue isn't told of again. It goes out of the
      list, out of the count on the Issues button and off the layer's
      row, and the list stays open. It's kept with the design, in its
      file, as that kind of issue about that object (or about the whole
      design), so it stays ignored however the object is changed, and
      another kind of issue about the same object is told as ever. It's
      a change to go back over. An object gone takes what was ignored
      of it with it.
    - **Close Gap**, before Ignore, on a gap between two fills (the one
      about cloth showing in a sliver between them): the fill sewn
      after is grown into the sliver, as far as the other, and no
      further anywhere else; it stays the object it was, its thread,
      its stitch and its name. One change; the list stays open, and the
      issue is gone from it once the design's checked again. (It closes
      slivers under 1 mm between two fills, which is what the check
      finds; a hole inside one fill isn't its business.) A locked fill
      isn't grown.
  - With some ignored, the foot has **Show Ignored** at its left (a
    quiet capsule): pressed, the ignored ones are listed after the
    others, paler (their inks at 55%), each with **Restore** alone
    under it, which has it told of again; the capsule reads **Hide
    Ignored** then. The list opens with them hidden.
  - Agents checking the design are told of every issue, ignored or not.
  - Done (the solid accent capsule), Enter or Escape closes it. With
    none left to tell: "No issues".

  **The zoom field** is 64 × 22 on `field`, with a line round it and corners
  of 5: the percentage (11 medium, centred) to type over, and joined to its
  right, past a line, an arrow 18 wide.
  - Chosen, all of it is selected and its edge is the accent. Enter, or
    leaving it, zooms to what was typed (with or without the %, a comma or
    a point; past either end, as far as the zoom goes). Escape, or what
    isn't a number, leaves the zoom as it was.
  - The arrow opens the sizes over it, largest first: 800, 600, 400, 300,
    200, 150, 100, 50 and 25%, then a rule and Fit the hoop with its keys
    (Ctrl+0).

  **The eye** brings up, over itself, how the cloth is looked at: what
  the iPad's eye has in its bar, as a popover of rows (30 tall, 236 wide,
  corners of 14). While it's up the eye is in the accent on the accent
  wash, and called "Hide view options". Escape, or a press anywhere else,
  puts it away.
  - Six rows to turn on and off, each its icon and its name, in the
    accent with a check at its right while it's on:
    - **Grid**: the grid on the cloth, or off it and back as far apart as
      it was. It's the design's, kept in its file, and isn't a change to
      go back over.
    - **Rulers** (the desktop's alone): the rulers along the top and the
      left of the work area, shown to begin with; off, the table has
      their room. It's what Rulers in the View menu turns on and off
      (§12), and the app's to remember. The guides aren't hidden with
      them: View › Guides hides those (since 0.4.0).
    - **Needle points**: in the Thread view, a dot at each needle point
      as the Stitch Lines view has them (§8).
    - **Jump stitches**: the way the needle goes without sewing, from the
      last stitch of each piece of thread to the first of the next
      (over a cut, a change of thread or a carry), in every view.
    - **Realistic thread**: the Thread view's thread as yarn (§8).
    - **Sewing order** (the desktop's alone): each object's number in
      the order the design is sewn, the Sequence panel's numbers, on
      the cloth over the middle of what the object sews, in every
      view: white figures (11.5 bold) in a dark pill 20 tall with a
      white line of 1.5 round it, to be read on any thread and on the
      cloth alike. Numbers that would lie over one another (a shape
      inside another has the same middle) stand side by side, the one
      sewn earlier at the left. They follow the design as it's changed
      and put in another order, they aren't shown while the player is
      open, and they aren't sewn or exported. It's what Sewing Order
      in the View menu turns on and off (§12).
    - **Embroidery area** (the desktop's alone): a dashed line (1.5,
      dashes of 6 with 4 between, in a magenta of its own, `#D6249F`:
      not the accent, which what's picked has, nor the player's red)
      round all the design sews, in every view and in the player: the embroidery's own
      size, which the foot says after the eye and a machine goes by,
      whatever the hoop. On the line, over its top left corner and
      flush with its left side, a tag in the same magenta says that
      size in the unit in use ("40.4 × 39.8 mm": white, 11 medium, 6
      of room at its sides, its upper corners of 3); where there's no
      room over the line, it's inside the corner. It follows the design
      as it's changed, there's none with nothing sewn, and it isn't
      sewn or exported.
    - **Density heatmap** (the desktop's alone, `flame`): where the
      design is heavy with thread, shown over its stitches. The engine
      counts the thread in the square millimetre round every quarter
      of a millimetre of cloth (so the map is that fine, and still
      says thread to the square millimetre), and each of those squares
      has a color by how much that is, on one ramp that only gets
      darker: `#FEF0D9` with none, `#FDCC8A` at 5 mm of thread,
      `#FC8D59` at 10, `#E34A33` at 15 and `#B30000` from 20 on, which
      is where the Issues list finds stitching too dense (a layer of
      fill or satin is about 5). The squares are laid over the cloth as
      one picture, smoothed from one to the next, covering 94% of the
      thread under them; a square with less than 1.5 mm fades toward
      nothing. (A design too large for a picture of that many squares
      is mapped in whole millimetres.) Round the heaviest place, a
      ring: 16 across, a line of 1.5 in `#1E1E1E` over a white one two
      wider, to show on any of the ramp's colors and on the cloth. It's
      the place the Issues list means where it says stitching is too
      dense, found on the same map. One warm hue, lighter to darker, because it says how
      much, and so it isn't the accent's blue, the agent's violet or
      the embroidery area's magenta. In the upper right corner of the
      cloth's room, 12 in, its legend: a card on the popovers' ground
      with corners of 8 and a line round it, at least 208 wide and 78
      tall; "Density heatmap" (11.5 semibold) and, at its right, the
      thread under the pointer ("Here 6.2") or, with the pointer off
      the stitches, at the heaviest place, after its ring at 9 ("Most
      23.1"; 11 medium);
      the ramp as a bar 8 tall with its amounts under it (0, 5, 10, 15,
      "20+"; 10, secondary); and "mm of thread per mm² · too dense from
      20" (10, secondary). It follows the design as it's changed, isn't
      shown while the player sews, and is never sewn or exported.
    All of these but the grid are the app's, the same for every design,
    and remembered between runs.
  - A line, then **Thread** (since 0.4.0; 11 medium, secondary): how
    thread is drawn on the cloth, over two rows:
    - **Thickness**, with what it's at at its right (12, secondary, in
      the unit in use: "0.4 mm"), over a slider across the popover:
      from 0.2 to 0.8 mm in steps of 0.05, at 0.4 to begin with, the
      engine's width (§8). The cloth draws its thread as thick at once,
      as a line or as yarn.
    - **Light**, with where it's from under it (12, secondary), and at
      its right nine dots in three rows of three, 18 apart middle to
      middle: where the light on thread is from, Straight on in the
      middle, which is where it is to begin with and how thread was
      drawn before; the one it's from a dot of 5 in radius filled in the
      accent, each other a ring of 4. Each is a button, named for what
      it is ("Light: Top left"). From a side, a line's shine moves
      toward the light, and yarn is lightest off its middle toward it
      (§8), the more as the stitch runs across the light.
    Both are the app's, as the rows over them are, remembered between
    runs, and in Settings › Appearance too (§12); a lesson of Teaching
    Mode keeps the person's. Neither changes what's sewn, nor the
    design's pictures, which draw thread at the engine's width.
  - A line, then **Preview on** (11 medium, secondary) over two rows:
    - **Fabric color**, with a dab of the cloth's color at its right: it
      puts the popover away and asks for a color in the panel a color of
      one's own is asked for in (hue, strength, lightness or hex code),
      called "Fabric color", with OK. The design is previewed on the one
      chosen.
    - **Preview fabric**, with the weave's name and its tile at its
      right: it turns the popover to the weaves, four to a row under a
      back arrow and the title, each a tile 64 across (corners of 10) in
      the cloth's color with its name under it (10 medium). The first is
      No Fabric: the color, with a red line across it. The one the
      design is on has an accent ring of 2.5, and pressing another puts
      the design on it at once, the popover staying up.
    Both are the design's, kept in its file, and not changes to go back
    over. Neither changes what's sewn (but for thread blended with the
    cloth it lies on, which follows the cloth's color).

  **The unit box** is what follows the size's numbers ("100 × 100" and then
  the box, "mm"): 20 tall on `field`, with a line round it and corners of 5,
  the unit's symbol in 11 medium and an arrow after it.
  - It opens the units by name over it, the one in use marked: Millimeters
    (mm), Centimeters (cm), Inches (in), Points (pt, 72 to the inch) and
    Pixels (px, 96 to the inch). In Portuguese inches are "pol".
  - The unit chosen is the app's, not the design's: every tab's size and the
    gallery's are said in it, and it's remembered between runs. Nothing in
    a design's file changes with it.
  - A size is said to about a tenth of a millimetre whichever the unit (mm
    and pt to one place, cm and in to two, px whole), without the noughts
    it ends in.
  - The rulers count in it too, from the hoop's middle as before, a number
    wherever there's 48 pt of room for one. Centimetres have the
    millimetre's marks; an inch is halved and halved again down to its
    sixteenths, its numbers 0.5, 0.25 and 0.125 as the zoom grows; points
    and pixels go by 5, 10, 20, 50 and on. The grid on the cloth is the
    design's own and stays in millimetres.

**The gallery** takes the bar's, the tabs', the work area's and the foot's
place while it's open:

- **A bar of its own** across the top, 52 tall, solid, with a line under
  it, as the work area's is: **Back** (`chevron-left`, with its name under
  it), the way back to where the gallery was opened from, the start screen
  or the work area; an upright line 28 tall; up a folder (28, its icon
  alone), the folder's name (16 bold) and how many files it has that the
  app opens (12, secondary). At its right end, which kinds of file are
  shown here (12, secondary, cut short where there isn't room for it
  all): "Opens: SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE, ZHS · Pictures,
  as a photo or shapes: PNG, JPG, BMP, GIF", said from what the engine reads
  (ZHS since 0.3.16);
  then which of them to show, a rail of three, **Embroidery**,
  **Pictures**, **All**; and after it Update, once there's a newer version. With
  Embroidery or Pictures the files are that kind alone: the count is of
  them, the line before the rail says that kind's files alone ("Opens:
  SVG, DST, EXP, PES, PEC, JEF, VP3, PEN, CSE, ZHS" with Embroidery), and the
  one chosen stays chosen while it's among them. The gallery always
  opens at Embroidery; what's shown then is kept from folder to
  folder, until the gallery is left.
- **Down the left**, 236 wide (and resizable), solid: PLACES, then the
  person's own folders, what's plugged in, and the whole computer, each a
  row that opens to show the folders in it. The folder shown has the soft
  accent wash and its icon in the accent, and is open, for the folders in it
  to be gone on to.
- **The files** as tiles, 152 across and 18 apart: the stitches on the cloth
  (corner 14), the kind of file in a small badge in code type, and under it
  the name, the size and the stitch count. The one chosen has a 2-wide
  accent ring and its name in the accent. A file that can't be read says so
  on its tile. What's shown is what the app opens: machine files, SVGs
  (the designs Broidy saved, and drawings from other programs, Illustrator's
  or Inkscape's, shown with the embroidery and drawn as the stitches they
  open with, as a new design; one made with Ink/Stitch drawn as its
  settings say it's sewn, since 0.3.16), and pictures (PNG, JPEG, BMP, GIF). A
  picture's tile is the picture itself, all of it, a little in from the
  tile's edge; under its name, its pixels ("1200 × 800 px") and "Opens as
  photo or shapes".
- **At the bottom:** what's chosen, and **Open**, the one solid accent
  capsule. A double click, or Enter, opens too; the arrows pick; Escape
  leaves.
- **An empty folder** shows the capybara, faint, a little above the middle,
  over "No embroidery files or pictures here"; with one kind shown, "No
  embroidery files here" or "No pictures here", though the folder has the
  other kind.

**A picture opened** (from the gallery, from Open…, or the app started
with its file) is no design yet: what a file is decides what opening it
does, and a picture is set first, in the **Picture** window, to be sewn
as a photo or made shapes or lines to sew. It's a panel in the middle, over the
gallery, the start screen or the work area, whichever it was opened from:

- **Its head:** "Picture" (16 bold) and the file's name (12, secondary).
- **At the left, the picture**, 340 square with corners of 14: as it's
  sewn now, on the cloth it's set for (the natural one or, for a photo
  set so, a dark one), with 14 round it. Under it a rail, **Stitched |
  Original**, the second showing the picture itself; and under that
  "6,347 stitches · 60 × 80 mm" (13, secondary), with "· 3 colors" after
  it of shapes or "· 12 lines" of lines, or in red "There's nothing to
  sew of this photo as it's set." (of shapes or lines, "of this
  picture"). It's sewn again at each change,
  off to one side: the last one stands until the next is ready. While
  the file is read, "Reading the picture…" stands where the settings
  will.
- **The picture cropped on Original** (since 0.3.16; the user's item 2
  for 0.3.16): over the picture itself, a frame round the part that's
  kept, all of it to begin with, as what's picked on the cloth is
  framed: a 1-wide line in the cloth's blue (`ON_CLOTH`), white squares
  of 8 at its corners and white balls at its sides, each with a 1.5
  line of that blue; what's outside it is darkened (black at 140 of
  255). A corner or a side pressed within 9 of it moves that corner or
  side; a press inside moves all of it as it is, within the picture; a
  press outside it, or anywhere on the picture while all of it is kept,
  draws a new one out from there, whichever way it's dragged. A part is
  never less than 8 of the picture's pixels, or a fiftieth of it, either
  way. The pointer says what a press would hold: the corners' and sides'
  arrows, a hand inside (closed while it's held), a crosshair where a
  new one would be drawn. The part is what's sewn, as a photo, as
  shapes or as lines, and Width is the part's: as wide as it was, where that fits
  the hoop at the part's height, so a part half as tall is sewn half as
  tall, and the stitches' line under the picture says its size.
- **At the right, what there is to set**, 300 wide, as the Stitch panel's
  rows are. First **Sew as**, a rail of three, **Photo | Shapes |
  Lines** (Lines since 0.3.16), a photo to begin with; then **Crop**
  (since 0.3.16): how many of the file's
  pixels the part that's kept has, "1200 × 800 px" (12.5 medium), and
  at its right **Whole Picture**, a capsule that keeps all of the
  picture again, off while all of it is; then Width (from where its
  shorter side is 5 mm to where it fills the hoop one way; to begin
  with, as large as fits four fifths of the hoop both ways); then what
  there is to set of the one chosen, each keeping what was set of it
  while another is tried:
  - **As a photo:** Style and the rest as the Stitch panel has them for a
    photo (Flash or Reef and that style's rows, Contrast, Fabric, Remove
    background and, by its edge's color, its Tolerance; see Method
    below), and the style's note. Each style keeps what was set of it
    while the other is tried.
  - **As shapes** (the engine's `model::trace`): **Colors**, the most
    threads they're sewn in, from 2 to 16, 6 to begin with (the
    background left bare isn't one of them); **Smallest shape**, how
    far across the smallest that's kept is, from 0.5 to 5 mm, 1.4 to
    begin with (a speck smaller than that, a shape of its own, is taken
    into what's round it); **Smoothing** (since 0.3.16), how far across
    the grain smoothed out of the picture before its colors are found
    is, from None (to begin with) to 2 mm: a photograph's grain makes
    the edges of its colors ragged and leaves crumbs and pinholes along
    them that Smallest shape can't take, being parts of large shapes,
    each crumb a stray stitch; smoothed, each pixel takes the middle
    value of those round it and then the color most of them have, so
    the edges are clean and the crumbs gone, and what's thinner than the
    smoothing goes with them; **Thin parts as lines**, a switch that's
    on, with **Widest line** under it while it is, from 1 to 4 mm, 2 to
    begin with: what's no wider is a satin column, or a running stitch
    where it's under 0.8 mm, and with the switch off it's filled as the
    rest is; **Remove background**, a switch that's on: the color round
    the picture's edge is left as cloth; then the picture's colors
    adjusted before they're found (since 0.3.16), to tell apart colors
    that are near or bring together ones that aren't: **Hue**, turned
    from -180° to 180°, **Saturation** and **Brightness**, each from
    -100% to 100% (brighter goes toward white, darker toward black), all
    of them 0 to begin with; and a note of what's made of it. (A photo
    has its own Contrast, and none of these.)
  - **As lines** (since 0.3.16; the user's item 4 for 0.3.16; the
    engine's `model::line_trace`), a line drawing of the picture, all of
    it in one thread: **Source**, a rail of two, **Drawn lines |
    Edges**, drawn lines to begin with. Drawn lines are the picture's
    dark strokes, each a line down its middle: what's darker than
    **Threshold** (from 1% to 99% of white, 50% to begin with) is ink,
    thinned to a line a cell wide, its specks and pinholes cleaned away
    first. Edges are the borders between its colors (as the eye tells
    colors apart, and where it's see-through and where it isn't), each a
    line along it: **Detail**, in its place, from 0% to 100%, 50% to
    begin with, is how faint a border is still one and how little the
    picture's blurred first, so that with more of it fainter borders and
    finer turns are found, and with less, only the strong ones, its grain
    smoothed away. Then **Shortest line**, from 0.5 to 10 mm, 3 to begin
    with: a line, or lines that meet, shorter than that is left out, and
    so is a spur off a line reaching less than that past the stroke it
    grows from (one that's kept but too short to hold as a run of its
    own is sewn out and back from the line it grows from);
    **Smoothness**, from 0% (the pixels' steps alone) to 100% (wobbles
    of a millimetre and a half), 40% to begin with; **Stitch**, a rail of
    three, **Run | Bean | Satin**, Run to begin with, with **Stitch
    length** under Run and Bean, from 1 to 5 mm, 2.5 to begin with (a
    bean stitch sews each stitch three times), and under Satin **Widest
    satin** of drawn lines, a satin as wide as the stroke it's down the
    middle of, up to that, or **Satin width** of edges, a satin that
    wide along each border, from 1 to 6 mm, 3 to begin with; **Thread
    color**, a dab of the lines' one thread with its name (Black to
    begin with), which opens the threads to choose another from, as the
    tools' bar's thread does (its New color, its charts and all);
    **Remove background**, a switch that's off, with its Method under it
    while it's on (see below): by the edge's color, all that's that
    color is left as cloth, inside a ring drawn on it as outside it, so
    a drawing on paper darker than Threshold is its strokes alone; and
    the note of the source. Lines that touch are one where that saves a
    jump, sewn straight on through where they cross, and the lines are
    sewn the nearest next, each from its nearer end. Hue, Saturation,
    Brightness and Smoothing aren't rows of lines: Threshold is how dark
    a stroke is, and a border's found by all of a color, not by its
    lightness alone, so turning or paling the colors tells no strokes or
    borders apart that weren't; and a drawing's specks and pinholes are
    cleaned of themselves, a border's grain is blurred by Detail, and
    Shortest line takes the crumbs. (Without them, all of the window
    fits in one 760 high, Method's download and all.)
  - **Method**, since 0.3.16, under Remove background while it's on, for
    a photo, for shapes and for lines alike: a rail of two, **Edge color |
    Subject**. Edge color is the background as it was found before, the
    color round the picture's edge (a photo's with its Tolerance under
    it). Subject leaves all but the picture's subject as cloth, however
    many colors its ground is in: the subject (a person, a pet, a thing)
    is found once for the part of the picture that's kept, off to one
    side, while "Finding the subject…" stands under the rail, and again
    once another part is kept (when the frame's let go, not as it's
    dragged); whichever way the picture is then sewn, that part's cut
    out to it first, all else see-through, before it's made shapes or
    lines or sewn as a photo, and shapes' Hue, Saturation and Brightness are
    tried on the cut-out without finding it again; the subject's edge is evened
    out for sewing (a speck of it on its own dropped, a pinhole in it
    filled). On a Mac from macOS 14 on it's the Mac's own Vision that
    finds it, with nothing to download. Elsewhere (Windows, Linux, a Mac
    before 14) it's found by BiRefNet, a model its authors release under
    the MIT License, which isn't shipped with the app: chosen the first
    time, it's said what that takes, "Finding the subject takes
    BiRefNet, a model of 224 MB, downloaded once from
    github.com/ZhengPeng7/BiRefNet.", with **Download**, the accent
    capsule. Pressed, "Downloading: 12.4 of 224 MB" and a track filling
    in the accent, with **Cancel**, which stops it and takes away what
    came. It's downloaded from the authors' own release, that one file,
    into the app's own folder (a `models` folder beside its designs and
    extensions), and kept only where it's that file to the byte (its
    size and SHA-256 are pinned in the app); what isn't is said in red,
    "What was downloaded isn't the model it should be, so it wasn't
    kept.", with Download again, as is one that couldn't be downloaded
    ("The model couldn't be downloaded."). It's checked again each time
    before it's used, and one that has changed is taken away and asked
    for again. A subject that couldn't be found is said in red, with
    **Try again**. Place is off till the subject is found; a picture
    with no subject in it has nothing to sew, and says so.
- **Cancel** and **Place**, the accent capsule, at the bottom right.
  Escape, or a press outside, cancels; Enter places. Place is off while
  there's nothing to sew, and while a subject asked for is still to
  find. A photo placed with its background removed by its subject has
  the picture cut out to it as its picture (a PNG, all but the subject
  see-through), which isn't sewn.
- **Placed**, it's a design of its own, called as the file is, in a tab
  in the work area. A photo is in the middle of the hoop, picked, for
  the Stitch panel to set it otherwise; one set for dark fabric has its
  design on a dark cloth, where its light thread shows. A part of the
  picture cropped is placed as a picture of its own (a PNG of that part
  alone, in the design), the rest of the picture not kept (since
  0.3.16). Shapes are the
  ones that were shown, where the picture would lie in the middle of the
  hoop: what's filled first, the largest first, then the satin columns,
  then the running stitches, one object for each thread of each, all
  called as the file is, one group, picked; the picture itself isn't
  kept in the design. Lines (since 0.3.16) are the ones that were shown,
  where the picture would lie in the middle of the hoop: an object for
  each, a running stitch, a bean stitch or a satin down its middle, in
  their thread and in the order they're sewn, all called as the file
  is, one group (where there's more than one), picked, lines like any
  others to reshape and to sew another way; nor is the picture kept
  with them. Nothing of it is saved yet (a dot in its tab; on
  the start screen, "Not saved yet"), and Save as starts in the
  picture's folder.
- **A file that's called a picture and isn't one** closes the window and
  is told as any file that couldn't be opened: "Couldn't open “name”",
  with why.

What's told to the person and waits for an answer (a file that couldn't be
opened, what was left out of a drawing) is a small panel in the middle, with
OK as an accent capsule.

What's asked is the same panel: closing a tab whose changes aren't saved
asks "Save the changes to “Name”?", with "They'll be lost if you don't
save them." under it, and three capsules at the right: Don't save, Cancel,
and Save in the accent. Save writes the design to its file (asking where,
the first time) and closes the tab; if it isn't saved (no file given, or it
couldn't be written) the tab stays. Don't save closes it as it is. Cancel
leaves it open. Enter saves; Escape, or a press outside, cancels. While
something waits for an answer, the keys aren't the cloth's.

Tab puts the keys on a question's buttons in turn, the one that has them
ringed in the accent, and Enter then presses that button and does nothing
more: with the keys on Cancel it cancels, on Don't save it closes the tab
unsaved; only while no button has them is Enter the question's own answer
(since 0.4.0; before, Enter was taken for the question's own answer as
well, whichever button had the keys, so Enter on Cancel saved, replaced
the files or deleted the design). It's so in every question (Save the
changes, Replace the files, Delete the design, an update to install) and
in the windows with a button that goes ahead (Export and Export Sizes,
Print Worksheet and Print Template, Send to Machine, a picture's, a
pattern's and a new color's, an extension's, Issues, About and the
release notes). A slider or a field with the keys isn't a button: Enter
goes ahead from there as before.

Quitting the app asks the same, since 0.3.16 (asked by the user for that
version; until then, what wasn't saved was lost as the app closed). The
window's close button, the window closed by the system on Windows
and Linux, and on the Mac Quit Broidy (⌘Q) at the foot of the Broidy
menu each keep the app open while a design's changes aren't saved. (That
Quit is the app's own item, with the system's name and key: the
system's would end the app there and then. It asks the window to close,
as its close button does.) The designs are asked about one after
another, in the order of their tabs, each shown as it's asked about,
with the same question, words and capsules, not one question naming
them all: so a design with no file is asked where to save it while it's
the one showing. Save writes it to its file (asking where, the first
time) and goes on to the next; Don't save lets its changes go and goes
on; after the last, the app closes. Cancel keeps the app open with every
design as it was, the ones whose changes were let go too, their tabs
open; so does a design that isn't saved (no file given, or it couldn't
be written), as it keeps a tab. Asked again, it begins again from the
first. With nothing that isn't saved it closes at once, nothing asked;
what was changed and gone back over, or what's being placed or typed
and so is a change, are as they are for a tab. The question comes over
any window that's up (Export, Print Template, Settings, Browse Fonts,
the Extensions window…), which stays as it was under it: Enter, Escape
and a press outside are the question's, not the window's. A tab's own
question that's up as the app's quit goes on as the quitting's, its
design asked about first. The window down in the Dock or the taskbar is
brought back up for the question to be seen. A newer version being
started (Update) closes this one without asking: Update downloads
nothing while a design's changes aren't saved (since 0.4.0 only a
pattern's drawing's, or any where the settings are kept nowhere: the
others are kept, saved or not, for the newer version to open again;
"Versions and updates", below).

### Start screen (iPad)

- **One bar across the top**, a bar with corners (not a pill), full width.
  Left to right:
  - the mark and "Broidy" (opens About);
  - space;
  - AI Agents, MCP Server, Settings, Export, all icon-only;
  - **Open**, a capsule;
  - **+ New**, a solid accent capsule.
- **With no designs:** the zigzag line, "Draw your first embroidery", one
  line of help and a **New design** button, a little above the middle.
- **With designs:**
  - "Your designs", and under it "N designs · last edited …";
  - a grid of cards (2–4 across, 20 apart, at least 230 wide);
  - each card shows the stitches on the cloth's color, a hoop-size badge, the
    name and when it was changed;
  - the last opened has a 2-wide accent ring and a "Last opened" badge.

### Start screen (desktop)

What the app opens on, and what the bar's Designs arrow goes back to: the
iPad's start screen, in place of the bar, the tabs, the work area and the
foot, under the menu. The window's title is "Broidy" alone while it shows.

- **A bar of its own** across the top, 52 tall, solid, with a line under
  it, as the iPad's start screen has: at the left, 16 in, **New**, a solid
  accent capsule (a new design, in the work area), and 8 after it
  **Gallery**, a quiet capsule (the gallery, in this screen's place until
  it's left), and 8 after that **Get designs**, a quiet capsule: the
  window of the designs there are to download (below), over this screen.
  And 8 after it **Export**, another quiet capsule: the
  Export window (§12, Files) for the design that's picked, where the
  iPad asks "Export which design?". One that's a file and isn't open is
  read from its file for it, with no tab made of it, and one that can't
  be read is said to be so, as when it's opened; one that's open is
  written as it is in its tab. The capsule waits (35%) while there's no
  design. And 8 after it **Send**, a quiet capsule that waits as Export
  does: the Send to Machine window (§12, Sending to a machine) with the
  design that's picked in its list, as it is in its tab where it's open,
  and else read from its file with no tab made of it.
  And 8 after it **Delete**, a quiet capsule that waits as
  Export does: what the Delete key does to the design that's picked
  (below), asking first. At the right end, 16 in, the mark (30) and "Broidy" (16
  bold), and before them, once there's a newer version, Update. Before
  those, 6 apart, **Settings**, an icon button (30, Lucide `settings`):
  the Settings window (§12), over this screen. Before it, while there
  are designs to show, two icon buttons (30, 2 apart) say how they're
  shown: **Show as a grid** (Lucide
  `layout-grid`) and **Show as a list** (`list`), the one in use in the
  accent on the accent wash. Cards to begin with; the choice is
  remembered from one run to the next. Nothing of the work area's bar
  is in it.
- **A foot of its own** across the bottom while there are designs, 30
  tall, solid, with a line over it: a folder (14, secondary) and, after
  it, where the file of the design that's picked is kept, its whole path
  (12, secondary, cut short at its end where it doesn't fit); of a
  design with no file yet, "Not saved yet".

- **Get designs** is a window over the screen (860 × 640, or what the
  app's window has room for; a popover's frame, corners 14), the
  catalog of designs read as it's opened: the `designs` folder of the
  repository as it is on `main`, so a design added there is there to
  download with no new version of the app. Its head (56 tall, a line
  under it) has "Get designs" (16 semibold) and, at the right, **Done**;
  Escape and a press beside the window put it away too. Under it, the
  designs by their groups, each group under its title (15 semibold), 24
  from the edges: cards 16 apart, as many across as keep each no
  narrower than 170 (four in the window at its full width). A card
  (corners 18, the card's color, a faint edge) has, 10 in, the design's
  picture three by four (corners 12) as the start screen draws one, on
  its cloth; under it its name (13.5 semibold), the size of what it sews
  in the unit sizes are shown in, and its stitches and threads ("4,757
  stitches · 3 colors"; 11.5, secondary); and along its foot its button.
  **Download**, a solid accent capsule, keeps the design: its file is
  written among the app's own (the `designs` folder beside its
  settings), called by the design's title, and it's the latest of "Your
  designs" behind the window. A card of one that's kept has a
  "Downloaded" badge (accent, 11 semibold) at its picture's corner and
  **Open**, a quiet capsule, in place of Download: the window is put
  away and the design is in the work area. One whose file was deleted
  since is there to download again. A design's file is asked for the
  first time its card is seen: until it's come the picture has a
  spinner and Download waits (35%); one that didn't come says "Couldn't
  be read" and has **Try again**. A design that couldn't be written
  says "Couldn't download" (the error color) in place of what's said of
  it. While the catalog is on its way: a spinner over "Loading
  designs…"; where it couldn't be had: "Couldn't load the designs",
  "Check the connection and try again." and **Try again**; and of a
  catalog with nothing in it, "No designs yet". A card is read as one:
  its name, its size, its stitches and threads, and that it's
  downloaded.
- **With no designs:** the zigzag line in the accent (260 × 64, 2.5 thick),
  "Draw your first embroidery" (24 bold), one line of help (14, secondary,
  at most 420 wide, centred) and a **New design** capsule, a little above
  the middle.
- **With designs:**
  - "Your designs" (24 bold), and under it "N designs · last edited …" (13);
  - a grid of cards, 24 from the edges and 20 apart, as many across as keep
    each no wider than 300 and never fewer than two (four in a window 1280
    wide);
  - each card (corners 22, the card's color, a faint edge that darkens under
    the pointer) has, 12 in, a picture three by four with corners of 14: the
    design's stitches on its cloth's color, the hoop fitted to the picture
    (what's sewn, where that goes past the hoop), or the faint capybara
    where nothing's sewn or the picture is still to come; on the picture a
    hoop-size badge (black at 62%, white words, 11 semibold) in the unit
    sizes are shown in; under it the name (14 semibold) and when the file
    was last changed ("8 minutes ago", "yesterday"; 11.5, secondary), with
    the kind of file before it for a machine's file ("PES · 8 minutes ago");
  - the one that was in the work area last has a "Last opened" badge at
    the picture's other corner (under the hoop's, where they don't go
    side by side). As the app opens that's the file opened or saved
    latest;
  - a card is read as one: its name, its hoop, when it was changed, and
    that it was the last opened; and whether it's the one picked;
  - **as a list**, in place of the cards: a row each, 24 from the edges,
    68 tall and 8 apart (corners 16, the card's color and edge), with the
    picture small at its left (39 × 52, corners 8, the capybara 26
    across), then the name (14 semibold) over when it was changed (11.5,
    secondary), and at its right end, 16 in, the hoop (12, secondary)
    with the "Last opened" badge before it.
- **One design is picked**, and has a 2-wide accent ring in place of its
  edge: the one that was in the work area last, each time the designs
  are shown; the first there is, where that one's gone. While nothing
  else has the keys, the arrows pick another: in cards, the one beside
  (left, right) or the one over or under (up, down; down from over a
  shorter last row is its last card); in a list, the one over or under.
  One picked off the screen is scrolled to. **Enter** opens it, as a
  click does. **Delete** (or Backspace) asks whether to delete it, in a
  small window over the screen: "Delete “Rose”?" (14 semibold), under
  it "Its file will be moved to the Trash." ("the Recycle Bin", on
  Windows; of a design with no file yet, "It was never saved: it can't
  be brought back."), and **Delete** (solid accent; Enter) with
  **Cancel** before it (Escape, or a click outside). Answered yes, the
  file goes to the system's Trash, it's no longer among the files
  opened lately, and where it's open its tab is closed without asking;
  a design with no file yet goes with its tab. A file that couldn't be
  taken away stays, and that's said ("The file couldn't be deleted",
  and why).
- **Which designs:** the files opened or saved lately that are still there
  (the latest 60 are kept; Open Recent lists the first 10), the latest
  first; and before them each design that's open and has no file yet, which
  says "Not saved yet" under its name. A file's picture is drawn off to the
  side, and again once the file has changed.
- A card (or a row) clicked once opens its design in the work area, in a tab of its
  own; one that's open already is shown, not opened again. New is a new
  one in a tab of its own. The gallery opened from here is left back to
  here.

### Editor (iPad)

The cloth fills the window. Over it:

- **Top left:** a bar with Designs (back), Undo, Redo, Clear design, a line,
  then the design's name with its size and stitch count under it (which opens
  its details).
- **Top right:** a bar of buttons with their names under them: Layers,
  Sequence, Stitches, Design, Export. On the iPad, Finger comes first.
- **View bar:** Shapes, Thread, Stitch Lines, Player.
  - It sits at the top in the middle when there's room.
  - Otherwise it drops just under the other two.
- **Tools:** down the left edge, in the middle of it. In order:
  - Select;
  - Run (with Line and Border);
  - Satin (with Satin Column);
  - Fill (with Blob Brush);
  - Brush (on the desktop);
  - Pen (with Curvature);
  - Eraser (with Scissors);
  - Shapes;
  - Type;
  - a line, then Color, the thread's dot.

  The chosen tool is white on a solid accent square. A tool with others
  behind it shows the one used last and a small corner triangle.
- **Bottom left:** two round buttons. Each opens a bar to its right:
  - Look: grid, needle points, jump stitches, realistic thread, the fabric
    to preview on;
  - Zoom: in, the percentage, out, fit the hoop, fit between the panels,
    rulers.
- **Bottom middle:** a bar for what's in hand:
  - the selection's actions (Copy, Center, Flip, Turn, angle, Delete; on
    the iPad Nodes too, which on the desktop is a tool with a bar of
    its own, Split);
  - or the tool's settings (stitch length, satin presets, fill angle and
    spacing, eraser size and shape);
  - or the Pen's Finish;
  - or a one-line hint;
  - or the player.

  With the Select tool and nothing selected, there is no bar.
- **Right:** side panels, each with a bold title and a round grey close:
  Layers, Sequence, Stitch, Lettering. Several can be open at once, sharing
  the height. Lettering has the side to itself while the Type tool is in hand.
- **Sheets:** Export, Details, Issues, Photo, Sashiko, the shape gallery.
- **Popovers:** the thread chart, shapes, design settings, the angle, fonts.

**When the window is narrow,** the bars give way in the iPad's order: the
bottom bar moves aside, then the zoom bar rises over it, then the panels end
above it.

## 8. The canvas

- **Table and hoop:**
  - The hoop is a rounded rectangle (corner 6 mm, so it scales with zoom) in
    the cloth's color.
  - Its edge is `hoop-edge`, with the hoop shadow, on the `table`.
- **Grid:**
  - 1 px lines in the cloth's grid color, counted from the hoop's middle.
  - Every 10 mm by default; off, 1, 5, 10 or 25 mm, or eighths of an inch to
    inches.
  - Hidden when its lines would come closer than 6 apart.
- **Reference pictures** (the desktop's, added in the layers' panel,
  §7): each lies on the cloth where it was laid, over the cloth and its
  grid and under everything that's sewn, the first laid under the
  others, as strongly as its opacity has it (not at all at 0%, the
  picture as it is at 100%); one whose eye is off isn't drawn. They show
  in all three views and while the player sews. A picture is read once
  and kept as it's drawn, no more than 2,048 across.
  - With Select in hand a picture is picked as an object is: by a
    click on it where no object's thread is over it (or in the layers'
    panel), with the selection's frame round the box it lies in. It's
    moved by dragging it, resized by the frame's corners and turned by
    its knob, each one change to go back over, and shown where it's
    being taken until it's let go. The frame has no handles at its
    sides while a picture is among what's picked: a picture is resized
    whole, at its proportions, not stretched one way. One that's
    locked isn't picked on the cloth, and picked in the layers isn't
    moved; one that's hidden isn't picked there either, and has no
    frame.
- **Rulers:**
  - 22 wide, along the hoop's top and left, 3 outside it. On the desktop
    they're docked along the work area's top and left instead, and count
    from the hoop's middle in the unit chosen in the foot (§7); the left
    one's numbers read upward.
  - Numbers in 9 medium with figures of equal width.
  - The zero in the accent.
- **Selection:**
  - A frame 8 outside what's selected, dashed 6/4 in the accent at 1.5, with
    the accent at 6% inside.
  - **On the desktop the frame is a thin solid line** (1, since 0.3.14;
    the user, 2026-12-16, with the dashed own line inside a dashed
    frame before them and a picture of it elsewhere: "a linha de fora
    tem que ser lisa e a de dentro pontilhada"): what's dashed is the
    own line of each object picked, inside it (below).
  - **The cloth's blue** (since 0.3.14, asked in the same message: "um
    azul mais forte"): what's drawn over the cloth for what's picked
    and by the tools (the frame, its handles and knob, the own line,
    the nodes and their outline, the points being placed and the line
    to come of the Pen, Curvature and Satin Column, the band, lettering's brackets and satin path, a
    shape's own line, Set Order's numbers, the measure, the Rotate
    tool's target and its line to the pointer) is in one
    strong blue, #0F74FF (`theme::ON_CLOTH`), the same in light and
    dark, the cloth being as light in both; it was each look's accent,
    #2B6CC4 in the light and the pale #8FB4EE in the dark, which was
    weak on the cloth. The window's own parts keep the accent.
  - Square handles at the corners to resize, round ones at the sides to
    stretch (11, white with an accent edge of 2).
  - An accent knob above, on a stem, to turn it.
  - A locked object gets the frame without handles.
  - On the desktop the handles are 8 with an edge of 1.5, for a mouse, and
    the knob 24 above the frame. A side under 30 on the screen has no
    handle in its middle. A corner keeps the proportions (the longer side
    from 3 mm to 1 m); a side stretches the one way. The handles show with
    Select in hand; with another tool, what's picked has the frame alone.
  - **Lettering on a path**, the one thing picked with Select in hand
    (sewn, not locked, its nodes not showing), has the line it's along
    drawn (1, the accent at 60%) and on it **three brackets**, what
    the Lettering panel's Start, End and Flip set (§7): one at each
    end of the room the letters have on the line, a stem across the
    line (16 to the letters' side, 5 to the other) with a foot of 5 at
    each end turned into the room; and between them one that's the
    stem alone with a ball (7 across) at its head. In the accent at
    1.5 (2.5 while it's held) on an edge of the paper's color. Within
    7 of one, the pointer is an open hand, closed while it's dragged,
    and a press there takes the bracket before the frame's handles.
    - An end's bracket dragged goes along the line to where the
      pointer is nearest it: the room starts or ends there.
    - The middle one slides the room along the line as it is, round a
      closed line the shorter way; taken across the line, more than 6
      past it, it stands the letters on the line's other side (Flip),
      and back again. With Ctrl held (⌘ on a Mac) it only slides.
    - With no end set yet, the end's bracket is at the line's end, and
      the middle one moves the start alone.
    - The letters are shown as they'd be all the while; let go, it's
      one change, and the panel's Start, End and Flip say the same.
  - **The own line of what's picked** (since 0.3.14, asked by the
    user 2026-12-16 with a picture of it elsewhere: "falta a linha
    pontilhada"): with Select in hand, every object picked has its own
    line drawn over its thread, inside the frame: its path, as its
    nodes go along it and whatever is sewn of it (a line down the
    middle of a running stitch, the outline of a fill, the middle or
    the two sides of a satin), **dashed**, thin and delicate (1, the
    accent, 6/4), with a small solid **square** (5, the accent) at
    each point the path goes through, nothing round either. (It was
    1.5 with a light edge of 1 round dashes and squares for a few
    hours; the user, seeing it in the window beside the picture: "o
    traco ficou grosso demais".) So that so thin a line is told from
    the thread it lies on, it's in the cloth's blue (above) but over a
    thread that's about that blue itself, where it's in the pale one,
    #8FB4EE (`theme::over_thread`: nearer than 150 by the distance
    between two colors that leans on their red). Of points
    nearer than 7 on the screen, the first has the square; only
    what's in sight is drawn. Each object of several picked, and of a group, has its own.
    It's to look at: the points are taken hold of with Nodes, where
    the line is solid and the nodes larger. Moved, resized or turned,
    it goes along. Not there with another tool in hand, while the
    nodes show, while words are typed, nor for an object that's
    hidden; lettering in satin has its satin's path in its place
    (next). **None for the parts of a smart object picked whole**
    (since 0.3.16, item 47 of its list, the Eye Phase 2 offers): an eye
    or a flower picked all of it, by itself or with more, has its
    frame and its own handles on the cloth (an eye's sight where it
    looks, a flower's on its head, center and stem), and none of its
    parts' own lines, nor (below) a ball in their corners, which would
    set a part by itself and make it an ordinary group; anything picked
    with it keeps its own. A part picked by itself, as Nodes picks one,
    isn't picked whole. It's also in the place, with Select in hand, of the solid
    line a Pattern Fill's, a Flow Run's, an appliqué's and a feathered
    fill's shape shows while it's picked, which is that same line; with
    another tool in hand those four keep the solid one. The parts of a
    smart object picked whole don't have the solid line either, with
    any tool in hand (since 0.4.0: a flower's fibers are a flow of
    strokes, its petals sewn as a texture a pattern, and they're set as
    the flower).
  - **Balls in the corners** (since 0.3.14; the user, 2026-12-16, with
    a picture of it elsewhere: balls in an object's corners that
    round them when one's pressed and dragged): with Select in hand,
    what's picked has a **ball in each of its corners**, on the line
    between the corner's two sides, 13 in from it on the screen:
    white, 10 across, with a ring of 1.5 and a dot of 3 in the
    cloth's blue. Within 8 of one the pointer is an open hand, closed
    while it's held, and a press there takes the ball before it moves
    the object (the frame's handles before the ball).
    - **Dragged towards the middle, every corner rounds**, of every
      object picked that has balls, to the one radius: that which has
      the ball where the pointer is, as near as it's on its line. The
      stitches follow as it's dragged and the radius the corner has
      come to is said in a capsule up and right of the pointer, in
      the unit sizes are shown in ("4 mm"). Each corner goes as far as
      its sides have the length for, two at the ends of one side
      sharing it half each, as Round Corners does; all the way, a
      square is all but a disc. Let go, it's one change; clicked and
      not dragged, nothing's changed.
    - **With Option held, its corner alone** (Alt on Windows and
      Linux; since 0.3.16, item 25 of its list, the user, 2026-12-17:
      "coloque outro agente para fazer o 25."): that ball's corner
      rounds by itself, of its own object, and every other corner of
      what's picked stays as round as it was, so each corner has its
      own radius from then on. The capsule says so after the radius,
      "4 mm · One corner" (the word in each language, `one_corner`).
      Option is the key the app already gives to a second way of what
      a drag does (a shape drawn from its middle, a copy turned by the
      Rotate tool), as other drawing programs give it to a corner
      handle; Shift was taken by picking more, and Command by moving
      freely. It's heard as it's dragged, as the Rotate tool's copy is:
      let go of, every corner rounds to the one radius; pressed again,
      that corner alone; let go of the ball with it held, that corner
      alone is the one change. Such a corner goes as far as its sides
      let it: up to a sharp corner beside it all but a sliver (two
      thousandths of the side, for that one to be known still), up to
      where the round of one rounded beside it begins, all but a
      sliver of the line between (the engine's `Path::rounded_one` and
      `Design::round_one_by_hand`). Rounded so, it keeps its ball, as
      any rounded corner does, and is dragged alone again, with Option,
      or with all, without it: then every corner of what's picked
      rounds to the one radius, those rounded alone too, as before.
    - **Rounded corners keep their balls**, further in, at the middle
      of their round and 13 past it: dragged in for more, out for
      less, and back out past where a sharp corner's ball is, sharp
      again. Nothing is kept of it in the design's file: a rounded
      corner is known again by its shape, a curve between two
      straight lines that leaves the one and reaches the other along
      them (`Path::corners_at`), so it's known after the design's
      saved and opened, and what's moved, turned or resized keeps its
      balls; the corners of a shape stretched one way are round again
      when a ball is next dragged. A sliver of each side stays (two
      thousandths of it) however far a ball is dragged, for the corner
      to be known still. Corners between curves have balls and are
      rounded with the rest, but aren't known again afterwards: they
      go on rounded, with no ball. What was drawn round, an ellipse,
      has none; a curve drawn by hand between two straight lines has
      one, being such a corner.
    - Every corner of an open line too, but its two ends. None for
      lettering, a photo, what's hidden or locked, an outline of more
      than 64 points (a machine file's stitches, a tracing's edge),
      the parts of an eye or a flower picked whole (since 0.3.16, as
      their own lines, above),
      nor an object under 30 across on the screen; of two balls nearer
      than 10, the first shows. Not there with another tool in hand,
      while the nodes show or words are typed, nor while what's picked
      is moved or resized.
    - Round Corners in the selection's bar is as it was: it takes off
      the corners that are sharp, by a radius and in one of three
      ways, and doesn't open on the radius the round ones have.
      Rounded the Inverted or the Chamfer way, a corner isn't known
      again. One corner alone is rounded by its ball with Option held
      (above, since 0.3.16); without it, all are. Some corners alone
      are taken off the Inverted or the Chamfer way with Nodes (picked
      there, then its bar's Round Corners).
  - **Where an eye looks** (since 0.3.16, item 8 of its list, the
    Eye Generator's Phase 2): with Select in hand and an open eye made
    by the Eye Generator picked whole, and nothing else, a **handle
    where it looks from**, the middle of its iris (of its pupil, with
    no iris): a sight, a ring 14 across with a dot of 3 in it and four
    ticks of 4 out from it, its lines 1 wide with nothing round them,
    in the cloth's blue (the dark look's pale one over a thread near
    that blue: an anime eye's iris). Within 9 of it the pointer is an
    open hand, closed while it's held, and a press there takes the
    handle before it moves the eye (the frame's handles before it, and
    it before a corner's ball). **Dragged, the eye looks where the
    handle is** (where it was taken from it, so it doesn't jump),
    made again as it goes, its iris and pupil moving and nothing else
    of it, all of it picked still; past where it can go, it goes on
    that way as far as the opening lets it, and the line round where it
    can go shows while it's held, dashed (4 and 3) in the same blue.
    **Where it looks is said beside the pointer** as it's dragged
    (since 0.3.16; item 50 of the user's list for it, "The look's
    percentage shown beside the pointer while the pupil is dragged."):
    "Look across 25% · Look down -7%", the Stitch panel's names for its
    two fields with what each says, in whole percent with a minus to
    the left and up, as the fields write it, in the capsule a corner's
    radius and the Rotate tool's angle are said in (white, 12 medium, on
    the cloth's blue, its foot's left 14 right of the pointer and 10
    over it, light and dark), going with the pointer. It's of the eye
    as it's made on the cloth, so with the pointer moved the fields,
    drawn before the cloth, say the same a frame after (the frame the
    window asks for). Nothing's said with the pointer over the handle,
    pressed on it and not dragged, or once it's let go.
    Let go, however far it went, it's one change; clicked and not
    dragged, nothing's changed. Where it looks is kept with the eye
    (its Look across and Look down, the panel's fields and sliders
    going with the handle), so it's there still however the eye is
    moved, turned or resized. Not there for a closed eye, one under
    36 across the smaller way on the screen, with another tool in hand,
    while nodes show, words are typed or stitches are open to set by
    hand, nor while what's picked is moved or resized.
    **A pair of eyes** (since 0.4.0) picked whole has a sight on each
    eye, each as one eye's is; a press takes the nearer. Dragged, that
    eye looks where it's dragged and the other with it: the same way on
    the cloth where they share where they look, the mirror way where
    they don't (both in, or both out); set each by itself and not
    sharing it, the other stays as it was. The dashed line round where
    it can go is the held eye's, and the capsule says where it looks as
    the Stitch panel's fields would: linked, as the panel shows the pair
    (its right eye, which the left is the mirror of); set each by
    itself, the held eye's own. Let go, one change.
  - **A flower's handles** (since 0.3.16; item 10 of the user's list for
    it, "Flower: handles on the cloth.", from their specification of the
    Flower Generator: "Canvas handles may include head size, centre
    radius/position, stem endpoint, stem curve and petal length ... Do
    not expose every internal geometry point simultaneously."): with
    Select in hand and one flower picked whole, nothing else with it,
    its head at least 36 across the smaller way on the screen (as an
    eye must be for its own handle), it has **small handles on the
    cloth**, each setting one thing it's made as:
    - **Head size**, a square on the head's edge up and right of its
      middle (as the frame's corners resize): dragged out or in, the
      head is larger or smaller about its middle, as it's proportioned
      (the panel's Width and Height together, 3 to 150 mm);
    - **Petal length**, a diamond where the first petal (the top one)
      begins, going along it: in toward the middle, longer petals; out,
      shorter (Length, 20 to 100%). It's at the petal's root, not its
      tip: a flower's petals reach the head's edge, which Head size
      sets, and their Length is how far in from it they begin;
    - **Center size**, a diamond on the center's edge across its middle
      from the petal's, going along that line (Size, 5 to 80%), and
      **Center position**, in the center's middle, the sight an eye has
      where it looks (a ring 14 across, a dot and four ticks): it goes
      anywhere within half the head's half width and height of the
      head's middle (Offset X and Offset Y, −50 to 50%) — only with a
      center;
    - **Stem length**, a diamond at the stem's foot, going up and down
      the line under the head (Length, 2 to 100 mm), and **Stem curve**,
      a diamond half way down the stem, going across it (Curve, −100 to
      100%) — only with a stem. The stem's foot is near the middle of
      the frame's foot, whose handle is 8 under it: a press is taken by
      whichever of the two is nearer.
    Each is white, 9 across, edged in a line 1 wide in the cloth's blue
    (the pale one over a thread near it: the petals' for the head's and
    the petal's, the center's for its two, the stem's for its two) with
    a dot of 3 in it at the point it's at, as a ball in a corner is; the
    sight is its lines alone, as an eye's. Nothing round them. Of two
    nearer than 16 on the screen, the one further out shows (the head's,
    the stem's, the petal's, then the center's size and place), so the
    center's show as the flower's shown larger. Over one, within 8, the
    pointer says which way it goes (resizing along its line, level,
    upright or slanting; the center's place an open hand) and a capsule
    up and right of it what it sets ("Petal length"); a press takes it
    before the frame's handles where it's nearer, and before a ball in a
    corner. **Dragged**, the flower is made again as it goes, from the
    flower as it was pressed, as far as the handle's been taken along
    its line and held to what the Stitch panel sets it between; that
    handle alone shows, the line it goes along dashed (4 and 3; the
    center's place, the box it's held in), and the capsule says what
    it's set to ("Head size · 30 × 30 mm", "Center position · 10%,
    −7%"); the panel's rows follow it. Let go, it's one change; clicked
    and not dragged, nothing's changed. It's a flower still, all of it
    picked: it's set as the panel sets it, never part by part, so it's
    never made an ordinary group by a handle. A press anywhere else on
    it moves it as before, and the frame resizes and turns it. Not
    there with another tool in hand, while it's moved, resized or
    turned, while nodes show, words are typed or stitches are set by
    hand.
  - **Where a satin's columns meet** (since 0.3.15; the user,
    2026-12-16, of the list of what another program has: "Faca o item
    1, 2 e 3."). A shape sewn in satin columns found in it (a T, a
    letter made outlines) is sewn column by column, one ending where
    the next begins: the T's stem against its bar. Where that is, its
    **join**, shows on the cloth with the arrow in hand and that one
    object picked (lettering in satin too, since the user asked for
    its joins the same day; not what's hidden or locked; not one smaller on the screen than the
    corner balls ask, nor while its stitches are open), and with Nodes
    in hand too, its nodes showing or not (since 0.3.16, below):
    a thin violet line across it (`theme::JOIN`, #A15CFF, 1 wide, told
    from the cloth's blue of what's picked, the same in both looks)
    from a point of its outline to another, dashed (5 and 3) while
    they're where they're found, and a diamond 10 across at each end,
    white with a violet ring 1.5 wide.
    - An end dragged (pressed within 8 of it) goes along the outline,
      to the point of it nearest the pointer, a hole's too: the join
      turns. The join pressed anywhere else within 5 of it goes whole,
      each end along the outline as far as the pointer has gone. The
      pointer is a hand over them, and closed while one's held. The
      shape isn't moved and stays picked; the frame's handles come
      first where they're under the pointer, then the joins, then the
      corner balls.
    - Sewn so as it's dragged; however far, it's one change once it's
      let go, and from then on that join is set by hand: its line is
      solid. The others stay as they were: those set by hand where
      they were, and those found found again in the parts the shape is
      cut into at the joins set by hand, dashed still (the engine's
      `columns::joins_beside`; one found within a millimetre of one set
      by hand isn't shown twice). A click on one with no drag changes
      nothing.
    - Where they're found: from the triangles the columns are found by
      (the engine's `columns::joins`), where three strokes meet the
      side by which the one that butts against the other two comes in,
      from an outline point to another; where none goes straight
      through, the two straightest are taken to. Set by hand, they're
      kept with the satin (`joins` in its settings, `joins=` in the
      design's file, a line each, a setting agents have too) and go
      with the shape when it's moved, turned, flipped or resized. The
      shape is then cut at them and the columns of each part found as
      they're found in a shape, each part running on 0.3 mm over the
      joins it ends at (half what a stroke that butts against another
      runs on into it, from each side), so no cloth shows between
      them; a part that's a T of its own, the join moved down the
      stem, is found as a T. An end off the outline, the shape
      reshaped after, is taken to the nearest point of it.
    - **A join put in and taken away** (since 0.3.15; the user, the
      same day, of what was offered then: "tirar ou acrescentar uma
      junção"), at the mouse's right button over the shape while its
      joins show (the menu below): under the stitches, after a line,
      **Add Join** (a plus) and **Delete Join** (a minus).
      - **Add Join** puts one in across the shape where the menu was
        opened: the shortest line through that point from one side of
        the outline to the other, a hole's too (tried every degree
        round; the engine's `columns::across`). It's set by hand, as
        are those set by hand already; those found are found again
        between them. It waits where the point isn't in the shape.
      - **Delete Join** takes away the join set by hand under the
        pointer (its line or an end, as near as for a drag), the
        others staying as they are. One found can't be: it's where the
        shape's columns meet by themselves, and it waits over one, as
        where there's none.
      - Each is one change to go back over. **Reset Joins** (the
        Stitch panel) takes them all away at once.
    - **Lettering's joins** (since 0.3.15; the user, the same day:
      "junções nas letras") are shown, dragged, put in and taken away
      as a shape's are, each letter's in it. They're kept with their
      letter (in the lettering's settings, each end where it is in the
      letter's own box, the box's width one way and the letter's own
      ink the other, and what the letter says), so that typed again,
      its size, spacing, font or path changed, a letter that's still
      there has its joins with it, where they are in it; a letter
      that's gone takes its joins with it, as one now another letter
      in its place does (a link between letters is kept the same
      way). Reset Joins takes them all away.
    - **A join picked, and taken away by the Delete key** (since
      0.3.16; item 21 of its list, the user, 2026-12-17: "Coloque outro
      agente para fazer o item 21."). A click on a join, its line or a
      diamond (as near as for a drag), picks it, and so does a drag of
      it: its diamonds are then solid violet, 12 across, edged in white
      1.5 wide, as the node picked is solid. The object stays picked.
      Delete (or Backspace) then takes the join away where it's set by
      hand, exactly as Delete Join over it does, one change to go back
      over, and the object stays; over one found, it does nothing, as
      Delete Join waits over one (it's where the columns meet by
      themselves), and the object stays too. Just after a join went,
      the key pressed again or held takes nothing more until the
      pointer's pressed. Escape lets go of the join picked before it
      lets go of what's picked; a press anywhere else lets go of it
      too, and so does another object picked. With no join picked,
      Delete takes away what's picked as it did.
    - **The joins with Nodes in hand** (since 0.3.16, the same item).
      With Nodes in hand and a satin (or lettering in satin) picked,
      its joins show as with the arrow, over the outline through its
      nodes and under the nodes themselves, and are dragged, picked,
      put in and taken away as with the arrow. A press takes, in
      order: a handle of the node picked; then a join's end, where it's
      nearer the pointer than the nearest node by more than a point on
      the screen; then a node; then a join's line; then a stretch of
      the outline. So a join's end that lies on a node (as one found
      does, where the columns meet at a corner of the outline) leaves
      the node to be dragged as before, the node being drawn over it,
      and a join's end that's clear of the nodes is taken, even where a
      node is within reach; a join's line between two nodes is taken
      before the stretch of outline under it, which is pressed away
      from the join. A join pressed lets go of the node picked. The
      pointer is a hand over a join, closed while one's held.
    - **Split into Columns cuts at the joins set by hand** (since
      0.3.16, the same item; before, it cut where the columns are
      found, whatever the joins). Each column between two joins, as
      the satin is sewn with them moved, put in or taken away, is an
      object; lettering the same, with its letters' joins. The columns
      are each sewn between their two sides, with no joins of their
      own.
    - **Rubbed into pieces by the Eraser, the joins go with them**
      (since 0.3.16; item 44 of its list, the user, 2026-12-18:
      "coloque outro agente para fazer o 44"; until then each piece
      kept every join the shape had, wherever it was). A join set by
      hand is kept by the piece its middle is in, an end the eraser bit
      off taken in to where the piece's edge crosses it; one whose
      middle is rubbed out goes, and so does one left shorter than
      0.1 mm. Those found are found again in each piece. A column
      between two sides cut by the Scissors or rubbed across (§ the
      tools' table) has no joins: its rungs go with the piece they
      cross, and one at the cut goes.
    - Offered, not built: the way the stitches go in each part drawn
      across it.
  - **The menu over the cloth** (since 0.3.15; the user, 2026-12-16:
    a menu at the mouse's right button over an object, to choose the
    stitch and to cut, copy and paste): a click of the secondary
    button on the cloth brings up a menu where the pointer is, in the
    look of the app's other menus (rows 26 high, a row's keys at its
    right in the secondary ink), 200 wide; over an object 230, as over
    a needle point, for its threads (since 0.3.16).
    - **Over an object it's that object's.** One that isn't picked is
      picked first, with all it's grouped with, as a click with Select
      picks it (alone, with Nodes in hand); over one of several picked
      they all stay picked. The menu acts on what's picked: the
      stitches, and under a line **Cut**, **Copy** and **Paste**. Since
      0.3.16 (item 18 of its list, the user, 2026-12-17: "Coloque outro
      agente para fazer 18.") there's more under them, one level still
      with lines between, each row the app's own command and one change
      to go back over: **Duplicate** and **Delete**; under a line
      **Group** (**Ungroup** in its place where what's picked is a
      group), **Lock** and **Hide**; under a line the order, a row of
      four buttons; and under a line the design's threads. It's
      taller than the room under the pointer now and then, and is
      moved up as far as it takes to be all in the window, as the
      app's menus are.
    - **The stitches are in the menu itself**, a row each, the Stitch
      panel's thirteen in the order of its tiles: Fill, Satin, Run,
      Contour, Blanket, Appliqué, Meander, Cross-stitch, Tartan,
      Pattern Fill, Couching (since 0.4.1), Manual, Flow Run. Each has
      its tile's picture
      before its name (20 × 15, lines 1.2), and the names of Cut, Copy
      and Paste are in line with theirs. The kind of all that's picked
      is in the accent, picture and name, with a check at the row's
      right end (none, where what's picked is of several). One chosen
      sews what's picked as it, exactly as its tile pressed does: one
      change to go back over. They wait where the tiles do: with all
      that's picked locked, or a photo. (They were first in a menu of
      their own that a Stitch row brought out, with no pictures; the
      user, the same day: the pictures were missing and the second
      level wasn't good, a line to part them instead. Fifteen rows.)
    - Over a shape whose joins show (above, "Where a satin's columns
      meet"), **Add Join** and **Delete Join** come after the
      stitches, a line before and after them (since 0.3.15).
    - **Cut, Copy and Paste are the Edit menu's**, the same commands,
      with the same keys shown at their right as that menu shows them.
      Paste doesn't wait for something on the clipboard, as the Edit
      menu's doesn't: with nothing to paste it says so.
    - **Duplicate and Delete** (since 0.3.16), under Paste:
      Duplicate is the copy the bar under the cloth makes, another of
      each object picked, sewn right after the one it's of, a little
      down and to the right, and the copies picked; Delete takes
      what's picked out, as the Delete key and that bar's bin do, what's
      locked staying, and waits, grey, where all that's picked is
      locked. Delete shows Backspace at its right, as a needle point's
      Delete Point does (the Edit menu has no Delete).
    - **Group, Lock and Hide** (since 0.3.16): Group is the Edit
      menu's, with its key, and waits where there's nothing to group;
      where what's picked is in a group and there's nothing to group,
      Ungroup is in its place, with its key. Lock and Hide do to every
      object picked what a layer's lock and eye do in the Layers panel:
      one change. There's no Unlock or Show: a click on the cloth never
      picks what's locked, and what's hidden isn't on the cloth to be
      clicked, so the menu is never over either; they're unlocked and
      shown in the Layers panel.
    - **The order** (since 0.3.16): a row of four buttons, as the
      bars' are (28, an icon each of Broidy's own, a bar and an arrow:
      to the top, up, down, to the bottom, its name when the pointer
      is over it), Bring to Front, Bring Forward, Send Backward, Send
      to Back, and not four rows, for all the menu to fit in a window
      760 high. In front is sewn last, as the Layers panel
      lists it at the top: to the front, sewn after all the rest; a
      step forward, after the next that isn't picked (with the rest of
      its group, where that's a group); and back the same way. Each
      object stays among its folder's, and what's picked keeps its own
      order. A button waits, grey, where what's picked is already
      there, or where the order isn't the person's to change (sewn as
      a cap is).
    - **The threads** (since 0.3.16), at the foot: the design's own
      threads, in the order they're first sewn, a dab each as in the
      threads' popover (18 across, a place 26 wide), two rows of them
      at most, keeping the one in use; the one of what's picked is
      ringed. One clicked sews what's picked in it, exactly as a thread
      chosen from the tools' bar does: one change, and the thread in
      hand from then on, the latest of the threads used lately. At the
      row's right **Thread color** (the palette's icon) opens that same
      popover, from the tools' bar's thread, for any thread. They wait
      where all that's picked is locked.
    - **Over the cloth where nothing is, it's Paste alone**, and
      what's picked stays as it is.
    - **Paste from this menu puts what's pasted where the menu was
      opened** (since 0.3.16), over an object and over the cloth alone:
      its middle (of the box round all of it) at the point that was
      right-clicked, in the same one change. The Edit menu's Paste and
      the keys put it where they did.
    - It comes up whatever tool is in hand, but not while the tool is
      in the middle of something: a line being placed, words being
      typed, a path waited for by lettering, a point of the object
      picked waited for, a fill's rows or a flow's guides being set,
      Set Order; nor while the player sews, nor over the rulers.
      There a click of the secondary button does nothing, as before.
    - **On a Mac a click with Control held** is the secondary
      button's, as it is there everywhere: it opens the menu and
      doesn't press with the tool in hand (the toolkit gives no such
      click of its own; Control with a click did nothing on the cloth
      before).
    - While it's open the cloth's keys aren't heard (Delete, the
      arrows that move what's picked, Escape letting go of it): Escape
      closes the menu. A press on the cloth
      outside it, of either button, closes it and does no more, as a
      system's menu is dismissed: it neither picks nor draws.
    - Not there, and offered: a menu over a picture laid on the cloth
      (over one there's Paste alone, a picture not being an object).
  - **Stitches set by hand** (since 0.3.15; the user, 2026-12-16, with
    a picture of it elsewhere: two clicks on an object, the cloth a
    little dark, the object standing out, Nodes lit in the tools' bar,
    and its points to change): an object **clicked twice with Select
    in hand**, one that isn't lettering (whose words are typed again),
    has its **stitches opened to be set by hand**, a needle point at a
    time or, since 0.3.16, several together (`desktop/src/by_hand.rs`).
    - **What shows.** All else goes a little dark: a veil of black
      (80 of 255) over the cloth, the table and every other object,
      and the object drawn again over it as the design's shown, flat,
      in thread or as yarn. **Nodes is taken in hand**, so it's the
      one lit in the tools' bar, with none of the outline's nodes
      showing, and the object alone is picked, out of its group as
      Nodes picks one. Over it, in place of the frame: its own
      outline dashed (1, 6/4) in the cloth's blue, the pale one over
      a thread near that blue; a thin line (1) along the thread from
      each needle point to the next, pale over a dark thread and dark
      over a light one, with no edge of its own; and a dot at each
      needle point, white, 5 across, with a ring of 1 in the blue.
      They're the points of the stitching on top: the underlay under
      it and thread carried out of sight stay as they are and don't
      show, until Underlay in the points' menu asks for them. Of
      points nearer one another than 11 on the screen the first sewn
      shows, those on top told from one another and those under from
      one another; the one picked last shows whatever's near it, and
      which of the others show, picked or not, is worked out as
      though none were picked (since 0.3.16; before, the one picked
      hid none, so that another point near it could come and go as it
      was picked), so it doesn't change as they're picked. Closer in,
      all of them do, and only one that shows is taken hold of.
    - **A point pressed is picked**, orange with a white ring, 7
      across, as a node picked is, and **dragged it goes where it's
      taken**, the design sewn so as it goes; let go, it's one
      change. The pointer is an open hand over a point and a closed
      one while it's held. A change is gone back over and made again
      as ever, the stitches still showing as they are then. Delete
      and Backspace take the points that are picked out (below), and
      never the object.
    - **Several needle points at once** (since 0.3.16; item 20 of its
      list, the user, 2026-12-17: "Coloque outro agente para fazer o
      item 20."), picked and moved together as Nodes has several nodes
      (§ Nodes, *Several nodes at once*). With Shift held a needle
      point clicked is picked besides those that are, and one that's
      picked is let go; a click without Shift picks that one alone.
      Those of them that show are drawn as the one picked is, orange
      with a white ring, 7 across; of points near one another, those
      picked show as the others do, but for the one picked last
      (above), so a part of a fill picked whole is orange at the
      spacing its white points had, and all of it goes together all
      the same. Nothing of the design changes by picking.
      - **A band** drawn from where there's no needle point, on the
        object or on the bare cloth beside it, picks the needle points
        within it, in place of those that were, or with Shift held
        besides them: all those of the stitching on top (and those
        under it, while Underlay shows them) within it, whether each
        showed apart from the others or not, so that a part of a fill
        picked so goes whole. It's drawn as the arrow's band is, a line
        of 1 in the cloth's blue, faint inside. A band round none of
        them picks none, and the stitches stay open; a click there, not
        dragged, is as before (below).
      - **One of several picked, dragged, takes them all as far**, the
        design sewn so as they go; let go, it's one change, and they're
        picked still. Clicked and not dragged, it's picked alone. One
        that isn't picked, dragged, moves alone and is the one picked.
      - **The arrow keys** move the points picked as they move what's
        picked on the cloth (since 0.3.2): a tenth of a millimetre a
        press, a millimetre with Shift, and on while a key's held, as
        it repeats; all they go until the keys are let go (or the
        pointer's pressed) is one change, so each press is one to go
        back over, and a key held is one. With none picked they move
        nothing, the object neither.
      - **Delete** (or Backspace) takes all those picked out in one
        change, the stitches either side of each one stitch: of each
        length of thread, from the last back, as many as leave it the
        two points it's a stitch with. None is picked after.
      - A change gone back over or made again leaves the points picked
        as they were where the stitches have as many points in each
        length of thread as before (a move); where they haven't, none
        is picked.
    - **A needle point's own menu** (the user, the same day, with a
      picture of it elsewhere: "falta o menu do edit stitch"): with
      the stitches showing, a click of the secondary button on the
      cloth (Control with a click, on a Mac) brings up the points'
      menu in place of the object's, 230 wide, in the look of the
      menu over the cloth. The needle point under the pointer is the
      one picked, and with none there none is; on one of several
      picked, they all stay picked (since 0.3.16), as objects do under
      the menu over the cloth. Its rows: **Add Point
      Before** and **Add Point After**, a plus before each, put a
      needle point half way along the stitch from the one picked to
      the one before it or after it (of the first or the last of a
      length of thread, half a stitch further out along it), in that
      stitch's layer, and the new one is the one picked; **Delete
      Point**, a minus before it and Backspace at its right, takes
      the one picked out, the stitches either side of it one stitch,
      and none is picked; each is one change. The three wait with no
      point picked, and Delete Point of a length of thread's last
      two. With several picked (since 0.3.16) Delete Point takes them
      all out, as Delete does, waiting only where none of them can go;
      Add Point Before and After wait, a point being put beside one
      and picked then, to be dragged at once, and with several there's
      no one point to put it beside. Under a line: **Underlay**, which
      shows the needle points under the stitching on top as well, the
      underlay's and those of thread carried out of sight, at half
      strength, with the lines between them, to be moved, put in and
      taken out as the others are, a check at its right and its name
      in the accent while they show, chosen again to put them out of
      sight (those of them picked then aren't picked), nothing of the
      design changed by it and not kept from one opening to the next;
      and **Done**, with
      Escape at its right, which puts the stitches away. While the
      menu's open the keys aren't the stitches' (Escape closes the
      menu and the stitches stay) and a press on the cloth closes it
      and no more.
    - **The object stays what it was**, a fill or a satin with its
      outline and its settings; opening its stitches changes nothing,
      the first point moved setting them. The stitches set by hand
      are kept with the object in the design's file (the engine's
      `Object::stitches`, the ones agents set with `set_stitches`),
      go along when it's moved, turned or resized, and are what's
      sewn for as long as it's the object they were made of. **Its
      outline reshaped, a stitch setting changed, or where it starts
      or ends, and it's sewn as the engine makes it again, without
      them**; they're kept aside all the same, and are its again if
      it's put back exactly as it was (Undo, or the setting set back).
      Nothing says so when they're set aside. Its thread, its place
      in the order, its trims and stops and its name change freely.
    - **A bar under the cloth** while they show: "Drag a needle point
      to move it", **Reset Stitches** (quiet; waiting where nothing's
      set by hand), which gives the object back to be sewn as it's
      set, one change, and **Done** (solid).
    - **Put away** by Escape, by Done, by a click away from the
      object (outside the box round its outline and its stitches,
      and the click does no more; since 0.3.16 it's put away as the
      click is let go, a press there dragged being a band), by another
      tool taken in hand, which stays the one in hand, and where
      something else comes to be picked or the object is gone or
      locked. But for another
      tool taken, the tool there was is in hand again (Select), the
      object still picked, alone.
    - **Not opened so**, and clicked twice to no end: what's sewn in
      more than one thread or in steps (a tartan, an appliqué, a
      satin in several threads), what's hidden or locked, and what
      has nothing sewn. With Nodes in hand two clicks are the
      outline's still, a node more or a node away.
    - Not built, and offered: a mark in Layers on an object sewn as
      set by hand, a word said when its stitches are set aside, and
      the fill's angle as an arrow on the cloth there. (Several points
      picked at once or with a band, and the arrow keys moving them,
      offered here, were built in 0.3.16.)
  - **Lettering's satin path** (since 0.3.14, asked by the user
    2026-12-16 with a picture of it elsewhere): lettering sewn in
    satin, picked with Select in hand, shows over its thread how the
    satin goes, inside the frame: each column's **two sides** (1.5,
    the accent), thin **lines across** from one side to the place
    facing it on the other, as the stitches lie there (1, the accent
    at 55%; about 6 mm apart along the column, one at the least), and
    a **dashed line across each end** of a column that has ends (1.5,
    the accent, 4/3), a loop having none. The columns are the ones
    the engine finds in the letters and sews, a letter's bar and stem
    each its own, a corner made a corner being where one ends and the
    next begins. Every piece of lettering picked has it; moved,
    resized or turned, it goes along.
    It's to look at: nothing on it is taken hold of, a column being
    reshaped after Split into Columns, by the nodes of its two sides.
    Not there with another tool in hand, while the words are typed,
    while the nodes show, for lettering that's hidden, nor for
    lettering sewn as a fill or a run; a satin that isn't lettering
    hasn't it.
- **Dragging out a selection:** a solid accent line with the accent at 10%
  inside.
- **Points** (Nodes, Pen, Curvature, Satin Column):
  - Corners are white squares, smooth points white circles, with an accent
    edge.
  - A picked point is a little larger.
  - The point placed last is solid accent.
  - **The pen's stretch to come** (since 0.3.14, asked by the user
    2026-12-16 with a picture of it elsewhere): while a line is being
    placed with the Pen, a dashed line (1, the accent, 5/4) goes from
    the point placed last to the pointer, the stretch a press there
    would add: straight from a corner, a curve leaving by the handle
    of a point that was pulled, kept to the angles with Shift held as
    the point pressed would be, and to the first point itself where
    the pointer is near enough for the press to close the line. It's
    under the points, follows the pointer, and is nothing in the
    design. Not there before a first point, with the pointer on the
    point placed last (a press there ends the line) or off the cloth,
    with the button down, nor once the line is finished. Curvature
    and Satin Column have theirs since 0.3.16 (below).
  - **The pen's pointer** (since 0.3.14, asked by the user
    2026-12-16: "o icone dela nao pode ser a cruz e sim a caneta"):
    with the Pen in hand the pointer over the cloth is a pen and no
    crosshair, the tool's own figure 22 across with its tip where the
    pointer is, dark (#181818) with a white edge of 1 round it, to be
    seen on any thread. The app draws it, as it does the eyedropper,
    the system's pointer not showing there; off the cloth it's the
    system's own. Curvature and Satin Column have it too since 0.3.16,
    each with a figure of its own by it, and since 0.3.16 a mark by it
    says what a press would do where it places no point (both below).
  - **The pen in line** (since 0.3.14, asked the same day with a
    picture of it elsewhere: "tem que aparecer as linhas vermelhas de
    alinhamento, como e feito quando eu desenho com retangulos"): the
    point a press of the Pen would place is taken into line as a
    shape tool's press is, with what it's level or upright with
    within 6 on the screen, the points of the other objects' outlines
    and the middle of each, one each way, and the same lines say so
    before it's pressed: 1 in the lining-up red from that point to
    where the pen's point would be, a cross at both ends and the
    "align" tag up and right of it. For the first point and every one
    after; the stretch to come ends where the point would be, and
    pressed, the point is there exactly. A straight guide nearer
    takes it with no line. Not with Shift held, the point being kept
    to the angles then and taken nowhere else; not with Command held,
    the point being where it's pressed; not where the press places
    no point (on the first point, the last, or an end of the line
    picked), nor while a point is pulled. The line's own points
    aren't among what it's in line with. Curvature and Satin Column
    have it too since 0.3.16 (below); Line hasn't.
  - **Curvature's curve to come** (since 0.3.16, the user's item 55:
    "A ferramenta Curvature, falta a linha tracejada de acompanhamento
    para o proximo ponto, como foi feito na pen tool."): while a line
    is being placed with Curvature, the Pen's dashed line (1, the
    accent, 5/4) shows what a press where the pointer is would make of
    it: the curve as it would be with a point there, from the point
    placed last to the pointer, and joined to it before, the stretch
    into the point placed last as the new point would bend it (a point
    placed after the last gives the last its handles, so the stretch
    into it bends too; it's left out where it wouldn't change, the
    last point being a corner). The line placed stays as it's shown,
    solid: what's solid is what's there, what's dashed is what the
    press would make, the two apart where it would bend. Where the
    pointer is near enough to the first point for a press to close
    the line (three points or more), it goes to the first point
    itself, round as the closed curve would be, with the stretches on
    either side of it that closing bends. It's under the points,
    follows the pointer, and is nothing in the design. Not there
    before a first point, with the pointer on a point placed (a press
    there makes it a corner or smooth again, or moves it), off the
    cloth, with the button down, nor once the line is finished.
  - **The satin column's pair to come** (since 0.3.16, the user's item
    56): with Satin Column in hand the same dashed line shows what the
    next press would make of the column. With one point of a pair
    placed, the rung across the pair, from that point to the pointer,
    and from the second pair on, each side on from the pair before to
    the pair's two points, the pair turned about as the press would
    turn it where it's placed the other way round from the one before:
    the whole of the piece of column the press would make. With every
    pair whole, the side the pointer is nearer, from its last point to
    the pointer: the side the point most likely goes on, which its
    partner settles (the rung isn't there yet, there being no partner
    to cross to). A side is the curve through its points, as the tool
    draws it, so a side going on from two pairs or more bends the
    stretch before it, and that's dashed with it, as Curvature's is.
    Not there before a first point, on a point placed (a click there
    makes it a corner or smooth again, a drag moves it), off the
    cloth, with the button down, nor once the column is finished.
  - **Their pointer** (since 0.3.16, the user's item 57): with
    Curvature or Satin Column in hand the pointer over the cloth is the
    Pen's pen and no crosshair, drawn the same, and off the cloth it's
    the system's own.
  - **A pointer of its own for each** (since 0.3.16, the user's item
    60: "Um ponteiro próprio para a Curvature e outro para a Satin
    Column"): by the pen, up and right of its tip, a figure that says
    which of the two is in hand, 15 across, its middle 23 right of the
    tip and 1 up, drawn as the pen is, dark (#181818) with the same
    white edge of 1 round it, light and dark, and no plate (a shape
    tool's figure has one, beside a crosshair). For Curvature, its
    button's own curve through three points; for Satin Column, a
    column bending, its two sides with four rungs across: Broidy's own
    `bending-column.svg`, drawn as Lucide's are, a quarter of a ring
    closed at its ends (the button's own column, until 0.4.0, read as
    a loudspeaker at that size; since 0.4.0 the button has a column of
    its own in the same lines, as wide, closed at its ends and with
    four rungs across, that bends one way and back, and the pointer
    keeps the quarter ring, which bends the once and reads better at 15
    across, on a dark thread as on the cloth). The pen is the
    Pen's, drawn the same in the same place, so its tip is where the
    point goes, and the Pen's pointer is the pen alone, as it was. The
    figure is there wherever the pen is and nowhere else: over the
    cloth and while points are placed, not off the cloth nor while
    Space is held; where a press would do other than place a point,
    the mark that says what is in its place (since 0.3.16, below). The
    line to come, the lines that say the point is in line and the
    "align" tag are as they were (the tag, up and right of the point,
    stays clear of the figure).
  - **What a press would do** (since 0.3.16, the user's item 78: "A
    caneta mostrar o que o clique vai fazer (sinal de fechar sobre o
    primeiro ponto)"): with the Pen, Curvature or Satin Column in hand,
    where a press would do other than place a new point, a small mark
    by the pen says what it would do, in the figure's own place (15
    across, its middle 23 right of the tip and 1 up), drawn as the pen
    and the figure are, dark (#181818) with the same white edge of 1
    round it, so it shows on any thread, light and dark. With
    Curvature or Satin Column it stands in for the tool's figure while
    it shows (one thing by the pen at a time; the tool in hand is the
    one placing the points under it); the Pen, whose pen is alone, has
    it in the same place. The pen itself is drawn the same in the same
    place, its tip where the point would go. Each mark is Broidy's
    own, drawn as Lucide's are (24 grid, lines of 2, round ends and
    joins):
    - **The line closed** (`pen-close.svg`, a ring): over the first
      point of the line being placed, the Pen's of two points or more
      and Curvature's of three or more, where a press closes the shape.
      The user's own example.
    - **The line ended** (`pen-end.svg`, a tick): over the Pen's point
      placed last, where a press ends the line as Finish does; a point
      alone too, which ended so makes nothing.
    - **The line gone on with** (`pen-go-on.svg`, an arrow on from a
      bar): with the Pen in hand and nothing being placed, over either
      end of the open line picked alone, where a press takes it up
      again to go on from that end.
    - **A corner** (`pen-corner.svg`, a square corner) and **smooth
      again** (`pen-smooth.svg`, the same corner rounded): over a point
      placed with Curvature (but its first of three or more) or Satin
      Column (any of its points, the first and last too), what a click
      makes of it: a smooth point a corner, a corner smooth again.
      Dragged, the point's moved instead, as before.
    - **Anywhere else** a press places a new point, and the pointer is
      as it was: the Pen's pen alone, or with Curvature's or Satin
      Column's figure; so is it over a point of the Pen's between its
      first and last, where a press places another point there.
    - **Held down on a point**, the mark of what letting go there does
      stays: the Pen's ring and tick however far it's dragged (let go,
      the line's closed or ended), and Curvature's and the column's
      till the point is dragged, when it's moved instead and the
      figure's back; once a press has taken a line up again, it's gone.
    - Where a mark shows, a press places no point, so there are no
      lines in line and no "align" tag with it; the tag, where a press
      places one, is up and right of the point, over the mark's place
      and clear of it. Not off the cloth nor with Space held, where
      there's no pen. No hover tip and no new words: what each does is
      here and in the tools' pages.
  - **Their points in line** (since 0.3.16, the user's item 58): the
    point a press of Curvature or Satin Column would place is taken
    into line as the Pen's is, with the same lines, crosses and "align"
    tag, for the first point and every one after; the line to come
    ends where the point would be, and pressed, the point is there
    exactly. Not with Command held, the point being where it's pressed;
    not on a point placed, where the press places none, nor while a
    point is moved. Shift keeps nothing to the angles with these
    tools, and with it held the point is in line as without it. The
    points placed aren't among what it's in line with.
  - On the desktop, an object's nodes are on its outline drawn in the
    accent at 1.5: a corner a square 8, a smooth node a ball 9 across,
    white with an edge of 1.5 in the accent; the node picked larger (10,
    11) and apart from the rest, solid orange (#F28C28, light and dark)
    with an edge of 1.5 in white; the picked node's
    handles a line of 1 with a ball 7 across at its end. A press within 8
    of a node takes it, within 9 of a handle's ball that, and within 7 of
    the outline the stretch there.
- **Views:**
  - **Shapes:** each object flat in its thread, with none of its
    stitches. What's sewn solid over what its outline goes round (a
    fill, a contour, an appliqué, a meander, ripples, cross stitch, a
    tartan) is filled, less its holes; a satin is filled from edge to
    edge of its column; anything else (a running stitch, a border, a
    pattern of lines, a photo's frame) is its outline as a line 1.5
    wide.
  - **Thread:** each stitch a line of thread 0.4 mm wide with a lighter shine
    along it (since 0.4.0, on the cloth, as thick as the eye's
    Thickness says, and the shine along its middle or moved toward
    where the eye's Light is from; §7). That width is the engine's, the one there is
    (`plan::THREAD_WIDTH`): the design's pictures (the home's and the
    gallery's cards, a smart object's tiles, the exported PNG) draw
    thread as wide, and since 0.3.16 so do the picture an agent is
    shown (`preview`, which drew it 0.3 mm wide and showed more cloth
    between a fill's rows than the person sees), the SVG picture
    written with a design's files, and the worksheet's, the proof's and
    the placement template's. On the desktop's cloth a thread's line is
    ended and begun again wherever it turns straight back along itself
    (since 0.4.0: drawn as one line, such a turn could throw the
    thread's color far out along the stitch, by how its places on the
    screen happened to round at that zoom, a thin line across the cloth
    that nothing sews; `canvas::lines`). Or, with Realistic thread on, twisted two-ply yarn, darker
    where it goes into the cloth (the shader in
    `broidy-app/Broidy/Canvas/YarnShader.swift`, and the desktop's in
    `desktop/src/yarn.wgsl`). On the desktop the yarn is the thread's own
    color along its middle, with no shine whitening it, darker to its
    edges and darkest in a thin rim at each, which tells a fill's rows
    apart; the furrow between its plies slants across it. Lit from a
    side (the eye's Light, since 0.4.0), it's lightest off its middle
    toward the light and darkens from there to each edge, quickly on
    the light's side and slowly over the rest; its two edges stay as
    dark as each other, since a fill's rows lie over each other's
    edges, and an edge lighter than the other would show a line where
    two parts sewn opposite ways meet.
    With Needle points on, the
    Stitch Lines view's dots over either.
  - **Stitch Lines:** a line 1 wide through the needle points, in the
    thread's color with no shine, and from 3 points to a millimetre a
    dot at each needle point (1.7 across its half, in the thread's
    color at 45% of its light, 90% solid).
  - **Player:** the stitches sewn so far, as Thread or as Stitch Lines
    (Shapes gives way to Thread), and where the needle is: a red ring 9
    in radius with a cross through it, its arms from 4 to 16 out, 2
    wide. With Jump stitches on in its bar, the ways the needle has
    gone without sewing so far, dashed.
- **Fabric:** a woven texture over the cloth (17, made by the engine),
  at its true size: a tile 8 mm across laid side by side from the hoop's
  top left corner, within its round corners, as fine as there's any
  seeing at the zoom (16 to 512 places a side). A tile not worked out yet
  is worked out aside, and the nearest there is of the weave shows until
  it is.
- **Zoom:**
  - 100% is the design at its real size.
  - Zoom stops: 20, 25, 33, 50, 67, 75, 100, 125, 150, 200, 300, 400, 600,
    800, 1200, 1500, 2400 and 3200%: at the last, 121 points to a
    millimetre, close enough to see the plies of one stitch's yarn.

## 9. Motion

- **Panels and bars move briskly**, 0.2–0.3 s:
  - side panels slide in from the right as they fade in;
  - the player rises from the bottom;
  - the look and zoom bars slide out to the right.
- **The canvas never animates.** Zoom and fit jump to the new view;
  stitches appear as they're drawn.
- **Desktop addition:** respect the system's "reduce motion" setting by
  fading instead of sliding.

## 10. Words

- **Voice:**
  - Short, plain, concrete. Contractions are fine ("couldn't", "There's
    nothing to sew").
  - Buttons are verbs: Create, Apply, Place, Export, Finish, Download, Try
    again.
  - Panels and sheets are nouns: Layers, Shapes, Issues, Details.
  - Hints are one line: "Tap a shape, a satin or a text to sew a border round
    it". On a desktop, "Tap" becomes "Click".
  - Errors and issues say what, why and what to do: "A stitch 13 mm long:
    more than a machine sews as one. Shorten the stitch length."
  - Empty places say so plainly: "Nothing drawn yet."
- **Words:**

  | Say | For | pt-BR |
  |---|---|---|
  | design | what's made, as a whole | bordado (see the open decisions) |
  | thread | the material and its color ("Thread color") | linha |
  | cloth | what's drawn on | tecido |
  | fabric | the woven texture shown under the stitches | tecido |
  | hoop | the frame and its size | bastidor |
  | stitch / stitches | the kind of stitch, and the needle's points | ponto / pontos |
  | sew | what the machine does | bordar |
  | layer / object | one thing drawn, in the Layers list | camada / objeto |
  | shape | a ready outline | forma |
  | Lettering / Type | the panel / the tool | Letras / Texto |
  | Select | pick out | Selecionar |

- **Translations.** Every string has its pt-BR. Portuguese words run longer,
  so captions and buttons size to their longest translation.

## 11. Access

- **Names and labels:**
  - Every control has a name the screen reader reads, which is also its
    tooltip; a shorter caption may show under the icon.
  - A chosen control says it's chosen.
  - Values are read out: thread, zoom, angle, issue count.
- **Identifiers** keep the iPad's: kebab-case, by area (`tool-running`,
  `view-shapes`, `layers-add`, `export-dst`, `layer-check-3`), so tests read
  alike on both.
- **Desktop additions:**
  - every action reachable from the keyboard;
  - focus shown with an accent ring;
  - hover states on everything clickable;
  - text that stays readable at the platform's largest scaling.

## 12. From touch to desktop

| iPad | Desktop |
|---|---|
| Apple Pencil draws; fingers move the cloth | The mouse or pen tablet draws with the tool in hand; the wheel and trackpad move and zoom the cloth; Space held moves it, and so does the Hand tool |
| "Draw with finger" (Finger button) | Not needed: left out |
| Pencil pressure sets a satin's width | A tablet pen's pressure, where there is one |
| Long-press a tool for the rest of its group | Click and hold, or right-click, or the corner triangle |
| Long-press a card, a thread, a shape | Right-click menu |
| Two-finger tap undoes, three redoes | Ctrl+Z / Ctrl+Shift+Z (⌘ on a Mac), and the Edit menu |
| Pinch to zoom | Ctrl+wheel, trackpad pinch, Ctrl + / −, Ctrl+0 fits the hoop |
| Swipe a layer row to delete or copy | Delete key, right-click menu |
| Double-tap a layer to rename | Double-click, or F2 |
| Share sheet after Export | A save dialog: choose the folder |
| Files app and Photos to add | Open dialog, and dropping files on the window |
| Whole screen, no status bar | A window, 1280 × 820 to start with and never under 800 × 560 (a small laptop at 125% is about 1090 × 610); it opens maximized on every system, as a program is expected to (its title bar and the system's own bars showing: the taskbar, the Mac's menu bar and Dock), and is 1280 × 820 once it's put back to a window; full screen where the system offers it |
| No menus | A menu bar: the system's on the Mac, in the window on Windows and Linux |
| Tooltips only on hold | Tooltips on hover, with the keyboard shortcut |

### Menus

The menu bar is the system's on the Mac and sits in the window on Windows
and Linux. The File menu (⌘ in place of Ctrl on the Mac):

| Item | Shortcut | What it does |
|---|---|---|
| New | Ctrl+N | A new design, in a tab of its own |
| Open | Ctrl+O | The system's dialog, to open a design or a machine file, in a tab of its own. A machine file opens as a design of its stitches, in the smallest hoop that holds them: of the hoops of the machine new designs are made for (Settings), where one's chosen and one of its hoops holds them, and of the usual sizes otherwise (since 0.3.14, wherever a machine file is opened: here, from the start screen, dropped on the window, by an agent in the app; before, the usual sizes alone, so a 120 × 140 mm design opened in 130 × 180 on a machine whose hoops are 150 × 150 and 200 × 200). The design is made for no machine still: it's the hoop that's taken. An EXP, which has no colors in it, opens in the colors of the thread list beside it, `Name.inf` next to `Name.exp` (what Export writes with an EXP, and what a BERNINA reads), a color for each change of thread in the order they're sewn (since 0.3.14; before, in stand-in colors); with no list there, or one that can't be read, in the stand-in colors as before. Each thread is the spool the list names it as, too: its chart where that's known, and its name, the number before it apart where there's one ("1990 Pink Rose" of "Madeira Polyneon" is number 1990, Pink Rose); one the list only counts ("Color 3", of no chart) is a color and no spool. The list is looked for as `Name.inf`, or in the capitals a machine's stick has, `Name.INF`; it's the same opened by an agent in the app (`open_design`) and made a design by an agent of the MCP server on its own (`import_design`, since 0.3.16; before, an EXP an agent exported and made a design of again came back in the stand-in colors, the list beside it unread), and an agent is told nothing of a list that isn't there or can't be read, as the notice says nothing of it here. A ZHS, the file of the machines Zeng Hsing makes (sold under other makers' names: the Necchi Logica NCH01AX reads it), opens too, as the other machine files do, here, in the Gallery, from the start screen, from the system's Open With and by an agent (since 0.3.16; before, it wasn't among the files offered, and couldn't be opened): in the colors it lists, a color for each change of thread in the order they're sewn (one it doesn't list in the stand-in colors), each thread the spool the file names it as, its chart, name and number; each move in it ends a stretch of stitches, the thread cut there, as in a DST. It's opened and not written: Export doesn't offer it, nor does Settings as a machine's file, and one added to Send to Machine's list is sent in the machine's own format. A VP3 opens with each thread the spool its block names it as, the thread's catalog number, description and maker there being the spool's number, name and chart (what Export writes there, and what a Husqvarna Viking or Pfaff machine's software writes); and a PES of version 5 or later, which Brother's own software saves with a list of its threads, opens with each thread the spool the list names it as, its catalog number, its description, and its maker and chart said as one chart ("Madeira" and "Rayon 40" are the chart Madeira Rayon 40, "Madeira" and "Madeira Polyneon" Madeira Polyneon), going with the parts the list's color goes with; wherever a machine file is opened: here, in the Gallery, from the start screen, from the system's Open With, and by an agent (since 0.3.16; before, both opened in their colors alone, no thread a spool). Every design of a VP3 that holds several is in its own threads' spools. A thread the file names nothing for, or names only by its color's code ("#c81e28", as Broidy wrote a VP3 before), is a color and no spool, as is every thread of a PES of version 1 (what Broidy writes). Words that aren't UTF-8 are read in the letters of Windows' western code page ("Gütermann", "Rosé"), and one cut short is a thread cut short. A spool opened is a spool as any chosen from a chart is: the Sequence panel's bar says it by its chart, number and name ("1 · Madeira Polyneon 1147 Red · 670 stitches"), the worksheet names it, and an EXP's list and a VP3 written from it name it again. A machine file that ends before it should (a download that stopped part way, a stick pulled out while it was being written) opens as far as it can be read, wherever a machine file is opened: here, in the Gallery, from the start screen, from the system's Open With, and by an agent (since 0.3.16; before, a VP3 or a ZHS cut short, and a PES, PEC or PEN cut part way through a stitch, couldn't be opened, "The file is cut short.", and the rest opened without a word). It has every whole stitch before the file stops and nothing made up for what's missing: a change of thread or a stitch the file stops in the middle of is left out, and the threads are those it got to. As it opens, the notice says "Opened, with something left out" and under it "The file ends early: stitches may be missing."; then it's a design as any other, saved or exported as what's there. Each kind of file says where its stitches end (a DST, JEF, PEC, PES, PEN, VP3 and ZHS by an end mark or by the length of each block; an EXP, which has no end, only where it stops part way through a record), and what's another kind of file renamed, or not embroidery, is still refused as not that kind and not read as a few stitches: a DST is told by the header's "LA:", a PEN by the marks only a PEN's stitches have, a ZHS cut short by each of its records being of a kind a ZHS has. One that stops before anything in it can be placed (in its header, its list of threads, or before its second stitch) still can't be opened, "The file is cut short.". A CSE whose archive is cut can't be opened either, its list of files being at its end. A VP3 from a program that puts its middle between two tenths of a millimetre opens with its threads as far apart as they were sewn (since 0.3.14; before, threads either side of the middle opened 0.1 mm further apart than they are). A VP3 that holds several designs (a Husqvarna Viking or Pfaff machine's software can keep several in one file, each with its own middle and threads, the file saying how many) opens with every one of them, wherever a machine file is opened: here, in the Gallery and on the start screen (their pictures), from the system's Open With, added to Send to Machine's list, and by an agent (since 0.3.16; before, only the first opened, and nothing was said of the rest). Each is where its own middle puts it among the others, they're sewn one after another in the file's order with a change of thread between them, as a machine sews them, and each is a group of its own in the Layers panel, "Design 1", "Design 2"… by its number in the file (in the app's language: "Desenho 1" in Portuguese), so a click picks one whole and it's moved apart from the others; a VP3 of one design, as nearly all are, opens as it did, with no group. One that ends part way through a later design has the designs before it whole and what's whole of that one, and says it ends early as any file cut short does. One that says it holds more designs than there are opens with those there are, and says it ends early only where the file is also shorter than it says it is; what follows a design that isn't a design's block isn't read, and a later design whose stitches can't be read (its needle sent over a metre away, a block longer than the file) is left out with what follows it, the designs before it kept, and that's said as a file that ends early is. In a drawing (an SVG opened, placed or pasted), a symbol sized in hundredths of the page, by what uses it or by itself, is the size it's drawn at (since 0.3.14; before, the hundredths were taken twice over, so half the page came in as a quarter, and a symbol's own size wasn't read); clones, and clones of clones, come in as the shapes they're of, as before. A drawing made with Ink/Stitch, the embroidery extension for Inkscape (its file has Ink/Stitch's namespace, its settings on its shapes, its commands, or the attributes its first versions wrote), opens sewn as the file says and not by how its shapes look (since 0.3.16; before, it opened as any drawing, a wide line a satin and Ink/Stitch's settings unread): each shape is the stitch here nearest to Ink/Stitch's, a running stitch with its length, repeats and bean repeats, a zigzag along a line as wide as the line, a satin column between its two rails with its rungs (two rails with as many points as each other have a rung across at each point), a fill in rows with its angle, spacing, stitch length, stagger, pull and underlay, a contour fill in rings or a spiral, a guided fill along the guide line in its group, a cross stitch in its cells, a manual stitch at its own points; its settings in millimetres whatever the drawing's scale; its thread its fill's or its line's color (a gradient's first), in the file's order, a line sewn first where the file says so; the commands Ink/Stitch joins to a shape cut the thread after it, stop the machine after it, or say where its sewing starts and ends, wherever their symbols are and whether they're shown or not, and aren't sewn themselves, nor the lines to them; a shape Ink/Stitch is told to ignore, or a layer, is there and hidden; a shape locked in Inkscape is locked; a clone is sewn as what it's of, its rows turned as it's turned unless it says its own angle. What has nothing like it here (a circular fill, sewn as a spiral; a meander's own patterns; a linear gradient fill, sewn in its first color; an E stitch, sewn as a satin; a fill's underlay under rings; a shape's own tie-off, or its expand) is sewn with the nearest there is and said, naming the shapes and the setting, under "Opened, with something left out"; one shape's setting said of many is said once, "a1, a2, a3 and 2 more". It's the same pasted, in the Gallery's tiles, and made a design by an agent (`import_design`) |
| Open Recent | | The files opened lately, to open one again. In the Mac's menu bar a name with an "&" in it is shown whole, since 0.4.0 (before, the "&" was left out there, "Tom & Jerry.svg" as "Tom  Jerry.svg": the system's menu takes one for the mark of the letter that chooses an item from the keys), and so is an extension's name in Extensions |
| Import… | Ctrl+Shift+I | Adds a file to the design that's showing, where Open makes a design of it in a tab of its own (since 0.4.0; before, what was in a file was brought into a design by opening it, copying it there and pasting it). The system's dialog offers what Open does but pictures: an SVG (a Broidy design, another program's drawing, a drawing made with Ink/Stitch) and every machine file Broidy reads (DST, EXP, PES, PEC, JEF, VP3, PEN, CSE, ZHS), all of them first, then Broidy designs, then machine files. It's read as Open reads it, so it comes in as it would open: a machine file in its threads, each the spool the file names it as (an EXP's from the `.inf` of its name beside it, or in stand-in colors without one); a drawing sewn as its shapes, or Ink/Stitch's settings, say. What comes is added as Paste adds it: sewn last, in the file's order, where the file has it in the hoop (a machine file's stitches and a drawing with their middle at the hoop's middle, at the size they are; a design where it lay in its own hoop), 5 mm right and down of anything it would lie exactly over (the same file imported twice), unlocked, and in a layer of the design's only where the design has one of the same name. More than one object is a group by the file's name ("Rose" of Rose.pes), the outermost, with the groups the file has inside it; a design whose objects are all in one group already comes as that group; a VP3 of several designs comes as Open has it, each design a group of its own, "Design 1", "Design 2"…; one object alone, which the file gives no name, is called by the file's. All of it is picked, with the arrow in hand, and it's one change, to go back over as one. The file's threads are the design's as they are, each object's its own: the same color and spool is the same thread in the Sequence panel, which says a spool by its chart, number and name. What doesn't fit the hoop isn't made to: it's told of among the issues as outside the hoop, as what's pasted is, and the hoop is left as it is. What was left out of the file is said as Open says it, under "Imported, with something left out" (a machine file that ends before it should: "The file ends early: stitches may be missing."; what of a drawing has nothing like it here), and so is lettering in a font the computer hasn't; a file that can't be read is said not to be, "Couldn't import “Torn.pes”", and the design is as it was. Given up in the dialog, nothing's added. It waits (35%), as Paste does, on the start screen, in the gallery and while a window is up over the work area, and so does its key there; the key was no other command's (I alone is the Eyedropper's). A picture isn't offered: Open sends one to the Picture window, to be a design of its own, and Layers › Add › Reference Image… lays one under the design to draw over |
| Gallery | | A screen to browse folders and see the embroidery files in each as pictures, to choose one to open |
| Save | Ctrl+S | Saves the design to its file (asks where, the first time) |
| Save as | Ctrl+Shift+S | Saves it to a new file |
| *(a line)* | | |
| Export | Ctrl+E | The Export window (see Files): for the design in the work area, and on the start screen for the one that's picked there. It does nothing in the gallery |
| Send to Machine… | | The Send to Machine window (see Sending to a machine), with the same design in its list: the one in the work area, or the one picked on the start screen |
| Print | | A submenu, opened as Open Recent is (since 0.3.16; before, File › Print Template… was where Template… is now), with two items, the same in the window's own menu bar and in the Mac's. Each waits where no design is showing, and where the one that is sews nothing, and so does Worksheet's key |
| Print › Worksheet… | Ctrl+P | The design in the work area's production worksheet printed (see Printing the worksheet), the pages Export's worksheet PDF has (since 0.3.16; before, it was only written as a file, by Export). On a Mac, straight to the system's print panel; on Windows and Linux, after the Print Worksheet window has said what's to be printed. The key is the one programs have for Print, and was no other command's: P alone is the Pen's |
| Print › Template… | | The Print Template window (see Printing a placement template), for the design in the work area (since 0.3.15, as File › Print Template… until 0.3.16) |

The Edit menu, after it:

| Item | Shortcut | What it does |
|---|---|---|
| Cut | Ctrl+X | Takes what's picked out of the design that's showing and has it on the clipboard ("Copying and pasting", below). It waits (35%) with no object picked |
| Copy | Ctrl+C | Has what's picked on the clipboard, the design as it was. It waits with no object picked |
| Paste | Ctrl+V | Adds what's on the clipboard to the design that's showing: what was cut or copied here ("Copying and pasting"), or a drawing copied in another program ("Pasting a drawing") |
| *(a line)* | | |
| Group | Ctrl+G | Makes one group of what's picked in the design that's showing (§7, the layers). It waits (35%) with fewer than two things picked |
| Ungroup | Ctrl+Shift+G | Lets what's picked out of its groups. It waits while nothing picked is in a group |
| *(a line)* | | |
| Create Outlines | Ctrl+Shift+O | Makes the lettering picked its letters, each a shape like any other, in a group ("Lettering made shapes", below). It waits while nothing picked is lettering |
| Restore Lettering | | Makes lettering again of the shapes picked that were made of lettering, a letter of its own letter. It waits while nothing picked is such a shape, in a font the computer has |
| *(a line)* | | |
| Settings… | Ctrl+, | The Settings window ("Settings", below). Windows and Linux: on the Mac it's in the Broidy menu, ⌘, |

Cut, Copy, Paste, Group, Ungroup, Create Outlines and Restore Lettering wait on the start screen and in the gallery, where no design is
showing, and while a window is up over the work area. On the Mac the
system puts its own items under them, after a line, as it does in any
app's Edit menu (Writing Tools, AutoFill, Start Dictation…, Emoji &
Symbols).

**Lettering made shapes.** Edit › Create Outlines (Ctrl+Shift+O, ⇧⌘O on
a Mac: the name and the keys drawing programs have for it), which is
the Path panel's row of that name too, makes the
lettering picked shapes like any other (since 0.3.12; asked by the
user, who wanted a tool that turns a font into paths. Until then an
agent alone could, by the server's `text_to_shapes`).

- **A letter is an object.** The lettering is taken apart into its
  letters, as drawing programs do it (the user, of the first way,
  which left the words one object: "shouldn't it separate each letter
  into an object? and with Nodes, shouldn't the nodes show for me to
  move?"). A letter with its hole, its dot or its accent is one
  object, and so are letters that run into each other. Each is as the
  lettering was (its stitch, its thread) and is named by what it says
  ("B", "é"); they're where the lettering was in the sewing order and
  its layer, in the order they're read, in **a group by the words'
  name**, the first of them the object there was. All of them are
  picked. One change. (One letter alone stays the object it was, by
  its name, in no group.)
- Each letter's outline is its own from then on: reshaped by its nodes
  (below), cut and joined as shapes are, and no longer set from the
  words, so no font is needed for it on any computer. A letter's
  largest outline is its first: the one the Nodes tool shows the
  nodes of (a hole's and a dot's stay as they are, as any shape's
  holes do: § Nodes).
- **Nodes.** With the Nodes tool in hand a letter clicked is picked
  alone, out of its group, and its nodes show (§ Nodes: "One object,
  out of its group"). A shape sewn in satin whose columns are found in
  it (how lettering is sewn in satin) has its nodes as any shape has:
  until 0.3.12 it had none, which is why a letter in satin showed
  none.
- They aren't lettering any more: the Lettering panel has the next
  words in hand with them picked, and they're typed in no longer. What
  the thread was told to do between two letters (trim, jump, run) goes
  with the lettering: between objects it's the planner's, or each
  letter's own After in the Stitch panel.
- **Restore Lettering**, under Create Outlines in the menu and in the
  panel, makes lettering again of each letter picked: **of its own
  letter**, set anew in the font where the letter now stands (on its
  arc, turned as it was), and what was done to the shape since is
  gone. One change. Each letter keeps its letter for that, in the
  design's file too. It doesn't make the one lettering of the whole
  words again: that's Undo's. It waits where the font the words were
  set in isn't on the computer. (A letter whose shape alone isn't the
  shape it had among its neighbours, in a script that joins them,
  keeps no letter, and stays a shape.)
- Lettering in a font the computer hasn't can't be told letter from
  letter: Create Outlines makes it the one shape, its words kept whole
  with it, and Restore Lettering, on a computer that has the font,
  makes the whole lettering of it again. That's what the server's
  `text_to_shapes` does too unless it's asked for `letters`.
- Both work on all that's picked: of lettering and shapes picked
  together, Create Outlines makes shapes of the lettering and leaves
  the rest.
- (A design never needed this to be opened elsewhere: it keeps its
  lettering's outline, and sews without the font. See "A font that
  isn't on the computer" in the Lettering panel.)
- (`Document::create_outlines_picked` and `restore_lettering_picked`,
  over the engine's `text::letters_apart`, which shares the object's
  own outlines out among its letters' boxes, `Design::put_apart`,
  `Object::create_outlines` and `text::restore`.)

**Copying and pasting.** What's picked in a design is copied with
Edit › Copy or Ctrl+C (⌘C on a Mac), and pasted with Edit › Paste or
Ctrl+V into the same design, into another that's open in a tab, or
into another window of the app (since 0.3.9: until then there was
Paste alone, for a drawing from another program, and the keys that
copy did nothing).

- A copy is the object it's of, with all it's sewn by: its outline,
  its stitch and that stitch's settings, its thread and the spool of a
  maker's chart that is, its name, the photo it's sewn from. It's a
  new object, sewn last, and isn't locked, whatever it's a copy of
  was.
- It's put where what was copied is, unless it would lie exactly over
  an object that's there, as a copy does over what it's of: then it's
  5 mm right and down of that, and as much again until it's clear. So
  a copy pasted into the design it was copied from shows beside the
  first, the next one beside that; pasted into another design, or
  after Cut, it's where it was.
- Objects that were in a group together are in a group of their own,
  named as theirs was (a group in a group too); one copied alone out
  of its group is in none. Each is in the layer it was in, where the
  design it's pasted into has that layer.
- What's pasted is all picked, with the arrow in hand; one paste is
  one change to go back over.
- **Cut** (Ctrl+X) copies, then takes what's picked out of the design,
  one change. What's locked is copied and stays.
- What's on the clipboard is a drawing, an SVG: the design's own file
  of those objects alone (the engine's `Design::copied`, and
  `Design::paste` takes it back). So a program that draws takes it as
  shapes, and a text editor as the drawing's code. It's there as
  `image/svg+xml` (on a Mac as `public.svg-image` too) and as text.
  Where the clipboard won't take it: "Couldn't copy to the clipboard",
  and nothing is cut.
- The pictures a design is drawn over aren't copied this way.
- The keys are a field's while one is being typed in, as Paste's is
  (below), and on the Mac the menu's Cut and Copy wait meanwhile.

**Pasting a drawing.** Shapes copied in a drawing program (Inkscape,
or any other that puts what it copies on the clipboard as SVG) are
pasted into the design that's showing: Edit › Paste, or Ctrl+V (⌘V on
a Mac). They come in as a drawing that's opened does: what's filled a
fill, a wide line a satin, a thin one a running stitch, each in its
color and called what the drawing calls it. They're at the size they
were drawn, the middle of them all at the middle of the hoop, sewn
after what was there, and all picked with the arrow in hand, ready to
be moved; it's one change to go back over. Text that is an SVG's code,
copied from anywhere, is pasted the same way.

- The key is a field's while one is being typed in (a name, a size,
  words on the cloth, the Agent panel's message): what's pasted there
  is text, as ever. On the Mac the menu's Paste waits meanwhile, which
  is what leaves the key to the field.
- What a field pastes is what the system's clipboard has, copied in
  any program, and what's copied or cut in a field is there for any
  other (since 0.3.14: the app is built with the window's own
  clipboard, eframe's `clipboard`. Until then a field pasted only
  what had been copied in a field of the app, which the user found
  with the Type tool on 2026-12-16: words copied somewhere else
  couldn't be pasted onto the cloth). Words pasted with the Type
  tool go where the caret stands; of several lines, as many (since
  0.4.1, where Enter starts a line of them; until then, and still
  along a line, which has one: one, a space between).
- What a drawing has that isn't sewn (a picture, text in a font that
  isn't there) is left out, and a note says so: "Pasted, with something
  left out", over what was.
- Words in a drawing set in a font of single lines (Hershey Sans, EMS
  Tech and the others made for embroidery) are sewn along their
  strokes, once each, as lettering in that font is: a running stitch
  from stroke to stroke, or a satin along them where the line round
  them is as wide as one, in that line's thread or else the fill's,
  however few and straight the strokes are (since 0.3.16: filled, as a
  drawing program fills words, a lone I, l, | or hyphen wasn't pasted
  at all, "there's nothing in the drawing to sew", and other words in
  such a font came in as fills with nothing in them; drawn round, each
  stroke was sewn there and back, and in a satin not at all). The same
  when such a drawing is opened, or made a design of by an agent.
- Shapes copied in Inkscape from a drawing made with Ink/Stitch are
  pasted sewn as their Ink/Stitch settings say, as such a drawing opens
  (File › Open, above), what has nothing like it here said in the same
  note (since 0.3.16).
- With nothing on the clipboard that's a drawing: "Nothing to paste",
  over "There's nothing to paste on the clipboard. Copy what's picked
  in a design, or shapes in a drawing program such as Inkscape, and
  paste here." With one that has nothing in it to sew: "Couldn't
  paste", over why.
- Only the kinds of clipboard data that may be a drawing are asked
  for (`image/svg+xml`, the Mac's `public.svg-image`, Inkscape's own,
  any other that says SVG, then plain text), so a program that offers
  what it copied in forty kinds isn't made to write them all.
- Where the window has its own menu bar (Windows, Linux) the key
  reaches the app as what the clipboard has, a text or a picture; a
  drawing program gives both beside the drawing. With neither there,
  the menu's Paste still pastes.

The View menu, after that:

| Item | Shortcut | What it does |
|---|---|---|
| Zoom In | Ctrl++ | The cloth of the design that's showing a stop nearer |
| Zoom Out | Ctrl+− | A stop further off |
| Zoom to Fit | Ctrl+0 | Its hoop whole in the view |
| Actual Size | Ctrl+1 | The cloth at the size it is: 100% |
| *(a line)* | | |
| Grid | | With a check while the grid is ruled on the cloth of the design that's showing: chosen, it's taken off; chosen again, it's back as far apart as it was. It's the design's own, kept with it, and the item waits where no design is showing (the start screen, the gallery) |
| Rulers | | With a check while the rulers are shown along the top and the left of the work area, as they are to begin with: chosen, they're hidden, and the table has their room; chosen again, they're back. The guides stay as Guides has them (since 0.4.0; until then they went with the rulers). The app remembers |
| Guides | Ctrl+; | With a check while the guides ruled across the cloth are shown, as they are to begin with, the rulers shown or not (since 0.4.0, the user's item 74; until then they were shown only with the rulers): chosen, they're hidden, and chosen again they're back as they were (*Guides*, §7). Hidden, they're kept with the design, but nothing's taken to them and they aren't taken with the arrow, and none is drawn out of a ruler. The app remembers, as it does the rulers, and it isn't a change to the design. ⌘; on the Mac, as drawing programs have it; no other command's. Heard while a field has the keys too, as the menus' other keys are |
| Needle Points | | With a check while a dot shows where the needle goes down at each stitch. The app remembers |
| Jump Stitches | | With a check while the way the needle goes without sewing, from one piece of thread to the next, shows on the cloth. The app remembers |
| Realistic Thread | | With a check while thread is drawn as yarn. The app remembers |
| Sewing Order | | With a check while each object has its number in the sewing order over it on the cloth: chosen, the numbers are shown; chosen again, they're gone. The app remembers |
| Embroidery Area | | With a check while a dashed line goes round all the design sews, with its size in a tag on it. The app remembers |
| Density Heatmap | | With a check while the cloth shows where the design is heavy with thread, over its stitches, with its legend (§7). The app remembers |
| Clear Guides | | Takes the guides off the cloth of the design that's showing (since 0.3.14): all of them, level, upright and turned. It waits where the design has none, or none is showing; with Guides off it's still to be chosen, for the guides that are hidden (since 0.4.0). As the guides themselves, it isn't a change to go back over |
| *(a line)* | | |
| Gantt Chart | | With a check while the Gantt chart is shown under the cloth: chosen, it's shown; chosen again, it's closed (§7). The app remembers. The Sequence panel's head has the same |
| *(a line)* | | |
| Layers, Sequence, Stitch… | | Every panel there is (Layers, Sequence, Stitch, Lettering, Transform, Path, Document, Agent), in that order, with a check before those that are shown: chosen, one that's shown is closed, and one that's closed is shown (§7). Agent, the last, chosen while the AI features are off, turns them on again |
| *(a line)* | | |
| Ask Agent… | Ctrl+K | The Agent panel shown wherever it is, with the keys in its field to write in (since 0.3.16; §7, the Agent panel): opened out where it's folded, taken out where the panels are put away; where it's shown already, its field has the keys again; with no agent set up, it's on its Setup. Heard while a field has the keys too, as the menus' other keys are. It waits on the start screen, in the gallery, under a window that waits for an answer, and while the AI features are off |

Grid, Rulers and the six after Guides are all that the eye in the foot
turns on and off (§7), in its order and named as it names them, in a
menu's capitals: either turns one on and the other shows it on. Guides,
after Rulers, is the View menu's alone (since 0.4.0). What the eye has
under them, the cloth's color and its weave, are the eye's alone.

The Extensions menu, after it:

| Item | Shortcut | What it does |
|---|---|---|
| *(each extension there is)* | | Runs it on the design that's showing ("Extensions", below). By the name it gives itself, in the order of their names, with three dots after one that asks something first. It waits (35%) on the start screen and in the gallery, and while a window is up over the work area. One whose `extension.json` can't be gone by is there by its folder's name, "(can't be read)" after it, always waiting; why is what it says when hovered (in the window's menu) |
| No Extensions Yet | | In place of them where there are none: it only says so, waiting |
| *(a line)* | | |
| Get Extensions… | | The Extensions window, at the extensions there are to download ("The extensions to download", below) |
| Add Extension… | | The system's dialog, to choose an extension where it is on the computer: the `.zip` it came as, or the `extension.json` in its folder. It's added to those there are ("Adding and removing extensions", below). It waits where the settings are kept nowhere |
| Manage Extensions… | | The Extensions window, at those there are: each to run, to show in its folder and to remove ("The Extensions window", below) |
| Open Extensions Folder | | Shows the folder they're kept in, in the system's file manager, made first where it isn't there. It waits where the settings are kept nowhere |

**Extensions.** An extension is a program of the person's own, or one
they were given, that works on the design that's showing: a folder in
the `extensions` folder beside the app's settings, with an
`extension.json` that says what it's called, what it runs, whether it
changes the design, and what it's to be asked first
([docs/writing-an-extension.md](writing-an-extension.md) is the guide to
writing one, and [docs/extensions.md](extensions.md) has everything one
can say and is told). The
folder is looked in again each time the menu is asked for (a second
apart at most): one put there is in the menu without the app started
again.

- **Before it runs**, a window over the work area (420 wide, the
  notice's frame): the extension's name (14 pt semibold), what it says
  it does (13 pt, quiet), then a row for each thing it asks, its name at
  the left and at the right what it's set by: a switch, a field for a
  number (110 wide) or for words (220), a box of choices (220). What was
  set is kept for its next run, until the app is closed (of one that
  keeps its window, for good: "A window that's kept", below). A number that
  isn't one, or is outside what the extension takes, is said under the
  rows in the warning color ("“How many” takes a number from 1 to 5."),
  and Run waits meanwhile. At the right of the foot, Cancel and Run (the
  accent); Enter runs, Escape cancels.
- **The first time** an extension is run, and again whenever its
  `extension.json` or the program in its folder is another, the window
  has one quiet line at its foot, on the buttons' row and at its left:
  a small "i" in a ring, then "It runs:" (11.5 pt) and the program as it
  would be typed, in the code font (11 pt), cut short where it would
  reach the buttons. Pointed at, it says the rest in a tip (320 wide,
  12 pt, quiet): what an extension is and that it's to be run only if
  it's trusted; what this one may do to the design ("It can change this
  design. Everything it does is one change, which Undo takes back." or
  "It reads this design and can't change it."); and "It runs:" with the
  program whole. (It was a box under the rows with all of that in it,
  which the user found ugly, as big as what's asked: the window is for
  what's asked, and no taller for the line.) Run there is the person's
  word for it: it's remembered in the settings, and the next time the
  window has no line.
  An extension that asks nothing and was let run runs as it's chosen,
  with no window.
- **While it runs**, a window (380 wide): "Running “Name”…" (14 pt
  semibold), under it a spinner and the last line the program printed
  ("Starting…" until it prints one), on one line, cut short where it's
  long; and Cancel, which stops the program and whatever it started.
  Escape does the same. What it's doing shows on the cloth behind, as an
  agent's work does (§7, the Agent panel). Undo and Redo do nothing
  meanwhile.
- **Once it's over**: ended well, all it changed of the design is one
  change, to go back over with one Undo; and what it printed on its
  standard output is said in a notice under its name, a line each (the
  last twelve), with OK. Nothing printed, nothing said. Ended badly (a
  status other than 0), or cancelled, the design is as it was before it
  ran, with nothing of the run to go back over; ended badly, a notice
  says "“Name” didn't finish", then what it printed on its standard
  error (or, with nothing there, on its output; or "It stopped without
  saying why."), and "The design is as it was." where it could have
  changed it. Cancelled, nothing's said. One whose program isn't on the
  computer: "“Name” couldn't be started", and that the program wasn't
  found.
- **A window that's kept.** An extension that says so (the `window` of
  its `extension.json`) isn't put away as it's run: it's used from the
  window that asks what it asks, as a calculator is. It differs from
  the above in this:
  - At the foot, Close in Cancel's place and, in Run's, the
    extension's own button by the name it gives it ("Calculate"; Run
    where it gives none). Enter presses it; Escape, Close or a press
    outside puts the window away. Its item in the menu has the three
    dots whether it asks anything or not, and it's never run without
    its window.
  - **While it runs** there's no other window, and the window is as
    tall as it was: what was found before stays in its card (the user
    found it strange that the card went and came back, the window
    smaller and larger again at each Calculate). Once it has lasted
    0.4 s, and not before (one that's quick is over first, and nothing
    flickers), a spinner (13) and the last line the program printed
    ("Starting…" until it prints one; 12 pt, quiet, cut short where
    it's long) are at the foot, on the buttons' row and at its left,
    and the rows and the button wait; Close doesn't, and putting the
    window away stops the program as Cancel does. What's set otherwise
    in that first moment makes what's then found fainter, as being of
    what was asked before.
  - **Once it's over**, what it printed is shown under the rows, in a
    card on the field's ground (corners of 8, 14 and 12 of room), and
    not in a notice. A line of cells with a tab between them is a row:
    what it is at the left (13 pt), how much at the right (13.5 pt
    semibold) and, where there's a third, a word on it under the
    first, smaller and quiet (11.5 pt). A line that begins with `=`
    is what it all comes to: past a line across the card, its name 14
    pt semibold and how much 18 pt semibold. A line with no tab is
    said as it is, across the card. Ended badly, why (as the notice
    would have it) is in the card in the error's color. Nothing
    printed, no card.
  - The window stays for the next run. Once something it asks is set
    otherwise, what's in the card is of what was asked before, and is
    fainter until it's run again. The line of the first time is gone
    once it has been run. Chosen again later, it asks what it was last
    set to, with no card.
  - **What it's set to is kept** (since 0.3.16), as it's set: in the
    settings, by the extension's folder name and, in it, by what each
    thing it asks goes by (its `id`), with its kind. So it's set as it
    was left when the app is opened again, however it was closed. Only
    what's set otherwise than the extension has it at first is kept
    (set back, nothing is), so a later version's new default is taken
    where it wasn't touched. Updated, it's set as it was wherever it
    still asks the same: by the same `id`, of the same kind, and taking
    what was kept (a number between those it may be now, an option it
    still has, wherever that is in its list); what isn't so, and what's
    new, is as the extension has it at first, and what it no longer
    asks is dropped. Removed in the Extensions window, what it was set
    to goes with it, as its being let run does. There's no button that
    sets it all back as it is at first: each thing is typed or chosen
    again. (Kept as `{"number": "12,5"}`, as it was typed: a kind a
    later version knows is passed over, not the settings. An extension
    that keeps no window keeps what it was set to until the app is
    closed, as before.)
  - Its program is told so (`BROIDY_WINDOW=1`); one that changes the
    design changes it by one change a run, as ever.
- **What it can reach.** It works through the app's MCP server (§7, the
  server's window), which runs for as long as the extension does where
  it's off, and is off again after. It's told an address of its own, which is one
  only while it runs, and where the design it was run on is the only one
  there is: it can't list, read or change another, start or open one,
  save, nor take anything back. One that didn't say it changes the
  design is refused every change. While it runs, nobody else changes
  that design through the server: an agent that tries is told to try
  again in a moment. Its calls are in the server's window with the
  agents', under the extension's name.

**Extensions' buttons.** An extension may have a button of its own in
the window, besides its item in the menu: its `extension.json` says
where, `"button": {"place": "bar"}` or `{"place": "tools"}`, and may
name its picture, `"icon": "star.svg"`.

- **In the bar** over the work area: after Player, past an upright
  line (the bar, above). **Among the tools**: under the thread, past a
  line (the tools, above). An extension has one button, in one of the
  two; one that names a place this version doesn't know has none, and
  is in the menu as ever.
- **Its picture** is an SVG file in the extension's folder (64 KB at
  most, and no more than twice as tall as it's wide), drawn as the
  app's own icons are: in the bar's icon color wherever it has ink,
  whatever its own colors, so it's right in the light and in the dark.
  With none, or with one that can't be drawn, it's the picture every
  extension has: a piece that fits on to the rest (Broidy's own).
- **Pressed**, it's the extension chosen in the menu: asked about the
  first time, asked what it asks, then run on the design that's
  showing. It waits (35%) where the menu's item does: with no design
  being worked on, a window up over the work area, or an extension
  running.
- **Hovered**, it says the extension's name and, under it, what the
  extension says it does. A screen reader reads its name.
- The buttons are in the menu's order. Those there's no room for
  aren't shown: the menu has every extension. They're not in the clean
  view, which has no tools, nor on the start screen or in the gallery,
  which have bars of their own.

**The Extensions window.** Extensions › Manage Extensions… and
Extensions › Get Extensions… show it over everything else (560 wide,
the notice's frame, 20 of room all round): where the extensions there
are are seen, and the ones there are to download, as in a code editor's
list of them.

- **Its head**: "Extensions" (16 pt semibold) at the left; at the
  right a capsule, Add Extension…, which is the menu's.
- **Its two lists**, chosen under the head in a rail of two (320 wide,
  the one chosen raised): **Installed**, the extensions there are,
  which Manage Extensions… shows it at; and **Get Extensions**, the
  ones there are to download, which Get Extensions… shows it at ("The
  extensions to download", below). Choosing the other puts away what
  was asked of a removal.
- **The list**, between two lines, 360 tall whatever it holds (less in
  a window too short for it), scrolling when they don't all fit: so the
  window stays where it is as extensions are added and removed, and as
  the one list is changed for the other. Of the ones there are, a row
  each, a line between rows, in the menu's order:
  - at the left, the extension's name (13.5 pt semibold) with its
    version after it, quiet (12 pt), where it says one; under it what
    it says it does (12.5 pt, quiet, on as many lines as it takes);
    under that, smaller (11.5 pt, quiet), "Changes the design" or
    "Reads the design", and "· by" whoever it says made it;
  - at the right, on the name's line: Run, a capsule (it waits where no
    design is showing: pressed, the window is put away and the
    extension runs as it does from the menu, asked about the first
    time); a folder (28 × 28, "Show in Folder": the extension's own
    folder, in the system's file manager); and a bin (28 × 28,
    "Remove").
  - One whose `extension.json` can't be gone by is there by its
    folder's name, with "Can't be read:" and why under it in the
    warning color, and no Run.
- **Remove asks first**, in a line under the row: "Remove “Name”? Its
  folder goes to the Trash." at the left, Cancel and Remove (the
  accent) at the right. Removed, its folder is in the system's Trash
  (the Recycle Bin, on Windows), it's out of the list and the menu,
  and it's no longer one that was let run. Escape, or the bin again,
  puts the question away.
- With none: "No extensions here yet. Get Extensions has some to
  download; Add Extension takes the .zip one came as, or the
  extension.json in its folder." (13 pt, quiet).
- **Its foot**: Open Extensions Folder, a capsule, at the left; Done
  (the accent) at the right. Escape, or a press outside it, puts it
  away too.

**The extensions to download.** The window's second list is the
catalog of extensions: the `extensions` folder of the engine's
repository, read as it is on its main branch each time the list is
first shown in a window, so an extension added there is there to
download without a new app. (What's in it is what was let into the
repository; one downloaded is still asked about the first time it's
run, as any is.)

- **A row each**, in the catalog's order (by name), as a row of the
  other list is: the extension's name and its version, what it says it
  does, and "Changes the design" or "Reads the design" with whose it
  is. At the row's right, on the name's line, one of:
  - **Download** (a capsule, the accent), of one that isn't there: its
    files are fetched, each from its folder beside the catalog's index,
    and it's put among the others by the name of its folder there. It's
    in the menu at once, and in the other list.
  - **Update** (a capsule, the accent), of one that's there in another
    version than the catalog's (or whose `extension.json` can't be gone
    by): the same, the one that was there put in the Trash first.
  - "Installed" (12 pt, quiet), of one that's there in the catalog's
    version.
  - a spinner (18), while its files are on their way. They come
    whichever list is showing; putting the window away lets them go.
  - **Try Again** (a capsule), of one whose files didn't all come, with
    "Couldn't download" under what's said of it, in the error color.
    Nothing of it is put there.
  Download, Update and Try Again wait where the settings are kept
  nowhere.
- **Until the catalog has come**, in the list's place and as tall: a
  spinner (22) over "Loading extensions…" (13 pt, quiet). **Where it
  couldn't be read**: "Couldn't load the extensions" (15 pt semibold),
  "Check the connection and try again." under it, and Try Again (the
  accent), which asks for it anew. **With nothing in it**: "No
  extensions to download yet", and "There's nothing to download for
  now."
- An extension of the catalog is no more than 64 files and 2 MB, each
  file named in letters, digits, dashes, dots and underlines in its own
  folder; one the index says otherwise of isn't listed. One downloaded
  that couldn't be put among the others (its `extension.json` can't be
  gone by, or the one there couldn't go to the Trash) is said in the
  notice "The extension couldn't be added".
- **What's in it now**, two:
  - **Scatter Stars**, which changes the design: stars over the hoop,
    clear of one another and of what's sewn already; its button is in
    the bar.
  - **Embroidery Cost**, which reads it: what the design costs to sew
    in thread. Its button is in the bar after Player, a price tag (its
    own `cost.svg`) over its name. It keeps its window ("A window that's
    kept", above), with Calculate for its button, and is asked six
    things: "Price of a spool of thread" (10), "Metres of thread in a
    spool" (5000) and "Currency", a list of ten: Automatic (the one
    it's set to, the currency of the language Broidy speaks), Dollar
    ($), Euro (€), Real (R$), Pound (£), Yen (¥), Franc (CHF), Rupee
    (₹), Złoty (zł) and Lira (₺); and, since 0.3.16 (its version 1.1),
    "Bobbin thread, % of the top thread" (0, up to 100), "Number of
    pieces" (1) and "Fixed costs per order" (0). The bobbin's thread is
    a share of the top thread at the spool's own price, not a price of
    its own: that would be two rows more (its price and its metres) for
    a thread that costs much the same by the metre, and a cheaper one
    can be had by a smaller share. It's none at first, so whoever sets
    nothing new is told what they were told before. The fixed costs
    are the order's, once however many pieces it has (setting up,
    say); the label says so. What a thousand stitches cost isn't asked:
    it's worked out. Calculate shows a row for each thing found that
    says something: "Thread", the metres the design takes ("5.70 m"),
    with the price they're worked out at under it ("$10.00 / 5,000 m");
    since 0.3.16, where there's some, "Bobbin", the metres of bobbin
    thread under them ("2.28 m"), with its share under it ("40% of the
    thread"); "Stitches", how many ("2,172"), with what a thousand of
    them come to in thread, the bobbin's with it, under it, to the
    hundredth of a cent ("$0.0052 / 1,000"; none where there are no
    stitches); since 0.3.16, where there are several pieces, "One
    piece", what one costs, to the cent: the total shared between them,
    with "with its share of the fixed costs" under it where there are
    some; and, past the line, "Total", the thread of every piece and the
    fixed costs once, to the cent ("$0.01"), with under it how many
    pieces, where there are several, and the fixed costs, where there
    are some ("12 pieces · fixed costs $5.00"). Set as it is at first,
    it's the three rows and the figures it ever was. The
    stitches and the thread are the design's own figures (the server's
    `check_design`; the thread is the length sewn, as the worksheet has
    it, without the bobbin's). The words, the numbers and the money are
    those of the language Broidy speaks ("Linha", "5,70 m", "R$ 10,00 /
    5.000 m"; a space between thousands in French and Polish; the
    money after the amount in German, Spanish, French, Italian and
    Polish; a share with a space before its sign in German, Spanish and
    French, its sign first in Turkish, "ipliğe göre %40"; Polish's two
    words for so many pieces, "3 sztuki", "12 sztuk"), with the currency that's chosen in place of the language's
    own ($, R$, €, zł, ₺) where one is, its sign being what the list
    has between brackets; one written in letters stands clear of the
    amount where the language writes them together ("CHF 51.30"). In a Broidy from before
    extensions kept a window it's run with Run and says the same in a
    notice, a sentence a row ("Thread: 5.70 m ($10.00 / 5,000 m)").
    The window at its tallest (all six asked and five rows found) is
    about 710 tall.

**Adding and removing extensions.** Add Extension… (in the menu, and
in the window's head) asks for one file with the system's dialog: the
`.zip` an extension came as, or the `extension.json` in its folder.

- From an `extension.json`, the folder it's in is copied whole, but
  for what only points somewhere else and a `.git` folder. From a
  `.zip`, the one extension in it is unpacked: at the archive's top,
  or in a folder of it however deep (as a repository downloaded from a
  code host has it); only the folder the `extension.json` is in comes,
  and a file that begins as a script does (`#!`) is made one that can
  be run.
- It goes by its folder's name (the archive's, where it was at its
  top), made a name a folder may have anywhere. One that's there by
  that name is replaced, the one that was there put in the Trash
  first: adding a newer version is how one is updated. (Its files
  being other than they were, it's asked about again the next time
  it's run.)
- Added, the Extensions window is shown, with it in its list: nothing
  else says so. It's in the menu too.
- What couldn't be added is said in a notice, "The extension couldn't
  be added", with why: there's no `extension.json` in it; an archive
  holds more than one extension; it's too big (64 MB, or 2,000 files);
  it's neither an `extension.json` nor a `.zip` that can be read; or
  its `extension.json` can't be read, and what's wrong with it. Nothing
  is changed then.

The Window menu, after it:

| Item | Shortcut | What it does |
|---|---|---|
| Enter Full Screen | F11 (the system's own keys on the Mac) | The window fills the screen; while it does, the item is Exit Full Screen, and takes it back out |

On the Mac this is the system's own item, which names itself as the
window is, and it's in the Window menu alone: the View menu has none.

The Help menu, the last:

| Item | Shortcut | What it does |
|---|---|---|
| About Broidy | | The app's mark, its name and version, what it is and whose, and the ways to its credits and its repository |
| Check for Updates… | | Looks for a newer version now, and says what it finds ("Versions and updates", below). Windows and Linux: on the Mac it's in the Broidy menu |
| What's New in Broidy | | This version's release notes |
| *(a line)* | | |
| Contact Support… | | A message to the people who make the app |

On the Mac it's the system's Help menu (with the system's own search at
its head), and About Broidy is in the Broidy menu too, where the Mac
has it, with Check for Updates… under it there and, between two
lines after that, Settings… (⌘,). That menu is the app's
own, the first after the apple, and it's called Broidy: the Mac names
it by what the program says of itself (its `Info.plist`, which
`desktop/build.rs` puts into the program itself, there being no bundle
round it yet), not by the program file's name.

About, What's New and Contact Support each bring up a panel over the
rest (corners of 14, 20 of room round what's in it), closed by its button, by Escape and
by a press outside:

- **About Broidy**, 320 wide, everything centred: the mark, 64 across;
  "Broidy" (20 bold); "Version 0.1.0" (13, secondary); "Draw
  embroidery, see it sewn, and make the file your machine sews." (13);
  "© The Broidy authors. MIT License." (11.5, secondary); the thanks,
  "With thanks to ZigZag and the people who make it." (11.5,
  secondary; thanks alone, what's whose being in the credits); **Credits** and **GitHub**, quiet capsules
  side by side, which show the repository's `CREDITS.md` and the
  repository in the browser; and **OK**, in the accent. Enter closes it
  too.
- **What's New in Broidy**, 460 wide: "What's new in Broidy 0.1.0" (14
  semibold) and the notes of the release tagged with the version, read
  from the repository's releases off to the side ("Reading the release
  notes…" meanwhile): its headings in semibold, its points each after a
  dot and set in as deep as they're nested, the rest as paragraphs, as
  much as 320 tall and scrolling past that. Words longer than the panel
  is wide go on to the next line, a point's under where its words begin
  beside its dot: the panel stays 460 wide whatever the notes say. Where there are none to
  read (no such release, or the list can't be reached), "This version's
  changes are in its release notes." Under them, **All Release Notes**
  at the left, which shows the repository's releases in the browser,
  and **OK** at the right.
- **Contact Support**, 460 wide: "Contact Support" (14 semibold) and
  what happens to the message (13, secondary): it's posted as an issue
  on Broidy's page on GitHub, which opens in the browser with the
  message filled in, for the person to send, signed in there. Then
  "What it's about" and a rail of four (Bug, Feature request,
  Question, Something else); "Message" and a field of seven lines to
  write in, the keys on it as the panel comes up; "Goes with it: Broidy
  0.1.0 on macOS (aarch64)", what's added under the message (the app's
  version and the system it's on, nothing else); and **Cancel** and
  **Continue on GitHub**, the latter in the accent once there's a
  message. The issue is titled with what it's about and the message's
  first line.

In the window's own menu a row is 26 tall, its name 28 from the left
(13 regular), the check (`check`, 13) in the room before it, and its
keys at the right in the secondary color. The Mac's menu has the same
items, with its own checks. The zoom's items do nothing in the
gallery, which has no cloth.

The other menus are still to be set down.

Two more items stand at the head of the Mac's View menu that aren't
Broidy's: Show Tab Bar and Show All Tabs, which the system adds to any
app's View menu for its own tabs of windows. Broidy has one window and
tabs of its own, so they do nothing for it.

### Settings

What's set once for this computer, whatever the design: a window over
everything else (740 × 520, no taller than the app's window has room
for; corners of 14), brought up by Settings… (the Broidy menu on the
Mac, ⌘,; the foot of Edit on Windows and Linux, Ctrl+,) and by the gear
on the start screen. Everything is so as it's set: there's nothing to
confirm. **Done**, in the accent at the right of its foot (56 tall,
over a line), puts it away, and so do Escape and a press beside it.
Escape while a field is typed in leaves the field, and while a list is
open puts the list away.

Down its left (184 wide, a line after it), "Settings" (16 bold) and
its four parts, a row each (34 tall, corners of 8): its icon (16) and
its name (13.5 medium), in the accent on the accent wash while it's
the one showing. Beside them, the part's name (18 bold) over what it
has, 22 in from the sides, which scrolls where there's more than fits.
A setting is a row 38 tall, its name at the left (13 medium) and what
sets it at the right; a group of them has its name over it in small
capitals (11 semibold, secondary), a line between groups, and what
needs saying is said under its row (12, secondary).

- **General.**
  - **Language:** a box (230 wide) with a menu: Same as the Computer
    (to begin with), then each language the app speaks, called as it
    calls itself and in that order (Deutsch, English, Español,
    Français, Italiano, Nederlands, Polski, Português (Brasil),
    Türkçe and, since 0.4.1, Русский, 日本語, 简体中文, 한국어:
    thirteen, each of the last three in its own writing's font and
    offered only where the computer has one, "Type", §4). Chosen,
    everything is said in it at once, the Mac's menu
    bar too: the interface's words, the names of the shapes and of the
    designs to download, how so many of a thing are said (Polish has
    its three ways; Russian has three too, and says a number that ends
    in one, eleven apart, as it says one: 21 стежок, 22 стежка, 25
    стежков; Japanese, Korean and Chinese have the number where their
    counters want it: 12,480針, 파일 3개, 3 个文件) and how a number is
    written (12,480 and 2.5 in
    English; 12.480 and 2,5 in most of the others; a space in French,
    Polish and Russian for the thousands). A computer set to a language
    the app doesn't speak has it in English; one set to Chinese has
    简体中文 where it writes the simplified way (zh, zh-CN, zh-SG,
    zh-Hans wherever it is) and English where it writes the
    traditional one (zh-TW, zh-HK, zh-MO, zh-Hant wherever), which the
    app doesn't speak. The four of 0.4.1 go by `ru`, `ja`, `zh-Hans`
    and `ko` in the settings and where an extension is told the
    language; what follows a number that the app puts there itself
    (mm, min, MB) is in Latin letters in every language. What's set in
    small capitals
    is put in capitals as the language writes them (Turkish has the
    dot on the capital of its dotted i: MAKİNELERİM), and where a
    language's word is longer than the English one the room is the
    word's: the Agent panel's Install buttons are as wide as the word
    needs, and the letters before the Transform panel's fields have
    the room of the widest (Spanish says An and Al).
  - **Unit:** the unit sizes are shown in, as the foot has it
    (Millimeters (mm), Centimeters (cm), Inches (in), Points (pt),
    Pixels (px)). A unit whose name is what follows its numbers is
    named once (German's Zoll). A length typed with inches after it is
    taken in whichever language's way of saying them (in, pol, Zoll,
    pulg, po, cal, inç, 인치, 英寸, or the sign ″).
  - **Updates:** a switch, "Check for updates when Broidy opens", on
    to begin with: off, the app doesn't look for a newer version as
    it starts ("Versions and updates", below). Under it, since 0.4.0,
    "Download updates automatically", on to begin with: off, a newer
    version found isn't downloaded until Update is pressed, as before
    0.4.0. Under them "Version
    0.1.0" and **Check Now**, a quiet capsule: Check for Updates…,
    what it finds said over the window.
- **Appearance.**
  - **Theme:** a rail of three (260 wide): System (to begin with: as
    the computer is), Light, Dark.
  - **Interface size:** a rail of five (320 wide): 90%, 100%, 110%,
    125%, 150%. "Draws everything in the window larger or smaller.":
    the cloth with the rest, at once.
  - **On the cloth:** a switch each for Rulers, Needle Points, Jump
    Stitches, Realistic Thread, Sewing Order and Embroidery Area: what
    the eye in the foot and the View menu turn on and off that the app
    remembers, in their order. Any of the three turns one on and the
    others show it on.
  - **Thread** (since 0.4.0): the eye's Thickness, what it's at (the
    unit in use) and its slider, and its Light, where it's from under
    its name and the nine dots at the right; a change here is the
    eye's at once, and one there is here. Under them: "Only how thread
    is drawn on the cloth: what's sewn doesn't change."
- **Agent.**
  - **AI features:** a switch, on to begin with, and under it what
    off means ("Off, everything for AI agents is hidden, any at work
    stop, and none can connect. Your chats are kept."). Off, the part
    has the switch alone, and what Turn Off AI Features in the Agent
    panel does is done (§7), with nothing said over it; on again, it's
    all back.
  - **Agent panel's agent:** a box with a menu of the agents the panel
    can talk to (Codex, Claude Code, Antigravity), "None chosen" until
    one is: the one the Agent panel is set up for.
  - **MCP Server:** a switch, "Run when Broidy opens": the server's
    own switch (§7), on and off now too. Under it what the server is
    for, how it is (a dot in the state's color and Stopped, Running or
    why it couldn't start) and, while it runs, **Address**, the address
    an agent reaches it at (12, secondary, cut short where it's too
    long) with **Copy** ("Copied" for two seconds after). **Connect an
    Agent…**, a quiet capsule, shows the server's own window in place
    of this one: how each agent is given the address is that window's
    to say, and New Code is there alone.
- **Machines.**
  - **New designs are for:** a box (270 wide) with the machine's name,
    "Any machine" to begin with; pressed, the machines as the Document
    panel lists them (§7), the person's own first.
  - **Hoop:** under it, a box as wide with the size of the hoop new
    designs are in ("100 × 100 mm"): the machine's usual one, its
    first, until another is chosen, and for any machine the one a
    design has at first. Pressed, the sizes as the Document panel lists
    them (§7): that machine's own first, then, under a line, the sizes
    hoops usually come in but for those it has, the one chosen marked.
    There's none of a size of its own here: a machine of one's own,
    below, has the hoops one types. Another machine chosen, the hoop is
    that machine's usual one again; the machine deleted, new designs
    are for any machine in the hoop a design has at first. The app
    remembers the hoop with the machine, and a design that's open keeps
    the hoop it has. "A new design starts for this machine, in this
    hoop, with the machine's shortest stitch."
  - **My machines:** the person's own, a line each (34 tall): its name
    (13 medium) and after it, quietly, its first hoop and the file it
    reads ("130 × 180 mm · JEF"); at its right Duplicate (`copy`) and
    Delete (`trash-2`, in the error color), 28 each. "None yet. Make
    one, or copy one of the list to change it." while there are none.
    Under them **New Machine** (called My Machine, with the hoop of the
    design that's showing, writing DST) and **Copy a Listed Machine…**
    (the machines to choose from, and the one chosen copied with its
    hoops, its file and its shortest stitch, called by its name with
    "copy" after it): either is listed and picked at once. A line
    clicked is picked, on the accent wash, to change under the list;
    clicked again, it's put away. A machine deleted that new designs
    were for leaves them for any machine.
  - **The one picked**, under a line: **Name** (a field 270 wide; no
    longer than 60 letters, and never none); **Hoops**, a line each
    with its two sides (fields 74 wide, a × between, the unit after,
    in the unit sizes are shown in), and where there's more than one,
    Move Up (`arrow-up`, on all but the first) and Remove Hoop (`x`);
    **Add Hoop** (another as the last is; twelve at most), "The first
    is the one a new design starts in."; **File it reads**, a box with
    a menu: Not said, then every file the app exports; and **Shortest
    stitch**, a field in mm (0.1 to 2), "none" while it's empty. What's
    typed is the machine's as soon as it can be read; a field given the
    keys has all of it picked.

  A machine of the person's own is kept with the app's settings, not in
  the design: a design made for one keeps its hoop and its shortest
  stitch itself, and opened on a computer that hasn't the machine it's
  a design for any machine. Agents choose among the listed machines
  alone.

### First version

The desktop app starts with the File menu above, the work area and the
gallery, laid out as §7 says. In the work area a design is looked at, not yet
drawn: the wheel and the trackpad move the cloth, Ctrl+wheel and a pinch zoom
it, the middle button, Space held or the Hand tool drags it, Ctrl + / − step the zoom and
Ctrl+0 fits the hoop. The design is shown as thread, as shapes or as the
lines of its stitches (§8's Thread, Shapes and Stitch Lines views), chosen
in the bar, and the eye in the foot turns on and off the grid, the needle
points, the jump stitches, realistic thread and the objects' numbers in
the sewing order, and chooses the color and
the weave of the cloth it's previewed on. The player, beside the three
views, sews the design a stitch at a time in its bar under the cloth (§7),
played and paused with Space, taken a stitch back or on with the arrows
to the left and the right and a thread back or on with the arrows down
and up, and sewn faster and slower with plus and minus. The View menu has the zoom (with Ctrl+1 for the real size) and
the panels, each shown or closed there. A design's tab is dragged to
another place among the rest, and a plus after the last makes a new
design.

The tools draw, pick and change the design on the cloth as §7 says, each
set in its bar under the cloth; what Select has picked is copied, centred,
turned over, turned and deleted from its own, and reshaped by its nodes
with the Nodes tool.
The layers are in their panel down the side (§7): picked, checked,
hidden, locked, named, copied and deleted there, dragged to be sewn
earlier or later, listed the last sewn
first or as they're sewn, docked at either side or floating, each with
the sign of what's likely to go wrong
with it when the design is sewn; the sign for it all, in the foot,
opens the list. A picture to draw over is added there too, and is a
layer like the others in its row (picked, checked, hidden, locked,
named, copied, deleted, and laid over or under another picture), with
how strongly it shows where they have their thread; picked, it's moved,
resized and turned on the cloth, and the arrow's bar works on it.
How what's picked is sewn is in the Stitch panel (§7): its kind, what
there is to set of it, a pattern chosen for it from the gallery, a
line used as a shape's pattern, and the way a fill's rows run, set on
the cloth.
Words and how they're set are in the Lettering panel (§7), shown by the
Type tool: what they say, their font (from a list that's searched),
bold, italic and thread, the height of their capitals, the room between
their letters, one pair of them and their lines, how wide they're
stretched, where their lines line up, the line, arc or drawn path they
stand on, and the stitch they're sewn in; of the lettering picked, or
of the next words typed onto the cloth or added from the panel.
Where what's picked is and how large is in the Transform panel (§7):
the place of one of the nine points of its box and its width and
height, typed; an angle to turn it by; turned over, centred, sized to
the hoop and copied; and, of two shapes or more, the others they're
made into (united, one less another, where they overlap, divided,
trimmed, merged, cropped, their outlines).
What the whole design is made for is in the Document panel (§7): its
machine, from a list that's searched, its cloth, its hoop (the
machine's, a usual size, or one typed), whether overlaps are removed,
threads grouped, the order a cap's and the thread sewn over a fill, and
how narrow a satin may be.
The thread's dot chooses a thread from
the app's own colors, the person's and the makers' charts. Shapes are
added from the ones added lately and the usual ones, from the gallery of
them all (with the person's own, read from drawings and pictures) and
from the catalog, downloaded.

Not there yet, and set out part by part after this:

- of the tools: a pen's pressure (and the button that has it set a satin's
  width), their settings remembered between runs, going on with a pen
  line that's already drawn, and the keys that take a tool (but for the
  Hand's, H);
- asking before the app is quit with designs that aren't saved, on the
  Mac, from the Dock's Quit or as the Mac logs out, restarts or shuts
  down: those end the app with nothing asked. Its own Quit (⌘Q), the
  window's close button, and the window closed on Windows and Linux ask
  first (§7, since 0.3.16);
- of the layers' panel: Add (a photo, a file), and a reference picture
  stretched one way, or picked by a band drawn over the cloth;
- of the panels: a line between two at a side to give one more of it
  than the other, and a panel dragged to a side to dock it there;
- of the transform panel: its fields following what's turned on the
  cloth before it's let go (moved or resized, they do);
- of the stitch panel: Pressure sets width, a satin's, which waits for
  the pen's pressure;
- of Export Sizes: what's a shop's own, a listing's photo on white, the
  terms a design is sold under as a file in the archive, and a site's
  own file of the design's details;
- the other menus (Edit among them: undo and redo are keys and the
  bar's buttons), dropping a file on the window, the app's own icon on
  the Windows program's file, and file types of its own.

### Versions and updates

- The desktop app's version is the repository's, the one the engine has
  too (`Cargo.toml`'s, for the whole workspace): one number for them all.
  The foot says it in its right corner.
- A release is a release of the repository on GitHub tagged `v` and its
  version: `v0.2.0`. Pushing that tag has the Release workflow
  (`.github/workflows/release.yml`) build the app on the three systems
  and put its files on the release, which it makes as a draft, to
  be read over and published by hand:
  - `Broidy-<version>-macos.dmg`: a disk image named Broidy with
    **Broidy.app** beside a way to Applications, to drag it there; and
    `Broidy-<version>-macos.zip`, the same app zipped. The app is one
    program for both
    kinds of Mac, with the app's icon in the Mac's shape
    (`desktop/macos/Broidy.icns`, made from the icon by
    `desktop/macos/icon.swift`) and what the system is told of it
    (`desktop/macos/Bundle.plist`: its name, `app.broidy.desktop`,
    macOS 11 at least). It's signed with a Developer ID certificate and
    checked by Apple (notarized), and the disk image as the app is, so
    that a Mac opens it without asking,
    where the repository's secrets hold the certificate and what Apple
    is asked with (the workflow's first lines name them); without them
    it's signed by no one, and the Mac asks before it opens it the first
    time.
  - `Broidy-<version>-windows-x64-setup.exe`: the installer
    (`desktop/windows/installer.iss`, made by Inno Setup), in the nine
    languages the app spoke before 0.4.1 (not in the four added then:
    it's in English to someone whose Windows is in one of them). It
    puts Broidy among the programs of the
    one who runs it, with no administrator asked for, or of everyone
    where that's chosen; a way to it in the Start menu and, where it's
    ticked, on the desktop, with the app's icon
    (`desktop/windows/Broidy.ico`, made from the icon by
    `desktop/windows/icon.swift`: the whole of its square with the
    corners rounded off, 0.225 of its side, which is how the app's
    window has it on Windows too, in the taskbar, on its title bar and
    among the windows to go to); and it's taken out again from
    Windows' list of installed apps. Run with `/RELAUNCH=1` it starts
    Broidy once it's done, which is how the app runs it to update
    itself. The workflow installs it, runs it again over that as the
    app does, and takes it out again, without its windows, before it
    keeps it. And
    `Broidy-<version>-windows-x64.zip`: **Broidy.exe**, which needs
    nothing installed beside it. Neither is signed.

    For the Microsoft Store the workflow makes a package too,
    `Broidy-<version>-windows-x64-store.msix` (what it says of the app
    is `desktop/windows/store/AppxManifest.xml`, with the pictures
    beside it; the Windows SDK's makeappx packs it): **Broidy.exe** as a
    program of the desktop's own (full trust), its licenses, the icon
    for the Start menu, the taskbar and the store (its corners rounded
    off as the installed app's are), and the nine languages there were
    before 0.4.1 (the four added then aren't named in it). It isn't
    put on the release: it's kept with the run (the artifact
    `store-Windows`) to be handed to the store in Partner Center, which
    signs it. The store takes no version that starts with 0, so the
    package's first number is one more than the app's: 0.2.0 is 1.2.0.0
    there.
  - `broidy-<version>-linux-x86_64.tar.gz`: `broidy`, its icon, its
    desktop entry (`desktop/linux/broidy.desktop`) and a page on having
    it among the applications.

  Each has the licenses of what the app includes. `desktop/package.sh`
  makes the file on the system it's run on.
- As it starts, once, off to the side so the window never waits, the app
  (unless Settings › General has that switched off) reads GitHub's list of the repository's releases and finds the newest
  that's out (not a draft, nor a pre-release, nor one whose version isn't
  three numbers), by its numbers: 1.0.10 is after 1.0.9.
  Where that's newer than the version it is, **Update** is in the bar
  (§7), and, since 0.4.0, **Relaunch to Update** in its place once it's
  downloaded (below). Where there's none, or the list can't be reached
  or read, nothing is said.
- **A newer version is downloaded by itself** (since 0.4.0, the user's
  item 75; `Updates::tend` in `desktop/src/update.rs`), as the app is
  used, on a thread of its own so the window never waits, unless
  Settings › General's "Download updates automatically" is off; never
  for the Microsoft Store's copy, nor for one whose Update shows the
  release's page (see below), nor where the release has no file for
  this copy. It goes where Update
  downloads (`broidy-update` in the system's temporary folder): into a
  file of its name with `.part` after it, given its name once its size
  and its check sum (SHA-256) are what GitHub's list says, and then
  looked into as it would be to put it in place (the Mac's app unpacked
  beside the folder and its signature checked, then taken away; the
  Windows zip has to hold `Broidy.exe`, the Linux file `broidy`).
  - A download that fails, or doesn't check out, is taken away, nothing
    put anywhere, and tried again an hour after, or as soon as the newer
    version is found again (Check for Updates…); meanwhile the bar has
    Update, which downloads it as before.
  - A download cut short (the app closed, the connection lost) isn't
    gone on with: it's begun again from the start, over the `.part`
    file. A file downloaded by an earlier run that still checks out is
    taken as it is.
  - What else is in the folder (another version's file, what's left of
    one) is taken away as a download begins; the whole folder once
    there's nothing newer, and once the version it was for has started
    (or been put back); and the file put in place, as soon as it is
    (the installer, run from there, once there's nothing newer).
  - Switched off while it's downloading, it's given up.
  - A version put in place before that didn't start (below) isn't
    downloaded by itself again; Update, pressed, still does.

  Once it's ready, **Relaunch to Update** is in the bars in Update's
  place, the same capsule in the accent, saying to hover "Broidy 0.4.0
  is ready. Your designs open again as they are."; Check for Updates…
  offers it in Update's place too. Pressed, it does what Update does
  with the file that's there (Update, pressed while it's downloading,
  takes that download over and shows how far it is).
- **Update installs the new version itself** (`desktop/src/install.rs`):
  it downloads the release's file for the copy of the app it is, checks
  it, puts it where this copy is, starts the new version and closes.
  How, by where the program is:
  - a Mac's **Broidy.app**, in a folder that can be written in
    (Applications, for one who administers the Mac): the release's
    `-macos.zip` is unpacked beside it; the app in it has to be signed
    with nothing changed since, and by the team that signed this one
    where a team did; it takes this one's place, and it's opened once
    this one has closed;
  - Windows, put there by the installer (its `unins000.exe` is beside
    the program): the release's `-setup.exe` is run with `/SILENT
    /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1`: its progress alone shows,
    nothing's asked, and it starts Broidy once it's done. (Installed
    for everyone, Windows asks for an administrator, as it did.)
  - Windows, **Broidy.exe** from the zip: the one in the release's
    `-windows-x64.zip` takes its place; the one before stays beside it
    as `Broidy.exe.old` while it's still running, and is taken away as
    the new one starts (since 0.4.0, once the new one has said it
    started: see below);
  - Linux, `broidy` from the `.tar.gz`: the one in the release's file
    takes its place (since 0.4.0 the one before kept beside it as
    `broidy.old` until the new one has said it started);
  - the Microsoft Store's copy (under `WindowsApps`): the store updates
    it. It doesn't look for releases as it starts, has no Update in its
    bars, and its Check for Updates… shows the store's own Downloads
    and updates;
  - anywhere else (run as it's built, opened straight from the disk
    image or from where it was downloaded, in a folder that can't be
    written in, or a release without the file): Update shows the
    release's page in the browser, to get the file there.

  The file is downloaded only from the repository's releases, into the
  system's temporary folder, and has to be the size, and have the check
  sum (SHA-256), GitHub's list says; anything else is put nowhere. Where
  any of it fails this copy is as it was.

  What it shows, in the panel things are told in (380 wide):
  - a design with changes not saved: "Save your designs first", "Not
    saved yet: Rose, Untitled. Save or close them, then press Update
    again.", OK; nothing's downloaded, as the app closes at the end.
    Since 0.4.0 that's only a pattern's drawing whose changes aren't
    kept, or any design where the settings are kept nowhere: the others
    are kept for the newer version to open (below);
  - while it downloads: "Updating to Broidy 0.2.0", "Downloading: 12.4
    of 31 MB" over a bar that fills in the accent, with Cancel, which
    gives it up with nothing changed; then "Installing…";
  - where it couldn't: "Couldn't update Broidy" with why ("The new
    version couldn't be downloaded. Check the connection and try
    again.", "What was downloaded isn't the file the release has.
    Nothing was changed.", "The new version isn't signed as this one
    is. Nothing was changed.", or "The new version couldn't be put in
    this one's place: " and what the system said, or, since 0.4.0,
    "Your designs couldn't be kept for the new version: " and why,
    "Nothing was changed."), OK and **Release
    Page**, which shows the release's page.
- **The designs open are kept for the newer version** (since 0.4.0;
  `desktop/src/relaunch.rs`). As the app closes for it, every design
  open, saved or not, is kept as it is (what's being placed or typed in
  it ended first, as Save does), but a pattern's drawing and the new
  design that's there for there to be one, untouched. They're kept in
  the app's own folder, beside the settings, in `update/designs` (on
  the Mac `~/Library/Application Support/Broidy/update/designs`, on
  Windows under `%APPDATA%\Broidy`, on Linux under `~/.config/broidy`),
  never in a design's own file: each as Save writes a design, an SVG,
  by its place among the tabs (`0.svg`, `1.svg`…), with what its changes
  are set against beside it where it has any not saved (`0-saved.svg`),
  and the list last (`designs.json`: its name, its file, the folder it
  came from, whether it's a new design not yet named, whether it was
  saved, and which tab was showing). The newer version opens them in
  their tabs in place of the new design it starts with, in the work
  area, the one that was showing showing: a design with changes not
  saved still unsaved (with its dot, asked about as the app closes),
  its file still its file, so Save writes there. One that can't be read
  back is passed over. The folder is taken away once the version that
  opened them has started; where the newer one didn't start, the one
  put back opens them instead. What isn't kept: the changes to go back
  over (Undo starts afresh), what was picked, the view. Where they
  can't all be kept nothing is, the version before is put back, and
  that's said (above).
- **The version before is kept until the newer one has started** (since
  0.4.0; `install::place`, `install::watching`, `install::settle`):
  - a Mac's Broidy.app is moved into `.broidy-before` beside it (in
    Applications: `/Applications/.broidy-before/Broidy.app`) and the
    newer one put in its place;
  - Windows' `Broidy.exe` from the zip stays beside it as
    `Broidy.exe.old`, and Linux's `broidy` as `broidy.old`;
  - Windows, put there by the installer: the installer writes the new
    version over the old, its uninstaller, its Start menu entries and
    what Windows lists of it, and keeps nothing to go back to; nothing
    there can be put back safely, so that's as it was: the installer
    starts the newer version, and nothing watches it.

  The newer version is then started watched: the version before, run
  from where it's kept with `--broidy-watch-update` and the folder of
  marks (`update` in the app's own folder), waits for this one to have
  closed, starts the newer one, and waits up to a minute for it to say
  it started, which it does as its window is first drawn. The version
  before leaves a mark, `waiting`, with the newer version's number in
  it; the newer one says it started by taking it away, and the one
  watching gives up by renaming it `given-up`: whichever does it first
  has it, so the two can't both. Said in time, the version before is
  taken away (on Windows, where the program is still running a moment,
  tried again for ten seconds, and otherwise as the app next starts).
  Not said in a minute, or the newer one ended before it said it, it's
  stopped, put aside and taken away, the version before put back in
  its place and started, the designs open again as they were; it says
  once, in the panel things are told in, "Broidy 0.4.0 didn't start",
  "This version was put back, with your designs as they were.", OK;
  and that version isn't downloaded by itself again. A newer version
  that says it started after it was given up on closes at once, with
  nothing asked. Where the version before can't be started to watch,
  the newer one isn't started at all: the version before is put back
  there and then, the app stays open with the designs as they are, and
  says it couldn't update; where the newer one can't be started, it's
  as where it didn't start.
- **Check for Updates…** (the Broidy menu on the Mac, under About; the
  Help menu on Windows and Linux) looks again, now, and says what it
  finds whatever it is, in the panel things are told in (380 wide):
  - while it looks: "Checking for updates…", with Cancel;
  - none newer: "Broidy is up to date", "Version 0.1.0 is the newest
    there is.", OK;
  - a newer one: "Broidy 0.2.0 is available", "You have version
    0.1.0.", with Not now and, in the accent, Update, which installs
    it as the bars' Update does; the bars have Update from then on too;
  - the list not reached, or not GitHub's list: "Couldn't check for
    updates", "The releases couldn't be reached. Check the connection
    and try again.", OK. A newer version found before stays offered.

  Enter is the button in the accent; Escape, or a press outside, puts
  it away.

### Files

- On the desktop the design's file is an SVG that holds the whole design (the
  engine's `io::design_to_svg` and `io::design_from_svg`).
- It's saved with **Save** and **Save as**, not by itself; the file's name
  shows in the window's title. A file is written whole or not at all:
  beside where it goes, and moved over what was there once it's all on
  the disk, so what was saved before is there until the new one is.
  The settings and the Agent panel's conversations are kept the same
  way, and so is every file Export writes, the archive of all formats
  too: a file handed to a machine is never one left cut short.
- A file that's slow to come (one kept somewhere else, as on a cloud
  drive, and fetched when it's read) doesn't hold the window up: it's
  read apart from the window. One that's on the computer opens as it's
  asked for; one that hasn't come within a fifth of a second is said to
  be on its way in a panel over the window, as what there is to tell
  is: "Opening “name”…" over "The file is slow to come: it may be kept
  somewhere else, and on its way to this computer." in secondary, and
  **Cancel** (Escape too), which gives it up: it isn't opened when it
  comes. It opens in its tab when it's there, or is said not to have
  opened. In the gallery, a folder whose files are slow to be told
  apart says "Reading the folder…" under the capybara, where it would
  say there's nothing there, with no count of files in the bar, and
  shows them when they're known. A file an agent asks to open is read
  on the server's side, not the window's.
- Machine files (PES, DST and the others) are opened and exported.
- The system's dialogs for files (Open, Save as, Import…, Export's
  folder and Export All Formats…' archive, Send to Machine's Add
  Files…, Print Template's Save PDF…, a lesson's video, Reference
  Image…, a picture attached in the Agent panel, Add a shape, Import
  Color Table…, Add Extension…, a pattern's Import SVG…) are the
  window's own on Windows and Linux (since 0.4.1): each opens in front
  of Broidy's window and goes with it, and the window waits until it's
  closed, as a program's dialogs do. Before, on Windows each was a
  window of its own, which could open behind Broidy's or on another
  screen, had a button of its own in the taskbar, and left Broidy's
  window to be used while it was open. On Linux the window is handed to
  the system's portal for files (on X11 by its number; on Wayland where
  the compositor lets a window be named to another program); where
  there's no portal, or the compositor doesn't, the dialog is as it
  was. What each offers, where it starts and the name it suggests are
  as they were. On a Mac each is still the panel in front of the app,
  which keeps the app waiting, and not a sheet on the window. Every one
  is made in one place, `desktop/src/dialog.rs`.
- **Export** (File › Export…, the bar's button beside Save, and the
  start screen's beside Gallery) writes a design out as files, as the
  iPad's Export sheet does: the one that's showing, or the one picked on
  the start screen.
  Its window is a panel in the middle, 520 wide: "Export", with the
  design's name after it in secondary (cut short where it doesn't
  fit), and the round grey close; then the kinds of file, tiles four to a row and 10 apart,
  74 tall with corners of 14, each with its files' endings in code
  (".dst", ".exp + .inf") over whose it is or what it is in Small,
  secondary. MACHINE FILE has its eight in two rows; under them, side by
  side in one row, each name over its own tiles: IMAGE, ARTWORK, and
  PRODUCTION WORKSHEET over its two (the iPad's sheet has no worksheet,
  and stacks the rest):

  | Tile | Under it | Files |
  |---|---|---|
  | .dst | Tajima · universal | `Name.dst` |
  | .exp | Melco | `Name.exp` |
  | .exp + .inf | Bernina EXP | `Name.exp` and `Name.inf`, the thread colors a BERNINA reads beside it |
  | .pes | Brother · Baby Lock | `Name.pes` |
| .pec | Brother · older | `Name.pec` |
  | .jef | Janome · Elna | `Name.jef` |
  | .vp3 | Husqvarna · Pfaff | `Name.vp3` |
| .pen | Brother Skitch | `Name.pen` |
  | .png | Transparent preview, or Preview on its fabric | `Name.png` |
  | .svg | Broidy design | `Name.svg`, the design as Save keeps it |
  | .html | Web page | `Name-worksheet.html`, the production worksheet as a page a browser opens and prints |
  | .pdf | PDF document | `Name-worksheet.pdf`, the same worksheet ready to print as it is |

  A press chooses a tile, another leaves it; any number are chosen at
  once. A chosen tile is on `accent-wash-soft` with the accent 2 round it
  and a white check on an accent dot in its top right corner; the others
  are on the quiet fill. A DST is chosen until another choice is made, and
  the choice is remembered (`export_formats` in the settings, by the
  iPad's keys).
- Under the tiles: a folder on an accent dot, "Destination" with "Choose
  the folder when exporting" under it; 10 under that row, at the
  window's right, two quiet capsules 8 apart, **Export Sizes…** and
  **Export All Formats…** (both below; a row of their own since 0.3.9,
  as the two don't fit after the words in every language); a solid accent button as wide as
  the window, "Export 3 files" (a BERNINA's pair counts two); and under
  it, in Small, "Your selection is remembered.", or "Nothing drawn yet."
  where the design sews nothing. The button waits (35%) while no kind is
  chosen or nothing is sewn. Enter presses it; Escape, the close or a
  press outside puts the window away.
- The button asks for a folder with the system's dialog, which starts in
  the folder of the design's file, and writes each file there by the
  design's name (without what a file's name can't have; "Untitled" where
  it has none). Where the folder has files of those names already it asks
  first, in the panel things are asked in: "Replace 3 files?", with
  "“Folder” already has Rose.dst, Rose.exp, Rose.png." under it, Cancel
  and Replace in the accent (Enter replaces; Escape, or a press outside,
  cancels, back to the window). Written, the window is put away. With no
  folder chosen it stays. Where a file couldn't be written, "The design
  couldn't be exported" says why.
- A machine's file that can't hold the design isn't written, where it
  would be written wrong: one with more threads than the file lists, a
  stop counting as one more (256 for a PES or a PEC, 255 for a VP3; the
  engine's `Format::most_threads`), or, for a PES, in more stretches of
  stitches and moves between them than it lists (65,535; a PEC holds
  it). The other files chosen are written, and "Some files weren't
  exported" says each one left out, with why: "Rose.pes: the design has
  260 threads (a stop counts as one more), and this kind of file holds
  256 at most.", OK. With none written, the same lines are under "The
  design couldn't be exported". (A stretch of more than 65,535 stitches
  with no move in it is written whole in a PES, over as many of its
  sections as it takes.)
- A VP3 names each thread in its block: a thread that's a spool (one
  chosen from a maker's chart, or opened as one) is written there with
  its number, name and chart, in the three texts a Husqvarna Viking or
  Pfaff machine's software reads as the thread's catalog number,
  description and maker, so the file opened again, here or by an agent,
  is in the same spools (since 0.3.16; before, every thread was written
  by its color's code alone, and came back a color). A thread of no
  spool is written as before, no number, its color's code ("#c81e28"),
  no maker; a spool with no name has its color's code for one; and a
  design with no spools is written byte for byte as before. It's the
  same in Export All Formats…, Export Sizes…, Send to Machine and an
  agent's `export`. A PES is still written as version 1, which lists no
  threads, as Brother's machines have always been sent it: its threads
  are the nearest of Brother's chart there, and a spool isn't written.
  The chart a PES or a PEC numbers has 64 entries, and the last three
  are no threads: they're the marks a Brother machine names a step of
  an appliqué by (its material, its position, the appliqué itself),
  shown in an orange, a cream and a pale pink. A thread is written as
  the nearest of the 61 that are threads, however near one of those
  three its color is (since 0.4.0; before, a thread of that orange,
  cream or pale pink, or near one, was written as the mark, and the
  machine would name an appliqué's step where there was none), and
  Brother's chart in the thread picker and on the worksheet has the 61
  (before, the three were there as "Orange", "Cream Yellow" and
  "Applique", with no number). A file that has one of the three opens
  as before, the block in its mark's color; exported again it's a
  thread like any other, so the mark isn't kept. Files written before
  aren't changed: one exported earlier with such a color has the mark
  until it's exported again.
- The **production worksheet** is the engine's (`io::worksheet`,
  `io::worksheet_pdf`): the design's name, its size, hoop, stitches,
  threads, cuts, thread length and time, a picture of the stitches, and
  a row for each thread in the order they go on, with a box to tick, its
  color, what it's called, and what it sews. Its threads are named from
  the maker's chart last browsed in the thread picker (by their colors
  alone where that was Basic or a table of one's own; one the design
  names is called what it's named there); its time is at the speed the
  foot reckons it at; and its paper is A4, or Letter where sizes are
  shown in inches. Its words are English. The PDF is set in Helvetica,
  which every reader has: a letter outside western Europe's alphabets is
  a question mark there (the page has them all).
- **Export All Formats…** writes everything at once, whatever's chosen,
  as one zip archive: the system's dialog asks where to keep it, starting
  in the folder of the design's file and offering `Name.zip` (and asks
  itself before one is replaced). In it (the engine's `io::bundle`),
  named for the design in plain letters: PES, DST, EXP with its INF, JEF,
  VP3 and PEC; the worksheet as a page and as a PDF; a picture of the
  stitches (SVG); and `README.txt`, which says whose machines read which
  file and lists the threads in order. A format that can't hold the
  design (above) is left out of the archive, the others are there, and
  `README.txt` says which and why, under "Left out, as the design
  doesn't fit them". Kept, the window is put away;
  with nowhere chosen it stays; where it couldn't be written, "The
  design couldn't be exported" says why. The capsule waits (35%) while
  nothing is sewn, and says what it makes to a pointer over it.
- **Export Sizes…** hands the design over in several sizes at once, to
  give or to sell: for each hoop chosen, the design as large as goes in
  it, its stitches worked out again for that size (the engine's
  `io::sizes`): none is another stretched, so a line's stitches stay as
  long as they were set and a fill as close, and there are more of them
  the larger it is. The design that's open isn't changed.
  - Its panel opens over Export's window, as wide and made the same way:
    "Export Sizes", the design's name, the round grey close; HOOP over
    the sizes hoops come in (`Hoop::SIZES`, ten), tiles four to a row
    like the kinds of file, each its size in the unit sizes are shown in
    (13 semibold) over what it's sold as in the other measure
    ("100 × 100 mm" over "4 × 4 in"; "5.51 × 7.87 in" where it isn't
    sold by its inches; in inches, the other way round). A press chooses
    one, another leaves it. 100 × 100, 130 × 180 and 160 × 260 mm (the
    4x4, 5x7 and 6x10 most designs are sold in) are chosen until another
    choice is made, and the choice is remembered (`export_sizes` in the
    settings).
  - Under the tiles, a row for each hoop chosen, smallest first (scrolled
    past 230): its size in semibold over, in secondary, what the design
    comes to in it: "120.6 × 176 mm · 251% · 6,431 stitches" (how large
    the stitches are, how many times what was drawn, how many stitches),
    and "Across the hoop" after them where it lies across. At the row's
    end, "No issues", or "3 issues" in the color of the worst; and under
    the row the first three, each what it is and the layer it's about, in
    its color, with "+ 2" for the rest. They're that size's alone: what's
    too narrow at 4x4 may be fine at 6x10. "Working out…" stands for a
    size that isn't worked out yet (each is, one at a time, off to one
    side, so the window isn't held up).
  - The design is made to fit by its stitches, with 2 mm between them
    and the hoop's edge at each side, upright in the hoop or across it,
    whichever way it's larger (a wide design in a 130 × 180 hoop lies
    across, and whoever sews it turns the design or the hoop a quarter).
  - A solid accent button as wide as the panel, "Export 3 sizes", which
    waits (35%) until every size chosen is worked out, and while none is
    chosen or nothing is sewn; under it, in Small, "One .zip, with a
    folder for each size." (or "Nothing drawn yet."). Enter presses it;
    Escape, the close or a press outside puts the panel away, back to
    Export's window.
  - The button asks where to keep the archive with the system's dialog,
    as Export All Formats does, offering `Name-sizes.zip`. In it:
    `README.txt`, which lists the sizes (each folder, how large, for
    which hoop, whether across it, its stitches, threads and cuts); and a
    folder for each size, `4x4_100x100mm`, `5x7_130x180mm`, or by its mm
    alone where it isn't sold by its inches (`70x70mm`), holding what
    Export All Formats writes of that size, named for the design and the
    size (`Rose-4x4.pes`), and its picture as a PNG (as the .png tile
    writes it). Kept, the panel and Export's window are put away; with
    nowhere chosen they stay.
  - An agent has the same over the MCP server: `export` to a `.zip` with
    `hoops` ([[100, 100], [130, 180]]), which answers with each size's
    measures and issues.
  - What's a shop's own isn't there (a listing's photo, the terms a
    design is sold under, a site's own file of details): see "Not there
    yet".
- The picture is 20 pixels a mm, 4096 a side at the most, with 2 mm round
  the stitches and nothing behind them; a design previewed on a fabric
  has that fabric behind its picture, in the cloth's color and at its true
  size, laid as it is on the cloth, with 6 mm round the stitches.
- A picture (PNG, JPEG, BMP, GIF) is opened into the Picture window, and
  placed from it as a photo, or as shapes, in a new design. Open…'s dialog offers
  "Embroidery files and pictures" first, then Broidy designs, Machine
  files and Pictures each alone.
- The iPad app keeps its designs in its own library as JSON, saved by itself;
  the desktop doesn't follow that.

### Sending to a machine

- **Send to Machine** sends designs to an embroidery machine from the
  app: over the network, to a machine with Brother's Wireless LAN (Baby
  Lock's too), as Brother's Design Database Transfer does; or onto a USB
  drive, a stick to carry to the machine or a machine that shows as a
  drive on its cable. It's a window over the app (560 wide, corners 14,
  20 round its contents), opened by **Send** in the work area's bar and
  on the start screen, and by File › Send to Machine…; its close
  button, Escape or a click outside it puts it away.
- **Machine** and **File**, side by side under their headings: the
  machine the designs are for, in a box that opens the list of machines
  (as the Document panel's does), and the kind of file they're sent as,
  in a box that opens the kinds the app writes. The machine is the one
  new designs are made for in Settings › Machines, and the file the one
  it reads (`.pes` for any machine); another machine chosen brings its
  own file, and the file can be chosen apart from it.
- **Send to**: the places there are, each a row 44 tall with how
  designs get there as a picture (`wifi`, `usb`), its name in 13
  semibold and under it, in secondary, what's known of it: "Wi-Fi ·
  192.168.0.23 · 160 × 260 mm · 4.2 MB free" (the address, what the
  machine says it sews and what's free of its memory), "USB drive ·
  7.2 GB free", or "Machine on its USB cable" (a drive whose device
  says it's Brother's or Baby Lock's). The one chosen is on the
  accent's wash with the accent round it. One place alone is chosen by
  itself; so is the machine sent to last, whose address is remembered
  and asked first. A drive has **Eject** at its right: the system lets
  go of it, and "NAME can be unplugged now." is said, or why it
  couldn't be. With no drive plugged in, a row says so where one would
  be, so that the way onto a drive is always there to see: the same
  shape with a line round it and nothing behind, `usb`, "USB drive" and
  under it "None plugged in: plug one in to send to it.", all in
  secondary; it isn't to be pressed.
  - A drive plugged in or pulled out while the window is up is seen by
    itself, within a second, with no Refresh: the window keeps watch on
    what the system has mounted (the names under `/Volumes`, the
    letters there's a drive at, `/proc/mounts`), and lists the drives
    again when that changes, and once more a second later, a drive just
    plugged in not always being ready to say what it is. One plugged in
    with nowhere else to send is chosen by itself; one pulled out isn't
    the place chosen any more.
  - The window looks as it opens, and again by **Refresh** (`refresh-cw`,
    at the heading's right, a spinner before it while it looks): the
    drives plugged in; and the machines, which don't announce
    themselves, by asking each address of the computer's own network
    (its first three numbers, 1 to 254) what it is. "Looking for
    machines on the network…" is said meanwhile, where the machines
    are listed, and with none found, what to do: "No machine found on
    the network. Turn on the machine's wireless LAN, on the same network
    as this computer, and press Refresh, or type its address."
  - Under the places, a field for a **machine's address**, with
    **Connect**: for a machine on another network, or one the looking
    missed. One that answers there is listed and chosen, and asked
    there again each time it's looked; none, and "No machine answered
    at 10.0.0.7." is said, with what the network said of it in
    brackets where it said anything.
  - On a Mac the system asks once whether Broidy may find devices on
    the local network (`NSLocalNetworkUsageDescription`): without it no
    machine is found, and the drives still are.
- **Designs**: the list of what's sent, several at once. It starts with
  the design Send was pressed for; **Add** opens a menu of the files
  opened lately that aren't in it, and **Add Files…**, the system's
  dialog for designs and machines' files, as many as are picked. A row
  (44 tall, a line under it) has the design's name, under it its size
  and stitches ("48 × 70.1 mm · 1,128 stitches"), at its right what
  came of it, and a cross that takes it off the list. In red under its
  name instead: why a file couldn't be read; "Nothing drawn yet"; that
  it's larger than the machine sews, with that size (by what the
  machine on the network says, or else by the hoops of the machine
  chosen: it's still sent, the machine having the last word); or why
  it wasn't sent. A machine's file that ends before it should (see File
  › Open) says so after its size and stitches, all of the line in the
  warning's amber: "48 × 44.2 mm · 561 stitches · The file ends early:
  stitches may be missing.", the whole of it on hover; it's sent as far
  as it was read, written anew to end as a machine's file does, never
  the file cut short as it is (since 0.3.16; before, some couldn't be
  read, and the rest were listed and sent as they were, without a
  word). The list shows four and scrolls for more.
- The button, as wide as the window, solid accent: **Send 3 designs**,
  those read and not yet sent; it waits (35%) while there's none, no
  place is chosen, or they're being sent. Enter presses it. They go one
  after another, apart from the window: each is written as the kind of
  file chosen, named after the design in plain letters (a machine's
  file that's that kind already goes as it was read), and its row says
  "Sending…", then in green "Sent as 32769.PES" (the name the machine
  gave it) or "Sent as Rose.pes" (its name on the drive, never over a
  file that's there: `Rose-2.pes`). While they go the button is
  **Cancel**, which stops after the one on its way. Under the button, a
  line says what's missing ("Choose where to send."), or what's next
  once they're sent: on the machine they're with the patterns received
  over the wireless network; a drive is to be ejected before it's
  unplugged. Another place chosen, and they're all to be sent again,
  there.
- What stops a design going to a machine is said under its name: the
  machine isn't taking designs over the network (to be turned on in its
  wireless LAN settings); the file is larger than it takes, or than
  what's free of its memory, with both sizes; it doesn't read that kind
  of file over the network (it reads PES, PHC, PHX, DST and PEN); it
  didn't answer, with what the network said; it refused the file, with
  the number it answered. A machine that isn't there, or isn't taking
  designs, isn't asked for each of the rest. Nothing is ever deleted
  from a machine or a drive.
- How a machine is spoken to is in `desktop/src/wifi.rs`, from the
  public write-ups of Design Database Transfer's protocol named in
  CREDITS.md: HTTPS on port 443 with the machine's own certificate,
  through the system's `curl`; `GET /info` (its name, field and largest
  file), and `POST /sewing/sewing.cgi` (its memory, then the design),
  written in the two ways the write-ups record, the newer first. The
  drives are in `desktop/src/drives.rs`: `diskutil` on a Mac,
  PowerShell on Windows, `/proc/mounts` and `udisksctl` on Linux.
- What's been tried: sending over the network, on a real machine, a
  Brother Innov-is NV880E (firmware 1.73, from a Mac, 2026-12-13): it
  was found on the network, said what it is (a field of 160 × 260 mm,
  files of 3 MB at most, 4 MB of memory), took a design and named it
  `32769.PES`, asked the newer of the two ways, over TLS 1.2. The other
  machines with Wireless LAN speak the same way and weren't tried one
  by one. And all of it against a machine made up in the tests, which
  answers as the write-ups say, and drives that are folders. Not yet: a
  real drive on any system, and anything of it on Windows and Linux.

### Printing a placement template

- **Print Template** (since 0.3.15, asked by the user 2026-12-16) makes
  a design's placement template: one sheet to print at actual size, cut
  out and lay on the cloth, to put the hoop where the design is to be
  sewn. It's opened by File › Print › Template… (since 0.3.16, the
  user's item 37; before, by File › Print Template…, the item Print's
  submenu took the place of), in the window's own menu bar and in the
  system's, and by nothing else: the top bar has no button for it, by
  the user's word (one beside Clean view was asked for first, and then
  taken back: "so no menu File mesmo"), and its right end is as it
  was. The item waits where no design is showing, and where the one
  that is sews nothing.
- **The sheet** has the design as large as it sews, a millimetre of
  cloth a millimetre of paper; a line round it in dashes, to cut along;
  a cross through the design's middle, one line across and one down,
  each 5 mm past the line round it at both ends, to lay on the marks
  drawn on the cloth; and two rulers, marked in millimetres with a
  number each ten, one along the top as long as the design is wide and
  one down the left as long as it's tall, each beginning level with the
  design's edge. A printer that fits a page to its paper prints it
  smaller: a real ruler held against the printed ones says so. Over
  it all, the design's name and, under the name, its size and the line
  round it ("Design 48 × 70.1 mm · Contour 2 mm from the stitches");
  at the foot, that it's to be printed at actual size. The design sits
  up against the rulers, at the page's top left, so that what's cut
  away is one corner of the paper. The sheet's own words are in
  English in every language, as the worksheet's are.
- **Only what can be cut has a line** (since 0.3.16, the user's item 34):
  with Contour, the outside of each piece of the design's contour,
  pieces apart each with their own. A hole in a piece, the middle of a
  ring or of an O, has no line: the sheet is laid on the cloth whole,
  the cross often meets in that hole, and cut away it would be gone. Nor
  has a piece inside a hole, the dot in the ring or what's in the O:
  it's on paper that's kept, and a line round it could only be cut by
  cutting the paper that holds it. However deep they go, a ring in a
  ring with a dot in that, the line is the outside alone. The design
  itself is drawn whole, hole and dot as they are, in color and in
  black alone. Rectangle is one line, as it was.
- The paper is upright where the design fits it so, with its line, the
  cross and both rulers, 10 mm clear of the paper's edge; on its side
  where it doesn't; with one ruler alone where it fits neither way
  with both (the one that had no room goes: the one along the top for
  a design too tall, the one down the left for one too wide); and
  where it still doesn't fit there's no sheet on one page, which is
  said. It's never made smaller: a design that fills a 160 × 260 mm
  hoop doesn't fit A4 or Letter at any margin, and since 0.3.16 is
  printed on two pages instead, where that's asked for (below).
- **What would fit is said** (since 0.3.16, the user's item 34), the
  engine working it out (`io::template::Instead`) by laying the sheet
  out again, the line round the design with it, at narrower margins:
  first a narrower margin on the paper chosen, the widest that fits in
  the margin's own steps of half a millimetre ("It fits with a margin
  of 11 mm."), the paper in the printer coming before another; where
  no margin, not even none, lets it fit that paper, the other one, A4
  or Letter, at the margin chosen ("It fits on Letter.") or at the
  widest narrower one that fits it ("It fits on Letter with a margin of
  1 mm."); and where neither paper takes it at any margin, that ("It's
  larger than A4 and Letter at any margin."), and, since 0.3.16 (the
  user's item 24), how many pages of the paper chosen it takes at the
  margin chosen ("It takes 4 pages of A4."), with nothing offered in its
  place only where that's more than a hundred. One page comes first,
  being easier: several are offered only where no margin on either
  paper will do. A margin found is one that fits: wider by a step, it
  doesn't. It's worked out only where the sheet doesn't fit, a few
  times over halving the steps, each margin's line once for both
  papers.
- **On several pages** (since 0.3.16, the user's item 24: "coloque
  outro agente para fazer o 24."): a design larger than either paper at
  any margin is laid out whole, as it will be once the pages are taped
  together, the design, its line, the cross and both rulers as on one
  page, with no words at its foot; and printed a part on each page of a
  grid of them (`io::template::Tiles`), from its top left corner. Each
  page keeps 10 mm of the paper's edge clear and 12 mm more at its top
  for its own line, and goes 10 mm over the next across and down, so
  what's near an edge is on both pages, a page of A4 upright printing
  190 × 265 mm of the sheet and stepping 180 × 255. The pages are
  upright, or on their side where fewer are printed so (as many: fewer
  in the grid; as many again: upright). A page with nothing of the
  design, its line or its cross in its own part (what it prints less
  the strip it goes over the page before it by, which that page has)
  is left out, rulers and words alone not being worth a page, and the
  grid keeps its places: two rings far apart take five pages of six,
  B1 left out. A design that would take more than a hundred pages has
  none. Each page has at its top its name, its row's letter and its
  column's number, A1 at the top left, then B1 under it (Z, then AA);
  the design's name, which page it is of how many printed ("page 2 of
  4") and that it's to be printed at actual size; how they're put
  together ("Cut each page along its solid lines, lay it on the dotted
  lines with its name, and tape it there."); and at the right a small
  map of the grid, the page itself dark, the others printed grey, those
  left out an empty frame. Where the page before it, across or down, is
  printed, a solid grey line is along its part's edge on that side, to
  cut along; where the page after it is, a dotted line 10 mm in from
  its part's edge on that side, named three times along for that page
  on a patch of white, where that page's cut edge is laid. The design's
  name and size are at the sheet's head, on A1 (each page names the
  design too). Laid by their lines, the pages meet to a tenth of a
  millimetre, the rulers going on from one to the next.
- **The window** is over the app, centred, in the look of Export's (640
  wide, corners 14, 20 round its contents): its name and the design's,
  the round grey close; at the left the sheet as it will be printed,
  small, on a page that's white in the light look and the dark; at the
  right, each under its name, **Shape** (Contour, the design's own
  outline the margin away from its stitches, the hollows inside it not
  drawn, nor, since 0.3.16, what's in them; or Rectangle, with rounded
  corners, round the stitches' box),
  **Margin** (a slider from 0 to 20 mm in steps of half a millimetre, 2
  at first, what it's set to said over its right end), **Paper** (A4 or
  Letter; at first Letter where sizes are shown in inches and A4
  otherwise, as the worksheet is) and **Print** (Color, the stitches in
  their threads; or Black & White, the design a grey shape, for a
  printer with black alone); under them, quiet, that it's to be printed
  at actual size, that the page is on its side, that there's room for
  one ruler alone, or, in the error's red, that the design doesn't fit
  the paper; under that, quiet, what would fit, and, since 0.3.16, a
  button under it that sets it, a quiet capsule saying what it sets
  (**Use 11 mm**, **Use Letter**, **Use Letter, 1 mm**): pressed, the
  margin's slider and the paper's choice are as it says, remembered as
  any choice is, and the sheet is laid out at once, the words gone with
  the error. It's a button because it's one step to what the window was
  asked for, where the slider would have to be found and stepped down,
  and it changes nothing until it's pressed. Where neither paper fits
  at any margin, since 0.3.16, the pages it takes are said under that,
  quiet, with **Use 4 pages** under them, the same capsule: pressed, the
  template is on several pages, remembered as any choice is, and the
  sheet is laid out on them at once. It's that capsule, and not a choice
  of One or Several among the others, because several pages are only
  ever needed where one won't do: a choice would say Several over a
  sheet of one page, and remembered, it changes nothing for a design
  that fits, which is printed on one page as it was. There's none where
  it would take more than a hundred pages. On several pages, the words
  under the choices are, quiet, that it's to be printed at actual size,
  how many pages it takes and how they're laid ("It takes 4 pages of A4,
  2 across and 2 down."), that they're on their side where they are,
  that pages with nothing of the design on them are left out where any
  is, and how they're put together ("Cut each page along its solid lines
  and tape it on the dotted lines with its name."); and the picture is
  the sheet whole, each page printed edged in the accent's color, the
  strips where they go over each other showing between two lines, its
  name in a white capsule in the middle of its own part, and where a
  page is left out, no paper, the window's own field. And at the foot's
  right **Cancel**, **Print…**
  (since 0.3.15, secondary) and **Save PDF…**, the one that goes ahead;
  the two wait where there's no sheet. The margin
  is said in millimetres whatever the unit sizes are shown in: the
  sheet's rulers are.
- What's chosen shows in the picture at once, and is remembered from one
  run to the next (`print_template` in the settings). The sheet is laid
  out when the window opens and again when a choice or the design
  changes, never for a frame of its own; the design's silhouette, the
  long part of it, is worked out once for the design, whatever's chosen
  after.
- **Save PDF…**, or Enter, asks where with the system's dialog, which
  starts in the design's folder and offers its name with `-template.pdf`
  after it; a name typed without its ending gets `.pdf`. The file is a
  PDF of one page, or, since 0.3.16, of every page printed where the
  sheet is on several, in the order of their names, row by row, written
  whole or not at all, and the window is put
  away; where it can't be written it's said why. Cancel, the close
  button, Escape or a click outside the window puts it away with
  nothing written.
- **Print…** (since 0.3.15; the user, the same day: "imprimir direto,
  sem salvar o PDF") prints the sheet with no file saved, as it's
  shown, by the system's own printing (`desktop/src/printing.rs`; in
  tests a hook of the app's, `template_print`, so nothing is printed):
  - On a Mac, the print panel every program has: the printer, the
    copies, the paper and a picture of the page, with the page on paper
    of its size, no margins, at 100% and not fitted to the paper, upright
    or on its side as the sheet is, the job named for the design
    ("Flower template"). Printed, the window is put away; given up in
    the panel (Cancel), it stays, as it was. The page is drawn from the
    PDF itself, its lines as fine as the printer prints, at its size to
    a hundredth of a point (CoreGraphics', the picture AppKit makes of
    a PDF being a point larger, A4 596 × 842). On several pages (since
    0.3.16) every one is printed, as the worksheet's are, by the Mac's
    PDFKit (`print_template` choosing by how many pages the sheet has),
    each at 100% on paper upright or on its side as the pages are; the
    Mac puts each in the middle of what the printer can print, a few
    millimetres from where it is on the paper, which the pages, laid by
    their own lines, don't mind.
  - On Windows, the sheet is handed to the program that prints PDF
    files there, as Print in a PDF's menu in the File Explorer, from a
    file of the design's name in the system's temporary folder; where
    there's none, it's said to save the PDF and print it from the
    program that opens it.
  - On Linux, it's sent to the printer that's set as the one to print
    on, by CUPS's `lp`, with no fitting to the paper; where there's no
    `lp`, it's said, as above, and what `lp` says where it can't.
  - Where it can't be printed, the window stays and a notice says why,
    "The template couldn't be printed".
- The sheet is the engine's (`io::template`): an agent gets the same
  from the MCP server's `export`, a `.pdf` asked for with `template`,
  its lines the same; where it doesn't fit, the error says what would,
  as the window does, in the tool's own words (`template`'s `margin`,
  `paper`, and since 0.3.16 `pages`: "several" prints one larger than
  either paper on as many pages as it takes, the answer saying how many,
  how they're laid, which are printed and which left out).
- Offered, not built: the saved file opened once it's written; on
  Windows and Linux, a print dialog of the app's own to choose the
  printer; on several pages (since 0.3.16), the other paper offered where
  it takes fewer pages, marks at the pages' corners to lay them by as
  well as their lines, and a page kept that has only the rulers or the
  design's name on it.
- Seen in the tests' pictures, in the light look and the dark, and the
  PDF turned into a picture and looked at (since 0.3.16 a ring with a
  dot in it too, before and after, and each of what would fit with its
  button, before it's pressed and after); the Mac's printing run to a
  PDF file in place of a printer, the ink where it is on the sheet to a
  tenth of a millimetre. Since 0.3.16, on several pages: Use 4 pages
  before it's pressed and after, pages left out and pages on their side
  in the window; the pages' PDF turned into pictures, the rulers going
  on from one page to the next and two pages' overlapping strips laid
  one on the other meeting to a tenth of a millimetre; and the Mac's
  PDFKit printing run to a PDF file in place of a printer, every page
  there at 100%, upright and on their side. Not yet: the real window,
  the system's dialog, the Mac's print panel, Windows' and Linux's
  printing, and a sheet on paper from a real printer with a ruler held
  against it, nor pages cut and taped together.

### Printing the worksheet

- **Worksheet…** (since 0.3.16, the user's item 37 for it: File › Print
  a submenu, Worksheet… beside Template…) prints the design
  in the work area's production worksheet with no file saved: the same
  pages Export's worksheet PDF has, to the byte (the engine's
  `io::worksheet_pdf`, the design's name over it, its hoop, its threads
  named from the chart last browsed, its paper A4, or Letter where
  sizes are shown in inches, as Files says), as many pages as its
  threads' rows go on to. It's File › Print › Worksheet…, Ctrl+P (⌘P on
  a Mac), in the window's own menu bar and in the Mac's; it waits, and
  its key does nothing, where no design is showing and where the one
  that is sews nothing, as Template… does. The job is named for the
  design ("Flower worksheet").
- **How it's printed** depends on whether the system's printing asks
  first what's printed and where (`printing::ASKS`; in tests the app's
  `printing_asks`, and the printing itself a hook, `worksheet_print`,
  so nothing is printed):
  - On a Mac, it goes straight to the system's print panel, as ⌘P does
    in every Mac program: the panel asks for the printer, the copies
    and the paper, with a picture of every page, and nothing's printed
    till Print is pressed there. The pages are printed by PDFKit, the
    Mac's own printing of PDF files, as Preview prints them: every page,
    each at its own size and not fitted to the paper (turned where the
    paper chosen is turned the other way), on paper of the worksheet's
    size to begin with (the worksheet keeps 14 mm clear of its edge,
    more than a printer leaves). Given up in the panel, nothing more's
    done. (Not the template's way, one page drawn on a view of its own,
    which prints a page alone.)
  - On Windows and Linux, the **Print Worksheet** window comes first,
    since what prints there asks nothing itself: Linux's `lp` prints at
    once on the printer set as the default, and the program that prints
    PDF files on Windows may too, so a key pressed by mistake would
    print with nothing asked. The window is over the app, centred, in
    the look of the template's (420 wide, corners 14, 20 round its
    contents): its name and the design's, the round grey close; what's
    on the worksheet ("The design's size, hoop, stitches, threads and
    time, a picture of its stitches, and a row for each thread in the
    order they go on."); under that, each under its name in quiet
    words, its **Paper** and how many **Pages**; what Print does with
    it there, quiet (on Linux "Print sends it straight to the printer
    set as the default, with nothing more asked.", on Windows "Print
    hands it to the program that prints PDF files on this computer.");
    and at the foot's right **Cancel** and **Print**, the one that goes
    ahead (no dots: nothing more is asked after it). Print, or Enter,
    prints it, the same way the template's Print… does there, and the
    window is put away; Cancel, the close button, Escape or a click
    outside it puts it away with nothing printed. The worksheet is made
    when the window opens, and again only where the design or what it's
    made with changes.
  - Where it can't be printed, a notice says why, "The worksheet
    couldn't be printed", as the template's Print… says it; the window,
    where there is one, stays.
- Offered, not built: Save PDF… in the Print Worksheet window (Export
  writes it); the worksheet's client, order, date and notes, which the
  engine can put on it; an agent's tool to print it.
- Seen in the tests' pictures, the File menu's Print and the window,
  in the light look and the dark; the Mac's printing of a worksheet of
  two pages run once into a PDF file in place of a printer (not in the
  tests: it's the Mac's own printing, which wants the app's main
  thread), the pages turned into pictures and looked at: both pages,
  each on A4, as the worksheet has them, sitting about 8 mm higher on
  the paper than on the page, as the printing system puts a page at
  100% within what the printer prints, nothing cut off. Not yet: the
  real window, the Mac's print panel, Windows' and Linux's printing,
  and a worksheet on paper.

### Teaching Mode

- **A lesson** (since 0.4.0, the user's Teaching Mode, its first part:
  the lesson itself, shown in the window) is an agent showing how
  something is done in Broidy where it could only do it before. An
  agent on the app's MCP server gives one with `teach`: steps, each a
  short sentence and what a hand does while it's read (a tool taken, a
  menu's command chosen, a panel brought into view, a click, a drag,
  words typed, a key, a place pointed at, the view drawn in, a thread
  chosen). The app
  plays it in its own window, on its own controls: the tool's button is
  pressed, the menu opened along its path, the field clicked and typed
  into, the slider dragged along its rail, the shape drawn out on the
  cloth. Nothing is set behind the window: what a lesson does is what
  those presses do, each step a change of the design's like any of the
  person's, theirs to undo. `gui_guide` tells the agent what the window
  has by the names a step uses, in one answer, and, by its `screen`
  topic, what's on the screen now.
- **The window is driven from inside.** The teacher's presses, moves,
  keys and letters are put into the window's own input, each frame,
  ahead of the window's drawing; the system's pointer and keyboard are
  never touched, and nothing is asked of the system for it. A control is
  found by the name it says of itself (what a screen reader is told),
  its kind and where it is: a row of a list that's open first, then a
  button, a field, words, a slider only where one is asked for; one
  that can be pressed before one that's greyed or under something.
  The window says what's in it (the tree of its controls) only while
  something asks: the app asks at each drawing for as long as a lesson
  is open or `gui_guide`'s `screen` is being read, by what that drawing
  itself says, and stops once neither is, leaving it on where something
  else, a screen reader, had it on already. On a Mac, where the menus
  are the system's and no pointer in the window reaches them, a lesson
  with a step that chooses from a menu has the window's own menus drawn
  along its top for as long as it's open, and the teacher's pointer
  opens them there; a command a step gives by its keys is said in a
  note and run.
  While the teacher has the window the person's own keys and presses go
  nowhere, but on the lesson's bar and Escape, which closes the lesson;
  between steps taken a step at a time the window is theirs. What the
  teacher types is taken whether or not the window has the keys: a
  lesson plays on while the person is in another program.
- **On the way, by itself**, the teacher opens a panel that's closed,
  folded to its head or put away (from the View menu where the window
  has its menus), scrolls a control of a panel to the middle of what the
  panel shows with the wheel (as far as it is from there and no farther,
  6 points at a time, so that nothing of the turn runs on after it,
  whatever the screen's rate), opens the list behind a tool's button for a
  tool that's behind another (and Smart Objects' for a generator), goes
  to an object's row in the Layers panel where the object can't be
  clicked on the cloth, and slides the cloth from under the lesson's bar
  or brings a spot that's out of view into it. What it places, moves and
  resizes lands where the step says: nothing's taken into line for it,
  as with Command held. The Agent panel is put away while the teacher
  has the window and back after, where it was showing.
- **The teacher's pointer** is an arrow as the system's is, 1.3 times
  its size, in the teacher's blue (40, 140, 255) with a white edge and a
  soft shadow, a glow behind it, and under it a tag, "Teacher", white on
  the blue. Over the cloth with a tool that draws a pointer of its own,
  it's a ring round that one, 12 across its half, a line 1 wide with
  nothing behind it, as the lines over the cloth are. At full strength
  while it works, half at rest, gone once the lesson is over. It crosses
  to a place in 0.32 s and 0.21 more for each doubling of the way (never
  over 2.2 s; half as long again and 0.2 s with the button held), off
  slowly and slowing onto it, bowed a little to one side where it isn't
  dragging; all by the lesson's own clock, which the bar's speed makes
  faster or slower. Each press leaves a ring that grows and fades in
  half a second (2 wide, 1 over the cloth). The control it's at is
  outlined 3 outside it in the blue, brighter and fainter by turns while
  it works, for as long as the control is there. A step's `tip` is a
  note beside what it uses, white on a darker blue, with a stem to it;
  the teacher writes one itself for a tool taken by its key and for a
  zoom. A frame 2 wide in the blue runs round the window while the
  teacher has it, and the person's own pointer carries a grey tag,
  "You".
- **The lesson's bar** sits over the cloth at the middle of its top
  edge, 10 down, as wide as the cloth's room less 24 (240 to 600), on
  the bars' ground with a line 1 wide round it. Its first row: the step
  ("2/8", with + after it while more steps are on their way; said as
  "Step 2 of 8"; amber where the step couldn't be shown), the tool in
  hand by its icon and name, the step's sentence, the largest words on
  the bar, **End**, and the arrow that folds the bar away. Under a rule,
  in this order: the speed ("1×": each press the next of 0.5, 0.75, 1,
  1.5, 2, 4 and 8 and round again, kept in the settings for the lessons
  after), **Replay** (from the start again), **Previous Step** (what the
  step did taken back, in the middle of one too), **Pause Lesson** and
  **Play Lesson** (one button; paused in the middle of a step it stays
  where it is, a click it had begun finished first), **Next Step** (one
  step shown, then it waits; in the middle of a step the rest of it is
  shown quickly). Each is there always, greyed where it has nothing to
  do. A lesson shown to its end says "That's the whole lesson." with
  **Play it again** after it and End in the accent; while more is on its
  way, "That part is shown. The rest is on its way."; a step that
  couldn't be shown, "The teacher couldn't show this step." in amber
  with the reason's first sentence under it, the lesson left open at
  that step for the agent to give it again. Folded, the bar is in the
  cloth's top left corner: the step, its sentence on one line, End and
  the arrow that opens it again; kept folded for the lessons after,
  while the app is open. None of its buttons has a key. Escape closes
  the lesson while the teacher has the window.
- **End** closes the lesson whatever it's doing and gives the window
  back as it was: the tool the person held, their panels as they had
  them (the Agent panel too), menus and lists closed, the view where it
  was if the teacher moved it. What the lesson did stays in the design.
  The agent that waits is told the person ended it.
- **A lesson never reaches outside the design.** No step may choose, by
  its menu or its keys, anything that opens, saves, exports, prints or
  sends a file, starts or closes a design, goes to the start screen or
  the gallery, copies or pastes, opens the settings, the extensions, the
  update or the agent's own panel and setup: such a step is refused
  before anything is shown, and a press that would land on one of their
  controls (Designs, Gallery, Save, Export and Send in the bar, the
  Agent and MCP Server buttons, a window that's open) is refused where
  it stands. Only File › Import… may be chosen, with the file its step
  names taken in place of the system's dialog, which is never shown.
- **It's its design's.** A lesson belongs to the tab it was given in:
  with another tab in front it waits out of sight, bar and all, and is
  there again on its own; its tab closed, it's over. A command of the
  person's own from the system's menus that a lesson couldn't choose
  itself (New, Open, Save, Copy, Settings…) takes the step back, gives
  them the window and is then done; any other is passed over while the
  teacher has the window. While a
  lesson has the window an agent's other tools are told so: one that
  only looks is answered with a note of it, one that changes the design
  isn't run. A step that can't be shown (a control that isn't there, is
  greyed, or under an open window; an object that's gone) stops the
  lesson there, what the step had done taken back, and its agent is
  told which step, why, and what the screen has instead, in few words
  (see Quick to its first step).
- **The teacher** (since 0.4.0, Teaching Mode's second part) is a
  second agent behind the Agent panel's one chat. The agent that works
  has every tool but `teach`, and one more, `ask_teach_or_do`; the
  teacher has fifteen: the ones that read a design (`list_designs`,
  `get_design`, `get_object`, `get_stitches`, `get_selection`,
  `preview`, `density_map`, `check_design`, `measure`, `list_fonts`,
  `list_shapes`, `list_machines`, `find_thread`), `gui_guide` and
  `teach`. It changes a design only by showing a lesson. It's the same
  program the panel talks to (Claude Code, Codex or Antigravity),
  started the same way with a brief of its own and the server's address
  saying who's calling (`panel=1&role=teacher`, or `role=work`); the
  server lists each its own tools and refuses the other's when one is
  called by name. Where no model was chosen in the panel the teacher
  runs on a quick one and thinks little (Claude Code: `sonnet`, effort
  `low`; the others their own default at `low`). Each of the two keeps
  a conversation of its own with the program: the agent that works its
  chat's, the teacher one for as long as the chat is open (it begins
  anew in a New Chat and in a chat opened again). Before a message each
  is told, in a few lines, what the other did since it last answered
  (the last three turns: what was asked, which tools changed the design,
  that a lesson was given, what was said, a card's choice) and that the
  design may have changed; the teacher is told, too, what's picked on
  the cloth, the design in front and of the lesson that's open. An agent
  from outside the panel has
  `teach` as before, and never the card.
- **Which of the two answers.** The teacher: while the cap is on;
  while a lesson is open on the design in front; and where the message
  asks to be taught ("teach me", "show me how", "walk me through", and
  the like in the languages the app speaks, Russian's since 0.4.1; not
  where it's said no to, "don't
  teach me", nor inside quotes). The agent that works, otherwise. Where
  the one that answers changes the chat says so in a quiet line: "The
  teacher answers from here: it shows each step in this design." or
  "The agent answers from here: it makes the changes itself."
- **The cap** (Teaching Mode, since 0.4.0), in the bar under the
  field, just before Annotate and as large: Broidy's own `cap.svg`,
  drawn as Lucide's are. On, it's white on a disc of the teacher's
  blue, and a quiet line over the field says "Teaching Mode is on: each
  step is shown in this design."; every message is the teacher's, and
  the bar under what's picked on the cloth is put away. It's never
  kept: off whenever the app starts. An agent from outside reads
  `teaching_mode` in `get_design` while it's on.
- **Teach me, or Do it.** Asked how something is done, the agent that
  works may put a card in the chat (`ask_teach_or_do`, with what was
  asked in a few words): "Learn to do this yourself, or have it done?",
  the task under it, and two buttons 30 tall, **Teach me** (filled) and
  **Do it**. They wait, greyed, until the agent is done ("Once the
  agent is done"). Teach me is the teacher's and Do it the agent's that
  works, whatever the words; the button's word is the person's message,
  and what was being written in the field stays there. A message
  written instead passes the card over ("Offered earlier: a lesson, or
  having it done."), as does a chat opened again. No card is put while
  the cap is on, for a message that asks to be taught, twice for one
  request, or just after one was answered: the agent is told why.
- **A lesson's card** (since 0.4.0). A lesson the panel's teacher
  gives has a card in the chat, put once as it starts: the cap, "Tutorial"
  and the lesson's title, what the person had asked in quotes (its first
  300 letters), and how it stands: **Showing now**, in the accent, while
  it's the lesson that's open; so many steps, with **Open** and
  **Video…**, once it's closed; **No longer kept**. It's a line of the chat, kept with it. A
  lesson of an agent from outside has none.
- **Lessons kept.** Each of those is kept from the moment its card is
  there, again as steps join it or take the place of others, when it's
  been shown through and when it's closed: its title, each step as the
  agent gave it, the design as it was before the first step (as Save
  writes one) with what was picked, the tool in hand and how the cloth
  was looked at, and the design as the lesson left it, in short. In the
  app's own folder beside the settings and the chats (`lessons`, a
  folder for each: `lesson.json` and `start.svg`), written off to the
  side, each file whole; never in a design's file or beside one. The
  fifty last changed are kept.
- **Open** on a card plays the lesson again as the design in front
  stands: as the lesson left it, the lesson is open at its end, to play
  again from where it began; as it was before the lesson, it plays from
  its first step, there; anything else, in a tab of its own named after
  the lesson, on the design it began from, the person's own left alone.
  The cloth is looked at as it was for the lesson, and as the person
  had it again after, but for what was changed meanwhile. Opened again
  it adds no card. One that can't be read any more is let go of, and its
  card says so. Nothing, while a video of the open lesson is being made.
- **Video…** on a card, a quiet capsule beside Open, opens the lesson
  as Open would but not playing: waiting before its first step where
  Open would have played it from there, at its end where the design is
  as the lesson left it. Then it asks at once where the video goes, in
  the shape used last, and the video is made. Nowhere chosen: the
  lesson stays open, and nothing is made.
- **`from`** changes the lesson that's open: the steps given take the
  place of its steps from that one on (one past the last adds to it).
  From a step still to come, only what's to come changes, where the
  lesson is and a step paused half way left as they were; from the step
  being shown or one before it, the design is put back as it was before
  that step and the lesson plays from there. It stays the one lesson,
  with its card. Refused with no lesson open on the design in front,
  outside 1 to one past its last step, later than a step that
  couldn't be shown, and while a video of the lesson is being made.
- **Asking the teacher** from the bar (since 0.4.0). Where an agent
  is set up, the bar's controls end at the right with **Ask the
  Teacher** (`ask-teacher.svg`). It opens a band at the bar's foot with
  a field, "Ask about this step…", and a round button that sends; the
  lesson stops where it is, in the middle of a step too, a folded bar
  opens out, and the field has the keys: what's typed there is the
  person's, while the teacher has the window too. The same again, or
  Escape, puts the field away, the lesson still stopped. While a
  lesson's bar is up, the tools' bar's Agent button and Ask Agent… (⌘K)
  open this field, not the panel. What's sent is a message of the chat,
  the teacher's, with a note of the lesson (its title, where it stands,
  the step's sentence, its steps as they were given within 8,000
  letters, and what to do: answer in a sentence or two, or change the
  lesson with `from`); an agent at work is stopped for it, and the chat
  says "The agent was stopped to send your question." The band says
  "Thinking…" until the teacher is done; then its answer is there, in
  the sentence's size, the question to hover for, with **Go on** under
  it while the lesson has more to show, and, with more than one answer,
  Previous Answer, "2/3" and Next Answer. A lesson changed for an
  answer is the answer, with no words. Any of the bar's playing buttons
  puts the answer away; closing the lesson, all of them.
- **In the chat, of a lesson.** "Teaching" while `teach` runs and
  "Asking" for the card. A step that couldn't be shown is a quiet line,
  "Step 2 couldn't be shown." with the reason's first sentence, and no
  warning on the tool; a lesson refused for its form is a warning as any
  tool's. End, while the teacher is still giving the lesson (more to
  come, or a step under way), stops the teacher and says "Lesson
  ended."; a lesson played to its end is ended with nothing said, the
  teacher left to say its line. A teacher that stops with more steps
  promised leaves the lesson as what was given. A lesson asked for in a
  new message, with one open, is a lesson of its own.
- **A lesson is rehearsed out of sight** before any of it is shown
  (since 0.4.0, Teaching Mode's third part). A copy of the app with no
  window plays it through on a copy of the design: a second app in the
  same program, on a thread and a clock of its own, given the window as
  it is (the design with what isn't saved of it, what's picked, the
  tools, the panels, how the cloth is looked at, the window's size) and
  the settings with where they're kept taken out. A step that can't be
  carried out is told to the agent, which step and why as the window
  would say it, with nothing of it shown: where it's the first, none of
  the lesson is shown and the design is as it was; where steps before
  it could be, those are shown as a lesson with more to come, and the
  agent gives only the rest. Steps that join a lesson being shown are
  rehearsed behind it, from its beginning, with nothing said. That's
  all a rehearsal can do. One that doesn't finish in its time (twenty
  seconds; given up after twenty-six), that can't be made, or whose copy
  reached for something a copy never does, is no rehearsal: the lesson
  is shown, and the window judges. So is a lesson refused twice running
  for the very same reason.
- **A rehearsing copy never** writes or reads the person's settings,
  chats or kept lessons (its settings are kept nowhere), opens the
  agent server or any port, looks for an update or reaches the network,
  sends to a machine, writes a design's file, shows a dialog, prints,
  touches the Trash or the clipboard, or starts an agent's program or
  an extension's. It's made with nothing to do those with, each of them
  refuses on a copy's thread, and no command a lesson couldn't choose
  is run there. It's ended when the rehearsal is over, the lesson given
  up, the teacher's turn stopped, or the app closed.
- **Meanwhile**, where the lesson's bar will be, a capsule in the bar's
  own look says "Preparing the lesson…" beside a small spinner; under
  the bar of a lesson still open. Nothing for steps that join a lesson
  being shown. The window is the person's: a lesson prepared for a
  window that has changed since (the design, what's picked, the tool in
  hand, how the cloth is looked at) isn't shown, and its agent is told.
  A lesson asked for while another is being prepared takes its place.
  With the teacher's turn stopped, nothing of its lesson is shown.
- **A draft** (`draft`) is a lesson tried out of sight and not shown:
  the agent is answered with whether every step can be carried out and
  a picture of what the lesson would leave, its objects by name,
  stitch, thread and place. `show_draft`, by itself, shows it as it was
  drafted, with no second rehearsal; so do the same steps given again
  without `draft`. A draft is let go by any other call, and once the
  design, what's picked, the tool or the look has changed.
- **The picture with an answer.** A lesson's answer comes with a
  picture of the design, its whole hoop, where the lesson drew, moved,
  resized, renamed or took something away since the agent was last
  told what's there; with up to fourteen objects by name. None where
  only how something is sewn changed, and none with a step that
  couldn't be shown.
- **Split** (since 0.4.0, Teaching Mode's third part) shows a lesson
  beside the person's own design. Its control is on the lesson's bar,
  at the right of the controls' row, left of Ask the Teacher: a toggle,
  26 × 26, shown as chosen while it's on, never greyed. Every lesson
  starts on the design itself; Split is its lesson's, and the next
  starts without it.
  - **On**, the cloth's room is cut in two at its middle by a line 1
    wide. At the left the teacher's copy: the design as it is at that
    moment, with what's picked of it and the tool in hand. At the right
    the person's own design. Each half has its own rulers and its own
    view; where the hoop was fitted to the room, each is fitted to its
    half. The copy is a design of no file, tab or chat, held in memory
    and let go of with the lesson.
  - **Tags** at each half's foot, in its middle: "Teacher" in the
    teacher's blue, "Your design" in grey with **Update** beside it (a
    plain button, 22 tall). The bars under the cloth sit above them, 30
    higher.
  - **One of the two is in front**, as a tab is: where the tools, the
    panels, the keys and the Layers find a design. The teacher's copy
    while the teacher works, with the person's input set aside as in
    any lesson; the person's own the rest of the time. The other half
    is drawn as it was left, a little fainter (the table's color over
    it at 28 %), with no outlines of what's picked.
  - **Turns.** Taken a step at a time, each step is shown on the copy
    and then it's the person's turn: their design is in front,
    untouched by the step, and the bar says under the step's sentence
    "Your turn: try it on your design, then go on with Next Step."
    Played through, the lesson runs on the copy with no turns.
  - **The frame** round the window while the teacher works is round the
    teacher's half instead, and stops at the lesson's bar, which lies
    across both halves.
  - **Each side keeps what it has in hand**: its own tool, and what its
    tool was in the middle of. The person's half-drawn line is still
    there after the teacher's turn and after End.
  - **The other half is looked at, not worked on.** A drag or a scroll
    pans it, a pinch zooms it about the pointer, a double click fits its
    hoop to its half. The side in front isn't moved by it.
  - **Neither side reaches the other.** What the person does on theirs
    is never on the copy, and the lesson's steps never on theirs.
    Previous Step and Replay take steps back on the copy alone.
  - **Update** makes the person's design the teacher's copy as it is
    now: one change, theirs to undo. Pressed while the teacher works
    (it's let through, as the bar's buttons are), it's done when theirs
    is next in front.
  - **Pressed in the middle of a step**, Split takes the step back to
    its start and shows it again on the side the lesson is now on,
    playing as it was.
  - **Off**: where the person hasn't changed their side since Split
    went on (Update aside), the teacher's work comes over into their
    design as one change of theirs to undo, with what the teacher had
    picked and the tool it held, and the lesson goes on there with its
    steps still to go back to. Where they have, their work stays, the
    copy is let go of, and there's no step to go back to: Previous Step
    and Replay are greyed, "Play it again" isn't offered, and `from`
    isn't taken for a step shown before.
  - **End in Split**: the copy goes. The person's design is as they
    left it, with their own changes to undo and no other, and their own
    tool.
  - **Files and designs.** Nothing on the person's files or designs is
    ever done to the copy. A lesson's own step can't choose such a
    command, in Split or not. One of the person's own, from the
    system's menus while the teacher works, takes the step back, brings
    their design to the front and is then theirs; the lesson waits,
    still in Split. And whatever saves, opens, closes or keeps a design
    brings the person's own to the front first (Save, Save As, Save to,
    Export, Send, Print, New, Open, a tab closed, the window closed, the
    designs kept for an update).
  - **In another tab** the lesson waits out of sight, as any lesson
    does: nothing is split there, and the person's own design is the one
    its tab holds.
  - **`practice`** on a lesson's first call (or its draft) opens it in
    Split from its first step, so the design is left exactly as it was.
    It's rehearsed as any lesson, then shown on the copy; the steps that
    join it go on on the copy, and aren't rehearsed. Refused with
    `from`, and on steps that join a lesson that isn't in Split. A kept
    lesson remembers it (`practice` in its `lesson.json`): opened again
    on the design as it began, it's in Split again; opened in a tab of
    its own, it isn't.
  - **What an agent is told**: that the lesson was shown in Split, on a
    copy beside the person's design, which is unchanged by it, with no
    picture of a design that hasn't changed; `gui_guide`'s `screen` says
    which side is in front.
  - Adapted to Broidy: stitches are planned as a design changes, so
    there's no wait before the sides change but a frame for the window
    to be laid out; Split pressed in the middle of a step takes the step
    back first, so the copy begins with nothing half-drawn; the bars
    under the cloth stay with the side in front; the wheel pans, as it
    does on the cloth.
- **Quick to its first step** (since 0.4.0). The person waits, at a
  window where nothing moves, until a lesson's first step is on the
  screen, so the teacher is given what it would otherwise call for:
  - **The window, in its brief.** What the panel's teacher is told first
    ends with "Broidy's window": how the window is laid out, every tool
    with its key and the button it's behind, the panels and what each
    sets, how a step names a
    place, and how the usual things are done by hand, as steps, in the
    window's own language. `gui_guide` with no topic answers the same,
    whole, for an agent from outside. Two topics are left, for what's
    rarely needed: `menus` (every command, its keys, whether a lesson
    may choose it) and `screen` (what's on the screen now). The topics
    it had before (`tools`, `panels`, `places`, `by_hand`) are still
    answered and no longer offered.
  - **The design, with each message.** The teacher is told the design
    in front before the person's words: what it goes by, its hoop, and
    its objects in the order they're sewn, each by name, stitch, thread
    and place (fourteen at most, then how many more), and the reference
    pictures laid on it, each by its id and name, written anew only
    when the design has changed.
  - **A thread is one action.** `{"thread": "#1f7a2e"}` chooses the
    thread nearest that color in the chart the person uses;
    `{"thread": "Red"}` or `{"thread": "1624"}` one by its name or its
    number there (a name of the app's own colors is understood in a
    maker's chart too, as the nearest to it). The teacher's pointer
    presses the thread's button under the tools, and goes to the thread
    in the list: where it's out of sight, in a maker's chart it clicks
    the search field and types the thread's number, and among the app's
    own colors and the person's it turns the wheel over the list, as
    many rows as lie between, until the thread is there. Its note is
    the thread's name. Chosen, it's the thread in hand, of what's drawn
    next, and of whatever is picked, as a thread chosen by the person
    is. A thread the chart hasn't is refused before anything is shown,
    with the chart's name and what a step may say instead. No thread is
    looked up with `find_thread` for it.
  - **Refusals in few words.** A control that isn't there is answered
    with the names nearest what was asked for first (eight at most: one
    that holds the other, then those sharing a word, then a beginning),
    then with a few of the names there are (twenty-four and four
    hundred letters at most, then how many more; only what's open where
    a list or a menu is), and where the same few were said in the
    answer before, they aren't said again: the `screen` topic has them.
    A rehearsing copy carries what was last listed, and hands it back.
  - **Nothing to watch.** Steps given with `more` are answered at once
    with what they leave in the design and to send the next ones, not
    to wait or look. A call that waits for a lesson is let go after 45
    seconds (105 before), told that the lesson is still playing, that
    nothing is wrong and that its turn ends there (and, the panel's
    teacher, that it's shown how it came out once it's over: see The
    teacher sees how a long lesson came out): an agent's program
    gives a call about a minute, and one that gave up before Broidy
    answered saw only "The operation timed out." while the lesson
    played on. The brief has a lesson of more than four steps given in
    parts, the first two or three at once; a first lesson short; a
    draft rarely, since every lesson is tried out of sight in any case;
    nothing read to watch a lesson; and what's written between two
    calls in the person's language.
  - Measured in a real window on a Mac (an eleven-step lesson that
    draws a tree, with four threads chosen): on screen 0.19 s after
    `teach` is called, its rehearsal included, and 0.75 s in the app as
    it's built for development.
  - Seen in the screens pictures, light and dark: the teacher's pointer
    on a thread of the app's own colors with its note, and on a thread
    of a maker's chart found by its number typed in the search field.
- **Drawing well** (since 0.4.0). A lesson the teacher writes itself
  draws as someone who digitizes would, and the guide (`gui_guide`, and
  the window's part of the teacher's brief), the brief and `teach`'s
  description say how, in a few lines that cost no call:
  - an exact shape with its own tool (Ellipse, Rectangle, Polygon,
    Star), in one drag;
  - any other outline point by point: Curvature where any of it curves
    (a click at each point round it, a second click on a point just
    placed for a corner, the first point too, clicked twice before the
    next, since the click that closes doesn't make it one; a click on
    the first point to close), the Pen only where every side is
    straight, a round edge never made of its straight pieces. Two
    corners with no point between them are joined by a straight side,
    so a shape with straight sides and a round one (a slice of a
    circle, a dome) is one outline. A curve takes a point about every
    30° to 45° it turns, evenly placed: five for a half circle, which
    keeps a ball 40 mm across within 0.3 mm of its curves, and never
    one alone between two corners, which draws it flat;
  - parts side by side, the edge two of them share given the same
    points in both, not a fill laid over a fill (it sews twice as
    dense), unless the lesson is about layering: no shape is laid under
    parts that cover it, what shows of it between them being parts of
    its own, and only a small detail (an eye, a window) lies on a
    larger part;
  - an outline round a shape made from the shape: the Border tool and a
    click on the object sews a border along its own edge, a new object
    in a darker tone of its thread, left picked. Never traced by hand;
  - the tools that draw by one drag of the hand (Running stitch, Satin
    stitch, Fill stitch, Brush, Blob Brush) only for a lesson about
    drawing freehand, or where the person asks for that tool.

  And what a real teacher got wrong for want of a word (tried with
  Claude Code, 2026-12-21), the guide now says: a generator (Eye, Flower)
  is drawn out by a drag from corner to corner of its box, as an ellipse
  is, a click making a small one, and a flower's threads are its own;
  with Polygon or Star in hand the bar under the cloth has how the next
  one is drawn, on sliders (Sides, 3 to 20, a polygon coming with 6;
  Points, 3 to 30, a star coming with 5; Inner radius), there only
  while that tool is in hand and left alone where the usual is wanted;
  a click on a slider sets it to where it's clicked, so one is shown
  with `point`; and words typed after a click with the Type tool are
  centred on the click. Claude Code's teacher is told after its brief
  that each tool's whole name there begins with `mcp__broidy__`. And
  of the Transform panel the guide says what its X and Y are: the
  middle of what's picked, in mm from the hoop's middle, as a spot's
  `mm` is (a real teacher, putting a roof back over its wall, took X
  for the left edge and left the roof a wall's half to the left).
- **A thing is pictured before it's drawn, and seen cold after** (since
  0.4.0). A real teacher asked for a beach ball went from the name to
  a circle cut in six wedges: every part where its steps put it, sewn
  clean, and a pie. Nothing had it picture the thing first, and shown
  the result it compared it with its own steps and said it was as
  asked. Three things are in its way now, none of them about any one
  drawing:
  - **Pictured first.** Before the first call of a lesson that draws a
    thing, the brief has the teacher say in one sentence, in the
    person's language, what the drawing will show, as to someone who
    can't see it: its outline, the few parts it's made of, side by
    side, and the marks that make it that thing and no other; then
    draw that. A thing is drawn as it's seen, not as it's built or
    counted out: what's round in space shows it by the lines over it,
    which bow with its surface and meet off its middle. The sentence
    is in the chat before the lesson opens.
  - **Seen cold.** Shown how a lesson came out, the teacher looks at
    the picture as someone who wasn't told what it's meant to be, and
    begins its answer with what they'd say it is; clean and as the
    steps meant isn't enough.
  - **What's laid over what is told.** A picture shows only what's on
    top, so a part drawn on another looks right and sews twice as
    thick. Wherever a design's objects are listed for an agent (the
    design's note with each message, what `teach` answers, the note of
    a lesson's look) an object that covers at least a third of the
    same cloth as one sewn before it says "laid over" and that one's
    name, unless the smaller of the two is under a fifth of the
    larger, which is a small detail on a larger part (an eye, a
    window). Only what covers cloth is looked at (a fill, a satin,
    letters), among the design's first sixty objects. An answer of
    `teach`'s that lists one says it sews on top and is put right with
    `from`, the parts side by side; the look's note lists them
    ("Laid over one another now: …") and says the picture doesn't
    show it.
- **A slider is set to a number** (since 0.4.0) by how far along its
  range the number is: a step's `at` across a slider is taken along its
  rail, which its knob goes along (the slider less half the knob's
  width at each end), so [(7 − 3) / 27, 0.5] on a star's Points, 3 to
  30, makes them seven. (Taken across the whole slider, as it was, 0.1
  made four points, 0.16 six and 0.13 five in a real teacher's lesson.)
  While the teacher is at the window a slider's knob isn't caught at its
  mark, and two of its clicks are two (since 0.4.1): it goes where the
  step says.
- **The bar under the cloth, in `screen`** (since 0.4.0). What
  `gui_guide`'s `screen` lists had the tools' bar, the panels and what's
  open over the rest, and never the bar under the cloth, where the tool
  in hand keeps how the next thing is drawn: a teacher asked for a star
  of five points couldn't read that Points stood at five already, and
  set it. It's listed now, after the tools' bar, by whose it is: "The
  bar under the cloth (the Star tool's): Points: 5 (slider: 5, from 3
  to 30); Inner radius: 50% (slider: 50, from 10 to 90)…", "(of what's
  picked)" for the selection's bar (Round Corners, Copy, Center in
  hoop…, each greyed where it can't be pressed), "(the Player's)", and
  the bar of a way of working that's on (the order of parts, where
  sewing begins and ends, a fill's angle, flow guides, stitches by
  hand); and "No bar is under the cloth now" where there's none, with
  why: in Teaching Mode what's picked has no bar (things are shown how
  there, not done at a press), and it's said so, not that nothing's
  picked that has one. A
  slider that's read evenly from end to end says what it goes from and
  to (the app's slider tells the window so), in every part of the
  list: a place along it is that share of the way (A slider is set to
  a number).
- **A step checks that it took** (since 0.4.0). Before a step is said
  to be shown, the lesson looks at what it has just done, where that
  can be known from the design and from what the window says is in it;
  where it didn't take, the lesson stops there as it does for a control
  that isn't found, what the step had done taken back, and its agent is
  told what was found instead. The rehearsal looks at the same, so most
  of it is caught before anything is shown.
  - **A tool taken** is the tool in hand, and **a thread chosen** the
    thread in hand with the threads closed (as before).
  - **Typing**: a field has the keys, and holds what was typed once the
    last letter is in ("No field has the keys, so "50" was typed
    nowhere"; "holds "…" after "…" was typed into it"). With `enter`, a
    field that held something else and went back to exactly that, the
    design as it was, didn't take it ("went back to "30 mm" once Enter
    was pressed"). Words typed on the cloth aren't a field the window
    tells of, and aren't looked at; entered, they're sewn, by the keys
    that sew them there (Ctrl+Enter, since 0.4.1: Enter, which sewed
    them until then, starts a line of them, for a lesson's `key` as
    for a person's).
  - **A drag over the cloth** with a tool that draws (Rectangle,
    Ellipse, Polygon, Star, Line, the generators, Running stitch, Satin
    stitch, Fill stitch, Brush) left at least one new object, and with
    the Blob Brush a design that's another ("drew nothing").
  - **A click, a drag or Enter with a tool that places points** (Pen,
    Curvature, Satin Column): a line is being placed still, or there's
    one more object ("ended with nothing drawn: it had too few points to
    be one").
  - **A click with the Border tool** made one more object ("made no
    border").
  - **A plain click on an object** with Select or Nodes in hand, or on
    its row among the layers where one object alone goes by that name,
    picked it ("didn't pick "Fill 1": it picked "Fill 2""). The spot a
    lesson is given on an object, where it names none, is now one the
    cloth's own reach takes for that object (6 points; the lesson once
    looked 3 points about, and a spot that near a neighbour's edge
    picked the neighbour).
  - **A stitch's tile pressed in the Stitch panel** that wasn't lit is
    lit after: what's picked is sewn so ("isn't sewn as "Fill"").
  - Not looked at, since it can't be known: a click held with Shift, Alt
    or Cmd, a double or a right click on an object, a drag with Select
    or Nodes, a menu's command, a slider, a checkbox, and any field
    whose Enter leaves it holding something new.
- **The teacher sees how a long lesson came out** (since 0.4.0). A
  lesson that's over while its call is held is answered in that call,
  with the picture, as before. One that outlasts its call (45 seconds)
  was never seen by its teacher: the call had been let go and the
  teacher's turn was over. Now, once such a lesson of the Agent panel's
  teacher has played to its end, or stopped on a step, the teacher is
  given a short turn of its own.
  - **What it's sent**: that the lesson has played to its end (or at
    which step it stopped, and why), what the person asked, what each
    step said (one line a step, not the steps as they were given), what
    the design holds now (the note every message of the panel's comes
    with), and a picture of the design as it's sewn, the one `teach`
    answers with (a PNG, 512 pixels on its longer side). Claude Code is
    given the picture in the message itself; a program that reads none
    there is told to call `preview` once. And one question: is it what
    was asked?
  - **What the teacher does**: if it is, one sentence to the person. If
    it isn't, `teach` with `from` and the steps from the first that
    went wrong, or a few steps more, once; the brief says so in a
    section of its own ("When you're shown how a lesson came out": look,
    judge as the person would, put it right once, never say what the
    picture doesn't show).
  - **In the chat** it's a quiet line, "The teacher is looking at how
    the lesson came out.", not a message of the person's; the lesson's
    bar shows the wait as it does for a question asked from it, and
    then what the teacher said. End on the lesson's bar, Escape, or
    Stop in the panel stops it, as they stop any turn.
  - **Never more than twice** for one message of the person's: what the
    teacher gives to put a lesson right is answered in its own call
    where it's over within the 45 seconds; where it outlasts that too,
    the teacher is shown once more, told that it's the last time. So
    too where what it gave is over before the turn it was given in is
    (the teacher still at its last words, the bar waiting for them): it
    is shown once that turn is over. The bar's wait for the teacher
    isn't a question of the person's waiting for its answer, which
    does keep the teacher from looking.
  - **Not given** where the lesson isn't the teacher's to judge any
    more: the person has written since (in the panel or from the
    lesson's bar), is writing (a draft in either, or a picture
    attached), ended the lesson, stopped the agent, took the lesson a
    step at a time, played it again, opened it from its card, left it
    for another design, or has it in Split; the teacher's turn ended in
    an error; the lesson is another agent's (one from outside the panel
    hears of it at its next call, as before).
  - Not built: a call kept alive past the minute an agent's program
    gives it (a note of progress sent while it's held), which the three
    programs couldn't each be checked to take.
- **A lesson that draws a picture** (since 0.4.0, Teaching Mode's
  fourth part, its first half) is drawn over the picture, part by part,
  as someone who digitizes would: the picture laid on the cloth, then
  each of its parts drawn over it with its own tool, in its own thread.
  - **The picture** is a file on this computer that the person gave, or
    a reference picture laid on the design already. Nothing makes a
    picture and nothing fetches one: where there's none, the teacher
    asks for one, or teaches from simple shapes with steps of its own.
  - **`reference_shapes`** reads it (`path`, or `reference` for one
    that's laid; `colors` 2 to 10; `most`, 24 where it isn't said, 40 at
    most) and changes nothing. The picture is taken where the Layers
    panel's Add › Reference Image… lays it (as large as goes in the
    hoop with 5 mm to spare, its middle at the hoop's), or where it
    lies. Its regions are found by Broidy's own tracing, as Trace finds
    them (the engine's `model::read`, on `trace`'s regions), each taken
    by its outer edge, from the back to the front: the ground (a region
    97 % of the picture's width and height) left out, the largest `most`
    kept, none under 1 mm², `left_out` counting the rest. Each part is
    drawn as a **rectangle** (it fills 93 % of its box), an **ellipse**
    (its area within 4 % of the one its box holds, and its edge on that
    one's), a closed **path** or an open **line** (nowhere wider than
    1.2 mm); the sizes are for a picture 80 mm on its longer side, and
    larger or smaller with it;
    a path's points are those the Curvature tool, clicked through them,
    follows the edge by, 24 at most (36, 48, then 64 for a ragged edge),
    within the larger of 0.3 mm and 0.4 % of the part, none nearer the
    next than a click can tell apart, its corners found where the edge
    turns sharply. A part that is an earlier one over again (mirrored or
    not) is given the same points, moved; a part lying on another says
    which. Each has the nearest thread of the chart in use, by the name
    its cell has in the thread list.
  - **Where a picture's file may be.** It's read only as a picture
    (PNG, JPEG, BMP or GIF, by its name and by what it holds), of at
    most 32 MB, from the person's home folder or a temporary one, links
    followed first: not from a hidden folder, nor from Library or
    AppData in the home folder, nor from anywhere else on the computer,
    and never from an address. It's read in one place
    (`drawing::door`), by the server's own thread, never written and
    never run; from then on it's held in memory (the six read last),
    which is what a lesson lays, what a rehearsing copy is handed (a
    copy reads no file: the door refuses there) and what a kept lesson
    keeps.
  - **The plan** (`reference_drawing` in the answer) is the lesson's
    steps, every click the app's own: the first lays the picture (Add ›
    Reference Image…, with the picture handed to it in place of the
    system's dialog), and each part after it is Escape, the cloth drawn
    in on the part (always for one drawn by points, and for a shape
    under 35 % of the picture), its thread in one action (`thread`, by
    the thread's own color: the teacher's hand opens the threads and
    finds it, searching a maker's chart or turning the list), its tool,
    and the drawing: one drag across the box for a rectangle or an
    ellipse; a click on each point with Curvature, a second click on
    each corner, and a click on the first point to close (Enter for a
    line left open); then View › Zoom to Fit. A part of more than 30
    actions takes more than one step, the earlier ones under captions of
    the app's own ("Zoom in to place the points accurately.", "Click
    round the outline, point by point.", in each language the app
    speaks). A part
    lying on one of its own thread isn't drawn (`same_thread`), and
    where the steps pass 45 the smallest parts aren't
    (`too_small_to_fit`). One plan is held, the last read, for the
    design it was read for.
  - **`teach` with `reference_drawing`** (`id`, `captions`,
    `from_part`) shows the plan: the agent gives what the person reads,
    a caption for laying the picture and one a part, a few a call. Two
    calls to the first step, as any lesson: the picture read once, then
    its plan with the first two or three captions, with no draft and no
    second reading before it (the teacher's brief and both tools'
    descriptions say so). Each
    call is answered at once with how many are left and for which parts,
    and the next call's captions go on in the same lesson; none, or more
    than are left, is refused. Steps of the agent's own may follow the
    last captions; a part's mark on one of those, which is the app's own
    to put, is taken off. Refused with `from`, `show_draft` and `stop`;
    `draft` takes every caption in one call.
  - **Each part is looked at** once it's drawn: one new object, its box
    within 5 % of the one planned (0.3 to 1.2 mm), a path with the
    points that were planned. Where it isn't, the lesson stops there
    with the step taken back, and the agent is told which part, to read
    the picture again and go on with `from_part`.
  - **The picture shown early.** For the Agent panel's teacher the
    picture shows on the cloth as soon as it's read, at 35 %, where it
    will be laid: not in the design, nothing to undo or save. The
    lesson's first step lays the real one on the same spot; it goes when
    the teacher's turn ends with no lesson, and with its tab. None for
    an agent from outside.
  - **Rehearsed, in Split, kept.** The whole plan is tried out of sight
    on the first call, whatever part of it that call shows, the picture
    handed to the copy (2 s more of the copy's time a step): a part that
    can't be drawn there is told with nothing shown; the calls after it
    join with no rehearsal of their own. With `practice` it's drawn on
    the copy, the person's own design left without the picture. A kept
    lesson keeps its picture beside it (`picture-1.png` in its folder, a
    name of the app's own and no other read or written there) and is
    opened again with it though the file has gone.
  - **By hand.** A lesson of the agent's own steps lays a picture the
    same way: a click on Add in the Layers panel, then a click on
    Reference Image… with `file`, the path of a picture
    `reference_shapes` has read, and no other file. `gui_guide`'s
    `by_hand` says so, and how Curvature makes a corner and closes;
    `screen` lists the reference pictures laid, the one shown early and
    the plan held.
  - Adapted to Broidy: the picture lies where Reference Image… lays it,
    not at a size of its own; a corner is a second click on the point,
    there being no key for it; a part that repeats is drawn again point
    for point, and one cut by another is drawn whole under it, there
    being no knife in a lesson's hand; the thread is chosen before the
    part is drawn; a click on a point just placed waits after the one
    before as long as the window takes two clicks for a double click
    (half a second) and a tenth more, so that the two aren't one, which
    would end the line.
- **A lesson saved as a video** (since 0.4.0). A lesson that's been
  shown is saved as a video from its bar, and the window stays the
  person's while it's made.
  - **Video…**, a button of words at the right of the bar's controls,
    before Split. Greyed while the teacher is moving, where the lesson
    can't be taken back to its start, where it stopped on a step that
    couldn't be shown, while more steps are on their way, and while a
    video is being made. Pressed, it opens a menu of the four shapes a
    video is made in, the one used last ticked (As the window to begin
    with; remembered between runs): **As the window**, **Square (1:1)**,
    **Portrait (4:5)**, **Vertical (9:16)**. Choosing one asks where
    the video goes and makes it; nothing is asked before. Under the
    shapes, past a line, **Quick Cuts**, ticked until it's unticked
    and remembered so: the pointer of a video jumps from one place to
    the next, there in 0.14 s at most, where it isn't dragging.
    Ticking it asks and makes nothing. A lesson that hasn't begun,
    waiting before its first step, can be made a video too.
  - **Save as video**, a link after Play it again in the sentence of
    a lesson that's been shown through, where a video of it can be
    made now: it asks where at once, with no menu, in the shape used
    last.
  - **In Split** a video is made as anywhere: by the copy out of
    sight, of the lesson alone over the whole cloth, played through
    from its start with no turns. The window stays in Split, each side
    as it was.
  - **Where it goes.** The system's dialog, in the folder of the open
    design, offering the lesson's `video_title`, or else its title,
    with what a file's name can't have made spaces ("Tutorial" where
    nothing is left). MP4 then GIF where an MP4 can be made here, GIF
    alone where not. A file named `.gif` is a GIF; any other is an MP4
    where one can be made, its name put right to end so, and a GIF
    where not. Nowhere chosen: nothing is made.
  - **What writes it.** A GIF by the app itself. An MP4 on a Mac by the
    system's own writer (H.264, four bits a dot a second between 2 and
    20 Mbit/s, a whole picture at least every 90 frames, each frame
    timed as it was taken); on Windows and Linux only where a program
    named `ffmpeg` is found on the PATH, which is handed the frames
    (thirty a second, H.264). Nothing is brought with the app for it,
    downloaded or installed.
  - **Out of sight.** A copy of the app, on a thread of its own, is
    given the lesson and plays it from its first step: the design, what
    was picked and the tool as they were before that step, the panels
    as the person had them before the lesson, the bar's speed. It's
    drawn by the graphics card with no window, thread as yarn too, at
    two dots a point or more; its clock goes on a sixtieth of a second a
    drawing, and every second drawing is a frame: thirty a second. The
    copy reaches nothing outside the app, as a rehearsing one doesn't.
  - **The frame**, as the window, is as large as the window's own dots,
    or half as many each way where the window is drawn at 1.75 dots a
    point or more or is wider than 3840; each side even. The copy's
    window is as much lower as the band is tall, and shows whole under
    it. A phone's three shapes are 1080 dots across (720 where the
    window hasn't 800 to show) and as tall, a quarter taller, or 16 to
    9; the window is seen from closer in them, a part of it at a time:
    as much as goes in at its whole height, about the middle of the
    cloth. A GIF wider than 1000 dots is made half as large, has a
    frame every 80 ms at most, only what changed of each with its own
    256 colors, and plays round for ever. Among more colors than
    that, one that more than a hundredth of what's written is made of
    is kept as it is: the band and the window's flat grounds are the
    same in every frame, and nothing written again shows a shade
    apart.
  - **The band**, across the frame's top, nearly black (12, 12, 14), is
    as tall for the whole video: what the longest of the lesson's
    sentences needs, with 16 points above and below, and never over
    four tenths of the frame. In it, the step's sentence, white and
    semibold, in the middle: its first clause where at least four words
    are left of it (cut at the first full stop, semicolon or colon
    with a space after, or at the first bracket), else the whole, with
    no full stop at its end; at the largest of 40, 34, 29 and 26 points
    it goes in at in three lines of 74 % of the frame (a phone's: 34,
    30, 27 and 24, of 88 %, four lines on the tallest). Under it, grey
    and smaller, the tools, commands and panels the step uses that the
    sentence doesn't name, a dot between them. A sentence comes in over
    0.3 s, rising 7 points. The tallest shape keeps its top 8 % and its
    foot 17 % clear, where a phone has controls of its own.
  - **The card.** The video opens on the lesson's `video_title`, or
    else its title, white on navy (18, 32, 64) over the whole frame:
    0.3 s to come in, there for 0.6 s and 0.12 s a word (0.9 to 1.5 s),
    0.25 s for the words to go and 0.3 s for the navy to clear, the
    first step's sentence coming in under it. The lesson begins when
    the card is over. No title, no card.
  - **The closing line.** When the lesson is over the band says one of
    sixteen short lines of the app's own ("That's it. Happy
    stitching!"), the same one each time for the same lesson, over
    what the lesson left, for 1.9 s. The video ends there: no clip
    after it, and no sound.
  - **The pointer** is the teacher's arrow with its glow, larger than
    in the window and without its tag; at the end it goes over 0.35 s,
    and the tool's mark beside it with it.
  - **Its pace.** A video aims to be a minute long. Each step is
    begun at the pace that would bring it there: what's left of the
    lesson (each step taken for its sentence's pause, 1.8 s a thing
    done, 1.1 s a note and 0.7 s besides) over what's left of the
    minute less the end's 1.9 s and 1.5 s more, or the speed the
    lesson's bar is set to where that's faster; never under 1.25
    times nor over 2.5. In a video a step's sentence is waited on for 0.6 s at
    most where the step does something, steps are 0.35 s apart, and
    the pointer rests 1.1 s where a note would be read.
  - **What the teacher waits for isn't in it.** While the teacher
    looks for something that isn't there yet, the video's clock
    stops and no frame is made.
  - **The camera.** The picture is at rest on the whole window, or
    on a phone's part of it, and comes in only where the teacher
    stays off the cloth: at a tool, a panel's control, a menu or a
    list that's open, for 1.6 s of the video or more. Never for a tool
    taken on the way to the design, a menu's title pressed and left,
    the lesson's last action, or work on the design. Where the
    teacher stays is known before the video is made: the copy plays
    the lesson once ahead with no frame drawn, which is the first
    quarter of "Making the video", and the video is made on a second
    playing. Two visits less than 1.6 s apart are one stay where they
    show together, with wherever the teacher was between them, as
    close as either would be shown by itself; visits too far apart
    for one picture are a stay each. A phone's picture comes in on a
    command chosen from the menus too, from the title to the row,
    where that takes half a second or more, and the lesson waits
    there for it to arrive, so that the rows can be read. How close:
    by 2 as the window; on a phone until 340 points of the window
    fill the frame's width, by 1.3 at least and 2 at most; less close
    where what's stayed at, with 40 points round it, wouldn't go in,
    and not at all where that would be by under 1.3. Out of a stay a
    phone's picture, as large as at rest and never closer, goes along
    where the teacher is headed out of it, and stays where it went
    while what the teacher does next is in it. The camera goes as
    something heavy on a spring that never swings past, there in
    about 1.2 s, its middle no faster than half the window's width a
    second; the lesson stays where it is while what the teacher is
    headed for is out of the picture (2.5 s at most); and the video's
    end is held only once the picture is back at rest.
  - **Put right.** A step may carry `fixes`: the number of an
    earlier `step` it puts right, the `do` that step should have had
    (1 to 30 actions) and, where wanted, its `say`. In the window the
    lesson is shown as it was given. In a video the step that fixes
    is left out and the earlier one is done as it says, with its
    sentence where one is given; where that can't be shown, the video
    is made again, once, with the lesson as it was shown. Steps that
    only say something, or only point, are left out of a video,
    unless nothing would be left.
  - **What isn't in it:** the lesson's bar and with it the lesson's
    name, the notes beside controls, the blue frame round the window,
    the pointer's "Teacher" tag, the keys the teacher presses.
  - **While it's made** the bar, opened out, has a row at its foot:
    "Making the video · 43 % · about 20 seconds left", a line that
    fills, and Cancel. How far: nothing in the lead, 2 to 25 % across
    the steps played ahead and 25 to 95 % across them as the video is
    made, 96 % at its end, 99 % while the file is finished; never
    back. How much longer is said after a second and a half and four
    points: "a few seconds left" under 8 s, "about N seconds left" to
    the nearest five and never under ten, "about a minute left" from
    52 s, "about N minutes left" from 90 s. Meanwhile Ask the Teacher
    is greyed and its field put away, `from` is refused, and no kept
    lesson is opened by its card.
  - **Whole or not at all.** The file is written under a name of its
    own beside where it's to go, begun with a dot, and renamed when it's
    whole. Cancel, End and the lesson closing stop the copy and keep
    nothing; Escape doesn't. A step the copy can't show saves no video:
    "The video couldn't be saved: step 2 couldn't be shown". Given up
    after fifteen minutes. Then the row says "Saved as a-square.mp4",
    or why not, until the lesson closes or another is made.
  - **Recorded in the window** (since 0.4.0) where the copy finds,
    within ten seconds of being asked, that it can't make the video
    out of sight: the lesson reaches for something a copy never does (a
    picture read from its file, an extension's program, a command that
    leaves the design), or nothing here draws without a window. The
    lesson is taken back to its start, and over the cloth the window
    says "Recording the video here. Escape gives it up." for 1.6 s,
    which isn't in the video. Then the card, and the lesson plays by
    itself in the window, a frame of the video made of each picture the
    window takes of itself: the band, the card, the words and the
    pointer are the video's own, drawn over that picture and not in the
    window. As the window, the frame is as much taller than the window
    as the band is tall. Meanwhile the bar isn't drawn, nor the blue
    frame, the notes, the teacher's pointer and the "You" tag, and the
    person's keys and pointer are set aside. In a phone's shape a thin
    line, in the accent, is just outside the part of the window that
    shows, while the camera rests (not while it goes along: a picture
    may be of the drawing after the one it was asked in, and a line
    going along would be in the frame). The lesson goes on a thirtieth
    of a second for each picture, however long the window took over it
    and once where the window is drawn twice over for one picture; what
    the teacher waits for isn't in it. Escape gives the video up: nothing
    is kept, and the lesson stays open, stopped where it was. A step
    that can't be shown in the window either gives it up too, and says
    which, as does fifteen minutes. Afterwards the bar is back, the
    lesson at its end, the design as the lesson leaves it and the bar's
    speed as it was, with "Saved as …" or why not. What it hasn't of a
    video made out of sight: the camera never comes in (nothing is
    known ahead of where the teacher will stay; a phone's picture goes
    along), every step is shown as given (none left out, no `fixes`
    done in an earlier step's place), and a menu or a list coming in
    shows as the window draws it. Not in Split, where the window holds
    two designs, nor where it was learned later than ten seconds: "The
    video couldn't be saved: this computer can't draw it out of sight".
    It still needs a second place to draw the frame in: where none can
    be made, nothing is recorded and the same is said.
- Not yet, and not shown: the picture on a lesson's card. No tool
  makes a picture.
  Seen in the screens pictures, light and dark: the bar playing, paused,
  folded and at its end, a step that couldn't be shown, the pointer on a
  row of the tools behind a button with its note, a square drawn out on
  the cloth; the cap off and on, the Teach me / Do it card open,
  answered and passed over, a lesson's card showing, kept and no longer
  kept, a kept lesson open again at its end, and the bar's field, its
  answer and Go on; "Preparing the lesson…" over the cloth; a lesson
  in Split at the teacher's turn and at the person's, the bar's Split
  off and on, and after Update; a picture shown early, a part being
  drawn over it, the lesson at its end, and the same in Split. Not yet: the real window, a lesson given by a real
  agent (none of the three programs was run), Windows and Linux.

## 13. Open decisions

Decided (2026-12-09):

- The interface font is Inter, code is set in JetBrains Mono, and the icons
  are Lucide. Each is credited in `CREDITS.md`, with its license.
- The app is written in Rust with egui, in `desktop/`.
- It's laid out as a desktop tool, not as the iPad app, and carries the
  identity in its mark, colors, type, icons, cloth, thread and words (§7).
- With no blur to be had, the bars are the solid colors of §3.
- Windows and Linux have a menu bar in the window.
- A design is saved with Save and Save as (§12).
- The app opens in the work area, with no start screen; File › Gallery
  browses the embroidery files. (Changed 2026-12-10: it opens on the start
  screen, the designs there are, as the iPad does, and in the work area
  when it's started with a file; the bar has the arrow back to the designs
  in place of New and Open.)

Still open:

1. **The other menus** (Edit, View and so on) and their shortcuts.
2. **pt-BR for "design":** the iPad says "bordado", "projeto", "design" and
   "desenho" in different places. Pick one, for both apps. (The desktop says
   "bordado" for now.)
3. **Capitals in names:** the iPad mixes sentence case ("New design", "Get
   shapes") and Title Case ("Satin Column", "Use as Motif", "Reset to
   Defaults"). Pick one, for both apps.
4. **Where the rulers count from:** the desktop's count from the hoop's
   middle, as the engine and the grid do. The hoop's top left corner is the
   other choice.
5. **Figures of equal width:** egui doesn't turn on Inter's (`tnum`), so the
   zoom percentage keeps a room of its own width instead. To look at again
   when numbers are set in columns.
