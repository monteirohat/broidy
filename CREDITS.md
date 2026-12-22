# Credits

Broidy stands on other people's work. This file says whose, what
was taken or learned from it, and under what license.

## Projects

### pyembroidery

<https://github.com/EmbroidePy/pyembroidery>, MIT License, Copyright (c) 2018 Tatarize.

- How the machine files are laid out: DST, EXP, PES (with the threads it
  lists from version 5 on), PEC, JEF and VP3 (`engine/src/formats/`),
  Zeng Hsing's ZHS, which is read and not written
  (`engine/src/formats/zhs.rs`), and BERNINA's thread list, INF
  (`engine/src/formats/inf.rs`). The readers and writers here are
  Broidy's own code, written to those layouts.
- The Brother (PEC) and Janome (JEF) thread charts: each thread's name and
  color, and the catalog numbers of Janome's
  (`engine/src/formats/palettes.rs`).

> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

### Respira

<https://github.com/jhbruhn/respira>, Apache License 2.0, Copyright Jan-Henrik Bruhn.

- How a PEN stitch stream is laid out, the format a Brother Skitch (PP1)
  is sent (`engine/src/formats/pen.rs`). The reader and writer here are
  Broidy's own code, written to that layout.
- The Brother Embroidery catalog numbers, by thread color, from its
  `BrotherColor.json` (the `BROTHER_NUMBERS` table in
  `engine/src/threads.rs`). That table is Respira's, used under the
  Apache License 2.0: <https://www.apache.org/licenses/LICENSE-2.0>.

### libembroidery

<https://github.com/Embroidermodder/libembroidery>, zlib License, Copyright (c) 2018 Embroidermodder and Josh Varga.

- The thread charts of Isacord Polyester, Sulky Rayon and Robison-Anton
  Rayon: each thread's color, number and name
  (`engine/src/threads/chart_data.rs`), taken from its `thread-color.c`
  by `tools/thread-charts.py`. Isacord's has no names there: its
  threads' names, and the Isacord threads libembroidery lacks, are from
  ZigZag's thread library (below).

> This software is provided 'as-is', without any express or implied warranty. In
> no event will the authors be held liable for any damages arising from the use of
> this software.
>
> Permission is granted to anyone to use this software for any purpose, including
> commercial applications, and to alter it and redistribute it freely, subject to
> the following restrictions:
>
> 1. The origin of this software must not be misrepresented; you must not claim
>    that you wrote the original software. If you use this software in a product,
>    an acknowledgment in the product documentation would be appreciated but is
>    not required.
>
> 2. Altered source versions must be plainly marked as such, and must not be
>    misrepresented as being the original software.
>
> 3. This notice may not be removed or altered from any source distribution.

### Madeira's shade card

- The thread chart of Madeira Polyneon: each thread's number and color
  (`engine/src/threads/madeira_data.rs`), read by
  `tools/madeira-chart.swift` from the shade card Madeira publishes
  ("Shade Card No. 86, Digital Version",
  <https://www.madeira.com/fileadmin/user_upload/Downloads/Shade_Cards/MADEIRA_POLYNEON.pdf>).
  The numbers the card shows in a color another number has too are from
  ZigZag's table of the same card (below). The card names no thread:
  the threads' names are from ZigZag's thread library (below).

The colors of a chart are approximations for the screen of its maker's
threads, for matching a design to them; the makers' names are theirs.

### Coloreel's file format specification

- How a CSE is laid out, the design file of a Coloreel unit: the files
  of its archive, and what its manifest, palette and threads say
  (`engine/src/io/cse.rs`). The reader here is Broidy's own code, written
  to that layout; Coloreel is its maker's name.

### ZigZag

<https://github.com/simpsoka/zigzag>, Apache License 2.0. Its text is in
`engine/src/machines/LICENSE-APACHE.txt`. ZigZag's NOTICE says:

> zigzag
>
> Licensed under the Apache License, Version 2.0.

- The list of machines: `engine/src/machines/profiles.json`, the machines
  a design can be made for (each one's maker, name, hoops and the file it
  reads, and of most how fast they sew), is ZigZag's
  `src/machine/profiles.json` as it is at ZigZag 0.1.27, unchanged.
  (Broidy's own machines are in
  `engine/src/machines/more.json`, each with where what's said of it is
  from: the Brother Innov-is NV880E, standing in the place of the one
  the list came to have after it, which Broidy doesn't show; how fast
  it sews, 850 stitches a minute, is that one's figure. The
  Brother Innov-is 750E, Broidy's own before, is the list's since it came
  to have it at 0.1.25.)
- Part of the thread chart of Madeira Polyneon:
  `engine/src/threads/madeira_shared.rs`, the 43 numbers that Madeira's
  shade card shows in a color another number has too, each with its
  color as ZigZag's `src/formats/madeira_data.rs` has it (where the
  card gives two numbers one color, the second a step off the first, so
  that each is found again by its color). With them the chart has 428
  threads. ZigZag's Brother and Janome charts are the ones Broidy had
  already, from the same sources (pyembroidery and Respira, above).
