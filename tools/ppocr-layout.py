#!/usr/bin/env python3
"""Convert PP-OCR / PP-Structure layout results into the analysis JSON
that `torcular translate-dual --analysis` consumes.

Two input shapes are accepted, auto-detected per page:

1. PP-StructureV3: a dict (or a list of dicts) whose result carries
   `layout_det_res.boxes[]`, each with `label` and `coordinate` (four
   image-space points, top-left origin) or a flat `bbox`.
2. PP-Structure classic: a list of pages, each a list of
   `{type, bbox: [x0, y0, x1, y1]}` (or a dict with `layout`).

The converter maps image pixels to PDF points (bottom-left origin): x is
scaled by page_w/image_w, y is flipped around page_h.  Table cells are
emitted only when the input carries them; PP-OCR's table HTML is out of
scope (parse it into cells first if you need per-cell units).

Usage:

    ppocr-layout.py det.json --out layout.json \
        --page-size 612x792 [--image-size 2480x3508]

    torcular translate-dual in.pdf out.pdf --font F.ttf --analysis layout.json
"""

import argparse
import json
import sys


def parse_size(spec):
    w, _, h = spec.lower().partition('x')
    return float(w), float(h)


def flat_bbox(item):
    """Return [x0, y0, x1, y1] from a PP-OCR box."""
    if "bbox" in item:
        b = item["bbox"]
        if len(b) == 4 and not isinstance(b[0], (list, tuple)):
            return [float(v) for v in b]
    pts = item.get("coordinate") or item.get("points")
    if not pts:
        return None
    xs = [float(p[0]) for p in pts]
    ys = [float(p[1]) for p in pts]
    return [min(xs), min(ys), max(xs), max(ys)]


def region_lines(item):
    lines = []
    for line in item.get('lines') or []:
        bbox = flat_bbox(line)
        if bbox and line.get('text'):
            lines.append({'bbox': bbox, 'text': line['text']})
    if not lines and item.get('text'):
        bbox = flat_bbox(item)
        if bbox:
            lines.append({'bbox': bbox, 'text': item['text']})
    return lines


def page_blocks(raw):
    """Yield per-page dicts: {regions:[{label,bbox}], tables:[{bbox,cells}]}."""
    if isinstance(raw, dict) and 'pages' in raw:
        raw = raw['pages']
    if isinstance(raw, dict):
        raw = [raw]
    if isinstance(raw, list) and raw and isinstance(raw[0], dict) and 'layout' in raw[0]:
        pass
    for entry in raw:
        if isinstance(entry, list):
            regions = [{'label': r.get('type', r.get('label', 'text')), 'bbox': r.get('bbox'),
                        'lines': region_lines(r)}
                       for r in entry]
            yield {'regions': [r for r in regions if r['bbox']], 'tables': []}
            continue
        if 'layout' in entry:
            regions = [{'label': r.get('type', r.get('label', 'text')), 'bbox': r.get('bbox'),
                        'lines': region_lines(r)}
                       for r in entry['layout']]
            yield {'regions': [r for r in regions if r['bbox']], 'tables': []}
            continue
        res = entry.get('res', entry)
        layout = res.get('layout_det_res', res.get('layout', {}))
        boxes = layout.get('boxes', []) if isinstance(layout, dict) else []
        regions, tables = [], []
        for box in boxes:
            label = box.get('label', box.get('type', 'text'))
            bbox = flat_bbox(box)
            if not bbox:
                continue
            if label == 'table':
                cells = []
                for cell in box.get('cells', []):
                    cell_bbox = flat_bbox(cell)
                    if cell_bbox:
                        cells.append({'bbox': cell_bbox,
                                      'row': cell.get('row'),
                                      'column': cell.get('column'),
                                      'row_span': cell.get('row_span', 1),
                                      'col_span': cell.get('col_span', 1),
                                      'header': bool(cell.get('header', False))})
                tables.append({'bbox': bbox, 'cells': cells})
            regions.append({'label': label, 'bbox': bbox, 'lines': region_lines(box)})
        yield {'regions': regions, 'tables': tables}


def to_pdf_bbox(bbox, page_w, page_h, img_w, img_h):
    x0, y0, x1, y1 = bbox
    sx, sy = page_w / img_w, page_h / img_h
    return [round(x0 * sx, 3), round(page_h - y1 * sy, 3),
            round(x1 * sx, 3), round(page_h - y0 * sy, 3)]


def convert(raw, page_w, page_h, img_w, img_h):
    pages = []
    for index, block in enumerate(page_blocks(raw), start=1):
        regions = []
        for order, region in enumerate(block['regions']):
            bbox = to_pdf_bbox(region['bbox'], page_w, page_h, img_w, img_h)
            lines = [{'bbox': to_pdf_bbox(line['bbox'], page_w, page_h, img_w, img_h),
                      'text': line['text']} for line in region.get('lines', [])]
            regions.append({'label': region['label'], 'bbox': bbox, 'order': order,
                            'lines': lines})
        tables = []
        for table in block['tables']:
            cells = []
            for cell in table['cells']:
                cells.append({'bbox': to_pdf_bbox(cell['bbox'], page_w, page_h, img_w, img_h),
                              'row': cell.get('row'), 'column': cell.get('column'),
                              'row_span': cell.get('row_span', 1),
                              'col_span': cell.get('col_span', 1),
                              'header': cell.get('header', False)})
            tables.append({'bbox': to_pdf_bbox(table['bbox'], page_w, page_h, img_w, img_h),
                           'cells': cells})
        pages.append({'page': index, 'regions': regions, 'tables': tables})
    return {'pages': pages}


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('input')
    parser.add_argument('--out', required=True)
    parser.add_argument('--page-size', required=True, help='PDF page size in points, WxH')
    parser.add_argument('--image-size', help='detector image size in pixels, WxH')
    parser.add_argument('--producer', default='ppocr', help='producer tag written to the output')
    args = parser.parse_args(argv)
    page_w, page_h = parse_size(args.page_size)
    img_w, img_h = parse_size(args.image_size) if args.image_size else (page_w, page_h)
    with open(args.input, encoding='utf-8') as handle:
        raw = json.load(handle)
    converted = convert(raw, page_w, page_h, img_w, img_h)
    converted['producer'] = args.producer
    with open(args.out, 'w', encoding='utf-8') as handle:
        json.dump(converted, handle, ensure_ascii=False, indent=2)
        handle.write('\n')
    print(f'{len(converted["pages"])} pages -> {args.out}', file=sys.stderr)
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))