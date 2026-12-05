#!/usr/bin/env bash
# Corpus sweep for the translation write-back pipeline: runs
# `torcular translate-dual` with the saturation mock + the verify gate
# over every PDF given (files or directories; directories are scanned
# one level deep), then summarises PASS / FAIL / ERROR per document.
#
# Usage:
#   translate-sweep.sh OUT_DIR PDF_OR_DIR...
# Env:
#   TORCULAR  binary path            (default: repo target/release/torcular)
#   FONT      output font path       (default: bundled Noto Serif SC)
#   MOCK      translation mock       (default: shift)
#   TIMEOUT   per-document seconds   (default: 300)
#
# Resume semantics: a document whose log already exists in OUT_DIR is
# skipped, so an interrupted sweep continues where it stopped.  The
# per-document artifacts (dual PDF, verify report, log) stay in OUT_DIR.
set -u
OUT=${1:?usage: translate-sweep.sh OUT_DIR PDF_OR_DIR...}
shift
REPO=$(cd "$(dirname "$0")/.." && pwd)
TORCULAR=${TORCULAR:-$REPO/target/release/torcular}
FONT=${FONT:-$REPO/crates/torcular-content/data/fonts/NotoSerifCJKsc-Regular.otf}
MOCK=${MOCK:-shift}
TIMEOUT=${TIMEOUT:-300}
mkdir -p "$OUT"
pass=0; fail=0; err=0; failed=""

run_one() {
  local f=$1
  local name
  name=$(basename "$f" .pdf | tr ' /' '__')
  if [ -s "$OUT/$name.log" ]; then
    return    # resume: already swept
  fi
  timeout "$TIMEOUT" "$TORCULAR" translate-dual "$f" "$OUT/$name-dual.pdf" \
    --font "$FONT" --mock "$MOCK" --verify --report "$OUT/$name-report.json" \
    > "$OUT/$name.log" 2>&1
  local rc=$?
  local vline
  vline=$(grep -o "verify:.*" "$OUT/$name.log" | head -1)
  if [ "$rc" -eq 124 ]; then
    echo "TIMEOUT  $f"
    err=$((err+1)); failed="$failed $name"
  elif [ -z "$vline" ]; then
    echo "ERROR    $f ($(tail -1 "$OUT/$name.log" | head -c 100))"
    err=$((err+1)); failed="$failed $name"
  elif echo "$vline" | grep -q PASS; then
    echo "PASS     $name"
    pass=$((pass+1))
  else
    echo "FAIL     $name :: $vline"
    fail=$((fail+1)); failed="$failed $name"
  fi
}

for arg in "$@"; do
  if [ -d "$arg" ]; then
    while IFS= read -r f; do
      run_one "$f"
    done < <(find "$arg" -maxdepth 1 -name '*.pdf' | sort)
  elif [ -f "$arg" ]; then
    run_one "$arg"
  fi
done

echo "== pass=$pass fail=$fail err=$err"
[ -n "$failed" ] && echo "== failed:$failed"
exit 0
