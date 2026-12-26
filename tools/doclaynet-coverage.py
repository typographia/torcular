#!/usr/bin/env python3
"""DocLayNet_extra text-region coverage gate for the S2b layout head (v2).

DocLayNet_extra annotates per-page TEXT CELLS (bbox + text + font), not
COCO layout polygons, so the quantified gate is text-region coverage:
the layout head's text-like regions must cover the ground-truth cells
(translation only needs translatable regions), and predicted text area
should mostly sit on cells (precision).  Runs `torcular layout-head`
per page and reports mean recall/precision over the corpus.

     python3 tools/doclaynet-coverage.py --samples DIR [--limit N] \
         --model doclayoutv3.onnx --dylib libonnxruntime.so \
         [--min-recall 0.72] [--min-precision 0.50] [--json-out FILE]

v2 adds per-class cell coverage when cells carry a class/category/label,
a structured JSON report, and non-zero exit status when page failures or
the requested recall/precision thresholds are not met.
"""
import argparse
import json
import shutil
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


def cell_class(cell):
    for key in ("class", "category", "label", "type"):
        value = cell.get(key)
        if isinstance(value, str) and value:
            return value
    return None


def cell_covered(box, text_regions, iou):
    x, y, w, h = box
    cx, cy = x + w / 2, y + h / 2
    for rx0, ry0, rx1, ry1 in text_regions:
        if rx0 <= cx <= rx1 and ry0 <= cy <= ry1:
            return True
    area = w * h
    if not area:
        return False
    for rx0, ry0, rx1, ry1 in text_regions:
        iw = max(0.0, min(x + w, rx1) - max(x, rx0))
        ih = max(0.0, min(y + h, ry1) - max(y, ry0))
        if iw * ih / area >= iou:
            return True
    return False


