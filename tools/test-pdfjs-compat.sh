#!/usr/bin/env bash
# Build the wasm bundle if needed, then run the pdf.js-compatibility oracle.
#
#   tools/test-pdfjs-compat.sh [--skip-build] [--out DIR] [--fixtures DIR]
set -euo pipefail
cd "$(dirname "$0")/.."

skip_build=0
args=()
for arg in "$@"; do
    if [ "$arg" = "--skip-build" ]; then
        skip_build=1
    else
        args+=("$arg")
    fi
done

examples=crates/torcular-web/examples
if [ "$skip_build" = 0 ]; then
    tools/check-wasm.sh --bundle >/dev/null
    rm -rf "$examples/pkg"
    cp -r target/wasm-bindgen-check "$examples/pkg"
fi
if [ ! -s "$examples/pkg/torcular_web.js" ] || [ ! -s "$examples/pkg/torcular_web_bg.wasm" ]; then
    echo "test-pdfjs-compat: missing $examples/pkg; run without --skip-build" >&2
    exit 2
fi
node tools/pdfjs-compat-check.mjs "${args[@]}"
