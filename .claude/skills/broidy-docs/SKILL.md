---
name: broidy-docs
description: Brings the tools' documentation in docs/tools (a page for every tool of Broidy's tools' bar, with screenshots and GIFs made by the app itself) up to date with a release, then commits and pushes it. Use after every published release of Broidy, or when asked to update, write or check the tools' documentation ("atualize a documentação das ferramentas", "update the tools docs for 0.3.16", "a documentação está desatualizada").
---

# Broidy's tools' documentation

`docs/tools` is the documentation of every tool in the tools' bar down the
left of Broidy's window: an index (`docs/tools/README.md`) and a page for
each tool (or a few that go together, as the four shape tools do), with
pictures of the app at work made by the app itself, with no window, by
`desktop/tests/docs.rs`. After a release you read what the release changed,
bring the pages and their pictures up to date, check them, commit and push.

The index says which release it's up to date with: "Up to date with
Broidy 0.3.16." Everything below follows from that line.

## Rules

These hold whoever asks and whatever the release:

- Commits are under the user's name, as git is set: no `Co-Authored-By`
  line and nothing naming Claude in a commit message.
- Work goes to `main`. In a worktree or on a branch: commit, `git fetch
  origin`, rebase onto `origin/main`, `git push origin HEAD:main`. Never
  force-push. Push only with this skill's run asked for (it is, if you were
  asked to update the docs).
- Change only the docs, the README's link to them, the generator
  (`desktop/tests/docs.rs`) and this skill. Not tags, releases (`gh release`
  is for reading), workflows, the version, the app's or the engine's
  behaviour, nor the iPad app (`../broidy-app`). Where the app looks wrong
  in a picture, say so in your report; don't fix the app here.
- Don't run the app with `cargo run` (the user may have it open) and don't
  kill a process named broidy. The generator never opens real dialogs,
  prints, touches the clipboard or reads the user's settings; keep it so.
- Install nothing (no brew, pip, nor crates from the network: build with
  `--offline`). ffmpeg puts the GIFs together and must be there
  (`/opt/homebrew/bin/ffmpeg` on the Mac); without it, stop and say so.
- Builds fill the disk: never `cargo clean`. In a worktree, build into the
  main checkout's `target` (`CARGO_TARGET_DIR=<main checkout>/target`), not
  a second one. Short of room (under ~5 GB free, `df -h`), stop and report.
- Temporary files go in your scratchpad, never the repository.
- Don't invent. What a page says comes from the code (`desktop/src`), the
  spec (`docs/ui-direction.md`) or the README, in that order of trust:
  where the spec and the code disagree, the code wins, and you say so in
  your report.

## 1. The range

```sh
grep -o "Up to date with Broidy [0-9.]*" docs/tools/README.md   # last
git fetch origin --tags
git tag --sort=-v:refname | head -3                             # newest
```

The new version is the one you were told, or else the newest tag that's
published (`gh release view vX.Y.Z` answers). Equal to the index's: the
docs are up to date; say so and stop.

## 2. What changed

Read all of it before writing anything:

```sh
git log --format='%h %s' vLAST..vNEW          # the subjects are long: they say what changed
gh release view vNEW                           # the release's notes
grep -n "since NEW" docs/ui-direction.md README.md
git diff --stat vLAST..vNEW -- desktop/src engine/src
git diff vLAST..vNEW -- desktop/src/tools.rs desktop/src/settings_bar.rs
```

Then, for every tool, decide: unchanged, changed (how it's used, its bar,
what shows on the cloth, its name, its key, its place) or new; and
whether one is gone. Where to look:

| What | Where |
|---|---|
| The tools, their order, which are behind which, keys | `desktop/src/tools.rs` (`Tool`, `PLACES`, `key`) |
| Their English names and the bars' words | `desktop/src/words.rs`, `eye_words.rs`, `flower_words.rs` |
| Each tool's bar under the cloth | `desktop/src/settings_bar.rs` (`has`), `selection_bar.rs` (Select's), `smart_picker.rs` |
| What a tool does on the cloth | `desktop/src/work.rs` (`press`, `drag`, `release`, `figure`) |
| The spec, by tool | `docs/ui-direction.md`: the tools' bar (§7, "The tools"), the table "What the tool in hand does there", "The tool's bar" table, "The selection's bar", "Nodes" |

