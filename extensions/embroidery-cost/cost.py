#!/usr/bin/env python3
"""Embroidery Cost: an extension for Broidy.

Says what the design costs to sew in thread. The person gives one
price, a spool's, and the metres there are in a spool; and, where they
want them, how much bobbin thread goes under the top thread (a share
of it, at the spool's price), how many pieces are to be sewn, and what
the order costs besides, once (setting up, say). The rest is worked
out from the design:

    the thread    the metres the design takes
    the bobbin    the metres of bobbin thread under them
    the stitches  how many it has, and what every thousand of them
                  come to in thread, the bobbin's with it
    one piece     what one costs, with its share of the fixed costs
                  (where there are several)
    the total     what the thread of them all costs, and the fixed
                  costs once

Set as it is at first (no bobbin, one piece, no fixed costs), it says
what it said before it asked them: the thread, the stitches and the
total, and the same figures.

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

# How each language Broidy speaks says it: its words for each row and
# for what's said under it; what it puts between a number's thousands
# and at its point; how it writes an amount of money and a share; and
# the currency that's its own, which Automatic stands for. ("few" is
# Polish's other word for so many pieces: 2, 3, 4, 22..., not 12 to 14.)
LANGUAGES = {
    "en": {
        "thread": "Thread",
        "bobbin": "Bobbin",
        "of_thread": "{share} of the thread",
        "stitches": "Stitches",
        "one": "One piece",
        "its_share": "with its share of the fixed costs",
        "total": "Total",
        "pieces": "{n} pieces",
        "fixed": "fixed costs {money}",
        "apart": ",",
        "point": ".",
        "money": "{currency}{amount}",
        "share": "{n}%",
        "own": "$",
    },
    "pt": {
        "thread": "Linha",
        "bobbin": "Bobina",
        "of_thread": "{share} da linha",
        "stitches": "Pontos",
        "one": "Uma peça",
        "its_share": "com sua parte dos custos fixos",
        "total": "Total",
        "pieces": "{n} peças",
        "fixed": "custos fixos {money}",
        "apart": ".",
        "point": ",",
        "money": "{currency} {amount}",
        "share": "{n}%",
        "own": "R$",
    },
    "de": {
        "thread": "Garn",
        "bobbin": "Unterfaden",
        "of_thread": "{share} des Garns",
        "stitches": "Stiche",
        "one": "Ein Stück",
        "its_share": "mit seinem Anteil an den Fixkosten",
        "total": "Gesamt",
        "pieces": "{n} Stück",
        "fixed": "Fixkosten {money}",
        "apart": ".",
        "point": ",",
        "money": "{amount} {currency}",
        "share": "{n} %",
        "own": "€",
    },
    "es": {
        "thread": "Hilo",
        "bobbin": "Bobina",
        "of_thread": "{share} del hilo",
        "stitches": "Puntadas",
        "one": "Una pieza",
        "its_share": "con su parte de los costes fijos",
        "total": "Total",
        "pieces": "{n} piezas",
        "fixed": "costes fijos {money}",
        "apart": ".",
        "point": ",",
        "money": "{amount} {currency}",
        "share": "{n} %",
        "own": "€",
    },
    "fr": {
        "thread": "Fil",
        "bobbin": "Canette",
        "of_thread": "{share} du fil",
        "stitches": "Points",
        "one": "Une pièce",
        "its_share": "avec sa part des frais fixes",
        "total": "Total",
        "pieces": "{n} pièces",
        "fixed": "frais fixes {money}",
        "apart": " ",
        "point": ",",
        "money": "{amount} {currency}",
        "share": "{n} %",
        "own": "€",
    },
    "it": {
        "thread": "Filo",
        "bobbin": "Spolina",
        "of_thread": "{share} del filo",
        "stitches": "Punti",
        "one": "Un pezzo",
        "its_share": "con la sua quota dei costi fissi",
        "total": "Totale",
        "pieces": "{n} pezzi",
        "fixed": "costi fissi {money}",
        "apart": ".",
        "point": ",",
        "money": "{amount} {currency}",
        "share": "{n}%",
        "own": "€",
    },
    "nl": {
        "thread": "Garen",
        "bobbin": "Onderdraad",
        "of_thread": "{share} van het garen",
        "stitches": "Steken",
        "one": "Eén stuk",
        "its_share": "met zijn deel van de vaste kosten",
        "total": "Totaal",
        "pieces": "{n} stuks",
        "fixed": "vaste kosten {money}",
        "apart": ".",
        "point": ",",
        "money": "{currency} {amount}",
        "share": "{n}%",
        "own": "€",
    },
    "pl": {
        "thread": "Nić",
        "bobbin": "Nić dolna",
        "of_thread": "{share} nici",
        "stitches": "Ściegi",
        "one": "Jedna sztuka",
        "its_share": "z jej częścią kosztów stałych",
        "total": "Razem",
        "pieces": "{n} sztuk",
        "few": "{n} sztuki",
        "fixed": "koszty stałe {money}",
        "apart": " ",
        "point": ",",
        "money": "{amount} {currency}",
        "share": "{n}%",
        "own": "zł",
    },
    "tr": {
        "thread": "İplik",
        "bobbin": "Alt iplik",
        "of_thread": "ipliğe göre {share}",
        "stitches": "Dikişler",
        "one": "Bir parça",
        "its_share": "sabit maliyetlerdeki payıyla",
        "total": "Toplam",
        "pieces": "{n} parça",
        "fixed": "sabit maliyetler {money}",
        "apart": ".",
        "point": ",",
        "money": "{currency}{amount}",
        "share": "%{n}",
        "own": "₺",
    },
}
SAID = LANGUAGES.get(os.environ.get("BROIDY_LANGUAGE", "en"), LANGUAGES["en"])
APART, POINT, MONEY = SAID["apart"], SAID["point"], SAID["money"]
# The currency chosen in the window's list is said there with its sign
# between brackets, "Euro (€)": the sign is what's written. Automatic,
# which has none, is the language's own.
CHOSEN = re.search(r"\(([^()]+)\)\s*$", str(PARAMS.get("currency") or ""))
CURRENCY = CHOSEN.group(1).strip() if CHOSEN else SAID["own"]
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


def share(percent):
    """A share as the language writes it, to the hundredth at most:
    40%, 33,5 % or %40."""
    figure = written(percent, 2)
    if POINT in figure:
        figure = figure.rstrip("0").rstrip(POINT)
    return SAID["share"].format(n=figure)


def pieces_said(pieces):
    """So many pieces, in the language's words for them."""
    few = SAID.get("few")
    if few and pieces % 10 in (2, 3, 4) and pieces % 100 not in (12, 13, 14):
        return few.format(n=written(pieces))
    return SAID["pieces"].format(n=written(pieces))


