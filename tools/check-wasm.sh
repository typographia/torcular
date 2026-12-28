#!/usr/bin/env bash
# Check the wasm core and the browser adapter without opening a browser.
#
#   tools/check-wasm.sh            cargo check for wasm32-unknown-unknown
#   tools/check-wasm.sh --bundle   also build release wasm and run wasm-bindgen
#
# The bundle mode requires wasm-bindgen on PATH at the version pinned in
# Cargo.lock.  It writes to target/wasm-bindgen-check/ and does not ship it.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo check -p torcular-web --target wasm32-unknown-unknown

if [ "${1:-}" = "--bundle" ]; then
    # `wasm-size` inherits release (LTO, strip, panic=abort) with opt-level z.
    # It produces the shipped browser bundle; --release stays for benchmarks.
    cargo build -p torcular-web --target wasm32-unknown-unknown --profile wasm-size
    out=target/wasm-bindgen-check
    rm -rf "$out"
    wasm-bindgen --target web --keep-lld-exports --out-dir "$out" \
        target/wasm32-unknown-unknown/wasm-size/torcular_web.wasm
    test -s "$out/torcular_web.js"
    test -s "$out/torcular_web_bg.wasm"
    # wasm-bindgen leaves the module at cargo's release size; -Oz removes
    # unused helpers and shrinks the browser download.  Exports are preserved,
    # so the generated JS keeps working.
    #
    # The workspace builds wasm with +simd128 (see .cargo/config.toml), and
    # `strip = true` removes the target_features custom section, so binaryen
    # cannot infer the module's features.  Enable the ones the wasm core
    # actually emits; otherwise validation fails on v128/bulk-memory ops.
    if command -v wasm-opt >/dev/null 2>&1; then
        level=${TORCULAR_WASM_OPT_LEVEL:--Oz}
        wasm-opt \
            --enable-simd \
            --enable-bulk-memory \
            --enable-nontrapping-float-to-int \
            --enable-mutable-globals \
            --enable-sign-ext \
            --enable-multivalue \
            --enable-reference-types \
            "$level" --converge "$out/torcular_web_bg.wasm" -o "$out/torcular_web_bg.wasm.opt"
        mv "$out/torcular_web_bg.wasm.opt" "$out/torcular_web_bg.wasm"
        echo "wasm-opt ($level --converge): $(du -h "$out/torcular_web_bg.wasm" | cut -f1)"
    fi
    bytes=$(stat -c '%s' "$out/torcular_web_bg.wasm")
    budget=${TORCULAR_WASM_MAX_BYTES:-17000000}
    echo "wasm bundle: $out (${bytes} bytes, budget ${budget})"
    if [ "$bytes" -gt "$budget" ]; then
        echo "wasm bundle exceeds size budget: ${bytes} > ${budget} bytes" >&2
        echo "reduce features/code or raise TORCULAR_WASM_MAX_BYTES deliberately" >&2
        exit 1
    fi
fi
