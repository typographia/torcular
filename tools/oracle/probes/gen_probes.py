#!/usr/bin/env python3
"""Synthetic minimal PDFs that pin pdfium text-page behaviors.

Each probe is compared against the oracle (chromium/8125 pdfium-dump) with
tools/oracle/probes/check_probes.py; the expectations live in EXPECTATIONS.
"""
from pathlib import Path

OUT = Path(__file__).resolve().parent / "pdfs"


def make_pdf(name, content, fonts=b"/F1 5 0 R"):
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << "
        + fonts + b" >> >>",
        b"<< /Length " + str(len(content)).encode() + b" >>\nstream\n" + content + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>",
    ]
    out = b"%PDF-1.4\n"
    offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + o + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objs)+1}\n0000000000 65535 f \n".encode()
    for off in offsets:
        out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objs)+1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF".encode()
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / name).write_bytes(out)


def main():
    # In-object TJ kerning gaps: pdfium inserts spaces per
    # CalculateBaseSpace/CalculateSpaceThreshold when the kern gap reaches
    # half the space-glyph advance.
    make_pdf(
        "tj-kern.pdf",
        b"BT /F1 9.96 Tf 100 500 Td [(Zonghan Wu) -950 (,) -660 (Shirui) -680 (Pan)] TJ ET",
    )
    # Separate objects with a real gap: GenerateSpace fires above the
    # normalized threshold.
    make_pdf(
        "obj-gap.pdf",
        b"BT /F1 9.96 Tf 100 500 Td (Wu) Tj 0 0 Td 20 Td (,) Tj 20 Td (Shirui) Tj ET",
    )
    print("written to", OUT)


if __name__ == "__main__":
    main()