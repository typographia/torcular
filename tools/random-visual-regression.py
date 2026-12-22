#!/usr/bin/env python3
"""Random-page visual regression against pdfium, with MuPDF/pdf.js on mismatch.

Samples random PDFs/pages from the host libraries, renders with Torcular and
pdfium, and records any page above the visual tolerance together with golden
screenshots (pdfium = gold standard, Torcular, amplified diff, plus MuPDF and
pdf.js opinions when available).

    tools/random-visual-regression.py --samples 30 --seed 20261222

Reports go to docs/reports/visual-random-<seed>/.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import resource
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageEnhance

SCRIPT_DIR = Path(__file__).resolve().parent
ROOT = SCRIPT_DIR.parent
DEFAULT_ROOTS = [
    Path("/home/nzinfo/Documents/formal.books"),
    Path("/home/nzinfo"),
]
SKIP_PARTS = {"snap", ".cache", ".cargo", ".rustup", ".local", ".mozilla", ".config", ".npm", ".nvm", ".git", "node_modules", "target"}


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--roots", type=Path, action="append", default=[])
    parser.add_argument("--samples", type=int, default=30)
    parser.add_argument("--seed", type=int, default=20261222)
    parser.add_argument("--dpi", type=int, default=96)
    parser.add_argument("--timeout", type=float, default=45.0)
    parser.add_argument("--max-mae", type=float, default=0.01, help="0..1 (MAE/255)")
    parser.add_argument("--max-pixel-ratio", type=float, default=0.03, help="fraction of pixels with max channel delta > 8")
    parser.add_argument("--torcular", type=Path, default=ROOT / "target/release/torcular")
    parser.add_argument("--pdfium", type=Path, default=ROOT / "tools/oracle/pdfium-dump")
    parser.add_argument("--mupdf", type=Path, default=ROOT / "tools/oracle/pymupdf-raster.py")
    parser.add_argument("--pdfjs", type=Path, default=ROOT / "tools/oracle/pdfjs-render.mjs")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--no-secondary", action="store_true")
    return parser.parse_args()


def limit_memory() -> None:
    try:
        cap = 2 * 1024 ** 3
        resource.setrlimit(resource.RLIMIT_AS, (cap, cap))
    except (ValueError, OSError):
        pass


def run(command: list[str], timeout: float, env: dict[str, str] | None = None, limit: bool = True) -> tuple[int, str, str]:
    try:
        result = subprocess.run(
            command,
            capture_output=True,
            timeout=timeout,
            env=env,
            preexec_fn=limit_memory if limit else None,
        )
        return (
            result.returncode,
            result.stdout.decode("utf-8", errors="replace")[-4000:],
            result.stderr.decode("utf-8", errors="replace")[-4000:],
        )
    except subprocess.TimeoutExpired as error:
        return 124, (error.stdout or b"").decode("utf-8", errors="replace")[-1000:], "timeout"
    except OSError as error:
        return 127, "", str(error)


def collect_pdfs(roots: list[Path]) -> tuple[list[Path], list[Path]]:
    buckets: list[list[Path]] = []
    for root in roots:
        found: list[Path] = []
        for path in root.rglob("*.pdf"):
            if not path.is_file():
                continue
            if any(part in SKIP_PARTS or part.startswith("src.") for part in path.parts):
                continue
            found.append(path)
        buckets.append(sorted(found))
    return buckets


def page_count(path: Path) -> int | None:
    try:
        import fitz
    except ImportError:
        return None
    try:
        with fitz.open(str(path)) as document:
            return document.page_count
    except Exception:
        return None


def load_rgb(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int16)


def metrics(a: np.ndarray, b: np.ndarray) -> dict[str, object]:
    h = min(a.shape[0], b.shape[0])
    w = min(a.shape[1], b.shape[1])
    a = a[:h, :w]
    b = b[:h, :w]
    diff = np.abs(a - b)
    return {
        "width": int(w),
        "height": int(h),
        "size_a": list(a.shape[:2][::-1]),
        "size_b": list(b.shape[:2][::-1]),
        "mae": float(diff.mean() / 255.0),
        "mean_channel_diff": float(diff.mean()),
        "max_channel_diff": int(diff.max()),
        "pixel_ratio_gt8": float((diff.max(axis=2) > 8).mean()),
    }


def save_diff(a: np.ndarray, b: np.ndarray, path: Path) -> None:
    h = min(a.shape[0], b.shape[0])
    w = min(a.shape[1], b.shape[1])
    diff = np.abs(a[:h, :w] - b[:h, :w]).astype(np.uint8)
    Image.fromarray(diff).save(path)


def main() -> int:
    args = parse_args()
    roots = args.roots or DEFAULT_ROOTS
    out = args.out or (ROOT / "docs/reports" / f"visual-random-{args.seed}")
    out.mkdir(parents=True, exist_ok=True)
    rng = random.Random(args.seed)
    buckets = collect_pdfs(roots)
    for root, bucket in zip(roots, buckets):
        print(f"pool {root}: {len(bucket)} pdfs", flush=True)

    # Ensure the books library is represented even if the home tree is much larger.
    picks: list[Path] = []
    for bucket in buckets:
        if not bucket:
            continue
        quota = max(1, args.samples // len(buckets))
        picks.extend(rng.sample(bucket, min(quota, len(bucket))))
    remaining = [p for bucket in buckets for p in bucket if p not in picks]
    if len(picks) < args.samples and remaining:
        picks.extend(rng.sample(remaining, min(args.samples - len(picks), len(remaining))))
    rng.shuffle(picks)
    picks = picks[: args.samples]

    env = dict(os.environ, TORCULAR_SYSTEM_FONTS="0")
    report: list[dict[str, object]] = []
    mismatches: list[dict[str, object]] = []
    start = time.time()
    for index, pdf in enumerate(picks):
        pages = page_count(pdf)
        if pages is None or pages < 1:
            report.append({"file": str(pdf), "status": "unreadable_page_count"})
            print(f"[{index+1}/{len(picks)}] SKIP unreadable {pdf.name}", flush=True)
            continue
        page = rng.randint(1, pages)
        entry: dict[str, object] = {"file": str(pdf), "page": page, "pages": pages}
        with tempfile.TemporaryDirectory(prefix="torcular-vr-") as tmp:
            tmp_path = Path(tmp)
            ours_png = tmp_path / "torcular.png"
            gold_ppm = tmp_path / "pdfium.ppm"
            t0 = time.time()
            rc, stdout, stderr = run(
                [str(args.torcular), "render", str(pdf), str(page), "--out", str(ours_png), "--dpi", str(args.dpi)],
                args.timeout,
                env,
            )
            entry["torcular_ms"] = int((time.time() - t0) * 1000)
            if rc != 0 or not ours_png.exists():
                entry["status"] = "torcular_failed"
                entry["torcular_rc"] = rc
                entry["torcular_stderr"] = stderr[-1500:]
                mismatches.append(entry)
                report.append(entry)
                print(f"[{index+1}/{len(picks)}] FAIL torcular rc={rc} {pdf.name} p{page} {stderr[-120:]}", flush=True)
                continue
            rc, stdout, stderr = run(
                [str(args.pdfium), "--ppm", str(gold_ppm), "--dpi", str(args.dpi), str(pdf), str(page)],
                args.timeout,
            )
            if rc != 0 or not gold_ppm.exists():
                entry["status"] = "pdfium_failed"
                entry["pdfium_rc"] = rc
                entry["pdfium_stderr"] = stderr[-1500:]
                report.append(entry)
                print(f"[{index+1}/{len(picks)}] SKIP pdfium rc={rc} {pdf.name} p{page}", flush=True)
                continue
            a = load_rgb(ours_png)
            b = load_rgb(gold_ppm)
            m = metrics(a, b)
            entry.update(m)
            ok = m["mae"] <= args.max_mae and m["pixel_ratio_gt8"] <= args.max_pixel_ratio and m["size_a"] == m["size_b"]
            entry["status"] = "ok" if ok else "mismatch"
            if not ok:
                case_dir = out / f"{index:02d}_{pdf.stem[:60]}_p{page}".replace("/", "_")
                case_dir.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ours_png, case_dir / "torcular.png")
                Image.open(gold_ppm).convert("RGB").save(case_dir / "pdfium-gold.png")
                save_diff(a, b, case_dir / "diff.png")
                entry["evidence"] = str(case_dir.relative_to(ROOT)) if case_dir.is_relative_to(ROOT) else str(case_dir)
                if not args.no_secondary:
                    # MuPDF opinion
                    try:
                        m_ppm = tmp_path / "mupdf.ppm"
                        rc_m, _, _ = run(
                            [sys.executable, str(args.mupdf), str(m_ppm), "--dpi", str(args.dpi), str(pdf), str(page)],
                            args.timeout,
                        )
                        if rc_m == 0 and m_ppm.exists():
                            Image.open(m_ppm).convert("RGB").save(case_dir / "mupdf.png")
                            c = load_rgb(m_ppm)
                            entry["mupdf_vs_torcular"] = metrics(a, c)
                            entry["mupdf_vs_pdfium"] = metrics(b, c)
                    except Exception as error:  # noqa: BLE001
                        entry["mupdf_error"] = str(error)
                    # pdf.js opinion
                    try:
                        j_png = tmp_path / "pdfjs.png"
                        rc_j, _, stderr_j = run(
                            ["node", str(args.pdfjs), str(pdf), str(page), str(j_png), str(args.dpi)],
                            args.timeout,
                            limit=False,
                        )
                        if rc_j == 0 and j_png.exists():
                            shutil.copy2(j_png, case_dir / "pdfjs.png")
                            d = load_rgb(j_png)
                            entry["pdfjs_vs_torcular"] = metrics(a, d)
                            entry["pdfjs_vs_pdfium"] = metrics(b, d)
                        else:
                            entry["pdfjs_error"] = stderr_j[-500:]
                    except Exception as error:  # noqa: BLE001
                        entry["pdfjs_error"] = str(error)
                mismatches.append(entry)
                print(
                    f"[{index+1}/{len(picks)}] MISMATCH {pdf.name} p{page} "
                    f"mae={m['mae']:.5f} ratio>8={m['pixel_ratio_gt8']:.3f} max={m['max_channel_diff']}",
                    flush=True,
                )
            else:
                print(
                    f"[{index+1}/{len(picks)}] ok {pdf.name} p{page} mae={m['mae']:.5f}",
                    flush=True,
                )
        report.append(entry)

    elapsed = time.time() - start
    payload = {"seed": args.seed, "roots": [str(r) for r in roots], "samples": len(report), "elapsed_s": round(elapsed, 1), "mismatches": len(mismatches), "results": report}
    (out / "report.json").write_text(json.dumps(payload, ensure_ascii=False, indent=2))
    lines = [
        f"# Random visual regression (seed {args.seed})",
        "",
        f"- files sampled: {len(report)}",
        f"- mismatches / failures: {len(mismatches)}",
        f"- elapsed: {elapsed:.1f}s",
        "",
    ]
    if mismatches:
        lines.append("| file | page | status | mae | ratio>8 | evidence |")
        lines.append("|---|---:|---|---:|---:|---|")
        for m in mismatches:
            lines.append(
                f"| {Path(str(m.get('file',''))).name} | {m.get('page','')} | {m.get('status','')} | "
                f"{m.get('mae', 0):.5f} | {m.get('pixel_ratio_gt8', 0):.4f} | {m.get('evidence','')} |"
            )
    (out / "report.md").write_text("\n".join(lines) + "\n")
    print(f"report: {out / 'report.md'}  mismatches={len(mismatches)} elapsed={elapsed:.1f}s", flush=True)
    return 1 if mismatches else 0


if __name__ == "__main__":
    raise SystemExit(main())
