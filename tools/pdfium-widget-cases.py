#!/usr/bin/env python3
"""Write widget fixtures the corpus lacks: AcroForm fields with no /AP.

    tools/pdfium-widget-cases.py /tmp/widgets.pdf
    torcular render /tmp/widgets.pdf 1 --out ours.png --dpi 72
    tools/oracle/pdfium-dump --ppm theirs.ppm --dpi 72 /tmp/widgets.pdf 1

Every field also carries a stored appearance in a second copy
(tools/...-ap) so the two paths can be compared.  The CJK field embeds a
subset of the bundled AR PL UMing face, so this needs fontTools; --text
replaces its value to probe a particular line break.

The reference resolves some full-width punctuation through a fallback
face in this build, which gives the line a taller ascent and a different
glyph; compare the CJK field's breaks (`torcular text` or the band
positions), not its pixels.
"""

from __future__ import annotations

import io
import sys
from pathlib import Path

PAGE_W, PAGE_H = 612, 792

# A multiline field whose value has no spaces at all: only CPVT's division
# rules can break it.  The text is all ideographs so the field is a clean
# pixel gate; --text can add punctuation, but the reference resolves some
# full-width marks through a fallback face in this build, which moves its
# lines and makes only the breaks comparable.
CJK_VALUE = (
    "这是控件中的中文多行文本没有空格换行必须按字符切分"
    "第二句继续检查多行控件的排版结果是否与参考一致"
)


def subset_cjk(text: str) -> tuple[bytes, dict[int, int], dict[int, str], dict[str, int]]:
    """Subset the bundled CJK face to `text` for an Identity-H font.

    Returns the font program, the advance of every glyph id in 1/1000 em, the
    glyph id to Unicode map and the header metrics the descriptor needs.
    """
    try:
        from fontTools import subset
        from fontTools.ttLib import TTFont
    except ImportError as error:  # pragma: no cover - developer setup
        raise SystemExit(
            "pdfium-widget-cases.py needs fontTools to subset the CJK face"
        ) from error

    path = (
        Path(__file__).resolve().parent.parent
        / "crates/torcular-content/data/fonts/ARPLUMingCN.ttf"
    )
    font = TTFont(str(path))
    options = subset.Options()
    options.layout_features = []
    options.name_IDs = ["*"]
    options.notdef_outline = True
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=text)
    subsetter.subset(font)

    units = font["head"].unitsPerEm
    cmap = font.getBestCmap()
    widths: dict[int, int] = {}
    to_unicode: dict[int, str] = {}
    for ch in text:
        name = cmap.get(ord(ch))
        if name is None:
            continue
        gid = font.getGlyphID(name)
        advance = font["hmtx"].metrics[name][0]
        widths[gid] = round(advance * 1000 / units)
        to_unicode[gid] = ch

    head = font["head"]
    metrics = {
        "bbox": [head.xMin, head.yMin, head.xMax, head.yMax],
        "ascent": font["hhea"].ascent,
        "descent": font["hhea"].descent,
        "cap": font["OS/2"].sCapHeight if hasattr(font["OS/2"], "sCapHeight") else 0,
    }
    buffer = io.BytesIO()
    font.save(buffer)
    return buffer.getvalue(), widths, to_unicode, metrics


def to_unicode_cmap(to_unicode: dict[int, str]) -> bytes:
    lines = [
        "/CIDInit /ProcSet findresource begin",
        "12 dict begin",
        "begincmap",
        "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def",
        "/CMapName /Adobe-Identity-UCS def",
        "/CMapType 2 def",
        "1 begincodespacerange",
        "<0000> <FFFF>",
        "endcodespacerange",
    ]
    entries = sorted(to_unicode.items())
    for start in range(0, len(entries), 100):
        chunk = entries[start : start + 100]
        lines.append("%d beginbfchar" % len(chunk))
        for gid, ch in chunk:
            lines.append("<%04X> <%s>" % (gid, ch.encode("utf-16-be").hex().upper()))
        lines.append("endbfchar")
    lines += [
        "endcmap",
        "CMapName currentdict /CMap defineresource pop",
        "end",
        "end",
    ]
    return "\n".join(lines).encode("ascii")


