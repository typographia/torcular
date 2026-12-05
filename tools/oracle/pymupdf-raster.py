#!/usr/bin/env python3
"""Rasterise a PDF page with PyMuPDF, as a third opinion next to pdfium.

    tools/oracle/pymupdf-raster.py page.ppm --dpi 72 sample.pdf 1

The output format follows the extension: `.ppm` (binary P6, what
`pdfium-dump --ppm` writes) or `.png`.  Page numbers are 1-based, matching
the rest of the tooling.

Why a third engine: pdfium is the oracle the corpus is built from, but it has
gaps the corpus goldens inherit (a Type3 glyph painted with a pattern draws
nothing, a /PatternType 2 stroke is dropped when the path also fills, tiling
cells step by a rounded-up width).  pdf.js covers most of those, and PyMuPDF
covers the rest - it is MuPDF, the same engine as `mutool draw`, so treat it
as one opinion, not two.

PyMuPDF renders annotations by default (`annots=True`), like our CLI's
`run_annotations`; pass `--no-annots` to compare content streams alone.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

try:
    import fitz  # PyMuPDF
except ImportError:  # pragma: no cover - environment problem, not a PDF bug
    print("pymupdf-raster: PyMuPDF is not installed (pip install pymupdf)", file=sys.stderr)
    raise SystemExit(2)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Rasterise one page with PyMuPDF")
    parser.add_argument("output", type=Path, help="output .ppm or .png")
    parser.add_argument("pdf", type=Path)
    parser.add_argument("page", type=int, nargs="?", default=1, help="1-based")
    parser.add_argument("--dpi", type=float, default=72.0)
    parser.add_argument("--no-annots", action="store_true", help="skip annotations")
    parser.add_argument("--password", default=None)
    return parser.parse_args()


def write_ppm(path: Path, pixmap: "fitz.Pixmap") -> None:
    """Binary P6 PPM, the layout `pdfium-dump --ppm` emits."""
    if pixmap.n == 4:
        # Drop alpha: PPM has none, and the corpus pages are opaque.
        samples = bytearray()
        data = pixmap.samples
        for index in range(0, len(data), 4):
            samples += data[index : index + 3]
        data = bytes(samples)
        components = 3
    else:
        data = pixmap.samples
        components = pixmap.n
    if components != 3:
        raise SystemExit(f"pymupdf-raster: unexpected {components} components")
    with path.open("wb") as handle:
        handle.write(b"P6\n")
        handle.write(f"{pixmap.width} {pixmap.height}\n255\n".encode())
        handle.write(data)


def main() -> int:
    args = parse_args()
    if args.page < 1:
        print("pymupdf-raster: page numbers are 1-based", file=sys.stderr)
        return 2
    try:
        document = fitz.open(str(args.pdf))
    except Exception as error:  # noqa: BLE001 - report, do not mask
        print(f"pymupdf-raster: {args.pdf}: {error}", file=sys.stderr)
        return 1
    if args.password:
        document.authenticate(args.password)
    if args.page > document.page_count:
        print(
            f"pymupdf-raster: {args.pdf}: page {args.page} not found "
            f"(1..={document.page_count})",
            file=sys.stderr,
        )
        return 1
    page = document[args.page - 1]
    # PyMuPDF takes the resolution as an integer (fz_pixmap_xres_set).
    pixmap = page.get_pixmap(
        dpi=int(round(args.dpi)), alpha=False, annots=not args.no_annots
    )
    if args.output.suffix.lower() in (".ppm", ".pnm"):
        write_ppm(args.output, pixmap)
    else:
        pixmap.save(str(args.output))
    print(f"wrote {args.output} {pixmap.width}x{pixmap.height}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
