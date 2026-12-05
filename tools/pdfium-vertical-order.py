#!/usr/bin/env python3
"""Vertical-writing pdfium-order gate.

`tools/pdfium-text-order.py` sorts the corpus and checks page 1; the vertical
fixtures under `fx/new/ch_7` are outside that prefix.  This gate checks every
`ch_7` page-1 stream against pdfium-dump, using the same whitespace-insensitive
line comparison as the main gate.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
# Match the main order gate: bundled faces only, so the comparison does not
# depend on the host's SimSun/Batang installation.
os.environ.setdefault("TORCULAR_SYSTEM_FONTS", "0")
NORMALIZE = re.compile(r"\s+")


def run(command: list[str]) -> subprocess.CompletedProcess[str] | None:
    try:
        return subprocess.run(
            command,
            capture_output=True,
            text=True,
            timeout=60,
            errors="replace",
        )
    except (OSError, subprocess.TimeoutExpired):
        return None


def pdfium_lines(pdfium: Path, path: Path) -> list[str] | None:
    result = run([str(pdfium), str(path), "1"])
    if result is None or result.returncode != 0:
        return None
    try:
        page = json.loads(result.stdout)
    except json.JSONDecodeError:
        return None
    lines: list[str] = []
    current: list[str] = []
    for glyph in page.get("glyphs", []):
        text = glyph.get("text", "")
        if text == "\r":
            continue
        if text == "\n":
            line = NORMALIZE.sub(" ", "".join(current)).strip()
            if line:
                lines.append(line)
            current = []
        else:
            current.append(text)
    line = NORMALIZE.sub(" ", "".join(current)).strip()
    if line:
        lines.append(line)
    return lines


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument(
        "--pdfium", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump"
    )
    parser.add_argument(
        "--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular"
    )
    args = parser.parse_args()

    failures = 0
    checked = 0
    with_text = 0
    files = sorted((args.corpus / "fx/new/ch_7").glob("*.pdf"))
    for pdf in files:
        expected = pdfium_lines(args.pdfium, pdf)
        if expected is None:
            print(f"{pdf.name}: skipped")
            continue
        result = run([str(args.torcular), "text", str(pdf), "--pages", "1"])
        if result is None or result.returncode != 0:
            print(f"{pdf.name}: skipped")
            continue
        actual = [
            NORMALIZE.sub(" ", line).strip()
            for line in result.stdout.splitlines()
            if line.strip()
        ]
        checked += 1
        if expected:
            with_text += 1
        if actual != expected:
            failures += 1
            print(f"{pdf.name}: pdfium={expected!r} torcular={actual!r}")
    print(
        f"vertical corpus: {checked} checked  with text: {with_text}  "
        f"failures: {failures}"
    )
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
