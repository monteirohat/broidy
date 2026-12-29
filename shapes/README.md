# Shapes

The catalog of shapes: every shape Broidy offers, one drawing each, and
`index.json`, which lists them. The ones the engine has ready come with
the app (and keep the engine's titles and groups here); the rest are
there to download, in **Shapes › Get shapes**, without a new app.

## Adding a shape

1. Draw it as an SVG: one shape, filled, all of it touching (what's drawn
   is its outline; holes in it aren't kept). Any size: it's fitted to a
   square. Put it in the folder of its group, named by its id:
   `animals/fox.svg`.
2. Add it to `shapes` in `index.json`, where it's to come in its group:

   ```json
   {
     "id": "fox",
     "file": "animals/fox.svg",
     "group": "animals",
     "title": { "en": "Fox", "pt-BR": "Raposa" },
     "outline": ""
   }
   ```

   An id is letters, digits and dashes, and is the shape's for good.
   A new group goes in `groups`, with its title in each language.
   English and Brazilian Portuguese (`en`, `pt-BR`) are needed; the
   other languages the apps speak (`de`, `es`, `fr`, `it`, `nl`, `pl`,
   `tr`, and since 0.4.1 `ru`, `ja`, `zh-Hans`, `ko`) may be given
   too, and a title not said in one of them is shown in English there.
3. Work out the outlines, and check the catalog:

   ```sh
   cargo run -p shapes -- shapes
   ```

   It writes each shape's outline into `index.json` from its drawing, or
   says what's wrong (a drawing of two shapes, a title missing). The
   tests check the same: `cargo test -p shapes`.
4. Commit and push: the app reads `index.json` from `main`.

## Shapes for patches

The group `patches` has the shapes a patch is made on: shields
(`shield-1` to `shield-6`), outlines as any other, and round badges
(`round-badge-1`, `round-badge-2`), which are emblems.

## An emblem

A shape that's more than an outline to fill: a line sewn as a line (a
satin along it), with circles and words on arcs within it, as a round
badge has its ring, a circle inside it and its words between the two.
Added to a design it's all of them, grouped: the words say "YOUR TEXT"
in the app's language until they're changed, and are lettering as any
other.

In `index.json` it has `emblem` in place of an outline:

```json
{
  "id": "round-badge-2",
  "file": "patches/round-badge-2.svg",
  "group": "patches",
  "title": { "en": "Round badge 2", "pt-BR": "Emblema redondo 2" },
  "outline": "",
  "emblem": {
    "line": "",
    "parts": [
      { "kind": "circle", "radius": 0.3 },
      { "kind": "words", "radius": 0.35, "height": 0.09 },
      { "kind": "words", "radius": -0.44, "height": 0.09 }
    ]
  }
}
```

- Its drawing is of its line alone (the ring), and `cargo run -p shapes
  -- shapes` writes that into `line`. `outline` stays empty: an app from
  before there were emblems takes a shape by its outline, and so passes
  this one over.
- `parts` are what's within the line, in the order they're sewn (the
  line is sewn last). Their numbers are shares of the shape's size, its
  longer side, about its middle: the line of a round badge is 0.5 from
  it.
  - `circle`: a circle of `radius`, sewn as a line.
  - `words`: words standing on a circle of `radius`, their capitals
    `height` tall. With a radius above zero they go over the top of the
    circle, outside it; with one below zero, round its bottom, inside
    it, their heads towards the middle. Both read from left to right. So
    words over the top and round the bottom of the same band stand on
    its inner edge and on its outer edge: 0.35 and -0.44 for capitals
    0.09 tall.

## A drawing of lines

A shape that isn't the way round something but lines drawn: a tree
drawn branch by branch, a sprig, a star of rays. The lines are sewn
where they're drawn, the needle going down at every point of them and
nowhere else (the Manual stitch), so the drawing is of the stitches
themselves; and it's added to a design at the size it was drawn, its
stitches as they were made, or smaller where the hoop hasn't room for
that (nine tenths of the hoop at most, across or down). Its picture in
the gallery is its lines.

In `index.json` it has `lines` in place of an outline. Put `{}` there to
begin with:

```json
{
  "id": "pine-sprig",
  "file": "christmas/pine-sprig.svg",
  "group": "christmas",
  "title": { "en": "Pine sprig", "pt-BR": "Ramo de pinheiro" },
  "outline": "",
  "lines": {}
}
```

- Its drawing is of its lines, each a path, drawn at the size it's to
  be sewn, in millimetres (`width="113.6mm"`, and a `viewBox` in the
  same units). Each point of a path is where the needle goes down, so
  they're as far apart as stitches are (2 to 4 mm), and no curves.
- `cargo run -p shapes -- shapes` writes into `lines` every line of the
  drawing (`paths`, all of them together in the box, as an outline is
  kept) and the size they were drawn at, their longer side in
  millimetres (`size`). `outline` stays empty: an app from before there
  were drawings of lines passes this one over.

The drawings of lines there are: in the group `christmas`, three
Christmas trees (`christmas-tree-1` to `christmas-tree-3`), a pine sprig
(`pine-sprig`) and a Christmas star (`christmas-star`); in the group
`snowflakes`, three of its snowflakes (`snowflake-fern`, `snowflake-lace`
and `snowflake-crystal`).

## Snowflakes

The group `snowflakes` has twelve snowflakes, each of another kind, all
of them alike all round, six times over:

- outlines to fill, bold: one branched as a snow crystal grows
  (`snowflake-branched`), one of broad arms (`snowflake-broad-arms`),
  one whose arms end in hexagons (`snowflake-hexagon-tips`), one of
  twelve arms, long and short (`snowflake-twelve-arms`), a sparkle
  (`snowflake-sparkle`), a geometric one of straight edges
  (`snowflake-geometric`), and ones of arrows (`snowflake-arrows`),
  hearts (`snowflake-hearts`) and round shapes (`snowflake-rounded`);
- drawings of lines, fine: a fern (`snowflake-fern`, 80 mm), lace
  (`snowflake-lace`, 70 mm) and a crystal, a hexagonal plate with a star
  in it (`snowflake-crystal`, 60 mm).
