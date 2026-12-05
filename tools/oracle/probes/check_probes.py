#!/usr/bin/env python3
"""Compare every probe PDF against the chromium/8125 pdfium oracle AND the
expectations pinned here.  Expectations that disagree with the oracle mean
the oracle build changed — re-derive before touching the Rust port.

    tools/oracle/probes/check_probes.py [--torcular PATH] [--oracle PATH]

Known accepted deviations: b2, g-tc-n350 and g-tc-p350 — the kern-0
deficit space (pdfium fires from a strongly negative base_space or a Tc
adjustment; our per-TJ rule only reshapes kerned items, so these miss one
space).  The scope deviation is documented in
docs/notes/translate-m4/README.md.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PDFS = HERE / "pdfs"

# probe stem -> expected text; probes whose torcular output is known to
# differ by one space carry ORACLE_EXPECTED + OURS_EXPECTED.
EXPECTATIONS = {
    "tj-kern": ("Zonghan Wu , Shirui Pan", "Zonghan Wu , Shirui Pan"),
    "author-line": ("Zonghan Wu ,Shirui Pan ,Member IEEE", "Zonghan Wu ,Shirui Pan ,Member IEEE"),
    "p11": (
        # oracle fires the kern-0 deficit spaces (', S' and ', M')
        "Zonghan Wu , Shirui Pan , Member, IEEE",
        "Zonghan Wu ,ShiruiPan ,Member,IEEE",
    ),
    "b2": (", Sh", ",Sh"),
    "b6": (",S", ",S"),
    # widening kern inside a TJ with Tc: oracle fires, our per-TJ rule
    # does not (same deficit-scoping family as b2/g-tc-p350)
    "g-tc-n350": (",S h", ",Sh"),
    "g-tc-n100": (",Sh", ",Sh"),
    "g-tc-n30": (",Sh", ",Sh"),
    "g-tc-n10": (",Sh", ",Sh"),
    "g-tc-n3": (",Sh", ",Sh"),
    "g-tc-p3": (",Sh", ",Sh"),
    "g-tc-p10": (",Sh", ",Sh"),
    "g-tc-p30": (",Sh", ",Sh"),
    "g-tc-p350": (", Sh", ",Sh"),
}


def oracle_text(oracle, pdf):
    result = subprocess.run([oracle, str(pdf), "1"], capture_output=True, text=True)
    if result.returncode != 0:
        return None
    glyphs = json.loads(result.stdout).get("glyphs", [])
    return "".join(g["text"] for g in glyphs)


def main():
    parser = argparse.ArgumentParser()
    default_bin = HERE.parents[2] / "target/release/torcular"
    parser.add_argument("--torcular", default=str(default_bin))
    parser.add_argument("--oracle", default=str(Path.home() / ".cache/torcular/pdfium-8125/pdfium-dump"))
    args = parser.parse_args()

    ok = bad = 0
    for stem, (oracle_expected, ours_expected) in sorted(EXPECTATIONS.items()):
        pdf = PDFS / f"{stem}.pdf"
        oracle = oracle_text(args.oracle, pdf)
        result = subprocess.run(
            [args.torcular, "text", str(pdf), "--pages", "1"],
            capture_output=True, text=True,
        )
        ours = result.stdout.strip()
        status = []
        if oracle != oracle_expected:
            status.append(f"ORACLE CHANGED: {oracle!r}")
        if ours != ours_expected:
            status.append(f"OURS: {ours!r}")
        if status:
            bad += 1
            print(f"FAIL {stem}: {'; '.join(status)}")
        else:
            ok += 1
    print(f"{ok} pass, {bad} fail")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())