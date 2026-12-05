#!/usr/bin/env python3
"""Write FreeText fixtures the corpus lacks: every /BS border style, /Q
alignment, wrapped /Contents and a /DA size of 0 (auto-size).

    tools/pdfium-annot-freetext.py /tmp/annot-freetext.pdf

The reference build lays a plain box out as one unwrapped line centred on the
plate, paints the border in the /DA colour (and no border at all when /DA
names none), and sizes a /DA size of 0 from its ladder.  Torcular matches that
behaviour; this file pins it.  See docs/notes/raster-parity.md.
"""

from __future__ import annotations

import sys
from pathlib import Path

PAGE_W, PAGE_H = 612, 792


def build() -> bytes:
    objects: list[bytes] = []

    def add(body: bytes) -> int:
        objects.append(body)
        return len(objects)

    content = b"q 0.2 w 0 0 1 RG 0 0 792 792 re S Q"
    content_id = add(
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream"
    )
    page_id = len(objects) + 9

    def annot(rect: list[int], body: bytes) -> int:
        return add(
            b"<< /Type /Annot /Subtype /FreeText /F 4 /P %d 0 R /Rect [%s] %s >>"
            % (page_id, b" ".join(b"%g" % v for v in rect), body)
        )

    def da(size: int = 10) -> bytes:
        return b"/DA (/Helv %g Tf 0 0 0 rg)" % size

    items = [
        annot([40, 700, 300, 740],
              da() + b" /Contents (Solid box) /C [1 1 0] /BS << /W 1 /S /S >>"),
        annot([320, 700, 570, 740],
              da() + b" /Contents (Dashed border) /C [1 0 0]"
              b" /BS << /W 2 /S /D /D [4 2] >>"),
        annot([40, 630, 300, 690],
              da() + b" /Contents (Beveled) /C [0.9 0.9 0.9] /BS << /W 3 /S /B >>"),
        annot([320, 630, 570, 690],
              da() + b" /Contents (Inset) /C [0.95 0.95 0.8] /BS << /W 3 /S /I >>"),
        annot([40, 570, 300, 620],
              da() + b" /Contents (Underline) /C [0 0 1] /BS << /W 2 /S /U >>"),
        annot([320, 570, 570, 620],
              da() + b" /Contents (Centred) /Q 1 /BS << /W 1 >>"),
        annot([320, 520, 570, 560],
              da() + b" /Contents (Right) /Q 2 /BS << /W 1 >>"),
        annot([40, 420, 300, 500],
              da() + b" /Contents (The quick brown fox jumps over the lazy dog"
              b" and keeps running) /BS << /W 1 >>"),
        annot([320, 400, 570, 500],
              b"/DA (/Helv 0 Tf 0 0 0 rg) /Contents (Auto sized text should"
              b" shrink to fit the plate) /BS << /W 1 >>"),
    ]

    page = add(
        b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d]"
        b" /Resources << >> /Contents %d 0 R /Annots [%s] >>"
        % (page_id + 1, PAGE_W, PAGE_H, content_id,
           b" ".join(b"%d 0 R" % item for item in items))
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
        len(objects) + 1, catalog, xref)
    return bytes(out)


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__.strip().splitlines()[0])
        return 2
    Path(sys.argv[1]).write_bytes(build())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
