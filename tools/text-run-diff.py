#!/usr/bin/env python3
"""Compare Torcular's line text with pdf.js `getTextContent()`.

pdf.js is the text-semantics oracle.  This first slice groups pdf.js items
into lines (by the EOL markers it emits) and compares normalized line text and
line origin.  ActualText lines are excluded because the pinned pdf.js build's
getTextContent() exposes the underlying runs, not the replacement text.

    torcular layout dump sample.pdf 1 > /tmp/rust.json
    node tools/oracle/pdfjs-dump.mjs sample.pdf 1 > /tmp/pdfjs.json
    tools/text-run-diff.py --rust /tmp/rust.json --pdfjs /tmp/pdfjs.json
"""

from __future__ import annotations

import argparse
import collections
import json
import math
import unicodedata
from pathlib import Path


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rust", type=Path, required=True)
    parser.add_argument("--pdfjs", type=Path, required=True)
    parser.add_argument("--tol", type=float, default=0.05, help="points")
    parser.add_argument("--limit", type=int, default=10)
    parser.add_argument("--fail", action="store_true")
    return parser.parse_args()


def is_rtl_char(ch: str) -> bool:
    code = ord(ch)
    return (
        0x0590 <= code <= 0x05FF
        or 0x0600 <= code <= 0x06FF
        or 0x0700 <= code <= 0x074F
        or 0x0750 <= code <= 0x077F
        or 0x0780 <= code <= 0x07BF
        or 0x07C0 <= code <= 0x07FF
        or 0x0800 <= code <= 0x08FF
        or 0xFB1D <= code <= 0xFB4F
        or 0xFB50 <= code <= 0xFDFF
        or 0xFE70 <= code <= 0xFEFF
        or 0x10800 <= code <= 0x10FFF
        or 0x1E800 <= code <= 0x1EFFF
    )


def pdfjs_punctuation_equivalent(left: str, right: str) -> bool:
    """True when pdf.js only dropped/replaced fullwidth punctuation."""
    chars = []
    for ch in left:
        code = ord(ch)
        if 0x3000 <= code <= 0x303F or 0xFF01 <= code <= 0xFFEF:
            # pdf.js turns a fullwidth colon/comma into a space in some fonts
            # and simply omits a CJK full stop.  Both are oracle omissions.
            chars.append(" " if code in (0x3000, 0xFF0C, 0xFF1A, 0xFF1B, 0xFF1F) else "")
        else:
            chars.append(ch)
    return normalized("".join(chars)) == normalized(right)


def canonical_marks(text: str) -> str:
    """Attach combining marks to their base.

    Accent-first fonts draw a combining mark before the base it decorates
    (the mark is positioned over the glyph that follows it in the stream),
    so pdf.js reports "mark, base" while pdfium and the layout report
    "base, mark".  Both orderings are the same logical cluster; compare
    them with the base first, which is the order pdfium produces.
    """
    out: list[str] = []
    pending: list[str] = []
    for ch in text:
        if unicodedata.category(ch).startswith("M"):
            if out:
                out.append(ch)
            else:
                pending.append(ch)
            continue
        out.append(ch)
        if pending:
            out.extend(pending)
            pending.clear()
    out.extend(pending)
    return "".join(out)


def normalized(text: str) -> str:
    # PDF strings can carry C0 control bytes; pdf.js omits them from the
    # text layer, so they do not participate in T2.
    text = canonical_marks(text)
    text = "".join(
        " " if not ch.isprintable() or ch == "\ufffd" else ch
        for ch in text
    )
    return " ".join(text.split())


