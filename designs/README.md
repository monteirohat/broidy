# Designs

The catalog of designs: embroidery designs to download in Broidy, one
file each, and `index.json`, which lists them. They're there to
download, in **Get designs** on the start screen, without a new app.

![Get designs, in the desktop app: the catalog's designs by their groups, each to download](../docs/images/get-designs.png)

The ones here now are samples, made in Broidy from its own shapes and
lettering: something to download and to try the catalog with.

## Adding a design

1. Make it in Broidy and save it: the SVG Broidy keeps a design in, with
   everything it's made of (not a machine's file, nor a drawing from
   another program). Lettering in it is in the fonts Broidy comes with.
   Put it in the folder of its group, named by its id:
   `animals/fox.svg`.
2. Add it to `designs` in `index.json`, where it's to come in its group:

   ```json
   {
     "id": "fox",
     "file": "animals/fox.svg",
     "group": "animals",
     "title": { "en": "Fox", "pt-BR": "Raposa" },
     "hoop": [0.0, 0.0],
     "size": [0.0, 0.0],
     "stitches": 0,
     "colors": 0
   }
   ```

   An id is letters, digits and dashes, and is the design's for good.
   A new group goes in `groups`, with its title in each language.
   English and Brazilian Portuguese (`en`, `pt-BR`) are needed; the
   other languages the app speaks (`de`, `es`, `fr`, `it`, `nl`, `pl`,
   `tr`, and since 0.4.1 `ru`, `ja`, `zh-Hans`, `ko`) may be given
   too, and a title not said in one of them is shown in English there.
3. Work out what's said of each design, and check the catalog:

   ```sh
   cargo run -p designs -- designs
   ```

   It writes each design's hoop, the size of what it sews, its stitches
   and its threads into `index.json` from its file, or says what's wrong
   (a file that isn't a design saved by Broidy, a title missing). The
   tests check the same: `cargo test -p designs`.
4. Commit and push: the app reads `index.json` from `main`, and each
   design's file from beside it.
