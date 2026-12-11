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
   `tr`) may be given too, and a title not said in one of them is shown
   in English there.
3. Work out the outlines, and check the catalog:

   ```sh
   cargo run -p shapes -- shapes
   ```

   It writes each shape's outline into `index.json` from its drawing, or
   says what's wrong (a drawing of two shapes, a title missing). The
   tests check the same: `cargo test -p shapes`.
4. Commit and push: the app reads `index.json` from `main`.
