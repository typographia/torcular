#!/usr/bin/env python3
"""Compare torcular item layout with pdf.js text items.

    torcular layout items in.pdf 1 > /tmp/torcular-items.json
    node tools/oracle/pdfjs-dump.mjs in.pdf 1 > /tmp/pdfjs.json
    tools/layout-items-diff.py --torcular /tmp/torcular-items.json \
        --pdfjs /tmp/pdfjs.json --tol 0.05

Both sides are item-level: torcular's items array and pdf.js's items with
str/transform.  Matching is by normalized text and origin (transform[4],
transform[5]), so this is the layout-comparison tool for translation (and
later LLM-OCR fusion), not a line-count check.
"""

from __future__ import annotations

import argparse
import json
import math
import re
import sys


def norm(text: str) -> str:
    return re.sub(r"\s+", " ", text or "").strip()


def load_torcular(path: str):
    data = json.load(open(path, encoding="utf-8"))
    if not isinstance(data, dict) or "items" not in data:
        raise SystemExit(f"{path}: not a torcular.layout-items payload")
    return data


def load_pdfjs(path: str):
    data = json.load(open(path, encoding="utf-8"))
    if isinstance(data, dict):
        return data.get("items", [])
    return data


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--torcular", required=True)
    parser.add_argument("--pdfjs", required=True)
    parser.add_argument("--tol", type=float, default=0.05)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    tor = load_torcular(args.torcular)
    pdf = load_pdfjs(args.pdfjs)
    ours = []
    for item in tor["items"]:
        matrix = item["matrix"]
        ours.append(
            {
                "text": norm(item.get("text", "")),
                "x": float(matrix[4]),
                "y": float(matrix[5]),
                "angle": float(item.get("angle_deg", 0.0)),
                "vertical": bool(item.get("vertical", False)),
                "eol": bool(item.get("eol", False)),
                "raw": item,
            }
        )
    theirs = []
    for item in pdf:
        transform = item.get("transform", [1, 0, 0, 1, 0, 0])
        theirs.append(
            {
                "text": norm(item.get("str", "")),
                "x": float(transform[4]),
                "y": float(transform[5]),
                "angle": math.degrees(math.atan2(transform[1], transform[0])),
                "vertical": False,
                "eol": bool(item.get("hasEOL", False)),
                "raw": item,
            }
        )
    ours = [item for item in ours if item["text"]]
    theirs = [item for item in theirs if item["text"]]

    radius = max(1e-6, args.tol)
    used = [False] * len(theirs)
    matched = []
    only_ours = []
    for item in ours:
        best = None
        best_distance = None
        for index, candidate in enumerate(theirs):
            if used[index] or candidate["text"] != item["text"]:
                continue
            distance = math.hypot(candidate["x"] - item["x"], candidate["y"] - item["y"])
            if distance <= radius and (best_distance is None or distance < best_distance):
                best = index
                best_distance = distance
        if best is None:
            only_ours.append(item)
            continue
        used[best] = True
        matched.append((item, theirs[best], best_distance))
    only_theirs = [item for index, item in enumerate(theirs) if not used[index]]

    eol_mismatch = [
        (left, right)
        for left, right, _ in matched
        if left["eol"] != right["eol"]
    ]
    report = {
        "schema": "torcular.layout-items-diff.v1",
        "torcular_items": len(ours),
        "pdfjs_items": len(theirs),
        "matched": len(matched),
        "only_torcular": len(only_ours),
        "only_pdfjs": len(only_theirs),
        "eol_mismatch": len(eol_mismatch),
        "max_matched_distance": max((d for _, _, d in matched), default=0.0),
    }
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        for key, value in report.items():
            if key != "schema":
                print(f"{key + ':':24} {value}")
        for item in only_ours[:20]:
            print(f"only torcular: {item['text']!r} @ ({item['x']:.3f},{item['y']:.3f}) angle={item['angle']:.1f}")
        for item in only_theirs[:20]:
            print(f"only pdf.js:  {item['text']!r} @ ({item['x']:.3f},{item['y']:.3f}) angle={item['angle']:.1f}")
        for left, right in eol_mismatch[:20]:
            print(
                f"eol torcular={left['eol']} pdf.js={right['eol']}: "
                f"{left['text']!r} @ ({left['x']:.3f},{left['y']:.3f})"
            )
    return 0 if not only_ours and not only_theirs else 1


if __name__ == "__main__":
    sys.exit(main())
