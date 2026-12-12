#!/usr/bin/env python3
"""Scatter Stars: an example extension for Broidy.

Broidy starts this program from its Extensions menu, in this folder,
with what it needs in the environment:

    BROIDY_MCP_URL   where Broidy's MCP server answers, for this run alone
    BROIDY_DESIGN    what the design it was run on goes by there
    BROIDY_PARAMS    what the person set in the window, as JSON

It works on the design with the server's tools, like any agent. What it
prints on standard error is shown while it runs (the last line), and is
why it failed if it ends with a status other than 0; what it prints on
standard output is said once it has ended well. All it changed is one
change in Broidy, which Undo takes back; where it fails or is cancelled,
the design is as it was.

Only Python's own library is used: nothing to install.
"""

import json
import math
import os
import random
import sys
import urllib.request

URL = os.environ["BROIDY_MCP_URL"]
DESIGN = os.environ["BROIDY_DESIGN"]
PARAMS = json.loads(os.environ.get("BROIDY_PARAMS") or "{}")

# (The server is on this computer: never through a proxy.)
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def call(tool, **arguments):
    """Calls one of the server's tools, and gives what it says."""
    message = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    }
    request = urllib.request.Request(
        URL,
        data=json.dumps(message).encode(),
        headers={"Content-Type": "application/json"},
    )
    with OPENER.open(request, timeout=60) as answer:
        said = json.load(answer)
    if "error" in said:
        sys.exit(said["error"].get("message", "The server refused."))
    result = said["result"]
    text = next((part["text"] for part in result.get("content", []) if part.get("type") == "text"), "")
    if result.get("isError"):
        sys.exit(text)
    try:
        return json.loads(text)
    except ValueError:
        return text


def main():
    count = int(PARAMS.get("count", 12))
    size = float(PARAMS.get("size", 8))
    thread = PARAMS.get("thread") or "#D4A017"
    outline = PARAMS.get("stitch") == "Outline"
    if PARAMS.get("same"):
        random.seed(count * 1000 + int(size * 10))

    design = call("get_design", design=DESIGN)
    wide, tall = design["hoop"]["width"], design["hoop"]["height"]
    reach = size / 2
    if wide < size + 4 or tall < size + 4:
        sys.exit(f"The hoop is too small for stars of {size:g} mm.")

    # What's there already, as circles to keep clear of.
    taken = []
    for thing in design.get("objects", []):
        bounds = thing.get("bounds")  # [left, top, right, bottom], or none
        if bounds:
            left, top, right, bottom = bounds
            taken.append(((left + right) / 2, (top + bottom) / 2, math.hypot(right - left, bottom - top) / 2))

    placed = 0
    for star in range(count):
        print(f"Star {star + 1} of {count}", file=sys.stderr, flush=True)
        for _ in range(400):
            x = random.uniform(-wide / 2 + reach + 2, wide / 2 - reach - 2)
            y = random.uniform(-tall / 2 + reach + 2, tall / 2 - reach - 2)
            if all(math.hypot(x - ox, y - oy) > reach + other + 1.5 for ox, oy, other in taken):
                break
        else:
            break
        taken.append((x, y, reach))
        call(
            "add_shape",
            design=DESIGN,
            shape={"kind": "star", "center": [round(x, 2), round(y, 2)], "outer": reach, "inner": reach * 0.4, "points": 5},
            stitch={"kind": "run", "bean": 3} if outline else {"kind": "fill"},
            thread=thread,
            name=f"Star {star + 1}",
        )
        placed += 1

    if placed == 0:
        sys.exit("There's no room left in the hoop for a star that size.")
    if placed < count:
        print(f"{placed} stars added: there was no room for the other {count - placed}.")
    else:
        print(f"{placed} stars added." if placed > 1 else "1 star added.")


if __name__ == "__main__":
    main()
