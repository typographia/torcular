#!/usr/bin/env python3
"""Write annotation fixtures that the corpus lacks: Line, PolyLine and Polygon
without an /AP, so the appearance generator has something to draw.

    tools/pdfium-annot-shapes.py /tmp/annot-shapes.pdf
    torcular render /tmp/annot-shapes.pdf 1 --out ours.png --dpi 72
    tools/oracle/pdfium-dump --ppm theirs.ppm --dpi 72 /tmp/annot-shapes.pdf 1

The reference build paints no generated appearance for Line, PolyLine or
Polygon: with these three in a file next to a Square, only the Square draws,
whether the annotation's /Rect matches its own geometry or is padded, while a
stored /AP on the same annotation still draws.  Torcular matches that
behaviour, so these annotations stay blank without an /AP.  See
docs/notes/raster-parity.md.
"""

from __future__ import annotations

import sys
from pathlib import Path

PAGE_WIDTH = 612
PAGE_HEIGHT = 792


def build() -> bytes:
    objects: list[bytes] = []

    def add(body: bytes) -> int:
        objects.append(body)
        return len(objects)

    content = b"q 0.2 w 0 0 1 RG 0 0 612 792 re S Q"
    content_id = add(
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream"
    )
    page_id = len(objects) + 5

    def annotation(body: bytes) -> int:
        return add(b"<< /Type /Annot /F 4 /P %d 0 R " % page_id + body + b" >>")

    annots = [
        # Control: a Square in the same file does paint.
        annotation(
            b"/Subtype /Square /Rect [40 660 160 720] /IC [1 1 0]"
            b" /C [0 0 0] /BS << /W 1 >>"
        ),
        # A plain line.
        annotation(b"/Subtype /Line /Rect [50 550 250 700] /L [60 560 240 690]"),
        # Closed arrows at both ends.
        annotation(
            b"/Subtype /Line /Rect [300 550 500 700] /L [310 560 490 690]"
            b" /C [1 0 0] /BS << /W 3 >> /LE [/ClosedArrow /ClosedArrow]"
        ),
        # Circle and diamond endings, no fill colour.
        annotation(
            b"/Subtype /Line /Rect [50 350 250 500] /L [60 360 240 490]"
            b" /C [0 0 1] /BS << /W 2 >> /LE [/Circle /Diamond]"
        ),
        # A polyline with an open arrow.
        annotation(
            b"/Subtype /PolyLine /Rect [300 350 560 500]"
            b" /Vertices [310 360 380 480 450 380 550 470]"
            b" /C [0 0.6 0] /BS << /W 2 >> /LE [/None /OpenArrow]"
        ),
        # A filled polygon.
        annotation(
            b"/Subtype /Polygon /Rect [50 100 560 300]"
            b" /Vertices [70 120 120 280 400 290 540 160 300 110]"
            b" /C [0.8 0 0.4] /IC [0.9 0.9 0.2] /BS << /W 2 >>"
        ),
    ]

    page = add(
        b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d]"
        b" /Resources << >> /Contents %d 0 R /Annots [%s] >>"
        % (
            page_id + 1,
            PAGE_WIDTH,
            PAGE_HEIGHT,
            content_id,
            b" ".join(b"%d 0 R" % annot for annot in annots),
        )
    )
    pages = add(b"<< /Type /Pages /Kids [%d 0 R] /Count 1 >>" % page)
    catalog = add(b"<< /Type /Catalog /Pages %d 0 R >>" % pages)

    out = bytearray(b"%PDF-1.7\n")
    offsets = [0]
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for offset in offsets[1:]:
        out += b"%010d 00000 n \n" % offset
    out += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(objects) + 1,
        catalog,
        xref,
    )
    return bytes(out)


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__.strip().splitlines()[0])
        return 2
    Path(sys.argv[1]).write_bytes(build())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
