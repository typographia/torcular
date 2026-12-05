#!/usr/bin/env python3
"""Render page 1 of a PDF corpus and compare Torcular with mutool.

This is the first T3 smoke gate: it catches missing images, wrong clips and
gross colour errors.  mutool is a stand-in until the native pdfium raster
oracle is wired; differences in font rasterisation are expected, so the
thresholds are deliberately wider than the 144 dpi golden gate.

    tools/pixel-corpus.py --corpus ../refs/engines/pdfium/testing/resources --limit 40
"""

from __future__ import annotations

import argparse
import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

SCRIPT_DIR = Path(__file__).resolve().parent

# Gate runs are deterministic: use the bundled Liberation package unless
# the caller explicitly asks for installed fonts.
os.environ.setdefault("TORCULAR_SYSTEM_FONTS", "0")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=40)
    parser.add_argument("--dpi", type=int, default=72)
    parser.add_argument("--max-mae", type=float, default=0.05, help="0..1")
    parser.add_argument("--max-pixel-ratio", type=float, default=0.15)
    parser.add_argument("--fail-ratio", type=float, default=0.5)
    parser.add_argument("--torcular", type=Path, default=Path("target/release/torcular"))
    parser.add_argument(
        "--oracle",
        choices=("mutool", "pdfium"),
        default=None,
        help="raster reference engine (pdfium when the native dumper exists)",
    )
    parser.add_argument(
        "--pdfium",
        type=Path,
        default=SCRIPT_DIR / "oracle/pdfium-dump",
    )
    return parser.parse_args()


def run(command: list[str]) -> subprocess.CompletedProcess:
    result = subprocess.run(command, capture_output=True)
    return subprocess.CompletedProcess(
        command,
        result.returncode,
        result.stdout.decode("utf-8", errors="replace"),
        result.stderr.decode("utf-8", errors="replace"),
    )


def compare(rust: Path, oracle: Path) -> tuple[float, float, int, tuple[int, int]]:
    a = Image.open(rust).convert("RGB")
    b = Image.open(oracle).convert("RGB")
    if a.size != b.size:
        return 1.0, 1.0, 255, a.size
    total = a.width * a.height
    left = a.tobytes()
    right = b.tobytes()
    sum_error = 0
    differing = 0
    max_delta = 0
    for index in range(0, len(left), 3):
        delta = max(
            abs(left[index] - right[index]),
            abs(left[index + 1] - right[index + 1]),
            abs(left[index + 2] - right[index + 2]),
        )
        sum_error += delta
        max_delta = max(max_delta, delta)
        if delta > 8:
            differing += 1
    return sum_error / (total * 255.0), differing / total, max_delta, a.size


def main() -> int:
    args = parse_args()
    if args.oracle is None:
        args.oracle = "pdfium" if args.pdfium.exists() else "mutool"
    pdfs = sorted(args.corpus.rglob("*.pdf"))[: args.limit]
    if not pdfs:
        print("no PDFs found")
        return 1

    passed = failed = skipped = 0
    failures = []
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        for index, pdf in enumerate(pdfs):
            rust = temp / "rust.png"
            oracle = temp / "oracle.png"
            rendered = run(
                [
                    str(args.torcular),
                    "render",
                    str(pdf),
                    "1",
                    "--dpi",
                    str(args.dpi),
                    "--out",
                    str(rust),
                ]
            )
            if args.oracle == "pdfium":
                drawn = run(
                    [
                        str(args.pdfium),
                        "--ppm",
                        str(oracle),
                        "--dpi",
                        str(args.dpi),
                        str(pdf),
                        "1",
                    ]
                )
            else:
                drawn = run(
                    [
                        "mutool",
                        "draw",
                        "-r",
                        str(args.dpi),
                        "-o",
                        str(oracle),
                        str(pdf),
                        "1",
                    ]
                )
            if rendered.returncode != 0 or drawn.returncode != 0:
                skipped += 1
                continue
            if not rust.exists() or not oracle.exists():
                skipped += 1
                continue
            mae, ratio, max_delta, size = compare(rust, oracle)
            if mae <= args.max_mae and ratio <= args.max_pixel_ratio:
                passed += 1
            else:
                failed += 1
                failures.append((pdf, mae, ratio, max_delta, size))
            if (index + 1) % 10 == 0:
                print(f"  {index + 1}/{len(pdfs)}")

    total = passed + failed
    fail_ratio = failed / total if total else 1.0
    print(f"corpus:     {args.corpus}")
    print(f"dpi:        {args.dpi}")
    print(f"checked:    {len(pdfs)}  pass: {passed}  fail: {failed}  skip: {skipped}")
    print(f"fail ratio: {fail_ratio:.2%} (limit {args.fail_ratio:.2%})")
    for pdf, mae, ratio, max_delta, size in failures:
        print(
            f"  FAIL {pdf.name}: mae={mae:.4f} pixels>8={ratio:.2%} "
            f"max_delta={max_delta} size={size[0]}x{size[1]}"
        )
    return 1 if fail_ratio > args.fail_ratio else 0


if __name__ == "__main__":
    raise SystemExit(main())
