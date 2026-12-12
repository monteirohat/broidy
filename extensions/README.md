# Extensions

The catalog of extensions: programs that work on the design that's
showing in Broidy's desktop app, a folder each, and `index.json`, which
lists them. They're there to download, in **Extensions › Get
Extensions…**, without a new app.

[docs/extensions.md](../docs/extensions.md) says what an extension is and
everything one can say of itself, and
[docs/writing-an-extension.md](../docs/writing-an-extension.md) builds a
first one step by step. The one here now, `scatter-stars`, is a finished
example: something to download, and to start from.

## Adding an extension

1. Write it, and try it in Broidy (**Extensions › Add Extension…**, with
   its `extension.json`).
2. Put its folder here, named in small letters, digits and dashes:
   `scatter-stars`. The name is what the extension goes by for good: it's
   its folder's name on everyone's computer too.
3. Its `extension.json` has to say, besides its `name` and what it
   `run`s:
   - a `description`: what it does, in a sentence or two;
   - a `version`. It's what tells the app there's an update: change it
     whenever you change the extension;
   - an `author`.
4. Keep it small and plain: at most 64 files and 2 MB in all, each file
   named in letters, digits, dashes, dots and underlines, none hidden.
   What it needs that isn't in its folder (Python, say) it says in its
   description.
5. Write the index, and check the catalog:

   ```sh
   cargo run -p extensions -- extensions
   ```

   It writes `index.json` from the folders (never edit it by hand): each
   extension by its name, with what its `extension.json` says of it and
   its files. Or it says what's wrong: a folder with no `extension.json`
   or one that can't be read, something of the above not said, a file
   that can't be in it. The tests check the same: `cargo test -p
   extensions`.
6. Commit and push, or open a pull request: the app reads `index.json`
   from `main`, and each extension's files from its folder beside it.

## What's let in

An extension is a program, and runs on the computer of whoever downloads
it with everything they can do there. Broidy asks them before it runs
one the first time, and again whenever its files change; but what's in
this folder is what they'll trust. So one is let in only once its code
has been read: it does what it says, it works through the MCP server it
was given and nothing else on the computer, and it sends nothing
anywhere.