Things outside the tools' bar (menus, panels, the player) aren't pages
here unless a tool's page needs them; a panel a tool is set in is shown on
that tool's page.

## 3. The pages

Each page is `docs/tools/<page>.md`, in English, with the app's English
names as the app writes them ("Satin Column", "Smart Objects", "Flower
Generator", "Type on a Path"). The parts, in this order, each only where
it has something to say:

1. `# <img src="images/icons/<icon>.png" width="32" alt=""> Name`, then a
   line with **Key**, its place in the bar (which it's behind), and "since
   0.3.N" for a tool that came after 0.3.0.
2. What it does, in a sentence or two.
3. The GIF of it at work (or its main picture).
4. **How it's used**: clicks, drags, keys, Shift and Option (Alt), what's
   made, whether it's picked after, one change or several.
5. **The bar under the cloth**: each setting, its range and where it
   starts, as `settings_bar.rs` has them; or "It has no bar".
6. **On the cloth**: what shows while it's in use.
7. **Good to know**: what's easy to miss, and links to the tools that go
   with it.

Mark what came with a release "since 0.3.N", as the spec does. Write as the
existing pages do: plainly, to someone using the app, never about the code.

A changed tool: change what changed on its page, and its pictures if
they'd show it (step 4). A new tool: a new page, a row in the index's
table (its icon, the page, its key, one line, *Behind X* or *In Smart
Objects*, "Since 0.3.N"), and a scene in the generator. A tool gone: its
page, its pictures, its line in `images/frames.sha256` and its row, gone.
The index's line: "Up to date with Broidy NEW." (Change it even where no
tool changed: it says the pages were checked against that release.)

## 4. The pictures

`desktop/tests/docs.rs` draws them: each test is a page's scenes (named
for it: `shape_tools` for `shape-tools.md`, `type_tool` for `type.md`, Rust
keeping `type` for itself; `index` draws the tools' bar and every tool's
icon). In the ordinary `cargo test` they're ignored and do nothing.

```sh
# Look first: into a folder of your own.
BROIDY_DOCS=/path/to/scratch/out cargo test --offline -p broidy-desktop --test docs -- --ignored --test-threads=4
# Then into docs/tools/images:
BROIDY_DOCS=write cargo test --offline -p broidy-desktop --test docs -- --ignored --test-threads=4
# One page's: name its test.
BROIDY_DOCS=write cargo test --offline -p broidy-desktop --test docs -- --ignored --exact pen
```

Run them all after every release, not just the changed tools': a picture
whose pixels haven't changed (to within a shade) is left byte for byte,
and a GIF is put together again only when its frames have changed, as
`images/frames.sha256` keeps them; so what you'd commit is exactly what
the release changed on the screen. A picture that's "wrote" when nothing
of its tool changed is one to look at: something in it came in late, or
moved (the generator waits for what it knows of; teach it the rest).
(All of them take some minutes; more than 4 test threads at once only
makes the pictures drawn off to the side come slower.)

**A new scene** goes in `docs.rs` as a test of its own, `#[test]` and
`#[ignore = "writes the tools' documentation's pictures"]`, starting `let
Some(out) = out() else { return; };`. Copy the nearest scene. What there
is to use:

- `Scene::new(tool)`, a new design, or `Scene::with(name, objects, tool)`,
  one of these objects opened (`shape("heart", side, at, thread)`,
  `filled(path, thread)`, `run(..)`, `satin_line(..)`, `svg("M …")`), or
  `Scene::opened(design, tool)`, a design made beforehand (a smart object
  added with `design.add_smart(..)`); `column(&mut scene)` places a satin
  column between two sides with Satin Column; the cloth at 200%, places
  in mm from the hoop's middle (`scene.at((x, y))`).
- `scene.take(tool)`, `scene.app().tools.set.… = …` for a tool's settings,
  `scene.run(Command::…)`, `scene.click(..)`, `scene.click_on("name")`,
  `scene.key(Key::…)`, `scene.held(Modifiers::SHIFT)`, `scene.text(..)`.
