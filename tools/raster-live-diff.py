#!/usr/bin/env python3
"""Compare Torcular's render against a live pdfium render for every corpus page.

The raster gate compares against pdfium's checked-in golden first and only
consults live pdfium when the golden disagrees.  This tool inverts that order:
it renders both sides at the golden's resolution and reports the largest
per-page MAE against live pdfium, so residual work targets the renderer rather
than stale goldens or registered reference gaps.

A page-level MAE hides small, badly wrong regions (a mis-coloured image, one
broken pattern cell).  With --blocks the diff is also aggregated into a device
pixel grid, so the report names the worst blocks on the page and the worst
blocks across the whole corpus:

    tools/raster-live-diff.py --corpus ../refs/engines/pdfium/testing/corpus
    tools/raster-live-diff.py --corpus ... --blocks 16 --top-blocks 40

"share" is the fraction of that page's total absolute difference inside the
block: a high share means the block carries the page's residual, a low share
with a high MAE means a small local defect.

With --types each block is also labelled with the content kind under its
differing pixels, from a page-sized map written by `torcular render
--type-map`: text, image, vector, tiling (a repeated pattern cell), shading, or
unlabelled when the block differs but our display list paints nothing there.
"""
import argparse
import heapq
import importlib.util
import json
import tempfile
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
MICRO = 1_000_000.0

# Keep in sync with TYPE_* in crates/torcular-render/src/cpu.rs.
KIND_COLOURS = {
    (220, 30, 30): "text",
    (30, 90, 220): "image",
    (170, 40, 200): "tiling",
    (240, 180, 0): "shading",
    (30, 160, 60): "vector",
}


