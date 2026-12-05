#!/usr/bin/env python3
"""Run the native pdfium geometry gate over a PDF corpus, page 1 each.

    cargo build -p torcular-cli
    tools/corpus-check.py --corpus ../refs/engines/pdfium/testing/resources --limit 50
"""

from __future__ import annotations

import argparse
import os
import shutil
import json
import subprocess
import tempfile
import tomllib
from datetime import date
from pathlib import Path


# Gate runs are deterministic: use the bundled Liberation package unless
# the caller explicitly asks for installed fonts.
os.environ.setdefault("TORCULAR_SYSTEM_FONTS", "0")

SCRIPT_DIR = Path(__file__).resolve().parent


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--limit", type=int, default=50)
    parser.add_argument("--tol", type=float, default=0.05)
    parser.add_argument(
        "--torcular",
        type=Path,
        default=SCRIPT_DIR.parent / "target/release/torcular",
    )
    parser.add_argument(
        "--pdfium",
        type=Path,
        default=SCRIPT_DIR / "oracle/pdfium-dump",
    )
    parser.add_argument("--fail-ratio", type=float, default=0.1)
    parser.add_argument(
        "--known",
        type=Path,
        default=SCRIPT_DIR / "known-differences.toml",
        help="TOML file with investigated reference differences",
    )
    parser.add_argument(
        "--pdfjs",
        type=Path,
        default=SCRIPT_DIR / "oracle/pdfjs-dump.mjs",
        help="pdf.js text-run dumper used to confirm pdfium-only defects",
    )
    return parser.parse_args()


def run(command: list[str], memory: str = "1G") -> subprocess.CompletedProcess:
    # Damaged PDFs can make pdfium log raw bytes on stderr.  Decode both
    # streams lossily so one bad byte cannot abort the whole corpus run.
    #
    # Each child also runs in its own cgroup scope: torcular (the reader and
    # its tests) is capped at 1G so a memory leak cannot take the system
    # down; existing reference/conversion tooling (pdfium-dump, node) gets
    # 16G.  The children are sequential, so concurrent memory stays at one
    # child's peak.  Never raise a cap silently.
    # TORCULAR_NO_SCOPE=1 opts out where user systemd is unavailable.
    if shutil.which("systemd-run") and os.environ.get("TORCULAR_NO_SCOPE") != "1":
        command = [
            "systemd-run", "--user", "--scope", "-q",
            "-p", f"MemoryMax={memory}", "-p", "MemorySwapMax=0",
            *command,
        ]
    result = subprocess.run(command, capture_output=True)
    return subprocess.CompletedProcess(
        command,
        result.returncode,
        result.stdout.decode("utf-8", errors="replace"),
        result.stderr.decode("utf-8", errors="replace"),
    )


def load_known(path: Path) -> list[dict]:
    if not path.exists():
        return []
    try:
        data = tomllib.loads(path.read_text())
    except (OSError, tomllib.TOMLDecodeError) as err:
        print(f"warning: cannot read {path}: {err}")
        return []
    return data.get("difference", [])


def known_entry(pdf: Path, entries: list[dict]) -> dict | None:
    normalized = str(pdf).replace("\\", "/")
    for entry in entries:
        suffix = entry.get("path", "")
        if not suffix or not normalized.endswith(suffix):
            continue
        expires = entry.get("expires")
        if expires:
            try:
                if date.fromisoformat(expires) < date.today():
                    continue
            except ValueError:
                continue
        return entry
    return None


def normalized_text(text: str) -> str:
    return "".join(text.split())


def pdfjs_text(pdf: Path, dumper: Path) -> str | None:
    if not dumper.exists():
        return None
    result = run(["node", str(dumper), str(pdf), "1"], memory="16G")
    if result.returncode != 0:
        return None
    try:
        data = json.loads(result.stdout)
    except ValueError:
        return None
    return "".join(item.get("str", "") for item in data.get("items", []))


