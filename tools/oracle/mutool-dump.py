#!/usr/bin/env python3
"""Dump `mutool draw -F stext` as the canonical glyph JSON.

This is a quick third opinion, not an acceptance oracle.  It is useful before
the pdfium dumper exists: it gives per-character origins in PDF user space
(after the top-down -> bottom-up flip) and makes a y-flip or font-scale bug
obvious in seconds.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("pdf", type=Path)
    parser.add_argument("page", type=int, nargs="?", default=1)
    parser.add_argument("--mutool", default="mutool")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    result = subprocess.run(
        [args.mutool, "draw", "-F", "stext", "-o", "-", str(args.pdf), str(args.page)],
        check=True,
        capture_output=True,
        text=True,
    )
    root = ET.fromstring(result.stdout)
    page = root.find("page")
    if page is None:
        raise SystemExit("mutool produced no <page>")
    height = float(page.attrib["height"])
    glyphs = []
    for char in page.iter("char"):
        x = float(char.attrib["x"])
        y = float(char.attrib["y"])
        quad = [float(value) for value in char.attrib.get("quad", "").split()]
        if len(quad) == 8:
            xs = quad[0::2]
            ys = quad[1::2]
            bbox = [min(xs), height - max(ys), max(xs), height - min(ys)]
        else:
            bbox = [x, height - y, x, height - y]
        glyphs.append(
            {
                "text": char.attrib.get("c", ""),
                "origin": [x, height - y],
                "bbox": bbox,
                "wmode": int(char.attrib.get("bidi", "0")) if False else None,
            }
        )
    print(
        json.dumps(
            {
                "page": args.page,
                "width": float(page.attrib["width"]),
                "height": height,
                "glyphs": glyphs,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
