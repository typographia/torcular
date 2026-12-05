#!/usr/bin/env bash
# Time Torcular's read/render hot paths on one or more PDFs.
#
#   tools/bench.sh file.pdf [file2.pdf ...]
#
# Environment:
#   TORCULAR_BENCH_PAGES   text page range (e.g. 1-50); default: all pages
#   TORCULAR_BENCH_DPI     render DPI (default: 144)
#   TORCULAR_BIN           binary under test (default: target/release/torcular)
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
bin=${TORCULAR_BIN:-"$root/target/release/torcular"}
dpi=${TORCULAR_BENCH_DPI:-144}
out=${TMPDIR:-/tmp}/torcular-bench.png

if [[ ! -x "$bin" ]]; then
    echo "bench: $bin is missing; run: cargo build --release -p torcular-cli" >&2
    exit 2
fi
if [[ $# -eq 0 ]]; then
    echo "usage: tools/bench.sh file.pdf [file2.pdf ...]" >&2
    exit 2
fi

run() {
    label=$1
    shift
    /usr/bin/time -f "$label %e s  %M KB" "$@" >/dev/null
}

for pdf in "$@"; do
    echo "== $pdf"
    run "info   " "$bin" info "$pdf"
    run "layout " "$bin" layout dump "$pdf" 1
    if [[ -n ${TORCULAR_BENCH_PAGES:-} ]]; then
        run "text   " "$bin" text "$pdf" --pages "$TORCULAR_BENCH_PAGES"
    else
        run "text   " "$bin" text "$pdf"
    fi
    run "render " "$bin" render "$pdf" 1 --out "$out" --dpi "$dpi"
done