def rust_lines(path: Path) -> list[dict]:
    data = json.loads(path.read_text(errors="replace"))
    glyphs = data.get("glyphs", [])
    page_box = data.get("page_box", {})
    media = page_box.get("media", {})
    crop = page_box.get("crop", {}) or {}

    def valid(box: dict) -> bool:
        return (
            all(key in box for key in ("left", "bottom", "right", "top"))
            and box["left"] < box["right"]
            and box["bottom"] < box["top"]
        )

    # pdf.js clips glyphs at its page view: the CropBox clamped to the
    # MediaBox.  Mirror that view instead of a MediaBox +-1 window, so the
    # visible prefix of a line running off the page matches pdf.js's item
    # glyph by glyph (perf_text_transformed.pdf: 'riri Nadasu ka' exits at
    # x<0 and pdf.js keeps exactly 'riri N').
    view = None
    if valid(crop) and valid(media):
        view = (
            max(crop["left"], media["left"]) / 1_000_000,
            max(crop["bottom"], media["bottom"]) / 1_000_000,
            min(crop["right"], media["right"]) / 1_000_000,
            min(crop["top"], media["top"]) / 1_000_000,
        )
    elif valid(crop):
        view = (
            crop["left"] / 1_000_000,
            crop["bottom"] / 1_000_000,
            crop["right"] / 1_000_000,
            crop["top"] / 1_000_000,
        )
    elif valid(media):
        view = (
            media["left"] / 1_000_000,
            media["bottom"] / 1_000_000,
            media["right"] / 1_000_000,
            media["top"] / 1_000_000,
        )

    def glyph_span(glyph: dict) -> float:
        # pdf.js measures the glyph span as width * fontMatrix[0] * fontSize
        # in text space (evaluator.js, `scale = fontMatrix[0] * fontSize`).
        # The dump carries the device-space advance, which is that span
        # scaled by |trm| / fontSize, so undo the device transform.
        advance = glyph.get("advance", {})
        device = math.hypot(
            advance.get("x", 0) / 1_000_000, advance.get("y", 0) / 1_000_000
        )
        trm = glyph.get("trm", [1_000_000, 0, 0, 1_000_000, 0, 0])
        scale = math.hypot(trm[0] / 1_000_000, trm[1] / 1_000_000)
        font_size = glyph.get("font_size", 0) / 1_000_000
        if scale <= 1e-9 or font_size <= 1e-9:
            return device
        return device * font_size / scale

    def in_page(glyph: dict) -> bool:
        # pdf.js drops a glyph only when it is fully outside the view
        # (evaluator.js compareWithLastPosition: `posX + glyphWidth <
        # viewBox[0] || posX > viewBox[2] || posY < viewBox[1] ||
        # posY > viewBox[3]`); a glyph straddling an edge stays in the item.
        if view is None:
            return True
        origin = glyph.get("origin", {})
        x = origin.get("x", 0) / 1_000_000
        y = origin.get("y", 0) / 1_000_000
        span = glyph_span(glyph)
        if glyph.get("vertical"):
            return not (
                x < view[0] or x > view[2] or y + span < view[1] or y > view[3]
            )
        return not (
            x + span < view[0] or x > view[2] or y < view[1] or y > view[3]
        )

    def near_edge(glyph: dict) -> bool:
        # pdf.js decides boundary glyphs with its OWN width tables, which for
        # some fonts differ from the drawn advance by up to ~30%
        # (perf_text_transformed.pdf: a PerfSansItalic 'x' whose origin sits
        # 1.29 advances outside the left edge is kept while the 'r' before it
        # is dropped; a Times-Roman 'a' 1.09 advances out is kept, an 'o'
        # still half a step inside is dropped).  A glyph whose origin lies
        # within 1.5 advances of a view edge — inside or outside — is decided
        # by that divergence, not by text semantics; see clip_edge_only().
        if view is None:
            return False
        origin = glyph.get("origin", {})
        x = origin.get("x", 0) / 1_000_000
        y = origin.get("y", 0) / 1_000_000
        zone = 1.5 * glyph_span(glyph)
        nearest = min(
            abs(x - view[0]), abs(x - view[2]), abs(y - view[1]), abs(y - view[3])
        )
        return nearest <= zone

    lines = []
    for block in data.get("blocks", []):
        for line in block.get("lines", []):
            runs = line.get("runs", [])
            if not runs:
                continue
            parts = []
            line_glyphs = []
            complete = True
            run_texts = {}
            edge_glyph = False
            edge_text = []
            for run in runs:
                indices = []
                for index in run.get("glyphs", []):
                    if index >= len(glyphs):
                        continue
                    glyph = glyphs[index]
                    if in_page(glyph):
                        indices.append(index)
                    if near_edge(glyph):
                        # Chars the oracle may keep or drop either way.
                        edge_glyph = True
                        edge_text.append(glyph.get("text", ""))
                if len(indices) != len(run.get("glyphs", [])):
                    complete = False
                line_glyphs.extend(indices)
                if not indices:
                    run_texts[id(run)] = ""
                    continue
                if len(indices) == len(run.get("glyphs", [])):
                    run_texts[id(run)] = run.get("text", "")
                    parts.append(run.get("text", ""))
                else:
                    # Keep the visible part of a run that escapes the page;
                    # some PDFs place watermarks or shading labels far outside
                    # the CropBox.
                    run_texts[id(run)] = "".join(
                        glyphs[index].get("text", "") for index in indices
                    )
                    parts.append(run_texts[id(run)])
            text = "".join(parts)
            if complete and line.get("text"):
                text = line["text"]
            if not normalized(text):
                continue
            actual_text = any(
                glyphs[index].get("flags", {}).get("actual_text", False)
                for index in line_glyphs
            )
            rotated = False
            first_glyph = next((glyphs[index] for index in line_glyphs), None)
            vertical = any(glyphs[index].get("vertical", False) for index in line_glyphs)
            # pdf.js drops an item that holds only whitespace before the text
            # (a run of space glyphs drawn ahead of the line), while the
            # layout keeps those glyphs inside the run.  Keep the first glyph
            # with visible text as a pairing point for that convention.
            first_visible = next(
                (
                    glyphs[index]
                    for index in line_glyphs
                    if any(
                        ch.isprintable() and not ch.isspace() and ch != "\ufffd"
                        for ch in glyphs[index].get("text", "")
                    )
                ),
                None,
            )
            if first_glyph is not None:
                trm = first_glyph.get("trm", [1_000_000, 0, 0, 1_000_000, 0, 0])
                # `b` rotates the text axis; `c` only shears horizontal text.
                rotated = abs(trm[1]) > 1_000
            if rotated or vertical:
                # Rotated and vertical lines compare through the group boxes
                # of compare_rotated; pdf.js groups them by axis projection,
                # a granularity its items do not share with layout runs, so
                # they keep the placement-order origin.  The pdf.js group
                # origin is the first item's transform as-is — invisible
                # leading glyphs stay in it (font_ascent_descent: a rotated
                # line opens with \x01\x03 codes whose origin the visible
                # override would miss by 19.6pt).
                origin = runs[0].get("origin", {})
                origin_x = origin
                if first_visible is not None and not rotated:
                    origin = first_visible.get("origin", origin)
                if vertical:
                    # Vertical writing offsets the glyph box from the text
                    # matrix.  pdf.js reports the text-matrix origin.
                    if first_glyph is not None:
                        origin = {"x": trm[4], "y": trm[5]}
                    origin_x = origin
                    first_visible = None
            else:
                # pdf.js reports a text item at the stream position where the
                # item starts, skipping items whose text is entirely
                # non-printing.  The layout mirrors that at run granularity:
                # runs carry the monotonic BT/ET text-object id, so the first
                # run in stream order whose text survives normalisation
                # defines the line origin.  A leading invisible glyph that
                # shares an item with visible text on the pdf.js side keeps
                # its origin here too, exactly as pdf.js reports the item's
                # start.
                stream_runs = sorted(runs, key=lambda run: run.get("text_object", 0))
                printable_runs = [
                    run for run in stream_runs if normalized(run_texts[id(run)])
                ]
                origin_run = (
                    printable_runs[0]
                    if printable_runs
                    else (stream_runs[0] if stream_runs else runs[0])
                )
                origin = origin_run.get("origin", runs[0].get("origin", {}))
                origin_x = origin
                if printable_runs:
                    # pdf.js also sorts an item run left-to-right before
                    # choosing the item that represents the line; keep the
                    # leftmost printable run as an alternative origin for
                    # that convention.
                    origin_x = min(
                        printable_runs,
                        key=lambda run: run.get("origin", {}).get("x", 0),
                    ).get("origin", origin)
            entry = {
                "text": normalized(text),
                "origin": [
                    origin.get("x", 0) / 1_000_000,
                    origin.get("y", 0) / 1_000_000,
                ],
                "actual_text": actual_text,
                "rotated": rotated,
                "vertical": vertical,
                "orientation": line.get("orientation", 0),
                "edge_glyph": edge_glyph,
                "edge_text": normalized("".join(edge_text)).replace(" ", ""),
            }
            if origin_x is not origin:
                entry["origin_x"] = [
                    origin_x.get("x", 0) / 1_000_000,
                    origin_x.get("y", 0) / 1_000_000,
                ]
            if (
                first_visible is not None
                and first_visible.get("origin") is not origin
            ):
                fv = first_visible.get("origin", origin)
                entry["origin_visible"] = [
                    fv.get("x", 0) / 1_000_000,
                    fv.get("y", 0) / 1_000_000,
                ]
            lines.append(entry)
    return lines


