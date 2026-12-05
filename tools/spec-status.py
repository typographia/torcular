#!/usr/bin/env python3
"""Summarise the extracted parity specs.

    tools/spec-status.py            Markdown status tables for the six
                                    subsystem specs
    tools/spec-status.py --json     machine-readable inventory
    tools/spec-status.py --strict   exit 1 when a rule in those files has no
                                    implemented/partial/missing/violated marker

The six files are the 2026-11-08 extraction from pdfium/pdf.js.  A rule's
status is the first marker comment inside the rule block; `gap F1` names the
entry in docs/notes/spec-extraction.md.
"""

import argparse
import json
import re
import sys
from pathlib import Path

SPEC_DIR = Path(__file__).resolve().parent.parent / "spec"
FILES = [
    ("fonts.allium", "Fonts and text decoding"),
    ("content.allium", "Content-stream interpretation"),
    ("raster.allium", "Rasterisation and images"),
    ("forms.allium", "AcroForm, scripts and XFA"),
    ("document.allium", "Document model and structure"),
    ("parser-security.allium", "Parser, security and writer"),
]
STATUSES = ("implemented", "partial", "missing", "violated")


def parse(path):
    text = path.read_text(encoding="utf-8")
    rules = []
    for block in re.split(r"(?=^rule )", text, flags=re.M):
        match = re.match(r"rule (\w+) \{", block)
        if not match:
            continue
        status = "unmarked"
        for candidate in STATUSES:
            if "-- [" + candidate + "]" in block:
                status = candidate
                break
        gap = re.search(r"gap ([A-Z]\d+)", block)
        rules.append(
            {
                "name": match.group(1),
                "status": status,
                "gap": gap.group(1) if gap else None,
            }
        )
    return rules


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args()

    inventory = {}
    totals = {status: 0 for status in STATUSES}
    unmarked = []
    for filename, title in FILES:
        rules = parse(SPEC_DIR / filename)
        inventory[filename] = {"title": title, "rules": rules}
        for rule in rules:
            if rule["status"] == "unmarked":
                unmarked.append(f"{filename}:{rule['name']}")
            else:
                totals[rule["status"]] += 1

    if args.json:
        print(json.dumps({"files": inventory, "totals": totals}, indent=2))
    else:
        for filename, entry in inventory.items():
            print(f"### {filename} ({len(entry['rules'])} rules)\n")
            print("| Rule | Status | Gap |")
            print("|---|---|---|")
            for rule in entry["rules"]:
                gap = "closed" if rule["status"] == "implemented" else (rule["gap"] or "-")
                print(f"| `{rule['name']}` | {rule['status']} | {gap} |")
            print()
        print(
            "Totals: "
            + ", ".join(f"{status} {totals[status]}" for status in STATUSES)
            + f", unmarked {len(unmarked)}"
        )

    if args.strict and unmarked:
        print("rules without a status marker:", file=sys.stderr)
        for item in unmarked:
            print("  " + item, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