def build(with_ap: bool, value: str = CJK_VALUE) -> bytes:
    objects: list[bytes] = []

    def add(body: bytes) -> int:
        objects.append(body)
        return len(objects)

    def stream(body: bytes, extra: bytes = b"") -> int:
        return add(
            b"<< /Length %d %s>>\nstream\n" % (len(body), extra) + body + b"\nendstream"
        )

    font = add(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
    )

    # The CJK face, embedded as a subset so the fixture does not depend on
    # installed fonts: Type0 with Identity-H, so a CID is the glyph id.
    program, widths, to_unicode, cjk_metrics = subset_cjk(value)
    cjk_file = stream(program, b"/Length1 %d" % len(program))
    cjk_descriptor = add(
        b"<< /Type /FontDescriptor /FontName /ARPLUMingCN /Flags 4"
        b" /FontBBox [%d %d %d %d] /ItalicAngle 0 /Ascent %d /Descent %d"
        b" /CapHeight %d /StemV 80 /FontFile2 %d 0 R >>"
        % (
            *cjk_metrics["bbox"],
            cjk_metrics["ascent"],
            cjk_metrics["descent"],
            cjk_metrics["cap"],
            cjk_file,
        )
    )
    widths_array = b" ".join(
        b"%d [%d]" % (gid, width) for gid, width in sorted(widths.items())
    )
    cjk_descendant = add(
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ARPLUMingCN"
        b" /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>"
        b" /FontDescriptor %d 0 R /CIDToGIDMap /Identity /DW 1000 /W [%s] >>"
        % (cjk_descriptor, widths_array)
    )
    cjk_tounicode = stream(to_unicode_cmap(to_unicode))
    cjk_font = add(
        b"<< /Type /Font /Subtype /Type0 /BaseFont /ARPLUMingCN /Encoding /Identity-H"
        b" /DescendantFonts [%d 0 R] /ToUnicode %d 0 R >>"
        % (cjk_descendant, cjk_tounicode)
    )

    def ap(width: int, height: int, content: bytes) -> int:
        return add(
            b"<< /Type /XObject /Subtype /Form /BBox [0 0 %d %d]"
            b" /Resources << /Font << /Helv %d 0 R >> >> /Length %d >>\nstream\n"
            % (width, height, font, len(content))
            + content
            + b"\nendstream"
        )

    fields = []

    # A text field with a value and a border.
    body = {
        b"FT": b"/Tx",
        b"T": b"(name)",
        b"Rect": b"[40 700 300 730]",
        b"DA": b"(/Helv 12 Tf 0 0 0 rg)",
        b"V": b"(Hello)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    # A checked check box and an unchecked one.
    for index, (state, rect) in enumerate(
        [(b"/Yes", b"[320 700 340 720]"), (b"/Off", b"[360 700 380 720]")]
    ):
        body = {
            b"FT": b"/Btn",
            b"T": b"(check%d)" % index,
            b"Rect": rect,
            b"V": state,
            b"AS": state,
            b"DA": b"(/Helv 0 Tf 0 0 0 rg)",
            b"MK": b"<< /CA (4) /BG [1 1 1] /BC [0 0 0] >>",
            b"BS": b"<< /W 1 /S /S >>",
        }
        fields.append(body)

    # A radio button, on and off.
    for index, (state, rect) in enumerate(
        [(b"/l", b"[40 660 60 680]"), (b"/Off", b"[80 660 100 680]")]
    ):
        body = {
            b"FT": b"/Btn",
            b"T": b"(radio%d)" % index,
            b"Ff": b"32768",
            b"Rect": rect,
            b"V": state,
            b"AS": state,
            b"DA": b"(/Helv 0 Tf 0 0 0 rg)",
            b"MK": b"<< /CA (l) /BG [1 1 1] /BC [0 0 0] >>",
            b"BS": b"<< /W 1 /S /S >>",
        }
        fields.append(body)

    # A push button with a caption.
    body = {
        b"FT": b"/Btn",
        b"T": b"(push)",
        b"Ff": b"65536",
        b"Rect": b"[320 660 440 690]",
        b"DA": b"(/Helv 12 Tf 0 0 0 rg)",
        b"MK": b"<< /CA (Button) /BG [0.75 0.75 0.75] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    # A multi-line field, a comb field and a password field.
    body = {
        b"FT": b"/Tx",
        b"T": b"(multiline)",
        b"Ff": b"4096",
        b"Rect": b"[40 500 300 560]",
        b"DA": b"(/Helv 10 Tf 0 0 0 rg)",
        b"V": b"(First line\\rSecond line that wraps around the plate)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    body = {
        b"FT": b"/Tx",
        b"T": b"(comb)",
        b"Ff": b"16777216",
        b"MaxLen": b"4",
        b"Rect": b"[320 500 440 525]",
        b"DA": b"(/Helv 12 Tf 0 0 0 rg)",
        b"V": b"(AB)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    body = {
        b"FT": b"/Tx",
        b"T": b"(password)",
        b"Ff": b"8192",
        b"Rect": b"[40 460 200 485]",
        b"DA": b"(/Helv 10 Tf 0 0 0 rg)",
        b"V": b"(secret)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    # A CJK multi-line field with no spaces: the wrap is CPVT's character
    # division, not word splitting.
    body = {
        b"FT": b"/Tx",
        b"T": b"(cjk)",
        b"Ff": b"4096",
        b"Rect": b"[40 120 300 250]",
        b"DA": b"(/CJK 12 Tf 0 0 0 rg)",
        b"V": b"<FEFF"
        + value.encode("utf-16-be").hex().upper().encode("ascii")
        + b">",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    # A combo box and a list box.
    body = {
        b"FT": b"/Ch",
        b"T": b"(combo)",
        b"Ff": b"131072",
        b"Rect": b"[40 600 300 625]",
        b"DA": b"(/Helv 10 Tf 0 0 0 rg)",
        b"Opt": b"[(Alpha) (Beta) (Gamma)]",
        b"V": b"(Beta)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    body = {
        b"FT": b"/Ch",
        b"T": b"(list)",
        b"Rect": b"[320 560 500 625]",
        b"DA": b"(/Helv 10 Tf 0 0 0 rg)",
        b"Opt": b"[(One) (Two) (Three)]",
        b"V": b"(Two)",
        b"MK": b"<< /BG [1 1 1] /BC [0 0 0] >>",
        b"BS": b"<< /W 1 /S /S >>",
    }
    fields.append(body)

    annots = []
    for body in fields:
        extra = b""
        if with_ap:
            rect = body[b"Rect"][1:-1].split()
            width = int(float(rect[2]) - float(rect[0]))
            height = int(float(rect[3]) - float(rect[1]))
            caption = body.get(b"MK", b"")
            text = b"stored"
            form = ap(
                width,
                height,
                b"BT /Helv 10 Tf 4 4 Td (%s) Tj ET" % text,
            )
            if body[b"FT"] == b"/Btn":
                # A button's /AP /N is a dictionary of states, never a stream
                # (ISO 32000-1 12.5.5), so give it both states.
                off = ap(width, height, b"q 0.9 g 0 0 %d %d re f Q" % (width, height))
                on = ap(
                    width,
                    height,
                    b"q 0.9 g 0 0 %d %d re f Q BT /Helv 8 Tf 2 2 Td (%s) Tj ET"
                    % (width, height, text),
                )
                extra = b" /AP << /N << /Off %d 0 R /Yes %d 0 R /l %d 0 R >> >>" % (
                    off,
                    on,
                    on,
                )
            else:
                extra = b" /AP << /N %d 0 R >>" % form
        parts = [b"<< /Type /Annot /Subtype /Widget /F 4"]
        for key, value in body.items():
            parts.append(b"/" + key + b" " + value)
        if extra:
            parts.append(extra)
        parts.append(b">>")
        annots.append(add(b" ".join(parts)))

    page = add(
        b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %d %d]"
        b" /Resources << /Font << /Helv %d 0 R /CJK %d 0 R >> >> /Annots [%s] >>"
        % (
            len(objects) + 2,
            PAGE_W,
            PAGE_H,
            font,
            cjk_font,
            b" ".join(b"%d 0 R" % annot for annot in annots),
        )
    )
    pages = add(b"<< /Type /Pages /Kids [%d 0 R] /Count 1 >>" % page)
    catalog = add(
        b"<< /Type /Catalog /Pages %d 0 R /AcroForm << /Fields [%s]"
        b" /DA (/Helv 0 Tf 0 0 0 rg)"
        b" /DR << /Font << /Helv %d 0 R /CJK %d 0 R >> >> >> >>"
        % (
            pages,
            b" ".join(b"%d 0 R" % annot for annot in annots),
            font,
            cjk_font,
        )
    )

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
    argv = sys.argv[1:]
    value = CJK_VALUE
    positional: list[str] = []
    index = 0
    while index < len(argv):
        if argv[index] == "--text" and index + 1 < len(argv):
            value = argv[index + 1]
            index += 2
        elif argv[index].startswith("--"):
            index += 1
        else:
            positional.append(argv[index])
            index += 1
    if len(positional) != 1:
        print(__doc__.strip().splitlines()[0])
        return 2
    Path(positional[0]).write_bytes(build(with_ap="--ap" in argv, value=value))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