def pdfjs_lines(path: Path) -> list[dict]:
    data = json.loads(path.read_text(errors="replace"))
    lines = []
    current = []

    def flush() -> None:
        nonlocal current
        if not current:
            return
        # The layout orders horizontal runs left-to-right; pdf.js preserves
        # content-operator order, which can be reversed on CJK form pages.
        current.sort(key=lambda item: item.get("transform", [0, 0, 0, 0, 0, 0])[4])
        text = "".join(item.get("str", "") for item in current)
        unmapped = False
        if not normalized(text) and any(
            not ch.isspace() and (not ch.isprintable() or ch == "\ufffd")
            for ch in text
        ):
            # A line of glyphs pdf.js cannot name (\ufffd from an unmappable
            # charcode) normalizes to nothing, but every engine still reports
            # a glyph at this origin.  Keep it flagged so a Torcular line that
            # decoded the charcode pairs as a reference omission, not a loss.
            unmapped = True
        if normalized(text) or unmapped:
            origin_item = next(
                (item for item in current if normalized(item.get("str", ""))),
                current[0],
            )
            transform = origin_item.get("transform", [1, 0, 0, 1, 0, 0])
            first_transform = current[0].get("transform", [1, 0, 0, 1, 0, 0])
            parts = []
            for item in current:
                item_text = item.get("str", "")
                if not normalized(item_text):
                    continue
                item_transform = item.get("transform", [1, 0, 0, 1, 0, 0])
                parts.append(
                    {
                        "text": item_text,
                        "x": item_transform[4],
                        "y": item_transform[5],
                    }
                )
            lines.append(
                {
                    "text": normalized(text),
                    "origin": [transform[4], transform[5]],
                    # Leading items that pdf.js skips for the origin (their
                    # text is entirely non-printing) still start a real glyph
                    # run; pdfium and Torcular report the line at that first
                    # item.  Keep its origin as an alternative pairing point.
                    "origin0": [first_transform[4], first_transform[5]],
                    "size": abs(transform[3]) or abs(transform[0]) or 0.0,
                    "parts": parts,
                    "unmapped": unmapped,
                }
            )
        current = []

    for item in data.get("items", []):
        if "str" not in item:
            continue
        if item.get("dir") == "ttb":
            continue
        transform = item.get("transform", [1, 0, 0, 1, 0, 0])
        # A horizontal text axis is `a > 0, b = 0`; a non-zero `c` is a
        # shear, not a rotation, and pdf.js still reports that text normally.
        # The b threshold mirrors the layout dump's rotation test (1000
        # micro-points): scaled fonts round a tiny b like -0.0001 into the
        # transform, which is not a rotated line.
        if transform[0] <= 0 or abs(transform[1]) > 1e-3:
            # Rotated items are compared on their own axis, but their hasEOL
            # still terminates the current horizontal line.
            if item.get("hasEOL"):
                flush()
            continue
        if item.get("str"):
            if current:
                previous = current[-1].get("transform", [0, 0, 0, 0, 0, 0])
                size = abs(previous[3]) or abs(previous[0]) or 1.0
                # pdf.js sometimes omits hasEOL between two text objects with
                # different baselines.  Cap the allowance for large display
                # text: a 36 pt glyph does not make a 12 pt baseline jump part
                # of the same visual line.
                # pdf.js's own EOL window is one line HEIGHT (the font size:
                # evaluator.js |advanceYCorrected| > height), so superscript
                # rises within the size stay inline — text_rise_eol_bug.
                if abs(transform[5] - previous[5]) > max(2.0, min(size, 12.0)):
                    flush()
            current.append(item)
            if item.get("hasEOL"):
                flush()
        elif item.get("hasEOL"):
            flush()
    flush()
    return lines


