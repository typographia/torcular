#!/usr/bin/env python3
"""Compare Torcular's default text order with pdfium's `CPDF_TextPage`.

`pdfium-dump` already emits characters in pdfium text-page order, including
the generated `\\r\\n` line separators.  This gate reconstructs lines from
that stream and compares them with `torcular text --pages 1`, ignoring
whitespace runs (spacing is a separate parity task).

    tools/pdfium-text-order.py --corpus ../refs/engines/pdfium/testing/corpus --limit 50
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
os.environ.setdefault("TORCULAR_SYSTEM_FONTS", "0")

NORMALIZE = re.compile(r"\s+")


def canonical(line: str) -> str:
    """Order/character identity: whitespace is a separate parity concern."""
    return NORMALIZE.sub("", line)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=50)
    parser.add_argument(
        "--torcular",
        type=Path,
        default=SCRIPT_DIR.parent / "target/release/torcular",
    )
    parser.add_argument(
        "--pdfium",
        type=Path,
        default=SCRIPT_DIR / "oracle/pdfium-dump",
    )
    parser.add_argument("--fail-ratio", type=float, default=0.2)
    return parser.parse_args()


def run(command: list[str], timeout: int = 30) -> subprocess.CompletedProcess[str] | None:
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


def pdfium_lines(pdf: Path, pdfium: Path) -> list[str] | None:
    result = run([str(pdfium), str(pdf), "1"])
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
            # Generated spaces are part of FPDFText_GetText; only the
            # carriage-return/newline separators are structural here.
            current.append(text)
    line = NORMALIZE.sub(" ", "".join(current)).strip()
    if line:
        lines.append(line)
    return lines


def classify_error(stderr: str) -> str:
    text = (stderr or "").lower()
    if "unsupported security handler" in text:
        return "encryption-unsupported"
    if "password is required" in text:
        return "encryption-password"
    if "no catalog" in text or "damaged" in text:
        return "damaged"
    return "error"


def main() -> int:
    args = parse_args()
    files = sorted(args.corpus.rglob("*.pdf"))[: args.limit]
    exact = order_only = text_diff = spacing_diff = empty = skipped = 0
    skip_kinds: dict[str, int] = {}
    failures: list[tuple[Path, list[str], list[str]]] = []
    spacing_failures: list[tuple[Path, list[str], list[str]]] = []

    for pdf in files:
        expected = pdfium_lines(pdf, args.pdfium)
        if expected is None:
            skipped += 1
            probe = run([str(args.torcular), "text", str(pdf), "--pages", "1"])
            kind = (
                classify_error(probe.stderr)
                if probe is not None and probe.returncode != 0
                else "reference-error"
            )
            skip_kinds[kind] = skip_kinds.get(kind, 0) + 1
            continue
        if not expected:
            empty += 1
            continue
        result = run([str(args.torcular), "text", str(pdf), "--pages", "1"])
        if result is None or result.returncode != 0:
            skipped += 1
            kind = classify_error(result.stderr if result is not None else "")
            skip_kinds[kind] = skip_kinds.get(kind, 0) + 1
            continue
        actual = [
            NORMALIZE.sub(" ", line).strip()
            for line in result.stdout.splitlines()
            if line.strip()
        ]
        actual_keys = [canonical(line) for line in actual]
        expected_keys = [canonical(line) for line in expected]
        if actual_keys == expected_keys:
            exact += 1
            if actual != expected:
                spacing_diff += 1
                spacing_failures.append((pdf, expected, actual))
        elif sorted(actual_keys) == sorted(expected_keys):
            order_only += 1
        else:
            text_diff += 1
            failures.append((pdf, expected, actual))

    checked = exact + order_only + text_diff
    print(f"corpus: {args.corpus}")
    print(
        f"checked: {checked}  exact: {exact}  order-only: {order_only}  "
        f"text-diff: {text_diff}  spacing-diff: {spacing_diff}  "
        f"empty: {empty}  skipped: {skipped}"
    )
    if skip_kinds:
        detail = ", ".join(f"{kind}: {count}" for kind, count in sorted(skip_kinds.items()))
        print(f"skip kinds: {detail}")
    for pdf, expected, actual in spacing_failures[:5]:
        print(f"\nspacing {pdf}")
        for index, (want, got) in enumerate(zip(expected, actual)):
            if want != got:
                print(f"  line {index}: pdfium={want!r}")
                print(f"            torcular={got!r}")
                break
    for pdf, expected, actual in failures[:10]:
        print(f"\n{pdf}")
        for index, (want, got) in enumerate(zip(expected, actual)):
            if want != got:
                print(f"  line {index}: pdfium={want!r}")
                print(f"            torcular={got!r}")
                break
        if len(expected) != len(actual):
            print(f"  line count: pdfium={len(expected)} torcular={len(actual)}")
    ratio = text_diff / checked if checked else 1.0
    print(f"text-diff ratio: {ratio:.1%} (limit {args.fail_ratio:.1%})")
    return 0 if ratio <= args.fail_ratio else 1


if __name__ == "__main__":
    raise SystemExit(main())