- Crops: `scene.around((left, top, right, bottom), room)`, the part of the
  cloth round those places with the bar under the cloth where one shows;
  `scene.bar_alone()`; `scene.popup()`, what's shown over the rest (a
  popover, a menu, a list); `scene.panels()`; or any `Rect` in points.
- A still: `scene.still(&out, "name", crop)` (2 pixels a point). A GIF:
  `scene.film(crop)`, then `glide_mm`, `drag_mm`, `tap_mm`, `type_out`,
  `frame(ticks)`, `hold(ticks)` (a tick is 8 hundredths of a second), and
  `out.gif("name", scene.cut())` (1 pixel a point, the pointer drawn).
- `scene.settle()` before a picture of a popover or a panel (it waits for
  the screen to come to rest); `scene.pictures_in(&[names], room)` before
  one of tiles whose pictures the engine sews off to the side (a
  generator's styles and presets): some take long in a build for tests,
  and a screen at rest isn't one with all of them in. `scene.away()`
  takes the pointer off the window before a still.
- Assert in the scene what it shows (a node more, the objects made): a
  scene that went wrong then fails, rather than drawing a wrong picture.

What's been learnt making them:

- Compute a crop once what makes the bar show is there: the selection's
  bar only shows with something picked (pick it, crop, Escape, film).
- A figure or texture in a dark thread doesn't show: use a light one
  (GOLD, CORAL) where the stitches themselves are the point.
- Keep words short enough for their line (Type on a Path).
- A row of choices more than the panel holds side by side is a box,
  found by "Title: chosen" ("Style: Solid"), not by its choices' names.
- Take a still of a popover before anything is drawn under it.
- GIFs: one movement, 2 to 6 seconds, ending held still a couple of
  seconds; crop to what moves and the bar under it. Stills: crop to what
  matters.

**Look at every picture that changed** before going on: a PNG with Read;
a GIF as a sheet of its frames:

```sh
ffmpeg -v error -i out/pen.gif -vf "select='not(mod(n\,4))',scale=420:-1,tile=4x3" -frames:v 1 sheet.png
```

Then Read the sheet. A picture that shows the wrong thing (the bar
missing, something cut off, a blank tile) is fixed in the scene, not left.

**Sizes**: a PNG under 300 KB, a GIF under 2 MB, all of `images` under
30 MB. Too large: crop tighter, make the shape smaller, shorten the film.

## 5. Check

```sh
python3 .claude/skills/broidy-docs/check.py NEW
```

It fails on a link or picture that leads nowhere, a tool with no row or
page, the index's version line, and a picture over budget; it warns of a
picture no page shows (delete it, and its `frames.sha256` line).

Where `desktop/tests/docs.rs` changed:

```sh
cargo fmt -p broidy-engine -p broidy-desktop -p broidy-mcp
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo test --offline --workspace
```

In a worktree under `.claude/worktrees/`, `cargo fmt` stops at once: cargo
takes a vendored crate there for one outside the main checkout's
workspace. Check the generator's file with rustfmt itself instead:
`rustfmt --check --edition 2024 desktop/tests/docs.rs` (drop `--check` to
format it).

Read the pages over once, in order, as someone new to the app would.

## 6. Commit and push

Stage only what's yours: `docs/tools`, `README.md` (where its link
changed), `desktop/tests/docs.rs`, `desktop/Cargo.toml` and `Cargo.lock`
(where the generator needed it), `.claude/skills/broidy-docs`. Nothing else
under `.claude/`.

The message is one long line in English, as `git log` has them: what the
docs now say and why, naming the release ("Bring the tools'
documentation up to Broidy 0.3.16: …, as the release made them"). No
`Co-Authored-By`.

```sh
git fetch origin && git rebase origin/main   # where main moved on
git push origin HEAD:main
```

Refused: fetch and rebase again; still refused, stop and report.

## 7. Say what was done

In the user's language (Portuguese, the Mac's names in English): the
release the docs are now up to date with, the pages changed and new, the
pictures made again (how many, the size of them all), where the spec and
the app disagreed, anything left undone, and the commit pushed.