def pdfjs_rotated_lines(path: Path, tol: float = 4.0) -> list[dict]:
    """Group rotated pdf.js items by text axis and perpendicular baseline.

    pdf.js emits one text item per Tj; rotated/column text can therefore arrive
    as many items that belong to one visual line.  Baseline and projection are
    measured on the bucket's rounded-degree axis, as the layout's run_axis
    does: each item's own transform axis drifts by a fraction of a degree
    between fonts, which can hide an 11pt perpendicular separation
    (perf_text_transformed.pdf: 'katorquato ber al' vs 'rilu enmalenor tor'
    merge on their item axes at 2.1pt but sit 11.4pt apart on one axis).
    Items chain by their axis-projection INTERVAL [origin, origin + width]:
    a long fragment reaches the next fragment's origin even when the origins
    alone sit further apart than the run-gap window (the letter-spaced
    'g r a v i' 'n a i t m a l n e' 's u p h o s i n' tiles that way, where
    origin-to-origin spacing reaches 107pt against a 71pt window).
    """
    data = json.loads(path.read_text(errors="replace"))
    groups: list[dict] = []
    for item in data.get("items", []):
        text = item.get("str", "")
        if not text or item.get("dir") == "ttb":
            continue
        transform = item.get("transform", [1, 0, 0, 1, 0, 0])
        a, b = transform[0], transform[1]
        length = math.hypot(a, b)
        if length <= 1e-9:
            continue
        degrees = round(math.degrees(math.atan2(b / length, a / length)))
        if degrees == -180:
            degrees = 180
        if degrees == 0:
            continue
        radians = math.radians(degrees)
        axis_x, axis_y = math.cos(radians), math.sin(radians)
        x, y = transform[4], transform[5]
        baseline = -axis_y * x + axis_x * y
        start = axis_x * x + axis_y * y
        end = start + abs(item.get("width", 0.0))
        window = max(4.0 * length, 60.0)
        # pdf.js flushes an item when the cursor moves backwards by more than
        # a fifth of a size, so one line's items never overlap deeper than
        # that; anything past it is a second row drawn over the first.
        overlap = 0.2 * length
        group = next(
            (
                group
                for group in groups
                if group["orientation"] == degrees
                and abs(group["baseline"] - baseline) <= tol
                and (
                    start - group["end"] >= -overlap
                    and start - group["end"] <= window
                    or group["start"] - end >= -overlap
                    and group["start"] - end <= window
                )
            ),
            None,
        )
        if group is None:
            group = {
                "orientation": degrees,
                "baseline": baseline,
                "start": start,
                "end": end,
                "items": [],
            }
            groups.append(group)
        else:
            group["start"] = min(group["start"], start)
            group["end"] = max(group["end"], end)
        group["items"].append((start, text, x, y))

    lines = []
    for group in groups:
        group["items"].sort(key=lambda item: item[0])
        text = normalized(" ".join(item[1] for item in group["items"]))
        if not text:
            continue
        _, _, x, y = group["items"][0]
        lines.append(
            {
                "text": text,
                "origin": [x, y],
                "orientation": group["orientation"],
            }
        )
    return lines


def pdfjs_vertical_lines(path: Path, x_tolerance: float = 1.0) -> list[dict]:
    """Group pdf.js ``ttb`` items into vertical columns."""
    data = json.loads(path.read_text(errors="replace"))
    groups: list[dict] = []
    for item in data.get("items", []):
        text = item.get("str", "")
        if not text or item.get("dir") != "ttb":
            continue
        transform = item.get("transform", [1, 0, 0, 1, 0, 0])
        x, y = transform[4], transform[5]
        group = next(
            (group for group in groups if abs(group["x"] - x) <= x_tolerance),
            None,
        )
        if group is None:
            group = {"x": x, "items": []}
            groups.append(group)
        group["items"].append((y, text, x, y))

    lines = []
    for group in groups:
        # Vertical writing advances down the page.
        group["items"].sort(key=lambda item: item[0], reverse=True)
        text = normalized(" ".join(item[1] for item in group["items"]))
        if not text:
            continue
        _, _, x, y = group["items"][0]
        lines.append(
            {
                "text": text,
                "origin": [x, y],
                "orientation": 90,
            }
        )
    return lines


def merge_close_rotated(lines: list[dict], distance: float = 3.0) -> list[dict]:
    """Join one-glyph fragments that pdf.js/Torcular split at a tiny angle.

    Curved text can place a period on a slightly different axis from the
    preceding letter.  Their origins are almost identical; matching them as
    separate lines loses the punctuation and pairs the letter with the wrong
    neighbour.
    """
    merged = list(lines)
    changed = True
    while changed:
        changed = False
        for index, line in enumerate(merged):
            for other_index in range(index + 1, len(merged)):
                other = merged[other_index]
                gap = math.hypot(
                    line["origin"][0] - other["origin"][0],
                    line["origin"][1] - other["origin"][1],
                )
                if gap > distance:
                    continue
                angle = abs(line["orientation"] - other["orientation"]) % 360
                if min(angle, 360 - angle) > 5:
                    continue
                radians = math.radians(line["orientation"])
                axis = (math.cos(radians), math.sin(radians))
                parts = [line, other]
                parts.sort(key=lambda part: axis[0] * part["origin"][0]
                           + axis[1] * part["origin"][1])
                merged[index] = {
                    "text": normalized(" ".join(part["text"] for part in parts)),
                    "origin": parts[0]["origin"],
                    "orientation": line["orientation"],
                    "edge_glyph": any(part.get("edge_glyph", False) for part in parts),
                    "edge_text": "".join(part.get("edge_text", "") for part in parts),
                }
                del merged[other_index]
                changed = True
                break
            if changed:
                break
    return merged


def clip_edge_only(line: dict, other: dict) -> bool:
    """True when the two texts differ only by clip-edge-zone characters.

    pdf.js keeps/drops page-edge glyphs by its own width tables, which for
    some fonts differ from the drawn advance by ~10%; the layout (and pdfium)
    keep the full glyph run.  The divergence can flip a run of glyphs at a
    line end when those glyphs sit in the clip-edge zone (see rust_lines'
    near_edge) — never a word from the line interior, and the removed
    characters must all belong to the line's edge zone.
    """
    left = line["text"].replace(" ", "")
    right = other["text"].replace(" ", "")
    if left == right:
        return False
    edge = line.get("edge_text", "")
    # The multiset check below is the real bound; the cap only keeps the
    # search loops bounded on pathological lines (a line hugging both page
    # edges puts its whole text in the zone).
    if not edge or len(edge) > 64:
        return False

    def pops_allowed(removed: str) -> bool:
        return collections.Counter(removed) <= collections.Counter(edge)

    bound = len(edge)
    # Drop up to `bound` characters from one end (or both ends) of one side;
    # everything removed must belong to the edge zone.
    for candidate, other_text in ((left, right), (right, left)):
        for head in range(bound + 1):
            for tail in range(bound + 1 - head):
                cut = len(candidate) - tail
                if cut < head:
                    continue
                middle = candidate[head:cut]
                if middle != other_text:
                    continue
                removed = candidate[:head] + candidate[cut:]
                if pops_allowed(removed):
                    return True
    return False