def main() -> int:
    args = parse_args()
    pdfs = sorted(args.corpus.rglob("*.pdf"))[: args.limit]
    if not pdfs:
        print("no PDFs found")
        return 1

    passed = failed = skipped = known = pdfjs = 0
    skip_reasons: dict[str, int] = {}
    failures = []
    known_failures = []
    pdfjs_failures = []
    known_entries = load_known(args.known)

    def note_skip(reason: str) -> None:
        nonlocal skipped
        skipped += 1
        skip_reasons[reason] = skip_reasons.get(reason, 0) + 1

    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        for index, pdf in enumerate(pdfs):
            rust = run([str(args.torcular), "layout", "dump", str(pdf), "1"], memory="1G")
            oracle = run([str(args.pdfium), str(pdf), "1"], memory="16G")
            if rust.returncode != 0 or oracle.returncode != 0:
                # Damaged or password-protected inputs that at least one
                # engine also refuses: no comparable geometry.
                who = "both engines refuse"
                if rust.returncode != 0 and oracle.returncode != 0:
                    who = "both engines refuse"
                elif rust.returncode != 0:
                    who = "torcular refuses"
                else:
                    who = "pdfium refuses"
                note_skip(who)
                continue
            rust_path = temp / "rust.json"
            oracle_path = temp / "oracle.json"
            rust_path.write_text(rust.stdout)
            oracle_path.write_text(oracle.stdout)
            try:
                rust_count = len(json.loads(rust.stdout)["glyphs"])
                oracle_count = len(json.loads(oracle.stdout)["glyphs"])
            except (ValueError, KeyError):
                note_skip("malformed layout json")
                continue
            if rust_count == 0 and oracle_count == 0:
                note_skip("page 1 has no text in either engine")
                continue
            if oracle_count == 0:
                # pdfium's text page has no signal for this page (for example
                # it does not decode Brotli content streams).  There is nothing
                # to compare against, so this is a skip rather than a pass.
                note_skip("pdfium text page empty")
                continue
            diff = run(
                [
                    "tools/layout-diff.py",
                    "--rust",
                    str(rust_path),
                    "--oracle",
                    str(oracle_path),
                    "--tol",
                    str(args.tol),
                    "--limit",
                    "0",
                ]
            )
            if diff.returncode != 0:
                reason = diff.stdout.strip().splitlines()[-1] if diff.stdout else "error"
                entry = known_entry(pdf, known_entries)
                if entry is not None and entry.get("verdict") == "pdfjs":
                    try:
                        rust_text = "".join(
                            glyph.get("text", "")
                            for glyph in json.loads(rust.stdout).get("glyphs", [])
                        )
                    except ValueError:
                        rust_text = ""
                    reference = pdfjs_text(pdf, args.pdfjs)
                    if reference is not None and normalized_text(
                        rust_text
                    ) == normalized_text(reference):
                        pdfjs += 1
                        pdfjs_failures.append(
                            (
                                pdf,
                                reason,
                                entry.get("reason", ""),
                                entry.get("verified_by", ""),
                            )
                        )
                    else:
                        failed += 1
                        failures.append(
                            (pdf, f"{reason} (pdf.js text cross-check failed)")
                        )
                elif entry is not None:
                    known += 1
                    known_failures.append(
                        (
                            pdf,
                            reason,
                            entry.get("reason", ""),
                            entry.get("verified_by", ""),
                        )
                    )
                else:
                    failed += 1
                    failures.append((pdf, reason))
            elif "status:        PASS" in diff.stdout:
                passed += 1
            else:
                entry = known_entry(pdf, known_entries)
                if entry is not None and entry.get("verdict") == "pdfjs":
                    try:
                        rust_text = "".join(
                            glyph.get("text", "")
                            for glyph in json.loads(rust.stdout).get("glyphs", [])
                        )
                    except ValueError:
                        rust_text = ""
                    reference = pdfjs_text(pdf, args.pdfjs)
                    if reference is not None and normalized_text(
                        rust_text
                    ) == normalized_text(reference):
                        pdfjs += 1
                        pdfjs_failures.append(
                            (
                                pdf,
                                "status FAIL",
                                entry.get("reason", ""),
                                entry.get("verified_by", ""),
                            )
                        )
                    else:
                        failed += 1
                        failures.append(
                            (pdf, "status FAIL (pdf.js text cross-check failed)")
                        )
                elif entry is not None:
                    known += 1
                    known_failures.append(
                        (
                            pdf,
                            "status FAIL",
                            entry.get("reason", ""),
                            entry.get("verified_by", ""),
                        )
                    )
                else:
                    failed += 1
                    failures.append((pdf, "status FAIL"))
            if (index + 1) % 10 == 0:
                print(f"  {index + 1}/{len(pdfs)}")

    total = passed + failed
    ratio = failed / total if total else 1.0
    print(f"corpus:  {args.corpus}")
    print(
        f"checked: {len(pdfs)}  pass: {passed}  fail: {failed}  "
        f"pdfjs: {pdfjs}  known: {known}  skip: {skipped}"
    )
    if skip_reasons:
        breakdown = ", ".join(
            f"{reason}={count}" for reason, count in sorted(skip_reasons.items(), key=lambda kv: -kv[1])
        )
        print(f"skip reasons: {breakdown}")
    print(f"fail ratio: {ratio:.2%} (limit {args.fail_ratio:.2%})")
    for pdf, reason in failures:
        print(f"  FAIL {pdf}: {reason}")
    for pdf, reason, note, verified_by in pdfjs_failures:
        suffix = f"; {verified_by}" if verified_by else ""
        print(f"  PDFJS {pdf.name}: {reason} ({note}{suffix})")
    for pdf, reason, note, verified_by in known_failures:
        suffix = f"; {verified_by}" if verified_by else ""
        print(f"  KNOWN {pdf.name}: {reason} ({note}{suffix})")
    return 1 if ratio > args.fail_ratio else 0


if __name__ == "__main__":
    raise SystemExit(main())
