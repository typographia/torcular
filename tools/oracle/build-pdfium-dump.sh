#!/usr/bin/env bash
# Fetch a prebuilt native pdfium and build the character-level dumper.
#
#   tools/oracle/build-pdfium-dump.sh
#
# Override the release with PDFIUM_BINARY_VERSION (default 8125) and the cache
# directory with PDFIUM_NATIVE_DIR.  The binary is written to
# tools/oracle/pdfium-dump and is not tracked by git.
set -euo pipefail

version=${PDFIUM_BINARY_VERSION:-8125}
cache=${PDFIUM_NATIVE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/torcular/pdfium-$version}
root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/tools/oracle/pdfium-dump"

mkdir -p "$cache"
if [ ! -d "$cache/include" ] || [ ! -d "$cache/lib" ]; then
    archive="$cache/pdfium-linux-x64.tgz"
    if [ ! -f "$archive" ]; then
        echo "fetching pdfium $version"
        curl -fL --retry 3 -o "$archive" \
            "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$version/pdfium-linux-x64.tgz"
    fi
    tar -xzf "$archive" -C "$cache"
fi
source="$root/tools/oracle/pdfium-dump.cc"
if [ ! -x "$cache/pdfium-dump" ] || [ "$source" -nt "$cache/pdfium-dump" ]; then
    g++ -std=c++17 -O2 -I "$cache/include" "$source" \
        -L "$cache/lib" -lpdfium -Wl,-rpath,"$cache/lib" -o "$cache/pdfium-dump"
fi

cp "$cache/pdfium-dump" "$out"
echo "built $out"
