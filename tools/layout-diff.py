#!/usr/bin/env python3
"""Compare Torcular's `layout dump` with the mutool quick oracle.

The acceptance oracles are pdfium (character geometry) and pdf.js (text
runs).  This tool exists so a y-flip, a double-applied font scale or a missed
TJ adjustment is caught before the full harness is wired.

    tools/oracle/mutool-dump.py sample.pdf 1 > /tmp/oracle.json
    torcular layout dump sample.pdf 1 > /tmp/rust.json
    tools/layout-diff.py --rust /tmp/rust.json --oracle /tmp/oracle.json --tol 0.05
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rust", type=Path, required=True)
    parser.add_argument("--oracle", type=Path, required=True)
    parser.add_argument("--tol", type=float, default=0.05, help="points")
    parser.add_argument("--limit", type=int, default=20)
    parser.add_argument("--fail", action="store_true")
    return parser.parse_args()


def rust_glyphs(path: Path) -> list[dict]:
    data = json.loads(path.read_text(errors="replace"))
    glyphs = []
    for glyph in data.get("glyphs", []):
        origin = glyph.get("origin", {})
        bbox = glyph.get("bbox_tight", {})
        glyphs.append(
            {
                "text": glyph.get("text", ""),
                "gid": glyph.get("gid", 0),
                "paint_duplicate": glyph.get("flags", {}).get("paint_duplicate", False),
                "origin": [origin.get("x", 0) / 1_000_000, origin.get("y", 0) / 1_000_000],
                "bbox": [
                    bbox.get("left", 0) / 1_000_000,
                    bbox.get("bottom", 0) / 1_000_000,
                    bbox.get("right", 0) / 1_000_000,
                    bbox.get("top", 0) / 1_000_000,
                ],
            }
        )
    return glyphs


def main() -> int:
    args = parse_args()
    rust = rust_glyphs(args.rust)
    oracle = json.loads(args.oracle.read_text(errors="replace"))["glyphs"]
    # mutool emits points; the pdfium dumper emits micro-points.  Normalise
    # the latter so both feed the same comparison.  Check both axes: a page
    # whose first glyph is at x=0 still has a micro-point y coordinate.
    if oracle and any(
        abs(value) > 100_000 for glyph in oracle for value in glyph["origin"]
    ):
        for glyph in oracle:
            glyph["origin"] = [value / 1_000_000 for value in glyph["origin"]]

    # Spaces are synthetic in both layers and are not in the content stream;
    # exclude them from glyph-to-glyph geometry alignment.
    # Control-only text (notably the \x03 placeholders pdfium emits for some
    # missing simple-font glyphs) is not a glyph-geometry signal.
    def visible_text(glyph: dict) -> bool:
        if glyph.get("paint_duplicate", False):
            return False
        # A U+FFFD from a zero glyph id is the simple-font fallback for a
        # control code and has no oracle counterpart.  A U+FFFD from a real
        # CID is a visible glyph whose text mapping is missing; keep it so its
        # geometry can still align with pdfium.
        return any(
            ch.isprintable()
            and not ch.isspace()
            and (ch != "\ufffd" or glyph.get("gid", 0) != 0)
            for ch in glyph["text"]
        )

    rust = [glyph for glyph in rust if visible_text(glyph)]
    oracle = [glyph for glyph in oracle if visible_text(glyph)]
    if not rust and not oracle:
        print("rust glyphs:   0")
        print("oracle glyphs: 0")
        print("status:        PASS (no non-space glyphs)")
        return 0

    # Align by origin, not by array index: pdfium/pdf.js/mutool may reorder
    # glyphs for reading order, and a single ligature shifts every index after
    # it.  Quantise to 0.001 pt and allow a two-unit search radius.
    def key(point: list[float]) -> tuple[int, int]:
        return (round(point[0] * 1000), round(point[1] * 1000))

    buckets: dict[tuple[int, int], list[dict]] = {}
    for glyph in oracle:
        buckets.setdefault(key(glyph["origin"]), []).append(glyph)

    matched = []
    unmatched_rust = []
    for glyph in rust:
        found = None
        fallback = None
        base_x, base_y = key(glyph["origin"])
        # Search the requested tolerance, not a fixed number of micro-point
        # units.  Oracle rounding and font-metric fallbacks commonly differ by
        # a few thousandths of a point.
        radius = max(2, int(math.ceil(args.tol * 1000.0)))
        # `ActualText` puts every replacement character at the span origin.
        # Several characters therefore share one origin bucket, and pdfium may
        # reorder them for bidi.  Prefer the glyph whose text also matches
        # before falling back to any glyph in the same origin bucket.
        for dx in range(-radius, radius + 1):
            for dy in range(-radius, radius + 1):
                bucket = buckets.get((base_x + dx, base_y + dy))
                if not bucket:
                    continue
                match_index = next(
                    (
                        index
                        for index in range(len(bucket) - 1, -1, -1)
                        if bucket[index]["text"] == glyph["text"]
                    ),
                    None,
                )
                if match_index is not None:
                    found = bucket.pop(match_index)
                    break
                if fallback is None:
                    fallback = bucket
            if found is not None:
                break
        if found is None and fallback is not None:
            found = fallback.pop()
        if found is None:
            unmatched_rust.append(glyph)
            continue
        dx = glyph["origin"][0] - found["origin"][0]
        dy = glyph["origin"][1] - found["origin"][1]
        matched.append((math.hypot(dx, dy), glyph, found))

    unmatched_oracle = sum(len(bucket) for bucket in buckets.values())
    deltas = [item[0] for item in matched]
    text_mismatches = sum(1 for _, left, right in matched if left["text"] != right["text"])
    mean = sum(deltas) / len(deltas) if deltas else 0.0
    p95 = sorted(deltas)[int(len(deltas) * 0.95)] if deltas else 0.0
    maximum = max(deltas) if deltas else 0.0
    coverage = len(matched) / max(1, len(rust))
    oracle_coverage = len(matched) / max(1, len(oracle))
    ok = coverage >= 0.99 and oracle_coverage >= 0.99 and maximum <= args.tol

    print(f"rust glyphs:   {len(rust)}")
    print(f"oracle glyphs: {len(oracle)}")
    print(
        f"matched:       {len(matched)} "
        f"(rust {coverage:.2%}, oracle {oracle_coverage:.2%})"
    )
    print(f"unmatched:     rust={len(unmatched_rust)} oracle={unmatched_oracle}")
    print(f"text mismatch: {text_mismatches} (geometry is still compared)")
    print(f"mean delta:    {mean:.6f} pt")
    print(f"p95 delta:     {p95:.6f} pt")
    print(f"max delta:     {maximum:.6f} pt (tol {args.tol})")
    print(f"status:        {'PASS' if ok else 'FAIL'}")

    matched.sort(reverse=True, key=lambda item: item[0])
    for distance, left, right in matched[: args.limit]:
        print(
            f"  {left['text']!r} vs {right['text']!r}  "
            f"delta={distance:.6f}  rust=({left['origin'][0]:.4f},{left['origin'][1]:.4f}) "
            f"oracle=({right['origin'][0]:.4f},{right['origin'][1]:.4f})"
        )
    for glyph in unmatched_rust[: min(5, len(unmatched_rust))]:
        print(f"  unmatched rust: {glyph['text']!r} at {glyph['origin']}")

    return 1 if args.fail and not ok else 0


if __name__ == "__main__":
    raise SystemExit(main())