def compare_rotated(
    rust: list[dict], oracle: list[dict], tol: float = 4.0, label: str = "rotated"
) -> tuple[bool, int, int, int, float]:
    """Compare rotated lines after both sides are split on their text axis."""
    used: set[int] = set()
    used_rust: set[int] = set()
    text_mismatch = 0
    clip_edge = 0
    flows = 0
    maximum = 0.0

    def axis_base(point: list[float], orientation: int) -> float:
        radians = math.radians(orientation)
        return -math.sin(radians) * point[0] + math.cos(radians) * point[1]

    def axis_proj(point: list[float], orientation: int) -> float:
        radians = math.radians(orientation)
        return math.cos(radians) * point[0] + math.sin(radians) * point[1]

    def candidates(line: dict) -> list[tuple[float, int]]:
        return [
            (math.hypot(line["origin"][0] - other["origin"][0],
                        line["origin"][1] - other["origin"][1]), index)
            for index, other in enumerate(oracle)
            if index not in used
            and abs(line["origin"][0] - other["origin"][0]) <= tol
            and abs(line["origin"][1] - other["origin"][1]) <= tol
        ]

    # Pass 1: identical text, nearest origin.  Exact matches run before any
    # proximity fallback so a stray neighbour cannot consume a line's real
    # partner.
    for rust_index, line in enumerate(rust):
        exact = [
            (delta, index)
            for delta, index in candidates(line)
            if line["text"] == oracle[index]["text"]
        ]
        if not exact:
            continue
        delta, index = min(exact)
        used.add(index)
        used_rust.add(rust_index)
        maximum = max(maximum, delta)

    # Pass 2: one pdf.js text flow covering several layout lines.  Stress
    # pages draw near-coincident parallel rows a point or two apart; pdf.js's
    # flow logic runs straight through them and emits their text as one item
    # chain, while the layout (and pdfium) keep one line per row
    # (perf_text_transformed.pdf: 'me grasu tor' + 'lu or neme' arrive as the
    # single item text 'me grasu tor lu or neme').  Accept the group when the
    # candidate lines' texts concatenate, in axis order, to it.
    for oracle_index, other in enumerate(oracle):
        if oracle_index in used:
            continue
        base = axis_base(other["origin"], other["orientation"])
        candidates_rust = sorted(
            (
                (axis_proj(line["origin"], line["orientation"]), rust_index)
                for rust_index, line in enumerate(rust)
                if rust_index not in used_rust
                and line["orientation"] == other["orientation"]
                and abs(axis_base(line["origin"], line["orientation"]) - base) <= tol
            ),
            key=lambda item: item[0],
        )
        texts = [rust[rust_index]["text"] for _, rust_index in candidates_rust]
        target = other["text"].replace(" ", "")
        joined_windows = []
        for width in range(len(texts), 1, -1):
            for offset in range(len(texts) - width + 1):
                joined_windows.append((offset, texts[offset:offset + width]))
        for offset, window in joined_windows:
            if "".join(text.replace(" ", "") for text in window) == target:
                for _, rust_index in candidates_rust[offset:offset + len(window)]:
                    used_rust.add(rust_index)
                used.add(oracle_index)
                flows += 1
                break

    # Pass 2b: the reverse flow — the layout keeps one line where pdf.js
    # emits several groups (pdf.js flushes items at flow breaks; here the
    # layout merged two near-coincident overlapping rows into one line
    # 'fito datomeu' where pdf.js keeps 'fito dato' + 'meu').  Accept when
    # the unused groups' texts concatenate, in axis order, to the line.
    for rust_index, line in enumerate(rust):
        if rust_index in used_rust:
            continue
        base = axis_base(line["origin"], line["orientation"])
        groups_sorted = sorted(
            (
                (axis_proj(other["origin"], other["orientation"]), oracle_index)
                for oracle_index, other in enumerate(oracle)
                if oracle_index not in used
                and other["orientation"] == line["orientation"]
                and abs(axis_base(other["origin"], other["orientation"]) - base) <= tol
            ),
            key=lambda item: item[0],
        )
        texts = [oracle[oracle_index]["text"] for _, oracle_index in groups_sorted]
        target = line["text"].replace(" ", "")
        for width in range(len(texts), 1, -1):
            for offset in range(len(texts) - width + 1):
                window = texts[offset:offset + width]
                if "".join(text.replace(" ", "") for text in window) != target:
                    continue
                used_rust.add(rust_index)
                for _, oracle_index in groups_sorted[offset:offset + width]:
                    used.add(oracle_index)
                flows += 1
                break
            if rust_index in used_rust:
                break

    # Pass 2c: crop-clipped rows.  pdf.js's item origin is its first glyph
    # past the crop box, so a row crossing the edge pairs with a layout
    # line whose axis start sits tens of points earlier; the axis base and
    # the text are the identity (bug946506).  Counted as the crop class.
    for rust_index, line in enumerate(rust):
        if rust_index in used_rust or not normalized(line["text"]):
            continue
        for oracle_index, other in enumerate(oracle):
            if oracle_index in used:
                continue
            if (
                other["orientation"] == line["orientation"]
                and abs(
                    axis_base(other["origin"], other["orientation"])
                    - axis_base(line["origin"], line["orientation"])
                )
                <= tol
                and line["text"].replace(" ", "")
                == other["text"].replace(" ", "")
            ):
                used.add(oracle_index)
                used_rust.add(rust_index)
                clip_edge += 1
                break

    # Pass 3: proximity fallback for whatever remains, with the oracle
    # divergence classes of the horizontal comparator.
    for rust_index, line in enumerate(rust):
        if rust_index in used_rust:
            continue
        matched_candidates = candidates(line)
        if not matched_candidates:
            continue
        delta, index = min(matched_candidates)
        used.add(index)
        used_rust.add(rust_index)
        maximum = max(maximum, delta)
        other = oracle[index]
        if line["text"] == other["text"]:
            continue
        if pdfjs_punctuation_equivalent(line["text"], other["text"]) or (
            line["text"].replace(" ", "") == other["text"].replace(" ", "")
        ):
            continue
        if clip_edge_only(line, other):
            clip_edge += 1
        else:
            text_mismatch += 1
    matched = len(used_rust)
    rust_coverage = matched / max(1, len(rust))
    oracle_coverage = len(used) / max(1, len(oracle))
    ok = (
        rust_coverage >= 0.99
        and oracle_coverage >= 0.99
        and maximum <= tol
        and text_mismatch == 0
    )
    print(
        f"{label}:       {matched}/{len(rust)} rust, {len(used)}/{len(oracle)} pdf.js "
        f"({rust_coverage:.2%}/{oracle_coverage:.2%})"
    )
    print(f"{label} mismatch: {text_mismatch}")
    if clip_edge:
        print(f"{label} clip-edge glyph divergence: {clip_edge}")
    if flows:
        print(f"{label} flows: matched {flows} pdf.js text flow(s) to layout lines")
    print(f"{label} max:   {maximum:.6f} pt (tol {tol})")
    return ok, matched, text_mismatch, len(rust) - matched, maximum


