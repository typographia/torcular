#!/usr/bin/env python3
"""Item-level layout comparison over a corpus (C1/C2).

    tools/layout-items-corpus.py --corpus ../refs/engines/pdfium/testing/corpus \
        --limit 400 --jobs 4 --out /tmp/items-c1.json

For page 1 of each PDF it runs:

    target/debug/torcular layout items FILE 1
    node tools/oracle/pdfjs-dump.mjs FILE 1

and matches items by normalized text + origin.  Reports totals, unmatched
items, EOL mismatches, max distance and per-file failures.  This is the
translation layout-comparison gate; it is independent of the text-line gates.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import math
import os
import re
import subprocess
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
TORCULAR = ROOT / "target" / "debug" / "torcular"
PDFJS = ROOT / "tools" / "oracle" / "pdfjs-dump.mjs"
SKIP_ERROR_KINDS = {
    "encryption-key-required",
    "encryption-password",
    "damaged",
}
SKIP_STATUSES = {
    "skipped-encrypted",
    "encryption-key-required",
    "encryption-password",
    "damaged",
    "reference-error",
}


def pubsec_key_path() -> str | None:
    """Recipient key PEM, preferring TORCULAR_PUBSEC_KEY over the fixture."""
    key = os.environ.get("TORCULAR_PUBSEC_KEY", "").strip()
    if not key:
        default = (
            ROOT
            / "crates/torcular-content/tests/fixtures/pubsec/recipient.pem"
        )
        if default.is_file():
            key = str(default)
    return key or None


def is_pubsec_pdf(path: Path) -> bool:
    """True when the encryption dictionary names Adobe.PubSec."""
    try:
        return b"/Adobe.PubSec" in path.read_bytes()
    except OSError:
        return False


def pubsec_key_args(pdf: Path) -> list[str]:
    """Key arguments only for Adobe.PubSec fixtures (other encryptions differ)."""
    key = pubsec_key_path()
    if key and is_pubsec_pdf(pdf):
        return ["--pubsec-key", key]
    return []


def classify_error(stderr: str) -> str:
    """Why Torcular could not load a page, for skip accounting.

    `Adobe.PubSec` is the documented recipient-key handler; every other
    unsupported security handler stays a failure because symmetric handlers
    must load.
    """
    text = (stderr or "").lower()
    if "unsupported security handler" in text:
        if "adobe.pubsec" in text:
            return "encryption-key-required"
        return "encryption-unsupported"
    if "no /recipients entry matches" in text or "pem bundle has" in text:
        return "encryption-key-invalid"
    if "password is required" in text:
        return "encryption-password"
    if "no catalog" in text or "damaged" in text:
        return "damaged"
    return "error"


def reference_open(pdf: Path, pdfjs: Path) -> bool:
    """True when the reference reader opens the PDF without a key."""
    try:
        result = subprocess.run(
            ["node", str(pdfjs), str(pdf), "1"],
            cwd=ROOT,
            capture_output=True,
            timeout=120,
        )
    except (OSError, subprocess.TimeoutExpired):
        return False
    return result.returncode == 0 and bool(result.stdout.strip())


def norm(text: str) -> str:
    return re.sub(r"\s+", " ", text or "").strip()


def load_items(path: Path) -> list[dict]:
    data = json.loads(path.read_text(errors="replace"))
    if isinstance(data, dict):
        return data.get("items", [])
    return data


def compare(tor_path: Path, pdf_path: Path, tol: float, details: bool = False) -> dict:
    tor = json.loads(tor_path.read_text(errors="replace"))
    ours = []
    for item in tor["items"]:
        matrix = item["matrix"]
        text = norm(item.get("text", ""))
        if text:
            ours.append(
                {
                    "text": text,
                    "x": float(matrix[4]),
                    "y": float(matrix[5]),
                    "eol": bool(item.get("eol", False)),
                }
            )
    theirs = []
    for item in load_items(pdf_path):
        transform = item.get("transform", [1, 0, 0, 1, 0, 0])
        text = norm(item.get("str", ""))
        if text:
            theirs.append(
                {
                    "text": text,
                    "x": float(transform[4]),
                    "y": float(transform[5]),
                    "eol": bool(item.get("hasEOL", False)),
                }
            )
    used = [False] * len(theirs)
    matched = 0
    only_ours = 0
    max_distance = 0.0
    eol_mismatch = 0
    eol_tor_only = 0
    eol_pdf_only = 0
    eol_false_positive = 0
    pairs = []
    only_ours_samples = []
    only_theirs_samples = []
    for item in ours:
        best = None
        best_distance = None
        for index, candidate in enumerate(theirs):
            if used[index] or candidate["text"] != item["text"]:
                continue
            distance = math.hypot(candidate["x"] - item["x"], candidate["y"] - item["y"])
            if distance <= tol and (best_distance is None or distance < best_distance):
                best = index
                best_distance = distance
        if best is None:
            only_ours += 1
            if details and len(only_ours_samples) < 12:
                only_ours_samples.append({"text": item["text"], "x": item["x"], "y": item["y"]})
            continue
        used[best] = True
        matched += 1
        max_distance = max(max_distance, best_distance or 0.0)
        pairs.append((item, theirs[best]))
        if item["eol"] != theirs[best]["eol"]:
            eol_mismatch += 1
            if item["eol"]:
                eol_tor_only += 1
            else:
                eol_pdf_only += 1
    for index, (left, right) in enumerate(pairs[:-1]):
        if left["eol"] == right["eol"]:
            continue
        if left["eol"]:
            following = pairs[index + 1][0]
            if abs(following["y"] - left["y"]) < 1.0:
                eol_false_positive += 1
    only_theirs = sum(1 for value in used if not value)
    if details:
        for index, item in enumerate(theirs):
            if used[index] or len(only_theirs_samples) >= 12:
                continue
            only_theirs_samples.append({"text": item["text"], "x": item["x"], "y": item["y"]})
    return {
        "torcular_items": len(ours),
        "pdfjs_items": len(theirs),
        "matched": matched,
        "only_torcular": only_ours,
        "only_pdfjs": only_theirs,
        "eol_mismatch": eol_mismatch,
        "eol_tor_only": eol_tor_only,
        "eol_pdf_only": eol_pdf_only,
        "eol_false_positive": eol_false_positive,
        "max_distance": max_distance,
        **(
            {
                "only_torcular_items": only_ours_samples,
                "only_pdfjs_items": only_theirs_samples,
            }
            if details
            else {}
        ),
    }


def run_one(
    pdf: Path,
    tol: float,
    skip_encrypted: bool,
    details: bool,
    torcular: Path,
    pdfjs_path: Path,
) -> dict:
    stem = pdf.name
    if skip_encrypted:
        try:
            if b"/Encrypt" in pdf.read_bytes():
                return {"file": stem, "status": "skipped-encrypted"}
        except OSError:
            pass
    tor_path = Path("/tmp") / f"items-{abs(hash(str(pdf)))}.json"
    pdf_path = Path("/tmp") / f"pdfjs-{abs(hash(str(pdf)))}.json"
    try:
        tor = subprocess.run(
            [
                str(torcular),
                "layout",
                "items",
                str(pdf),
                "1",
                *pubsec_key_args(pdf),
            ],
            cwd=ROOT,
            capture_output=True,
            timeout=120,
        )
        if tor.returncode != 0 or not tor.stdout.strip():
            error = tor.stderr.decode(errors="replace")
            kind = classify_error(error)
            if kind in SKIP_ERROR_KINDS:
                # A malicious/damaged or recipient-key fixture is only a
                # skip when the reference reader also cannot open it without
                # a key.  If the reference opens it, keep the failure visible.
                if reference_open(pdf, pdfjs_path):
                    return {
                        "file": stem,
                        "status": "torcular-failed",
                        "error": f"{kind} but reference opened: {error[:180]}",
                    }
                return {"file": stem, "status": kind, "error": error[:200]}
            if kind == "encryption-unsupported":
                # Encrypted PDFs must load; an unsupported symmetric handler
                # is a bug, never a skip.
                return {
                    "file": stem,
                    "status": "encryption-unsupported",
                    "error": error[:200],
                }
            return {"file": stem, "status": "torcular-failed", "error": error[:200]}
        tor_path.write_bytes(tor.stdout)
        pdfjs = subprocess.run(
            ["node", str(pdfjs_path), str(pdf), "1"],
            cwd=ROOT,
            capture_output=True,
            timeout=120,
        )
        if pdfjs.returncode != 0 or not pdfjs.stdout.strip():
            # The reference failing to load says nothing about Torcular.
            return {"file": stem, "status": "reference-error", "error": pdfjs.stderr.decode(errors="replace")[:200]}
        pdf_path.write_bytes(pdfjs.stdout)
        result = compare(tor_path, pdf_path, tol, details)
        result["file"] = stem
        result["status"] = "ok"
        return result
    except subprocess.TimeoutExpired:
        return {"file": stem, "status": "timeout"}
    except Exception as error:  # noqa: BLE001
        return {"file": stem, "status": "error", "error": str(error)[:200]}
    finally:
        tor_path.unlink(missing_ok=True)
        pdf_path.unlink(missing_ok=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=0)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--tol", type=float, default=0.05)
    parser.add_argument("--skip-encrypted", action="store_true")
    parser.add_argument("--torcular", type=Path, default=TORCULAR)
    parser.add_argument("--pdfjs", type=Path, default=PDFJS)
    parser.add_argument(
        "--details",
        type=Path,
        help="write per-file unmatched item samples (up to 12 per side)",
    )
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()

    pdfs = sorted(args.corpus.rglob("*.pdf"))
    if args.limit:
        pdfs = pdfs[: args.limit]
    results = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for index, result in enumerate(
            pool.map(
                lambda pdf: run_one(
                    pdf,
                    args.tol,
                    args.skip_encrypted,
                    bool(args.details),
                    args.torcular,
                    args.pdfjs,
                ),
                pdfs,
            ),
            1,
        ):
            results.append(result)
            if index % 50 == 0:
                print(f"progress {index}/{len(pdfs)}", file=sys.stderr)
    ok = [r for r in results if r["status"] == "ok"]
    # Skips that are not failures: --skip-encrypted pre-scan, a documented
    # damaged fixture, a user password, and Adobe.PubSec only when the
    # reference also cannot open without a key.  "encryption-unsupported" is
    # a bug (symmetric security handlers must not exist), so it stays a
    # failure.
    skip_statuses = SKIP_STATUSES
    skip_counts: dict[str, int] = {}
    for r in results:
        if r["status"] in skip_statuses:
            skip_counts[r["status"]] = skip_counts.get(r["status"], 0) + 1
    summary = {
        "schema": "torcular.layout-items-corpus.v1",
        "corpus": str(args.corpus),
        "checked": len(results),
        "ok": len(ok),
        "skipped_encrypted": sum(1 for r in results if r["status"] == "skipped-encrypted"),
        "encryption_key_required": sum(
            1 for r in results if r["status"] == "encryption-key-required"
        ),
        "encryption_password": sum(1 for r in results if r["status"] == "encryption-password"),
        "damaged": sum(1 for r in results if r["status"] == "damaged"),
        "reference_error": sum(1 for r in results if r["status"] == "reference-error"),
        "skip_kinds": dict(sorted(skip_counts.items())),
        "encryption_unsupported": [
            r["file"] for r in results if r["status"] == "encryption-unsupported"
        ],
        "torcular_items": sum(r["torcular_items"] for r in ok),
        "pdfjs_items": sum(r["pdfjs_items"] for r in ok),
        "matched": sum(r["matched"] for r in ok),
        "only_torcular": sum(r["only_torcular"] for r in ok),
        "only_pdfjs": sum(r["only_pdfjs"] for r in ok),
        "eol_mismatch": sum(r["eol_mismatch"] for r in ok),
        "eol_tor_only": sum(r["eol_tor_only"] for r in ok),
        "eol_pdf_only": sum(r["eol_pdf_only"] for r in ok),
        "eol_false_positive": sum(r["eol_false_positive"] for r in ok),
        "max_distance": max((r["max_distance"] for r in ok), default=0.0),
        "failed": [
            r for r in results if r["status"] != "ok" and r["status"] not in skip_statuses
        ],
        # Completeness: the reference has text items but Torcular produced
        # none.  Either the page's text never reached the glyph table
        # (parse/decode loss) or grouping dropped it.
        "lost_pages": [
            r["file"] for r in ok if r["torcular_items"] == 0 and r["pdfjs_items"] > 0
        ],
        "files_with_unmatched": [
            r for r in ok if r["only_torcular"] or r["only_pdfjs"]
        ][:50],
        "files_with_eol_mismatch": [
            r for r in ok if r["eol_mismatch"]
        ][:50],
    }
    text = json.dumps(summary, ensure_ascii=False, indent=2)
    if args.out:
        args.out.write_text(text)
    if args.details:
        detail_payload = {
            "schema": "torcular.layout-items-details.v1",
            "files": [
                {
                    "file": r["file"],
                    "only_torcular": r["only_torcular"],
                    "only_pdfjs": r["only_pdfjs"],
                    "only_torcular_items": r.get("only_torcular_items", []),
                    "only_pdfjs_items": r.get("only_pdfjs_items", []),
                }
                for r in ok
                if r["only_torcular"] or r["only_pdfjs"]
            ],
        }
        args.details.write_text(json.dumps(detail_payload, ensure_ascii=False, indent=2))
    print(text)
    # A page with reference text and no Torcular item is text loss.
    return 0 if not summary["failed"] and not summary["lost_pages"] else 1


if __name__ == "__main__":
    sys.exit(main())
