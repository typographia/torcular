#!/usr/bin/env bash
# Build tools/oracle/pdfium-wasi-dump.wasm from the pinned fork's WASI build.
#
# The prebuilt native oracle is upstream pdfium and cannot judge /RC; the
# fork's out/wasi/obj/libpdfium.a contains the EmbedPDF rich-text patch.
# The WASI SDK is a build-time download, not a repository dependency:
#
#   ~/.cache/torcular/wasi-sdk/wasi-sdk-30.0-x86_64-linux
#
# Set TORCULAR_WASI_SDK to point elsewhere.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
PDFIUM=${TORCULAR_PDFIUM_SRC:-$ROOT/../refs/engines/pdfium}
SDK=${TORCULAR_WASI_SDK:-$HOME/.cache/torcular/wasi-sdk/wasi-sdk-30.0-x86_64-linux}
SYSROOT=$SDK/share/wasi-sysroot
LIB=$PDFIUM/out/wasi/obj/libpdfium.a

if [ ! -f "$LIB" ]; then
    echo "missing $LIB (build the fork's out/wasi target first)" >&2
    exit 1
fi
if [ ! -x "$SDK/bin/wasm32-wasi-clang" ]; then
    echo "missing WASI SDK at $SDK" >&2
    echo "download it with: tools/oracle/fetch-wasi-sdk.sh" >&2
    exit 1
fi

OBJ=$ROOT/tools/oracle/pdfium-wasi-dump.o
OUT=$ROOT/tools/oracle/pdfium-wasi-dump.wasm
LIBS=$(find "$PDFIUM/out/wasi/obj" -name '*.a' | tr '\n' ' ')
FLAGS=(
    --sysroot="$SYSROOT"
    -fvisibility=default
    -D_WASI_EMULATED_MMAN
    -D_WASI_EMULATED_SIGNAL
    -mllvm -wasm-enable-sjlj
    -mllvm -wasm-use-legacy-eh=false
)

"$SDK/bin/wasm32-wasi-clang" "${FLAGS[@]}" -O2 \
    -I"$PDFIUM" -I"$PDFIUM/public" -I"$PDFIUM/third_party/freetype/src/include" \
    -c "$ROOT/tools/oracle/pdfium-wasi-dump.c" -o "$OBJ"

"$SDK/bin/wasm32-wasi-clang++" "${FLAGS[@]}" -O2 \
    "$OBJ" $LIBS -lsetjmp -lwasi-emulated-mman -lwasi-emulated-signal \
    -o "$OUT"

echo "built $OUT"