def page_metrics(boxes, text_regions, iou):
    if not boxes:
        return None
    covered = 0
    class_covered = {}
    class_total = {}
    for cell in boxes:
        box, label = cell
        hit = bool(text_regions) and cell_covered(box, text_regions, iou)
        covered += int(hit)
        if label:
            class_total[label] = class_total.get(label, 0) + 1
            class_covered[label] = class_covered.get(label, 0) + int(hit)
    recall = covered / len(boxes)

    total_pred = 0.0
    total_cov = 0.0
    for rx0, ry0, rx1, ry1 in text_regions:
        ra = (rx1 - rx0) * (ry1 - ry0)
        if ra <= 0:
            continue
        total_pred += ra
        cov = 0.0
        for x, y, w, h in (box for box, _ in boxes):
            iw = max(0.0, min(x + w, rx1) - max(x, rx0))
            ih = max(0.0, min(y + h, ry1) - max(y, ry0))
            cov += iw * ih
        total_cov += min(cov, ra)
    precision = total_cov / total_pred if total_pred else 0.0
    class_recall = {
        label: class_covered[label] / total
        for label, total in sorted(class_total.items())
    }
    return {
        "cells": len(boxes),
        "covered": covered,
        "recall": recall,
        "predicted_area": total_pred,
        "covered_area": total_cov,
        "precision": precision,
        "class_recall": class_recall,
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
    parser.add_argument("--min-recall", type=float, default=0.0)
    parser.add_argument("--min-precision", type=float, default=0.0)
    parser.add_argument("--max-failures", type=int, default=0)
    parser.add_argument("--json-out", type=Path, default=None)
    parser.add_argument(
        "--no-memory-scope",
        action="store_true",
        help="skip systemd-run --user --scope MemoryMax=4G (also automatic when systemd-run is unavailable)",
    )
    args = parser.parse_args()

    pdfs = sorted(args.samples.glob("*.pdf"))
    if args.limit:
        pdfs = pdfs[: args.limit]
    if not pdfs:
        print(f"no PDFs under {args.samples}", file=sys.stderr)
        return 1

    recalls, precisions, pages = [], [], 0
    failures = 0
    skipped = 0
    per_page = []
    class_hits = {}
    class_totals = {}
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for pdf in pdfs:
            meta = args.samples / (pdf.stem + ".json")
            if not meta.exists():
                skipped += 1
                continue
            cells = json.loads(meta.read_text())
            # Cells live in the COCO-normalized raster space
            # (coco_width/height, e.g. 1025); scale to original points
            # where the layout head emits its regions.
            md = cells["metadata"]
            sx = md["original_width"] / md["coco_width"]
            sy = md["original_height"] / md["coco_height"]
            boxes = []
            for cell in cells["cells"]:
                bbox = cell["bbox"]
                box = (bbox[0] * sx, bbox[1] * sy, bbox[2] * sx, bbox[3] * sy)
                boxes.append((box, cell_class(cell)))
            if not boxes:
                skipped += 1
                continue
            out = tmp / (pdf.stem + ".head.json")
            command = [
                str(args.torcular), "layout-head", str(pdf), "1",
                "--model", str(args.model), "--dylib", str(args.dylib),
                "--score", str(args.score), "--out", str(out),
            ]
            if not args.no_memory_scope and shutil.which("systemd-run"):
                command = [
                    "systemd-run", "--user", "--scope", "-q",
                    "-p", "MemoryMax=4G", "-p", "MemorySwapMax=0",
                ] + command
            result = subprocess.run(command, capture_output=True)
            if result.returncode != 0 or not out.exists():
                failures += 1
                per_page.append({"pdf": pdf.name, "status": "failed"})
                continue
            regions = json.loads(out.read_text())["regions"]
            text_regions = [
                (r["x0"], r["y0"], r["x1"], r["y1"])
                for r in regions
                if r["class"] in TEXT_CLASSES
            ]
            metrics = page_metrics(boxes, text_regions, args.iou)
            recalls.append(metrics["recall"])
            precisions.append(metrics["precision"])
            for label, recall in metrics["class_recall"].items():
                entry = class_hits.setdefault(label, [0, 0])
                count = sum(1 for _, cell_label in boxes if cell_label == label)
                entry[0] += round(recall * count)
                entry[1] += count
            class_totals.update(
                {
                    label: class_totals.get(label, 0) + sum(
                        1 for _, cell_label in boxes if cell_label == label
                    )
                    for label in metrics["class_recall"]
                }
            )
            pages += 1
            per_page.append(
                {
                    "pdf": pdf.name,
                    "status": "ok",
                    "recall": metrics["recall"],
                    "precision": metrics["precision"],
                    "cells": metrics["cells"],
                    "covered": metrics["covered"],
                    "class_recall": metrics["class_recall"],
                }
            )

    mean = lambda xs: sum(xs) / len(xs) if xs else 0.0  # noqa: E731
    mean_recall = mean(recalls)
    mean_precision = mean(precisions)
    class_recall = {
        label: class_hits[label][0] / class_totals[label]
        for label in sorted(class_hits)
    }
    passed = (
        pages > 0
        and failures <= args.max_failures
        and mean_recall >= args.min_recall
        and mean_precision >= args.min_precision
    )
    report = {
        "pages": pages,
        "failures": failures,
        "skipped": skipped,
        "min_recall": args.min_recall,
        "min_precision": args.min_precision,
        "max_failures": args.max_failures,
        "mean_recall": mean_recall,
        "mean_precision": mean_precision,
        "class_recall": class_recall,
        "passed": passed,
        "per_page": per_page,
    }
    if args.json_out:
        args.json_out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"pages: {pages} (failures: {failures}, skipped: {skipped})")
    print(f"cell recall (center-in-box or >={args.iou} area): {mean_recall:.4f}")
    print(f"text-area precision (pred area on cells):        {mean_precision:.4f}")
    if class_recall:
        summary = ", ".join(f"{k}={v:.3f}" for k, v in class_recall.items())
        print(f"class recall: {summary}")
    print(
        f"gate: {'pass' if passed else 'fail'} "
        f"(min recall {args.min_recall:.4f}, min precision {args.min_precision:.4f}, "
        f"failures {failures}/{args.max_failures})"
    )
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
