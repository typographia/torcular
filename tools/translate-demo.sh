#!/bin/sh
# End-to-end translation demo: extract a flat map, mock-translate every
# segment (uppercase with a ZH> marker, so the demo needs no MT service),
# write the dual PDF and export page PNG + SVG.
#
# usage: tools/translate-demo.sh <in.pdf> <out-dir> [page]
set -e
IN="$1"
DIR="$2"
PAGE="${3:-1}"
mkdir -p "$DIR"
torcular text "$IN" --map > "$DIR/map.json"
python3 - "$DIR/map.json" "$DIR/map.zh.json" <<'PY'
import json, sys
src, dst = sys.argv[1], sys.argv[2]
m = json.load(open(src))
json.dump({k: "ZH> " + k.upper() for k in m}, open(dst, "w"), ensure_ascii=False)
PY
torcular translate "$IN" "$DIR/out.pdf" --map "$DIR/map.zh.json"
torcular export "$DIR/out.pdf" --out "$DIR/png" --pages "$PAGE" --dpi 110
torcular export "$DIR/out.pdf" --out "$DIR/svg" --pages "$PAGE" --svg
echo "wrote $DIR/out.pdf, $DIR/png/*.png, $DIR/svg/*.svg"
