# Contributing to Broidy

Thank you for wanting to. Broidy is open source under the
[MIT License](LICENSE), and what you send is taken under the same license.

## What's welcome

- **A bug put right**, with a test that shows it: one that fails before the
  change and passes after.
- **A design, a shape or an extension** for the catalogs the apps download
  from. Each has its own page on what's needed:
  [designs](designs/README.md), [shapes](shapes/README.md),
  [extensions](extensions/README.md).
- **A translation put right**, in one of the thirteen languages the app
  speaks. Russian, Japanese, Chinese and Korean are new in 0.4.1 and
  haven't yet been read by someone whose language they are: a reading
  is welcome.
- **Something new.** Open an issue first and say what you have in mind:
  it's quicker to agree on what to build before it's built.

If you've found a bug and don't want to fix it yourself, an
[issue](https://github.com/monteirohat/broidy/issues) that says what you
did, what you expected and what happened is a contribution too. Attach the
design if you can.

## Building

With [Rust](https://rustup.rs) installed (1.95 or later):

```sh
cargo run -p broidy-desktop        # the desktop app
cargo test --workspace             # every test
```

On Linux, the build needs a few of the system's packages. On Debian and
Ubuntu:

```sh
sudo apt-get install pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxi-dev libxrandr-dev libxcb1-dev
```

The desktop's tests draw the app's screens without a window. They need a
graphics driver; on a Linux machine with no graphics card,
`mesa-vulkan-drivers` draws them in software.

The README's table says [what's in each folder](README.md#whats-here).
[engine/ARCHITECTURE.md](engine/ARCHITECTURE.md) says how the engine is put
together, and [docs/ui-direction.md](docs/ui-direction.md) how the desktop
app looks and behaves.

## Before you send a pull request

Run what the repository's checks run:

```sh
cargo fmt -p broidy-desktop -p broidy-engine -p broidy-mcp -p designs -p shapes -p extensions -p linefont
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p designs -- designs --check
cargo run -q -p extensions -- extensions --check
```

And look your change over for these:

- **A test comes with it.** What the engine does is tested in the engine;
  what the app shows, in `desktop/tests/screens.rs`, which drives the app
  as a person would and looks at what's on the screen.
- **The engine does no file or network work.** It's given bytes and gives
  bytes back, so that it runs the same in the desktop app, on the iPad and
  in the MCP server. What the desktop app needs to work out about a design
  belongs in the engine, not in the app.
- **The pages say what the code does.** A change to how the app looks or
  behaves goes into [docs/ui-direction.md](docs/ui-direction.md); to the
  engine's parts, into [engine/ARCHITECTURE.md](engine/ARCHITECTURE.md); to
  the MCP server's tools, into [mcp/README.md](mcp/README.md).
- **What the app says is in every language**, or at least in English with
  the others left for someone who speaks them: say so in the pull request.
- **Other people's work keeps its license.** Don't copy code from another
  project unless its license allows it, and then say whose it is and under
  what license in [CREDITS.md](CREDITS.md). The same goes for fonts,
  pictures, thread charts and designs.

## Sending it

1. Fork the repository and make a branch from `main`.
2. Make your change, in commits that each say what they do.
3. Open a pull request against `main`, and say what it changes and why.

The checks may not start by themselves on a pull request from outside the
repository: a maintainer starts them after looking at what it changes. If
one fails, the pull request's page says which and why.

One pull request for one thing is easier to look at, and gets in sooner,
than one for several.
