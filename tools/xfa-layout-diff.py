#!/usr/bin/env python3
"""Compare the XFA layout spike with the checked-in goldens.

The spike emits page-space boxes (PDF user space, points) for borders and
single-line text runs.  This script renders nothing: it measures the ink in
each golden inside the predicted window and reports the geometric residual.

    tools/xfa-layout-diff.py --binary target/debug/examples/xfa_layout \
        --corpus /path/to/testing/corpus/xfa_specific
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

# Dark ink for text; the default widget fill (241,244,255) is lighter.
TEXT_INK = 200
# Border strokes include the lowered highlight (212,212,212).
BORDER_INK = 235


def run_layout(binary: Path, pdf: Path, page: int) -> dict:
    result = subprocess.run(
        [str(binary), str(pdf), str(page)],
        capture_output=True,
        text=True,
        timeout=60,
    )
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or "layout failed")
    return json.loads(result.stdout)


def to_pixels(rect, height):
    left, bottom, right, top = rect
    return left, height - top, right, height - bottom


def ink_bbox(gray, window, threshold):
    x0, y0, x1, y1 = window
    x0 = max(0, int(np.floor(x0)))
    y0 = max(0, int(np.floor(y0)))
    x1 = min(gray.shape[1], int(np.ceil(x1)))
    y1 = min(gray.shape[0], int(np.ceil(y1)))
    if x1 <= x0 or y1 <= y0:
        return None
    patch = gray[y0:y1, x0:x1]
    ys, xs = np.nonzero(patch < threshold)
    if len(xs) == 0:
        return None
    return (
        int(x0 + xs.min()),
        int(y0 + ys.min()),
        int(x0 + xs.max() + 1),
        int(y0 + ys.max() + 1),
    )


def border_metric(gray, item, page_height):
    left, top, right, bottom = to_pixels(item["rect"], page_height)
    pad = 4.0
    bbox = ink_bbox(
        gray,
        (left - pad, top - pad, right + pad, bottom + pad),
        BORDER_INK,
    )
    if bbox is None:
        return None
    return {
        "left": bbox[0] - left,
        "top": bbox[1] - top,
        "right": bbox[2] - right,
        "bottom": bbox[3] - bottom,
        "size": (right - left, bottom - top),
    }


def text_metric(gray, run, page_height):
    left, top, right, bottom = to_pixels(run["rect"], page_height)
    # Expand horizontally a little for side bearings, keep the line box
    # vertically (a descender may fall just outside it).
    bbox = ink_bbox(
        gray,
        (left - 1.0, top - 1.0, right + 3.0, bottom + 3.0),
        TEXT_INK,
    )
    if bbox is None:
        return None
    return {
        "dx": bbox[0] - run["origin_x"],
        "dy_center": ((bbox[1] + bbox[3]) / 2.0) - ((top + bottom) / 2.0),
        "ink": bbox,
        "predicted": (left, top, right, bottom),
    }


def golden_for(pdf: Path) -> Path:
    return pdf.with_name(pdf.stem + "_expected.pdf.0.png")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--pattern", default="**/*.pdf")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()

    pdfs = sorted(args.corpus.glob(args.pattern))
    report = []
    for pdf in pdfs:
        golden = golden_for(pdf)
        if not golden.exists():
            continue
        layout = run_layout(args.binary, pdf, 1)
        gray = np.asarray(Image.open(golden).convert("L"))
        page_height = layout["height"]
        entry = {"pdf": str(pdf.relative_to(args.corpus)), "items": []}
        for item in layout["items"]:
            if item["kind"] == "border" and item.get("ui") != "checkMark":
                metric = border_metric(gray, item, page_height)
                kind = "border"
            elif item["kind"] == "text" and item.get("ui") != "button":
                run = dict(item["text"])
                run["rect"] = item["rect"]
                metric = text_metric(gray, run, page_height)
                kind = "text"
            else:
                continue
            if metric is not None:
                entry["items"].append(
                    {
                        "kind": kind,
                        "name": item.get("name", ""),
                        "role": item.get("text", {}).get("role", ""),
                        "value": item.get("text", {}).get("value", ""),
                        "metric": metric,
                    }
                )
        report.append(entry)

    for entry in report:
        print("=" * 78)
        print(entry["pdf"])
        for item in entry["items"]:
            metric = item["metric"]
            label = f'{item["kind"]:6} {item["name"]:14} {item["role"]:7} {item["value"][:24]!r}'
            if item["kind"] == "border":
                print(
                    f'  {label}  dL={metric["left"]:+.2f} dT={metric["top"]:+.2f} '
                    f'dR={metric["right"]:+.2f} dB={metric["bottom"]:+.2f}'
                )
            else:
                print(
                    f'  {label}  dx={metric["dx"]:+.2f} dyc={metric["dy_center"]:+.2f}'
                )

    borders = [
        item["metric"]
        for entry in report
        for item in entry["items"]
        if item["kind"] == "border"
    ]
    texts = [
        item["metric"]
        for entry in report
        for item in entry["items"]
        if item["kind"] == "text"
    ]
    print("=" * 78)
    if borders:
        for key in ("left", "top", "right", "bottom"):
            values = np.array([abs(metric[key]) for metric in borders])
            print(f"border |d{key}|: mean={values.mean():.2f} max={values.max():.2f} n={len(values)}")
    if texts:
        dx = np.array([abs(metric["dx"]) for metric in texts])
        dy = np.array([abs(metric["dy_center"]) for metric in texts])
        print(f"text |dx|:      mean={dx.mean():.2f} max={dx.max():.2f} n={len(dx)}")
        print(f"text |dy_center|: mean={dy.mean():.2f} max={dy.max():.2f} n={len(dy)}")

    if args.json:
        args.json.write_text(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
