#!/usr/bin/env python3
"""Compare two PNG renders with tolerance for anti-aliasing.

    torcular render sample.pdf 1 --out rust.png --dpi 144
    mutool draw -r 144 -o oracle.png sample.pdf 1
    tools/pixel-diff.py --rust rust.png --oracle oracle.png --max-mae 0.02
"""

from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rust", type=Path, required=True)
    parser.add_argument("--oracle", type=Path, required=True)
    parser.add_argument("--max-mae", type=float, default=0.02, help="0..1")
    parser.add_argument("--max-pixel-ratio", type=float, default=0.05)
    parser.add_argument("--fail", action="store_true")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    a = Image.open(args.rust).convert("RGB")
    b = Image.open(args.oracle).convert("RGB")
    if a.size != b.size:
        print(f"size mismatch: rust={a.size} oracle={b.size}")
        return 1

    total = a.width * a.height
    left = a.tobytes()
    right = b.tobytes()
    sum_error = 0
    differing = 0
    max_delta = 0
    for index in range(0, len(left), 3):
        delta = max(
            abs(left[index] - right[index]),
            abs(left[index + 1] - right[index + 1]),
            abs(left[index + 2] - right[index + 2]),
        )
        sum_error += delta
        max_delta = max(max_delta, delta)
        if delta > 8:
            differing += 1

    mae = sum_error / (total * 255.0)
    ratio = differing / total
    ok = mae <= args.max_mae and ratio <= args.max_pixel_ratio
    print(f"size:             {a.width}x{a.height}")
    print(f"mean abs error:   {mae:.6f} ({mae * 255.0:.3f}/255)")
    print(f"max channel diff: {max_delta}")
    print(f"pixels >8:        {ratio:.4%}")
    print(f"status:           {'PASS' if ok else 'FAIL'}")
    return 1 if args.fail and not ok else 0


if __name__ == "__main__":
    raise SystemExit(main())
