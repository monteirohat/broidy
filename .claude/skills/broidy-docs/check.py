#!/usr/bin/env python3
"""Checks the tools' documentation (docs/tools) before it's committed.

    python3 .claude/skills/broidy-docs/check.py [VERSION]

Run from the repository's root. It says, and fails (exit 1) on:

- a link or a picture in a page that leads nowhere in the repository;
- a tool of the tools' bar (desktop/src/tools.rs) the index doesn't link
  to a page, or whose icon isn't in images/icons;
- the index's "Up to date with Broidy X." line not saying VERSION (by
  default, the workspace's version in Cargo.toml);
- a picture larger than the budget: a PNG over 350 KB, a GIF over
  2.5 MB, all of them over 30 MB.

And it warns (without failing) of a picture no page shows, a PNG over
300 KB and a GIF over 2 MB.
"""

import re
import sys
from pathlib import Path

ROOT = Path.cwd()
DOCS = ROOT / "docs" / "tools"
IMAGES = DOCS / "images"

KB = 1024
PNG_WARN, PNG_MOST = 300 * KB, 350 * KB
GIF_WARN, GIF_MOST = 2 * KB * KB, 5 * KB * KB // 2
ALL_MOST = 30 * KB * KB

LINK = re.compile(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)|(?:src|href)=\"([^\"]+)\"")


def version_in_cargo():
    text = (ROOT / "Cargo.toml").read_text()
    found = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    return found.group(1) if found else None


def tools_in_bar():
    """The tools' names, as tools.rs has them in English, and their slugs."""
    source = (ROOT / "desktop" / "src" / "tools.rs").read_text()
    places = re.search(r"pub const PLACES[^=]*=\s*\[(.*?)\];", source, re.DOTALL)
    tools = re.findall(r"Tool::(\w+)", places.group(1)) if places else []
    return tools


def main():
    if not DOCS.is_dir():
        print(f"no {DOCS.relative_to(ROOT)}: run this from the repository's root")
        return 1
    wanted = sys.argv[1] if len(sys.argv) > 1 else version_in_cargo()
    errors, warnings = [], []
    shown = set()

    pages = sorted(DOCS.glob("*.md"))
    for page in pages:
        text = page.read_text()
        for found in LINK.finditer(text):
            target = found.group(1) or found.group(2)
            if re.match(r"^(https?:|mailto:|#)", target):
                continue
            path = (page.parent / target.split("#")[0]).resolve()
            if not path.exists():
                errors.append(f"{page.relative_to(ROOT)}: {target} leads nowhere")
            elif IMAGES in path.parents:
                shown.add(path)

    index = DOCS / "README.md"
    text = index.read_text() if index.exists() else ""
    if not index.exists():
        errors.append("docs/tools/README.md, the index, is missing")
    said = re.search(r"Up to date with Broidy (\d+\.\d+\.\d+)\.", text)
    if not said:
        errors.append('the index has no "Up to date with Broidy X.Y.Z." line')
    elif wanted and said.group(1) != wanted:
        errors.append(f"the index says it's up to date with {said.group(1)}, not {wanted}")

    # Every tool in the bar: the generator's index test draws an icon for
    # each (named for the tool's English name, as a file's), and one for
    # Smart Objects; each has a row in the index's table that links to
    # its page (Smart Objects' links to none: its generators have theirs).
    tools = tools_in_bar()
    icons = sorted((IMAGES / "icons").glob("*.png"))
    if len(icons) != len(tools) + 1:
        errors.append(
            f"{len(tools)} tools in tools.rs's PLACES, and Smart Objects, but {len(icons)} icons in "
            "images/icons: make the pictures again (the index test)"
        )
    rows = {}
    for line in text.splitlines():
        found = re.search(r"images/icons/([\w-]+)\.png", line)
        if line.startswith("|") and found:
            rows[found.group(1)] = line
    for icon in icons:
        row = rows.get(icon.stem)
        if row is None:
            errors.append(f"{icon.stem}: a tool with no row in the index's table")
        elif icon.stem != "smart-objects" and not re.search(r"\]\([\w-]+\.md\)", row):
            errors.append(f"{icon.stem}: its row in the index links to no page")

    total = 0
    for picture in sorted(IMAGES.rglob("*")):
        if picture.suffix not in (".png", ".gif"):
            continue
        size = picture.stat().st_size
        total += size
        name = picture.relative_to(ROOT)
        most, warn = (PNG_MOST, PNG_WARN) if picture.suffix == ".png" else (GIF_MOST, GIF_WARN)
        if size > most:
            errors.append(f"{name} is {size // KB} KB, over {most // KB} KB")
        elif size > warn:
            warnings.append(f"{name} is {size // KB} KB, over {warn // KB} KB")
        if picture.resolve() not in shown:
            warnings.append(f"{name} isn't shown on any page")
    if total > ALL_MOST:
        errors.append(f"the pictures come to {total // (KB * KB)} MB, over 30 MB")

    for warning in warnings:
        print(f"warning: {warning}")
    for error in errors:
        print(f"error: {error}")
    count = sum(1 for p in IMAGES.rglob("*") if p.suffix in (".png", ".gif"))
    print(f"{len(pages)} pages, {count} pictures, {total / (KB * KB):.1f} MB in all")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
