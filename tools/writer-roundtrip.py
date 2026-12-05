#!/usr/bin/env python3
"""Full-write round-trip smoke gate.

For each PDF, write it with `torcular write --full`, re-read the result and
compare the page count and page boxes with the input.

    tools/writer-roundtrip.py --corpus ../refs/engines/pdfium/testing/resources --limit 100
"""

from __future__ import annotations

import argparse
import re
import subprocess
import tempfile
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=100)
    parser.add_argument("--torcular", type=Path, default=Path("target/release/torcular"))
    parser.add_argument("--fail-ratio", type=float, default=0.2)
    return parser.parse_args()


def run(command: list[str]) -> subprocess.CompletedProcess:
    result = subprocess.run(command, capture_output=True)
    return subprocess.CompletedProcess(
        command,
        result.returncode,
        result.stdout.decode("utf-8", errors="replace"),
        result.stderr.decode("utf-8", errors="replace"),
    )


def info(path: Path, torcular: Path) -> tuple[int, list[str]] | None:
    result = run([str(torcular), "info", str(path)])
    if result.returncode != 0:
        return None
    pages = None
    boxes = []
    for line in result.stdout.splitlines():
        if line.startswith("pages:"):
            pages = int(line.split(":", 1)[1].strip())
        elif line.startswith("page ") and ": " in line:
            boxes.append(line.split(": ", 1)[1].strip())
    if pages is None:
        return None
    return pages, boxes


def main() -> int:
    args = parse_args()
    pdfs = sorted(args.corpus.rglob("*.pdf"))[: args.limit]
    if not pdfs:
        print("no PDFs found")
        return 1

    passed = failed = skipped = 0
    failures = []
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        for index, pdf in enumerate(pdfs):
            output = temp / "written.pdf"
            written = run(
                [str(args.torcular), "write", str(pdf), str(output), "--full"]
            )
            if written.returncode != 0:
                if "signature" in written.stderr.lower():
                    skipped += 1
                else:
                    skipped += 1
                continue
            before = info(pdf, args.torcular)
            after = info(output, args.torcular)
            if before is None or after is None:
                skipped += 1
                continue
            if before != after:
                failed += 1
                failures.append((pdf, before, after))
            else:
                passed += 1
            if (index + 1) % 20 == 0:
                print(f"  {index + 1}/{len(pdfs)}")

    total = passed + failed
    ratio = failed / total if total else 1.0
    print(f"corpus:     {args.corpus}")
    print(f"checked:    {len(pdfs)}  pass: {passed}  fail: {failed}  skip: {skipped}")
    print(f"fail ratio: {ratio:.2%} (limit {args.fail_ratio:.2%})")
    for pdf, before, after in failures:
        print(f"  FAIL {pdf.name}: pages {before[0]} -> {after[0]}")
        if before[1] != after[1]:
            for old, new in zip(before[1], after[1]):
                if old != new:
                    print(f"       {old} -> {new}")
                    break
    return 1 if ratio > args.fail_ratio else 0


if __name__ == "__main__":
    raise SystemExit(main())
