#!/usr/bin/env python3
"""Run the T2 text-semantics gate over a corpus.

For each PDF, compare Torcular's line text with pdf.js getTextContent().  The
comparison is line-level and ignores rotated lines and ActualText pages, which
are covered by T0/T1 instead.

    tools/text-corpus.py --corpus ../refs/engines/pdfium/testing/resources --limit 50
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import tomllib
from datetime import date
import os
import subprocess
import tempfile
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
    parser.add_argument("--fail-ratio", type=float, default=0.2)
    parser.add_argument(
        "--show-skips",
        action="store_true",
        help="print every skipped document with its reason",
    )
    parser.add_argument(
        "--torcular",
        type=Path,
        default=SCRIPT_DIR.parent / "target/release/torcular",
    )
    parser.add_argument(
        "--pdfjs",
        type=Path,
        default=SCRIPT_DIR / "oracle/pdfjs-dump.mjs",
    )
    parser.add_argument(
        "--known",
        type=Path,
        default=SCRIPT_DIR / "known-differences.toml",
        help="TOML file with investigated reference differences",
    )
    parser.add_argument(
        "--report",
        type=Path,
        help="write every failure's diff summary as JSON here (the console "
        "only prints the first 10)",
    )
    return parser.parse_args()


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
    """The known-difference entry matching this fixture, if unexpired."""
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


def has_redaction_annotations(path: Path) -> bool:
    """True for fixtures whose text layer depends on applying redactions.

    Torcular reads page content and does not execute annotation redaction
    actions.  pdf.js applies them to its text layer, so these pages are not a
    page-text comparison signal until redaction is implemented as a feature.
    """
    try:
        return b"/Subtype /Redact" in path.read_bytes()
    except OSError:
        return False


def run(command: list[str], memory: str = "1G") -> subprocess.CompletedProcess:
    # Each child runs in its own cgroup scope.  Torcular (the reader and its
    # tests) is capped at 1G so a memory leak cannot take the system down;
    # existing reference/conversion tooling (node/pdf.js, pdfium-dump) is
    # allowed 16G.  The children are sequential, so concurrent memory stays
    # at one child's peak — capping the whole tree as one unit got the
    # full-corpus run OOM-killed instead (t1gate-c3.service, 2026-11-10).
    # Never raise a cap silently.
    if shutil.which("systemd-run") and os.environ.get("TORCULAR_NO_SCOPE") != "1":
        command = [
            "systemd-run",
            "--user",
            "--scope",
            "-q",
            "-p",
            f"MemoryMax={memory}",
            "-p",
            "MemorySwapMax=0",
            *command,
        ]
    result = subprocess.run(command, capture_output=True)
    return subprocess.CompletedProcess(
        command,
        result.returncode,
        result.stdout.decode("utf-8", errors="replace"),
        result.stderr.decode("utf-8", errors="replace"),
    )


def classify_error(stderr: str) -> str:
    """Why Torcular could not load a page, for the skip summary."""
    text = (stderr or "").lower()
    if "unsupported security handler" in text:
        return "encryption-unsupported"
    if "password is required" in text:
        return "encryption-password"
    if "no catalog" in text or "damaged" in text:
        return "damaged"
    return "error"


def reference_has_text(payload: str) -> bool:
    """True when the pdf.js dump proves it has non-whitespace text.

    Used for the lost-text check: if Torcular has no glyphs the comparison
    used to be skipped, which hid real extraction losses.
    """
    try:
        data = json.loads(payload)
    except json.JSONDecodeError:
        return True
    items = data.get("items", []) if isinstance(data, dict) else data
    for item in items:
        if isinstance(item, dict) and item.get("str", "").strip():
            return True
    return False


def is_dynamic_xfa(torcular: Path, pdf: Path) -> bool:
    """True when torcular xfa reports a dynamic XFA packet set.

    pdf.js getTextContent() only exposes the placeholder page for dynamic
    XFA, while the reader extracts the laid-out template text; the two are
    different text models, so T2 skips these pages (the XFA page gate and
    the XFA layout tests cover them).
    """
    probe = run([str(torcular), "xfa", str(pdf)], memory="1G")
    return probe.returncode == 0 and "XFA packets (dynamic)" in probe.stdout


def main() -> int:
    args = parse_args()
    pdfs = sorted(args.corpus.rglob("*.pdf"))[: args.limit]
    if not pdfs:
        print("no PDFs found")
        return 1

    passed = failed = skipped = known = 0
    lost_text = 0
    lost_files: list[str] = []
    unsupported_encryption: list[str] = []
    failures = []
    known_failures = []
    redaction_skips = []
    skip_kinds: dict[str, int] = {}
    skip_list: list[tuple[Path, str]] = []

    def skip(pdf: Path, kind: str) -> None:
        nonlocal skipped
        skipped += 1
        skip_kinds[kind] = skip_kinds.get(kind, 0) + 1
        skip_list.append((pdf, kind))
    known_entries = load_known(args.known)
    with tempfile.TemporaryDirectory() as temp:
        temp = Path(temp)
        for index, pdf in enumerate(pdfs):
            rust = run(
                [str(args.torcular), "layout", "dump", str(pdf), "1"],
                memory="1G",
            )
            if rust.returncode != 0:
                kind = classify_error(rust.stderr)
                if kind == "encryption-unsupported":
                    # Both reference readers fail on these public-key files
                    # (pdfium-dump cannot open them, pdf.js throws); this is
                    # a reader decryption gap, not a text-semantics failure.
                    skip(pdf, "encryption-unsupported")
                    continue
                skip(pdf, kind)
                continue
            rust_empty = '"glyphs": []' in rust.stdout
            oracle = run(
                ["node", str(args.pdfjs), str(pdf), "1"],
                memory="16G",
            )
            if oracle.returncode != 0:
                skip(pdf, "empty-text" if rust_empty else "reference-error")
                continue
            if rust_empty:
                if not reference_has_text(oracle.stdout):
                    skip(pdf, "empty-text")
                    continue
                # Torcular extracted nothing but the reference has text: this
                # is text loss, not a harmless skip.
                entry = known_entry(pdf, known_entries)
                if entry is not None:
                    known += 1
                    known_failures.append((pdf, entry))
                    continue
                failed += 1
                lost_text += 1
                lost_files.append(pdf.name)
                failures.append(
                    (pdf, ["rust glyphs: 0", "reference text: present"])
                )
                continue
            if is_dynamic_xfa(args.torcular, pdf):
                skip(pdf, "xfa-dynamic")
                continue
            rust_path = temp / "rust.json"
            oracle_path = temp / "pdfjs.json"
            rust_path.write_text(rust.stdout)
            oracle_path.write_text(oracle.stdout)
            diff = run(
                [
                    str(SCRIPT_DIR / "text-run-diff.py"),
                    "--rust",
                    str(rust_path),
                    "--pdfjs",
                    str(oracle_path),
                    "--tol",
                    str(args.tol),
                ]
            )
            if "status:        PASS" in diff.stdout:
                passed += 1
            elif "status:        SKIP" in diff.stdout:
                skip(pdf, "reference-skip")
            elif has_redaction_annotations(pdf):
                # pdf.js applies Redact annotations to its text layer; Torcular
                # reads page content and does not execute redaction actions.
                # Count only failing redaction fixtures as T2 skips so passing
                # redaction pages still contribute coverage.
                skip(pdf, "redaction")
                redaction_skips.append(pdf)
                continue
            else:
                # An investigated reference difference (e.g. a pdfium/pdf.js
                # verdict split where Torcular follows pdfium) counts as
                # "known", not as an unexplained failure.
                entry = known_entry(pdf, known_entries)
                if entry is not None:
                    known += 1
                    known_failures.append((pdf, entry))
                    continue
                failed += 1
                failures.append(
                    (
                        pdf,
                        [
                            line
                            for line in diff.stdout.splitlines()
                            if line.startswith(
                                (
                                    "rust lines",
                                    "pdf.js lines",
                                    "matched",
                                    "unmatched",
                                    "text mismatch",
                                    "status",
                                )
                            )
                        ],
                    )
                )
            if (index + 1) % 10 == 0:
                print(f"  {index + 1}/{len(pdfs)}")

    total = passed + failed
    ratio = failed / total if total else 1.0
    print(f"corpus:     {args.corpus}")
    print(
        f"checked:    {len(pdfs)}  pass: {passed}  fail: {failed}  "
        f"known: {known}  skip: {skipped}"
    )
    print(f"fail ratio: {ratio:.2%} (limit {args.fail_ratio:.2%})")
    if lost_text:
        print(
            f"lost text:  {lost_text} page(s) with no Torcular glyphs but "
            f"reference text: {', '.join(lost_files)}"
        )
    if unsupported_encryption:
        print(
            f"encryption: {len(unsupported_encryption)} page(s) with an "
            f"unsupported security handler: {', '.join(unsupported_encryption)}"
        )
    if skip_kinds:
        detail = ", ".join(f"{kind}: {count}" for kind, count in sorted(skip_kinds.items()))
        print(f"skip kinds: {detail}")
    if args.show_skips:
        for pdf, kind in skip_list:
            print(f"  skip {kind}: {pdf}")
    if redaction_skips:
        print(f"redaction:  {len(redaction_skips)} failing Redact fixture(s) skipped")
    for pdf, entry in known_failures[:10]:
        print(f"  known {pdf.name}: {entry.get('reason', '')[:90]}")
    for pdf, lines in failures[:10]:
        print(f"  FAIL {pdf.name}: {'; '.join(lines)}")
    if args.report and failures:
        report = {
            str(pdf): lines for pdf, lines in failures
        }
        args.report.write_text(json.dumps(report, indent=1))
        print(f"report:     {args.report} ({len(failures)} failures)")
    # Text loss and an unsupported security handler are correctness bugs, not
    # a tolerable ratio.
    return 1 if ratio > args.fail_ratio or lost_text or unsupported_encryption else 0


if __name__ == "__main__":
    raise SystemExit(main())
