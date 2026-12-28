#!/usr/bin/env python3
"""Redact common PDF metadata string values in place without changing length.

Same-length replacement keeps xref offsets, stream lengths and structural bytes
intact so the scrubbed artifact exercises the same parser/raster paths.
"""
from __future__ import annotations

import sys
from pathlib import Path

KEYS = (
    b"/Title",
    b"/Author",
    b"/Subject",
    b"/Keywords",
    b"/Creator",
    b"/Producer",
    b"/CreationDate",
    b"/ModDate",
    b"/Trapped",
)
DELIMITERS = b" \t\r\n<["


def _literal_end(data: bytes, start: int) -> int | None:
    depth = 1
    index = start + 1
    while index < len(data):
        byte = data[index]
        if byte == 0x5C:
            index += 2
            continue
        if byte == 0x28:
            depth += 1
        elif byte == 0x29:
            depth -= 1
            if depth == 0:
                return index
        index += 1
    return None


def _hex_end(data: bytes, start: int) -> int | None:
    end = data.find(b">", start + 1)
    if end == -1:
        return None
    for byte in data[start + 1 : end]:
        if byte not in b"0123456789abcdefABCDEF \t\r\n":
            return None
    return end


def _blank_literal(data: bytes, start: int, end: int) -> bytes:
    out = bytearray(data)
    index = start + 1
    while index < end:
        if out[index] == 0x5C and index + 1 < end:
            out[index + 1] = ord("x")
            index += 2
        else:
            out[index] = ord("x")
            index += 1
    return bytes(out)


def _blank_hex(data: bytes, start: int, end: int) -> bytes:
    out = bytearray(data)
    for index in range(start + 1, end):
        if out[index] not in b" \t\r\n":
            out[index] = ord("0")
    return bytes(out)


def scrub(data: bytes) -> tuple[bytes, int]:
    count = 0
    for key in KEYS:
        position = 0
        while True:
            found = data.find(key, position)
            if found == -1:
                break
            after = found + len(key)
            if found > 0 and data[found - 1] not in DELIMITERS:
                position = after
                continue
            while after < len(data) and data[after] in b" \t\r\n":
                after += 1
            if after < len(data) and data[after] == 0x28:
                end = _literal_end(data, after)
                if end is not None:
                    data = _blank_literal(data, after, end)
                    count += 1
                    position = end + 1
                    continue
            if after < len(data) and data[after] == 0x3C:
                end = _hex_end(data, after)
                if end is not None:
                    data = _blank_hex(data, after, end)
                    count += 1
                    position = end + 1
                    continue
            position = after
    return data, count


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(f"usage: {argv[0]} INPUT OUTPUT", file=sys.stderr)
        return 2
    source = Path(argv[1]).read_bytes()
    scrubbed, count = scrub(source)
    if len(scrubbed) != len(source):
        print("internal error: scrubber changed file length", file=sys.stderr)
        return 1
    Path(argv[2]).write_bytes(scrubbed)
    print(f"scrubbed {count} metadata string(s); length preserved ({len(source)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
