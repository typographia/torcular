#!/usr/bin/env bash
# Performance baseline for the weird-silicon neural-shading PDFs.
#
#   tools/bench-weird-silicon.sh [--build]
#
# The fixtures are pinned as misc/weird-silicon in refs.lock.  Set
# TORCULAR_REFS if the reference trees live outside ../refs.  Set
# CASE_TIMEOUT (seconds) to override the per-stage wall-clock cap.
set -euo pipefail
cd "$(dirname "$0")/.."

root=$PWD
refs=${TORCULAR_REFS:-$root/../refs}
bindings=${TORCULAR_BENCH_BINDINGS:-$root/target/wasm-bench-node}
fixtures="$refs/misc/weird-silicon/07-kilo-pdf/dist"
files=("$fixtures/kilo_3d_sdf.pdf" "$fixtures/kilo_siren_image.pdf")
timeout_seconds=${CASE_TIMEOUT:-60}

if [ "${1:-}" = "--build" ] || [ ! -s "$bindings/torcular_web.js" ]; then
    cargo build -p torcular-web --target wasm32-unknown-unknown --release
    rm -rf "$bindings"
    wasm-bindgen --target nodejs --keep-lld-exports --out-dir "$bindings" \
        target/wasm32-unknown-unknown/release/torcular_web.wasm
fi

for file in "${files[@]}"; do
    if [ ! -s "$file" ]; then
        echo "bench-weird-silicon: missing $file" >&2
        echo "  run tools/refresh-refs.sh misc/weird-silicon" >&2
        exit 2
    fi
    echo "=== $(basename "$file") (timeout ${timeout_seconds}s)"
    set +e
    timeout "${timeout_seconds}s" node tools/bench-weird-silicon-case.mjs "$bindings" "$file"
    status=$?
    set -e
    if [ "$status" -eq 124 ]; then
        echo "TIMEOUT stage did not finish within ${timeout_seconds}s"
    elif [ "$status" -ne 0 ]; then
        echo "FAILED rc=$status"
    fi
done
