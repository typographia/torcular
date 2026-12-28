#!/usr/bin/env bash
# Edit feature acceptance gate (ARCH-TODO A13 / T13).
#
# Covers: default build without `edit` (no edit commands), feature test
# matrices, preflight fixture oracle, optimize compaction/no-growth and
# render-byte parity, and pdfium rendering tolerance for writer-generated
# annotation appearances (MAE <= 0.001 when tools/oracle/pdfium-dump exists).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "== edit: write / engine / web / cli tests"
cargo test -p torcular-write --features edit --quiet --lib
cargo test -p torcular-engine --features edit --quiet --lib
cargo test -p torcular-web --features edit --quiet --lib
cargo test -p torcular-cli --features edit --quiet \
  --test preflight_optimize --test protect --test sanitize --test flatten \
  --test annotate --test annotate_ext --test pages --test pages_edit --test signatures \
  --test outline --test attachments --test forms_edit --test js_edit

echo "== edit: default build hides edit commands"
cargo build -p torcular-cli --quiet
BIN="$ROOT/target/debug/torcular"
for command in annotate pages redact preflight optimize protect sanitize flatten; do
  set +e
  output="$("$BIN" "$command" /nonexistent-edit-gate.pdf 2>&1)"
  status=$?
  set -e
  if [ "$status" -ne 2 ] || ! grep -q 'built without `edit` feature' <<<"$output"; then
    echo "edit-gates: default build exposed $command (status $status): $output" >&2
    exit 1
  fi
done
set +e
output="$("$BIN" signatures /nonexistent-edit-gate.pdf --sign key.pem 2>&1)"
status=$?
set -e
if [ "$status" -ne 2 ] || ! grep -q 'built without `edit` feature' <<<"$output"; then
  echo "edit-gates: default build exposed signatures --sign (status $status): $output" >&2
  exit 1
fi
set +e
output="$("$BIN" attachments /nonexistent-edit-gate.pdf --add x --file y --out z 2>&1)"
status=$?
set -e
if [ "$status" -ne 2 ] || ! grep -q 'built without `edit` feature' <<<"$output"; then
  echo "edit-gates: default build exposed attachments --add (status $status): $output" >&2
  exit 1
fi
set +e
output="$("$BIN" forms /nonexistent-edit-gate.pdf --edit spec.json --out out.pdf 2>&1)"
status=$?
set -e
if [ "$status" -ne 2 ] || ! grep -q 'built without `edit` feature' <<<"$output"; then
  echo "edit-gates: default build exposed forms --edit (status $status): $output" >&2
  exit 1
fi
set +e
output="$("$BIN" js /nonexistent-edit-gate.pdf --set-script init --script x --out out.pdf 2>&1)"
status=$?
set -e
if [ "$status" -ne 2 ] || ! grep -q 'built without `edit` feature' <<<"$output"; then
  echo "edit-gates: default build exposed js edit flags (status $status): $output" >&2
  exit 1
fi

if [ -x "$ROOT/tools/oracle/pdfium-dump" ] && command -v python3 >/dev/null 2>&1; then
  echo "== edit: annotation appearance parity vs pdfium (MAE <= 0.001)"
  cargo build -p torcular-cli --features edit --quiet
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/torcular-edit-gate.XXXXXX")"
  trap 'rm -rf "$WORK"' EXIT
  python3 - "$WORK" <<'PY'
import json, sys
from pathlib import Path
work = Path(sys.argv[1])
objects = []
def add(body):
    objects.append(body)
    return len(objects)
content = add(b"<< /Length 44 >>\nstream\nq 0.9 0.9 0.9 rg 50 50 500 100 re f Q\nendstream")
page = add(f"<< /Type /Page /Parent 4 0 R /MediaBox [0 0 612 792] /Contents {content} 0 R /Resources << >> >>".encode())
pages = add(f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>".encode())
catalog = add(f"<< /Type /Catalog /Pages {pages} 0 R >>".encode())
out = b"%PDF-1.7\n"
offsets = [0]
for number, body in enumerate(objects, 1):
    offsets.append(len(out))
    out += f"{number} 0 obj\n".encode() + body + b"\nendobj\n"
xref = len(out)
out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
for offset in offsets[1:]:
    out += f"{offset:010d} 00000 n \n".encode()
out += f"trailer\n<< /Size {len(objects) + 1} /Root {catalog} 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
(work / "base.pdf").write_bytes(out)
spec = {"annotations": [
    {"type": "highlight", "page": 1, "rects": [[72, 600, 272, 618]], "color": [1, 1, 0], "opacity": 0.4},
    {"type": "square", "page": 1, "rect": [72, 500, 272, 580], "color": [1, 0, 0], "opacity": 0.5, "width": 2},
    {"type": "ink", "page": 1, "rect": [72, 400, 222, 460],
     "strokes": [[[72, 400], [120, 460], [200, 420]]], "color": [0, 0, 1], "width": 2, "opacity": 0.8},
    {"type": "textstamp", "page": 1, "rect": [72, 300, 272, 360], "text": "DRAFT",
     "color": [0, 1, 0], "name": "Draft", "width": 2, "opacity": 1},
]}
(work / "spec.json").write_text(json.dumps(spec))
PY
  "$BIN" annotate "$WORK/base.pdf" --json "$WORK/spec.json" --out "$WORK/annotated.pdf" >/dev/null
  "$BIN" render "$WORK/annotated.pdf" 1 --out "$WORK/ours.png" --dpi 72 >/dev/null
  "$ROOT/tools/oracle/pdfium-dump" --ppm "$WORK/theirs.ppm" --dpi 72 "$WORK/annotated.pdf" 1 >/dev/null
  python3 "$ROOT/tools/pixel-diff.py" --rust "$WORK/ours.png" --oracle "$WORK/theirs.ppm" --max-mae 0.001
else
  echo "== edit: annotation appearance parity skipped (pdfium-dump unavailable)"
fi

echo "== edit-gates: OK"
