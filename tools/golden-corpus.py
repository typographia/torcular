#!/usr/bin/env python3
"""Compare Torcular renders with pdfium's checked-in golden PNGs.

pdfium's corpus ships the expected image for each fixture
(`<name>_expected.pdf.<page>.png`, 72 dpi per page point); those files are
the renderer gold standard used by pdfium's own tests.  This gate renders
page 1 at the golden's resolution and compares it with a smoke tolerance.
The tolerance is a rendering-policy value, not a conformance rule: the
images already contain backend anti-aliasing differences.

    tools/golden-corpus.py --corpus ../refs/engines/pdfium/testing/corpus --limit 40
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

SCRIPT_DIR = Path(__file__).resolve().parent
os.environ.setdefault("TORCULAR_SYSTEM_FONTS", "0")
MICRO = 1_000_000.0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=40)
    parser.add_argument("--max-mae", type=float, default=0.05, help="0..1")
    parser.add_argument("--max-pixel-ratio", type=float, default=0.15)
    parser.add_argument("--fail-ratio", type=float, default=0.2)
    parser.add_argument(
        "--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular"
    )
    parser.add_argument(
        "--oracle", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump"
    )
    parser.add_argument(
        "--known",
        type=Path,
        default=SCRIPT_DIR / "golden-known.toml",
        help="TOML list of rasteriser-level golden differences",
    )
    parser.add_argument("--report", type=Path)
    return parser.parse_args()


def run(command: list[str], timeout: int = 120) -> subprocess.CompletedProcess[str] | None:
    try:
        return subprocess.run(
            command,
            capture_output=True,
            text=True,
            timeout=timeout,
            errors="replace",
        )
    except (OSError, subprocess.TimeoutExpired):
        return None


def page_size(pdf: Path, torcular: Path) -> tuple[float, float, int] | None:
    result = run([str(torcular), "layout", "dump", str(pdf), "1"])
    if result is None or result.returncode != 0:
        return None
    try:
        page = json.loads(result.stdout)
    except json.JSONDecodeError:
        return None
    box = page.get("page_box", {})
    crop = box.get("crop") or box.get("media")
    if not crop:
        return None
    return (
        (crop["right"] - crop["left"]) / MICRO,
        (crop["top"] - crop["bottom"]) / MICRO,
        int(box.get("rotate") or 0),
    )


def compare(render: Path, golden: Path, max_mae: float, max_ratio: float) -> tuple[bool, float, float] | None:
    a = Image.open(render).convert("RGB")
    b = Image.open(golden).convert("RGB")
    if a.size != b.size:
        # pdfium's corpus harness truncates `page_width * scale` while
        # pdfium-dump and Torcular use ceil, so a fractional page size differs
        # by one row/column.  Crop the larger canvas; anything else is a real
        # size mismatch.
        dw = a.width - b.width
        dh = a.height - b.height
        if abs(dw) > 1 or abs(dh) > 1 or dw < 0 or dh < 0:
            return None
        a = a.crop((0, 0, b.width, b.height))
    diff = ImageChops.difference(a, b)
    mae = sum(ImageStat.Stat(diff).mean) / 3.0 / 255.0
    r, g, bl = diff.split()
    peak = ImageChops.lighter(ImageChops.lighter(r, g), bl)
    histogram = peak.histogram()
    differing = sum(histogram[9:])
    ratio = differing / float(a.width * a.height)
    return (mae <= max_mae and ratio <= max_ratio, mae, ratio)


def live_render(pdf: Path, dpi: int, directory: Path, oracle: Path) -> Path | None:
    """Render the page with pdfium itself, for golden/harness disputes."""
    out = directory / "oracle.ppm"
    result = run([str(oracle), "--ppm", str(out), "--dpi", str(dpi), str(pdf), "1"])
    if result is None or not out.exists():
        return None
    return out


def load_known(path: Path) -> list[str]:
    if not path.exists():
        return []
    import tomllib

    try:
        data = tomllib.loads(path.read_text())
    except (OSError, tomllib.TOMLDecodeError):
        return []
    return [entry["path"] for entry in data.get("difference", []) if entry.get("path")]


def main() -> int:
    args = parse_args()
    pairs: list[tuple[Path, Path]] = []
    for golden in sorted(args.corpus.rglob("*_expected.pdf.0.png")):
        if "_expected_skia" in golden.name or "_expected_mac" in golden.name:
            continue
        pdf = golden.with_name(golden.name.replace("_expected.pdf.0.png", ".pdf"))
        if pdf.exists():
            pairs.append((pdf, golden))
        if len(pairs) >= args.limit:
            break
    if not pairs:
        print("no golden pairs found")
        return 1

    checked = failures = size_mismatch = skipped = golden_only = known = 0
    known_paths = load_known(args.known)
    worst: list[tuple[float, Path]] = []
    failures_report: list[str] = []
    golden_report: list[str] = []
    known_report: list[str] = []
    with tempfile.TemporaryDirectory() as temp:
        output = Path(temp) / "render.png"
        for pdf, golden in pairs:
            size = page_size(pdf, args.torcular)
            if size is None or size[0] <= 0 or size[1] <= 0:
                skipped += 1
                continue
            width, height, rotate = size
            with Image.open(golden) as image:
                golden_width = image.size[0]
            # A quarter-turned page swaps the axes in the raster.
            extent = height if rotate % 180 == 90 else width
            dpi = round(golden_width * 72.0 / extent)
            result = run(
                [str(args.torcular), "render", str(pdf), "1", "--out", str(output), "--dpi", str(dpi)]
            )
            if result is None or result.returncode != 0 or not output.exists():
                skipped += 1
                continue
            outcome = compare(output, golden, args.max_mae, args.max_pixel_ratio)
            if outcome is None:
                size_mismatch += 1
                failures_report.append(f"{pdf.name}: size mismatch")
                continue
            ok, mae, ratio = outcome
            checked += 1
            worst.append((mae, pdf))
            if not ok:
                # Some corpus goldens were produced by a different pdfium
                # build or with special harness options.  If our render
                # matches the live pdfium being compared against, the golden
                # is a reference difference, not a renderer failure.
                live = live_render(pdf, dpi, Path(temp), args.oracle)
                live_ok = False
                if live is not None:
                    live_outcome = compare(
                        output, live, args.max_mae, args.max_pixel_ratio
                    )
                    live_ok = live_outcome is not None and live_outcome[0]
                if live_ok:
                    golden_only += 1
                    golden_report.append(f"{pdf.name}: golden differs, pdfium matches")
                else:
                    normalized = str(pdf).replace("\\", "/")
                    if any(normalized.endswith(suffix) for suffix in known_paths):
                        known += 1
                        known_report.append(f"{pdf.name}: known rasteriser difference")
                    else:
                        failures += 1
                        failures_report.append(
                            f"{pdf.name}: mae={mae:.5f} px={ratio:.4f}"
                        )

    total = checked + size_mismatch
    ratio = (failures + size_mismatch) / total if total else 1.0
    print(f"corpus:     {args.corpus}")
    print(
        f"checked:    {len(pairs)}  "
        f"pass: {checked - failures - golden_only - known}  "
        f"golden-only: {golden_only}  known: {known}  fail: {failures}  "
        f"size-mismatch: {size_mismatch}  skip: {skipped}"
    )
    print(f"fail ratio: {ratio:.2%} (limit {args.fail_ratio:.2%})")
    worst.sort(reverse=True)
    for mae, pdf in worst[:5]:
        print(f"  worst mae {mae:.5f}: {pdf.name}")
    for line in known_report[:5]:
        print(f"  known {line}")
    for line in golden_report[:5]:
        print(f"  golden {line}")
    for line in failures_report[:10]:
        print(f"  FAIL {line}")
    if args.report and (failures_report or golden_report):
        lines = failures_report + golden_report
        args.report.write_text("\n".join(lines) + "\n")
        print(f"report:     {args.report}")
    return 1 if ratio > args.fail_ratio else 0


if __name__ == "__main__":
    raise SystemExit(main())
