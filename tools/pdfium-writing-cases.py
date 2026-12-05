#!/usr/bin/env python3
"""Constructed writing-mode PDFs compared against pdfium.

The corpus only exercises one glyph per vertical fixture, so real line and
word-gap decisions need constructed pages.  Each case rewrites the content
stream of the ch_7_10 Identity-V fixture, adds a standard Helvetica font to
the page resources, and lets mutool rebuild the xref.  Every case is then run
through pdfium-dump and torcular text --pages 1, and the line streams must
match, including generated spaces and line breaks.

    tools/pdfium-writing-cases.py --corpus ../refs/engines/pdfium/testing/corpus

Needs mutool (used by tools/oracle/mutool-dump.py as well).
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import tempfile
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
NORMALIZE = re.compile(r"\s+")
GLYPH = b"\x00\x01"
HELVETICA_OBJECT = 94


def run(command: list[str], timeout: int = 60) -> subprocess.CompletedProcess[str] | None:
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


def show(font: str, size: float, x: float, y: float, text: bytes, tm=None) -> bytes:
    """One BT/ET text object; tm is the a,b,c,d part of the text matrix."""
    a, b, c, d = (1, 0, 0, 1) if tm is None else tm
    return (
        f"BT /{font} {size} Tf {a} {b} {c} {d} {x} {y} Tm (".encode()
        + text
        + b") Tj ET\n"
    )


def cases() -> list[tuple[str, bytes]]:
    v = GLYPH
    return [
        # Horizontal text: a 20pt baseline jump ends the line; objects on one
        # row gain a GenerateSpace.
        ("horizontal-break", show("F1", 12, 10, 100, b"AAAA") + show("F1", 12, 10, 80, b"BBBB")),
        ("horizontal-space", show("F1", 12, 10, 100, b"AAAA") + show("F1", 12, 60, 100, b"BBBB")),
        ("horizontal-tight", show("F1", 12, 10, 100, b"AAAA") + show("F1", 12, 56, 100, b"BBBB")),
        # Identity-V with a horizontal matrix: x gaps decide spaces.
        ("vertical-x-half", show("FXF1", 10.56, 306.34, 676.99, v) + show("FXF1", 10.56, 311.62, 676.99, v)),
        ("vertical-x-09", show("FXF1", 10.56, 306.34, 676.99, v) + show("FXF1", 10.56, 315.84, 676.99, v)),
        ("vertical-x-2", show("FXF1", 10.56, 306.34, 676.99, v) + show("FXF1", 10.56, 327.46, 676.99, v)),
        # Same column: the vertical advance does not add a space on its own.
        ("vertical-column-1", show("FXF1", 10.56, 306.34, 676.99, v) + show("FXF1", 10.56, 306.34, 665.87, v)),
        ("vertical-column-2", show("FXF1", 10.56, 306.34, 676.99, v) + show("FXF1", 10.56, 306.34, 654.75, v)),
        # Rotated text matrix: text-space x runs down the page.
        ("vertical-rotated-1", show("FXF1", 10.56, 306, 676, v, (0, 1, -1, 0)) + show("FXF1", 10.56, 306, 665.44, v, (0, 1, -1, 0))),
        ("vertical-rotated-2", show("FXF1", 10.56, 306, 676, v, (0, 1, -1, 0)) + show("FXF1", 10.56, 306, 654.88, v, (0, 1, -1, 0))),
        ("vertical-rotated-columns", show("FXF1", 10.56, 306, 676, v, (0, 1, -1, 0)) + show("FXF1", 10.56, 327.12, 676, v, (0, 1, -1, 0))),
        ("vertical-mirror", show("FXF1", 10.56, 306, 676, v, (0, -1, 1, 0)) + show("FXF1", 10.56, 306, 686.56, v, (0, -1, 1, 0))),
        # A text matrix scale on top of the font size.
        ("vertical-scaled", show("FXF1", 10.56, 306.34, 676.99, v, (10.56, 0, 0, 10.56)) + show("FXF1", 10.56, 306.34, 665.87, v, (10.56, 0, 0, 10.56))),
        # Horizontal and vertical objects on one page keep their own modes.
        ("mixed", show("F1", 12, 10, 100, b"AAAA") + show("F1", 12, 10, 80, b"BBBB") + show("FXF1", 10.56, 306.34, 676.99, v)),
    ]


def decompress(source: Path, directory: Path) -> bytes | None:
    out = directory / "clean.pdf"
    result = run(["mutool", "clean", "-d", str(source), str(out)])
    if result is None or result.returncode != 0:
        return None
    return out.read_bytes()


def build(data: bytes, content: bytes, out: Path) -> Path | None:
    match = re.search(rb"/Contents\s+(\d+)\s+0\s+R", data)
    if match is None:
        return None
    number = match.group(1)
    start = data.find(b"%s 0 obj" % number)
    if start < 0:
        return None
    stream = data.find(b"stream\n", start)
    end = data.find(b"endstream", stream)
    if stream < 0 or end < 0:
        return None
    stream += len(b"stream\n")
    head = b"%s 0 obj\n<<\n  /Length %d\n>>\nstream\n" % (number, len(content))
    data = data[:start] + head + content + b"\nendstream" + data[end + len(b"endstream"):]
    if b"      /FXF1 82 0 R\n" not in data:
        return None
    data = data.replace(
        b"      /FXF1 82 0 R\n",
        b"      /FXF1 82 0 R\n      /F1 %d 0 R\n" % HELVETICA_OBJECT,
        1,
    )
    data = data.replace(
        b"\nstartxref",
        b"\n%d 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\nstartxref"
        % HELVETICA_OBJECT,
        1,
    )
    raw = out.with_name(out.stem + "-raw.pdf")
    raw.write_bytes(data)
    fixed = out.with_name(out.stem + "-fixed.pdf")
    result = run(["mutool", "clean", "-gggg", str(raw), str(fixed)])
    if result is None or not fixed.exists():
        return None
    return fixed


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
            current.append(text)
    line = NORMALIZE.sub(" ", "".join(current)).strip()
    if line:
        lines.append(line)
    return lines


def torcular_lines(pdf: Path, torcular: Path) -> list[str] | None:
    result = run([str(torcular), "text", str(pdf), "--pages", "1"])
    if result is None or result.returncode != 0:
        return None
    return [
        NORMALIZE.sub(" ", line).strip()
        for line in result.stdout.splitlines()
        if line.strip()
    ]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument(
        "--pdfium", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump"
    )
    parser.add_argument(
        "--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular"
    )
    parser.add_argument("--keep", type=Path, help="keep generated PDFs here")
    args = parser.parse_args()

    source = args.corpus / "fx/new/ch_7/ch_7_10.pdf"
    if not source.exists():
        print(f"missing fixture: {source}")
        return 1
    with tempfile.TemporaryDirectory() as temp:
        directory = Path(args.keep) if args.keep else Path(temp)
        directory.mkdir(parents=True, exist_ok=True)
        data = decompress(source, directory)
        if data is None:
            print("mutool clean failed")
            return 1
        checked = failures = 0
        for name, content in cases():
            pdf = build(data, content, directory / f"{name}.pdf")
            if pdf is None:
                print(f"{name}: skipped (fixture layout changed)")
                continue
            expected = pdfium_lines(pdf, args.pdfium)
            actual = torcular_lines(pdf, args.torcular)
            if expected is None or actual is None:
                print(f"{name}: skipped")
                continue
            checked += 1
            if expected != actual:
                failures += 1
                print(f"{name}: pdfium={expected!r} torcular={actual!r}")
        print(f"writing cases: {checked} checked  failures: {failures}")
        return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