- The thread library: the twenty tables in
  `engine/src/threads/library/`, each as it is in ZigZag's
  `src/formats/thread_library/` (a thread a line: its number, its name
  and its color on a screen). Eighteen are makers' lines of thread the
  engine has from nowhere else: Anchor, Coats Alcazar, Coats Sylko USA,
  DMC, Fil-Tec Glide, Floriani Polyester, Gunold Polyester, Gütermann
  Creativ Dekor, Hemingworth, Madeira Burmilana, Madeira Rayon, Marathon
  Polyester, Marathon Rayon, Mettler Poly Sheen, Robison-Anton
  Polyester, Simthread Polyester, Sulky Polyester and WonderFil
  Polyester. Two fill in charts it has: Isacord Polyester's gives its
  threads their names and adds the 87 that libembroidery lacks (405 in
  all), and Madeira Polyneon's gives Madeira's threads their names.
  Each table's first line says where ZigZag has it from: Marathon's two
  from Marathon Australia's shop (the names) and its cone photos fitted
  to Marathon's own color cards (the colors), the rest from
  patchempire.com's thread color charts. (ZigZag's tables of Sulky
  Rayon and Robison-Anton Rayon aren't taken: libembroidery's have
  every thread of theirs.)
- Part of what the desktop app says: where a text of its interface
  (`desktop/src/words.rs`, `assistant_words.rs` and `settings_words.rs`
  for English and Brazilian Portuguese, a file each in
  `desktop/src/words/` for the other languages) is word for word the
  same as ZigZag has it in that language (`po/zigzag.pot` for its
  English, `po/pt_BR.po` and the files beside it for its translations),
  it's ZigZag's. In English that's about 410 of the app's 945 texts, and
  in Brazilian Portuguese about 370: mostly the names of menus, tools,
  stitches, settings and fabrics, such as "Blob Brush", "Realistic
  Thread", "Num demarcador", "Pincel de bolhas", "Ponto corrido até o
  próximo" and "Malha furadinha", and with them some sentences of the
  Agent panel's, such as "It works on your design while you watch." The
  other seven languages (German, Spanish, French, Italian, Dutch, Polish
  and Turkish) were translated for Broidy from its English; between
  about 280 and 360 of each one's texts are word for word what ZigZag's
  translation into that language says, nearly all of them names of one
  to three words, and they're counted as ZigZag's as the others are.

All four stay under the Apache License 2.0: Broidy's MIT License doesn't
cover them. The rest of Broidy, the engine included, is its own code and
isn't taken from ZigZag.

Broidy learned from ZigZag as well, without taking its code: a good deal
of what the app does was built after seeing how ZigZag does it, the
Agent panel and the seventeen kinds of cloth a design is previewed on
(the same ones, by the same names) among them. The thanks for all of it
are in the [README](README.md#thanks) and in the app's About window.

### VectorCraft

<https://github.com/storytold/vectorcraft>, MIT License (it's offered under that or the Apache License 2.0), Copyright (c) 2026 ArtCraft Team and the VectorCraft contributors.

- Image Trace: how the regions of a picture and their outlines are found
  where a picture is made shapes to sew (`engine/src/model/trace.rs`). Its
  `crates/trace` and `crates/geom`, at commit `9c11c47`, are in
  `vendor/vectorcraft-trace` and `vendor/vectorcraft-geom` with their
  license files, changed only as `vendor/README.md` says (reading picture
  files is taken out). What's made of those regions for sewing (the
  threads, the ground left as cloth, the overlaps, the satin columns and
  running stitches) is Broidy's own code.

> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

### BiRefNet

<https://github.com/ZhengPeng7/BiRefNet>, MIT License, Copyright (c) 2024 ZhengPeng. Bilateral Reference for High-Resolution Dichotomous Image Segmentation, by Peng Zheng, Dehong Gao, Deng-Ping Fan, Li Liu, Jorma Laaksonen, Wanli Ouyang and Nicu Sebe (CAAI Artificial Intelligence Research, 2024).

