#!/usr/bin/env python3
"""Page MAE gate for the XFA corpus (M3a).

    tools/xfa-page-gate.py --corpus /path/to/testing/corpus/xfa_specific

Renders every PDF that has a *_expected.pdf.0.png golden at 72 dpi (the
golden's resolution), compares the whole page and prints mean absolute error
per page, then the mean over the pages it rendered.

Use --baseline FILE to compare against a JSON map of page -> MAE and exit
non-zero when any page regresses:

    tools/xfa-page-gate.py --corpus ... --baseline tools/xfa-page-baseline.json

Documents whose rendering depends on the pdfium XFA test harness (scripts,
hover state, multi-page areas) are reported as such by their template; this
tool does not exclude them, the caller decides which pages are in the strict
gate.
"""

from __future__ import annotations

import argparse
import glob
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--binary", type=Path, default=Path("target/debug/torcular"))
    parser.add_argument("--dpi", type=int, default=72)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--only", nargs="*")
    return parser.parse_args()


def page_mae(rendered: Path, golden: Path) -> float:
    a = Image.open(rendered).convert("RGB")
    b = Image.open(golden).convert("RGB")
    if a.size != b.size:
        raise SystemExit(f"size mismatch: {rendered} {a.size} vs {golden} {b.size}")
    left = a.tobytes()
    right = b.tobytes()
    total = 0
    for index in range(0, len(left), 3):
        total += max(
            abs(left[index] - right[index]),
            abs(left[index + 1] - right[index + 1]),
            abs(left[index + 2] - right[index + 2]),
        )
    return total / (a.width * a.height * 255.0)


def main() -> int:
    args = parse_args()
    binary = args.binary.resolve()
    if not binary.exists():
        raise SystemExit(f"binary not found: {binary}")
    baseline = {}
    if args.baseline:
        baseline = json.loads(args.baseline.read_text())

    rows = []
    for pdf in sorted(glob.glob(str(args.corpus / "**" / "*.pdf"), recursive=True)):
        name = Path(pdf).stem
        if args.only and name not in args.only:
            continue
        golden = Path(pdf).with_name(name + "_expected.pdf.0.png")
        if not golden.exists():
            continue
        out = Path("/tmp") / f"xfa-gate-{name}.png"
        run = subprocess.run(
            [str(binary), "render", pdf, "1", "--out", str(out), "--dpi", str(args.dpi)],
            capture_output=True,
            text=True,
        )
        if run.returncode != 0:
            rows.append((name, None, "render-failed"))
            continue
        rows.append((name, page_mae(out, golden), ""))

    regressions = []
    for name, mae, note in rows:
        if mae is None:
            print(f"{name:44s} render-failed")
            continue
        delta = ""
        if name in baseline:
            change = mae - baseline[name]
            delta = f" {change:+.8f}"
            if change > 1e-12:
                regressions.append((name, baseline[name], mae))
        print(f"{name:44s} {mae:.8f}{delta} {note}")

    scored = [mae for _, mae, _ in rows if mae is not None]
    if scored:
        print(f"\nmean over {len(scored)} pages: {sum(scored) / len(scored):.8f}")

    if args.json:
        args.json.write_text(json.dumps({name: mae for name, mae, _ in rows if mae is not None}, indent=2) + "\n")

    if regressions:
        print("\nregressed against baseline:", file=sys.stderr)
        for name, before, after in regressions:
            print(f"  {name}: {before:.8f} -> {after:.8f}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
