#!/usr/bin/env python3
"""Render a corpus three ways and report the pairwise differences.

    T = Torcular, P = live pdfium (pdfium-dump), M = PyMuPDF

Two references, one comparison: MAE(T,P) says how close we are to the raster
oracle, MAE(P,M) is the floor any two engines reach on that page (different
font rasterisers, AA and hinting), and MAE(T,M) shows whether we sit on the
same side of that floor as pdfium.  PyMuPDF is MuPDF, the same engine as
mutool; it is a third *opinion*, not a second vote for MuPDF.

    tools/three-way-sweep.py --corpus ../test-corpus --dpi 72
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

SCRIPT_DIR = Path(__file__).resolve().parent
MICRO = 1_000_000.0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, default=SCRIPT_DIR.parent.parent / "test-corpus")
    parser.add_argument("--dpi", type=int, default=72)
    parser.add_argument("--limit", type=int, default=0, help="0 means every PDF")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular")
    parser.add_argument("--pdfium", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump")
    parser.add_argument("--pymupdf", type=Path, default=SCRIPT_DIR / "oracle/pymupdf-raster.py")
    parser.add_argument("--json", type=Path, help="write the per-page numbers here")
    parser.add_argument("--worst", type=int, default=10)
    return parser.parse_args()


def run(command: list[str], env: dict[str, str] | None = None, timeout: int = 300):
    try:
        return subprocess.run(command, capture_output=True, text=True, errors="replace",
                              timeout=timeout, env=env)
    except (OSError, subprocess.TimeoutExpired):
        return None


def render_one(pdf: Path, args: argparse.Namespace) -> dict[str, object]:
    env = dict(os.environ, TORCULAR_SYSTEM_FONTS="0")
    dpi = str(args.dpi)
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        t_path, p_path, m_path = temp / "t.png", temp / "p.ppm", temp / "m.ppm"
        ours = run([str(args.torcular), "render", str(pdf), "1", "--out", str(t_path), "--dpi", dpi], env)
        if ours is None or ours.returncode != 0 or not t_path.exists():
            return {"name": pdf.name, "error": "render"}
        theirs = run([str(args.pdfium), "--ppm", str(p_path), "--dpi", dpi, str(pdf), "1"])
        if theirs is None or theirs.returncode != 0 or not p_path.exists():
            return {"name": pdf.name, "error": "pdfium"}
        other = run([sys.executable, str(args.pymupdf), str(m_path), "--dpi", dpi, str(pdf), "1"])
        if other is None or other.returncode != 0 or not m_path.exists():
            return {"name": pdf.name, "error": "pymupdf"}
        t = np.asarray(Image.open(t_path).convert("RGB"), dtype=np.int16)
        p = np.asarray(Image.open(p_path).convert("RGB"), dtype=np.int16)
        m = np.asarray(Image.open(m_path).convert("RGB"), dtype=np.int16)

    rows = min(t.shape[0], p.shape[0], m.shape[0])
    cols = min(t.shape[1], p.shape[1], m.shape[1])
    t, p, m = t[:rows, :cols], p[:rows, :cols], m[:rows, :cols]

    def mae(a: np.ndarray, b: np.ndarray) -> float:
        return float(np.abs(a - b).mean() / 255.0)

    return {
        "name": pdf.name,
        "tp": mae(t, p),
        "tm": mae(t, m),
        "pm": mae(p, m),
        "size": f"{cols}x{rows}",
    }


def percentile(values: list[float], q: float) -> float:
    ordered = sorted(values)
    if not ordered:
        return 0.0
    index = min(len(ordered) - 1, max(0, int(round(q * (len(ordered) - 1)))))
    return ordered[index]


def main() -> int:
    args = parse_args()
    pdfs = sorted(args.corpus.glob("*.pdf"))
    if args.limit:
        pdfs = pdfs[: args.limit]
    with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        rows = list(pool.map(lambda pdf: render_one(pdf, args), pdfs))
    failed = [row for row in rows if "error" in row]
    rows = [row for row in rows if "error" not in row]
    for row in failed:
        print(f"skip  {row['name']}  ({row['error']})")
    if not rows:
        return 1
    for key, label in (("tp", "ours vs pdfium"), ("tm", "ours vs PyMuPDF"), ("pm", "pdfium vs PyMuPDF")):
        values = [float(row[key]) for row in rows]
        print(
            f"{label:20s} mean {np.mean(values):.5f}  median {np.median(values):.5f}"
            f"  p90 {percentile(values, 0.90):.5f}  max {max(values):.5f}"
        )
    worst = sorted(rows, key=lambda row: float(row["tp"]) - float(row["pm"]), reverse=True)
    print("\nlargest gap over the two-engine floor (ours - pdfium vs PyMuPDF):")
    for row in worst[: args.worst]:
        print(
            f"  {float(row['tp']):.5f}  {float(row['tm']):.5f}  {float(row['pm']):.5f}"
            f"  {row['size']:>11s}  {row['name']}"
        )
    print(f"\npages {len(rows)}  skipped {len(failed)}")
    if args.json:
        args.json.write_text(json.dumps(rows, indent=1))
        print(f"wrote {args.json}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
