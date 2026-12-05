#!/usr/bin/env python3
"""Static file server with HTTP Range support and per-file byte stats.

    tools/range-server.py [port] [--root DIR] [--pdf PATH]

Used by the sparse-loading check: `--pdf` exposes one file as `/test.pdf`
without copying it into the served tree.  `/__stats` returns how many bytes of
`/test.pdf` were actually sent and every requested range, so a test can prove
that a lazy ranged open does not download the whole file.

Only GET/HEAD are implemented; this is a test tool, not a production server.
"""

import argparse
import json
import os
import re
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

RANGE = re.compile(r"^bytes=(\d*)-(\d*)$")
STATE_LOCK = threading.Lock()
STATS = {"requests": 0, "bytes": 0, "ranges": [], "statuses": []}
CONFIG = {"root": ".", "pdf": None}


def reset_stats():
    with STATE_LOCK:
        STATS.update({"requests": 0, "bytes": 0, "ranges": [], "statuses": []})


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, format, *args):  # noqa: A002 - stdlib signature
        pass

    def _resolve(self):
        path = self.path.split("?", 1)[0]
        if path == "/test.pdf":
            return CONFIG["pdf"]
        if path == "/":
            path = "/index.html"
        return os.path.join(CONFIG["root"], path.lstrip("/"))

    def _send_file(self, with_body):
        if self.path.startswith("/__stats"):
            body = json.dumps(STATS).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if with_body:
                self.wfile.write(body)
            return
        if self.path.startswith("/__reset"):
            reset_stats()
            self.send_response(204)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return

        path = self._resolve()
        if not path or not os.path.isfile(path):
            self.send_error(404, "not found")
            return
        size = os.path.getsize(path)
        is_pdf = path == CONFIG["pdf"]
        start, end, status = 0, size - 1, 200
        header = self.headers.get("Range")
        match = RANGE.match(header) if header else None
        if match and size > 0:
            first, last = match.groups()
            if first:
                start = int(first)
                end = int(last) if last else size - 1
            else:
                start = max(0, size - int(last))
            end = min(end, size - 1)
            if start > end or start >= size:
                self.send_response(416)
                self.send_header("Content-Range", f"bytes */{size}")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            status = 206

        self.send_response(status)
        self.send_header("Content-Type", "application/pdf" if is_pdf else _mime(path))
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(end - start + 1))
        if status == 206:
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.end_headers()
        if not with_body or size == 0:
            return
        sent = 0
        with open(path, "rb") as handle:
            handle.seek(start)
            remaining = end - start + 1
            while remaining > 0:
                chunk = handle.read(min(1 << 20, remaining))
                if not chunk:
                    break
                try:
                    self.wfile.write(chunk)
                except (BrokenPipeError, ConnectionResetError):
                    break
                sent += len(chunk)
                remaining -= len(chunk)
        if is_pdf:
            with STATE_LOCK:
                STATS["requests"] += 1
                STATS["bytes"] += sent
                STATS["ranges"].append([start, end])
                STATS["statuses"].append(status)

    def do_HEAD(self):
        self._send_file(False)

    def do_GET(self):
        self._send_file(True)


def _mime(path):
    if path.endswith(".wasm"):
        return "application/wasm"
    if path.endswith(".js"):
        return "text/javascript"
    if path.endswith(".html"):
        return "text/html"
    if path.endswith(".css"):
        return "text/css"
    return "application/octet-stream"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("port", nargs="?", type=int, default=8001)
    parser.add_argument("--root", default="crates/torcular-web/examples")
    parser.add_argument("--pdf", default=None)
    args = parser.parse_args()
    CONFIG["root"] = os.path.abspath(args.root)
    CONFIG["pdf"] = os.path.abspath(args.pdf) if args.pdf else None
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(
        f"range server on http://127.0.0.1:{args.port}/ "
        f"(root {CONFIG['root']}, pdf {CONFIG['pdf']})",
        flush=True,
    )
    server.serve_forever()


if __name__ == "__main__":
    main()
