#!/usr/bin/env bash
# Fetch the WASI SDK used to link tools/oracle/pdfium-wasi-dump.wasm.
set -euo pipefail
VERSION=${WASI_SDK_VERSION:-30}
DIR=${TORCULAR_WASI_SDK_DIR:-$HOME/.cache/torcular/wasi-sdk}
ARCHIVE=$DIR/wasi-sdk-$VERSION.tar.gz
URL=https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-$VERSION/wasi-sdk-$VERSION.0-x86_64-linux.tar.gz

mkdir -p "$DIR"
if [ ! -f "$ARCHIVE" ]; then
    curl -fL --retry 3 -o "$ARCHIVE" "$URL"
fi
tar -xzf "$ARCHIVE" -C "$DIR"
echo "wasi-sdk in $DIR/wasi-sdk-$VERSION.0-x86_64-linux"