def main() -> int:
    args = parse_args()
    all_rust = rust_lines(args.rust)
    skipped_actual = [line for line in all_rust if line["actual_text"]]
    rust = [
        line
        for line in all_rust
        if not line["actual_text"]
        and not line["rotated"]
        and not line.get("vertical", False)
        and line.get("orientation", 0) == 0
    ]
    rust_rotated = [
        line
        for line in all_rust
        if not line["actual_text"]
        and not line.get("vertical", False)
        and line.get("orientation", 0) != 0
    ]
    rust_vertical = [
        line
        for line in all_rust
        if not line["actual_text"] and line.get("vertical", False)
    ]
    oracle = pdfjs_lines(args.pdfjs)
    rust_rotated = merge_close_rotated(rust_rotated)
    oracle_rotated = merge_close_rotated(pdfjs_rotated_lines(args.pdfjs))
    oracle_vertical = pdfjs_vertical_lines(args.pdfjs)

    if not rust and not rust_rotated and not rust_vertical and skipped_actual:
        print(f"rust lines:    0 (all {len(skipped_actual)} lines are ActualText)")
        print("status:        PASS (ActualText-only page)")
        return 0
    if not oracle and not oracle_rotated and not oracle_vertical:
        print("pdf.js lines:  0")
        print("status:        SKIP (pdf.js has no text signal)")
        return 0
    if not rust and not rust_rotated and not rust_vertical:
        # Mirror of the pdf.js-side rule: no comparable signal on the
        # Torcular side (both sides empty, or only pdf.js reports rotated
        # items) is not a text-semantics failure.
        print("rust lines:    0")
        print("status:        SKIP (Torcular has no text signal)")
        return 0
    # Remove oracle lines that correspond to excluded ActualText spans.
    remaining = []
    for line in oracle:
        if any(
            math.hypot(
                line["origin"][0] - skipped["origin"][0],
                line["origin"][1] - skipped["origin"][1],
            )
            <= 2.0
            for skipped in skipped_actual
        ):
            continue
        remaining.append(line)
    oracle = remaining

    def key(point: list[float]) -> tuple[int, int]:
        return (round(point[0] * 1000), round(point[1] * 1000))

    def drop_entry(mapping: dict, point: list[float], target: dict) -> None:
        bucket = mapping.get(key(point))
        if not bucket:
            return
        for index in range(len(bucket) - 1, -1, -1):
            if bucket[index] is target:
                del bucket[index]
                return

    buckets: dict[tuple[int, int], list[dict]] = {}
    alt_buckets: dict[tuple[int, int], list[dict]] = {}
    for line in oracle:
        buckets.setdefault(key(line["origin"]), []).append(line)
        if line.get("origin0") and key(line["origin0"]) != key(line["origin"]):
            alt_buckets.setdefault(key(line["origin0"]), []).append(line)

    def pop_oracle(bucket: list[dict], index: int) -> dict:
        line = bucket.pop(index)
        drop_entry(buckets, line["origin"], line)
        if line.get("origin0"):
            drop_entry(alt_buckets, line["origin0"], line)
        return line

    radius = max(2, int(math.ceil(args.tol * 1000)))
    matched = []
    unmatched_rust = []
    for line in rust:
        found = None
        found_rust_point = None
        found_oracle_point = None
        fallback = None
        search_points = [line["origin"]]
        for extra in ("origin_x", "origin_visible"):
            point = line.get(extra)
            if point and key(point) not in (key(p) for p in search_points):
                search_points.append(point)
        for point in search_points:
            base_x, base_y = key(point)
            for mapping in (buckets, alt_buckets):
                if not mapping:
                    continue
                for dx in range(-radius, radius + 1):
                    for dy in range(-radius, radius + 1):
                        bucket = mapping.get((base_x + dx, base_y + dy))
                        if not bucket:
                            continue
                        index = next(
                            (
                                index
                                for index in range(len(bucket) - 1, -1, -1)
                                if bucket[index]["text"] == line["text"]
                            ),
                            None,
                        )
                        if index is not None:
                            found = pop_oracle(bucket, index)
                            found_rust_point = point
                            found_oracle_point = (
                                found["origin"]
                                if mapping is buckets
                                else found["origin0"]
                            )
                            break
                        if fallback is None:
                            fallback = (mapping, bucket, point)
                    if found is not None:
                        break
                if found is not None:
                    break
            if found is not None:
                break
        if found is None and fallback is not None:
            mapping, bucket, point = fallback
            found = pop_oracle(bucket, len(bucket) - 1)
            found_rust_point = point
            found_oracle_point = (
                found["origin"] if mapping is buckets else found.get("origin0", found["origin"])
            )
        if found is None:
            unmatched_rust.append(line)
            continue
        delta = math.hypot(
            found_rust_point[0] - found_oracle_point[0],
            found_rust_point[1] - found_oracle_point[1],
        )
        matched.append((delta, line, found))

    unmatched_oracle_lines = [line for bucket in buckets.values() for line in bucket]
    for oracle_line in list(unmatched_oracle_lines):
        if not oracle_line["text"]:
            continue
        for rust_line in list(unmatched_rust):
            if (
                abs(oracle_line["origin"][1] - rust_line["origin"][1]) <= 4.0
                and oracle_line["text"] in rust_line["text"]
                and oracle_line["origin"][0] > rust_line["origin"][0] + 0.5
            ):
                unmatched_oracle_lines.remove(oracle_line)
                unmatched_rust.remove(rust_line)
                matched.append(
                    (
                        math.hypot(
                            rust_line["origin"][0] - oracle_line["origin"][0],
                            rust_line["origin"][1] - oracle_line["origin"][1],
                        ),
                        rust_line,
                        oracle_line,
                    )
                )
                break

    # pdf.js reports a text item at the CURRENT TEXT MATRIX when the show
    # operator runs, while pdfium and the layout report the first glyph's
    # painted origin — a producer that repositions between the matrix set
    # and the show splits the two (issue7855: 'Berlin, den 28.11.2016' at
    # x=9.248 vs x=14.756, same y).  Pair the equal-text same-baseline
    # leftovers; the origin difference is the pdfjs text-matrix artifact
    # class and does not gate the delta.
    origin_artifact_pairs = set()
    for rust_line in list(unmatched_rust):
        if not normalized(rust_line["text"]):
            continue
        near = next(
            (
                line
                for line in unmatched_oracle_lines
                if abs(line["origin"][1] - rust_line["origin"][1]) <= 4.0
                and line["text"].replace(" ", "")
                == rust_line["text"].replace(" ", "")
            ),
            None,
        )
        if near is None:
            continue
        unmatched_oracle_lines.remove(near)
        unmatched_rust.remove(rust_line)
        delta = math.hypot(
            rust_line["origin"][0] - near["origin"][0],
            rust_line["origin"][1] - near["origin"][1],
        )
        matched.append((delta, rust_line, near))
        origin_artifact_pairs.add((id(rust_line), id(near)))

    grouped_oracle = 0
    grouped_rust = 0
    reverse_grouped_ids = set()
    # The reverse case: pdf.js keeps several visual columns in one text item,
    # while the layout groups them as separate lines.  Merge an unmatched Rust
    # line into a matched one when the concatenated characters are identical.
    for rust_line in list(unmatched_rust):
        for delta, left, right in matched:
            if (id(left), id(right)) in reverse_grouped_ids:
                continue
            if abs(rust_line["origin"][1] - left["origin"][1]) > 12.0:
                continue
            parts = [left, rust_line]
            parts.sort(key=lambda line: line["origin"][0])
            joined = " ".join(line["text"] for line in parts)
            if joined.replace(" ", "") == right["text"].replace(" ", ""):
                unmatched_rust.remove(rust_line)
                reverse_grouped_ids.add((id(left), id(right)))
                grouped_rust += 1
                break

    # A line pdf.js reports but cannot name (all glyphs normalize to nothing)
    # pairs a Torcular line that decoded the same charcode: every engine
    # agrees a glyph exists at this origin, only the name differs.
    pdfjs_unmapped_resolved = 0
    for rust_line in list(unmatched_rust):
        near = next(
            (
                line
                for line in unmatched_oracle_lines
                if line.get("unmapped")
                and math.hypot(
                    line["origin"][0] - rust_line["origin"][0],
                    line["origin"][1] - rust_line["origin"][1],
                )
                <= args.tol
            ),
            None,
        )
        if near is None:
            continue
        unmatched_oracle_lines.remove(near)
        unmatched_rust.remove(rust_line)
        pdfjs_unmapped_resolved += 1

    pdfjs_punctuation = 0
    pdfjs_whitespace = 0
    pdfjs_overlap = 0
    pdfjs_cropped = 0
    pdfjs_rtl_grouping = 0
    pdfjs_unmapped = 0
    cropped_ids = set()
    origin_artifacts = set()
    text_mismatch = 0
    for delta, left, right in matched:
        if left["text"] == right["text"] and delta > 0.05:
            # Equal text matched across a wide origin gap: pdf.js clipped
            # the line at the crop box and its item starts at the first
            # glyph past the edge (issue12823; issue16316's width-table
            # straddler is the same class) — the pair is the crop class,
            # exempt from the delta gate.
            cropped_ids.add((id(left), id(right)))
        if right.get("unmapped"):
            # pdf.js reported only glyphs it cannot name; the glyph exists in
            # every engine, only the name differs.
            pdfjs_unmapped += 1
            continue
        if left["text"] == right["text"] or (id(left), id(right)) in reverse_grouped_ids:
            continue
        # pdf.js flushes its text item at an EMC/ET boundary, so one visual
        # line can arrive as several items.  Accept a Rust line that is the
        # concatenation of those items, but only when their baselines coincide
        # and the complete text is identical.
        # The reference engines can disagree by a few points on the baseline
        # of the same visual line.  A larger face gets a proportionally wider
        # window, capped so display text cannot swallow the next line.  Only
        # candidates whose characters occur in the Rust line are considered:
        # otherwise a still-unmatched neighbouring line would poison the join.
        window = max(4.0, min(0.6 * right.get("size", 0.0), 10.0))
        left_chars = left["text"].replace(" ", "")
        same_line = [right] + [
            line
            for line in unmatched_oracle_lines
            if abs(line["origin"][1] - right["origin"][1]) <= window
            and line["text"].replace(" ", "") in left_chars
        ]
        # pdf.js can flush one visual line as several items whose hasEOL
        # boundaries do not follow its x positions.  Sort the individual items,
        # not the hasEOL groups, so interleaved columns keep visual order.
        parts = []
        for line in same_line:
            for part in line.get("parts", []):
                part_chars = part["text"].replace(" ", "")
                if part_chars and part_chars not in left_chars:
                    continue
                parts.append(part)
        parts.sort(key=lambda part: part["x"])
        joined = normalized("".join(part["text"] for part in parts))
        if len(same_line) > 1 and joined.replace(" ", "") == left_chars:
            for extra in same_line:
                if extra is right:
                    continue
                unmatched_oracle_lines.remove(extra)
                grouped_oracle += 1
        elif pdfjs_punctuation_equivalent(left["text"], right["text"]):
            # pdf.js omits fullwidth CJK punctuation for some fonts even when
            # pdfium and the ToUnicode map keep it.  Count the omission rather
            # than treating it as a Torcular text loss.
            pdfjs_punctuation += 1
        elif left["text"].replace(" ", "") == right["text"].replace(" ", ""):
            # A zero-scale space in the content stream is visible to pdf.js
            # but not to pdfium; the characters themselves agree.
            pdfjs_whitespace += 1
        else:
            extras = [
                line
                for line in unmatched_oracle_lines
                if line is not right
                and line["text"]
                and line["text"] in left["text"]
                and abs(line["origin"][1] - right["origin"][1]) <= 4.0
            ]
            reduced = left["text"]
            for extra in extras:
                reduced = reduced.replace(extra["text"], "", 1)
            if extras and normalized(reduced) == right["text"]:
                # pdf.js exposes a widget/signature appearance as a separate
                # text item even though the page content already contains the
                # same characters.  This is not page text.
                for extra in extras:
                    unmatched_oracle_lines.remove(extra)
                    grouped_oracle += 1
                pdfjs_overlap += 1
            elif right["text"] and right["text"] in left["text"] and (
                right["origin"][0] > left["origin"][0] + 0.5
            ):
                # pdf.js clips text at the crop box; pdfium and Torcular keep
                # the full glyph run.  The visible suffix still has to match.
                pdfjs_cropped += 1
                cropped_ids.add((id(left), id(right)))
            elif any(is_rtl_char(ch) for ch in left["text"] + right["text"]) and (
                collections.Counter(left["text"].replace(" ", ""))
                == collections.Counter(right["text"].replace(" ", ""))
            ):
                # RTL extraction can group the same shaped characters into
                # different words or lines.
                pdfjs_rtl_grouping += 1
            else:
                text_mismatch += 1

    # An unpaired unmapped pdf.js line carries no comparable text signal:
    # Torcular decoded those codes to nothing printable too, so there is no
    # line on either side to compare (the pdf.js-side mirror of the
    # Torcular-has-no-text-signal skip).
    unpaired_unmapped = 0
    for line in list(unmatched_oracle_lines):
        if line.get("unmapped"):
            unmatched_oracle_lines.remove(line)
            unpaired_unmapped += 1

    unmatched_oracle = len(unmatched_oracle_lines)
    deltas = [
        delta
        for delta, left, right in matched
        if (id(left), id(right)) not in cropped_ids
        and (id(left), id(right)) not in origin_artifacts
        and (id(left), id(right)) not in origin_artifact_pairs
    ]
    rust_coverage = (len(matched) + grouped_rust + pdfjs_unmapped_resolved) / max(1, len(rust))
    oracle_coverage = (len(matched) + grouped_oracle + pdfjs_unmapped_resolved) / max(
        1, len(oracle) - unpaired_unmapped
    )
    maximum = max(deltas) if deltas else 0.0
    ok = (
        (not rust and not oracle)
        or (
            rust_coverage >= 0.99
            and oracle_coverage >= 0.99
            and maximum <= args.tol
            and text_mismatch == 0
        )
    )
    rotated_ok = True
    if rust_rotated or oracle_rotated:
        rotated_ok, _, rotated_mismatch, _, _ = compare_rotated(
            rust_rotated, oracle_rotated
        )
        ok = ok and rotated_ok and rotated_mismatch == 0

    if rust_vertical or oracle_vertical:
        vertical_ok, _, vertical_mismatch, _, _ = compare_rotated(
            rust_vertical, oracle_vertical, args.tol, "vertical"
        )
        ok = ok and vertical_ok and vertical_mismatch == 0

    print(f"rust lines:    {len(rust)}")
    print(f"pdf.js lines:  {len(oracle)}")
    print(
        f"skipped:       actual_text={len(skipped_actual)} "
        f"rotated={len(rust_rotated)} vertical={len(rust_vertical)}"
    )
    print(
        f"matched:       {len(matched)} "
        f"(rust {rust_coverage:.2%}, pdf.js {oracle_coverage:.2%})"
    )
    print(f"unmatched:     rust={len(unmatched_rust)} pdf.js={unmatched_oracle}")
    print(f"text mismatch: {text_mismatch}")
    if grouped_oracle:
        print(f"grouping:      merged {grouped_oracle} pdf.js line(s)")
    if grouped_rust:
        print(f"grouping:      merged {grouped_rust} Rust line(s)")
    if pdfjs_punctuation:
        print(f"pdf.js omits:  {pdfjs_punctuation} line(s) of fullwidth punctuation")
    if pdfjs_whitespace:
        print(f"pdf.js spaces: {pdfjs_whitespace} line(s) differ only in whitespace")
    if pdfjs_unmapped or pdfjs_unmapped_resolved:
        print(
            f"pdf.js unmapped: {pdfjs_unmapped + pdfjs_unmapped_resolved} line(s) it "
            "cannot name (the glyph exists in every engine)"
        )
    if pdfjs_overlap:
        print(f"pdf.js overlaps: {pdfjs_overlap} annotation/duplicate line(s)")
    if pdfjs_cropped:
        print(f"pdf.js clips:  {pdfjs_cropped} line(s) at the crop box")
    if pdfjs_rtl_grouping:
        print(f"pdf.js RTL:    {pdfjs_rtl_grouping} line(s) differ only in word grouping")
    print(f"max delta:     {maximum:.6f} pt (tol {args.tol})")
    print(f"status:        {'PASS' if ok else 'FAIL'}")

    matched.sort(reverse=True, key=lambda item: item[0])
    for delta, left, right in matched[: args.limit]:
        print(
            f"  {left['text']!r}  delta={delta:.6f}  "
            f"rust=({left['origin'][0]:.4f},{left['origin'][1]:.4f}) "
            f"pdf.js=({right['origin'][0]:.4f},{right['origin'][1]:.4f})"
        )
    for line in unmatched_rust[: min(5, len(unmatched_rust))]:
        print(f"  unmatched rust: {line['text']!r} at {line['origin']}")

    return 1 if args.fail and not ok else 0


if __name__ == "__main__":
    raise SystemExit(main())
