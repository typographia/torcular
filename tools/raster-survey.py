#!/usr/bin/env python3
"""Render every corpus page three ways and report the parity buckets.

Each fixture in pdfium's corpus ships a golden PNG.  This script renders the
same page with Torcular and with the live pdfium oracle ('pdfium-dump --ppm')
at the golden's own resolution, then compares all three images:

    T = Torcular, P = live pdfium, G = checked-in golden

    both          MAE(T,P) <= 0.005 and MAE(T,G) <= 0.005
    pdfium-only   only the comparison against the live raster passes
    golden-only   only the comparison against the golden passes
    neither       the page is its own backlog entry

The two references are not interchangeable: the goldens were produced by an
older pdfium build, so a page can sit in "pdfium-only" with the two
references disagreeing with each other by 0.006-0.0095.  Report MAE(P,G)
alongside so a row is never read as our regression when it is theirs.

Canvas convention: the three images are cropped to their common top-left
extent.  pdfium's harness truncates 'page_size * scale' while pdfium-dump
and Torcular round up, so a fractional page size can differ by one row or
column; cropping keeps that from being scored.  Because the buckets use a
hard 0.005 threshold, a different convention moves a handful of pages that
sit on the line, so compare runs made with this script, not with ad-hoc
one-liners.

    tools/raster-survey.py --corpus ../refs/engines/pdfium/testing/corpus
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

SCRIPT_DIR = Path(__file__).resolve().parent
MICRO = 1_000_000.0
THRESHOLD = 0.005


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=0, help="0 means every pair")
    parser.add_argument("--jobs", type=int, default=8)
    parser.add_argument(
        "--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular"
    )
    parser.add_argument("--oracle", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump")
    parser.add_argument("--json", type=Path, help="write the per-page numbers here")
    parser.add_argument("--worst", type=int, default=10)
    return parser.parse_args()


def run(command: list[str], env: dict[str, str] | None) -> subprocess.CompletedProcess[str] | None:
    try:
        return subprocess.run(
            command, capture_output=True, text=True, timeout=300, errors="replace", env=env
        )
    except (OSError, subprocess.TimeoutExpired):
        return None


def render_one(pair: tuple[Path, Path], args: argparse.Namespace) -> dict[str, object]:
    pdf, golden = pair
    env = dict(os.environ, TORCULAR_SYSTEM_FONTS="0")
    dumped = run([str(args.torcular), "layout", "dump", str(pdf), "1"], env)
    if dumped is None or dumped.returncode != 0:
        return {"name": pdf.name, "error": "layout"}
    try:
        page = json.loads(dumped.stdout)
    except json.JSONDecodeError:
        return {"name": pdf.name, "error": "layout json"}
    box = page.get("page_box", {})
    crop = box.get("crop") or box.get("media")
    if not crop:
        return {"name": pdf.name, "error": "no page box"}
    width = (crop["right"] - crop["left"]) / MICRO
    height = (crop["top"] - crop["bottom"]) / MICRO
    rotate = int(box.get("rotate") or 0)
    with Image.open(golden) as image:
        golden_width = image.size[0]
    extent = height if rotate % 180 == 90 else width
    dpi = max(1, round(golden_width * 72.0 / extent))

    with tempfile.TemporaryDirectory() as temp:
        render = Path(temp) / "render.png"
        raster = Path(temp) / "oracle.ppm"
        ours = run(
            [str(args.torcular), "render", str(pdf), "1", "--out", str(render), "--dpi", str(dpi)],
            env,
        )
        if ours is None or ours.returncode != 0 or not render.exists():
            return {"name": pdf.name, "error": "render"}
        theirs = run(
            [str(args.oracle), "--ppm", str(raster), "--dpi", str(dpi), str(pdf), "1"], None
        )
        if theirs is None or theirs.returncode != 0 or not raster.exists():
            return {"name": pdf.name, "error": "oracle"}
        t = np.asarray(Image.open(render).convert("RGB"), dtype=np.int16)
        p = np.asarray(Image.open(raster).convert("RGB"), dtype=np.int16)
        g = np.asarray(Image.open(golden).convert("RGB"), dtype=np.int16)

    rows = min(t.shape[0], p.shape[0], g.shape[0])
    cols = min(t.shape[1], p.shape[1], g.shape[1])
    t, p, g = t[:rows, :cols], p[:rows, :cols], g[:rows, :cols]

    def mae(a: np.ndarray, b: np.ndarray) -> float:
        return float(np.abs(a - b).mean() / 255.0)

    return {"name": pdf.name, "tp": mae(t, p), "tg": mae(t, g), "pg": mae(p, g)}


def main() -> int:
    args = parse_args()
    pairs = []
    for golden in sorted(args.corpus.rglob("*_expected.pdf.0.png")):
        if "_expected_skia" in golden.name or "_expected_mac" in golden.name:
            continue
        pdf = golden.with_name(golden.name.replace("_expected.pdf.0.png", ".pdf"))
        if pdf.exists():
            pairs.append((pdf, golden))
        if args.limit and len(pairs) >= args.limit:
            break
    if not pairs:
        print("no golden pairs found")
        return 1

    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        rows = list(pool.map(lambda pair: render_one(pair, args), pairs))

    buckets = {"both": 0, "pdfium-only": 0, "golden-only": 0, "neither": 0}
    scored = [row for row in rows if "tp" in row]
    for row in scored:
        pdf_ok = row["tp"] <= THRESHOLD
        golden_ok = row["tg"] <= THRESHOLD
        if pdf_ok and golden_ok:
            buckets["both"] += 1
        elif pdf_ok:
            buckets["pdfium-only"] += 1
        elif golden_ok:
            buckets["golden-only"] += 1
        else:
            buckets["neither"] += 1

    errors = [row for row in rows if "error" in row]
    tp = np.array([row["tp"] for row in scored])
    print(f"pages {len(scored)}  unscored {len(errors)}")
    print("  ".join(f"{name} {count}" for name, count in buckets.items()))
    print(
        f"MAE vs pdfium  mean {tp.mean():.5f}  median {np.median(tp):.5f}  "
        f"p90 {np.percentile(tp, 90):.5f}  p99 {np.percentile(tp, 99):.5f}  max {tp.max():.4f}"
    )
    worst = sorted(scored, key=lambda row: row["tp"], reverse=True)[: args.worst]
    for row in worst:
        print(
            f"  {row['tp']:.5f}  vs golden {row['tg']:.5f}  "
            f"pdfium vs golden {row['pg']:.5f}  {row['name']}"
        )
    for row in errors:
        print(f"  unscored {row['error']}: {row['name']}")
    if args.json:
        args.json.write_text(json.dumps(rows))
        print(f"wrote {args.json}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