def load_gate():
    spec = importlib.util.spec_from_file_location("golden_gate", SCRIPT_DIR / "golden-corpus.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def pair_diff(render: Path, reference: Path):
    """Open a render/reference pair and return (diff image, mae, ratio).

    Mirrors golden-corpus.py:compare: pdfium's corpus harness truncates
    page_width * scale while pdfium-dump and Torcular use ceil, so a one
    row/column mismatch is cropped; anything larger is a real size mismatch.
    """
    from PIL import Image, ImageChops, ImageStat

    a = Image.open(render).convert("RGB")
    b = Image.open(reference).convert("RGB")
    if a.size != b.size:
        dw = a.width - b.width
        dh = a.height - b.height
        if abs(dw) > 1 or abs(dh) > 1 or dw < 0 or dh < 0:
            return None
        a = a.crop((0, 0, b.width, b.height))
    diff = ImageChops.difference(a, b)
    mae = sum(ImageStat.Stat(diff).mean) / 3.0 / 255.0
    r, g, bl = diff.split()
    peak = ImageChops.lighter(ImageChops.lighter(r, g), bl)
    histogram = peak.histogram()
    differing = sum(histogram[9:])
    ratio = differing / float(a.width * a.height)
    return diff, mae, ratio


def block_kinds(type_map, diff, grid: int):
    """Map (row, col) to the content kind under the block's differing pixels.

    Counting the whole block would label a button's text as "vector" because
    its background covers more pixels; the block exists because of a
    difference, so only pixels that actually differ vote.  When a block has no
    pixel over the 8-level threshold (a very small residual), every pixel
    votes.  The share is the winning kind's fraction of that block's votes.
    """
    import numpy as np
    from PIL import Image

    image = np.asarray(Image.open(type_map).convert("RGB"))
    height, width = image.shape[:2]
    ids = np.zeros((height, width), dtype=np.uint8)
    names = list(KIND_COLOURS.values())
    for index, colour in enumerate(KIND_COLOURS):
        ids[(image == np.array(colour, dtype=np.uint8)).all(axis=2)] = index + 1

    changed = np.asarray(diff).max(axis=2) > 8
    pad_y = (-height) % grid
    pad_x = (-width) % grid
    ids = np.pad(ids, ((0, pad_y), (0, pad_x)))
    changed = np.pad(changed, ((0, pad_y), (0, pad_x)))
    rows = ids.shape[0] // grid
    cols = ids.shape[1] // grid
    block_ids = ids.reshape(rows, grid, cols, grid)
    block_changed = changed.reshape(rows, grid, cols, grid)
    counts = np.stack(
        [
            ((block_ids == value) & block_changed).sum(axis=(1, 3))
            for value in range(1, len(KIND_COLOURS) + 1)
        ],
        axis=2,
    )
    kinds = {}
    for row in range(rows):
        for col in range(cols):
            values = counts[row, col]
            total = int(values.sum())
            if total == 0:
                # No pixel over the threshold: fall back to all covered pixels.
                cell = block_ids[row, :, col, :]
                total = int((cell != 0).sum())
                values = np.array([(cell == value).sum() for value in range(1, 6)])
                if total == 0:
                    # The block differs but our display list paints nothing
                    # here: missing content on our side, not a background.
                    kinds[(row, col)] = ("unlabelled", 0.0)
                    continue
            best = int(values.argmax())
            kinds[(row, col)] = (names[best], float(values[best]) / total)
    return kinds


def block_stats(diff, grid: int, kinds=None):
    """Aggregate the diff into a grid and return all non-empty blocks.

    Each block's mae is the mean absolute channel difference over the pixels
    it actually covers (edge blocks are not diluted by padding).  share is the
    block's absolute difference divided by the whole page's.  The list is
    sorted worst-first; callers slice it.
    """
    import numpy as np

    pixels = np.asarray(diff, dtype=np.uint32)
    height, width = pixels.shape[:2]
    pad_y = (-height) % grid
    pad_x = (-width) % grid
    padded = pixels
    counts_source = np.ones((height, width), dtype=np.uint32)
    if pad_y or pad_x:
        padded = np.pad(pixels, ((0, pad_y), (0, pad_x), (0, 0)))
        counts_source = np.pad(counts_source, ((0, pad_y), (0, pad_x)))
    rows = padded.shape[0] // grid
    cols = padded.shape[1] // grid
    sums = padded.reshape(rows, grid, cols, grid, 3).sum(axis=(1, 3, 4))
    counts = counts_source.reshape(rows, grid, cols, grid).sum(axis=(1, 3))
    means = sums.astype(np.float64) / (counts * 3.0 * 255.0)
    total = float(sums.sum())

    blocks = []
    for row in range(rows):
        for col in range(cols):
            value = float(means[row, col])
            if value == 0.0:
                continue
            x = col * grid
            y = row * grid
            kind = kinds.get((row, col)) if kinds else None
            blocks.append(
                {
                    "x": x,
                    "y": y,
                    "w": min(grid, width - x),
                    "h": min(grid, height - y),
                    "mae": round(value, 6),
                    "share": round(float(sums[row, col]) / total, 4) if total else 0.0,
                    "kind": kind[0] if kind else None,
                    "kind_share": round(kind[1], 3) if kind else None,
                }
            )
    blocks.sort(key=lambda block: block["mae"], reverse=True)
    return blocks


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--torcular", type=Path, default=SCRIPT_DIR.parent / "target/release/torcular")
    parser.add_argument("--oracle", type=Path, default=SCRIPT_DIR / "oracle/pdfium-dump")
    parser.add_argument("--limit", type=int, default=100000)
    parser.add_argument("--top", type=int, default=30)
    parser.add_argument(
        "--blocks",
        type=int,
        default=32,
        help="device-pixel grid for block attribution (0 disables it)",
    )
    parser.add_argument(
        "--blocks-per-page",
        type=int,
        default=5,
        help="worst blocks kept per page for the JSON report",
    )
    parser.add_argument(
        "--top-blocks",
        type=int,
        default=20,
        help="worst blocks across the corpus printed at the end",
    )
    parser.add_argument(
        "--top-peak",
        type=int,
        default=10,
        help="pages ranked by their worst block (finds local defects page MAE hides)",
    )
    parser.add_argument(
        "--types",
        action="store_true",
        help="label each block with its content kind (text/image/vector/tiling/shading)",
    )
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.blocks < 0:
        parser.error("--blocks must be zero or positive")
    if args.types and args.blocks == 0:
        parser.error("--types requires a block grid (--blocks > 0)")

    gate = load_gate()
    pairs = []
    for golden in sorted(args.corpus.rglob("*_expected.pdf.0.png")):
        if "_expected_skia" in golden.name or "_expected_mac" in golden.name:
            continue
        pdf = golden.with_name(golden.name.replace("_expected.pdf.0.png", ".pdf"))
        if pdf.exists():
            pairs.append((pdf, golden))
        if len(pairs) >= args.limit:
            break
    if not pairs:
        print("no golden pairs found")
        return 1

    rows = []
    skipped = 0
    worst = []
    worst_counter = 0
    from PIL import Image

    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        us = temp / "us.png"
        for index, (pdf, golden) in enumerate(pairs, 1):
            size = gate.page_size(pdf, args.torcular)
            if size is None or size[0] <= 0 or size[1] <= 0:
                skipped += 1
                continue
            width, height, rotate = size
            golden_width = Image.open(golden).size[0]
            extent = height if rotate % 180 == 90 else width
            dpi = round(golden_width * 72.0 / extent)
            command = [
                str(args.torcular),
                "render",
                str(pdf),
                "1",
                "--out",
                str(us),
                "--dpi",
                str(dpi),
            ]
            types_map = temp / "types.png"
            if args.types:
                command += ["--type-map", str(types_map)]
            result = gate.run(command)
            if result is None or result.returncode != 0 or not us.exists():
                skipped += 1
                continue
            live = gate.live_render(pdf, dpi, temp, args.oracle)
            if live is None:
                skipped += 1
                continue
            stats = pair_diff(us, live)
            if stats is None:
                skipped += 1
                continue
            diff, mae, ratio = stats
            page = str(pdf.relative_to(args.corpus))
            kinds = block_kinds(types_map, diff, args.blocks) if args.types else None
            all_blocks = block_stats(diff, args.blocks, kinds) if args.blocks else []
            for block in all_blocks:
                worst_counter += 1
                item = (block["mae"], worst_counter, page, block)
                if len(worst) < args.top_blocks:
                    heapq.heappush(worst, item)
                elif item > worst[0]:
                    heapq.heapreplace(worst, item)
            rows.append(
                {
                    "page": page,
                    "dpi": dpi,
                    "mae": mae,
                    "ratio": ratio,
                    "peak": all_blocks[0]["mae"] if all_blocks else 0.0,
                    "blocks": all_blocks[: args.blocks_per_page],
                }
            )
            if index % 100 == 0:
                print(f"progress {index}/{len(pairs)}", flush=True)

    rows.sort(key=lambda row: row["mae"], reverse=True)
    if args.json:
        args.json.write_text(json.dumps({"grid": args.blocks, "pages": rows}, indent=1))
    print(f"checked {len(rows)} skipped {skipped} grid={args.blocks or '-'}")
    for threshold in (0.01, 0.005, 0.002):
        print(f"over {threshold}: {sum(1 for row in rows if row['mae'] > threshold)}")

    print()
    print(f"{'mae':>8} {'ratio':>7} {'peak':>8} {'dpi':>4} page")
    for row in rows[: args.top]:
        peak = f"{row['peak']:.5f}" if row["peak"] else "-"
        print(f"{row['mae']:.5f} {row['ratio']:.4f} {peak:>8} {row['dpi']:>4} {row['page']}")

    if args.blocks:
        peak_rows = sorted(rows, key=lambda row: row["peak"], reverse=True)[: args.top_peak]
        print()
        print(f"top pages by worst block (grid {args.blocks} px):")
        for row in peak_rows:
            if not row["blocks"]:
                continue
            block = row["blocks"][0]
            kind = f" kind={block['kind']}" if block.get("kind") else ""
            print(
                f"{row['peak']:.5f} page_mae={row['mae']:.5f} "
                f"block=({block['x']},{block['y']}) share={block['share']:.3f}{kind} {row['page']}"
            )

        print()
        print("top blocks across the corpus (share = fraction of that page's error):")
        for mae, _, page, block in sorted(worst, reverse=True):
            kind = f" kind={block['kind']}" if block.get("kind") else ""
            print(
                f"{mae:.5f} share={block['share']:.3f} ({block['x']},{block['y']}) "
                f"{block['w']}x{block['h']}{kind} {page}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