def cents(amount):
    """An amount to the cent, a half going up."""
    return math.floor(amount * 100 + 0.5)


def main():
    # (Said as it's written whatever the computer's own way with text is.)
    sys.stdout.reconfigure(encoding="utf-8")
    spool_price = float(PARAMS.get("spool_price", 10))
    spool_metres = float(PARAMS.get("spool_metres", 5000)) or 1.0
    # The bobbin's thread, as a share of the top thread (none, as it was
    # before this was asked), at the spool's price; how many pieces (a
    # whole number, one at least); and what the order costs besides,
    # once, however many pieces it has.
    bobbin_share = max(float(PARAMS.get("bobbin", 0)), 0.0)
    pieces = max(math.floor(float(PARAMS.get("pieces", 1)) + 0.5), 1)
    fixed = cents(max(float(PARAMS.get("fixed_costs", 0)), 0.0))

    # What Broidy counts in the design: its stitches, and the thread
    # they take, in metres.
    design = call("check_design", design=DESIGN)
    stitches = int(design.get("stitches", 0))
    metres = float(design.get("thread_metres", 0))

    # The bobbin's thread under that, and what the thread of a piece
    # costs, the bobbin's with it. To the cent: the thread of all the
    # pieces and the fixed costs once, which is the total; and a piece's
    # share of that.
    bobbin = metres * bobbin_share / 100
    cost = (metres + bobbin) * spool_price / spool_metres
    total = cents(cost * pieces) + fixed
    one = (2 * total + pieces) // (2 * pieces)

    # What's found: what it is, how much, and what it was worked out at,
    # or what's in it. (A row where it says something: as it is at first,
    # the thread, the stitches and the total.)
    found = [(SAID["thread"], f"{written(metres, 2)} m", f"{money(spool_price)} / {written(spool_metres)} m")]
    if bobbin_share:
        found.append((SAID["bobbin"], f"{written(bobbin, 2)} m", SAID["of_thread"].format(share=share(bobbin_share))))
    if stitches:
        # (A thousand stitches cost little: to the hundredth of a cent.)
        a_thousand = cost * 1000 / stitches
        found.append((SAID["stitches"], written(stitches), f"{money(a_thousand, 4)} / {written(1000)}"))
    else:
        found.append((SAID["stitches"], "0", ""))
    if pieces > 1:
        found.append((SAID["one"], money(one / 100), SAID["its_share"] if fixed else ""))
    in_total = [pieces_said(pieces)] if pieces > 1 else []
    if fixed:
        in_total.append(SAID["fixed"].format(money=money(fixed / 100)))
    found.append((SAID["total"], money(total / 100), " · ".join(in_total)))

    windowed = bool(os.environ.get("BROIDY_WINDOW"))
    for place, (what, much, note) in enumerate(found):
        if windowed:
            mark = "=" if place == len(found) - 1 else ""
            print(mark + "\t".join(cell for cell in (what, much, note) if cell))
        elif note:
            print(f"{what}: {much} ({note})")
        else:
            print(f"{what}: {much}")


if __name__ == "__main__":
    main()
