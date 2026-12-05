#!/usr/bin/env python3
"""Audit open and partial TODO bullets against the render-gap closure.

`docs/notes/TODO.md` uses `- [ ]` for open work and `- [~]` for explicitly
deferred/partial work.  Both are audited: a renderer task must not hide behind
a partial marker, a nested bullet or an indented continuation line.

A bullet is accepted only when it carries an explicit classification marker
(translation, host/UI, scripting, decryption, parsing, performance or the
reader text layer).  Anything unclassified fails the audit.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

TODO = Path(__file__).resolve().parent.parent / "docs/notes/TODO.md"

CATEGORIES = {
    "translation": ("M4 剩余切片（翻译", "翻译保真", "翻译层消费"),
    "host-ui": ("host/UI", "app/UI", "产品级后续（非渲染）", "编辑/UI"),
    "scripting": ("Acrobat 对象模型", "动态 XFA", "validate 值回写"),
    "signatures": ("签名的密码学验证", "签名信任策略", "证书链信任", "撤销与时间戳", "签名验证"),
    "decryption": ("encryption", "加密缺口", "PubSec"),
    "parsing": ("parser", "writer", "T7 hash", "Dictionary::get"),
    "performance": ("ICC 每变换", "form 资源", "加密多页 text"),
    "text-layer": ("item 级 mixed-bidi", "完整 UAX#9", "竖排/横排混合",
                   "双栏行合并", "文本层"),
}

# Top-level and nested list items, with ` ` (open), `~` (partial) or `x`
# (done) markers.
BULLET = re.compile(r"^\s*- \[( |~|x)\]\s+(.*)$")


def parse_bullets(text: str) -> list[tuple[str, str]]:
    """Return (marker, text) pairs, joining indented continuation lines."""
    bullets: list[list[str]] = []
    current: list[str] | None = None
    for line in text.splitlines():
        match = BULLET.match(line)
        if match:
            current = [match.group(1), match.group(2).strip()]
            bullets.append(current)
            continue
        if not line.strip():
            current = None
            continue
        if current is not None and (line.startswith(" ") or line.startswith("\t")):
            current[1] += " " + line.strip()
            continue
        # Prose, headings and other non-list lines end the current item.
        current = None
    return [(marker, text) for marker, text in bullets if marker]


def classify(bullet: str) -> str | None:
    for category, markers in CATEGORIES.items():
        if any(marker in bullet for marker in markers):
            return category
    return None


def audit(label: str, bullets: list[str], failures: list[tuple[str, str]]) -> None:
    counts: dict[str, int] = {}
    missing: list[str] = []
    for bullet in bullets:
        category = classify(bullet)
        if category is None:
            missing.append(bullet)
            continue
        counts[category] = counts.get(category, 0) + 1
    failures.extend((label, bullet) for bullet in missing)
    print(f"{label} bullets: {len(bullets)}; "
          f"{'all classified non-raster' if not missing else 'classification failed'}")
    for category in sorted(counts):
        print(f"  {category}: {counts[category]}")


def main() -> int:
    parsed = parse_bullets(TODO.read_text(encoding="utf-8"))
    open_bullets = [text for marker, text in parsed if marker == " "]
    partial_bullets = [text for marker, text in parsed if marker == "~"]

    failures: list[tuple[str, str]] = []
    audit("open", open_bullets, failures)
    audit("partial", partial_bullets, failures)

    if failures:
        print("Unclassified bullets:")
        for label, bullet in failures:
            print(f"  [{label}] {bullet}")
        return 1

    print("render-related open bullets: 0")
    print("render-related partial bullets: 0")
    return 0


if __name__ == "__main__":
    sys.exit(main())