- The model a picture's subject is found with, for Remove background to
  leave all else of it as cloth, where the Mac's own Vision can't (on
  Windows and Linux, and on a Mac before macOS 14): its authors' own
  file, `BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx` from their
  release `v1` (the general model on the Swin Tiny backbone, in ONNX,
  224,005,088 bytes). It isn't in this repository and isn't shipped with
  the app: it's downloaded from that release only when it's asked for,
  into the app's own folder, and kept only where its SHA-256 is the one
  pinned in `desktop/src/subject.rs`. What the picture is made before
  it's given to the model, and what's made of its answer, is Broidy's
  own code (`engine/src/raster/matte.rs`, `desktop/src/subject.rs`); it's
  run by `tract` (see Libraries).

> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

## Published methods

- **Chordal axis transform** (L. Prasad, 1997): how the strokes of a
  filled shape are found (`engine/src/stitch/columns.rs`).
- **Bowyer–Watson**: the Delaunay triangulation
  (`engine/src/geom/delaunay.rs`).
- **Curve fitting** (P. J. Schneider, "An Algorithm for Automatically
  Fitting Digitized Curves", Graphics Gems, 1990): how points drawn by
  hand, and outlines, are turned into few curves
  (`engine/src/geom/fit.rs`).
- **CIEDE2000** (G. Sharma, W. Wu, E. Dalal, 2005): how different two
  colors look, and the test data it's checked against
  (`engine/src/threads.rs`).
- **How Brother's Design Database Transfer speaks to a machine** over its
  Wireless LAN, as two people wrote it up from what the program sends:
  evozago's `brother-embroidery-connect`
  (<https://github.com/evozago/brother-embroidery-connect>, its
  `PROTOCOL.md`, MIT License) and tminichetti's `brother-wifi-transfer`
  (<https://github.com/tminichetti/brother-wifi-transfer>, its
  `PROTOCOL.md`). What a machine is asked and how it answers is from
  those two pages; the code that asks is Broidy's own
  (`desktop/src/wifi.rs`). Brother and Baby Lock are their owners'
  trademarks; Broidy isn't made or endorsed by them.

## Libraries

Built with these crates, each used under the MIT License (all are offered
under it, alongside others): `serde`, `serde_json`, `i_overlay`,
`i_triangle` (an area as triangles, to draw it filled), `png`,
`zune-jpeg`, `usvg`, `miniz_oxide`, `kurbo` and `thiserror` (which
VectorCraft's tracer is built with), `resvg` (in `mcp` and `desktop`),
`roxmltree` (in `tools/linefont`), and in `desktop`, `eframe` and `egui`
(the window and everything drawn in it), `rfd`, `raw-window-handle`
(which tells a dialog of `rfd`'s the window it belongs to), `muda`,
`sys-locale`,
`trash` (which moves a deleted design's file to the system's Trash),
`clipboard-rs` (which reads a drawing copied in another program off the
clipboard), `ureq` (which reads the catalog of shapes and downloads a
newer version of the app), `sha2` (which checks what was downloaded
against the release), `tract-onnx` (which runs BiRefNet, in Rust alone)
and, on the Mac, `objc2-vision` and `objc2-core-video` (which ask the
Mac's Vision for a picture's subject) and, for its tests, `egui_kittest`; and what they in turn depend on, among them, under `tract-onnx`,
`prost`, `prost-derive`, `minijinja` and `borsh-derive` (Apache License
2.0), and `tiny-skia`
(BSD 3-Clause License), which `resvg` draws with, and, under `ureq`,
`rustls` with `aws-lc-rs` (ISC and Apache 2.0 Licenses, with parts under
the MIT and BSD 3-Clause Licenses), `rustls-webpki` and `untrusted` (ISC
License), `subtle` (BSD 3-Clause License) and `webpki-roots` (Mozilla's
root certificates, under the CDLA-Permissive-2.0 License); and, on
Windows, `clipboard-win` (Boost Software License 1.0), which `egui` and
`clipboard-rs` reach the clipboard with.

## Fonts

The typefaces in `fonts/` are their authors' work, unchanged, as Google
Fonts publishes them (<https://github.com/google/fonts>). Each one's
license is in `fonts/licenses/`, and `fonts/fonts.json` lists every
file with its license, copyright line and checksum.

| Typeface       | License   | Copyright                                                        |
|----------------|-----------|------------------------------------------------------------------|
| Bebas Neue     | OFL 1.1   | 2010 Dharma Type                                                 |
| Cookie         | OFL 1.1   | 2011 Ania Kruk                                                   |
| Dancing Script | OFL 1.1   | 2016 The Dancing Script Project Authors                          |
| Fredoka        | OFL 1.1   | 2016 The Fredoka Project Authors                                 |
| Graduate       | OFL 1.1   | 2012 The Graduate Project Authors                                |
| Oswald         | OFL 1.1   | 2016 The Oswald Project Authors                                  |
| Righteous      | OFL 1.1   | 2011 Brian J. Bonislawsky DBA Astigmatic (AOETI)                 |
| Sacramento     | OFL 1.1   | 2012 Brian J. Bonislawsky DBA Astigmatic (AOETI)                 |
| Satisfy        | Apache 2.0 | 2011 Font Diner, Inc.                                           |
| Staatliches    | OFL 1.1   | 2018 The Staatliches Authors                                     |
| Yellowtail     | Apache 2.0 | 2011 Brian J. Bonislawsky DBA Astigmatic (AOETI)                |

The single-line typefaces are other people's too, but their files are
made here: each is published as an SVG font (kept in `fonts/sources/`,
unchanged), and `tools/linefont` writes it as a TrueType font with the
same strokes, each as an outline that goes out along the stroke and
back. Under the Open Font License that makes them Modified Versions.

| Typeface          | License | By                                                                 |
|-------------------|---------|--------------------------------------------------------------------|
| Hershey Sans      | Hershey | Dr. A. V. Hershey, U.S. National Bureau of Standards; font data format by James Hurt, Cognition, Inc.; SVG font by Windell H. Oskay |
| Hershey Script    | Hershey | the same                                                           |
| EMS Allure        | OFL 1.1 | Sheldon B. Michaels; SVG font by Windell H. Oskay; a derivative of Allura, by Rob Leuschke |
| EMS Readability   | OFL 1.1 | Sheldon B. Michaels; SVG font by Windell H. Oskay; a derivative of Source Sans Pro Light, by Paul D. Hunt, Adobe |
| EMS Tech          | OFL 1.1 | Sheldon B. Michaels; SVG font by Windell H. Oskay; a derivative of Architects Daughter, by Kimberly Geswein |
| Relief SingleLine | OFL 1.1 | 2022 The Relief SingleLine Project Authors (<https://github.com/isdat-type/Relief-SingleLine>) |

The Hershey and EMS SVG fonts are the ones distributed with Inkscape
(<https://gitlab.com/inkscape/extensions>, `svg_fonts/`). The Hershey
Fonts' license, with the acknowledgements it asks to be distributed
with the font data, is `fonts/licenses/hershey.txt`.

The desktop app's own words are set in two more, unchanged, in
`desktop/assets/fonts/`, each with its license in `licenses/` beside them:

| Typeface       | License   | Copyright                                                        |
|----------------|-----------|------------------------------------------------------------------|
| Inter          | OFL 1.1   | 2016 The Inter Project Authors (<https://github.com/rsms/inter>) |
| JetBrains Mono | OFL 1.1   | 2020 The JetBrains Mono Project Authors (<https://github.com/JetBrains/JetBrainsMono>) |

OFL is the SIL Open Font License. The fonts stay under their own
licenses: Broidy's MIT License doesn't cover them.

## Icons

The desktop app's icons in `desktop/assets/icons/` are Lucide's
(<https://lucide.dev>, version 1.89.0), unchanged: ISC License, Copyright
(c) 2026 Lucide Icons and Contributors, and, for those of them that come
from Feather, the MIT License, Copyright (c) 2013-present Cole Bemis. Both
licenses are beside them, in `LICENSE-lucide.txt`. Two are made from
Lucide's, and stay under its license: `pin-filled.svg` (its `pin`, the
body filled) and `squares-subtract-back.svg` (its `squares-subtract`,
turned half round). The ones there named
`tool-*.svg` aren't Lucide's: they, the capybara and the mark
(`desktop/assets/capybara.svg`, `mark.svg`, `icon.png`) are Broidy's own.

## Test data

- `engine/src/text/testdata/graduate.ttf`: the Graduate typeface,
  Copyright 2012 The Graduate Project Authors
  (<https://github.com/etunni/graduate>), SIL Open Font License 1.1. Its
  license is beside it, in `graduate-OFL.txt`. The tests use this copy:
  the engine itself holds no fonts, an app hands them to it.
- `engine/src/text/testdata/hershey-sans.ttf`: Hershey Sans, the same
  file as `fonts/hershey-sans.ttf` (above), with its license beside it
  in `hershey-sans-LICENSE.txt`.
