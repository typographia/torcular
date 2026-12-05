#!/usr/bin/env python3
"""Regenerate crates/torcular-content/src/glyphnames_agl.rs from pdf.js.

The pinned pdf.js checkout (refs/engines/pdf.js, see refs.lock) is the
text-semantics oracle.  Its `getGlyphsUnicode` table is the glyph-name set
pdf.js accepts for simple-font text extraction; names it does not know
(e.g. plain "triangle") fall back to char-code identity, which pdfium does
too.  This script converts that table into a Rust binary-search table so
torcular's /Differences text mapping matches the oracle exactly.

    python3 tools/oracle/gen-agl.py
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = ROOT / "refs" / "engines" / "pdf.js" / "src" / "core" / "glyphlist.js"
OUT = (
    ROOT / "torcular" / "crates" / "torcular-content" / "src" / "glyphnames_agl.rs"
)


def main() -> None:
    src = SRC.read_text()
    start = src.index("const getGlyphsUnicode = getLookupTableFactory")
    segment = src[start:]
    end = segment.index("});", segment.index("t.A ="))
    body = segment[: end + 3]
    entries = sorted(set((n, int(h, 16)) for n, h in
                         re.findall(r"t\.(\w+) = 0x([0-9a-fA-F]+);", body)))
    if not entries:
        raise SystemExit("no entries parsed — table format changed?")
    assert not any(n == "triangle" for n, _ in entries), \
        "plain 'triangle' must stay out of the table (T1 Type3 fixtures)"
    assert any(n == "Aacute" for n, _ in entries)

    lines = [
        "// Generated from the pinned pdf.js oracle\n"
        "// (refs/engines/pdf.js/src/core/glyphlist.js, `getGlyphsUnicode`) — the\n"
        "// glyph-name table pdf.js accepts for simple-font text extraction.\n"
        "// Names absent here (e.g. plain \"triangle\") fall back to char-code\n"
        "// identity, matching both pdf.js and pdfium.  Do not edit by hand;\n"
        "// regenerate with tools/oracle/gen-agl.py.\n",
        "\n",
        "/// Sorted by name for binary search.\n",
        "static AGL: &[(&[u8], u32)] = &[\n",
    ]
    for name, value in entries:
        lines.append(f'    (b"{name}", 0x{value:x}),\n')
    lines.append("];\n\n")
    lines.append(
        "/// Standard-AGL-only glyph-name lookup for text extraction.\n"
        "pub(crate) fn agl_name_unicode(name: &[u8]) -> Option<u32> {\n"
        "    AGL\n"
        "        .binary_search_by(|(candidate, _)| (*candidate).cmp(name))\n"
        "        .ok()\n"
        "        .map(|index| AGL[index].1)\n"
        "}\n"
    )
    OUT.write_text("".join(lines))
    print(f"{len(entries)} entries -> {OUT}")


if __name__ == "__main__":
    main()
