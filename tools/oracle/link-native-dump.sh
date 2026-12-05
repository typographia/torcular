#!/usr/bin/env bash
# Link tools/oracle/pdfium-dump-fork against a native build of the pinned
# EmbedPDF pdfium fork (out/native).  See tools/oracle/README.md.
#
#   tools/oracle/link-native-dump.sh [fork-checkout]
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
FORK=${1:-${TORCULAR_FORK_BUILD:-$ROOT/../wt-fork/pdfium}}
OUT=$ROOT/tools/oracle/pdfium-dump-fork
OBJ=$FORK/out/native/obj

if [ ! -f "$OBJ/libembedpdf.a" ]; then
    echo "missing $OBJ/libembedpdf.a (build the fork's native pdfium first)" >&2
    exit 1
fi
LIBS=$(find "$OBJ" -name '*.a' | tr '\n' ' ')
CXX=${CXX:-g++}
LLD=$FORK/third_party/llvm-build/Release+Asserts/bin

"$CXX" -B "$LLD" -fuse-ld=lld -std=c++17 -O2 \
    -I"$FORK" -I"$FORK/public" \
    "$ROOT/tools/oracle/pdfium-dump.cc" \
    -Wl,--start-group $LIBS -Wl,--end-group \
    -lpthread -ldl -lm -lz -o "$OUT"
echo "built $OUT"
