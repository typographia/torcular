#!/usr/bin/env bash
# Build the node-target wasm module and run tools/bench-wasm.mjs on PDFs.
#
#   tools/bench-wasm.sh file.pdf [file2.pdf ...]
#   tools/bench-wasm.sh --no-simd file.pdf ...      # scalar baseline
#
# Environment:
#   TORCULAR_BENCH_BINDINGS   reuse an existing wasm-bindgen directory
#                             (skip the cargo + wasm-bindgen build)
#   TORCULAR_WASM_OPT_LEVEL   wasm-opt level for the bundle (default -Oz)
#
# The wasm build needs `wasm-bindgen` at the version in Cargo.lock; the
# script checks that and stops with the install command if it drifts.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

simd=1
if [ "${1:-}" = "--no-simd" ]; then
    simd=0
    shift
fi
if [ "$#" -eq 0 ]; then
    echo "usage: tools/bench-wasm.sh [--no-simd] file.pdf [...]" >&2
    exit 2
fi

bindings=${TORCULAR_BENCH_BINDINGS:-$root/target/wasm-bench-node}
if [ -z "${TORCULAR_BENCH_BINDINGS:-}" ]; then
    if [ "$simd" = 1 ]; then
        echo "bench-wasm: building wasm32 with +simd128 (see .cargo/config.toml)" >&2
        cargo build -p torcular-web --target wasm32-unknown-unknown --release
    else
        echo "bench-wasm: building scalar wasm32 (SIMD disabled)" >&2
        RUSTFLAGS="-C target-feature=-simd128" cargo build -p torcular-web --target wasm32-unknown-unknown --release
    fi

    lock_version=$(sed -n '/^name = "wasm-bindgen"$/,/^version = /p' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p' | head -1)
    bindgen_version=$(wasm-bindgen --version | awk '{print $2}')
    if [ -n "$lock_version" ] && [ "$lock_version" != "$bindgen_version" ]; then
        echo "bench-wasm: wasm-bindgen $bindgen_version does not match the lock ($lock_version)" >&2
        echo "  cargo install -f wasm-bindgen-cli --version $lock_version --locked" >&2
        exit 2
    fi

    rm -rf "$bindings"
    wasm-bindgen --target nodejs --keep-lld-exports --out-dir "$bindings" \
        target/wasm32-unknown-unknown/release/torcular_web.wasm
fi

node tools/bench-wasm.mjs "$bindings" "$@"
