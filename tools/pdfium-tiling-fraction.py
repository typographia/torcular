"""A tiling pattern whose step is fractional: 8-unit cell, /XStep 8, /Matrix
scale 0.96, so tiles land every 7.68 px.  The cell paints an 8x8 one-bit
stencil, which is the shape 3bigpreview uses.

Build it, render with both engines, and compare: the tile origins and the cell
content resampling both differ, and the difference is large (MAE 0.42 on a
64x64 page) because a one-bit mask flipped by a fraction of a pixel turns into
whole pixels.

    python3 tools/pdfium-tiling-fraction.py /tmp/tile_frac.pdf
"""
import sys, zlib

def build(objs, path):
    """Minimal PDF writer; see the fixture body for the object list."""
    out = [b"%PDF-1.4\n"]
    offs = [0]
    for i, (body, stream) in enumerate(objs, start=1):
        offs.append(sum(len(x) for x in out))
        d = b"%d 0 obj\n" % i + body
        if stream is not None:
            assert body.endswith(b">>")
            d = b"%d 0 obj\n" % i + body[:-2] + b"/Length %d>>\nstream\n" % len(stream) + stream + b"\nendstream\n"
        d += b"endobj\n"
        out.append(d)
    xref = sum(len(x) for x in out)
    n = len(objs) + 1
    out.append(b"xref\n0 %d\n" % n)
    out.append(b"0000000000 65535 f \n")
    for o in offs[1:]:
        out.append(b"%010d 00000 n \n" % o)
    out.append(b"trailer\n<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % (n, xref))
    open(path, "wb").write(b"".join(out))

rows = [0b00011000, 0b00011000, 0b00011000, 0b11111111,
        0b11111111, 0b00011000, 0b00011000, 0b00011000]
raw = bytes(rows)

cell = b"q 8 0 0 8 0 0 cm /Im7 Do Q\n"
pattern = (b"<</Type/Pattern/PatternType 1/PaintType 1/TilingType 1"
           b"/BBox[0 0 8 8]/XStep 8/YStep 8/Matrix[0.96 0 0 0.96 0 0]/Filter/FlateDecode"
           b"/Resources<</XObject<</Im7 6 0 R>>>>>>")
content = b"q /Pattern cs /P0 scn 0 0 64 64 re f Q\n"

objs = [
    (b"<</Type/Catalog/Pages 2 0 R>>", None),
    (b"<</Type/Pages/Count 1/Kids[3 0 R]>>", None),
    (b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 64 64]/Contents 4 0 R"
     b"/Resources<</Pattern<</P0 5 0 R>>>>>>", None),
    (b"<</Filter/FlateDecode>>", zlib.compress(content)),
    (pattern, zlib.compress(cell)),
    (b"<</Type/XObject/Subtype/Image/Width 8/Height 8/BitsPerComponent 1"
     b"/ImageMask true/Filter/FlateDecode>>", zlib.compress(raw)),
]
build(objs, sys.argv[1] if len(sys.argv) > 1 else "/tmp/tile_frac.pdf")
print("ok")
