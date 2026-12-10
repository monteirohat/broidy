# Other people's code, kept as it came

## vectorcraft-trace, vectorcraft-geom

From [VectorCraft](https://github.com/storytold/vectorcraft) (the ArtCraft
Team and the VectorCraft contributors), commit
`9c11c47f75cf870de92b7f8883fc8f89aab43793` (3 December 2026), offered under
the MIT License or the Apache License 2.0: both license files are in each
folder. Broidy uses them under the MIT License.

- `vectorcraft-trace` is its `crates/trace`: Image Trace, which finds the
  regions of a picture and their outlines. The engine calls it from
  `engine/src/model/trace.rs`, where a picture is made shapes to sew.
- `vectorcraft-geom` is its `crates/geom`: the geometry types the tracer
  hands its outlines over in.

That commit is the last before VectorCraft moved its geometry to a second
repository (`storytold/craft-libs`), so the two folders need nothing else
of VectorCraft's.

## What differs from upstream

- **The manifests** are written out: versions and dependencies in place
  of what upstream's workspace gives them, and no lints but upstream's
  `unsafe_code = "deny"`.
- **Reading and writing picture files is taken out** of
  `vectorcraft-trace`. Upstream reads them with its own
  `craft-image-codecs`, from that second repository; the engine reads
  pictures itself (`engine/src/raster`) and hands the tracer pixels
  (`Raster::new`). So `src/raster.rs` is without `decode`,
  `decode_to_fit`, `encode_png`, the header checks they made and
  `MAX_SOURCE_PIXELS`; `src/opaque.rs` (the outline of a picture's
  opaque part, which needs those readers and isn't used here) is left
  out; and `Raster::fitted`, which scales a picture down, is public,
  for the engine to call.
- **The tests that read picture files are left out** of `src/tests.rs`
  (`decode_png`, the three on refusing a picture by its header and
  scaling one down to fit, and the four at the file's end on GIF frames
  and alpha), and two that are kept read their pixels another way:
  `scaling_down_weighs_color_by_alpha` takes its pixels as they are, and
  `through_jpeg` reads its JPEG back with the `image` crate, which
  upstream already uses to write it.
- **Left out too**: the tracer's image-quality harness (`tests/quality`)
  and the geometry's property tests (`tests/prop_geom.rs`), which need
  more of VectorCraft.

Nothing else is changed.

## Running upstream's tests

The folders aren't in Broidy's workspace, so they're tested from a copy
outside it:

```sh
cp -R vendor/vectorcraft-trace vendor/vectorcraft-geom /tmp/vectorcraft/
cd /tmp/vectorcraft/vectorcraft-trace && cargo test --release
```

At this commit: 373 unit tests and 12 more in `tests/`, all passing.
(`vectorcraft-geom`'s own unit tests need upstream's test kit, and aren't
run here.)

## Bringing in a newer commit

Copy `crates/trace/src`, `crates/trace/tests/*.rs` and `crates/geom/src`
from the commit, make the changes above again, run the tests, and write
the new commit here, in the two manifests and in `CREDITS.md`. From
6 December 2026 on, upstream's tracer takes its geometry from
`craft-geom` in `storytold/craft-libs`: a newer commit needs that crate
brought in too.
