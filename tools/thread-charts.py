#!/usr/bin/env python3
"""Takes the makers' charts of threads that libembroidery has and writes
them to engine/src/threads/chart_data.rs.

    tools/thread-charts.py path/to/libembroidery/thread-color.c

libembroidery (https://github.com/Embroidermodder/libembroidery, zlib
license) keeps each chart as a C function that answers a color with its
number in the chart, and another with its name. Where one color is two
threads, the second is there as a comment: those are read too. Threads the
file has no color for are left out.
"""
import re
import sys

# What each is called here and there, and how many digits its numbers are
# written with (Isacord's are four: 0020).
CHARTS = [
    ("ISACORD_POLYESTER", "Isacord_Polyester", 4),
    ("SULKY_RAYON", "Sulky_Rayon", 0),
    ("ROBISON_ANTON_RAYON", "RobisonAnton_Rayon", 0),
]


def answers(source, kind, chart, value):
    """What a function answers each color with: [(color, answer)]."""
    found = re.search(r"%s_%s\(unsigned int color\)\n\{(.*?)\n\}" % (kind, chart), source, re.S)
    body = found.group(1) if found else ""
    live = re.findall(r"^\s*case 0x([0-9A-Fa-f]{8}):\s*\n\s*return\s+%s;" % value, body, re.M)
    doubled = re.findall(r"/\*\s*case 0x([0-9A-Fa-f]{8}):\s*return\s+%s;" % value, body)
    return [(int(color[2:], 16), answer) for color, answer in live + doubled]


def main():
    source = open(sys.argv[1], encoding="utf-8").read()
    out = [
        "//! Makers' charts of threads, from libembroidery's thread-color.c",
        "//! (<https://github.com/Embroidermodder/libembroidery>, zlib license,",
        "//! Copyright (c) 2018 Embroidermodder and Josh Varga): each thread's",
        "//! color, its number in the chart, and its name where the chart has one.",
        "//!",
        "//! Made by tools/thread-charts.py: not to be changed by hand.",
        "",
    ]
    for constant, chart, digits in CHARTS:
        numbers = answers(source, "getNum", chart, r"(\d+)")
        names = answers(source, "getName", chart, r'"([^"]*)"')
        # A thread is a color and a number; its name is the one given for
        # that color in the same place among the names.
        threads = []
        named = list(names)
        for color, number in numbers:
            name = ""
            for index, (other, called) in enumerate(named):
                if other == color:
                    name = called
                    del named[index]
                    break
            threads.append((int(number), color, name))
        threads = sorted(set(threads))
        out.append("/// (0xRRGGBB, number, name), in number order.")
        out.append("pub static %s: [(u32, &str, &str); %d] = [" % (constant, len(threads)))
        for number, color, name in threads:
            out.append('    (0x%06X, "%0*d", "%s"),' % (color, digits, number, name.replace('"', "'")))
        out.append("];")
        out.append("")
    open("engine/src/threads/chart_data.rs", "w", encoding="utf-8").write("\n".join(out))
    print("wrote engine/src/threads/chart_data.rs")


if __name__ == "__main__":
    main()
