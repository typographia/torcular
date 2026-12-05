#!/usr/bin/env python3
"""Line-anchoring fidelity between a source PDF and its dual output.

For every source page this compares the extracted line STARTS (baseline,
left edge) of the original against the clone page (dual layout: output
page = 2 * source page), plus extracted non-space character parity.  It
uses the torcular CLI's own extractor (`layout dump` / `text`), so the
numbers reflect the verify gate's readback truth rather than pdftotext's
line segmentation — naive line-count comparisons are misleading because
the extractor merges same-baseline runs across columns into one line.

Usage:
  translate-fidelity.py SRC.pdf DUAL.pdf [--torcular BIN] [--pages 1-5]
                        [--tolerance 3.0]

Metrics per page: line starts matched within the baseline tolerance and
>=50% horizontal overlap (tolerant to the cross-column merge), and the
non-space character counts of source vs clone.
"""
import argparse
import json
import subprocess
import sys


def run(binary, *args):
    r = subprocess.run([binary, *args], capture_output=True)
    if r.returncode != 0:
        raise RuntimeError(f"{args}: {r.stderr.decode('utf-8', 'replace')[:200]}")
    return r.stdout


def dump(binary, path, page):
    return json.loads(run(binary, "layout", "dump", path, str(page)))


def line_starts(document):
    """(baseline_pt, left_pt, right_pt) of every non-empty layout line."""
    out = []
    for block in document.get("blocks", []):
        for line in block.get("lines", []):
            text = "".join(line["text"]) if isinstance(line.get("text"), list) else line.get("text", "")
            if not text.strip():
                continue
            box = line["bbox"]
            out.append((line["baseline"] / 1e6, box["left"] / 1e6, box["right"] / 1e6))
    return out


def char_count(binary, path, page):
    text = run(binary, "text", path, str(page)).decode("utf-8", "replace")
    return sum(1 for ch in text if not ch.isspace() and ch != "\x00")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("source")
    ap.add_argument("dual")
    ap.add_argument("--torcular", default="target/release/torcular")
    ap.add_argument("--pages", default="all", help="'all' or '1-5' or '3'")
    ap.add_argument("--tolerance", type=float, default=3.0, help="baseline tolerance in pt")
    args = ap.parse_args()

    if args.pages == "all":
        # `torcular info` prints human-readable text; grep the page count.
        info = run(args.torcular, "info", args.source).decode("utf-8", "replace")
        count = next(
            int(line.split()[1]) for line in info.splitlines() if line.startswith("pages:")
        )
        pages = range(1, count + 1)
    else:
        lo, _, hi = args.pages.partition("-")
        pages = range(int(lo), int(hi or lo) + 1)

    total_s = total_m = total_cs = total_cc = 0
    worst = []
    for page in pages:
        src = line_starts(dump(args.torcular, args.source, page))
        clone = line_starts(dump(args.torcular, args.dual, 2 * page))
        matched = 0
        for sb, sl, sr in src:
            width = max(sr - sl, 1.0)
            if any(
                abs(cb - sb) <= args.tolerance
                and min(sr, cr) - max(sl, cl) >= 0.5 * width
                for cb, cl, cr in clone
            ):
                matched += 1
        cs, cc = char_count(args.torcular, args.source, page), char_count(args.torcular, args.dual, 2 * page)
        total_s += len(src); total_m += matched; total_cs += cs; total_cc += cc
        ratio = 100.0 * matched / max(1, len(src))
        worst.append((ratio, page, len(src), matched, cs, cc))
        flag = "" if ratio >= 99.0 else f"  <-- {ratio:.0f}%"
        print(f"p{page:3d}: lines {len(src):4d} anchored {matched:4d} ({ratio:5.1f}%)  chars {cs:6d}/{cc:6d}{flag}")

    print(f"\nTOTAL: {total_m}/{total_s} line starts anchored ({100.0 * total_m / max(1, total_s):.1f}%), "
          f"chars {total_cs}/{total_cc} ({100.0 * total_cc / max(1, total_cs):.1f}%)")
    print("worst pages:", sorted(worst)[:5])
    return 0


if __name__ == "__main__":
    sys.exit(main())
