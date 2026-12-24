#!/usr/bin/env bash
# Full corpus gates over the pinned reference corpora.
#
# Encrypted PDFs are deliberately NOT skipped: every symmetric security
# handler is supported, so an "unsupported security handler" is an engine bug
# and must fail the gate.  PDFs that need a user password remain skips.
#
# Adobe.PubSec fixtures use a recipient key from TORCULAR_PUBSEC_KEY (a PEM
# certificate + RSA private key) when set, otherwise the checked-in fixture
# key is tried.  A fixture that still needs a key is classified as
# `encryption-key-required` and skipped only when the reference readers also
# cannot open it without that key; it is never treated as a text/render
# failure.  Symmetric encryption failures stay failures.
#
#   tools/full-corpus-gate.sh                 # uses ../refs/.../corpus
#   tools/full-corpus-gate.sh --quick         # small spot-check (fast)
#   CORPUS=/path tools/full-corpus-gate.sh
#   TORCULAR_PUBSEC_KEY=/path/recipient.pem tools/full-corpus-gate.sh
#
# The reference trees are pinned by refs.lock:
#   tools/refresh-refs.sh engines/pdfium engines/pdf.js
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CORPUS="${CORPUS:-$ROOT/../refs/engines/pdfium/testing/corpus}"
if [[ -z "${TORCULAR_PUBSEC_KEY:-}" ]]; then
    PUBSEC_FIXTURE_KEY="$ROOT/crates/torcular-content/tests/fixtures/pubsec/recipient.pem"
    if [[ -f "$PUBSEC_FIXTURE_KEY" ]]; then
        export TORCULAR_PUBSEC_KEY="$PUBSEC_FIXTURE_KEY"
    fi
fi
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
