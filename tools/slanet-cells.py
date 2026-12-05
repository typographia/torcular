#!/usr/bin/env python3
"""Table cell grid for `torcular translate-dual --cell-grid` (SLANet-plus).

Renders each page's candidate table regions, runs the SLANet-plus ONNX
table-structure model and writes the `torcular-cell-grid-v1` JSON the
engine consumes.  The model and its runtime live OUTSIDE the Rust build on
purpose: the engine never runs ONNX itself, it only reads the cell grid.

Environment (onnxruntime needs a CPython with wheels — the ort-head venv
already carries onnxruntime + numpy + Pillow, so only PyMuPDF was added):

    uv venv --python 3.10 ~/src.pdfium/ort-head/.venv
    uv pip install --python ~/src.pdfium/ort-head/.venv/bin/python \
        pymupdf onnxruntime numpy pillow

Model (7.4 MB):

    modelscope.cn/models/RapidAI/RapidTable -> slanet-plus.onnx
    default path: ~/src.pdfium/ort-head/models/slanet-plus.onnx

Usage:

    slanet-cells.py paper.pdf --pages 1-10 --out cells.json [--dpi 200]
        [--model PATH] [--box PAGE:x0,y0,x1,y1 ...] [--debug-dir DIR]

Candidate tables come from the ENGINE's own table signal by default:
`torcular tables FILE --json` (line-anchored row-like paragraphs).  That
keeps the pipeline consistent — the engine decides what is a table, the
model only supplies the cell grid — and avoids PyMuPDF's `find_tables()`
false positives on charts and code listings.  `--detect pymupdf` switches
to PyMuPDF's detector; `--box` adds explicit regions in PDF points
(y-up, 1-based page).  Output coordinates are PDF points (y-up), matching
the page space the engine reports.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

import fitz
import numpy as np
from PIL import Image, ImageDraw

MAX_LEN = 488
DEFAULT_MODEL = str(Path.home() / "src.pdfium/ort-head/models/slanet-plus.onnx")


def parse_pages(spec: str, page_count: int):
    pages = []
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            start, end = part.split("-", 1)
            pages.extend(range(int(start), int(end) + 1))
        else:
            pages.append(int(part))
    return [page for page in pages if 1 <= page <= page_count]


def parse_boxes(values):
    boxes = {}
    for value in values or []:
        page, rest = value.split(":", 1)
        coords = [float(part) for part in rest.split(",")]
        if len(coords) != 4:
            raise SystemExit(f"--box expects PAGE:x0,y0,x1,y1, got {value!r}")
        boxes.setdefault(int(page), []).append(coords)
    return boxes


def torcular_regions(binary: str, pdf: str, pages_spec: str, page_count: int):
    """Candidate table boxes from `torcular tables --json` (PDF points)."""
    command = [binary, "tables", pdf, "--json"]
    if pages_spec:
        command.extend(["--pages", pages_spec])
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(
            f"torcular tables failed ({binary}): {result.stderr.strip() or result.returncode}"
        )
    try:
        payload = json.loads(result.stdout or "{}")
    except json.JSONDecodeError as error:
        raise SystemExit(f"torcular tables: bad JSON: {error}")
    regions = {}
    for page in payload.get("pages", []):
        number = int(page.get("page", 0))
        boxes = []
        for table in page.get("tables", []):
            box = table.get("box")
            if isinstance(box, list) and len(box) == 4:
                boxes.append([float(value) for value in box])
        if boxes:
            regions[number] = boxes
    return regions


def preprocess(img: np.ndarray):
    h, w = img.shape[:2]
    ratio = MAX_LEN / float(max(h, w))
    rh, rw = max(1, int(h * ratio)), max(1, int(w * ratio))
    resized = np.asarray(Image.fromarray(img).resize((rw, rh), Image.BILINEAR), dtype=np.float32)
    mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
    std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
    padded = np.zeros((MAX_LEN, MAX_LEN, 3), dtype=np.float32)
    padded[:rh, :rw, :] = (resized / 255.0 - mean) / std
    return padded.transpose(2, 0, 1)[None], ratio


class Slanet:
    def __init__(self, model_path: str):
        import onnxruntime as ort

        self.session = ort.InferenceSession(model_path, providers=["CPUExecutionProvider"])
        meta = self.session.get_modelmeta().custom_metadata_map
        chars = meta["character"].split("\n")
        # Merge rule from PP-Structure's TableLabelDecode.
        if "<td></td>" not in chars:
            chars.append("<td></td>")
        chars = [char for char in chars if char != "<td>"]
        self.chars = ["sos"] + chars + ["eos"]
        self.index = {char: i for i, char in enumerate(self.chars)}
        self.td_tokens = {"<td>", "<td", "<td></td>"}

    def cells(self, img: np.ndarray):
        """Returns (html, score, cells) with cells as pixel-space polygons."""
        x, ratio = preprocess(img)
        outputs = self.session.run(None, {"x": x})
        loc = struct = None
        for out in outputs:
            if out.shape[-1] == 8:
                loc = out[0]
            elif out.shape[-1] >= len(self.chars):
                struct = out[0]
        if loc is None or struct is None:
            raise SystemExit(f"unexpected model outputs: {[out.shape for out in outputs]}")

        token_ids = struct.argmax(axis=-1)
        scores = struct.max(axis=-1)
        end_idx = self.index["eos"]
        tokens, cells, confidences = [], [], []
        for i, token_id in enumerate(token_ids):
            if i > 0 and int(token_id) == end_idx:
                break
            text = self.chars[int(token_id)]
            if text in self.td_tokens:
                poly = loc[i].tolist()
                if any(value != 0 for value in poly):
                    points = [
                        [poly[j] * MAX_LEN / ratio, poly[j + 1] * MAX_LEN / ratio]
                        for j in range(0, 8, 2)
                    ]
                    cells.append(points)
            tokens.append(text)
            confidences.append(float(scores[i]))
        html = "".join(tokens)
        score = float(np.mean(confidences)) if confidences else 0.0
        return html, score, cells


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf")
    parser.add_argument("--pages", default="", help="1-based page list, e.g. 1-5,9 (default: all)")
    parser.add_argument("--out", required=True)
    parser.add_argument("--dpi", type=float, default=200.0)
    parser.add_argument("--model", default=DEFAULT_MODEL)
    parser.add_argument("--box", action="append", help="PAGE:x0,y0,x1,y1 in PDF points (y-up)")
    parser.add_argument("--debug-dir", default=None)
    parser.add_argument(
        "--detect",
        choices=["torcular", "pymupdf", "box"],
        default="torcular",
        help="table candidate source (default: the engine's own table paragraphs)",
    )
    parser.add_argument(
        "--torcular",
        default=os.environ.get("TORCULAR", "torcular"),
        help="torcular binary for --detect torcular",
    )
    args = parser.parse_args()

    doc = fitz.open(args.pdf)
    page_numbers = parse_pages(args.pages, doc.page_count) if args.pages else list(
        range(1, doc.page_count + 1)
    )
    manual_boxes = parse_boxes(args.box)
    engine_boxes = {}
    if args.detect == "torcular":
        engine_boxes = torcular_regions(args.torcular, args.pdf, args.pages, doc.page_count)
    model = Slanet(args.model)
    scale = 72.0 / args.dpi

    pages_json = []
    for page_number in page_numbers:
        page = doc[page_number - 1]
        page_height = page.rect.height
        page_width = page.rect.width
        regions = []

        boxes = []
        if args.detect == "torcular":
            boxes = engine_boxes.get(page_number, [])
        if args.detect == "pymupdf":
            boxes = [list(table.bbox) for table in page.find_tables().tables]
            # PyMuPDF rects are y-down; convert to PDF points y-up below.
            boxes = [
                [x0, page_height - y1, x1, page_height - y0] for x0, y0, x1, y1 in boxes
            ]
        boxes = boxes + manual_boxes.get(page_number, [])
        for x0, y0, x1, y1 in boxes:
            # PDF points y-up -> PyMuPDF y-down rects.
            regions.append(fitz.Rect(x0, page_height - y1, x1, page_height - y0))

        tables_json = []
        for index, region in enumerate(regions):
            clip = region + (-4, -4, 4, 4)
            clip &= page.rect
            if clip.is_empty or clip.width < 8 or clip.height < 8:
                continue
            pix = page.get_pixmap(dpi=int(args.dpi), clip=clip)
            img = np.frombuffer(pix.samples, dtype=np.uint8).reshape(pix.height, pix.width, pix.n)
            img = img[:, :, :3].copy()

            html, score, cells = model.cells(img)
            to_points = []
            for poly in cells:
                xs = [pt[0] for pt in poly]
                ys = [pt[1] for pt in poly]
                x0 = clip.x0 + min(xs) * scale
                x1 = clip.x0 + max(xs) * scale
                # PyMuPDF y-down -> PDF points y-up.
                y0 = page_height - (clip.y0 + max(ys) * scale)
                y1 = page_height - (clip.y0 + min(ys) * scale)
                x0 = max(0.0, min(page_width, x0))
                x1 = max(0.0, min(page_width, x1))
                y0 = max(0.0, min(page_height, y0))
                y1 = max(0.0, min(page_height, y1))
                if x1 - x0 < 1.0 or y1 - y0 < 1.0:
                    continue
                to_points.append([round(x0, 2), round(y0, 2), round(x1, 2), round(y1, 2)])

            if not to_points:
                continue
            # Guard against structure-model hallucination on non-tables
            # (charts, code listings): a real cell grid tiles its region
            # without heavy overlap, and a one-cell "table" is no grid at
            # all.  Charts produce dozens of overlapping boxes whose total
            # area far exceeds the region.
            box = [
                round(max(0.0, clip.x0), 2),
                round(page_height - clip.y1, 2),
                round(min(page_width, clip.x1), 2),
                round(page_height - clip.y0, 2),
            ]
            region_area = (box[2] - box[0]) * (box[3] - box[1])
            cell_area = sum((cell[2] - cell[0]) * (cell[3] - cell[1]) for cell in to_points)
            if len(to_points) < 2 or region_area <= 0 or cell_area > 1.35 * region_area:
                print(
                    f"page {page_number}: table {index} rejected "
                    f"({len(to_points)} cells, area ratio {cell_area / max(region_area, 1e-6):.2f})",
                    file=sys.stderr,
                )
                continue
            tables_json.append({"box": box, "cells": to_points, "score": round(score, 4)})

            if args.debug_dir:
                debug_dir = Path(args.debug_dir)
                debug_dir.mkdir(parents=True, exist_ok=True)
                canvas = Image.fromarray(img.copy())
                draw = ImageDraw.Draw(canvas)
                for cell in cells:
                    xs = [pt[0] for pt in cell]
                    ys = [pt[1] for pt in cell]
                    draw.rectangle([min(xs), min(ys), max(xs), max(ys)], outline=(255, 0, 0), width=2)
                canvas.save(debug_dir / f"page{page_number}-table{index}.png")

            print(
                f"page {page_number}: table {index} ({html[:40]!r}) "
                f"{len(to_points)} cells, score {score:.3f}",
                file=sys.stderr,
            )

        if tables_json:
            pages_json.append({"page": page_number, "tables": tables_json})

    payload = {"format": "torcular-cell-grid-v1", "pages": pages_json}
    Path(args.out).write_text(json.dumps(payload, ensure_ascii=False, indent=1))
    total = sum(len(table["cells"]) for page in pages_json for table in page["tables"])
    print(
        f"{args.out}: {len(pages_json)} pages, "
        f"{sum(len(page['tables']) for page in pages_json)} tables, {total} cells",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
