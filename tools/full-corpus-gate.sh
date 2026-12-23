#!/usr/bin/env bash
# Full corpus gates over the pinned reference corpora.
#
# Encrypted PDFs are deliberately NOT skipped: every symmetric security
# handler is supported, so an "unsupported security handler" is an engine bug
# and must fail the gate.  PDFs that need a user password are the only
# encryption skip (the password is not in the corpus).
#
#   tools/full-corpus-gate.sh                 # uses ../refs/.../corpus
#   tools/full-corpus-gate.sh --quick         # small spot-check (fast)
#   CORPUS=/path tools/full-corpus-gate.sh
#
# The reference trees are pinned by refs.lock:
#   tools/refresh-refs.sh engines/pdfium engines/pdf.js
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CORPUS="${CORPUS:-$ROOT/../refs/engines/pdfium/testing/corpus}"
QUICK=0
case "${1:-}" in
    --quick|-q) QUICK=1 ;;
esac
LIMIT_ITEMS="${LIMIT_ITEMS:-836}"
LIMIT_TEXT="${LIMIT_TEXT:-1000}"
LIMIT_RASTER="${LIMIT_RASTER:-100000}"
if [[ $QUICK -eq 1 ]]; then
    LIMIT_ITEMS="${QUICK_LIMIT_ITEMS:-60}"
    LIMIT_TEXT="${QUICK_LIMIT_TEXT:-60}"
    LIMIT_RASTER="${QUICK_LIMIT_RASTER:-30}"
    echo "full-corpus-gate: quick mode (items=$LIMIT_ITEMS text=$LIMIT_TEXT raster=$LIMIT_RASTER)"
fi
cd "$ROOT"
if [[ ! -d "$CORPUS" ]]; then
    echo "full-corpus-gate: no corpus at $CORPUS - fetch it with" >&2
    echo "  tools/refresh-refs.sh engines/pdfium engines/pdf.js" >&2
    exit 0
fi
if [[ ! -x target/release/torcular ]]; then
    cargo build --release -p torcular-cli || exit 1
fi
status=0
echo "== T2 text semantics (C2, encrypted included)"
python3 tools/text-corpus.py --corpus "$CORPUS" --limit "$LIMIT_TEXT" || status=1
echo "== item corpus (C2, encrypted included)"
python3 tools/layout-items-corpus.py --corpus "$CORPUS" --limit "$LIMIT_ITEMS" \
    --jobs 4 --out /tmp/items-gate.json || status=1
echo "== raster gate"
tools/with-memory-limit.sh tools/golden-corpus.py --corpus "$CORPUS" \
    --limit "$LIMIT_RASTER" || status=1
exit $status
