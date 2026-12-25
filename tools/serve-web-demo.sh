#!/usr/bin/env bash
# Bundle the wasm core and serve the tile-rendering demo.
#
#   tools/serve-web-demo.sh [port]
#
# Builds the release wasm, copies the wasm-bindgen output next to
# crates/torcular-web/examples/, and serves the demo on
# http://127.0.0.1:<port>/ — open it, pick a PDF, and the worker renders it
# tile by tile on an OffscreenCanvas.
set -euo pipefail
cd "$(dirname "$0")/.."

port=${1:-8000}
examples=crates/torcular-web/examples

tools/check-wasm.sh --bundle >/dev/null
rm -rf "$examples/pkg"
cp -r target/wasm-bindgen-check "$examples/pkg"
# The side-by-side compare page loads the pinned pdfjs-dist ESM build from
# tools/oracle/node_modules; expose it inside the served examples directory.
pdfjs_dist="$PWD/tools/oracle/node_modules/pdfjs-dist"
if [ -f "$pdfjs_dist/build/pdf.mjs" ]; then
    ln -sfn "../../../tools/oracle/node_modules/pdfjs-dist" "$examples/pdfjs"
else
    rm -f "$examples/pdfjs"
    echo "warning: tools/oracle/node_modules/pdfjs-dist is missing; compare.html needs 'cd tools/oracle && npm ci'" >&2
fi
echo "serving $examples on http://127.0.0.1:$port/ (Ctrl-C to stop)"
echo "  viewer:  http://127.0.0.1:$port/viewer.html"
echo "  compare: http://127.0.0.1:$port/compare.html"
exec python3 -m http.server "$port" --bind 127.0.0.1 -d "$examples"
