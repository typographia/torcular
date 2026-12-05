#!/usr/bin/env python3
"""Pixel oracle for mixed-direction FreeText /RC with HarfBuzz.

The body is "abc " + Hebrew + " def"; the Latin spans carry an explicit
font-size so the parser keeps them as separate style runs (same 24 pt size).
With the harfbuzz feature the Hebrew run is shaped RTL and the runs are
ordered by UAX#9; the page has no /AP, so pdfium generates its own.

    cargo build --release -p torcular-cli --features harfbuzz
    tools/mixed-rtl-oracle.py [--torcular PATH]
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image
import numpy as np
import fitz

FACE = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
ORACLE = Path(__file__).resolve().parent / "oracle" / "pdfium-dump"
FORK = Path(__file__).resolve().parent / "oracle" / "pdfium-dump-fork"


def build(path: Path) -> None:
    doc = fitz.open()
    page = doc.new_page(width=612, height=792)
    page.insert_font(fontname="DejaVu", fontfile=str(FACE))
    annot = page.add_freetext_annot(
        fitz.Rect(100, 100, 500, 170),
        "x",
        fontsize=24,
        fontname="DejaVu",
        text_color=(0, 0, 0),
    )
    doc.xref_set_key(annot.xref, "DA", "(/DejaVu 24 Tf 0 0 0 rg)")
    doc.xref_set_key(
        annot.xref,
        "RC",
        fitz.get_pdf_str(
            "<body><p>"
            "<span style=\"font-size:24pt\">abc </span>"
            "<span>אבג</span>"
            "<span style=\"font-size:24pt\"> def</span>"
            "</p></body>"
        ),
    )
    # fitz writes a stored /AP from /Contents; delete it so the renderer has
    # to generate the appearance from /RC (which is what this oracle checks).
    doc.xref_set_key(annot.xref, "AP", "null")
    font_xref = doc.get_page_fonts(page.number)[0][0]
    catalog = doc.pdf_catalog()
    kind, value = doc.xref_get_key(catalog, "AcroForm")
    if kind == "null":
        acro = doc.get_new_xref()
        doc.update_object(acro, "<<>>")
        doc.xref_set_key(catalog, "AcroForm", f"{acro} 0 R")
    else:
        acro = int(value.split()[0])
    # The reference font map resolves /DA through AcroForm /DR, not the page
    # resources; without this a non-Latin /RC run falls back to a standard face.
    doc.xref_set_key(acro, "DR", "<< /Font << /DejaVu %d 0 R >> >>" % font_xref)
    doc.save(path)


def oracle_has_rich_text(temp: Path) -> bool:
    """Whether the native pdfium oracle honours /RC (EmbedPDF patch).

    The prebuilt oracle is upstream pdfium: it has no CPDF_RichTextParser and
    generates the appearance from /Contents, so an /RC pixel comparison would
    be against the wrong text.  Probe with /RC "MMMMMM" and /Contents "x":
    the patched build paints the six Ms (well over 600 dark pixels at
    144 dpi), upstream paints only the x (about 320).
    """
    pdf = temp / "rich-probe.pdf"
    doc = fitz.open()
    page = doc.new_page(width=612, height=792)
    page.insert_font(fontname="DejaVu", fontfile=str(FACE))
    annot = page.add_freetext_annot(
        fitz.Rect(100, 100, 500, 170),
        "x",
        fontsize=24,
        fontname="DejaVu",
        text_color=(0, 0, 0),
    )
    doc.xref_set_key(annot.xref, "DA", "(/DejaVu 24 Tf 0 0 0 rg)")
    doc.xref_set_key(annot.xref, "RC", fitz.get_pdf_str("<body><p>MMMMMM</p></body>"))
    doc.xref_set_key(annot.xref, "AP", "null")
    doc.save(pdf)
    out = temp / "rich-probe.ppm"
    subprocess.run(
        [str(ORACLE), "--ppm", str(out), "--dpi", "144", str(pdf), "1"],
        check=True,
        capture_output=True,
    )
    image = np.asarray(Image.open(out).convert("RGB")).astype(np.int16)
    return int((image.max(axis=2) < 250).sum()) > 600


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--torcular",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "target/release/torcular",
    )
    args = parser.parse_args()
    if not FACE.exists() or not (ORACLE.exists() or FORK.exists()) or not args.torcular.exists():
        print("skip: face, oracle or torcular binary missing")
        return 0
    with tempfile.TemporaryDirectory() as temp:
        if not FORK.exists() and not oracle_has_rich_text(Path(temp)):
            print("skip: oracle pdfium has no /RC rich-text patch (upstream build)")
            return 0
        pdf = Path(temp) / "mixed-freetext.pdf"
        ours = Path(temp) / "ours.png"
        oracle = Path(temp) / "oracle.ppm"
        build(pdf)
        subprocess.run(
            [str(args.torcular), "render", str(pdf), "1", "--out", str(ours),
             "--dpi", "144"],
            check=True,
            capture_output=True,
        )
        subprocess.run(
            [str(FORK if FORK.exists() else ORACLE), "--ppm", str(oracle), "--dpi", "144", str(pdf), "1"],
            check=True,
            capture_output=True,
        )
        a = np.asarray(Image.open(ours).convert("RGB")).astype(np.int16)
        b = np.asarray(Image.open(oracle).convert("RGB")).astype(np.int16)
        height = min(a.shape[0], b.shape[0])
        width = min(a.shape[1], b.shape[1])
        difference = np.abs(a[:height, :width] - b[:height, :width])
        mae = float(difference.mean()) / 255.0
        print(f"mixed RTL FreeText MAE {mae:.6f} (ours ink "
              f"{(a.max(axis=2) < 250).sum()}, oracle ink "
              f"{(b.max(axis=2) < 250).sum()})")
        return 0 if mae <= 0.02 else 1


if __name__ == "__main__":
    raise SystemExit(main())
