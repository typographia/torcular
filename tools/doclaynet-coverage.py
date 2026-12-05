#!/usr/bin/env python3
"""DocLayNet_extra text-region coverage gate for the S2b layout head.

DocLayNet_extra annotates per-page TEXT CELLS (bbox + text + font), not
COCO layout polygons, so the quantified gate is text-region coverage:
the layout head's text-like regions must cover the ground-truth cells
(translation only needs translatable regions), and predicted text area
should mostly sit on cells (precision).  Runs `torcular layout-head`
per page and reports mean recall/precision over the corpus.

    python3 tools/doclaynet-coverage.py --samples DIR [--limit N] \
        --model doclayoutv3.onnx --dylib libonnxruntime.so
"""
import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

# PP-DocLayoutV3 classes that carry translatable text.
TEXT_CLASSES = {
    "abstract", "aside_text", "content", "doc_title", "figure_title",
    "footnote", "number", "paragraph_title", "reference",
    "reference_content", "text", "vertical_text", "vision_footnote",
    "algorithm", "formula_number", "table",
}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--samples", type=Path, required=True)
    parser.add_argument("--torcular", type=Path, default=Path("target/release/torcular"))
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--dylib", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--score", type=float, default=0.5)
    parser.add_argument("--iou", type=float, default=0.5, help="cell coverage threshold")
    args = parser.parse_args()

    pdfs = sorted(args.samples.glob("*.pdf"))
    if args.limit:
        pdfs = pdfs[: args.limit]
    if not pdfs:
        print(f"no PDFs under {args.samples}", file=sys.stderr)
        return 1

    recalls, precisions, pages = [], [], 0
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for pdf in pdfs:
            meta = args.samples / (pdf.stem + ".json")
            if not meta.exists():
                continue
            cells = json.loads(meta.read_text())
            # Cells live in the COCO-normalized raster space
            # (coco_width/height, e.g. 1025); scale to original points
            # where the layout head emits its regions.
            md = cells["metadata"]
            sx = md["original_width"] / md["coco_width"]
            sy = md["original_height"] / md["coco_height"]
            boxes = [
                (c["bbox"][0] * sx, c["bbox"][1] * sy, c["bbox"][2] * sx, c["bbox"][3] * sy)
                for c in cells["cells"]
            ]
            if not boxes:
                continue
            out = tmp / (pdf.stem + ".head.json")
            result = subprocess.run(
                [
                    "systemd-run", "--user", "--scope", "-q",
                    "-p", "MemoryMax=4G", "-p", "MemorySwapMax=0",
                    str(args.torcular), "layout-head", str(pdf), "1",
                    "--model", str(args.model), "--dylib", str(args.dylib),
                    "--score", str(args.score), "--out", str(out),
                ],
                capture_output=True,
            )
            if result.returncode != 0 or not out.exists():
                failures += 1
                continue
            regions = json.loads(out.read_text())["regions"]
            text_regions = [
                (r["x0"], r["y0"], r["x1"], r["y1"])
                for r in regions
                if r["class"] in TEXT_CLASSES
            ]
            if not text_regions:
                recalls.append(0.0)
                precisions.append(0.0)
                pages += 1
                continue

            # Cell recall: cell center inside a text region OR >= iou of the
            # cell area covered (cells can span merged regions).
            covered = 0
            for x, y, w, h in boxes:
                cx, cy = x + w / 2, y + h / 2
                hit = any(
                    rx0 <= cx <= rx1 and ry0 <= cy <= ry1
                    for rx0, ry0, rx1, ry1 in text_regions
                )
                if hit:
                    covered += 1
                    continue
                area = w * h
                best = 0.0
                for rx0, ry0, rx1, ry1 in text_regions:
                    iw = max(0.0, min(x + w, rx1) - max(x, rx0))
                    ih = max(0.0, min(y + h, ry1) - max(y, ry0))
                    best = max(best, iw * ih / area if area else 0.0)
                if best >= args.iou:
                    covered += 1
            recalls.append(covered / len(boxes))

            # Precision: share of predicted text-region area overlapping cells.
            total_pred = 0.0
            total_cov = 0.0
            for rx0, ry0, rx1, ry1 in text_regions:
                ra = (rx1 - rx0) * (ry1 - ry0)
                total_pred += ra
                cov = 0.0
                # Rasterized overlap via cell-clipping (cells are axis-aligned).
                for x, y, w, h in boxes:
                    iw = max(0.0, min(x + w, rx1) - max(x, rx0))
                    ih = max(0.0, min(y + h, ry1) - max(y, ry0))
                    cov += iw * ih
                total_cov += min(cov, ra)
            precisions.append(total_cov / total_pred if total_pred else 0.0)
            pages += 1

    mean = lambda xs: sum(xs) / len(xs) if xs else 0.0  # noqa: E731
    print(f"pages: {pages} (failures: {failures})")
    print(f"cell recall (center-in-box or >={args.iou} area): {mean(recalls):.4f}")
    print(f"text-area precision (pred area on cells):        {mean(precisions):.4f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
