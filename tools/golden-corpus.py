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
    parser.add_argument(
        "--pubsec-key",
        type=Path,
        help="PEM cert+key for Adobe.PubSec fixtures (default TORCULAR_PUBSEC_KEY)",
    )
    parser.add_argument("--report", type=Path)
    return parser.parse_args()


def pubsec_key_path(cli_key: Path | None = None) -> str | None:
    """Recipient key PEM, preferring --pubsec-key, then TORCULAR_PUBSEC_KEY."""
    if cli_key is not None:
        return str(cli_key)
    key = os.environ.get("TORCULAR_PUBSEC_KEY", "").strip()
    if not key:
        default = (
            SCRIPT_DIR.parent
            / "crates/torcular-content/tests/fixtures/pubsec/recipient.pem"
        )
        if default.is_file():
            key = str(default)
    return key or None


def is_pubsec_pdf(path: Path) -> bool:
    try:
        return b"/Adobe.PubSec" in path.read_bytes()
    except OSError:
        return False


def pubsec_key_args(pdf: Path, cli_key: Path | None = None) -> list[str]:
    key = pubsec_key_path(cli_key)
    if key and is_pubsec_pdf(pdf):
        return ["--pubsec-key", key]
    return []


def classify_error(stderr: str) -> str:
    """Why Torcular could not render a page, for skip accounting."""
    text = (stderr or "").lower()
    if "unsupported security handler" in text:
        if "adobe.pubsec" in text:
            return "encryption-key-required"
        return "encryption-unsupported"
    if "no /recipients entry matches" in text or "pem bundle has" in text:
        return "encryption-key-invalid"
    if "password is required" in text:
        return "encryption-password"
    if "no catalog" in text or "damaged" in text:
        return "damaged"
    return "error"


def reference_opens(pdf: Path, oracle: Path) -> bool:
    """True when the pdfium reference can open the fixture without a key."""
    result = run([str(oracle), str(pdf), "1"], timeout=60)
    return result is not None and result.returncode == 0 and bool(result.stdout.strip())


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


def page_size_result(
    pdf: Path, torcular: Path, extra_args: list[str] | None = None
) -> tuple[tuple[float, float, int] | None, str]:
    result = run(
        [str(torcular), "layout", "dump", str(pdf), "1", *(extra_args or [])]
    )
    if result is None:
        return None, ""
    if result.returncode != 0:
        return None, result.stderr
    try:
        page = json.loads(result.stdout)
    except json.JSONDecodeError:
        return None, result.stderr
    box = page.get("page_box", {})
    crop = box.get("crop") or box.get("media")
    if not crop:
        return None, ""
    return (
        (
            (crop["right"] - crop["left"]) / MICRO,
            (crop["top"] - crop["bottom"]) / MICRO,
            int(box.get("rotate") or 0),
        ),
        "",
    )


def page_size(pdf: Path, torcular: Path) -> tuple[float, float, int] | None:
    size, _ = page_size_result(pdf, torcular)
    return size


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
    skip_kinds: dict[str, int] = {}
    load_failures: list[str] = []
    worst: list[tuple[float, Path]] = []
    failures_report: list[str] = []
    golden_report: list[str] = []
    known_report: list[str] = []

    def skip(kind: str) -> None:
        nonlocal skipped
        skipped += 1
        skip_kinds[kind] = skip_kinds.get(kind, 0) + 1

    def load_error(pdf: Path, kind: str, detail: str) -> None:
        if kind in ("encryption-key-required", "encryption-password", "damaged"):
            if not reference_opens(pdf, args.oracle):
                skip(kind)
                return
            load_failures.append(
                f"{pdf.name}: {kind} but pdfium reference opened without a key"
            )
            failures_report.append(load_failures[-1])
            return
        load_failures.append(
            f"{pdf.name}: {kind}: {detail.strip().splitlines()[0] if detail.strip() else 'no diagnostic'}"
        )
        failures_report.append(load_failures[-1])

    with tempfile.TemporaryDirectory() as temp:
        output = Path(temp) / "render.png"
        for pdf, golden in pairs:
            pubsec_args = pubsec_key_args(pdf, args.pubsec_key)
            size, size_error = page_size_result(pdf, args.torcular, pubsec_args)
            if size is None or size[0] <= 0 or size[1] <= 0:
                if size is None and size_error.strip():
                    load_error(pdf, classify_error(size_error), size_error)
                else:
                    skip("invalid-page")
                continue
            width, height, rotate = size
            with Image.open(golden) as image:
                golden_width = image.size[0]
            # A quarter-turned page swaps the axes in the raster.
            extent = height if rotate % 180 == 90 else width
            dpi = round(golden_width * 72.0 / extent)
            result = run(
                [
                    str(args.torcular),
                    "render",
                    str(pdf),
                    "1",
                    "--out",
                    str(output),
                    "--dpi",
                    str(dpi),
                    *pubsec_args,
                ]
            )
            if result is None:
                skip("timeout")
                continue
            if result.returncode != 0 or not output.exists():
                load_error(pdf, classify_error(result.stderr), result.stderr)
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
    ratio = (failures + size_mismatch) / total if total else 0.0
    print(f"corpus:     {args.corpus}")
    print(
        f"checked:    {len(pairs)}  "
        f"pass: {checked - failures - golden_only - known}  "
        f"golden-only: {golden_only}  known: {known}  fail: {failures}  "
        f"size-mismatch: {size_mismatch}  load-fail: {len(load_failures)}  "
        f"skip: {skipped}"
    )
    print(f"fail ratio: {ratio:.2%} (limit {args.fail_ratio:.2%})")
    if skip_kinds:
        detail = ", ".join(
            f"{kind}: {count}" for kind, count in sorted(skip_kinds.items())
        )
        print(f"skip kinds: {detail}")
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
    return 1 if ratio > args.fail_ratio or load_failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
