#!/usr/bin/env python3
"""Embroidery Cost: an extension for Broidy.

Says what the design costs to sew in thread. The person gives one
price, a spool's, and the metres there are in a spool; the rest is
worked out from the design:

    the thread    the metres the design takes
    the stitches  how many it has, and what every thousand of them
                  come to in thread
    the total     what that thread costs

It only reads the design (its `extension.json` doesn't say `changes`),
so Broidy refuses it every tool that would change anything. The
stitches and the thread are the ones Broidy itself counts, asked of its
`check_design`: the thread is the length sewn on the cloth, as the
production worksheet has it, without the bobbin's or what's cut off.

Broidy starts this program from its Extensions menu, in this folder,
with what it needs in the environment:

    BROIDY_MCP_URL   where Broidy's MCP server answers, for this run alone
    BROIDY_DESIGN    what the design it was run on goes by there
    BROIDY_PARAMS    what the person set in the window, as JSON
    BROIDY_LANGUAGE  the language Broidy is speaking
    BROIDY_WINDOW    set where what it prints is shown in its own window

It keeps its window (the `window` of its `extension.json`): Calculate
runs it, and what it prints on standard output is shown there, under
what it asks, a row for each line: what it is, how much, and a word on
it, with a tab between them, and `=` before the line that's the total.
A Broidy from before extensions kept a window doesn't set
BROIDY_WINDOW, and says what's printed in a notice: there it prints a
sentence a line.

Only Python's own library is used: nothing to install.
"""

import json
import math
import os
import re
import sys
import urllib.request

URL = os.environ["BROIDY_MCP_URL"]
DESIGN = os.environ["BROIDY_DESIGN"]
PARAMS = json.loads(os.environ.get("BROIDY_PARAMS") or "{}")

# (The server is on this computer: never through a proxy.)
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))

# How each language Broidy speaks says it: its words for the thread, the
# stitches and what they come to; what it puts between a number's
# thousands and at its point; how it writes an amount of money; and the
# currency that's its own, which Automatic stands for.
LANGUAGES = {
    "en": ("Thread", "Stitches", "Total", ",", ".", "{currency}{amount}", "$"),
    "pt": ("Linha", "Pontos", "Total", ".", ",", "{currency} {amount}", "R$"),
    "de": ("Garn", "Stiche", "Gesamt", ".", ",", "{amount} {currency}", "€"),
    "es": ("Hilo", "Puntadas", "Total", ".", ",", "{amount} {currency}", "€"),
    "fr": ("Fil", "Points", "Total", " ", ",", "{amount} {currency}", "€"),
    "it": ("Filo", "Punti", "Totale", ".", ",", "{amount} {currency}", "€"),
    "nl": ("Garen", "Steken", "Totaal", ".", ",", "{currency} {amount}", "€"),
    "pl": ("Nić", "Ściegi", "Razem", " ", ",", "{amount} {currency}", "zł"),
    "tr": ("İplik", "Dikişler", "Toplam", ".", ",", "{currency}{amount}", "₺"),
}
THREAD, STITCHES, TOTAL, APART, POINT, MONEY, OWN = LANGUAGES.get(
    os.environ.get("BROIDY_LANGUAGE", "en"), LANGUAGES["en"]
)
# The currency chosen in the window's list is said there with its sign
# between brackets, "Euro (€)": the sign is what's written. Automatic,
# which has none, is the language's own.
CHOSEN = re.search(r"\(([^()]+)\)\s*$", str(PARAMS.get("currency") or ""))
CURRENCY = CHOSEN.group(1).strip() if CHOSEN else OWN
# (One that ends in a letter, CHF or zł, stands clear of the amount
# where the language writes them together.)
if MONEY.startswith("{currency}{") and CURRENCY[-1:].isalpha():
    MONEY = "{currency} {amount}"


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


def written(number, places=0):
    """A number as the language writes it: 12,345.60 or 12.345,60."""
    whole, _, rest = f"{number:,.{places}f}".partition(".")
    whole = whole.replace(",", APART)
    return whole + POINT + rest if rest else whole


def money(amount, places=2):
    """An amount as the language writes money: $12.35 or R$ 12,35."""
    return MONEY.format(currency=CURRENCY, amount=written(amount, places))


def main():
    # (Said as it's written whatever the computer's own way with text is.)
    sys.stdout.reconfigure(encoding="utf-8")
    spool_price = float(PARAMS.get("spool_price", 10))
    spool_metres = float(PARAMS.get("spool_metres", 5000)) or 1.0

    # What Broidy counts in the design: its stitches, and the thread
    # they take, in metres.
    design = call("check_design", design=DESIGN)
    stitches = int(design.get("stitches", 0))
    metres = float(design.get("thread_metres", 0))

    # What that thread costs; and, to the cent, what's said as the total.
    cost = metres * spool_price / spool_metres
    cents = math.floor(cost * 100 + 0.5)

    # What's found: what it is, how much, and what it was worked out at.
    found = [(THREAD, f"{written(metres, 2)} m", f"{money(spool_price)} / {written(spool_metres)} m")]
    if stitches:
        # (A thousand stitches cost little: to the hundredth of a cent.)
        a_thousand = cost * 1000 / stitches
        found.append((STITCHES, written(stitches), f"{money(a_thousand, 4)} / {written(1000)}"))
    else:
        found.append((STITCHES, "0", ""))
    found.append((TOTAL, money(cents / 100), ""))

    windowed = bool(os.environ.get("BROIDY_WINDOW"))
    for what, much, note in found:
        if windowed:
            mark = "=" if what == TOTAL else ""
            print(mark + "\t".join(cell for cell in (what, much, note) if cell))
        elif note:
            print(f"{what}: {much} ({note})")
        else:
            print(f"{what}: {much}")


if __name__ == "__main__":
    main()
