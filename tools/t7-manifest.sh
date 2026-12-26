#!/usr/bin/env bash
# Build the canonical node-target wasm module and run the T7 hash manifest
# tool.  Usage is the same as tools/t7-manifest.mjs; `--bindings DIR` reuses
# an existing bindings directory instead of building target/wasm-bench-node.
#
#   tools/t7-manifest.sh --out manifest.json file.pdf ...
#   tools/t7-manifest.sh --check manifest.json file.pdf ...
#   TORCULAR_T7_BINDINGS=target/wasm-bench-node tools/t7-manifest.sh --check ...
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

bindings=${TORCULAR_T7_BINDINGS:-$root/target/wasm-bench-node}
for arg in "$@"; do
    case "$arg" in
        --bindings|--bindings=*)
            exec node tools/t7-manifest.mjs "$@"
            ;;
    esac
done

if [ ! -s "$bindings/torcular_web.js" ] || [ ! -s "$bindings/torcular_web_bg.wasm" ]; then
    echo "t7-manifest: building canonical wasm32 release module" >&2
    cargo build -p torcular-web --target wasm32-unknown-unknown --release
    lock_version=$(sed -n '/^name = "wasm-bindgen"$/,/^version = /p' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p' | head -1)
    bindgen_version=$(wasm-bindgen --version | awk '{print $2}')
    if [ -n "$lock_version" ] && [ "$lock_version" != "$bindgen_version" ]; then
        echo "t7-manifest: wasm-bindgen $bindgen_version does not match the lock ($lock_version)" >&2
        echo "  cargo install -f wasm-bindgen-cli --version $lock_version --locked" >&2
        exit 2
    fi
    rm -rf "$bindings"
    wasm-bindgen --target nodejs --keep-lld-exports --out-dir "$bindings" \
        target/wasm32-unknown-unknown/release/torcular_web.wasm
fi

node tools/t7-manifest.mjs --bindings "$bindings" "$@"
